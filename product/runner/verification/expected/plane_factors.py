"""Supplemental public L-frame solves with the annular generator's two pure-bending fits."""

from itertools import product
import json
import math

from product.reference.archive import encode, identity

from . import annular, generated_frames
from .combination.check import reference
from .population import require


def fit(section, compliance):
    """The generator's local bending moments are Mz in plane and My out of plane."""
    ei = section.E * section.I
    pair = (compliance[5][5] * ei, compliance[4][4] * ei)
    require(pair[0] != pair[1] and all(math.isfinite(k) and k > 0 for k in pair), "invalid annular fit")
    return pair


def document(source, k_in, k_out):
    body = generated_frames.document(source)
    bend, = body["model"]["components"]
    modifiers = bend["modifiers"]
    require(modifiers.pop("flexibility_factor_user_value") == dict(value=1., unit="none") and not modifiers,
            "unexpected original L bend modifiers")
    modifiers.update(flexibility_in_plane=dict(value=k_in, unit="1"),
                     flexibility_out_of_plane=dict(value=k_out, unit="1"))
    return body


def frames():
    generator = generated_frames.generator()
    inputs = reference("annular_bend_elasticity", "figures.json")["inputs"]
    compliance = reference("annular_bend_elasticity", "compliance.json")
    for radius, ratio in product(inputs["R_over_D"], inputs["D_over_t"]):
        row = compliance[f"{radius}:{ratio}"]
        require((row["R_over_D"], row["D_over_t"], row["D"], row["E"], row["nu"])
                == (radius, ratio, 1., generator.E, generator.NU), "wrong L section")
        section = generator.fs.Section(1., 1. / ratio, generator.E, generator.G)
        k_in, k_out = fit(section, row["C"])
        for length in inputs["legs_over_D"]:
            source = generator.lmodel(float(length), radius, ratio, 1.)
            truth = generator.fs.solve(source, straight="timoshenko", arc="thin", k_in=k_in, k_out=k_out)
            require(set(truth["cases"]) == {"thermal", "outplane"}, "incomplete matched L reference")
            yield (radius, ratio, length), source, (k_in, k_out), truth["cases"]


def solve(tool, body, mode):
    admission, result = json.loads(tool.invoke("value", mode, data=encode(body)))
    require("Ok" in admission and "Ok" in result, f"matched L input refused: {admission}")
    formation, loads = admission["Ok"]
    require(not any(d["severity"] == "blocking" for d in formation + loads), f"matched L blocked: {admission}")
    envelope = result["Ok"]
    require(envelope["producer"]["semantic_contract_id"] in (
        "openpipestress.result_semantics/0.3.0/pressure-3",
        "openpipestress.result_semantics/0.3.0/pressure-source-1",
    ), "matched L did not use the exact route")
    return annular.reaction_rows(envelope, body["model"], mode)


def swap_control(tool, body, source, factors, truth, mode):
    """Exchange only the public inputs. Both cases must still solve and miss the original fit."""
    changed = solve(tool, document(source, *reversed(factors)), mode)
    for case, data in truth.items():
        report = annular.comparison(body, case, data["reactions"], changed)
        require(not report.issues and len(report.measurements) == 12 and not report.passed,
                f"undetected factor swap in {mode} {case}")
    return len(truth)


def check(tool):
    """Keep these thin-arc readings separate from stored figures and carried comparisons."""
    requests = set()
    largest = swapped = 0
    for key, source, factors, truth in frames():
        body = document(source, *factors)
        key_id = identity(body)
        require(key_id not in requests, f"duplicate matched L input {key}")
        requests.add(key_id)
        for mode in annular.MODES:
            observed = solve(tool, body, mode)
            for case, data in truth.items():
                report = annular.comparison(body, case, data["reactions"], observed)
                require(report.passed and len(report.measurements) == 12,
                        f"matched L {key} {mode} {case}: {report.failures}")
                largest = max(largest, *(float(m.error / m.allowance) for m in report.measurements))

            if key == (1., 5, 3):
                swapped += swap_control(tool, body, source, factors, truth, mode)
    require(len(requests) == 75 and swapped == 4, "incomplete matched L grid or swap control")
    return dict(frames=len(requests), cases=2 * len(requests), maximum_use=largest,
                supplemental_reactions=len(requests) * 24 * len(annular.MODES), swaps_detected=swapped)
