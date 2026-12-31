"""Exercise captured and constructed refusal controls through their original entries."""

from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from . import moving_contact
from product.reference.archive import attempts, encode, identity, inventory
from product.reference.raw.sources import MODES
from product.reference.translator import translate
from product.reference.translator.typed_only import marker

from . import restored_controls
from .expected.population import require
from .product_source import EARLIER, EXACT as EXACT_CONTRACTS, product_refusal

SKEW = "skew_restraints"
TEMPERATURE = "rt_g5_s2_conditions"
EXACT = "SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED"
NONLINEAR = "SUPPORT_DIRECTION_SKEW_NONLINEAR_MODEL_UNSUPPORTED"
RECORD = "SUPPORT_DIRECTION_RECORD_UNSUPPORTED"
STOPS = "SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED"
REDUNDANT = "SUPPORT_CONSTRAINT_REDUNDANT"
UNCONNECTED = "SUPPORT_DIRECTION_NODE_UNCONNECTED"
SCALED = "SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED"
RANGE = "OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED"
INVALID = "OPERATING_CONDITION_QUANTITY_INVALID"
CONDITION = "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED"
PRIMITIVE = "EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED"
DIFFERENCE = "LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED"

HELD = {REDUNDANT, UNCONNECTED, INVALID, "SUPPORT_DIRECTION_INVALID", "SUPPORT_DIRECTION_ZERO",
        "SUPPORT_DIRECTION_ROTATIONAL_UNSUPPORTED", "SUPPORT_SKEW_REACTION_RANGE_UNSUPPORTED"}
INCLINED = "PRD/REQ-020, CON-09"
MOTION = "PRD/REQ-010, REQ-020, CON-09"
REMOVED = {
    EXACT: INCLINED,
    NONLINEAR: INCLINED,
    RECORD: INCLINED,
    STOPS: INCLINED,
    "SUPPORT_DIRECTION_RANGE_UNSUPPORTED": INCLINED,
    SCALED: "Agent 0 decision in CLM-008, " + INCLINED,
    "IMPOSED_DISPLACEMENT_SKEW_SUPPORT_UNSUPPORTED": MOTION,
    "SUPPORT_SKEW_NODE_PRESCRIBED_MOTION_UNSUPPORTED": MOTION,
    RANGE: "PRD/REQ-012, REQ-093, CON-09",
    PRIMITIVE: "PRD/REQ-010, CON-09",
    CONDITION: "PRD/REQ-012, CON-09",
    DIFFERENCE: "PRD/REQ-011, CON-09",
}


def vector(values):
    return dict(zip("xyz", map(float, values), strict=True))


