//! Explicit-start macOS supplier custody. No initializer, worker reuse or threads.
//! Qualification is specific to the supplier bytes, launch profile and architecture.
//! Unknown scope standing retains the marker and refuses restart.
use super::{http_relay::Endpoint, loopback::Loopback, process_scope, provider_store, sandbox, supplier};
use crate::memory_pool::{Lease, LeasePurpose};
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{symlink, DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const STARTUP_BYTES: u64 = supplier::STARTUP_BYTES;
const CAPABILITY_ENV: &str = "SWBPIPE_AGENT_RELAY_CAPABILITY";
/// The supplier's own switch for its remote control transport, by which
/// another device could drive the runtime. This supplier-internal name is
/// rechecked on every pin change. The host independently requires an actual
/// disabled status before the first turn and ends on any other status.
const REMOTE_CONTROL_DISABLED_ENV: &str = "CODEX_INTERNAL_APP_SERVER_REMOTE_CONTROL_DISABLED";
const CONFIG_BODY: &str = r#"model_provider = "swbpipe_relay"
model_reasoning_effort = "low"
sandbox_mode = "read-only"
approval_policy = "never"
cli_auth_credentials_store = "file"
web_search = "disabled"
[model_providers.swbpipe_relay]
name = "SWBPIPE provider"
wire_api = "responses"
requires_openai_auth = false
env_key = "SWBPIPE_AGENT_RELAY_CAPABILITY"
[analytics]
enabled = false
[features]
goals = false
shell_tool = false
shell_snapshot = false
unified_exec = false
code_mode = false
code_mode_host = false
daemon_auto_start = false
apps = false
plugins = false
memories = false
browser_use = false
browser_use_external = false
computer_use = false
image_generation = false
view_image = false
skill_search = false
[tools.experimental_request_user_input]
enabled = false
[agents]
enabled = false
[skills]
include_instructions = false
[skills.bundled]
enabled = false
"#;

/// JSON string escaping is a subset of TOML basic-string escaping for the
/// accepted, control-free model identifier. No raw model text is interpolated.
/// The supplier's fixed arguments. An explicit `--remote-control` would
/// override the disabling variable, so nothing else is ever passed.
const SUPPLIER_ARGS: [&str; 4] = ["--strict-config", "app-server", "--listen", "stdio://"];
/// The supplier's whole command line, working directory and environment.
fn supplier_command(root: &Path, selected_executable: &Path, capability: &str) -> Command {
    let mut command = Command::new("/usr/bin/sandbox-exec");
    contain_environment(&mut command, root, capability);
    command
        .arg("-f")
        .arg(root.join("sandbox.sb"))
        .arg(selected_executable)
        .args(SUPPLIER_ARGS)
        .current_dir(root.join("work"));
    command
}
/// Clears the child's environment and sets exactly the fixed set. Nothing from
/// the application's environment, CODEX_ variables included, reaches it.
fn contain_environment(command: &mut Command, root: &Path, capability: &str) {
    command.env_clear().envs(child_environment(root, capability));
}
/// The child's whole environment, after `env_clear`.
fn child_environment(root: &Path, capability: &str) -> [(&'static str, std::ffi::OsString); 10] {
    [
        ("HOME", root.join("home").into()),
        ("CODEX_HOME", root.join("home/codex").into()),
        ("TMPDIR", root.join("home/tmp").into()),
        ("XDG_CACHE_HOME", root.join("home/cache").into()),
        ("XDG_CONFIG_HOME", root.join("home/config").into()),
        ("XDG_DATA_HOME", root.join("home/data").into()),
        ("PATH", "/usr/bin:/bin".into()),
        ("LANG", "en_US.UTF-8".into()),
        (CAPABILITY_ENV, capability.into()),
        (REMOTE_CONTROL_DISABLED_ENV, "1".into()),
    ]
}

fn supplier_config(model: &str, context_window: u32, relay: &Loopback) -> Result<String, Error> {
    if model.is_empty()
        || model.len() > 1024
        || model.chars().any(char::is_control)
        || !(provider_store::CONTEXT_WINDOW_MIN..=provider_store::CONTEXT_WINDOW_MAX)
            .contains(&context_window)
    {
        return Err(Error::InvalidConfiguration);
    }
    let model = serde_json::to_string(model).map_err(|_| Error::InvalidConfiguration)?;
    let base_url = format!("base_url = \"http://127.0.0.1:{}/v1\"\n", relay.port());
    Ok(format!(
        "model = {model}\nmodel_context_window = {context_window}\n{}",
        CONFIG_BODY.replace(
            "name = \"SWBPIPE provider\"\n",
            &format!("name = \"SWBPIPE provider\"\n{base_url}")
        )
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Error {
    InvalidConfiguration,
    StartupReservation,
    InvalidPath,
    StaleScope,
    Prepare,
    Supplier(supplier::Error),
    Spawn,
}
// The provider credential never enters this module. The child receives only
// the per-start loopback capability held by the private relay scope.
pub(crate) struct LaunchConfig {
    pub selected: supplier::SelectedSupplier,
    pub state_dir: PathBuf,
    pub model: String,
    /// The person's entered window from the loaded provider revision.
    pub context_window: u32,
    pub relay: Endpoint,
}

struct Runtime {
    root: PathBuf,
    marker: PathBuf,
    scope: String,
    // Retain both loopback endpoints through original supplier-group cleanup.
    relay: Endpoint,
    selected: supplier::SelectedSupplier,
    _lease: Arc<Lease>,
}
pub(crate) struct Prepared {
    runtime: Option<Runtime>,
}
pub(crate) struct Launched {
    runtime: Option<Runtime>,
    child: Option<Child>,
    observer: process_scope::Observer,
    outcome: Option<CleanupOutcome>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CleanupOutcome {
    /// Original group had no live members, leader reaped, owned files removed.
    /// Whole-scope proof also relies on the qualified inherited no-fork policy.
    GroupStopped,
    /// No more signals will be attempted; marker and runtime remain for refusal.
    Unknown,
}
fn prepare_error<T>(_: T) -> Error {
    Error::Prepare
}
fn random_scope() -> Result<String, Error> {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(prepare_error)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
fn private_dir(path: &Path) -> Result<(), Error> {
    DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(prepare_error)
}
fn readonly_file(path: &Path, data: &[u8]) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(prepare_error)?;
    file.write_all(data).map_err(prepare_error)?;
    file.sync_all().map_err(prepare_error)?;
    file.set_permissions(fs::Permissions::from_mode(0o400))
        .map_err(prepare_error)
}
fn claim_marker(state: &Path, scope: &str) -> Result<PathBuf, Error> {
    // Caller owns this directory. Reject symlinks and group/other access rather
    // than changing permissions on someone else's persistent state.
    let meta = fs::symlink_metadata(state).map_err(prepare_error)?;
    if !meta.is_dir()
        || meta.permissions().mode() & 0o077 != 0
        || fs::canonicalize(state).map_err(prepare_error)? != state
    {
        return Err(Error::InvalidPath);
    }
    let marker = state.join("embedded-agent.scope");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&marker)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                Error::StaleScope
            } else {
                Error::Prepare
            }
        })?;
    file.write_all(scope.as_bytes()).map_err(prepare_error)?;
    file.sync_all().map_err(prepare_error)?;
    File::open(state)
        .and_then(|f| f.sync_all())
        .map_err(prepare_error)?;
    Ok(marker)
}
impl Runtime {
    fn remove(self) -> bool {
        // std remove_dir_all does not follow symlinks; never traverse child paths
        // by canonicalizing them. Same-uid hostile parent mutation is out of scope.
        if fs::remove_dir_all(&self.root).is_err() {
            return false;
        }
        let own_marker = fs::symlink_metadata(&self.marker)
            .map(|m| m.is_file() && m.len() == self.scope.len() as u64)
            .unwrap_or(false)
            && fs::read(&self.marker)
                .map(|s| s == self.scope.as_bytes())
                .unwrap_or(false);
        own_marker && fs::remove_file(&self.marker).is_ok()
    }
}
pub(crate) fn prepare(config: LaunchConfig, lease: Lease) -> Result<Prepared, Error> {
    // Reserve the launch state before allocating the private runtime and configuration.
    if lease.bytes() < STARTUP_BYTES || lease.purpose() != LeasePurpose::Ingress {
        return Err(Error::StartupReservation);
    }
    if !config.relay.is_ready() {
        return Err(Error::InvalidConfiguration);
    }
    let supplier_config = supplier_config(&config.model, config.context_window, config.relay.scope())?;
    let lease = Arc::new(lease);
    let selected = config.selected;
    selected.recheck().map_err(Error::Supplier)?;
    if selected.identity().standing == supplier::Standing::KnownBad {
        return Err(Error::Supplier(supplier::Error::KnownBad));
    }
    let scope = random_scope()?;
    let marker = claim_marker(&config.state_dir, &scope)?;
    // Fixed OS temp avoids inherited TMPDIR and the real home entirely.
    let root = Path::new("/private/tmp").join(format!("swbpipe-agent-{scope}"));
    if let Err(e) = private_dir(&root) {
        let _ = fs::remove_file(&marker);
        return Err(e);
    }
    let runtime = Runtime {
        root,
        marker,
        scope,
        relay: config.relay,
        selected,
        _lease: lease,
    };
    let result = (|| {
        let root = &runtime.root;
        for path in [
            root.join("home"),
            root.join("work"),
            root.join("home/codex"),
            root.join("home/tmp"),
            root.join("home/cache"),
            root.join("home/config"),
            root.join("home/data"),
        ] {
            private_dir(&path)?;
        }
        // The model's native metadata selects built-in tools independently of
        // thread/start's dynamicTools. Give this relay model its own direct-only
        // entry, even when its name also occurs in Codex's built-in catalog.
        let mut model: serde_json::Value =
            serde_json::from_str(include_str!("relay_model.json")).map_err(prepare_error)?;
        model["slug"] = serde_json::json!(config.model);
        model["display_name"] = serde_json::json!(config.model);
        let models = serde_json::to_vec(&serde_json::json!({"models": [model]})).map_err(prepare_error)?;
        let catalog_path = root.join("catalog.json");
        readonly_file(&catalog_path, &models)?;
        let catalog_path = serde_json::to_string(&catalog_path).map_err(prepare_error)?;
        let config_text = format!("model_catalog_json = {catalog_path}\n{supplier_config}");
        readonly_file(&root.join("config.toml"), config_text.as_bytes())?;
        symlink(
            root.join("config.toml"),
            root.join("home/codex/config.toml"),
        )
        .map_err(prepare_error)?;
        let profile = sandbox::profile(
            root,
            &root.join("home"),
            &root.join("work"),
            runtime.selected.executable(),
            runtime.relay.scope(),
        )
        .map_err(|_| Error::InvalidPath)?;
        readonly_file(&root.join("sandbox.sb"), profile.as_bytes())?;
        Ok(())
    })();
    if let Err(e) = result {
        runtime.remove();
        return Err(e);
    }
    Ok(Prepared {
        runtime: Some(runtime),
    })
}
impl Prepared {
    pub(crate) fn spawn(self) -> Result<Launched, Error> {
        self.spawn_inner(false)
    }
    fn spawn_inner(self, diagnostic_stderr: bool) -> Result<Launched, Error> {
        // The one production launch of the supplier. It names the standard
        // library's spawn by path: nothing may come between the built command
        // and the spawn, here or in `spawn_with`.
        self.spawn_with(diagnostic_stderr, Command::spawn)
    }
    /// The launch boundary: `launch` receives the supplier's final command.
    /// Production passes `Command::spawn` itself, so no production body sits
    /// between this point and the operating system; a test passes a function
    /// that records the command and executes nothing.
    fn spawn_with(
        mut self,
        diagnostic_stderr: bool,
        launch: fn(&mut Command) -> std::io::Result<Child>,
    ) -> Result<Launched, Error> {
        let runtime = self.runtime.as_ref().ok_or(Error::Spawn)?;
        if !runtime.relay.is_ready() {
            return Err(Error::Spawn);
        }
        let root = &runtime.root;
        runtime.selected.recheck().map_err(Error::Supplier)?;
        // Use the Darwin volume/inode pathname of the held installed file.
        // A package manager replacing its symlink cannot redirect this exec.
        let launch_path = runtime.selected.launch_path().map_err(Error::Supplier)?;
        let result = {
            let mut command = supplier_command(root, &launch_path, runtime.relay.scope().capability());
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(if diagnostic_stderr {
                    Stdio::piped()
                } else {
                    Stdio::null()
                })
                .process_group(0);
            launch(&mut command)
        };
        let child = result.map_err(|_| Error::Spawn)?;
        let observer = process_scope::Observer::new(&child);
        let mut launched = Launched {
            runtime: self.runtime.take(),
            child: Some(child),
            observer,
            outcome: None,
        };
        if let Err(error) = launched.recheck_selection() {
            return match launched.close() {
                CleanupOutcome::GroupStopped => Err(error),
                CleanupOutcome::Unknown => Err(Error::StaleScope),
            };
        }
        Ok(launched)
    }
}
impl Drop for Prepared {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.remove();
        }
    }
}

