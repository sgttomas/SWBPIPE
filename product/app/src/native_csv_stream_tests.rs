//! Native streaming, failure cleanup and save authority.
#![cfg(test)]
use super::*;
use serde_json::json;
use std::fs::{self, File, OpenOptions};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use swbpipe_results::reader::{Builder, Frame};

const NAME: &str = "swbpipe-results-displacement.csv";
static NEXT: AtomicU64 = AtomicU64::new(0);

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "swbpipe-csv-stream-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A host whose file writes or flushes fail after `ok_writes` writes, or whose cleanup fails.
struct FaultIo {
    mode: &'static str,
    ok_writes: usize,
}
struct FaultFile {
    file: File,
    mode: &'static str,
    left: Arc<AtomicUsize>,
}
impl Write for FaultFile {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.mode == "write" || self.mode == "cleanup" || self.mode == "identity" {
            if self.left.load(Ordering::SeqCst) == 0 {
                return Err(io::Error::other("injected write failure"));
            }
            self.left.fetch_sub(1, Ordering::SeqCst);
        }
        self.file.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.mode == "flush" {
            return Err(io::Error::other("injected flush failure"));
        }
        self.file.flush()
    }
}
impl OwnedWrite for FaultFile {
    fn identity(&self) -> io::Result<(u64, u64)> {
        if self.mode == "identity" {
            Err(io::Error::other("no identity"))
        } else {
            self.file.identity()
        }
    }
}
impl SaveIo for FaultIo {
    fn open(&self, path: &Path) -> io::Result<Box<dyn OwnedWrite>> {
        let file = OpenOptions::new().write(true).create_new(true).open(path)?;
        Ok(Box::new(FaultFile {
            file,
            mode: self.mode,
            left: Arc::new(AtomicUsize::new(self.ok_writes)),
        }))
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        if self.mode == "cleanup" {
            Err(io::ErrorKind::PermissionDenied.into())
        } else {
            HostIo.remove(path)
        }
    }
}

fn trial() -> (Plan, Held) {
    let kinds = crate::Capabilities::installed().unwrap().kinds;
    let mut builder = Builder::new(112).unwrap();
    for i in 0..112 {
        let mut row = kinds
            .get("global_nodal_displacement_y")
            .unwrap()
            .example
            .clone();
        row.value = Some(i as f64 * -1.125);
        row.id = format!("row-{i}");
        row.entity_ref = if i % 2 == 0 { "b" } else { "other" }.into();
        builder.push(row).unwrap();
    }
    let key = Identity {
        solve: "first".into(),
        state: "initial".into(),
        revision: 4,
    };
    let held = Held::new(
        key.clone(),
        Frame::open(builder.finish().unwrap()).unwrap(),
        kinds,
    )
    .unwrap();
    let query = serde_json::from_value(json!({"offset":6,"limit":3,"filter":{"entities":["b"]},
        "sort":{"column":"value","direction":"descending"}}))
    .unwrap();
    let plan = Plan {
        identity: key,
        query,
        units: DisplayUnits::Stored,
        rows: 56,
    };
    (plan, held)
}

#[test]
fn a_stream_writes_the_ordered_selection_and_never_overwrites_the_choice() {
    let dir = Scratch::new();
    let target = dir.0.join(NAME);
    let (plan, table) = trial();
    let receipt = plan.write(&table, &target, &HostIo).unwrap();
    assert_eq!(receipt.outcome, "saved");
    assert_eq!(receipt.rows, 56);
    assert_eq!(receipt.identity, table.identity());
    assert_eq!(receipt.file_name, NAME);
    let bytes = fs::read(&target).unwrap();
    assert_eq!(receipt.byte_count, bytes.len() as u64);
    assert!(bytes.starts_with(b"\xef\xbb\xbf"));
    let text = std::str::from_utf8(&bytes).unwrap();
    let lines: Vec<_> = text.lines().skip(4).collect();
    assert_eq!(lines.len(), 56);
    for (index, line) in lines.iter().enumerate() {
        assert!(line.ends_with(&format!(
            "\"row-{}\",\"Positive along model Y.\"",
            110 - 2 * index
        )));
    }
    let error = plan.write(&table, &target, &HostIo).unwrap_err();
    assert_eq!((error.code, error.stage), ("FILE_EXISTS", "open"));
    assert_eq!(fs::read(&target).unwrap(), bytes);
    assert_eq!(dir.entries(), [NAME]);
    for invalid in [Path::new("relative.csv"), Path::new("/")] {
        let error = plan.write(&table, invalid, &HostIo).unwrap_err();
        assert_eq!((error.code, error.stage), ("INVALID_DESTINATION", "choose"));
    }
    let error = plan
        .write(&table, &dir.0.join("missing/out.csv"), &HostIo)
        .unwrap_err();
    assert_eq!((error.code, error.stage), ("CREATE_NEW_FAILED", "open"));
    assert_eq!(error.cleanup, "not_needed");
    assert!(error.partial_file_name.is_none());
    #[cfg(unix)]
    {
        let link = dir.0.join("link.csv");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert_eq!(
            plan.write(&table, &link, &HostIo).unwrap_err().code,
            "FILE_EXISTS"
        );
        assert_eq!(fs::read(&target).unwrap(), bytes);
    }
}