def restraint_case(template, row):
    """Put the package's kernel constraints on its guided cantilever for the value entry.

    The kernel fixtures specify a unit tip stiffness. Only the refusal of these
    constraints is at issue here. No displacement or reaction is compared.
    """
    request = deepcopy(template)
    model = request["model"]
    stop = model["supports"].pop()
    loads = model["load_cases"][0]["primitive_loads"]
    force = loads.pop()
    for coordinate, component in zip("xyz", row.get("load", row.get("load_at_B")), strict=True):
        value = float.fromhex(component["binary64"])
        if value:
            loads.append(dict(force, id="load:global_" + coordinate, direction="global_" + coordinate,
                              magnitude=dict(value=value, unit="N")))

    def axis(name, dof):
        support = dict(stop, id=name, restraints=[dof])
        del support["direction"]
        model["supports"].append(support)

    def motion(name, dof, value=2**-10):
        load_id = "motion:uz" if name == "guide_uz_B" else "motion:stop"
        loads.append(dict(id=load_id, category="imposed_displacement",
                          target=dict(type="support", support=name, dof=dof), direction=dof,
                          magnitude=dict(unit="m", value=value), dimension="displacement",
                          provenance=stop["provenance"]))

    # Why: Directions and prescribed displacements from skew_reference.py's case builders.
    name = row["name"].removeprefix("P_")
    if name.startswith("K2_"):
        second = {
            "K2_two_stops_3d": (0, 3, 4), "K2_orthogonal_pair": (-4, 3, 0),
            "K2_oblique_pair": (4, 3, 0), "K2_near_parallel": (3, 4 + 2**-48, 0),
            "K2_parallel": (6, 8, 0), "K2_antiparallel_scaled": (-3 / 1024, -4 / 1024, 0),
            "K2_axis_plus_two_stops_redundant": (3, 4, 7), "K2_three_stops_fixed": (0, 3, 4),
        }[name]
        if name == "K2_axis_plus_two_stops_redundant":
            axis("uz_B", "UZ")
        directions = [(3, 4, 0), second]
        if name == "K2_three_stops_fixed":
            directions.append((1, 1, 1))
        for i, d in enumerate(directions, 1):
            model["supports"].append(dict(stop, id=f"stop_{i}", direction=vector(d)))
        return request

    if name in {"R4_redundant_axes", "R4_redundant"}:
        axis("ux_B", "UX")
        axis("uy_B", "UY")
    else:
        if "guide_plus_stop" in name:
            axis("guide_uz_B", "UZ")
            stop["direction"] = vector((3, 4, 5))
        if name == "K3_B_plane_13":
            stop["direction"] = vector((1, 3, 0))
        if name == "K3_A_ground_x_with_ux_held":
            axis("ux_B", "UX")
            stop["restraints"] = ["UX"]
        if "moving_guide" in name:
            motion("guide_uz_B", "UZ", 2**-10 if name == "K3_moving_guide_plus_stop" else 2**-11)
        if name != "K3_moving_guide_plus_stop":
            # Why: Both proposed ground meanings have the same authored primitive.
            motion("stop_B", stop["restraints"][0])
    model["supports"].append(stop)
    return request


def named_cases(skew, conditions):
    """Read the expectations separately from the product's answers."""
    seeds = {r["id"][:12]: translate(r["request"]) for r in inventory()
             if r["id"][:12] in {"37f31a1c65c1", "0e46bb2e1e36", "44eaff7265a5",
                                 "b7e3974f043d", "716f4eab084d"}}
    stop = seeds["37f31a1c65c1"]
    exact = deepcopy(stop)
    model = exact["model"]
    model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model="euler_bernoulli")
    model["pipe_segments"][0]["section"]["corrosion_allowance"] = dict(value=0., unit="m")
    model["load_cases"][0]["pressure_regions"] = []
    yield "P_R1_stop", [EXACT], exact
    nonlinear = seeds["0e46bb2e1e36"]
    yield "P_R1_stop_with_gap", [NONLINEAR], nonlinear
    yield "unconnected", [UNCONNECTED], seeds["b7e3974f043d"]
    yield "tiny_tip_load", [SCALED], seeds["44eaff7265a5"]
    for row in skew["direction_policy"]:
        if "code" not in row["expect"] or row["name"] == "non_finite_overflow_text":
            continue
        body = deepcopy(stop)
        body["model"]["supports"][2]["direction"] = (
            vector(map(float.fromhex, row["authored"])) if "authored" in row else json.loads(row["authored_json"])
        )
        yield row["name"], [row["expect"]["code"]], body
    for name, fields in (
        ("anchor", dict(family="anchor")), ("guide", dict(family="guide")),
        ("inferred", {}), ("nonlinear", nonlinear["model"]["supports"][-1]),
        ("two_dofs", dict(restraints=["UX", "UY"])),
        ("rotation", dict(restraints=["RX"], direction=vector((1, 1, 0)))),
    ):
        body = deepcopy(stop)
        support = body["model"]["supports"][2]
        if name == "inferred":
            del support["family"]
        support.update(fields)
        yield name, ["SUPPORT_DIRECTION_ROTATIONAL_UNSUPPORTED" if name == "rotation" else RECORD], body
    for section in ("kernel", "product"):
        for row in skew[section]["cases"]:
            codes = [v for v in (row.get("s_k1_refusal"), row["expect"].get("code")) if v]
            if codes:
                yield row["name"], codes, restraint_case(stop, row)
    for row in conditions["temperature_differences"]:
        if row["id"].startswith("refused_"):
            body = deepcopy(seeds["716f4eab084d"])
            condition_set, = body["model"]["condition_sets"]
            for source, dest, key in (("temperature", condition_set["conditions"][0], "temperature"),
                                      ("installation", condition_set, "installation_temperature")):
                dest[key] = {k: row[source][k] for k in ("unit", "value")}
            yield row["id"], [row["refused"]], body


