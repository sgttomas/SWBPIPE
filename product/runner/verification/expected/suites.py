"""Exercise public suite entries from both release builds; stop on missing evidence."""

import json
import re
from collections import Counter
from copy import deepcopy
from pathlib import Path

from product.reference.archive import encode, identity
from product.reference.carriage.history import transform
from product.reference.comparison import compare_expected
from product.reference.direct.inventory import REFERENCE, benchmarks

from . import binding, live
from .runtime import HERE

PORTAL = "MECH-PORTAL-SWAY-ORIGINAL"
PRESSURE = "STRESS-PRESSURE-HOOP-LONGITUDINAL-ORIGINAL"
T8 = "STRESS-TP-PHYS-008-THERMAL-AXIAL-EFFECT-TO-STRESS"
T9 = "STRESS-TP-PHYS-009-COMBINED-AXIAL-BENDING-TO-STRESS"
MODULUS = "STRESS-TP-PMM-P3-MODULUSBASIS-RANGE-STRESS"
BLOCKED = {T8, T9, MODULUS, PRESSURE}
HAND = {
    "tp_dec092_temperature_indexed_shear_modulus_torsion": dict(
        torsion_constant=1.0540043352793751e-5,
        exact_id_shear_modulus=50e9,
        interpolated_shear_modulus=47.5e9,
        exact_id_tip_rotation=9.108121929551094e-2,
        interpolated_tip_rotation=9.587496767948521e-2,
        base_g_fallback_tip_rotation=5.6925762059694338e-2,
    ),
    "fixed_fixed_thermal_axial": dict(free_thermal_strain=0.0009, restrained_axial_force_magnitude=5.4),
    "tp_phys_002_linear_static_integration": dict(
        lumped_node_0_uy_force=-4,
        lumped_node_1_uy_force=-4,
        node_1_ux_displacement=0.016,
        node_1_uy_displacement=-0.020545746388443017,
        node_1_uz_prescribed_displacement=-0.01,
        recovered_local_axial_force_j=12,
        recovered_local_shear_y_j=-3.178170144462279,
    ),
    "tp_phys_008_thermal_pressure_axial_effects": dict(
        thermal_axial_force=3,
        total_axial_effect_force=3,
        equivalent_node_i_axial_load=-3,
        equivalent_node_j_axial_load=3,
        recovered_local_i_axial_force=3,
        recovered_local_j_axial_force=-3,
        midspan_axial_force=3,
    ),
    "tp_phys_009_combined_load_axial_effects": dict(
        thermal_axial_force=3,
        total_axial_effect_force=3,
        node_0_ux_equivalent_load=-3,
        node_0_uy_equivalent_load=-3,
        node_0_rz_equivalent_moment=-4.125,
        node_1_ux_equivalent_load=3,
        node_1_uy_equivalent_load=-3,
        node_1_rz_equivalent_moment=4.125,
        node_1_ux_displacement=0,
        node_1_uy_displacement=-0.070875,
        node_1_rz_rotation=-0.014625,
        end_i_axial_force=3,
        end_i_shear_y=6,
        end_i_bending_z=18,
        midspan_axial_force=3,
        midspan_shear_y=3,
        midspan_bending_z=2.25,
    ),
    "tp_phys_014_canonical_analytical_payload": dict(
        distributed_load_count=1,
        point_force_count=1,
        node_0_uy_equivalent_load=-6,
        node_0_rz_equivalent_moment=-4.666666666666667,
        node_1_uy_equivalent_load=-6,
        node_1_rz_equivalent_moment=4.666666666666667,
        node_1_uy_displacement=-0.04533333333333334,
        node_1_rz_rotation=-0.014666666666666668,
        midspan_shear_y=4,
        midspan_bending_z=4,
    ),
    "tp_phys_015a_canonical_solve_result_envelope": dict(
        quantity_result_count=10,
        envelope_diagnostic_count=1,
        support_reaction_node_0_uy_force=12,
        support_reaction_node_0_rz_moment=24,
        midspan_shear_y=4,
        midspan_bending_z=4,
    ),
    "integrated_straight_pipe_resultants": dict(
        end_j_axial_force=16, end_j_torsional_moment=6.4, axial_normal=4, torsional_shear=1.6
    ),
    "tp_phys_004_load_to_resultant_stress": dict(midspan_bending_z=4, bending_normal_z=2),
    "tp_phys_009_combined_axial_bending_to_stress": dict(
        axial_effect_force=120,
        station_midspan_axial_force=120,
        station_midspan_bending_z=4,
        station_midspan_axial_normal=20,
        station_midspan_bending_normal_z=2,
    ),
    "tp_phys_015_canonical_resultant_stress": dict(
        canonical_midspan_shear_y=4,
        canonical_midspan_bending_z=4,
        station_midspan_axial_normal=0,
        station_midspan_bending_normal_z=7.450270250336039,
        station_midspan_bending_normal_y=0,
        station_midspan_torsional_shear=0,
    ),
}
NONSOLVE = {
    "MECH-STRAIGHT-PIPE-WEIGHT-RECOVERY",
    "MECH-PRIMITIVE-LOAD-PREP",
    "MECH-SUPPORT-BOUNDARY-MIXED",
    "MECH-IMPOSED-DISPLACEMENT-SPRING",
    "MECH-INCLINED-MEMBER-TRANSFORM",
    "MECH-FIXED-FIXED-THERMAL-AXIAL",
    "MECH-TP-PMM-P3-OCCLOADGEN-EQUIVALENT-STATIC",
    "MECH-TP-PMM-P3-SUBSPAN-WIND-EXPOSURE",
    "MECH-CURVED-BEND-DISTRIBUTED-FIXED-END",
    "MECH-TP-PHYS-008-THERMAL-PRESSURE-AXIAL-EFFECTS",
}
DIMENSIONS = {
    "N": "force",
    "N-m": "moment",
    "m": "displacement",
    "Pa": "stress",
    "rad": "rotation",
    "count": "count",
    "ratio": "ratio",
    "m^4": "second_moment_area",
    "kg/m": "mass_per_length",
    "1/K": "thermal_expansion_coefficient",
}
CONTEXT = {
    T8: {"thermal_axial_effect_force": 240},
    T9: {"axial_effect_force": 120},
    MODULUS: {"interpolated_elastic_modulus": 1.9e11, "interpolated_thermal_expansion_coefficient": 1.3e-5},
}


