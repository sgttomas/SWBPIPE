"""Six cantilevers under identical case loads, DEL-02-03 (e, f)."""
import json
from math import isclose, isfinite, pi
from pathlib import Path


DESIGN, LOCK, OUT = "as designed", "locked", "left out"
KINDS = ("linear spring", "variable spring", "constant-effort hanger")
ARMS = {
    # Support at the tip of a horizontal arm. Root fixed at the origin.
    #               kind      tip XYZ (m)    Fy (N)    k (N/m)  cold Fy (N)
    "L1": (KINDS[0], [1, 0, 0],             -1800, 110000, 0),
    "L2": (KINDS[0], [-1, 0, 0],            -2100, 130000, 0),
    "V1": (KINDS[1], [0, 0, 1],             -1700,  80000, 640),
    "V2": (KINDS[1], [0, 0, -1],            -2000,  95000, 750),
    "C1": (KINDS[2], [0.6, 0, 0.8],         -1650,      0, 810),
    "C2": (KINDS[2], [-0.6, 0, -0.8],       -2200,      0, 970),
}
SECTION = {"E_Pa": 24e9, "OD_m": 0.1, "ID_m": 0.08, "nu": 0.25}
CASES = {
    "service": {s: DESIGN for s in ARMS},
    "maintenance": {s: LOCK if s.endswith("1") else OUT for s in ARMS},
    "reversed": {s: OUT if s.endswith("1") else LOCK for s in ARMS},
}
SIGN = "Model +Y up. Applied and support forces act on pipe."
RULE = "PRD/CON-02"


def stiffness(tip):
    length = sum(x*x for x in tip)**0.5
    inertia = pi * (SECTION["OD_m"]**4 - SECTION["ID_m"]**4) / 64
    return 3 * SECTION["E_Pa"] * inertia / length**3


def response(support, setting, keep_load=False):
    _, tip, load, rate, cold = ARMS[support]
    beam = stiffness(tip)
    applied = load + (cold if keep_load else 0)
    row = {"state": setting}
    if setting == LOCK:
        row.update(tip_y_m=0, support_Fy_N=-applied)
    elif setting == OUT:
        row.update(tip_y_m=applied/beam)
    else:
        movement = (applied + cold) / (beam + rate)
        row.update(tip_y_m=movement, support_Fy_N=cold-rate*movement)
    return row


def distinguish(case, name, variant, quantity, multiple):
    """Use the unperturbed case scale, never the erroneous model's."""
    scale = max(abs(r[quantity]) for r in case.values() if quantity in r)
    expected = case[name][quantity]
    allowance = {"tip_y_m": 1e-12, "support_Fy_N": 1e-4}[quantity]
    error = allowance + max(1e-6 * abs(expected), 1e-8 * scale)
    assert abs(expected - variant[quantity]) > multiple * error, (name, quantity)


def check(data):
    assert data["model"] == "six arms" and data["sign"] and data["rule"] == "PRD/CON-02"
    assert data["subjects"] == ["e", "f"] and data["settings"] == CASES
    assert set(data["cases"]) == {"service", "maintenance", "reversed"}
    for case, rows in data["cases"].items():
        settings = CASES[case]
        assert rows.keys() == settings.keys() == ARMS.keys(), (case, rows.keys())
        for name, (kind, tip, load, rate, cold) in ARMS.items():
            assert {choices[name] for choices in CASES.values()} == {DESIGN, LOCK, OUT}, name
            setting, row = settings[name], rows[name]
            assert row["state"] == setting, (case, name, "state")
            assert set(row) == ({"tip_y_m", "state"} if setting == OUT
                                else {"tip_y_m", "state", "support_Fy_N"}), (case, name)
            assert all(isfinite(x) for key, x in row.items() if key != "state"), (case, name)
            # Force balance is independent of how the support law was solved.
            assert isclose(stiffness(tip)*row["tip_y_m"], load + row.get("support_Fy_N", 0)), (case, name)
            if setting == LOCK:
                assert row["tip_y_m"] == 0, name
            if setting == DESIGN:
                assert row["tip_y_m"] and row["support_Fy_N"], name
                assert (cold > 0) == (kind != "linear spring"), name
                assert (rate > 0) == (kind != "constant-effort hanger"), name
                continue
            distinguish(rows, name, response(name, DESIGN), "tip_y_m", 100)
            if cold:
                # An erroneous extra applied cold force changes the lock reaction
                # or the omitted spring's node movement, respectively.
                key = "support_Fy_N" if setting == LOCK else "tip_y_m"
                distinguish(rows, name, response(name, setting, keep_load=True), key, 1)
        for kind in KINDS:
            pair = [s for s in ARMS if ARMS[s][0] == kind]
            assert len(pair) == 2, kind
            if case != "service":
                assert {settings[s] for s in pair} == {OUT, LOCK}, (case, kind)
                for s, other in (pair, pair[::-1]):
                    wrong = response(s, settings[other])
                    distinguish(rows, s, wrong, "tip_y_m", 1)
                    # Applying either choice to both would also change load presence.
                    assert ("support_Fy_N" in rows[s]) != ("support_Fy_N" in wrong), s
                    if settings[s] == LOCK:
                        distinguish(rows, s, {"support_Fy_N": 0}, "support_Fy_N", 1)
                    else:
                        assert wrong["support_Fy_N"] != 0, s


def main():
    data = {
        "model": "six arms", "subjects": ["e", "f"], "sign": SIGN, "rule": RULE,
        "section": SECTION, "root_fixed_xyz_m": [0, 0, 0],
        "arms": {s: dict(kind=kind, tip_xyz_m=xyz, tip_Fy_N=p, rate_N_per_m=k, cold_Fy_N=f)
                 for s, (kind, xyz, p, k, f) in ARMS.items()},
        "settings": CASES,
        "cases": {case: {s: response(s, mode) for s, mode in settings.items()}
                  for case, settings in CASES.items()},
    }
    check(data)
    for rows in data["cases"].values():
        for row in rows.values():
            for key in row.keys() - {"state"}:
                row[key] = float(format(row[key], ".14g"))
    Path("expected.json").write_text(json.dumps(data, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
