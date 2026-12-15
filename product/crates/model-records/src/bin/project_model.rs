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
        Some("model-types") => ("model.d.ts", window_types(&schema)),
        Some("tool-schemas") => (
            "model.schema.json",
            format!("{}\n", serde_json::to_string_pretty(&schema).unwrap()),
        ),
        _ => panic!("unknown model projection"),
    };
    std::fs::write(Path::new(folder).join(name), data).unwrap();
}
