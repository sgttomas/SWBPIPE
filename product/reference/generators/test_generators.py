"""Fast controls for VER-004. The CLI exercises every carried generator."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from .check import REFERENCES, ROOT, TWIN, check_fixture, check_package, compare_arc, packages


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

    def test_kd5_archive_reports_must_agree(self):
        package = self.copy("t4_i6")
        for name in ("kd5_models.stdout.txt", "kd5_models_comparison.json"):
            file = package / "kd5_models" / name
            old = file.read_bytes()
            file.write_bytes(old.replace(b"9.346E-12", b"9.347E-12", 1))
            with self.assertRaisesRegex(ValueError, "KD5 comparison archives disagree"):
                check_package(package.name, self.root)
            file.write_bytes(old)

    def test_arc_geometry_and_results_are_both_exact(self):
        file = ROOT / REFERENCES / "t4_i9/arc_load_references.txt"
        data = file.read_bytes()
        compare_arc(file, data)
        # The seeded search can select a different near-pi chord on another
        # libm. Report the input even though phi precedes it in the block.
        changed = data.replace(b"3fd88b9cb80615ff", b"3fd11dcdf4046979", 1)
        changed = changed.replace(b"3.1415926529356859178", b"3.1415926528932193575", 1)
        with self.assertRaisesRegex(ValueError, r"near pi .*1e-19 args\[3\].*3fd88b9cb80615ff.*3fd11dcdf4046979"):
            compare_arc(file, changed)
        with self.assertRaisesRegex(ValueError, "angle 30 deg.*ref 2"):
            compare_arc(file, data.replace(b"c03aee69dffa03db", b"c03aee69dffa03da", 1))
        with self.assertRaisesRegex(ValueError, "differs"):
            compare_arc(file, data.rstrip())

    def test_curved_diagnostics_and_matrix_are_all_checked(self):
        package = self.copy("t4_i6")
        file = package / "u1_reference_cases.json"
        for field, value, pattern in (
            ("checks", "6.71E-15", r"checks.naive_binary64_emulation.max_abs_diff_over_matrix_scale"),
            ("K_global", "5.0031592574498791404E+8", r"K_global\[0\]\[0\]"),
        ):
            data = json.loads(file.read_bytes())
            case = next(row for row in data["cases"] if row["id"] == "B90-SK-k2.5-base")
            if field == "checks":
                case[field]["naive_binary64_emulation"]["max_abs_diff_over_matrix_scale"] = value
            else:
                case[field][0][0] = value
            self.check_curved_mutation(file, json.dumps(data).encode(), "B90-SK-k2.5-base.*" + pattern)
        file = package / "round_01/u1_reference_cases_r01.json"
        data = json.loads(file.read_bytes())
        angle = data["p4_diag_scaled"]["per_angle"][0]
        angle["emulated_diag_scaled_error_labelled"]["gl16+O7"] = "4.29e-15"
        self.check_curved_mutation(file, json.dumps(data).encode(), r"P4.*B90.*emulated_diag_scaled.*gl16\+O7")

    def check_curved_mutation(self, file, changed, pattern):
        # Even a matching local digest must not hide a changed result.
        old = file.read_bytes()
        self.assertNotEqual(old, changed)
        manifest = file.with_name("SHA256SUMS")
        text = manifest.read_text()
        try:
            file.write_bytes(changed)
            manifest.write_text(text.replace(hashlib.sha256(old).hexdigest(), hashlib.sha256(changed).hexdigest()))
            with self.assertRaisesRegex(ValueError, pattern):
                check_package("t4_i6", self.root)
            self.assertEqual(file.read_bytes(), changed)
        finally:
            file.write_bytes(old)
            manifest.write_text(text)

    def test_rv5_geometry_independent_of_displacement(self):
        copy = self.copy("t4_i6")
        # Even a matching local digest cannot validate an inconsistent
        # reconstruction of the RV5 bend. Leave every displacement intact.
        file = copy / "u1_reference_cases.json"
        old = file.read_bytes()
        changed = old.replace(b"-1.6164535644133108e-09", b"-1.7164535644133108e-09", 1)
        self.check_curved_mutation(file, changed, "RV5_CANT10_SKEW radii")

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
