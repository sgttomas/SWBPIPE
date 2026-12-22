"""Three independent transverse contacts. Only lifted rests transfer."""
import json
from math import isclose, isfinite, pi
from pathlib import Path


SECTION = {"E_Pa": 24e9, "OD_m": 0.1, "ID_m": 0.08, "nu": 0.25}
CONTACTS = {
    #                tip XYZ in m        initial gap (m)   active rate (N/m)
    "A": ("rest", [1, 0, 0],            0,                720000),
    "B": ("rest", [-1, 0, 0],           0,                860000),
    "C": ("gap", [0, 0, 1],             0.002,            910000),
}
LOADS = {
    "source": {"A": 850, "B": -1200, "C": -190},
    "target": {"A": -1450, "B": 750, "C": -1320},
}
SIGN = "Model +Y up. Applied and support forces act on pipe."
RULE = "PRD/CON-02"


def stiffness(xyz):
    length = sum(x*x for x in xyz)**0.5
    inertia = pi * (SECTION["OD_m"]**4 - SECTION["ID_m"]**4) / 64
    return 3 * SECTION["E_Pa"] * inertia / length**3


def solve(loads, omit=(), frozen=None):
    rows = {}
    for name, (kind, xyz, gap, rate) in CONTACTS.items():
        beam = stiffness(xyz)
        load = loads[name]
        if name in omit:
            rows[name] = {"state": "left out", "tip_y_m": load/beam}
            continue
        engaging, free = ("resting", "lifted off") if kind == "rest" else ("closed", "open")
        contact = load/beam < -gap if frozen is None else frozen[name]["state"] == engaging
        motion = (load-rate*gap)/(beam+rate) if contact else load/beam
        rows[name] = {
            "state": engaging if contact else free,
            "tip_y_m": motion,
            "support_Fy_N": -rate*(motion+gap) if contact else 0,
        }
    return rows


def check(data):
    assert data["model"] == "three arms" and data["sign"] and data["rule"] == "PRD/CON-02"
    assert data["subjects"] == ["d"] and data["tip_Fy_N"] == LOADS
    assert set(data["cases"]) == {"source", "target", "own"}
    for case, result in data["cases"].items():
        rows = result["tips"]
        assert set(rows) == set(CONTACTS), (case, rows.keys())
        assert result["loads"] == ("source" if case == "source" else "target"), case
        if case != "target":
            assert not result["omitted_rests"] and "source" not in result, case
        for name, (kind, xyz, gap, rate) in CONTACTS.items():
            row = rows[name]
            label = case, name
            applied = LOADS[result["loads"]][name]
            assert isclose(stiffness(xyz)*row["tip_y_m"], applied + row.get("support_Fy_N", 0)), label
            if name in result["omitted_rests"]:
                assert kind == "rest" and row["state"] == "left out", label
                assert set(row) == {"state", "tip_y_m"}, label
                continue
            assert set(row) == {"state", "tip_y_m", "support_Fy_N"}, label
            y, force = row["tip_y_m"], row["support_Fy_N"]
            assert isfinite(y) and isfinite(force) and force >= 0, label
            assert isclose(force, rate * max(0, -gap-y)), label
            states = ("lifted off", "resting") if kind == "rest" else ("open", "closed")
            assert row["state"] == states[force > 0] and (force > 0) == (y < -gap), label
    target = data["cases"]["target"]
    source, own = (data["cases"][case]["tips"] for case in ("source", "own"))
    assert target["source"] == "source" and target["omitted_rests"] == ["A"]
    assert source["A"]["state"] == "lifted off" and own["A"]["support_Fy_N"] > 0
    assert source["B"]["state"] == "resting" and source["C"]["state"] == "open"
    rows = target["tips"]
    assert rows["B"]["state"] == "lifted off" and rows["C"]["state"] == "closed"
    retained = solve(LOADS["target"], target["omitted_rests"], frozen=source)
    scale = max(abs(row["tip_y_m"]) for row in rows.values())
    for name, variant, multiple in (("A", own, 100), ("B", retained, 1), ("C", retained, 1)):
        expected = rows[name]["tip_y_m"]
        error = 1e-12 + max(1e-6 * abs(expected), 1e-8 * scale)
        assert abs(expected - variant[name]["tip_y_m"]) > multiple * error, name


def main():
    source = solve(LOADS["source"])
    omitted = [s for s in CONTACTS if CONTACTS[s][0] == "rest" and source[s]["state"] == "lifted off"]
    data = {
        "model": "three arms", "subjects": ["d"], "sign": SIGN, "rule": RULE,
        "section": SECTION, "root_fixed_xyz_m": [0, 0, 0],
        "contacts": {s: dict(kind=kind, tip_xyz_m=xyz, clearance_m=gap, rate_N_per_m=k)
                     for s, (kind, xyz, gap, k) in CONTACTS.items()},
        "tip_Fy_N": LOADS,
        "cases": {
            "source": dict(loads="source", omitted_rests=[], tips=source),
            "target": dict(loads="target", source="source", omitted_rests=omitted,
                           tips=solve(LOADS["target"], omitted)),
            "own": dict(loads="target", omitted_rests=[], tips=solve(LOADS["target"])),
        },
    }
    check(data)
    for result in data["cases"].values():
        for row in result["tips"].values():
            for key in row.keys() - {"state"}:
                row[key] = float(format(row[key], ".14g"))
    Path("expected.json").write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
