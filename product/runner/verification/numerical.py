"""Check the change on two fresh product builds. Keep unmet engineering results visible."""
import argparse
from concurrent.futures import FIRST_COMPLETED, ProcessPoolExecutor, ThreadPoolExecutor, wait
from decimal import Decimal
from fractions import Fraction
import json
import multiprocessing
import os
from pathlib import Path
import tempfile

from product.checks import changeset, result_selection, structure
from product.reference.archive import encode, identity
from tools.software_workflow import numerical_outputs
from . import extraction, numbers, prepare, record_move, recovery, replay, result_reader, straight, worker
from . import engineering, four_kinds
from .expected import annular, generate, live, supplemental
from .expected.__main__ import FAMILIES, run
from .expected.population import freeze, require
from .expected.runtime import Build
from .preservation import assess, observation
from .product_source import ProductBuild

# Why: Fix the expected input identities independently, so an omission on both sides fails.
CENSUS = "8ccc5b50b06dabe07674e61f745a908ff42ef696feb68729b8c2c031e155c8a0"
BUILD_SLOTS = 2


def comparison(root, event, base, head):
    old, new = changeset.revisions(root, event, base, head)
    require(old != new, "need distinct product revisions")
    prior, _ = structure.parse(structure.source(root, old))
    if not prior["MOD-03"].planned:
        return old, new, False

    # Why: The first product build needs a separate local comparison because the base has no solver.
    for name in ("MOD-03", "MOD-07"):
        file = f"product/{prior[name].path}/src/lib.rs"
        require(prior[name].planned and not changeset.git(root, "cat-file", "blob", f"{old}:{file}"),
                f"{name} already has a solver")
    first = prepare.FIRST_PRODUCT
    changeset.git(root, "merge-base", "--is-ancestor", first, new)
    require(first != new and changeset.git(root, "merge-base", first, old).decode().strip() != first,
            "first product build is not part of this change")
    return first, new, True


def observe(tool, head, prepared):
    """One fresh interpreter per build keeps each reader's process state private."""
    os.chdir(tool.root)
    quantities = None
    if head:
        quantities = replay.recorded(ProductBuild(replay.Build(tool.root, tool.bin, False)), live.present_metadata(), jobs=2)
    return run(freeze(), (tool,), FAMILIES, prepared=prepared), quantities


def separate(left, right):
    require(not left.earlier and not right.earlier and left.root != right.root and left.bin != right.bin,
            "two product builds required")
    for command in ("value", "typed", "weight", "units", "openpipestress-runner"):
        require(not (left.bin / command).samefile(right.bin / command), f"shared binary {command}")


def check_publications(before, after):
    """At transfer also compare raw responses, including the repeatability-only portal."""
    require(
        before.get("response_digest") and before["response_digest"] == after.get("response_digest"),
        "changed or missing solve response at transfer",
    )
    original, candidate = (report["details"]["suites"].get("probe_digest") for report in (before, after))
    require(original and original == candidate, "changed or missing raw benchmark at transfer")


def observe_reader(tool, trace, prepared=None):
    os.chdir(tool.root)
    bound = replay.recorded(ProductBuild(replay.Build(tool.root, tool.bin, False)), live.present_metadata(), jobs=2)
    recorded = result_reader.readings(trace, bound["requests"])
    require(recorded["solves"] == bound["requests"], "one reader observation per recorded request required")
    trace.rename(trace.with_name("recorded-reads"))
    with ThreadPoolExecutor(max_workers=2) as pool:
        references = run(freeze(), (tool,), FAMILIES, prepared=prepared, reader_pool=pool)
    independent = result_reader.readings(trace, references["observed_requests"])
    return references, bound, dict(recorded=recorded, independent=independent)


def compile_reader(root, folder, revision, clean):
    source = folder / "reader"
    prepare.export(root, revision, source)
    trace = result_reader.instrument(source)
    profile = prepare.compile_runner(source, folder / "reader-build")
    tool = Build(source, profile, False, revision=(root, revision))
    separate(clean, tool)
    return tool, trace


