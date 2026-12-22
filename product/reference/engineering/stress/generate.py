"""Free-body cuts of two invented cantilevers, DEL-02-04(d,e,f)."""
import json
from math import atan2, cos, hypot, isclose, isfinite, pi, sin

PIPE = dict(OD_m=0.20, wall_m=0.012, mill_m=0.001, corrosion_m=0.002,
            E_Pa=188e9, nu=0.26, factor_y=1.35, factor_z=1.85)
BASES = ("nominal", "reduced")
PARTS = ("hoop_inside", "radial_inside", "longitudinal_pressure", "axial",
         "bending", "torsional", "shear", "total_longitudinal", "intensified")
L, JUMP, R = 4.0, 1.55, 2.0
BAND = 0.008  # m along centreline
# Tip axial force, tip transverse force, distributed intensity, interior force,
# tip torque, tip bending couple and pressure, in the axes described below.
LOADS = {
    "A": [-31000, 750, -1000, 3150, 240, 8000, 2e6],
    "B": [9500, -1130, 1000, -2780, 240, -7500, 8e5],
}
LOADS["dry"] = LOADS["A"][:-1] + [0]
TIP = [-4000, 3000, 2000]  # global couple on quarter bend, N m
SUMS = {
    "difference": ("algebraic", {"A": 1, "B": -1}),
    "nested": ("algebraic", {"difference": 1.25, "B": 0.6}),
    "absolute": ("absolute", {"difference": 1.25, "B": -0.85}),
    "rss": ("rss", {"difference": 1.25, "B": -0.85}),
}
ENVELOPES = {"pair": ["A", "B"], "all": ["pair", "dry", *SUMS]}
ENDS = {"i": 0, "before": JUMP, "after": JUMP, "j": L}
COLUMNS = ("pressure_Pa", "N_N", "Vy_N", "Vz_N", "T_Nm", "My_Nm", "Mz_Nm")


def combine(method, factors, rows):
    operation = {"algebraic": sum, "absolute": lambda xs: sum(map(abs, xs)),
                 "rss": lambda xs: hypot(*xs)}[method]
    size = len(rows[next(iter(factors))])
    return [operation([k*rows[name][i] for name, k in factors.items()]) for i in range(size)]


def cuts(x, before=False):
    """On the positive cut face. Transverse loading follows y + 0.75 z."""
    d = L - x
    arm = max(0.0, JUMP - x)
    rows = {}
    for name, (n, f, q, point, t, m, p) in LOADS.items():
        v = f + q*d + (point if x < JUMP or before else 0)
        moment = m + f*d + q*d*d/2 + point*arm
        rows[name] = [p, n, v, 0.75*v, t, -0.75*moment, moment]
    for name, (method, factors) in SUMS.items():
        if method == "algebraic":
            rows[name] = combine(method, factors, rows)
    return rows


def recover(row, basis, pipe=PIPE):
    p, n, vy, vz, torque, my, mz = row
    ro = pipe["OD_m"]/2
    nominal = pipe["wall_m"]
    reduced = nominal - pipe["mill_m"] - pipe["corrosion_m"]
    ri = ro - (nominal if basis == "nominal" else reduced)
    area = pi*(ro**2 - ri**2)
    inertia = area*(ro**2 + ri**2)/4
    cap = p*pi*(ro - reduced)**2
    nu = pipe["nu"]
    sv = ((3+2*nu)*ro**2 + (1+2*nu)*ri**2)/(4*(1+nu)*inertia)
    axial, pressure = n/area, cap/area
    return [p*(ro**2+ri**2)/(ro**2-ri**2), -p, pressure, axial,
            hypot(my, mz)*ro/inertia, torque*ro/(2*inertia), sv*hypot(vy, vz),
            axial + pressure, hypot(pipe["factor_y"]*my, pipe["factor_z"]*mz)*ro/inertia,
            (n+cap)/area]


