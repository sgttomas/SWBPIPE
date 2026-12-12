"""Reconcile frozen J7 and constant-effort inputs without the solver's reader."""

from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path


INPUTS = "fixtures/results/j7_rf_census_inputs.json"
EXPECTED = "fixtures/results/j7_rf_census_expected.json"
T3 = "validation/references/t3_r1/REFERENCES/references.json"
CE = "validation/references/rt_a3_constant_effort/references.json"
# File bytes at a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1.
PINS = {
    INPUTS: "736fe3b449e6fac94d1eff6833857b5ef114348f8dcc5ef527ddec6b441a686c",
    EXPECTED: "77eb0c871b637758a3d186e8dce660e8fad7e38b899e4455f95fb1f38ee01b7f",
    T3: "7b176dbbf2296be02d8bca19c698ee56d0d5753751150a9175e0d3ad4cf89cc9",
    CE: "925d52a328cf92208eebc9f021428ca2766ad6cd478a2c4ea5f52a8d8d782c43",
}
MODES = {"SparseInteractive": "sparse_interactive", "DenseScrutiny": "dense_scrutiny"}
CE_TEST = "ce2_out_of_domain_factors_are_refused_upstream_and_withheld_at_the_gate"


def exact(value):
    # Unlike Python equality this distinguishes integers, floats and both zeros.
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False)


def _read(checkout, path):
    data = (checkout / path).read_bytes()
    if sha256(data).hexdigest() != PINS[path]:
        raise ValueError(f"changed frozen source {path}")
    return json.loads(data)


def _expand(document):
    # retained-precision-corpus-dag/v1. The pin fixes the format and contents.
    table = []
    for node in document["nodes"]:
        if isinstance(node, list):
            parts = [table[i] for i in node[1:]]
            node = parts if node[0] == 0 else dict(zip(parts[::2], parts[1::2], strict=True))
        table.append(node)
    return table[document["root"]]


def frozen(checkout: Path) -> dict:
    """Retain all J7 inputs/outcomes and the independent sources for the refusals."""
    inputs = _expand(_read(checkout, INPUTS))
    expected = _read(checkout, EXPECTED)
    t3 = _read(checkout, T3)
    ce = _read(checkout, CE)
    refused = {e["id"] for e in expected["entries"]
               if e["public"]["outcome"] == "refused_before_envelope"}
    sources = {}
    count = 0
    for case in inputs["cases"]:
        name = case["id"]
        if name not in refused:
            continue
        ref = t3["cases"][name]
        if (case["family"], case["basis"]) != (ref["family"], ref["basis"]):
            raise ValueError(f"{name} does not match its t3_r1 source")
        rows = "expected_represented" if ref["basis"] == "represented" else "expected"
        count += len(ref[rows])
        sources[name] = ref
    families = Counter(case["family"] for case in sources.values())
    if families != {"RF-RANGE": 19, "RF-CANCEL": 10} or count != 2007:
        raise ValueError(f"J7 refusal population changed: {families}, {count} source rows")
    case = ce["cases"][10]
    return {
        "sha256": PINS,
        "j7_inputs": inputs,
        "j7_expected": expected,
        "t3_r1": {"cases": sources, "section_N": t3["section_N"], "conventions": t3["conventions"]},
        "rt_a3_constant_effort": {
            "model": ce["model"], "case": 10, "label": case["label"], "inputs": case["inputs"],
            "combination": 8, "stated": case["results"]["combinations"][8],
        },
    }


def _current(request):
    # Reproduce only the format edits made by b7b_admission_tests::reauthor_current_model.
    value = deepcopy(request)
    model = value["model"]
    model["schema_version"] = "0.9.0"
    model["pressure_contract"]["shear_model"] = "euler_bernoulli"
    for pipe in model["pipe_segments"]:
        pipe["section"].setdefault("corrosion_allowance", {"value": 0.0, "unit": "m"})
    return value


def verify_sources(attempts, sources):
    """Check every J7 entry by identity in both modes, including the 29 refusals."""
    expected = {(e["id"], e["mode"]): e for e in sources["j7_expected"]["entries"]}
    inputs = {c["id"]: c for c in sources["j7_inputs"]["cases"]}
    ce = {(entry, mode) for entry in ("typed", "value") for mode in MODES}
    solved = set()
    unknown = False
    for row in attempts:
        outcome = row["outcome"]
        unknown |= outcome.get("error", "").startswith("UNKNOWN_MODEL_FIELD:")
        if row["test"] == CE_TEST:
            key = (row["entry"], row["mode"])
            if key not in ce:
                raise ValueError(f"unexpected constant-effort attempt {key}")
            ce.remove(key)
            _check_effort(row)
            row["source"] = {"package": "rt_a3_constant_effort", "case": 10, "combination": 8}
        if not row["test"].split("::")[-1].startswith("j7_rf_census_rf_"):
            continue
        name = row["input"]["model"]["load_cases"][0]["label"]
        key = (name, MODES[row["mode"]])
        pin = expected.pop(key, None)
        if pin is None or row["entry"] != "value":
            raise ValueError(f"unexpected J7 attempt {key}")
        if exact(row["input"]) != exact(_current(inputs[name]["request"])):
            raise ValueError(f"substituted J7 input {key}")
        public = pin["public"]
        if name in sources["t3_r1"]["cases"]:
            if row["request"] is not None or outcome != {"error": public["error"]}:
                raise ValueError(f"missing or changed J7 refusal {key}")
        elif row["request"] is None or outcome.get("envelope_sha256") != public["envelope_sha256"]:
            raise ValueError(f"changed J7 outcome {key}")
        elif row["mode"] == "SparseInteractive" and public["outcome"].endswith("_published"):
            solved.add(exact(row["request"]))
        row["source"] = {"package": "t3_r1", "id": name, "family": pin["family"]}
    if expected:
        raise ValueError(f"missing J7 attempts {sorted(expected)}")
    if len(solved) != 124:
        raise ValueError(f"expected 124 distinct J7 sparse solves, saw {len(solved)}")
    if ce:
        raise ValueError(f"missing constant-effort attempts {sorted(ce)}")
    if not unknown:
        raise ValueError("missing undeclared-key refusal")


def _check_effort(row):
    combination, = row["input"]["model"]["combinations"]
    terms = [{"load_case": "case:A", "factor": float(2**53)},
             {"load_case": "case:B", "factor": -float(2**53)}]
    if combination["id"] != "combination:ce2-p53" or exact(combination["terms"]) != exact(terms):
        raise ValueError("constant-effort case 10 combination 8 changed")
    if row["entry"] == "value":
        if row["request"] is not None or not row["outcome"]["error"].startswith("CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT:"):
            raise ValueError("missing constant-effort value refusal")
    elif row["request"] is None or row["outcome"]["mechanics"] != "MECHANICS_SOLVED":
        raise ValueError("missing constant-effort typed solve")
