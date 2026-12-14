"""Exercise the four benchmark bindings in a disposable Cargo workspace."""
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from . import prepare


class BindingTests(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name).resolve()
        self.product = root / "product"
        self.original = root / "original"
        self.runner = self.product / "runner"
        self.bindings = self.runner / "bindings"
        self.profile = root / "target" / "debug"
        self.runner.mkdir(parents=True)
        (self.product / "Cargo.toml").write_text('[workspace]\nmembers = ["runner", "crates/*"]\nresolver = "2"\n')
        self.package("case-solving", self.product / "crates/case-solving")
        dependencies = ""
        for name in ("mechanics", "stress", "nonlinear", "user_loads"):
            origin = Path("core/loads" if name == "user_loads" else "validation/benchmarks") / name
            self.package(name, self.original / origin)
            shutil.copytree(self.original / origin, self.product / "reference" / origin)
            extra = 'user_loads = { path = "../user_loads" }' if name == "mechanics" else ""
            self.package(name, self.bindings / name, extra)
            (self.bindings / name / "src/lib.rs").write_text(
                f'#[path = "../../../../reference/{origin}/src/lib.rs"]\nmod suite;\npub use suite::*;\n')
            if name != "user_loads":
                dependencies += f'{name} = {{ path = "bindings/{name}" }}\n'
        self.package("runner", self.runner, dependencies)
        self.cargo("build", "--target-dir", str(self.profile.parent), "-p", "runner")
        self.verify()

    def package(self, name, folder, dependencies=""):
        (folder / "src").mkdir(parents=True)
        (folder / "src/lib.rs").write_text("pub fn reading() -> u32 { 7 }\n")
        (folder / "Cargo.toml").write_text(
            f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\n{dependencies}\n')

    def cargo(self, *command):
        subprocess.run(["cargo", *command, "--offline", "--quiet"], cwd=self.product, check=True)

    def verify(self):
        prepare.check_bindings(self.original, self.product, self.profile)

    def test_metadata_diagnostics_do_not_mix_with_the_test_result(self):
        with patch.object(subprocess, "run", wraps=subprocess.run) as invoke:
            self.verify()
            self.assertTrue(invoke.call_args.kwargs["capture_output"])
        failure = subprocess.CompletedProcess(["cargo", "metadata"], 101, b"", b"broken manifest")
        with patch.object(subprocess, "run", return_value=failure):
            with self.assertRaisesRegex(ValueError, "broken manifest"):
                self.verify()

    def test_build_script_and_added_target_fail_before_compilation(self):
        for extra in ("build.rs", "src/main.rs", "tests/extra.rs"):
            with self.subTest(extra=extra):
                file = self.bindings / "mechanics" / extra
                file.parent.mkdir(exist_ok=True)
                file.write_text("fn main() {}")
                with self.assertRaisesRegex(ValueError, "target"):
                    prepare.compile_runner(self.product.parent, self.profile.parent / "unused", original=self.original)
                self.assertFalse((self.profile.parent / "unused").exists())
                file.unlink()

    def test_declared_dependency_must_be_a_runtime_edge(self):
        manifest = self.bindings / "mechanics/Cargo.toml"
        original = manifest.read_text()
        manifest.write_text(original.replace("[dependencies]", "[dev-dependencies]"))
        with self.assertRaisesRegex(ValueError, "runtime"):
            self.verify()
        manifest.write_text(original + 'case-solving = { path = "../../../crates/case-solving" }\n')
        self.cargo("generate-lockfile")
        with self.assertRaisesRegex(ValueError, "case solving"):
            self.verify()

    def test_changed_source_or_local_replacement_fails(self):
        source = self.product / "reference/validation/benchmarks/stress/src/lib.rs"
        original = source.read_bytes()
        source.write_text("pub fn reading() -> u32 { 8 }\n")
        with self.assertRaisesRegex(ValueError, "reference source"):
            self.verify()
        source.write_bytes(original)
        (self.bindings / "stress/src/lib.rs").write_bytes(original)
        self.cargo("build", "--target-dir", str(self.profile.parent), "-p", "runner")
        with self.assertRaisesRegex(ValueError, "compiled benchmark sources"):
            self.verify()

    def test_extra_package_outside_the_resolved_graph_fails(self):
        self.package("stray", self.bindings / "stray")
        with self.assertRaisesRegex(ValueError, "binding packages"):
            self.verify()