def require(ok, message):
    if not ok:
        raise ValueError(str(message))


def unique(rows, key):
    items = {}
    for row in rows:
        identity = row[key]
        require(identity not in items, ("duplicate", identity))
        items[identity] = row
    return items


def note(old, file):
    root = Path(file)
    require(root.parts[:2] == ("validation", "hand_calcs") and ".." not in root.parts, file)
    data = (REFERENCE / root).read_bytes()
    if old is not None:
        require(transform(file, (old.root / root).read_bytes()) == data, ("changed note", file))
    return data.decode()


def item(name, unit, value, kind=None):
    return dict(id=name, kind=kind or DIMENSIONS[unit], value=value, unit=unit)


def reading(name, unit, value, kind=None):
    return binding.direct(item(name, unit, value, kind))


def non_solve(row, allowance):
    return dict(row, origin="without_solve", criterion=allowance)


def criterion(fid, name, expected, suite):
    value = abs(expected["value"])
    if suite == "mechanics" and expected["kind"] == "count":
        return non_solve(expected, 0)
    if suite == "mechanics":
        if fid.startswith("MECH-TP-DEC092") and "rotation" not in name:
            return non_solve(expected, 1e-9 * value)
        if fid == "MECH-CURVED-BEND-DISTRIBUTED-FIXED-END":
            return non_solve(expected, 1e-9 * max(0.001, value))
        if (
            fid in NONSOLVE
            or name.startswith(
                ("lumped_", "assembled_node", "equivalent_node", "requested_station_fraction_")
            )
            or name.endswith(
                ("_stiffness", "_equivalent_load", "_equivalent_moment", "_prescribed_displacement")
            )
            or name in ("thermal_axial_force", "total_axial_effect_force")
        ):
            return non_solve(expected, 1e-9)
    if suite == "stress" and fid != PRESSURE:
        return non_solve(expected, 1e-9)
    return expected


def add(out, suite, fid, part, rows, states=({}, {})):
    key = (suite, fid, part)
    require(key not in out, ("duplicate entry", key))
    base = dict(reference="validation/benchmarks/" + suite, request=fid, case=part)
    exp = dict(base, states=states[0], values=[r[0] for r in rows])
    obs = dict(base, states=states[1], values=[r[1] for r in rows], solved=True)
    require(len(unique(exp["values"], "id")) == len(unique(obs["values"], "id")) > 0, key)
    out[key] = (exp, obs)