// Helpers have no credential environment. Their numeric argument is obtained
// only from the retained actual Child, never from a marker or a caller.
fn utility(program: &str, args: &[&str]) -> Option<(bool, Vec<u8>)> {
    let mut child = Command::new(program)
        .args(args)
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_millis(500);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut bytes = Vec::new();
                child
                    .stdout
                    .take()?
                    .take(65537)
                    .read_to_end(&mut bytes)
                    .ok()?;
                if bytes.len() > 65536 {
                    return None;
                }
                return Some((status.success(), bytes));
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                // This is only the utility Child, never the supplier leader.
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}
fn zombie_group(bytes: &[u8], leader: u32) -> Option<bool> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut saw_leader = false;
    let mut all_zombies = true;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let pid: u32 = fields.next()?.parse().ok()?;
        let state = fields.next()?;
        if fields.next().is_some() || state.is_empty() {
            return None;
        }
        let zombie = state.starts_with('Z');
        if pid == leader {
            saw_leader = zombie;
        }
        all_zombies &= zombie;
    }
    // Empty census, EOF or successful kill is insufficient. Require the reserved
    // leader itself to be observed as a zombie before the sole original wait.
    Some(saw_leader && all_zombies)
}
fn contains_leader(bytes: &[u8], leader: u32) -> bool {
    std::str::from_utf8(bytes).ok().is_some_and(|text| {
        text.lines().any(|line| {
            let mut fields = line.split_whitespace();
            fields.next().and_then(|pid| pid.parse::<u32>().ok()) == Some(leader)
                && fields.next().is_some_and(|state| !state.is_empty())
                && fields.next().is_none()
        })
    })
}
fn stop_owned_group(child: &mut Child) -> bool {
    let group = child.id().to_string();
    let negative = format!("-{group}");
    // This census is a consistency check, NOT PID authority. Authority is the
    // original private Child, never polled/reaped or exposed to another caller.
    // Its reserved id is held across this check and every following group op.
    if !utility("/bin/ps", &["-o", "pid=,stat=", "-g", &group])
        .is_some_and(|(ok, bytes)| ok && contains_leader(&bytes, child.id()))
    {
        return false;
    }
    // Do NOT call try_wait/wait on child before the last group operation.
    // Darwin can refuse signaling zombie-only groups with EPERM. In either
    // success or failure, the independent census below must prove no live member.
    if utility("/bin/kill", &["-KILL", "--", &negative]).is_none() {
        return false;
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match utility("/bin/ps", &["-o", "pid=,stat=", "-g", &group]) {
            Some((true, bytes)) if zombie_group(&bytes, child.id()) == Some(true) => {
                // FINAL group observation above. No further signal or census
                // after this reap; the id may immediately be reused.
                return child.wait().is_ok();
            }
            Some((true, bytes)) if zombie_group(&bytes, child.id()) == Some(false) => {}
            _ => return false,
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
impl Launched {
    pub(crate) fn recheck_selection(&self) -> Result<(), Error> {
        self.runtime.as_ref().ok_or(Error::Spawn)?.selected.recheck().map_err(Error::Supplier)
    }
    pub(crate) fn work_dir(&self) -> Option<PathBuf> {
        self.runtime.as_ref().map(|r| r.root.join("work"))
    }
    /// Opaque connection scope only; it confers no session/domain authorization.
    pub(crate) fn connection_scope(&self) -> Option<&str> {
        self.runtime.as_ref().map(|r| r.scope.as_str())
    }
    /// The caller owns the sole writer after this one-time transfer. It must
    /// drop it at close; inherited EOF is not proof of parent-crash cleanup.
    pub(crate) fn take_stdin(&mut self) -> Option<ChildStdin> {
        self.child.as_mut()?.stdin.take()
    }
    pub(crate) fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.as_mut()?.stdout.take()
    }
    #[cfg(any(test, feature="native-smoke"))]
    pub(super) fn fixture_identity(&self) -> Option<(u32,&str)> { Some((self.child.as_ref()?.id(), self.runtime.as_ref()?.scope.as_str())) }
    pub(crate) fn observe_scope(&mut self) -> process_scope::Status {
        self.observer.poll()
    }
    pub(crate) fn close(&mut self) -> CleanupOutcome {
        if let Some(outcome) = self.outcome {
            return outcome;
        }
        self.observer.poll();
        let stopped = if let Some(child) = self.child.as_mut() {
            child.stdin.take();
            stop_owned_group(child)
        } else {
            false
        };
        let certified = self.observer.poll().certified_exit();
        if stopped {
            self.child.take();
        }
        let outcome = if stopped && certified {
            if self.runtime.take().map(Runtime::remove).unwrap_or(false) {
                CleanupOutcome::GroupStopped
            } else {
                CleanupOutcome::Unknown
            }
        } else {
            CleanupOutcome::Unknown
        };
        // Even on Unknown, no delayed retry can signal a potentially stale id.
        self.outcome = Some(outcome);
        outcome
    }
}
impl Drop for Launched {
    fn drop(&mut self) {
        if self.close() == CleanupOutcome::Unknown {
            // Preserve reserved leader and supplied memory lease until parent
            // exit when cleanup is unknown. Marker refuses the next launch.
            if let Some(child) = self.child.take() {
                std::mem::forget(child);
            }
            if let Some(runtime) = self.runtime.take() {
                std::mem::forget(runtime);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_pool::{test_host::ScriptedHost, MemoryPool};
    use crate::solve_jobs::SolveJobRegistry;
    fn ready_relay(registry: &SolveJobRegistry) -> super::super::http_relay::Relay {
        use super::super::{
            http_relay::{Relay, State},
            relay_policy::Provider,
        };
        let mut relay = Relay::start(
            registry,
            Loopback::bind(registry).unwrap(),
            Provider::new("http://127.0.0.1:9/v1").unwrap(),
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while relay.poll().state != State::Ready {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        relay
    }
    fn stop_relay(relay: &mut super::super::http_relay::Relay) {
        relay.request_stop();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !relay.poll().joined {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn fixture() -> PathBuf {
        let root = Path::new("/private/tmp")
            .join(format!("swbpipe-launcher-test-{}", random_scope().unwrap()));
        private_dir(&root).unwrap();
        root
    }
    #[test]
    fn portable_configuration_excludes_provider_secrets_and_escapes_model() {
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let relay = Loopback::bind(&registry).unwrap();
        let text = supplier_config("invented \"model\" \\ variant", 32768, &relay).unwrap();
        assert!(text.starts_with("model = \"invented \\\"model\\\" \\\\ variant\"\nmodel_context_window = 32768\n"));
        assert_eq!(text.matches("model_context_window").count(), 1);
        assert!(text.contains(&format!(
            "base_url = \"http://127.0.0.1:{}/v1\"",
            relay.port()
        )));
        assert!(text.contains("env_key = \"SWBPIPE_AGENT_RELAY_CAPABILITY\""));
        assert!(!text.contains(relay.capability()));
        assert!(!CONFIG_BODY.contains("8000"));
        assert!(!text.contains("Qwen"));
        assert!(!text.contains("OMLX"));
        for bad in ["", "x\ny", "x\0y", &"x".repeat(1025)] {
            assert_eq!(
                supplier_config(bad, 32768, &relay),
                Err(Error::InvalidConfiguration)
            );
        }
        for bad in [0, 8191, 131_073, u32::MAX] {
            assert_eq!(
                supplier_config("invented-model", bad, &relay),
                Err(Error::InvalidConfiguration)
            );
        }
    }
    const EXPECTED_ENVIRONMENT: [(&str, &str); 10] = [
        ("HOME", "/private/invented-root/home"),
        ("CODEX_HOME", "/private/invented-root/home/codex"),
        ("TMPDIR", "/private/invented-root/home/tmp"),
        ("XDG_CACHE_HOME", "/private/invented-root/home/cache"),
        ("XDG_CONFIG_HOME", "/private/invented-root/home/config"),
        ("XDG_DATA_HOME", "/private/invented-root/home/data"),
        ("PATH", "/usr/bin:/bin"),
        ("LANG", "en_US.UTF-8"),
        ("SWBPIPE_AGENT_RELAY_CAPABILITY", "invented-capability"),
        ("CODEX_INTERNAL_APP_SERVER_REMOTE_CONTROL_DISABLED", "1"),
    ];
    #[test]
    fn supplier_environment_is_exactly_the_fixed_set_with_remote_control_disabled() {
        let root = Path::new("/private/invented-root");
        let env = child_environment(root, "invented-capability");
        assert_eq!(env.len(), EXPECTED_ENVIRONMENT.len());
        for ((key, value), (want_key, want_value)) in env.iter().zip(EXPECTED_ENVIRONMENT) {
            assert_eq!((*key, value.to_str().unwrap()), (want_key, want_value));
        }
        // The removed feature key is not written: it would be ignored.
        assert!(!CONFIG_BODY.contains("remote_control"));
    }
    #[test]
    fn supplier_command_has_exactly_the_fixed_arguments_and_environment() {
        let root = Path::new("/private/invented-root");
        let record: serde_json::Value = serde_json::from_str(include_str!("../../resources/agent-runtime-checks/codex.json")).unwrap();
        assert_eq!(record["controls"]["swbpipe-codex-embedded-private-stdio-v1"]["arguments"], serde_json::json!(SUPPLIER_ARGS));
        let command = supplier_command(root, Path::new("/.vol/123/456"), "invented-capability");
        assert_eq!(command.get_program(), "/usr/bin/sandbox-exec");
        let args: Vec<&str> = command.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(
            args,
            [
                "-f",
                "/private/invented-root/sandbox.sb",
                "/.vol/123/456",
                "--strict-config",
                "app-server",
                "--listen",
                "stdio://"
            ]
        );
        assert_eq!(command.get_current_dir(), Some(Path::new("/private/invented-root/work")));
        let mut envs: Vec<(String, String)> = command
            .get_envs()
            .map(|(k, v)| (k.to_str().unwrap().to_owned(), v.unwrap().to_str().unwrap().to_owned()))
            .collect();
        envs.sort();
        let mut expected: Vec<(String, String)> = EXPECTED_ENVIRONMENT
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        expected.sort();
        assert_eq!(envs, expected);
    }
    /// The final command at the launch boundary, captured and never executed.
    #[test]
    fn the_launched_command_is_exactly_the_fixed_one() {
        let root = fixture();
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let mut relay = ready_relay(&registry);
        let endpoint = relay.endpoint().unwrap();
        let capability = endpoint.scope().capability().to_owned();
        let lease = registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap();
        let backing = Arc::new(lease);
        let selected = supplier::SelectedSupplier::for_launch_test(Path::new("/bin/echo"), backing.clone()).unwrap();
        let expected_path = selected.launch_path().unwrap();
        let prepared = Prepared {
            runtime: Some(Runtime {
                root: root.join("runtime"),
                marker: root.join("never-created.scope"),
                scope: "invented-scope".into(),
                relay: endpoint,
                selected,
                _lease: backing,
            }),
        };
        let runtime_root = root.join("runtime");
        type Seen = (String, Vec<String>, Vec<(String, Option<String>)>, Option<PathBuf>);
        static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
        // Stands in for `Command::spawn` only: records, executes nothing.
        fn capture(command: &mut Command) -> std::io::Result<Child> {
            let args: Vec<String> = command.get_args().map(|a| a.to_str().unwrap().to_owned()).collect();
            let mut envs: Vec<(String, Option<String>)> = command
                .get_envs()
                .map(|(k, v)| (k.to_str().unwrap().to_owned(), v.map(|v| v.to_str().unwrap().to_owned())))
                .collect();
            envs.sort();
            *SEEN.lock().unwrap() = Some((
                command.get_program().to_str().unwrap().to_owned(),
                args,
                envs,
                command.get_current_dir().map(Path::to_path_buf),
            ));
            Err(std::io::Error::other("captured, not executed"))
        }
        let result = prepared.spawn_with(false, capture);
        assert!(matches!(result, Err(Error::Spawn)));
        let (program, args, envs, cwd) = SEEN.lock().unwrap().take().unwrap();
        let r = runtime_root.to_str().unwrap();
        assert_eq!(program, "/usr/bin/sandbox-exec");
        assert_eq!(
            args,
            [
                "-f".to_owned(),
                format!("{r}/sandbox.sb"),
                expected_path.to_str().unwrap().to_owned(),
                "--strict-config".to_owned(),
                "app-server".to_owned(),
                "--listen".to_owned(),
                "stdio://".to_owned(),
            ]
        );
        assert_eq!(cwd, Some(runtime_root.join("work")));
        let mut expected: Vec<(String, Option<String>)> = [
            ("HOME", format!("{r}/home")),
            ("CODEX_HOME", format!("{r}/home/codex")),
            ("TMPDIR", format!("{r}/home/tmp")),
            ("XDG_CACHE_HOME", format!("{r}/home/cache")),
            ("XDG_CONFIG_HOME", format!("{r}/home/config")),
            ("XDG_DATA_HOME", format!("{r}/home/data")),
            ("PATH", "/usr/bin:/bin".to_owned()),
            ("LANG", "en_US.UTF-8".to_owned()),
            ("SWBPIPE_AGENT_RELAY_CAPABILITY", capability),
            ("CODEX_INTERNAL_APP_SERVER_REMOTE_CONTROL_DISABLED", "1".to_owned()),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), Some(v)))
        .collect();
        expected.sort();
        assert_eq!(envs, expected);
        stop_relay(&mut relay);
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn replaced_installation_link_is_refused_before_spawn() {
        let root = fixture();
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
        let mut relay = ready_relay(&registry);
        let path = root.join("selected");
        symlink("/bin/echo", &path).unwrap();
        let lease = Arc::new(registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap());
        let selected = supplier::SelectedSupplier::for_launch_test(&path, lease.clone()).unwrap();
        let scope_dir = root.join("runtime");
        private_dir(&scope_dir).unwrap();
        let prepared = Prepared { runtime: Some(Runtime {
            root: scope_dir.clone(), marker: claim_marker(&root, "fixture").unwrap(),
            scope: "fixture".into(), relay: relay.endpoint().unwrap(), selected, _lease: lease,
        }) };
        fs::remove_file(&path).unwrap();
        symlink("/bin/false", &path).unwrap();
        let result = prepared.spawn_with(false, |_| panic!("a replaced selection must not be spawned"));
        assert!(matches!(result, Err(Error::Supplier(supplier::Error::Changed))));
        assert!(!scope_dir.exists());
        assert!(!root.join("embedded-agent.scope").exists());
        stop_relay(&mut relay);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn contained_child_inherits_nothing_from_the_application_environment() {
        // Run /usr/bin/env, not the supplier, under the same containment. The
        // test process's own environment (HOME, PATH, any CODEX_ variable) and
        // variables set on the command before containment must not reach it.
        let mut command = Command::new("/usr/bin/env");
        command
            .env("CODEX_SQLITE_HOME", "/private/invented-canary")
            .env("CODEX_HOME", "/private/invented-canary")
            .env("CODEX_INTERNAL_APP_SERVER_REMOTE_CONTROL_DISABLED", "0");
        contain_environment(&mut command, Path::new("/private/invented-root"), "invented-capability");
        let output = command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .unwrap();
        assert!(output.status.success());
        let mut seen: Vec<String> = String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        seen.sort();
        let mut expected: Vec<String> = EXPECTED_ENVIRONMENT
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        expected.sort();
        assert_eq!(seen, expected);
    }
    fn test_supplier(registry: &SolveJobRegistry) -> supplier::SelectedSupplier {
        supplier::SelectedSupplier::for_launch_test(Path::new("/bin/echo"),
            Arc::new(registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap())).unwrap()
    }

    #[test]
    fn invalid_configuration_is_refused_before_runtime_or_marker_creation() {
        let state = fixture();
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let mut relay = ready_relay(&registry);
        let lease = registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap();
        let result = prepare(
            LaunchConfig {
                selected: test_supplier(&registry),
                state_dir: state.clone(),
                model: "bad\nmodel".into(),
                context_window: 32768,
                relay: relay.endpoint().unwrap(),
            },
            lease,
        );
        assert!(matches!(result, Err(Error::InvalidConfiguration)));
        assert_eq!(fs::read_dir(&state).unwrap().count(), 0);
        stop_relay(&mut relay);
        fs::remove_dir_all(state).unwrap();
    }
    #[test]
    fn stopped_relay_endpoint_cannot_prepare_a_supplier_scope() {
        let state = fixture();
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let mut relay = ready_relay(&registry);
        let endpoint = relay.endpoint().unwrap();
        stop_relay(&mut relay);
        let lease = registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap();
        let result = prepare(
            LaunchConfig {
                selected: test_supplier(&registry),
                state_dir: state.clone(),
                model: "invented-model".into(),
                context_window: 32768,
                relay: endpoint,
            },
            lease,
        );
        assert!(matches!(result, Err(Error::InvalidConfiguration)));
        assert_eq!(fs::read_dir(&state).unwrap().count(), 0);
        fs::remove_dir_all(state).unwrap();
    }
    #[test]
    fn stale_marker_refuses_without_numeric_recovery() {
        let root = fixture();
        let marker = claim_marker(&root, "invented-scope").unwrap();
        assert_eq!(claim_marker(&root, "other"), Err(Error::StaleScope));
        assert_eq!(fs::read_to_string(marker).unwrap(), "invented-scope");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stale_selected_supplier_is_refused_before_marker_creation() {
        let state = fixture();
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let mut relay = ready_relay(&registry);
        let lease = registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap();
        let path = state.join("chosen");
        symlink("/bin/echo", &path).unwrap();
        let selected = supplier::SelectedSupplier::for_launch_test(&path,
            Arc::new(registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap())).unwrap();
        fs::remove_file(path).unwrap();
        let result = prepare(
            LaunchConfig {
                selected,
                state_dir: state.clone(),
                model: "invented-model".into(),
                context_window: 32768,
                relay: relay.endpoint().unwrap(),
            },
            lease,
        );
        assert!(matches!(
            result,
            Err(Error::Supplier(supplier::Error::Changed))
        ));
        assert_eq!(fs::read_dir(&state).unwrap().count(), 0);
        stop_relay(&mut relay);
        fs::remove_dir_all(state).unwrap();
    }
    #[test]
    fn census_requires_reserved_zombie_and_no_live_members() {
        assert_eq!(zombie_group(b"42 Z\n43 Z+\n", 42), Some(true));
        assert_eq!(zombie_group(b"42 Z\n43 S\n", 42), Some(false));
        assert_eq!(zombie_group(b"", 42), Some(false));
        assert_eq!(zombie_group(b"43 Z\n", 42), Some(false));
        assert_eq!(zombie_group(b"42 ? extra\n", 42), None);
        assert_ne!(CleanupOutcome::Unknown, CleanupOutcome::GroupStopped);
    }
    #[test]
    #[ignore = "selected installed supplier/profile probe"]
    fn selected_supplier_initializes_under_the_profile() {
        let executable = PathBuf::from(std::env::var_os("SWBPIPE_CODEX_EXECUTABLE").expect("selected Codex executable"));
        let state = fixture();
        let registry = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).expect("the registry is constructed");
        let lease = registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap();
        let mut relay = ready_relay(&registry);
        let prepared = prepare(
            LaunchConfig {
                selected: supplier::SelectedSupplier::open(&executable,
                    Arc::new(registry.acquire_interactive_ingress(STARTUP_BYTES).unwrap())).unwrap(),
                state_dir: state.clone(),
                model: "invented-native-probe-model".into(),
                context_window: 32768,
                relay: relay.endpoint().unwrap(),
            },
            lease,
        )
        .unwrap();
        let mut process = prepared.spawn_inner(true).unwrap();
        let mut stdin = process.take_stdin().unwrap();
        let stdout = process.take_stdout().unwrap();
        let stderr = process.child.as_mut().unwrap().stderr.take().unwrap();
        let limits = super::super::catalog::Catalog::load().unwrap().limits();
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let reader = std::thread::spawn(move || {
            let mut frames = super::super::framing::Reader::new(stdout, registry, limits).unwrap();
            let _ = sender.send(frames.next());
        });
        stdin.write_all(b"{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"swbpipe_native_probe\",\"version\":\"0.1\"},\"capabilities\":{\"experimentalApi\":true}}}\n").unwrap();
        stdin.flush().unwrap();
        let received = receiver.recv_timeout(Duration::from_secs(10));
        let stopped = process.close();
        drop(stdin);
        if stopped == CleanupOutcome::GroupStopped {
            reader.join().unwrap();
        }
        let mut diagnostic = String::new();
        stderr.take(8192).read_to_string(&mut diagnostic).unwrap();
        assert!(!diagnostic.contains(relay.scope().capability()));
        // No provider credential was supplied or read by this probe.
        assert_eq!(stopped, CleanupOutcome::GroupStopped);
        let frame = received
            .expect("supplier frame deadline")
            .expect("admitted frame");
        assert!(
            frame.is_some(),
            "isolated no-credential supplier did not initialize"
        );
        let frame = frame.unwrap();
        let value: serde_json::Value = serde_json::from_str(&frame.raw).unwrap();
        assert_eq!(value["id"], 1);
        assert!(value["result"].is_object());
        stop_relay(&mut relay);
        fs::remove_dir_all(state).unwrap();
    }
    /// Opt-in native custody qualification; never run by this source assignment.
    #[test]
    #[ignore = "manager-owned native process probe"]
    fn owned_group_stop_preserves_unrelated_group() {
        let mut owned = Command::new("/bin/sleep")
            .arg("30")
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let mut unrelated = Command::new("/bin/sleep")
            .arg("30")
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .unwrap();
        let stopped = stop_owned_group(&mut owned);
        let unrelated_alive = matches!(unrelated.try_wait(), Ok(None));
        let _ = unrelated.kill();
        let _ = unrelated.wait();
        // On failure do not reap the original or make another group operation:
        // retain its id until this test process exits, just as production does.
        if !stopped {
            std::mem::forget(owned);
        }
        assert!(stopped);
        assert!(unrelated_alive);
    }
}