def direct(tool, skew, *, base):
    """The overflow text has no JSON value. Attribution supplies reaction rows, not a model."""
    overflow, = [r for r in skew["direction_policy"] if r["name"] == "non_finite_overflow_text"]
    reaction, = [r for r in skew["attribution_range"] if r["expect"].get("code")]
    direction = json.loads(overflow["authored_json"], parse_float=str)
    require(direction == dict(x="1e999", y=0, z=0) and not reaction["held_axes"], "direct input changed")
    data = [direction["x"], list(map(float.fromhex, reaction["authored"])),
            [float.fromhex(v["binary64"]) for v in reaction["rows_r"]]]
    with TemporaryDirectory() as folder:
        source = Path(__file__).with_suffix(".rs")
        if base:
            earlier = Path(folder) / source.name
            earlier.write_text(source.read_text().replace("nonlinear_model: false,", "pressure_contract: true, nonlinear_model: false,"))
            source = earlier
        probe = tool.probe(source,
                           ("open_pipe_stress_frame_kernel", "open_pipe_stress_product_physics", "serde_json"),
                           Path(folder) / "refusals")
        observed = json.loads(tool.invoke(probe, data=encode(data)))
    for row, code in zip((overflow, reaction), observed, strict=True):
        require(code == row["expect"]["code"] and code in HELD, row["name"] + " wrong kernel refusal")
        yield row["name"], dict(entry="kernel", expected=[code], codes=[code], solved=False)


def blocking(rows):
    return [(r["code"], r["id"], r["affected_refs"]) for r in rows if r["severity"] == "blocking"]


def error_code(error):
    # Why: A serde field error has no separate diagnostic code.
    return error if error.startswith("request:") else error.split(":")[0]


def observe(tool, request, mode, entry="value", *, control_request=None, replies=None):
    def invoke(*args, data):
        raw = tool.invoke(*args, data=data)
        if replies is not None:
            slot = (identity(request), entry, mode)
            require(slot not in replies, "duplicate control reply")
            replies[slot] = raw
        return json.loads(raw)

    if entry == "typed":
        # Why: Only the original typed calls may supply nonfinite bit patterns.
        tag = marker(request)
        env = invoke("typed", mode, *(tag[::-1] if tag else ()), data=encode(request))
        admission = None
    else:
        admission, result = invoke("value", mode, data=encode(request))
        if "Err" in result:
            require(admission == result and result["Err"], "value entry error disagrees with admission")
            return dict(solved=False, codes=[error_code(result["Err"])], error=result["Err"])
        env = result["Ok"]
    status = env["status"]["mechanics"]
    stops = blocking(env["diagnostics"])
    observation = dict(solved=status == "MECHANICS_SOLVED", status=status, published=len(env["results"]),
                       codes=[code for code, _, _ in stops],
                       warnings=[r["code"] for r in env["diagnostics"] if r["severity"] == "warning"])
    if observation["solved"]:
        if control_request is not None:
            require(entry == "value", "unexpected reversal entry")
            observation["direct_check"] = restored_controls.direct_check(control_request, request, mode, env)
        observation.update(contract=env.get("producer", {}).get("semantic_contract_id"),
                           exact_cases=[c["load_case_id"] for c in env.get("contract_evidence", {}).get("exact_cases", [])],
                           published_cases=sorted({r["basis_ref"]["ref_id"] for r in env["results"]
                                                   if r.get("basis_ref", {}).get("ref_type") == "load_case"}))
    else:
        product_refusal(request["model"], env, "refusal control")
        observation["producer"] = env["producer"]["semantic_contract_id"]
    if admission is not None:
        before, generation = admission["Ok"]
        observation.update(formation=blocking(before), generation=blocking(generation), refusals=stops)
    return observation


