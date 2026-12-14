"""Compare independent SI expectations to complete original and moved output pairs."""

import json
import math
from collections import defaultdict
from copy import copy
from pathlib import Path

from product.reference.archive import identity, inventory

from ..binding import published, readings

ROOT = Path("product/reference")
REF = ROOT / "validation/references"
NAMES = frozenset(
    {
        "t3_r1",
        "hydrostatic_test",
        "reference_system",
        "fixtures/reference_system",
        "reference_system_arrangement",
        "reference_system_full",
    }
)
UNITS = {"force": "N", "moment": "N*m", "displacement": "m", "rotation": "rad", "stress": "Pa"}
POWER = {
    "N": ("N", 1),
    "kN": ("N", 1e3),
    "N*m": ("N*m", 1),
    "kN*m": ("N*m", 1e3),
    "N*mm": ("N*m", 1e-3),
    "Pa": ("Pa", 1),
    "MPa": ("Pa", 1e6),
    "kPa": ("Pa", 1e3),
    "m": ("m", 1),
    "mm": ("m", 1e-3),
    "rad": ("rad", 1),
}
STATES = {0: "inactive", 1: "active", 2: "sticking", 3: "sliding"}


def require(cond, message):
    if not cond:
        raise ValueError(message)


def ref(name):
    return json.loads((REF / name / "references.json").read_bytes())


def si(row, kind):
    unit, factor = POWER[row["unit"]]
    require(unit == UNITS.get(kind, kind), f"unit mismatch for {row['id']}")
    require(type(row["value"]) in (int, float) and math.isfinite(row["value"]), f"bad row {row['id']}")
    return row["value"] * factor


def one(values, context):
    rows = list(values)
    require(len(rows) == 1, f"{context}: found {len(rows)}")
    return rows[0]


def quantity(key, kind, value, **extra):
    return dict(id=key, kind=kind, value=value, unit=extra.pop("unit", UNITS.get(kind)), **extra)


class Observations:
    def __init__(self, env):
        require(env["status"]["mechanics"] == "MECHANICS_SOLVED", "published outcome changed")
        self.env = env
        self.sources = None
        self.cases = defaultdict(list)
        self.bykey = defaultdict(list)
        self.states = defaultdict(dict)
        for row in env["results"]:
            basis = row.get("basis_ref") or {}
            case = basis.get("ref_id")
            if not case:
                continue
            if basis.get("ref_type") not in ("load_case", "combination"):
                continue
            self.cases[case].append(row)
            self.bykey[case, row["kind"], row["entity_ref"]].append(row)
            if row["kind"] == "nonlinear_support_active_set_state_code":
                key = row["entity_ref"]
                require(key not in self.states[case], f"duplicate support state {key}")
                state = STATES[row["value"]]
                require(
                    row["unit"] == "state_code" and "final_state=" + state in row["metadata"]["basis"],
                    f"bad support state {key}",
                )
                self.states[case][key] = state

    def select(self, case, kind, entity, **meta):
        return [
            r
            for r in self.bykey[case, kind, entity]
            if all(r["metadata"].get(k) == v for k, v in meta.items())
        ]

    def observed(self, key, kind, read):
        probe = copy(self)
        probe.sources = []
        value = read(probe)
        require(probe.sources, "missing source quantities for " + key)
        return quantity(key, kind, value, published=probe.sources)

    def read(self, case, kind, entity, unit, **meta):
        row = one(self.select(case, kind, entity, **meta), (case, kind, entity, meta))
        if self.sources is not None:
            self.sources.append(published(row))
        return si(row, unit)

    def reaction(self, case, entity, comp):
        return self.read(
            case,
            "support_reaction_component_v2",
            entity,
            "force" if comp[0] == "F" else "moment",
            component=comp,
            coordinate_system="global",
        )

    def disp(self, case, node, dof):
        kind = "rotation" if dof[0] == "R" else "displacement"
        return self.read(case, "global_nodal_" + kind + "_" + dof[-1].lower(), node, kind)


def compare(item, reference, case, nominal, read, states, envs, combination=False):
    require(nominal, f"empty expectations {reference} {case}")
    exp = dict(
        request=item["id"],
        reference=reference,
        case=case,
        states=states,
        values=nominal,
        combination=combination,
    )

    def actual(e):
        require(case in e.cases, f"no result for {case}")
        readings(item["id"], case, combination, e.cases[case])
        return dict(
            request=item["id"],
            case=case,
            solved=True,
            values=read(e),
            states=e.states[case],
            combination=combination,
        )

    return exp, list(map(actual, envs))


def population(names):
    return {r["id"]: r for r in inventory() if r.get("group") and set(r["packages"]) & names}


def validate_population(names, rows):
    expected = population(names)
    retained = set()
    for item, *responses in rows:
        k = item["id"]
        require(
            k in expected and k not in retained and expected[k] == item and identity(item["request"]) == k,
            f"unknown, duplicate or altered request {k}",
        )
        retained.add(k)
        yield item, [Observations(v) for v in responses]
    require(retained == expected.keys(), f"missing requests {sorted(expected.keys() - retained)}")
