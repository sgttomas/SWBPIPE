"""Coverage checks independent of the capture build or Git history."""
from collections import defaultdict
from copy import deepcopy
import json
import unittest

from product.reference import provenance
from product.reference.archive import BOUND, DATA, identity, inventory, lines, recorded_cases
from product.reference.capture.population import case_ids, collect
from product.reference.capture.replay import SOLVED
from product.reference.raw.links import check_links
from product.reference.provenance.parser_controls import parser_inputs
from product.reference.capture.population import replay_control
from unittest.mock import Mock
from product.reference.raw.sources import verify_sources
from product.reference.translator import models, typed_only


def check_entries(items, delta):
    for key, change in delta.items():
        if not change or items[key]["origin"] not in BOUND:
            raise ValueError(f"invalid difference {key}")
    for key, item in items.items():
        if item.get("typed") == SOLVED and item["origin"] in BOUND:
            if delta.get(key, {}).get("outcome") != [item["outcome"], SOLVED]:
                raise ValueError(f"lost typed publication {key}")
    # J7's two pressure-source publications (j7_rf_census.rs, PUBLISHED).
    published = {"invented:j7-census:RF-SKEW-T-PIN-OFF-345-r1e-08",
                 "invented:j7-census:RF-SKEW-T-PIN-OFF-345-r1e-12"}
    observed = {items[k]["request"]["model"]["project"]["id"] for k, change in delta.items()
                if "rows" in change and "values" in change and items[k].get("group") == "G1"}
    if not published <= observed:
        raise ValueError(f"missing J7 differences: {published - observed}")


def check_item(item, calls):
    key = item["id"]
    if identity(item["request"]) != key or not calls:
        raise ValueError(f"unmatched input {key}")
    names = {p for c in calls for p in c["packages"]}
    if any(not c["packages"] and not c.get("excluded") for c in calls):
        raise ValueError(f"unaccounted call {key}")
    if sorted(names) != item["packages"]:
        raise ValueError(f"wrong source packages for {key}")
    origin, outcome = item["origin"], item["outcome"]
    if not names:
        if (origin, item.get("reason"), outcome) != ("outside", "no carried package", "see original calls"):
            raise ValueError(f"wrong disposition for {key}")
        return None
    if origin not in BOUND | {"G4", "none"} or (
            ("pressure_contract" in item["request"]["model"]) == (origin == "none")):
        raise ValueError(f"wrong pressure declaration {key}")
    if outcome == SOLVED:
        if origin != item.get("group"):
            raise ValueError(f"wrong group {key}")
        reason = {"none": "no pressure declaration", "G4": "from undeclared model"}.get(origin)
    else:
        if "group" in item:
            raise ValueError(f"refusal grouped {key}")
        if outcome == "unrepresentable":
            reason = "typed only"
        elif item["dense"] == SOLVED:
            reason = "dense only"
        elif outcome == "refused":
            reason = "runner refusal"
        else:
            reason = "undeclared control" if origin == "none" else "declared control"
    if item.get("reason") != reason:
        raise ValueError(f"missing or wrong reason {key}")
    if reason == "typed only":
        tag = typed_only.validate(item, calls)
        if not tag or item["replay"] != {c["mode"]: c["outcome"] for c in calls}:
            raise ValueError(f"altered typed replay {key}")
        return tag


def check_case(record, remaining):
    key = record["request"]
    if (key, record["case"]) not in remaining:
        raise ValueError(f"unexpected or duplicate case {key}")
    item = remaining.pop((key, record["case"]))
    if (record["packages"] != item["packages"] or record["group"] != item["group"]
            or record["solved"] is not True or not record["path"] or not record["values"]
            or not record["rcond"] >= 0):
        raise ValueError(f"incomplete case {key}")