def compile_pair(compiler, root, folder, old, new):
    """Keep each runner bound to its own revision even when the head finishes first."""
    # Why: Two full sets of compiler jobs can starve the generator on a small machine.
    jobs = None
    if "CARGO_BUILD_JOBS" not in os.environ:
        jobs = max(1, ((os.process_cpu_count() or 1) - 1) // BUILD_SLOTS)
    runners = []
    for label, revision in (("base", old), ("head", new)):
        source = folder / label
        prepare.export(root, revision, source)
        profile = compiler.submit(prepare.compile_runner, source, folder / (label + "-build"), jobs=jobs)
        runners.append((source, profile))
    tools = [
        Build(source, profile.result(), False, revision=(root, revision))
        for (source, profile), revision in zip(runners, (old, new), strict=True)
    ]
    separate(*tools)
    return tools


def completed_builds(compiler, jobs):
    """Only reuse a build slot after checking the completed jobs for failure."""
    pending = {}
    while jobs or pending:
        while jobs and len(pending) < BUILD_SLOTS and not any(job.done() for job in pending):
            role, build, *args = jobs.pop(0)
            pending[compiler.submit(build, *args)] = role
        finished, _ = wait(pending, return_when=FIRST_COMPLETED)
        # Why: A sibling may already have failed when we see the first successful result.
        ready = [(pending.pop(job), job.result()) for job in finished]
        yield from ready


def start_checks(compiler, pool, root, folder, revision, tools, prepared, *,
                 through_worker, read_results, records_move, clean_only=False):
    jobs, checks, used = [], {}, set()
    for tool, needed in zip(tools, through_worker, strict=True):
        role = tool.root.name
        if needed and not clean_only:
            jobs.append((role, worker.compile_app, tool.root, folder / (role + "-app")))
        else:
            recorded = needed or (role == "head" and not records_move)
            checks[role] = pool.submit(observe, tool, recorded, prepared)
    if read_results:
        jobs.append(("reader", compile_reader, root, folder, revision, tools[1]))
    runners = {tool.root.name: tool for tool in tools}
    for role, result in completed_builds(compiler, jobs):
        if role == "reader":
            checks[role] = pool.submit(observe_reader, *result, prepared)
        else:
            worker.check_programs(result, folder / (role + "-app"), used)
            checks[role] = pool.submit(worker.observe, runners[role], result, prepared)
    return checks


def verify_reader(result, after, recorded, census):
    observed, bound, counts = result
    require(all(bound[k] == recorded[k] for k in ("requests", "cases", "values")), "reader population differs")
    check_publications(after, observed)
    assess(after, observed, census, transfer=True)
    annular.reconcile(after["details"]["annular"], observed["details"]["annular"], True)
    supplemental.reconcile(after["details"]["supplemental"], observed["details"]["supplemental"], True)
    return counts


def worker_build(root, revision):
    parts, _ = structure.parse(structure.source(root, revision))
    require(parts["MOD-18"].planned == parts["MOD-19"].planned, "incomplete application transfer")
    return not parts["MOD-18"].planned


def report_value(value):
    """Preserve exact arithmetic and distinguish it from strings, floats and ordinary sequences."""
    if isinstance(value, Fraction):
        return ["fraction", value.numerator, value.denominator]
    if isinstance(value, Decimal):
        require(value.is_finite(), "nonfinite decimal in observation")
        return ["decimal", str(value)]
    if isinstance(value, dict):
        return {encode(report_value(key)).decode(): report_value(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [type(value).__name__, [report_value(item) for item in value]]
    if value is None or type(value) in (str, int, bool, float):
        return value
    raise TypeError(f"Unknown observation type {type(value).__name__}")


def fingerprint(old, new, side, result, census):
    """Bind all reported values and the recorded population to this side of this comparison."""
    report, recorded = result
    observation(report, census)
    require(recorded and all(type(recorded.get(k)) is int and recorded[k] > 0
                             for k in ("requests", "cases", "values")), "missing recorded replay")
    return identity([old, new, side, report_value(report), recorded])


def application(root, folder, old, new, side, census):
    """Repeat one clean runner with the same revision's application on its own machine."""
    base_app, head_app = worker_build(root, old), worker_build(root, new)
    require(not base_app or head_app, "solve process lost at head")
    revision, needed = {"base": (old, base_app), "head": (new, head_app)}[side]
    if not needed:
        return numerical_outputs.NO_WORKER
    source = folder / side
    jobs = None
    if "CARGO_BUILD_JOBS" not in os.environ:
        jobs = max(1, (os.process_cpu_count() or 1) - 1)
    with ThreadPoolExecutor(max_workers=1) as inputs:
        models = inputs.submit(generate.generate, folder / "inputs")
        prepare.export(root, revision, source)
        profile = prepare.compile_runner(source, folder / (side + "-build"), jobs=jobs)
        prepared = models.result()
    target = folder / (side + "-app")
    programs = worker.compile_app(source, target)
    worker.check_programs(programs, target, set())
    ctx = multiprocessing.get_context("spawn")
    with ProcessPoolExecutor(max_workers=1, mp_context=ctx, max_tasks_per_child=1) as pool:
        tool = Build(source, profile, False, revision=(root, revision))
        result = pool.submit(worker.observe, tool, programs, prepared).result()
    return fingerprint(old, new, side, result, census)


def verify(root, folder, old, new, first_move, census, *, repeat_extraction=False,
           through_worker=(False, False), read_results=False, clean_reports=None, four_report=None):
    records_move = extraction.closing(root, old, new) or repeat_extraction or numbers.introduced(root, old, new)
    require(through_worker != (True, False), "solve process lost at head")
    transfer = first_move or records_move or through_worker == (False, True)
    if records_move:
        print("Record ownership", record_move.audit(root, new), flush=True)
    with ThreadPoolExecutor(max_workers=BUILD_SLOTS) as compiler:
        # Why: The generator reads only the fixed reference, independently of both release builds.
        with ThreadPoolExecutor(max_workers=1) as inputs:
            models = inputs.submit(generate.generate, folder / "inputs")
            tools = compile_pair(compiler, root, folder, old, new)
            prepared = models.result()
        builds = tuple(replay.Build(tool.root, tool.bin, False) for tool in tools)
        ctx = multiprocessing.get_context("spawn")
        restored = (tools[1].root / "product/runner/verification/four_kinds.py").is_file()
        require(restored or four_report is None, "head lacks the four-kind comparison")
        slots = 2 + int(read_results) + (3 if restored else 0)
        with ProcessPoolExecutor(max_workers=slots, mp_context=ctx, max_tasks_per_child=1) as pool:
            extra = four_kinds.start(pool, root, tools, old, new) if restored else None
            checks = start_checks(compiler, pool, root, folder, new, tools, prepared,
                                  through_worker=through_worker, read_results=read_results, records_move=records_move,
                                  clean_only=clean_reports is not None)
            comparison = extraction.compare(builds) if records_move else None
            before, base_recorded = checks["base"].result()
            after, recorded = checks["head"].result()
            if read_results:
                observed = checks["reader"].result()
    if clean_reports is not None:
        for side, needed, result in zip(numerical_outputs.SIDES, through_worker,
                                        ((before, base_recorded), (after, recorded)), strict=True):
            clean_reports[side] = fingerprint(old, new, side, result, census) if needed else numerical_outputs.NO_WORKER
    if records_move:
        recorded = comparison
    require(recorded and recorded["cases"] > 0, "no recorded comparison")
    independent = None
    if any((tool.root / engineering.REFERENCE).is_dir() for tool in tools):
        independent = engineering.verify(tools, folder)
    if extra:
        counts = assess(before, after, census, transfer=transfer, motion=extra["motion"])
        counts["four_kinds"] = four_kinds.finish(extra, old, new, before, after, recorded, four_report,
                                                engineering=independent)
    else:
        counts = assess(before, after, census, transfer=transfer)
    if independent is not None:
        counts["engineering"] = independent
    if transfer:
        check_publications(before, after)
        counts["raw_refusals"] = replay.raw_refusals(builds)
        counts["source_recovery"] = recovery.compare(builds)
    reactions = annular.reconcile(before["details"]["annular"], after["details"]["annular"], transfer)
    added = supplemental.reconcile(before["details"]["supplemental"], after["details"]["supplemental"], transfer)
    cantilever = straight.run(builds[1])
    if read_results:
        counts["result_reader"] = verify_reader(observed, after, recorded, census)
    return dict(counts, recorded=dict(recorded), base=old, head=new, first_move=first_move, records_move=records_move,
                worker=through_worker[1],
                cantilever=cantilever,
                supplemental_reactions=reactions, additional_trials=added)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", default="local")
    parser.add_argument("--base", default="")
    parser.add_argument("--head", default="HEAD")
    parser.add_argument("--part", choices=numerical_outputs.PARTS)
    parser.add_argument("--extraction", action="store_true",
                        help="repeat the full record comparison even after D-1 closed")
    args = parser.parse_args()
    if not __debug__:
        parser.error("Python assertions must be enabled")
    base = args.base or ("HEAD^1" if args.event == "local" else "")
    old, new, first_move = comparison(prepare.ROOT, args.event, base, args.head)
    with tempfile.TemporaryDirectory(prefix="solver-comparison-") as tmp:
        if args.part in numerical_outputs.SIDES:
            value = application(prepare.ROOT, Path(tmp).resolve(), old, new, args.part, CENSUS)
            numerical_outputs.publish(args.part, old, new, {args.part: value})
            print("Application comparison", args.part, old, new, value)
            print(json.dumps(dict(passed=1, failed=0, skipped=0)))
            return
        read_results = result_selection.selected(prepare.ROOT, old, new)
        route = tuple(worker_build(prepare.ROOT, rev) for rev in (old, new))
        clean = {} if args.part == "comparison" else None
        result = verify(prepare.ROOT, Path(tmp).resolve(), old, new, first_move, CENSUS,
                        repeat_extraction=args.extraction, through_worker=route, read_results=read_results,
                        clean_reports=clean)
    if clean is not None:
        numerical_outputs.publish(args.part, old, new, clean)
    print("Numerical change", json.dumps(result, sort_keys=True))
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with Path(summary).open("a") as out:
            extra = result["additional_trials"]
            held = " and one withheld combination" if result["withheld_combinations"] else ""
            print(f"### Numerical change at `{new}`\n\nCompared with `{old}`. "
                  f"{result['recorded']['cases']:,} recorded cases checked. "
                  f"{result['measured']:,} independent measurements. "
                  f"{result['cantilever']['checked']} signed cantilever components agreed across "
                  f"{result['cantilever']['solves']} headless solves. "
                  f"Separately checked {result['supplemental_reactions']:,} reactions on original frame documents "
                  f"and {extra['frames']['reactions_per_mode']:,} per mode on completed L frames. "
                  f"With snubbers installed, {extra['snubber']['refusals']} runs still refused. "
                  f"The {extra['snubber']['controls']} stripped controls give no static snubber credit.\n\n"
                  f"**Still unmet** — {result['unchanged_misses']} identical numerical misses, "
                  f"{result['unavailable']:,} quantities unavailable across {result['unformed_inputs']} "
                  f"unformed direct inputs{held}. "
                  "This checks the change only.", file=out)
            if "engineering" in result:
                print(f"Additional reference checks found {result['engineering']['unmet']} unmet measurements "
                      "across both solver modes. The full comparison identifies each original reading.", file=out)
            witnesses = extra["witnesses"]
            for source, reads in result.get("result_reader", {}).items():
                out.write(f"\nResult reader ({source}) served {reads['rows']:,} rows in pages "
                          f"and {reads['indexed']:,} entries in {reads['arrays']:,} arrays.\n")
            out.write(f"\n{witnesses['witnesses']} additional witnesses. "
                      f"{witnesses['controls']['operand']} readings from operands, "
                      f"{witnesses['controls']['input']} calculated from inputs and "
                      f"{witnesses['controls']['alternative']} alternate readings. "
                      "K1's operating entry and both standalone X4 cases still refuse. "
                      "None establishes product subtraction.\n")
            for trial in witnesses["wind"]:
                if not trial["met"]:
                    out.write(f"\n{trial['name']} in {trial['mode']} still misses the test-side control. "
                              f"EA times the signed displacement difference is {trial['scaled_N_m']} N·m "
                              f"against {trial['expected_N_m']} N·m.\n")
            if result["records_move"]:
                checks = result["recorded"]
                out.write(f"\nIdentical solve and admission bytes on {checks['declared']:,} declaring and "
                          f"{checks['undeclared']:,} pressure-free requests. "
                          f"{checks['typed_controls']} original nonfinite refusals reproduced. "
                          "Held solves and standing checked in both modes.\n")
            if result["first_move"] or result["records_move"]:
                out.write(f"\nBoth builds reproduced {result['raw_refusals']} original refusals before typed capture.\n")
                for trial in result["source_recovery"]:
                    misses = trial["typed"]["misses"]
                    out.write(f"\n`{trial['reference']}` in {trial['mode']} has {len(misses)} typed misses "
                              f"before removal of source recovery. The largest typed error uses "
                              f"{trial['typed']['largest_use']:.4g} times the allowance. "
                              "The public answer meets all 28 values.\n")
    # Why: The recorded, independent and straight-pipe checks give no credit for an unmet accuracy requirement.
    print(json.dumps(dict(passed=3, failed=0, skipped=0)))


if __name__ == "__main__":
    main()
