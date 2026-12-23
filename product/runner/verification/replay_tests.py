"""Exercise the original mixed and pressure-free Rust tests in a separate build."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from product.checks import inherited, verdict, workspace
from .expected.population import require


def run(product, unit, target):
    command, = workspace.cargo_tests(product, unit, all_features=False)
    command.extend(["--target-dir", str(target), "--tests"])
    env = verdict.isolate_cargo(dict(os.environ), command)
    env["CARGO_ENCODED_RUSTFLAGS"] += "\x1f--cfg\x1fswbpipe_replay"
    result = subprocess.run(command, cwd=product, env=env, capture_output=True, text=True)
    if result.returncode:
        raise ValueError(result.stdout[-3200:] + result.stderr[-1200:])
    lines = lambda text: [line.strip() for line in text.splitlines() if line.strip()]
    outcome = verdict.cargo_outcome(lines(result.stdout), lines(result.stderr), inherited.admitted(command, product))
    require(outcome.passed > 0, "empty replay test build")
    for harness, test in outcome.excluded:
        print("Inherited exclusion", harness, test)
    print(unit, outcome.passed, "passed on the test build")
    return outcome.passed


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="replay-tests-") as folder:
        total = sum(run(Path.cwd() / "product", unit, Path(folder)) for unit in ("crates/case-solving", "runner"))
    print(json.dumps(dict(passed=total, failed=0, skipped=0)))
