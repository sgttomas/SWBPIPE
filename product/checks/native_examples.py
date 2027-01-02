"""Compile the installed Tauri handler and generated window client together."""
import csv
import io
from pathlib import Path
import json
import os
import shutil
import subprocess
import tempfile
import tomllib
import unittest

from . import assurance_run, changeset, generation, native_client, rust_inputs, selection, verdict, workspace


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = Path(native_client.OUTPUT)
CLIENT = ("python3", "-B", "-m", "product.checks.native_client", "{output}")
# Why: Dropping the same edit from the current editor and both clients must fail the comparison.
BEFORE_SESSION = "5179387faacd95f80300fc2c5f6707acd08f7958"


def earlier_operations():
    files = changeset.git(ROOT, "ls-tree", "-r", "-z", "--name-only", BEFORE_SESSION, "--",
                          native_client.OPERATIONS).decode().split("\0")
    names = [json.loads(changeset.git(ROOT, "show", f"{BEFORE_SESSION}:{path}"))["name"]
             for path in files if path.endswith(".json")]
    if not names or len(set(names)) != len(names):
        raise ValueError("Invalid operation list at the base of the native session")
    return sorted(names)


def check_assets(product, binary, messages):
    product = product.resolve()
    dependencies = set(rust_inputs._dependencies(product, binary.with_suffix(".d")))
    package, = [r["package_id"] for r in messages if r.get("executable") == str(binary)]
    output, = [Path(r["out_dir"]).resolve() for r in messages
               if r["reason"] == "build-script-executed" and r["package_id"] == package]
    inputs = {product / "app/tauri.conf.json", *(product.parent / native_client.SERVICES).glob("*.json")}
    for name, source in native_client.PACKAGED.items():
        folder = product.parent / source
        if any(path.is_relative_to(folder) for path in dependencies):
            raise ValueError(f"The application compiled another package's declarations under {folder}")
        texts = {p.name: p.read_bytes().decode("utf8") for p in folder.glob("*.json")}
        asset = output / name
        inputs.add(asset)
        if not texts or json.loads(asset.read_bytes(), object_pairs_hook=native_client.unique) != texts:
            raise ValueError(f"Stale or altered declaration in the application asset {name}")
    inputs.update((product / "app/src/services").glob("*.rs"))
    if missing := inputs - dependencies:
        raise ValueError(f"Missing desktop compilation inputs: {sorted(missing)}")


def compile_session(product, cache, incremental, *, application=False):
    clean = ["cargo", "clean", "--offline", "--locked", "-p", "swbpipe-app", "--target-dir", cache]
    if not incremental and cache.exists():
        subprocess.run(clean, cwd=product, check=True, capture_output=True)
    request = ["build", "--profile", "test", "--bin", "swbpipe-app"] if application else ["test", "--no-run", "--lib"]
    command = ["cargo", *request, "--locked", "--offline", "--message-format=json",
               "-p", "swbpipe-app", "--target-dir", str(cache), *workspace.CHECKED, *workspace.ORDINARY]
    env = verdict.isolate_cargo(dict(os.environ), command)
    env["CARGO_INCREMENTAL"] = "1" if incremental else "0"
    proc = subprocess.run(command, cwd=product, capture_output=True, text=True, env=env)
    records = [json.loads(line) for line in proc.stdout.splitlines()]
    if proc.returncode:
        errors = [r["message"]["rendered"] for r in records if r.get("message", {}).get("level") == "error"]
        raise ValueError(proc.stderr[-1500:] + "".join(errors)[:2600])
    if records[-1] != {"reason": "build-finished", "success": True}:
        raise ValueError("incomplete desktop build")
    binaries = [Path(row["executable"]) for row in records if row.get("executable") and
                row["target"]["name"] == ("swbpipe-app" if application else "swbpipe_app")]
    binary, = binaries
    if not application:
        check_assets(product, binary, records)
    if incremental and not list((cache / "debug/incremental").glob("swbpipe_app-*")):
        raise ValueError("the incremental session was not built incrementally")
    return binary


