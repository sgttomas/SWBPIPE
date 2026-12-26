"""Bind ten original component reference families to sparse value-entry observations.

The archive fixes the request identities before measurement. Only the original
numerical consumers receive the matching expected values. For example, I7's
semantic-reader calls omit a pressure setting. Their project IDs alone would
select the wrong reference. The details include every other consumer.
"""

import json
import struct
from collections import Counter, defaultdict
from contextlib import closing
from copy import deepcopy
from fractions import Fraction
from functools import lru_cache
from hashlib import sha256
from math import hypot, sqrt

from product.reference import archive

from . import binding, live
from .live import all_pairs

ROOT = archive.DATA.parent / "validation/references"
TOTAL = {
    "t4_i7": 331,
    "t4_i8": 16,
    "t4_i12": 13,
    "t4_u4a": 22,
    "t4_u4b": 25,
    "t4_u5a": 22,
    "t4_u5b": 50,
    "t4_u6": 10,
    "t4_u8": 17,
    "t4_o13": 2,
}
FILES = dict(
    zip(
        TOTAL,
        [
            "u2_reference_cases.json",
            "rebuilt_reference_cases.json",
            "u3_reference_cases.json",
            "oracle.json",
            "oracle.json",
            "oracle.json",
            "oracle.json",
            "oracle.json",
            "product_cases.json",
            "o13_candidates.json",
        ],
    )
)
BASES = ("nominal_section", "reduced_section")
LOCATIONS = ("end_i", "quarter_1", "midspan", "quarter_3", "end_j")
SCALE = {
    "unitless": ("fraction", 1),
    "m": ("displacement", 1),
    "mm": ("displacement", 0.001),
    "rad": ("rotation", 1),
    "N": ("force", 1),
    "N*m": ("moment", 1),
    "Pa": ("stress", 1),
    "MPa": ("stress", 1000000.0),
}
D5 = set(
    "element_local_axial_normal_stress element_local_bending_normal_stress_y element_local_bending_normal_stress_z element_local_torsional_shear_stress pipe_axial_membrane_stress_v2 pipe_lame_radial_stress_v2 pipe_lame_hoop_stress_v2 pipe_elastic_normal_stress_maximum_v2".split()
)


@lru_cache(None)
def document(p, name=None):
    return json.loads((ROOT / p / (name or FILES[p])).read_bytes())


def checked_input(p, b):
    path = b["path"]
    if sha256((ROOT / p / path).read_bytes()).hexdigest() != b["sha256"]:
        raise ValueError(path)
    return document(p, path)


def project(model):
    return model["project"]["id"]


def number(x):
    if isinstance(x, dict):
        x = x["value"]
    return float(x)


def one(seq):
    (x,) = seq
    return x


@lru_cache(None)
def case_map(p):
    d = document(p)
    out = {}

    def add(pid, label, rows):
        if pid in out:
            raise ValueError(pid)
        out[pid] = (label, rows)

    if p == "t4_u8":
        for c in d["cases"]:
            for b in [c["request"], *c.get("alternate_requests", [])]:
                request = checked_input(p, b)
                add(project(request["model"]), b["path"], {lc["id"]: lc for lc in c["load_cases"]})
    elif p == "t4_u6":
        for key, c in d["cases"].items():
            for variant, v in c["variants"].items():
                for form, b in v.items():
                    if not form.startswith("request"):
                        continue
                    request = checked_input(p, b)
                    add(
                        project(request["model"]),
                        b["path"],
                        {lc: v["load_cases"][lc] for lc in b["load_cases"]},
                    )
    elif p == "t4_i8":
        for key, c in d["cases"].items():
            for v, b in c.get("variants", {"": c}).items():
                doc = next((r for k, r in b["documents"].items() if k.startswith(("v3_model_", "v2_model_"))))
                add(project(doc["model"]), key + "/" + v, b.get("load_cases", {}))
    return out


@lru_cache(None)
def calls():
    out = defaultdict(set)
    for c in archive.lines(archive.DATA / "calls.jsonl.gz"):
        out[c["request"]].add(c["test"])
    return out


def pointer(d, path):
    for x in path[1:].split("/"):
        d = d[int(x)] if isinstance(d, list) else d[x.replace("~1", "/").replace("~0", "~")]
    return d


def single_section(pipe, evidence):
    """Match the historical wall less mill deduction to its named stress basis.

    The captured single-section cases specify lengths in metres and omit
    corrosion allowance. An explicit zero allowance is a different input.
    """
    section = pipe["section"]
    require(section.get("corrosion_allowance") is None, (pipe["id"], "unexpected corrosion allowance"))
    for name in ("outside_diameter", "wall_thickness", "mill_tolerance"):
        if name in section:
            require(section[name]["unit"] == "m", (pipe["id"], name))
    diameter = number(section["outside_diameter"])
    wall = number(section["wall_thickness"])
    mill = number(section["mill_tolerance"]) if "mill_tolerance" in section else 0
    require(0 <= mill < wall, (pipe["id"], "mill deduction"))
    basis = "mill_section" if mill > 0 else "nominal_section"
    require(
        evidence["pipe_id"] == pipe["id"]
        and evidence["outside_diameter_m"] == diameter
        and evidence["ro_m"] == diameter / 2
        and evidence["wall_thickness_m"] == evidence["nominal_section"]["wall_m"] == wall
        and evidence["mill_tolerance_m"] == mill
        and evidence["corrosion_allowance_m"] is None
        and evidence["reduced_section"] is None
        and evidence["pressure_bore"] is None
        and evidence.get("stiffness_basis", "nominal_section") == basis
        and isinstance(evidence.get(basis), dict)
        and evidence[basis]["wall_m"] == wall - mill
        and evidence[basis]["ri_m"] == diameter / 2 - (wall - mill),
        (pipe["id"], basis, "section evidence"),
    )
    return basis


class Index:
    def __init__(self, env, case, pipes=()):
        self.env = env
        self.case = case
        self.pipes = pipes
        self.index = defaultdict(list)
        for r in env["results"]:
            if r.get("basis_ref", {}).get("ref_id") != case:
                continue
            if r["basis_ref"]["ref_type"] != "load_case":
                continue
            m = r.get("metadata", {})
            basis = m.get("basis", "").partition("; section_basis=")[2]
            key = (r["kind"], r["entity_ref"], basis)
            self.index[key].append((m.get("location"), m.get("component"), r))

    def section(self, basis, pipe):
        """None selects U4a/U4b's single section. An empty string still selects rows without a section."""
        if basis is not None:
            return basis
        contract = self.env["producer"]["semantic_contract_id"]
        if contract in (
            "openpipestress.result_semantics/0.3.0/pressure-3",
            "openpipestress.result_semantics/0.3.0/pressure-source-1",
        ):
            authored = one(p for p in self.pipes if p["id"] == pipe)
            cases = self.env["contract_evidence"]["exact_cases"]
            case = one(c for c in cases if c["load_case_id"] == self.case)
            evidence = one(s for s in case["pipe_sections"] if s["pipe_id"] == pipe)
            return single_section(authored, evidence)
        require(contract == "openpipestress.result_semantics/0.3.0/preview-physics-2", contract)
        return ""

    def get(self, k, e, loc=None, comp=None, basis=""):
        basis = self.section(basis, e)
        rows = [
            r
            for l, c, r in self.index.get((k, e, basis), ())
            if (not loc or loc == l) and (not comp or comp == c)
        ]
        if len(rows) != 1:
            raise ValueError((k, e, loc, comp, basis, len(rows)))
        if basis == "mill_section":
            require(rows[0]["id"].endswith((":mill_section", ":mill-section")), rows[0]["id"])
        return binding.source(rows[0])

    def val(self, *args):
        return self.get(*args)["value"]


