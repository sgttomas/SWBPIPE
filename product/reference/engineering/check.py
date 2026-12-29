"""Reproduce the independent engineering packages without any product inputs."""
import ast
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parent
SUPPORTS = {
    "contact": "abgh", "snubber": "ci", "lifted": "d", "springs": "ef",
    "restraints": "i", "sizing": "j",
}
LOADS = {"cancellation": "j", "span": "ig", "balance": "g", "snubber": "g",
         "conditions": "che", "wind": "ag", "weight": "bg", "stress": "def",
         "combinations": "ef", "omissions": "ef", "component_weight": "b"}
PACKAGES = tuple(dict.fromkeys((*LOADS, *SUPPORTS)))
MODULES = {"fractions", "itertools", "json", "math", "pathlib"}


def coverage(declarations):
    fields(declarations, PACKAGES, "reference packages")
    if set().union(*LOADS.values()) != set("abcdefghij"):
        raise ValueError("incomplete DEL-02-04 subject inventory")
    if set().union(*(declarations[k] for k in SUPPORTS)) != set("abcdefghij"):
        raise ValueError("incomplete DEL-02-03 subject inventory")


def fields(row, keys, path):
    difference = row.keys() ^ set(keys)
    if difference:
        raise ValueError(f"{path} missing or unexpected {sorted(difference)}")


def expect(row, path, **values):
    for key, value in values.items():
        if key not in row or type(row[key]) is not type(value) or row[key] != value:
            raise ValueError(f"{path}.{key} expected {value!r}")


def identify_beams(name, data):
    """Require complete published quantities even if a generator is edited too."""
    expect(data["basis"], name, rule="PRD CON-02", axes="model XYZ", section="nominal",
           sign="forces on pipe, right-handed moments and rotations")
    if name == "cancellation":
        expect(data["basis"], name, member_sign="i and j are actions on the member at its first and last ends")
        fields(data["cases"], ("tip.+1", "tip.-1", "joint.+1", "joint.-1"), name)
        for key, case in data["cases"].items():
            kind, sign = key.split(".")
            path = f"{name}.{key}"
            answer = case["expected"]
            required = {"A.Ry_N", "A.Rz_Nm", "B.rz_rad"}
            if kind == "tip":
                required.update(("B.Fy_N", "B.uy_m"))
            else:
                required.update(("B.Mz_Nm", "B.Ry_N", "C.Ry_N", "C.Rz_Nm"))
                required.update(f"{m}.{end}.{q}" for m in ("AB", "BC")
                                for end in ("i", "j") for q in ("Fy_N", "Mz_Nm"))
                if case["equivalent_joint_loads"] != {"AB.j.Mz_Nm": -1e80, "BC.i.Mz_Nm": 1e80}:
                    raise ValueError(f"{path} opposing moments")
            fields(answer, required, path)
            if (case["model"] != kind or data["models"][kind]["pipe"]["axis"] != "+X"
                    or case["cancelling_first"] != [1e80, -1e80, int(sign)]):
                raise ValueError(f"{path} input order, model or direction")
    elif name == "span":
        expect(data["basis"], name, member_sign="right acts on left, minus and plus denote limits from smaller and larger x")
        fields(data["cases"], ("Euler-Bernoulli", "Timoshenko"), name)
        for theory, case in data["cases"].items():
            required = {"A.uy_m", "A.rz_rad", "B.uy_m", "B.rz_rad", "A.Ry_N",
                        "A.Rz_Nm", "applied.Fy_N", "applied.Mz_about_A_Nm"}
            required.update(f"AB.{station}.{q}" for station in ("A+", "B-", "load-", "load+")
                            for q in ("Fy_N", "Mz_Nm"))
            fields(case["expected"], required, theory)
            if (case["model"] != theory or data["models"][theory]["bending"] != theory
                    or case["member"] != "AB" or case["source"] != "point"
                    or case["x_from_A_m"] * case["Fy_N"] != case["expected"]["applied.Mz_about_A_Nm"]):
                raise ValueError(f"{theory} point source or placement")
    elif name == "balance":
        fields(data["cases"], ("offset", "transported", "edited"), name)
        nodes = data["models"]["elbow"]["nodes_m"]
        for key, case in data["cases"].items():
            expect(case, key, model="elbow")
            sources = ("central", "other", "adjusted") if key == "transported" else ("tip", "point", "couple")
            fields(case["sources"], sources, key)
            fields(case["applied"], ("F_N", "M_P_Nm"), key)
            fields(case["support_A"], ("F_N", "couple_Nm", "M_P_Nm"), key)
            for source, row in case["sources"].items():
                fields(row, ("node", "XYZ_m", "F_N", "couple_Nm", "M_P_Nm"), f"{key}.{source}")
                if row["XYZ_m"] != nodes[row["node"]]:
                    raise ValueError(f"{key}.{source} application point")
            for field in ("F_N", "M_P_Nm"):
                total = list(map(sum, zip(*(r[field] for r in case["sources"].values()), strict=True)))
                if total != case["applied"][field] or total != [-x for x in case["support_A"][field]]:
                    raise ValueError(f"{key} source sum {field}")