def declarations(folder):
    return {p.name: p.read_bytes() for p in generation._files(folder)}


READ = """
use super::*;

#[derive(Default)]
struct Calls(u64);
inventory::submit! {
    Registration { module: module_path!(), implementation: Implementation::Read(read), integers: &[] }
}
fn read(ctx: Context<'_>, request: &Request) -> Answer {
    assert!((ctx.result)("not-a-solve", ctx.revision).is_err());
    assert!((ctx.source)("not-a-solve", ctx.revision, &mut |_, _| panic!("unbound source")).is_err());
    assert!(ctx.catalogue.descriptions(ctx.layer).contains_key(module_path!().rsplit("::").next().unwrap()));
    let count = &mut ctx.state.get::<Calls>().0;
    *count += 1;
    Ok(serde_json::json!({"answer": ANSWER, "count": *count, "layer": ctx.layer,
                          "arguments": request.arguments, "revision": ctx.revision}))
}
"""

SAVE = """
use super::*;

inventory::submit! {
    Registration {
        module: module_path!(),
        implementation: Implementation::ChooseSave(
            Dialog { title: "Test export", file: "sample.txt", filter: "Text", extension: "txt",
                     unavailable: "This action requires the native window" }, prepare),
        integers: &[&["selection", "ordinal"]],
    }
}

fn prepare(ctx: Context<'_>, request: &Request) -> Result<Save, String> {
    assert_eq!(ctx.layer, Layer::Window);
    let n = request.arguments["selection"]["ordinal"].as_u64().ok_or("Missing ordinal")?;
    if n != 7 { return Err("Unknown selection".into()); }
    let revision = ctx.revision;
    Ok(Box::new(move |choose, memory| {
        let path = choose()?.ok_or("Cancelled")?;
        let receipt = crate::Reply::file(memory, &serde_json::json!({"saved":n}))?;
        std::fs::write(path, format!("row {n} at {revision}")).map_err(|e| e.to_string())?;
        Ok(receipt)
    }))
}
"""


def additions(source):
    a, b = ("sample_alpha", "sample_beta")
    modules = source / "product/app/src/services"
    service = {name: {"name": name, "description": "An independent session service", "handler": "session_read",
                      "layers": ["window", "assistant"], "arguments": {"origin": "text", "amount": "number",
                                                                      "active": "flag"}} for name in (a, b)}
    operations = source / native_client.OPERATIONS
    node, = (doc for doc in (json.loads(f.read_bytes()) for f in operations.glob("*.json"))
             if doc["effect"] == {"action": "create", "record": "node"})
    node["name"] = "sample_node"
    return {
        a: [(source / native_client.SERVICES / (a + ".json"), service[a]),
            (modules / (a + ".rs"), READ.replace("ANSWER", "11"))],
        b: [(source / native_client.SERVICES / (b + ".json"), service[b]),
            (operations / "sample_node.json", node),
            (modules / (b + ".rs"), READ.replace("ANSWER", "29")),
            (source / native_client.SERVICES / "sample_save.json",
             {"name": "sample_save", "description": "Save a selection", "handler": "choose_save",
              "layers": ["window"], "arguments": {"selection": "object"}}),
            (modules / "sample_save.rs", SAVE)],
    }


def sync(source, files, stage):
    for key, rows in files.items():
        for path, data in rows:
            if key in stage and not path.exists():
                path.write_text(data if isinstance(data, str) else json.dumps(data))
            elif key not in stage:
                path.unlink(missing_ok=True)
    folder = source / OUTPUT
    with tempfile.TemporaryDirectory(dir=source.parent) as temp:
        native_client.generate(source, Path(temp))
        current = declarations(Path(temp))
    for rows in files.values():
        for _, data in rows:
            if isinstance(data, str):
                continue
            name = data["name"] + ".d.ts"
            part = folder / name
            if name in current and not part.exists():
                part.write_bytes(current[name])
            elif name not in current:
                part.unlink(missing_ok=True)
    if declarations(folder) != current:
        raise ValueError("adding a capability changed other declarations")


