//! Invented headless cantilever. No values here are product defaults.
use open_pipe_stress_canonical_json::model::*;

pub fn source() -> Attribution {
    Attribution {
        origin: Origin::Entered {},
        author: Author::Person,
        pending: false,
        confirmation: None,
        note: Some("Invented cantilever input".into()),
    }
}

pub fn row(kind: &str, id: &str) -> Record {
    Record {
        id: id.into(),
        kind: kind.into(),
        source: source(),
        fields: Default::default(),
        kept: Vec::new(),
    }
}

pub fn set(record: &mut Record, name: &str, data: Datum) {
    let entry = Entry {
        value: data,
        source: source(),
    };
    record.fields.insert(
        name.into(),
        Field {
            entered: Some(entry),
            offered: None,
        },
    );
}

pub fn q(record: &mut Record, name: &str, value: f64, unit: &str) {
    set(
        record,
        name,
        Datum::Quantity(Quantity {
            value,
            unit: unit.into(),
        }),
    );
}

pub fn text(record: &mut Record, name: &str, value: &str) {
    set(record, name, Datum::Text(value.into()));
}

pub fn list(record: &mut Record, name: &str, values: &[&str]) {
    set(
        record,
        name,
        Datum::List(values.iter().map(|s| s.to_string()).collect()),
    );
}

pub fn properties() -> Draft {
    let mut project = row("project", "cantilever");
    text(&mut project, "up", "+Z");
    text(&mut project, "pressure_treatment", "exact_pressure_v3");
    text(&mut project, "shear_model", "euler_bernoulli");
    text(
        &mut project,
        "invented_values_statement",
        "All values in this test are invented.",
    );
    let mut material = row("material", "material");
    text(
        &mut material,
        "constitutive_basis",
        "homogeneous_isotropic_E_nu_v1",
    );
    q(&mut material, "elastic_modulus", 200_000_000_000., "Pa");
    q(&mut material, "poisson_ratio", 0.3, "1");
    let mut section = row("section", "section");
    q(&mut section, "outside_diameter", 0.2, "m");
    q(&mut section, "wall_thickness", 0.01, "m");
    q(&mut section, "corrosion_allowance", 0.0, "m");
    Draft {
        schema_version: "1.0.0".into(),
        project,
        records: vec![material, section],
    }
}

pub fn geometry(mut data: Draft) -> Draft {
    for (id, length) in [("root", 0.), ("tip", 2000.)] {
        let mut node = row("node", id);
        q(&mut node, "x", length, "mm");
        q(&mut node, "y", 0., "in");
        q(&mut node, "z", 0., "m");
        data.records.push(node);
    }
    let mut pipe = row("pipe", "pipe");
    text(&mut pipe, "from_node", "root");
    text(&mut pipe, "to_node", "tip");
    text(&mut pipe, "material", "material");
    text(&mut pipe, "section", "section");
    q(&mut pipe, "local_y_x", 0., "1");
    q(&mut pipe, "local_y_y", 1., "1");
    q(&mut pipe, "local_y_z", 0., "1");
    let mut anchor = row("support", "anchor");
    text(&mut anchor, "node", "root");
    text(&mut anchor, "family", "anchor");
    list(
        &mut anchor,
        "restraints",
        &["UX", "UY", "UZ", "RX", "RY", "RZ"],
    );
    data.records.extend([pipe, anchor]);
    data
}

pub fn loaded(y: f64) -> Draft {
    let mut data = geometry(properties());
    let mut action = row("point_load", "tip-action");
    text(&mut action, "node", "tip");
    text(&mut action, "axes", "model");
    q(&mut action, "force_y", y, "N");
    q(&mut action, "force_z", -400., "N");
    let mut case = row("case", "case");
    text(&mut case, "category", "Cantilever check");
    list(&mut case, "loads", &["tip-action"]);
    list(&mut case, "pressure_regions", &[]);
    data.records.extend([case, action]);
    data
}

pub fn get<'a>(data: &'a mut Draft, id: &str) -> &'a mut Record {
    if data.project.id == id {
        return &mut data.project;
    }
    data.records.iter_mut().find(|r| r.id == id).unwrap()
}

pub fn suspended(family: &str) -> Draft {
    let mut data = loaded(1000.);
    let mut hanger = row("support", "hanger");
    text(&mut hanger, "family", family);
    text(&mut hanger, "node", "tip");
    text(&mut hanger, "hanger_type", family);
    text(&mut hanger, "source_reference", "invented suspension");
    q(&mut hanger, "travel", 0.25, "m");
    if family == "constant_effort_support" {
        list(&mut hanger, "restraints", &["UZ"]);
        q(&mut hanger, "constant_load", 125., "N");
    } else {
        list(&mut hanger, "restraints", &[]);
        q(&mut hanger, "installed_load", 250., "N");
        q(&mut hanger, "cold_load", 220., "N");
        q(&mut hanger, "hot_load", 190., "N");
        q(&mut hanger, "spring_stiffness", 14200., "N/m");
        text(&mut hanger, "stiffness_axis", "UZ");
    }
    data.records.push(hanger);
    data
}

pub fn behaviour(id: &str, case: &str, support: &str, choice: &str) -> Record {
    let mut setting = row("support_choice", id);
    text(&mut setting, "case", case);
    text(&mut setting, "support", support);
    text(&mut setting, "behaviour", choice);
    setting
}
