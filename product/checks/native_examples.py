"""Compile the installed Tauri handler and generated window client together."""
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
    dependencies = set(rust_inputs._dependencies(product, binary.with_suffix(".d")))
    folder = product.parent / native_client.OPERATIONS
    operations = {p.name: p.read_bytes().decode("utf8") for p in folder.glob("*.json")}
    if any(path.is_relative_to(folder) for path in dependencies):
        raise ValueError("The application compiled another package's operation declarations")
    package, = [r["package_id"] for r in messages if r.get("executable") == str(binary)]
    output, = [Path(r["out_dir"]) for r in messages
               if r["reason"] == "build-script-executed" and r["package_id"] == package]
    asset = output / "operations.json"
    inputs = {product / "app/tauri.conf.json", asset, *(product.parent / native_client.SERVICES).glob("*.json")}
    inputs.update((product / "app/src/services").glob("*.rs"))
    if missing := inputs - dependencies:
        raise ValueError(f"Missing desktop compilation inputs: {sorted(missing)}")
    if not operations or json.loads(asset.read_bytes(), object_pairs_hook=native_client.unique) != operations:
        raise ValueError("Stale or altered operation declaration in the application asset")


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
    Ok(Box::new(move |choose| {
        let path = choose()?.ok_or("Cancelled")?;
        std::fs::write(path, format!("row {n} at {revision}")).map_err(|e| e.to_string())?;
        Ok(serde_json::json!({"saved":n}))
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


def check_host_boundary(product, cache):
    """Compile a host using only the published session API. Both ways of supplying a picker must be private."""
    probe = product / "app/tests/outside_picker.rs"
    calls = ("window_with_chooser", "window_with_dialog")
    with probe.open("x") as output:
        output.write("""
fn substitute(session: &swbpipe_app::Desktop) {
    let _ = session.window_with_chooser("save", "{}", &|| Ok(Some("picked-by-code".into())));
    let _ = session.window_with_dialog("save", "{}", &|_| Ok(None));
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
    if run.returncode == 0 or private != {f"method `{name}` is private" for name in calls}:
        raise ValueError(f"Expected both private picker refusals, got {private}: {run.stderr[-600:]}")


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
        for unit in graph:
            with self.subTest(unit=unit):
                self.assertEqual(includes(f"product/{unit}/src/lib.rs", trial),
                                 unit in {"app", "crates/units", "crates/case-solving"})
        for source in ("generation", "native_examples", "rust_inputs", "selection", "inherited", "model_projections"):
            self.assertTrue(includes(f"product/checks/{source}.py", trial), source)
        self.assertTrue(includes("product/checks/real-window/client.mjs", trial))
        self.assertFalse(includes("product/checks/native_network.py", trial))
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
            for stage in [(), (a,), (a, b), (b,), (a, b), (a,), ()]:
                sync(source, files, stage)
                for incremental in (True, False):
                    if previous.exists() and incremental:
                        previous.rename(output)
                    workspace.build_step(product, compiler)
                    binary = compile_session(product, work / ("incremental" if incremental else "fresh"), incremental)
                    workspace.build_step(product, ["node", "checks/native_examples.mjs", binary, required],
                                         timeout=90)
                    if incremental:
                        output.rename(previous)
                    else:
                        for entry in ("index.js", "index.d.ts"):
                            self.assertEqual((output / entry).read_bytes(), (previous / entry).read_bytes(), stage)
                        shutil.rmtree(output)
            self.assertEqual(declarations(source / OUTPUT), initial)
            check_incremental_declaration(product, work / "incremental")
            check_host_boundary(product, work / "incremental")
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
            helper = private.replace('#[cfg(feature = "native-smoke")]\npub(crate) fn request_quit',
                                     'pub(crate) fn request_quit')
            self.assertNotEqual(private, helper)
            close.write_text(helper)
            binary = compile_session(product, work / "incremental", True, application=True)
            control = subprocess.run(["node", "checks/native_launch.mjs", binary, "default"],
                                     cwd=product, capture_output=True, text=True)
            self.assertNotEqual(control.returncode, 0)
            self.assertIn("Test hook in default binary", control.stderr)