class Case:
    def __init__(self, p, r, envs, cid, label):
        self.p = p
        self.item = r
        self.cid = cid
        self.expected = dict(reference=p + "/" + label, request=r["id"], case=cid, states={}, values=[])
        pipes = r["request"]["model"].get("pipe_segments", ())
        self.views = [Index(env, cid, pipes) for env in envs]
        self.obs = [
            dict(
                request=r["id"],
                case=cid,
                solved=v.env["status"]["mechanics"] == "MECHANICS_SOLVED",
                states={},
                values=[],
            )
            for v in self.views
        ]

    def add(self, name, unit, value, observed, **extra):
        kind, factor = SCALE[unit]
        common = dict(
            id=name,
            kind=kind,
            unit={"force": "N", "moment": "N*m", "displacement": "m", "rotation": "rad", "stress": "Pa"}.get(
                kind
            ),
        )
        if kind not in ("stress", "rotation", "moment", "displacement", "force"):
            common["unit"] = None if unit in ("unitless", "direction", "1") else unit
        self.expected["values"].append(dict(common, value=number(value) * factor, **extra))
        for o, v in zip(self.obs, self.views):
            with binding.capture() as sources:
                unscaled = observed(v)
            o["values"].append(dict(common, value=number(unscaled) * factor, published=sources))

    def field(self, name, unit, value, read, **extra):
        self.add(name, unit, value, lambda v: binding.field(name, unit, read(v)), **extra)

    def row(self, k, e, loc, comp, basis, unit, value, **extra):
        key = (k, e, loc, comp, basis)
        name = "/".join((x or "-" for x in key))

        def observed(v):
            row = v.get(*key)
            if row["unit"] != unit:
                raise ValueError((key, row["unit"], unit))
            return row["value"]

        self.add(name, unit, value, observed, **extra)

    def do(self):
        if not self.expected["values"]:
            raise ValueError("empty comparison")
        supports = {
            s["id"] for s in self.item["request"]["model"]["supports"] if s.get("nonlinear") is not None
        }
        if set(self.expected["states"]) != supports:
            raise ValueError("missing support state")
        return live.compare("component", self.expected, *self.obs)


def frozen(p, r, envs, *, observe=Case):
    """Mirror the historical frozen_rows reader, retaining both D-5 section bases."""
    doc = document(p)
    label, loads = case_map(p)[project(r["request"]["model"])]
    if not loads:
        raise ValueError(label + " missing rows")
    if set(loads) != {lc["id"] for lc in r["request"]["model"]["load_cases"]}:
        raise ValueError(("load cases", label))
    cases = []
    for cid, load in loads.items():
        c = observe(p, r, envs, cid, label)
        for f in load["rows"]:
            if f["basis_ref"]["ref_id"] != cid:
                raise ValueError(f)
            unit = f["unit"]
            kind = f["kind"]
            if "reference_origin" in f:
                a = f["reference_origin"]
                x = number(pointer(doc, a["pointer"])) * SCALE[a["reference_unit"]][1] / SCALE[unit][1]
            else:
                x = number(f["expected"])
            bases = [f["section_basis"]] if f.get("section_basis") else BASES if kind in D5 else [""]
            for b in bases:
                c.row(kind, f["entity_ref"], f["location"], f["component"], b, unit, x)
        if p == "t4_u6":
            u6_evidence(c, label, load, doc)
        cases.append(c)
    return cases


STATIONS = {
    "N_w": "pipe_wall_axial_force_v2",
    "S": "pipe_effective_axial_force_v2",
    "V_y": "element_local_shear_force_y",
    "V_z": "element_local_shear_force_z",
    "T": "element_local_torsional_moment",
    "M_y": "element_local_bending_moment_y",
    "M_z": "element_local_bending_moment_z",
}
STRESSES = {
    "sigma_m": "pipe_axial_membrane_stress_v2",
    "sigma_b_y": "element_local_bending_normal_stress_y",
    "sigma_b_z": "element_local_bending_normal_stress_z",
    "tau_t": "element_local_torsional_shear_stress",
}


def i7(p, r, envs):
    """T4-U2 pressure tests, both frozen document versions by original call and project."""
    if not calls()[r["id"]].intersection({"i7_valued_cases_match_in_both_modes_and_document_versions"}):
        return []
    label = project(r["request"]["model"]).removeprefix("project:").upper()
    owner = document(p)["cases"][label]
    x = owner["expected"]
    c = Case(p, r, envs, "case:u2", label)
    for node, values in x["nodes"].items():
        for axis in "xyz":
            c.row(
                "global_nodal_displacement_" + axis,
                node,
                None,
                None,
                "",
                "mm",
                number(values["u" + axis]) * 1000,
            )
            c.row("global_nodal_rotation_" + axis, node, None, None, "", "rad", values["r" + axis])
    for support, values in x["supports"].items():
        for key, v in values.items():
            c.row(
                "support_reaction_component_v2",
                support,
                None,
                key,
                "",
                "N" if key.startswith("F") else "N*m",
                v,
            )
    for pipe, m in x["members"].items():
        arc = m["kind"] == "arc"
        for loc in LOCATIONS:
            s = m["stations"][loc]
            for key, kind in STATIONS.items():
                sign = -1 if loc == "end_i" and key not in ("N_w", "S") else 1
                c.row(
                    kind,
                    pipe,
                    loc,
                    None,
                    "",
                    "N" if key in ("N_w", "S", "V_y", "V_z") else "N*m",
                    number(s[key]) * sign,
                )
            for basis in BASES:
                for key, kind in STRESSES.items():
                    val = (
                        s["stresses_by_section_basis"][basis][key]
                        if "stresses_by_section_basis" in s
                        else s[key]
                    )
                    unit = "Pa" if key == "sigma_m" else "MPa"
                    c.row(kind, pipe, loc, None, basis, unit, number(val) / SCALE[unit][1])
                if not arc:
                    lame = m["lame_surface"].get(basis, m["lame_surface"])
                    for key in ("inner_radial", "outer_radial", "inner_hoop", "outer_hoop"):
                        c.row(
                            "pipe_lame_" + key.split("_")[1] + "_stress_v2",
                            pipe,
                            loc,
                            "lame_" + key + "_stress",
                            basis,
                            "Pa",
                            lame[key],
                        )
            if loc in ("end_i", "end_j"):
                end = m["end_rows"][loc]["tangent_frame" if arc else "element_local"]
                c.row(
                    "pipe_wall_endpoint_action_v2",
                    pipe,
                    loc,
                    "wall_axial_end_action",
                    "",
                    "N",
                    end["wall_axial_end_action"],
                )
                for a, b in [("F_y", "V_y"), ("F_z", "V_z"), ("M_x", "T"), ("M_y", "M_y"), ("M_z", "M_z")]:
                    v = number(end[a])
                    c.add(
                        f"{pipe}/{loc}/{a}/end",
                        "N" if a.startswith("F") else "N*m",
                        v,
                        lambda view: view.val(STATIONS[b], pipe, loc),
                    )
    for node, terminal in x["terminals"].items():
        for key in (
            "closure_pressure_load_global",
            "pipe_cap_transfer_global",
            "remote_closure_support_reaction_global",
        ):

            def observed(v):
                return one(
                    (
                        t
                        for region in v.env["contract_evidence"]["pressure"]
                        for t in region["terminals"]
                        if t["node_ref"] == node
                    )
                ).get(key + "_n")

            if terminal[key] is None:
                if any((observed(view) is not None for view in c.views)):
                    raise ValueError("unexpected terminal load")
            else:
                for i, axis in enumerate("xyz"):
                    expected = number(terminal[key]["F" + axis])
                    floor = number(owner["zero_scale"]["remote_closure_force"]["zero_scale"])
                    c.field(
                        node + "/" + key + "/" + axis,
                        "N",
                        expected,
                        lambda v: observed(v)[i],
                        origin="without_solve",
                        criterion=1e-09 * max(abs(expected), floor),
                    )
    return [c]


SCALE.update(
    {
        "m^2": ("area", 1),
        "m^3": ("section_modulus", 1),
        "m^4": ("section_inertia", 1),
        "1": ("shear_factor", 1),
    }
)


