"""A complete Git diff is the only basis for taking the documentation route."""
from pathlib import Path
import subprocess
import sys

import pytest

import documentation_ci
import hosted_ci


EDIT = ":100644 100644 " + "a" * 40 + " " + "b" * 40 + " M\0docs/note.md\0"


@pytest.mark.parametrize("raw", [
    EDIT[:-1], EDIT + "extra", EDIT + EDIT, "\0" + EDIT, EDIT.replace("docs/note.md", ""),
    EDIT.replace(" M\0", " M100\0"), EDIT.replace(":100644", "100644"),
    EDIT.replace("a" * 40, "BAD"), EDIT.replace("b" * 40, "b" * 64),
    EDIT.replace("a" * 40, "0" * 40), EDIT.replace(" M\0", " A\0"),
])
def test_a_malformed_diff_cannot_claim_a_documentation_only_change(monkeypatch, tmp_path, raw):
    monkeypatch.setattr(hosted_ci, "git", lambda *args: raw)
    monkeypatch.setattr(documentation_ci, "git", lambda *args: "a" * 40)
    with pytest.raises(ValueError):
        hosted_ci.changes(tmp_path, "base", "head")
    assert documentation_ci.plan(tmp_path, "pull_request", "base", "head")["mode"] == "product"


@pytest.mark.parametrize("width", [40, 64])
def test_both_sides_of_a_move_are_kept_even_with_newlines(monkeypatch, tmp_path, width):
    old = "product/crates/a/\nnotes.md"
    new = "docs/notes.md"
    empty, blob = "0" * width, "a" * width
    raw = f":100644 000000 {blob} {empty} D\0{old}\0:000000 100644 {empty} {blob} A\0{new}\0"
    monkeypatch.setattr(hosted_ci, "git", lambda *args: raw)
    assert hosted_ci.changes(tmp_path, "base", "head") == {
        old: ("100644", "000000", "D"), new: ("000000", "100644", "A"),
    }


def test_routing_and_safety_load_without_any_selector_or_product_inputs(tmp_path):
    """An isolated checkout contains just the scripts the two entry points need to import."""
    root = Path(__file__).resolve().parents[2]
    for script in ("tools/software_workflow/hosted_ci.py", "tools/software_workflow/documentation_ci.py",
                   "tools/ci/repository_checks.py"):
        target = tmp_path / script
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes((root / script).read_bytes())
    for script in ("tools/software_workflow/documentation_ci.py", "tools/ci/repository_checks.py"):
        subprocess.run([sys.executable, "-E", "-s", script, "--help"], cwd=tmp_path, check=True)
