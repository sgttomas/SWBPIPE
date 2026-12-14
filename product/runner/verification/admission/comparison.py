"""Admission is judged by the stage reached in solve, independently of check output."""
import csv
from functools import cache
import json

from .probes import HERE


def catalogue(earlier):
    """Literal and producer lines in a47e75ffc9, including forwarded codes."""
    @cache
    def lines(path):
        return (earlier / "core/product_physics/src" / path).read_text().splitlines()

    def source(site):
        path, number = site.split(":")
        return lines(path)[int(number) - 1]

    # Why: Two grouped rod diagnostics reach callers through a shared forwarding site.
    scan = json.loads((earlier / "fixtures/diagnostics/exact_route_codes.json").read_bytes())
    producers = {item["code"]: {f"{site['file']}:{site['line']}" for site in item["sites"]}
                 for item in scan["codes"]}
    for code in ("JOINT_TIE_ROD_INPUT_INVALID", "JOINT_TIE_ROD_ZERO_LENGTH"):
        if "tie_rod_code(&error)" not in source("joint.rs:435"):
            raise ValueError("missing grouped rod refusal")
        producers[code].add("core/product_physics/src/joint.rs:435")

    codes = {}
    with (HERE / "sites.tsv").open() as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            stage, code = row["stage"], row["code"]
            if stage not in ("formation", "generation") or code in codes:
                raise ValueError(f"invalid stage or duplicate code {row}")
            if f'"{code}"' not in source(row["literal"]):
                raise ValueError(f"wrong historical code location {row}")
            for site in row["producers"].split(","):
                if f"core/product_physics/src/{site}" not in producers[code] or not source(site).strip():
                    raise ValueError(f"wrong historical producer {row}")
            codes[code] = stage
    if len(codes) != 266:
        raise ValueError("incomplete a47e75ffc9 stage catalogue")
    return codes


def blocking(findings):
    return {d["code"] for d in findings if d["severity"] == "blocking"}


def compare(check, solve, trace, catalogue):
    if "Err" in solve or "Err" in check:
        if "Err" not in solve or solve != check or trace:
            raise ValueError("different parse refusal or unexpected stage")
        return set()
    if not trace or trace[0][0] not in ("blocked", "formable"):
        raise ValueError("no solve formation observation")
    before, generation = map(blocking, check["Ok"])
    status, count, diagnostics = solve["Ok"]
    if status == "MECHANICS_SOLVED" and (before or generation):
        raise ValueError("refusal on admitted model")
    if status not in ("MODEL_INCOMPLETE", "MECHANICS_SOLVED"):
        raise ValueError(f"unknown mechanics status {status}")
    raised = set()
    formable = False
    for event, codes in trace:
        if event == "generation":
            if not formable:
                raise ValueError("generation after a formation stop")
            stage, checked = "generation", generation
        elif event in ("blocked", "formable"):
            formable = event == "formable"
            stage, checked = "formation", before
        else:
            raise ValueError(f"unknown solve stage {event}")
        for code in codes:
            if catalogue.get(code) != stage:
                raise ValueError(f"unlisted {stage} refusal {code}")
            if code not in checked:
                raise ValueError(f"missing {stage} refusal {code}")
            raised.add(code)
    if raised and (count or status != "MODEL_INCOMPLETE" or not raised <= blocking(diagnostics)):
        raise ValueError(f"solve did not publish the expected refusal {raised}")
    # Why: A case the solve never reached cannot establish a refusal witness.
    return raised


def same_bytes(earlier, moved):
    if earlier != moved:
        raise ValueError("check-alone bytes differ")


def verify_json(request, mode, earlier, moved, observed, catalogue, compare_solve=False):
    original = earlier("full" if compare_solve else "check", mode, request)
    check, solve = moved("value", mode, request)
    same_bytes(original[0], check)
    if compare_solve and original != moved("full", mode, request):
        raise ValueError("supplemental solve or check bytes changed")
    check_copy, solve_copy, trace = observed("value", mode, request)
    if check_copy != check or solve_copy != solve:
        raise ValueError("observer changed check, solve diagnostics or outcome")
    outcome = json.loads(solve)
    stages = json.loads(trace)
    return compare(json.loads(check), outcome, stages, catalogue), outcome, stages


def verify_typed(request, mode, earlier, moved, observed, catalogue, expected=None):
    check, solve, trace = observed("typed", mode, request)
    if expected is not None and solve.rstrip(b"\n") != expected:
        raise ValueError("typed observer disagrees with bit-checked solve")
    if [solve] != earlier("raw", mode, request) or [solve] != moved("raw", mode, request):
        raise ValueError("typed solve bytes changed")
    env, stages = json.loads(solve), json.loads(trace)
    outcome = {"Ok": [env["status"]["mechanics"], len(env["results"]), env["diagnostics"]]}
    return compare(json.loads(check), outcome, stages, catalogue), outcome, stages
