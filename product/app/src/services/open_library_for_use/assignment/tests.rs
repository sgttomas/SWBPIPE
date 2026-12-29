use super::*;
use crate::memory_pool::{MemoryPool, test_host::ScriptedHost};
use crate::services::{State, open_library_for_use::prepare};
use serde_json::json;
use std::{fs, path::PathBuf};
use swbpipe_model_records::model::Origin;
use swbpipe_rules::pack_file;

mod dimensions;

fn document(dimension: &str, unit: &str) -> Value {
    json!({
        "grammar_version":"1.1.0","metadata":{"name":"Invented rules","rule_pack_version":"R"},
        "required_inputs":[{"input_id":"held","name":"not a field","source_kind":"private_library_value",
            "quantity_intent":{"dimension":dimension,"unit_ref":unit}}],
        "check_definitions":[{"check_id":"trial","category_ref":{"ref_type":"stress_category","ref_id":"group"},
            "formula_ref":{"ref_type":"formula","ref_id":"sum"},
            "required_input_refs":[{"ref_type":"required_input","ref_id":"held"}]}]
    })
}

fn pack(dimension: &str, unit: &str) -> Pack {
    Pack::draft(&document(dimension, unit)).unwrap()
}

fn choice(instance: &str, record: &str, field: &str) -> Assignment {
    serde_json::from_value(
        json!({"instance":instance,"record":record,"field":field,"input_id":"held"}),
    )
    .unwrap()
}

struct Trial {
    pool: Arc<MemoryPool>,
    path: PathBuf,
}

impl Trial {
    fn new() -> Self {
        let mut id = [0; 16];
        getrandom::fill(&mut id).unwrap();
        let dir = std::env::temp_dir().join(format!("rule-input-{:x}", u128::from_be_bytes(id)));
        fs::create_dir(&dir).unwrap();
        Self {
            pool: MemoryPool::new(ScriptedHost::normal()),
            path: dir.join("Birds.json"),
        }
    }

    fn open(&self, state: &mut State, bytes: &str) -> String {
        fs::write(&self.path, bytes).unwrap();
        let grant = self.pool.acquire_interactive_capped(16384).unwrap();
        let staged = prepare(&self.path, grant).unwrap();
        let reply = (staged.publish)(state).unwrap();
        reply["instance"].as_str().unwrap().to_owned()
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        fs::remove_dir_all(self.path.parent().unwrap()).unwrap();
    }
}

const MIXED: &str = r#"{"version":" 3 ","records":{
   "Plover":{"kind":"hanger","family":"variable_spring_hanger","values":{
       "cold_load":{"value":0.875,"unit":"kN","source":"same"},
       "hot_load":{"value":0.875,"unit":"kN","source":"same"},
       "spring_stiffness":{"value":7100,"unit":"N/m","source":" Δ\u0000note ","dof":"UY"},
       "variation_limit":{"value":-0.0,"unit":"1","source":"Invented limit"}}},
   "Bad note":{"kind":"section","values":{"wall_thickness":{"value":1,"unit":"in","source":" "}}},
   "No source":{"kind":"material","values":{"datum_temperature":{"value":20,"unit":"degC"}}},
   "Bad axis":{"kind":"hanger","family":"variable_spring_hanger","values":{
       "spring_stiffness":{"value":7100,"unit":"N/m","source":"Invented","dof":"RY"}}}
}}"#;

#[test]
fn accepts_only_the_four_literal_names() {
    let repeated = r#"{"instance":"copy","record":"Plover","field":"cold_load","input_id":"held","f\u0069eld":"hot_load"}"#;
    assert!(serde_json::from_str::<Assignment>(repeated).is_err());
    let valid = json!({"instance":"copy","record":"Plover","field":"hot_load","input_id":"held"});
    for name in ["instance", "record", "field", "input_id"] {
        let mut bad = valid.clone();
        bad.as_object_mut().unwrap().remove(name);
        assert!(serde_json::from_value::<Assignment>(bad.clone()).is_err());
        for value in [Value::Null, json!(1), json!(""), json!("x\0y")] {
            bad[name] = value;
            assert!(serde_json::from_value::<Assignment>(bad.clone()).is_err());
        }
    }
    for name in [
        "value",
        "unit",
        "note",
        "dof",
        "file",
        "path",
        "source",
        "content_sha256",
    ] {
        let mut bad = valid.clone();
        bad[name] = json!("untrusted");
        assert!(serde_json::from_value::<Assignment>(bad).is_err());
    }
    assert!(
        serde_json::from_value::<Assignment>(json!(["held", "copy", "Plover", "hot_load"]))
            .is_err()
    );
}

