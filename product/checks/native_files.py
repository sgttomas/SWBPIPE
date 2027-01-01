"""Observe both native clients and the workers they start with macOS File Activity."""
from collections import Counter
import json
import os
from pathlib import Path
import re
import secrets
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET

from tools.software_workflow.software_workflow_common import handle_stops
from . import assurance_run, changeset, native_recording, verdict, workspace


ROOT = Path(__file__).resolve().parents[2]
EDITS = "native_replay_tests::every_operation_agrees_with_the_editor_only_at_the_held_revision"
SERVICES = "every_installed_service_refuses_bad_arguments_and_accepts_its_control"
PERSONAL = "every_file_and_setup_action_is_personal_and_never_dispatched_for_a_tool"
WRITABLE = os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_TRUNC | os.O_APPEND
DEVICES = {Path("/dev/dtracehelper"), Path("/dev/null")}


def rows(path, pid):
    table = ET.parse(path)
    fields = [item.text for item in table.findall(".//col/mnemonic")]
    indexed = {node.get("id"): node for node in table.iter() if node.get("id")}
    if not fields or len(set(fields)) != len(fields) or table.find(".//row") is None:
        raise ValueError(f"Empty or inconsistent {path.name} for {pid}")
    for row in table.findall(".//row"):
        values = [indexed[item.get("ref")] if item.get("ref") else item for item in row]
        record = dict(zip(fields, values, strict=True))
        if not record["process"].get("fmt", "").endswith(f" ({pid})"):
            raise ValueError(f"Unexpected process in {path.name} for {pid}")
        # Why: The printed start time loses precision. Join the two instruments in nanoseconds.
        yield {key: (item.text if key == "start" else item.get("fmt") or item.text)
               for key, item in record.items()}


def number(row, field):
    return int(row[field], 0)


def write_opens(calls):
    for row in calls:
        name = row["call"]
        if number(row, "errno") or "open" not in name or name == "shm_open":
            continue
        if name in ("open", "open_nocancel", "open_extended", "open_dprotected_np"):
            flags = number(row, "arg2")
        elif name in ("openat", "openat_nocancel", "openat_dprotected_np"):
            flags = number(row, "arg3")
        else:
            raise ValueError(f"Unmeasured open call {name}")
        if flags & WRITABLE:
            yield row["start"], number(row, "return")


def inspect(calls, files, home, *, children=0, worker=None):
    events = Counter(row["call"] for row in calls if number(row, "errno") == 0)
    if (events["posix_spawn"] != children or events["execve"] != int(worker is not None)
            or events["fork"] or events["vfork"]):
        raise ValueError("Unexpected process launched during file observation")
    if worker and not any(row["path"] == str(worker) and row["syscall"] == "open"
                          and not number(row, "errno") for row in files):
        raise ValueError("The observed process did not load the worker executable")
    opened = Counter(write_opens(calls))
    found = Counter()
    written = []
    for row in files:
        if (row["type"] != "Create File Descriptor" or "open" not in row["syscall"]
                or number(row, "errno") or "Write" not in (row["file-mode"] or "")):
            continue
        found[row["start"], number(row, "return")] += 1
        path = Path(row["path"] or "")
        if not path.is_absolute():
            raise ValueError("Missing path on a writable file descriptor")
        if path in DEVICES and path.is_char_device():
            continue
        if not path.resolve().is_relative_to(home):
            raise ValueError(f"Opened for writing outside the test home: {path}")
        written.append(path)
    if opened != found or not opened:
        raise ValueError(f"Incomplete file observation: {opened - found}, {found - opened}")
    return written


def read_trace(trace, home, *, pid=None, children=0, worker=None):
    folder = trace.with_suffix(".tables")
    folder.mkdir()
    for name in ("toc", "FsSyscall", "syscall"):
        query = ["--toc"] if name == "toc" else ["--xpath", f'/trace-toc/run[@number="1"]/data/table[@schema="{name}"]']
        subprocess.run(["xcrun", "xctrace", "export", "--input", trace, "--output", folder / (name + ".xml"),
                        *query], timeout=90, stdout=subprocess.DEVNULL, check=True)
    toc = ET.parse(folder / "toc.xml")
    process, = toc.findall("./run/info/target/process")
    if (process.get("type") != ("attached" if pid else "launched") or process.get("return-exit-status") != "0"
            or process.get("termination-reason") != "exit(0)" or pid and process.get("pid") != str(pid)):
        raise ValueError(f"Missing or unsuccessful target for {trace.name}")
    target = int(process.attrib["pid"])
    calls = list(rows(folder / "syscall.xml", target))
    files = list(rows(folder / "FsSyscall.xml", target))
    result = inspect(calls, files, home, children=children, worker=worker)
    print(f"{trace.stem} ({target}) checked {len(calls)} system calls and {len(result)} writable file opens in the test home")
    return result


