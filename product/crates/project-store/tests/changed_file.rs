//! Another program can change, replace or hold the file while SWBPIPE has it open.
pub mod support;
use rusqlite::Connection;
use std::{
    cell::Cell,
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use support::history::{Folder, changed, damage, every_row, free, kinds, record, rows};
use swbpipe_model_records::model::Model;
use swbpipe_project_store::{
    Lease, Memory, Need, OpenedProject, Project, ProjectError, SolveTable,
};

fn saved(folder: &Folder, name: &str) -> (std::path::PathBuf, OpenedProject) {
    let model = Model::from_records(support::complete()).unwrap();
    let project = Project::new().unwrap();
    record(&project, &model, "one", &rows(1.0));
    let path = folder.file(name);
    project.save(&path, &model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    (path, opened)
}

fn solves(path: &Path) -> Vec<String> {
    let opened = Project::open(path, &free()).unwrap();
    let states = opened.project.history(&free()).unwrap();
    let names: Vec<_> = states
        .iter()
        .flat_map(|s| &s.solves)
        .map(|s| s.solve.clone())
        .collect();
    for name in &names {
        opened.project.verify(name, &free()).unwrap();
    }
    names
}

#[test]
fn a_file_another_program_replaced_is_kept_and_the_open_project_saves_elsewhere() {
    let folder = Folder::new();
    let (path, opened) = saved(&folder, "line.swbpipe");
    let edited = changed(&opened.model, 5.0);
    record(&opened.project, &edited, "two", &rows(2.0));
    let (other, _) = saved(&folder, "other.swbpipe");
    fs::rename(&other, &path).unwrap();
    let theirs = fs::read(&path).unwrap();
    let refusal = opened.project.save(&path, &edited, &free()).unwrap_err();
    assert!(matches!(refusal, ProjectError::Changed), "{refusal}");
    assert_eq!(fs::read(&path).unwrap(), theirs);
    // Why: The usual macOS disk treats this as the same name.
    let spelt = folder.file("LINE.swbpipe");
    if spelt.exists() {
        let refusal = opened.project.save(&spelt, &edited, &free()).unwrap_err();
        assert!(matches!(refusal, ProjectError::Changed), "{refusal}");
    }
    let kept = folder.file("mine.swbpipe");
    opened.project.save(&kept, &edited, &free()).unwrap();
    assert_eq!(solves(&kept), ["one", "two"]);
    assert_eq!(fs::read(&path).unwrap(), theirs);
}

// Why: Another project's own records agree with each other, so only the change itself shows.
#[test]
fn a_file_written_over_is_never_read_or_saved_again_wherever_it_moves() {
    let folder = Folder::new();
    let label = "INSERT INTO annotation VALUES ('solve:one', 'theirs', '[]', '', '')";
    let value = "DROP TRIGGER result_UPDATE; UPDATE result SET value = 999.0 WHERE ordinal = 30;
        CREATE TRIGGER result_UPDATE BEFORE UPDATE ON result
            BEGIN SELECT RAISE(ABORT, 'PROJECT-HISTORY-FIXED'); END;";
    let ours = |name: &str| {
        let (path, opened) = saved(&folder, name);
        let table = opened.project.table("one").unwrap();
        assert!(!every_row(&table).is_empty());
        std::thread::sleep(Duration::from_millis(20));
        (path, opened, table)
    };
    let refuses = |path: &Path, opened: &OpenedProject, table: &SolveTable| {
        let edited = changed(&opened.model, 5.0);
        let theirs = fs::read(path).unwrap();
        let rewritten = |answer: Result<(), ProjectError>| {
            assert!(matches!(answer, Err(ProjectError::Rewritten)), "{answer:?}");
        };
        rewritten(opened.project.history(&free()).map(drop));
        rewritten(opened.project.table("one").map(drop));
        rewritten(opened.project.entries(&free()).map(drop));
        rewritten(opened.project.verify("one", &free()));
        rewritten(opened.project.context("one", &free()).map(drop));
        rewritten(opened.project.model(&opened.file.state, &free()).map(drop));
        rewritten(opened.project.record_state(&edited, &free()).map(drop));
        rewritten(table.spans(0, &free()).map(drop));
        rewritten(table.read(kinds(), 0, Need::Rows(1), &free(), |_| Ok(())));
        rewritten(opened.project.save(path, &edited, &free()).map(drop));
        let elsewhere = folder.file("elsewhere.swbpipe");
        rewritten(opened.project.save(&elsewhere, &edited, &free()).map(drop));
        assert!(!elsewhere.exists());
        assert_eq!(fs::read(path).unwrap(), theirs);
        // Why: The model on screen is still the person's own.
        let alone = folder.file("alone.swbpipe");
        Project::new()
            .unwrap()
            .save(&alone, &edited, &free())
            .unwrap();
        fs::remove_file(&alone).unwrap();
    };
    for act in [label, value] {
        let (path, opened, table) = ours("line.swbpipe");
        Connection::open(&path).unwrap().execute_batch(act).unwrap();
        refuses(&path, &opened, &table);
        let moved = folder.file("moved.swbpipe");
        fs::rename(&path, &moved).unwrap();
        refuses(&moved, &opened, &table);
        fs::remove_file(&moved).unwrap();
    }
    let (path, opened, table) = ours("line.swbpipe");
    let model = Model::from_records(support::complete()).unwrap();
    let other = Project::new().unwrap();
    record(&other, &model, "theirs", &rows(8.0));
    let place = folder.file("theirs.swbpipe");
    other
        .save(&folder.file("before.swbpipe"), &model, &free())
        .unwrap();
    other.save(&place, &model, &free()).unwrap();
    fs::write(&path, fs::read(&place).unwrap()).unwrap();
    refuses(&path, &opened, &table);
}

struct Meddler<F> {
    after: Cell<u32>,
    act: F,
}

impl<F: Fn()> Memory for Meddler<F> {
    fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
        // Why: The last model a save asks memory for is the one it reopens from the new file.
        if what == "a model" {
            self.after.set(self.after.get() + 1);
            (self.act)();
        }
        free().reserve(what, bytes)
    }
}

#[test]
fn work_that_reaches_the_chosen_place_during_a_save_is_kept() {
    for during in [&b"their work"[..], b"theirs!"] {
        let folder = Folder::new();
        let path = folder.file("chosen.swbpipe");
        let (_, opened) = saved(&folder, "mine.swbpipe");
        let memory = Meddler {
            after: Cell::new(0),
            act: || {
                fs::File::create_new(&path)
                    .unwrap()
                    .write_all(during)
                    .unwrap()
            },
        };
        let answer = opened.project.save(&path, &opened.model, &memory);
        assert_eq!(memory.after.get(), 1);
        assert!(matches!(answer, Err(ProjectError::Changed)), "{answer:?}");
        assert_eq!(fs::read(&path).unwrap(), during);
        // Why: An occupied choice cannot reach any callback, including one that removes it.
        let memory = Meddler {
            after: Cell::new(0),
            act: || panic!("an occupied name reached readback"),
        };
        let refusal = opened
            .project
            .save(&path, &opened.model, &memory)
            .unwrap_err();
        assert!(refusal.to_string().contains("Use Save As"));
        assert_eq!(memory.after.get(), 0);
        let retry = folder.file("retry.swbpipe");
        opened.project.save(&retry, &opened.model, &free()).unwrap();
        assert_eq!(solves(&retry), ["one"]);
        assert_eq!(fs::read(&path).unwrap(), during);
    }
}

#[test]
fn a_model_file_changed_since_it_was_opened_is_not_replaced() {
    let folder = Folder::new();
    let model = Model::from_records(support::complete()).unwrap();
    let path = folder.file("line.json");
    swbpipe_project_store::save(&path, &model).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    std::thread::sleep(Duration::from_millis(20));
    let theirs = changed(&model, 7.0);
    fs::write(&path, theirs.stored()).unwrap();
    let answer = opened.project.save(&path, &opened.model, &free());
    assert!(matches!(answer, Err(ProjectError::Changed)), "{answer:?}");
    assert_eq!(fs::read(&path).unwrap(), theirs.stored().as_bytes());
    let place = folder.file("line.swbpipe");
    opened.project.save(&place, &opened.model, &free()).unwrap();
    let opened = Project::open(&path, &free()).unwrap();
    assert!(opened.project.save(&path, &opened.model, &free()).is_err());
    assert_eq!(fs::read(&path).unwrap(), theirs.stored().as_bytes());
    let new = folder.file("converted.swbpipe");
    opened.project.save(&new, &opened.model, &free()).unwrap();
    assert_eq!(solves(&new), Vec::<String>::new());
    assert_eq!(
        Project::open(&new, &free()).unwrap().model.stored(),
        theirs.stored()
    );
}

#[test]
fn an_unfinished_change_beside_the_file_is_never_applied_to_a_project() {
    let folder = Folder::new();
    let (path, opened) = saved(&folder, "line.swbpipe");
    let bytes = fs::read(&path).unwrap();
    for ending in ["-journal", "-wal"] {
        let empty = folder.file(&format!("empty{ending}"));
        let beside = folder.file(&format!("empty{ending}{ending}"));
        let mut file = fs::File::create_new(&beside).unwrap();
        opened.project.save(&empty, &opened.model, &free()).unwrap();
        file.write_all(b"left behind").unwrap();
        assert!(Project::open(&empty, &free()).is_err());
        let fresh = folder.file(&format!("fresh{ending}"));
        let journal = folder.file(&format!("fresh{ending}{ending}"));
        fs::rename(&beside, &journal).unwrap();
        let refusal = opened
            .project
            .save(&fresh, &opened.model, &free())
            .unwrap_err();
        assert!(
            refusal.to_string().contains("unfinished change"),
            "{refusal}"
        );
        assert!(!fresh.exists());
        assert_eq!(fs::read(&journal).unwrap(), b"left behind");
        fs::remove_file(&journal).unwrap();
        Project::open(&empty, &free()).unwrap();
    }
    assert_eq!(fs::read(&path).unwrap(), bytes);
    // Why: SQLite follows a link and looks beside the file it leads to.
    let link = folder.file("link.swbpipe");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    Project::open(&link, &free()).unwrap();
    fs::write(folder.file("line.swbpipe-journal"), b"left behind").unwrap();
    let refusal = Project::open(&link, &free()).unwrap_err().to_string();
    assert!(refusal.contains("unfinished change"), "{refusal}");
}

// Why: A killed SQLite program leaves a real journal that would change a file given its name.
#[test]
fn a_real_journal_from_a_killed_program_cannot_mix_with_a_new_project() {
    let folder = Folder::new();
    let (_, opened) = saved(&folder, "mine.swbpipe");
    let path = folder.file("theirs.swbpipe");
    let script = format!(
        "import os,sqlite3\nc=sqlite3.connect({:?},isolation_level=None)\n\
         c.execute('pragma cache_size=2')\nc.execute('create table t(x)')\n\
         c.executemany('insert into t values(?)',[('a'*900,)]*400)\nc.execute('begin')\n\
         c.execute(\"update t set x='b'||x\")\nos.kill(os.getpid(),9)\n",
        path.to_str().unwrap()
    );
    let status = Command::new("/usr/bin/env")
        .args(["python3", "-c", &script])
        .status()
        .unwrap();
    assert!(!status.success());
    let journal = folder.file("theirs.swbpipe-journal");
    assert!(fs::metadata(&journal).unwrap().len() > 0);
    fs::remove_file(&path).unwrap();
    let refusal = opened
        .project
        .save(&path, &opened.model, &free())
        .unwrap_err();
    assert!(refusal.to_string().contains("unfinished change"));
    assert!(!path.exists());
    fs::remove_file(&journal).unwrap();
    opened.project.save(&path, &opened.model, &free()).unwrap();
    assert_eq!(solves(&path), ["one"]);
}

const SAVER: &str = "SWBPIPE_TRIAL_SAVER";

#[test]
fn repeated_saver() {
    let Some(path) = std::env::var_os(SAVER) else {
        return;
    };
    let path = Path::new(&path);
    let opened = Project::open(path, &free()).unwrap();
    for n in 1.. {
        let model = changed(&opened.model, n as f64);
        record(
            &opened.project,
            &model,
            &format!("run {n}"),
            &rows(n as f64),
        );
        println!("saving {n}");
        opened
            .project
            .save(
                &path.with_file_name(format!("save-{n}.swbpipe")),
                &model,
                &free(),
            )
            .unwrap();
        println!("saved {n}");
    }
}

#[test]
fn a_kill_at_any_moment_of_a_save_leaves_one_whole_project() {
    let folder = Folder::new();
    let (path, opened) = saved(&folder, "line.swbpipe");
    drop(opened);
    let original = fs::read(&path).unwrap();
    let mut interrupted = 0;
    let mut waits = [0u64, 1, 2, 4, 6, 8, 11, 15, 20, 27, 35, 50]
        .into_iter()
        .cycle();
    let started = Instant::now();
    for round in 0..36 {
        assert_eq!(fs::read(&path).unwrap(), original);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "repeated_saver", "--nocapture"])
            .env(SAVER, &path)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let first = lines.find(|line| line.as_ref().unwrap().contains("saving 1"));
        assert!(first.is_some());
        std::thread::sleep(Duration::from_millis(waits.next().unwrap()));
        child.kill().unwrap();
        child.wait().unwrap();
        let said: Vec<_> = lines.map_while(Result::ok).collect();
        let done = said.iter().filter(|line| line.starts_with("saved")).count();
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(solves(&path), ["one"]);
        // Why: The last exclusive placement may precede its acknowledgement.
        let mut whole = 0;
        loop {
            let next = folder.file(&format!("save-{}.swbpipe", whole + 1));
            if !next.exists() {
                break;
            }
            whole += 1;
            let kept = solves(&next);
            assert_eq!(kept.len(), whole + 1);
            assert_eq!(kept[0], "one");
            for n in 1..=whole {
                assert!(kept.contains(&format!("run {n}")));
            }
            fs::remove_file(next).unwrap();
        }
        assert!(
            whole == done || whole == done + 1,
            "{whole} of {done} in round {round}"
        );
        let left: Vec<_> = folder
            .names()
            .into_iter()
            .filter(|n| n != "line.swbpipe")
            .collect();
        assert!(left.len() <= 1);
        for name in &left {
            let token = name
                .strip_prefix(".swbpipe-")
                .and_then(|s| s.strip_suffix(".tmp"))
                .unwrap();
            assert_eq!(token.len(), 32);
            assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
            let stage = folder.file(name);
            let meta = fs::symlink_metadata(&stage).unwrap();
            assert!(meta.is_dir());
            assert_eq!(meta.mode() & 0o777, 0o700);
            for entry in fs::read_dir(&stage).unwrap() {
                let entry = entry.unwrap();
                assert_eq!(entry.file_name(), "data");
                let data = fs::symlink_metadata(entry.path()).unwrap();
                assert!(data.is_file());
                assert_eq!(data.nlink(), 1);
                assert_eq!(data.mode() & 0o777, 0o600);
                fs::remove_file(entry.path()).unwrap();
            }
            fs::remove_dir(stage).unwrap();
        }
        assert_eq!(folder.names(), ["line.swbpipe"]);
        interrupted += left.len();
    }
    println!("{interrupted} saves were cut in {:?}", started.elapsed());
    assert!(interrupted > 0, "no kill fell inside a save");
}