def identify_snubbers(data):
    expect(data, "snubber", basis="PRD CON-02, XYZ, support on pipe, right-handed moments")
    fields(data["cases"], ("marked", "reverse", "unmarked"), "snubber")
    model = data["model"]
    devices = model["snubbers"]
    fields(devices, ("B", "C"), "snubber model")
    fields(model["contact"], ("D", "E", "F"), "contact model")
    for key, case in data["cases"].items():
        marked = key != "unmarked"
        expected = {"D": "open", "E": "lifted", "F": "out of contact"}
        expected.update({node: "acted" if marked else "did not act" for node in devices})
        fields(case["states"], expected, key)
        fields(case["movement_m"], expected, key)
        fields(case["supports"], set(expected) | {"A"}, key)
        for node, state in expected.items():
            if case["marked"] != marked or case["states"][node] != state:
                raise ValueError(f"{key}.{node} expected {state}")
        for node, row in case["supports"].items():
            required = {"F_N", "couple_Nm", "M_P_Nm"}
            if node in devices:
                required.update(("local_F_N", "local_couple_Nm", "magnitude_N"))
                if marked:
                    required.add("start_m")
            fields(row, required, f"{key}.{node}")
        for source, row in case["sources"].items():
            fields(row, ("point_m", "F_N", "couple_Nm", "M_P_Nm", "resisted"), f"{key}.{source}")
            if row["resisted"] != (marked and source.startswith("occasional.")):
                raise ValueError(f"{key}.{source} occasional load identity")


def check_combinations(data):
    """Re-form each column from the published operands at their printed precision."""
    expect(data, "combinations", criterion="PRD CON-02", columns=["x", "y", "z", "magnitude"],
           basis="nominal, support on pipe, right-hand moments",
           member_sign="AB.i and AB.j are actions on the A portion by the B portion",
           large_place="anchor A, model X, force on pipe in N")
    fields(data["large"], ("adjacent", "cancelling"), "large")
    for name, row in data["large"].items():
        values = zip(row["operands_Fx_N"], row["factors"], strict=True)
        result = math.fsum(f*k for f, k in values)
        if not result or result != row["algebraic_Fx_N"] or max(row["factors"]) != 2**53:
            raise ValueError(f"large.{name} lost residual or factor")
    fields(data["supplied"], ("contact", "snubber"), "supplied")
    beam = data["beam"]
    fields(beam["operations"], ("difference", "signed", "absolute", "rss"), "beam sums")
    fields(beam["envelopes"], ("pair", "named", "with_sums"), "beam envelopes")
    groups = [(beam, beam["operations"])]
    for model, group in data["supplied"].items():
        ids = "NT" if model == "contact" else "BC"
        keys = {f"{key}.{frame}.F_N" for key in ids for frame in ("XYZ", "local")}
        fields(group["envelope"], keys, model)
        for source, values in group["rows"].items():
            fields(values, keys, source)
        groups.append((group, {method: (method, group["factors"])
                               for method in ("algebraic", "absolute", "rss")}))
    for group, sums in groups:
        rows = group["rows"]
        base = group["inputs_F_N_M_Nm"] if group is beam else group["factors"]
        fields(rows, set(base) | set(sums), "combination rows")
        quantities = rows[next(iter(base))]
        if group is beam:
            keys = {f"{place}.{axes}.{kind}" for place in ("AB.i", "AB.j", "anchor.A")
                    for axes in ("XYZ", "local") for kind in ("F_N", "M_Nm")}
            fields(quantities, keys | {"B.u_m", "B.rotation_rad"}, "beam quantities")
        for source, values in rows.items():
            fields(values, quantities, source)
        for name, (method, factors) in sums.items():
            for place, vector in rows[name].items():
                operands = [[k*v for v in rows[source][place]] for source, k in factors.items()]
                columns = list(zip(*operands, strict=True))
                if method == "algebraic":
                    result = [math.fsum(v) for v in columns[:3]]
                    result.append(math.hypot(*result))
                elif method == "absolute":
                    result = [math.fsum(map(abs, v)) for v in columns]
                elif method == "rss":
                    result = [math.hypot(*v) for v in columns]
                else:
                    raise ValueError(f"{name} method {method}")
                unit = place.rsplit("_", 1)[1]
                floor = {"N": 1e-4, "Nm": 1e-4, "m": 1e-12, "rad": 1e-12}[unit]
                scale = max(abs(v) for key, values in rows[name].items()
                            if key.endswith("_" + unit) for v in values)
                for i, (actual, derived) in enumerate(zip(vector, result, strict=True)):
                    if abs(actual-derived) > floor + max(1e-6 * abs(actual), 1e-8 * scale):
                        raise ValueError(f"{name}.{place}[{i}] differs from published operands")