def pressure(out, data, expected):
    runs = {}
    used = set()
    for r in data["pressure"]:
        key = (r["mode"], r["restrained"])
        require(key not in runs and r["status"] == "MECHANICS_SOLVED", key)
        runs[key] = r
    require(
        set(runs) == {(s, b) for s in ("sparse_interactive", "dense_scrutiny") for b in (True, False)},
        "pressure modes",
    )
    for (mode, restrained), run in sorted(runs.items()):
        cases = (
            {
                "case:restrained-closed-end": "restrained",
                "case:restrained-closed-end-not-named": "restrained_not_named",
            }
            if restrained
            else {"case:closed-end": "closed_end", "case:open-end": "open_end", "case:zero-pressure": "zero"}
        )
        unique(run["rows"], "id")
        assembly = dict(run["assembly"])
        require(
            len(assembly) == len(run["assembly"]) and assembly.keys() == cases.keys(),
            ("pressure cases", mode),
        )
        for case, prefix in cases.items():
            if prefix == "zero":
                continue
            expected_elongation = "included" if prefix == "restrained" else "not_included"
            regions = [r for r in run["regions"] if r["load_case_id"] == case]
            require(
                regions
                and all(r["pressure_elongation"] == expected_elongation for r in regions)
                and assembly[case] == expected_elongation,
                ("pressure assembly", mode, case),
            )
        for case, prefix in cases.items():
            rows = []

            def read(label, kind, component, location, basis, unit):
                matches = [
                    x
                    for x in run["rows"]
                    if x.get("kind") == kind
                    and x.get("entity_ref") == "pipe:A-B"
                    and x["basis_ref"]["ref_id"] == case
                    and x["metadata"]["component"] == component
                    and x["metadata"]["location"] == location
                    and x["metadata"]["basis"].partition("; section_basis=")[2] == basis
                ]
                require(len(matches) == 1, (case, label, basis, location, len(matches)))
                x = matches[0]
                require(x["unit"] == unit == expected[label][1], (case, label, x["unit"]))
                used.add(label)
                name = f"{case}/{location}/{basis}/{component}"
                rows.append(
                    (
                        item(name, unit, expected[label][0]),
                        dict(item(name, unit, float(x["value"])), published=[binding.published(x)]),
                    )
                )

            for loc in ("end_i", "quarter_1", "midspan", "quarter_3", "end_j"):
                if prefix != "zero":
                    read(
                        prefix + "_wall_axial_force",
                        "pipe_wall_axial_force_v2",
                        "wall_axial_force",
                        loc,
                        "",
                        "N",
                    )
                if prefix == "restrained_not_named":
                    read(
                        prefix + "_effective_axial_force",
                        "pipe_effective_axial_force_v2",
                        "effective_axial_force",
                        loc,
                        "",
                        "N",
                    )
                for basis in ("nominal", "reduced"):
                    for component in (
                        "lame_inner_hoop",
                        "lame_outer_hoop",
                        "lame_inner_radial",
                        "lame_outer_radial",
                        "axial_membrane",
                    ):
                        if component == "axial_membrane":
                            kind = "pipe_axial_membrane_stress_v2"
                            label = f"{prefix}_{basis}_axial_membrane"
                        else:
                            kind = "pipe_lame_" + component.split("_")[-1] + "_stress_v2"
                            label = basis + "_" + component
                        read(
                            "zero_pressure_stress" if prefix == "zero" else label,
                            kind,
                            component + "_stress",
                            loc,
                            basis + "_section",
                            "Pa",
                        )
            add(out, "stress", PRESSURE, mode + "/" + case, rows)
    name = "reduced_equilibrium_mean_hoop"
    used.add(name)
    require(used == set(expected), ("unused pressure row", set(expected) ^ used))
    add(
        out,
        "stress",
        PRESSURE,
        "crown",
        [
            (
                non_solve(item(name, "Pa", expected[name][0]), 1e-9 * max(abs(expected[name][0]), 4e6)),
                reading(name, "Pa", data["blocked"]["crown"]),
            )
        ],
    )


def free_tips(out, fid, text, data):
    """Check the anchored tip separately for each load plane and flexibility factor."""
    tables = text.split("Free-tip deflections of the anchored arc:")[1:]
    actual = {(k, plane): tip for k, plane, tip in data["tips"]}
    require(len(tables) == 2 and len(actual) == len(data["tips"]) == 4, "bend free-tip population")
    axes = ("u_x", "u_y", "u_z", "theta_x", "theta_y", "theta_z")
    for table, plane, indices in zip(tables, ("in", "out"), ((0, 1, 5), (2, 3, 4)), strict=True):
        header, _, *rows = table.strip().split("\n\n", 1)[0].splitlines()
        require(re.findall(r"`([a-z_]+)`", header) == [axes[i] for i in indices], "tip axes")
        require(len(rows) == 2, "tip table size")
        for k, line in enumerate(rows, 1):
            factor, *values = map(float, line.strip("|").split("|"))
            require(factor == k, "tip factor")
            tip = actual[k, plane]
            require(len(tip) == 6, "tip vector")
            comparisons = []
            for i, value in zip(indices, values, strict=True):
                unit = "m" if i < 3 else "rad"
                comparisons.append((item(axes[i], unit, value), reading(axes[i], unit, tip[i])))
            add(out, "mechanics", fid, f"free-tip/{plane}/k{k}", comparisons)