def u6_evidence(case, label, load, doc):
    variant, source = one(
        (
            (variant, source)
            for c in doc["cases"].values()
            for variant, source in c["variants"].items()
            for form, b in source.items()
            if form.startswith("request") and b["path"] == label
        )
    )
    actual_variant = case.item["request"]["model"]["pressure_contract"]["shear_model"]
    twin = actual_variant != variant
    frozen = source["pipe_sections_evidence"]
    cid = case.cid

    def section(v):
        env = v.env["contract_evidence"]
        current = one((c for c in env["exact_cases"] if c["load_case_id"] == cid))
        return one((p for p in current["pipe_sections"] if p["pipe_id"] == frozen["pipe_id"]))

    for v in case.views:
        for key in load["absent_row_kinds"]:
            if any((k[0] == key for k in v.index)):
                raise ValueError("unexpected " + key)
        if section(v)["beam_theory"]["model"] != actual_variant:
            raise ValueError("wrong shear model")
        if "binary64_exhibits" in source:
            if (
                section(v)["beam_theory"]["shear_factor"]
                != source["binary64_exhibits"]["shear_factor"]["value"]
            ):
                raise ValueError("shear exhibit")

    def track(path, target):

        def read(v):
            item = section(v)
            for k in path:
                item = item[k]
            return item

        if isinstance(target, dict):
            if "exact" in target and "value" in target:
                expected = number(target)
                case.field(
                    "section/" + "/".join(path),
                    target["unit"],
                    expected,
                    read,
                    origin="without_solve",
                    criterion=abs(expected) * 1e-09,
                )
            else:
                if any((set(read(v)) != set(target) for v in case.views)):
                    raise ValueError("section keys")
                for k, x in target.items():
                    if twin and k == "beam_theory":
                        continue
                    track(path + (k,), x)
        elif any((read(v) != target for v in case.views)):
            raise ValueError(("section evidence", path))

    track((), frozen)
    for row in load["evidence_rows"]:
        if (row["namespace"], row["record"], row["basis_ref"]["ref_id"]) != (
            "contract_evidence.pressure",
            "terminal",
            cid,
        ):
            raise ValueError(row)

        def read(v):
            region = one((q for q in v.env["contract_evidence"]["pressure"] if q["load_case_id"] == cid))
            node = one((t for t in region["terminals"] if t["node_ref"] == row["key"]["node_ref"]))
            if any((node[k] != x for k, x in row["definition"].items())):
                raise ValueError("wrong terminal definition")
            return node[row["field"]]["xyz".index(row["component"])]

        val = number(load["expected"][row["expected"]])
        crit = row["criterion"]
        case.field(
            "/".join(["terminal", row["key"]["node_ref"], row["field"], row["component"]]),
            row["unit"],
            val,
            read,
            origin="without_solve",
            criterion=abs(val) * number(crit["relative_tolerance"]) + number(crit["absolute_tolerance"]),
        )


ST = {"N": "element_local_axial_force", **STATIONS}
END_MAP = {"F_x": "N", "F_y": "V_y", "F_z": "V_z", "M_x": "T", "M_y": "M_y", "M_z": "M_z"}


def n(x):
    return number(x[1] if isinstance(x, list) else x)


def cut(c, pipe, loc, key, val):
    sign = -1 if key not in ("N_w", "S") and loc == "end_i" else 1
    c.row(ST[key], pipe, loc, None, "", "N*m" if key in ("T", "M_y", "M_z") else "N", sign * n(val))


def u4a(p, r, envs):
    m = r["request"]["model"]
    label = project(m).removeprefix("project:").upper()
    if "b1_arc_signed_rows_frames_and_arc_maximum" in calls()[r["id"]]:
        k = one(m["components"])["modifiers"]["flexibility_factor_user_value"]["value"]
        if label != "T0R" or k not in {2, 4}:
            raise ValueError("unbound arc twin")
        label = f"U4A-PP1-T0R-B1-K{int(k)}"
    elif not any((s.endswith("::u4a_frozen_references_both_entries_and_modes") for s in calls()[r["id"]])):
        return []
    d = document(p)["cases"][label]
    if sha256((ROOT / p / "requests.json").read_bytes()).hexdigest() != document(p)["requests_sha256"]:
        raise ValueError(label)
    c = Case(p, r, envs, one(m["load_cases"])["id"], label)
    pressure = d["route"] == "pressure-1"
    for pipe, member in d["members"].items():
        for end, vals in member["end_rows_node_on_element_elastic"].items():
            for key, resultant in END_MAP.items():
                if pressure and key == "F_x":
                    continue
                c.add(
                    pipe + "/" + end + "/" + key,
                    "N" if key[0] == "F" else "N*m",
                    vals["tangent_frame"][key],
                    lambda v: v.val(ST[resultant], pipe, end),
                )
            if pressure:
                c.row(
                    "pipe_wall_endpoint_action_v2",
                    pipe,
                    end,
                    None,
                    "",
                    "N",
                    member["wall_end_action_along_end_tangent"][end],
                )
        for loc in LOCATIONS:
            vals = member["cuts_tangent_frame_j_side"][loc]
            for key in (["N_w", "S"] if pressure else ["N"]) + ["V_y", "V_z", "T", "M_y", "M_z"]:
                cut(c, pipe, loc, key, vals[key])
            for basis in BASES if pressure else (None,):
                stresses = (
                    member["stresses_SI_by_section_basis"][basis][loc]
                    if pressure
                    else member["nominal_stresses_SI"][loc]
                )
                for key, kind in STRESSES.items():
                    if key == "sigma_m":
                        if pressure:
                            c.row(kind, pipe, loc, None, basis, "Pa", stresses["sigma_m_wall_membrane"])
                        else:
                            c.row(
                                "element_local_axial_normal_stress",
                                pipe,
                                loc,
                                None,
                                basis,
                                "MPa",
                                n(stresses["sigma_axial"]) / 1000000.0,
                            )
                    else:
                        c.row(kind, pipe, loc, None, basis, "MPa", n(stresses[key]) / 1000000.0)
    for node, vals in d["node_displacements"].items():
        for a in "xyz":
            c.row("global_nodal_displacement_" + a, node, None, None, "", "mm", n(vals["u" + a]) * 1000)
            c.row("global_nodal_rotation_" + a, node, None, None, "", "rad", vals["r" + a])
    for key, node in [("support_A_on_pipe", "A"), ("redundant_support_D_on_pipe", "D")]:
        if d.get(key) is None:
            continue
        for comp, unit, vec in [("F", "N", "force"), ("M", "N*m", "moment_about_" + node)]:
            for i, a in enumerate("xyz"):
                c.row(
                    "support_reaction_component_v2",
                    "support:" + (node.lower() if project(m) == "project:t0r" else node),
                    None,
                    comp + a,
                    "",
                    unit,
                    d[key][vec][i],
                )
    if label == "U4A-PP1-L-LEFT-GAP":
        c.expected["states"] = {"support:D": 1}
        for obs, v in zip(c.obs, c.views):
            obs["states"] = {"support:D": v.val("nonlinear_support_active_set_state_code", "support:D")}
    return [c]


