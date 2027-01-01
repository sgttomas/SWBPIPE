//! One file holds the whole project and opens where nothing else can be read.
pub mod support;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet, fs, os::unix::process::ExitStatusExt, path::Path, process::Command,
};
use support::{
    exchange::{self, records, values},
    history::{CONTEXT, Folder, cases, damage, every_row, free, record, rows, table},
    inventory,
    runs::runs_of_like_named_packs,
};
use swbpipe_model_records::{
    binary64::canonical_json_binary64_v1_text,
    model::{Author, Model, Origin},
};
use swbpipe_project_store::{
    Annotation, Durability, Entry, Evaluation, FORMAT_VERSION, ImportedValue, Project,
    ProjectError, Run, Solver, save as save_model,
};
use swbpipe_results::reader::{Filter, Query, Row};

fn sha256(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}

type Fact = (String, String);

fn label(name: &str) -> Annotation {
    Annotation {
        name: name.into(),
        tags: vec!["issued".into(), "Δ".into()],
        notes: "As sent on Monday".into(),
    }
}

fn row_facts(solve: &str, rows: &[Row]) -> Vec<Fact> {
    rows.iter()
        .enumerate()
        .map(|(n, row)| {
            let bits = row.value.map(f64::to_bits);
            (format!("row {n} of {solve}"), format!("{bits:?} {row:?}"))
        })
        .collect()
}

fn entry_facts(name: &str, held: &(Entry, Vec<ImportedValue>), of: String) -> Fact {
    let bits: Vec<_> = held.1.iter().map(|v| v.value.to_bits()).collect();
    (format!("record {name}"), format!("{of} {held:?} {bits:?}"))
}

fn run_fact(state: &str, solve: &str, run: &Run, all: &[Evaluation], read: &[Row]) -> Fact {
    let what = format!("{state} {solve} {run:?} {all:?} {read:?}");
    ("run".into(), what)
}

