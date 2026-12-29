"""Reproduce the package away from the repository, and show that each safeguard can fail."""
from fractions import Fraction as F
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

from . import generate

ROOT = Path(__file__).resolve().parents[1]
FROZEN = generate.MOTION, generate.PRELOAD, generate.SKEW


class Supports(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve() / "alone"
        # Why: A generator that needs any other file must fail here.
        names = [f"validation/references/{name}" for name, _ in FROZEN]
        for name in ["supports/generate.py", *names]:
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        self.script = self.root / "supports/generate.py"

    def run_alone(self, *arguments):
        return subprocess.run([sys.executable, "-I", "-S", "-B", self.script, *arguments],
                              cwd=self.root, env={}, capture_output=True, text=True, timeout=60)

    def refused(self, message, *arguments):
        result = self.run_alone(*arguments)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(message, result.stderr)

    def test_committed_values_are_reproduced_alone_and_a_changed_one_is_named(self):
        self.assertEqual(self.run_alone("--write").returncode, 0)
        for name in ("motion.json", "skew.json", "skew_bounds.json"):
            made, kept = self.script.with_name(name), ROOT / "supports" / name
            self.assertEqual(made.read_bytes(), kept.read_bytes(), name)
            data = json.loads(kept.read_bytes())
            if name == "motion.json":
                data["requests"]["c6"]["cases"]["load:SHARED"]["strict_states"][0]["signed"]["support:K"]["components"][2][0] += 1
                place = "motion.json.requests.c6.cases.load:SHARED.strict_states.0.signed.support:K.components.2.0 is"
            else:
                data["cases"][3]["name"] = "changed"
                place = f"{name}.cases.3.name is 'changed'"
            made.write_text(json.dumps(data, indent=1, sort_keys=True) + "\n")
            self.refused(place)
            made.write_bytes(kept.read_bytes() + b"\n")
            self.refused(f"{name} is not written as its generator writes it")
            shutil.copyfile(kept, made)
        self.assertEqual(self.run_alone().returncode, 0)

    def test_a_changed_frozen_generator_is_refused(self):
        for name, _ in FROZEN:
            file = self.root / "validation/references" / name
            before = file.read_bytes()
            file.write_bytes(before + b"\n")
            self.refused(f"{name} is not the frozen generator", "--write")
            file.write_bytes(before)

    def test_a_product_import_is_refused(self):
        self.script.write_text("import product\n" + self.script.read_text())
        self.refused("No module named 'product'", "--write")

    def test_every_closed_form_agrees_and_one_that_does_not_is_refused(self):
        data = json.loads((ROOT / "supports/motion.json").read_bytes())
        self.assertTrue(all(row["agrees"] for row in data["closed_forms"]))
        self.assertEqual(len(data["closed_forms"]), 157)
        # Why: A member twice as stiff in torsion must disagree with the hand formula for a twisted pipe.
        text = self.script.read_text()
        wrong = text.replace("[(OLD_LEAVES, leaves), ", "[(OLD_LEAVES, leaves), (PLANTED, '2 * ' + PLANTED), ")
        self.assertNotEqual(wrong, text)
        self.script.write_text(wrong.replace("def pi():", "PLANTED = 'g * torsion / L'\n\n\ndef pi():"))
        self.refused("closed forms disagree", "--write")

    def test_the_frozen_section_cannot_give_exact_ties(self):
        # Why: A tie load is a small multiple of the rounded second moment, which needs spare bits to stay exact.
        bits = [F(generate.properties(*section)[1]).numerator.bit_length()
                for section in ((0.206, 0.011), (generate.OUTSIDE_DIAMETER, generate.WALL))]
        self.assertEqual(bits, [53, 46])
        with self.assertRaisesRegex(AssertionError, "is not a binary64 value"):
            generate.motion(0.206, 0.011)

    def test_the_ties_are_the_fifteen_that_the_readme_names(self):
        data = json.loads((ROOT / "supports/motion.json").read_bytes())
        ties = [f"{name} {case.removeprefix('load:')}" for name, row in data["requests"].items()
                for case, values in row["cases"].items() if values["weak_states"]]
        section = (ROOT / "supports/README.md").read_text().split("## The fifteen ties")[1].split("\n## ")[0]
        listed = re.findall(r"`(\w+ [A-Z-]+)`", section.split("\n\n")[1])
        self.assertEqual(len(ties), 15)
        self.assertEqual(sorted(listed), sorted(ties))


if __name__ == "__main__":
    unittest.main()