def expansion_cases(out, fid, text, data, comparisons):
    """Complete the reported sweep with the anchor A forces and remaining tip motions."""
    factors = (1, 5, 10, 20)
    tables = text.split("## Expected Values", 1)[1].split("###", 1)[0]
    require(tables.count("| Quantity | k = 1 | k = 5 | k = 10 | k = 20 |") == 2, "loop factors")
    expected = {}
    for name in ("H_A", "V_A", "u_x(T2)"):
        (line,) = [line for line in tables.splitlines() if line.startswith(f"| `{name}` |")]
        expected[name] = dict(zip(factors, map(float, line.strip("|").split("|")[1:]), strict=True))
    extra = unique(data["loops"], 0)
    require(extra.keys() == set(factors), "loop sweep")
    source = {row[0]["id"]: row for row in comparisons}
    require(len(source) == len(comparisons) == 21, "loop observations")
    ux = source.pop("t2_ux_displacement")
    require(ux[1]["value"] == extra[1][3], "loop ux differs from runner")
    for k in factors:
        rows = [source.pop(f"{name}_k{k}") for name in ("h_b", "v_b", "m_b", "m_a", "t2_uy_displacement")]
        for name, value in zip(expected, extra[k][1:], strict=True):
            unit = "m" if name == "u_x(T2)" else "N"
            if unit == "m" and k == 1:
                rows.append(ux)
            else:
                rows.append((item(name, unit, expected[name][k]), reading(name, unit, value)))
        add(out, "mechanics", fid, f"k{k}", rows)
    require(not source, "unused expansion-loop observation")


