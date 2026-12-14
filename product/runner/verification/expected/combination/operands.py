"""Exercise the independent operating and sustained cases before product subtraction is available."""

from collections import Counter
from fractions import Fraction
import json
import math

from product.reference.archive import encode, identity
from product.reference.comparison import compare_expected

from .. import accounting, live
from ..binding import published
from ..population import require
from .check import KIND, as_si, reference

NAME = "exact_difference_basis"
MODES = ("sparse_interactive", "dense_scrutiny")
LOCAL = {"shear_force_y": "VY", "shear_force_z": "VZ", "torsional_moment": "T",
         "bending_moment_y": "MY", "bending_moment_z": "MZ"}
SOURCE = "invented_exact_difference_reference"


def quantity(value, unit):
    return dict(value=value, unit=unit)


def xyz(values):
    return dict(zip("xyz", values, strict=True))


def load_case(label, data, frame, props):
    case = dict(id=label, pressure_regions=[], primitive_loads=[], provenance=SOURCE)
    if data["modulus_basis"] == "exact basis reference: point 300 K":
        require(props["point0_T_K"] == 300, "reference temperature")
        case["modulus_basis_ref"] = "point0"
    else:
        require(data["modulus_basis"] == "solve temperature 600 K" and props["solve_temperature_K"] == 600,
                "unknown temperature selection")
        case["modulus_basis_temperature"] = quantity(props["solve_temperature_K"], "K")
    for node, vector in frame["weights_N"].items():
        require(vector[:2] == [0.0, 0.0], "weight is not vertical")
        case["primitive_loads"].append(dict(
            id=label + ":W:" + node, category="concentrated_force", dimension="force", direction="global_z",
            magnitude=quantity(vector[2], "N"), target=dict(type="node", node=node), provenance=SOURCE))
    pipes = {pipe["id"]: pipe for pipe in frame["members"]}
    if data["primitives"] == "weights + thermal on every member":
        for pipe in pipes:
            case["primitive_loads"].append(dict(
                id=label + ":T:" + pipe, category="thermal", dimension="temperature_interval", direction="global_x",
                magnitude=quantity(props["thermal_dT_K"], "degC"), target=dict(type="element", pipe=pipe),
                provenance=SOURCE))
    else:
        require(data["primitives"] == "weights", "unknown load combination")
    for index, region in enumerate(frame["pressure_regions"]):
        members = region["members"]
        ends = [pipes[members[0]]["from"], pipes[members[-1]]["to"]]
        terminals = [dict(node_ref=node, closure_transfer=region["terminals"], provenance=SOURCE) for node in ends]
        case["pressure_regions"].append(dict(
            id=f"{label}:p{index}", terminals=terminals, member_pipe_ids=members, provenance=SOURCE,
            pressure=quantity(data["pressure_Pa"], "Pa"), pressure_basis="internal_differential_zero_external_v1"))
    return case


