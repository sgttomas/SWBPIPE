"""Independent dry cantilevers with positive mill deductions and a fixed tip load."""

from itertools import product
import json

from product.reference.archive import encode, identity
from product.reference.comparison import compare_expected

from .annular import MODES
from .population import require

EB, TIM = "euler_bernoulli", "timoshenko_annulus_energy_v1"
E, G = 200e9, 80e9
AXIAL, LATERAL = 6000., 1000.
LENGTHS = (2.5, 1.75)
DIAMETERS = (0.25, 0.1875)
WALLS = (1 / 64, 3 / 256)
MILLS = (1 / 512, 1 / 1024)
ALLOWANCES = (None, 0., 1 / 1024, 3 / 1024)


def request(allowances, theory, declared, *, native=False):
    def metres(value):
        return dict(value=value, unit="m")

    nodes = [dict(id="A", position=dict(x=0., y=0., z=0.), provenance="invented")]
    pipes = []
    for i, allowance in enumerate(allowances):
        a, b = "ABC"[i:i + 2]
        nodes.append(dict(id=b, position=dict(x=sum(LENGTHS[:i + 1]), y=0., z=0.), provenance="invented"))
        section = dict(outside_diameter=metres(DIAMETERS[i]), wall_thickness=metres(WALLS[i]),
                       mill_tolerance=metres(MILLS[i]))
        if native:
            section["mechanical_wall"] = "nominal"
        if allowance is not None:
            section["corrosion_allowance"] = metres(allowance)
        pipes.append({"id": a + b, "from": a, "to": b, "material": "steel", "section": section,
                      "y_reference": dict(x=0., y=1., z=0.), "provenance": "invented"})
    loads = [dict(id=axis, category="concentrated_force", direction="global_" + axis,
                  magnitude=dict(unit="N", value=value), dimension="force",
                  target=dict(type="node", node=nodes[-1]["id"]), provenance="invented")
             for axis, value in (("x", AXIAL), ("y", LATERAL))]
    case = dict(id="dry", primitive_loads=loads, provenance="invented")
    model = dict(
        schema_version="0.9.0", document_kind="openpipestress.product_preview.model",
        project=dict(id="mill", units=dict(length="m", force="N", angle="rad", pressure="Pa",
                                          stress="Pa", temperature="degC")),
        analysis_status=dict(mechanics="not_run", rule_check="not_run", professional_acceptance="not_requested"),
        nodes=nodes, pipe_segments=pipes, load_cases=[case],
        materials=[dict(id="steel", elastic_modulus=dict(value=E, unit="Pa"), shear_modulus=dict(value=G, unit="Pa"),
                        provenance="invented")],
        supports=[dict(id="anchor", node="A", family="anchor", restraints="UX UY UZ RX RY RZ".split(),
                       provenance="invented")],
    )
    if declared:
        model["pressure_contract"] = dict(version="3.0.0", mode="exact_pressure_v3", shear_model=theory)
        case["pressure_regions"] = []
    elif theory == TIM:
        model["model_settings"] = dict(shear_model=theory)
    return dict(model=model, materials=[])


def diagnostics(envelope, allowances, *, native=False):
    """A missing input must stay attached to its own member and case."""
    missing = ["ABC"[i:i + 2] for i, value in enumerate(allowances) if value is None]
    for code, severity, fields in (
        ("REDUCED_SECTION_ALLOWANCE_MISSING", "warning", ["corrosion_allowance"]),
        ("MILL_SECTION_STIFFNESS", "info", ["mill_tolerance", "corrosion_allowance"]),
    ):
        rows = [d for d in envelope["diagnostics"] if d["code"] == code]
        members = [] if native and code == "MILL_SECTION_STIFFNESS" else missing
        require(sorted(d["affected_refs"] for d in rows) == [[p, "dry", *fields] for p in members]
                and all(d["severity"] == severity for d in rows), f"incorrect {code} for {missing}")
    if missing:
        require(envelope["summary"].get("max_open_formula_stress_reduced_section") is None,
                "incomplete reduced section has a headline")


