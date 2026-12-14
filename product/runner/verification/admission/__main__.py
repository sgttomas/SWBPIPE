"""Compare independent admission checks with the refusal stages reached by the solver."""
import argparse
from collections import Counter
from contextlib import ExitStack
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from product.reference.archive import encode, identity
from product.reference.raw.sources import MODES
from product.reference.translator import typed_only

from . import cases, probes
from .comparison import catalogue, compare, same_bytes, verify_json, verify_typed


def captured_control(row, mode, earlier, moved, scratch):
    """Use the archive's independent bit check at both ordinary typed entries."""
    request = row["request"]
    tag, bits = typed_only.marker(request)
    data = encode(request)
    left, right = [
        subprocess.check_output([scratch / f"{side}-typed", MODES[mode], bits, tag],
                                input=data, cwd=root)
        for side, root in (("earlier", earlier), ("moved", moved))
    ]
    env = json.loads(right)
    recorded = row["replay"][mode]
    if (left != right or env["results"] or env["status"]["mechanics"] != "MODEL_INCOMPLETE"
            or encode(env["diagnostics"]) != encode(recorded["diagnostics"])):
        raise ValueError(f"typed refusal changed for {row['id']} {mode}")
    return right


def adverse(seeds, moved, scratch, ordinary, codes):
    """Check the semantic failures first, independently of the byte comparison."""
    seed, edits = cases.WITNESSES["LOAD_INPUT_INVALID"]
    for fault, request, reason in (
        ("skip", cases.alter(seeds[seed], edits), "missing generation refusal LOAD_INPUT_INVALID"),
        ("plant", seeds[seed], "refusal on admitted model"),
    ):
        control, expected = ordinary("value", "sparse_interactive", request)
        with probes.caller(scratch / "observed", moved, fault) as run:
            check, solve, trace = run("value", "sparse_interactive", request)
        if solve != expected:
            raise ValueError(f"{fault} changed solve")
        try:
            compare(json.loads(check), json.loads(solve), json.loads(trace), codes)
        except ValueError as error:
            if str(error) != reason:
                raise
        else:
            raise ValueError(f"{fault} escaped stage comparison")
        try:
            same_bytes(control, check)
        except ValueError:
            continue
        raise ValueError(f"{fault} escaped byte comparison")


def verify(earlier, moved, scratch, details):
    codes = catalogue(earlier)
    witnesses = {}
    counts = Counter()
    silent = set()
    seeds = {}
    with ExitStack() as stack:
        old = stack.enter_context(probes.caller(scratch / "earlier", earlier))
        new = stack.enter_context(probes.caller(scratch / "moved", moved))
        observed = stack.enter_context(probes.caller(scratch / "observed", moved))

        def run(request, source, mode="sparse_interactive", typed=False, target=None, expected=None):
            key = identity(request)
            entry = "typed" if typed else "value"
            label = f"{source} {key} {entry} {mode}"
            try:
                args = request, mode, old, new, observed, codes
                if typed:
                    raised, result, trace = verify_typed(*args, expected=expected)
                else:
                    raised, result, trace = verify_json(*args, compare_solve=source != "inventory")
                if target and target not in raised:
                    raise ValueError(f"did not raise {target} at its source stage")
            except Exception as error:
                raise ValueError(f"{label} — {error}") from error
            for code in raised:
                witnesses.setdefault(code, label)
            status = result["Ok"][0] if "Ok" in result else "parse refusal"
            counts[source.split()[0], entry, status] += 1
            if ["blocked", []] in trace:
                silent.add(key)
                print(f"UNNAMED STOP before first stiffness {label} {status}")
            if details or source == "neighbor hanger 'other'":
                rows = result.get("Ok", [None, 0])[1]
                print(label, status, rows, json.dumps(trace))

        for index, row in enumerate(cases.population(moved), 1):
            if index % 500 == 0:
                print(f"Inventory request {index}", flush=True)
            request = row["request"]
            seeds[row["id"][:12]] = request
            if row.get("reason") == "typed only":
                for mode, outcome in row["replay"].items():
                    raw = captured_control(row, mode, earlier, moved, scratch)
                    ((code, _),) = outcome["blocking"]
                    run(request, "inventory", MODES[mode], True, code, raw)
            else:
                run(request, "inventory")

        for code, request in cases.supplemental(earlier, seeds):
            typed = b'"$binary64":' in encode(request)
            for mode in MODES.values() if typed else ("sparse_interactive",):
                run(request, "supplemental", mode, typed, code)
        for name, request in cases.neighbors(seeds):
            for mode in MODES.values():
                if b'"$binary64":' not in encode(request):
                    run(request, f"neighbor {name}", mode)
                run(request, f"neighbor {name}", mode, True)
        adverse(seeds, moved, scratch, new, codes)

    if details:
        for code in sorted(witnesses):
            print(codes[code], code, witnesses[code])
    for group, total in sorted(counts.items()):
        print(*group, total)
    print("Both skipped and planted refusals detected independently by stage and bytes")
    for stage in ("formation", "generation"):
        listed = {code for code in codes if codes[code] == stage}
        print(stage, len(listed.intersection(witnesses)), "of", len(listed), "codes exercised")
        for missing in sorted(listed - witnesses.keys()):
            print("UNEXERCISED", stage, missing)
    if silent:
        print(len(silent), "distinct pre-formation stops without a refusal code")
    if silent or codes.keys() - witnesses.keys():
        print("VER-014 incomplete")
        return 2
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--earlier", required=True, type=Path)
    parser.add_argument("--moved", required=True, type=Path)
    parser.add_argument("--earlier-bin", type=Path)
    parser.add_argument("--moved-bin", type=Path)
    parser.add_argument("--details", action="store_true", help="print every solve trace and first witness per code")
    args = parser.parse_args()
    earlier, moved = args.earlier.resolve(), args.moved.resolve()
    probes.inputs(earlier, moved)
    with TemporaryDirectory(prefix="admission-") as temp:
        scratch = Path(temp)
        old = args.earlier_bin or probes.build(earlier, "core/runner/headless/Cargo.toml", scratch / "old-target")
        new = args.moved_bin or probes.build(moved, "product/Cargo.toml", scratch / "new-target")
        probes.programs(moved, old.resolve(), new.resolve(), scratch)
        return verify(earlier, moved, scratch, args.details)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        sys.exit(f"VER-014 failed — {error}")