def u4b(p, r, envs, *, observe=Case):
    """U4b station values, fore and aft tangent frames, member maxima and location bands."""
    if not any((s.endswith("::u4b_frozen_references_both_entries_and_modes") for s in calls()[r["id"]])):
        return []
    label = project(r["request"]["model"]).removeprefix("project:").upper()
    c = observe(p, r, envs, "case:u4b", label)
    d = document(p)["cases"][label]
    q = d["quantities"]
    exact = d["route"] == "exact"
    if sha256((ROOT / p / "cases.json").read_bytes()).hexdigest() != document(p)["cases_sha256"]:
        raise ValueError("wrong arc cases")
    bases = BASES if exact else ("preview_single_section",)
    for pipe, desc in d["derived"].items():
        arc = desc["kind"] != "straight"
        ro = n(desc["section_bases"][bases[0]]["ro"])
        for loc in LOCATIONS:
            for name, value in q["resultants_tangent_frame_j_side"][pipe][loc].items():
                cut(c, pipe, loc, name, value)
            for tag in bases:
                b = tag if exact else None
                key = f"{pipe}/{loc}/{tag}"
                ex = q["normal_extremes"][pipe][loc][tag]
                kind = "element_local_normal_stress_extreme"
                for sign in ["sigma_plus", "sigma_minus"]:
                    c.row(kind, pipe, loc, sign, b, "MPa", n(ex[sign]) / 1000000.0)
                c.add(
                    key + "/abs",
                    "Pa",
                    n(ex["max_abs_normal"]),
                    lambda v: max(
                        (
                            abs(v.val(kind, pipe, loc, sign, b)) * 1000000.0
                            for sign in ["sigma_plus", "sigma_minus"]
                        )
                    ),
                )

                def bending(v):
                    return [v.val(STRESSES[k], pipe, loc, None, b) for k in ["sigma_b_y", "sigma_b_z"]]

                if isinstance(ex.get("sigma_plus_fibre"), dict):

                    def fibre(v):
                        y, z = bending(v)
                        h = hypot(y, z)
                        return [-ro * z / h, ro * y / h]

                    for j, sign in enumerate(["sigma_plus_fibre", "sigma_minus_fibre"]):
                        for i, a in enumerate("yz"):
                            c.add(
                                key + "/" + sign + "/" + a,
                                "m",
                                n(ex[sign][a]),
                                lambda v: fibre(v)[i] * (-1) ** j,
                            )
                else:
                    modulus = n(desc["section_bases"][tag]["Z"])
                    c.add(key + "/tied", "N*m", 0, lambda v: hypot(*bending(v)) * 1000000.0 * modulus)
                c.row(
                    "element_local_transverse_shear_stress_maximum",
                    pipe,
                    loc,
                    "tau_v_max",
                    b,
                    "MPa",
                    n(q["sv_transverse_shear_max"][pipe][loc][tag]["value"]) / 1000000.0,
                )
                c.row(
                    STRESSES["tau_t"],
                    pipe,
                    loc,
                    None,
                    b,
                    "MPa",
                    n(q["torsional_shear"][pipe][loc][tag]) / 1000000.0,
                )
                if arc and q.get("intensified_bending", {}).get(pipe):
                    c.row(
                        "curved_bend_directional_intensified_bending_stress_v1",
                        pipe,
                        loc,
                        "intensified_bending",
                        b,
                        "Pa",
                        n(q["intensified_bending"][pipe][loc][tag]),
                    )
                if arc and q.get("toroidal_membrane_hoop", {}).get(pipe):
                    for a, coord in [("intrados", "y_pos"), ("crown", "z_pos"), ("extrados", "y_neg")]:
                        c.row(
                            "pipe_toroidal_membrane_hoop_stress_v1",
                            pipe,
                            loc,
                            "toroidal_" + a + "_hoop_stress",
                            b,
                            "Pa",
                            n(q["toroidal_membrane_hoop"][pipe][tag]["fibres"][coord]),
                        )
                    for a in ("inner", "outer"):
                        c.row(
                            "pipe_toroidal_radial_surface_stress_v1",
                            pipe,
                            loc,
                            "toroidal_" + a + "_radial_stress",
                            b,
                            "Pa",
                            n(q["radial_surface"][pipe][tag][a]),
                        )
        for tag in bases:
            b = tag if exact else None
            for key, kind, field in [
                ("member_maximum", "pipe_elastic_normal_stress_maximum_v2", "pipe_stress_extrema"),
                (
                    "intensified_bending_maximum",
                    "curved_bend_directional_intensified_bending_maximum_v1",
                    "intensified_measures",
                ),
            ]:
                if key == "intensified_bending_maximum" and (not arc or not q.get(key, {}).get(pipe)):
                    continue
                expected = q[key][pipe][tag]
                c.row(kind, pipe, "governing_station", None, b, "Pa", n(expected["value"]))

                def position(view):
                    section = view.section(b, pipe)
                    x = one(view.env["contract_evidence"]["exact_cases" if section else "preview_cases"])
                    position = one(
                        (
                            e
                            for e in x[field]
                            if e["pipe_id"] == pipe
                            and e.get("section_basis", "") == section
                            and (field == "pipe_stress_extrema" or "approximation" in e)
                        )
                    )["station_fraction"]
                    if not 0 <= position <= 1:
                        raise ValueError("station outside member")
                    return position

                loc = expected["location"]
                end = {"end_i": 0, "end_j": 1}.get(loc["kind"])
                c.field(
                    pipe + "/" + tag + "/" + field + "/place",
                    "unitless",
                    end if end is not None else n(loc["fraction"]),
                    position,
                    origin="stress_place",
                    criterion=0 if end is not None else n(expected["location_band"]["fraction"]),
                )
    for tag in bases:
        target = q["headline"][tag]

        def headline(view):
            section = view.section(tag if exact else None, target["member"])
            h = view.env["summary"]["max_open_formula_stress" + ("_" + section if section else "")]
            if h["location_ref"] not in target["co_governing_members"] or h["unit"] != "Pa":
                raise ValueError("wrong headline")
            return h["value"]

        c.field("headline/" + tag, "Pa", n(target["value"]), headline)
    return [c]


def o13(p, r, envs):
    """Rotate the frozen O-13 chord-frame rows into the published end frames."""
    m = r["request"]["model"]
    angle = project(m).rsplit(":", 1)[-1]
    label = f"L-line w+T50 {angle}deg"
    d = one(
        (
            x
            for x in document(p)["model_rows"]
            if x["label"] == label
            and x["pipe"] == "BC"
            and (x["case"] == "case")
            and (x["mode"] == "SparseInteractive")
        )
    )
    c = Case(p, r, envs, "case", label)
    span = one((x for x in m["pipe_segments"] if x["id"] == "BC"))

    def node(k):
        return [one((t for t in m["nodes"] if t["id"] == span[k]))["position"][a] for a in "xyz"]

    radius = one((b for b in m["components"] if b["geometry"]["bend_pipe_ref"] == "BC"))["geometry"][
        "bend_radius"
    ]["value"]
    chord_length = sqrt(sum((x - y) ** 2 for x, y in zip(node("to"), node("from"))))
    s = chord_length / (2 * radius)
    cos = sqrt(1 - s * s)
    chord = list(map(float, d["f_star"]))
    for i, loc in enumerate(["end_i", "end_j"]):
        sign = (-1) ** i
        for j, keys in enumerate([("N", "V_y", "V_z"), ("T", "M_y", "M_z")]):
            base = i * 6 + j * 3
            x, y, z = chord[base : base + 3]
            for key, val in zip(keys, (cos * x + sign * s * y, sign * s * x - cos * y, -z)):
                c.row(ST[key], "BC", loc, None, "", "N*m" if j else "N", val)
    return [c]


SCALE.update({"direction": ("direction", 1), "m2": ("area", 1)})


def dot(a, b):
    return sum((i * j for i, j in zip(a, b, strict=True)))


def frame(pipe, nodes):
    d = [nodes[pipe["to"]][k] - nodes[pipe["from"]][k] for k in "xyz"]
    n = sqrt(dot(d, d))
    x = [v / n for v in d]
    y = [pipe["y_reference"][k] for k in "xyz"]
    z = [x[i - 2] * y[i - 1] - x[i - 1] * y[i - 2] for i in range(3)]
    return (x, y, z)


def displacement(v, node):
    return [v.val("global_nodal_displacement_" + a, node) * 0.001 for a in "xyz"]


def connector(v, entity):
    return one((x for x in v.env["contract_evidence"]["connector"] if x["component_id"] == entity))


