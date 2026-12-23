"""Keep additional public trials separate from the captured cases and carried measurements."""

from hashlib import sha256
import json
import math
from pathlib import Path
import struct

from product.reference.archive import encode, identity
from product.reference.carriage import annular as carried_annular, portions

from . import live
from .annular import MODES
from .population import require

# Why: Both sides of a transfer could omit the same trial. Bind every label, mode and request independently.
INPUTS = "4a8079dadabf58a5c728c63b42a7286fa3929e77a4669fd430f0bfee0c54b729"
ELEMENTS = "23feec1429890cda2ab1078da8b592652fdc1ffba550763a385d3ec504fe6549"


def sources(tool):
    files = [carried_annular.GENERATOR, *(carried_annular.BASE + name for name in (
        "figures.json", "compliance.json", "generators/frame_solver.py")),
        *(f"validation/references/{name}/references.json" for name in (
            "snubber_static", "exact_difference_basis", "exact_difference_basis_completed"))]
    for path in files:
        root = tool.root if tool.earlier else tool.root / "product/reference"
        data = (root / path).read_bytes()
        if tool.earlier:
            data = carried_annular.adapt(path, data) if path == carried_annular.GENERATOR else portions.adapt(path, data)
        require(data == (Path("product/reference") / path).read_bytes(), "changed trial source " + path)


def solved(admission, result, body, mode, warnings=()):
    require("Ok" in admission and "Ok" in result, "supplemental admission failed")
    formation, loads = admission["Ok"]
    require(not loads and [(d["code"], d["severity"]) for d in formation] == [(c, "warning") for c in warnings],
            "unexpected supplemental input findings")
    envelope = result["Ok"]
    require(envelope["status"]["mechanics"] == "MECHANICS_SOLVED" and envelope["results"]
            and not any(d["severity"] == "blocking" for d in envelope["diagnostics"]), "supplemental solve failed")
    cases = [case["id"] for case in body["model"]["load_cases"]]
    evidence = [r for r in envelope["results"] if r["kind"] == "linear_solver_mode_basis"]
    require(len(evidence) == len(set(cases)) == len(cases)
            and {r["basis_ref"]["ref_id"] for r in evidence} == set(cases), "missing case at supplemental entry")
    for row in evidence:
        basis = row["metadata"]["basis"]
        require(row["basis_ref"]["ref_type"] == "load_case" and "solver_mode=" + mode + ";" in basis
                and "dense_fallback=false;" in basis, "unexpected supplemental solver mode or fallback")
    return envelope


class Trials:
    def __init__(self, builds=None):
        self.builds = live.builds if builds is None else builds
        self.runs = {}

    def observe(self, name, body, mode):
        require(mode in MODES and (name, mode) not in self.runs, "duplicate or unknown supplemental trial")
        data = encode(body)
        replies = [tool.invoke("value", mode, data=data) for tool in self.builds]
        require(live.agreed(replies), f"{name} {mode}: supplemental admission or solve changed")
        self.runs[name, mode] = dict(name=name, mode=mode, request=sha256(data).hexdigest(),
                                    response=sha256(replies[0]).hexdigest())
        return json.loads(replies[0])

    def solve(self, name, body, mode, warnings=()):
        admission, result = self.observe(name, body, mode)
        return solved(admission, result, body, mode, warnings)


def wind_results(rows):
    from .combination.witnesses import rigidity

    readings = {(r["name"], r["mode"]): r for r in rows}
    require(len(rows) == 4 and readings.keys() == {(name, mode) for name in ("W5", "W8") for mode in MODES},
            "missing or duplicate wind comparison")
    for (name, mode), row in readings.items():
        (a,), (b,) = row["publications"]
        require(all(r["id"] == "result:disp:B:ux" and r["unit"] == "mm" for r in (a, b)), "wrong wind operands")
        u, v = (struct.unpack(">d", bytes.fromhex(r["binary64"]))[0] for r in (a, b))
        delta = u / 1000 - v / 1000
        require(math.isfinite(delta) and row["displacement_m"] == delta and row["scaled_N_m"] == rigidity() * delta,
                "wrong signed displacement or EA scaling")
        if name == "W8":
            require(row["expected_N_m"] == 0 and row["met"] is (delta == 0), "wrong W8 verdict")
        else:
            require(row["met"] and row["expected_N_m"] == 3, "wrong W5 verdict")
    return readings


def reconcile(before, after, transfer):
    outputs = []
    wind = []
    for report in (before, after):
        elements = report["elements"]
        require(elements["requests"] == ELEMENTS and len(bytes.fromhex(elements["responses"])) == 32,
                "missing or changed direct bend trials")
        rows = report["runs"]
        requests = {(row["name"], row["mode"]): row["request"] for row in rows}
        require(len(requests) == len(rows) and identity(sorted((k, v) for k, v in requests.items())) == INPUTS,
                "missing, duplicate or substituted supplemental input")
        require(all(len(bytes.fromhex(r["response"])) == 32 for r in rows), "missing supplemental observation")
        outputs.append({(r["name"], r["mode"]): r["response"] for r in rows})
        wind.append(wind_results(report["witnesses"]["wind"]))
    if transfer:
        require(outputs[0] == outputs[1] and before["elements"]["responses"] == after["elements"]["responses"],
                "supplemental publication changed in transfer")
    for key, current in wind[1].items():
        if transfer or not current["met"]:
            require(encode(wind[0][key]) == encode(current), "new or changed test-side wind discrepancy")
    summary = {k: v for k, v in after.items() if k != "runs"}
    summary["witnesses"] = {k: v for k, v in after["witnesses"].items() if k != "readings"}
    return summary


def check():
    from ..route_bindings import direct_entries
    from . import annular_element, generated_frames
    from .combination import witnesses
    from .support import snubber

    for tool in live.builds:
        sources(tool)
    for builds, product in direct_entries(live.builds):
        trials = Trials(builds)
        frames = generated_frames.check(trials, product_route=product)
        controls = snubber.check(trials)
        require(len(trials.runs) == 744, "missing direct frame or snubber control")
    report = dict(elements=annular_element.check(), frames=frames, snubber=controls,
                  witnesses=witnesses.check(trials), runs=list(trials.runs.values()))
    reconcile(report, report, False)
    return report
