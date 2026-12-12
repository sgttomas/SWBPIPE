from pathlib import Path
import shutil
import subprocess
import sys

import pytest

from product.checks import warrants


ROOT = Path(__file__).resolve().parents[2]
REASON = "# Warrant: CON-04: Hold the exact candidate to the selected checks."
WORKFLOW = ".github/workflows/verify.yaml"
ACTION = ".github/actions/build/inner/action.yml"


@pytest.fixture
def hosted(tmp_path):
    workflow = tmp_path / WORKFLOW
    action = tmp_path / ACTION
    workflow.parent.mkdir(parents=True)
    action.parent.mkdir(parents=True)
    workflow.write_text(
        "jobs:\n"
        "  candidate:\n"
        "    steps:\n"
        f"      {REASON}\n"
        "      - name: Check the candidate\n"
        "        run: |\n"
        "          # Warrant: AC-001: This is part of a script.\n"
        "          echo 'run: false'\n"
        "          echo '- uses: ignored'\n"
        "      # Warrant: AC-001: Build each selected unit.\n"
        "      - uses: ./.github/actions/build/inner\n"
    )
    action.write_text(
        "runs:\n"
        "  using: composite\n"
        "  steps:\n"
        "    # Warrant: Defect: Prevent stale artifacts from entering the build.\n"
        "    - run: make clean\n"
        "      shell: bash\n"
    )
    return tmp_path


@pytest.mark.parametrize("ending", ["", "\n"])
def test_final_script_line_cannot_supply_or_duplicate_a_warrant(hosted, ending):
    path = hosted / WORKFLOW
    source = f"jobs:\n  trial:\n    steps:\n      {REASON}\n      - run: |\n          {REASON}{ending}"
    path.write_text(source)
    assert warrants.check(hosted) == 2
    for replacement in ("", REASON + "\n      " + REASON):
        path.write_text(source.replace(REASON, replacement, 1))
        with pytest.raises(ValueError, match="warrant"):
            warrants.check(hosted)


@pytest.mark.parametrize("quote", ['"', "'"])
def test_closing_line_of_a_quoted_scalar_is_not_a_warrant(hosted, quote):
    path = hosted / WORKFLOW
    source = f"jobs:\n  trial:\n    steps:\n      {REASON}\n      - run: {quote}echo start\n      {REASON}{quote}"
    for following, steps in (("", 2), (f"\n      {REASON}\n      - run: echo second\n", 3)):
        path.write_text(source + following)
        assert warrants.check(hosted) == steps
    path.write_text(source + "\n      - run: echo second\n")
    with pytest.raises(ValueError, match="7: missing or invalid warrant"):
        warrants.check(hosted)


def test_real_steps_each_need_their_own_warrant(tmp_path):
    shutil.copytree(ROOT / ".github", tmp_path / ".github")
    count = warrants.check(tmp_path)
    removed = 0
    for location in ("workflows", "actions"):
        for path in (tmp_path / ".github" / location).rglob("*.y*ml"):
            original = path.read_text()
            lines = original.splitlines(keepends=True)
            for index, line in enumerate(lines):
                if line.lstrip().startswith("# Warrant:"):
                    path.write_text("".join(lines[:index] + lines[index + 1:]))
                    with pytest.raises(ValueError, match="missing or invalid warrant"):
                        warrants.check(tmp_path)
                    path.write_text(original)
                    removed += 1
    assert removed == count > 0
    assert warrants.check(tmp_path) == count


@pytest.mark.parametrize("replacement", [
    "",
    "# Warrant:",
    "# Warrant: CON-04:",
    "# Warrant: CON-04: ...",
    "# Warrant: CON-04: Build",
    "# Warrant: CON-04: test test test",
    "# Warrant: CON-04: Run the checks.",
    "# Warrant: CON-04: Ensure that all tests pass.",
    "# Warrant: CON-00: Check the product workspace.",
    "# Warrant: Unknown: Check the product workspace.",
    REASON + " " + REASON,
    REASON + "\n",
    REASON + "\n      # Other comment",
    REASON + "\n      " + REASON,
    " " + REASON,
])
def test_warrant_must_be_explanatory_and_local(hosted, replacement):
    path = hosted / WORKFLOW
    assert warrants.check(hosted) == 3
    path.write_text(path.read_text().replace(REASON, replacement))
    with pytest.raises(ValueError, match="warrant"):
        warrants.check(hosted)


