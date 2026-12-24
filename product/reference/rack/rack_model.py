"""Generate the invented 1,000-node rack as editable model records.

Each bay has a stopped header, a flanged valve on a branch and a four-bend
expansion loop. Alternate loops turn upward so thermal growth can unload
the rests. Every case specifies its own primitive actions and pressures.
"""
import argparse
import json
import math
from pathlib import Path


MODEL_SCHEMA = Path(__file__).resolve().parents[2] / "crates/model-records/schemas/records.json"
NODE_COUNT = 1000
MATERIAL = "material:RK-M1"
CONTENTS = "condition:RK-contents"
SOURCE = "invented user value for the RT-U4 performance rack (DEL-04-05); not library, supplier, standard or project data"
SPACING = 1.5
ELEVATION = 6.0
STRAIGHT = 16
BRANCH_AT = 2
STOP_AT = 8
REST_AT = (4, 12, 16)
BEND_RADIUS = 0.405
LEG_SPANS, TOP_SPANS = 3, 2
LOOP_LEG = BEND_RADIUS * 2 + LEG_SPANS * SPACING
LOOP_WIDTH = BEND_RADIUS * 2 + TOP_SPANS * SPACING
BEND_K, BEND_SIF_IN, BEND_SIF_OUT = 5.0, 2.2, 1.8
SPOOL, FLANGE_LENGTH, VALVE_LENGTH = 0.5, 0.15, 0.6
BRANCH_RUN = 8
BRANCH_RESTS = (1, 5)
FLANGE_WEIGHT, VALVE_WEIGHT, RIGID_SCALE = 220.0, 1800.0, 10.0
VALVE_COG_RISE = 0.25
TAIL_MIN = 4
BAY_NODES = STRAIGHT + (8 + 2 * (LEG_SPANS - 1) + (TOP_SPANS - 1)) + (4 + BRANCH_RUN)
BASE_NODES = 1 + TAIL_MIN

TEMPERATURE_POINTS = [(20, 200.0), (100, 195.0), (200, 189.0), (300, 182.0)]
POISSON, ALPHA, STEEL_DENSITY = 0.30, 1.2e-05, 7850.0
SECTIONS = {"S270": (270.0, 9.0, 1.0, 1.5, 60.0, 140.0, 820.0), "S170": (170.0, 7.0, 0.8, 1.5, 50.0, 140.0, 820.0)}
GRAVITY = 9.80665
INSTALLED_C = 20.0
OPERATING_KPA = 1500.0
FRICTION_MU, GAP_M = 0.30, 0.005


def q(value, unit):
    return {"value": value, "unit": unit}


def r6(value: float) -> float:
    return round(value, 6) + 0.0


def mass_per_length(section: str) -> float:
    """kg/m on the product's self-weight mass basis: pipe metal on the nominal wall, contents on the bore (on EX the
    reduced bore: wall less mill tolerance and corrosion allowance), insulation outside the OD."""
    od, wall, mill, ca, ins, ins_rho, contents = SECTIONS[section]
    od, wall, mill, ca, ins = (v / 1000.0 for v in (od, wall, mill, ca, ins))

    def area(d):
        return math.pi / 4.0 * d * d

    bore = od - 2.0 * (wall - mill - ca)
    return STEEL_DENSITY * (area(od) - area(od - 2.0 * wall)) + contents * area(bore) + ins_rho * (
        area(od + 2.0 * ins) - area(od))


def bays_and_tail(nodes: int) -> tuple[int, int]:
    bays = (nodes - BASE_NODES) // BAY_NODES
    return bays, TAIL_MIN + (nodes - BASE_NODES - bays * BAY_NODES)