def check_omissions(records):
    """Reconcile omissions by case and support, after independent reproduction."""
    data = records["omissions"]
    originals = data["originals_Fy_N"]
    fields(originals["springs"], records["springs"]["arms"], "omitted spring population")
    fields(originals["lifted"], ("A",), "omitted rest population")
    exclusions = set()
    for package, supports in originals.items():
        for support, example in supports.items():
            names = ("source", "target", "own") if package == "lifted" else ("maintenance", "reversed")
            fields(example["cases"], names, f"{package}.{support}")
            for case, row in example["cases"].items():
                path = f"{package}.{case}.{support}"
                source = records[package]["cases"][case]
                actual = source["tips"][support] if package == "lifted" else source[support]
                expected = {"state": actual["state"]}
                if actual["state"] == "left out":
                    exclusions.add(path)
                else:
                    expected["values"] = [actual["support_Fy_N"]]
                if row != expected:
                    raise ValueError(f"{path} inconsistent state or load")
    if exclusions != {*records["combinations"]["exclusions"], "lifted.target.A"}:
        raise ValueError(f"incomplete omitted support identities {exclusions}")
    if originals["lifted"]["A"]["target_source"] != records["lifted"]["cases"]["target"]["source"]:
        raise ValueError("lifted.target.A lost source case")


def support_inventory(path, group, states, envelopes, *, seat=False):
    methods = {"algebraic", "absolute", "SRSS"}
    sums = set(methods)
    if seat:
        sums.update(("difference", "zero", "empty_sum", "nested"))
        sums.update(method + "_out" for method in methods)
    fields(group["cases"], states, path + ".cases")
    fields(group["sums"], sums, path + ".sums")
    fields(group["envelopes"], envelopes, path + ".envelopes")
    fields(group["results"], sums.union(envelopes), path + ".results")
    rows = {**group["cases"], **group["results"]}
    width = 4 if seat else 1
    states = states.copy()
    for name in sums:
        method, factors = group["sums"][name]
        tag = name.removesuffix("_out")
        if method != (tag if tag in methods else "algebraic"):
            raise ValueError(f"{path}.{name} incorrect method")
        if not factors or not factors.keys() <= states.keys() | sums:
            raise ValueError(f"{path}.{name} missing or unknown operand")
        states[name] = "left out" if name == "empty_sum" or name.endswith("_out") else "formed"
    for name, state in states.items():
        row = rows[name]
        label = f"{path}.{name}"
        expect(row, label, state=state)
        keys = {"state"}
        if name in sums:
            keys.add("omissions")
        if state != "left out":
            keys.add("values")
        fields(row, keys, label)
        if "values" in row and len(row["values"]) != width:
            raise ValueError(f"{label} wrong component count")
    for name in envelopes:
        state = "empty" if name in ("empty", "nested_empty") else "envelope"
        check_bounds(rows, rows[name], state, width, f"{path}.{name}")
    return rows


def check_bounds(rows, row, state, width, label):
    expect(row, label, state=state)
    keys = {"state", "gaps"}
    if state != "empty":
        keys.add("bounds")
        if width == 4:
            keys.add("mixed_by_frame")
    fields(row, keys, label)
    if state == "empty":
        return
    if len(row["bounds"]) != width or any(len(pair) != 2 for pair in row["bounds"]):
        raise ValueError(f"{label} missing extreme")
    for i, pair in enumerate(row["bounds"]):
        for value, source in pair:
            if "values" not in rows.get(source, {}) or rows[source]["values"][i] != value:
                raise ValueError(f"{label} invalid governing source {source}")