#[test]
fn rule_intent_does_not_rewrite_the_field_source_or_unit() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(&mut state, MIXED);
    let copies = state.get::<Libraries>();
    let spring = choice(&id, "Plover", "spring_stiffness");
    for intent in ["linear_stiffness", "force_per_length"] {
        let rules = pack(intent, "N/m");
        let selected = resolve(copies, &rules, &spring).unwrap();
        assert_eq!(selected.kind(), LibraryKind::Hanger);
        assert_eq!(selected.field(), "spring_stiffness");
        assert_eq!(selected.quantity().source, " Δ\0note ");
        assert_eq!(selected.quantity().dof.as_deref(), Some("UY"));
        assert_eq!(selected.value().value, 7100.);
        assert_eq!(selected.value().unit, "N/m");
        let Origin::Library {
            record,
            file,
            version,
            content_sha256,
        } = selected.origin()
        else {
            panic!()
        };
        assert_eq!(record, "Plover");
        assert_eq!(file, "Birds.json");
        assert_eq!(version, " 3 ");
        assert_eq!(content_sha256, copies[&id].library.content_sha256());
    }
    let force = pack("force", "N");
    assert_eq!(resolve(copies, &force, &spring).err(), Some(Refusal::Unit));
    let raw = resolve(copies, &force, &choice(&id, "Plover", "cold_load"))
        .unwrap()
        .value();
    assert_eq!(raw.input_id, "held");
    assert_eq!((raw.value, raw.unit.as_str()), (0.875, "kN"));
    let cold = choice(&id, "Plover", "cold_load");
    for symbol in ["", "lbf"] {
        assert!(resolve(copies, &pack("force", symbol), &cold).is_ok());
    }
    assert_eq!(
        resolve(copies, &pack("force", "invented-force"), &cold).err(),
        Some(Refusal::Unit)
    );
    let ratio = pack("dimensionless", "1");
    let zero = resolve(copies, &ratio, &choice(&id, "Plover", "variation_limit"))
        .unwrap()
        .value();
    assert_eq!(zero.value.to_bits(), (-0.0_f64).to_bits());
    assert_eq!(zero.unit, "1");
    for (record, field) in [
        ("Bad note", "wall_thickness"),
        ("No source", "datum_temperature"),
        ("Bad axis", "spring_stiffness"),
        ("plover", "cold_load"),
    ] {
        assert_eq!(
            resolve(copies, &force, &choice(&id, record, field)).err(),
            Some(Refusal::Record)
        );
    }
    assert_eq!(
        resolve(copies, &force, &choice(&id, "Plover", "Cold_load")).err(),
        Some(Refusal::Field)
    );
}

#[test]
fn the_declared_input_and_checked_pack_source_must_still_match() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(&mut state, MIXED);
    let copies = state.get::<Libraries>();
    let cold = choice(&id, "Plover", "cold_load");
    let document = document("force", "N");
    let bytes = pack_file::encode(&document).unwrap();
    let saved = pack_file::decode("Criteria.json", &bytes).unwrap();
    let bound = resolve(copies, &saved, &cold).unwrap().associate();
    let mut padded = bytes.clone();
    padded.push(b' ');
    for changed in [
        saved.edited(&document).unwrap(),
        Pack::draft(&document).unwrap(),
        pack_file::decode("Other.json", &bytes).unwrap(),
        pack_file::decode("Criteria.json", &padded).unwrap(),
    ] {
        assert_eq!(
            saved.source().working_sha256,
            changed.source().working_sha256
        );
        assert_eq!(
            bound.revalidate(copies, &changed, &cold).err(),
            Some(Refusal::Changed)
        );
    }
    let mut unused = document.clone();
    unused["check_definitions"][0]["required_input_refs"] = json!([]);
    let mut absent = document.clone();
    absent.as_object_mut().unwrap().remove("required_inputs");
    let mut named = document.clone();
    named["required_inputs"][0]["source_kind"] = json!("owner_design_basis");
    named["required_inputs"][0]["supplied_value"] = json!({"value":875,"unit_ref":"N"});
    for different in [absent, unused, named] {
        let pack = Pack::draft(&different).unwrap();
        assert_eq!(resolve(copies, &pack, &cold).err(), Some(Refusal::Input));
    }
    let mut label = cold.clone();
    label.input_id = "not a field".into();
    assert_eq!(resolve(copies, &saved, &label).err(), Some(Refusal::Input));
}