def request(pair, fixture):
    props, frame = fixture["inputs"], fixture["models"][pair["model"]]
    mat = dict(id="mat", constitutive_basis="homogeneous_isotropic_E_nu_v1", temperature_points=[], provenance=SOURCE)
    for point in ("point0", "point1"):
        modulus = props[point + "_E_Pa"]
        require(modulus / (2 * (1 + props["poisson_ratio"])) == props[point + "_G_Pa"], "inconsistent elastic data")
        values = dict(elastic_modulus=quantity(modulus, "Pa"), poisson_ratio=quantity(props["poisson_ratio"], "1"),
                      thermal_expansion_coefficient=quantity(props[point + "_alpha_per_K"], "1/degC"))
        if point == "point0":
            mat.update(values)
        mat["temperature_points"].append(dict(
            **values, temperature=quantity(props[point + "_T_K"], "K"), id=point, provenance=SOURCE))
    section = {key: quantity(props[source], "m") for key, source in (
        ("wall_thickness", "wall_m"), ("outside_diameter", "outside_diameter_m"),
        ("mill_tolerance", "mill_tolerance_m"), ("corrosion_allowance", "corrosion_allowance_m"))}
    labels = ("operating", "sustained")
    require(all(pair[k]["pressure_elongation"] in {"on", "off"} for k in labels), "unknown elongation setting")
    enabled = [k for k in labels if pair[k]["pressure_elongation"] == "on"]
    model = dict(
        analysis_status=dict(mechanics="ready_for_preview_diagnostics", professional_acceptance="not_provided",
                             rule_check="not_performed_user_rule_inputs_missing"),
        document_kind="openpipestress.product_preview.model", schema_version="0.9.0",
        project=dict(id="pair:" + pair["id"],
                     units=dict(length="m", angle="rad", force="N", temperature="degC", stress="Pa", pressure="Pa")),
        nodes=[dict(id=n, position=xyz(v), provenance=SOURCE) for n, v in frame["nodes"].items()],
        pipe_segments=[dict(p, y_reference=xyz(p["y_reference"]), section=section, material="mat", provenance=SOURCE)
                       for p in frame["members"]],
        materials=[mat], components=[], sections=[], condition_sets=[], spectra=[], combinations=[],
        supports=[dict(id="anchor:" + n, node=n, family="anchor", restraints=["UX", "UY", "UZ", "RX", "RY", "RZ"],
                       provenance=SOURCE) for n in frame["anchors"]],
        load_cases=[load_case(k, pair[k], frame, props) for k in labels],
        pressure_contract=dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli"))
    if enabled:
        model["model_settings"] = dict(pressure_elongation=dict(operating_load_cases=enabled))
    return dict(model=model, materials=[])


def pairs():
    source = reference(NAME)
    repeated = reference(NAME + "_completed")["carried"]["pairs"]
    require(len({p["id"] for p in source["pairs"]}) == len(source["pairs"]) == 17, "original pair inventory")
    counts = Counter()
    for pair, copy in zip(source["pairs"], repeated, strict=True):
        require(pair["id"] == copy["id"], "different carried pair")
        mechanical = copy["mechanical"]
        for reading, original, carried in (("W", pair[pair["values_field"]], mechanical["rows"]),
                                           ("J", pair.get("reading_J_alternative"),
                                            mechanical.get("reading_J_alternative"))):
            if not isinstance(original, dict):
                require(reading == "J" and type(original) is type(carried), "reading J status")
                continue
            require(carried.keys() == original.keys(), "carried mechanical keys")
            for key, row in original.items():
                require(carried[key]["unit"] == pair[pair["values_field"]][key]["unit"] and
                        all(carried[key][k] == row[k] for k in ("exact", "value")), "different carried reading")
                counts[reading] += 1
        yield pair, request(pair, source)
    require(counts == {"W": 1806, "J": 531}, "incomplete mechanical readings")


def expected(pair, body, label):
    values = []
    definitions = pair[pair["values_field"]]
    require(pair["cases"][label].keys() == definitions.keys(), "incomplete operand keys")
    for key, answer in pair["cases"][label].items():
        unit = definitions[key]["unit"]
        values.append(dict(id=key, unit=unit, kind=KIND[unit], value=answer))
    return dict(reference="validation/references/" + NAME + "/" + pair["id"], request=identity(body),
                case=label, values=values, states={})


def inventory():
    groups = []
    for pair, body in pairs():
        for label in ("operating", "sustained"):
            target = expected(pair, body, label)
            for mode in MODES:
                groups.append(dict(entry="difference operands " + mode, reference=target["reference"],
                                   request=target["request"], case=label, combination=False,
                                   obligation=accounting.obligation(target), values=len(target["values"])))
    return groups


def observe(model, envelope, label):
    nodes = {n["id"]: n["position"] for n in model["nodes"]}
    materials = {m["id"]: m for m in model["materials"]}
    member_materials = {p["id"]: materials[p["material"]] for p in model["pipe_segments"]}
    axes = {}
    for pipe in model["pipe_segments"]:
        delta = [nodes[pipe["to"]][c] - nodes[pipe["from"]][c] for c in "xyz"]
        require(sum(v != 0 for v in delta) == 1, "member not axis aligned")
        axes[pipe["id"]] = [int(v / math.hypot(*delta)) for v in delta]
    result, forces, end_rows = {}, {}, []

    def add(key, value, unit, *sources):
        require(key not in result, "duplicate operand " + key)
        result[key] = dict(id=key, value=value, kind=KIND[unit], unit=unit,
                           published=[published(row) for row in sources])

    for row in envelope["results"]:
        if row.get("basis_ref") != dict(ref_id=label, ref_type="load_case"):
            continue
        kind, entity = row["kind"], row["entity_ref"]
        metadata = row.get("metadata", {})
        location = metadata.get("location")
        if kind.startswith(("global_nodal_displacement_", "global_nodal_rotation_")):
            code, unit = ("U", "m") if "displacement" in kind else ("R", "rad")
            add(f"u/{entity}/{code}" + kind[-1].upper(), as_si(row, unit), unit, row)
        if kind == "support_reaction_component_v2":
            add("reaction/" + entity.removeprefix("anchor:") + "/" + metadata["component"].upper(),
                row["value"], row["unit"], row)
        if location not in ("end_i", "end_j"):
            continue
        end = int(location == "end_j")
        sign = 1 if end else -1
        if kind == "element_local_axial_force":
            for quantity in ("S", "N_wall"):
                forces[entity, end, quantity] = (sign * as_si(row, "N"), row)
            add(f"resultant/{entity}/{end}/N", sign * row["value"], "N", row)
        if kind in ("pipe_wall_axial_force_v2", "pipe_effective_axial_force_v2"):
            field = "S" if kind.startswith("pipe_effective") else "N_wall"
            require((entity, end, field) not in forces, "duplicate axial reading")
            forces[entity, end, field] = (as_si(row, "N"), row)
            if field == "S":
                add(f"resultant/{entity}/{end}/N", row["value"], "N", row)
        if kind in ("element_global_end_force_v1", "element_global_end_moment_v1"):
            end_rows.append(row)
        if kind.removeprefix("element_local_") in LOCAL:
            component = LOCAL[kind.removeprefix("element_local_")]
            add(f"resultant/{entity}/{end}/{component}", sign * row["value"], row["unit"], row)
    for member in axes:
        effective, s = forces[member, 0, "S"]
        wall, w = forces[member, 0, "N_wall"]
        add(f"axial/{member}/S", effective, "N", s)
        add(f"axial/{member}/N_wall", wall, "N", w)
        poisson = Fraction(member_materials[member]["poisson_ratio"]["value"])
        mechanical = Fraction(effective) + (1 - 2 * poisson) * (Fraction(wall) - Fraction(effective))
        add(f"axial/{member}/N_mech", float(mechanical), "N", s, w)
    for row in end_rows:
        member, meta = row["entity_ref"], row["metadata"]
        component, end = meta["component"].upper(), meta["location"][-1]
        value, sources = row["value"], [row]
        if component.startswith("F") and (axis := axes[member]["XYZ".index(component[1])]):
            index = int(end == "j")
            effective, s = forces[member, index, "S"]
            wall, w = forces[member, index, "N_wall"]
            require("axial_is_pipe_wall_action" in meta["basis"] or wall == effective, "end action convention")
            sign = 1 if index else -1
            value = float(Fraction(value) - sign * axis * (Fraction(wall) - Fraction(effective)))
            sources.extend([w, s])
        add(f"end_force/{member}/{end}/{component}", value, row["unit"], *sources)
    return result


def differences(pair, body, readings):
    definitions = pair[pair["values_field"]]
    operating, sustained = readings
    require(operating.keys() == sustained.keys() == definitions.keys(), "incomplete original pair")
    values = {key: row["value"] - sustained[key]["value"] for key, row in operating.items()}
    target = {k: (v["value"], v["unit"]) for k, v in definitions.items()}
    magnitudes, = [v for k, v in pair.items() if k.endswith("magnitudes")]
    for key, record in magnitudes.items():
        kind, entity, quantity_name = key.split("/")
        prefix, unit = {"translation": ("U", "m"), "rotation": ("R", "rad"),
                        "force": ("F", "N"), "moment": ("M", "N*m")}[quantity_name]
        values[key] = math.hypot(*(values[f"{kind}/{entity}/{prefix}{axis}"] for axis in "XYZ"))
        target[key] = record["from_combined_components"], unit
    address = dict(reference=NAME, request=identity(body), case=pair["id"], states={}, combination=True, solved=True)
    expected, observed = [], []
    for key, (wanted, unit) in target.items():
        row = dict(id=key, unit=unit, kind=KIND[unit])
        expected.append(dict(**row, value=wanted))
        observed.append(dict(**row, value=values[key]))
    result = compare_expected(dict(**address, values=expected), dict(**address, values=observed))
    require(result.passed and len(result.measurements) == len(values), "test-side component or magnitude difference")
    return len(result.measurements)


def check():
    counts = Counter()
    controls = Counter()
    for pair, body in pairs():
        counts[pair["values_field"]] += 1
        for mode in MODES:
            raw = [build.invoke("value", mode, data=encode(body)) for build in live.builds]
            require(live.agreed(raw), pair["id"] + " operand changed in transfer")
            answers = []
            for result in raw:
                admission, reply = json.loads(result)
                require("Ok" in admission and reply["Ok"]["status"]["mechanics"] == "MECHANICS_SOLVED",
                        "difference operand refused")
                envelope = reply["Ok"]
                require(not any(d["severity"] == "blocking" for d in envelope["diagnostics"]), "blocked operand")
                require(not any(r["kind"] == "nonlinear_support_active_set_state_code" for r in envelope["results"]),
                        "an anchored frame acquired a changing support")
                evidence = [r["metadata"]["basis"] for r in envelope["results"]
                            if r["kind"] == "linear_solver_mode_basis"]
                require(len(evidence) == 2 and all("solver_mode=" + mode + ";" in b and
                        "dense_fallback=false;" in b for b in evidence), "operand mode or fallback")
                answers.append(envelope)
            readings = []
            for label in ("operating", "sustained"):
                target = expected(pair, body, label)
                keys = {r["id"]: r["unit"] for r in target["values"]}
                actual = []
                for envelope in answers:
                    rows = observe(body["model"], envelope, label)
                    require({k: r["unit"] for k, r in rows.items()} == keys, "operand units or keys changed")
                    actual.append(dict(reference=target["reference"], request=identity(body), case=label,
                                       states={}, solved=True, values=list(rows.values())))
                readings.append(rows)
                comparison = live.compare("difference operands " + mode, target, *actual)
                counts[mode] += len(comparison.head.measurements)
                if comparison.head.passed:
                    clean = actual[-1]["values"]
                    wrong = dict(clean[0], value=clean[0]["value"] + 1e9)
                    for changed in (clean[1:], [wrong, *clean[1:]]):
                        require(not compare_expected(target, dict(actual[-1], values=changed)).passed,
                                "missing or changed operand accepted")
            controls[mode] += differences(pair, body, readings)
    require(controls == {mode: 1994 for mode in MODES}, "incomplete test-side differences")
    require(counts == {"difference": 10, "undeclared_subtraction": 6, "withheld_would_be_difference": 1,
                       "sparse_interactive": 3612, "dense_scrutiny": 3612}, "incomplete operand readings")
    return dict(counts, product_subtraction="DEL-04-01", reading="W", test_side_controls=dict(controls))