def quantities(old, out, suite, data, report, original):
    fixed = unique(original[suite], "id") if original is not None else None
    fixtures = unique(data[suite], "id")
    cases = unique(report["cases"], "fixture_id")
    size = {"mechanics": 24, "stress": 15}[suite]
    require(
        len(fixtures) == size
        and fixtures.keys() == cases.keys()
        and (fixed is None or fixed.keys() == fixtures.keys()),
        ("fixture population", suite),
    )
    require(
        sum(len(c["values"]) for c in cases.values()) == {"mechanics": 192, "stress": 84}[suite],
        "runner values",
    )
    if suite == "mechanics":
        classified = {
            f.name: f for f in benchmarks(lambda p: ((old.root if old else REFERENCE) / p).read_text(), suite)
        }
        require(fixtures.keys() == classified.keys(), "mechanics source inventory")
    for fid, fixture in fixtures.items():
        path = fixture["source"]
        text = note(old, path)
        if fixed is not None:
            require(
                path == fixed[fid]["source"] and fixture["values"] == fixed[fid]["values"],
                ("fixture changed", fid),
            )
        if suite == "mechanics":
            require(path == classified[fid].expected, (fid, path))
            for _, section in classified[fid].hand_sections:
                require(section == "uncovered" or "## " + section in text, (fid, section))
        c = cases[fid]
        expected = {n: (v, u, d) for n, v, u, d in fixture["values"]}
        require(len(expected) == len(fixture["values"]), ("duplicate expectation", fid))
        published = unique(c["values"], "name")
        require(published.keys() == expected.keys(), ("runner names", fid))
        for name, (v, u, d) in expected.items():
            r = published[name]
            require((r["recorded"], r["unit"], r["dimension"]) == (v, u, d), (fid, name, "metadata"))
            require((r["observed"] is None) == (fid in BLOCKED), (fid, name, "unexpected observation"))
        require(c["status"] == ("blocked" if fid in BLOCKED else "executed_and_matched"), ("status", fid))
        if fid in BLOCKED:
            require(c["block_reason"], ("missing refusal", fid))
        if fid == PRESSURE:
            pressure(out, data, expected)
            continue
        if fid == PORTAL:
            require(
                "No independent hand value" in text
                and data["portal"] == published["top_right_sway_x"]["observed"]
                and (original is None or data["portal"] == original["portal"]),
                "portal repeatability",
            )
            continue
        hand = HAND.get(Path(path).stem)
        if hand is not None:
            missing = set(expected) - hand.keys()
            require(
                missing == ({"export_validation_diagnostic_count"} if "015a_" in path else set())
                and not hand.keys() - set(expected),
                ("hand coverage", fid, missing, hand.keys() - set(expected)),
            )
        if fid in BLOCKED:
            require(
                set(data["blocked"][fid]) | set(CONTEXT[fid]) == set(expected), ("direct stress mapping", fid)
            )
        comparisons = []
        for name, (ref, unit, dim) in expected.items():
            if name == "export_validation_diagnostic_count":
                require(
                    "zero blocking diagnostics" in text
                    and published[name]["observed"] == 0
                    and c["encoded_predicate_result"] is True,
                    "tp015 diagnostic",
                )
                continue
            if hand is not None:
                ref = hand[name]
            if name in CONTEXT.get(fid, {}):
                # Why: Reference inputs and private interpolation examples have no public result row.
                context = CONTEXT[fid][name]
                require(abs(context - ref) <= 1e-9, (fid, name, "reference inputs"))
                continue
            observed = data["blocked"][fid][name] if fid in BLOCKED else published[name]["observed"]
            if fid == "MECH-BRANCH-ASSEMBLY-THREE-MEMBER" and name.endswith("_stiffness"):
                require(observed == ref, ("branch witness echo", name))
                observed = data["branch"][name]
            if fid == "MECH-CANTILEVER-TIP-FORCE" and name == "fixed_end_moment_z":
                observed = data["fixed_end"]
                ref = -ref
            if fid == "MECH-FIXED-FIXED-THERMAL-AXIAL" and name == "restrained_axial_force_magnitude":
                observed = data["thermal"]
            kind = dim if unit == "N/m" else None
            expected_row = criterion(fid, name, item(name, unit, ref, kind), suite)
            comparisons.append((expected_row, reading(name, unit, observed, kind)))
        if suite == "mechanics" and fid.startswith(("MECH-TP-PHYS-008-", "MECH-TP-PHYS-009-")):
            number = "8" if "-008-" in fid else "9"
            stations = []
            for line in text.splitlines():
                if not re.match(r"^\| [0-9]+ \|", line):
                    continue
                values = [float(v) for v in line.split("|")[1:-1]]
                require(values[0] == len(stations), ("station order", fid))
                stations.append([values[1], *values[-3:]])
            require(len(stations) == (3 if number == "8" else 4), ("hand sweep", fid))
            for i, (wanted, observed) in enumerate(zip(stations, data["mech" + number], strict=True)):
                for j, (ref, actual) in enumerate(zip(wanted, observed, strict=True)):
                    name = f"station/{i}/" + ("fraction", "axial", "shear", "moment")[j]
                    unit = ("ratio", "N", "N", "N-m")[j]
                    expectation = item(name, unit, ref)
                    if number == "8" or j == 0:
                        expectation = non_solve(expectation, 1e-9)
                    comparisons.append((expectation, reading(name, unit, actual)))
            if number == "8":
                for end, ref, actual in zip(("i", "j"), (3.0, -3.0), data["ends8"], strict=True):
                    name = f"end_{end}_axial_force"
                    comparisons.append((non_solve(item(name, "N", ref), 1e-9), reading(name, "N", actual)))
        if fid.startswith("MECH-TP-PHYS-014-"):
            for component, unit, ref, actual in zip(
                ("uy", "rz"), ("N", "N-m"), (12.0, 24.0), data["reactions14"], strict=True
            ):
                name = f"support_reaction_node_0_{component}"
                comparisons.append((item(name, unit, ref), reading(name, unit, actual)))
        if fid == T8:
            require(len(data["blocked"]["sweep"]) == 3, "TP008 station sweep count")
            for i, (fraction, stress_fraction, force, sigma) in enumerate(data["blocked"]["sweep"]):
                for name, unit, ref, obs in [
                    ("fraction", "ratio", i / 2, fraction),
                    ("stress_fraction", "ratio", i / 2, stress_fraction),
                    ("axial_force", "N", 240.0, force),
                    ("axial_normal", "Pa", 40.0, sigma),
                ]:
                    row = f"sweep/{i}/{name}"
                    comparisons.append((non_solve(item(row, unit, ref), 1e-9), reading(row, unit, obs)))
        if "015a_" in path:
            table = {
                k.strip("`"): (float(v), u)
                for k, v, u in re.findall(
                    r"^\| (`result:[^`]+`) \| [^|]+ \| [^|]+ \| [^|]+ \| ([^|]+?) \| ([^|]+?) \|", text, re.M
                )
            }
            envelope = {k: (v, u) for k, v, u in data["tp015"]}
            require(
                len(table) == len(data["tp015"]) == 10 and table.keys() == envelope.keys(),
                ("TP015 records", table.keys()),
            )
            for k, (wanted, u) in table.items():
                v, observed_unit = envelope[k]
                require(observed_unit == u, (k, u))
                expected_row = item(k, u, wanted)
                if "load-vector" in k:
                    expected_row = non_solve(expected_row, 1e-9)
                comparisons.append((expected_row, reading(k, u, v)))
        if fid == "MECH-CURVED-BEND-DISTRIBUTED-FIXED-END":
            free_tips(out, fid, text, data)
        if fid == "MECH-EXPANSION-LOOP-CURVED-BEND-THERMAL":
            expansion_cases(out, fid, text, data, comparisons)
            continue
        add(out, suite, fid, "fixture", comparisons)


