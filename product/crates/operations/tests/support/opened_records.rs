//! An invented native library input for the installed operation examples.
use open_pipe_stress_operation_applier::editor::Sources;

pub fn sources() -> Sources {
    let mut sources = Sources::default();
    sources
        .add_library(
            "sample",
            "opened-library.json",
            include_bytes!("../fixtures/opened-library.json"),
        )
        .unwrap();
    sources
}