def identify_omissions(data):
    expect(data, "omissions", rule="PRD CON-02", axes="model XYZ, support on pipe, right-handed moments",
           S_local_axes=["+Y", "+X", "-Z"], columns=["Fy_N", "Mz_Nm", "F1_N", "M3_Nm"])
    originals = data["originals_Fy_N"]
    fields(originals, ("springs", "lifted"), "omissions.originals_Fy_N")
    fields(originals["springs"], "L1 L2 V1 V2 C1 C2".split(), "omissions.springs")
    for support, group in originals["springs"].items():
        first = support.endswith("1")
        states = {"maintenance": "locked" if first else "left out",
                  "reversed": "left out" if first else "locked"}
        support_inventory("springs." + support, group, states, ("pair",))
    fields(originals["lifted"], ("A",), "omissions.lifted")
    support_inventory("lifted.A", originals["lifted"]["A"],
                      {"source": "lifted off", "target": "left out", "own": "resting"}, ("bearing", "zero"))
    states = dict(A="locked", B="left out", C="locked", D="left out", Z="locked")
    rows = support_inventory("S", data["S"], states, ("positive", "negative", "empty", "nested_empty",
                             "nested_positive", "real_zero", "formed_zero", "both"), seat=True)
    controls = data["controls"]
    invalid = ("missing result", "failed solve", "unformed operand", "absent support")
    for key in ("invalid", "rejected_sums_and_envelopes"):
        fields(controls[key], invalid, "controls." + key)
    for reason in invalid:
        expect(controls["invalid"][reason], reason, state=reason)
        expect(controls["rejected_sums_and_envelopes"][reason], reason,
               state="unformed operand", reason=reason, operand=reason)
    summaries = ("positive", "negative", "empty", "only_omissions", "actual_zero", "computed_zero", "all")
    for key in ("automatic_inputs", "automatic"):
        fields(controls[key], summaries, "controls." + key)
    for name in summaries:
        state = "empty" if name in ("only_omissions", "empty") else "summary"
        check_bounds(rows, controls["automatic"][name], state, 4, "automatic." + name)


def shared_rows(records):
    """Check independently generated operands after both reproductions."""
    data = records["combinations"]
    if set(data["exclusions"].values()) != {"left out"}:
        raise ValueError("invalid spring exclusion")
    for model in ("contact", "snubber"):
        group = data["supplied"][model]
        for name in group["factors"]:
            for key, values in group["rows"][name].items():
                node, frame, _ = key.split(".")
                if model == "contact":
                    row = records[model]["cases"]["inclined"][name]["supports"][node]["force_N"]
                    components = row["local" if frame == "local" else "model"]
                    magnitude = row["magnitude"]
                else:
                    row = records[model]["cases"][name]["supports"][node]
                    components = row["local_F_N" if frame == "local" else "F_N"]
                    magnitude = row["magnitude_N"]
                if values != [*components, magnitude]:
                    raise ValueError(f"{model}.{name}.{key} supplied load differs")


def identify_contact(data):
    expect(data, "contact", criterion="PRD CON-02", model_axes="X,Y,Z", local_axes="e1,e2,e3",
           signs="support on pipe, positive along axis, right-handed moments")
    frames = "skew skew-down parallel antiparallel up-X directed-anchor".split()
    cases = {key: ["tip"] for key in frames}
    cases.update(gap=["clear", "close"], inclined=["slide", "hold", "lift"],
                 confined=["on", "off", "override", "lift"])
    fields(data["models"], cases, "contact models")
    fields(data["cases"], cases, "contact cases")
    states = {"gap": ("open", "closed"), "rest": ("resting", "lifted off"),
              "friction": ("holding", "sliding", "out of contact", "disabled in contact")}
    for model, names in cases.items():
        kinds = data["models"][model]["supports"]
        changing = {k: v.split()[0] for k, v in kinds.items() if v.split()[0] in states}
        fields(data["cases"][model], names, model)
        for name, case in data["cases"][model].items():
            path = f"{model}.{name}"
            fields(case["states"], changing, path)
            fields(case["supports"], kinds, path)
            for key, kind in changing.items():
                if case["states"][key] not in states[kind]:
                    raise ValueError(f"{path}.{key} invalid {kind} state")
            for key, row in case["supports"].items():
                fields(row, ("force_N", "couple_Nm", "about_P_Nm"), f"{path}.{key}")
                for vector in row.values():
                    fields(vector, ("model", "local", "magnitude"), f"{path}.{key}")


def identify_restraints(data):
    expect(data, "restraints", case="static", rule="CON-02", axes="XYZ, local e1 e2 e3", action="support on pipe")
    fields(data["mixed"], "anchor guide stop linear variable constant gap rest friction pair imposed prescribed unmarked".split(), "mixed")
    fields(data["range"], ("range_subnormal_component", "range_scaled_underflow",
                           "range_max_finite", "range_tiny_third"), "range")
    fields(data["overflow"], ("B", "C", "O_reaction_N", "O_moment_Nm"), "overflow")
    fields(data["arms"], "CDE", "nonlinear arms")
    for key, kind, state in (("C", "rest", "lifted"), ("D", "gap", "open"), ("E", "friction", "out_of_contact")):
        expect(data["arms"][key], key, kind=kind, state=state)
    for name, row in data["mixed"].items():
        fields(row["supports"], ("B1", "B2") if name in ("pair", "prescribed") else ("B1",), name)
        tip = row["supports"]["B1"]
        if name == "unmarked":
            expect(tip, name, acted=False)
        elif name in ("gap", "rest", "friction"):
            expect(tip, name, state={"gap": "closed", "rest": "resting", "friction": "holding"}[name])


