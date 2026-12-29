"""Invented result sources for the isolated view check. No solve is claimed."""
from hashlib import sha256
import json
from math import hypot

from .view_drawing import entered

AXES = ("Fx", "Fy", "Fz", "Mx", "My", "Mz")
REACTION = "support_reaction_component_v2"
SUPPORTS = {
    "s10": ("n10", "anchor", (12, -35, 8, 9, 23, -11)),
    "s11": ("n11", "variable_spring_hanger", (0, 17, 0, 0, 0, 0)),
    "s12": ("n12", "guide", (0, 0, 0, 0, 0, 0)),
    "s13": ("n13", "variable_spring_hanger", None),
    "s14": ("n14", "anchor", (-4, None, 6, -2, 3, 7)),
    "s15": ("n15", "linear_spring", (0, 0, 0, 15, 0, 0)),
}
TIP = {"east": (1, -3, 2), "west": (-4, 1, -5)}
NODES = {f"n{i + 10}": (2*i, 0, 0) for i in range(6)}
MODES = {
    "sum": ("algebraic", "explicit_user_linear_combination",
            "positive value follows explicit user linear combination of matching source result sign conventions"),
    "abs": ("absolute", "explicit_user_absolute_sum",
            "unsigned value: the absolute sum of |factor × source result| over explicit user terms; not an equilibrium state"),
    "rss": ("srss", "explicit_user_srss",
            "unsigned value: the square root of the sum of squares of factor × source result over explicit user terms; not an equilibrium state"),
}
MODES["nested"] = MODES["rss"]
SUPPORT_SIGN = "support-on-pipe; positive global force and right-hand couple about attached node; force and moment norms remain separate"


def model():
    def amount(value, unit):
        return dict(value=value, unit=unit)
    rows = []
    for i, (node, xyz) in enumerate(NODES.items()):
        rows.append(entered("node", node, {**dict(zip("xyz", (amount(x, "m") for x in xyz))), "name":"Line " + node[1:]}))
        if i:
            rows.append(entered("pipe", f"p{i+9}", dict(name=f"Line {i+9}", from_node=f"n{i+9}", to_node=node)))
    for support, (node, family, _) in SUPPORTS.items():
        attributes = dict(name="Line " + node[1:], node=node, family=family)
        if family == "anchor":
            attributes["restraints"] = ["UX", "UY", "UZ", "RX", "RY", "RZ"]
        if family == "linear_spring":
            attributes.update(restraints=["RX"], rotational_stiffness=amount(800, "N*m/rad"))
        if family == "variable_spring_hanger":
            attributes["stiffness_axis"] = "UY"
        if support == "s11":
            attributes.update(restraints=[], hanger_type=family, spring_stiffness=amount(14200, "N/m"),
                              installed_load=amount(250, "N"), cold_load=amount(220, "N"), hot_load=amount(190, "N"),
                              travel=amount(.25, "m"), source_reference="Example spring")
        rows.append(entered("support", support, attributes))
    for case in TIP:
        rows.append(entered("case", case, dict(category="Invented drawing check", loads=[], pressure_regions=[])))
    for support, behaviour in [("s11", "locked"), ("s13", "left_out")]:
        rows.append(entered("support_choice", support + "-east", dict(case="east", support=support, behaviour=behaviour)))
    for name, (method, _, _) in MODES.items():
        rows.append(entered("combination", name, dict(method=method)))
        terms = (("sum", -.5), ("abs", 1.25)) if name == "nested" else (("east", 2), ("west", -1))
        for case, factor in terms:
            rows.append(entered("term", name + "-" + case,
                                dict(combination=name, operand=case, factor=amount(factor, "1"))))
    rows.append(entered("envelope", "peak", dict(operands=list(TIP))))
    # Why: The vertical +Y reaction must clear its own hanging symbol, even when selected.
    return dict(schema_version="1.0.0", project=entered("project", "study", {"up":"+Y"}), records=rows)


