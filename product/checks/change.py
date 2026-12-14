"""Run selected gate trials, regressions and external readers on both routes."""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys
import tempfile
import venv

from . import gate_trials, generation, rust_inputs, selection, structure, verdict, workspace


def arguments(parser: argparse.ArgumentParser):
    parser.add_argument("--event", default="local")
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD")


def plan(root: Path, args, native, window, *, candidate=None) -> selection.Plan:
    graph = workspace.combined(native, window)
    base, paths = candidate or selection.candidate(root, args.event, args.base, args.head)
    checks, tracked = selection.inventory(root, base, paths)
    _, locations = structure.read(root)
    selected = selection.select(graph, checks, tracked, paths, locations=locations)
    selection.report(selected, checks)
    return selected


def interpreter(root: Path, requirements: str, directory: Path) -> str:
    """Install only a selected reader's dependencies, outside the checkout."""
    venv.EnvBuilder(with_pip=True).create(directory)
    python = directory / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    subprocess.run([str(python), "-m", "pip", "install", "-r", requirements], cwd=root, check=True)
    return str(python)


def external(root: Path, selected: selection.Plan, *, trials=False) -> None:
    if selected.regressions and not selected.workspace_target:
        verdict.run([sys.executable, "tools/ci/repository_checks.py", "--regressions"], root, "pytest")
        if trials:
            gate_trials.controls(root)
    elif trials:
        gate_trials.drill(root)
    if selected.workspace_target:
        verdict.run([sys.executable, "-m", "pytest", "-q", selected.workspace_target], root, "pytest")
    with tempfile.TemporaryDirectory() as temp:
        environments = {}
        for check in selected.checks:
            print(f"Checking {check.id} from {check.declaration}", flush=True)
            argv = list(check.argv)
            if requirements := check.requirements:
                if requirements not in environments:
                    directory = Path(temp) / str(len(environments))
                    environments[requirements] = interpreter(root, requirements, directory)
                argv[0] = environments[requirements]
            if check.output:
                generation.compare(root, tuple(argv), check.output)
                print(f"Matched {check.output}", flush=True)
            else:
                verdict.run(argv, root, "external")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    arguments(parser)
    parser.add_argument("--external", action="store_true", required=True)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    event = None if args.event == "local" and not args.base else args.event
    head, candidate = gate_trials.comparison(root, event, args.base, args.head)
    product = root / "product"
    with tempfile.TemporaryDirectory() as scratch:
        stage = Path(scratch) / "product"
        workspace.stage_window(product, stage)
        workspace.install_window(stage)
        native = workspace.native_graph(product)
        rust_inputs.sources(product, native)
        window = workspace.window_graph(stage)
        selected = plan(root, args, native, window, candidate=candidate)
    _, paths = candidate
    required = gate_trials.selected(paths) or bool(selected.fallback)
    external(root, selected, trials=required)
    if required:
        print(f"Gate trials passed at {head}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
