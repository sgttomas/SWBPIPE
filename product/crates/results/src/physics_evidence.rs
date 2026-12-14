//! Admission of the current closed pressure evidence namespace. These checks establish
//! internal source consistency, not solver accuracy, origin, or model freshness.
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

type Check = Result<(), String>;

/// The sole current exact pressure contract; the caller selects its namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureContract {
    PressureV3,
}
impl PressureContract {
    pub const fn version(self) -> &'static str { "3.0.0" }
    pub const fn mode(self) -> &'static str { "exact_pressure_v3" }
    fn table(self) -> &'static Value { crate::semantic_contract::pressure_rows_contract() }
}
const MATERIAL_KEYS: &[&str] = &[
    "pipe_id",
    "material_id",
    "E_pa",
    "nu",
    "G_pa",
    "constitutive_basis",
    "thermal_consumed",
    "alpha_per_kelvin",
    "provenance",
];
const RESOLVED_MATERIAL_KEYS: &[&str] = &[
    "pipe_id", "material_id", "E_pa", "nu", "G_pa", "constitutive_basis",
    "thermal_consumed", "alpha_per_kelvin", "provenance",
    "material_selection_kind", "resolved_eigenstrain",
];
const EVIDENCE_KEYS: &[&str] = &["pressure", "connector", "exact_cases"];
const RESOLVED_EVIDENCE_KEYS: &[&str] = &[
    "pressure", "connector", "exact_cases", "load_reference_states",
];
const STATIONS: &[&str] = &["end_i", "end_j", "quarter_1", "midspan", "quarter_3"];
/// A straight pressure region's keys (an arc region adds `arc_evidence::REGION_KEYS`).
pub(crate) const REGION_KEYS: &[&str] = &[
    "profile_version",
    "profile_mode",
    "load_case_id",
    "region_id",
    "member_pipe_ids",
    "pressure_basis",
    "p_pa",
    "external_pressure_increment_pa",
    "approximation",
    "geometry_representation_guard",
    "geometry",
    "materials",
    "applied_loads",
    "terminals",
    "provenance",
    "result_ids",
    "pressure_elongation",
];

/// RT-L2 (DEL-04-07): every pressure region of a case
/// states whether the case includes pressure elongation (the closed-end free pressure
/// strain). Included: the straight Poisson group's coefficient is sign·2ν and a realized
/// arc carries its signed nonzero free strain; not included: sign·1 and exactly zero.
pub(crate) const PRESSURE_ELONGATION_INCLUDED: &str = "included";
pub(crate) const PRESSURE_ELONGATION_NOT_INCLUDED: &str = "not_included";
/// A region's `pressure_elongation` is neither token.
pub const SOURCE_PHYSICS_PRESSURE_ELONGATION_INVALID: &str = "SOURCE_PHYSICS_PRESSURE_ELONGATION_INVALID";
/// A case's regions, or its pressure-RHS assembly, state different settings.
pub const SOURCE_PHYSICS_PRESSURE_ELONGATION_CASE_MISMATCH: &str = "SOURCE_PHYSICS_PRESSURE_ELONGATION_CASE_MISMATCH";
/// A straight Poisson coefficient is the other setting's: |coefficient| = 1 on an
/// included case, or |2ν| on a not-included one (with 2ν ≠ 1).
pub const SOURCE_PHYSICS_PRESSURE_ELONGATION_COEFFICIENT_MISMATCH: &str =
    "SOURCE_PHYSICS_PRESSURE_ELONGATION_COEFFICIENT_MISMATCH";

/// Whether a pressure region's case includes pressure elongation.
pub(crate) fn elongation_included(region: &Value) -> Result<bool, String> {
    match region["pressure_elongation"].as_str() {
        Some(PRESSURE_ELONGATION_INCLUDED) => Ok(true),
        Some(PRESSURE_ELONGATION_NOT_INCLUDED) => Ok(false),
        _ => Err(SOURCE_PHYSICS_PRESSURE_ELONGATION_INVALID.into()),
    }
}
/// The setting the regions of `case` state, `None` for a case with no region. Every
/// token is read before agreement is checked, so the refusal does not depend on order.
fn case_elongation(regions: &HashMap<(&str, &str), &Value>, case: &str) -> Result<Option<bool>, String> {
    let stated = regions
        .iter()
        .filter(|((c, _), _)| *c == case)
        .map(|(_, region)| elongation_included(region))
        .collect::<Result<HashSet<bool>, String>>()?;
    match stated.len() {
        0 => Ok(None),
        1 => Ok(stated.into_iter().next()),
        _ => Err(SOURCE_PHYSICS_PRESSURE_ELONGATION_CASE_MISMATCH.into()),
    }
}
/// RT-L2 (DEL-04-07): the three fixed pressure-elongation statements the producer
/// publishes (`product_physics` `exact_admission`), each a whole string: the setting
/// absent; a named case carries pressure; the setting names only cases without a
/// pressure region.
pub(crate) const ELONGATION_NOT_INCLUDED_STATEMENT: &str = "Pressure elongation is not included in any load case: the closed-end free pressure strain is omitted; pressure thrust at unbalanced locations is applied.";
pub(crate) const ELONGATION_INCLUDED_STATEMENT: &str = "Pressure elongation is included only in the operating load cases the model settings name, as the closed-end free strain (1 \u{2212} 2\u{3bd})\u{b7}p\u{b7}A_i/(E\u{b7}A_s), with A_i on the pressure bore and A_s the nominal section area; it is not a thin-wall mean-diameter form.";
pub(crate) const ELONGATION_NO_EFFECT_STATEMENT: &str = "Pressure elongation is set, but none of the cases it names carries pressure; it has no effect.";
/// The formulation limitations do not carry exactly one elongation statement, or carry
/// one other than the included statement while a region states `included`.
pub const SOURCE_PHYSICS_PRESSURE_ELONGATION_STATEMENT_MISMATCH: &str =
    "SOURCE_PHYSICS_PRESSURE_ELONGATION_STATEMENT_MISMATCH";

/// RT-L2 (DEL-04-07): a non-empty limitation list carries exactly one of the three
/// statements, and the included one whenever a pressure region states `included` (only
/// a named case with a pressure region states it). Without such a region any of the
/// three can be true: the setting is a fact of the document, not of the envelope, and a
/// named pressurised case may have no region evidence here (an unsolved envelope, or a
/// case outside a load/reference-state group's solved cases). A missing or empty list is
/// the formulation-basis checks' refusal, not this one's.
pub(crate) fn elongation_statement<'a>(formulation: &Value, regions: impl IntoIterator<Item = &'a Value>) -> Check {
    let Some(limitations) = formulation["limitations"].as_array().filter(|list| !list.is_empty()) else {
        return Ok(());
    };
    let mut included = false;
    for region in regions {
        included |= elongation_included(region)?;
    }
    let statements = [ELONGATION_NOT_INCLUDED_STATEMENT, ELONGATION_INCLUDED_STATEMENT, ELONGATION_NO_EFFECT_STATEMENT];
    let stated: Vec<&str> = limitations.iter().filter_map(Value::as_str).filter(|text| statements.contains(text)).collect();
    let ok = match stated.as_slice() {
        [one] => !included || *one == ELONGATION_INCLUDED_STATEMENT,
        _ => false,
    };
    if ok { Ok(()) } else { Err(SOURCE_PHYSICS_PRESSURE_ELONGATION_STATEMENT_MISMATCH.into()) }
}
fn elongation_token(included: bool) -> &'static str {
    if included { PRESSURE_ELONGATION_INCLUDED } else { PRESSURE_ELONGATION_NOT_INCLUDED }
}

/// W-16 slice c (§2): the exact mass method (PP `self_weight::EXACT_MASS_METHOD`).
pub(crate) const EXACT_MASS_METHOD: &str = "source_od_nominal_wall_pressure_bore_areas/v1";

/// W-16 slice c (§2): a case's `equivalent_static` record is closed, names the
/// exact route's D-5 mass method, and lists at least one generated primitive,
/// each once, each in the case's generated namespace (`<case>:generated:`).
pub(crate) fn equivalent_static_record(case_id: &str, record: &Value) -> Check {
    let components = record.get("component_forces");
    let required: &[&str] = if components.is_some() {
        &["mass_method", "generated_load_ids", "component_forces"]
    } else {
        &["mass_method", "generated_load_ids"]
    };
    require(keys(record, required), "EQUIVALENT_STATIC_SHAPE")?;
    require(record["mass_method"] == EXACT_MASS_METHOD, "EQUIVALENT_STATIC_MASS_METHOD")?;
    let ids = array(&record["generated_load_ids"])?;
    require(!ids.is_empty(), "EQUIVALENT_STATIC_SHAPE")?;
    let prefix = format!("{case_id}:generated:");
    let mut seen = HashSet::new();
    for id in ids {
        let id = text(id)?;
        require(id.starts_with(&prefix) && seen.insert(id), "EQUIVALENT_STATIC_LOAD_IDS")?;
    }
    if let Some(components) = components {
        equivalent_static_components(case_id, components, &seen)?;
    }
    Ok(())
}

/// DEL-05-01 REQ-014: the method of each item of a hydrostatic test case's
/// contents resolution (PP `hydrostatic::CONTENTS_METHOD`).
pub(crate) const TEST_CONTENTS_METHOD: &str = "hydrostatic_test_contents_in_self_weight/v1";

/// DEL-05-01 REQ-014: a hydrostatic test case's mark, `test_condition`, exactly
/// as `results_pressure_3.v0.3.schema.json` declares `PressureExactTestCondition`:
/// closed, kind `hydrostatic`, the held choice, the held supports as unique
/// non-empty identities, the selected key, and at least one closed resolution
/// item with the contents method, its non-empty identities, the density as a
/// closed quantity and its two numbers. Its binding to the model is the
/// model-bound reader's (`reader_verdict::test_condition_model_binding`).
pub(crate) fn test_condition_record(record: &Value) -> Check {
    require(
        keys(record, &["kind", "held_supports", "held_support_refs", "contents_condition", "contents_resolution"]),
        "TEST_CONDITION_SHAPE",
    )?;
    require(record["kind"] == "hydrostatic", "TEST_CONDITION_KIND")?;
    require(
        record["held_supports"] == "springs_and_constant_effort" || record["held_supports"] == "none",
        "TEST_CONDITION_HELD_SUPPORTS",
    )?;
    let mut held = HashSet::new();
    for support in array(&record["held_support_refs"])? {
        require(held.insert(text(support)?), "TEST_CONDITION_HELD_SUPPORT_REFS")?;
    }
    text(&record["contents_condition"])?;
    let items = array(&record["contents_resolution"])?;
    require(!items.is_empty(), "TEST_CONDITION_SHAPE")?;
    for item in items {
        require(
            keys(item, &["method", "load_id", "pipe_id", "condition_set_ref", "condition_key", "contents_density", "mass_kg_per_m", "applied_n_per_m"])
                && keys(&item["contents_density"], &["value", "unit"]),
            "TEST_CONDITION_SHAPE",
        )?;
        require(item["method"] == TEST_CONTENTS_METHOD, "TEST_CONDITION_CONTENTS_METHOD")?;
        for member in ["load_id", "pipe_id", "condition_set_ref", "condition_key"] {
            text(&item[member])?;
        }
        number(&item["contents_density"]["value"])?;
        text(&item["contents_density"]["unit"])?;
        number(&item["mass_kg_per_m"])?;
        number(&item["applied_n_per_m"])?;
    }
    Ok(())
}

/// DEL-05-01 (issue 450 item 4): the optional `component_forces` of an
/// `equivalent_static` record has a closed shape: a nonempty list of entries,
/// each a component and node reference, a global axis, the factor, the
/// weight and three offset coordinates as 16 lowercase hexadecimal digits of
/// a binary64's bits, a force `{load_id, value_N}` and at most two moments
/// `{load_id, axis, value_N_m}` about distinct axes other than the entry's.
/// Every load identifier is one of the record's `generated_load_ids`, none
/// appears twice, and each is the seismic component identifier the product
/// forms from the entry's own fields (`seismic_component::load_id`):
/// `<case>:generated:seismic:<global-x|y|z>:component:<byte length>:<component>:`
/// then `force` or `moment:<x|y|z>`. Nothing is claimed about the model: the
/// model-bound check ([`equivalent_static_model_binding`]) compares the values.
fn equivalent_static_components(case_id: &str, components: &Value, inventory: &HashSet<&str>) -> Check {
    const AXES: [&str; 3] = ["global_x", "global_y", "global_z"];
    const LABELS: [&str; 3] = ["global-x", "global-y", "global-z"];
    const LETTERS: [&str; 3] = ["x", "y", "z"];
    let index = |a: &str| AXES.iter().position(|x| *x == a);
    let shape = |ok: bool| require(ok, "EQUIVALENT_STATIC_COMPONENT_SHAPE");
    let hex = |v: &Value| v.as_str().is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    let entries = array(components)?;
    shape(!entries.is_empty())?;
    let mut used = HashSet::new();
    for entry in entries {
        shape(keys(entry, &["component_ref", "node_ref", "axis", "g_factor", "weight_N", "center_of_gravity_m", "force", "moments"]))?;
        shape(text(&entry["component_ref"]).is_ok() && text(&entry["node_ref"]).is_ok())?;
        let axis = entry["axis"].as_str().filter(|a| AXES.contains(a));
        shape(axis.is_some() && hex(&entry["g_factor"]) && hex(&entry["weight_N"]))?;
        let offset = array(&entry["center_of_gravity_m"])?;
        shape(offset.len() == 3 && offset.iter().all(hex))?;
        let component = text(&entry["component_ref"])?;
        let prefix = format!("{case_id}:generated:seismic:{}:component:{}:{component}", LABELS[index(axis.unwrap()).unwrap()], component.len());
        let force = &entry["force"];
        shape(keys(force, &["load_id", "value_N"]) && hex(&force["value_N"]))?;
        let force_id = text(&force["load_id"])?;
        require(force_id == format!("{prefix}:force"), "EQUIVALENT_STATIC_COMPONENT_LOAD_IDS")?;
        let mut ids = vec![force_id];
        let moments = array(&entry["moments"])?;
        shape(moments.len() <= 2)?;
        let mut moment_axes = HashSet::new();
        for moment in moments {
            shape(keys(moment, &["load_id", "axis", "value_N_m"]) && hex(&moment["value_N_m"]))?;
            let m = moment["axis"].as_str().filter(|a| AXES.contains(a) && Some(*a) != axis);
            shape(m.is_some_and(|m| moment_axes.insert(m)))?;
            let moment_id = text(&moment["load_id"])?;
            require(moment_id == format!("{prefix}:moment:{}", LETTERS[index(m.unwrap()).unwrap()]), "EQUIVALENT_STATIC_COMPONENT_LOAD_IDS")?;
            ids.push(moment_id);
        }
        for id in ids {
            require(inventory.contains(id) && used.insert(id), "EQUIVALENT_STATIC_COMPONENT_LOAD_IDS")?;
        }
    }
    Ok(())
}

