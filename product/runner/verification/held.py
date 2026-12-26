"""Observe the actual held-operand route, including its own standing decision.

Run as a module on the recorded replay build of the revision that still has D-4. It repeats the held trials
of the measurement given by its request files and reports the revision's own replies (DEL-03-02 VER-020).
"""
import argparse
import gzip
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace

from product.reference.archive import encode
from product.reference.raw.sources import MODES
from .admission import probes
from .expected.population import require

SITES = (
    ("lib.rs", "        held_status::solve_held_combinations(", "dispatch"),
    ("lib.rs", "                let solve = solve_load_case_observed(\n                    &model,", "target"),
    ("lib.rs", "        return held_status::held_solve(request,", "held"),
    ("held_status.rs", "    let held = match solve_held_status_iteration(", "iteration"),
    ("held_status.rs", "    let outcome = if has_gap {", "derive"),
    ("held_status.rs", "    let standing = match (evidence.outcome, confirmation) {", "standing"),
)
ROUTE = [name for _, _, name in SITES]
# Why: A dispatch site dropped above must not also shorten the required trace.
STEPS = ("dispatch", "target", "held", "iteration", "derive", "standing")
# Why: The operating and sustained loads of this original request differ, so its combination has no derivation.
NO_DERIVATION = "3622c7eaf461afc523a4ec5e2282221e14e880a07159d2d0b97f9f3bb185422a"
NO_DERIVATION_REASON = "EXPANSION_BASIS_SUSTAINED_NOT_IN_OPERATING"


def instrument(build, target, isolated=False):
    crate = Path("core/product_physics") if build.original else probes.CRATE
    dest = probes.copy_physics(build.root, crate, target)
    # Why: The missing-call control must never be selectable in the original solver or the replay driver.
    for file, anchor, name in SITES:
        path = dest / "src" / file
        addition = f'eprintln!("held route: {name}");\n'
        if isolated and name == "target":
            addition += 'if std::env::var_os("VER001_SKIP_HELD").is_some() { return None; }\n'
        path.write_text(probes.replace_once(path.read_text(), anchor, addition + anchor))
    options = ("--cfg", "swbpipe_replay") if isolated else ()
    observed = probes.compile_physics(build.root, crate, build.profile, target, *options)
    caller = target / "trace"
    probes.compile_rust(build.profile, Path(__file__).with_name("value.rs"), caller, {
        probes.PHYSICS: observed,
        "serde_json": probes.library(build.profile, "serde_json"),
    })
    return caller


def trace(run):
    return [s.removeprefix("held route: ") for s in run.stderr.decode().splitlines()
            if s.startswith("held route: ")]


def verify(rows, builds, *, isolated=False, replay_base=False):
    requests = [r for r in rows if any(c.get("subtrahend_support_state") == "minuend_final"
                                      for c in r["request"]["model"]["combinations"])]
    if len(requests) != 7:
        raise ValueError("held request population changed")
    with TemporaryDirectory() as temp:
        observers = [instrument(b, Path(temp) / str(i), isolated and (i == 1 or replay_base))
                     for i, b in enumerate(builds)]
        for row in requests:
            data = encode(row["request"])
            for mode in ("sparse_interactive", "dense_scrutiny"):
                pair = [subprocess.run([caller, mode], cwd=b.root, input=data, capture_output=True, check=True)
                        for b, caller in zip(builds, observers, strict=True)]
                traces = []
                for build, run in zip(builds, pair, strict=True):
                    if run.stdout != build.call("value", data, mode):
                        raise ValueError(f"instrumentation altered {row['id']} {mode}")
                    traces.append(trace(run))
                if pair[0].stdout != pair[1].stdout or traces[0] != traces[1]:
                    raise ValueError(f"held comparison differs for {row['id']} {mode}")
                if row["origin"] == "none" and traces[0] != ROUTE:
                    raise ValueError(f"held route incomplete for {row['id']} {mode}")
                if isolated and row["origin"] == "none":
                    skipped = subprocess.run([observers[1], mode], cwd=builds[1].root, input=data,
                                             env=dict(os.environ, VER001_SKIP_HELD="1"),
                                             capture_output=True, check=True)
                    if trace(skipped) != ["dispatch", "target"] or skipped.stdout == pair[0].stdout:
                        raise ValueError(f"undetected missing held solve for {row['id']} {mode}")
                print("held", row["id"], mode, *traces[1], flush=True)