def joints(p, r, envs):
    """U5A and U5B node, joint, section, pressure, rod and support observables."""
    tied = p == "t4_u5b"
    test = (
        "u5b_thirty_eight_oracles_match_typed_captured_and_headless_consumers_with_export_in_both_modes"
        if tied
        else "u5_nineteen_oracles_match_actual_public_typed_and_headless_consumers_in_both_modes"
    )
    if test not in calls()[r["id"]]:
        return []
    m = r["request"]["model"]
    label = project(m).split("-u5b-" if tied else "-u5a-")[-1].upper()
    d = document(p)["cases"][label]
    key = "case_description" if tied else "request"
    loc = ROOT / p / d[key]
    if sha256(loc.read_bytes()).hexdigest() != d["case_sha256" if tied else "request_sha256"]:
        raise ValueError(label)
    lc = one(m["load_cases"])
    cid = lc["id"]
    ent = m["components"][0]["id"]
    c = Case(p, r, envs, cid, label)
    axis = list(map(number, d["chain_axis_global" if tied else "axis_global"]))
    nodes = {x["id"]: x["position"] for x in m["nodes"]}
    for node, f in d["nodes"].items():
        for i, a in enumerate("xyz"):
            c.row(
                "global_nodal_displacement_" + a,
                node,
                None,
                "nodal_displacement_" + a,
                "",
                "mm",
                number(f["translation_global_m" if tied else "displacement_global_m"][i]) * 1000,
            )
            c.row(
                "global_nodal_rotation_" + a,
                node,
                None,
                "nodal_rotation_" + a,
                "",
                "rad",
                f["rotation_global_rad"][i],
            )
        c.add(node + "/axial", "m", f["axial_displacement_m"], lambda v: dot(displacement(v, node), axis))
    for support, f in d["reactions_support_on_model"].items():
        for tag, unit, key in [("F", "N", "force_global_n"), ("M", "N*m", "moment_global_nm")]:
            for i, a in enumerate("xyz"):
                c.row("support_reaction_component_v2", support, None, tag + a, "", unit, f[key][i])
    by_kind = {
        "connector_generalized_translation_v1": ("qt_", "m", "q_translation_m"),
        "connector_generalized_rotation_v1": ("qr_", "rad", "q_rotation_rad"),
        "connector_generalized_force_v1": ("gt_", "N", "g_force_n"),
        "connector_generalized_moment_v1": ("gr_", "N*m", "g_moment_nm"),
        "connector_endpoint_force_v1": ("F", "N", "force_global_n"),
        "connector_endpoint_moment_v1": ("M", "N*m", "moment_global_nm"),
        "connector_pressure_force_v1": ("pe_", "N", "Pe_n"),
        "connector_effective_axial_force_v1": ("s_", "N", "S_joint_n"),
    }
    if tied:
        for kind, (prefix, unit, key) in by_kind.items():
            if kind.startswith("connector_endpoint"):
                continue
            if key == "Pe_n" and d["connector_pressure_model"] != "constant_effective_area_reference_v1":
                if number(d[key]) != 0 or any((v.index.get((kind, ent, "")) for v in c.views)):
                    raise ValueError("unexpected pressure joint")
                continue
            seq = [d[key]] if key in ("Pe_n", "S_joint_n") else d["generalized"][key]
            for a, val in zip("xyz", seq):
                c.row(kind, ent, "connector_local", prefix + a, "", unit, val)
        c.add(
            "Tb",
            "N",
            d["Tb_gx_n"],
            lambda v: v.val("connector_generalized_force_v1", ent, "connector_local", "gt_x"),
        )
        for end, action in d["connector_endpoint_elastic_node_on_element"].items():
            for fam in ("force", "moment"):
                kind = "connector_endpoint_" + fam + "_v1"
                pre, unit, key = by_kind[kind]
                for i, a in enumerate("xyz"):
                    c.row(kind, ent, end, pre + a, "", unit, action[key][i])

        def rod_row(v, rod):
            name = (
                f"result:connector:{ent.replace(':', '-')}:tie-rod-force:tie_rod:{rod.replace(':', '-')}:t_r"
            )
            row = one(
                (
                    r
                    for r in v.env["results"]
                    if r["id"] == name
                    and r["kind"] == "connector_tie_rod_force_v1"
                    and (r["entity_ref"] == ent)
                    and (r["unit"] == "N")
                )
            )
            return binding.source(row)["value"]

        for v in c.views:
            if len(connector(v, ent)["tie_rods"]) != len(d["rods"]) or len(
                v.index["connector_tie_rod_force_v1", ent, ""]
            ) != len(d["rods"]):
                raise ValueError("rod count")
        for rod, f in d["rods"].items():

            def item(v):
                return one((x for x in connector(v, ent)["tie_rods"] if x["id"] == rod))

            c.add(rod + "/tension", "N", f["tension_n"], lambda v: rod_row(v, rod))
            c.field(
                rod + "/axial",
                "direction",
                f["direction_dot_connector_x"],
                lambda v: item(v)["axial_share"],
                origin="without_solve",
                criterion=1e-09,
            )
            for i, a in enumerate("xyz"):
                c.field(
                    rod + "/direction/" + a,
                    "direction",
                    f["direction_global"][i],
                    lambda v: item(v)["direction_global"][i],
                    origin="without_solve",
                    criterion=1e-09,
                )
        c.add("rod_sum", "N", d["sum_rod_tension_n"], lambda v: sum((rod_row(v, rod) for rod in d["rods"])))
    else:
        for key, seq in d["connector_rows"].items():
            kind, _, loc = key.partition(":")
            pre, unit, _ = by_kind[kind]
            n = 1 if pre in ("pe_", "s_") else 3
            for i, a in enumerate("xyz"[:n]):
                c.row(kind, ent, loc or "connector_local", pre + a, "", unit, seq[i])
            if any((number(x) for x in seq[n:])):
                raise ValueError("nonzero padding")
        s = d["scalars"]
        qt = lambda v: v.val("connector_generalized_translation_v1", ent, "connector_local", "qt_x")
        c.add(
            "q",
            "m",
            s["q_m"],
            lambda v: qt(v) + binding.field(ent + "/q_ref/x", "m", connector(v, ent)["q_ref"][0]),
        )
        c.add("q-qref", "m", s["qt_x_minus_q_ref_m"], qt)
        c.add(
            "Tb",
            "N",
            s["Tb_gt_x_n"],
            lambda v: v.val("connector_generalized_force_v1", ent, "connector_local", "gt_x"),
        )
        for reg in lc.get("pressure_regions", []):

            def region(v):
                return one(
                    (
                        q
                        for q in v.env["contract_evidence"]["pressure"]
                        if q["load_case_id"] == cid
                        and set(q["member_pipe_ids"]) == set(reg["member_pipe_ids"])
                    )
                )

            for pipe in reg["member_pipe_ids"]:

                def details(v, what):
                    return one((x for x in region(v)[what] if x["pipe_id"] == pipe))

                c.field(
                    pipe + "/bore",
                    "m2",
                    s["Ai_m2"],
                    lambda v: details(v, "geometry")["pressure_bore"]["Ai_m2"],
                    origin="without_solve",
                    criterion=1e-09 * abs(number(s["Ai_m2"])),
                )
                for pair, value in [
                    ("mathematical_cap_pair_local_n", -number(s["Pi_n"])),
                    ("eigenload_pair_local_n", number(s["h_2nuPi_n"])),
                ]:
                    for i in range(2):
                        c.field(
                            f"{pipe}/{pair}/{i}",
                            "N",
                            value * (-1) ** i,
                            lambda v: details(v, "applied_loads")[pair][i],
                            origin="without_solve",
                            criterion=1e-09 * max(1, abs(value)),
                        )
        if d["connector_in_region"]:

            def edge(v):
                return one(
                    (
                        e
                        for q in v.env["contract_evidence"]["pressure"]
                        for e in q.get("joint_edges", [])
                        if e["connector_id"] == ent
                    )
                )

            c.field(
                "joint/load",
                "N",
                s["Pe_n"],
                lambda v: edge(v)["joint_pressure_force_n"],
                origin="without_solve",
                criterion=1e-09 * max(1, abs(number(s["Pe_n"]))),
            )
            for i in range(2):
                c.field(
                    "joint/difference/" + str(i),
                    "N",
                    s["joint_area_difference_force_n"],
                    lambda v: edge(v)["area_difference_force_n"][i],
                    origin="without_solve",
                    criterion=1e-09 * max(1, abs(number(s["joint_area_difference_force_n"]))),
                )

    def separation(v, a, b, direction):
        return dot([x - y for x, y in zip(displacement(v, b), displacement(v, a))], direction)

    sep = (d if tied else d["scalars"]).get("outer_end_separation_change_m")
    if sep is not None:
        c.add(
            "separation", "m", sep, lambda v: separation(v, m["nodes"][0]["id"], m["nodes"][-1]["id"], axis)
        )

    def press(pipe):
        return any((pipe in reg["member_pipe_ids"] for reg in lc.get("pressure_regions", [])))

    def axial(v, pipe, effective):
        if press(pipe):
            return v.val(
                "pipe_effective_axial_force_v2" if effective else "pipe_wall_axial_force_v2", pipe, "midspan"
            )
        return v.val("element_local_axial_force", pipe, "end_j")

    for pipe, f in d["pipes"].items():
        seg = one((q for q in m["pipe_segments"] if q["id"] == pipe))
        triad = frame(seg, nodes)
        c.add(
            pipe + "/elongation",
            "m",
            f["elongation_m"],
            lambda v: separation(v, seg["from"], seg["to"], triad[0]),
        )
        for key in ("Nw", "S"):
            c.add(pipe + "/" + key, "N", f[key + "_n"], lambda v: axial(v, pipe, key == "S"))
        if tied:
            for end, fam in f["end_actions_node_on_element"].items():
                for action, unit, kinds, comp in [
                    (
                        "force",
                        "N",
                        [
                            "pipe_wall_endpoint_action_v2" if press(pipe) else "element_local_axial_force",
                            STATIONS["V_y"],
                            STATIONS["V_z"],
                        ],
                        "wall_axial_end_action" if press(pipe) else "axial_force",
                    ),
                    ("moment", "N*m", [STATIONS["T"], STATIONS["M_y"], STATIONS["M_z"]], None),
                ]:

                    def local(v):
                        return [v.val(k, pipe, end, comp if i == 0 else None) for i, k in enumerate(kinds)]

                    for i, a in enumerate("xyz"):
                        suffix = "n" if action == "force" else "nm"
                        c.add(
                            f"{pipe}/{end}/{action}/local/{a}",
                            unit,
                            fam[f"{action}_local_{suffix}"][i],
                            lambda v: local(v)[i],
                        )
                        c.add(
                            f"{pipe}/{end}/{action}/global/{a}",
                            unit,
                            fam[f"{action}_global_{suffix}"][i],
                            lambda v: dot(local(v), [q[i] for q in triad]),
                        )
    if tied:
        for face in ("face_i", "face_j"):
            f = d["interface_identity"][face]
            for key in ("S_pipe", "S_joint", "difference"):
                v = number(f["S_pipe_n"]) - number(f["S_joint_n"]) if key == "difference" else f[key + "_n"]

                def observe(view):
                    pipe = axial(view, f["pipe"], True)
                    joint = view.val("connector_effective_axial_force_v1", ent, "connector_local", "s_x")
                    return pipe - joint if key == "difference" else pipe if key == "S_pipe" else joint

                c.add(f"{face}/{key}", "N", v, observe)
    rhs = d["pressure_rhs_global_n"] if tied else d["pressure_rhs"]["global_n"]

    def assembly(v):
        return one(v.env["contract_evidence"]["exact_cases"])["pressure_rhs_assembly"]

    for v in c.views:
        order = assembly(v)["node_order"]
        forces = assembly(v)["assembled_pressure_rhs_global"]
        if set(order) != set(rhs) or len(order) != len(rhs) or len(forces) != len(rhs) * 6:
            raise ValueError("RHS identity")
        if not tied and any((forces[6 * i + j] for i in range(len(rhs)) for j in range(3, 6))):
            raise ValueError("RHS moment")
    for node, vec in rhs.items():
        for i, a in enumerate("xyz"):
            c.field(
                f"rhs/{node}/{a}",
                "N",
                vec[i],
                lambda v: assembly(v)["assembled_pressure_rhs_global"][
                    6 * assembly(v)["node_order"].index(node) + i
                ],
                origin="without_solve",
                criterion=1e-09 * max(1, abs(number(vec[i]))),
            )
    return [c]


