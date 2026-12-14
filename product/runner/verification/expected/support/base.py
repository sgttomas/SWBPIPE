"""SI result rows keyed by request, load case, entity, component and station."""

import json
import math
import re
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

from product.reference.archive import inventory

from .. import live

ROOT = Path("product/reference/validation/references")
NAMES = "shared_dof_supports skew_restraints rt_a3_nonlinear kd5_nonlinear kd5_nonlinear_preload friction_one_way_normal demo_friction_reversal_preload".split()


def read(name, file="references.json"):
    return json.loads((ROOT / name / file).read_bytes())


def num(v):
    if isinstance(v, dict):
        if "value" in v:
            return num(v["value"])
        if "binary64" in v:
            return float.fromhex(v["binary64"])
        if "decimal" in v:
            return float(v["decimal"])
        return num(v["exact"])
    if isinstance(v, str):
        return float(Fraction(v))
    if isinstance(v, list):
        raise ValueError("unresolved oracle neighbours")
    return v


def tag(s):
    return {
        "stick": "sticking",
        "slide+": "sliding",
        "slide-": "sliding",
        "slide+/b-": "sliding",
        "closed": "active",
        "open": "inactive",
    }.get(s, s)


def unit(name):
    return {"U": "m", "R": "rad", "F": "N", "M": "N*m"}[name[0]]


def displacement(dof):
    return "global_nodal_" + ("displacement_" if dof[0] == "U" else "rotation_") + dof[-1].lower()


def reaction(dof):
    return ("F" if dof[0] == "U" else "M") + dof[-1].lower()


SUP = "support_reaction_component_v2"
STATE = "nonlinear_support_active_set_state_code"
FINAL = "nonlinear_support_final_reaction"
NORMAL = "nonlinear_support_friction_normal_reaction_derived"
KINDS = {"m": "displacement", "rad": "rotation", "N": "force", "N*m": "moment", "Pa": "stress"}


class Rows:
    def __init__(self, env, case_id, combination=False):
        if env["status"]["mechanics"] != "MECHANICS_SOLVED":
            raise ValueError("not solved")
        self.rows = defaultdict(list)
        self.states = {}
        for r in env["results"]:
            b = r.get("basis_ref", {})
            if (
                b.get("ref_type") != ("combination" if combination else "load_case")
                or b.get("ref_id") != case_id
            ):
                continue
            self.rows[r["kind"], r["entity_ref"]].append(r)
            if r["kind"] == STATE:
                token = re.search("final_state=([^;]+)", r["metadata"]["basis"])[1].strip()
                if r["entity_ref"] in self.states or r["value"] != [
                    "inactive",
                    "active",
                    "sticking",
                    "sliding",
                ].index(token):
                    raise ValueError("invalid state row")
                self.states[r["entity_ref"]] = token
        if not self.rows:
            raise ValueError(f"no results {case_id}")

    def row(self, kind, entity, component=None, location=None, basis=None):
        rows = [
            r
            for r in self.rows[kind, entity]
            if (component is None or r["metadata"]["component"] == component)
            and (location is None or r["metadata"]["location"] == location)
            and (basis is None or basis in r["metadata"]["basis"])
        ]
        if basis is None and len(rows) > 1:
            rows = [r for r in rows if "section_basis=reduced_section" not in r["metadata"]["basis"]]
        if len(rows) != 1:
            raise ValueError(("missing or duplicate", len(rows), kind, entity, component, location, basis))
        return rows[0]

    def get(self, u, *args):
        r = self.row(*args)
        actual = r["unit"]
        v = r["value"]
        if not math.isfinite(v):
            raise ValueError("nonfinite row")
        if u == actual:
            return v
        return v * {("m", "mm"): 0.001, ("Pa", "MPa"): 1000000.0}[u, actual]


def value(name, u, x, **kw):
    row = dict(id=name, kind=KINDS.get(u, u), unit=u, **kw)
    if isinstance(x, dict) and "interval" in x:
        row["range"] = [num(x[bound]) if x[bound] is not None else None for bound in ("lower", "upper")]
    else:
        if isinstance(x, dict) and "unit" in x and (x["unit"] != u):
            raise ValueError((name, x, u))
        row["value"] = num(x)
    return row


class Case:
    def __init__(self, package, label, r, c, envs, combination=False):
        self.base = dict(request=r["id"], case=c, combination=combination)
        self.ref = package + "/" + label
        self.expect = dict(**self.base, reference=self.ref, values=[])
        self.rows = [Rows(e, c, combination) for e in envs]
        self.actual = [
            dict(**self.base, reference=self.ref, solved=True, states=rows.states, values=[])
            for rows in self.rows
        ]
        self.m = model(r)
        self.input = r
        self.seen = set()
        self.upper = {}

    def add(self, key, u, expected, locator, reading=None, **criteria):
        if isinstance(expected, list):
            low, high = expected
            if high < low or reading is not None or (low != high and math.nextafter(low, math.inf) != high):
                raise ValueError(("invalid oracle neighbours", key, expected))
            if low != high:
                self.upper[key] = high
            expected = low
        (self.expect if reading is None else reading)["values"].append(value(key, u, expected, **criteria))
        if key in self.seen:
            if reading is None:
                raise ValueError("duplicate comparison " + key)
            return
        self.seen.add(key)
        for rows, observed in zip(self.rows, self.actual):
            got = locator(rows) if callable(locator) else rows.get(u, *locator)
            observed["values"].append(value(key, u, got))

    def reading(self, states):
        record = dict(states=states, values=[])
        self.expect.setdefault("readings", []).append(record)
        return record

    def verdict(self):
        if not self.seen and (not getattr(self, "state_only", False)):
            raise ValueError("empty expectation")
        # Why: Adjacent binary64 neighbours enclose the exact oracle, so both endpoints must agree.
        if self.upper:
            values = [
                dict(v, value=self.upper[v["id"]]) if v["id"] in self.upper else v
                for v in self.expect["values"]
            ]
            high = live.compare("support upper", dict(self.expect, values=values), *self.actual)
            if not high.passed or not high.base.passed:
                raise ValueError(
                    (
                        "upper neighbour mismatch",
                        self.ref,
                        self.base,
                        high.base.failures[:1],
                        high.head.failures[:1],
                    )
                )
        return live.compare("support", self.expect, *self.actual)


def model(i):
    return i["request"]["model"]


def requests(name):
    return [r for r in inventory() if name in r["packages"] and r.get("group")]


def indexed(x, items):
    key = x
    if key in items:
        raise ValueError(("duplicate reference identity", key))