def enforce(name, expected, observed, *, base):
    """An earlier gate masks only the specific input to which it applies."""
    codes = observed["codes"]
    for code in HELD.intersection(expected):
        allowed = {code}
        if base and code in (REDUNDANT, UNCONNECTED):
            allowed.add(EXACT)
        if code == REDUNDANT and STOPS in expected:
            allowed.add(STOPS)
        require(observed.get("status") == "MODEL_INCOMPLETE" and not observed["published"]
                and codes and codes[0] in allowed,
                f"{name}: expected {code} without results, got {observed}")
        if codes[0] != code:
            observed["earlier_refusal"] = dict(code=codes[0], masks=code,
                                               lifted_by="DEL-03-04" if codes[0] == STOPS else "DEL-03-13")
    if name == "P_R1_stop_with_gap":
        code = EXACT if base else NONLINEAR
        require(observed.get("status") == "MODEL_INCOMPLETE" and not observed["published"]
                and codes == [code] and observed["formation"] == observed["refusals"]
                and not observed["generation"] and len(observed["formation"]) == 1
                and observed["formation"][0][2] == ["stop_B"],
                f"{name}: admission and solve must refuse stop_B before formation by {code}: {observed}")


def kinds(model):
    cases = model.get("load_cases", [])
    return [k for k, present in (
        ("motion", any(load.get("category") == "imposed_displacement"
                       for case in cases for load in case.get("primitive_loads", []))),
        ("condition", any("condition_use" in c for c in cases)),
        ("skew", any("direction" in s for s in model.get("supports", []))),
        ("difference", any("difference_basis" in c for c in model.get("combinations", []))),
    ) if present]


def controls():
    for call in attempts():
        outcome = call["outcome"]
        if not outcome.get("blocking") and not outcome.get("error"):
            continue
        if call.get("excluded") and call["test"] not in {
            "e6_the_exact_route_refuses_every_use_and_the_blanket_code_is_gone",
            "v5_the_member_on_the_exact_route_is_refused_by_name",
        }:
            continue
        model = (call["request"] or call["input"]).get("model", {})
        selected = kinds(model)
        if selected or any("DUPLICATE" in code for code, _ in outcome.get("blocking", [])):
            yield call, selected


def exact_solution(label, model, result):
    cases = [c["id"] for c in model["load_cases"]]
    require(result["solved"] and result["published"] and not result["codes"]
            and not result["formation"] and not result["generation"]
            and result["contract"] in EXACT_CONTRACTS and result["exact_cases"] == cases
            and result["published_cases"] == sorted(cases)
            and "NONLINEAR_SUPPORT_LOOP_NOT_CONVERGED" not in result["warnings"],
            f"{label}: expected exact solutions for {cases}, got {result}")


