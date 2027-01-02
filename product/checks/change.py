"""Run selected gate trials, regressions and external readers on both routes."""
from __future__ import annotations

import argparse
from concurrent.futures import Future, ThreadPoolExecutor
from dataclasses import asdict, replace
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from time import monotonic
import venv

from . import changeset, departures, gate_trials, generation, native_readers, rust_inputs, selection, structure, verdict, workspace


NUMERICAL = selection.NUMERICAL
NUMERICAL_PARTS = ("MOD-01", "MOD-02", "MOD-03", "MOD-04", "MOD-05", "MOD-06", "MOD-07",
                   "MOD-08", "MOD-13", "MOD-14", "MOD-18")


def populated_solver(root, parts, tracked) -> set[str]:
    populated = set()
    for name in ("MOD-03", "MOD-07"):
        part = parts[name]
        entry = f"product/{part.path}/src/lib.rs"
        if not part.planned or (entry in tracked and (root / entry).stat().st_size):
            populated.add(name)
    return populated


def require_numerical_reader(parts, checks, *, populated, separate=()) -> bool:
    """Validate the comparison and report whether it includes the application file round trip."""
    reader = next((c for c in checks if c.id == NUMERICAL), None)
    if reader is None:
        if populated or separate:
            raise ValueError("missing numerical comparison declaration")
        return False
    if (reader.declaration != "product/runner/swbpipe-checks.json" or reader.output or reader.requirements
            or reader.argv != ("python3", "-B", "-m", "product.runner.verification.numerical")):
        raise ValueError("invalid numerical comparison command")
    if "execution/_Decomposition/ReferenceClassification.csv" not in reader.inputs:
        raise ValueError("missing numerical comparison inputs for the reference classification")
    required = {"product/runner/**", "product/reference/**", "product/Cargo.toml", "product/Cargo.lock", "fixtures/**",
                "tools/software_workflow/numerical_outputs.py"}
    required.update(f"product/{parts[name].path}/**" for name in NUMERICAL_PARTS
                    if name in populated or not parts[name].planned)
    reopens = not parts["MOD-14"].planned and not parts["MOD-19"].planned
    if reopens:
        # Why: The store writes the file, but the native session reopens it and starts the new solve.
        required.add(f"product/{parts['MOD-19'].path}/**")
    required.update(f"{path}/**" for path in separate)
    if missing := required.difference(reader.inputs):
        raise ValueError(f"missing numerical comparison inputs: {sorted(missing)}")
    return reopens


def arguments(parser: argparse.ArgumentParser):
    parser.add_argument("--event", default="local")
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD")


def layout(root):
    record = structure.source(root)
    parts, locations = structure.parse(record)
    live = {key: row for key, row in departures.parse(record).items() if row.state == "live"}
    return parts, locations, live


def _rows(record):
    section = record.split("## 13. ", 1)[1].split("## 14. ", 1)[0]
    return [line for line in section.splitlines() if line.startswith("|")]


def same_tables(root: Path, base) -> bool:
    """Whether this change leaves every table row of the structure record's section 13 as it was."""
    if not base:
        return False
    try:
        old, new = structure.source(root, base), structure.source(root)
        # Why: The parsers leave out the external engine's row and the columns that only the policy check reads.
        return (_rows(old) == _rows(new) and structure.parse(old) == structure.parse(new)
                and departures.parse(old) == departures.parse(new))
    except (ValueError, IndexError, KeyError, OSError, subprocess.CalledProcessError):
        return False


def plan(root: Path, args, native, window, *, candidate=None) -> selection.Plan:
    base, paths = candidate or selection.candidate(root, args.event, args.base, args.head)
    checks, tracked = selection.inventory(root, base, paths)
    return plan_from_inventory(root, native, window, paths, checks, tracked, base=base)


def plan_from_inventory(root, native, window, paths, checks, tracked, *, base=None) -> selection.Plan:
    graph = workspace.combined(native, window)
    parts, locations, live = layout(root)
    separate = {row.unit for row in live.values() if row.operation == "separate" and row.caller in NUMERICAL_PARTS}
    reopens = require_numerical_reader(parts, checks, populated=populated_solver(root, parts, tracked), separate=separate)
    prose = bool(paths) and structure.RECORD in paths and same_tables(root, base)
    from tools.software_workflow.hosted_ci import document_roots

    documents = document_roots(root, "HEAD") if any("/" not in path for path in paths or ()) else frozenset()
    selected = selection.select(graph, checks, tracked, paths, locations=locations, same_tables=prose, documents=documents)
    inputs = {}
    if paths and not selected.fallback:
        readers = native_readers.readers(root, native, tracked, paths, parts, live, selected.units, inputs)
        if readers is None:
            selected = selection.Plan(set(graph), tuple(checks), True, tuple(sorted(paths)))
        else:
            selected = replace(selected, units=selected.units | readers)
    selection.explain(graph, paths, checks, selected, inputs)
    selection.report(selected, checks, numerical_reopens=reopens)
    return selected


