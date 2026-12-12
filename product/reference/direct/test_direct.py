"""DEL-02-02 VER-015. Compare with the source tree, including unexercised cases."""

from collections import Counter
import csv
from dataclasses import replace
import json
from pathlib import Path
import re
import subprocess
import unittest

if __package__:
    from . import inventory as direct
else:
    import inventory as direct


BASE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
RF = "validation/benchmarks/numerical_robustness"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=direct.REFERENCE, text=True)


def original(path):
    return git("show", f"{BASE}:{path}")


def verify(rows, pristine):
    """Compare the entire inventory, including duplicate, extra and changed entries."""
    actual, expected = Counter(rows), Counter(pristine)
    if expected != actual:
        missing = next(iter(expected - actual), None)
        unexpected = next(iter(actual - expected), None)
        raise ValueError(f"missing {missing}, unexpected {unexpected}")


class DirectInputs(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        files = git("ls-tree", "--full-tree", "-r", "--name-only", BASE, "--", f"{RF}/cases")
        cls.paths = [path for path in files.splitlines() if Path(path).match("rf_*.jsonl")]
        cls.pristine = [
            *direct.robustness(original, cls.paths),
            *direct.benchmarks(original, "mechanics"),
            *direct.benchmarks(original, "nonlinear"),
            *direct.matrices(original),
            *direct.vectors(original),
        ]
        cls.rows = list(direct.inventory(direct.REFERENCE))
        cls.rf = [r for r in cls.rows if r.source.startswith(RF + "/")]

    def test_only_direct_sources(self):
        root = Path(git("rev-parse", "--show-toplevel").strip())
        with (root / "execution/_Decomposition/ReferenceClassification.csv").open() as stream:
            carried = {row["Location"] for row in csv.DictReader(stream)
                       if row["CON02"].startswith("carries")
                       and row["CON01"].lower().startswith("direct")}
        self.assertEqual(len(carried), 5)
        self.assertEqual({"/".join(r.source.split("/")[:3]) for r in self.rows}, carried)
        verify(self.rows, self.pristine)

    def test_r1_population_against_files_rs(self):
        # Enumerate the original files without the inventory reader or parity selectors.
        self.assertEqual(len(self.paths), 10)
        totals = {}
        index = {r.name: r for r in self.rf}
        self.assertEqual(len(index), len(self.rf))
        for path in self.paths:
            frozen = original(path)
            self.assertEqual((direct.REFERENCE / path).read_text(), frozen, path)
            cases = list(map(json.loads, frozen.splitlines()))
            family = cases[0]["family"]
            totals[family] = (len(cases), sum(len(c["rows"]) for c in cases),
                              sum(len(c["controls"]) for c in cases))
            for number, case in enumerate(cases, 1):
                name = case["id"]
                row = index.pop(name)
                self.assertEqual((row.source, row.selector), (path, str(number)), name)
                self.assertEqual(row.entry, "solve_sparse_structural", name)
                self.assertEqual(row.k4src_sha256, case["k4src_sha256"], name)
                self.assertEqual(bool(row.model_sha256), case["model"] is None, name)
                self.assertEqual(row.expected == "R1 refusal", case["refuse"], name)
                self.assertEqual(bool(row.directional_springs), case["needs_directional_spring"], name)
                if case["needs_directional_spring"]:
                    keys = [s[0] for s in case["model"]["springs"] if s[4] is None]
                    self.assertEqual(list(row.directional_springs), keys, name)
                    self.assertIn(direct.DIRECTIONAL, row.obstacles)
                    self.assertFalse(row.parity_only)
                    self.assertEqual(row.criterion, "CON-02")
                    self.assertIn("R1 rows", row.expected)
        self.assertFalse(index)
        rust = original(f"{RF}/tests/files.rs")
        expected = re.findall(r'\("(RF-\w+)", \((\d+), (\d+), (\d+)\)\)', rust)
        self.assertEqual(totals, {k: tuple(map(int, counts)) for k, *counts in expected})
        self.assertEqual(len(self.rf), 213)
        self.assertEqual(sum(not r.model_sha256 for r in self.rf), 201)
        self.assertEqual(sum(bool(r.directional_springs) for r in self.rf), 22)
        self.assertEqual(sum(r.expected == "R1 refusal" for r in self.rf), 8)
        self.assertIn("a directional spring has no binary64 form", original(f"{RF}/src/parity.rs"))

    def test_generated_hashes_and_parity_are_disjoint(self):
        generated = {(r.model_sha256, r.k4src_sha256, r.name) for r in self.rf if r.model_sha256}
        hashes = original(f"{RF}/cases/large_models.sha256")
        self.assertCountEqual(generated, [tuple(line.split()) for line in hashes.splitlines()])
        self.assertEqual(len(generated), 12)
        parity = {r.name for r in self.rf if r.parity_only}
        self.assertFalse(parity.intersection(name for _, _, name in generated))
        self.assertEqual(sum(name.startswith("RF-LARGE-") for name in parity), 12)
        self.assertEqual(sum(name.startswith("RF-MECH-") for name in parity), 6)
        self.assertEqual(len(parity), 18)
        self.assertIn("binary64 values are not compared with R1", original(f"{RF}/src/parity.rs"))
        tests = original(f"{RF}/tests/parity.rs")
        self.assertIn('load_family("RF-LARGE").iter().filter(|c| !c.is_large())', tests)
        self.assertIn("members.len() <= 100", tests)

    def test_coverage_rejects_false_substitutes(self):
        with self.assertRaises(ValueError):
            verify([r for r in self.rows if r not in self.rf or r.parity_only], self.pristine)
        spring = next(r for r in self.rf if r.directional_springs)
        generated = next(r for r in self.rf if r.model_sha256)
        for row, change in (
            (spring, {"source": "validation/references/t3_r1/REFERENCES/references.json"}),
            (spring, {"directional_springs": spring.directional_springs[1:]}),
            (spring, {"obstacles": (), "criterion": "adapter refusal"}),
            (generated, {"model_sha256": generated.k4src_sha256}),
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                verify([replace(r, **change) if r == row else r for r in self.rows], self.pristine)

    def test_direct_builders_and_hand_calculations(self):
        uncovered = []
        mapped = 0
        for suite, count in (("mechanics", 24), ("nonlinear", 28)):
            path = f"validation/benchmarks/{suite}/src/lib.rs"
            source = original(path)
            rows = [r for r in self.rows if r.source == path]
            self.assertEqual(len(rows), count)
            self.assertCountEqual([r.name for r in rows], re.findall(r'fixture_id: "([^"]+)"', source))
            for row in rows:
                note = (direct.REFERENCE / row.expected).read_text()
                self.assertIn(row.name, note)
                if row.name == "NL-ASSEMBLED-MULTI-DOF-MULTI-SUPPORT-OBS-ORIGINAL":
                    self.assertIn("observation only", row.obstacles[0])
                    self.assertIn("expected_final_states", row.criterion)
                    self.assertIn("## Expected Values", note)
                if row.name == "MECH-PORTAL-SWAY-ORIGINAL":
                    self.assertEqual(row.criterion, "repeatability only")
                if row.name.startswith("MECH-TP-PHYS-"):
                    body = source.split(f"fn {row.selector}(")[1].split("\n}")[0]
                    fields = re.findall(r'name: "([^"]+)"', body)
                    self.assertCountEqual(fields, [q for q, _ in row.hand_sections])
                    mapped += len(fields)
                    for q, heading in row.hand_sections:
                        if heading == "uncovered":
                            uncovered.append((row.name, q))
                        else:
                            self.assertIn("## " + heading, note.splitlines(), (row.name, q))
        shared = [r for r in self.rows if r.payload]
        self.assertEqual(sorted(r.name.split("-")[3] for r in shared), ["014", "015"])
        payload, = {r.payload for r in shared}
        self.assertEqual((direct.REFERENCE / payload).read_text(), original(payload))
        self.assertEqual(mapped, 80)
        self.assertEqual(uncovered, [("MECH-TP-PHYS-015-CANONICAL-SOLVE-RESULT-ENVELOPE",
                                      "export_validation_diagnostic_count")])

    def test_curved_element_inputs(self):
        rows = [r for r in self.rows if r.source.startswith("validation/references/t4_i")]
        for path in {r.source for r in rows}:
            self.assertEqual((direct.REFERENCE / path).read_text(), original(path), path)
        matrices = [r for r in rows if r.entry == direct.MATRIX]
        self.assertEqual(len(matrices), 49 + 20 + 8 + 2 + 8)
        self.assertEqual(sum(len(r.translations_m) for r in matrices if r.expected == "K_global"),
                         242 + 40)
        self.assertEqual(sum("P4d" in r.criterion for r in matrices), 85)
        self.assertEqual(sum("P2" in r.criterion for r in matrices), 49)
        # K2 repeats K1's physical target. Its mutated chord only tests a guard.
        root = "validation/references/t4_i6"
        files = json.loads(original(f"{root}/u1_reference_cases.json"))
        repair = json.loads(original(f"{root}/round_01/u1_reference_cases_r01.json"))
        k1 = {r["model"]: r["u_int"] for r in files["m31b_kill_and_mutant"]}
        for case in repair["k2_kernel_kill"]:
            self.assertEqual(case["u_int"], k1[case["base_model"]])
        witnesses = [r for r in rows if "u_int" in r.expected]
        self.assertEqual(len(witnesses), 19 + 32 + 7 + 2 + 4 + 20)
        vectors = [r for r in rows if r.entry == direct.VECTOR]
        self.assertEqual(len(vectors), 79)
        self.assertEqual(sum("1e-13" in r.criterion for r in vectors), 18)
        self.assertEqual(sum("1e-12" in r.criterion for r in vectors), 61)
        self.assertEqual(sum(r.criterion == direct.FALLBACK for r in vectors), 18)


if __name__ == "__main__":
    unittest.main()