def identify_supports(name, data):
    expect(data, name, rule="PRD/CON-02")
    if name == "sizing":
        if "on pipe along H" not in data["sign"]:
            raise ValueError("sizing sign")
        fields(data["schedules"], ("inclined", "vertical", "large", "own", "dependent"), name)
        for key in ("dependent", "own"):
            schedule = data["schedules"][key]
            omit = key == "dependent"
            expect(schedule, key, W_source="O" if omit else None, W_omitted_rests=["R"] if omit else [])
            if omit:
                expect(schedule["source_O"]["R"], key, state="lifted off")
            for stage in ("constant_load", "installed"):
                expect(schedule[stage]["O"]["R"], stage, state="lifted off")
            for row in (schedule["rigid_W"], schedule["constant_load"]["W"], schedule["installed"]["W"]):
                fields(row["R"], ("state", "y_m") if omit else ("state", "y_m", "Fy_N"), key)
                expect(row["R"], key, state="left out" if omit else "resting")
        return
    expect(data, name, sign="Model +Y up. Applied and support forces act on pipe.")
    if name == "springs":
        supports = data["arms"]
        fields(supports, "L1 L2 V1 V2 C1 C2".split(), name)
        fields(data["cases"], ("service", "maintenance", "reversed"), name)
        for key, arm in supports.items():
            expect(arm, key, kind={"L": "linear spring", "V": "variable spring", "C": "constant-effort hanger"}[key[0]])
    else:
        supports = data["contacts"]
        fields(supports, "ABC", name)
        fields(data["cases"], ("source", "target", "own"), name)
        expect(data["cases"]["target"], "target", source="source", omitted_rests=["A"])
    for key, case in data["cases"].items():
        tips = case if name == "springs" else case["tips"]
        fields(tips, supports, key)
        for node, row in tips.items():
            if name == "springs":
                state = data["settings"][key][node]
                if state not in ("as designed", "locked", "left out"):
                    raise ValueError(f"{key}.{node} invalid spring setting")
            elif node in case["omitted_rests"]:
                state = "left out"
            else:
                choices = ("open", "closed") if node == "C" else ("lifted off", "resting")
                state = choices[row["support_Fy_N"] > 0]
            expect(row, f"{key}.{node}", state=state)
            fields(row, {"state", "tip_y_m"} | (set() if state == "left out" else {"support_Fy_N"}), f"{key}.{node}")


def identify_conditions(data):
    populations = {
        "line": "warm cool test reuse_all reuse_temperature_K reuse_pressure_Pa reuse_contents_kg_per_m3",
        "standalone": "test no_thermal", "wide": "high lower"}
    fields(data["models"], populations, "conditions")
    quantities = "B_dx_m B_dy_m B_rz_rad A_Fy_N A_Mz_Nm S_Fy_N F_Fz_N F_Fx_N F_Fy_N".split()
    for model, names in populations.items():
        cases = data["models"][model]["cases"]
        fields(cases, names.split(), model)
        for key, case in cases.items():
            state = "acting" if key in ("warm", "cool", "high", "lower") else "locked"
            expect(case, key, S=state, friction=False)
            expect(case["final_states"], key, S=state, F={"in_contact": True, "friction": False})
            fields(case["response"], quantities, key)
    difference = data["models"]["line"]["test_minus_warm"]
    expect(difference, "test_minus_warm", method="algebraic", factors={"test": 1, "warm": -1})
    fields(difference["response"], quantities, "test_minus_warm")