def sections(case, i, allowance, theory, add, native):
    from product.reference.validation.references.annular_bend_elasticity.generators.frame_solver import Section

    member = "ABC"[i:i + 2]
    diameter, wall, mill = DIAMETERS[i], WALLS[i], MILLS[i]
    record, = [s for s in case["pipe_sections"] if s["pipe_id"] == member]
    nominal = Section(diameter, wall, E, G)
    if allowance is None:
        secondary = "mill_section"
        thinner = Section(diameter, wall - mill, E, G)
        require(record["pressure_bore"] is None and record["reduced_section"] is None, "assumed allowance")
        stiffness = nominal if native else thinner
        if native:
            require(record.get("mill_section") is None and record.get("stiffness_basis") == "nominal_section",
                    "native pipe uses the historical wall")
    else:
        secondary = "reduced_section"
        thinner = Section(diameter, wall - mill - allowance, E, G)
        require(record["pressure_bore"]["ri_m"] == thinner.ri and record.get("mill_section") is None,
                "incorrect reduced bore or extra mill section")
        stiffness = nominal
    require(record["outside_diameter_m"] == diameter and record["ro_m"] == nominal.ro
            and record["wall_thickness_m"] == wall and record["mill_tolerance_m"] == mill
            and record["corrosion_allowance_m"] == allowance
            and record.get("stiffness_basis", "nominal_section")
            == ("mill_section" if allowance is None and not native else "nominal_section"), f"wrong section for {member}")
    beam = record["beam_theory"]
    require(beam["model"] == theory, f"wrong theory for {member}")
    if theory == TIM:
        add(member + "/kappa", "shear_factor", None, stiffness.kappa, beam["shear_factor"])
        add(member + "/shear_area", "area", "m2", stiffness.As, beam["shear_area_m2"])
    else:
        require("shear_area_m2" not in beam and "shear_factor" not in beam, "unexpected shear area")
    bases = {"nominal_section": nominal}
    if not native or allowance is not None:
        bases[secondary] = thinner
    for basis, section in bases.items():
        values = record[basis]
        label = member + "/" + basis
        require(values["wall_m"] == section.t and values["ri_m"] == section.ri, label + " geometry")
        add(label + "/A", "area", "m2", section.A, values["As_m2"])
        add(label + "/I", "section_inertia", "m4", section.I, values["I_m4"])
        add(label + "/J", "section_inertia", "m4", section.J, values["J_m4"])
        add(label + "/Z", "section_modulus", "m3", section.I / section.ro, values["Z_m3"])
    return stiffness, bases


def advance(motion, arm, length, section, theory):
    """Integrate M(x) = F (arm - x) along one span, carrying its incoming slope."""
    x, y, angle = motion
    x += AXIAL * length / (E * section.A)
    curvature = LATERAL / (E * section.I)
    y += angle * length + curvature * length**2 * (arm / 2 - length / 6)
    if theory == TIM:
        y += LATERAL * length / (G * section.As)
    angle += curvature * length * (arm - length / 2)
    return x, y, angle


def stresses(read, member, arm, length, bases, add):
    """The annular Saint-Venant maximum follows the U4b independent reference."""
    stations = ("end_i", "quarter_1", "midspan", "quarter_3", "end_j")
    for j, loc in enumerate(stations):
        moment = LATERAL * (arm - length * j / 4)
        for component, unit, value in (("axial_force", "N", AXIAL), ("shear_force_y", "N", LATERAL),
                                       ("bending_moment_z", "N*m", moment)):
            row = read("element_local_" + component, member, component, unit, loc, raw=True)
            add(row["id"], "force" if unit == "N" else "moment", unit, -value if j == 0 else value, row["value"])
        for basis, s in bases.items():
            axial = AXIAL / s.A
            bending = moment * s.ro / s.I
            shear = LATERAL * ((3 + 2 * s.nu) * s.ro**2 + (1 + 2 * s.nu) * s.ri**2) / (4 * (1 + s.nu) * s.I)
            for kind, component, value in (
                ("axial_normal_stress", "axial_normal_stress", axial),
                ("bending_normal_stress_z", "bending_normal_stress_z", bending),
                ("normal_stress_extreme", "sigma_plus", axial + bending),
                ("normal_stress_extreme", "sigma_minus", axial - bending),
                ("transverse_shear_stress_maximum", "tau_v_max", shear),
            ):
                row = read("element_local_" + kind, member, component, "MPa", loc, basis, raw=True)
                require(row["id"].endswith(":" + basis.replace("_", "-")), "mislabelled stress " + row["id"])
                add(row["id"], "stress", "Pa", value, row["value"] * 1e6)
            if j == 0:
                peak = read("pipe_elastic_normal_stress_maximum_v2", member, "maximum_absolute_normal_stress",
                            "Pa", "governing_station", basis, raw=True)
                require(peak["id"].endswith(":" + basis), "mislabelled maximum")
                add(peak["id"], "stress", "Pa", axial + bending, peak["value"])