#[test]
fn disk_failures_end_the_stream_with_a_truthful_cleanup() {
    let (mut plan, table) = trial();
    for (mode, code, stage, cleanup) in [
        ("write", "WRITE_FAILED", "stream", "removed"),
        ("flush", "FLUSH_FAILED", "flush", "removed"),
        ("identity", "WRITE_FAILED", "stream", "retained"),
        ("cleanup", "WRITE_FAILED", "stream", "failed"),
    ] {
        let dir = Scratch::new();
        let error = plan
            .write(
                &table,
                &dir.0.join(NAME),
                &FaultIo {
                    mode,
                    ok_writes: 14,
                },
            )
            .unwrap_err();
        assert_eq!((error.code, error.stage), (code, stage));
        assert_eq!(error.partial_file_name.as_deref(), Some(NAME));
        assert_eq!(error.cleanup, cleanup);
        assert_eq!(dir.entries().is_empty(), cleanup == "removed");
    }
    let dir = Scratch::new();
    plan.rows -= 1;
    let error = plan.write(&table, &dir.0.join(NAME), &HostIo).unwrap_err();
    assert_eq!((error.code, error.stage), ("ROW_COUNT_MISMATCH", "stream"));
    assert_eq!(error.cleanup, "removed");
    assert!(dir.entries().is_empty());
}

#[test]
fn cleanup_leaves_a_replacement_untouched_and_the_writer_bounds_each_write() {
    let dir = Scratch::new();
    let path = dir.0.join(NAME);
    let file = open_new(&path, &HostIo).unwrap();
    let identity = file.identity().unwrap();
    let mut stream = Stream { file, bytes: 0 };
    let input = vec![1u8; MAX_CHUNK_BYTES + 17];
    assert_eq!(stream.write(&input).unwrap(), MAX_CHUNK_BYTES);
    assert_eq!(stream.bytes, MAX_CHUNK_BYTES as u64);
    stream.write_all(&input[MAX_CHUNK_BYTES..]).unwrap();
    stream.flush().unwrap();
    assert_eq!(fs::read(&path).unwrap(), input);
    stream.bytes = u64::MAX;
    assert_eq!(
        stream.write(b"two").unwrap_err().kind(),
        io::ErrorKind::FileTooLarge
    );
    fs::rename(&path, dir.0.join("previous")).unwrap();
    fs::write(&path, b"replacement").unwrap();
    let mut error = failure("WRITE_FAILED", "write");
    cleanup(&mut error, &path, Some(identity), &HostIo);
    assert_eq!(error.cleanup, "retained");
    assert_eq!(fs::read(&path).unwrap(), b"replacement");
}