def identify_stress(data):
    parts = ("hoop_inside radial_inside longitudinal_pressure axial bending torsional shear "
             "total_longitudinal intensified").split()
    expect(data, "stress", value_rule="CON-02", peak_band_m=.008, stress_columns_Pa=parts,
           cut_columns_local="pressure_Pa N_N Vy_N Vz_N T_Nm My_Nm Mz_Nm".split(),
           sign="Normal tension positive. Torque and torsion positive right-handed about local x.",
           actions="Material toward j on material toward i, member axes. N excludes pressure.")
    expect(data["line"], "line", x=[.6, .8, 0], z=[0, 0, 1])
    expect(data["quarter_bend"], "quarter_bend", plane="XY", case="bend")
    fields(data["line"]["cases"], ("A", "B", "dry"), "stress inputs")
    fields(data["line"]["combinations"], ("difference", "nested", "absolute", "rss"), "stress combinations")
    fields(data["line"]["envelopes"], ("pair", "all"), "stress envelopes")
    fields(data["envelope_pairs_Pa_source_place"], data["line"]["envelopes"], "stress envelope sources")
    fields(data["tables"], "A B dry bend difference nested absolute rss".split(), "stress tables")
    for name, table in data["tables"].items():
        places = ("i", "turn", "j") if name == "bend" else ("i", "before", "after", "j", "first", "second")
        fields(table["places_m"], places, name)
        signed = name not in ("absolute", "rss")
        if signed:
            fields(table["signed_cuts"], places, name)
        for basis in ("nominal", "reduced"):
            row = table[basis]
            fields(row["Pa"], places, f"{name}.{basis}")
            fields(row["greatest"], parts, f"{name}.{basis}")
            for part, peak in row["greatest"].items():
                if peak != "any" and peak not in places:
                    raise ValueError(f"{name}.{basis}.{part} missing winning station")
            for place, values in row["Pa"].items():
                if len(values) != len(parts) + signed:
                    raise ValueError(f"{name}.{basis}.{place} stress count")


def identify_component_weight(data):
    expect(data["basis"], "component weight", rule="PRD CON-02", axes="model XYZ = local xyz",
           section="nominal mechanics and metal, mill deduction for contents",
           sign="support on pipe, node on member, right-handed moments and rotations")
    model = data["model"]
    expect(model, "line", axis="+X", up="+Z", pressure="absent", bending="Euler-Bernoulli",
           length_m={"AB": 2.25, "BC": .6, "CD": 1.75}, OD_m=.26, nominal_wall_m=.012,
           mill_tolerance_m=.0015, mechanical_wall="nominal", insulation_m=.075,
           metal_kg_m3=7810, contents_kg_m3=870, insulation_kg_m3=130, E_Pa=197000000000, nu=.28,
           valve=dict(node="C", member="BC", role="mechanics_geometry_only",
                      weight_N=2350, offset_m=[-.175, .12, .125], stiffness_scale=3),
           flange_in_TWO=dict(node="B", member="AB", role="not_solver_consumed",
                              weight_N=640, offset_m=[.05, -.10, .075]))
    if any("allowance" in key for key in model):
        raise ValueError("entered corrosion allowance")
    xyz = [.30, .35, .40]
    factors = {"WEIGHT-NZ": [0, 0, -1], "SEISMIC-X": [.30, 0, 0], "SEISMIC-Y": [0, .35, 0],
               "SEISMIC-Z": [0, 0, .40], "SEISMIC-XYZ": xyz, "SEISMIC-XYZ-G10": xyz,
               "TWO-WEIGHT-NZ": [0, 0, -1], "TWO-SEISMIC-XYZ": xyz}
    layouts = {"CANT": ["A"], "FIXED": ["A", "D"]}
    cases = data["cases"]
    fields(cases, (f"SCW-{layout}-EX-{load}" for layout in layouts for load in factors), "component weight")
    for name, case in cases.items():
        _, layout, _, load = name.split("-", 3)
        expect(case, name, anchors=layouts[layout], gravity_m_s2=10 if load.endswith("G10") else 9.79,
               factors_XYZ=factors[load], flange=load.startswith("TWO-"))
        required = {f"motion.{node}.{q}" for node in "ABCD" for q in "ux_m uy_m uz_m rx_rad ry_rad rz_rad".split()}
        places = ["load.C", "resultant.A", *("support." + a for a in layouts[layout])]
        for edge in model["length_m"]:
            places.extend((f"end.{edge}.i", f"end.{edge}.j"))
            required.update(f"load.{edge}.q{axis}_N_per_m" for axis in "xyz")
        actions = "Fx_N Fy_N Fz_N Mx_Nm My_Nm Mz_Nm".split()
        required.update(f"{place}.{q}" for place in places for q in actions)
        answer = case["expected"]
        fields(answer, required, name)
        if any(type(v) not in (int, float) for v in answer.values()):
            raise ValueError(f"{name} nonnumeric result")
        if case["flange"] and answer != cases[name.replace("TWO-", "")]["expected"]:
            raise ValueError(f"{name} unconsumed flange changed response")
        for q in actions:
            if (answer["support.A." + q] != answer["end.AB.i." + q]
                    or answer.get("support.D." + q, 0) != answer["end.CD.j." + q]):
                raise ValueError(f"{name} {q} anchor equilibrium")


