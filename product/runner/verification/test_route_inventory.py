"""Controls for complete input, overlap, assignment and original translation."""
from collections import Counter
from copy import deepcopy
import unittest
from unittest.mock import patch

from . import route_inventory as routes
from .expected import geometry


class RouteInventoryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = routes.report()
        cls.rows = cls.report["outside_con01"]

    def test_sort_and_overlaps(self):
        self.assertEqual(routes.totals(self.rows.values()), (1222, 1480))
        self.assertEqual(self.report["deferred"], (232, 343))
        self.assertEqual(self.report["by_kind"], {
            "missing": (954, 1069), "family": (10, 17), "motion": (152, 215), "condition": (15, 32),
            "skew": (46, 52), "difference": (27, 74), "weight": (24, 49), "shear": (3, 3), "collision": (1, 3),
        })
        kinds = [set(m["kinds"]) for m in self.rows.values()]
        self.assertEqual(sum(len(k & routes.DEFERRED) > 1 for k in kinds), 7)
        self.assertEqual(kinds.count({"motion", "weight"}), 1)
        self.assertEqual(kinds.count({"collision", "weight"}), 1)
        shared, = (m for m in self.rows.values() if len(m["packages"]) > 1)
        self.assertEqual(shared["packages"], ["op1b_difference_basis", "rt_g5_s2_conditions"])
        self.assertEqual(shared["kinds"], ["condition", "difference"])
        self.assertEqual(shared["cases"], ["OPE", "SUS", "WIND", "PLAIN"])

    def test_differences_link_to_original_callers(self):
        def sources(package, kind):
            return Counter(
                tuple(sorted({s.split()[0] for s in row["callers"][package]}))
                for row in self.rows.values() if package in row["packages"] and kind in row["kinds"]
            )

        physics = "open_pipe_stress_product_physics"
        skew = "skew_restraints_references"
        self.assertEqual(sources("skew_restraints", "skew"), {
            (skew,): 20, (physics, skew): 5, (physics,): 5, ("model_checks_runtime",): 2,
        })
        self.assertEqual(sources("skew_restraints", "missing"), {(skew,): 4})
        self.assertEqual(sources("rt_a4_combinations", "missing"), {
            ("rt_a4_combinations",): 20, ("headless_preview_runner",): 7,
        })
        self.assertEqual(sources("t4_u4a", "missing"), {(physics,): 12, ("preview_physics_runtime",): 2})
        self.assertEqual(sources("w15c_eccentric_reducer", "missing"), {
            ("w15c_eccentric_reducer_benchmarks",): 9, ("w15c_offset_convention",): 2,
        })
        self.assertEqual(sources("t4_o13", "missing"), {(physics,): 2})
        p1, = (r for r in routes.requests() if r["request"]["model"]["project"]["id"] == "invented:o13:p1"
               and "t4_o13" in r["packages"])
        self.assertEqual(p1["reason"], "runner refusal")
        self.assertNotIn(p1["id"], self.rows)

    def test_extra_weights_and_elbows_reach_their_sources(self):
        weight = [m for m in self.rows.values() if "t3_r1" in m["packages"] and "weight" in m["kinds"]]
        self.assertEqual(len(weight), 3)
        for m in weight:
            self.assertIn("d5_mass_product_tests.rs", m["callers"]["t3_r1"][0])
        source = routes.REFERENCE.parent / "crates/case-solving/tests/formation_check_runtime.rs"
        elbows = geometry.elbows(lambda name: geometry.read(name, None, None), source)
        by_id = {key: len(values) for key, _, _, values, _ in elbows}
        self.assertEqual(by_id, {k: 9 for k, m in self.rows.items() if "t4_i6" in m["packages"]})
        self.assertEqual(sum(by_id.values()), 45)

    def test_one_for_one_skew_swap_evades_counts_but_fails_identity(self):
        rows = deepcopy(self.rows)
        package = [m for m in rows.values() if "skew_restraints" in m["packages"] and len(m["cases"]) == 1]
        axis = next(m for m in package if not m["deferred"])
        skew = next(m for m in package if m["deferred"])
        axis["kinds"], skew["kinds"] = skew["kinds"], axis["kinds"]
        self.assertEqual(routes.differences(rows), self.report["trial_differences"])
        with self.assertRaisesRegex(ValueError, "kinds changed"):
            routes.check_assignments(rows)

    def test_net_increase_in_skew_package_cannot_hide_a_reassignment(self):
        rows = deepcopy(self.rows)
        axis = next(m for m in rows.values() if "skew_restraints" in m["packages"] and not m["deferred"])
        axis["kinds"] = ["skew"]
        with self.assertRaisesRegex(ValueError, "unexplained trial"):
            routes.differences(rows)

    def test_lost_case_or_consumer_fails(self):
        for field in ("packages", "digests"):
            rows = deepcopy(self.rows)
            shared = next(m for m in rows.values() if len(m["packages"]) > 1)
            shared[field].pop()
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "kinds changed"):
                routes.check_assignments(rows)

    def test_added_ratio_fails_before_solve(self):
        def add_ratio(request):
            changed = deepcopy(request)
            changed["model"]["materials"][0]["poisson_ratio"] = {"value": 0.3, "unit": "none"}
            return changed

        with patch.object(routes, "translate", add_ratio), self.assertRaisesRegex(ValueError, "translation"):
            routes.by_request()