#[test]
fn the_persons_plan_alone_survives_other_reads_and_refusals() {
    let (_, table) = trial();
    let mut preview = Preview::default();
    let source = crate::blank();
    let prepared = json!({"query":{"offset":1,"limit":3},"units":"si"});
    let selection = json!({"solve":"first","revision":4,"selection":1});
    assert_eq!(
        preview.selected(&selection).err().unwrap(),
        "Open a table before saving"
    );
    let personal = preview.prepare(&table, &source, true, true, &prepared).unwrap();
    assert_eq!(personal["selection"], 1);
    assert_eq!(personal["rows"].as_array().unwrap().len(), 3);
    let other = preview.prepare(&table, &source, false, false, &prepared).unwrap();
    assert_eq!(other["current"], false);
    assert!(other["selection"].is_null());
    for (key, value) in [
        ("solve", json!("other")),
        ("revision", json!(5)),
        ("selection", json!(2)),
    ] {
        let mut wrong = selection.clone();
        wrong[key] = value;
        assert_eq!(
            preview.selected(&wrong).err().unwrap(),
            "The displayed table changed. Refresh the selection."
        );
    }
    for invalid in [
        json!({"query":{}}),
        json!({"query":{"offset":0,"limit":1},"units":"unknown"}),
        json!({"query":{"offset":0,"limit":0},"units":"si"}),
    ] {
        assert!(preview.prepare(&table, &source, true, true, &invalid).is_err());
    }
    let plan = preview.selected(&selection).unwrap();
    assert_eq!(plan.solve(), ("first", 4));
    assert_eq!(
        preview.prepare(&table, &source, true, true, &prepared).unwrap()["selection"],
        2
    );
    assert!(preview.selected(&selection).is_err());
    preview.number = u64::MAX - 1;
    let last = preview.prepare(&table, &source, true, true, &prepared).unwrap();
    assert_eq!(last["selection"], u64::MAX);
    let last_key = json!({"solve":"first","revision":4,"selection":u64::MAX});
    let saved = preview.selected(&last_key).unwrap();
    assert_eq!(
        preview.prepare(&table, &source, true, true, &prepared).unwrap_err(),
        "Table identity exhausted"
    );
    assert!(Arc::ptr_eq(&saved, &preview.selected(&last_key).unwrap()));
    assert!(preview.selected(&selection).is_err());
}