def build(source, work):
    command = ["cargo", "test", "--locked", "--offline", "--no-run", "--message-format=json",
               "-p", "swbpipe-app", "--lib", "--test", "session", "--test", "solve_session",
               "--target-dir", str(work / "target"), *workspace.CHECKED, *workspace.ORDINARY]
    result = subprocess.run(command, cwd=source / "product", env=verdict.isolate_cargo(dict(os.environ), command),
                            stdout=subprocess.PIPE, check=True)
    programs = {item["target"]["name"]: Path(item["executable"]).resolve(strict=True)
                for item in map(json.loads, result.stdout.splitlines()) if item.get("executable")}
    waiter = source / "product/app/tests/support/observe_worker.rs"
    subprocess.run(["rustc", "--edition=2024", waiter, "-o", work / "observe-worker"], check=True)
    return programs


def environment(home):
    temp = home / "tmp"
    temp.mkdir(parents=True)
    return {"HOME": str(home), "CFFIXED_USER_HOME": str(home), "TMPDIR": str(temp)}


def tested(output, name):
    if name not in output or "test result: ok. 1 passed; 0 failed" not in output:
        raise ValueError(f"No successful run of {name}: {output[-600:]}")
    return [int(pid) for pid in re.findall(r"Completed worker (\d+)", output)]


def launch(work, name, command):
    home = work / name
    supplied = environment(home)
    trace = work / (name + ".trace")
    options = [part for key, value in supplied.items() for part in ("--env", key + "=" + value)]
    args = ["--time-limit", "90s", "--target-stdout", "-", *options, "--launch", "--", *command]
    log = work / (name + ".log")
    with log.open("wb") as output, native_recording.record(
            trace, args, cwd=home, stdout=output, stderr=subprocess.STDOUT) as recorder:
        if recorder.wait(timeout=140):
            raise subprocess.CalledProcessError(recorder.returncode, recorder.args)
    return trace, home, log.read_text()


def record_worker(waiting, parent):
    pid = int(waiting.stem)
    owner, path = subprocess.check_output(["ps", "-p", str(pid), "-o", "ppid=,comm="], text=True).strip().split(None, 1)
    if int(owner) != parent.pid or Path(path) != waiting.parent / "observe-worker":
        raise ValueError("Only a waiting worker of this test can be traced")
    event = "org.swbpipe.files." + secrets.token_hex(16)
    trace = waiting.with_suffix(".trace")
    with subprocess.Popen(["notifyutil", "-1", event], stdout=subprocess.DEVNULL) as notice:
        try:
            args = ["--time-limit", "30s", "--notify-tracing-started", event, "--attach", str(pid)]
            with native_recording.record(trace, args) as recorder:
                notice.wait(timeout=14)
                if notice.returncode or recorder.poll() is not None:
                    raise ValueError("Could not start the worker observation")
                waiting.with_suffix(".ready").touch(exist_ok=False)
                if recorder.wait(timeout=60):
                    raise ValueError("Worker observation failed")
        finally:
            if notice.poll() is None:
                notice.kill()
    return trace


def observe_workers(work, commands, expected):
    # Why: File Activity takes an exclusive system lock. Repeat the identical test for the children.
    home = work / "workers"
    supplied = environment(home)
    supplied["SWBPIPE_TEST_OBSERVE_WORKERS"] = str(work)
    traces = {}
    with subprocess.Popen(commands, cwd=home, env=supplied, stdout=subprocess.PIPE, text=True) as parent:
        try:
            limit = time.monotonic() + 150
            while parent.poll() is None:
                if time.monotonic() >= limit:
                    raise ValueError("Timed out recording the workers")
                for waiting in work.glob("*.waiting"):
                    if int(waiting.stem) not in traces:
                        traces[int(waiting.stem)] = record_worker(waiting, parent)
                time.sleep(0.02)
            output, _ = parent.communicate()
            if parent.returncode:
                raise ValueError(f"Worker trial failed: {output[-600:]}")
        finally:
            if parent.poll() is None:
                parent.kill()
    launched = tested(output, SERVICES)
    if len(launched) != 2 or len(traces) != 2 or set(launched) != set(traces):
        raise ValueError("Every reported solve needs a separate file trace")
    for pid, trace in traces.items():
        read_trace(trace, home, pid=pid, worker=expected)


