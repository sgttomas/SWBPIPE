"""Bind frozen expectations to unique physical responses from the two live value entries."""

import collections
import json
import math
from fractions import Fraction

from product.reference.archive import DATA, lines

from .. import binding, live

FAMILIES = (
    "rt_a3_reducer",
    "rt_a3_reducer_2b",
    "rt_a3_tee",
    "rt_a3_s6",
    "rt_a3_constant_effort",
    "rt_g5_s2_conditions",
)
ROOT = DATA.parent / "validation/references"
BASIS = ("nominal_section", "reduced_section")
SLOTS = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")
MOTION = tuple("global_nodal_" + kind + "_" + axis for kind in ("displacement", "rotation") for axis in "xyz")
LOCAL = (
    "element_local_axial_force",
    "element_local_shear_force_y",
    "element_local_shear_force_z",
    "element_local_torsional_moment",
    "element_local_bending_moment_y",
    "element_local_bending_moment_z",
)
STRESSES = {
    "bending_normal_y_Pa": ("element_local_bending_normal_stress_y", None),
    "bending_normal_z_Pa": ("element_local_bending_normal_stress_z", None),
    "torsional_shear_Pa": ("element_local_torsional_shear_stress", None),
    "normal_extreme_plus_Pa": ("element_local_normal_stress_extreme", "sigma_plus"),
    "normal_extreme_minus_Pa": ("element_local_normal_stress_extreme", "sigma_minus"),
    "transverse_shear_maximum_Pa": ("element_local_transverse_shear_stress_maximum", None),
}
UNIT = {
    "K": ("temperature_change", "K", 1),
    "1": ("station_fraction", None, 1),
    "N/m": ("line_load", "N/m", 1),
    "N": ("force", "N", 1),
    "N*m": ("moment", "N*m", 1),
    "Pa": ("stress", "Pa", 1),
    "MPa": ("stress", "Pa", 1e6),
    "mm": ("displacement", "m", 1e-3),
    "m": ("displacement", "m", 1),
    "rad": ("rotation", "rad", 1),
}
SHEAR = ("euler_bernoulli", "timoshenko_annulus_energy_v1")


def require(condition, *context):
    if not condition:
        raise ValueError(context)


def reference(package):
    return json.loads((ROOT / package / "references.json").read_bytes())


def val(v):
    if isinstance(v, dict):
        return v["binary64"] if "binary64" in v else v["value"]
    return float(Fraction(v)) if isinstance(v, str) else v


def vector(v):
    return tuple(v[k] for k in "xyz")


def input_rows():
    index = collections.defaultdict(set)
    for row in lines(DATA / "calls.jsonl.gz"):
        if set(row["packages"]).intersection(FAMILIES):
            index[row["request"]].add((row["binary"], row["test"]))
    return index


class Output:
    def __init__(self, env, case, combination=False):
        self.env = env
        self.rows = collections.defaultdict(list)
        self.states = {}
        self.case = case
        self.combination = combination
        require(env["status"]["mechanics"] == "MECHANICS_SOLVED", case)
        for r in env["results"]:
            ref = r.get("basis_ref", {})
            if ref.get("ref_id") != case or ref.get("ref_type") != (
                "combination" if combination else "load_case"
            ):
                continue
            r.get("metadata", {})
            self.rows[r["kind"], r["entity_ref"]].append(r)
            if r["kind"] == "nonlinear_support_active_set_state_code":
                entity = r["entity_ref"]
                require(entity not in self.states and r["unit"] == "state_code", case, entity)
                self.states[entity] = r["value"]

    def row(self, kind, entity, loc=None, component=None, basis=""):
        def match(m):
            return (
                (loc is None or m.get("location") == loc)
                and (component is None or m.get("component") == component)
                and (basis is None or m.get("basis", "").partition("; section_basis=")[2] == basis)
            )

        rows = [r for r in self.rows[kind, entity] if match(r.get("metadata", {}))]
        require(len(rows) == 1, self.case, kind, entity, loc, component, basis, len(rows))
        return binding.source(rows[0])

    def scalar(self, selector, unit):
        r = self.row(*selector)
        require(r["unit"] == unit, selector, unit, r["unit"])
        return r["value"] * UNIT[unit][2]


