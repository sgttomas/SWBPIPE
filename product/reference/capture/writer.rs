// Appended to product_physics in the disposable test build only.
mod number;
fn absent<T>(field: &Authored<T>) -> bool {
    !field.is_authored()
}

impl<T: Serialize> Serialize for Authored<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.value().serialize(s)
    }
}

impl Serialize for document_members::DirectionInput {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Vector([x, y, z]) => serde_json::json!({"x": x, "y": y, "z": z}).serialize(s),
            Self::Invalid => s.serialize_none(),
        }
    }
}

pub fn capture_request(request: &LinearStaticPreviewRequest) -> serde_json::Value {
    let mut wire = serde_json::to_value(request).unwrap();
    for (i, laws) in request.model.material_expansion_laws.iter().enumerate() {
        if laws.is_authored() {
            wire["model"]["materials"][i]["expansion_laws"] = serde_json::json!(laws);
        }
    }
    for &i in &request.model.request_material_expansion_laws {
        wire["materials"][i]["expansion_laws"] = serde_json::Value::Null;
    }
    for case in wire["model"]["load_cases"].as_array_mut().unwrap() {
        if let Some(wind) = case.pointer_mut("/equivalent_static/wind").and_then(serde_json::Value::as_object_mut) {
            for field in ["exposed_pipe_refs", "exposed_spans"] {
                if wind.remove(&format!("{field}_authored")).unwrap() == false && wind[field] == serde_json::json!([]) {
                    wind.remove(field);
                }
            }
        }
    }
    for combo in wire["model"]["combinations"].as_array_mut().unwrap() {
        for term in combo["terms"].as_array_mut().unwrap() {
            let fields = term.as_object_mut().unwrap();
            if fields.remove("load_case_absent").unwrap() == true {
                fields.remove("load_case");
            }
        }
    }
    wire
}

fn log_typed(request: &LinearStaticPreviewRequest, mode: PreviewSolverMode) {
    use std::io::Write;
    let Some(dir) = std::env::var_os("SWB_CAPTURE") else { return };
    let pid = std::process::id();
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("");
    let binary = std::env::current_exe().unwrap();
    let wire = capture_request(request);
    let bytes = serde_json::to_vec(&wire).unwrap();
    let back: LinearStaticPreviewRequest = match serde_json::from_slice(&bytes) {
        Ok(decoded) => decoded,
        Err(_) => number::read(serde_json::from_slice(&bytes).unwrap()).unwrap(),
    };
    assert_eq!(wire, capture_request(&back), "wire changed in {test}");
    assert_eq!(format!("{request:?}"), format!("{back:?}"), "request changed in {test}");
    let event = serde_json::json!({
        "test": test, "thread": format!("{:?}", thread.id()), "mode": format!("{mode:?}"), "request": wire,
        "binary": binary.file_name().unwrap().to_str().unwrap(),
        "python": std::env::var("SWB_PYTHON_TEST").unwrap_or_default(),
    });
    let mut line = serde_json::to_vec(&event).unwrap();
    line.push(b'\n');
    let path = std::path::Path::new(&dir);
    let append = |suffix: &str, data: &[u8]| {
        std::fs::OpenOptions::new().create(true).append(true)
            .open(path.join(format!("{pid}.{suffix}"))).unwrap().write_all(data).unwrap()
    };
    use sha2::Digest;
    append("calls", format!("{:x}\n", sha2::Sha256::digest(&line)).as_bytes());
    append("typed", &line);
}
