//! Compare the retained shear calculation and exercise actual selection through IF-08.
/// A verbatim port of the dyadic `Scaled` arithmetic of
/// `core/product_physics/src/pressure_exact.rs` (private to that crate), used
/// to state the exact route's G derivation independently of the applier.
mod solver_scaled {
    #[derive(Clone, Copy)]
    pub struct Scaled { mantissa: f64, exponent: i32 }
    impl Scaled {
        pub fn from_f64(value: f64) -> Self {
            if value == 0.0 { return Self { mantissa: value, exponent: 0 }; }
            let bits = value.to_bits();
            let sign = bits & (1u64 << 63);
            let biased = ((bits >> 52) & 0x7ff) as i32;
            let fraction = bits & ((1u64 << 52) - 1);
            if biased != 0 {
                Self { mantissa: f64::from_bits(sign | (1022u64 << 52) | fraction), exponent: biased - 1022 }
            } else {
                let highest_bit = 63 - fraction.leading_zeros() as i32;
                let magnitude = (fraction as f64) / power_of_two(highest_bit + 1);
                Self { mantissa: magnitude.copysign(value), exponent: highest_bit + 1 - 1074 }
            }
        }
        fn from_parts(mantissa: f64, exponent: i32) -> Self {
            let normalized = Self::from_f64(mantissa);
            if normalized.mantissa == 0.0 { normalized } else { Self { mantissa: normalized.mantissa, exponent: normalized.exponent + exponent } }
        }
        pub fn add(self, other: Self) -> Self {
            if self.mantissa == 0.0 { return other; }
            if other.mantissa == 0.0 { return self; }
            let exponent = self.exponent.max(other.exponent);
            let left = align_mantissa(self.mantissa, self.exponent - exponent);
            let right = align_mantissa(other.mantissa, other.exponent - exponent);
            Self::from_parts(left + right, exponent)
        }
        pub fn mul(self, other: Self) -> Self {
            if self.mantissa == 0.0 || other.mantissa == 0.0 { return Self::from_f64(self.mantissa * other.mantissa); }
            Self::from_parts(self.mantissa * other.mantissa, self.exponent + other.exponent)
        }
        pub fn div(self, other: Self) -> Option<Self> {
            if other.mantissa == 0.0 { return None; }
            if self.mantissa == 0.0 { return Some(Self::from_f64(self.mantissa / other.mantissa)); }
            Some(Self::from_parts(self.mantissa / other.mantissa, self.exponent - other.exponent))
        }
        pub fn to_f64(self) -> f64 {
            if self.mantissa == 0.0 { return self.mantissa; }
            if self.exponent > 1024 { return f64::INFINITY.copysign(self.mantissa); }
            if self.exponent == 1024 { return (self.mantissa * power_of_two(1023)) * 2.0; }
            if self.exponent < -1074 { return 0.0f64.copysign(self.mantissa); }
            self.mantissa * power_of_two(self.exponent)
        }
    }
    fn align_mantissa(mantissa: f64, exponent_shift: i32) -> f64 {
        if exponent_shift < -1074 { 0.0f64.copysign(mantissa) } else { mantissa * power_of_two(exponent_shift) }
    }
    fn power_of_two(exponent: i32) -> f64 {
        if exponent >= -1022 { f64::from_bits(((exponent + 1023) as u64) << 52) } else { f64::from_bits(1u64 << (exponent + 1074)) }
    }
    /// `IsotropicENu::new(e_pa, nu)`'s G: (2 × (1 + ν)), then E / that.
    pub fn exact_route_g(e_pa: f64, nu: f64) -> Option<f64> {
        if !e_pa.is_finite() || !nu.is_finite() || e_pa <= 0.0 || nu <= -1.0 || nu >= 0.5 { return None; }
        let denominator = Scaled::from_f64(2.0).mul(Scaled::from_f64(1.0).add(Scaled::from_f64(nu)));
        let g = Scaled::from_f64(e_pa).div(denominator)?.to_f64();
        (g.is_finite() && g > 0.0).then_some(g)
    }
}

