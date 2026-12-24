"""Observe the actual held-operand route, including its own standing decision."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from product.reference.archive import encode
from .admission import probes

SITES = (
    ("lib.rs", "        held_status::solve_held_combinations(", "dispatch"),
    ("lib.rs", "                let solve = solve_load_case_observed(\n                    &model,", "target"),
    ("lib.rs", "        return held_status::held_solve(request,", "held"),
    ("held_status.rs", "    let held = match solve_held_status_iteration(", "iteration"),
    ("held_status.rs", "    let outcome = if has_gap {", "derive"),
    ("held_status.rs", "    let standing = match (evidence.outcome, confirmation) {", "standing"),
)
ROUTE = [name for _, _, name in SITES]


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