def stresses(name, rows, basis):
    if name in rows:
        return recover(rows[name], basis)
    method, factors = SUMS[name]
    return combine(method, factors,
                   {k: recover(rows[k], basis)[:9] for k in factors})


def turns(name):
    """One bending maximum on each open piece. See README for concavity."""
    method, factors = SUMS.get(name, ("algebraic", {}))
    if method == "algebraic":
        factors = {name: 1}

    def slope(x, left):
        values = cuts(x, left)
        total = 0
        for k, f in factors.items():
            v, m = values[k][2], values[k][6]
            # Minus derivative of |M|, or of half the squared RSS.
            total += f*f*m*v if method == "rss" else abs(f)*v*(1 if m > 0 else -1)
        return total

    result = {}
    for label, a, b in (("first", 0, JUMP), ("second", JUMP, L)):
        left = b == JUMP
        for k in factors:
            (v0, m0), (v1, m1) = [(r[2], r[6]) for r in (cuts(a, left)[k], cuts(b, left)[k])]
            # dV/dx = -d²M/dx². Prove sign and strict concavity even for M².
            curvature = (v1-v0)/(b-a)
            assert min(m0*curvature, m1*curvature) > max(v0*v0, v1*v1), k
        assert slope(a, left) < 0 < slope(b, left), name
        for _ in range(60):
            mid = (a+b)/2
            if slope(mid, left) < 0:
                a = mid
            else:
                b = mid
        result[label] = (a+b)/2
    return result


def table(name, places, signed):
    """The station names index the cut, each stress and every governing place."""
    output = {"places_m": places}
    rows = {place: signed(x, place == "before") for place, x in places.items()}
    if name in rows["i"]:
        if name != "bend":
            # The stationary quadratic moment has exactly zero shear.
            for label in ("first", "second"):
                rows[label][name][2:4] = [0, 0]
        output["signed_cuts"] = {key: values[name] for key, values in rows.items()}
    for basis in BASES:
        values = {key: stresses(name, r, basis) for key, r in rows.items()}
        greatest = {}
        for i, part in enumerate(PARTS):
            high = max(values, key=lambda s: values[s][i])
            flat = all(row[i] == values[high][i] for row in values.values())
            greatest[part] = "any" if flat else high
        output[basis] = {"Pa": values, "greatest": greatest}
    return output


def elbow(x, _before):
    theta = x/R
    c, s = (0, 1) if theta == pi/2 else (cos(theta), sin(theta))
    mx, my, mz = TIP
    torque = 0 if x == R*atan2(-mx, my) else mx*c+my*s
    return {"bend": [0, 0, 0, 0, torque, -mx*s+my*c, mz]}


def envelopes(tables):
    """Compare corresponding end, jump and peak rows. Retain the original source."""
    result = {}
    for name, operands in ENVELOPES.items():
        result[name] = {}
        for basis in BASES:
            data = {}
            for station in (*ENDS, "greatest"):
                pairs = []
                for i, part in enumerate(PARTS):
                    candidates = []
                    for source in operands:
                        if source in result:
                            candidates.extend(result[source][basis][station][i])
                            continue
                        item = tables[source][basis]
                        key = item["greatest"][part] if station == "greatest" else station
                        value = item["Pa"]["i" if key == "any" else key][i]
                        candidates.append([value, source, key])
                    pairs.append([fn(candidates, key=lambda v: v[0]) for fn in (min, max)])
                data[station] = pairs
            result[name][basis] = data
    return result


def separated(expected, wrong, largest, physical=False):
    error = 0.1 + max(abs(expected)*1e-6, largest*1e-8)
    diff = abs(expected-wrong)
    assert (diff >= 100*error if physical else diff > error), (expected, wrong, error)