def assigned(call, model, original):
    """Classify the original control without consulting this build's diagnostics.

    An empty list requires a solve. A list of codes requires those blockers,
    including repeated codes. A place, when supplied, binds the new reason.
    """
    cases = model["load_cases"]
    case = cases[0]
    use = case.get("condition_use", {})
    combos = model.get("combinations", [])

    def blocked(reason, *findings):
        return reason, [code for code, _ in findings], list(findings)

    if original == ["DUPLICATE_ID"] and not kinds(model):
        ids = Counter(load["id"] for c in cases for load in c["primitive_loads"])
        repeated, = [name for name, count in ids.items() if count > 1]
        return blocked("duplicate primitive load outside the four kinds", (original[0], [repeated]))
    if "LOAD_COMBINATION_DUPLICATE_TERM" in original:
        combo, = combos
        if "terms" in combo:
            left, right = [t["load_case"] for t in combo["terms"]]
            reason = "repeated load case"
        else:
            left, right = combo["minuend_id"], combo["subtrahend_id"]
            reason = "self-subtraction"
        require(left == right, "missing duplicate operand")
        return blocked(reason, ("LOAD_COMBINATION_DUPLICATE_TERM", [combo["id"], left]))
    if "NONLINEAR_SUPPORT_LAW_UNMET" in original:
        # Why: The original tests alter the judged facts after solving the intact model.
        require(call["test"].startswith("support_law_gate_tests::table::round_two_"),
                "unrecognized injected fault")
        return "intact input of injected law failure", [], None
    if "NONLINEAR_SUPPORT_NONCONVERGENCE" in original and case["id"] in {"load:ROT-BOUNDARY", "load:BOUNDARY"}:
        require(call["test"].endswith("r_a_references_bind_and_match_in_both_modes"), "unknown A-1 caller")
        if case["id"] == "load:BOUNDARY" and call["mode"] == "SparseInteractive":
            return blocked("A-1 sparse nonconvergence",
                           ("NONLINEAR_SUPPORT_NONCONVERGENCE", [case["id"], "active-set:support:PROP"]),
                           ("SOLVER_SYSTEM_BLOCKED", [case["id"]]))
        return "A-1", [], None
    if EXACT in original:
        support, = [s for s in model["supports"] if "direction" in s]
        require(support["family"] in {"constant_effort_support", "variable_spring_hanger", "line_stop"}
                and not any("nonlinear" in s for s in model["supports"])
                and sum(x != 0 for x in support["direction"].values()) >= 2, "expected inclined linear support")
        return "lifted", [], None
    if PRIMITIVE in original:
        load, = [l for l in case["primitive_loads"] if l["category"] == "imposed_displacement"]
        target = load["target"]
        require(target["type"] == "support", "expected support motion")
        if "analysis_state" in case:
            return blocked("load/reference state requires boundary_motion, even for an unlisted primitive",
                           (PRIMITIVE, [load["id"], case["id"], target["support"]]))
        return "lifted", [], None
    if "LOAD_CASE_TEST_CONDITION_PRESSURE_FREE" in original:
        require(case["test_condition"]["kind"] == "hydrostatic" and "contents_density" not in use
                and set(use) == {"temperature", "added_weight"}, "changed hydrostatic control")
        return blocked("hydrostatic case uses ordinary conditions, lacks contents and occurs in combinations",
                       (CONDITION, [case["id"]]), ("LOAD_CASE_TEST_CONTENTS_UNSELECTED", [case["id"]]),
                       *(("COMBINATION_HYDROSTATIC_TEST_WITHHELD", [c["id"], case["id"]]) for c in combos))
    if CONDITION in original:
        contract = model["pressure_contract"]
        if contract["version"] == "2.0.0":
            return blocked("retired pressure contract", ("PRESSURE_MODEL_REAUTHOR_REQUIRED", ["pressure_contract"]))
        if contract["mode"] == "unknown":
            return blocked("unknown pressure contract", ("PRESSURE_CONTRACT_UNSUPPORTED", ["pressure_contract"]))
        if "pressure" in use:
            return blocked("ordinary case pressure selection awaits DEL-03-03", (CONDITION, [case["id"]]))
        if "wind_exposure" in use:
            require("wind" not in case.get("equivalent_static", {}), "wind unexpectedly supplied")
            return blocked("wind exposure without a wind load",
                           ("LOAD_CASE_CONDITION_WIND_INPUT_MISSING", [case["id"]]))
        if "temperature" in use:
            pipe, = model["pipe_segments"]
            material, = [m for m in model["materials"] if m["id"] == pipe["material"]]
            require("thermal_expansion_coefficient" not in material, "thermal coefficient unexpectedly supplied")
            load_id = f"load:condition-temperature:{len(case['id'])}:{case['id']}:{len(pipe['id'])}:{pipe['id']}"
            return blocked("temperature load lacks expansion coefficient",
                           ("THERMAL_EXPANSION_INPUT_MISSING", [case["id"], load_id, material["id"]]))
        require(use == {"added_weight": True}, "unrecognized condition use")
        return "lifted", [], None
    if DIFFERENCE in original:
        combo, = combos
        require({combo["minuend_id"], combo["subtrahend_id"]} == {c["id"] for c in cases},
                "missing difference operands")
        return "lifted", [], None
    if RECORD in original:
        support, = [s for s in model["supports"] if "direction" in s]
        require(support["family"] == "guide", "expected directed guide")
        return blocked("inclined guide deferred to DEL-03-04", (RECORD, [support["id"]]))
    if "IMPOSED_DISPLACEMENT_TARGET_INVALID" in original:
        load, = case["primitive_loads"]
        require(load["target"]["type"] in {"node", "element"}, "expected invalid motion target")
        return blocked("motion does not target a support", (original[0], [load["id"], case["id"]]))
    if set(original).intersection(REMOVED):
        piece = "DEL-03-03" if RANGE in original else "DEL-03-04"
        return "deferred to " + piece, original, None
    return "original blocking reason", original, None