#[test]
fn stress_combinations_keep_their_sign_on_nominal_mill_and_reduced_sections() {
    use crate::publication;
    use swbpipe_case_solving::{PreviewSolverMode, run_linear_static_preview_value_with_mode};

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/results/skew_along_direction_combinations_preview.json");
    let fixture: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let catalogue = crate::Capabilities::installed().unwrap().kinds;
    for exact in [true, false] {
        for secondary in ["mill_section", "reduced_section"] {
            let mut input = fixture["request"].clone();
            let model = &mut input["model"];
            model["nodes"][1]["position"]["x"] = json!(1.0);
            model["supports"].as_array_mut().unwrap().truncate(1);
            let section = &mut model["pipe_segments"][0]["section"];
            section["mill_tolerance"] = json!({"unit":"m","value":0.001});
            if secondary == "reduced_section" {
                section["corrosion_allowance"] = json!({"unit":"m","value":0.002});
            }
            if exact {
                model["pressure_contract"] = json!({"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"});
                let material = &mut model["materials"][0];
                material.as_object_mut().unwrap().remove("shear_modulus");
                material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
                material["poisson_ratio"] = json!({"unit":"1","value":0.25});
                for case in model["load_cases"].as_array_mut().unwrap() {
                    case["pressure_regions"] = json!([]);
                }
            }
            let mut solved = run_linear_static_preview_value_with_mode(
                input,
                PreviewSolverMode::SparseInteractive,
            )
            .unwrap();
            assert_eq!(
                solved.status.mechanics, "MECHANICS_SOLVED",
                "{:?}",
                solved.diagnostics
            );
            let kind = "element_local_axial_normal_stress";
            let mut unknown = solved
                .results
                .iter()
                .find(|r| {
                    r.kind == kind && r.basis_ref.as_ref().is_some_and(|b| b.ref_id == "C_SIGNED")
                })
                .unwrap()
                .clone();
            unknown.id = "unknown-section".into();
            unknown.metadata.as_mut().unwrap().basis =
                "recovered_from_local_element_stiffness; section_basis=unknown_section".into();
            solved.results.push(unknown);
            let frame =
                publication::receive(publication::encode(solved, usize::MAX).unwrap()).unwrap();
            let identity = Identity {
                solve: "cantilever".into(),
                state: secondary.into(),
                revision: 1,
            };
            let held = Held::new(identity, frame, catalogue.clone()).unwrap();
            let query: Query =
                serde_json::from_value(json!({"offset":0,"limit":1000,"filter":{"kinds":[kind]}}))
                    .unwrap();
            let raw = held.page(&query).unwrap();
            let table = held.table(&query, DisplayUnits::Si).unwrap();
            let mut csv = Vec::new();
            assert_eq!(
                held.write_csv(&query, DisplayUnits::Si, &mut csv).unwrap(),
                raw.total
            );
            let csv = String::from_utf8(csv).unwrap();
            let lines = csv.lines().skip(4).collect::<Vec<_>>();
            assert_eq!(lines.len(), raw.total);
            let mut seen = std::collections::BTreeSet::new();
            let mut rejected_unknown = false;
            for (index, item) in raw.rows.iter().enumerate() {
                let row = &item.row;
                let shown = &table.rows[index];
                let sign = &shown.sign;
                assert_eq!(shown.ordinal, item.ordinal);
                assert_eq!(shown.value, row.value);
                assert!(lines[index].ends_with(&format!("\"{}\",\"{sign}\"", row.id)));
                if row.id == "unknown-section" {
                    assert!(sign.contains("unclear") && !sign.contains("tension"));
                    rejected_unknown = true;
                    continue;
                }
                let basis = row.basis_ref.as_ref().unwrap();
                if basis.ref_type != "combination" {
                    continue;
                }
                let section = row
                    .metadata
                    .as_ref()
                    .unwrap()
                    .basis
                    .split_once("; section_basis=")
                    .unwrap()
                    .1;
                assert!(section == "nominal_section" || section == secondary);
                let op = basis.ref_id.as_str();
                seen.insert((op, section));
                let expected = match op {
                    "C_SIGNED" => "Linear combination",
                    "C_DIFF" => "Difference",
                    "C_ENV" => "Envelope. Maximum",
                    "C_SRSS" => "SRSS",
                    "C_ABS" => "Absolute sum",
                    _ => panic!("unexpected operation {op}"),
                };
                assert!(
                    sign.contains(expected),
                    "{op} {section} exact={exact}: {sign}"
                );
                let unsigned = matches!(op, "C_SRSS" | "C_ABS");
                assert_eq!(
                    sign.contains("Positive normal stress is tension"),
                    !unsigned
                );
                if unsigned {
                    assert!(sign.contains("no direction"));
                }
            }
            assert!(rejected_unknown);
            for op in ["C_SIGNED", "C_DIFF", "C_ENV", "C_SRSS", "C_ABS"] {
                for section in ["nominal_section", secondary] {
                    assert!(
                        seen.contains(&(op, section)),
                        "{op} {section} exact={exact}: {seen:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn nested_components_and_magnitudes_distinguish_bounds_from_a_simultaneous_load() {
    use crate::publication;
    use swbpipe_case_solving::{PreviewSolverMode, run_linear_static_preview_value_with_mode};

    let fixture = |name: &str| -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/results")
            .join(name);
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    };
    let mut line = fixture("skew_along_direction_combinations_preview.json")["request"].take();
    let model = &mut line["model"];
    model["supports"].as_array_mut().unwrap().truncate(1);
    model["pressure_contract"] =
        json!({"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"});
    let material = &mut model["materials"][0];
    material.as_object_mut().unwrap().remove("shear_modulus");
    material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
    material["poisson_ratio"] = json!({"unit":"1","value":0.25});
    // Why: The signed maximum comes from the second case in X and the first in Y.
    for (i, [fx, fy]) in [[1000, -500], [-800, -200]].into_iter().enumerate() {
        let case = &mut model["load_cases"][i];
        case["pressure_regions"] = json!([]);
        let loads = case["primitive_loads"].as_array_mut().unwrap();
        loads.push(loads[0].clone());
        for (load, (axis, force)) in loads.iter_mut().zip([("x", fx), ("y", fy)]) {
            load["id"] = json!(format!("load:{i}-{axis}"));
            load["direction"] = json!(format!("global_{axis}"));
            load["magnitude"]["value"] = json!(force);
        }
    }
    let combinations = model["combinations"].as_array_mut().unwrap();
    for bound in ["C_ENV", "C_SRSS", "C_ABS"] {
        combinations.push(
            json!({"id":format!("add-{bound}"),"basis":"mechanics","provenance":"nested test",
            "terms":[{"load_case":"case:skew","factor":1.0},{"combination":bound,"factor":1.0}]}),
        );
        combinations.push(
            json!({"id":format!("diff-{bound}"),"basis":"result_state_subtraction",
            "provenance":"nested test","minuend_id":bound,"subtrahend_id":"case:b"}),
        );
    }
    let mut state =
        fixture("preview_physics_held_status_corpus.json")["documents"][0]["model"].take();
    state["combinations"] = json!([
        {"id":"D","basis":"result_state_subtraction","minuend_id":"case:S","subtrahend_id":"case:O","provenance":"nested test"},
        {"id":"R","basis":"srss","terms":[{"combination":"D","factor":1.0}],"provenance":"nested test"},
        {"id":"add-bound","basis":"mechanics","provenance":"nested test",
         "terms":[{"load_case":"case:O","factor":1.0},{"combination":"R","factor":1.0}]}
    ]);

    let kinds = crate::Capabilities::installed().unwrap().kinds;
    let query: Query = serde_json::from_value(json!({"offset":0,"limit":1000,"filter":{"kinds":[
        "support_reaction_component_v2","support_reaction_force_magnitude_v2",
        "support_reaction_moment_magnitude_v2","displacement_magnitude"
    ]}}))
    .unwrap();
    for (request, expected) in [(line, 6), (json!({"model":state,"materials":[]}), 1)] {
        let solved = run_linear_static_preview_value_with_mode(
            request,
            PreviewSolverMode::SparseInteractive,
        )
        .unwrap();
        assert_eq!(solved.status.mechanics, "MECHANICS_SOLVED");
        let frame = publication::receive(publication::encode(solved, usize::MAX).unwrap()).unwrap();
        let identity = Identity {
            solve: "nested".into(),
            state: "source".into(),
            revision: 1,
        };
        let held = Held::new(identity, frame, kinds.clone()).unwrap();
        let raw = held.page(&query).unwrap();
        let shown = held.table(&query, DisplayUnits::Stored).unwrap();
        let mut csv = Vec::new();
        assert_eq!(
            held.write_csv(&query, DisplayUnits::Stored, &mut csv)
                .unwrap(),
            raw.total
        );
        let csv = String::from_utf8(csv).unwrap();
        assert_eq!(csv.lines().skip(4).count(), raw.total);
        assert_eq!(shown.rows.len(), raw.total);
        let mut checked = std::collections::BTreeSet::new();
        let mut signed = Vec::new();
        for ((item, display), line) in raw.rows.iter().zip(&shown.rows).zip(csv.lines().skip(4)) {
            let row = &item.row;
            let Some(basis) = &row.basis_ref else {
                continue;
            };
            let id = basis.ref_id.as_str();
            if !id.starts_with("add-") && !id.starts_with("diff-") {
                continue;
            }
            let component = row.metadata.as_ref().unwrap().component.as_str();
            if id == "add-C_ENV" && matches!(component, "Fx" | "Fy") {
                signed.push((component, row.value.unwrap()));
            }
            let sign = &display.sign;
            assert_eq!(display.ordinal, item.ordinal);
            assert_eq!(display.sources, row.source_result_refs);
            assert!(line.ends_with(&format!("\"{}\",\"{sign}\"", row.id)));
            assert!(
                sign.contains("Different sources can govern different components")
                    && sign.contains("do not infer a simultaneous load or displaced shape"),
                "{id} {component}: {sign}"
            );
            assert!(
                sign.contains("Unsigned inputs have no direction"),
                "{id} {component}: {sign}"
            );
            if row.kind == "support_reaction_component_v2" {
                assert!(sign.contains("only to signed inputs"), "{sign}");
            } else {
                assert!(sign.contains("norm of the combined components"), "{sign}");
            }
            if id == "add-bound" {
                assert!(sign.contains("does not establish equilibrium"));
            }
            checked.insert((id, &row.kind));
        }
        assert_eq!(checked.len(), expected * 4);
        if expected == 6 {
            assert_eq!(signed, [("Fx", -200.0), ("Fy", 1000.0)]);
        }
    }
}