SCALE.update({"m2": ("area", 1), "m3": ("section_modulus", 1), "m4": ("section_inertia", 1)})


def i8(p, r, envs, *, observe=Case):
    m = r["request"]["model"]
    if project(m) != "project:section-oracle":
        return frozen(p, r, envs, observe=observe)
    twin = document(p)["cases"]["v3_straight_twin"]["twin_of"]
    src = (
        archive.DATA.parent
        / "core/product_physics/tests/fixtures/pressure_reference/SOURCE_ODWALL_EXPECTATIONS.json"
    )
    if sha256(src.read_bytes()).hexdigest() != twin["fixture_sha256_at_ed012c7ccf"]:
        raise ValueError("wrong pressure fixture")
    d = json.loads(src.read_bytes())["cases"][twin["case_index"]]
    if d["id"] != twin["case_id"]:
        raise ValueError("wrong case")
    c = observe(p, r, envs, "case:source-section", "v3_straight_twin/" + d["id"])
    pipe = "pipe:source-section"
    tip = "node:section-b"

    def geom(v):
        return one(one(v.env["contract_evidence"]["pressure"])["geometry"])

    for v in c.views:
        g = geom(v)
        if (
            g["pipe_id"] != pipe
            or g["geometry_basis"] != "authored_od_wall_d5_sections_v1"
            or g["nominal_section"] != g["reduced_section"]
        ):
            raise ValueError("section properties")
        if (
            g["outside_diameter_m"] != d["inputs"]["OD_m"]
            or g["wall_thickness_m"] != d["inputs"]["wall_m"]
            or g["mill_tolerance_m"]
            or g["corrosion_allowance_m"]
        ):
            raise ValueError("section dimensions")
        for key, actual in [
            ("ro", g["ro_m"]),
            ("ri", g["pressure_bore"]["ri_m"]),
            ("ri", g["nominal_section"]["ri_m"]),
        ]:
            if struct.pack(">d", actual).hex() != d[key + "_bits_hex"]:
                raise ValueError("section radius")
    for key, prop in [
        ("A_m2", "As_m2"),
        ("I_m4", "I_m4"),
        ("J_m4", "J_m4"),
        ("Z_m3", "Z_m3"),
        ("Ai_m2", "Ai_m2"),
    ]:
        value = d[key]["f64"]
        c.field(
            "geometry/" + key,
            key.split("_")[1],
            value,
            lambda v: geom(v)["pressure_bore" if key == "Ai_m2" else "nominal_section"][prop],
            origin="without_solve",
            criterion=abs(value) * 1e-09,
        )
    for component, key, unit in [
        ("displacement_x", "free_pressure_extension_m", "mm"),
        ("displacement_y", "tip_bending_y_m", "mm"),
        ("rotation_z", "tip_rotation_z_rad", "rad"),
        ("rotation_x", "tip_rotation_x_rad", "rad"),
    ]:
        c.row(
            "global_nodal_" + component,
            tip,
            None,
            "nodal_" + component,
            "",
            unit,
            d[key]["f64"] / SCALE[unit][1],
        )
    for comp, key, unit in [
        ("Fy", "root_force_Fy_N", "N"),
        ("Mz", "root_moment_Mz_Nm", "N*m"),
        ("Mx", "root_moment_Mx_Nm", "N*m"),
    ]:
        c.row("support_reaction_component_v2", "support:section-a", "node", comp, "", unit, d[key]["f64"])
    for basis in BASES:
        c.row(
            "pipe_elastic_normal_stress_maximum_v2",
            pipe,
            "governing_station",
            "maximum_absolute_normal_stress",
            basis,
            "Pa",
            d["maximum_absolute_normal_stress_Pa"]["f64"],
        )
        for loc in LOCATIONS:
            if basis == BASES[0]:
                c.row("pipe_wall_axial_force_v2", pipe, loc, "wall_axial_force", "", "N", d["P_N"]["f64"])
            c.row(
                "pipe_axial_membrane_stress_v2",
                pipe,
                loc,
                "axial_membrane_stress",
                basis,
                "Pa",
                d["axial_membrane_Pa"]["f64"],
            )
            c.row(
                "element_local_torsional_shear_stress",
                pipe,
                loc,
                None,
                basis,
                "MPa",
                d["torsional_surface_shear_Pa"]["f64"] / 1000000.0,
            )
            for face in ["inner", "outer"]:
                for kind in ["hoop", "radial"]:
                    key = "lame_" + face + "_" + kind
                    c.row(
                        "pipe_lame_" + kind + "_stress_v2",
                        pipe,
                        loc,
                        key + "_stress",
                        basis,
                        "Pa",
                        d[key + "_Pa"]["f64"],
                    )
    return [c]


def q(x):
    return [Fraction(v) for v in x]


def add_connector(c, entity, q, g, ends):
    for k, values, tag, unit, prefix in [
        (0, q, "translation", "m", "qt_"),
        (3, q, "rotation", "rad", "qr_"),
        (0, g, "force", "N", "gt_"),
        (3, g, "moment", "N*m", "gr_"),
    ]:
        for i, a in enumerate("xyz"):
            c.row(
                "connector_generalized_" + tag + "_v1",
                entity,
                "connector_local",
                prefix + a,
                "",
                unit,
                values[k + i],
            )
    for j, end in enumerate(("end_i", "end_j")):
        for k, tag, unit, prefix in [(0, "force", "N", "F"), (3, "moment", "N*m", "M")]:
            for i, a in enumerate("xyz"):
                c.row(
                    "connector_endpoint_" + tag + "_v1",
                    entity,
                    end,
                    prefix + a,
                    "",
                    unit,
                    ends[j * 6 + k + i],
                )


def support(c, entity, values):
    for k, a in enumerate(["Fx", "Fy", "Fz", "Mx", "My", "Mz"]):
        c.row("support_reaction_component_v2", entity, None, a, "", "N" if k < 3 else "N*m", values[k])


def movement(c, node, values):
    for i, a in enumerate("xyz"):
        c.row(
            "global_nodal_displacement_" + a,
            node,
            None,
            "nodal_displacement_" + a,
            "",
            "mm",
            number(values[i]) * 1000,
        )
        c.row("global_nodal_rotation_" + a, node, None, "nodal_rotation_" + a, "", "rad", values[i + 3])


