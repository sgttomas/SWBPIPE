"""Translation and the typed-only partition, from the original inputs."""
from copy import deepcopy
import unittest

from product.reference.archive import identity, inventory
from product.reference.translator import models, typed_only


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