class Rack:
    """The geometry and support pattern of one rack, independent of route and load cases."""

    def __init__(self, nodes: int):
        self.bays, self.tail = bays_and_tail(nodes)
        self.nodes: list[dict] = []
        self.pipes: list[dict] = []
        self.bends: list[dict] = []
        self.rigid: list[dict] = []
        self.vertical_rests = set()
        self.rests: list[str] = []
        self.stops: list[str] = []
        self.branch_rests: list[str] = []
        self.anchors: list[str] = []
        self.junctions: list[str] = []
        self.branches: list[dict] = []
        self.header_path: list[str] = []
        self.header_pipes: list[str] = []
        self._header(nodes)

    def _node(self, nid, x, y, z=ELEVATION):
        self.nodes.append({"id": nid, "position": {"x": r6(x), "y": r6(y), "z": r6(z)}})
        return nid

    def _pipe(self, pid, a, b, section, kind, y_ref):
        self.pipes.append({"id": pid, "from": a, "to": b, "section": section, "kind": kind, "y_ref": y_ref})
        return pid

    def _header_node(self, x, y, z=ELEVATION, axis=(0.0, 0.0, 1.0)):
        index = len(self.header_path)
        nid = self._node(f"node:RK-H{index:04d}", x, y, z)
        if self.header_path:
            self.header_pipes.append(self._pipe(f"pipe:RK-H{index:04d}", self.header_path[-1], nid, "S270",
                                                "straight", axis))
        self.header_path.append(nid)
        return nid

    def _arc(self, near, x, y, z, incoming):
        """The far tangent node of a realized bend whose near tangent is `near` (the last header node)."""
        index = len(self.header_path)
        nid = self._node(f"node:RK-H{index:04d}", x, y, z)
        pid = self._pipe(f"pipe:RK-H{index:04d}", near, nid, "S270", "arc", incoming)
        self.header_pipes.append(pid)
        self.header_path.append(nid)
        self.bends.append({"id": f"component:RK-BD{len(self.bends) // 4:03d}-{len(self.bends) % 4 + 1}",
                           "node": near, "pipe": pid})
        return nid

    def _header(self, nodes):
        x = 0.0
        self.anchors.append(self._header_node(x, 0.0))
        for bay in range(self.bays):
            vertical = bay % 2 == 1
            for j in range(1, STRAIGHT + 1):
                x += SPACING
                nid = self._header_node(x, 0.0)
                if j == BRANCH_AT:
                    self.junctions.append(nid)
                    self._branch(bay, nid, x)
                elif j == STOP_AT:
                    self.stops.append(nid)
                elif j in REST_AT:
                    self.rests.append(nid)
                    if vertical and j in (12, 16):
                        self.vertical_rests.add(nid)
            x += SPACING
            c, r = x + BEND_RADIUS, BEND_RADIUS
            self._loop(c, r, vertical)
            x = c + LOOP_WIDTH + r
        for j in range(1, self.tail + 1):
            x += SPACING
            nid = self._header_node(x, 0.0)
            if j == self.tail:
                self.anchors.append(nid)
            elif j % 4 == 0:
                self.rests.append(nid)
        assert len(self.nodes) == nodes, (len(self.nodes), nodes)

    def _loop(self, c, r, vertical):
        def position(x, offset):
            return (x, 0.0, ELEVATION + offset) if vertical else (x, offset, ELEVATION)

        along = (1.0, 0.0, 0.0)
        out = (0.0, 0.0, 1.0) if vertical else (0.0, 1.0, 0.0)
        axis = (0.0, 1.0, 0.0) if vertical else (0.0, 0.0, 1.0)
        near = self._header_node(c - r, 0.0)
        self._arc(near, *position(c, r), along)
        for k in range(1, LEG_SPANS + 1):
            near = self._header_node(*position(c, r + k * SPACING), axis)
        self._arc(near, *position(c + r, LOOP_LEG), out)
        for k in range(1, TOP_SPANS + 1):
            near = self._header_node(*position(c + r + k * SPACING, LOOP_LEG))
            if k == TOP_SPANS // 2:
                self.rests.append(near)
                if vertical:
                    self.vertical_rests.add(near)
        self._arc(near, *position(c + LOOP_WIDTH, LOOP_LEG - r), along)
        for k in range(1, LEG_SPANS + 1):
            near = self._header_node(*position(c + LOOP_WIDTH, LOOP_LEG - r - k * SPACING), axis)
        self._arc(near, *position(c + LOOP_WIDTH + r, 0.0), tuple(-v for v in out))

    def _branch(self, bay, junction, x):
        sign = 1.0 if bay % 2 == 0 else -1.0
        offsets = [SPOOL, SPOOL + FLANGE_LENGTH, SPOOL + FLANGE_LENGTH + VALVE_LENGTH,
                   SPOOL + 2 * FLANGE_LENGTH + VALVE_LENGTH]
        offsets += [offsets[-1] + k * SPACING for k in range(1, BRANCH_RUN + 1)]
        ids, pipes = [junction], []
        for j, offset in enumerate(offsets, start=1):
            nid = self._node(f"node:RK-B{bay:03d}-{j:02d}", x, sign * offset)
            kind = "rigid" if j in (2, 3, 4) else "straight"
            pipes.append(self._pipe(f"pipe:RK-B{bay:03d}-{j:02d}", ids[-1], nid, "S170", kind, (0.0, 0.0, 1.0)))
            ids.append(nid)
        for j, (tag, kind, weight, rise) in zip((2, 3, 4), (("FA", "flange", FLANGE_WEIGHT, 0.0),
                                                            ("V", "valve", VALVE_WEIGHT, VALVE_COG_RISE),
                                                            ("FB", "flange", FLANGE_WEIGHT, 0.0))):
            length = offsets[j - 1] - offsets[j - 2]
            self.rigid.append({"id": f"component:RK-{tag}{bay:03d}", "kind": kind, "node": ids[j],
                               "pipe": pipes[j - 1], "length": length, "weight": weight,
                               "cog": (0.0, r6(-sign * length / 2.0), rise)})
        for run in BRANCH_RESTS:
            self.branch_rests.append(ids[4 + run])
        self.anchors.append(ids[-1])
        self.branches.append({"sign": sign, "nodes": ids, "pipes": pipes})


