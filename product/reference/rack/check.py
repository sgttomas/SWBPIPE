"""Run the real file and its three physical controls in an optimised application build."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from product.checks import assurance_run, changeset, verdict


ROOT = Path(__file__).resolve().parents[3]
TESTS = {
    "opening_the_committed_file_preserves_every_input",
    "editing_the_opened_rack_preserves_its_geometry_and_identifies_every_weight",
    "mirroring_after_an_up_change_keeps_each_flange_couple_with_its_weight",
    "opening_checks_the_inputs_even_when_counts_match",
    "mechanics::three_cases_and_physical_controls",
}


def count(stdout, stderr):
    def lines(text):
        return [line.strip() for line in text.splitlines() if line.strip()]

    out = lines(stdout)
    result = verdict.cargo_outcome(out, lines(stderr))
    passed = {name for name in TESTS if f"test {name} ... ok" in out}
    if passed != TESTS or result.passed != len(TESTS):
        raise ValueError(f"Expected exactly the rack tests, passed {result.passed}, missing {sorted(TESTS - passed)}")
    return result.passed


def check(product, target):
    command = ["cargo", "test", "--locked", "--release", "--offline", "-p", "swbpipe-app",
               "--features", "native-smoke", "--test", "rack", "--target-dir", str(target)]
    env = verdict.isolate_cargo(dict(os.environ, CARGO_TERM_COLOR="never"), command)
    # Why: Run the full solves in an optimised build while keeping overflow and debug assertions on.
    env["CARGO_ENCODED_RUSTFLAGS"] += "\x1f--cfg\x1fswbpipe_rack"
    result = subprocess.run(command, cwd=product, env=env, text=True, capture_output=True)
    if result.returncode:
        raise ValueError(result.stderr[-2400:] + result.stdout[-3200:])
    return count(result.stdout, result.stderr)


if __name__ == "__main__":
    with TemporaryDirectory(prefix="swbpipe-rack-") as directory:
        work = Path(directory)
        source = assurance_run.export(ROOT, changeset.commit(ROOT, "HEAD"), work / "tree", native_inputs=True)
        total = check(source, work / "target")
    print(json.dumps(dict(passed=total, failed=0, skipped=0)))
