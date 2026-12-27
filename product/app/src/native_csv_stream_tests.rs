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