POINTS = {
    "Closed-gap pulling reaction (iteration 1)": (0, "r", 6),
    "Released free displacement (iteration 2)": (1, "u", 6),
    "Expected final reaction": (-1, "r", 6),
    "Expected first tangential reaction": (0, "r", 6),
    "Expected bounded sliding force": (-1, "slide", 6),
    "Expected final displacement": (-1, "u", 6),
    "Expected derived normal reaction": (-1, "r", 7),
    "Expected tangential reaction": (-1, "r", 6),
    "Released free displacement (iteration 1)": (0, "u", 6),
    "Bounded sliding force (iteration 2)": (1, "slide", 6),
    "Expected final tangential reaction": (-1, "r", 6),
    "Penetrating free displacement (iteration 1)": (0, "u", 6),
    "Re-engaged support reaction (iteration 2)": (1, "r", 6),
}
THRESHOLDS = ["translation", "rotation", "force-reaction", "moment-reaction"]


def observations(fixture, text):
    details = fixture["details"]
    rows = []
    for line in text.split("## Expected Values", 1)[1].splitlines():
        if not line.startswith("|"):
            continue
        cells = [s.strip() for s in line.split("|")[1:-1]]
        if len(cells) != 4 or cells[0] in ("Quantity", "Result") or cells[0].startswith("-"):
            continue
        name, number, unit, dim = cells
        if unit in ("state label", "boolean", "label"):
            continue
        v = float(number)
        if name in POINTS:
            index, col, dof = POINTS[name]
            values = details[index][col]
            actual = dict(values)[dof] if col == "slide" else values[dof]
        elif name.startswith("Multi-support ") and name.endswith(" delta threshold"):
            which = THRESHOLDS.index(name.removeprefix("Multi-support ").removesuffix(" delta threshold"))
            actual = details[-1]["delta"][which]
            require(actual is not None and actual <= v, (fixture["id"], name, actual, v))
            continue
        else:
            actual = {
                "First-iteration changed support count": details[0]["changes"],
                "Second-iteration changed support count": details[min(len(details) - 1, 1)]["changes"],
                "Final changed support count": details[-1]["changes"],
                "Expected iteration count": len(details),
                "Expected final residual": fixture["residual"],
                "Free-DOF force residual": details[-1]["force"],
                "Free-DOF moment residual": details[-1]["moment"],
                "Final free-DOF work residual": details[-1]["work"],
            }[name]
        scale, u = {"mm": (1e-3, "m"), "N-mm": (1e-3, "N-m"), "N": (1.0, "N"), "count": (1.0, "count")}[unit]
        ref = item(name, u, v * scale)
        if u == "count":
            require(actual == v, (name, actual, v))
        raw = binding.published(dict(id=name, value=actual, unit=unit))
        rows.append((ref, dict(item(name, u, actual * scale), published=[raw])))
    return rows


def nonlinear(old, out, data, report, original):
    classified = {
        f.name: f
        for f in benchmarks(lambda p: ((old.root if old else REFERENCE) / p).read_text(), "nonlinear")
    }
    fixed = unique(original["nonlinear"], "id") if original is not None else None
    active = unique(data["nonlinear"], "id")
    direct = unique(report["cases"], "fixture_id")
    require(
        len(active) == 28
        and active.keys() == classified.keys()
        and (fixed is None or fixed.keys() == active.keys()),
        "nonlinear population",
    )
    require(
        set(direct) == {k for k, v in classified.items() if v.entry == "evaluate_active_set_iteration"},
        "nonlinear CLI population",
    )
    for fid, f in active.items():
        fixture = f if fixed is None else fixed[fid]
        text = note(old, classified[fid].expected)
        require(
            f["source"] == classified[fid].expected
            and (fixed is None or fixed[fid]["source"] == f["source"]),
            fid,
        )
        states = dict(f["states"])
        expected = dict(fixture["expected"])
        require(len(states) == len(f["states"]) and len(expected) == len(fixture["expected"]), fid)
        require(f["matched"] and f["converged"] == fixture["expected_converged"], ("outcome", fid))
        residual = item("residual_norm", "count", fixture["expected_residual"])
        rows = [(residual, reading("residual_norm", "count", f["residual"]))]
        if fid in direct:
            detail = direct[fid]["regression_detail"]
            require(
                f["changes"] == fixture["expected_changes"] == detail["observed_changed_supports"],
                ("changes", fid),
            )
            require(
                {s["support_id"]: s["state"] for s in detail["observed_states"]} == states,
                ("runner states", fid),
            )
            require(
                direct[fid]["encoded_predicate_result"]
                and direct[fid]["values"][0]["observed"] == f["residual"]
                and detail["observed_converged"] == f["converged"]
                and detail["observed_diagnostic_codes"] == detail["recorded_diagnostic_codes"],
                ("runner outcome", fid),
            )
        else:
            require(
                f["iterations"] == fixture["expected_iterations"]
                and f["diagnostics"] == fixture["expected_diagnostics"],
                ("assembled outcome", fid),
            )
            rows.extend(observations(f, text))
        add(out, "nonlinear", fid, "fixture", rows, (expected, states))