class Baseline(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.items = {}
        for item in inventory():
            if item["id"] in cls.items:
                raise ValueError(f"duplicate request {item['id']}")
            cls.items[item["id"]] = item
        cls.calls = defaultdict(list)
        for call in lines(DATA / "calls.jsonl.gz"):
            cls.calls[call["request"]].append(call)

    def test_incidental_reader_cannot_hide_a_carried_request(self):
        key = "4311a05dd93bee4258cc81e43de3db0f5cf5199ea6011fddc5115213653da69c"
        item = self.items[key]
        self.assertEqual(item["packages"], ["t3_r1"])
        observed = self.calls[key]
        extra = [c for c in observed if not c["packages"]]
        self.assertEqual({c["mode"] for c in extra}, {"SparseInteractive", "DenseScrutiny"})
        self.assertTrue(all(c["excluded"].startswith("Reader-only") for c in extra))
        for order in (observed, reversed(observed)):
            rebuilt, calls = collect(dict(c, request=item["request"]) for c in order)
            self.assertEqual(rebuilt[key]["packages"], ["t3_r1"])
            self.assertEqual(len(calls), len(observed))
        with self.assertRaisesRegex(ValueError, "Unresolved solve source"):
            collect([dict(extra[0], request={"model": {"project": {"id": "unknown"}}})])

    def test_provenance(self):
        provenance.validate()

    def test_attempts_and_frozen_sources(self):
        self.assertEqual(self.calls.keys() - {None}, self.items.keys())
        inputs = {i: v["request"] for i, v in self.items.items()}
        for row in lines(DATA / "inputs.jsonl.gz"):
            self.assertEqual(identity(row["input"]), row["id"])
            self.assertNotIn(row["id"], inputs)
            inputs[row["id"]] = row["input"]
        used = set(self.items)
        attempts = []
        for key, calls in self.calls.items():
            for call in calls:
                used.add(call["input"])
                self.assertTrue(call["site"] and call["mode"])
                if key is None:
                    self.assertTrue(call["outcome"]["error"])
                attempts.append(dict(call, request=inputs.get(key), input=inputs[call["input"]]))
        self.assertEqual(used, inputs.keys())
        frozen, = lines(DATA / "sources.jsonl.gz")
        verify_sources(attempts, frozen)

    def test_exhaustive_partition(self):
        tags, remaining = [], {}
        for key, item in self.items.items():
            tag = check_item(item, self.calls[key])
            if tag:
                tags.append(tag)
            if item.get("group") in BOUND:
                cases = case_ids(item["request"])
                self.assertTrue(cases and len(cases) == len(set(cases)), key)
                for case in cases:
                    remaining[key, case] = item
        typed_only.check_population(tags)
        self.assertTrue(remaining)
        for case in recorded_cases():
            check_case(case, remaining)
        self.assertFalse(remaining, list(remaining)[:3])
        models.check(self.items.values(), models.generated(self.items.values()))

    def test_original_refusals_have_no_typed_request(self):
        links = json.loads((DATA / "refusal-links.json").read_bytes())
        check_links(links)
        a, b, *_ = links
        reduced = links.copy()
        del reduced[a]
        swapped = dict(links)
        swapped[a], swapped[b] = swapped[b], swapped[a]
        for wrong in (reduced, swapped):
            with self.assertRaisesRegex(ValueError, "mispaired"):
                check_links(wrong)

    def test_two_entries(self):
        differences = json.loads((DATA / "entries.json").read_bytes())
        check_entries(self.items, differences)
        for key in differences:
            reduced = differences.copy()
            del reduced[key]
            with self.assertRaises(ValueError):
                check_entries(self.items, reduced)

    def test_missing_reason_changed_outcome_extra_case_and_caller(self):
        item = next(row for row in self.items.values() if row.get("reason") == "runner refusal")
        key = item["id"]
        for broken in (dict(item, reason=None), dict(item, outcome=SOLVED)):
            with self.assertRaises(ValueError):
                check_item(broken, self.calls[key])
        with self.assertRaises(ValueError):
            check_item(item, [])
        with self.assertRaises(ValueError):
            check_case({"request": key, "case": "invented"}, {})

    def test_preparse_controls_outside_the_package_counts(self):
        raw = self.calls[None]
        b7b = [(c["input"], c["mode"]) for c in raw if not c["packages"] and c["site"] == "src/b7b_admission_tests.rs:23"]
        expected = [(identity(record), mode) for record in parser_inputs()
                    for mode in ("DenseScrutiny", "SparseInteractive")]
        self.assertEqual(sorted(b7b), sorted(expected))
        bad_model = identity({"model": {"nodes": "not a list"}, "materials": []})
        self.assertEqual([c["input"] for c in raw if c["site"] == "tests/model_checks_runtime.rs:195"],
                         [bad_model])

    def test_replay_cannot_supply_its_own_original(self):
        count = 0
        for key, item in self.items.items():
            if item.get("reason") != "typed only":
                continue
            calls = self.calls[key]
            for call in calls:
                count += 1
                original = call["outcome"]
                self.assertEqual(original["published_rows"], 0)
                # Perturb a field other than code/message. The recorded
                # diagnostic and the original caller remain independent.
                changed = deepcopy(item)
                diag = changed["replay"][call["mode"]]["diagnostics"][0]
                diag["affected_refs"] = ["wrong input"]
                with self.assertRaises(ValueError):
                    check_item(changed, calls)
                runner = Mock()
                runner.typed.return_value = {"status": {"mechanics": original["mechanics"]},
                                             "results": [], "diagnostics": changed["replay"][call["mode"]]["diagnostics"]}
                with self.assertRaisesRegex(ValueError, "changed refusal"):
                    replay_control(runner, item)
                extra = deepcopy(calls)
                extra[0]["outcome"]["published_rows"] = 1
                with self.assertRaises(ValueError):
                    check_item(item, extra)
        self.assertEqual(count, 12)

    def test_wrong_typed_mode_solve_and_refusal(self):
        for key, item in self.items.items():
            if item.get("reason") != "typed only":
                continue
            for field, value in (("mode", "unknown"), ("entry", "value"),
                                 ("outcome", {"mechanics": SOLVED, "blocking": []})):
                calls = deepcopy(self.calls[key])
                calls[0][field] = value
                with self.assertRaises(ValueError):
                    check_item(item, calls)
