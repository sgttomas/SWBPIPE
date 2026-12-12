#!/usr/bin/env python3
"""Compare a solved result of the full reference-system document with this package's references (DEL-09-01).

    python3 -I rs_full_compare.py <compact mechanics envelope JSON> <full-system model JSON>

Standard library only. Reads the three files it is given or names (the envelope, the model, and this package's
references.json beside its parent directory) and nothing else. From each case's and combination's
`support_reaction_component_v2` rows (the action of the support on the pipe, global axes, the moment about the
support's node) it forms the resultant force and its moment about the origin, sum of r x F + M over every support
of the model, and compares:

  every case     case_resultants[case]                              (EQ-1 and EQ-2 in the five cases they name)
  RS-dSAM        zero                                                (EQ-5)
  RS-dWIN, RS-dEQX, RS-dEQY, RS-dEQZ   EQ-6[combination]             (EQ-6)

Criterion (README): a nonzero expectation passes at |obs - exp| <= 1e-9 |exp|; a zero one at |obs| <= 1e-9 * the
largest support action magnitude of its family (force or moment) in that case or combination. Prints each check's
largest relative error and zero ratio; exits 1 on any miss.
"""
import json
import sys
from pathlib import Path

RELATIVE = 1e-9
FORCES, MOMENTS = ("Fx", "Fy", "Fz"), ("Mx", "My", "Mz")
REFERENCES = Path(__file__).resolve().parents[1] / "references.json"


def actions(envelope, basis):
    found = {}
    for row in envelope["results"]:
        if row.get("kind") != "support_reaction_component_v2" or (row.get("basis_ref") or {}).get("ref_id") != basis:
            continue
        meta = row.get("metadata") or {}
        if meta.get("coordinate_system") != "global":
            raise SystemExit(f"{row['id']}: not in global axes")
        found.setdefault(row["entity_ref"], {})[meta["component"]] = row["value"]
    return found


def resultant(envelope, model, basis):
    nodes = {n["id"]: [n["position"][a] for a in "xyz"] for n in model["nodes"]}
    at = {s["id"]: nodes[s["node"]] for s in model["supports"]}
    acts = actions(envelope, basis)
    if set(acts) != set(at):
        raise SystemExit(f"{basis}: supports with rows {sorted(acts)} are not the model's {sorted(at)}")
    force, moment = [0.0] * 3, [0.0] * 3
    for support, values in acts.items():
        f, m, r = [values[c] for c in FORCES], [values[c] for c in MOMENTS], at[support]
        lever = (r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0])
        for i in range(3):
            force[i] += f[i]
            moment[i] += m[i] + lever[i]
    scales = (max(abs(v[c]) for v in acts.values() for c in FORCES),
              max(abs(v[c]) for v in acts.values() for c in MOMENTS))
    return force, moment, scales


def compare(label, observed, expected, scale, misses, record):
    for i, (o, e) in enumerate(zip(observed, expected)):
        if e != 0.0:
            error = abs(o - e) / abs(e)
            record["relative"] = max(record.get("relative", 0.0), error)
            if error > RELATIVE:
                misses.append(f"{label}[{i}]: observed {o!r}, expected {e!r}, relative {error:.3e}")
        else:
            ratio = abs(o) / scale
            record["zero"] = max(record.get("zero", 0.0), ratio)
            if ratio > RELATIVE:
                misses.append(f"{label}[{i}]: observed {o!r} for zero, |obs|/scale {ratio:.3e}")


def values(records):
    return [r["value"] for r in records]


def main(argv):
    envelope = json.loads(Path(argv[0]).read_text(encoding="utf-8"))
    model = json.loads(Path(argv[1]).read_text(encoding="utf-8"))
    refs = json.loads(REFERENCES.read_text(encoding="utf-8"))
    misses, report = [], {}
    for case, expected in refs["case_resultants"].items():
        force, moment, (fs, ms) = resultant(envelope, model, case)
        record = report.setdefault(case, {})
        compare(f"{case} force", force, values(expected["support_action_force_N"]), fs, misses, record)
        compare(f"{case} moment", moment, values(expected["support_action_moment_about_origin_N_m"]), ms, misses, record)
    force, moment, (fs, ms) = resultant(envelope, model, "combination:RS-dSAM")
    record = report.setdefault("combination:RS-dSAM (EQ-5)", {})
    compare("RS-dSAM force", force, [0.0] * 3, fs, misses, record)
    compare("RS-dSAM moment", moment, [0.0] * 3, ms, misses, record)
    for combination, expected in refs["EQ-6"].items():
        force, moment, (fs, ms) = resultant(envelope, model, combination)
        record = report.setdefault(f"{combination} (EQ-6)", {})
        compare(f"{combination} force", force, values(expected["support_action_force_N"]), fs, misses, record)
        compare(f"{combination} moment", moment, values(expected["support_action_moment_about_origin_N_m"]), ms,
                misses, record)
    for label, record in report.items():
        print(f"{label}: largest relative {record.get('relative', 0.0):.3e}, zero ratio {record.get('zero', 0.0):.3e}")
    for miss in misses:
        print("MISS:", miss)
    print(f"{len(report)} checks, {len(misses)} misses")
    return 1 if misses else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