def inputs(rows):
    """The seven original requests, each with its one held combination."""
    cases = {}
    for row in rows:
        model = row["request"]["model"]
        held = [c for c in model["combinations"] if c.get("subtrahend_support_state") == "minuend_final"]
        if held:
            combo, = held
            require("pressure_contract" not in model and row["id"] not in cases, "unexpected held input")
            cases[row["id"]] = encode(row["request"]), combo
    require(len(cases) == 7 and NO_DERIVATION in cases, "changed held population")
    return cases


def compare_reply(key, mode, combo, measured, answer, steps):
    """Hold one reply to its own operands, its complete trace and the derivation that was measured."""
    label = f"{key} {mode}"
    envelope = json.loads(answer)[1]["Ok"]
    evidence = envelope["contract_evidence"]
    records = evidence.get("held_status_derivation")
    if key == NO_DERIVATION:
        require(records is None and measured is None and steps == ["dispatch"], label + " unexpected held derivation")
        gate, = [g for g in evidence["combination_gates"] if g["combination_id"] == combo["id"]]
        named = [d for d in envelope["diagnostics"]
                 if d["code"] == NO_DERIVATION_REASON and d.get("affected_refs") == [combo["id"]]]
        require(gate["withheld"] and gate["reason"] == NO_DERIVATION_REASON and len(named) == 1,
                label + " changed the reason for no derivation")
        return
    require(tuple(steps) == STEPS, f"{label} incomplete held route {steps}")
    require(records and len(records) == 1, label + " missing held record")
    record, = records
    require((record["combination_id"], record["subtrahend_support_state"]) == (combo["id"], "minuend_final")
            and record["source"]["solver_mode"] == mode and record["held_solve"] and record["standing"]["kind"],
            label + " wrong held combination")
    require(record["source"]["load_case_id"] == combo["minuend_id"], label + " wrong source case")
    require(record["target"]["load_case_id"] == combo["subtrahend_id"], label + " wrong target case")
    require(encode(records) == encode(measured), label + " differs from the measured derivation")


def reproduce(build, rows, measured):
    """Repeat all fourteen measured trials, each with its held solve skipped as the control."""
    cases = inputs(rows)
    trials = {(row["request"], row["mode"]): row["trials"]["on"] for row in measured}
    require(len(measured) == len(trials) == 14
            and trials.keys() == {(key, mode) for key in cases for mode in MODES.values()}, "incomplete measured held trials")
    with TemporaryDirectory() as folder:
        observer = instrument(build, Path(folder), isolated=True)
        for (key, mode), original in trials.items():
            data, combo = cases[key]
            answer = build.call("value", data, mode)
            run, skipped = (subprocess.run([observer, mode], cwd=build.root, input=data, capture_output=True, check=True,
                                           env=dict(os.environ, **extra)) for extra in ({}, dict(VER001_SKIP_HELD="1")))
            require(run.stdout == answer, f"instrumentation altered {key} {mode}")
            compare_reply(key, mode, combo, original, answer, trace(run))
            reached = trace(skipped) == ["dispatch"] if key == NO_DERIVATION else (
                trace(skipped) == ["dispatch", "target"] and skipped.stdout != answer)
            require(reached, f"undetected missing held solve for {key} {mode}")
    return len(trials)


def main(argv=None):
    from . import measurement_controls, programs, replay, route_replay

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", type=Path, help="target directory of the ordinary and replay builds")
    parser.add_argument("requests", type=Path, nargs="+", help="request files of the measurement")
    args = parser.parse_args(argv)
    profile = args.target.resolve() / "historical/release"
    found = programs.locate(profile / "value")
    require(found and found[0] == args.target.resolve(), f"unrecorded replay build at {args.target}")
    build = replay.Build(Path(found[2]["root"]), profile, False)
    for name in programs.ENTRIES:
        programs.check(profile / name)
        route_replay.symbols(profile / name, True)
    files = [SimpleNamespace(open=lambda p=p: gzip.open(p, "rt") if p.suffix == ".gz" else p.open()) for p in args.requests]
    measured = measurement_controls.census(files)["held"]
    print(json.dumps(dict(root=str(build.root), held_trials=reproduce(build, list(replay.population(build.root)), measured))))


if __name__ == "__main__":
    main()