struct Disk {
    folder: Option<Folder>,
    device: u64,
    mount: std::path::PathBuf,
}

impl Disk {
    fn new() -> Self {
        let folder = Folder::new();
        let (image, mount) = (folder.file("small.dmg"), folder.file("disk"));
        fs::create_dir(&mount).unwrap();
        let run = |arguments: &[&str]| {
            let output = Command::new("/usr/bin/hdiutil").args(arguments).output();
            let output = output.unwrap();
            assert!(output.status.success(), "{output:?}");
        };
        let (image, place) = (image.to_str().unwrap(), mount.to_str().unwrap());
        run(&[
            "create", "-quiet", "-size", "12m", "-fs", "HFS+", "-volname", "Trial", image,
        ]);
        let original = fs::metadata(&mount).unwrap().dev();
        // Why: Never recursively clean a trial folder while a volume could be mounted.
        let folder = std::mem::ManuallyDrop::new(folder);
        run(&["attach", "-quiet", "-nobrowse", "-mountpoint", place, image]);
        let device = fs::symlink_metadata(&mount).unwrap().dev();
        assert_ne!(device, original);
        assert_eq!(mount.canonicalize().unwrap(), mount);
        Self {
            folder: Some(std::mem::ManuallyDrop::into_inner(folder)),
            mount,
            device,
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        let folder = std::mem::ManuallyDrop::new(self.folder.take().unwrap());
        let attached =
            fs::symlink_metadata(&self.mount).is_ok_and(|m| m.is_dir() && m.dev() == self.device);
        if attached
            && Command::new("/usr/bin/hdiutil")
                .args(["detach", "-quiet"])
                .arg(&self.mount)
                .status()
                .is_ok_and(|s| s.success())
            && fs::symlink_metadata(&self.mount)
                .is_ok_and(|m| m.dev() == folder.0.metadata().unwrap().dev())
        {
            drop(std::mem::ManuallyDrop::into_inner(folder));
        } else {
            eprintln!("Trial volume needs attention at {}", self.mount.display());
            assert!(
                std::thread::panicking(),
                "private trial disk did not detach"
            );
        }
    }
}

#[test]
fn a_full_disk_refuses_the_save_and_keeps_the_earlier_file() {
    let disk = Disk::new();
    let (home, opened) = saved(disk.folder.as_ref().unwrap(), "line.swbpipe");
    let path = disk.mount.join("line.swbpipe");
    opened.project.save(&path, &opened.model, &free()).unwrap();
    let before = fs::read(&path).unwrap();
    let filler = disk.mount.join("filler");
    let mut file = fs::File::create(&filler).unwrap();
    let block = vec![7; 64 * 1024];
    let error = (0..=192)
        .find_map(|_| file.write_all(&block).err())
        .expect("exceeded the 12 MiB image");
    assert_eq!(error.kind(), std::io::ErrorKind::StorageFull);
    drop(file);
    let edited = changed(&opened.model, 5.0);
    record(&opened.project, &edited, "two", &rows(2.0));
    let next = disk.mount.join("next.swbpipe");
    let refusal = opened.project.save(&next, &edited, &free()).unwrap_err();
    assert!(!next.exists());
    assert!(refusal.to_string().contains("disk is full"), "{refusal}");
    assert_eq!(fs::read(&path).unwrap(), before);
    let names = fs::read_dir(&disk.mount).unwrap();
    let left = names.filter(|name| {
        let name = name.as_ref().unwrap().file_name();
        name.to_string_lossy().ends_with(".tmp")
    });
    assert_eq!(left.count(), 0);
    // Why: The unsaved solve must still be there to save once there is room.
    fs::remove_file(&filler).unwrap();
    opened.project.save(&next, &edited, &free()).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(solves(&next), ["one", "two"]);
    assert_eq!(solves(&home), ["one"]);
}

// Why: A copying program can give the file its old time back.
#[test]
fn a_file_written_over_and_given_its_old_time_is_still_noticed() {
    let folder = Folder::new();
    let (path, opened) = saved(&folder, "line.swbpipe");
    let table = opened.project.table("one").unwrap();
    assert!(!every_row(&table).is_empty());
    let before = fs::metadata(&path).unwrap();
    damage(&path, "UPDATE result SET value = 999.0 WHERE ordinal = 30");
    let file = fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(before.modified().unwrap()).unwrap();
    let after = fs::metadata(&path).unwrap();
    assert_eq!(after.len(), before.len());
    assert_eq!(after.modified().unwrap(), before.modified().unwrap());
    let edited = changed(&opened.model, 5.0);
    for answer in [
        opened.project.history(&free()).map(drop),
        table.read(kinds(), 0, Need::Rows(1), &free(), |_| Ok(())),
        opened.project.save(&path, &edited, &free()).map(drop),
    ] {
        assert!(matches!(answer, Err(ProjectError::Rewritten)), "{answer:?}");
    }
}

#[test]
fn a_checkpoint_owns_its_unsaved_pages_and_the_file_it_opened() {
    use support::history::Pool;
    let folder = Folder::new();
    let (path, open) = saved(&folder, "line.swbpipe");
    let project = open.project;
    let model = open.model;
    let edited = changed(&model, 3.);
    record(&project, &edited, "two", &rows(2.));
    let before = project.history(&free()).unwrap();
    let source = free();
    let copy = project.checkpoint(&source).unwrap();
    let retained = source.now();
    assert!(retained > 0);
    drop(copy);
    assert_eq!(source.now(), 0);
    let short = Pool::of(source.most() - 1);
    assert!(matches!(
        project.checkpoint(&short),
        Err(ProjectError::Memory { .. })
    ));
    assert_eq!(short.now(), 0);
    let copy = project.checkpoint(&source).unwrap();
    assert!(matches!(
        copy.resume(&Pool::of(retained - 1)),
        Err(ProjectError::Memory { .. })
    ));
    assert_eq!(source.now(), 0);
    assert_eq!(project.history(&free()).unwrap(), before);

    let copy = project.checkpoint(&source).unwrap();
    record(&project, &edited, "three", &rows(3.));
    let later = folder.file("later.swbpipe");
    project.save(&later, &edited, &free()).unwrap();
    let destination = Pool::of(retained);
    let resumed = copy.resume(&destination).unwrap();
    assert_eq!(source.now(), 0);
    assert_eq!(destination.now(), retained);
    assert_eq!(resumed.history(&free()).unwrap(), before);
    for name in ["one", "two"] {
        resumed.verify(name, &free()).unwrap();
    }
    record(&resumed, &model, "different", &rows(4.));
    for taken in [&path, &later] {
        let refusal = resumed.save(taken, &model, &free()).unwrap_err();
        assert!(refusal.to_string().contains("Use Save As"));
    }
    let other = folder.file("separate.swbpipe");
    resumed.save(&other, &model, &free()).unwrap();
    assert_eq!(destination.now(), 0);
    assert_eq!(solves(&path), ["one"]);
    assert_eq!(solves(&later), ["one", "two", "three"]);
    assert_eq!(solves(&other), ["one", "different", "two"]);
}

// Why: An earlier file may come from another program or from any one of our previous saves.
fn keep_each_previous_file(parent: &Path) {
    let project = Project::new().unwrap();
    let initial = Model::from_records(support::complete()).unwrap();
    for whole in [true, false] {
        let mut previous = parent.join(format!("foreign-{whole}"));
        fs::File::create_new(&previous)
            .unwrap()
            .write_all(b"existing foreign content")
            .unwrap();
        let mut expected = b"existing foreign content".to_vec();
        let mut saved = Vec::new();
        for n in 1..=3 {
            let model = changed(&initial, 100. + n as f64);
            let save = |path: &Path| {
                if whole {
                    project.save(path, &model, &free()).map(|s| s.replaced)
                } else {
                    project.save_model(path, &model).map(|s| s.replaced)
                }
            };
            let inode = previous.metadata().unwrap().ino();
            let before = project.history(&free()).unwrap();
            let err = save(&previous).unwrap_err();
            assert!(err.to_string().contains("Use Save As"), "{err}");
            assert_eq!(project.history(&free()).unwrap(), before);
            let fresh = parent.join(format!("new-{whole}-{n}"));
            assert!(!save(&fresh).unwrap());
            assert_eq!(previous.metadata().unwrap().ino(), inode);
            assert_eq!(fs::read(&previous).unwrap(), expected);
            let opened = Project::open(&fresh, &free()).unwrap();
            assert_eq!(opened.model.stored(), model.stored());
            saved.push(model);
            if whole {
                for prior in &saved {
                    assert_eq!(
                        opened
                            .project
                            .model(&prior.state_id(), &free())
                            .unwrap()
                            .stored(),
                        prior.stored()
                    );
                }
            }
            expected = fs::read(&fresh).unwrap();
            previous = fresh;
        }
    }
}

#[test]
fn successive_save_as_keeps_the_previous_bytes_on_both_volumes() {
    let disk = Disk::new();
    let folder = disk.folder.as_ref().unwrap();
    keep_each_previous_file(&folder.0);
    keep_each_previous_file(&disk.mount);
}