fn solves() -> [(&'static str, f64, usize); 3] {
    [("one", 1.0, 0), ("two", 2.0, 0), ("three", 3.0, 1)]
}

// Why: These come from what the test gave the store, never from a file the store wrote.
fn given(states: [&Model; 2], open: &Model) -> Vec<Fact> {
    let mut facts = vec![("open model".into(), open.stored().to_owned())];
    for (n, state) in states.into_iter().enumerate() {
        facts.push((format!("state {n}"), state.stored().to_owned()));
        let named = if n == 0 {
            label("Rev 0")
        } else {
            Annotation::default()
        };
        facts.push((format!("label of state {n}"), format!("{named:?}")));
        for (name, seed, _) in solves().into_iter().filter(|solve| solve.2 == n) {
            let told = ("sparse_interactive", Solver::Person, "0.0.0", cases());
            let head = format!("{} {told:?} {CONTEXT}", state.state_id());
            facts.push((format!("solve {name}"), head));
            let named = if name == "two" {
                label("Hot")
            } else {
                Annotation::default()
            };
            facts.push((format!("label of {name}"), format!("{named:?}")));
            let held = table(name, &state.state_id(), &rows(seed), true);
            let read = |offset| {
                let page = held.page(&page_from(offset)).unwrap();
                page.rows.into_iter().map(|p| p.row).collect::<Vec<_>>()
            };
            facts.extend(row_facts(name, &read(0)));
            let last = held.len() - 1;
            let field = held.member_basis(last).unwrap();
            facts.push((format!("field of {name}"), format!("{:?}", field.spans())));
        }
    }
    let ids = states.map(Model::state_id);
    for (name, entry, state, solve) in records(&ids[0], &ids[1]) {
        let of = format!("{:?} {solve:?}", Some(state));
        facts.push(entry_facts(&name, &(entry, values(&name)), of));
    }
    let solved = table("one", &ids[0], &rows(1.0), true);
    let page = solved.page(&page_from(0)).unwrap();
    let read = [0, 1, 3, 8].map(|at: usize| page.rows[at].row.clone());
    for (run, all) in runs_of_like_named_packs() {
        facts.push(run_fact(&ids[0], "one", &run, &all, &read));
    }
    facts
}

fn page_from(offset: usize) -> Query {
    Query {
        filter: Filter::default(),
        sort: None,
        offset,
        limit: 1000,
        locate: None,
    }
}

fn contents(path: &Path) -> Vec<Fact> {
    let opened = Project::open(path, &free()).unwrap();
    let project = &opened.project;
    let mut facts = vec![("open model".into(), opened.model.stored().to_owned())];
    for (n, state) in project.history(&free()).unwrap().iter().enumerate() {
        let model = project.model(&state.state, &free()).unwrap();
        facts.push((format!("state {n}"), model.stored().to_owned()));
        facts.push((format!("label of state {n}"), format!("{:?}", state.label)));
        for solve in &state.solves {
            let name = &solve.solve;
            let told = (
                solve.mode.as_str(),
                solve.solver,
                solve.build.as_str(),
                &solve.cases,
            );
            let context = project.context(name, &free()).unwrap();
            facts.push((
                format!("solve {name}"),
                format!("{} {told:?} {context}", solve.state),
            ));
            facts.push((format!("label of {name}"), format!("{:?}", solve.label)));
            let table = project.table(name).unwrap();
            facts.extend(row_facts(name, &every_row(&table)));
            let field = table.spans(table.len() - 1, &free()).unwrap();
            facts.push((format!("field of {name}"), format!("{field:?}")));
        }
    }
    let entries = project.entries(&free()).unwrap();
    for head in entries.iter().filter(|head| head.kind != "run") {
        let of = format!("{:?} {:?}", head.state, head.solve.as_deref());
        let held = project.entry(&head.name, &free()).unwrap();
        facts.push(entry_facts(&head.name, &held, of));
    }
    for head in project.runs(&free()).unwrap() {
        let page = project.run_page(&head.name, 0, 1000, &free()).unwrap();
        let read: Vec<_> = page.rows.into_values().collect();
        let all = &page.evaluations;
        facts.push(run_fact(&head.state, &head.solve, &head.run, all, &read));
    }
    facts
}

fn compare(found: &[Fact], given: &[Fact]) {
    for (found, given) in found.iter().zip(given) {
        assert_eq!(found.0, given.0);
        assert!(found.1 == given.1, "{} is not as it was given", given.0);
    }
    assert_eq!(found.len(), given.len());
}

fn filled() -> (Project, Model, Model) {
    let (project, first, second) = exchange::filled();
    project
        .label_state(&first.state_id(), &label("Rev 0"), &free())
        .unwrap();
    project.label_solve("two", &label("Hot"), &free()).unwrap();
    for (run, all) in runs_of_like_named_packs() {
        let kept = project.record_run(
            &run,
            || all.iter().cloned(),
            &first.state_id(),
            "one",
            &free(),
        );
        assert!(kept.unwrap().new);
    }
    let draft = first.records();
    println!("{} fields of every kind", inventory(draft).unwrap());
    let mut sources = BTreeSet::new();
    for field in draft.records.iter().flat_map(|row| row.fields.values()) {
        let Some(entered) = &field.entered else {
            continue;
        };
        let source = &entered.source;
        if let Origin::Library { file, version, .. } = &source.origin {
            sources.insert(format!("library {file} {version}"));
        }
        if source.author == Author::Assistant {
            let confirmed = source.confirmation.is_some();
            sources.insert(format!("assistant {} {confirmed}", source.pending));
        }
    }
    let wanted = [
        "assistant false true",
        "assistant true false",
        "library insulation.json 7",
        "library invented.json 3",
    ];
    assert_eq!(sources.into_iter().collect::<Vec<_>>(), wanted);
    (project, first, second)
}

const CONTENTS: &str = "SWBPIPE_TRIAL_CONTENTS";

#[test]
fn confined_reader() {
    if let Some(path) = std::env::var_os(CONTENTS) {
        println!(
            "contents {}",
            hex(&format!("{:?}", contents(Path::new(&path))))
        );
    }
}

fn hex(text: &str) -> String {
    format!("{:x}", Sha256::digest(text))
}

fn confined(path: &Path, also_readable: &str) -> std::process::Output {
    let test = std::env::current_exe().unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../results/kinds")
        .canonicalize()
        .unwrap();
    let mut profile = String::from(
        "(version 1)(deny default)(allow process-exec*)(allow sysctl-read)(allow mach-lookup)\
         (allow file-read-metadata)(allow file-read* (literal \"/\") (subpath \"/usr/lib\")\
         (subpath \"/System\") (subpath \"/private/var/db/dyld\") (subpath \"/dev\")",
    );
    for allowed in [test.as_path(), &kinds] {
        profile += &format!("(subpath {:?})", allowed.to_str().unwrap());
    }
    profile += also_readable;
    profile += ")";
    Command::new("/usr/bin/sandbox-exec")
        .args(["-p", &profile])
        .arg(&test)
        .args(["--exact", "confined_reader", "--nocapture"])
        .env_clear()
        .env(CONTENTS, path)
        .output()
        .unwrap()
}

#[test]
fn a_moved_and_a_copied_file_each_open_whole_with_nothing_else_readable() {
    // Why: Other saves in this test process can occupy the single directory sync worker after rename.
    const CHILD: &str = "SWBPIPE_TRIAL_MOVE_COPY";
    if std::env::var_os(CHILD).is_none() {
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "a_moved_and_a_copied_file_each_open_whole_with_nothing_else_readable",
                "--nocapture",
            ])
            .env_clear()
            .env("TMPDIR", std::env::temp_dir())
            .env(CHILD, "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && text.contains("move and copy checked"),
            "{text}\n{errors}"
        );
        return;
    }
    let folder = Folder::new();
    let (project, first, model) = filled();
    let expected = given([&first, &model], &model);
    let path = folder.file("line.swbpipe");
    let saved = project.save(&path, &model, &free()).unwrap();
    assert_eq!(saved.durability, Durability::Synced);
    assert_eq!(saved.file.sha256.as_deref(), Some(sha256(&path).as_str()));
    assert_eq!(saved.file.bytes, fs::metadata(&path).unwrap().len());
    assert_eq!(folder.names(), ["line.swbpipe"]);
    compare(&contents(&path), &expected);
    let [moved, copied] = ["Moved", "Copied"].map(|name| {
        let place = folder.file(name);
        fs::create_dir(&place).unwrap();
        place.join("sent.swbpipe")
    });
    fs::copy(&path, &copied).unwrap();
    fs::rename(&path, &moved).unwrap();
    for place in [&moved, &copied] {
        compare(&contents(place), &expected);
        // Why: Without this control, a sandbox that allowed everything would also pass.
        assert!(!confined(place, "").status.success());
        let output = confined(place, &format!("(literal {:?})", place.to_str().unwrap()));
        let text = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}\n{errors}");
        assert!(
            text.contains(&format!("contents {}", hex(&format!("{expected:?}")))),
            "{text}"
        );
        assert_eq!(fs::read_dir(place.parent().unwrap()).unwrap().count(), 1);
    }
    let database = Connection::open(&moved).unwrap();
    let check: String = database
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(check, "ok");
    assert!(
        !database
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    println!("move and copy checked");
}

