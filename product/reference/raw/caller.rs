// Used only in the temporary capture build. Each public or private caller
// passes through a shim. The original entry writes its own log independently.
use super::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{env, fs::OpenOptions, io::Write, panic::Location, sync::Mutex};

fn emit(stream: &str, mode: PreviewSolverMode, mut event: Value) {
    let Ok(dir) = env::var("SWB_CAPTURE") else {
        return;
    };
    event["test"] = json!(std::thread::current().name().unwrap_or(""));
    event["thread"] = json!(format!("{:?}", std::thread::current().id()));
    event["mode"] = json!(format!("{mode:?}"));
    let mut bytes = serde_json::to_vec(&event).unwrap();
    bytes.push(b'\n');
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap();
    let path = std::path::Path::new(&dir).join(format!("{}.{stream}", std::process::id()));
    OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap()
        .write_all(&bytes)
        .unwrap();
}

pub(super) fn raw(entry: &str, mode: PreviewSolverMode, input: &Value) {
    emit("raw", mode, json!({"entry": entry, "input": input}));
}

#[track_caller]
fn begin(entry: &str, mode: PreviewSolverMode, input: &Value) {
    let exe = env::current_exe().unwrap();
    let name = exe.file_stem().unwrap().to_str().unwrap();
    // Rust appends a build-specific hash to the test executable.
    let binary = name
        .rsplit_once('-')
        .filter(|(_, suffix)| suffix.len() == 16 && suffix.bytes().all(|b| b.is_ascii_hexdigit()))
        .map_or(name, |(base, _)| base);
    let site = Location::caller();
    emit(
        "caller",
        mode,
        json!({
            "entry": entry, "input": input, "binary": binary,
            "python": env::var("SWB_PYTHON_TEST").unwrap_or_default(),
            "site": format!("{}:{}", site.file(), site.line())
        }),
    );
}

fn finish(mode: PreviewSolverMode, env: &MechanicsEnvelope, typed_control: bool) {
    let mut outcome = json!({
        "mechanics": env.status.mechanics,
        "blocking": env.diagnostics.iter().filter(|d| d.severity == "blocking")
            .map(|d| (&d.code, &d.message)).collect::<Vec<_>>()
    });
    if typed_control {
        // Observe the original call before replay can add any evidence.
        outcome["diagnostics"] = json!(env.diagnostics);
        outcome["published_rows"] = json!(env.results.len());
    }
    if std::thread::current()
        .name()
        .unwrap_or("")
        .contains("j7_rf_census_rf_")
    {
        let bytes = serde_json::to_vec(&serde_json::to_value(env).unwrap()).unwrap();
        outcome["envelope_sha256"] = json!(format!("{:x}", Sha256::digest(bytes)));
    }
    emit("caller", mode, json!({"outcome": outcome}));
}

#[track_caller]
pub fn run_linear_static_preview_value_with_mode(
    request: Value,
    mode: PreviewSolverMode,
) -> Result<MechanicsEnvelope, String> {
    begin("value", mode, &request);
    let result = original::run_linear_static_preview_value_with_mode(request.clone(), mode);
    match &result {
        Ok(env) => finish(mode, env, false),
        Err(error) => {
            // Repeat refusals at their actual boundary, before any typed
            // reconstruction could drop a key or change a number's spelling.
            if error != "SOURCE_BLOCKS_FINALIZATION_FAILED" {
                let repeated = original::run_linear_static_preview_value_with_mode(request, mode);
                assert_eq!(repeated.unwrap_err(), *error);
            }
            emit("caller", mode, json!({"outcome": {"error": error}}));
        }
    }
    result
}

#[track_caller]
pub fn run_linear_static_preview_with_mode(
    request: LinearStaticPreviewRequest,
    mode: PreviewSolverMode,
) -> MechanicsEnvelope {
    let input = capture_request(&request);
    let typed_control = serde_json::to_string(&input).unwrap().contains(r#""$binary64":"#);
    begin("typed", mode, &input);
    let result = original::run_linear_static_preview_with_mode(request, mode);
    finish(mode, &result, typed_control);
    result
}

// A few white-box tests enter below the public API, with their own budget.
#[cfg(test)]
macro_rules! direct {
    ($name:ident, $entry:literal) => {
        #[track_caller]
        pub(super) fn $name(
            request: LinearStaticPreviewRequest,
            mode: PreviewSolverMode,
            capture: Option<&source_receipt::CapturedInvocation>,
            budget: &mut SourceRecoveryBudget,
        ) -> MechanicsEnvelope {
            begin($entry, mode, &capture_request(&request));
            let result = original::$name(request, mode, capture, budget);
            finish(mode, &result, false);
            result
        }
    };
}
#[cfg(test)]
direct!(run_linear_static_preview_captured, "captured");
#[cfg(test)]
direct!(run_linear_static_preview_captured_once, "once");