#[test]
fn derived_g_is_bit_identical_to_the_exact_route_derivation_across_a_sweep() {
    use open_pipe_stress_operation_applier::derived_shear_modulus_pa;
    use open_pipe_stress_units::{canonical_unit, convert_for_dimension, unit_by_symbol, Dimension};
    let moduli = [2.0e11, 2.07e11, 1.9999999999999998e11, 193e9, 7.5e10, 1.0, 3.0e-300, 1.0e300, 1.7976931348623157e308, 123456789.123456789, 0.1 + 0.2];
    let ratios = [0.3, 0.1 + 0.2, 0.29, 1.0 / 3.0, 0.49999999999999994, 0.0, -0.0, 1e-17, -1e-17, 5e-324, -0.5, -0.9999999999999999, 0.2928, 0.27];
    let units = ["Pa", "kPa", "MPa", "GPa", "psi", "ksi"];
    let mut compared = 0;
    for unit in units {
        for &e in &moduli {
            for &nu in &ratios {
                // The solver's normalize_quantity path for E.
                let from = unit_by_symbol(unit, Dimension::Stress).unwrap();
                let Ok(e_pa) = convert_for_dimension(e, Dimension::Stress, from, canonical_unit(Dimension::Stress).unwrap()) else { continue };
                let reference = solver_scaled::exact_route_g(e_pa, nu);
                match derived_shear_modulus_pa(e, unit, nu) {
                    Ok(g) => {
                        assert_eq!(Some(g.to_bits()), reference.map(f64::to_bits), "E={e} {unit}, nu={nu}");
                        compared += 1;
                    }
                    // Refused only where the exact route has no normal positive G either.
                    Err(_) => assert!(reference.is_none_or(|g| !g.is_normal()), "E={e} {unit}, nu={nu}: {reference:?}"),
                }
            }
        }
    }
    assert!(compared > 300, "{compared}");
}

#[path = "support/editor.rs"]
mod held;
#[path = "support/requests.rs"]
mod requests;

mod held_records {
    use super::{held, requests::*};
    use open_pipe_stress_canonical_json::model::{Author, Model, Origin};
    use open_pipe_stress_operation_applier::editor::{Editor, Sources};
    use serde_json::{json, Value};

    const SOURCE: &str = "opened-library.json";
    const DIGEST: &str = "dd73404cea137a9bd088ecde0088f7f6ada5f67c83dabef804bc6d14f416f049";