#[test]
fn an_unsaved_project_opens_no_file_and_a_saved_one_grows_only_by_what_was_added() {
    let folder = Folder::new();
    let (project, _, model) = filled();
    assert!(folder.names().is_empty());
    let path = folder.file("line.swbpipe");
    let first = project.save(&path, &model, &free()).unwrap().file.bytes;
    let same = support::history::save_next(&project, &path, "same.swbpipe", &model);
    assert_eq!(fs::metadata(&same).unwrap().len(), first);
    let before = contents(&same);
    let bytes = fs::read(&same).unwrap();
    record(&project, &model, "four", &rows(9.0));
    assert_eq!(contents(&same), before);
    let pending = project.history(&free()).unwrap();
    let refused = project.save(&same, &model, &free()).unwrap_err();
    assert!(matches!(refused, ProjectError::Refused(_)), "{refused}");
    assert!(refused.to_string().contains("Save As"), "{refused}");
    assert_eq!(project.history(&free()).unwrap(), pending);
    project.verify("four", &free()).unwrap();
    assert!(fs::read(&same).unwrap() == bytes);
    let next = support::history::save_next(&project, &same, "more.swbpipe", &model);
    assert_ne!(contents(&next), before);
    Project::open(&next, &free())
        .unwrap()
        .project
        .verify("four", &free())
        .unwrap();
    assert_eq!(contents(&same), before);
}

