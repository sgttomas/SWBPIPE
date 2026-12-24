"""Extract CON-01 records from the unmodified sparse runner at a47e75ffc9."""

import json
import math
import re
from pathlib import Path

from .kinds import DIAGNOSTICS, INPUT_FORCE, KINDS, MODEL_REVIEWS, REQUIRED, STATE, STATE_NAMES

_CONTRACT = "openpipestress.result_semantics/0.3.0/"
_INTEGRITY = "diagnostic:numerical-integrity:"


def check_vocabulary(checkout):
    """Check the classifier against the two exact-route tables during capture."""
    directory = Path(checkout) / "fixtures/results"
    declared = set()
    for suffix in ("pressure_3", "pressure_source_1"):
        table = directory / f"semantic_contract_v0_3_{suffix}.json"
        for row in json.loads(table.read_bytes())["rows"]:
            declared.add((row["kind"], row["unit"]))
    # lib.rs::append_nonlinear_relative_displacements additionally publishes
    # these signatures on a moved ground (e.g. rt_a3_s6/ls1_c5).
    declared.update(("nonlinear_support_final_relative_displacement", u) for u in ("mm", "rad"))
    physical = {(name, unit) for unit, names in REQUIRED.items() for name in names}
    excluded = MODEL_REVIEWS | DIAGNOSTICS | {("combination_modulus_basis_record", "record")}
    if KINDS.keys() != REQUIRED.keys() or physical & (excluded | {INPUT_FORCE, STATE}):
        raise ValueError("Inconsistent runner classification")
    covered = physical | excluded | {INPUT_FORCE, STATE}
    if covered != declared:
        raise ValueError(f"Unclassified {sorted(declared - covered)}, unexpected {sorted(covered - declared)}")


def _finite(number):
    if type(number) not in (float, int) or not math.isfinite(number):
        raise ValueError(f"Expected finite number, got {number!r}")
    return number


GAP_CODE = "NUMERICAL_INTEGRITY_RECOVERY_BASIS_UNQUALIFIED"
SHORT_GAP = re.compile(
    r"Use the results of this case for inspection only\. (?:Ordinary solve before that comparison: )?"
    r"(?P<solve>Structural solve quality: )(?P<quality>\w+)\. Reciprocal condition estimate: (?P<estimate>[^, ]+), "
    r"sensitive below 1\.49e-8\. Equation nearest its allowance: ")


def _publication(producer, case, diagnostic):
    # Save the runner's actual words about publication, including demotions
    # after recovery. The code alone loses the difference between the two
    # gap routes. Omit the structural matrices and iteration logs.
    message = diagnostic["message"]
    # Why: A name can repeat any label, but a cut name cannot hold the sentences around the short figures.
    short = None if message.endswith("}") or diagnostic["code"] != GAP_CODE else SHORT_GAP.search(message)
    estimates = [short["estimate"]] if short else re.findall(r"reciprocal_condition_estimate: ([^, ]+),", message)
    if len(estimates) != 1:
        raise ValueError(f"Missing or ambiguous condition estimate for {case['load_case_id']}")
    estimate = _finite(float(estimates[0]))
    if estimate < 0:
        raise ValueError(f"Negative condition estimate for {case['load_case_id']}")
    path = {"producer": producer, "integrity": diagnostic["code"]}
    if "recovery_method" in case:
        path["recovery_method"] = case["recovery_method"]
    if short:
        path["statement"], path["quality"] = message[:short.start("solve")].strip(), short["quality"]
        return estimate, path
    if "StructuralReport {" not in message:
        raise ValueError(f"No structural report for {case['load_case_id']}")
    lead, report = message.split("StructuralReport {", 1)
    path["statement"] = lead.strip()
    quality = re.search(r"quality: (\w+),", report)
    if not quality:
        raise ValueError(f"Missing structural quality for {case['load_case_id']}")
    path["quality"] = quality.group(1)
    suffix = report.partition("engineering qualification is claimed.")[2].strip()
    if suffix:
        path["statement"] += " " + suffix
    return estimate, path