def translate(old, direct, reports, original):
    out = {}
    for suite in ("mechanics", "stress", "nonlinear"):
        code, report = reports[suite]
        n = {"mechanics": 24, "stress": 15, "nonlinear": 5}[suite]
        require(
            report["suite"] == suite
            and report["whole_suite_default_applied"]
            and report["requested_case_count"] == len(report["cases"]) == n,
            ("whole", suite),
        )
        require(code == (1 if suite == "stress" else 0), ("exit", suite, code))
        require(
            report["executed_and_mismatched"] == 0 and report["blocked"] == (4 if suite == "stress" else 0),
            ("blocked", suite),
        )
        if suite == "nonlinear":
            nonlinear(old, out, direct, report, original)
        else:
            quantities(old, out, suite, direct, report, original)
    return out


def check(report, tools, target):
    old = tools[0] if tools[0].earlier else None
    moved = tools[-1]
    for package in ("mechanics", "stress", "nonlinear"):
        source = f"validation/benchmarks/{package}/src/lib.rs"
        if old is not None:
            before = transform(source, (old.root / source).read_bytes())
            require(
                before
                == (REFERENCE / source).read_bytes()
                == (moved.root / "product/reference" / source).read_bytes(),
                ("missing or changed fixture source", source),
            )
        else:
            require((REFERENCE / source).is_file(), source)
    from .live import pairs

    stress = list(pairs({"stress"}))
    require(len(stress) == 2, "pressure suite request inventory")
    metadata = live.metadata()
    programs = ["open_pipe_stress_" + p + "_benchmarks" for p in ["mechanics", "stress", "nonlinear"]]
    programs += ["open_pipe_stress_stress_recovery", "open_pipe_stress_frame_kernel", "serde_json"]
    results = []
    probes = []
    first = None
    for i, tool in enumerate(tools):
        probe = tool.probe(HERE / "suites.rs", programs, target / f"suites{i}")
        observed = json.loads(tool.invoke(probe))
        probes.append(identity(observed))
        for item, *envs in stress:
            envelope = envs[i]
            cases = {r["id"] for r in item["request"]["model"]["load_cases"]}
            (candidate,) = [
                v
                for v in observed["pressure"]
                if v["mode"] == "sparse_interactive" and {p[0] for p in v["assembly"]} == cases
            ]
            require(
                encode(candidate["rows"]) == encode(envelope["results"]),
                "pressure suite differs from captured value entry",
            )
        replies = {s: tool.suite(s, metadata) for s in ("mechanics", "stress", "nonlinear")}
        if tool.earlier:
            first = observed
            original = replies
        elif first is not None:
            require(encode(original) == encode(replies), "different suite replies")
        results.append(translate(old, observed, replies, first if not tool.earlier else None))
    current = results[-1]
    require(live.agreed(probes), "changed raw benchmark response")
    require(live.agreed([r.keys() for r in results]), "different benchmark population")
    for k, (expected, _) in current.items():
        records = [s[k] for s in results]
        require(live.agreed([exp for exp, _ in records]), ("changed reference", k))
        report.compare(k[0], expected, *(obs for _, obs in records))
    report.controls.append(
        dict(entry="benchmark suites", checks=controls(old, first, observed, replies, current))
    )
    return dict(
        runner_blocks=[
            dict(fixture=c["fixture_id"], reason=c["block_reason"])
            for c in replies["stress"][1]["cases"]
            if c["status"] == "blocked"
        ],
        reference_only=CONTEXT,
        probe_digest=probes[-1],
        repeatability_only=[PORTAL],
        export_diagnostic_count="zero blocking diagnostics",
    )


