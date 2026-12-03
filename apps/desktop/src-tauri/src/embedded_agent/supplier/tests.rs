use super::*;
use crate::{
    memory_pool::{test_host::ScriptedHost, MemoryPool},
    solve_jobs::SolveJobRegistry,
};
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};

fn backing(bytes: u64) -> Arc<Lease> {
    let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
    Arc::new(registry.acquire_interactive_ingress(bytes).unwrap())
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let mut random = [0; 16];
        getrandom::fill(&mut random).unwrap();
        let name: String = random.iter().map(|b| format!("{b:02x}")).collect();
        let dir = Path::new("/private/tmp").join(format!("swbpipe-codex-selection-{name}"));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        Self(dir)
    }
    fn executable(&self, name: &str, extra: u8) -> PathBuf {
        let path = self.0.join(name);
        let mut bytes = vec![0; 64];
        bytes[..4].copy_from_slice(&[0xcf, 0xfa, 0xed, 0xfe]);
        bytes[4..8].copy_from_slice(&0x0100_000cu32.to_le_bytes());
        bytes[12..16].copy_from_slice(&2u32.to_le_bytes());
        bytes[63] = extra;
        fs::write(&path, bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn release_classification_requires_exact_evidence_and_explicit_bad_version() {
    let arm = "aarch64-apple-darwin";
    let intel = "x86_64-apple-darwin";
    let sha = "fc8d77cf7585aded2b9bc487dad29c4ee2f066123e4e76dd3b17653a8322ce42";
    let intel_sha = "0cc2c99ee61041ecde0c848f85861ea9cb6e45c5c136fd66383a7eb2198e307c";
    // This release checks no installation: its record identifies both builds, and the
    // qualification controller sets an entry to checked with its observations.
    assert_eq!(classify(CHECKS, arm, "0.171.0", sha), Ok(Standing::Unchecked));
    assert_eq!(classify(CHECKS, intel, "0.171.0", intel_sha), Ok(Standing::Unchecked));
    let mut checked: serde_json::Value = serde_json::from_str(CHECKS).unwrap();
    checked["entries"][0]["status"] = serde_json::json!("checked");
    let checked = checked.to_string();
    assert_eq!(classify(&checked, arm, "0.171.0", sha), Ok(Standing::Checked));
    assert_eq!(classify(&checked, intel, "0.171.0", intel_sha), Ok(Standing::Unchecked));
    for (arch, version, digest) in [
        (intel, "0.171.0", sha),
        (arm, "0.172.0", sha),
        (arm, "0.171.0", intel_sha),
    ] {
        assert_eq!(classify(CHECKS, arch, version, digest), Ok(Standing::Unchecked));
    }
    let mut record: serde_json::Value = serde_json::from_str(CHECKS).unwrap();
    let mut dangling = record.clone();
    dangling["controls"] = serde_json::json!({});
    assert_eq!(
        classify(&dangling.to_string(), arm, "0.171.0", sha),
        Err(Error::InvalidRecord)
    );
    record["badVersions"] = serde_json::json!(["0.171.0"]);
    assert_eq!(
        classify(&record.to_string(), arm, "0.171.0", sha),
        Ok(Standing::KnownBad)
    );
    assert_eq!(
        classify(&CHECKS.replace(CONTROLS, "other-controls"), arm, "0.171.0", sha),
        Ok(Standing::Unchecked)
    );
}

#[test]
fn version_probe_accepts_only_the_bounded_supplier_version_line() {
    for v in ["0.171.0", "0.172.0-alpha.1", "0.171.0+build"] {
        let bytes = format!("codex-cli {v}\n");
        assert_eq!(parse_version(bytes.as_bytes()), Ok(v.into()));
    }
    for bytes in [
        &b"0.171.0"[..],
        b"codex-cli ",
        b"codex-cli hi",
        b"codex-cli 1.0.0\njunk",
        b"codex-cli 0/unchecked",
        &[b'0'; 129],
    ] {
        assert_eq!(parse_version(bytes), Err(Error::Probe));
    }
}

#[test]
fn missing_relative_or_non_executable_file_never_starts_a_probe() {
    let fixture = Fixture::new();
    let data = fixture.executable("invented", 4);
    fs::set_permissions(&data, fs::Permissions::from_mode(0o600)).unwrap();
    let lease = backing(STARTUP_BYTES);
    for (path, err) in [
        (fixture.0.join("absent"), Error::Missing),
        (PathBuf::from("codex"), Error::InvalidPath),
        (PathBuf::from("/with\nnewline"), Error::InvalidPath),
        (data, Error::NotExecutable),
        (fixture.0.clone(), Error::InvalidFile),
    ] {
        let result = SelectedSupplier::open_with(&path, lease.clone(), |_, _| panic!("unadmitted executable probed"));
        assert_eq!(result.err(), Some(err));
    }
    assert_eq!(
        SelectedSupplier::open(Path::new("codex"), backing(1)).err(),
        Some(Error::Admission)
    );
}

#[test]
fn installer_symlink_switch_does_not_substitute_new_executable_for_held_identity() {
    let fixture = Fixture::new();
    let v1 = fixture.executable("v1", 1);
    let v2 = fixture.executable("v2", 2);
    let path = fixture.0.join("codex");
    symlink(&v1, &path).unwrap();
    let selected = SelectedSupplier::for_launch_test(&path, backing(STARTUP_BYTES)).unwrap();
    let vnode = selected.launch_path().unwrap();
    assert_eq!(selected.executable(), v1);
    assert_eq!(selected.identity().standing, Standing::Unchecked);
    assert_eq!(fs::read(&vnode).unwrap(), fs::read(&v1).unwrap());
    symlink(v2, fixture.0.join("switch")).unwrap();
    fs::rename(fixture.0.join("switch"), &path).unwrap();
    assert_eq!(selected.recheck(), Err(Error::Changed));
    assert_eq!(selected.launch_path(), Err(Error::Changed));
    let next = SelectedSupplier::for_launch_test(&path, backing(STARTUP_BYTES)).unwrap();
    assert_ne!(selected.identity().sha256, next.identity().sha256);
    assert_eq!(fs::read(vnode).unwrap(), fs::read(v1).unwrap());
}

#[test]
fn in_place_changes_or_non_macho_are_refused() {
    let fixture = Fixture::new();
    let file = fixture.executable("v1", 1);
    let res = SelectedSupplier::open_with(&file, backing(STARTUP_BYTES), |_, _| {
        fs::write(&file, b"a different length").unwrap();
        Ok("0.171.0".into())
    });
    assert_eq!(res.err(), Some(Error::Changed));
    assert_eq!(
        SelectedSupplier::for_launch_test(&file, backing(STARTUP_BYTES)).err(),
        Some(Error::UnsupportedFormat)
    );
    fs::write(&file, b"#!/bin/sh\n").unwrap();
    assert_eq!(
        SelectedSupplier::for_launch_test(&file, backing(STARTUP_BYTES)).err(),
        Some(Error::InterpreterRequired)
    );
}

#[test]
#[ignore = "set SWBPIPE_CODEX_EXECUTABLE to the installed standalone CLI for a contained version probe"]
fn inspect_installed_executable() {
    let file = PathBuf::from(std::env::var_os("SWBPIPE_CODEX_EXECUTABLE").expect("the person's selected CLI"));
    let identity = inspect(&file, backing(STARTUP_BYTES)).unwrap();
    assert_eq!(identity.version, "0.171.0");
    assert_eq!(identity.target, "aarch64-apple-darwin");
    assert_eq!(identity.standing, Standing::Unchecked);
}

/// The file identified when the status was shown is the one Start launches, with no
/// second open, hash or version probe. A same-bytes rewrite in place and a
/// byte-identical reinstall are each a different file by its recorded identity.
#[test]
fn start_launches_the_file_held_since_it_was_shown_and_refuses_any_replacement() {
    let fixture = Fixture::new();
    let path = fixture.executable("codex", 1);
    let bytes = fs::read(&path).unwrap();
    let probes = std::cell::Cell::new(0);
    let shown = SelectedSupplier::open_with(&path, backing(STARTUP_BYTES), |_, _| {
        probes.set(probes.get() + 1);
        Ok("0.171.0".into())
    })
    .unwrap();
    let identified = shown.launch_path().unwrap();
    let held = shown.hold();
    assert_eq!(probes.get(), 1);

    // Unchanged: Start launches the held file itself, twice if the first Start fails.
    for _ in 0..2 {
        let start = held.for_start(backing(STARTUP_BYTES)).unwrap();
        assert_eq!(start.launch_path().unwrap(), identified);
        assert_eq!(start.identity(), held.identity());
    }
    assert_eq!(probes.get(), 1, "Start never probes");
    assert_eq!(held.for_start(backing(1)).err(), Some(Error::Admission));

    // The same bytes written again in place: same inode, new change time.
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&path, &bytes).unwrap();
    assert_eq!(held.recheck(), Err(Error::Changed));
    assert_eq!(held.for_start(backing(STARTUP_BYTES)).err(), Some(Error::Changed));

    // A byte-identical reinstall: a new file renamed over the chosen path.
    let fixture = Fixture::new();
    let path = fixture.executable("codex", 1);
    let held = SelectedSupplier::for_launch_test(&path, backing(STARTUP_BYTES)).unwrap().hold();
    let staged = fixture.0.join("staged");
    fs::copy(&path, &staged).unwrap();
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o700)).unwrap();
    fs::rename(&staged, &path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(held.recheck(), Err(Error::Changed));
    assert_eq!(held.for_start(backing(STARTUP_BYTES)).err(), Some(Error::Changed));
}