/// DEL-05-01 (issue 450 item 4): the model-bound check of every exact case's
/// `equivalent_static.component_forces`. From the model alone it recomputes,
/// for each seismic case, which rigid-family components replace their
/// member's load (REQ-015's dispositions: the members not replaced by an
/// objective connector are selected; a member mapped more than once is a
/// conflict, which no solved result carries; `not_solver_consumed` keeps the
/// member load; the consumption `mechanics_geometry_only`, a member ending
/// at the node, a finite positive weight and a finite offset are required;
/// the offset is read after the document's ordinary conversion to metres, as
/// the solve converts it before generation, so a coordinate that converts to
/// zero forms no moment term),
/// and each entry: the force fl(k × W) and each moment fl(F × ±r_j), one per
/// nonzero transverse coordinate, compared by bits with the record in
/// generation order. Every solved case is compared: a case that generates no
/// component force (a wind-only case, a case without generation, a seismic
/// case with no replacing component) has an empty expected list, so any
/// entry it carries is refused. A missing entry, an extra one and a record
/// without the key where the model forms an entry are refused. A result
/// saved before the product formed component forces (decision 3 of issue
/// 450) is so refused. A model whose required force or moment is zero or
/// nonfinite after rounding is one the product refuses
/// (`EQUIVALENT_STATIC_COMPONENT_RANGE_INVALID`), so no solved record of it
/// exists, and it is refused here.
pub(crate) fn equivalent_static_model_binding(source: &Value, model: &Value) -> Check {
    if source["status"]["mechanics"] != "MECHANICS_SOLVED" {
        return Ok(());
    }
    // The product refuses a member that more than one rigid-family component
    // maps on every document, whatever its cases generate and whether an
    // objective connector replaces the member (`RIGID_COMPONENT_MAPPING_CONFLICT`,
    // `rigid_component::conflicts`), so no solved record of such a model exists.
    require(!rigid_mapping_shared(model), "EQUIVALENT_STATIC_COMPONENT_MODEL_MISMATCH")?;
    let cases = source["contract_evidence"]["exact_cases"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    for case in model["load_cases"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let Some(evidence) = cases.iter().find(|c| c["load_case_id"] == case["id"]) else { continue };
        let case_id = text(&case["id"])?;
        let expected = match case["equivalent_static"]["seismic"].as_object() {
            Some(seismic) => expected_component_forces(model, case_id, seismic)?,
            None => Vec::new(),
        };
        let record = &evidence["equivalent_static"];
        match (record.get("component_forces"), expected.is_empty()) {
            (None, true) => {}
            (None, false) => return Err("SOURCE_PHYSICS_EQUIVALENT_STATIC_COMPONENT_RECORD_MISSING".into()),
            (Some(received), _) => require(*received == Value::Array(expected), "EQUIVALENT_STATIC_COMPONENT_MODEL_MISMATCH")?,
        }
    }
    // DEL-05-01 REQ-008 (issue 452): which generated loads each solved case
    // has, rederived from the model, in order (`expected_generated_load_ids`),
    // after every case's component values are compared, so that a component
    // entry the model does not form is refused by its value check first.
    for case in model["load_cases"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        // A generation that is absent or null forms nothing; one present in
        // another form than an object is no generation the product solves,
        // so a record bound to it is refused rather than left unchecked.
        if case["equivalent_static"].is_null() {
            continue;
        }
        let Some(evidence) = cases.iter().find(|c| c["load_case_id"] == case["id"]) else { continue };
        require(case["equivalent_static"].is_object(), "EQUIVALENT_STATIC_GENERATED_MODEL_MISMATCH")?;
        let expected = expected_generated_load_ids(model, case)?.into_iter().map(Value::String).collect::<Vec<_>>();
        require(evidence["equivalent_static"]["generated_load_ids"] == Value::Array(expected), "EQUIVALENT_STATIC_GENERATED_MODEL_MISMATCH")?;
    }
    Ok(())
}

const SEISMIC_AXES: [&str; 3] = ["global_x", "global_y", "global_z"];
const AXIS_LABELS: [&str; 3] = ["global-x", "global-y", "global-z"];
const AXIS_LETTERS: [&str; 3] = ["x", "y", "z"];

/// A model quantity in SI by the units authority the producer normalizes
/// with (a dimensionless "none" read as "1").
fn model_quantity(q: &Value, dimension: open_pipe_stress_units::Dimension) -> Option<f64> {
    let mut q = q.clone();
    if q["unit"] == "none" {
        q["unit"] = json!("1");
    }
    crate::physics_source::normalized_quantity(&q, dimension).ok()
}

/// Whether more than one rigid-family component maps one member of the model:
/// every component of the family with a nonblank mapped member that names a
/// member of the model counts, before any connector replacement is read.
fn rigid_mapping_shared(model: &Value) -> bool {
    let pipes = model["pipe_segments"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut mapped: HashSet<&str> = HashSet::new();
    model["components"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|c| matches!(c["kind"].as_str(), Some("valve" | "flange" | "reducer" | "rigid" | "specialty")))
        .filter_map(|c| c["geometry"]["rigid_pipe_ref"].as_str().filter(|p| !p.trim().is_empty()))
        .filter(|p| pipes.iter().any(|pipe| pipe["id"] == *p))
        .any(|p| !mapped.insert(p))
}

/// The members an objective connector replaces.
fn connector_replaced(model: &Value) -> HashSet<&str> {
    model["components"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|c| c["objective_connector"]["topology"]["type"] == "replaces_span")
        .filter_map(|c| c["objective_connector"]["topology"]["span_ref"].as_str())
        .collect()
}

/// DEL-05-01 REQ-008 (issue 452): the identities of the loads a case's
/// static-equivalent generation forms, from the model alone and in the
/// generator's order: for seismic, per entered axis (x, y, z) the distributed
/// load of every member in model order that neither an objective connector
/// nor an eligible rigid-family component replaces
/// (`<case>:generated:seismic:<axis>:element-<index>`, the index the member's
/// position in the model), then per entered axis each eligible component's
/// force and its moment about each axis with a nonzero lever, in model order
/// (`…:component:<length>:<component>:force | moment:<axis>`); then, for
/// wind, each whole span in its marking order
/// (`<case>:generated:wind:<axis>:element-<index>`) and each marked extent in
/// its order (`…:element-<index>:extent-<start>-<end>`, the fractions written
/// as binary64 shortest decimals). It states identities, kinds, members and
/// extents, never magnitudes: no record carries one.
pub fn expected_generated_load_ids(model: &Value, case: &Value) -> Result<Vec<String>, String> {
    use open_pipe_stress_units::Dimension;
    let Some(case_id) = case["id"].as_str() else { return Ok(Vec::new()) };
    let generation = &case["equivalent_static"];
    let pipes = model["pipe_segments"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let index_of = |pipe: &Value| pipes.iter().position(|p| p["id"] == *pipe);
    let mut ids = Vec::new();
    if let Some(seismic) = generation["seismic"].as_object() {
        let axes: Vec<usize> = (0..3)
            .filter(|&axis| seismic.get(&format!("g_factor_{}", AXIS_LETTERS[axis])).and_then(|q| model_quantity(q, Dimension::Dimensionless)).is_some())
            .collect();
        let connector = connector_replaced(model);
        let eligible = eligible_components(model)?;
        let component_replaced: HashSet<&str> = eligible.iter().filter_map(|(c, _, _)| c["geometry"]["rigid_pipe_ref"].as_str()).collect();
        for &axis in &axes {
            for (index, pipe) in pipes.iter().enumerate() {
                let id = pipe["id"].as_str().unwrap_or_default();
                if !connector.contains(id) && !component_replaced.contains(id) {
                    ids.push(format!("{case_id}:generated:seismic:{}:element-{index}", AXIS_LABELS[axis]));
                }
            }
        }
        for &axis in &axes {
            for (c, _, r) in &eligible {
                let component = c["id"].as_str().unwrap_or_default();
                let prefix = format!("{case_id}:generated:seismic:{}:component:{}:{component}", AXIS_LABELS[axis], component.len());
                ids.push(format!("{prefix}:force"));
                let levers = match axis {
                    0 => [0.0, r[2], -r[1]],
                    1 => [-r[2], 0.0, r[0]],
                    _ => [r[1], -r[0], 0.0],
                };
                for i in (0..3).filter(|&i| i != axis && levers[i] != 0.0) {
                    ids.push(format!("{prefix}:moment:{}", AXIS_LETTERS[i]));
                }
            }
        }
    }
    if let Some(wind) = generation["wind"].as_object() {
        let label = SEISMIC_AXES.iter().position(|a| wind.get("direction").and_then(Value::as_str) == Some(*a)).map(|a| AXIS_LABELS[a]);
        if let Some(label) = label {
            for pipe in wind.get("exposed_pipe_refs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                if let Some(index) = index_of(pipe) {
                    ids.push(format!("{case_id}:generated:wind:{label}:element-{index}"));
                }
            }
            for span in wind.get("exposed_spans").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
                let fraction = |key: &str| model_quantity(&span[key], Dimension::Dimensionless);
                if let (Some(index), Some(start), Some(end)) = (index_of(&span["pipe_ref"]), fraction("start_fraction"), fraction("end_fraction")) {
                    ids.push(format!("{case_id}:generated:wind:{label}:element-{index}:extent-{start}-{end}"));
                }
            }
        }
    }
    Ok(ids)
}

/// REQ-015's eligible rigid-family components with their weight and centre
/// of gravity in SI, in model order (the dispositions of
/// `equivalent_static_model_binding`'s documentation). A member that more
/// than one rigid-family component maps is a conflict the product refuses
/// (`RIGID_COMPONENT_MAPPING_CONFLICT`), so no solved record of the model
/// exists: refused, rather than read as a member no component replaces.
fn eligible_components(model: &Value) -> Result<Vec<(&Value, f64, [f64; 3])>, String> {
    use open_pipe_stress_units::Dimension;
    let quantity = model_quantity;
    let components = model["components"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let pipes = model["pipe_segments"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let replaced = connector_replaced(model);
    let rigid = |c: &Value| matches!(c["kind"].as_str(), Some("valve" | "flange" | "reducer" | "rigid" | "specialty"));
    fn mapped(c: &Value) -> Option<&str> {
        c["geometry"]["rigid_pipe_ref"].as_str().filter(|p| !p.trim().is_empty())
    }
    let selected = |p: &str| !replaced.contains(p) && pipes.iter().any(|pipe| pipe["id"] == p);
    let mut mappings: HashMap<&str, usize> = HashMap::new();
    for c in components.iter().filter(|c| rigid(c)) {
        if let Some(p) = mapped(c).filter(|p| selected(p)) {
            *mappings.entry(p).or_default() += 1;
        }
    }
    let mut eligible = Vec::new();
    for c in components.iter().filter(|c| rigid(c)) {
        let Some(pipe_ref) = mapped(c).filter(|p| selected(p)) else { continue };
        require(mappings[pipe_ref] == 1, "EQUIVALENT_STATIC_COMPONENT_MODEL_MISMATCH")?;
        let consumption = c["mechanics_interface"]["solver_consumption"].as_str();
        if consumption == Some("not_solver_consumed") || consumption != Some("mechanics_geometry_only") {
            continue;
        }
        let node = &c["node"];
        let Some(pipe) = pipes.iter().find(|p| p["id"] == pipe_ref) else { continue };
        if pipe["from"] != *node && pipe["to"] != *node {
            continue;
        }
        let weight = c["geometry"].get("weight").and_then(|w| quantity(w, Dimension::Force)).filter(|w| w.is_finite() && *w > 0.0);
        // Each coordinate after the document's ordinary conversion to metres,
        // which the solve applies before generation reads it (the product's
        // `normalize_model_units`): a coordinate that converts to zero is a
        // zero coordinate there, and no moment term uses it.
        let cog = &c["geometry"]["center_of_gravity"];
        let r: Option<Vec<f64>> = ["x", "y", "z"].iter().map(|k| {
            let v = cog[*k].as_f64().filter(|v| v.is_finite())?;
            quantity(&json!({"value": v, "unit": cog["unit"]}), Dimension::Length).filter(|n| n.is_finite())
        }).collect();
        let (Some(weight), Some(r)) = (weight, r) else { continue };
        if !model["nodes"].as_array().is_some_and(|nodes| nodes.iter().any(|n| n["id"] == *node)) {
            continue;
        }
        eligible.push((c, weight, [r[0], r[1], r[2]]));
    }
    Ok(eligible)
}

fn expected_component_forces(model: &Value, case_id: &str, seismic: &serde_json::Map<String, Value>) -> Result<Vec<Value>, String> {
    use open_pipe_stress_units::Dimension;
    let (axes_names, labels, letters) = (SEISMIC_AXES, AXIS_LABELS, AXIS_LETTERS);
    let bits = |v: f64| format!("{:016x}", v.to_bits());
    let eligible = eligible_components(model)?;
    let mut entries = Vec::new();
    for axis in 0..3 {
        let Some(k) = seismic.get(&format!("g_factor_{}", letters[axis])).and_then(|q| model_quantity(q, Dimension::Dimensionless)) else { continue };
        for &(c, w, r) in &eligible {
            let id = c["id"].as_str().unwrap_or_default();
            let prefix = format!("{case_id}:generated:seismic:{}:component:{}:{id}", labels[axis], id.len());
            let force = k * w;
            // The product's range check: with k nonzero, the force and every
            // moment with a nonzero lever are required to be nonzero and
            // finite after rounding; otherwise the case is refused.
            let required = k != 0.0;
            let in_range = |v: f64| !required || (v != 0.0 && v.is_finite());
            require(in_range(force), "EQUIVALENT_STATIC_COMPONENT_RANGE")?;
            let levers = match axis {
                0 => [0.0, r[2], -r[1]],
                1 => [-r[2], 0.0, r[0]],
                _ => [r[1], -r[0], 0.0],
            };
            let mut moments = Vec::new();
            for i in (0..3).filter(|&i| i != axis && levers[i] != 0.0) {
                let value = levers[i] * force;
                require(in_range(value), "EQUIVALENT_STATIC_COMPONENT_RANGE")?;
                moments.push(json!({"load_id": format!("{prefix}:moment:{}", letters[i]), "axis": axes_names[i], "value_N_m": bits(value)}));
            }
            entries.push(json!({"component_ref": id, "node_ref": c["node"], "axis": axes_names[axis], "g_factor": bits(k), "weight_N": bits(w),
                "center_of_gravity_m": r.map(bits), "force": {"load_id": format!("{prefix}:force"), "value_N": bits(force)}, "moments": moments}));
        }
    }
    Ok(entries)
}

fn require(ok: bool, code: &str) -> Check {
    if ok {
        Ok(())
    } else {
        Err(format!("SOURCE_PHYSICS_{code}"))
    }
}
fn keys(v: &Value, required: &[&str]) -> bool {
    v.as_object()
        .is_some_and(|o| o.len() == required.len() && required.iter().all(|k| o.contains_key(*k)))
}
fn text(v: &Value) -> Result<&str, String> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "SOURCE_PHYSICS_STRING_INVALID".into())
}
fn number(v: &Value) -> Result<f64, String> {
    v.as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| "SOURCE_PHYSICS_NUMBER_INVALID".into())
}
fn array(v: &Value) -> Result<&Vec<Value>, String> {
    v.as_array()
        .ok_or_else(|| "SOURCE_PHYSICS_ARRAY_INVALID".into())
}
fn strings(v: &Value) -> Result<HashSet<&str>, String> {
    let a = array(v)?;
    let mut set = HashSet::new();
    for item in a {
        require(set.insert(text(item)?), "DUPLICATE_ID")?;
    }
    Ok(set)
}
fn indexed<'a>(v: &'a Value, key: &str) -> Result<HashMap<&'a str, &'a Value>, String> {
    let mut map = HashMap::new();
    for item in array(v)? {
        require(
            map.insert(text(&item[key])?, item).is_none(),
            "DUPLICATE_ID",
        )?;
    }
    Ok(map)
}
fn finite_tree(v: &Value) -> Check {
    match v {
        Value::Number(_) => {
            number(v)?;
        }
        Value::Array(a) => {
            for x in a {
                finite_tree(x)?;
            }
        }
        Value::Object(o) => {
            for x in o.values() {
                finite_tree(x)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn vector(v: &Value, len: usize) -> Check {
    require(array(v)?.len() == len, "VECTOR_SHAPE")?;
    for x in array(v)? {
        number(x)?;
    }
    Ok(())
}
fn material(v: &Value) -> Check { material_in(v, false) }
fn material_in(v: &Value, resolved: bool) -> Check {
    let fields = if resolved { RESOLVED_MATERIAL_KEYS } else { MATERIAL_KEYS };
    require(keys(v, fields), "MATERIAL_SHAPE")?;
    for k in ["pipe_id", "material_id", "provenance"] {
        text(&v[k])?;
    }
    let e = number(&v["E_pa"])?;
    let nu = number(&v["nu"])?;
    let g = number(&v["G_pa"])?;
    require(
        e > 0.0 && nu > -1.0 && nu < 0.5 && g > 0.0,
        "MATERIAL_RANGE",
    )?;
    // Same normalized E/nu operands as the admitted producer, without inventing
    // an independent G authority or tolerating a contradicting duplicate.
    let direct_g = e / (2.0 * (1.0 + nu));
    // The source uses scaled arithmetic; allow its final binary64 rounding at
    // the representation boundary, not a separate constitutive tolerance.
    require(
        direct_g.is_finite() && g.to_bits().abs_diff(direct_g.to_bits()) <= 2,
        "MATERIAL_G_BINDING",
    )?;
    require(
        v["constitutive_basis"] == "homogeneous_isotropic_E_nu_v1",
        "MATERIAL_BASIS",
    )?;
    match v["thermal_consumed"].as_bool() {
        Some(true) => {
            number(&v["alpha_per_kelvin"])?;
        }
        Some(false) => require(v["alpha_per_kelvin"].is_null(), "UNUSED_ALPHA")?,
        None => return Err("SOURCE_PHYSICS_THERMAL_FLAG".into()),
    }
    Ok(())
}
/// T4-U6 (D-5): one `pipe_sections` entry, its three geometries rederived from
/// its captured authored values (`section_basis::section`). The exact-retained
/// transport reads it with exactly §2.5's straight keys (the retained route has
/// no realized arc); the evidence reader takes the arc marker
/// (`section_basis::marked_section`).
fn geometry(v: &Value) -> Result<crate::section_basis::Sections, String> {
    crate::section_basis::section(v)
}
fn temperature(v: &Value, case_basis: &str, material_id: &str) -> Check {
    match v["selection"].as_str() {
        Some("base_material") => {
            require(keys(v, &["selection"]), "TEMPERATURE_SHAPE")?;
            require(
                case_basis == "base_material_common_E_nu",
                "TEMPERATURE_CASE_BINDING",
            )
        }
        Some("exact_point") => {
            require(keys(v, &["selection", "point_id"]), "TEMPERATURE_SHAPE")?;
            let point = text(&v["point_id"])?;
            require(case_basis.contains(&format!("material={material_id};common_E_nu_basis=point:{point};G=E/[2(1+nu)];alpha_same_basis=")), "TEMPERATURE_CASE_BINDING")
        }
        Some("interpolation") => {
            require(
                keys(v, &["selection", "temperature_value", "temperature_unit"]),
                "TEMPERATURE_SHAPE",
            )?;
            number(&v["temperature_value"])?;
            require(
                matches!(v["temperature_unit"].as_str(), Some("degC" | "degF" | "K"))
                    && case_basis.contains(&format!(
                        "material={material_id};common_E_nu_basis=interpolated:"
                    ))
                    && case_basis.contains(";temperature_kelvin="),
                "TEMPERATURE_CASE_BINDING",
            )
        }
        _ => Err("SOURCE_PHYSICS_TEMPERATURE_BASIS".into()),
    }
}
fn without(v: &Value, key: &str) -> Value {
    without_all(v, &[key])
}
fn without_all(v: &Value, removed: &[&str]) -> Value {
    let mut copy = v.clone();
    if let Some(o) = copy.as_object_mut() {
        for key in removed {
            o.remove(*key);
        }
    }
    copy
}
fn case_basis(row: &Value) -> Result<&str, String> {
    let b = &row["basis_ref"];
    require(
        keys(b, &["ref_type", "ref_id"]) && b["ref_type"] == "load_case",
        "CASE_BASIS",
    )?;
    text(&b["ref_id"])
}
/// `case_basis(row).ok()` without forming the refusal text: the same reads in
/// the same order, for a caller that would discard the refusal.
fn case_basis_ok(row: &Value) -> Option<&str> {
    let b = &row["basis_ref"];
    if keys(b, &["ref_type", "ref_id"]) && b["ref_type"] == "load_case" {
        b["ref_id"].as_str().filter(|s| !s.is_empty())
    } else {
        None
    }
}
/// A row's load case, which must be one of the evidence's exact cases.
fn row_case<'a>(row: &'a Value, cases: &HashMap<&str, &Value>) -> Result<&'a str, String> {
    let case = case_basis(row)?;
    require(cases.contains_key(case), "ROW_CASE_UNRESOLVED")?;
    Ok(case)
}
fn pressure_kind(kind: &str) -> bool {
    matches!(
        kind,
        "pipe_wall_endpoint_action_v2"
            | "pipe_wall_axial_force_v2"
            | "pipe_effective_axial_force_v2"
            | "pipe_axial_membrane_stress_v2"
            | "pipe_lame_radial_stress_v2"
            | "pipe_lame_hoop_stress_v2"
    )
}
fn pipe_kind(kind: &str) -> bool {
    pressure_kind(kind) || kind == "pipe_elastic_normal_stress_maximum_v2"
}

/// One published row's declared semantics; `signature` is the row's signature
/// under the reader's table (taken once per row by the caller).
fn physical_row(
    row: &Value,
    kind: &str,
    signature: Option<&'static Value>,
    source_selected: bool,
    arc: bool,
) -> Check {
    if !kind.ends_with("_v2") {
        return Ok(());
    }
    require(
        signature.is_some() && crate::semantic_contract::complete_metadata(row),
        "ROW_SIGNATURE",
    )?;
    let md = &row["metadata"];
    require(
        keys(
            md,
            &[
                "component",
                "coordinate_system",
                "location",
                "basis",
                "sign_convention",
            ],
        ),
        "ROW_METADATA_SHAPE",
    )?;
    let component = text(&md["component"])?;
    require(
        signature.unwrap()["component"] == component,
        "ROW_COMPONENT",
    )?;
    let (frame, basis, location_ok, sign) = if kind.starts_with("support_reaction_") {
        ("global", "recovered_from_assembled_support_law", md["location"] == "node", "support-on-pipe; positive global force and right-hand couple about attached node; force and moment norms remain separate")
    } else if kind == "pipe_wall_endpoint_action_v2" {
        ("element_local", "recovered_from_local_element_stiffness", matches!(md["location"].as_str(), Some("end_i" | "end_j")), "node-on-element wall action, positive along authored local x toward end j; cap transfer is not subtracted from wall recovery")
    } else if kind == "pipe_wall_axial_force_v2" {
        (
            "element_local",
            "recovered_from_local_element_stiffness",
            md["location"]
                .as_str()
                .is_some_and(|x| STATIONS.contains(&x)),
            "tension-positive material wall section resultant Nw",
        )
    } else if kind == "pipe_effective_axial_force_v2" {
        (
            "element_local",
            "recovered_from_local_element_stiffness",
            md["location"]
                .as_str()
                .is_some_and(|x| STATIONS.contains(&x)),
            "effective wall-fluid resultant S=Nw-pAi; not material stress or a support reaction",
        )
    } else if kind == "pipe_elastic_normal_stress_maximum_v2" {
        (
            "pipe_section",
            if source_selected {
                crate::physics_source::MAX_BASIS
            } else {
                "recovered_from_open_mechanics_stress_components"
            },
            md["location"] == "governing_station",
            if source_selected {
                crate::physics_source::MAX_SIGN
            } else {
                "nonnegative circumferential maximum |Nw/As|+hypot(My,Mz)/Z; bounded over all straight statics intervals; torsional shear remains separate; no code stress or equivalent stress claim"
            },
        )
    } else {
        let sign = match kind {
            "pipe_axial_membrane_stress_v2" => "tension-positive axial wall membrane stress Nw/As; no added longitudinal pressure scalar",
            "pipe_lame_radial_stress_v2" => "tension-positive radial stress at named surface, inner traction -p and zero external pressure increment",
            "pipe_lame_hoop_stress_v2" => "tension-positive circumferential stress at named surface for long straight annulus, zero external pressure increment",
            _ => return Err("SOURCE_PHYSICS_ROW_KIND_UNSUPPORTED".into()),
        };
        (
            "pipe_section",
            "recovered_from_open_mechanics_stress_components",
            md["location"]
                .as_str()
                .is_some_and(|x| STATIONS.contains(&x)),
            sign,
        )
    };
    // T4-U2: a pressure row on a realized arc (pressure-2 only) states the
    // arc's own convention; the straight Lame rows and maximum are withheld.
    // T4-U4b (§2.3): an arc's maximum states the along-arc bound.
    let sign = if arc {
        require(!crate::arc_evidence::REFUSED_KINDS.contains(&kind), "ARC_WITHHELD")?;
        if kind == "pipe_elastic_normal_stress_maximum_v2" && !source_selected {
            crate::u4b_evidence::ARC_MAXIMUM_SIGN
        } else {
            crate::arc_evidence::sign(kind).unwrap_or(sign)
        }
    } else {
        sign
    };
    // T4-U6 (D-5, §2.1): a stress row's token is its recovery token followed by
    // its section basis; the recovery token is the one its kind states.
    let declared = md["basis"].as_str().unwrap_or_default();
    let declared = if crate::section_basis::is_stress_kind(kind) {
        crate::section_basis::split_token(declared).map_or("", |(token, _)| token)
    } else {
        declared
    };
    require(
        md["coordinate_system"] == frame
            && declared == basis
            && location_ok
            && md["sign_convention"] == sign,
        "ROW_SEMANTICS",
    )
}

/// The current ordinary pressure reader. An authored load/reference-state
/// group receives its closed pre-pass before the pressure evidence checks.
/// W-16 slice b (DEL-05-02 Design `exact-combinations.md` §6): a document with
/// a load combination takes these direct-case checks on its view without the
/// combination rows and record, then the combination pass on the whole
/// document (`exact_combination_evidence`).
pub fn validate_pressure_evidence(source: &Value) -> Check {
    // RT-A3 §4 (DEL-05-02 Work `combination-certificate.md`): the route's readers read
    // the document without the certificate, first, so their refusals keep precedence;
    // the certificate is then read on the whole document.
    validate_pressure_evidence_without_certificate(source)?;
    crate::combination_certificate::check(source)
}
/// The pressure-2 evidence pass without the certificate (`reader_verdict` reads the
/// certificate after its model checks).
///
/// A document with a combination is read through one view at a time: the direct-case
/// pass reads `direct_view` (without the certificate, the combination record and the
/// combination rows), which is dropped before the combination pass; that pass reads the
/// received document itself, since it never reads the certificate member (it reads
/// only `exact_combinations`, `exact_cases`, `pressure`, `load_reference_states` and
/// `connector` of the evidence, each by name). A document without one reads the
/// direct-case pass on the document without the certificate.
pub(crate) fn validate_pressure_evidence_without_certificate(source: &Value) -> Check {
    if crate::exact_combination_evidence::present(source) {
        let view = crate::exact_combination_evidence::direct_view(source)?;
        validate_direct_pressure_evidence(&view)?;
        drop(view);
        return crate::exact_combination_evidence::validate(source);
    }
    match crate::combination_certificate::without_member(source) {
        Some(view) => validate_direct_pressure_evidence(&view),
        None => validate_direct_pressure_evidence(source),
    }
}
fn validate_direct_pressure_evidence(source: &Value) -> Check {
    if source["contract_evidence"]
        .get("load_reference_states")
        .is_some()
    {
        crate::load_reference::validate_pressure_load_reference_evidence(source)?;
    } else {
        validate_physics_evidence_in(source, false, PressureContract::PressureV3)?;
    }
    // RT-A3 increment 4 (R-4 §2.4): the nonlinear support results, their laws
    // and standing (`nonlinear_support_evidence`); a no-op without them.
    crate::nonlinear_support_evidence::check(source)
}
/// The physics checks under an explicitly selected exact pressure contract.
/// A v3 source composite reads its received 0.4 resolved state directly.
pub(crate) fn validate_physics_evidence_in(
    source: &Value,
    composite: bool,
    contract: PressureContract,
) -> Check {
    finite_tree(source)?;
    // W-15 slice d (DEL-03-05 Design §5): the component bodies and their
    // reference-section records, checked once over rows, extrema and coverage.
    let bodies = crate::component_body::source_bodies(source, crate::semantic_contract::pressure_rows_contract())?;
    require(
        (composite || source.get("source_block_recovery").is_none())
            && source.get("carrier_evidence").is_none(),
        "FOREIGN_METHOD_EVIDENCE",
    )?;
    let evidence = &source["contract_evidence"];
    let resolved = composite && contract == PressureContract::PressureV3
        && evidence.get("load_reference_states").is_some();
    if resolved {
        // The direct v3 context binds the received resolved fields. It never
        // projects them onto the v2 namespace or recomputes a commitment.
        crate::load_reference::prepass(source, true, crate::load_reference::Method::PressureJoined)?;
    }
    let fields = if resolved { RESOLVED_EVIDENCE_KEYS } else { EVIDENCE_KEYS };
    require(keys(evidence, fields), "EVIDENCE_SHAPE")?;
    // T4-U3: connector records are admitted under pressure-2 only (checked,
    // with their rows, by `connector_evidence` once the cases are read).
    require(
        (!composite && contract == PressureContract::PressureV3) || array(&evidence["connector"])?.is_empty(),
        "CONNECTOR_UNSUPPORTED",
    )?;
    let cases = indexed(&evidence["exact_cases"], "load_case_id")?;
    // T4-U2: the realized-arc members of each case's pressure regions. The
    // pressure-source-1 composite never carries a realized arc (D7 declines
    // every document with one), so an arc region there is refused by name
    // (`SOURCE_PHYSICS_ARC_UNSUPPORTED`).
    let arcs_admitted = !composite && contract == PressureContract::PressureV3;
    let mut arc_members: HashSet<(&str, &str)> = HashSet::new();
    // §2.5: each member a region's geometry records, by case; its record and its
    // case section mark the same arcs.
    let mut region_members: HashSet<(&str, &str)> = HashSet::new();
    for region in array(&evidence["pressure"])? {
        let case = region["load_case_id"].as_str().unwrap_or_default();
        for pipe in crate::arc_evidence::members(region, arcs_admitted)? {
            arc_members.insert((case, pipe));
        }
        for g in region["geometry"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            if let Some(pipe) = g["pipe_id"].as_str() {
                region_members.insert((case, pipe));
            }
        }
    }
    // RV23 NOTE-4: a case's structural members are its published pipes and
    // its objective connectors (pressure-2); a model whose only pipes are
    // replaced spans has no published pipe and is still covered.
    let has_connector = !array(&evidence["connector"])?.is_empty();
    let rows = indexed(&source["results"], "id")?;
    let mut all_ids: HashSet<&str> = rows.keys().copied().collect();
    for diagnostic in array(&source["diagnostics"])? {
        require(
            all_ids.insert(text(&diagnostic["id"])?),
            "DUPLICATE_SOURCE_ID",
        )?;
    }
    let mut quality_cases = HashSet::new();
    for case in array(&source["numerical_quality"]["cases"])? {
        require(
            quality_cases.insert(case_basis(case)?),
            "DUPLICATE_NUMERICAL_CASE",
        )?;
    }
    if source["status"]["mechanics"] == "MECHANICS_SOLVED" {
        require(
            !cases.is_empty() && cases.keys().copied().collect::<HashSet<_>>() == quality_cases,
            "NUMERICAL_CASE_COVERAGE",
        )?;
    }
    // Numerical references are case scoped. A resolving ID from another case
    // does not support this case, even when the aggregate status says passed.
    for case in array(&source["numerical_quality"]["cases"])? {
        let case_id = case_basis(case)?;
        let mut refs = HashSet::new();
        for reference in array(&case["evidence_refs"])? {
            let id = text(reference)?;
            require(refs.insert(id), "NUMERICAL_EVIDENCE_DUPLICATE")?;
            let scoped = if let Some(row) = rows.get(id) {
                case_basis(row)? == case_id
            } else {
                array(&source["diagnostics"])?.iter().any(|d| {
                    d["id"] == id
                        && d["affected_refs"]
                            .as_array()
                            .is_some_and(|r| r.contains(&json!(case_id)))
                })
            };
            require(scoped, "NUMERICAL_EVIDENCE_CASE_BINDING")?;
        }
    }
    let mut case_members = HashMap::new();
    let mut extrema_ids = HashSet::new();
    // T4-U4b: the arc maxima's records, checked with their station cover.
    let mut arc_extrema: Vec<(&str, &str, &str, &Value, &Value)> = Vec::new();
    // T4-U6 (D-5, §2.2): one coverage and one headline per section basis.
    let mut coverage_complete = [true; 2];
    let mut all_members: Option<HashSet<&str>> = None;
    // T4-U6/U8: each case's checked sections, and the document's one straight
    // shear model (§3.6: the selection is per document; arcs stay Euler-Bernoulli).
    let mut case_sections: HashMap<(&str, &str), crate::section_basis::Sections> = HashMap::new();
    let mut straight_models: HashSet<&str> = HashSet::new();
    // §2.5: the document's realized arcs, as every case's `pipe_sections`
    // marks them (`member_kind = "realized_arc"`), including arcs outside every
    // pressure region; a model fact, so every case marks the same members.
    let mut marked_arcs: Option<HashSet<&str>> = None;
    // N2b (RV120; WORKING_ITEMS' ruling): every loop of this validator runs in array order,
    // as TS's and PY's do, so its first failure (the code) never depends on a hash map's or
    // set's per-process order. The maps and sets only detect duplicates and answer lookups.
    for case in array(&evidence["exact_cases"])? {
        let case_id = text(&case["load_case_id"])?;
        // T4-U4b (§2.6): `intensified_measures` only when non-empty, and
        // never on the pressure-source-1 composite.
        let directional = case.get("intensified_measures").is_some();
        require(!directional || (!composite && case["intensified_measures"].as_array().is_some_and(|a| !a.is_empty())), "CASE_SHAPE")?;
        // W-16 slice c (DEL-05-01 Design `exact-equivalent-static.md` §2): a
        // generating case's closed record; never on a selected retained case.
        let generation = case.get("equivalent_static").is_some();
        if generation {
            equivalent_static_record(case_id, &case["equivalent_static"])?;
            require(!composite || case["recovery_method"] != "retained_source_blocks_exact_v1", "CASE_SHAPE")?;
        }
        // DEL-05-01 REQ-014: a hydrostatic test case's mark; never on a
        // selected retained case.
        let test_case = case.get("test_condition").is_some();
        if test_case {
            test_condition_record(&case["test_condition"])?;
            require(!composite || case["recovery_method"] != "retained_source_blocks_exact_v1", "CASE_SHAPE")?;
        }
        require(
            keys(
                case,
                &[
                    "load_case_id",
                    "profile_mode",
                    "material_basis",
                    "pipe_materials",
                    "pipe_sections",
                    "pipe_stress_extrema",
                    "stress_maximum_coverage",
                    "pressure_rhs_assembly",
                ]
                .iter()
                .copied()
                .chain(composite.then_some("recovery_method"))
                .chain(directional.then_some("intensified_measures"))
                .chain(generation.then_some("equivalent_static"))
                .chain(test_case.then_some("test_condition"))
                .collect::<Vec<_>>()
                .as_slice(),
            ),
            "CASE_SHAPE",
        )?;
        require(case["profile_mode"] == contract.mode(), "CASE_PROFILE")?;
        text(&case["material_basis"])?;
        let materials = indexed(&case["pipe_materials"], "pipe_id")?;
        let sections = indexed(&case["pipe_sections"], "pipe_id")?;
        let members: HashSet<_> = materials.keys().copied().collect();
        require(
            (!members.is_empty() || has_connector) && members == sections.keys().copied().collect(),
            "MEMBER_COVERAGE",
        )?;
        if let Some(expected) = &all_members {
            require(*expected == members, "CASE_MEMBER_COVERAGE")?;
        } else {
            all_members = Some(members.clone());
        }
        for m in array(&case["pipe_materials"])? {
            material_in(m, resolved)?;
        }
        let mut case_arcs: HashSet<&str> = HashSet::new();
        for s in array(&case["pipe_sections"])? {
            let (sections, arc) = crate::section_basis::marked_section(s)?;
            let pipe = text(&s["pipe_id"])?;
            // §2.5: an arc is known by its marker, and a region records a member
            // as an arc exactly when its case section is marked. The
            // pressure-source-1 composite carries none.
            require(!(composite && arc), "ARC_UNSUPPORTED")?;
            require(
                !region_members.contains(&(case_id, pipe)) || arc == arc_members.contains(&(case_id, pipe)),
                "ARC_MARKER",
            )?;
            // §3.1: kappa_E from this case's nu (per resolved case on load-state
            // documents); a marked arc is Euler-Bernoulli.
            crate::section_basis::beam_theory(&sections, number(&materials[pipe]["nu"])?, arc)?;
            if arc {
                case_arcs.insert(pipe);
            } else {
                straight_models.insert(crate::section_basis::model(&sections));
            }
            case_sections.insert((case_id, pipe), sections);
        }
        require(straight_models.len() <= 1, "SHEAR_MODEL_CONSISTENCY")?;
        match &marked_arcs {
            Some(arcs) => require(*arcs == case_arcs, "ARC_MARKER")?,
            None => marked_arcs = Some(case_arcs.clone()),
        }
        let coverage = crate::section_basis::coverage(&case["stress_maximum_coverage"])?;
        let mut unavailable_by_basis: [HashSet<&str>; 2] = [HashSet::new(), HashSet::new()];
        for (slot, ((unavailable, complete), done)) in coverage
            .iter()
            .zip(coverage_complete.iter_mut())
            .enumerate()
        {
            let unavailable: HashSet<&str> = unavailable.iter().copied().collect();
            require(unavailable.is_subset(&members), "STRESS_COVERAGE")?;
            *done &= *complete;
            unavailable_by_basis[slot] = unavailable;
        }
        // §2.5: one extremum per (pipe, basis) available on that basis.
        let mut extrema_by_basis: [HashMap<&str, &Value>; 2] = [HashMap::new(), HashMap::new()];
        for ex in array(&case["pipe_stress_extrema"])? {
            let basis = crate::section_basis::extremum_basis(ex)?;
            let slot = usize::from(basis == crate::section_basis::REDUCED);
            require(
                extrema_by_basis[slot].insert(text(&ex["pipe_id"])?, ex).is_none(),
                "DUPLICATE_ID",
            )?;
        }
        for slot in 0..2 {
            require(
                extrema_by_basis[slot].keys().copied().collect::<HashSet<_>>()
                    == members.difference(&unavailable_by_basis[slot]).copied().collect(),
                "EXTREMA_MEMBER_COVERAGE",
            )?;
        }
        for ex in array(&case["pipe_stress_extrema"])? {
            let pipe = text(&ex["pipe_id"])?;
            let basis = crate::section_basis::extremum_basis(ex)?;
            if composite && case["recovery_method"] == crate::physics_source::EXACT {
                crate::physics_source::validate_maximum(source, case, ex, &rows)?;
                require(
                    extrema_ids.insert(text(&ex["result_id"])?),
                    "EXTREMA_RESULT_DUPLICATE",
                )?;
                continue;
            }
            require(
                keys(
                    &crate::component_body::extremum_without_record(ex),
                    &[
                        "pipe_id",
                        "section_basis",
                        "result_id",
                        "station_fraction",
                        "span_index",
                        "local_fraction",
                        "value_lower_pa",
                        "value_upper_pa",
                        "global_upper_bound_pa",
                        "certified_gap_pa",
                        "subdivisions",
                        "approximation",
                        "coefficient_basis",
                        "enclosure_scope",
                    ],
                ),
                "EXTREMA_SHAPE",
            )?;
            let id = text(&ex["result_id"])?;
            require(extrema_ids.insert(id), "EXTREMA_RESULT_DUPLICATE")?;
            let row = rows
                .get(id)
                .ok_or("SOURCE_PHYSICS_EXTREMA_RESULT_MISSING")?;
            require(
                row["kind"] == "pipe_elastic_normal_stress_maximum_v2"
                    && row["entity_ref"] == pipe
                    && case_basis(row)? == case_id
                    && crate::section_basis::split_token(row["metadata"]["basis"].as_str().unwrap_or_default())
                        .map(|(_, b)| b)
                        == Some(basis),
                "EXTREMA_RESULT_BINDING",
            )?;
            // T4-U4b (§2.3): an arc's record carries the arc tokens, checked
            // with its station cover once the rows are read; the arc tokens on a
            // straight member are refused.
            if case_arcs.contains(pipe) {
                arc_extrema.push((case_id, pipe, basis, ex, *row));
                continue;
            }
            require(ex["approximation"] != crate::u4b_evidence::ARC_APPROXIMATION, "EXTREMA_BASIS")?;
            for k in ["station_fraction", "local_fraction"] {
                require((0.0..=1.0).contains(&number(&ex[k])?), "EXTREMA_STATION")?;
            }
            require(
                ex["span_index"].as_u64().is_some()
                    && ex["subdivisions"].as_u64().is_some_and(|n| n <= 131072),
                "EXTREMA_SUBDIVISIONS",
            )?;
            let lower = number(&ex["value_lower_pa"])?;
            let upper = number(&ex["value_upper_pa"])?;
            let global = number(&ex["global_upper_bound_pa"])?;
            let gap = number(&ex["certified_gap_pa"])?;
            require(
                lower >= 0.0
                    && upper >= lower
                    && global >= upper
                    && upper == global
                    && gap >= 0.0
                    && gap <= 1e-12 + 1e-12 * lower
                    && gap >= global - lower
                    && number(&row["value"])? == lower + 0.5 * (upper - lower),
                "EXTREMA_BOUNDS",
            )?;
            require(ex["approximation"] == "piecewise_quadratic_straight_section_statics" && ex["coefficient_basis"] == "j_side_section_equilibrium_binary64_enclosures" && ex["enclosure_scope"] == "supplied_binary64_polynomial_coefficient_enclosures; solution error is separate", "EXTREMA_BASIS")?;
        }
        // Each pipe's two maxima against its two sections, in array order.
        for ex in array(&case["pipe_stress_extrema"])? {
            let pipe = text(&ex["pipe_id"])?;
            if crate::section_basis::extremum_basis(ex)? == crate::section_basis::NOMINAL {
                if let Some(reduced) = extrema_by_basis[1].get(pipe) {
                    crate::section_basis::extrema_twins(ex, reduced, &case_sections[&(case_id, pipe)])?;
                }
            }
        }
        case_members.insert(case_id, members);
    }
    let marked_arcs = marked_arcs.unwrap_or_default();
    let mut slots = HashSet::new();
    let mut support_components: HashMap<(&str, &str), HashSet<&str>> = HashMap::new();
    for row in array(&source["results"])? {
        let id = text(&row["id"])?;
        number(&row["value"])?;
        text(&row["unit"])?;
        text(&row["entity_ref"])?;
        require(
            row.get("source_result_refs")
                .is_none_or(|v| v.as_array().is_some_and(|a| a.is_empty())),
            "DERIVED_ROWS_UNSUPPORTED",
        )?;
        // T4-U2 (pressure-2): an input review row (a realized bend's
        // flexibility, a hanger's or a component's entered values) is model
        // scoped and states no load case. Only a pressure-2 row without
        // `basis_ref` whose signature is `review_evidence` qualifies; every
        // other row stays case scoped, and physics-1 keeps its case-scoped
        // rule. The contract is checked before the row's one signature lookup.
        let scoped = contract == PressureContract::PressureV3 && row.get("basis_ref").is_none();
        let case = if scoped { None } else { Some(row_case(row, &cases)?) };
        let kind = text(&row["kind"])?;
        let signature = crate::semantic_contract::signature_in(
            if composite {
                crate::semantic_contract::pressure_source_contract()
            } else {
                contract.table()
            },
            row,
        )?;
        let case = match case {
            Some(case) => case,
            None if signature.is_some_and(|s| s["category"] == "review_evidence") => continue,
            None => row_case(row, &cases)?,
        };
        // T4-U6 (§2.4): an inherited thin-wall row names no section basis and is
        // refused on an exact envelope; every stress row names its basis (token
        // and id) and belongs to a member whose sections the case states.
        require(!crate::section_basis::is_thin_wall_kind(kind), "ROW_SECTION_BASIS")?;
        let section_basis = if crate::section_basis::is_stress_kind(kind) {
            let (_, basis) = crate::section_basis::row_basis(row)?;
            require(
                case_members[case].contains(text(&row["entity_ref"])?),
                "ROW_MEMBER_UNRESOLVED",
            )?;
            basis
        } else {
            ""
        };
        physical_row(
            row,
            kind,
            signature,
            composite && cases[case]["recovery_method"] == crate::physics_source::EXACT,
            marked_arcs.contains(text(&row["entity_ref"])?),
        )?;
        // T4-U4b (§5.1): the new kinds' signatures and declared semantics; the
        // pressure-source-1 composite carries the straight-member derived kinds
        // only (§4.3: no arc reaches its source family).
        if crate::u4b_evidence::KINDS.contains(&kind) {
            require(
                signature.is_some() && (!composite || [crate::u4b_evidence::EXTREME, crate::u4b_evidence::SHEAR_MAX].contains(&kind)),
                "ROW_SIGNATURE",
            )?;
            crate::u4b_evidence::row_semantics(row, crate::u4b_evidence::Route::Exact, marked_arcs.contains(text(&row["entity_ref"])?))?;
        }
        // W-7 (DEL-04-01 Design `global-end-actions.md`): the global end
        // actions on pressure-2 (the wall basis admitted); a pressure-source-1
        // composite never carries them (`global_end_rows_published`).
        if crate::global_end_evidence::is_kind(kind) {
            require(signature.is_some() && !composite, "ROW_SIGNATURE")?;
            crate::global_end_evidence::row_semantics(row, true)?;
        }
        if pipe_kind(kind) {
            require(
                case_members[case].contains(text(&row["entity_ref"])?),
                "ROW_MEMBER_UNRESOLVED",
            )?;
            require(
                slots.insert((
                    case,
                    text(&row["entity_ref"])?,
                    kind,
                    text(&row["metadata"]["component"])?,
                    text(&row["metadata"]["location"])?,
                    section_basis,
                )),
                "ROW_SLOT_DUPLICATE",
            )?;
        }
        if kind == "pipe_elastic_normal_stress_maximum_v2" {
            require(extrema_ids.contains(id), "EXTREMA_ROW_UNBOUND")?;
        }
        if kind.starts_with("support_reaction_") && kind.ends_with("_v2") {
            let component = text(&row["metadata"]["component"])?;
            require(
                support_components
                    .entry((case, text(&row["entity_ref"])?))
                    .or_default()
                    .insert(component),
                "SUPPORT_COMPONENT_DUPLICATE",
            )?;
            if component.ends_with("magnitude") {
                require(number(&row["value"])? >= 0.0, "SUPPORT_MAGNITUDE_RANGE")?;
            }
        }
    }
    // T4-U6 (D-5, §2.1, §2.5): both families of every stress signature. Each
    // nominal row's twin is the row of the same id with the reduced segment, the
    // same recovery token and the same declared semantics; each pair is checked
    // against its member's two sections (array order, as every loop here).
    let mut lame: std::collections::BTreeMap<(&str, &str, &str, &str), HashMap<&str, f64>> =
        std::collections::BTreeMap::new();
    let (mut stress_rows, mut pairs) = (0usize, 0usize);
    let published = array(&source["results"])?;
    for (position, row) in published.iter().enumerate() {
        let kind = text(&row["kind"])?;
        if !crate::section_basis::is_stress_kind(kind) {
            continue;
        }
        let (token, basis) = crate::section_basis::row_basis(row)?;
        let case = case_basis(row)?;
        let entity = text(&row["entity_ref"])?;
        let sections = case_sections
            .get(&(case, entity))
            .ok_or("SOURCE_PHYSICS_ROW_MEMBER_UNRESOLVED")?;
        stress_rows += 1;
        let md = &row["metadata"];
        if matches!(kind, "pipe_lame_radial_stress_v2" | "pipe_lame_hoop_stress_v2") {
            require(
                lame.entry((case, entity, text(&md["location"])?, basis))
                    .or_default()
                    .insert(text(&md["component"])?, number(&row["value"])?)
                    .is_none(),
                "ROW_SLOT_DUPLICATE",
            )?;
        }
        if basis != crate::section_basis::NOMINAL {
            continue;
        }
        let twin = crate::section_basis::twin_id(text(&row["id"])?)
            .and_then(|id| rows.get(id.as_str()).copied())
            .ok_or("SOURCE_PHYSICS_ROW_BASIS_TWIN")?;
        let tmd = &twin["metadata"];
        require(
            crate::section_basis::row_basis(twin)? == (token, crate::section_basis::REDUCED)
                && twin["kind"] == row["kind"]
                && twin["unit"] == row["unit"]
                && twin["entity_ref"] == row["entity_ref"]
                && twin["basis_ref"] == row["basis_ref"]
                && ["component", "coordinate_system", "location", "sign_convention"]
                    .iter()
                    .all(|k| tmd[*k] == md[*k]),
            "ROW_BASIS_TWIN",
        )?;
        // T4-U4b: D-5's row order (section-bases-and-timoshenko.md §2.5) for the
        // U4b families and the arc maxima: the reduced twin immediately follows
        // its nominal row.
        if crate::u4b_evidence::KINDS.contains(&kind) || (kind == "pipe_elastic_normal_stress_maximum_v2" && marked_arcs.contains(entity)) {
            require(published.get(position + 1).is_some_and(|next| std::ptr::eq(next, twin)), "ROW_BASIS_TWIN_ORDER")?;
        }
        crate::section_basis::twin_values(kind, number(&row["value"])?, number(&twin["value"])?, sections)?;
        pairs += 1;
    }
    require(2 * pairs == stress_rows, "ROW_BASIS_TWIN")?;
    crate::connector_evidence::validate(
        &evidence["connector"],
        &evidence["pressure"],
        published,
        all_members.as_ref().unwrap_or(&HashSet::new()),
        &cases.keys().copied().collect(),
        array(&evidence["exact_cases"])?,
        source["status"]["mechanics"] == "MECHANICS_SOLVED",
        contract == PressureContract::PressureV3,
    )?;
    for components in support_components.values() {
        require(
            *components
                == [
                    "Fx",
                    "Fy",
                    "Fz",
                    "Mx",
                    "My",
                    "Mz",
                    "force_magnitude",
                    "moment_magnitude",
                ]
                .into_iter()
                .collect(),
            "SUPPORT_COMPONENT_COVERAGE",
        )?;
    }
    // RT-U4: the published pipe rows by (case, entity), in one pass, with the
    // region binding's predicate (a row whose case basis does not read is no
    // case's; `case_basis_ok` forms no refusal text). No refusal: a row's own
    // checks are the loops above. Each row adds one to one count, so every
    // count, and any sum over distinct keys, is at most `rows.len()`. The keys
    // are (case, member) pairs: a pipe row's case and member resolved above.
    let mut pipe_rows: HashMap<(&str, &str), usize> = HashMap::new();
    for row in rows.values() {
        if let Some(case) = case_basis_ok(row) {
            if pipe_kind(row["kind"].as_str().unwrap_or("")) {
                *pipe_rows.entry((case, row["entity_ref"].as_str().unwrap_or(""))).or_insert(0) += 1;
            }
        }
    }
    let mut regions = HashMap::new();
    let mut owned_members = HashSet::new();
    let mut bound_results = HashSet::new();
    let mut member_pressure: HashMap<(&str, &str), f64> = HashMap::new();
    for region in array(&evidence["pressure"])? {
        let case = text(&region["load_case_id"])?;
        let region_id = text(&region["region_id"])?;
        require(
            regions.insert((case, region_id), region).is_none(),
            "REGION_DUPLICATE",
        )?;
        let exact = cases
            .get(case)
            .ok_or("SOURCE_PHYSICS_REGION_CASE_UNRESOLVED")?;
        let arcs = crate::arc_evidence::members(region, arcs_admitted)?;
        require(
            crate::arc_evidence::region_shape(region, REGION_KEYS, !arcs.is_empty()),
            "REGION_SHAPE",
        )?;
        elongation_included(region)?;
        require(
            region["profile_version"] == contract.version()
                && region["profile_mode"] == contract.mode()
                && region["pressure_basis"] == "internal_differential_zero_external_v1"
                && region["external_pressure_increment_pa"] == 0.0
                && (!arcs.is_empty()
                    || region["approximation"] == "long_straight_annulus_small_strain_v2"
                    || region["approximation"] == crate::connector_evidence::JOINT_APPROXIMATION),
            "REGION_PROFILE",
        )?;
        let p = number(&region["p_pa"])?;
        text(&region["provenance"])?;
        require(
            region["geometry_representation_guard"]
                == json!({"epsilon_multiplier":64,"meaning":"arithmetic_representation_only"}),
            "REPRESENTATION_GUARD",
        )?;
        let members = strings(&region["member_pipe_ids"])?;
        require(
            !members.is_empty() && members.is_subset(&case_members[case]),
            "REGION_MEMBER_COVERAGE",
        )?;
        for member in array(&region["member_pipe_ids"])? {
            let member = text(member)?;
            require(
                owned_members.insert((case, member)),
                "REGION_MEMBER_OVERLAP",
            )?;
        }
        for (field, case_field, extra) in [
            ("geometry", "pipe_sections", "traversal_forward"),
            ("materials", "pipe_materials", "temperature_basis"),
        ] {
            let duplicates = indexed(&region[field], "pipe_id")?;
            let basis = indexed(&exact[case_field], "pipe_id")?;
            require(
                duplicates.keys().copied().collect::<HashSet<_>>() == members,
                "REGION_DUPLICATE_COVERAGE",
            )?;
            for duplicate in array(&region[field])? {
                let member = text(&duplicate["pipe_id"])?;
                // §2.5: an arc's record adds only its end tangents to its case
                // section, which carries the marker.
                let dropped: Vec<&str> = if field == "geometry" && arcs.contains(member) {
                    [extra].into_iter().chain(crate::arc_evidence::REGION_GEOMETRY_KEYS).collect()
                } else {
                    vec![extra]
                };
                require(
                    if resolved && field == "materials" {
                        MATERIAL_KEYS.iter().all(|key| duplicate[*key] == basis[member][*key])
                    } else { without_all(duplicate, &dropped) == *basis[member] },
                    "REGION_DUPLICATE_CONTRADICTION",
                )?;
                if field == "geometry" {
                    require(duplicate[extra].is_boolean(), "TRAVERSAL_FLAG")?;
                } else if resolved {
                    require(duplicate[extra] == crate::load_reference::REGION_TEMPERATURE_BASIS, "TEMPERATURE_CASE_BINDING")?;
                } else {
                    temperature(
                        &duplicate[extra],
                        text(&exact["material_basis"])?,
                        text(&duplicate["material_id"])?,
                    )?;
                }
            }
        }
        let applied = indexed(&region["applied_loads"], "pipe_id")?;
        require(
            applied.keys().copied().collect::<HashSet<_>>() == members,
            "APPLIED_MEMBER_COVERAGE",
        )?;
        for item in array(&region["applied_loads"])? {
            // An arc member's record is the bend term's (checked below).
            if arcs.contains(text(&item["pipe_id"])?) {
                continue;
            }
            require(
                keys(
                    item,
                    &[
                        "pipe_id",
                        "eigenload_pair_local_n",
                        "mathematical_cap_pair_local_n",
                        "local_x_global",
                        "thermal_included",
                    ],
                ),
                "APPLIED_SHAPE",
            )?;
            vector(&item["eigenload_pair_local_n"], 2)?;
            vector(&item["mathematical_cap_pair_local_n"], 2)?;
            vector(&item["local_x_global"], 3)?;
            require(item["thermal_included"] == false, "APPLIED_THERMAL_FLAG")?;
        }
        let terminals = array(&region["terminals"])?;
        require(
            terminals.len() == 2 && terminals[0]["node_ref"] != terminals[1]["node_ref"],
            "TERMINAL_COVERAGE",
        )?;
        for terminal in terminals {
            require(
                keys(
                    terminal,
                    &[
                        "node_ref",
                        "closure_transfer",
                        "provenance",
                        "closure_pressure_load_global_n",
                        "pipe_cap_transfer_global_n",
                        "remote_closure_support_reaction_global_n",
                        "remote_closure_excluded_from_pipe_solve",
                    ],
                ),
                "TERMINAL_SHAPE",
            )?;
            text(&terminal["node_ref"])?;
            text(&terminal["provenance"])?;
            vector(&terminal["closure_pressure_load_global_n"], 3)?;
            vector(&terminal["pipe_cap_transfer_global_n"], 3)?;
            match terminal["closure_transfer"].as_str() {
                Some("transfers_to_wall") => require(
                    terminal["remote_closure_excluded_from_pipe_solve"] == false
                        && terminal["remote_closure_support_reaction_global_n"].is_null()
                        && terminal["pipe_cap_transfer_global_n"]
                            == terminal["closure_pressure_load_global_n"],
                    "TERMINAL_TRANSFER",
                )?,
                Some("separately_supported_or_compensated") => {
                    require(
                        terminal["remote_closure_excluded_from_pipe_solve"] == true
                            && array(&terminal["pipe_cap_transfer_global_n"])?
                                .iter()
                                .all(|v| v.as_f64() == Some(0.0)),
                        "TERMINAL_TRANSFER",
                    )?;
                    vector(&terminal["remote_closure_support_reaction_global_n"], 3)?;
                    for (reaction, closure) in
                        array(&terminal["remote_closure_support_reaction_global_n"])?
                            .iter()
                            .zip(array(&terminal["closure_pressure_load_global_n"])?)
                    {
                        require(
                            number(reaction)? == -number(closure)?,
                            "TERMINAL_REMOTE_REACTION",
                        )?;
                    }
                }
                _ => return Err("SOURCE_PHYSICS_TERMINAL_CLOSURE".into()),
            }
        }
        if !arcs.is_empty() {
            crate::arc_evidence::region(region, &arcs, p)?;
        }
        // The region's ids are exactly the published pipe rows of its case and
        // members: each id names such a row (so `actual` is a subset of them;
        // both are sets), and there are as many ids as such rows (each row
        // counted once above, under its one (case, entity)).
        let actual = strings(&region["result_ids"])?;
        let bound = actual.iter().all(|id| {
            rows.get(id).is_some_and(|row| {
                case_basis(row).ok() == Some(case)
                    && members.contains(row["entity_ref"].as_str().unwrap_or(""))
                    && pipe_kind(row["kind"].as_str().unwrap_or(""))
            })
        });
        let expected = members.iter().try_fold(0usize, |n, member| {
            n.checked_add(pipe_rows.get(&(case, *member)).copied().unwrap_or(0))
        });
        require(bound && expected == Some(actual.len()), "REGION_RESULT_BINDING")?;
        for id in array(&region["result_ids"])? {
            require(bound_results.insert(text(id)?), "REGION_RESULT_DUPLICATE")?;
        }
        for member in array(&region["member_pipe_ids"])? {
            let member = text(member)?;
            // T4-U6 (§2.1): a stress slot is published on both bases; a force
            // slot once.
            let covered = |kind: &str, component: &str, station: &str| {
                if crate::section_basis::is_stress_kind(kind) {
                    crate::section_basis::BASES
                        .iter()
                        .all(|basis| slots.contains(&(case, member, kind, component, station, *basis)))
                } else {
                    slots.contains(&(case, member, kind, component, station, ""))
                }
            };
            member_pressure.insert((case, member), p);
            if arcs.contains(member) {
                for (kind, component, stations) in crate::arc_evidence::ROWS {
                    for station in stations {
                        require(covered(kind, component, station), "PRESSURE_ROW_COVERAGE")?;
                    }
                }
                continue;
            }
            for (kind, components) in [
                (
                    "pipe_wall_endpoint_action_v2",
                    &["wall_axial_end_action"][..],
                ),
                ("pipe_wall_axial_force_v2", &["wall_axial_force"][..]),
                (
                    "pipe_effective_axial_force_v2",
                    &["effective_axial_force"][..],
                ),
                (
                    "pipe_axial_membrane_stress_v2",
                    &["axial_membrane_stress"][..],
                ),
                (
                    "pipe_lame_radial_stress_v2",
                    &["lame_inner_radial_stress", "lame_outer_radial_stress"][..],
                ),
                (
                    "pipe_lame_hoop_stress_v2",
                    &["lame_inner_hoop_stress", "lame_outer_hoop_stress"][..],
                ),
            ] {
                let stations = if kind == "pipe_wall_endpoint_action_v2" {
                    &STATIONS[..2]
                } else {
                    STATIONS
                };
                for component in components {
                    for station in stations {
                        require(covered(kind, component, station), "PRESSURE_ROW_COVERAGE")?;
                    }
                }
            }
        }
    }
    // RT-L2 (DEL-04-07): the published elongation statement is the one the regions call for.
    elongation_statement(&source["formulation_basis"], regions.values().copied())?;
    // T4-U6 (§2.1): each straight member's Lame rows on each basis against that
    // basis's own annulus and its region's pressure.
    for ((case, member, _, basis), values) in &lame {
        let p = *member_pressure
            .get(&(*case, *member))
            .ok_or("SOURCE_PHYSICS_PRESSURE_ROW_UNBOUND")?;
        crate::section_basis::lame_station(values, case_sections[&(*case, *member)].basis(basis), p)?;
    }
    for row in array(&source["results"])? {
        let id = text(&row["id"])?;
        if pressure_kind(row["kind"].as_str().unwrap_or("")) {
            require(bound_results.contains(id), "PRESSURE_ROW_UNBOUND")?;
        }
    }
    // T4-U4b (§5.1; S4 round 2): the station checks run on the pressure-source-1
    // composite too (straight members only: σ±, τ from the case's ν and basis
    // sections, and station × basis coverage), for exact-recovered and
    // ordinary-method cases alike.
    u4b_cases(source, evidence, &rows, &case_sections, &marked_arcs, &arc_extrema, composite)?;
    for case in array(&evidence["exact_cases"])? {
        assembly(
            &case["pressure_rhs_assembly"],
            text(&case["load_case_id"])?,
            &regions,
            contract,
            &evidence["connector"],
        )?;
    }
    cap_remainder_warnings(source)?;
    // W-7: one global end row per member, end and component; none on a composite.
    // Checked after the published rows' own coverage, so a missing local or wall
    // end row is refused by that coverage, not by the global row derived from it.
    if !composite {
        crate::global_end_evidence::coverage(published)?;
    }
    // T4-U6 (D-5, §2.2): no governing basis; one headline per basis.
    // W-15 slice d: the headlines range over the non-body members.
    let maxima: Vec<&Value> = array(&source["results"])?
        .iter()
        .filter(|r| r["kind"] == "pipe_elastic_normal_stress_maximum_v2"
            && !bodies.contains_key(r["entity_ref"].as_str().unwrap_or_default()))
        .collect();
    for basis in crate::section_basis::BASES {
        crate::component_body::headline_not_body(&source["summary"][format!("max_open_formula_stress_{basis}")], &bodies)?;
    }
    crate::section_basis::headlines(&source["summary"], &rows, &maxima, coverage_complete)
}

/// T4-U4b (§5.1) on pressure-2: each member's σ±, τ (bit for bit with the
/// case's ν and basis sections), hoop and radial rows (bit-equal from the
/// region's p and R); each arc maximum's record with its station cover; the
/// directional records and rows.
fn u4b_cases(
    source: &Value,
    evidence: &Value,
    rows: &HashMap<&str, &Value>,
    case_sections: &HashMap<(&str, &str), crate::section_basis::Sections>,
    marked_arcs: &HashSet<&str>,
    arc_extrema: &[(&str, &str, &str, &Value, &Value)],
    composite: bool,
) -> Check {
    use crate::u4b_evidence as u;
    let route = u::Route::Exact;
    let results = array(&source["results"])?;
    let index = u::Index::new(results, route)?;
    let diagnostics = array(&source["diagnostics"])?;
    // S4 round 3: a pressure-source-1 composite's materials require -1 < ν < 1/2
    // (`material_in`), so `TRANSVERSE_SHEAR_POISSON_OUT_OF_DOMAIN` can never
    // name one of its members: on the composite the warning is refused by name
    // and exempts nothing, so every member's τ coverage is checked.
    if composite {
        require(!diagnostics.iter().any(|d| d["code"] == u::POISSON_OUT_OF_DOMAIN), "POISSON_DOMAIN_WARNING")?;
    }
    let mut covers: HashMap<(&str, &str, String), Vec<f64>> = HashMap::new();
    // Review item 3: the exact route admits only -1 < nu < 1/2 (the validated
    // homogeneous_isotropic_E_nu_v1 pair), so no member is exempt from τ
    // coverage and the warning is refused on ordinary pressure-2 too (the
    // composite has refused it by its own name above); every basis forms its c_b.
    require(!diagnostics.iter().any(|d| d["code"] == u::POISSON_OUT_OF_DOMAIN), "SHEAR_POISSON_EXEMPTION")?;
    for case in array(&evidence["exact_cases"])? {
        let case_id = text(&case["load_case_id"])?;
        let materials = indexed(&case["pipe_materials"], "pipe_id")?;
        // The case's pressurized arcs: (p, R) from their region.
        let mut pressurized: HashMap<&str, (f64, f64)> = HashMap::new();
        for region in array(&evidence["pressure"])?.iter().filter(|r| r["load_case_id"] == case_id) {
            let p = number(&region["p_pa"])?;
            for g in array(&region["geometry"])? {
                if g.get("bend_radius_m").is_some() {
                    pressurized.insert(text(&g["pipe_id"])?, (p, number(&g["bend_radius_m"])?));
                }
            }
        }
        for s in array(&case["pipe_sections"])? {
            let pipe = text(&s["pipe_id"])?;
            let sections = &case_sections[&(case_id, pipe)];
            let nu = number(&materials[pipe]["nu"])?;
            let arc = marked_arcs.contains(pipe);
            let bases = crate::section_basis::BASES.to_vec();
            let facts = u::MemberFacts {
                case: case_id,
                pipe,
                shear_factors: bases.iter().map(|b| {
                    let a = sections.basis(b);
                    (*b, u::shear_factor(nu, sections.ro, a.ri, a.second_moment))
                }).collect(),
                poisson_out_of_domain: false,
                toroidal: match pressurized.get(pipe) {
                    Some(&(p, r)) if arc => bases.iter().map(|b| {
                        let a = sections.basis(b);
                        (*b, (p, a.ri, a.wall, sections.ro, r))
                    }).collect(),
                    _ => Vec::new(),
                },
                bases,
            };
            // §2.5: a pressurized arc with R not above r_o carries the named
            // warning (its hoop and radial rows are absent, checked below).
            if let (Some(&(_, r)), true) = (pressurized.get(pipe), arc) {
                if !(r > sections.ro) {
                    require(diagnostics.iter().any(|d| d["code"] == u::TOROIDAL_DOMAIN && d["affected_refs"][0] == case_id && d["affected_refs"][1] == pipe), "TOROIDAL_DOMAIN_WARNING")?;
                }
            }
            require(facts.shear_factors.iter().all(|(_, factor)| factor.is_some()), "SHEAR_POISSON_DOMAIN")?;
            for (basis, cover) in u::member_stations(&index, route, &facts)? {
                covers.insert((case_id, pipe, basis), cover);
            }
        }
        // Directional records: every directional row bound, by key set.
        let records = case.get("intensified_measures").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let mut bound = u::directional_records(route, case_id, records, rows, &index, marked_arcs, true)?;
        // RT-A3 increment 1: the branch records, by their own key set.
        bound.extend(u::branch_records(case_id, records, rows, &index)?);
        require(bound.len() == records.len(), "INTENSIFIED_SHAPE")?;
        for row in results.iter().filter(|r| r["basis_ref"]["ref_id"] == case_id) {
            if matches!(row["kind"].as_str(), Some(u::DIRECTIONAL | u::DIRECTIONAL_MAX | u::BRANCH)) {
                require(bound.contains(text(&row["id"])?), "INTENSIFIED_ROW_UNBOUND")?;
            }
        }
    }
    for &(case, pipe, basis, record, row) in arc_extrema {
        require(row["metadata"]["sign_convention"] == u::ARC_MAXIMUM_SIGN, "ROW_SEMANTICS")?;
        let cover = covers.get(&(case, pipe, basis.to_string())).map(Vec::as_slice).unwrap_or(&[]);
        u::maximum_record(route, record, row, u::ARC_APPROXIMATION, cover)?;
    }
    Ok(())
}

fn assembly(
    v: &Value,
    case: &str,
    regions: &HashMap<(&str, &str), &Value>,
    contract: PressureContract,
    connectors: &Value,
) -> Check {
    // RT-L2: a case with pressure regions states its setting on its assembly too,
    // equal to its regions'; a pressure-free case's assembly carries none.
    let elongation = case_elongation(regions, case)?;
    let mut shape = vec![
        "method",
        "load_case_id",
        "node_order",
        "dof_order",
        "dof_units",
        "assembled_pressure_rhs_global",
        "groups",
        "rounded_cap_rhs_global",
        "rounded_poisson_rhs_global",
        "rounded_cap_and_eigen_ledgers_are_observational",
        "cancellation_screen",
        "screen_limit",
        "screen_roundoff_multiplier",
        "screen_is_not_numerical_qualification",
    ];
    if elongation.is_some() {
        shape.push("pressure_elongation");
    }
    // DEL-04-07: a case admitted by the cancellation-screen exception carries its record.
    let exception = v.get("cancellation_screen_exception");
    if exception.is_some() {
        shape.push("cancellation_screen_exception");
    }
    require(keys(v, &shape), "RHS_SHAPE")?;
    if let Some(included) = elongation {
        require(
            v["pressure_elongation"] == elongation_token(included),
            "PRESSURE_ELONGATION_CASE_MISMATCH",
        )?;
    }
    require(
        v["method"] == "source_factor_grouped_pressure_rhs_v1"
            && v["load_case_id"] == case
            && v["dof_order"] == json!(["Fx", "Fy", "Fz", "Mx", "My", "Mz"])
            && v["dof_units"] == json!(["N", "N", "N", "N*m", "N*m", "N*m"])
            && v["rounded_cap_and_eigen_ledgers_are_observational"] == true
            && v["screen_is_not_numerical_qualification"] == true
            && v["screen_limit"] == 1e-9
            && v["screen_roundoff_multiplier"] == 32,
        "RHS_METHOD",
    )?;
    let nodes = strings(&v["node_order"])?;
    require(!nodes.is_empty(), "RHS_NODES")?;
    for key in [
        "assembled_pressure_rhs_global",
        "rounded_cap_rhs_global",
        "rounded_poisson_rhs_global",
    ] {
        vector(&v[key], nodes.len() * 6)?;
    }
    // The original screen within its limit is the original assurance, and no
    // exception record stands beside it. A screen over its limit, or not
    // finite (published as null), stands only with the exception's record,
    // which is recomputed from the published groups below.
    let screen = &v["cancellation_screen"];
    let passing = screen.as_f64().is_some_and(|s| (0.0..=1e-9).contains(&s));
    match exception {
        None => require(passing, "RHS_SCREEN")?,
        Some(record) => {
            require(!passing, "RHS_SCREEN_EXCEPTION_BESIDE_PASSING_SCREEN")?;
            require(screen.is_null() || screen.as_f64().is_some_and(|s| s.is_finite() && s > 1e-9), "RHS_SCREEN")?;
            require(
                keys(record, &EXCEPTION_RECORD_KEYS)
                    && record["basis"] == CANCELLATION_EXCEPTION_BASIS,
                "RHS_SCREEN_EXCEPTION",
            )?;
        }
    }
    for values in [
        "assembled_pressure_rhs_global",
        "rounded_cap_rhs_global",
        "rounded_poisson_rhs_global",
    ] {
        for (i, n) in array(&v[values])?.iter().enumerate() {
            if i % 6 >= 3 {
                require(number(n)? == 0.0, "RHS_PRESSURE_MOMENT")?;
            }
        }
    }
    let mut groups = HashSet::new();
    let mut joint_face_sources = HashSet::new();
    for group in array(&v["groups"])? {
        let joint = group.get("effective_area_bits").is_some();
        if joint {
            require(contract == PressureContract::PressureV3 && keys(group, &["node_ref","component","pressure_bits","effective_area_bits","direction_component_magnitude","coefficient_sum","assembled_force_n","terms"]), "RHS_GROUP_SHAPE")?;
            let node = text(&group["node_ref"])?;
            let axis = match group["component"].as_str() { Some("Fx")=>0, Some("Fy")=>1, Some("Fz")=>2, _=>return Err("SOURCE_PHYSICS_RHS_GROUP_NODE".into()) };
            require(nodes.contains(node), "RHS_GROUP_NODE")?;
            let magnitude = number(&group["direction_component_magnitude"])?;
            // An authored connector axis may carry a component just above 1
            // (FK's orthonormality guard admits it), so the magnitude is bound
            // exactly to the axis below (`RHS_JOINT_DIRECTION`), not to 1.
            require(magnitude > 0.0, "RHS_DIRECTION")?;
            let area_bits = text(&group["effective_area_bits"])?;
            let pressure_bits = text(&group["pressure_bits"])?;
            require([area_bits,pressure_bits].iter().all(|bits| bits.len()==16 && u64::from_str_radix(bits,16).is_ok_and(|bits| f64::from_bits(bits).is_finite())), "RHS_SOURCE_BITS")?;
            require(groups.insert((node,text(&group["component"])?,pressure_bits,area_bits,"joint",magnitude.to_bits())), "RHS_GROUP_DUPLICATE")?;
            let terms = array(&group["terms"])?;
            require(!terms.is_empty(), "RHS_GROUP_TERMS")?;
            let mut coefficient_sum = 0.0;
            let mut joint_sources = HashSet::new();
            for term in terms {
                require(keys(term,&["coefficient","region_id","connector_id","kind"]) && term["kind"] == "joint_effective_area", "RHS_TERM_SHAPE")?;
                let id = text(&term["connector_id"])?;
                require(joint_sources.insert((text(&term["region_id"])?,id,node,axis)), "RHS_JOINT_SOURCE_DUPLICATE")?;
                let region = regions.get(&(case,text(&term["region_id"])?)).ok_or("SOURCE_PHYSICS_RHS_REGION_UNRESOLVED")?;
                let record = array(connectors)?.iter().find(|record| record["component_id"]==id).ok_or("SOURCE_PHYSICS_RHS_JOINT_UNRESOLVED")?;
                require(region["member_connector_ids"].as_array().is_some_and(|ids| ids.iter().any(|entry|entry==id)) && record["pressure_model"]=="constant_effective_area_reference_v1", "RHS_JOINT_BINDING")?;
                let p = number(&region["p_pa"])?;
                let ae = number(&record["effective_area_m2"])?;
                require(u64::from_str_radix(area_bits,16).ok()==Some(ae.to_bits()) && u64::from_str_radix(pressure_bits,16).ok()==Some(p.to_bits()), "RHS_JOINT_OPERANDS")?;
                let direction = number(&record["connector_axes_global"][axis][0])?;
                let end_sign = if record["node_i"]==node {-1.0} else if record["node_j"]==node {1.0} else {return Err("SOURCE_PHYSICS_RHS_JOINT_NODE".into())};
                let coefficient = number(&term["coefficient"])?;
                require(direction.abs()==magnitude && coefficient==end_sign*if direction.is_sign_negative(){-1.0}else{1.0}, "RHS_JOINT_DIRECTION")?;
                coefficient_sum += coefficient;
            }
            require(number(&group["coefficient_sum"])?==coefficient_sum, "RHS_JOINT_COEFFICIENT")?;
            // A joint face cannot meet another connector (§1); therefore a
            // joint-area group at a node has exactly one original source.
            require(terms.len()==1, "RHS_JOINT_SOURCE_CARDINALITY")?;
            let p = f64::from_bits(u64::from_str_radix(pressure_bits,16).unwrap());
            let ae = f64::from_bits(u64::from_str_radix(area_bits,16).unwrap());
            let expected = p*ae*magnitude*coefficient_sum;
            require(expected.is_finite() && (number(&group["assembled_force_n"])?-expected).abs() <= 64.0*f64::EPSILON*expected.abs()+f64::from_bits(1), "RHS_JOINT_VALUE")?;
            continue;
        }
        require(
            keys(
                group,
                &[
                    "node_ref",
                    "component",
                    "pressure_bits",
                    "source_inner_radius_hi_bits",
                    "source_inner_radius_lo_bits",
                    "direction_component_magnitude",
                    "coefficient_sum",
                    "assembled_force_n",
                    "terms",
                ],
            ),
            "RHS_GROUP_SHAPE",
        )?;
        require(
            nodes.contains(text(&group["node_ref"])?)
                && matches!(group["component"].as_str(), Some("Fx" | "Fy" | "Fz")),
            "RHS_GROUP_NODE",
        )?;
        for k in [
            "pressure_bits",
            "source_inner_radius_hi_bits",
            "source_inner_radius_lo_bits",
        ] {
            let s = text(&group[k])?;
            require(
                s.len() == 16
                    && u64::from_str_radix(s, 16)
                        .is_ok_and(|bits| f64::from_bits(bits).is_finite()),
                "RHS_SOURCE_BITS",
            )?;
        }
        let magnitude = number(&group["direction_component_magnitude"])?;
        // DEL-04-07 Work `pressure-contract.md`, "Direction magnitudes of arc
        // tangents". A straight member's direction is its frame axis, the chord
        // scaled by a rounded reciprocal of a norm that dominates every
        // component, so it is at most 1. A realized arc's end tangent is formed
        // as c*d + s*n without renormalizing, and a component can round above 1;
        // a term on a realized arc of its region is therefore bound exactly to
        // the component, on the group's axis, of one of that arc's published
        // end tangents (`arc_end_tangents_global`), and a group with no arc term
        // keeps the bound 1.
        let axis = match group["component"].as_str() { Some("Fx") => 0, Some("Fy") => 1, _ => 2 };
        let mut on_arc = false;
        for term in array(&group["terms"])? {
            let (Some(region_id), Some(pipe)) = (term["region_id"].as_str(), term["pipe_id"].as_str()) else { continue };
            let Some(region) = regions.get(&(case, region_id)) else { continue };
            if !crate::arc_evidence::members(region, true).is_ok_and(|arcs| arcs.contains(pipe)) {
                continue;
            }
            on_arc = true;
            let tangents = array(&region["geometry"])?.iter().find(|g| g["pipe_id"] == pipe)
                .and_then(|g| g["arc_end_tangents_global"].as_array()).ok_or("SOURCE_PHYSICS_RHS_DIRECTION")?;
            require(tangents.iter().any(|t| t[axis].as_f64().is_some_and(|c| c.abs().to_bits() == magnitude.to_bits())), "RHS_DIRECTION")?;
        }
        require(magnitude > 0.0 && (on_arc || magnitude <= 1.0), "RHS_DIRECTION")?;
        number(&group["coefficient_sum"])?;
        number(&group["assembled_force_n"])?;
        require(
            groups.insert((
                text(&group["node_ref"])?,
                text(&group["component"])?,
                text(&group["pressure_bits"])?,
                text(&group["source_inner_radius_hi_bits"])?,
                text(&group["source_inner_radius_lo_bits"])?,
                magnitude.to_bits(),
            )),
            "RHS_GROUP_DUPLICATE",
        )?;
        require(!array(&group["terms"])?.is_empty(), "RHS_GROUP_TERMS")?;
        for term in array(&group["terms"])? {
            require(
                keys(term, &["coefficient", "region_id", "pipe_id", "kind"]),
                "RHS_TERM_SHAPE",
            )?;
            let region = regions
                .get(&(case, text(&term["region_id"])?))
                .ok_or("SOURCE_PHYSICS_RHS_REGION_UNRESOLVED")?;
            let pipe = text(&term["pipe_id"])?;
            require(
                strings(&region["member_pipe_ids"])?.contains(pipe),
                "RHS_MEMBER_UNRESOLVED",
            )?;
            let coefficient = number(&term["coefficient"])?;
            let geometries = indexed(&region["geometry"], "pipe_id")?;
            let geometry = geometries[pipe];
            // T4-U6 (D-5): the pressure load path is on the pressure bore, the
            // reduced wall's inner radius (`source_bore_key`).
            let a = number(&geometry["outside_diameter_m"])? * 0.5;
            let b = number(&geometry["reduced_section"]["wall_m"])?;
            let hi = a - b;
            let b_virtual = a - hi;
            let a_virtual = hi + b_virtual;
            let lo = (a - a_virtual) + (b_virtual - b);
            require(
                u64::from_str_radix(text(&group["source_inner_radius_hi_bits"])?, 16).ok()
                    == Some(hi.to_bits())
                    && u64::from_str_radix(text(&group["source_inner_radius_lo_bits"])?, 16).ok()
                        == Some(if lo == 0.0 { 0 } else { lo.to_bits() }),
                "RHS_GEOMETRY_BINDING",
            )?;
            let p = number(&region["p_pa"])?;
            require(
                u64::from_str_radix(text(&group["pressure_bits"])?, 16).ok() == Some(p.to_bits()),
                "RHS_PRESSURE_BINDING",
            )?;
            // T4-U2: the bend and junction terms of a realized arc (v3 only).
            if contract == PressureContract::PressureV3 {
                let arcs = crate::arc_evidence::members(region, true)?;
                if let Some(check) = crate::arc_evidence::rhs_term(
                    term["kind"].as_str().unwrap_or_default(),
                    pipe,
                    coefficient,
                    region,
                    &arcs,
                ) {
                    check?;
                    continue;
                }
            }
            match term["kind"].as_str() {
                Some("terminal_cap" | "joint_face_cap") => {
                    require(coefficient.abs() == 1.0, "RHS_CAP_COEFFICIENT")?;
                    if term["kind"] == "joint_face_cap" {
                        let node=text(&group["node_ref"])?;
                        require(joint_face_sources.insert((text(&term["region_id"])?,pipe,node,text(&group["component"])?)), "RHS_JOINT_FACE_DUPLICATE")?;
                        let edge=array(&region["joint_edges"])?.iter().find(|edge| (edge["face_i_pipe_id"]==pipe && edge["node_i_ref"]==node) || (edge["face_j_pipe_id"]==pipe && edge["node_j_ref"]==node)).ok_or("SOURCE_PHYSICS_RHS_JOINT_FACE_BINDING")?;
                        let record=array(connectors)?.iter().find(|record|record["component_id"]==edge["connector_id"]).ok_or("SOURCE_PHYSICS_RHS_JOINT_FACE_BINDING")?;
                        let axis=match group["component"].as_str(){Some("Fx")=>0,Some("Fy")=>1,_=>2};
                        let expected=number(&record["connector_axes_global"][axis][0])?*if edge["node_i_ref"]==node{1.0}else{-1.0};
                        require(contract==PressureContract::PressureV3 && (coefficient*magnitude-expected).abs() <= 64.0*f64::EPSILON, "RHS_JOINT_FACE_DIRECTION")?;
                    }
                },
                Some("poisson_eigen") => {
                    // RT-L2: κ = 2ν when the case includes pressure elongation, else 1.
                    let materials = indexed(&region["materials"], "pipe_id")?;
                    let two_nu = (2.0 * number(&materials[pipe]["nu"])?).abs();
                    let (expected, other) = if elongation_included(region)? { (two_nu, 1.0) } else { (1.0, two_nu) };
                    if coefficient.abs() != expected {
                        require(coefficient.abs() != other, "PRESSURE_ELONGATION_COEFFICIENT_MISMATCH")?;
                        return Err("SOURCE_PHYSICS_RHS_EIGEN_COEFFICIENT".into());
                    }
                }
                _ => return Err("SOURCE_PHYSICS_RHS_TERM_KIND".into()),
            }
        }
        if exception.is_some() {
            bore_group_value(group, number(&group["direction_component_magnitude"])?)?;
        }
    }
    if let Some(record) = exception {
        assembled_is_group_sum(v)?;
        exception_consistency(v, case, regions, elongation, &nodes, record)?;
    }
    Ok(())
}

/// DEL-04-07, on a case that publishes the cancellation-screen exception
/// (the path without it is unchanged; see `assembled_is_group_sum`): a bore
/// group's published value is the re-formation of the
/// operands it publishes, as the producer forms it (`pressure_group_value`):
/// p·(π·r·r)·c·d, each product rounded, with p and r the group's pressure and
/// bore-radius bits, c its coefficient sum (itself the correctly rounded exact
/// sum of its terms' coefficients) and d its direction magnitude. The
/// producer's intermediates carry an unbounded exponent, so a subnormal value
/// may differ from this binary64 chain by one subnormal step.
fn bore_group_value(group: &Value, magnitude: f64) -> Check {
    use crate::connector_evidence::ExactSum;
    let mut coefficients = ExactSum::default();
    for term in array(&group["terms"])? {
        coefficients.add(number(&term["coefficient"])?);
    }
    let coefficient = number(&group["coefficient_sum"])?;
    require(coefficients.round() == Some(coefficient), "RHS_GROUP_COEFFICIENT")?;
    let bits = |key: &str| -> Result<f64, String> {
        Ok(f64::from_bits(u64::from_str_radix(text(&group[key])?, 16).map_err(|_| "SOURCE_PHYSICS_RHS_SOURCE_BITS")?))
    };
    let (p, r) = (bits("pressure_bits")?, bits("source_inner_radius_hi_bits")?);
    let expected = p * (std::f64::consts::PI * r * r) * coefficient * magnitude;
    let value = number(&group["assembled_force_n"])?;
    let exact = expected == 0.0 || expected.is_normal();
    require(expected.is_finite() && if exact { value == expected } else { (value - expected).abs() <= f64::from_bits(2) }, "RHS_GROUP_VALUE")
}

/// DEL-04-07, on a case that publishes the cancellation-screen exception:
/// the published translational pressure load is the sum of the published
/// groups, degree of freedom by degree of freedom: each entry is the correctly
/// rounded exact sum of the values of the groups at it (0 where none is
/// published; a group whose binary64 direction folds to zero adds exactly zero
/// and is not published), so the exception is not read from a vector that its
/// groups do not bear out. A case whose original screen passes is read as
/// before: its vector and group values are taken from the producer, because
/// binding them would refuse documents the readers accept today (the
/// hand-formed not-included corpora of the pressure-elongation reader tests,
/// whose coefficients are re-stamped without their group values).
fn assembled_is_group_sum(v: &Value) -> Check {
    use crate::connector_evidence::ExactSum;
    let order = array(&v["node_order"])?.iter().map(text).collect::<Result<Vec<_>, _>>()?;
    let assembled = array(&v["assembled_pressure_rhs_global"])?.iter().map(number).collect::<Result<Vec<_>, _>>()?;
    let mut sums: HashMap<usize, ExactSum> = HashMap::new();
    for group in array(&v["groups"])? {
        sums.entry(group_dof(group, &order)?.0).or_default().add(number(&group["assembled_force_n"])?);
    }
    for (dof, value) in assembled.iter().enumerate().filter(|(dof, _)| dof % 6 < 3) {
        let expected = match sums.remove(&dof) { Some(sum) => sum.round().ok_or("SOURCE_PHYSICS_RHS_ASSEMBLED_SUM")?, None => 0.0 };
        require(*value == expected, "RHS_ASSEMBLED_SUM")?;
    }
    Ok(())
}

/// The fixed token of the cancellation-screen exception's family
/// (DEL-04-07; product physics `CANCELLATION_EXCEPTION_BASIS`).
pub(crate) const CANCELLATION_EXCEPTION_BASIS: &str = "straight_region_interior_cap_pairs_cap_remainder_retained";
/// DEL-04-07: the warning every case admitted under the cancellation-screen
/// exception carries (product physics `CAP_REMAINDER_WARNING_CODE`).
pub const CAP_REMAINDER_WARNING_CODE: &str = "PRESSURE_REGION_CAP_REMAINDER_RETAINED";
/// Its fixed opening, its first four sentences (product physics
/// `CAP_REMAINDER_WARNING_MESSAGE`); the whole message is
/// [`cap_remainder_warning_message`].
pub const CAP_REMAINDER_WARNING_MESSAGE: &str = "At interior nodes of this case's pressure regions the cap loads of adjacent members are formed separately and need not cancel exactly in this model. The remainder comes from small differences in bore or alignment within each region's representation limits, from the rounding of each member's direction and bore area, or both. The solver retains it as a pressure load. The exception to the pressure cancellation screen that admitted this case does not establish that its effect is negligible; the case's numerical standing concerns the recorded geometry as computed, not an idealised region in which those loads cancel.";

/// DEL-04-07, the warning's last sentence up to the force: the case and the
/// record's node by their ids (the node at which the retained remainder is
/// largest relative to the pressure force on the bore). The readers re-form
/// this from the document and compare it exactly.
fn cap_remainder_warning_head(case: &str, node: &str) -> String {
    format!("{CAP_REMAINDER_WARNING_MESSAGE} In case {case}, the retained remainder is largest relative to the pressure force on the bore at node {node}, where it is ")
}
/// The warning's fixed text after the force: its unit and that it is not a
/// bound on the resulting displacement.
pub const CAP_REMAINDER_WARNING_TAIL: &str = " N; that force is not a bound on the resulting displacement.";

/// DEL-04-07, the warning's whole message as the producer forms it (product
/// physics `cap_remainder_warning_message`): [`CAP_REMAINDER_WARNING_MESSAGE`]
/// and one sentence naming the case and the record's node by their ids and
/// stating the record's `remainder_force_n` there in newtons, written by
/// Rust's `{:e}`, and that it is not a bound on the resulting displacement.
/// The reader does not compare against this text; it reads the force
/// ([`cap_remainder_warning_states`]). This former is for expectations built
/// elsewhere (the report and desktop tests).
pub fn cap_remainder_warning_message(case: &str, node: &str, force: f64) -> String {
    format!("{}{force:e}{CAP_REMAINDER_WARNING_TAIL}", cap_remainder_warning_head(case, node))
}

/// DEL-04-07: whether `message` is the warning for the case `case`, the
/// record's node `node` and its force `force`. Everything but the force's
/// text is bound exactly: the message must be the head re-formed from the
/// document ([`cap_remainder_warning_head`]), then the force's text, then
/// [`CAP_REMAINDER_WARNING_TAIL`]. The force's text is located by position,
/// after that exact head and before that exact tail, never by searching for
/// a phrase, so a case or node id containing the delimiting words cannot
/// move it. The number shown must read back exactly to the recorded force;
/// only its spelling may vary ([`cap_remainder_force_reads_back`]).
pub fn cap_remainder_warning_states(message: &str, case: &str, node: &str, force: f64) -> bool {
    message
        .strip_prefix(cap_remainder_warning_head(case, node).as_str())
        .and_then(|rest| rest.strip_suffix(CAP_REMAINDER_WARNING_TAIL))
        .is_some_and(|text| cap_remainder_force_reads_back(text, force))
}

/// DEL-04-07: whether `text`, the warning's force, is in the admitted shape
/// and reads back exactly to the recorded `force`. The shape, checked before
/// parsing, is the one the producer's `{:e}` writes: one digit; optionally a
/// point followed by one to sixteen digits; `e`; an exponent with an optional
/// minus sign, no plus sign and no leading zeros (`0e0`, `5e-324`,
/// `2.9802322387695313e-8`). There is no trailing-zero rule and no
/// shortest-digits rule: every spelling in that shape that reads back to the
/// recorded value is accepted, and more than two spellings may satisfy it (at
/// a value halfway between two shortest decimal candidates, such as 2^-25,
/// both candidates do, and so do longer spellings). The text is then parsed by
/// Rust's correctly rounded decimal-to-binary conversion (`str::parse::<f64>`)
/// and the result must equal the record's value bit for bit. A spelling
/// outside binary64 is refused: one that overflows parses to infinity, and
/// one whose digits are not all zero but underflow parses to zero; neither is
/// accepted. Negative zero cannot be written in the shape (no sign before the
/// digit).
fn cap_remainder_force_reads_back(text: &str, force: f64) -> bool {
    let Some((mantissa, exponent)) = text.split_once('e') else { return false };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let mantissa_shape = match mantissa.split_once('.') {
        None => mantissa.len() == 1 && digits(mantissa),
        Some((whole, fraction)) => whole.len() == 1 && digits(whole) && (1..=16).contains(&fraction.len()) && digits(fraction),
    };
    let magnitude = exponent.strip_prefix('-').unwrap_or(exponent);
    let exponent_shape = exponent == "0" || (digits(magnitude) && !magnitude.starts_with('0'));
    if !(mantissa_shape && exponent_shape) {
        return false;
    }
    let Ok(value) = text.parse::<f64>() else { return false };
    let written_zero = mantissa.bytes().all(|byte| byte == b'0' || byte == b'.');
    value.is_finite() && (value != 0.0 || written_zero) && value.to_bits() == force.to_bits()
}

/// DEL-04-07: the warning stands on a case exactly when its exception record
/// does (read after every record has been checked): one warning per record,
/// of warning severity, whose message states the case's id, the record's node
/// and force ([`cap_remainder_warning_states`]), and the references [case,
/// region, node], the region being the one whose terms meet at the record's
/// node. A record without its warning, a warning on a case without a record,
/// and a warning of another form (including a force whose text is outside the
/// admitted shape or does not read back to the record's) are each refused by
/// name.
fn cap_remainder_warnings(source: &Value) -> Check {
    let mut expected = Vec::new();
    for case in array(&source["contract_evidence"]["exact_cases"])? {
        let rhs = &case["pressure_rhs_assembly"];
        let Some(record) = rhs.get("cancellation_screen_exception") else { continue };
        let node = &record["node_ref"];
        let region = array(&rhs["groups"])?.iter().filter(|group| group["node_ref"] == *node)
            .find_map(|group| group["terms"].as_array().and_then(|terms| terms.first()))
            .map(|term| term["region_id"].clone())
            .ok_or("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION_FAMILY")?;
        let (case_id, node_id, force) = (text(&case["load_case_id"])?, text(node)?, number(&record["remainder_force_n"])?);
        expected.push((json!([case["load_case_id"], region, node]), case_id, node_id, force));
    }
    let warnings = array(&source["diagnostics"])?.iter().filter(|d| d["code"] == CAP_REMAINDER_WARNING_CODE).collect::<Vec<_>>();
    for warning in &warnings {
        let case = &warning["affected_refs"][0];
        require(expected.iter().any(|(refs, ..)| refs[0] == *case), "RHS_SCREEN_EXCEPTION_WARNING_UNRECORDED")?;
        let message = warning["message"].as_str();
        require(
            warning["severity"] == "warning"
                && expected.iter().any(|(refs, case, node, force)| {
                    warning["affected_refs"] == *refs && message.is_some_and(|message| cap_remainder_warning_states(message, case, node, *force))
                }),
            "RHS_SCREEN_EXCEPTION_WARNING",
        )?;
    }
    let expected = expected.into_iter().map(|(refs, ..)| refs).collect::<Vec<_>>();
    for refs in &expected {
        let count = warnings.iter().filter(|warning| warning["affected_refs"] == *refs).count();
        require(count != 0, "RHS_SCREEN_EXCEPTION_WARNING_MISSING")?;
        require(count == 1, "RHS_SCREEN_EXCEPTION_WARNING")?;
    }
    Ok(())
}

/// The exception record's members.
const EXCEPTION_RECORD_KEYS: [&str; 8] =["basis", "node_ref", "member_pipe_ids", "member_lengths_m", "region_span_m", "remainder_to_bore_force_ratio", "remainder_force_n", "consistency_bound_ratio"];
/// The constants of the consistency bound (product physics
/// `BORE_DEPARTURE_RATIO`, `ALIGNMENT_DEPARTURE_RATIO`,
/// `FORMATION_ALLOWANCE_RATIO`, `SUBNORMAL_ALLOWANCE`).
const BORE_DEPARTURE_RATIO: f64 = 256.0 * f64::EPSILON;
const ALIGNMENT_DEPARTURE_RATIO: f64 = 152.0 * f64::EPSILON;
const FORMATION_ALLOWANCE_RATIO: f64 = 32.0 * f64::EPSILON;
const SUBNORMAL_ALLOWANCE: f64 = f64::from_bits(8);

/// β, product physics `consistency_bound_ratio`.
fn consistency_bound_ratio(span: f64, lengths: [f64; 2]) -> f64 {
    let member = |length: f64| {
        let omega = ALIGNMENT_DEPARTURE_RATIO * span / length;
        if omega <= 0.5 { omega * (1.0 + omega * omega) } else { 2.0 }
    };
    BORE_DEPARTURE_RATIO + (member(lengths[0]) + member(lengths[1])).min(2.0) + FORMATION_ALLOWANCE_RATIO
}

/// DEL-04-07, the allowance on the correctly rounded norm of a straight
/// member's published direction: |‖x‖ − 1| ≤ 4ε. The producer forms the
/// direction ([`formed_direction`]) by normalizing a vector that is already
/// unit to first order: its squared norm, a sum of three rounded squares,
/// carries at most γ3 ≈ 3u (u = ε/2), the square root halves that and adds
/// u, the reciprocal adds u and each scaled component u, so the formed
/// vector's exact norm is within 4.5u of 1 to first order; the correctly
/// rounded norm the reader takes adds u. 5.5u, with 2.5u left for the
/// second-order terms and for squares that underflow, rounds up to 8u = 4ε.
/// A scaled direction (one half, or 1 + 8ε and beyond) is outside it.
const DIRECTION_UNIT_ALLOWANCE: f64 = 4.0 * f64::EPSILON;

/// Consistency (no model): a straight member's published direction on a case
/// that publishes the exception is a unit vector within
/// [`DIRECTION_UNIT_ALLOWANCE`]. This says only that the published direction
/// is of the form the producer publishes; it does not establish which
/// direction the member has, which only the model binding can.
fn consistent_direction(load: &Value) -> Result<[f64; 3], String> {
    let x = array(&load["local_x_global"])?.iter().map(number).collect::<Result<Vec<_>, _>>()?;
    let [a, b, c] = x[..] else { return Err("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION_DIRECTION".into()) };
    let norm = open_pipe_stress_correct_norm::norm3(a, b, c);
    require((norm - 1.0).abs() <= DIRECTION_UNIT_ALLOWANCE, "RHS_SCREEN_EXCEPTION_DIRECTION_NOT_UNIT")?;
    Ok([a, b, c])
}

/// A straight member's direction as the producer forms it from its end
/// nodes' coordinates (`StraightPipe::frame_element`, then frame kernel
/// `FrameElement::local_x_axis` and `FrameOrientation::from_x_axis_and_y_reference`,
/// whose local x is the result): the chord to − from, componentwise, then
/// normalized twice, each normalization v·fl(1/fl(√fl(fl(v0·v0 + v1·v1) + v2·v2))),
/// each operation rounded in binary64 in that order. `None` where the
/// producer's own axis tolerance (1e-12) refuses the chord.
fn formed_direction(from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
    let normalize = |v: [f64; 3]| {
        let magnitude = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (magnitude > 1.0e-12).then(|| {
            let reciprocal = 1.0 / magnitude;
            [v[0] * reciprocal, v[1] * reciprocal, v[2] * reciprocal]
        })
    };
    normalize(normalize([to[0] - from[0], to[1] - from[1], to[2] - from[2]])?)
}

/// DEL-04-07, consistency of an assembly that publishes the
/// cancellation-screen exception (no model): the published evidence agrees
/// with itself. The case must not include pressure elongation, list a
/// connector or carry a realized arc; every published group must be a bore
/// group; at a node that is a region's terminal, each axis's terms are one
/// member's `poisson_eigen` and `terminal_cap` at a transferring terminal of
/// exactly that region; at any other node exactly two members of one region
/// carry `poisson_eigen` terms, and on each axis both do, or one does and
/// the other's published direction component there is exactly zero, or
/// neither does and both components are zero (a group whose binary64
/// direction folds to zero is not published and adds exactly zero). Every
/// published member direction is unit within its rounding allowance
/// ([`consistent_direction`]). Each term agrees with its member's published
/// direction: its group's magnitude is that component's, and its coefficient
/// carries the component's sign times one end sign per member and node, the
/// same on every axis; the two members at an interior node act in opposition
/// (their signed directions have a negative dot product). The load at a
/// transferring terminal is exactly zero. At each interior node |F|, the
/// correctly rounded norm of its translational load, and |p|·A_hi, re-formed
/// from the groups' pressure and bore bits, give the measured ratio; the
/// record's node is the first in node order with the largest; its ratio and
/// its bound β, re-formed from the record's span and lengths, are the
/// published values bit for bit, and |F| ≤ |p|·A_hi·β + 8·2^-1074 there. The
/// original screen is recomputed and must be the published, failed value.
///
/// None of this binds the evidence to the model's geometry: directions, the
/// span, the lengths, the zero components and the member ends are the
/// producer's, read as published. Binding them is
/// [`exception_model_binding`]'s, given the model.
fn exception_consistency(
    v: &Value,
    case: &str,
    regions: &HashMap<(&str, &str), &Value>,
    elongation: Option<bool>,
    nodes: &HashSet<&str>,
    record: &Value,
) -> Check {
    use crate::connector_evidence::ExactSum;
    require(elongation == Some(false), "RHS_SCREEN_EXCEPTION_FAMILY")?;
    let order = array(&v["node_order"])?.iter().map(text).collect::<Result<Vec<_>, _>>()?;
    require(order.len() == nodes.len(), "RHS_NODES")?;
    let mut terminals = Vec::new();
    let mut directions: HashMap<(&str, &str), [f64; 3]> = HashMap::new();
    let mut chains: Vec<(&str, Vec<&str>)> = Vec::new();
    for ((c, region_id), region) in regions {
        if *c != case {
            continue;
        }
        require(
            region.get("member_connector_ids").is_none_or(|ids| ids.as_array().is_some_and(Vec::is_empty))
                && crate::arc_evidence::members(region, true)?.is_empty(),
            "RHS_SCREEN_EXCEPTION_FAMILY",
        )?;
        for terminal in array(&region["terminals"])? {
            terminals.push((*region_id, text(&terminal["node_ref"])?, terminal["closure_transfer"] == "transfers_to_wall"));
        }
        for load in array(&region["applied_loads"])? {
            directions.insert((*region_id, text(&load["pipe_id"])?), consistent_direction(load)?);
        }
        chains.push((*region_id, array(&region["member_pipe_ids"])?.iter().map(text).collect::<Result<Vec<_>, _>>()?));
    }
    let (interior, _) = family_consistency(v, &order, &terminals, &directions)?;
    published_traversal_consistency(&interior, &chains)?;
    // The record's node: the first, in node order, of the largest measured ratio.
    let mut largest: Option<&Interior> = None;
    for node in &interior {
        if largest.is_none_or(|best| node.ratio > best.ratio) {
            largest = Some(node);
        }
    }
    let node = largest.ok_or("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION_FAMILY")?;
    let region = regions.get(&(case, node.region)).ok_or("SOURCE_PHYSICS_RHS_REGION_UNRESOLVED")?;
    let members = array(&region["member_pipe_ids"])?.iter().map(text).collect::<Result<Vec<_>, _>>()?;
    let mut ordered = node.pipes;
    ordered.sort_by_key(|pipe| members.iter().position(|m| m == pipe));
    require(record["node_ref"] == node.node && record["member_pipe_ids"] == json!(ordered), "RHS_SCREEN_EXCEPTION_NODE")?;
    let lengths = array(&record["member_lengths_m"])?.iter().map(number).collect::<Result<Vec<_>, _>>()?;
    let span = number(&record["region_span_m"])?;
    let [l1, l2] = lengths[..] else { return Err("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION".into()) };
    require(span > 0.0 && l1 > 0.0 && l2 > 0.0, "RHS_SCREEN_EXCEPTION")?;
    let bound = consistency_bound_ratio(span, [l1, l2]);
    require(number(&record["consistency_bound_ratio"])?.to_bits() == bound.to_bits(), "RHS_SCREEN_EXCEPTION_BOUND")?;
    require(number(&record["remainder_to_bore_force_ratio"])?.to_bits() == node.ratio.to_bits(), "RHS_SCREEN_EXCEPTION_RATIO")?;
    // The record's force: |F| at its node, the ratio's numerator, bit for bit.
    require(number(&record["remainder_force_n"])?.to_bits() == node.force.to_bits(), "RHS_SCREEN_EXCEPTION_FORCE")?;
    require(node.force <= node.bore_force * bound + SUBNORMAL_ALLOWANCE, "RHS_SCREEN_EXCEPTION_BOUND")?;
    // The original screen, as the producer forms it: 32 epsilon times the
    // largest per-DOF sum of group magnitudes over the largest assembled
    // translational load; not finite (null) when that load is 0 and a group
    // value is not, or when a sum is not representable.
    let assembled = array(&v["assembled_pressure_rhs_global"])?.iter().map(number).collect::<Result<Vec<_>, _>>()?;
    let mut by_dof: HashMap<usize, Vec<f64>> = HashMap::new();
    for group in array(&v["groups"])? {
        let (dof, _) = group_dof(group, &order)?;
        by_dof.entry(dof).or_default().push(number(&group["assembled_force_n"])?);
    }
    let max_rhs = assembled.iter().enumerate().filter(|(i, _)| i % 6 < 3).fold(0.0_f64, |m, (_, x)| m.max(x.abs()));
    let mut maximum_ratio = 0.0_f64;
    for values in by_dof.values() {
        if max_rhs == 0.0 {
            if values.iter().any(|x| *x != 0.0) {
                maximum_ratio = f64::INFINITY;
                break;
            }
        } else {
            let mut sum = ExactSum::default();
            values.iter().for_each(|x| sum.add(x.abs() / max_rhs));
            match sum.round() {
                Some(ratio) => maximum_ratio = maximum_ratio.max(ratio),
                None => {
                    maximum_ratio = f64::INFINITY;
                    break;
                }
            }
        }
    }
    let screen = 32.0 * f64::EPSILON * maximum_ratio;
    require(
        if screen.is_finite() { v["cancellation_screen"].as_f64().map(f64::to_bits) == Some(screen.to_bits()) } else { v["cancellation_screen"].is_null() },
        "RHS_SCREEN_RECOMPUTED",
    )
}

/// A published group's degree of freedom (node order position times six plus
/// its axis) and its axis.
fn group_dof(group: &Value, order: &[&str]) -> Result<(usize, usize), String> {
    let name = text(&group["node_ref"])?;
    let node = order.iter().position(|n| *n == name).ok_or("SOURCE_PHYSICS_RHS_GROUP_NODE")?;
    let axis = match group["component"].as_str() { Some("Fx") => 0, Some("Fy") => 1, Some("Fz") => 2, _ => return Err("SOURCE_PHYSICS_RHS_GROUP_NODE".into()) };
    Ok((node * 6 + axis, axis))
}

/// One interior node of an exception's family as the envelope gives it.
struct Interior<'a> {
    node: &'a str,
    region: &'a str,
    pipes: [&'a str; 2],
    /// Whether each of `pipes` has a term on each axis at the node.
    present: [[bool; 3]; 2],
    /// |F|, the correctly rounded norm of the node's translational load.
    force: f64,
    /// |p|·A_hi, the larger of the two members' re-formed p·(π·r·r).
    bore_force: f64,
    /// |F|/(|p|·A_hi), 0 when |F| is 0.
    ratio: f64,
}

/// Consistency (no model): the family's structure, each term's agreement with
/// its member's published direction and end sign, each absent interior term's
/// published zero component, the opposition at each node, the exact zero at
/// each transferring terminal, and every interior node's |F| and |p|·A_hi.
fn family_consistency<'a>(
    v: &'a Value,
    order: &[&'a str],
    terminals: &[(&str, &str, bool)],
    directions: &HashMap<(&str, &str), [f64; 3]>,
) -> Result<(Vec<Interior<'a>>, Vec<(&'a str, &'a str, f64)>), String> {
    let assembled = array(&v["assembled_pressure_rhs_global"])?.iter().map(number).collect::<Result<Vec<_>, _>>()?;
    let mut by_dof: std::collections::BTreeMap<usize, Vec<&Value>> = std::collections::BTreeMap::new();
    for group in array(&v["groups"])? {
        require(group.get("effective_area_bits").is_none(), "RHS_SCREEN_EXCEPTION_FAMILY")?;
        by_dof.entry(group_dof(group, order)?.0).or_default().push(group);
    }
    let kind = |t: &Value| t["kind"].as_str().unwrap_or_default().to_owned();
    // (node, pipe) -> (region, end sign, direction, |p|·A of its group).
    let mut faces: std::collections::BTreeMap<(usize, &str), (&str, f64, [f64; 3], f64)> = std::collections::BTreeMap::new();
    // (degree of freedom, pipe) of every published term.
    let mut present: HashSet<(usize, &str)> = HashSet::new();
    let mut closed = HashSet::new();
    for (dof, groups) in &by_dof {
        let node = order[dof / 6];
        let axis = dof % 6;
        let terms = groups.iter().map(|g| array(&g["terms"])).collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect::<Vec<_>>();
        let ending = terminals.iter().filter(|t| t.1 == node).collect::<Vec<_>>();
        let admitted = match terms[..] {
            [a, b] if !ending.is_empty() => {
                let mut kinds = [kind(a), kind(b)];
                kinds.sort();
                groups.len() == 1
                    && kinds == ["poisson_eigen", "terminal_cap"]
                    && a["region_id"] == b["region_id"]
                    && a["pipe_id"] == b["pipe_id"]
                    && matches!(ending[..], [&(region, _, true)] if a["region_id"] == region)
            }
            // One member's term alone: the absent partner's published
            // component is checked to be exactly zero below.
            [a] if ending.is_empty() => kind(a) == "poisson_eigen",
            [a, b] if ending.is_empty() => {
                kind(a) == "poisson_eigen" && kind(b) == "poisson_eigen" && a["region_id"] == b["region_id"] && a["pipe_id"] != b["pipe_id"]
            }
            _ => false,
        };
        require(admitted, "RHS_SCREEN_EXCEPTION_FAMILY")?;
        if !ending.is_empty() {
            closed.insert(dof / 6);
        }
        for group in groups {
            let magnitude = number(&group["direction_component_magnitude"])?;
            let bits = |key: &str| -> Result<f64, String> {
                Ok(f64::from_bits(u64::from_str_radix(text(&group[key])?, 16).map_err(|_| "SOURCE_PHYSICS_RHS_SOURCE_BITS")?))
            };
            let (p, r) = (bits("pressure_bits")?, bits("source_inner_radius_hi_bits")?);
            let bore_force = (p * (std::f64::consts::PI * r * r)).abs();
            for term in array(&group["terms"])? {
                let (region, pipe) = (text(&term["region_id"])?, text(&term["pipe_id"])?);
                present.insert((*dof, pipe));
                let direction = *directions.get(&(region, pipe)).ok_or("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION_DIRECTION")?;
                let component = direction[axis];
                require(component != 0.0 && component.abs().to_bits() == magnitude.to_bits(), "RHS_SCREEN_EXCEPTION_DIRECTION")?;
                let coefficient = number(&term["coefficient"])?;
                let cap = if kind(term) == "terminal_cap" { -1.0 } else { 1.0 };
                let face = coefficient * component.signum() * cap;
                require(face.abs() == 1.0, "RHS_SCREEN_EXCEPTION_DIRECTION")?;
                let entry = faces.entry((dof / 6, pipe)).or_insert((region, face, direction, bore_force));
                require(entry.1 == face && entry.3.to_bits() == bore_force.to_bits(), "RHS_SCREEN_EXCEPTION_DIRECTION")?;
            }
        }
    }
    let load = |node: usize| [0, 1, 2].map(|axis| assembled[node * 6 + axis]);
    for node in &closed {
        require(load(*node).iter().all(|value| *value == 0.0), "RHS_SCREEN_EXCEPTION_TERMINAL")?;
    }
    let mut interior = Vec::new();
    let mut nodes = faces.keys().map(|(node, _)| *node).filter(|node| !closed.contains(node)).collect::<Vec<_>>();
    nodes.dedup();
    for node in nodes {
        let members = faces.range((node, "")..).take_while(|((n, _), _)| *n == node).collect::<Vec<_>>();
        let [((_, a), (region, face_a, x_a, force_a)), ((_, b), (region_b, face_b, x_b, force_b))] = members[..] else {
            return Err("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION_FAMILY".into());
        };
        require(region == region_b, "RHS_SCREEN_EXCEPTION_FAMILY")?;
        // On each axis, a member without a term there publishes exactly zero there.
        let present = [*a, *b].map(|pipe| [0, 1, 2].map(|axis| present.contains(&(node * 6 + axis, pipe))));
        for (slot, x) in [x_a, x_b].into_iter().enumerate() {
            for axis in 0..3 {
                require(present[slot][axis] || x[axis] == 0.0, "RHS_SCREEN_EXCEPTION_FAMILY")?;
            }
        }
        let dot = x_a[0] * x_b[0] + x_a[1] * x_b[1] + x_a[2] * x_b[2];
        require(face_a * face_b * dot < 0.0, "RHS_SCREEN_EXCEPTION_OPPOSITION")?;
        let [x, y, z] = load(node);
        let force = open_pipe_stress_correct_norm::norm3(x, y, z);
        let bore_force = force_a.max(*force_b);
        let ratio = if force == 0.0 { 0.0 } else { force / bore_force };
        require(ratio.is_finite(), "RHS_SCREEN_EXCEPTION_RATIO")?;
        interior.push(Interior { node: order[node], region, pipes: [a, b], present, force, bore_force, ratio });
    }
    let ends = faces.iter().map(|((node, pipe), (_, face, ..))| (order[*node], *pipe, *face)).collect();
    Ok((interior, ends))
}

/// Consistency (no model): the interior nodes the published traversal implies
/// are all present. `chains` gives each region of the case with its published
/// members in the order its evidence lists them (`member_pipe_ids`, the
/// producer's traversal order). Each two consecutive members of a region meet
/// at one interior node, so a region of n members has n − 1 of them; each pair
/// must be found among `interior` (the nodes whose published terms are those
/// two members' and no other's, [`family_consistency`]) exactly once, and no
/// interior node may be left over. A node whose every group was omitted
/// publishes no term, so its pair is found nowhere and the evidence is refused
/// (`RHS_SCREEN_EXCEPTION_INTERIOR_NODE_MISSING`). This says only that the
/// published evidence agrees with itself: the node names, the members' ends
/// and the list's order are the producer's as published; the model binding
/// enumerates the interior nodes from the model ([`exception_model_binding`]).
fn published_traversal_consistency(interior: &[Interior<'_>], chains: &[(&str, Vec<&str>)]) -> Check {
    let mut matched = HashSet::new();
    for (region, members) in chains {
        for pair in members.windows(2) {
            let found = interior.iter().position(|node| {
                node.region == *region && (node.pipes == [pair[0], pair[1]] || node.pipes == [pair[1], pair[0]])
            });
            let at = found.ok_or("SOURCE_PHYSICS_RHS_SCREEN_EXCEPTION_INTERIOR_NODE_MISSING")?;
            require(matched.insert(at), "RHS_SCREEN_EXCEPTION_FAMILY")?;
        }
    }
    require(matched.len() == interior.len(), "RHS_SCREEN_EXCEPTION_FAMILY")
}

/// Binding (given the model): the interior nodes of the case's regions as the
/// model gives them, independently of the published groups and of the
/// published traversal: for each region of the case in the model, the nodes
/// at which two of its members (by their `from` and `to`) meet and which are
/// not its terminals, as (node, region, the two members). A node met by more
/// than two members of a region, or by one that is not its terminal, is not
/// a chain (`MODEL_EXCEPTION_FAMILY`).
fn model_interior_nodes<'m>(authored_case: &'m Value, model: &'m Value) -> Result<Vec<(&'m str, &'m str, [&'m str; 2])>, String> {
    let mut nodes = Vec::new();
    for region in array(&authored_case["pressure_regions"])? {
        let id = text(&region["id"])?;
        let terminals = array(&region["terminals"])?.iter().map(|t| text(&t["node_ref"])).collect::<Result<Vec<_>, _>>()?;
        let mut meeting: std::collections::BTreeMap<&str, Vec<&str>> = std::collections::BTreeMap::new();
        for member in array(&region["member_pipe_ids"])? {
            let member = text(member)?;
            let pipe = model["pipe_segments"].as_array().and_then(|p| p.iter().find(|p| p["id"] == member)).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY")?;
            for end in ["from", "to"] {
                meeting.entry(text(&pipe[end])?).or_default().push(member);
            }
        }
        for (node, members) in meeting {
            if terminals.contains(&node) {
                require(members.len() == 1, "MODEL_EXCEPTION_FAMILY")?;
                continue;
            }
            let [a, b] = members[..] else { return Err("SOURCE_PHYSICS_MODEL_EXCEPTION_FAMILY".into()) };
            nodes.push((node, id, [a, b]));
        }
    }
    Ok(nodes)
}

/// Binding (given the model): the remainder each model interior node requires,
/// re-formed from the model as the producer forms it, per axis: each of the
/// two members' cap term p·(π·r·r)·s·d_k, with d its direction re-formed from
/// its `from` and `to` coordinates ([`formed_direction`]), s its end sign (+1
/// at `from`, −1 at `to`), p the region's pressure from the model (normalized
/// to Pa) and r its pressure-bore radius from the region's published geometry
/// (outside diameter / 2 − reduced wall, as `RHS_GEOMETRY_BINDING` binds every
/// group to it; the section itself is bound to the model by
/// `MODEL_SECTION_GEOMETRY`), terms of equal |d_k| and bore sharing one group
/// whose coefficient is their end signs' sum; the groups' values summed
/// exactly. A zero d_k adds exactly zero. Returns the three components and
/// whether every group value is zero or normal (then the producer's value is
/// this bit for bit; a subnormal value may differ by one subnormal step, so
/// the caller allows two per group).
fn model_remainder(pipes: [&Value; 2], node: &str, directions: [[f64; 3]; 2], radii: [(f64, f64); 2], pressure: f64) -> Result<([f64; 3], bool, usize), String> {
    use crate::connector_evidence::ExactSum;
    let mut load = [0.0; 3];
    let mut exact = true;
    let mut groups = 0;
    for axis in 0..3 {
        // (|d| bits, r hi bits, r lo bits) -> coefficient sum and |d|, r.
        let mut keyed: Vec<((u64, u64, u64), f64, f64, f64)> = Vec::new();
        for slot in 0..2 {
            let d = directions[slot][axis];
            if d == 0.0 {
                continue;
            }
            let sign = if pipes[slot]["from"] == node { 1.0 } else if pipes[slot]["to"] == node { -1.0 } else { return Err("SOURCE_PHYSICS_MODEL_EXCEPTION_INTERIOR_NODE".into()) };
            let (hi, lo) = radii[slot];
            let key = (d.abs().to_bits(), hi.to_bits(), lo.to_bits());
            let coefficient = sign * d.signum();
            match keyed.iter_mut().find(|entry| entry.0 == key) {
                Some(entry) => entry.1 += coefficient,
                None => keyed.push((key, coefficient, d.abs(), hi)),
            }
        }
        let mut sum = ExactSum::default();
        for (_, coefficient, magnitude, r) in &keyed {
            let value = pressure * (std::f64::consts::PI * r * r) * coefficient * magnitude;
            exact &= value == 0.0 || value.is_normal();
            sum.add(value);
            groups += 1;
        }
        load[axis] = sum.round().ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_REMAINDER")?;
    }
    Ok((load, exact, groups))
}

/// A published pressure-bore radius (hi, lo) of a region's member, as
/// `RHS_GEOMETRY_BINDING` re-forms it from the member's published geometry.
fn published_bore_radius(region: &Value, pipe: &str) -> Result<(f64, f64), String> {
    let geometries = indexed(&region["geometry"], "pipe_id")?;
    let geometry = geometries.get(pipe).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY")?;
    let a = number(&geometry["outside_diameter_m"])? * 0.5;
    let b = number(&geometry["reduced_section"]["wall_m"])?;
    let hi = a - b;
    let b_virtual = a - hi;
    let a_virtual = hi + b_virtual;
    let lo = (a - a_virtual) + (b_virtual - b);
    Ok((hi, if lo == 0.0 { 0.0 } else { lo }))
}

/// DEL-04-07, binding to the model (given the model, after the consistency
/// stage admitted the evidence): what the exception rests on agrees with the
/// model's geometry and settings. Positions are the model's node coordinates
/// at the producer's length normalization.
///
/// - The case: the node order is the model's; the model does not include
///   pressure elongation for the case; no model bend component names a member
///   of its regions (`MODEL_EXCEPTION_FAMILY`).
/// - Each region: the case's model regions are the published ones, each with the same
///   members, terminals (node and closure transfer, in order), no connector,
///   and its published pressure the model's, normalized to Pa, bit for bit
///   (`MODEL_EXCEPTION_REGION`, `MODEL_EXCEPTION_PRESSURE`).
/// - Each member's published direction is re-formed from its `from` and `to`
///   coordinates by the producer's formation ([`formed_direction`]), bit for
///   bit; a reversed member differs in sign (`MODEL_EXCEPTION_DIRECTION`).
/// - Each term's end sign is +1 at its member's `from` node and −1 at its
///   `to` node (`MODEL_EXCEPTION_DIRECTION`).
/// - At each interior node, exactly two of the case's region members of the
///   model meet; a member without a term on an axis there has a re-formed
///   direction component that is exactly zero on that axis
///   (`MODEL_EXCEPTION_ZERO_COMPONENT`, checked before the direction bits so
///   that a published zero the model's coordinates contradict is named).
/// - The record's span and lengths are re-formed (correctly rounded norms of
///   the coordinate differences) bit for bit, and every interior node is within
///   the bound its own members and span give (`MODEL_EXCEPTION_GEOMETRY`,
///   `MODEL_EXCEPTION_BOUND`).
pub(crate) fn exception_model_binding(source: &Value, model: &Value) -> Check {
    use open_pipe_stress_units::Dimension;
    let evidence = &source["contract_evidence"];
    let Some(cases) = evidence["exact_cases"].as_array() else { return Ok(()) };
    let unit = model["project"]["units"]["length"].as_str().unwrap_or("m");
    let position = |id: &str| -> Result<[f64; 3], String> {
        let node = model["nodes"].as_array().and_then(|n| n.iter().find(|n| n["id"] == id)).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY")?;
        let mut out = [0.0; 3];
        for (k, axis) in ["x", "y", "z"].iter().enumerate() {
            out[k] = crate::physics_source::normalized_quantity(&json!({"value": node["position"][axis], "unit": unit}), Dimension::Length)?;
        }
        Ok(out)
    };
    let distance = |a: [f64; 3], b: [f64; 3]| open_pipe_stress_correct_norm::norm3(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let segment = |id: &str| -> Result<&Value, String> {
        Ok(model["pipe_segments"].as_array().and_then(|p| p.iter().find(|p| p["id"] == id)).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY")?)
    };
    let pipe_length = |id: &str| -> Result<f64, String> {
        let pipe = segment(id)?;
        Ok(distance(position(text(&pipe["from"])?)?, position(text(&pipe["to"])?)?))
    };
    let pipe_direction = |id: &str| -> Result<[f64; 3], String> {
        let pipe = segment(id)?;
        Ok(formed_direction(position(text(&pipe["from"])?)?, position(text(&pipe["to"])?)?).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_DIRECTION")?)
    };
    let model_nodes = model["nodes"].as_array().map(|n| n.iter().map(|n| &n["id"]).collect::<Vec<_>>()).unwrap_or_default();
    for case in cases {
        let rhs = &case["pressure_rhs_assembly"];
        let Some(record) = rhs.get("cancellation_screen_exception") else { continue };
        let cid = text(&case["load_case_id"])?;
        let regions = array(&evidence["pressure"])?.iter().filter(|r| r["load_case_id"] == cid).collect::<Vec<_>>();
        let order = array(&rhs["node_order"])?.iter().map(text).collect::<Result<Vec<_>, _>>()?;
        require(order.len() == model_nodes.len() && order.iter().zip(&model_nodes).all(|(a, b)| b.as_str() == Some(*a)), "MODEL_EXCEPTION_GEOMETRY")?;
        let authored_case = model["load_cases"].as_array().and_then(|c| c.iter().find(|c| c["id"] == cid)).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_REGION")?;
        require(authored_case["pressure_regions"].as_array().is_some_and(|r| r.len() == regions.len()), "MODEL_EXCEPTION_REGION")?;
        let elongation = model["model_settings"]["pressure_elongation"]["operating_load_cases"].as_array();
        require(!elongation.is_some_and(|cases| cases.iter().any(|c| c == cid)), "MODEL_EXCEPTION_FAMILY")?;
        let mut terminals = Vec::new();
        let mut directions: HashMap<(&str, &str), [f64; 3]> = HashMap::new();
        let mut spans: HashMap<&str, f64> = HashMap::new();
        let mut pressures: HashMap<&str, f64> = HashMap::new();
        let mut published: HashMap<&str, &Value> = HashMap::new();
        let mut members: Vec<&str> = Vec::new();
        for region in &regions {
            let id = text(&region["region_id"])?;
            let authored = authored_case["pressure_regions"].as_array().and_then(|r| r.iter().find(|r| r["id"] == id)).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_REGION")?;
            let listed = strings(&region["member_pipe_ids"])?;
            let authored_members = strings(&authored["member_pipe_ids"])?;
            require(listed == authored_members, "MODEL_EXCEPTION_REGION")?;
            require(authored.get("member_connector_ids").is_none_or(|ids| ids.is_null() || ids.as_array().is_some_and(Vec::is_empty)), "MODEL_EXCEPTION_FAMILY")?;
            let ends = array(&region["terminals"])?;
            let authored_ends = array(&authored["terminals"])?;
            require(
                ends.len() == authored_ends.len()
                    && ends.iter().zip(authored_ends).all(|(e, a)| e["node_ref"] == a["node_ref"] && e["closure_transfer"] == a["closure_transfer"]),
                "MODEL_EXCEPTION_REGION",
            )?;
            let pressure = crate::physics_source::normalized_quantity(&authored["pressure"], Dimension::Pressure).map_err(|_| "SOURCE_PHYSICS_MODEL_EXCEPTION_PRESSURE")?;
            require(region["p_pa"].as_f64().map(f64::to_bits) == Some(pressure.to_bits()), "MODEL_EXCEPTION_PRESSURE")?;
            pressures.insert(id, pressure);
            published.insert(id, *region);
            for terminal in ends {
                terminals.push((id, text(&terminal["node_ref"])?, terminal["closure_transfer"] == "transfers_to_wall"));
            }
            let [o, e] = &ends[..] else { return Err("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY".into()) };
            spans.insert(id, distance(position(text(&o["node_ref"])?)?, position(text(&e["node_ref"])?)?));
            for load in array(&region["applied_loads"])? {
                directions.insert((id, text(&load["pipe_id"])?), consistent_direction(load)?);
            }
            members.extend(listed);
        }
        let bend = model["components"].as_array().is_some_and(|components| components.iter().any(|component| {
            component["kind"] == "bend" && component["geometry"]["bend_pipe_ref"].as_str().is_some_and(|pipe| members.contains(&pipe))
        }));
        require(!bend, "MODEL_EXCEPTION_FAMILY")?;
        let (interior, ends) = family_consistency(rhs, &order, &terminals, &directions)?;
        // The interior nodes as the model gives them, independently of the
        // published groups and the published traversal: each must be one the
        // published terms place there with the same two members, and none may
        // be left over (a whole node omitted from the evidence is missing here).
        let expected = model_interior_nodes(authored_case, model)?;
        require(expected.len() == interior.len(), "MODEL_EXCEPTION_INTERIOR_NODE")?;
        let assembled = array(&rhs["assembled_pressure_rhs_global"])?.iter().map(number).collect::<Result<Vec<_>, _>>()?;
        for (node, region, pair) in &expected {
            let found = interior.iter().find(|n| n.node == *node).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_INTERIOR_NODE_MISSING")?;
            require(found.region == *region && (found.pipes == *pair || found.pipes == [pair[1], pair[0]]), "MODEL_EXCEPTION_INTERIOR_NODE")?;
        }
        // At each interior node, the two members are the only ones of the
        // case's regions that meet there, and a member without a term on an
        // axis has, from the coordinates, an exactly zero component there.
        for node in &interior {
            let meeting = members.iter().map(|pipe| segment(pipe)).collect::<Result<Vec<_>, _>>()?
                .into_iter().filter(|pipe| pipe["from"] == node.node || pipe["to"] == node.node).count();
            require(meeting == 2, "MODEL_EXCEPTION_FAMILY")?;
            for (slot, pipe) in node.pipes.iter().enumerate() {
                // The zero is read from the direction re-formed from the
                // model's node coordinates, never from the published zero or
                // the absent group.
                let formed = pipe_direction(pipe)?;
                for axis in 0..3 {
                    require(node.present[slot][axis] || formed[axis] == 0.0, "MODEL_EXCEPTION_ZERO_COMPONENT")?;
                }
            }
        }
        // Each member's published direction is the one its coordinates form.
        for ((_, pipe), published) in &directions {
            let formed = pipe_direction(pipe)?;
            require(formed.iter().zip(published).all(|(f, p)| f.to_bits() == p.to_bits()), "MODEL_EXCEPTION_DIRECTION")?;
        }
        // Each term's end sign is +1 at its member's `from` node and -1 at its `to` node.
        for (node, pipe, face) in ends {
            let segment = segment(pipe)?;
            let expected = if segment["from"] == node { 1.0 } else if segment["to"] == node { -1.0 } else { 0.0 };
            require(face == expected, "MODEL_EXCEPTION_DIRECTION")?;
        }
        // At each interior node the model gives, the remainder it requires,
        // re-formed from its coordinates and pressure, is the published load,
        // per axis (after the checks above, whose names stand first).
        for (node, region, pair) in &expected {
            let source = *published.get(region).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_REGION")?;
            let pressure = *pressures.get(region).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_REGION")?;
            let (load, exact, groups) = model_remainder(
                [segment(pair[0])?, segment(pair[1])?],
                node,
                [pipe_direction(pair[0])?, pipe_direction(pair[1])?],
                [published_bore_radius(source, pair[0])?, published_bore_radius(source, pair[1])?],
                pressure,
            )?;
            let at = order.iter().position(|n| n == node).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY")? * 6;
            for axis in 0..3 {
                let published = assembled[at + axis];
                let agrees = if exact { published.to_bits() == load[axis].to_bits() || (published == 0.0 && load[axis] == 0.0) } else { (published - load[axis]).abs() <= groups as f64 * f64::from_bits(2) };
                require(agrees, "MODEL_EXCEPTION_REMAINDER")?;
            }
            // The record's force, recomputed from the model: the correctly
            // rounded norm of the remainder re-formed above, bit for bit where
            // every group value is zero or normal, else within the same
            // subnormal allowance per group.
            if record["node_ref"] == *node {
                let force = open_pipe_stress_correct_norm::norm3(load[0], load[1], load[2]);
                let recorded = number(&record["remainder_force_n"])?;
                let agrees = if exact { recorded.to_bits() == force.to_bits() } else { (recorded - force).abs() <= groups as f64 * f64::from_bits(2) };
                require(agrees, "MODEL_EXCEPTION_REMAINDER")?;
            }
        }
        for node in &interior {
            let span = *spans.get(node.region).ok_or("SOURCE_PHYSICS_MODEL_EXCEPTION_GEOMETRY")?;
            let lengths = [pipe_length(node.pipes[0])?, pipe_length(node.pipes[1])?];
            let bound = consistency_bound_ratio(span, lengths);
            require(node.force <= node.bore_force * bound + SUBNORMAL_ALLOWANCE, "MODEL_EXCEPTION_BOUND")?;
            if record["node_ref"] == node.node {
                let recorded = array(&record["member_pipe_ids"])?.iter().map(text).collect::<Result<Vec<_>, _>>()?;
                let recorded_lengths = recorded.iter().map(|id| pipe_length(id)).collect::<Result<Vec<_>, _>>()?;
                let same_span = record["region_span_m"].as_f64().map(f64::to_bits) == Some(span.to_bits());
                require(same_span && record["member_lengths_m"] == json!(recorded_lengths), "MODEL_EXCEPTION_GEOMETRY")?;
            }
        }
    }
    Ok(())
}

/// Current exact-retained G7 transport checks on the receipt's pressure-2
/// projection. Preserve the member/material/geometry/maximum/region/assembly
/// checks and their order; this cannot qualify a publication or invocation.
pub fn validate_transport_metadata(source: &Value) -> Check {
    let schema: Value =
        serde_json::from_str(include_str!("../../../../schemas/results.v0.3.schema.yaml"))
            .map_err(|e| e.to_string())?;
    let evidence = &source["contract_evidence"];
    require(
        crate::source_blocks::shape_in(
            evidence,
            &schema["$defs"]["ExactRetainedContractEvidence"],
            &schema,
        ),
        "TRANSPORT_SHAPE",
    )?;
    finite_tree(evidence)?;
    let cases = indexed(&evidence["exact_cases"], "load_case_id")?;
    let mut ids = HashSet::new();
    // N2 (RV120): this check's loops run in array order, as TS's and PY's do, so its first
    // failure (the code) does not depend on a hash map's per-process order. Its maps and
    // sets only detect duplicates and answer lookups.
    for case in array(&evidence["exact_cases"])? {
        let cid = text(&case["load_case_id"])?;
        let materials = indexed(&case["pipe_materials"], "pipe_id")?;
        let sections = indexed(&case["pipe_sections"], "pipe_id")?;
        require(
            !materials.is_empty()
                && materials.keys().copied().collect::<HashSet<_>>()
                    == sections.keys().copied().collect(),
            "TRANSPORT_MEMBERS",
        )?;
        for value in array(&case["pipe_materials"])? {
            material(value)?;
        }
        for value in array(&case["pipe_sections"])? {
            geometry(value)?;
        }
        // T4-U6 (§2.5): one coverage record and one maximum per pipe per basis.
        let members = sections.keys().copied().collect::<HashSet<_>>();
        let coverage = crate::section_basis::coverage(&case["stress_maximum_coverage"])
            .map_err(|_| "SOURCE_PHYSICS_TRANSPORT_MAXIMUM_COVERAGE".to_string())?;
        for (slot, (missing, _)) in coverage.iter().enumerate() {
            let missing: HashSet<&str> = missing.iter().copied().collect();
            require(missing.is_subset(&members), "TRANSPORT_MAXIMUM_COVERAGE")?;
            let basis = crate::section_basis::BASES[slot];
            let mut maxima = HashSet::new();
            for ex in array(&case["pipe_stress_extrema"])? {
                if crate::section_basis::extremum_basis(ex).map_err(|_| "SOURCE_PHYSICS_TRANSPORT_MAXIMUM_MEMBERS".to_string())? == basis {
                    require(maxima.insert(text(&ex["pipe_id"])?), "TRANSPORT_MAXIMUM_MEMBERS")?;
                }
            }
            require(
                maxima == members.difference(&missing).copied().collect(),
                "TRANSPORT_MAXIMUM_MEMBERS",
            )?;
        }
        for ex in array(&case["pipe_stress_extrema"])? {
            require(
                ids.insert(text(&ex["result_id"])?),
                "TRANSPORT_MAXIMUM_RESULT",
            )?;
            let lo = number(&ex["value_lower_pa"])?;
            let hi = number(&ex["value_upper_pa"])?;
            let upper = number(&ex["global_upper_bound_pa"])?;
            let gap = number(&ex["certified_gap_pa"])?;
            require(
                lo >= 0.0
                    && lo <= hi
                    && hi <= upper
                    && upper - lo <= gap
                    && gap >= 0.0
                    && gap <= 1e-12 + 1e-12 * lo,
                "TRANSPORT_MAXIMUM_BOUNDS",
            )?;
        }
        let regions = array(&evidence["pressure"])?
            .iter()
            .filter(|p| p["load_case_id"] == cid)
            .map(|p| Ok(((text(&p["load_case_id"])?, text(&p["region_id"])?), p)))
            .collect::<Result<HashMap<_, _>, String>>()?;
        assembly(&case["pressure_rhs_assembly"], cid, &regions, PressureContract::PressureV3, &json!([]))?;
    }
    let mut regions = HashSet::new();
    for region in array(&evidence["pressure"])? {
        let cid = text(&region["load_case_id"])?;
        let rid = text(&region["region_id"])?;
        require(
            regions.insert((cid, rid))
                && cases.contains_key(cid)
                && number(&region["p_pa"])? >= 0.0,
            "TRANSPORT_PRESSURE_REGION",
        )?;
        let case = cases[cid];
        let sections = indexed(&case["pipe_sections"], "pipe_id")?;
        let materials = indexed(&case["pipe_materials"], "pipe_id")?;
        let gm = indexed(&region["geometry"], "pipe_id")?;
        let mm = indexed(&region["materials"], "pipe_id")?;
        let members = strings(&region["member_pipe_ids"])?;
        require(
            !members.is_empty()
                && members == gm.keys().copied().collect()
                && members == mm.keys().copied().collect(),
            "TRANSPORT_REGION_MEMBERS",
        )?;
        for pid in array(&region["member_pipe_ids"])? {
            let pid = text(pid)?;
            require(
                sections
                    .get(pid)
                    .is_some_and(|s| without(gm[pid], "traversal_forward") == **s)
                    && materials
                        .get(pid)
                        .is_some_and(|m| without(mm[pid], "temperature_basis") == **m),
                "TRANSPORT_REGION_FACTS",
            )?;
            temperature(
                &mm[pid]["temperature_basis"],
                text(&case["material_basis"])?,
                text(&mm[pid]["material_id"])?,
            )?;
        }
    }
    Ok(())
}


#[cfg(test)]
#[path = "arc_marker_tests.rs"]
mod arc_marker_tests;

#[cfg(test)]
mod b7b_exact_transport_tests {
    use super::*;

    fn projected(mode: &str) -> Value {
        // Frozen invented predecessor values; only the declared exact tuple is
        // re-authored for this isolated transport check. No G0/receipt permit.
        let fixture: Value = serde_json::from_str(match mode {
            "sparse_interactive" => include_str!("../../../../fixtures/results/retained_precision_exact_successor_sparse_interactive.json"),
            _ => include_str!("../../../../fixtures/results/retained_precision_exact_successor_dense_scrutiny.json"),
        }).unwrap();
        let mut source = fixture["source"].clone();
        for case in source["contract_evidence"]["exact_cases"].as_array_mut().unwrap() {
            case["profile_mode"] = json!("exact_pressure_v3");
        }
        source
    }

    #[test]
    fn b7b_exact_transport_preserves_closed_shape_and_physical_checks() {
        for mode in ["sparse_interactive", "dense_scrutiny"] {
            let source = projected(mode);
            assert_eq!(validate_transport_metadata(&source), Ok(()), "{mode}");
            for (pointer, value, code) in [
                ("/contract_evidence/exact_cases/0/profile_mode", json!("exact_straight_pressure_v2"), "SOURCE_PHYSICS_TRANSPORT_SHAPE"),
                ("/contract_evidence/exact_cases/0/pipe_materials/0/G_pa", json!(1.0), "SOURCE_PHYSICS_MATERIAL_G_BINDING"),
                // T4-U6 (§2.5): the D-5 section and the per-basis coverage records.
                ("/contract_evidence/exact_cases/0/pipe_sections/0/nominal_section/ri_m", json!(0.08), "SOURCE_PHYSICS_GEOMETRY_SOURCE_BINDING"),
                ("/contract_evidence/exact_cases/0/pipe_sections/0/reduced_section/ri_m", json!(0.08), "SOURCE_PHYSICS_GEOMETRY_SOURCE_BINDING"),
                ("/contract_evidence/exact_cases/0/stress_maximum_coverage/0/complete", json!(false), "SOURCE_PHYSICS_TRANSPORT_MAXIMUM_COVERAGE"),
                ("/contract_evidence/exact_cases/0/stress_maximum_coverage/1/complete", json!(false), "SOURCE_PHYSICS_TRANSPORT_MAXIMUM_COVERAGE"),
                ("/contract_evidence/exact_cases/0/pipe_stress_extrema", json!([]), "SOURCE_PHYSICS_TRANSPORT_MAXIMUM_MEMBERS"),
                ("/contract_evidence/exact_cases/0/pressure_rhs_assembly/assembled_pressure_rhs_global/3", json!(1.0), "SOURCE_PHYSICS_RHS_PRESSURE_MOMENT"),
            ] {
                let mut changed = source.clone();
                *changed.pointer_mut(pointer).unwrap() = value;
                assert_eq!(validate_transport_metadata(&changed).unwrap_err(), code, "{mode} {pointer}");
            }
            let mut changed = source.clone();
            changed["contract_evidence"]["unexpected"] = Value::Null;
            assert_eq!(validate_transport_metadata(&changed).unwrap_err(), "SOURCE_PHYSICS_TRANSPORT_SHAPE");
            let mut changed = source.clone();
            let mut second = changed["contract_evidence"]["exact_cases"][0].clone();
            second["load_case_id"] = json!("second");
            second["pressure_rhs_assembly"]["load_case_id"] = json!("second");
            changed["contract_evidence"]["exact_cases"].as_array_mut().unwrap().push(second);
            assert_eq!(validate_transport_metadata(&changed).unwrap_err(), "SOURCE_PHYSICS_TRANSPORT_MAXIMUM_RESULT");
        }
    }
}

#[cfg(test)]
mod static_field_slice_tests {
    use super::*;
    fn material(resolved: bool) -> Value {
        let source: Value=serde_json::from_str(if resolved {
            include_str!("../../../../fixtures/product_preview/pressure_source/load_reference_source/n06-sparse_interactive.raw.json")
        } else {
            include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n06-sparse_interactive.raw.json")
        }).unwrap();
        source["contract_evidence"]["exact_cases"][0]["pipe_materials"][0].clone()
    }
    #[test]
    fn static_material_fields_preserve_exact_shapes_and_first_refusal() {
        for resolved in [false,true] {
            let base=material(resolved);
            assert_eq!(material_in(&base,resolved),Ok(()));
            let fields=if resolved {RESOLVED_MATERIAL_KEYS} else {MATERIAL_KEYS};
            assert_eq!(fields.len(),if resolved {11} else {9});
            for field in fields {
                let mut missing=base.clone();missing.as_object_mut().unwrap().remove(*field);
                assert_eq!(material_in(&missing,resolved),Err("SOURCE_PHYSICS_MATERIAL_SHAPE".into()));
            }
            let mut extra=base.clone();extra["unexpected"]=Value::Null;extra["E_pa"]=json!(-1.0);
            assert_eq!(material_in(&extra,resolved),Err("SOURCE_PHYSICS_MATERIAL_SHAPE".into()));
            assert_eq!(material_in(&base,!resolved),Err("SOURCE_PHYSICS_MATERIAL_SHAPE".into()));
        }
        assert_eq!(&RESOLVED_MATERIAL_KEYS[..MATERIAL_KEYS.len()],MATERIAL_KEYS);
    }
    #[test]
    fn static_evidence_fields_preserve_exact_member_sets() {
        for resolved in [false,true] {
            let fields=if resolved {RESOLVED_EVIDENCE_KEYS} else {EVIDENCE_KEYS};
            let mut value=Value::Object(fields.iter().map(|field|((*field).into(),Value::Null)).collect());
            assert!(keys(&value,fields));
            for field in fields {
                let mut missing=value.clone();missing.as_object_mut().unwrap().remove(*field);assert!(!keys(&missing,fields));
            }
            value["unexpected"]=Value::Null;assert!(!keys(&value,fields));
            assert_eq!(fields.len(),if resolved {4} else {3});
        }
        assert_eq!(&RESOLVED_EVIDENCE_KEYS[..EVIDENCE_KEYS.len()],EVIDENCE_KEYS);
    }
    #[test]
    fn static_field_slices_have_program_lifetime_and_positive_backing() {
        use std::mem::{size_of,size_of_val};
        fn program_lifetime(_: &'static [&'static str]) {}
        for fields in [MATERIAL_KEYS,RESOLVED_MATERIAL_KEYS,EVIDENCE_KEYS,RESOLVED_EVIDENCE_KEYS] {
            program_lifetime(fields);
            assert_eq!(size_of_val(fields),fields.len()*size_of::<&str>());
            assert!(size_of_val(fields)>0);
        }
        println!("static_field_backing={}",json!({"material":size_of_val(MATERIAL_KEYS),"resolved_material":size_of_val(RESOLVED_MATERIAL_KEYS),"evidence":size_of_val(EVIDENCE_KEYS),"resolved_evidence":size_of_val(RESOLVED_EVIDENCE_KEYS),"str_reference":size_of::<&str>(),"slice_reference":size_of::<&[&str]>()}));
    }
}

#[cfg(test)]
#[path = "case_basis_ok_tests.rs"]
mod case_basis_ok_tests;

#[cfg(test)]
#[path = "direct_view_tests.rs"]
mod direct_view_tests;

/// DEL-04-07: the warning's force is read, not re-formed. Every spelling in
/// the admitted shape that reads back to the recorded value is accepted; any
/// other spelling, and any other value, is refused; the case and node stay
/// bound exactly, wherever their ids put the delimiting words.
#[cfg(test)]
mod cap_remainder_warning_tests {
    use super::{cap_remainder_force_reads_back, cap_remainder_warning_head, cap_remainder_warning_message, cap_remainder_warning_states, CAP_REMAINDER_WARNING_TAIL};

    /// 2^-25 N, exactly halfway between two 17-digit decimals that both read
    /// back to it: Rust's `{:e}` writes the upper, Python's `repr` the lower.
    const TIE: f64 = 2.98023223876953125e-8;

    #[test]
    fn both_spellings_of_a_halfway_value_and_longer_ones_read_back() {
        assert_eq!(TIE.to_bits(), 0x3e60_0000_0000_0000);
        assert_eq!(format!("{TIE:e}"), "2.9802322387695313e-8");
        for text in ["2.9802322387695313e-8", "2.9802322387695312e-8", "2.9802322387695314e-8", "2.9802322387695315e-8"] {
            assert!(cap_remainder_force_reads_back(text, TIE), "{text}");
        }
        // Another value in the shape: the next binary64 value up, a short one, and one that reads back to the
        // value below (2^-25 is a power of two, so the gap below it is half the gap above).
        assert!(!cap_remainder_force_reads_back(&format!("{:e}", f64::from_bits(TIE.to_bits() + 1)), TIE));
        assert!(!cap_remainder_force_reads_back("3e-8", TIE));
        assert!(!cap_remainder_force_reads_back("2.980232238769531e-8", TIE));
        assert!(cap_remainder_force_reads_back("2.980232238769531e-8", f64::from_bits(TIE.to_bits() - 1)));
        // Outside the shape, though each reads back: a plus sign, a leading zero in the exponent,
        // seventeen fraction digits (the exact value), an upper-case E, no exponent, two digits before the point.
        for text in ["+2.9802322387695313e-8", "2.9802322387695313e-08", "2.98023223876953125e-8", "2.9802322387695313E-8",
            "0.000000029802322387695313", "29.802322387695313e-9", "2.9802322387695313e-8 ", " 2.9802322387695313e-8", "2.e-8", ".2e-7", "2.9802322387695313e"] {
            assert!(!cap_remainder_force_reads_back(text, TIE), "{text}");
        }
    }

    #[test]
    fn zero_and_the_subnormals_read_back_and_nothing_outside_binary64_does() {
        for (text, value) in [("1e0", 1.0), ("0e0", 0.0), ("0.0e5", 0.0), ("5e-324", f64::from_bits(1)), ("4.9406564584124654e-324", f64::from_bits(1)), ("2.5e-310", 2.5e-310), ("1.7976931348623157e308", f64::MAX)] {
            assert!(cap_remainder_force_reads_back(text, value), "{text}");
        }
        // Negative zero cannot be written; a written zero is positive zero.
        assert!(!cap_remainder_force_reads_back("0e0", -0.0));
        assert!(!cap_remainder_force_reads_back("-0e0", -0.0));
        // A plus sign on the exponent; the exponent's minus sign alone, without a magnitude, or on zero.
        assert!(!cap_remainder_force_reads_back("1e+0", 1.0));
        assert!(!cap_remainder_force_reads_back("0e-0", 0.0));
        assert!(!cap_remainder_force_reads_back("1e-", 1.0));
        // Overflow parses to infinity and nonzero digits that underflow parse to zero: both refused, no panic.
        for text in ["1e400", "1.8e308", "9e99999999999999999999999999"] {
            assert!(!cap_remainder_force_reads_back(text, f64::MAX), "{text}");
            assert!(!cap_remainder_force_reads_back(text, f64::INFINITY), "{text}");
        }
        for text in ["1e-400", "2e-324", "1e-99999999999999999999999999"] {
            assert!(!cap_remainder_force_reads_back(text, 0.0), "{text}");
        }
        // A spelling of the zero digit at an extreme exponent is still zero.
        assert!(cap_remainder_force_reads_back("0e99999999999999999999999999", 0.0));
    }

    #[test]
    fn the_force_is_located_by_the_re_formed_head_and_the_fixed_tail() {
        let node = "node:Q, where it is 1e0 N; that force is not a bound on the resulting displacement. at node node:R, where it is 2e0";
        let case = "case:P where it is 3e0 N; that force";
        let message = cap_remainder_warning_message(case, node, TIE);
        assert!(cap_remainder_warning_states(&message, case, node, TIE));
        let other = format!("{}2.9802322387695312e-8{CAP_REMAINDER_WARNING_TAIL}", cap_remainder_warning_head(case, node));
        assert!(cap_remainder_warning_states(&other, case, node, TIE));
        // The ids' own numbers are not the force: a record of 1, 2 or 3 N does not match.
        for force in [1.0, 2.0, 3.0] {
            assert!(!cap_remainder_warning_states(&message, case, node, force), "{force}");
        }
        // Another node or case, the tail or head changed, or nothing between them.
        assert!(!cap_remainder_warning_states(&message, case, "node:Q", TIE));
        assert!(!cap_remainder_warning_states(&message, "case:P", node, TIE));
        assert!(!cap_remainder_warning_states(&message.replace(" N; that force is not a bound on the resulting displacement.", " N."), case, node, TIE));
        assert!(!cap_remainder_warning_states(&format!("{}{CAP_REMAINDER_WARNING_TAIL}", cap_remainder_warning_head(case, node)), case, node, TIE));
        assert!(!cap_remainder_warning_states(&message.replacen("not establish", "establish", 1), case, node, TIE));
    }
}

use open_pipe_stress_frame_kernel::open_pipe_stress_correct_norm;