class Compare:
    def __init__(self, pkg, label, item, envs, case, states=None, combination=False):
        self.label = label
        self.outputs = [Output(e, case, combination) for e in envs]
        meta = {
            "request": item["id"],
            "case": case,
            "combination": combination,
            "reference": pkg + "/" + label,
        }
        self.expected = dict(meta, states={} if states is None else states, values=[])
        self.actual = [dict(meta, states=o.states, solved=True, values=[]) for o in self.outputs]
        self.pkg = pkg
        self.seen = set()

    def add(self, value, unit, *selector, key=None, read=None, **extra):
        kind, si, _ = UNIT[unit]
        id = key or "/".join(str(x) for x in selector if x is not None and x != "")
        require(id and id not in self.seen, self.label, id)
        self.seen.add(id)
        spec = {"id": id, "kind": kind, "unit": si}
        self.expected["values"].append(dict(spec, value=val(value), **extra))
        for actual, o in zip(self.actual, self.outputs, strict=True):
            with binding.capture() as sources:
                observed = read(o) if read else o.scalar(selector, unit)
            require(math.isfinite(observed), id, unit)
            actual["values"].append(dict(spec, value=observed, published=sources))

    def motion(self, node, values):
        for j, (kind, v) in enumerate(zip(MOTION, values, strict=True)):
            self.add(v, "mm" if j < 3 else "rad", kind, node)

    def support(self, support, values):
        for j, (c, v) in enumerate(zip(SLOTS, values, strict=True)):
            self.add(v, "N" if j < 3 else "N*m", "support_reaction_component_v2", support, None, c)

    def lame(self, pipe, loc, basis, rows):
        for q in ("radial", "hoop"):
            for side in ("inner", "outer"):
                key = q + "_" + side
                value = next(rows[k] for k in (key, key + "_binary64", key + "_Pa") if k in rows)
                self.add(
                    value,
                    "Pa",
                    "pipe_lame_" + q + "_stress_v2",
                    pipe,
                    loc,
                    "lame_" + side + "_" + q + "_stress",
                    basis,
                )

    def verify(self, adverse=False):
        require(self.seen, self.pkg, self.label, "no expected values")
        after = self.actual[-1]
        result = live.compare("fitting", self.expected, *self.actual)
        if adverse:
            for attack in [
                "omission",
                "perturb",
                "state",
                "expected",
                "kind",
                "omitted-input",
                "location",
            ]:
                if attack == "location":
                    typed = [v for v in self.expected["values"] if v.get("origin") == "stress_place"]
                    if not typed:
                        continue
                    # Why: A tied maximum can occur at any physical station.
                    id = typed[0]["id"]
                    observed = [dict(v, value=2.0) if v["id"] == id else v for v in after["values"]]
                    require(
                        not live.judge(self.expected, *self.actual[:-1], dict(after, values=observed)).passed,
                        self.label,
                        "outside member",
                    )
                    continue
                if attack == "expected":
                    origin = self.expected["values"][0]
                    changed = dict(
                        origin, value=val(origin["value"]) + 1e8 * max(1, abs(val(origin["value"])))
                    )
                    mutated = dict(self.expected, values=[changed, *self.expected["values"][1:]])
                    negative = live.judge(mutated, *self.actual)
                    require(
                        not negative.passed and not any(r.passed for r in live.reports(negative)),
                        self.label,
                        attack,
                    )
                    continue
                if attack == "omitted-input":
                    require(
                        not live.judge(self.expected, *self.actual[:-1], None).passed,
                        self.label,
                        "omitted model",
                    )
                    continue
                test = dict(after)
                if attack == "omission":
                    test.update(values=after["values"][1:])
                elif attack == "state":
                    states = dict(after["states"])
                    if states:
                        first = next(iter(states))
                        states[first] = 1 - states[first]
                    else:
                        states["nonexistent"] = 1
                    test.update(states=states)
                elif attack == "kind":
                    test.update(values=[dict(after["values"][0], unit="wrong"), *after["values"][1:]])
                else:
                    first = after["values"][0]
                    test.update(
                        values=[
                            dict(first, value=first["value"] + max(1, abs(first["value"])) * 1e8),
                            *after["values"][1:],
                        ]
                    )
                verdict = live.judge(self.expected, *self.actual[:-1], test)
                require(not verdict.passed and not verdict.head.passed, self.label, attack)
        return result