def interpreter(root: Path, requirements: str, directory: Path) -> str:
    """Install only a selected reader's dependencies, outside the checkout."""
    venv.EnvBuilder(with_pip=True).create(directory)
    python = directory / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
    subprocess.run([str(python), "-m", "pip", "install", "-r", requirements], cwd=root, check=True)
    return str(python)


def external(root: Path, selected: selection.Plan, *, trials=False) -> None:
    checks = selected.checks
    if selected.regressions and not selected.workspace_target:
        command = [sys.executable, "tools/ci/repository_checks.py", "--regressions"]
        print("Checking repository regressions", flush=True)
        if checks and not any(check.id == NUMERICAL for check in checks):
            # Why: The full regression suite and the ordered readers otherwise consume the hosted budget in series.
            with verdict.libraries(None), ThreadPoolExecutor(max_workers=1) as worker:
                regressions = worker.submit(verdict.run, command, root, "pytest")
                try:
                    declared(root, checks, regressions)
                except Exception as error:
                    if not regressions.done():
                        print(f"Reader failed. Waiting for repository regressions.\n{error}", file=sys.stderr, flush=True)
                    other = regressions.exception()
                    if other is not None and other is not error:
                        raise ValueError(f"{error}\n{other}") from error
                    raise
                regressions.result()
            checks = ()
        else:
            verdict.run(command, root, "pytest")
    elif trials:
        gate_trials.drill(root)
    focused = ([selected.workspace_target] if selected.workspace_target else []) + list(selected.register_targets)
    if focused:
        verdict.run([sys.executable, "-m", "pytest", "-q", *focused], root, "pytest")
    if checks:
        declared(root, checks)


def declared(root: Path, checks: tuple[selection.Check, ...], regressions: Future | None = None) -> None:
    """Run the declarations in order, retaining the private interpreter for each requirements file."""
    with tempfile.TemporaryDirectory() as temp:
        # Why: One reader at a time may use the shared folder. The regressions can run alongside the readers.
        with verdict.libraries(Path(temp) / "libraries" if regressions is None else None):
            _declared(root, checks, regressions, Path(temp))


def _declared(root, checks, regressions, temp):
    environments = {}
    for check in checks:
        if regressions is not None and regressions.done():
            regressions.result()
        started = monotonic()
        print(f"Checking {check.id} from {check.declaration}", flush=True)
        argv = list(check.argv)
        if requirements := check.requirements:
            if requirements not in environments:
                directory = temp / str(len(environments))
                environments[requirements] = interpreter(root, requirements, directory)
                if regressions is not None and regressions.done():
                    regressions.result()
            argv[0] = environments[requirements]
        if check.output:
            generation.compare(root, tuple(argv), check.output, inputs=check.inputs)
            print(f"Matched {check.output}", flush=True)
        else:
            verdict.run(argv, root, "external")
        print(f"Reader {check.id} finished in {monotonic() - started:.2f}s", flush=True)


def partition(selected: selection.Plan, group, event, base, head, *, part=None):
    """Assign the selected numerical comparison to its own job. Local runs include both groups."""
    if part and group != "numerical":
        raise ValueError("A hosted numerical part requires the numerical group")
    checks = []
    for check in selected.checks:
        numerical = check.id == NUMERICAL
        if group != "all" and numerical != (group == "numerical"):
            continue
        if numerical:
            if not base or not head:
                raise ValueError("numerical comparison requires both revisions")
            revisions = ("--event", event, "--base", base, "--head", head)
            if part:
                revisions += ("--part", part)
            check = replace(check, argv=check.argv + revisions)
        checks.append(check)
    if group == "numerical":
        return selection.Plan(set(), tuple(checks), False, ())
    return replace(selected, checks=tuple(checks))


def reader_job(check):
    """Balance the selected declarations without making the job list a selection rule."""
    if check.id == "extensions.window-panels":
        return "panels"
    if check.declaration.startswith("product/reference/"):
        return "reference"
    if check.id in ("real-window", "presentation") or check.declaration.startswith("product/window/"):
        return "window"
    return "native"