@pytest.mark.parametrize("steps", [
    "[]",
    "[{run: sample}]",
    "\n      - run: false",
    f"\n      {REASON}\n      - name: No operation",
    f"\n      {REASON}\n      - run: sample\n        run: other",
    f"\n      {REASON}\n      - uses: example@v1\n        run: sample",
    f"\n      {REASON}\n      - &step {{run: sample}}\n      - *step",
    f"\n      {REASON}\n      - run: sample\n    steps: []",
])
def test_malformed_or_unaccounted_steps_fail(hosted, steps):
    path = hosted / WORKFLOW
    path.write_text(f"jobs:\n  candidate:\n    steps: {steps}\n")
    with pytest.raises(ValueError, match=WORKFLOW):
        warrants.check(hosted)


def test_action_manifest_is_required_and_unambiguous(hosted):
    path = hosted / ACTION
    second = path.with_suffix(".yaml")
    shutil.copyfile(path, second)
    with pytest.raises(ValueError, match="ambiguous local action"):
        warrants.check(hosted)
    path.unlink()
    assert warrants.check(hosted) == 3
    second.unlink()
    with pytest.raises(ValueError, match="missing local action"):
        warrants.check(hosted)


def test_reusable_job_and_nested_step_both_need_warrants(hosted):
    caller = hosted / ".github/workflows/parent.yml"
    caller.write_text(f"jobs:\n  delegated:\n    {REASON}\n    uses: ./{WORKFLOW}\n")
    assert warrants.check(hosted) == 4
    caller.write_text(caller.read_text().replace(REASON, ""))
    with pytest.raises(ValueError, match="parent.yml"):
        warrants.check(hosted)


def test_aliased_step_cannot_borrow_an_external_annotation(hosted):
    path = hosted / WORKFLOW
    path.write_text(
        "template:\n"
        f"  {REASON}\n"
        "  - &operation {run: sample}\n"
        "jobs:\n  candidate:\n    steps:\n      - *operation\n"
    )
    with pytest.raises(ValueError, match="aliased"):
        warrants.check(hosted)


def test_missing_workflows_do_not_pass(tmp_path):
    with pytest.raises(ValueError, match="no workflows"):
        warrants.check(tmp_path)


def test_cli_reports_action_and_line(hosted):
    def run():
        return subprocess.run([sys.executable, "-B", warrants.__file__], cwd=hosted,
                              capture_output=True, text=True)

    clean = run()
    assert clean.returncode == 0
    assert "3 checked" in clean.stdout
    path = hosted / ACTION
    path.write_text(path.read_text().replace("# Warrant:", "# Unattached:"))
    failure = run()
    assert failure.returncode != 0
    assert f"{ACTION}:5: missing or invalid warrant" in failure.stderr


def test_extra_step_in_actual_action_needs_its_own_adjacent_purpose(tmp_path):
    shutil.copytree(ROOT / ".github", tmp_path / ".github")
    action = tmp_path / ".github/actions/check-safety/action.yml"
    prefix = action.read_text()
    step = "    - shell: bash\n      run: python3 -B -m product.checks.warrants\n"
    line = "    # Warrant: CON-04: Require every hosted command to state the condition it checks.\n"

    def run(extra):
        action.write_text(prefix + extra)
        return subprocess.run([sys.executable, "-B", warrants.__file__], cwd=tmp_path, text=True, capture_output=True)

    count = warrants.check(tmp_path)
    for reason in ("", "    # Warrant:\n", line + "\n", "    # Warrant: CON-04: Run this step.\n"):
        result = run(reason + step)
        assert result.returncode == 1 and "missing or invalid warrant" in result.stderr
    result = run(line + step)
    assert result.returncode == 0 and f"{count + 1} checked" in result.stdout
