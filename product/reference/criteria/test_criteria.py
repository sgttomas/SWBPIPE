"""Checks to support DEL-02-02 VER-012 and VER-013 during independent review."""

import csv
import re
import unittest
from fractions import Fraction
from pathlib import Path

from product.reference.criteria import effects


CLASSIFICATION = (Path(__file__).resolve().parents[3]
                  / "execution/_Decomposition/ReferenceClassification.csv")


class CriteriaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with CLASSIFICATION.open(encoding="utf-8", newline="") as source:
            cls.carried = {
                row["Location"].split("/")[-1]: row["Reason"]
                for row in csv.DictReader(source)
                if row["Location"].startswith("validation/references/")
                and row["CON02"].startswith("carries")
            }

    def test_all_dl50_sets_named(self):
        named = Path(__file__).with_name("README.md").read_text(encoding="utf-8")
        sets = re.findall(r"^\| `(\w+)` \|", named, re.MULTILINE)
        self.assertCountEqual(sets, [name for name, reason in self.carried.items()
                                     if "DL-50" in reason])

    def test_physical_effects_from_carried_cases(self):
        credits = list(effects.credits())
        self.assertTrue(credits)
        for effect, _, result in credits:
            self.assertIn(effect.reference, self.carried)
            self.assertEqual(result.rule, "CON-02")
            self.assertGreaterEqual(result.error, 100 * result.allowance, effect)
        # DEL-03-13 consumes these three condition uses.
        self.assertEqual(
            {e.case: e.effect for e, _, _ in credits if e.reference == "rt_g5_s2_conditions"},
            {"restrained_thermal": "condition temperature",
             "free_expansion": "condition temperature",
             "added_weight_cantilever": "condition added weight",
             "wind_cantilever": "condition wind exposure"},
        )

    def test_threshold_and_scale(self):
        effect = effects.Effect("example", "wind", "exposure", "anchor", "Fx", "N", "full")
        force = dict(entity="anchor", component="Fx", unit="N", value=100)
        other = dict(entity="anchor", component="Fy", unit="N", value=-100000)
        control = dict(force, value=100.11)
        document = {"cases": [{"id": "wind", "rows": [force, other]},
                              {"id": "full", "rows": [control]}]}
        # The other force sets the scale. A difference of 0.11 N is exactly
        # 100 allowances. A smaller difference still fails ordinary agreement.
        _, result = effects.measure(effect, document)
        self.assertEqual(result.allowance, Fraction("0.0011"))
        self.assertEqual(result.error, 100 * result.allowance)
        control["value"] = 100.10999
        with self.assertRaisesRegex(ValueError, "less than 100"):
            effects.measure(effect, document)