ORIGIN = {"author": "person", "origin": {"kind": "entered"}, "pending": False}


def record(record_kind, identity, **values):
    fields = {key: {"entered": {"source": ORIGIN, "value": data}} for key, data in values.items()}
    return {"id": identity, "kind": record_kind, "source": ORIGIN, "fields": fields}


def label(identity):
    return identity.split(":", 1)[1]


def properties():
    base = dict(poisson_ratio=q(POISSON, "1"), expansion_coefficient=q(ALPHA, "1/K"))
    yield record("material", MATERIAL, name="RK-M1 invented carbon-steel-like material",
                 elastic_modulus=q(TEMPERATURE_POINTS[0][1], "GPa"), density=q(STEEL_DENSITY, "kg/m^3"),
                 constitutive_basis="homogeneous_isotropic_E_nu_v1", **base)
    for temp, modulus in TEMPERATURE_POINTS:
        yield record("material_point", f"point:RK-M1-T{temp:03d}", material=MATERIAL,
                     temperature=q(temp, "degC"), elastic_modulus=q(modulus, "GPa"), **base)
    for key, (od, wall, mill, corrosion, *_) in SECTIONS.items():
        yield record("section", f"section:RK-{key}", name=f"RK-{key}", outside_diameter=q(od, "mm"),
                     wall_thickness=q(wall, "mm"), mill_tolerance=q(mill, "mm"),
                     corrosion_allowance=q(corrosion, "mm"))