def interrupted_recording(work):
    folder = native_recording.user_temp()
    event = "org.swbpipe.stop." + secrets.token_hex(16)
    args = ["--time-limit", "15s", "--notify-tracing-started", event, "--launch", "--", "/bin/sleep", "10"]
    with tempfile.NamedTemporaryFile(dir=folder, prefix="instruments", suffix=".ktrace") as other:
        before = native_recording.recordings(folder)
        with subprocess.Popen(["notifyutil", "-1", event], stdout=subprocess.DEVNULL) as notice:
            try:
                with native_recording.record(work / "interrupted.trace", args) as recorder:
                    if notice.wait(timeout=14) or recorder.poll() is not None:
                        raise ValueError("Could not interrupt an active recording")
                    # Why: Leaving the active recording exercises the same stop as a failed check.
            finally:
                if notice.poll() is None:
                    notice.kill()
        if not os.path.samefile(other.name, other.fileno()):
            raise ValueError("Another recording changed")
        if remaining := native_recording.recordings(folder) - before:
            raise ValueError(f"Raw recording left after interruption: {sorted(remaining)}")


def observe(work, programs):
    interrupted_recording(work)
    outside = work / "outside"
    trace, home, _ = launch(work, "control", ["/usr/bin/touch", outside])
    if not outside.is_file():
        raise ValueError("The file control did not run")
    try:
        read_trace(trace, home)
    except ValueError as error:
        if str(error) != f"Opened for writing outside the test home: {outside}":
            raise
    else:
        raise ValueError("The outside writable open escaped the check")
    for program, test, children in [("swbpipe_app", EDITS, 0), ("session", PERSONAL, 0), ("solve_session", SERVICES, 2)]:
        command = [programs[program], "--exact", test, "--nocapture", "--test-threads=1"]
        trace, home, output = launch(work, program, command)
        if len(set(tested(output, test))) != children:
            raise ValueError(f"Unexpected workers for {test}")
        read_trace(trace, home, children=children)
        if children:
            observe_workers(work, command, programs["swbpipe-app"])


def add_document_trials(source):
    app = source / "product/app"
    replacements = {
        "replace_document": """
DocumentFile::Replace(SourceDialog {
    title: "Open a sample", filter: "Sample", extension: "txt",
    warning: "Discard changes?", act: "Replacing the sample", unavailable: "Choose in the window",
}, |path, _| {
    let saved = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    if saved != crate::blank().state_id() { return Err("Invalid sample".into()); }
    Ok(Opened {
        project: swbpipe_project_store::Project::new().map_err(|e| e.to_string())?,
        snapshot: Snapshot { model: crate::blank() }, receipt: Receipt::new(),
    })
})""",
        "persist_document": """
DocumentFile::Persist(Dialog {
    title: "Save a sample", file: "sample.txt", filter: "Sample", extension: "txt",
    unavailable: "Choose in the window",
}, |path, _, snapshot| {
    std::fs::write(path, snapshot.model.state_id()).map_err(|e| e.to_string())?;
    Ok(Receipt::new())
})""",
    }
    for handler, body in replacements.items():
        name = "sample_" + handler
        service = dict(name=name, description="Local document trial", layers=["window"], arguments={}, handler=handler)
        (app / "services" / (name + ".json")).write_text(json.dumps(service))
        (app / "src/services" / (name + ".rs")).write_text("""
use super::*;
inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::Document(ACTION), integers: &[] }
}
""".replace("ACTION", body))


