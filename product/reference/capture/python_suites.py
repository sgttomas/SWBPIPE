"""Run the Python tests that solve reference models at a47e75ffc9."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile


# The RT-A4 tests use the preview binary. Hanger sizing invokes the solver
# through size-hangers. The other tests use the runner's solve command.
PYTHON_SUITES = (
    "tests/test_friction_one_way_normal_reader.py",
    "tests/test_hanger_sizing_evidence.py",
    "tests/test_hydrostatic_test_readers.py",
    "tests/test_rt_a3_nonlinear_reader.py",
    "tests/test_rt_a4_exact_constant_effort_seam.py",
    "tests/test_rt_a4_pf_reader_tampers.py",
    "tests/test_w15_component_body_readers.py",
    "tests/test_reference_system_fixture.py",
    "tests/test_reference_system_full.py",
)


def run_python(checkout: Path, logs: Path) -> None:
    """Use the instrumented runners and let tests/conftest.py build the helpers."""
    binaries = checkout.resolve() / "core/runner/headless/target/release"
    logs.mkdir(parents=True, exist_ok=True)
    env = {
        k: v for k, v in os.environ.items()
        if not k.startswith(("OPENPIPESTRESS_", "PYTEST_"))
    }
    env.update(
        PYTHONPATH=str(Path(__file__).resolve().parent),
        PYTEST_DISABLE_PLUGIN_AUTOLOAD="1",
        OPENPIPESTRESS_RUNNER_BIN=str((binaries / "openpipestress-runner").resolve(strict=True)),
        OPENPIPESTRESS_PREVIEW_RUNNER_BIN=str((binaries / "headless_preview_runner").resolve(strict=True)),
        SWB_CAPTURE=str(logs.resolve()),
    )
    # Isolate imports from the working tree and discard the large runner replies.
    with tempfile.TemporaryDirectory() as scratch:
        subprocess.run(
            [sys.executable, "-m", "pytest", "-p", "python_suites",
             "--basetemp", f"{scratch}/pytest", *PYTHON_SUITES],
            cwd=checkout, env=env, check=True,
        )


def pytest_runtest_logstart(nodeid):
    # Fixture setup itself runs solves, before pytest's call phase.
    os.environ["SWB_PYTHON_TEST"] = nodeid


def pytest_runtest_logreport(report):
    if report.skipped:
        import pytest
        pytest.exit(f"Capture skipped {report.nodeid}: {report.longrepr}", returncode=1)