def validate(name, data):
    if name in SUPPORTS:
        expect(data, name, subjects=list(SUPPORTS[name]))
    if name in ("conditions", "wind", "weight"):
        if not all(token in data["basis"] for token in ("nominal", "model", "on pipe", "right-hand", "PRD/CON-02")):
            raise ValueError(f"{name} missing basis or criterion")
    if name in ("cancellation", "span", "balance"):
        identify_beams(name, data)
    elif name in ("lifted", "springs", "sizing"):
        identify_supports(name, data)
    elif name == "wind":
        fields(data["cases"], ("+Y", "-Y"), name)
        for key, case in data["cases"].items():
            expect(case, key, up=[0, 1 if key == "+Y" else -1, 0])
            fields(case["applied"], "AB/wind CD/wind AB/gravity BC/gravity CD/gravity".split(), key)
            for side in ("support_sum", "applied_sum"):
                fields(case[side], ("F_N", "M_about_Q_Nm"), f"{key}.{side}")
            fields(case["A_on_pipe"], ("F_N", "couple_Nm"), key)
    elif name == "weight":
        for group in ("mass_and_force", "section"):
            fields(data[group], ("empty", "light", "heavy", "test"), group)
            for key, form in data[group].items():
                fields(form, ("plan_N", "weight_N", "CG_m", "cases"), f"{group}.{key}")
                fields(form["cases"], ("gravity", "seismic", "both"), f"{group}.{key}")
                for mode, case in form["cases"].items():
                    fields(case, ("applied_YZ_N", "AB_q_YZ_N_per_m", "sum_F_N", "sum_M_about_Q_Nm",
                                  "A_on_pipe_F_N", "A_on_pipe_couple_Nm", "support_M_about_Q_Nm"), mode)
    else:
        {"component_weight": identify_component_weight,
         "omissions": identify_omissions, "snubber": identify_snubbers,
         "contact": identify_contact, "restraints": identify_restraints,
         "conditions": identify_conditions, "stress": identify_stress, "combinations": check_combinations}[name](data)


def inventory(records):
    shared_rows(records)
    check_omissions(records)
    declarations = {name: row.get("subjects", []) for name, row in records.items()}
    coverage(declarations)
    for name in PACKAGES:
        try:
            coverage({k: v for k, v in declarations.items() if k != name})
        except ValueError as error:
            if name not in str(error):
                raise
        else:
            raise ValueError(f"removing {name} did not fail")
    for name, path, fault in (
        ("component_weight", "model.mechanical_wall", "mill-reduced"),
        ("component_weight", "model.mill_tolerance_m", 0),
        ("component_weight", "cases.SCW-FIXED-EX-SEISMIC-Y.anchors", ["A"]),
        ("component_weight", "cases.SCW-CANT-EX-SEISMIC-Y.expected", {}),
        ("snubber", "cases.marked.states.B", "unknown"),
        ("contact", "cases.inclined.slide.states.T", "unknown"),
        ("lifted", "cases.target.tips.A.support_Fy_N", 0),
        ("conditions", "models.line.cases.warm.final_states.F", "unknown"),
        ("stress", "peak_band_m", None), ("span", "basis.axes", None),
        ("combinations", "large", {}), ("restraints", "range", {}),
        ("omissions", "axes", None), ("omissions", "S.cases.A.state", "unknown"),
        ("omissions", "controls.rejected_sums_and_envelopes", {}),
        ("omissions", "originals_Fy_N.springs.L1.results", {}),
    ):
        sample = json.loads(json.dumps(records[name]))
        row = sample
        *keys, field = path.split(".")
        for key in keys:
            row = row[key]
        row[field] = fault
        try:
            validate(name, sample)
        except ValueError:
            continue
        raise ValueError(f"accepted corrupt {name}.{path}")


# Why: Resolve standard library dependencies before forbidding all subsequent input and process creation.
RUN = """
import sys
for module in sys.argv[1:]:
    __import__(module)
with open("generate.py", "rb") as f:
    script = compile(f.read(), "generate.py", "exec")

def audit(event, args):
    if event == "open" and args[:2] == ("expected.json", "w"):
        return
    if event == "exec" and args[0] is script:
        return
    if event in ("open", "import", "exec", "compile") or event.startswith(
        ("os.", "subprocess.", "socket.", "ctypes.", "shutil.", "pty.")):
        raise PermissionError("unexpected generator event " + event)

sys.addaudithook(audit)
exec(script, {"__name__": "__main__", "__file__": "generate.py"})
"""