def check_control(call, result, label, *, base, repaired=False):
    outcome = call["outcome"]
    if "error" in outcome:
        require(result.get("error") == outcome["error"] and not result["solved"],
                label + " changed refusal before typed capture")
        return "raw input error"
    if base:
        require(result.get("status") == "MODEL_INCOMPLETE" and result["codes"] and not result["published"],
                label + " missing base refusal")
        return "base refusal"
    original = [code for code, _ in outcome["blocking"]]
    model = call["input"]["model"]
    if original == [STOPS]:
        first, second = [s for s in model["supports"] if "direction" in s]
        # Why: The parallel stops can reach the rank refusal before the stops-per-node limit.
        if first["node"] == second["node"] and all(
            second["direction"][axis] == 2 * first["direction"][axis] for axis in "xyz"
        ):
            enforce(label, [STOPS, REDUNDANT], result, base=False)
            return "parallel rigid stops"
    reason, blockers, places = assigned(call, model, original)
    if repaired and reason == "A-1 sparse nonconvergence":
        require(identity(call["request"]) == moving_contact.A1 and
                identity(call["input"]) == moving_contact.RAW[moving_contact.A1][0]
                and call["entry"] == "value" and call["mode"] == "SparseInteractive",
                label + " unrecognized prop reversal")
        exact_solution(label, model, result)
        return "A-1"
    if not blockers:
        exact_solution(label, model, result)
    else:
        require(result.get("status") == "MODEL_INCOMPLETE" and not result["published"]
                and Counter(result["codes"]) == Counter(blockers),
                f"{label}: {reason}, expected {blockers}, got {result}")
        if places:
            actual = [(code, refs) for code, _, refs in result["refusals"]]
            require(sorted(actual) == sorted(places), f"{label}: {reason} at the wrong place {actual}")
    return reason


def check_fault_inputs(directory, primary):
    """Bind the W16 probe fixtures to the original value calls, by input and mode."""
    def captured(name, case=None):
        doc = json.loads((directory / (name + ".json")).read_bytes())
        model = doc["model"]
        require(model["schema_version"] == "0.8.0" and "pressure_contract" not in model, name)
        model["schema_version"] = "0.9.0"
        if case:
            model["load_cases"] = [c for c in model["load_cases"] if c["id"] == case]
        return identity(doc)

    c7 = captured("c7")
    expected = {(captured("b1", "load:ACTIVE"), "value", "DenseScrutiny"): 49,
                (captured("b3", "load:STICK"), "value", "DenseScrutiny"): 65,
                (c7, "value", "DenseScrutiny"): 1, (c7, "value", "SparseInteractive"): 1}
    counts = {key: len(row["original_faults"]) for key, row in primary.items() if "original_faults" in row}
    require(counts == expected, f"changed support-law fault inputs or modes: {counts}")


