"""Fast controls for VER-004. The CLI exercises every carried generator."""

import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from .check import REFERENCES, ROOT, TWIN, check_fixture, check_package, packages


class GeneratorChecks(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve() / "product/reference"

    def copy(self, name):
        relative = REFERENCES / name
        return shutil.copytree(ROOT / relative, self.root / relative)

    def test_catalog_covers_classification(self):
        self.assertEqual(len(packages(ROOT)), 59)

    def test_changed_displacement(self):
        copy = self.copy("snubber_static")
        check_package(copy.name, self.root)
        values = copy / "references.json"
        before = values.read_bytes()
        changed = before.replace(b"1.0864977448406722e-05", b"2.0864977448406722e-05", 1)
        self.assertNotEqual(changed, before)
        values.write_bytes(changed)
        with self.assertRaisesRegex(ValueError, "snubber_static"):
            check_package(copy.name, self.root)
        self.assertEqual(values.read_bytes(), changed)

    def test_in_place_generator_cannot_repair_a_changed_value(self):
        copy = self.copy("t4_o13")
        check_package(copy.name, self.root)
        file = copy / "o13_fk_references.txt"
        data = file.read_bytes().replace(b"41df9b3f38d0d7ce", b"51df9b3f38d0d7ce", 1)
        file.write_bytes(data)
        with self.assertRaisesRegex(ValueError, "t4_o13.*differs"):
            check_package(copy.name, self.root)
        self.assertEqual(file.read_bytes(), data)

    def test_missing_and_altered_twin_stop_both_readers(self):
        twin = self.root / TWIN
        twin.parent.mkdir(parents=True)
        for mutation in ("missing", "edited"):
            if mutation == "edited":
                twin.write_bytes((ROOT / TWIN).read_bytes() + b" ")
            for name in ("t4_i8", "t4_u8"):
                with self.subTest(name=name, mutation=mutation):
                    with self.assertRaisesRegex(ValueError, name + ".*SOURCE_ODWALL_EXPECTATIONS"):
                        check_package(name, self.root)

    def test_historical_source(self):
        check_fixture()

    def test_rv5_geometry_independent_of_displacement(self):
        copy = self.copy("t4_i6")
        # Even a matching local digest cannot validate an inconsistent
        # reconstruction of the RV5 bend. Leave every displacement intact.
        file = copy / "u1_reference_cases.json"
        old = file.read_bytes()
        changed = old.replace(b"-1.6164535644133108e-09", b"-1.7164535644133108e-09", 1)
        self.assertNotEqual(changed, old)
        file.write_bytes(changed)
        manifest = copy / "SHA256SUMS"
        manifest.write_text(manifest.read_text().replace(
            hashlib.sha256(old).hexdigest(), hashlib.sha256(changed).hexdigest()
        ))
        with self.assertRaisesRegex(ValueError, "RV5_CANT10_SKEW radii"):
            check_package(copy.name, self.root)

    def test_missing_generator(self):
        with self.assertRaisesRegex(ValueError, "snubber_static"):
            check_package("snubber_static", self.root)

    def test_curved_driver_through_directory_alias(self):
        driver = self.root / "generators"
        driver.mkdir(parents=True)
        shutil.copyfile(ROOT / "generators/_run.py", driver / "_run.py")
        (driver / "_curved.py").write_text("print('checked')\n")
        alias = self.root / "alias"
        alias.symlink_to(driver, target_is_directory=True)
        result = subprocess.check_output([
            sys.executable, "-I", "-B", "-S", alias / "_run.py", self.root, alias / "_curved.py"
        ])
        self.assertEqual(result.strip(), b"checked")

    def test_product_import_by_path(self):
        copy = self.copy("snubber_static")
        foreign = self.root.parent / "app"
        foreign.mkdir()
        (foreign / "some_code.py").write_text("value = 1\n")
        script = copy / "generators/snubber_static_reference.py"
        script.write_text(f"import sys\nsys.path.insert(0, {str(foreign)!r})\nimport some_code\n")
        with self.assertRaisesRegex(ValueError, "code outside reference generators"):
            check_package(copy.name, self.root)