def invalid(label, call):
    try:
        call()
    except (KeyError, ValueError, IndexError):
        return
    raise ValueError(f"negative control was accepted: {label}")


def controls(old, original, candidate, reports, current):
    checks = Counter()
    for suite in reports:
        copy = deepcopy(reports)
        copy[suite][1]["cases"].pop()
        invalid("missing CLI fixture " + suite, lambda: translate(old, candidate, copy, original))
        copy = deepcopy(reports)
        rows = copy[suite][1]["cases"]
        rows[1] = deepcopy(rows[0])
        invalid("same count replacement " + suite, lambda: translate(old, candidate, copy, original))
        checks["missing CLI fixture"] += 1
        checks["duplicate CLI fixture"] += 1
    for suite in ("mechanics", "nonlinear", "stress"):
        copy = deepcopy(candidate)
        copy[suite].pop()
        invalid("missing Rust fixture " + suite, lambda: translate(old, copy, reports, original))
        checks["missing Rust fixture"] += 1
    for label, edit in [
        ("missing pressure report", lambda x: x["pressure"].pop()),
        (
            "missing pressure station",
            lambda x: x["pressure"][0].__setitem__(
                "rows",
                [
                    r
                    for r in x["pressure"][0]["rows"]
                    if not (r["kind"] == "pipe_wall_axial_force_v2" and r["metadata"]["location"] == "end_i")
                ],
            ),
        ),
        ("missing blocked direct observation", lambda x: x["blocked"][T8].pop("end_j_axial_force")),
        ("missing hand result", lambda x: x["tp015"].pop()),
        ("wrong pressure mode", lambda x: x["pressure"][0].update(mode="dense_scrutiny")),
        ("missing free tip", lambda x: x["tips"].pop()),
        ("wrong free-tip axis", lambda x: x["tips"][0][2].reverse()),
        ("missing loop factor", lambda x: x["loops"].pop()),
        ("wrong loop force", lambda x: x["loops"][1].__setitem__(1, 0)),
        ("missing axial sweep", lambda x: x["mech9"].pop()),
        ("missing pressure assembly", lambda x: x["pressure"][0]["assembly"].pop()),
        (
            "wrong pressure elongation",
            lambda x: x["pressure"][1]["regions"][0].update(pressure_elongation="wrong"),
        ),
        (
            "missing convergence",
            lambda x: x["nonlinear"][7].update(converged=not x["nonlinear"][7]["converged"]),
        ),
        ("wrong branch stiffness", lambda x: x["branch"].update(branch_axial_stiffness=0)),
        ("wrong header stiffness", lambda x: x["branch"].update(header_lateral_stiffness=0)),
        ("wrong fixed-end sign", lambda x: x.update(fixed_end=-x["fixed_end"])),
        ("stale portal", lambda x: x.update(portal=x["portal"] + 1)),
    ]:
        copy = deepcopy(candidate)
        edit(copy)

        def exercise():
            tested = translate(old, copy, reports, original)
            require(current.keys() == tested.keys(), "lost fixture")
            for key, (ref, _) in current.items():
                check, observed = tested[key]
                require(ref == check and compare_expected(ref, observed).passed, key)

        invalid(label, exercise)
        checks[label] += 1
    for group, (ref, actual) in current.items():
        for i, row in enumerate(actual["values"]):
            missing = {**actual, "values": actual["values"][:i] + actual["values"][i + 1 :]}
            require(not compare_expected(ref, missing).passed, (group, "undetected loss", row["id"]))
            checks["missing value"] += 1
            for key, value in [("unit", "unrelated"), ("value", row["value"] + max(1000, abs(row["value"])))]:
                rows = actual["values"][:]
                rows[i] = {**row, key: value}
                require(
                    not compare_expected(ref, {**actual, "values": rows}).passed,
                    (group, "ignored " + key, row["id"]),
                )
                checks["wrong " + key] += 1
            rows = ref["values"][:]
            rows[i] = {**rows[i], "value": rows[i]["value"] + max(1000, abs(rows[i]["value"]))}
            require(
                not compare_expected({**ref, "values": rows}, actual).passed,
                (group, "ignored expected change", row["id"]),
            )
            checks["perturbed expectation"] += 1
        for key in actual["states"]:
            perturbed = {**actual, "states": {**actual["states"], key: "other"}}
            require(not compare_expected(ref, perturbed).passed, (group, "wrong support state", key))
            del perturbed["states"][key]
            require(not compare_expected(ref, perturbed).passed, (group, "missing support", key))
            checks["wrong state"] += 1
            checks["missing support"] += 1
    return checks