#[test]
fn a_claim_after_selection_keeps_both_files_and_the_unsaved_history() {
    use std::{cell::Cell, io::Write};
    use support::history::Pool;
    use swbpipe_project_store::{Lease, Memory, NewFile};

    const OTHER: &[u8] = b"other writer\0\xff\n";
    struct Claim<'a> {
        name: &'a Path,
        claimed: Cell<bool>,
        pool: Pool,
    }

    impl Memory for Claim<'_> {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
            // Why: The name was free when chosen. Claim it deterministically during admission.
            if what == "saving the project" && !self.claimed.replace(true) {
                fs::File::create_new(self.name)
                    .unwrap()
                    .write_all(OTHER)
                    .unwrap();
            }
            self.pool.reserve(what, bytes)
        }
    }

    let folder = Folder::new();
    let path = folder.file("original.swbpipe");
    let (project, _, model) = filled();
    project.save(&path, &model, &free()).unwrap();
    let original = fs::read(&path).unwrap();
    let edited = support::history::changed(&model, 42.);
    record(&project, &model, "pending", &rows(4.0));
    let history = project.history(&free()).unwrap();
    let pending = every_row(&project.table("pending").unwrap());

    let next = folder.file("next.swbpipe");
    drop(NewFile::choose(&next).unwrap());
    assert!(!next.exists());
    assert_eq!(project.history(&free()).unwrap(), history);
    let claim = Claim {
        name: &next,
        claimed: Cell::new(false),
        pool: free(),
    };
    let refused = project.save(&next, &edited, &claim).unwrap_err();
    assert!(claim.claimed.get());
    assert!(refused.to_string().contains("Save As"), "{refused}");
    assert_eq!(claim.pool.now(), 0);
    assert_eq!(folder.names(), ["next.swbpipe", "original.swbpipe"]);
    assert!(fs::read(&path).unwrap() == original);
    assert_eq!(fs::read(&next).unwrap(), OTHER);
    assert_eq!(project.history(&free()).unwrap(), history);
    assert_eq!(every_row(&project.table("pending").unwrap()), pending);

    let saved = support::history::save_next(&project, &path, "continued.swbpipe", &edited);
    let opened = Project::open(&saved, &free()).unwrap();
    assert_eq!(opened.model.stored(), edited.stored());
    assert_eq!(
        every_row(&opened.project.table("pending").unwrap()),
        pending
    );
    assert_eq!(fs::read(&next).unwrap(), OTHER);
}

#[test]
fn a_model_file_from_before_projects_opens_with_no_history_and_saves_as_a_project() {
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let old = folder.file("line.json");
    let written = save_model(&old, &model).unwrap();
    let opened = Project::open(&old, &free()).unwrap();
    assert_eq!(opened.model.stored(), model.stored());
    assert_eq!(opened.file.sha256, Some(written.file.sha256));
    assert!(opened.project.history(&free()).unwrap().is_empty());
    let bytes = fs::read(&old).unwrap();
    let path = folder.file("line.swbpipe");
    opened.project.save(&path, &opened.model, &free()).unwrap();
    assert_eq!(fs::read(&old).unwrap(), bytes);
    let again = Project::open(&path, &free()).unwrap();
    assert_eq!(again.model.stored(), model.stored());
    assert_eq!(again.project.history(&free()).unwrap().len(), 1);
    fs::write(&old, "{\"schema_version\":").unwrap();
    assert!(matches!(
        Project::open(&old, &free()),
        Err(ProjectError::File(_))
    ));
}

fn altered(folder: &Folder, name: &str, sql: &str) -> Result<(), ProjectError> {
    let (project, _, model) = filled();
    let path = folder.file(name);
    project.save(&path, &model, &free()).unwrap();
    Connection::open(&path).unwrap().execute_batch(sql).unwrap();
    let bytes = fs::read(&path).unwrap();
    let answer = Project::open(&path, &free()).map(drop);
    assert_eq!(fs::read(&path).unwrap(), bytes, "opening changed the file");
    answer
}

