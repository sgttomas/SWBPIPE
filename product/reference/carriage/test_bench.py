"""Check the mixed-file exclusions against a47e75ffc9 without compiling the benchmarks."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

if __package__:
    from . import bench
else:
    import bench


BASE = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
REFERENCE = Path(__file__).resolve().parents[1]


def source(path):
    return subprocess.check_output(["git", "show", f"{BASE}:{path}"])


class BenchmarkCarriage(unittest.TestCase):
    def test_numerical_integrity(self):
        folder = "validation/benchmarks/numerical_integrity"
        original = json.loads(source(folder + "/fixtures.json"))
        banded = original["NP"].pop("B")
        self.assertEqual(len(banded), 10)
        self.assertTrue(all("z_squared_u" in case for case in banded))
        self.assertEqual(original, json.loads((REFERENCE / folder / "fixtures.json").read_bytes()))
        # The carried generator reproduces the remaining bytes and the
        # original engineering and mechanism checks still exercise them.
        subprocess.run([sys.executable, "-B", "test_reference.py"], cwd=REFERENCE / folder, check=True, capture_output=True)

    def test_nonlinear_hand_sources(self):
        folder = "validation/hand_calcs/nonlinear"
        names = subprocess.check_output(
            ["git", "ls-tree", "--full-tree", "-r", "--name-only", BASE, "--", folder],
            text=True,
        ).splitlines()
        self.assertEqual([p for p in names if bench.excluded(p)],
                         [folder + "/convergence_observations.md"])
        notes = [p for p in names if not p.endswith(("/README.md", "/convergence_observations.md"))]
        self.assertEqual(len(notes), 28)
        for path in notes:
            self.assertEqual(source(path), (REFERENCE / path).read_bytes(), path)
        self.assertNotIn("convergence_observations.md", (REFERENCE / folder / "README.md").read_text())

    def test_only_retired_thrust_paragraph_removed(self):
        for name in ("tp_phys_008_thermal_pressure_axial_effects",
                     "tp_phys_009_combined_load_axial_effects"):
            path = f"validation/hand_calcs/mechanics/{name}.md"
            paragraphs = source(path).split(b"\n\n")
            retired = [p for p in paragraphs if b"F = p A_internal" in p]
            self.assertEqual(len(retired), 1)
            paragraphs.remove(retired[0])
            self.assertEqual(b"\n\n".join(paragraphs), (REFERENCE / path).read_bytes())

    def test_openmath_inputs_and_renderings(self):
        root = "validation/witness"
        graph = root + "/fixtures/tp_phys_015_section_property_stress_witness.json"
        witness = json.loads(source(graph))
        self.assertEqual(witness["result_export"]["path"], bench.TRANSPORT)
        paths = {
            graph, bench.TRANSPORT, root + "/README.md",
            root + "/schemas/openmath_calculation_witness.schema.json",
            root + "/tools/__init__.py", root + "/tools/witness_validator.py",
            *witness["generated_artifacts"].values(),
            *(item["path"] for item in witness["content_dictionaries"]),
        }
        self.assertEqual(len(paths), 9)
        for path in paths:
            self.assertIsNone(bench.excluded(path))
            self.assertEqual(source(path), (REFERENCE / path).read_bytes(), path)
        sets = json.loads(source(bench.TRANSPORT))["result_envelope"]["result_sets"]
        self.assertCountEqual((o["result_id"] for o in witness["outputs"]),
                              (v["result_id"] for s in sets for v in s["values"]))


if __name__ == "__main__":
    unittest.main()
