"""The law tests' GENERATED POINT ATOMS generator (retained-pricing-rules.md §8.53 B1): g5_profile.py's `--point-atoms`
binds the points' atoms beyond the merged trees.

It runs the generator only on trees and a block it writes in a temporary directory, so it reads no priced source and is
not part of the retained drift check (docs/CI_STRATEGY.md). The committed block it once regenerated lived in the
product_physics memory-law tests, which R-1 (pull request 712) removed with the retained route.
"""
import json
from pathlib import Path
import subprocess
import sys

PRICING = Path(__file__).resolve().parents[1]


# ---- the point atoms (§8.53 B1) -------------------------------------------------------------------------------------

def _tree(atoms, assumed=None):
    return {"forms": {"F": {a: 1 for a in atoms} | {"1": 3}}, "assumed": assumed or {a: 8 for a in atoms}, "text_atoms": {}}


def _point_block(tmp_path, merged, points):
    law = tmp_path / "law.rs"
    law.write_text("before\n// ---- BEGIN GENERATED POINT ATOMS\n// ---- END GENERATED POINT ATOMS ----\nafter\n")
    paths = []
    for i, t in enumerate([merged] + points):
        paths.append(tmp_path / f"t{i}.json")
        paths[-1].write_text(json.dumps(t))
    r = subprocess.run([sys.executable, str(PRICING / "base/g5_profile.py"), "--point-atoms", str(paths[0]), str(law),
                        *map(str, paths[1:])], capture_output=True, text=True)
    return r, law.read_text()


def test_the_point_atoms_are_the_points_atoms_beyond_the_merged_trees(tmp_path):
    r, text = _point_block(tmp_path, _tree(["s(String)", "Text(x)"]),
                           [_tree(["s(String)"]), _tree(["s(String)", "s(C3Derived)", "Text(y)"]), _tree(["s(Target)"])])
    assert r.returncode == 0, r.stderr
    assert text.startswith("before\n// ---- BEGIN GENERATED POINT ATOMS (") and text.endswith("// ---- END GENERATED POINT ATOMS ----\nafter\n")
    assert '        "s(C3Derived)",\n        "s(Target)",\n    ];' in text and '"s(String)"' not in text and "Text(" not in text
    assert "(size_of::<crate::combination_plan::Target<'static>>()) as u64, // s(Target)" in text
    assert "pub(crate) const ATOMS: usize = 2;" in text


def test_an_unbound_point_atom_stops(tmp_path):
    r, text = _point_block(tmp_path, _tree([]), [_tree(["s(NoSuchAtom)"])])
    assert r.returncode != 0 and "unbound point atoms: s(NoSuchAtom)" in r.stderr
    assert "const ATOMS" not in text
