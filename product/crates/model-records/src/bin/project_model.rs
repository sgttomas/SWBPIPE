use open_pipe_stress_canonical_json::model::definition::{Form, MODEL};
use open_pipe_stress_canonical_json::model::projection::{tool_schema, window_types};
use std::env;
use std::path::Path;

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [kind, folder] = args.as_slice() else {
        panic!("expected a projection and output directory");
    };
    let schema = tool_schema();
    let (name, data) = match kind.to_str() {
        Some("model-types") => {
            std::fs::write(Path::new(folder).join("references.ts"), references()).unwrap();
            ("model.d.ts", window_types(&schema))
        }
        Some("tool-schemas") => (
            "model.schema.json",
            format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
        ),
        _ => panic!("unknown model projection"),
    };
    std::fs::write(Path::new(folder).join(name), data).unwrap();
}

// Why: The declarations erase the distinction between an identity and ordinary text.
fn references() -> String {
    let mut rows = Vec::new();
    for (kind, record) in &MODEL.records {
        for (field, name) in &record.fields {
            let domain = &MODEL.types[name];
            let shape = match domain.form {
                Form::Reference => "scalar",
                Form::References => "list",
                _ => continue,
            };
            rows.push((kind, field, shape, domain.offer.is_some()));
        }
    }
    let data = serde_json::to_string(&rows).unwrap();
    format!("export const references: readonly (readonly [string, string, \"scalar\" | \"list\", boolean])[] = {data};\n")
}
