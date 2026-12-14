"""Exercise the transfer boundary without awarding coverage for silent behavior."""
import unittest

from product.reference.archive import encode, inventory
from . import inherited


def samples():
    return {
        "d0388608699c": {"model": {"pipe_segments": [{"from": "A", "to": "B"}]}},
        "f989b4980985": {"model": {"load_cases": [{"primitive_loads": [{"magnitude": {}}]}],
                                  "supports": [{}, {"family": "spring_hanger",
                                                      "hanger": {"hanger_type": "spring_hanger"}}]}},
    }


def caller(change=None):
    def run(entry, mode, request):
        model = request["model"]
        endpoint = "pipe_segments" in model
        guide = not endpoint and model["supports"][-1]["family"] == "guide"
        status = "MODEL_INCOMPLETE" if endpoint else "MECHANICS_SOLVED"
        rows = [] if endpoint else list(range(109))
        result = {"status": {"mechanics": status}, "results": rows, "diagnostics": []}
        check = {"Ok": [[], []]}
        if change and mode == "dense_scrutiny":
            if change == "diagnostic" and endpoint:
                result["diagnostics"].append({"code": "new"})
            if change == "silent" and not endpoint:
                result["results"] = []
            if change == "guide" and guide:
                result["results"][-1] += 1
            if change == "hanger" and not guide and not endpoint and entry == "raw":
                result["results"][0] -= 1
            if change == "check" and endpoint:
                check["Ok"][0].append({"code": "new"})
        if entry == "raw":
            return [encode(result)]
        return [encode(check), encode({"Ok": result})]

    return run


class InheritedTests(unittest.TestCase):
    def test_malformed_fields_must_not_count_as_silent_stops(self):
        def earlier(entry, mode, request):
            pipe = request["model"]["pipe_segments"][0]
            for end in ("from", "to"):
                if end not in pipe:
                    return [encode({"Err": f"request: missing field `{end}`"})] * 2
                if pipe[end] is None:
                    return [encode({"Err": "request: invalid type: null, expected a string"})] * 2
            self.fail("valid input used as a parse control")

        inherited.parse_controls(samples(), earlier, earlier)
        with self.assertRaisesRegex(ValueError, "parse refusal changed"):
            inherited.parse_controls(samples(), earlier, caller())

    def test_guide_and_both_endpoints_require_the_original_complete_response(self):
        inherited.defects(samples(), caller(), caller())
        for change in ("diagnostic", "silent", "guide", "hanger", "check"):
            with self.subTest(change=change), self.assertRaises(ValueError):
                inherited.defects(samples(), caller(), caller(change))

    def test_original_hanger_table_and_declared_trials_are_both_compared(self):
        ids = {"5bcb1418b6ab", "45170c9bc74c", "f989b4980985", "3e97c894bc69"}
        seeds = {r["id"][:12]: r["request"] for r in inventory() if r["id"][:12] in ids}
        original = encode(seeds)
        seen = set()

        def run(entry, mode, request):
            model = request["model"]
            declared = "pressure_contract" in model
            support = model["supports"][1]
            seen.add((entry, mode, declared, support["id"], bool(support.get("hanger"))))
            result = {"status": {"mechanics": "MECHANICS_SOLVED"}, "results": list(range(145 if declared else 109))}
            if entry == "raw":
                return [encode(result)]
            return [encode({"Ok": [[], []]}), encode({"Ok": result})]

        inherited.hanger_table(seeds, run, run)
        self.assertEqual(len(seen), 64)
        self.assertEqual(encode(seeds), original)

        def changed(entry, mode, request):
            model = request["model"]
            if ("pressure_contract" in model and model["supports"][1]["id"] == "support:K17"
                    and model["supports"][1].get("hanger") and entry == "raw" and mode == "dense_scrutiny"):
                return [encode({"different": True})]
            return run(entry, mode, request)

        with self.assertRaisesRegex(ValueError, "changed guide fallback at K17"):
            inherited.hanger_table(seeds, run, changed)

    def test_conflicting_support_families_are_tried_in_both_modes(self):
        seeds = {}
        for key, n, family in [("014fa4e907bf", 2, "variable_spring_hanger"),
                               ("06226ee7a808", 1, "constant_effort_support")]:
            support = dict(family=family, hanger=dict(hanger_type=family))
            seeds[key] = dict(model=dict(supports=[{}] * n + [support]))
        inherited.conflicting_families(seeds, caller(), caller())

        def changed(entry, mode, request):
            if request["model"]["supports"][-1]["family"] == "anchor" and entry == "raw":
                return [encode({"different": True})]
            return caller()(entry, mode, request)

        with self.assertRaisesRegex(ValueError, "conflict changed"):
            inherited.conflicting_families(seeds, caller(), changed)

    def test_same_counts_cannot_hide_a_different_unwitnessed_code_or_stop(self):
        catalogue = dict.fromkeys(inherited.UNWITNESSED, "formation")
        catalogue.update(OTHER="generation", FOUND="formation")
        found = {"OTHER", "FOUND"}
        stops = inherited.expected_stops(samples())
        self.assertEqual(len(stops), 8)
        inherited.transfer(catalogue, found, stops, samples())
        swapped = {"OTHER", "NODE_INPUT_INVALID"}
        for codes, stops_seen in [(found - {"OTHER"}, stops), (swapped, stops),
                                  (found, stops - {next(iter(stops))}),
                                  (found, stops | {("new", "value", "sparse_interactive")})]:
            with self.assertRaises(ValueError):
                inherited.transfer(catalogue, codes, stops_seen, samples())