#[test]
fn newer_older_foreign_and_damaged_files_are_refused_by_name_and_left_alone() {
    let folder = Folder::new();
    let newer = format!("PRAGMA user_version = {}", FORMAT_VERSION + 1);
    let refusal = altered(&folder, "newer", &newer).unwrap_err();
    assert!(matches!(refusal, ProjectError::Newer { found } if found == FORMAT_VERSION + 1));
    assert!(refusal.to_string().contains("newer SWBPIPE"));
    let older = altered(&folder, "older", "PRAGMA user_version = 0").unwrap_err();
    assert!(matches!(older, ProjectError::Damaged(_)));
    let foreign = altered(&folder, "foreign", "PRAGMA application_id = 7").unwrap_err();
    assert!(matches!(foreign, ProjectError::Foreign));
    for (name, sql) in [
        ("rule", "DROP TRIGGER solve_DELETE"),
        ("table", "DROP TABLE span"),
        ("save", "DROP TRIGGER save_DELETE; DELETE FROM save; CREATE TRIGGER save_DELETE BEFORE DELETE ON save
                 BEGIN SELECT RAISE(ABORT, 'PROJECT-HISTORY-FIXED'); END"),
        (
            "state",
            "PRAGMA foreign_keys = OFF; INSERT INTO save VALUES (99, 99, '', '')",
        ),
        (
            "model",
            "DROP TRIGGER state_UPDATE; UPDATE state SET bytes = bytes - 1;
             CREATE TRIGGER state_UPDATE BEFORE UPDATE ON state
                 BEGIN SELECT RAISE(ABORT, 'PROJECT-HISTORY-FIXED'); END",
        ),
    ] {
        let refusal = altered(&folder, name, sql).unwrap_err();
        assert!(
            matches!(refusal, ProjectError::Damaged(_)),
            "{name} {refusal}"
        );
    }
    let kept = altered(&folder, "ahead", "PRAGMA journal_mode = WAL").unwrap_err();
    assert!(kept.to_string().contains("journal mode"), "{kept}");
    let beside = folder.names();
    assert!(
        !beside.iter().any(|name| name.starts_with("ahead-")),
        "{beside:?}"
    );
    assert!(altered(&folder, "control", "SELECT 1").is_ok());

    let (project, _, model) = filled();
    let path = folder.file("cut");
    project.save(&path, &model, &free()).unwrap();
    let bytes = fs::read(&path).unwrap();
    for length in [16, 100, 4096, bytes.len() / 2] {
        fs::write(&path, &bytes[..length]).unwrap();
        let refusal = Project::open(&path, &free())
            .map(|opened| {
                let solves = ["one", "two", "three"];
                solves.map(|name| opened.project.verify(name, &free()))
            })
            .map(|checks| checks.into_iter().find_map(Result::err));
        assert!(!matches!(refusal, Ok(None)), "{length} bytes passed");
    }
}

#[test]
fn a_file_is_called_damaged_only_when_it_is_recognised_as_a_project() {
    let folder = Folder::new();
    let (project, _, model) = filled();
    let path = folder.file("sound.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    let recorded = project.history(&free()).unwrap();
    let solves: usize = recorded.iter().map(|state| state.solves.len()).sum();
    assert!(solves > 1);
    assert_eq!(opened.solves, solves as u64);
    let bytes = fs::read(&path).unwrap();
    let refusal = |contents: &[u8]| {
        let path = folder.file("other");
        fs::write(&path, contents).unwrap();
        Project::open(&path, &free()).map(drop).unwrap_err()
    };
    assert!(matches!(refusal(b""), ProjectError::Empty));
    // Why: A project whose beginning is gone looks like any other unknown file, so the words allow for both.
    for unknown in [&b"notes"[..], b" \n", b"[]", &bytes[1..], b"\xff\xfe{"] {
        let refusal = refusal(unknown);
        assert!(matches!(refusal, ProjectError::Unknown), "{refusal}");
        assert!(refusal.to_string().contains("or its beginning is damaged"));
    }
    let mut mode = bytes.clone();
    mode[18] = 9;
    for damaged in [&bytes[..17], &bytes[..bytes.len() / 2], &mode] {
        let refusal = refusal(damaged);
        assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
        assert!(!refusal.to_string().contains("file:"), "{refusal}");
    }
    // Why: The model reader allows any blank space before the model but no byte-order mark, so opening does too.
    let spaced = format!("{}{}", " \n".repeat(80_000), model.stored());
    fs::write(&path, &spaced).unwrap();
    assert_eq!(Project::open(&path, &free()).unwrap().solves, 0);
    let marked = format!("\u{feff}{}", model.stored());
    assert!(Model::open(&spaced).is_ok() && Model::open(&marked).is_err());
    assert!(matches!(refusal(marked.as_bytes()), ProjectError::Unknown));

    let path = folder.file("used.swbpipe");
    fs::write(&path, &bytes).unwrap();
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let locked = Project::open(&path, &free()).map(drop).unwrap_err();
    assert_eq!(
        locked.to_string(),
        "Another program is using this project file. Close the file there, then try again."
    );
}

const WATCHED: &str = "SWBPIPE_TRIAL_WATCHED";

#[test]
fn watched_project() {
    let Some(folder) = std::env::var_os(WATCHED) else {
        return;
    };
    let folder = Path::new(&folder);
    match std::env::var("SWBPIPE_TRIAL_FAULT").as_deref() {
        Ok("connect") => drop(std::net::TcpStream::connect("127.0.0.1:9")),
        Ok("write") => drop(fs::write(folder.with_extension("aside"), "x")),
        _ => {}
    }
    let (project, first, model) = filled();
    let path = folder.join("line.swbpipe");
    project.save(&path, &model, &free()).unwrap();
    record(&project, &first, "again", &rows(6.0));
    let next = support::history::save_next(&project, &path, "more.swbpipe", &model);
    assert!(!contents(&next).is_empty());
    Project::open(&next, &free())
        .unwrap()
        .project
        .verify("again", &free())
        .unwrap();
    println!("the whole trial ran");
}

// Why: The kernel kills the process at its first attempt, so an attempt cannot pass unseen.
#[test]
fn a_project_connects_to_nothing_and_writes_nothing_beside_its_own_file() {
    let folder = Folder::new();
    let place = folder.file("work");
    fs::create_dir(&place).unwrap();
    // Why: The system opens its tracing device in every program it starts.
    let profile = format!(
        "(version 1)(allow default)(deny network* (with send-signal SIGKILL))\
         (deny file-write* (with send-signal SIGKILL))\
         (allow file-write* (subpath {:?}) (literal \"/dev/null\") (literal \"/dev/dtracehelper\"))",
        place.to_str().unwrap()
    );
    let run = |fault: &str| {
        let output = Command::new("/usr/bin/sandbox-exec")
            .args(["-p", &profile])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", "watched_project", "--nocapture"])
            .env(WATCHED, &place)
            .env("SWBPIPE_TRIAL_FAULT", fault)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        (
            output.status,
            said.contains("the whole trial ran"),
            format!("{said}{}", String::from_utf8_lossy(&output.stderr)),
        )
    };
    let (status, whole, said) = run("none");
    assert!(status.success() && whole, "{status} {said}");
    let left: BTreeSet<_> = fs::read_dir(&place)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        left,
        BTreeSet::from([place.join("line.swbpipe"), place.join("more.swbpipe")])
    );
    for fault in ["connect", "write"] {
        let (status, whole, _) = run(fault);
        assert_eq!(status.signal(), Some(9), "{fault}");
        assert!(!whole, "{fault} was not noticed");
    }
}

#[test]
fn common_numeric_inputs_keep_their_bytes_and_hash_in_a_project() {
    let folder = Folder::new();
    let vectors: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../fixtures/canonical_hash/binary64_transport_vectors.json"
    ))
    .unwrap();
    let sample = r#"{"schema_version":"1.0.0","project":{"id":"model","kind":"project","fields":{},"source":{"origin":{"kind":"entered"},"author":"person","pending":false}},"records":[{"kind":"node","id":"n72","source":{"author":"person","pending":false,"origin":{"kind":"entered"}},"fields":{"x":{"entered":{"value":{"value":NUMBER,"unit":"m"},"source":{"author":"person","origin":{"kind":"entered"},"pending":false}}}}}]}"#;
    let mut states = BTreeSet::new();
    let project = Project::new().unwrap();
    for (index, row) in vectors["vectors"].as_array().unwrap().iter().enumerate() {
        let path = folder.file(&format!("numbers-{index}.swbpipe"));
        let raw = sample.replace("NUMBER", row["decimal"].as_str().unwrap());
        let earlier = canonical_json_binary64_v1_text(&raw).unwrap();
        let hash = format!("{:x}", Sha256::digest(earlier.as_bytes()));
        let model = Model::open(&raw).unwrap();
        project.save(&path, &model, &free()).unwrap();
        let opened = Project::open(&path, &free()).unwrap();
        assert_eq!(opened.file.state, hash);
        for read in [opened.model, opened.project.model(&hash, &free()).unwrap()] {
            assert_eq!(read.stored(), earlier);
            let value = read.get("n72").unwrap().quantity("x").unwrap().value;
            let bits = row["bits_hex"].as_str().unwrap();
            assert_eq!(format!("{:016x}", value.to_bits()), bits);
        }
        states.insert(hash);
    }
    assert!(states.len() > 20);
}

