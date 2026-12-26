"""Exercise the native editor's installed declarations in fresh and incremental builds."""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

from . import assurance_run, changeset, generation, lineage, selection, verdict, workspace

ROOT = Path(__file__).resolve().parents[2]
TARGET = "editor_extensions"
DIRECT = "direct_edits"
LABELS = "both_actors_edit_labels_notes_and_confirmations_by_identity"
SHIPPED = "shipped_operations_and_examples_match_the_package"
# Why: The last pre-cutover tree runs the old contracts without installing another editor in the product.
EARLIER_ENTRY = "65da7d6b9e5b9a43649af1bd89758f2403c13dcb"


def inventory(folder):
    return {file.relative_to(folder): sha256(file.read_bytes()).digest() for file in generation._files(folder)}


def build(product, cache, incremental):
    args = ["cargo", "test", "--no-run", "--locked", "--offline", "--message-format=json",
            "-p", "swbpipe-operations", "--test", TARGET, "--test", DIRECT, "--target-dir", str(cache),
            *workspace.CHECKED, *workspace.ORDINARY]
    env = verdict.isolate_cargo(dict(os.environ), args)
    # Why: Only the disposable repeat must reuse the last compilation after a declaration is removed.
    env["CARGO_INCREMENTAL"] = "1" if incremental else "0"
    result = subprocess.run(args, cwd=product, env=env, text=True, capture_output=True)
    messages = [json.loads(line) for line in result.stdout.splitlines()]
    if result.returncode:
        errors = [entry["message"]["rendered"] for entry in messages
                  if entry["reason"] == "compiler-message" and entry["message"]["level"] == "error"]
        raise ValueError(result.stderr + "".join(errors)[:2600])
    if messages[-1] != {"reason": "build-finished", "success": True}:
        raise ValueError("Incomplete editor build")
    binaries = {message["target"]["name"]: Path(message["executable"]) for message in messages
                if message["reason"] == "compiler-artifact" and message["profile"]["test"]
                and message["target"]["name"] in {TARGET, DIRECT}}
    if incremental and not list((cache / "debug/incremental").glob(f"{TARGET}-*")):
        raise ValueError("No incremental editor test cache")
    return binaries[TARGET], binaries[DIRECT]