def check(tables, env):
    assert set(tables) == {*LOADS, *SUMS, "bend"}
    for name, case in tables.items():
        scale = max(abs(v) for b in BASES for row in case[b]["Pa"].values() for v in row)
        signed = name not in ("absolute", "rss")
        stations = case["places_m"]
        assert set(stations) == ({"i", "j", "turn"} if name == "bend" else {*ENDS, "first", "second"})
        if signed:
            assert set(case["signed_cuts"]) == set(stations)
            for key, cut in case["signed_cuts"].items():
                assert len(cut) == len(COLUMNS) and all(map(isfinite, cut)), (name, key)
        for basis in BASES:
            values, peaks = case[basis]["Pa"], case[basis]["greatest"]
            assert set(peaks) == set(PARTS) and set(values) == set(stations), (name, basis)
            for key, row in values.items():
                assert len(row) == (10 if signed else 9) and all(map(isfinite, row)), (name, key)
                if signed:
                    assert row[2] + row[3] == row[7] and isclose(row[7], row[9], abs_tol=1e-8)
                for i, part in enumerate(PARTS):
                    peak = peaks[part]
                    assert peak == "any" or values[peak][i] >= row[i], (name, key, part)
            for i in (4, 8):
                key = peaks[PARTS[i]]
                x, peak = stations[key], values[key][i]
                assert 0 < x < stations["j"]
                for other, row in values.items():
                    if other != key:
                        separated(peak, row[i], scale)
                # Outside the band, include its boundaries, all stationary
                # competitors, both jump limits and the five reporting stations.
                for pos in (x-BAND, x+BAND, *(stations["j"]*j/4 for j in range(5))):
                    assert abs(x-pos) >= BAND-1e-14, (name, pos)
                    rows = elbow(pos, False) if name == "bend" else cuts(pos)
                    separated(peak, stresses(name, rows, basis)[i], scale)
                if name in SUMS:
                    method, factors = SUMS[name]
                    maxima = {}
                    for source in factors:
                        operand = tables[source]
                        where = operand[basis]["greatest"][PARTS[i]]
                        maxima[source] = operand[basis]["Pa"][where]
                        pos = operand["places_m"][where]
                        assert abs(pos-x) > BAND
                        separated(peak, stresses(name, cuts(pos), basis)[i], scale)
                    separated(peak, combine(method, factors, maxima)[i], scale)
            if name == "bend":
                assert peaks["torsional"] == "j" and abs(values["i"][5]) > values["j"][5]
                continue
            # The two operands need opposite one-sided values to govern shear.
            assert peaks["shear"] in ("before", "after")
            if name in ("A", "B"):
                side, wrong = ("after", "before") if name == "A" else ("before", "after")
                assert peaks["shear"] == side
                separated(values[side][6], max(r[6] for s, r in values.items() if s != side), scale)
            if name in SUMS:
                method, terms = SUMS[name]
                if signed:
                    wrong = combine(method, terms, {k: tables[k][basis]["Pa"]["after"] for k in terms})
                    for i in (4, 6, 8):
                        separated(values["after"][i], wrong[i], scale)
                else:
                    row = values["i"]
                    separated(row[7], row[2]+row[3], scale)
            if name == "A":
                for key, row in values.items():
                    dry = tables["dry"][basis]["Pa"][key]
                    assert row[3] == dry[3] and dry[7] == dry[3] and dry[2] == 0
                    for wrong in (dry[7], row[7]+row[2]):
                        separated(row[7], wrong, scale, physical=True)
                assert all(values["after"][i] for i in (3, 4, 5, 6))
                cut = case["signed_cuts"]["i"]
                separated(values["i"][8], values["i"][4], scale, True)
                for factor in ("factor_y", "factor_z"):
                    separated(values["i"][8], recover(cut, basis, {**PIPE, factor: 1})[8], scale, True)
                if basis == "reduced":
                    for field in ("mill_m", "corrosion_m"):
                        separated(values["i"][4], recover(cut, basis, {**PIPE, field: 0})[4], scale, True)
                    separated(values["i"][4], case["nominal"]["Pa"]["i"][4], scale, True)
    for basis in BASES:
        for station, pairs in env["all"][basis].items():
            assert len(pairs) == len(PARTS)
            for i, (low, high) in enumerate(pairs):
                pool = {}
                for name in (*LOADS, *SUMS):
                    item = tables[name][basis]
                    key = item["greatest"][PARTS[i]] if station == "greatest" else station
                    pool[name] = item["Pa"]["i" if key == "any" else key][i]
                assert low[1] == min(pool, key=pool.get) and low[0] == min(pool.values())
                assert high[1] == max(pool, key=pool.get) and high[0] == max(pool.values())