def _value(row, stations):
    name, unit = row["kind"], row["unit"]
    required = name in REQUIRED.get(unit, ())
    if not required:
        raise ValueError(f"Unclassified case result {name!r} in {unit!r}")
    kind = KINDS[unit]
    raw = _finite(row["value"])
    value = raw
    if unit == "mm":
        value /= 1000
    elif unit == "MPa":
        value *= 1_000_000
    # Identity is scoped to the enclosing request and case. Keep the
    # runner's row ID too, e.g. to distinguish rods of the same joint.
    identity = [name, unit, row["entity_ref"]]
    if name == "displacement_magnitude":
        # The sole physical row without metadata is the node translation norm.
        identity.extend(["node", "magnitude", "global"])
    else:
        meta = row["metadata"]
        identity.extend([meta["location"], meta["component"], meta["coordinate_system"]])
        if kind == "stress":
            section = meta["basis"].partition("; section_basis=")[2]
            if section not in ("nominal_section", "reduced_section"):
                raise ValueError(f"Missing section on {row['id']}")
            identity.append(section)
    identity.append(row["id"])
    result = {"id": json.dumps(identity, separators=(",", ":")), "kind": kind,
              "value": _finite(value), "required": required}
    if unit in ("mm", "MPa"):
        result["raw"] = raw  # conversion to SI need not be reversible in binary64
    if "component_body" in row:
        result["component_body"] = row["component_body"]
    if name in ("pipe_elastic_normal_stress_maximum_v2",
                "curved_bend_directional_intensified_bending_maximum_v1"):
        # The place of a maximum is evidence, separate from its value.
        station = stations.pop((row["basis_ref"]["ref_id"], row["id"]))
        if (station["pipe_id"], station["section_basis"]) != (row["entity_ref"], section):
            raise ValueError(f"Wrong member or section for {row['id']}")
        result["station_fraction"] = _finite(station["station_fraction"])
    return result


def _extract(request_id, model, envelope):
    producer = envelope["producer"]["semantic_contract_id"]
    if producer not in (_CONTRACT + "pressure-3", _CONTRACT + "pressure-source-1"):
        raise ValueError(f"Unexpected runner route {producer}")
    if envelope["status"]["mechanics"] != "MECHANICS_SOLVED":
        raise ValueError("Runner did not publish a solve")

    cases = [case["id"] for case in model["load_cases"]]
    exact = envelope["contract_evidence"]["exact_cases"]
    diagnostics = [d for d in envelope["diagnostics"] if d["id"].startswith(_INTEGRITY)]
    if not cases or len(set(cases)) != len(cases) or (
        sorted(cases) != sorted(c["load_case_id"] for c in exact)
        or sorted(_INTEGRITY + c for c in cases) != sorted(d["id"] for d in diagnostics)
    ):
        raise ValueError("Cases differ between request, exact cases and integrity reports")
    reports = {d["id"]: d for d in diagnostics}
    records = {}
    stations = {}
    for evidence in exact:
        case = evidence["load_case_id"]
        rcond, path = _publication(producer, evidence, reports[_INTEGRITY + case])
        records[case] = {"request": request_id, "case": case, "solved": True,
                         "rcond": rcond, "path": path, "states": {}, "values": []}
        for field in ("pipe_stress_extrema", "intensified_measures"):
            for item in evidence.get(field, []):
                if "station_fraction" in item:
                    key = (case, item["result_id"])
                    if key in stations:
                        raise ValueError(f"Duplicate location for {key}")
                    stations[key] = item

    seen = set()
    for row in envelope["results"]:
        signature = row["kind"], row["unit"]
        if "basis_ref" not in row and signature in MODEL_REVIEWS:
            continue
        basis = row["basis_ref"]
        if basis["ref_type"] == "combination":
            continue  # CON-01 covers load cases alone
        if basis["ref_type"] != "load_case" or basis["ref_id"] not in records:
            raise ValueError(f"Unknown case for {row['id']}")
        if row["id"] in seen:
            raise ValueError(f"Duplicate row {row['id']}")
        seen.add(row["id"])
        record = records[basis["ref_id"]]
        if signature == STATE:
            support = row["entity_ref"]
            if support in record["states"]:
                raise ValueError(f"Duplicate final state for {support}")
            record["states"][support] = STATE_NAMES[_finite(row["value"])]
        elif signature == ("linear_solver_mode_basis", "mode_code"):
            mode = row["metadata"]["basis"]
            if "solver_mode=sparse_interactive;" not in mode:
                raise ValueError(f"Expected sparse solve for {basis['ref_id']}")
            record["path"]["mode"] = mode
        elif signature != INPUT_FORCE and signature not in DIAGNOSTICS:
            record["values"].append(_value(row, stations))
    if stations:
        raise ValueError(f"Unmatched stress locations {list(stations)}")

    supports = {s["id"] for s in model["supports"] if s.get("nonlinear") is not None}
    for case, record in records.items():
        if record["states"].keys() != supports:
            raise ValueError(f"Final support states differ from request for {case}")
        if not record["values"]:
            raise ValueError(f"No results for {case}")
    return [records[case] for case in cases]


def extract(request_id, request, output):
    """Read decoded runner stdout or its mechanics envelope for one solved request."""
    try:
        envelope = output["payload"]["mechanics_envelope"] if "payload" in output else output
        return _extract(request_id, request["model"], envelope)
    except (ValueError, KeyError, TypeError) as error:
        raise ValueError(f"Cannot record {request_id}: {error}") from error
