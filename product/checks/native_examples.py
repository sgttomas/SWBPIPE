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
    product = product.resolve()
    dependencies = set(rust_inputs._dependencies(product, binary.with_suffix(".d")))
    package, = [r["package_id"] for r in messages if r.get("executable") == str(binary)]
    output, = [Path(r["out_dir"]).resolve() for r in messages
               if r["reason"] == "build-script-executed" and r["package_id"] == package]
    inputs = {product / "app/tauri.conf.json", *(product.parent / native_client.SERVICES).glob("*.json")}
    for source, name in [(native_client.OPERATIONS, "operations.json"), (native_client.RESULTS, "kinds.json")]:
        folder = product.parent / source
        if any(path.is_relative_to(folder) for path in dependencies):
            raise ValueError(f"The application compiled another package's declarations under {folder}")
        texts = {p.name: p.read_bytes().decode("utf8") for p in folder.glob("*.json")}
        asset = output / name
        inputs.add(asset)
        if not texts or json.loads(asset.read_bytes(), object_pairs_hook=native_client.unique) != texts:
            raise ValueError(f"Stale or altered declaration in the application asset {name}")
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


def additions(source):
    a, b = ("sample_alpha", "sample_beta")
    service = {name: {"name": name, "description": "An independent host contribution", "handler": "read",
                      "layers": ["window", "assistant"], "arguments": {"origin": "text", "amount": "number",
                                                                      "active": "flag"}} for name in (a, b)}
    operations = source / native_client.OPERATIONS
    node, = (doc for doc in (json.loads(f.read_bytes()) for f in operations.glob("*.json"))
             if doc["effect"] == {"action": "create", "record": "node"})
    node["name"] = "sample_node"
    return {
        a: [(source / native_client.SERVICES / (a + ".json"), service[a])],
        b: [(source / native_client.SERVICES / (b + ".json"), service[b]),
            (operations / "sample_node.json", node)],
    }


def sync(source, files, stage):
    for key, rows in files.items():
        for path, data in rows:
            if key in stage and not path.exists():
                path.write_text(json.dumps(data))
            elif key not in stage:
                path.unlink(missing_ok=True)
    folder = source / OUTPUT
    with tempfile.TemporaryDirectory(dir=source.parent) as temp:
        native_client.generate(source, Path(temp))
        current = declarations(Path(temp))
    for rows in files.values():
        for _, data in rows:
            name = data["name"] + ".d.ts"
            part = folder / name
            if name in current and not part.exists():
                part.write_bytes(current[name])
            elif name not in current:
                part.unlink(missing_ok=True)
    if declarations(folder) != current:
        raise ValueError("adding a capability changed other declarations")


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

            subprocess.run(["cargo", "fetch", "--locked"], cwd=product, check=True)
            subprocess.run([workspace.npm(), "ci", "--ignore-scripts", "--no-audit", "--no-fund"],
                           cwd=product, check=True)
            compiler = ["node", "node_modules/typescript/bin/tsc", "--build", "app"]
            output = app / "dist"
            previous = work / "incremental-js"
            for stage in [(), (a,), (a, b), (b,), (a, b), (a,), ()]:
                sync(source, files, stage)
                for incremental in (True, False):
                    if previous.exists() and incremental:
                        previous.rename(output)
                    subprocess.run(compiler, cwd=product, check=True)
                    binary = compile_session(product, work / ("incremental" if incremental else "fresh"), incremental)
                    subprocess.run(["node", "checks/native_examples.mjs", binary, required],
                                   cwd=product, check=True, timeout=90)
                    if incremental:
                        output.rename(previous)
                    else:
                        for entry in ("index.js", "index.d.ts"):
                            self.assertEqual((output / entry).read_bytes(), (previous / entry).read_bytes(), stage)
                        shutil.rmtree(output)
            self.assertEqual(declarations(source / OUTPUT), initial)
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