def run_controls(tool, base, *, repaired=False, replies=None):
    """Preserve the original entry, variant and mode, including refusals before typed capture."""
    entries = {}
    for call, selected in controls():
        entry, mode = call["entry"], call["mode"]
        key = identity(call["input"]), entry, mode
        outcome = call["outcome"]
        expected = sorted({code for code, _ in outcome.get("blocking", [])} or {error_code(outcome["error"])})
        if key not in entries:
            reference = call["request"] if selected and not base else None
            result = observe(tool, call["input"], MODES[mode], entry, control_request=reference,
                             replies=replies if selected else None)
            enforce(key[0], expected, result, base=base)
            assignment = check_control(call, result, f"{key[0]} {entry} {mode}", base=base, repaired=repaired)
            entries[key] = dict(input=key[0], entry=entry, mode=mode, kinds=selected,
                                request=identity(call["request"]) if call["request"] else None,
                                packages=call["packages"], callers=[], expected=expected,
                                assignment=assignment, **result)
        row = entries[key]
        require(row["expected"] == expected, "different control expectations " + key[0])
        row["callers"].append([call["site"], call["test"]])
        if "NONLINEAR_SUPPORT_LAW_UNMET" in expected:
            # Why: Identical valid requests can have different injected facts.
            row.setdefault("original_faults", []).append(outcome["blocking"])
    # Why: Both routes name the earlier producer on an invalid schema or contract, so the reply cannot show its source.
    require(sum(row.get("producer") == EARLIER for row in entries.values()) == 12, "changed controls without a distinct producer")
    primary = {key: row for key, row in entries.items() if row["kinds"]}
    require(sum(len(row["callers"]) for row in primary.values()) == 478
            and identity(sorted(primary)) == "03c323ac158cd12ab5e4a79df35c4b44a6d46e99dcbfb075a84541e4a9402e83",
            "changed four-kind refusal controls")
    outside = [row for row in entries.values() if not row["kinds"]]
    require(len(outside) == 6 and len({row["input"] for row in outside}) == 4, "missing duplicate control")
    check_fault_inputs(tool.root / "product/reference/validation/references/w16_nonlinear_motion/requests", primary)
    if not base:
        solved = Counter(row["assignment"] for row in primary.values() if row["solved"])
        require(solved == {"lifted": 12, "A-1": 3 + repaired, "intact input of injected law failure": 4},
                f"unexpected solved control population {solved}")
    return list(primary.values()), outside


def check(tool, *, base=False, repaired=False, replies=None):
    """Run once per product build. Independent numerical comparisons run separately."""
    def read(package):
        path = tool.root / "product/reference/validation/references" / package / "references.json"
        return json.loads(path.read_bytes())

    skew, conditions = read(SKEW), read(TEMPERATURE)
    cases = dict(direct(tool, skew, base=base))
    for name, expected, request in named_cases(skew, conditions):
        require(name not in cases, "duplicate refusal case " + name)
        observations = {}
        for mode in MODES.values():
            result = observe(tool, request, mode)
            enforce(name, expected, result, base=base)
            if name == "P_R1_stop" and not base:
                exact_solution(name, request["model"], result)
            observations[mode] = result
        cases[name] = dict(entry="value", input=identity(request), expected=expected, modes=observations)

    negatives = {r["code"]: r["inputs"] for r in skew["negatives"]}
    require(len(negatives) == len(skew["negatives"]) == 14, "skew negatives changed")
    references = {}
    # Why: Generated variants cannot supply missing case names in the original package.
    named = {r["name"] for part in ("kernel", "product") for r in skew[part]["cases"]}
    named.update(r["name"] for part in ("direction_policy", "attribution_range") for r in skew[part])
    named.update(r["id"] for r in conditions["temperature_differences"])
    for code in [*negatives, INVALID, RANGE]:
        names = [name for name, case in cases.items() if code in case["expected"]]
        require(code in HELD or code in REMOVED, "unclassified reference " + code)
        source_cases = ["P_R1_stop"] if code == NONLINEAR else sorted(named.intersection(names))
        references[code] = dict(held=code in HELD, cases=names, named_cases=source_cases,
                                inputs=negatives.get(code, names), clause=REMOVED.get(code))
    require({code for case in cases.values() for code in case["expected"]} == set(references),
            "missing or unexpected refusal expectation")
    require(len(cases) == 55 and sum(name.startswith("refused_") for name in cases) == 8,
            "refusal case population changed")
    controls, outside = run_controls(tool, base, repaired=repaired, replies=replies)
    return dict(references=references, cases=cases, controls=controls, not_held=REMOVED,
                outside_duplicates=outside)