def geometry(rack):
    for node in rack.nodes:
        yield record("node", node["id"], name=label(node["id"]),
                     **{axis: q(value, "m") for axis, value in node["position"].items()})
    yield record("condition", CONTENTS, name="Rack contents")
    bends = {item["pipe"]: item for item in rack.bends}
    bodies = {item["pipe"]: item for item in rack.rigid}
    for pipe in rack.pipes:
        pid = pipe["id"]
        section = pipe["section"]
        od, _, _, _, thickness, insulation, contents = SECTIONS[section]
        common = dict(from_node=pipe["from"], to_node=pipe["to"], material=MATERIAL,
                      section=f"section:RK-{section}", insulation_thickness=q(thickness, "mm"),
                      insulation_density=q(insulation, "kg/m^3"), bare_basis="from_section",
                      conversion_basis="mass_per_length", conversion_gravity=q(GRAVITY, "m/s^2"),
                      **{f"local_y_{axis}": q(v, "1") for axis, v in zip("xyz", pipe["y_ref"])})
        if pid in bends:
            component = bends[pid]["id"]
            yield record("bend", pid, number=component, name=label(component), **common,
                         radius=q(BEND_RADIUS * 1000, "mm"), flexibility_in_plane=q(BEND_K, "1"),
                         flexibility_out_of_plane=q(BEND_K, "1"), geometry_source=SOURCE, modifier_source=SOURCE)
            yield record("intensification", f"sif:{pid}", element=pid, place="whole_bend",
                         in_plane=q(BEND_SIF_IN, "1"), out_of_plane=q(BEND_SIF_OUT, "1"))
        elif pid in bodies:
            body = bodies[pid]
            yield record(body["kind"], pid, number=body["id"], name=label(body["id"]), **common,
                         component_weight=q(body["weight"], "N"), rigid_body_length=q(r6(body["length"]), "m"),
                         end_a_size=q(od, "mm"), end_b_size=q(od, "mm"), use_pipe_section=True,
                         geometry_source=SOURCE, modifier_source=SOURCE, stiffness_scale=q(RIGID_SCALE, "1"),
                         stiffness_behaviour_reference=f"rigid body, user stiffness scale {RIGID_SCALE} (DEC-045); {SOURCE}",
                         **{f"centre_of_gravity_{axis}": q(v, "m") for axis, v in zip("xyz", body["cog"])})
        else:
            yield record("pipe", pid, name=label(pid), **common)
        yield record("operating_values", f"contents:{pid}", condition=CONTENTS, element=pid,
                     contents_density=q(contents, "kg/m^3"))


def support(tag, node, family, *restraints, **fields):
    sid = f"support:RK-{tag}-{node.removeprefix('node:RK-')}"
    return record("support", sid, name=label(sid), node=node, family=family, restraints=list(restraints), **fields)


def supports(rack):
    """A vertical loop replaces the bilateral rests at its last two stations and crown.
    Guides keep their lateral restraint or gap, even where the vertical restraint changes.
    """
    for node in rack.anchors:
        yield support("A", node, "anchor", "UX", "UY", "UZ", "RX", "RY", "RZ")
    for node in rack.stops:
        yield support("V", node, "rest", "UZ", sense="both")
        yield support("LS", node, "line_stop", "UX")
    for node in rack.branch_rests:
        yield support("V", node, "rest", "UZ", sense="both")
    for i, node in enumerate(rack.rests, start=1):
        if i % 6 == 3:
            yield support("G", node, "guide", "UZ", "UY")
            continue
        if i % 3 == 1 or node in rack.vertical_rests:
            yield support("LO", node, "rest", "UZ", sense="positive")
        else:
            rest = support("V", node, "rest", "UZ", sense="both")
            yield rest
            if i % 12 in (2, 5, 8):
                yield support("FR", node, "friction", "UX", normal_support=rest["id"],
                              friction_coefficient=q(FRICTION_MU, "1"))
        if i % 6 == 0:
            yield support("GP", node, "gap", "UY", sense="positive", gap=q(GAP_M, "m"))


def weight_loads(rack, case):
    """Use the component force and its eccentric moment in place of a rigid member's line load."""
    weights = {key: -GRAVITY * mass_per_length(key) for key in SECTIONS}
    for pipe in rack.pipes:
        if pipe["kind"] != "rigid":
            tag = pipe["id"].removeprefix("pipe:RK-")
            yield record("distributed_load", f"{case}-W-{tag}", element=pipe["id"], axes="model",
                         is_weight=True, z=q(weights[pipe["section"]], "N/m"))
    for body in rack.rigid:
        tag = body["id"].removeprefix("component:RK-")
        load = f"{case}-W-{tag}"
        weight = body["weight"]
        rx, ry, _ = body["cog"]
        yield record("point_load", f"{load}-FZ", node=body["node"], axes="model",
                     is_weight=True, force_z=q(-weight, "N"))
        for axis, moment in (("x", -weight * ry), ("y", weight * rx)):
            if moment:
                yield record("point_load", f"{load}-M{axis.upper()}", node=body["node"], axes="model",
                             is_weight=True, **{f"moment_{axis}": q(r6(moment), "N*m")})