def install_inputs(product):
    workspace.build_step(product, ["cargo", "fetch", "--locked"])
    workspace.install_window(product)


def installed_examples(product, binary):
    name = "native_ledger_tests::installed_result_examples"
    trial = subprocess.run([binary, "--exact", name, "--show-output", "--test-threads=1"],
                           cwd=product, text=True, capture_output=True, timeout=90)
    lines = trial.stdout.splitlines()
    prefix = "SWBPIPE_RESULT_EXAMPLES "
    evidence = [line.removeprefix(prefix) for line in lines if line.startswith(prefix)]
    if (trial.returncode or lines.count(f"test {name} ... ok") != 1 or len(evidence) != 1
            or not any(line.startswith("test result: ok. 1 passed; 0 failed; 0 ignored;") for line in lines)):
        raise ValueError(f"Missing installed examples: {trial.stdout[-1200:]} {trial.stderr[-800:]}")
    return json.loads(evidence[0], object_pairs_hook=native_client.unique)


def result_additions():
    examples = {}
    for name, label, unit, dimension, place, combine, value in [
        ("trial_schedule", "Hanger load", "N", "force", "schedule", "separate", 12.5),
        ("trial_component", "Travel along Y", "mm", "length", "node", "signed_component", -2.25),
    ]:
        examples[name] = dict(
            kind=name, label=label, units={unit: dict(dimension=dimension, family=name)},
            sign="Positive along model Y.", axes="model", place=place, section="not_applicable", negative="possible",
            combine=combine,
            example=dict(id=name + "_example", kind=name, unit=unit, entity_ref=name + "_place", value=value,
                         basis_ref=dict(ref_type="load_case", ref_id="Example")))
    return examples


def check_host_boundary(product, cache):
    """Check the API from outside. The linker can omit a public picker unused by the binary."""
    probe = product / "app/tests/outside_picker.rs"
    calls = ("window_with_chooser", "window_with_dialog")
    with probe.open("x") as output:
        output.write("""
fn substitute(session: &swbpipe_app::Desktop) {
    let _ = session.window_with_chooser("save", "{}", &|| Ok(Some("picked-by-code".into())));
    let _ = session.window_with_dialog("save", "{}", &|_| Ok(None));
    let _ = session.native_smoke_document("open", "{}", &|_| Ok(None));
    let _ = session.native_smoke_save_table("{}", &|| Ok(Some("picked-by-code".into())));
    let _ = session.native_smoke_save_outcomes("{}", &|| Ok(Some("picked-by-code".into())));
    let _ = swbpipe_app::Desktop::native_smoke_impossible_magnitude();
}
""")
    cmd = ["cargo", "test", "--no-run", "--offline", "--locked", "-p", "swbpipe-app", "--test", probe.stem,
           "--message-format=json", "--target-dir", str(cache), *workspace.CHECKED, *workspace.ORDINARY]
    try:
        run = subprocess.run(cmd, cwd=product, text=True, capture_output=True,
                             env=verdict.isolate_cargo(dict(os.environ, CARGO_INCREMENTAL="1"), cmd))
    finally:
        probe.unlink()
    errors = [r["message"] for r in map(json.loads, run.stdout.splitlines())
              if r.get("target", {}).get("name") == probe.stem and r.get("message", {}).get("level") == "error"
              and r["message"].get("code")]
    private = {e["message"] for e in errors if e["code"]["code"] == "E0624"}
    missing = [e["message"] for e in errors if e["code"]["code"] == "E0599"]
    hooks = ("native_smoke_document", "native_smoke_save_table", "native_smoke_save_outcomes",
             "native_smoke_impossible_magnitude")
    if (run.returncode == 0 or len(errors) != len(calls) + len(hooks)
            or private != {f"method `{name}` is private" for name in calls}
            or not all(any(f"`{name}`" in text for text in missing) for name in hooks)):
        raise ValueError(f"Expected private pickers and no test hooks, got {private}, {missing}: {run.stderr[-600:]}")