#[test]
fn an_altered_save_is_refused_by_name_and_never_opens_another_model() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let (project, first, second) = filled();
    project.save(&path, &first, &free()).unwrap();
    let path = support::history::save_next(&project, &path, "second.swbpipe", &second);
    let broken = folder.file("broken.swbpipe");
    let opened = |sql: &str| {
        fs::copy(&path, &broken).unwrap();
        damage(&broken, sql);
        Project::open(&broken, &free())
    };
    let sound = opened("UPDATE save SET recorded = recorded").unwrap();
    assert_eq!(sound.model.stored(), second.stored());
    assert!(sound.project.history(&free()).is_ok());
    for (sql, save) in [
        (
            "UPDATE save SET state = (SELECT state FROM save WHERE id = 1) WHERE id = 2",
            "save 2",
        ),
        (
            "UPDATE save SET recorded = '2001-01-01T00:00:00.000Z' WHERE id = 2",
            "save 2",
        ),
        ("UPDATE save SET digest = '' WHERE id = 2", "save 2"),
        ("UPDATE save SET id = 7 WHERE id = 1", "save 7"),
    ] {
        let refusal = opened(sql).map(drop).unwrap_err();
        assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
        assert!(refusal.to_string().contains(save), "{sql} gave {refusal}");
    }
    let lost = opened("UPDATE save SET state = 999 WHERE id = 1").unwrap();
    let refusal = lost.project.history(&free()).unwrap_err();
    assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
    // Why: An earlier save shows only in the history, so it is checked there.
    let earlier =
        opened("UPDATE save SET state = (SELECT state FROM save WHERE id = 2) WHERE id = 1");
    let refusal = earlier.unwrap().project.history(&free()).unwrap_err();
    assert!(refusal.to_string().contains("save 1"), "{refusal}");
}

