"""Translation and the typed-only partition, from the original inputs."""
from copy import deepcopy
import unittest

from product.reference.archive import identity, inventory
from product.reference.translator import models, translate, typed_only


class Partition(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.special = []
        for item in inventory():
            if item.get("reason") == "typed only":
                cls.special.append(item)
            elif item.get("reason") == "runner refusal":
                cls.refused = item
            elif item.get("group") == "G1" and len(item["request"]["model"]["load_cases"]) == 2:
                cls.bound = item

    def test_missing_from_both_trees(self):
        source = [self.bound, self.refused, *self.special]
        regenerated = dict(models.generated([self.bound]))
        committed = deepcopy(regenerated)
        self.assertEqual(committed, regenerated)
        for tree in (committed, regenerated):
            with self.assertRaisesRegex(ValueError, self.refused["id"]):
                models.check(source, tree.items())
        models.check(source, models.generated(source))

    def test_extra_changed_or_dropped_case(self):
        key, model = next(models.generated([self.bound]))
        with self.assertRaisesRegex(ValueError, key):
            models.check([], [(key, model)])
        model["model"]["load_cases"].pop()
        with self.assertRaisesRegex(ValueError, key):
            models.check([self.bound], [(key, model)])

    def test_no_finite_or_solved_exclusion(self):
        for item in (self.bound, self.refused):
            with self.assertRaisesRegex(ValueError, item["id"]):
                models.check([dict(item, reason="typed only")], [])
        for item in self.special:
            with self.assertRaisesRegex(ValueError, item["id"]):
                models.check([dict(item, reason="runner refusal")], [])
            with self.assertRaisesRegex(ValueError, item["id"]):
                models.check([item], [(item["id"], item["request"])])

    def test_bit_pattern_and_collision(self):
        tags = [typed_only.marker(item["request"]) for item in self.special]
        typed_only.check_population(tags)
        with self.assertRaises(ValueError):
            typed_only.check_population(tags[1:])
        for item in self.special:
            req = deepcopy(item["request"])
            self.assertEqual(identity(req), item["id"])
            name, bits = typed_only.marker(req)
            field = req["model"]
            for part in typed_only.CONTROLS[name].path:
                field = field[part]
            field["$binary64"] = f"{int(bits, 16) ^ 1:016x}"
            with self.assertRaises(ValueError):
                typed_only.marker(req)
            field["$binary64"] = typed_only.NEG if bits == typed_only.POS else typed_only.POS
            self.assertNotEqual(identity(req), item["id"])
        collision = deepcopy(self.bound["request"])
        collision["model"]["project"]["units"] = {"$binary64": typed_only.NAN}
        with self.assertRaises(ValueError):
            typed_only.marker(collision)

class StoredNumbers(unittest.TestCase):
    def test_integral_real_factor_and_opaque_values_have_different_roles(self):
        terms = [{"factor": n} for n in (2**53 - 1, 2**53, -(2**53), 2**53 + 2, 10**80)]
        terms.extend([{"factor": -0.0}, {"factor": True}, {"factor": "invalid"}, {}])
        raw = {"model": {"load_cases": [], "combinations": [{"terms": terms}, {}, {"terms": None}],
                         "provenance": {"factor": 42}}, "materials": []}
        saved = deepcopy(raw)
        actual = translate(raw)
        self.assertEqual(raw, saved)
        result = actual["model"]["combinations"][0]["terms"]
        for before, after in zip(terms[:5], result[:5], strict=True):
            self.assertIs(type(before["factor"]), int)
            self.assertIs(type(after["factor"]), float)
            self.assertEqual(float(before["factor"]), after["factor"])
        self.assertEqual(result[5]["factor"].hex(), "-0x0.0p+0")
        self.assertIs(result[6]["factor"], True)
        self.assertEqual(result[7:], terms[7:])
        self.assertIs(type(actual["model"]["provenance"]["factor"]), int)
        self.assertEqual(identity(translate(actual)), identity(actual))
        self.assertIsNot(actual["materials"], raw["materials"])