#[test]
fn same_labels_equal_fields_and_reused_handles_do_not_transfer_access() {
    let trial = Trial::new();
    let mut state = State::default();
    let mut other = State::default();
    let id = trial.open(&mut state, MIXED);
    let same = trial.open(&mut state, MIXED);
    let foreign = trial.open(&mut other, MIXED);
    let replacement = trial.open(&mut state, &MIXED.replace("0.875", "1.125"));
    fs::remove_file(&trial.path).unwrap();
    let copies = state.get::<Libraries>();
    let cold = choice(&id, "Plover", "cold_load");
    let pack = pack("force", "N");
    let selected = resolve(copies, &pack, &cold).unwrap();
    let association = selected.associate();
    assert!(association.uses(&id));
    assert!(!association.uses(&same));
    assert_eq!(
        association
            .revalidate(copies, &pack, &cold)
            .unwrap()
            .value()
            .value,
        0.875
    );
    let hot = choice(&id, "Plover", "hot_load");
    assert_eq!(
        resolve(copies, &pack, &hot).unwrap().quantity(),
        selected.quantity()
    );
    let later = choice(&replacement, "Plover", "cold_load");
    let different = resolve(copies, &pack, &later).unwrap();
    assert_ne!(selected.origin(), different.origin());
    assert_eq!(different.value().value, 1.125);
    for changed in [hot, choice(&same, "Plover", "cold_load"), later] {
        assert_eq!(
            association.revalidate(copies, &pack, &changed).err(),
            Some(Refusal::Changed)
        );
    }
    assert_eq!(
        association
            .revalidate(other.get::<Libraries>(), &pack, &cold)
            .err(),
        Some(Refusal::Closed)
    );
    assert_eq!(
        resolve(copies, &pack, &choice(&foreign, "Plover", "cold_load")).err(),
        Some(Refusal::Closed)
    );
    let before = trial.pool.reserved_total();
    copies.remove(&id);
    assert!(trial.pool.reserved_total() < before);
    assert_eq!(
        association.revalidate(copies, &pack, &cold).err(),
        Some(Refusal::Closed)
    );
    // Why: Force even a repeated opaque identifier to refer to different native ownership.
    let next = copies.remove(&same).unwrap();
    copies.insert(id, next);
    assert!(resolve(copies, &pack, &cold).is_ok());
    assert_eq!(
        association.revalidate(copies, &pack, &cold).err(),
        Some(Refusal::Changed)
    );
    drop((state, other));
    assert_eq!(trial.pool.reserved_total(), 0);
}

#[test]
fn taking_a_field_does_not_convert_material_section_or_component_data() {
    let trial = Trial::new();
    let mut state = State::default();
    let id = trial.open(
        &mut state,
        include_str!("../../../../tests/fixtures/library-inspection.json"),
    );
    let copies = state.get::<Libraries>();
    for (record, field, kind, dimension, intended, amount, unit, note) in [
        (
            "Alder",
            "elastic_modulus",
            LibraryKind::Material,
            "stress",
            "Pa",
            147.5,
            "GPa",
            "Invented coupon A",
        ),
        (
            "Finch",
            "wall_thickness",
            LibraryKind::Section,
            "length",
            "mm",
            0.25,
            "in",
            "Invented gauge E",
        ),
        (
            "Oriole",
            "radius",
            LibraryKind::Component,
            "length",
            "m",
            171.25,
            "mm",
            "Invented bend",
        ),
    ] {
        let rules = pack(dimension, intended);
        let assignment = choice(&id, record, field);
        let selected = resolve(copies, &rules, &assignment).unwrap();
        assert_eq!(selected.kind(), kind);
        assert_eq!(selected.quantity().source, note);
        assert!(selected.quantity().dof.is_none());
        let value = selected.value();
        assert_eq!(value.value, amount);
        assert_eq!(value.unit, unit);
    }
}
