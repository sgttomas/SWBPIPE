//! One file holds the whole project and opens where nothing else can be read.
pub mod support;
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};
use support::history::{Folder, changed, free, record, rows};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Durability, FORMAT_VERSION, Project, ProjectError, StateHead, save as save_model,
};

fn sha256(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}

fn filled() -> (Project, Model) {
    let first = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &first, "one", &rows(1.0));
    record(&project, &first, "two", &rows(2.0));
    let second = changed(&first, 4.0);
    record(&project, &second, "three", &rows(3.0));
    (project, second)
}

fn contents(path: &Path) -> String {
    let opened = Project::open(path, &free()).unwrap();
    let history: Vec<StateHead> = opened.project.history(&free()).unwrap();
    let mut text = format!("{}\n{}\n", opened.model.stored(), opened.file.state);
    for state in &history {
        text += &serde_json::to_string(state).unwrap();
        text += opened
            .project
            .model(&state.state, &free())
            .unwrap()
            .stored();
        for solve in &state.solves {
            opened.project.verify(&solve.solve, &free()).unwrap();
            let table = opened.project.table(&solve.solve).unwrap();
            for ordinal in 0..table.len() {
                let row = swbpipe_results::reader::Rows::row(&table, ordinal).unwrap();
                text += &format!("{:?} {row:?}\n", row.value.map(f64::to_bits));
            }
        }
    }
    text
}

const CONTENTS: &str = "SWBPIPE_TRIAL_CONTENTS";

#[test]
fn confined_reader() {
    if let Some(path) = std::env::var_os(CONTENTS) {
        println!("contents {}", hex(&contents(Path::new(&path))));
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
    let folder = Folder::new();
    let (project, model) = filled();
    let path = folder.file("line.swbpipe");
    let saved = project.save(&path, &model, &free()).unwrap();
    assert_eq!(saved.durability, Durability::Synced);
    assert_eq!(saved.file.sha256.as_deref(), Some(sha256(&path).as_str()));
    assert_eq!(saved.file.bytes, fs::metadata(&path).unwrap().len());
    assert_eq!(folder.names(), ["line.swbpipe"]);
    let expected = contents(&path);
    let [moved, copied] = ["Moved", "Copied"].map(|name| {
        let place = folder.file(name);
        fs::create_dir(&place).unwrap();
        place.join("sent.swbpipe")
    });
    fs::copy(&path, &copied).unwrap();
    fs::rename(&path, &moved).unwrap();
    for place in [&moved, &copied] {
        assert_eq!(contents(place), expected);
        // Why: Without this control, a sandbox that allowed everything would also pass.
        assert!(!confined(place, "").status.success());
        let output = confined(place, &format!("(literal {:?})", place.to_str().unwrap()));
        let text = String::from_utf8(output.stdout).unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}\n{errors}");
        assert!(
            text.contains(&format!("contents {}", hex(&expected))),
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
}

#[test]
fn an_unsaved_project_opens_no_file_and_a_saved_one_grows_only_by_what_was_added() {
    let folder = Folder::new();
    let (project, model) = filled();
    assert!(folder.names().is_empty());
    let path = folder.file("line.swbpipe");
    let first = project.save(&path, &model, &free()).unwrap().file.bytes;
    let same = project.save(&path, &model, &free()).unwrap();
    assert!(same.replaced);
    assert_eq!(same.file.bytes, first);
    let before = contents(&path);
    record(&project, &model, "four", &rows(9.0));
    assert_eq!(contents(&path), before);
    project.save(&path, &model, &free()).unwrap();
    assert_ne!(contents(&path), before);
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
    let (project, model) = filled();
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
            "PRAGMA foreign_keys = OFF; INSERT INTO save VALUES (99, 99, '')",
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

    let (project, model) = filled();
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