class InstalledExamples(unittest.TestCase):
    def test_the_transferred_contracts_against_their_original_entry(self):
        earlier = "core/model_operations/operation_applier/tests/"
        current = "product/crates/operations/tests/"
        paths = changeset.git(ROOT, "ls-tree", "-r", "--name-only", lineage.BASELINE, "--", earlier)
        moved = changeset.git(ROOT, "ls-tree", "-r", "--name-only", EARLIER_ENTRY, "--", current)
        targets = sorted({Path(p).stem for p in paths.decode().splitlines() if p.endswith(".rs")}
                         & {Path(p).stem for p in moved.decode().splitlines() if p.endswith(".rs")})
        self.assertEqual(len(targets), 35)
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            product = assurance_run.export(ROOT, EARLIER_ENTRY, root / "earlier", native_inputs=True)
            command = ["cargo", "test", "--locked", "--offline", "-p", "swbpipe-operations",
                       "--lib", *(arg for target in targets for arg in ["--test", target]),
                       "--target-dir", str(root / "target"), *workspace.CHECKED, "--config",
                       "profile.test.opt-level=0"]
            result = subprocess.run(command, cwd=product, env=verdict.isolate_cargo(dict(os.environ), command),
                                    text=True, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stderr[-2000:] + result.stdout[-2000:])
            reports = re.findall(r"^test result: ok\. ([1-9][0-9]*) passed; 0 failed; 0 ignored; "
                                 r"0 measured; 0 filtered out;", result.stdout, re.MULTILINE)
            self.assertEqual(len(reports), 1 + len(targets))
            self.assertEqual(sum(map(int, reports)), 492)
            self.assertEqual(result.stdout.count(" ... ok\n"), 492)

    def execute(self, program, expected, *, test=SHIPPED, failure=None):
        before = inventory(program.parent)
        env = verdict.isolate_cargo(dict(os.environ))
        env.pop("CARGO_MANIFEST_DIR", None)
        env["SWBPIPE_EXPECTED_OPERATIONS"] = json.dumps(expected)
        result = subprocess.run([str(program), "--test-threads=1"], cwd=program.parent, env=env,
                                text=True, capture_output=True)
        self.assertEqual(before, inventory(program.parent))
        if failure:
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(f"test {test} ... FAILED", result.stdout)
            self.assertIn(failure, result.stdout)
        else:
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn(f"test {test} ... ok", result.stdout)
            report = re.fullmatch(r"test result: ok\. ([1-9][0-9]*) passed; 0 failed; 0 ignored; 0 measured; "
                                  r"0 filtered out; finished in [0-9.]+s", result.stdout.strip().splitlines()[-1])
            self.assertIsNotNone(report, result.stdout)
            self.assertEqual(int(report[1]), result.stdout.count(" ... ok\n"))

    def test_assets_and_native_suppliers_select_the_installed_examples(self):
        native = workspace.native_graph(ROOT / "product")
        checks, tracked = selection.inventory(ROOT, None, None)
        entry, = [c for c in checks if c.id == "extensions.operations"]
        involved = set()
        pending = {"crates/operations"}
        while pending:
            unit = pending.pop()
            involved.add(unit)
            pending.update(native[unit] - involved)
        for path in [*(f"product/{unit}/src/lib.rs" for unit in involved),
                     "product/crates/operations/declarations/rename_node.json",
                     "fixtures/results/semantic_contract_v0_3_preview_physics_retained_1.json"]:
            self.assertTrue(entry.matches(path), path)
            self.assertIn(entry, selection.select(native, checks, tracked, {path}).checks, path)
        unrelated = selection.select(native, checks, tracked, {"product/crates/assistant-host/src/lib.rs"})
        self.assertNotIn(entry, unrelated.checks)

    def test_removal_in_both_orders(self):
        with tempfile.TemporaryDirectory() as work:
            scratch = Path(work)
            product = assurance_run.export(ROOT, changeset.commit(ROOT, "HEAD"), scratch / "source", native_inputs=True)
            unit = product / "crates/operations"
            inputs = unit / "declarations"
            samples = unit / "tests/fixtures/contributions"
            original = inventory(unit)
            bundled = {file.name: file.read_bytes() for file in inputs.iterdir()}
            additions = {file.name: file.read_bytes() for file in samples.iterdir()}
            self.assertEqual(set(additions), {"placement.json", "limit.json"})
            self.assertTrue(bundled.keys().isdisjoint(additions))
            a, b = sorted(additions)
            for number, stage in enumerate([(), (a,), (a, b), (b,), (a, b), (a,), ()]):
                files = dict(bundled)
                for name, data in additions.items():
                    if name in stage:
                        files[name] = data
                        (inputs / name).write_bytes(data)
                    else:
                        (inputs / name).unlink(missing_ok=True)
                expected = {json.loads(data)["name"]: json.loads(data) for data in files.values()}
                self.assertEqual(len(expected), len(files))
                snapshot = original | {(inputs / name).relative_to(unit): sha256(additions[name]).digest()
                                       for name in stage}
                self.assertEqual(inventory(unit), snapshot)
                for incremental in (True, False):
                    cache = scratch / ("incremental" if incremental else "fresh")
                    with self.subTest(stage=number, incremental=incremental):
                        if not incremental and cache.exists():
                            verdict.forget_product(product, cache)
                        binary, direct = build(product, cache, incremental)
                        bundle = scratch / "application"
                        if bundle.exists():
                            shutil.rmtree(bundle)
                        assets = bundle / "declarations"
                        shutil.copytree(inputs, assets)
                        program = bundle / binary.name
                        shutil.copy2(binary, program)
                        self.assertEqual(inventory(inputs), inventory(assets))
                        source_test = bundle / direct.name
                        shutil.copy2(direct, source_test)
                        self.execute(source_test, expected, test=LABELS)
                        parked = scratch / "unavailable"
                        inputs.rename(parked)
                        try:
                            self.execute(program, expected)
                            if number == 6 and incremental:
                                extra = assets / "unexpected.json"
                                extra.write_bytes(additions[a])
                                self.execute(program, expected, failure="assertion")
                                extra.write_bytes(next(iter(bundled.values())))
                                self.execute(program, expected, failure="Duplicate operation")
                                missing = json.loads(additions[b])
                                del missing["example"]
                                extra.write_text(json.dumps(missing))
                                self.execute(program, expected, failure="missing field")
                        finally:
                            parked.rename(inputs)
                        self.assertEqual(inventory(unit), snapshot)