    fn original() -> Vec<u8> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(SOURCE);
        std::fs::read(path).unwrap()
    }
    fn select(target: &str, entry: &str) -> Value {
        json!({"operation":"apply_library_record","id":format!("select-{target}"),
            "arguments":{"target":target,"provider":"sample","entry":entry}})
    }
    fn valve() -> Value {
        let q = |n, unit: &str| json!({"value":n,"unit":unit});
        let mut body = create(
            "insert_component_symbol",
            "valve",
            0,
            json!({
                "from_node":"origin","to_node":"end","geometry_source":"Invented size",
                "stiffness_behaviour_reference":"Invented behaviour",
                "rigid_body_length":q(2.,"m"),"end_a_size":q(200.,"mm"),"end_b_size":q(100.,"mm"),
                "component_weight":q(500.,"N"),"centre_of_gravity_x":q(1.,"m"),
                "centre_of_gravity_y":q(-5.,"mm"),"centre_of_gravity_z":q(0.,"in")
            }),
        );
        body["arguments"]["record"] = json!("valve");
        body
    }
    fn confirm(id: &str, field: &str) -> Value {
        json!({"operation":"confirm_value","id":"approve-field","arguments":{"target":id,"field":field}})
    }

    #[test]
    fn apply_each_actual_record_and_keep_its_file_version_digest_and_row_separate_from_the_author()
    {
        let list = catalogue();
        let bytes = original();
        let document: Value = serde_json::from_slice(&bytes).unwrap();
        let steps = [
            select("fitting", "bend-factors"),
            select("original-factors", "directional"),
            select("valve", "valve-spring"),
            select("section", "section-size"),
            select("material", "material-elasticity"),
        ];
        for actor in AUTHORS {
            let mut sources = Sources::default();
            sources.add_library("sample", SOURCE, &bytes).unwrap();
            let mut editor = Editor::new(&list, held::document(), ())
                .unwrap()
                .with_sources(sources);
            apply(&mut editor, Author::Person, &valve());
            let prior = editor.model().clone();
            let mut single = editor.clone();
            let changes = apply(&mut editor, actor, &json!(steps));
            for (step, change) in steps.iter().zip(&changes) {
                apply(&mut single, actor, step);
                let name = step["arguments"]["entry"].as_str().unwrap();
                let expected = Origin::Library {
                    file: SOURCE.into(),
                    version: "trial-4".into(),
                    content_sha256: DIGEST.into(),
                    record: name.into(),
                };
                let fields = document["records"][name]["values"].as_object().unwrap();
                let after = editor.model().get(&change.target).unwrap();
                let before = prior.get(&change.target).unwrap();
                assert_eq!(after.source, before.source);
                assert_eq!(after.kept, before.kept);
                assert_eq!(&change.records[0].before.as_ref().unwrap().record, before);
                assert_eq!(&change.records[0].after.as_ref().unwrap().record, after);
                assert_eq!(change.entries.len(), fields.len());
                for (key, raw) in fields {
                    let expected_value = serde_json::from_value(raw.clone()).unwrap();
                    let entry = &change.entries[key];
                    assert_eq!(entry.value, expected_value, "{name}.{key}");
                    assert_eq!(entry.source.origin, expected, "{name}.{key}");
                    assert_eq!(entry.source.author, actor);
                    assert_eq!(entry.source.pending, actor == Author::Assistant);
                    assert_eq!(after.fields[key].entered.as_ref(), Some(entry));
                }
            }
            assert_eq!(single.model().stored(), editor.model().stored());
            let mut reopened =
                Editor::new(&list, Model::open(editor.model().stored()).unwrap(), ()).unwrap();
            let stored = reopened.model().stored().to_owned();
            reject(&mut reopened, actor, &steps[0]);
            for (id, field) in [
                ("fitting", "flexibility_in_plane"),
                ("original-factors", "out_of_plane"),
                ("valve", "linear_stiffness"),
            ] {
                apply(&mut reopened, Author::Assistant, &confirm(id, field));
            }
            assert_eq!(reopened.model().stored(), stored);
            let confirm = confirm("fitting", "flexibility_in_plane");
            apply(&mut reopened, Author::Person, &confirm);
            let row = reopened.model().get("fitting").unwrap();
            let chosen = &row.fields["flexibility_in_plane"]
                .entered
                .as_ref()
                .unwrap()
                .source;
            assert_eq!(
                chosen.origin,
                changes[0].entries["flexibility_in_plane"].source.origin
            );
            assert_eq!(chosen.confirmation.is_some(), actor == Author::Assistant);
            assert!(!chosen.pending);
            assert_eq!(
                row.fields["flexibility_out_of_plane"]
                    .entered
                    .as_ref()
                    .unwrap()
                    .source
                    .pending,
                actor == Author::Assistant
            );
        }
    }

    #[test]
    fn equal_file_names_and_versions_cannot_alias_distinct_library_bytes() {
        let list = catalogue();
        let bytes = original();
        let modified = std::str::from_utf8(&bytes).unwrap().replace("1.75", "1.95");
        let changed_digest = open_pipe_stress_operation_applier::sha256_hex(&modified);
        assert_ne!(changed_digest, DIGEST);
        for actor in AUTHORS {
            let mut sources = Sources::default();
            sources.add_library("sample", SOURCE, &bytes).unwrap();
            sources
                .add_library("other", SOURCE, modified.as_bytes())
                .unwrap();
            assert!(sources
                .add_library("sample", SOURCE, modified.as_bytes())
                .is_err());
            let mut editor = Editor::new(&list, held::document(), ())
                .unwrap()
                .with_sources(sources);
            let step = select("fitting", "bend-factors");
            let first = apply(&mut editor, actor, &step);
            let mut second = step.clone();
            second["arguments"]["provider"] = json!("other");
            let next = apply(&mut editor, actor, &second);
            for (receipt, digest) in [(&first, DIGEST), (&next, changed_digest.as_str())] {
                assert_eq!(
                    receipt[0].entries["flexibility_in_plane"].source.origin,
                    Origin::Library {
                        file: SOURCE.into(),
                        version: "trial-4".into(),
                        content_sha256: digest.into(),
                        record: "bend-factors".into()
                    }
                );
            }
            assert_eq!(
                editor
                    .model()
                    .get("fitting")
                    .unwrap()
                    .quantity("flexibility_in_plane")
                    .unwrap()
                    .value,
                1.95
            );
            assert_eq!(
                first[0].entries["flexibility_out_of_plane"],
                next[0].entries["flexibility_out_of_plane"]
            );
            for bad in [
                select("fitting", "unknown"),
                select("fitting", "material-elasticity"),
                select("node", "bend-factors"),
            ] {
                reject(&mut editor, actor, &bad);
                let mut late = bad;
                late["id"] = json!("late");
                reject(&mut editor, actor, &json!([step, late]));
            }
        for (key, entry) in [
            ("", "record"),
            ("sample", " "),
            (" sample", "record"),
            ("sample", "record "),
        ] {
            let bad = json!({"id":"pick","operation":"apply_library_record",
                "arguments":{"target":"fitting","provider":key,"entry":entry}});
            assert!(reject(&mut editor, actor, &bad).contains("Arguments do not match"));
        }
            for key in [
                "origin",
                "file",
                "version",
                "content_sha256",
                "record",
                "kept",
                "values",
                "approval",
                "actor",
                "source",
            ] {
                let mut invalid = step.clone();
                invalid["arguments"][key] = json!("claimed");
                reject(&mut editor, actor, &invalid);
            }
        }
    }

    #[test]
    fn library_values_cannot_replace_placement_identity_or_half_a_directional_pair() {
        let mut sources = Sources::default();
        for key in ["", " ", " key", "key "] {
            assert!(sources.add_library(key, SOURCE, &original()).is_err());
        }
        for (name, data) in [
            (SOURCE, vec![255]),
            ("", original()),
            (" ", original()),
            ("/Users/person/pipes.json", original()),
            (r"pipes\library.json", original()),
            ("..", original()),
            (SOURCE, b"{".to_vec()),
            (
                SOURCE,
                br#"{"version":"v","version":"v2","records":{}}"#.to_vec(),
            ),
        ] {
            assert!(sources.add_library("slot", name, &data).is_err());
        }
        let q = |n, unit: &str| json!({"value":n,"unit":unit});
        for (kind, values) in [
            ("material", json!({"provenance":"Cannot supply an origin"})),
            ("bend", json!({"stiffness_scale":q(2.,"1"),"modifier_source":"Invalid family"})),
            ("unknown", json!({"name":"Unrecognized"})),
            ("section", json!({})),
            ("material", json!({"kept":true})),
            ("material", json!({"elastic_modulus":q(1.,"m")})),
            ("material", json!({"elastic_modulus":q(-1.,"GPa")})),
            ("section", json!({"material":"other"})),
            ("section", json!({"notes":"not a section property"})),
            ("intensification", json!({"place":"end"})),
            ("intensification", json!({"in_plane":q(1.5,"1")})),
            ("bend", json!({"from_node":"origin"})),
            ("bend", json!({"geometry_source":true})),
            ("valve", json!({"modifier_source":" "})),
            ("valve", json!({"linear_stiffness":q(0.,"N/m")})),
            ("pipe", json!({"to_node":"end"})),
            ("support", json!({"family":"guide"})),
            ("node", json!({"name":"Overwrite"})),
        ] {
            let raw = json!({"version":"v1","records":{"r":{"kind":kind,"values":values}}});
            assert!(
                sources
                    .add_library("slot", SOURCE, raw.to_string().as_bytes())
                    .is_err(),
                "{raw}"
            );
        }
        for raw in [
            json!({"version":"v1","records":{}}),
            json!({"version":" ","records":{"r":{"kind":"material","values":{"name":"Test"}}}}),
            json!({"version":"v1","records":{" r":{"kind":"material","values":{"name":"Test"}}}}),
            json!({"version":"v1","records":{"":{"kind":"material","values":{"name":"Test"}}}}),
            json!({"version":"v1","records":{"r":{"kind":"material","origin":"person","values":{"name":"Test"}}}}),
        ] {
            assert!(
                sources
                    .add_library("slot", SOURCE, raw.to_string().as_bytes())
                    .is_err(),
                "{raw}"
            );
        }
        sources.add_library("slot", SOURCE, &original()).unwrap();
    }

    #[test]
    fn an_imported_record_names_its_file_without_a_folder() {
        let list = catalogue();
        let mut editor = Editor::new(&list, held::document(), ()).unwrap();
        let before = editor.model().stored().to_owned();
        let q = |n: f64| json!({"value":n,"unit":"mm"});
        let node = create("create_node", "surveyed", 0, json!({"x":q(1.),"y":q(2.),"z":q(3.)}));
        let node = node.to_string();
        for file in ["/Users/person/rows.json", r"work\rows.json"] {
            let refusal = editor
                .import_record(Author::Person, "read", file, "row-7", &node)
                .unwrap_err();
            assert!(refusal.contains("a name without a folder"), "{refusal}");
            assert_eq!(editor.model().stored(), before);
        }
        editor
            .import_record(Author::Person, "read", "rows.json", "row-7", &node)
            .unwrap();
    }

    #[test]
    fn property_selection_uses_the_carried_family_rules_and_editor_checks_the_result() {
        let q = |n, unit: &str| json!({"value":n,"unit":unit});
        let mut inputs = Sources::default();
        let valid = json!({"version":"v","records":{
            "elastic":{"kind":"material","values":{"name":"Invented material","expansion_coefficient":q(1e-5,"1/K")}},
            "section":{"kind":"section","values":{"name":"Invented section","outside_diameter":q(0.24,"m"),"wall_thickness":q(120.,"mm")}},
            "bend":{"kind":"bend","values":{"name":"Selection","geometry_source":"Invented dimensions","radius":q(1.,"m"),"angle":q(150.,"deg")}},
            "branch":{"kind":"branch","values":{"geometry_source":"Invented branch","header_size":q(100.,"mm"),"run_size":q(0.3,"m"),
                "connection_angle":q(60.,"deg"),"reinforcement_area":q(0.0001,"m^2"),"flexibility_factor":q(1.1,"1"),"modifier_source":"Stated factor"}},
            "rigid":{"kind":"reducer","values":{"geometry_source":"Invented reducer","rigid_body_length":q(200.,"mm"),
                "end_a_size":q(0.1,"m"),"end_b_size":q(0.08,"m"),"component_weight":q(120.,"N")}},
            "joint":{"kind":"expansion_joint","values":{"geometry_source":"Invented joint","effective_area":q(0.1,"m^2"),"movement_limit":q(30.,"mm")}}
        }});
        inputs
            .add_library("sample", SOURCE, valid.to_string().as_bytes())
            .unwrap();
        let list = catalogue();
        let mut base = Editor::new(&list, held::document(), ())
            .unwrap()
            .with_sources(inputs);
        for actor in AUTHORS {
            let mut editor = base.clone();
            let material = select("material", "elastic");
            let apply_section = select("section", "section");
            reject(&mut editor, actor, &apply_section);
            reject(&mut editor, actor, &json!([material, apply_section]));
            reject(&mut editor, actor, &select("fitting", "bend"));
            apply(&mut editor, actor, &material);
            assert_eq!(
                editor
                    .model()
                    .get("material")
                    .unwrap()
                    .quantity("expansion_coefficient")
                    .unwrap()
                    .value,
                1e-5
            );
        }
        reject(&mut base, Author::Person, &select("node", "branch"));
    }

    #[test]
    fn a_library_cannot_mix_modifiers_with_a_stale_source_or_give_a_body_weight_to_a_bend() {
        let q = |value, unit: &str| json!({"value":value,"unit":unit});
        let mut sources = Sources::default();
        let record = |kind: &str, values: Value| json!({"version":"v1","records":{"item":{"kind":kind,"values":values}}});
        for (kind, values) in [
            (
                "bend",
                json!({"flexibility_in_plane":q(2.4,"1"),"modifier_source":"Partial"}),
            ),
            (
                "bend",
                json!({"flexibility_out_of_plane":q(2.4,"1"),"modifier_source":"Partial"}),
            ),
            (
                "bend",
                json!({"flexibility_in_plane":q(1.25,"1"),"flexibility_out_of_plane":q(1.4,"1")}),
            ),
            ("branch", json!({"flexibility_factor":q(2.,"1")})),
            ("valve", json!({"linear_stiffness":q(20.,"N/m")})),
            ("flange", json!({"rotational_stiffness":q(30.,"N*m/rad")})),
            ("valve", json!({"stiffness_scale":q(2.,"1")})),
            ("valve", json!({"component_weight":q(-1.,"kg")})),
        ] {
            let spec = record(kind, values);
            assert!(
                sources
                    .add_library("trial", SOURCE, spec.to_string().as_bytes())
                    .is_err(),
                "{spec}"
            );
        }
        for kind in ["bend", "branch", "tee", "expansion_joint"] {
            let spec = record(kind, json!({"component_weight":q(50.,"N")}));
            assert!(
                sources
                    .add_library("trial", SOURCE, spec.to_string().as_bytes())
                    .is_err(),
                "{spec}"
            );
        }
    }

    #[test]
    fn rigid_weight_keeps_the_selected_mass_or_force_unit_and_scaling_source() {
        let list = catalogue();
        let mut sources = Sources::default();
        let data = json!({"version":"trial-2","records":{
            "mass":{"kind":"valve","values":{"component_weight":{"value":65.,"unit":"kg"},
                "stiffness_scale":{"value":1.5,"unit":"1"},"modifier_source":"Scale reference"}},
            "force":{"kind":"valve","values":{"component_weight":{"value":640.,"unit":"N"}}}
        }});
        sources
            .add_library("sample", SOURCE, data.to_string().as_bytes())
            .unwrap();
        let base = Editor::new(&list, held::document(), ())
            .unwrap()
            .with_sources(sources);
        for actor in AUTHORS {
            let mut editor = base.clone();
            apply(&mut editor, actor, &valve());
            for (id, value, unit) in [("mass", 65., "kg"), ("force", 640., "N")] {
                let change = apply(&mut editor, actor, &select("valve", id));
                let valve = editor.model().get("valve").unwrap();
                let weight = valve.quantity("component_weight").unwrap();
                assert_eq!((weight.value, weight.unit.as_str()), (value, unit));
                assert_eq!(valve.quantity("stiffness_scale").unwrap().value, 1.5);
                assert_eq!(valve.text("modifier_source"), Some("Scale reference"));
                assert_eq!(change[0].entries["component_weight"].source.author, actor);
                assert_eq!(
                    change[0].entries["component_weight"].source.pending,
                    actor == Author::Assistant
                );
            }
        }
    }
}