def i12(p, r, envs):
    """Apply the exact I12 preload successor at its original source pointers."""
    tests = calls()[r["id"]]
    m = r["request"]["model"]
    if r["group"] == "G3":
        if "installed_preload_through_pp_matches_the_frozen_relief_values" in tests:
            label = "U3-PRELOAD-RELIEF"
            d = document(p)["cases"][label]
            x = d["expected"]["node_i_anchored_node_j_ux_held"]
            u = q(x["d"])[6:]
            delta = [a - b for a, b in zip(q(x["q"]), q(d["inputs"]["q_ref"]))]
            g = q(x["g_recovered"])
            ends = q(x["support_on_element_reactions"])
            supports = {"support:S-A": ends[:6], "support:S-B": ends[6:]}
        elif "a_skew_offset_coupled_preload_relaxes_at_a_free_end" in tests:
            label = "U3-GENERIC-SKEW-OFFSET-PRESTRESS"
            x = document(p)["cases"][label]["inputs"]
            axes = [q(row) for row in x["Q_row_major_columns_are_axes"]]

            def apply(v):
                return [sum((a * b for a, b in zip(row, v))) for row in axes]

            ref = q(x["q_ref"])
            theta = apply(ref[3:])
            v = apply(ref[:3])
            a = [
                (b - a - d - e) / 2
                for a, b, d, e in zip(*(q(x[key]) for key in ("x_i", "x_j", "a_i_global", "a_j_global")))
            ]
            u = [v[j] - (a[j - 2] * theta[j - 1] - a[j - 1] * theta[j - 2]) for j in range(3)] + theta
            delta = [0] * 6
            g = [0] * 6
            ends = [0] * 12
            supports = {"support:S-A": [0] * 6}
        else:
            return []
        c = Case(p, r, envs, "load:L-PRESTRESS", label)
        movement(c, "node:N-B", u)
        add_connector(c, "component:C-JOINT", delta, g, ends)
        for s, vec in supports.items():
            support(c, s, vec)
        return [c]
    if "replaced_span_controls_are_admitted_with_unchanged_rows" not in tests:
        return []
    preload = document("t4_i12_preload", "u3_reference_cases_preload.json")
    lr = bool(m.get("reference_configurations"))
    key = "U3-SYS-DEMO-CONNECTOR-" + ("002-LR1" if lr else "001")
    if any((x["id"] == "load:L-100-Z-130-STORED" for x in m["load_cases"][0]["primitive_loads"])):
        key = "U3-SYS-LR1-REPLACED-SPAN-STORED-UNAPPLIED-CONTROL"
    if lr and any(
        (
            x["pipe_ref"] == "pipe:P-130" and x["thermal_state"]["kind"] == "explicit_interval_strain"
            for x in m["load_cases"][0]["analysis_state"]["element_states"]
        )
    ):
        key = "U3-SYS-LR1-REPLACED-SPAN-EIGENSTRAIN-REFUSAL"
    d = deepcopy(document(p)["cases"][key])
    for section, body in preload["cases"][key].items():
        for field, part in body.items():
            if field not in d[section]:
                raise ValueError((section, field))
            d[section][field] = part
    x = d["boundary_zero_strain"]["expected_values"] if "boundary_zero_strain" in d else d["expected"]
    if {l["id"] for l in m["load_cases"]} != set(x):
        raise ValueError("changed source cases")
    cases = []
    for cid, values in x.items():
        c = Case(p, r, envs, cid, key)
        for node, u in values["displacements"].items():
            movement(c, node, u["u_m"] + u["theta_rad"])
        for s, vec in values["reactions_support_on_pipe_global_Fx_Fy_Fz_Mx_My_Mz"].items():
            support(c, s, vec)
        connector = values["connector"]
        ends = connector["end_actions_node_on_element"]
        add_connector(
            c,
            "component:C-150",
            connector["q_local"],
            connector["g_local"],
            sum([ends[name] for name in ["Fi_at_N-130", "Mi_at_N-130", "Fj_at_N-140", "Mj_at_N-140"]], []),
        )
        c.row(
            "variable_spring_hanger_applied_load",
            "support:SH-140",
            None,
            "variable_spring_hanger_applied_load",
            "",
            "N",
            preload["preload"]["applied_force"]["value_N"],
            origin="without_solve",
            criterion=0,
        )
        cases.append(c)
    return cases