def observe_chooser(source, work):
    from . import native_examples

    add_document_trials(source)
    sample = native_examples.additions(source)["sample_beta"]
    for path, data in sample:
        if path.stem == "sample_save":
            path.write_text(data if isinstance(data, str) else json.dumps(data))
    check = source / "product/app/src/services/sample_save.rs"
    with check.open("a") as file:
        file.write("""
#[test]
fn only_a_person_can_choose_the_destination() {
    use crate::{Bindings, Capabilities, Session, SolveJobRegistry};
    use serde_json::json;
    use std::cell::Cell;
    let list = Capabilities::installed().unwrap();
    let session = Session::open(
        &list, crate::blank(), (), Default::default(), SolveJobRegistry::native().unwrap(), Bindings::new(),
    ).unwrap();
    let name = module_path!().rsplit("::").next().unwrap();
    let actor = session.begin("demo", "R").unwrap();
    let call = |ordinal| json!({"id":"sample", "request":"R", "expected":{"model":1},
        "arguments":{"selection":{"ordinal":ordinal}}}).to_string();
    let path = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("chosen.txt");
    let count = Cell::new(0);
    let choose = || {
        count.set(count.get()+1);
        assert_eq!(session.current().0, 1);
        Ok(Some(path.clone()))
    };
    assert!(!actor.tools().unwrap().contains_key(name));
    assert!(actor.call(name, &call(7)).unwrap_err().contains("Unknown or unavailable"));
    assert_eq!(session.window(name, &call(7)).unwrap_err(), "This action requires the native window");
    assert_eq!(session.window_with_chooser(name, &call(6), &choose).unwrap_err(), "Unknown selection");
    assert_eq!(count.get(), 0);
    assert!(!path.exists());
    assert_eq!(session.window_with_chooser(name, &call(7), &choose).unwrap(), json!({"saved":7}));
    assert_eq!(count.get(), 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "row 7 at 1");

    let open = "sample_replace_document";
    let write = "sample_persist_document";
    let args = json!({"id":"trial","request":"R","expected":{"model":1},"arguments":{}}).to_string();
    for method in [open, write] {
        assert!(session.opens_file_dialog(method));
        assert!(!actor.tools().unwrap().contains_key(method));
        assert!(actor.call(method, &args).unwrap_err().contains("Unknown or unavailable"));
        assert_eq!(session.window(method, &args).unwrap_err(), "Choose in the window");
        assert_eq!(session.window_with_chooser(method, &args, &choose).unwrap_err(), "Expected an export choice");
        assert_eq!(session.window_with_dialog(method, &args, &|_| Ok(None)).unwrap(), Value::Null);
    }
    let model = path.with_file_name("sample.txt");
    let revision = session.acknowledged(crate::Work::Model).unwrap();
    let saved = session.window_with_dialog(write, &args, &|prompt| {
        assert!(matches!(prompt, Prompt::Save(_)));
        assert!(session.window_with_chooser(name, &call(7), &choose).unwrap_err().contains("in progress"));
        Ok(Some(model.clone()))
    }).unwrap();
    assert_eq!(saved["revision"], 1);
    assert!(!session.unsaved().contains_key(&crate::Work::Model));
    assert_eq!(std::fs::read_to_string(&model).unwrap(), session.current().1.state_id());
    assert!(session.acknowledged(crate::Work::Model).unwrap() > revision);
    let (before_revision, before_model) = session.current();
    let outstanding = session.unsaved();
    assert!(outstanding.contains_key(&crate::Work::Model));
    let refusal = session.window_with_dialog(open, &args, &|_| Ok(Some(path.clone()))).unwrap_err();
    let (reason, notice) = refusal.split_once('\\n').expect("Missing unchanged-work notice");
    assert_eq!(reason, "Invalid sample");
    assert_eq!(notice, "The open work is unchanged.");
    let (after_revision, after_model) = session.current();
    assert_eq!(after_revision, before_revision);
    assert_eq!(after_model.stored(), before_model.stored());
    assert_eq!(session.unsaved(), outstanding);
    assert!(actor.tools().is_ok());
    let opened = session.window_with_dialog(open, &args, &|prompt| {
        assert!(matches!(prompt, Prompt::Open { loss, .. } if loss.any()));
        Ok(Some(model.clone()))
    }).unwrap();
    assert_eq!(opened["revision"], 2);
    assert!(actor.tools().is_err());
    assert!(session.unsaved().is_empty());
    assert_eq!(count.get(), 1);
}
""")
    program = build(source, work)["swbpipe_app"]
    test = "services::sample_save::only_a_person_can_choose_the_destination"
    trace, home, output = launch(work, "chooser", [program, "--exact", test, "--nocapture", "--test-threads=1"])
    if tested(output, test):
        raise ValueError("Unexpected worker during chooser observation")
    written = read_trace(trace, home)
    if written != [home / "chosen.txt", home / "sample.txt"] or written[0].read_text() != "row 7 at 1":
        raise ValueError(f"Expected exactly the table and snapshot destinations, observed {written}")


def main():
    head = changeset.commit(ROOT, "HEAD")
    with handle_stops(), tempfile.TemporaryDirectory(prefix="swbpipe-files-") as folder:
        work = Path(folder).resolve()
        source = work / "source"
        assurance_run.export(ROOT, head, source, native_inputs=True)
        observe(work, build(source, work))
        observe_chooser(source, work)
    print(f"Observed native files at {head}")


if __name__ == "__main__":
    main()