def thermal_loads(rack, case, temperature):
    for pipe in rack.pipes:
        tag = pipe["id"].removeprefix("pipe:RK-")
        yield record("temperature_load", f"{case}-T-{tag}", elements=[pipe["id"]],
                     interval=q(temperature - INSTALLED_C, "degC"))


def regions(rack, tag):
    """Split the header at each branch. Every terminal transfers closure force to the wall."""
    ends = [rack.header_path[0], *rack.junctions, rack.header_path[-1]]
    position = {nid: i for i, nid in enumerate(rack.header_path)}
    spans = [(f"HR{k:03d}", rack.header_pipes[position[a]:position[b]], (a, b))
             for k, (a, b) in enumerate(zip(ends, ends[1:]))]
    spans += [(f"BR{k:03d}", branch["pipes"], (branch["nodes"][0], branch["nodes"][-1]))
              for k, branch in enumerate(rack.branches)]
    for suffix, members, nodes in spans:
        region = f"region:RK-{tag}-{suffix}"
        terminals = []
        for i, node in enumerate(nodes):
            end = f"end:{region}-{i}"
            yield record("end", end, node=node, element=members[0 if i == 0 else -1], kind="closed")
            terminals.append(end)
        yield record("pressure_region", region, members=members, terminals=terminals,
                     pressure_basis="gauge", pressure=q(OPERATING_KPA, "kPa"))


def load_cases(rack):
    for tag, name, temperature in (("SUS", "SUS sustained: W + P", None),
                                   ("OPE1", "OPE1 operating: W + P + T1 (180 degC)", 180),
                                   ("OPE2", "OPE2 operating: W + P + T2 (120 degC)", 120)):
        case = f"load:RK-{tag}"
        loads = list(weight_loads(rack, case))
        fields = {"category": "sustained"}
        if temperature is not None:
            loads.extend(thermal_loads(rack, case, temperature))
            fields.update(category="operating", modulus_basis_temperature=q(temperature, "degC"))
        yield from loads
        pressure = list(regions(rack, tag))
        yield from pressure
        yield record("case", case, name=name, **fields, loads=[item["id"] for item in loads],
                     pressure_regions=[item["id"] for item in pressure if item["kind"] == "pressure_region"])
    for tag, a, b in (("EXP1", "OPE1", "SUS"), ("EXP2", "OPE2", "SUS"), ("EXR", "OPE1", "OPE2")):
        group = f"combination:RK-{tag}"
        yield record("combination", group, name=f"{tag}: {a} - {b}", method="algebraic")
        for case, factor in ((a, 1), (b, -1)):
            yield record("term", f"term:RK-{tag}-{case}", combination=group,
                         operand=f"load:RK-{case}", factor=q(factor, "1"))


def build():
    rack = Rack(NODE_COUNT)
    project = record("project", f"project:RK-nlmulti-{NODE_COUNT}",
                     name=f"Scratch rack nl-multi {NODE_COUNT} (invented; vertical loops on odd bays)",
                     notes="Invented pipe rack for the DEL-04-05 performance harness (release target "
                           "criterion 9); a test object, not a design",
                     invented_values_statement="All rack properties and loads are invented.",
                     up="+Z", pressure_treatment="exact_pressure_v3", shear_model="euler_bernoulli",
                     gravity=q(GRAVITY, "m/s^2"), display_length="m", display_force="N", display_moment="N*m",
                     display_angle="rad", display_pressure="Pa", display_stress="Pa", display_temperature="degC")
    return {"schema_version": json.loads(MODEL_SCHEMA.read_bytes())["version"], "project": project,
            "records": [*properties(), *geometry(rack), *supports(rack), *load_cases(rack)]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "rack.json").write_bytes(json.dumps(build(), sort_keys=True, separators=(",", ":"),
                                                      allow_nan=False).encode())