def split_readers(ordinary, trials):
    from tools.software_workflow.reader_outputs import PARTS

    groups = {part: [] for part in PARTS if part != "checks"}
    for check in ordinary.checks:
        groups[reader_job(check)].append(check)
    jobs = {part: (selection.Plan(set(), tuple(checks), False, ()), False)
            for part, checks in groups.items()}
    jobs["checks"] = (replace(ordinary, checks=()), trials)
    # Why: Agreement on the work assigned to all jobs catches inconsistent selections between runners.
    record = {part: {**asdict(plan), "units": sorted(plan.units), "trials": required}
              for part, (plan, required) in jobs.items()}
    digest = sha256(json.dumps(record, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    return jobs, digest


def main():
    from tools.software_workflow import numerical_outputs, reader_outputs

    parser = argparse.ArgumentParser(description=__doc__)
    arguments(parser)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--external", action="store_true")
    mode.add_argument("--plan", action="store_true")
    parser.add_argument("--group", choices=("all", "readers", "numerical"), default="all")
    parts = parser.add_mutually_exclusive_group()
    parts.add_argument("--numerical-part", choices=numerical_outputs.PARTS)
    parts.add_argument("--reader-part", choices=reader_outputs.PARTS)
    args = parser.parse_args()
    if args.plan and (args.group != "all" or args.reader_part or args.numerical_part):
        parser.error("--plan cannot be combined with --group, --reader-part or --numerical-part")
    if args.reader_part and args.group != "readers":
        parser.error("--reader-part requires --group readers")
    destination = os.environ.pop("GITHUB_OUTPUT", None) if args.plan else None
    if args.plan and not destination:
        raise ValueError("Hosted reader plan requires GITHUB_OUTPUT")
    root = Path(__file__).resolve().parents[2]
    event = None if args.event == "local" and not args.base else args.event
    raw_base = args.base
    if (args.reader_part or args.plan) and event in ("pull_request", "merge_group"):
        args.base = changeset.commit(root, args.base)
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
    base, paths = candidate
    if event is None and (args.reader_part or args.plan or
                          (args.group != "readers" and any(c.id == NUMERICAL for c in selected.checks))):
        base = changeset.commit(root, head + "^1")
    if args.plan:
        if args.event != os.environ.get("GITHUB_EVENT_NAME") or raw_base != os.environ.get("BASE_SHA", ""):
            raise ValueError("Hosted reader plan event or comparison differs from the job")
        required = gate_trials.selected(paths) or bool(selected.fallback)
        ordinary = partition(selected, "readers", args.event, base, head)
        jobs, digest = split_readers(ordinary, required)
        active = tuple(part for part in reader_outputs.DECLARATION_PARTS if jobs[part][0].checks)
        numerical = any(check.id == NUMERICAL for check in selected.checks)
        target = args.base if event in ("pull_request", "merge_group") else base
        outputs = reader_outputs.plan_outputs(os.environ, base, head, digest, numerical=numerical,
                                              active=active, target=target)
        print(f"Reader plan: declarations={outputs['declarations']}, numerical={outputs['numerical']}, digest={digest}",
              flush=True)
        reader_outputs.publish_plan(destination, outputs)
        return
    required = args.group != "numerical" and (gate_trials.selected(paths) or bool(selected.fallback))
    assigned = partition(selected, args.group, args.event, base, head, part=args.numerical_part)
    active = None
    if args.reader_part:
        jobs, digest = split_readers(assigned, required)
        active = tuple(part for part in reader_outputs.DECLARATION_PARTS if jobs[part][0].checks)
        assigned, required = jobs[args.reader_part]
        print(f"Reader job {args.reader_part} for {base} to {head}, selection {digest}")
    print(f"Assigned to {args.group}:", *(c.id for c in assigned.checks))
    if args.group == "numerical" and not assigned.checks:
        print("No numerical comparison selected for this change")
        if args.numerical_part:
            sides = numerical_outputs.sides(args.numerical_part)
            numerical_outputs.publish(args.numerical_part, base, head, dict.fromkeys(sides, numerical_outputs.UNSELECTED))
    external(root, assigned, trials=required)
    if required:
        print(f"Gate trials passed at {head}")
    if args.reader_part:
        reader_outputs.publish(args.reader_part, base, head, digest,
                               numerical=any(check.id == NUMERICAL for check in selected.checks),
                               target=args.base if event in ("pull_request", "merge_group") else base,
                               active=active)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