#[test]
fn an_altered_time_or_label_is_refused_by_name_and_the_project_still_opens() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let (project, first, second) = filled();
    let label = Annotation {
        name: "Before the support moved".into(),
        tags: vec!["review".into()],
        notes: "Checked by hand.".into(),
    };
    let state = first.state_id();
    project.label_state(&state, &label, &free()).unwrap();
    project.label_solve("one", &label, &free()).unwrap();
    project.save(&path, &second, &free()).unwrap();
    let broken = folder.file("broken.swbpipe");
    let on_state = format!("WHERE target = 'state:{state}'");
    let time = format!("WHERE hash = '{state}'");
    for (act, named) in [
        (
            format!("UPDATE state SET recorded = '2001-01-01T00:00:00.000Z' {time}"),
            &state[..],
        ),
        (format!("UPDATE state SET digest = '' {time}"), &state),
        (
            format!("UPDATE annotation SET name = 'After' {on_state}"),
            &state,
        ),
        (
            format!("UPDATE annotation SET tags = '[]' {on_state}"),
            &state,
        ),
        (
            format!("UPDATE annotation SET notes = '' {on_state}"),
            &state,
        ),
        (
            "UPDATE annotation SET name = 'x' WHERE target = 'solve:one'".into(),
            "solve:one",
        ),
        // Why: Each label is sound by itself. Only its place is wrong.
        (
            "DELETE FROM annotation WHERE target = 'solve:one';
             UPDATE annotation SET target = 'solve:one' WHERE target LIKE 'state:%'
                   AND name = 'Before the support moved'"
                .into(),
            "solve:one",
        ),
    ] {
        fs::copy(&path, &broken).unwrap();
        damage(&broken, &act);
        let opened = Project::open(&broken, &free()).unwrap();
        assert_eq!(opened.model.stored(), second.stored());
        let refusal = opened.project.history(&free()).unwrap_err();
        assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
        assert!(refusal.to_string().contains(named), "{act} gave {refusal}");
    }
}

#[test]
fn the_open_receipt_reports_the_declared_total_even_if_the_history_has_gaps() {
    let folder = Folder::new();
    let path = folder.file("study-3.swbpipe");
    let broken = folder.file("damaged.swbpipe");
    let project = Project::new().unwrap();
    let model = Model::from_records(support::complete()).unwrap();
    for count in 0..=3 {
        let path = folder.file(&format!("study-{count}.swbpipe"));
        if count > 0 {
            record(&project, &model, &format!("solve {count}"), &[]);
        }
        project.save(&path, &model, &free()).unwrap();
        let opened = Project::open(&path, &free()).unwrap();
        assert_eq!(opened.solves, count);
        assert!(opened.missing.is_empty());
        assert_eq!(opened.project.history(&free()).unwrap()[0].solves.len() as u64, count);
    }
    for (which, remaining, tail) in [
        ("id = 2", 2, false),
        ("id = 3", 2, true),
        ("id >= 2", 1, true),
        ("id != 2", 1, true),
        ("id > 0", 0, true),
    ] {
        fs::copy(&path, &broken).unwrap();
        damage(&broken, &format!("DELETE FROM solve WHERE {which}"));
        let opened = Project::open(&broken, &free()).unwrap();
        assert_eq!(opened.solves, 3, "{which}");
        assert_eq!(opened.missing.iter().any(|line| line.contains("solve")), tail);
        let refused = opened.project.history(&free()).unwrap_err();
        assert!(refused.to_string().contains(&format!("{remaining} of its 3 solve records")), "{refused}");
    }
}

