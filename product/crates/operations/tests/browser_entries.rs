// Why: A browser trap can leave a stale table selection, so each remaining export must reset it on entry.
#[test]
fn wasm_exports_run_as_outermost_entries() {
    let text = include_str!("../src/lib.rs");
    let module = &text[text.find("mod wasm_api {").expect("the wasm_api module")..];
    let module = &module[..module.find("\n}\n").expect("the wasm_api module's end")];
    assert!(module.contains("recorded_tables::entry_scope;"));
    let exports: Vec<&str> = module.split("#[wasm_bindgen]").skip(1).collect();
    let names: Vec<&str> = exports
        .iter()
        .map(|export| {
            export
                .trim_start()
                .strip_prefix("pub fn ")
                .unwrap()
                .split_once('(')
                .unwrap()
                .0
        })
        .collect();
    assert_eq!(
        names,
        [
            "validate_operation_batch_json",
            "apply_operation_batch_json",
            "validate_model_document_json",
            "preview_operating_conditions_json",
            "convert_display_quantities_json",
            "validate_operation_json",
            "apply_operation_json",
            "derived_shear_modulus_json",
            "canonical_json_string",
            "display_number_text",
            "canonical_sha256_hex",
            "canonical_json_checked_v1",
            "canonical_sha256_hex_checked_v1",
        ]
    );
    for export in exports {
        let name = export.trim_start().lines().next().unwrap_or_default();
        let body = &export[export
            .find(" {\n")
            .unwrap_or_else(|| panic!("{name}: a body"))
            + 3..];
        assert!(
            body.trim_start().starts_with("entry_scope(|| {"),
            "{name} does not run inside entry_scope"
        );
    }
}