def compare(body, envelope, allowances, theory, native):
    from .fittings.common import Output

    case, = envelope["contract_evidence"]["exact_cases"]
    require(case["load_case_id"] == "dry" and len(case["pipe_sections"]) == len(allowances),
            "incomplete dry case evidence")
    output = Output(envelope, "dry")
    expected, actual = [], []

    def read(kind, member, component, unit, location=None, basis="", raw=False):
        row = output.row(kind, member, location, component, basis)
        require(row["unit"] == unit, "wrong unit at " + row["id"])
        return row if raw else row["value"]

    def add(key, kind, unit, target, value):
        entry = dict(id=key, kind=kind, unit=unit)
        geometry = kind in {"area", "section_inertia", "section_modulus", "shear_factor"}
        expected.append(dict(**entry, value=target, origin="without_solve" if geometry else "solved"))
        actual.append(dict(**entry, value=value))

    arm = sum(LENGTHS[:len(allowances)])
    for component, value in zip(("Fx", "Fy", "Fz", "Mx", "My", "Mz"),
                                (-AXIAL, -LATERAL, 0., 0., 0., -LATERAL * arm), strict=True):
        kind, unit = ("force", "N") if component[0] == "F" else ("moment", "N*m")
        add(component, kind, unit, value, read("support_reaction_component_v2", "anchor", component, unit))
    motion = (0., 0., 0.)
    for i, allowance in enumerate(allowances):
        member = "ABC"[i:i + 2]
        stiffness, bases = sections(case, i, allowance, theory, add, native)
        labels = {r["metadata"]["basis"].partition("; section_basis=")[2] for r in envelope["results"]
                  if r["entity_ref"] == member and "stress" in r["kind"]}
        require(labels == bases.keys(), f"unexpected stress sections {member} {labels}")
        motion = advance(motion, arm, LENGTHS[i], stiffness, theory)
        for component, target in zip(("displacement_x", "displacement_y", "rotation_z"), motion, strict=True):
            node = member[-1]
            rotate = component == "rotation_z"
            value = read("global_nodal_" + component, node, "nodal_" + component, "rad" if rotate else "mm")
            add(node + "/" + component, "rotation" if rotate else "displacement", "rad" if rotate else "m",
                target, value if rotate else value / 1000)
        stresses(read, member, arm, LENGTHS[i], bases, add)
        arm -= LENGTHS[i]
    address = dict(reference="dry cantilever", case="dry", request=identity(body), states={}, solved=True)
    result = compare_expected(dict(**address, values=expected), dict(address, values=actual, states=output.states))
    count = 6 + len(allowances) * (80 if theory == TIM else 78)
    if native:
        # Why: With no allowance there is no second section (four geometric values and 26 stresses).
        count -= 30 * allowances.count(None)
    require(result.passed and len(result.measurements) == len(expected) == count,
            f"{theory} {allowances} dry cantilever disagreement {result.failures[:2]}")
    return result


def check(tool):
    """Compare each section choice directly and keep the pressure declaration immaterial."""
    layouts = [(a,) for a in ALLOWANCES] + [pair for a in ALLOWANCES[1:] for pair in ((None, a), (a, None))]
    stable = {}
    largest = count = runs = 0
    for theory, mode, allowances, native in product((EB, TIM), MODES, layouts, (False, True)):
        replies = []
        for declared in (False, True):
            body = request(allowances, theory, declared, native=native)
            raw = tool.invoke("value", mode, data=encode(body))
            replies.append(raw)
            admission, solve = json.loads(raw)
            require("Ok" in admission and "Ok" in solve, f"dry case refused {admission}")
            require(not any(d["severity"] == "blocking" for group in admission["Ok"] for d in group),
                    f"dry case admission blocked {admission}")
            envelope = solve["Ok"]
            require(envelope["producer"]["semantic_contract_id"] == "openpipestress.result_semantics/0.3.0/pressure-3"
                    and not any(d["severity"] == "blocking" for d in envelope["diagnostics"]), "wrong dry solve")
            row, = [r for r in envelope["results"] if r["kind"] == "linear_solver_mode_basis"]
            mode_basis = row["metadata"]["basis"]
            require(f"solver_mode={mode};" in mode_basis and "dense_fallback=false;" in mode_basis, "wrong dry mode")
            diagnostics(envelope, allowances, native=native)
            report = compare(body, envelope, allowances, theory, native)
            largest = max(largest, *(float(m.error / m.allowance) for m in report.measurements))
            count += len(report.measurements)
            runs += 1
            key = (theory, mode, native, len(allowances) if native else tuple(a is None for a in allowances))
            kept = encode([r for r in envelope["results"]
                           if not r["id"].endswith((":reduced-section", ":reduced_section"))])
            require(stable.setdefault(key, kept) == kept, "unchanged dry basis gave different results")
        require(replies[0] == replies[1], f"pressure declaration changed {theory} {mode} {allowances}")
    require(runs == 160 and len(stable) == 24, "incomplete dry cantilever grid")
    return dict(solves=runs, measurements=count, maximum_use=largest)