def clean(obj):
    if isinstance(obj, dict):
        return {k: clean(v) for k, v in obj.items()}
    if isinstance(obj, (tuple, list)):
        return [clean(v) for v in obj]
    if isinstance(obj, float):
        return float(format(obj, ".13g")) if obj else 0
    return obj


def render(value, indent=""):
    # Group the components of a station on a single line.
    if not isinstance(value, dict):
        return json.dumps(value, allow_nan=False)
    child = indent + "  "
    rows = [child + json.dumps(k) + ": " + render(v, child) for k, v in value.items()]
    return "{\n" + ",\n".join(rows) + "\n" + indent + "}"


def identify(data):
    assert data["value_rule"] == "CON-02" and data["peak_band_m"] > 0
    assert data["stress_columns_Pa"] == PARTS and len(set(PARTS)) == 9
    assert data["additional_signed_control_Pa"] == "wall_membrane"
    assert data["cut_columns_local"] == COLUMNS and data["sign"] and data["actions"]
    assert data["quarter_bend"]["case"] == "bend"
    for kind in ("cases", "combinations", "envelopes"):
        assert data["line"][kind], kind
    assert set(data["line"]["cases"]) == {"A", "B", "dry"}
    for name, (method, terms) in data["line"]["combinations"].items():
        assert method in {"algebraic", "absolute", "rss"} and terms, name
        assert set(terms) <= data["tables"].keys() and all(map(isfinite, terms.values())), name
    for name, target in data["envelope_pairs_Pa_source_place"].items():
        assert data["line"]["envelopes"][name]
        for basis in BASES:
            for place, pairs in target[basis].items():
                for i, pair in enumerate(pairs):
                    for v, source, key in pair:
                        row = data["tables"][source][basis]
                        assert v == row["Pa"]["i" if key == "any" else key][i], (name, basis, place, i)


def main():
    tables = {k: table(k, {**ENDS, **turns(k)}, cuts) for k in (*LOADS, *SUMS)}
    bend = {"i": 0, "j": R*pi/2, "turn": R*atan2(-TIP[0], TIP[1])}
    tables["bend"] = table("bend", bend, elbow)
    env = envelopes(tables)
    check(tables, env)
    data = {
        "pipe": PIPE, "end_i": "clamped at origin", "value_rule": "CON-02",
        "line": {"length_m": L, "jump_m": JUMP, "x": [0.6, 0.8, 0], "z": [0, 0, 1],
                 "load_columns": ["N_N", "F_N", "q_N_per_m", "P_N", "T_Nm", "M_Nm", "pressure_Pa"],
                 "cases": LOADS, "combinations": SUMS, "envelopes": ENVELOPES},
        "quarter_bend": {"radius_m": R, "plane": "XY", "case": "bend", "tip_XYZ_Nm": TIP},
        "sign": "Normal tension positive. Torque and torsion positive right-handed about local x.",
        "actions": "Material toward j on material toward i, member axes. N excludes pressure.",
        "cut_columns_local": COLUMNS, "stress_columns_Pa": PARTS,
        "additional_signed_control_Pa": "wall_membrane",
        "peak_band_m": BAND, "absolute_peak_override": {"bend": {"torsional": "i"}},
        "tables": tables, "envelope_pairs_Pa_source_place": env,
    }
    identify(data)
    with open("expected.json", "w", encoding="utf-8") as out:
        out.write(render(clean(data)) + "\n")


if __name__ == "__main__":
    main()