def check_incremental_declaration(product, cache):
    """A new declaration alone must invalidate the built application before it can advertise a command."""
    orphan = product / "app/services/standalone_save.json"
    orphan.write_text(json.dumps({"name": "standalone_save", "description": "No implementation",
                                  "handler": "choose_save", "layers": ["window"], "arguments": {}}))
    try:
        binary = compile_session(product, cache, True)
        trial = subprocess.run([binary, "--exact", "native_dispatch_tests::installed_client", "--nocapture"],
                               cwd=product, capture_output=True, text=True, timeout=45)
        if trial.returncode == 0 or "Missing service implementation for standalone_save" not in trial.stderr:
            raise ValueError(f"A declaration without its module escaped registration: {trial.stderr[-600:]}")
    finally:
        orphan.unlink()
    compiled = compile_session(product, cache, True)
    restored = subprocess.run([compiled, "--exact", "native_dispatch_tests::installed_client"], cwd=product,
                              text=True, capture_output=True, check=True, timeout=45)
    if "test result: ok. 1 passed" not in restored.stdout:
        raise ValueError("Restored declarations were not exercised")


class InstalledClient(unittest.TestCase):
    def check_reference_reload(self, product, compiler):
        # Why: A change to reference metadata can leave both index files byte-identical.
        module = product / "app/generated/model/references.ts"
        original = module.read_text()
        probe = original.replace('["case","loads","list",false]', '["case","loads","scalar",true]')
        self.assertNotEqual(original, probe)
        for body, entered, offered in [(probe, "scalar", "scalar"), (original, "list", None)]:
            module.write_text(body)
            workspace.build_step(product, compiler)
            script = f"""
                import assert from "node:assert/strict";
                import {{referenceShape}} from "@swbpipe/app";
                assert.equal(referenceShape("case", "loads", "entered"), {json.dumps(entered)});
                assert.equal(referenceShape("case", "loads", "offered"), {json.dumps(offered)} ?? undefined);
            """
            workspace.build_step(product, ["node", "--input-type=module", "-e", script])

    def check_examples(self, reports, declarations):
        self.assertEqual(set(reports), set(declarations), "Stale result kinds")
        for name, expected in declarations.items():
            item = reports[name]
            self.assertEqual(item["declaration"], expected, name)
            rows = [{"ordinal": 0, "row": expected["example"]}]
            self.assertEqual(item["page"]["rows"], rows, name)
            self.assertEqual(item["array"]["entries"], rows, name)
            table = item["table"]
            self.assertEqual(table["identity"], item["page"]["identity"])
            self.assertEqual(table["identity"], item["array"]["identity"])
            shown, = table["rows"]
            cells = shown["cells"]
            self.assertEqual((cells[0], cells[7], cells[9], cells[10]),
                             (expected["label"], expected["example"]["unit"], name, expected["example"]["id"]))
            self.assertEqual(shown["value"], expected["example"]["value"])
            self.assertEqual(shown["sign"], expected["sign"])
            if name == "trial_schedule":
                self.assertEqual(cells[6], "12.5000")
            if name == "trial_component":
                self.assertEqual(cells[6], "-2.25000")
            self.assertTrue(item["csv"].startswith("\ufeff"))
            saved = list(csv.reader(io.StringIO(item["csv"][1:], newline=""), strict=True))
            self.assertEqual(saved, [["Solve", "trial"], ["State", "original"], ["Revision", "1"],
                                     [label for _, label in table["columns"]], cells], name)

    def exercise_result_kinds(self, product, work, kept):
        folder = product.parent / native_client.RESULTS
        original = {item["kind"]: item for item in
                    (json.loads(path.read_bytes()) for path in folder.glob("*.json"))}
        additions = result_additions()
        first, second = additions
        for name in (first, second, "trial_duplicate"):
            self.assertNotIn(name, original)
            self.assertFalse((folder / (name + ".json")).exists())
        baseline = previous = None
        # Why: Only result files change between these builds, independently of the service and edit additions.
        for stage in [(), (first,), (first, second), (second,), (first, second), (first,), ()]:
            expected = original.copy()
            for name, item in additions.items():
                path = folder / (name + ".json")
                if name in stage:
                    expected[name] = item
                    if not path.exists():
                        path.write_text(json.dumps(item), encoding="utf8")
                else:
                    path.unlink(missing_ok=True)
            if previous is not None:
                with self.assertRaisesRegex(AssertionError, "Stale result kinds"):
                    self.check_examples(previous, expected)
            for incremental in (True, False):
                binary = compile_session(product, kept if incremental else work / "fresh", incremental)
                current = installed_examples(product, binary)
                self.check_examples(current, expected)
                if baseline is None:
                    baseline = current
                self.assertEqual({key: current[key] for key in original}, baseline)
                if incremental:
                    previous = current
                else:
                    self.assertEqual(current, previous)
        duplicate = folder / "trial_duplicate.json"
        duplicate.write_bytes(next(folder.glob("*.json")).read_bytes())
        binary = compile_session(product, kept, True)
        with self.assertRaisesRegex(ValueError, "Duplicate result kind"):
            installed_examples(product, binary)
        duplicate.unlink()

    def test_desktop_trials_follow_build_dependencies_and_actual_check_inputs(self):
        name = "product/app/swbpipe-checks.json"
        checks = selection.parse(name, (ROOT / name).read_text(encoding="utf8"))
        graph = {"crates/units": set(), "crates/case-solving": {"crates/units"},
                 "app": {"crates/case-solving"}, "crates/assistant-host": set(), "runner": {"crates/units"}}
        tracked = {f"product/{unit}/src/lib.rs" for unit in graph}

        def includes(path, check):
            plan = selection.select(graph, checks, tracked, {path}, locations=set())
            self.assertFalse(plan.fallback)
            return check in {item.id for item in plan.checks}

        trial = "extensions.native-session"
        self.assertTrue(includes("product/app/generated/model/references.ts", trial))
        for unit in graph:
            with self.subTest(unit=unit):
                self.assertEqual(includes(f"product/{unit}/src/lib.rs", trial),
                                 unit in {"app", "crates/units", "crates/case-solving"})
        for source in ("generation", "native_examples", "rust_inputs", "selection", "inherited", "model_projections"):
            self.assertTrue(includes(f"product/checks/{source}.py", trial), source)
        self.assertTrue(includes("product/checks/real-window/client.mjs", trial))
        self.assertTrue(includes(native_client.RESULTS + "additional.json", trial))
        self.assertFalse(includes("product/checks/native_network.py", trial))
        self.assertTrue(includes("product/checks/native_network.py", "native-history"))
        self.assertTrue(includes("apps/desktop/src-tauri/src/solve_attestation.rs", "native-history"))
        self.assertTrue(includes("execution/_Decomposition/EarlierVersionAccount.csv", "native-history"))
        self.assertFalse(includes("docs/README.md", "native-history"))
        self.assertTrue(includes("product/reference/raw/sources.py", "native-history"))
        self.assertTrue(includes("product/checks/hygiene.py", "native-history"))

    def test_extension_order_and_generation(self):
        with tempfile.TemporaryDirectory() as name:
            work = Path(name).resolve()
            source = work / "src"
            head = changeset.commit(ROOT, "HEAD")
            required = json.dumps(earlier_operations())
            product = assurance_run.export(ROOT, head, source, native_inputs=True)
            app = product / "app"
            # Why: A missing Tauri capabilities folder can force a rebuild and mask a missed declaration.
            (app / "capabilities").mkdir(exist_ok=True)
            self.assertNotIn("native-smoke", tomllib.loads((app / "Cargo.toml").read_text())["features"]["default"])
            config = json.loads((app / "tauri.conf.json").read_bytes())
            self.assertNotIn("native-smoke", config["build"].get("features", []))
            initial = declarations(source / OUTPUT)
            files = additions(source)
            a, b = files
            duplicate = app / "services/duplicate.json"
            duplicate.write_bytes((app / "services/read_model.json").read_bytes())
            with self.assertRaisesRegex(ValueError, "duplicate capability"):
                native_client.generate(source, work / "duplicate")
            duplicate.unlink()
            collision = source / native_client.OPERATIONS / "read_model.json"
            collision.write_text(json.dumps(files[b][1][1]))
            with self.assertRaisesRegex(ValueError, "duplicate application asset"):
                native_client.generate(source, work / "collision")
            collision.unlink()
            shadow = source / native_client.RESULTS / "READ_MODEL.json"
            shadow.write_bytes(next((source / native_client.RESULTS).glob("*.json")).read_bytes())
            with self.assertRaisesRegex(ValueError, "duplicate application asset"):
                native_client.generate(source, work / "shadow")
            shadow.unlink()
            generated = source / OUTPUT / "read_model.d.ts"
            generated.write_text("declare const stale: number;\n")
            with self.assertRaisesRegex(ValueError, "Stale generated file .*read_model"):
                generation.compare(source, CLIENT, OUTPUT.as_posix())
            generated.write_bytes(initial[generated.name])
            generation.compare(source, CLIENT, OUTPUT.as_posix())

            install_inputs(product)
            compiler = ["node", "node_modules/typescript/bin/tsc", "--build", "app"]
            output = app / "dist"
            previous = work / "incremental-js"
            kept = verdict.library_target(product, work / "incremental")
            for stage in [(), (a,), (a, b), (b,), (a, b), (a,), ()]:
                sync(source, files, stage)
                for incremental in (True, False):
                    if previous.exists() and incremental:
                        previous.rename(output)
                    workspace.build_step(product, compiler)
                    binary = compile_session(product, kept if incremental else work / "fresh", incremental)
                    workspace.build_step(product, ["node", "checks/native_examples.mjs", binary, required],
                                         timeout=90)
                    if incremental:
                        output.rename(previous)
                    else:
                        for entry in ("index.js", "index.d.ts", "generated/model/references.js"):
                            self.assertEqual((output / entry).read_bytes(), (previous / entry).read_bytes(), stage)
                        shutil.rmtree(output)
            self.assertEqual(declarations(source / OUTPUT), initial)
            previous.rename(output)
            self.check_reference_reload(product, compiler)
            self.exercise_result_kinds(product, work, kept)
            check_incremental_declaration(product, kept)
            check_host_boundary(product, kept)
            module = app / "src/lib.rs"
            original = module.read_text()
            changed = original.replace('#[cfg(feature = "native-smoke")]\nmod native_smoke;', 'mod native_smoke;')
            self.assertNotEqual(original, changed)
            unguarded = changed.replace("let builder = install_commands(builder);",
                                        "let builder = install_commands(native_smoke::install(builder));")
            self.assertNotEqual(changed, unguarded)
            module.write_text(unguarded)
            close = app / "src/close_command.rs"
            private = close.read_text()
            helper = private.replace('#[cfg(feature = "native-smoke")]\npub(crate) fn request_exit',
                                     'pub(crate) fn request_exit')
            self.assertNotEqual(private, helper)
            close.write_text(helper)
            binary = compile_session(product, kept, True, application=True)
            control = subprocess.run(["node", "checks/native_launch.mjs", binary, "default"],
                                     cwd=product, capture_output=True, text=True)
            self.assertNotEqual(control.returncode, 0)
            self.assertIn("Test hook in default binary", control.stderr)
