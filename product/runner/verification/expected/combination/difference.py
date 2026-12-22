"""Form the signed response of a declared difference from solved case rows only."""
import math

from product.reference.archive import identity
from .. import binding
from ..population import require


def address(row):
    meta = row["metadata"]
    return (row["kind"], row["entity_ref"], meta.get("coordinate_system"), meta.get("location"),
            meta.get("component"), row["unit"])


def components(rows, label):
    result = {}
    for row in rows:
        kind = row["kind"]
        if not (kind.startswith(("global_nodal_displacement_", "global_nodal_rotation_",
                                 "element_global_end_", "support_reaction_component_",
                                 "support_reaction_along_direction_"))
                or kind.startswith("element_local_") and "stress" not in kind):
            continue
        key = address(row)
        require(key not in result and math.isfinite(row["value"]), f"{label} invalid operand {key}")
        result[key] = row
    require(all(any(k[0].startswith(prefix) for k in result)
                for prefix in ("global_nodal_", "element_global_end_", "support_reaction_")),
            label + " incomplete case result")
    return result


class Difference:
    """Retain the two publications for each independent reference query."""

    def __init__(self, env, combo):
        from .check import Output

        self.states = {}
        self.left = Output(env, combo["minuend_id"], False)
        self.right = Output(env, combo["subtrahend_id"], False)
        a, b = (components(o.rows, o.key) for o in (self.left, self.right))
        require(a.keys() == b.keys(), f"{combo['id']} different operand rows {a.keys() ^ b.keys()}")
        self.values = {k: v["value"] - b[k]["value"] for k, v in a.items()}
        require(all(math.isfinite(v) for v in self.values.values()), combo["id"] + " unrepresentable difference")

    def read(self, entity, kind, unit, **kwargs):
        left, right = (o.find(entity, kind, **kwargs) for o in (self.left, self.right))
        require(address(left) == address(right), "different component or unit")
        for row in (left, right):
            binding.source(row)
        value = self.values[address(left)]
        if unit == "m" and left["unit"] == "mm":
            return value / 1000
        require(left["unit"] == unit, "wrong difference unit")
        return value

    def motion(self, entity, dof):
        return self.read(entity, "global_nodal_displacement_" + dof[1], "m")

    def reaction(self, entity, slot):
        unit = "N" if slot.startswith("F") else "N*m"
        return self.read(entity, "support_reaction_component_v2", unit, component=slot)

    def get(self, entity, kind, unit, **kwargs):
        return self.read(entity, kind, unit, **kwargs)


def form(item, env):
    """Use the named order even for inverse declarations and held controls."""
    key = item["id"]
    formed = {}
    for combo in item["request"]["model"]["combinations"]:
        if "difference_basis" not in combo:
            continue
        name = combo["id"]
        label = f"{key} {name}"
        require(name not in formed and combo["difference_basis"] == "operating_minus_sustained"
                and combo["basis"] == "result_state_subtraction", label + " invalid declaration")
        delta = Difference(env, combo).values
        formed[name] = dict(minuend=combo["minuend_id"], subtrahend=combo["subtrahend_id"],
                            held=combo.get("subtrahend_support_state") == "minuend_final",
                            components=len(delta), digest=identity(list(delta.items())))
    require(formed, key + " missing declared difference")
    return formed