def readings():
    """Use different controlling cases for the different axes at the tip."""
    def component(case, place, key, value, sources=()):
        reaction = key in AXES
        kind = REACTION if reaction else "global_nodal_displacement_" + key
        unit = ("N" if key.startswith("F") else "N*m") if reaction else "mm"
        if case in TIP:
            reference = "load_case"
            basis = "recovered_from_assembled_support_law" if reaction else "solved_from_global_linear_system"
            sign = SUPPORT_SIGN if reaction else f"positive value follows the global cartesian {key.upper()} axis displacement of the node"
        elif case in MODES:
            reference = "combination"
            _, basis, sign = MODES[case]
        else:
            reference, basis, sign = "envelope", "explicit_user_range_envelope", "signed component with the largest absolute value"
        row = dict(id=f"{case}/{place}/{key}", entity_ref=place, kind=kind, unit=unit, value=value,
                   basis_ref=dict(ref_type=reference, ref_id=case),
                   metadata=dict(component=key if reaction else "nodal_displacement_" + key, coordinate_system="global",
                                 location="node", basis=basis, sign_convention=sign))
        if sources:
            row["source_result_refs"] = [f"{source}/{place}/{key}" for source in sources]
        return row

    def series(place, key, east, west):
        yield component("east", place, key, east)
        yield component("west", place, key, west)
        yield component("sum", place, key, 2*east - west, TIP)
        yield component("abs", place, key, 2*abs(east) + abs(west), TIP)
        yield component("rss", place, key, hypot(2*east, west), TIP)
        # Why: At n15 the Y operands are -7 and +7 mm. Swapping them leaves the SRSS unchanged.
        yield component("nested", place, key, hypot(-.5*(2*east-west), 1.25*(2*abs(east)+abs(west))), ["sum", "abs"])
        source = "east" if abs(east) >= abs(west) else "west"
        yield component("peak", place, key, east if source == "east" else west, [source])

    for node in NODES:
        for i, key in enumerate("xyz"):
            yield from series(node, key, *(vector[i] if node == "n15" else 0 for vector in TIP.values()))
    for support, (_, _, values) in SUPPORTS.items():
        if values is None:
            continue
        for index, (axis, value) in enumerate(zip(AXES, values, strict=True)):
            if support == "s10":
                yield from series(support, axis, value, (-19, 7, -13, -2, 37, 4)[index])
            else:
                yield component("east", support, axis, value)


def install(product, after):
    """Only the drawing trial's temporary native-smoke export accepts this fixed sample."""
    app = product / "app"
    document = json.dumps(model(), sort_keys=True, separators=(",", ":")).encode()
    sample = dict(state=sha256(document).hexdigest(), rows=list(readings()))
    (app / "view-model.json").write_bytes(document)
    (app / "view-table.json").write_text(json.dumps(sample))
    after(app / "src/session/supplied.rs", "impl<D: super::Document + super::Serialize> Session<'_, D> {", """
    pub(crate) fn supply_drawing(&self) -> Result<String, String> {
        let data = include_str!("../../view-table.json");
        self.install_sample(data, data.len())
    }""")
    smoke = app / "src/native_smoke.rs"
    after(smoke, 'match plan.get("supplied") {', """
        None if plan["inspection"] == "overlays" =>
            crate::Model::open(include_str!("../view-model.json")).map_err(|errors| format!("{errors:?}")),""")
    after(smoke, "pub fn native_smoke_supplied(session: tauri::State<'_, crate::Desktop>) -> Result<String, String> {", """
    let trial = native_smoke_plan()?;
    if trial.get("supplied").is_none() && trial["inspection"] == "overlays" {
        return session.supply_drawing();
    }""")
    after(product / "window/shell/src/Window.tsx", "  const navigation = useModelSelection(session, snapshot);", """
  useLayoutEffect(() => {
    Reflect.set(window, "selectionTrial", {select: navigation.pick, selected: navigation.selected});
  }, [navigation.pick, navigation.selected]);""")
    after(product / "window/view3d/src/display.ts",
          "this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);", """
        const points: number[][]=[];
        resource.scene.getObjectByName("viewport-selected-authored-primitives")?.traverseVisible(object=>{
          if (!(object instanceof THREE.Points) || !object.material.visible || !object.material.colorWrite) return;
          const {start,count}=object.geometry.drawRange;
          const positions=object.geometry.getAttribute("position");
          for (let i=start;i<Math.min(start+count,positions.count);i++) {
            points.push(new THREE.Vector3().fromBufferAttribute(positions,i).applyMatrix4(object.matrixWorld).toArray());
          }
        });
        Object.assign(resource.renderer.domElement, {
          selectionPoints:points,
          drawnKeys:this.binding.current(resource.contextSnapshot.generation, this.generation, sequence)?.orderedKeys
        });
        if (Reflect.get(window, "samplePixels")) {
          const gl = resource.renderer.getContext();
          const pixels = new Uint8Array(gl.drawingBufferWidth * gl.drawingBufferHeight * 4);
          gl.readPixels(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
          Object.assign(resource.renderer.domElement, {sampleImage:{sequence,pixels}});
        }""")
