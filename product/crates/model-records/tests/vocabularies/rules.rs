use open_pipe_stress_canonical_json::document_validator::*;
use serde_json::Value;

#[test]
fn rules_vocabulary_matches_the_record_validator() {
    use open_pipe_stress_rule_pack_document::{compute_rule_pack_checksum, CHECKSUM_PAYLOAD_EXCLUDES};
    assert_eq!(RULE_PACK_CHECKSUM_PAYLOAD_EXCLUDES.as_slice(), CHECKSUM_PAYLOAD_EXCLUDES);

    let pack: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/product_preview/invented_demo_rule_pack.json"
    ))
    .unwrap();
    let project = |record: &Value| -> Value {
        Value::Object(
            RULE_PACK_CHECKSUM_MEMBERS
                .iter()
                .map(|member| (member.to_string(), record.get(*member).cloned().unwrap_or(Value::Null)))
                .collect(),
        )
    };
    let stored = project(&pack["checksums"]["rule_pack_checksum"]);
    let computed = project(&serde_json::to_value(compute_rule_pack_checksum(&pack).unwrap()).unwrap());
    for record in [&stored, &computed] {
        assert!(record.as_object().unwrap().values().all(|value| !value.is_null()), "{record}");
    }
    for checksum in [stored, computed] {
        let mut d: Value = serde_json::from_str(include_str!(
            "../../../../../fixtures/model_document/invented_every_slot_model.json"
        )).unwrap();
        d["rule_pack_refs"][0]["rule_pack_id"] = pack["metadata"]["rule_pack_id"].clone();
        d["rule_pack_refs"][0]["rule_pack_version"] = pack["metadata"]["rule_pack_version"].clone();
        d["rule_pack_refs"][0]["checksum"] = checksum.clone();
        d["rule_pack_refs"][0]["redistribution_status"] = pack["classification"]["redistribution_status"].clone();
        assert!(validate_historical_slots(&d).is_empty());
        assert!(has_blocking(&validate_model_document(&d)));
    }
}