def generate(work, source):
    (work / "generate.py").write_text(source)
    return subprocess.run([sys.executable, "-I", "-S", "-B", "-c", RUN, *sorted(MODULES)],
                          cwd=work, env={}, capture_output=True, text=True, timeout=30)


def isolation_control():
    with tempfile.TemporaryDirectory() as directory:
        parent = Path(directory)
        work = parent / "empty"
        work.mkdir()
        (parent / "expected.json").write_text('{"example": 1}')
        probes = {"open": 'with open("../expected.json") as f, open("expected.json", "w") as g: g.write(f.read())',
                  "import": "import subprocess", "subprocess.Popen": 'import sys; sys.audit("subprocess.Popen")'}
        for event, source in probes.items():
            result = generate(work, source)
            if not result.returncode or "unexpected generator event " + event not in result.stderr:
                raise ValueError(f"isolation control failed for {event}")


def inspect_source(source):
    forbidden = re.search(
        r"product[/\\.]|core/solver|recorded_results|caepipe|a47e75ffc9|"
        r"baseline/|capture/|\.read_(?:bytes|text)\(", source, re.I)
    if forbidden:
        raise ValueError(f"outside dependency {forbidden[0]}")
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Import):
            names = [alias.name for alias in node.names]
        elif isinstance(node, ast.ImportFrom):
            names = [node.module if not node.level else None]
        elif isinstance(node, ast.Name) and node.id in {"__builtins__", "__import__", "eval", "exec", "compile"}:
            raise ValueError(f"dynamic execution {node.id}")
        else:
            continue
        for name in names:
            if name not in MODULES:
                raise ValueError(f"outside import {name}")


def leaves(value, place):
    if isinstance(value, dict):
        for key, item in value.items():
            yield from leaves(item, f"{place}.{key}")
    elif isinstance(value, list):
        for index, item in enumerate(value):
            yield from leaves(item, f"{place}[{index}]")
    else:
        if isinstance(value, float) and not math.isfinite(value):
            raise ValueError(f"nonfinite {place}")
        yield place, value


def compare(actual, expected, name):
    left = dict(leaves(json.loads(actual), name))
    right = dict(leaves(json.loads(expected), name))
    for key in left.keys() | right.keys():
        if key not in left or key not in right or left[key] != right[key]:
            raise ValueError(f"{key} differs from generator")
    if actual != expected:
        raise ValueError(f"{name} bytes differ from generator")


def check(name):
    folder = ROOT / name
    readme = (folder / "README.md").read_text()
    if "generate.py" not in readme or "CON-02" not in readme:
        raise ValueError(f"{name} missing reproduction or agreement basis")
    source = (folder / "generate.py").read_text()
    inspect_source(source)
    try:
        inspect_source("import product\n" + source)
    except ValueError as error:
        if str(error) != "outside import product":
            raise
    else:
        raise ValueError(f"{name} allowed planted import")

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory).resolve()
        if ROOT.parents[2] in work.parents:
            raise ValueError("use a temporary directory outside the repository")
        result = generate(work, source)
        if result.returncode:
            raise ValueError(f"{name} generator failed\n{result.stderr}")
        generated = (work / "expected.json").read_bytes()
    committed = (folder / "expected.json").read_bytes()
    compare(generated, committed, name)
    data = json.loads(committed)
    try:
        validate(name, data)
    except (KeyError, TypeError, ValueError) as error:
        raise ValueError(f"{name} invalid record: {error}") from error
    numbers = [(key, x) for key, x in leaves(data, name) if type(x) in (int, float)]
    key = next((k for k, _ in reversed(numbers) if ".cases." in k), numbers[-1][0])

    def disturb(value, place):
        if place == key:
            return 0 if value else 1
        if isinstance(value, dict):
            return {k: disturb(v, f"{place}.{k}") for k, v in value.items()}
        if isinstance(value, list):
            return [disturb(v, f"{place}[{i}]") for i, v in enumerate(value)]
        return value

    try:
        compare(generated, json.dumps(disturb(data, name)).encode(), name)
    except ValueError as error:
        if key not in str(error):
            raise
    else:
        raise ValueError(f"{name} accepted manual change to {key}")
    print(f"{name} reproduced, {len(numbers)} numeric inputs and results, controls passed")
    return data


if __name__ == "__main__":
    isolation_control()
    records = {}
    for package in sys.argv[1:] or PACKAGES:
        if package not in PACKAGES:
            raise SystemExit(f"unknown package {package}")
        records[package] = check(package)
    if records.keys() == set(PACKAGES):
        inventory(records)
        print(json.dumps(dict(passed=len(records), failed=0, skipped=0)))
    else:
        print("Selected sets only. Run without arguments for inventory and cross-package comparisons.")