#[test]
fn a_lost_last_save_is_refused_and_any_other_lost_last_record_is_said() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let (project, first, second) = filled();
    project.save(&path, &first, &free()).unwrap();
    let path = support::history::save_next(&project, &path, "second.swbpipe", &second);
    let broken = folder.file("broken.swbpipe");
    let damaged_copy = |source: &Path, act: &str| {
        fs::copy(source, &broken).unwrap();
        damage(&broken, act);
        Project::open(&broken, &free())
    };
    let opened = |act: &str| damaged_copy(&path, act);
    assert!(
        opened("UPDATE total SET save = save")
            .unwrap()
            .missing
            .is_empty()
    );
    let last =
        |table: &str| format!("DELETE FROM {table} WHERE id = (SELECT max(id) FROM {table})");
    let refusal = opened(&last("save")).map(drop).unwrap_err();
    assert!(refusal.to_string().contains("last save"), "{refusal}");
    for table in ["solve", "entry"] {
        let found = opened(&last(table)).unwrap();
        assert_eq!(found.model.stored(), second.stored());
        assert_eq!(found.missing.len(), 1, "{:?}", found.missing);
        assert!(found.missing[0].contains(table), "{:?}", found.missing);
        let listed = match table {
            "entry" => found.project.entries(&free()).map(drop),
            _ => found.project.history(&free()).map(drop),
        };
        assert!(listed.unwrap_err().to_string().contains(table));
        // Why: A save must neither forget the loss nor give the lost number to a new record.
        let kept = folder.file(&format!("kept-{table}.swbpipe"));
        record(
            &found.project,
            &second,
            &format!("after {table}"),
            &rows(9.0),
        );
        found.project.save(&kept, &second, &free()).unwrap();
        let again = Project::open(&kept, &free()).unwrap();
        let listed = again.project.history(&free()).map(drop);
        assert_eq!(listed.is_err(), table == "solve");
    }
    // Why: The open model is that of the first state again, so the second can go without it.
    let returned = support::history::save_next(&project, &path, "returned.swbpipe", &first);
    let opened = |act: &str| damaged_copy(&returned, act);
    let found = opened("DELETE FROM state WHERE id = 2").unwrap();
    assert_eq!(found.model.stored(), first.stored());
    assert_eq!(found.missing.len(), 1, "{:?}", found.missing);
    assert!(found.missing[0].contains("state"), "{:?}", found.missing);
    for act in [
        "DELETE FROM total",
        "UPDATE total SET save = save - 1",
        "UPDATE total SET solve = solve - 1",
        "UPDATE total SET digest = ''",
    ] {
        let refusal = opened(act).map(drop).unwrap_err();
        assert!(
            refusal.to_string().contains("count of records"),
            "{refusal}"
        );
    }
}

#[test]
fn a_record_gone_from_the_middle_is_noticed_by_every_list_it_belongs_to() {
    let folder = Folder::new();
    let path = folder.file("line.swbpipe");
    let (project, first, second) = filled();
    project.save(&path, &first, &free()).unwrap();
    let path = support::history::save_next(&project, &path, "second.swbpipe", &second);
    let path = support::history::save_next(&project, &path, "returned.swbpipe", &first);
    let broken = folder.file("broken.swbpipe");
    for (table, records) in [
        ("save", false),
        ("solve", false),
        ("state", false),
        ("entry", true),
    ] {
        for which in ["1", "2"] {
            fs::copy(&path, &broken).unwrap();
            damage(&broken, &format!("DELETE FROM {table} WHERE id = {which}"));
            let list = Project::open(&broken, &free()).and_then(|opened| match records {
                true => opened.project.entries(&free()).map(drop),
                false => opened.project.history(&free()).map(drop),
            });
            let refusal = list.expect_err(table);
            assert!(matches!(refusal, ProjectError::Damaged(_)), "{refusal}");
            println!("{table} {which}: {refusal}");
        }
    }
}
