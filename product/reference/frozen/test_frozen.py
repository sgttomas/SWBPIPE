"""Controls for the frozen inventory without the historical build or Git history."""

from copy import deepcopy
from pathlib import Path
import tempfile
import unittest

from . import CE, SNUBBER, check_bytes, inventory
from .verify import check_inventory


class Frozen(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = inventory()

    def setUp(self):
        self.index = deepcopy(self.original)

    def test_three_packages(self):
        self.assertEqual(check_inventory(self.index), 2007 + 1 + 15)
        self.assertEqual(len(self.index["j7"]), 29)
        self.assertNotIn("gate", self.index[CE]["stated"])

    def test_lost_refusal(self):
        self.index["j7"].popitem()
        with self.assertRaisesRegex(ValueError, "J7 refusal"):
            check_inventory(self.index)

    def test_refusal_input_substitution_preserving_the_count(self):
        a, b, *_ = self.index["j7"].values()
        a["input"], b["input"] = b["input"], a["input"]
        with self.assertRaisesRegex(ValueError, "mismatched"):
            check_inventory(self.index)

    def test_missing_row_or_value_substituted_at_same_count(self):
        rows = self.index["j7"]["RF-RANGE-THIN-A"]["rows"]
        rows["ext.M1"]["source_row"][1] = "substitute"
        with self.assertRaisesRegex(ValueError, "ext.M1"):
            check_inventory(self.index)
        del rows["ext.M1"]
        with self.assertRaisesRegex(ValueError, "missing or extra quantity"):
            check_inventory(self.index)

    def test_unmarked_inclined_cannot_be_refused_or_marked(self):
        variants = self.index[SNUBBER]["SN-LIFT"]["variants"]
        for key in ("V3", "V4", "V-ALL"):
            use = variants[key]
            self.assertTrue(any(sum(c["value"] != 0 for c in s["direction"]) > 1
                                for s in use["snubbers"].values()))
            for field, value in (("expected", "refusal"), ("blocking", True), ("marked", True)):
                variants[key] = dict(use, **{field: value})
                with self.assertRaisesRegex(ValueError, f"SN-LIFT {key}"):
                    check_inventory(self.index)
            variants[key] = use

    def test_large_factor_combination_cannot_be_dropped(self):
        del self.index[CE]["combination"]
        with self.assertRaisesRegex(ValueError, "combination 8"):
            check_inventory(self.index)

    def test_substituted_source_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / CE).mkdir()
            (root / CE / "README.md").write_text("substitution")
            with self.assertRaisesRegex(ValueError, "changed or missing frozen source"):
                check_bytes(root)