CONTROL_TESTS = {
    "t4_i12": {
        "a_model_without_a_connector_has_no_record_or_disclosure",
        "a_pressurized_case_beside_an_unpressurized_joint_solves_and_exports_in_both_modes",
        "certified_recovery_statements_enter_once",
        "every_refusal_variant_fails_for_exactly_its_intended_reason",
    },
    "t4_i7": {
        "a_realized_arc_has_no_free_pressure_strain_when_not_included",
        "arc_envelopes_are_admitted_by_the_pressure_1_reader_in_both_modes",
        "certified_recovery_statements_enter_once",
        "every_i7_case_and_the_hanger_documents_are_admitted",
        "kd5_pressure_closure_tests::kd5_u2_arc_wall_rows_keep_nw_equal_s_plus_p_ai",
        "pressure_1_documents_export_in_both_modes",
        "realizing_a_bend_takes_the_directional_sif_pair_with_its_source",
        "shared_arc_reader_corpus_is_current",
        "the_desktop_l_line_fixture_is_current",
        "the_l_line_is_authored_from_its_corner_and_solves_under_pressure_1_in_both_modes",
        "timoshenko_product_tests::pipe_sections_and_region_geometry_mark_the_same_realized_arcs",
        "timoshenko_product_tests::pipe_sections_mark_a_realized_arc_outside_every_pressure_region",
        "timoshenko_product_tests::timoshenko_realized_arcs_stay_euler_bernoulli",
    },
    "t4_u4b": {
        "a_realized_arc_has_no_free_pressure_strain_when_not_included",
        "arc_envelopes_are_admitted_by_the_pressure_1_reader_in_both_modes",
        "pressure_1_documents_export_in_both_modes",
        "realized_arcs_are_bit_identical_when_included",
        "shared_arc_reader_corpus_is_current",
        "u4b_tests::u4b_bend_modifier_warning_follows_the_sif_consumer",
        "u4b_tests::u4b_directional_sif_refusals",
        "u4b_tests::u4b_end_i_extremes_follow_the_j_side_rows",
        "u4b_tests::u4b_geometry_only_bend_is_disclosed_as_a_chord",
        "u4b_tests::u4b_preview_shear_cross_reader_fixture_is_current",
        "u4b_tests::u4b_preview_shear_maximum_with_g_above_e",
        "u4b_tests::u4b_torus_domain_guard",
    },
    "t4_u5a": {
        "b7b_admission_tests::b7b_explicit_ca_refusals_preserve_unit_and_section_priority",
        "b7b_admission_tests::b7b_shear_required_and_unknown_have_named_public_refusals",
        "every_combined_connector_row_of_every_expression_is_an_exported_quantity_with_its_metadata",
    },
    "t4_u5b": {
        "an_expansion_joint_attachment_feels_p_ae_when_not_included",
        "s_x_formed_with_the_share_at_p_fails_the_binding",
        "shared_combination_reader_corpus_is_current",
        "shared_connector_reader_corpus_is_current",
        "tie_rod_tests::round3_near_perpendicular_and_skewed_rods_solve_and_certify_in_both_modes",
        "tie_rod_tests::round4_rod_formation_uses_si_positions_in_a_millimetre_project",
        "tie_rod_tests::u5b_perpendicular_and_unpressurized_rods_are_admitted",
        "tie_rod_tests::u5b_untied_unpressurized_connectors_publish_no_rod_rows_or_s_x",
        "two_tie_rods_are_withheld_by_name",
    },
}
CHECKS = {
    "t4_i7": i7,
    "t4_i8": i8,
    "t4_i12": i12,
    "t4_u4a": u4a,
    "t4_u4b": u4b,
    "t4_u5a": joints,
    "t4_u5b": joints,
    "t4_u6": frozen,
    "t4_u8": frozen,
    "t4_o13": o13,
}
COUNTS = {
    "t4_i7": (158, 158, 81392),
    "t4_i8": (16, 18, 3462),
    "t4_i12": (9, 21, 1536),
    "t4_u4a": (22, 22, 6694),
    "t4_u4b": (8, 8, 2681),
    "t4_u5a": (19, 19, 1888),
    "t4_u5b": (38, 38, 5586),
    "t4_u6": (10, 20, 3197),
    "t4_u8": (17, 37, 4843),
    "t4_o13": (2, 2, 24),
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def sums(p):
    root = ROOT / p
    manifest = root / "SHA256SUMS"
    checks = {}
    for line in manifest.read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        sha, name = line.split(maxsplit=1)
        name = name.lstrip("*")
        f = root / name
        require(f.resolve().is_relative_to(root.resolve()) and name not in checks, name)
        require(sha256(f.read_bytes()).hexdigest() == sha, "changed " + name)
        checks[name] = sha
    require(bool(checks), p + " empty checksums")


def covered(p, rows, counts, expected):
    require(set(rows) == expected and len(rows) == len(expected) == TOTAL[p], p + " identity discrepancy")
    require(tuple(counts) == COUNTS[p], f"{p} incorrect numerical population {counts}")


def controls(c):
    expected = c.expected
    b = c.obs[-1]

    def rejects(e, h):
        change = live.judge(e, *c.obs[:-1], h)
        require(not change.passed, ("undetected fault", e["reference"]))

    rejects(expected, dict(b, values=b["values"][1:]))
    rejects(expected, dict(b, solved=False))
    rejects(expected, dict(b, case=c.cid + "-wrong"))
    rejects(expected, dict(b, states={"not_a_support": 1}))
    altered = [dict(expected["values"][0], value=1000000000000.0), *expected["values"][1:]]
    rejects(dict(expected, values=altered), b)
    changed = [dict(b["values"][0], value=-1000000000000.0), *b["values"][1:]]
    rejects(expected, dict(b, values=changed))
    return 6


def blocked(fn, *args):
    try:
        fn(*args)
    except ValueError:
        return 1
    raise ValueError("missing negative rejection")


def scope(p, items):
    return {r["id"] for r in items if p in r["packages"] and r.get("group")}


def catalogue(p):
    d = document(p)
    if p == "t4_i7":
        nominal = {k for k, c in d["cases"].items() if c["expected"] is not None}
        return Counter({k: 2 for k in nominal})
    if p == "t4_u5a" or p == "t4_u5b" or p == "t4_u4b":
        return Counter(d["cases"].keys())
    if p == "t4_i8":
        return Counter(
            {
                "milltol_lame_membrane/free_transferring": 4,
                "milltol_lame_membrane/axially_restrained_transferring": 4,
                "tp_phys_pressure_halves/": 2,
                "pressure_membrane_thin_wall_limit/": 2,
                "v3_straight_twin/ordinary": 2,
                "v3_straight_twin_separate_closures/": 2,
            }
        )
    if p == "t4_i12":
        return Counter(
            {
                "U3-PRELOAD-RELIEF": 1,
                "U3-GENERIC-SKEW-OFFSET-PRESTRESS": 2,
                "U3-SYS-DEMO-CONNECTOR-001": 2,
                "U3-SYS-DEMO-CONNECTOR-002-LR1": 2,
                "U3-SYS-LR1-REPLACED-SPAN-STORED-UNAPPLIED-CONTROL": 1,
                "U3-SYS-LR1-REPLACED-SPAN-EIGENSTRAIN-REFUSAL": 1,
            }
        )
    if p == "t4_u4a":
        count = Counter(d["cases"].keys())
        count.update(["U4A-PP1-T0R-B1-K2", "U4A-PP1-T0R-B1-K4"])
        return count
    if p == "t4_u8":
        return Counter(
            (b["path"] for c in d["cases"] for b in [c["request"], *c.get("alternate_requests", [])])
        )
    if p == "t4_u6":
        return Counter(
            (
                v["path"]
                for c in d["cases"].values()
                for variant, vs in c["variants"].items()
                for k, v in vs.items()
                if k.startswith("request")
                for _ in range(2 if c.get("shear_model_note") and variant == "euler_bernoulli" else 1)
            )
        )
    if p == "t4_o13":
        return Counter(["L-line w+T50 5deg", "L-line w+T50 8deg"])


def verify_publication(item, env):
    model = item["request"]["model"]
    case_ids = {entry["id"] for entry in model["load_cases"]}
    mode_rows = Counter()
    active = {s["id"] for s in model["supports"] if s.get("nonlinear") is not None}
    states = Counter()
    seen = set()
    for row in env["results"]:
        require(row["id"] not in seen, "duplicate result")
        seen.add(row["id"])
        ref = row.get("basis_ref", {})
        if ref.get("ref_type") != "load_case":
            continue
        case = ref["ref_id"]
        require(case in case_ids, "unknown load case")
        if row["kind"] == "linear_solver_mode_basis":
            require(row["value"] == 1 and row["unit"] == "mode_code", "wrong solve mode")
            mode_rows[case] += 1
        if row["kind"] == "nonlinear_support_active_set_state_code":
            require(row["unit"] == "state_code", "wrong support unit")
            states[case, row["entity_ref"]] += 1
    require(mode_rows == Counter(case_ids), (item["id"], "unobserved case", mode_rows))
    require(states == Counter((case, s) for case in case_ids for s in active), "support state population")


def check(p, items, paired, *, details=None, discrepancies=None):
    """Check each archived identity. Require an explicit disposition for all other consumers."""
    ids = scope(p, items)
    fn = CHECKS[p]
    mapped = cases = values = negative = 0
    seen = set()
    named = Counter()
    base_misses = []
    head_misses = []
    kinds = Counter()
    obligations = Counter()
    for item, *envs in paired:
        new = envs[-1]
        key = item["id"]
        require(
            key in ids and key not in seen and (archive.identity(item["request"]) == key),
            "wrong request identity " + key,
        )
        seen.add(key)
        require(
            all((env["status"]["mechanics"] == "MECHANICS_SOLVED" for env in envs)),
            key + " no longer solves",
        )
        for view in envs:
            verify_publication(item, view)
        tests = calls()[key]
        require(bool(tests), key + " has no historical calls")
        rows = fn(p, item, envs)
        if details is not None:
            details.append(
                (
                    p,
                    key,
                    item["group"],
                    project(item["request"]["model"]),
                    " ".join(sorted(tests)),
                    ",".join((x.expected["reference"] for x in rows)) or "no-independent-case",
                    sum((len(x.expected["values"]) for x in rows)),
                )
            )
        if not rows:
            if p not in CONTROL_TESTS or not tests <= CONTROL_TESTS[p]:
                raise ValueError(("no numerical mapping", p, key, tests))
            continue
        require(
            Counter((c.cid for c in rows))
            == Counter((i["id"] for i in item["request"]["model"]["load_cases"])),
            key + " missing load case",
        )
        named[rows[0].expected["reference"].split("/", 1)[1]] += 1
        mapped += 1
        for c in rows:
            result = c.do()
            for side, reading in enumerate(reversed(live.reports(result))):
                if not reading.passed:
                    (head_misses if side == 0 else base_misses).append((key, c.cid, reading.failures))
            require(
                len(result.head.measurements) == len(c.expected["values"]), key + " quantity not compared"
            )
            if not cases:
                negative += controls(c)
                omitted = {
                    "t4_u4b": "pipe_elastic_normal_stress_maximum_v2",
                    "t4_o13": "element_local_shear_force_y",
                }.get(p, "global_nodal_displacement_x")
                rolled = dict(new, results=[row for row in new["results"] if row["kind"] != omitted])
                negative += blocked(fn, p, item, [*envs[:-1], rolled])
                lost = dict(
                    new, results=[row for row in new["results"] if row["kind"] != "linear_solver_mode_basis"]
                )
                negative += blocked(verify_publication, item, lost)
                repeated = dict(new, results=new["results"] + new["results"][:1])
                negative += blocked(verify_publication, item, repeated)
            cases += 1
            values += len(c.expected["values"])
            kinds.update((v.get("origin", "solved") for v in c.expected["values"]))
            for row in c.expected["values"]:
                if row.get("origin") == "stress_place" and (not obligations["place"]):
                    i = c.expected["values"].index(row)
                    obs = c.obs[-1]
                    newvalues = list(obs["values"])
                    newvalues[i] = dict(newvalues[i], value=2.0)
                    require(
                        not live.judge(c.expected, *c.obs[:-1], dict(obs, values=newvalues)).passed,
                        "missed stress location",
                    )
                    negative += 1
                    obligations["place"] += 1
            if c.expected["states"]:
                require(
                    not live.judge(c.expected, *c.obs[:-1], dict(c.obs[-1], states={"support:D": 0})).passed,
                    "wrong gap state accepted",
                )
                negative += 1
                obligations["gap"] += 1
    counts = (mapped, cases, values)
    covered(p, seen, counts, ids)
    if (required := catalogue(p)) is not None:
        require(required == named, (p, named - required, required - named))
    negative += blocked(covered, p, seen - {next(iter(seen))}, counts, ids)
    negative += blocked(covered, p, seen, (mapped, cases, values - 1), ids)
    if base_misses or head_misses:
        require(discrepancies is not None, (p, base_misses, head_misses))
        discrepancies.append((p, base_misses, head_misses))
    if p == "t4_u4a":
        require(obligations["gap"] == 1, "gap case missing")
    if p == "t4_u4b":
        require(obligations["place"] == 1, "station case missing")
    return dict(
        solved=len(seen), numerical=mapped, cases=cases, values=values, adverse=negative, origins=dict(kinds)
    )


def check_all():
    items = list(archive.inventory())
    details = []
    for p in [*CHECKS, "t4_i12_preload"]:
        sums(p)
    discrepancies = []
    for p in CHECKS:
        with closing(all_pairs({p})) as responses:
            check(p, items, responses, details=details, discrepancies=discrepancies)
    require(not discrepancies, discrepancies)
    return details
