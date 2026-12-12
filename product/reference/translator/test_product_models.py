"""VER-005. Require a translated model for every representable package input."""
from collections import Counter
from copy import deepcopy
import json
import unittest

from ..archive import DATA, encode, inventory
from .__main__ import STALE, by_package
from .weight import FIXTURE, materialize

OUTPUT = DATA.parent / "models/generated"


def check(entries, source):
    # Coverage is read before regeneration and is independent of either tree.
    expected = {(name, row["id"]) for row in source if row.get("reason") != "typed only"
                for name in row["packages"]}
    for name, row in entries:
        key = name, row["id"]
        if key not in expected:
            raise ValueError(f"extra translation {key}")
        expected.remove(key)
    if expected:
        raise ValueError(f"missing translation {sorted(expected)[0]}")


def files(folder):
    for path in sorted(folder.rglob("*")):
        if not path.is_file():
            continue
        if path.suffix != ".jsonl" or not path.stat().st_size:
            raise ValueError(f"unexpected output {path}")
        name = path.relative_to(folder).with_suffix("").as_posix()
        with path.open("rb") as stream:
            for line in stream:
                yield name, json.loads(line)


def compare(entries, expected):
    for name, row in entries:
        if encode(row["input"]) != encode(expected[name].pop(row["id"])):
            raise ValueError(f"changed translation {row['id']}")
    if any(expected.values()):
        raise ValueError("missing translated model")


class ProductModels(unittest.TestCase):
    def test_complete_and_reproducible(self):
        check(files(OUTPUT), inventory())
        compare(files(OUTPUT), by_package())

    def test_edited_reference_system(self):
        name = "fixtures/reference_system"
        fixture, = (row for package, row in files(OUTPUT) if package == name)
        key = fixture["id"]
        expected = by_package()[name]
        for defect in ("removed node", "removed case", "captured load", "source link", "wrong pipes"):
            trial = deepcopy(fixture)
            model = trial["input"]["model"]
            if defect == "removed node":
                model["nodes"].pop()
            elif defect == "removed case":
                model["load_cases"].pop()
            elif defect == "captured load":
                model["load_cases"][0]["primitive_loads"].append({"id": "load:self-weight:"})
            elif defect == "source link":
                model["load_cases"][0]["analysis_state"]["load_sources"].append({"source_ref": "stale"})
            else:
                trial["input"]["self_weight"]["requests"][0]["pipe_refs"].pop()
            with self.assertRaisesRegex(ValueError, key):
                compare([(name, trial)], {name: expected.copy()})

    def test_missing_refusal_or_unrepresentable_control(self):
        rows = list(inventory())
        refused = next(r for r in rows if r.get("reason") == "runner refusal")
        with self.assertRaisesRegex(ValueError, refused["id"]):
            check([], [refused])
        typed = next(r for r in rows if r.get("reason") == "typed only")
        with self.assertRaisesRegex(ValueError, typed["id"]):
            check([(typed["packages"][0], typed)], [typed])

    def test_weight_generation(self):
        expected = {r["id"]: r["request"] for r in inventory()
                    if r["request"]["model"]["project"]["id"] == "project:RS"}
        fixture = json.loads((FIXTURE / "reference_system.json").read_bytes())
        authored = json.loads((FIXTURE / "authoring.json").read_bytes())["self_weight"]
        official = json.loads((FIXTURE / "self_weight_capture.json").read_bytes())
        seen = set()
        for package, row in files(OUTPUT):
            key = row["id"]
            if key not in expected:
                continue
            seen.add(key)
            document = row["input"]
            self.assertNotIn(b"load:self-weight:", encode(document))
            self.assertNotIn(b"generated_payload", encode(document))
            self.assertEqual(document["self_weight"]["generate_without"], ["component:RS-R1"] if key == STALE else [])
            original = expected[key]
            cases = original["model"]["load_cases"]
            plans = document["self_weight"]["requests"]
            self.assertEqual([c["id"] for c in cases], [r["case_id"] for r in plans])
            for c,r in zip(cases, plans, strict=True):
                self.assertEqual(r["pipe_refs"], authored["pipe_refs"])
                self.assertEqual(r["gravity"], authored["gravity"])
                self.assertEqual(r["provenance"], c["provenance"])
            if package != "fixtures/reference_system":
                continue
            self.assertEqual(plans, [r["request"] for r in official["cases"]])
            self.assertEqual(len(document["model"]["nodes"]), 27)
            self.assertEqual([n["id"] for n in document["model"]["nodes"]], [n["id"] for n in fixture["nodes"]])
            self.assertEqual([c["id"] for c in cases], authored["cases"])
            for case in cases:
                self.assertEqual(Counter(l["dimension"] for l in case["primitive_loads"]),
                                 {"force_per_length": 21, "force": 4, "moment": 4})
            # Structural stand-in for link tests only. No captured load
            # magnitudes or provenance go into the generated document.
            identifiers = {c["id"]: [v["id"] for v in c["primitive_loads"]] for c in cases}
            def generate(model, r):
                self.assertEqual(model["load_cases"], [])
                return [{"id": key} for key in identifiers[r["case_id"]]]
            for bad in (lambda m, r: generate(m, r)[:-1],
                        lambda m, r: generate(m, r) + generate(m, r)[:1]):
                with self.assertRaisesRegex(ValueError, "weight identities"):
                    materialize(document, bad)
            built = materialize(document, generate)
            for c in built["model"]["load_cases"]:
                self.assertEqual(len(c["primitive_loads"]), 29)
                self.assertEqual(c["analysis_state"]["load_sources"],
                                 [{"source_ref": l["id"], "factor": 1.0} for l in c["primitive_loads"]])
            for mutation in ("case", "duplicate"):
                trial = deepcopy(document)
                case = trial["model"]["load_cases"][0]
                if mutation == "case":
                    case["id"] = "wrong"
                else:
                    case["primitive_loads"] = [{"id": "extra"}]
                with self.assertRaises(ValueError):
                    materialize(trial, generate)
        self.assertEqual(seen, expected.keys())
        self.assertIn(STALE, expected)

    def test_all_shared_consumers(self):
        inputs = {item["id"]: item["packages"] for item in inventory() if len(item["packages"]) > 1}
        observed = {}
        for package, row in files(OUTPUT):
            if row["id"] in inputs:
                observed.setdefault(row["id"], []).append(package)
        self.assertEqual(inputs, {k: sorted(v) for k, v in observed.items()})
        self.assertEqual({i[:10] for i in inputs}, {"9b2832b485", "67dafef538", "f728d2225c"})
