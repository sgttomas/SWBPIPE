"""Read load-case publications before projecting or converting quantities."""

import math

from ..expected import binding
from ..expected.population import require
from ..expected.support.base import Rows, SUP
from .judge import Reading


def add(a, b):
    return [x + y for x, y in zip(a, b, strict=True)]


def scale(s, a):
    return [s * x for x in a]


def dot(a, b):
    return math.fsum(x * y for x, y in zip(a, b, strict=True))


def cross(a, b):
    x, y, z = a
    i, j, k = b
    return [y*k - z*j, z*i - x*k, x*j - y*i]


def normalize(a):
    length = math.hypot(*a)
    return [x / length for x in a]


def local(v, direction, up):
    x = normalize(direction)
    if not any(cross(x, up)):
        up = [0, 1, 0] if x[0] else [1, 0, 0]
    z = normalize(cross(x, up))
    return [dot(v, axis) for axis in (x, cross(z, x), z)]


class Published:
    def __init__(self, envelope, case):
        self.rows = Rows(envelope, case)
        self.group = Reading(states=self.rows.states)
        self.index = {r["id"]: r for r in envelope["results"]}
        require(len(self.index) == len(envelope["results"]), f"duplicate result for {case}")
        self.case = case
        self.envelope = envelope

    def at(self, key, entity, unit):
        row = self.index[key]
        binding.readings("engineering", self.case, False, [row])
        require(row["entity_ref"] == entity and row["unit"] == unit, f"{key} entity or unit changed")
        return binding.source(row)["value"]

    def components(self, device, prefix):
        unit = "N" if prefix == "F" else "N*m"
        return [self.rows.get(unit, SUP, device, prefix + axis) for axis in "xyz"]

    def motion(self, node, rotation=False):
        kind = "rotation" if rotation else "displacement"
        return [self.rows.get("rad" if rotation else "m", "global_nodal_" + kind + "_" + axis, node)
                for axis in "xyz"]

    def cancellation(self, case, formed):
        for key, target in case["expected"].items():
            unit = key.split("_")[-1].replace("Nm", "N*m")
            with binding.capture() as sources:
                if key in ("B.Fy_N", "B.Mz_Nm"):
                    require(formed["net"] == math.fsum(formed["terms"]), "inconsistent cancellation ledger")
                    for i, value in enumerate(formed["terms"]):
                        binding.field(f"ledger/{i}", unit, value)
                    observed = binding.field("ledger/net", unit, formed["net"])
                elif key in ("B.uy_m", "B.rz_rad"):
                    kind = "global_nodal_rotation_z" if unit == "rad" else "global_nodal_displacement_y"
                    observed = self.rows.get(unit, kind, "B")
                elif ".R" in key:
                    device = "hold" if key[0] == "B" else "fixed-" + key[0]
                    observed = self.rows.get(unit, SUP, device, "Fy" if unit == "N" else "Mz")
                else:
                    member, end, quantity = key.split(".")
                    component = quantity[:2].lower()
                    observed = self.at(f"result:element-global-end:{member}:end_{end}:{component}", member, unit)
            self.group.add(key, unit, target, observed, source=sources)
        for key, target in case["equivalent_joint_loads"].items():
            self.group.add("formation/" + key, "N*m", target, formed[key[:2]], origin="without_solve",
                           source=formed)

    def balance(self, data):
        case = data["cases"][self.case]
        point = data["models"][case["model"]]["nodes_m"]["A"]
        with binding.capture() as sources:
            force, moment = self.components("fixed-A", "F"), self.components("fixed-A", "M")
        about = add(moment, cross(add(point, scale(-1, data["point_P_m"])), force))
        for key, unit, obs in (("F_N", "N", force), ("couple_Nm", "N*m", moment), ("M_P_Nm", "N*m", about)):
            self.group.vector(key, unit, case["support_A"][key], obs, source=sources)

    def contact(self, data, name):
        frame, case = data["models"][name], data["cases"][name]["tip"]
        self.group.expected_states = case["states"]
        total_f = total_m = [0, 0, 0]
        with binding.capture() as sources:
            for n, device, pos in (("A", "fixed-A", "root_m"), ("B", "stop", "tip_m")):
                force, moment = self.components(device, "F"), self.components(device, "M")
                arm = add(frame[pos], scale(-1, data["P_m"]))
                about = add(moment, cross(arm, force))
                total_f, total_m = add(total_f, force), add(total_m, about)
                for key, unit, value in (("force_N", "N", force), ("couple_Nm", "N*m", moment),
                                         ("about_P_Nm", "N*m", about)):
                    row = case["supports"][n][key]
                    label = n + "/" + key
                    projected = value if n == "A" else local(value, frame["direction"], frame["up"])
                    if key == "about_P_Nm":
                        magnitude = math.hypot(*value)
                    else:
                        kind = "force" if unit == "N" else "moment"
                        magnitude = self.rows.get(unit, "support_reaction_" + kind + "_magnitude_v2", device)
                    self.group.vector(label, unit, row["model"], value, source=sources)
                    self.group.vector(label + "/projected", unit, row["local"], projected, source=sources)
                    self.group.add(label + "/magnitude", unit, row["magnitude"], magnitude, source=sources)
            self.group.vector("sum", "N", case["support_force_N"], total_f, source=sources)
            self.group.vector("about_P", "N*m", case["support_about_P_Nm"], total_m, source=sources)
            if name in ("skew", "skew-down"):
                along = self.rows.get("N", "support_reaction_along_direction_v1", "stop")
                self.group.add("stop/along", "N", case["supports"]["B"]["force_N"]["local"][0],
                               along, source=sources)

    def sizing(self, data, name):
        target = data["schedules"][name]["rigid_W"]
        direction = normalize(data["models"][name]["H"]["direction_xyz"])
        with binding.capture() as sources:
            force = dot(direction, self.components("rigid-H", "F"))
            position = dot(direction, self.motion("H"))
            self.group.add("H_force_N", "N", target["H_force_N"], force, source=sources)
            self.group.add("H_position_m", "m", target["H_position_m"], position, source=sources)
            if name != "vertical":
                along = self.rows.get("N", "support_reaction_along_direction_v1", "rigid-H")
                self.group.add("H_along_N", "N", target["H_force_N"], along, source=sources)

    def bend_ends(self, data):
        goal = data["tables"]["bend"]
        evidence, = self.envelope["contract_evidence"]["exact_cases"]
        require(evidence["load_case_id"] == self.case, "wrong bend evidence")
        for end in "ij":
            suffix = "" if end == "i" else ":end-j"
            sign = -1 if end == "i" else 1
            for label, unit, cols, offset in (("force", "N", ("axial", "shear-y", "shear-z"), 1),
                                              ("moment", "N*m", ("torsion", "bending-y", "bending-z"), 4)):
                with binding.capture() as sources:
                    values = [sign * self.at(f"result:{label}:ij:{col}{suffix}", "ij", unit) for col in cols]
                self.group.vector(end + "/" + label, unit, goal["signed_cuts"][end][offset:offset+3],
                                  values, source=sources)
            for section in ("nominal", "reduced"):
                with binding.capture() as sources:
                    def stress(component):
                        return self.at(f"result:stress:ij:end-{end}:{component}:{section}-section", "ij", "MPa") * 1e6

                    values = {3: stress("axial-normal"), 4: math.hypot(stress("bending-normal-y"), stress("bending-normal-z")),
                              5: stress("torsional-shear"), 6: stress("transverse-shear-max"),
                              8: self.at(f"result:intensified-directional:ij:end-{end}:{section}-section", "ij", "Pa")}
                    for index, value in values.items():
                        key = f"{end}/{section}/" + data["stress_columns_Pa"][index]
                        self.group.add(key, "Pa", goal[section]["Pa"][end][index], value, source=sources)

    def bend(self, data):
        self.bend_ends(data)
        goal = data["tables"]["bend"]
        evidence, = self.envelope["contract_evidence"]["exact_cases"]
        length = math.pi * data["quarter_bend"]["radius_m"] / 2
        for section in ("nominal", "reduced"):
            for label, index in (("pipe_stress_extrema", 4), ("intensified_measures", 8)):
                peak, = [r for r in evidence[label] if r["section_basis"] == section + "_section"
                         and r["pipe_id"] == "ij" and "station_fraction" in r]
                key = section + "/" + label
                with binding.capture() as sources:
                    value = self.at(peak["result_id"], "ij", "Pa")
                    fraction = binding.field(key + "/fraction", "1", peak["station_fraction"])
                self.group.add(key, "Pa", goal[section]["Pa"]["turn"][index], value, source=sources)
                self.group.add(key + "/place", "m", goal["places_m"]["turn"], fraction * length,
                               source=sources, band=data["peak_band_m"])
