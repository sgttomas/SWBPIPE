"""Observe the drawing across real session edits from another caller."""
from base64 import b64decode
from copy import deepcopy
import json
import struct

from .view_drawing import entered, shape
from .view_readings import colour, require
from .view_supports import position


FITTINGS = ("bend", "tee", "branch", "olet", "reducer", "valve", "flange", "expansion_joint",
            "rigid", "instrument", "cap", "unclassified")
SUPPORTS = ("anchor", "guide", "line_stop", "rest", "gap", "friction", "linear_spring",
            "variable_spring_hanger", "spring_hanger", "constant_effort_support", "snubber", "undefined")
EDITS = ("length", "load", "stiffness", "label")


def q(value, unit):
    return dict(value=value, unit=unit)


def location(x, y):
    return {"x": q(x, "m"), "y": q(y, "m"), "z": q(0, "m")}


def symbols():
    rows = []
    # Why: The project uses +Z for up. Lay out the catalogue in its front plane.
    def front(x, z):
        return {"x": q(x, "m"), "y": q(0, "m"), "z": q(z, "m")}

    for index, kind in enumerate((*FITTINGS, "valve", "pipe")):
        x, y = 1.5 * (index % 7), 3 - index // 7
        start, end = f"a{index}", f"b{index}"
        rows.append(entered("node", start, front(x, y)))
        rows.append(entered("node", end, front(x + 1, y)))
        values = dict(from_node=start, to_node=end)
        if kind == "expansion_joint":
            rows.append(entered("pipe", "replaced", values))
            values["replaces_span"] = "replaced"
        rows.append(entered(kind, f"part{index}", values))
    for index, kind in enumerate((*SUPPORTS, "guide")):
        node = f"n{index}"
        rows.append(entered("node", node, front(1.5 * (index % 7) + .5, 1 - index // 7)))
        rows.append(entered("support", f"seat{index}", dict(node=node, family=kind)))
    return dict(schema_version="1.0.0", project=entered("project", "study", {"up": "+Z"}), records=rows)


def spring(product):
    model = json.loads((product / "app/tests/fixtures/supplied-model.json").read_bytes())
    rows = model["records"]
    rows.append(entered("support", "spring", dict(
        family="variable_spring_hanger", node="b", restraints=[], hanger_type="variable_spring_hanger",
        stiffness_axis="UZ", spring_stiffness=q(14200, "N/m"), installed_load=q(250, "N"),
        cold_load=q(220, "N"), hot_load=q(190, "N"), travel=q(.25, "m"), source_reference="Example spring")))
    rows.append(entered("support_choice", "engaged", dict(
        case="tip-load", support="spring", behaviour="as_designed")))
    return model


def changes(product):
    def declared(path):
        return json.loads((product / path).read_bytes())["name"]

    move_node = declared("crates/operations/declarations/set_field.json")
    load = declared("crates/operations/declarations/update_load.json")
    support = declared("crates/operations/declarations/update_support.json")
    label = declared("crates/operations/declarations/rename_node.json")
    create = declared("crates/operations/declarations/create_node.json")
    attach = declared("crates/operations/declarations/connect_pipe_run.json")
    move = [move_node, dict(record="node", target="b", values={"x": q(2.25, "m")})]
    connect = dict(from_node="b", to_node="c", section="section", material="material",
                   local_y_x=q(0, "1"), local_y_y=q(1, "1"), local_y_z=q(0, "1"))
    return {
        "length": [move],
        "load": [[load, dict(target="pull", values={"force_y": q(825, "N")})]],
        "stiffness": [[support, dict(record="support", target="spring",
                                     values={"spring_stiffness": q(24000, "N/m")})]],
        "label": [[label, dict(target="b", values={"name": "East tip"})]],
        "symbols": [[support, dict(record="support", target="seat1",
                                   values=dict(family="line_stop", restraints=["UX"]))]],
        "extension": [move, ["apply_changes", dict(changes=[
            dict(id="end", operation=create, arguments=dict(target="c", position=0, values=location(3, 1))),
            dict(id="attach", operation=attach, arguments=dict(target="next", position=1, values=connect)),
        ])]],
    }


def install(product, after):
    """Give the temporary native caller only the fixed edits for these drawings."""
    app = product / "app"
    schema = json.loads((product / "crates/model-records/schemas/records.json").read_bytes())
    fittings = {name for name, row in schema["records"].items() if "element" in row["groups"]} - {"pipe"}
    require(fittings == set(FITTINGS) and set(schema["types"]["family"]["of"]) == set(SUPPORTS), "symbol inventory")
    for name, data in (("symbols", symbols()), ("spring", spring(product)), ("edits", changes(product))):
        (app / f"drawing-{name}.json").write_text(json.dumps(data))
    smoke = app / "src/native_smoke.rs"
    after(smoke, 'match plan.get("supplied") {', """
        None if plan["inspection"] == "symbols" =>
            crate::Model::open(include_str!("../drawing-symbols.json")).map_err(|errors| format!("{errors:?}")),
        None if matches!(plan["inspection"].as_str(), Some("length"|"load"|"stiffness"|"label"|"extension")) =>
            crate::Model::open(include_str!("../drawing-spring.json")).map_err(|errors| format!("{errors:?}")),""")
    after(smoke, "pub fn native_smoke_supplied(session: tauri::State<'_, crate::Desktop>) -> Result<String, String> {", """
    let plan = native_smoke_plan()?;
    if let Some(action) = plan["inspection"].as_str().filter(|name| *name != "overlays") {
        let edits: Value = serde_json::from_str(include_str!("../drawing-edits.json")).unwrap();
        let client = session.begin("external", "drawing-change")?;
        let mut receipts = Vec::new();
        for (i, edit) in edits[action].as_array().ok_or("Unknown drawing edit")?.iter().enumerate() {
            let packet = serde_json::json!({
                "id":format!("change{i}"), "request":"drawing-change",
                "arguments":edit[1], "expected":{"model":1+i}
            });
            receipts.push(client.call(edit[0].as_str().unwrap(), &packet.to_string())?);
        }
        client.end("completed")?;
        return Ok(serde_json::to_string(&receipts).unwrap());
    }""")
    after(product / "window/view3d/src/display.ts",
          "this.binding.afterFrame(resource.contextSnapshot.generation,this.generation,sequence);", """
        if (Reflect.get(window,"observeRevision")) {
          const canvas = resource.renderer.domElement;
          const shapes = new Map<string,ArrayLike<number>>();
          resource.modelLayer.traverseVisible(mesh=>{
            if (mesh instanceof THREE.InstancedMesh && mesh.name.startsWith("symbol-")) {
              shapes.set(mesh.name,mesh.geometry.getAttribute("position").array);
            }
          });
          Object.assign(canvas,{revisionFrame:{sequence,shapes,image:Reflect.get(canvas,"drawingImage")}});
        }""")


def picture(folder, name, data, scene):
    require(data.startswith("data:image/png;base64,"), name + " missing image")
    png = b64decode(data.split(",", 1)[1], validate=True)
    require(png[:8] == b"\x89PNG\r\n\x1a\n" and struct.unpack(">II", png[16:24]) ==
            (scene["width"],scene["height"]), name + " wrong image size")
    (folder / (name + ".png")).write_bytes(png)


def submitted(sample, revision):
    scene = sample["scene"]
    view = sample["view"]
    require(scene["sequence"] == sample["sequence"] and scene["calls"] > 0, "wrong rendered frame")
    require(min(scene["width"], scene["height"]) > 2, "unrestored drawing size")
    require(view["revision"] == view["geometry"]["revision"] == scene["revision"] == revision, "old frame")
    shape(scene, view, fittings=FITTINGS)


def catalogue(before, after):
    expected = {"symbol-" + name for name in FITTINGS + SUPPORTS}
    require(set(before["positions"]) == expected, "missing symbol geometry")
    meshes = [b64decode(value, validate=True) for value in before["positions"].values()]
    require(all(meshes) and len(set(meshes)) == len(expected), "indistinguishable symbols")
    require(before["positions"] == after["positions"], "changed symbol definitions")
    for frame, kind in ((before, "guide"), (after, "line_stop")):
        roles = {tuple(json.loads(m["key"])): m["name"] for m in frame["scene"]["meshes"]}
        require(roles.get(("support", "seat1")) == "symbol-" + kind, "unchanged guide symbol")
        require(roles.get(("support", "seat12")) == "symbol-guide", "second guide changed")
        for key in ("part5", "part12"):
            require(roles.get(("component", key)) == "symbol-valve", "valve identity")
        require(("pipe", "part13") in roles and ("pipe", "replaced") not in roles, "straight pipe control")


def check_edit(report, name, original):
    before, after = report["before"], report["after"]
    final = 3 if name == "extension" else 2
    submitted(before, 1)
    submitted(after, final)
    require(before["sequence"] < after["sequence"], "reused drawing")
    require(before["view"]["document"] == original and not before["history"]["steps"], "wrong opening model")
    require(before["view"]["state"] != after["view"]["state"], "no change to the model")
    changesets = report["receipts"]
    require([r["model"] for r in changesets] == list(range(2, final + 1)), "missing edit revision")
    history = after["history"]
    require(history["model"] == final and len(history["steps"]) == final-1, "missing history")
    require(all(s["author"] == "assistant" and s["scope"]["session"] == "external" and
                s["applied"] and s["request"] == "drawing-change" for s in history["steps"]), "wrong caller")
    expected = deepcopy(original)
    source = dict(author="assistant", pending=True, origin=dict(kind="entered_by_assistant"))
    target, values = {
        "symbols": ("seat1", {"family":"line_stop", "restraints":["UX"]}),
        "length": ("b", {"x":q(2.25, "m")}), "extension": ("b", {"x":q(2.25, "m")}),
        "label": ("b", {"name":"East tip"}), "load": ("pull", {"force_y":q(825, "N")}),
        "stiffness": ("spring", {"spring_stiffness":q(24000, "N/m")}),
    }[name]
    record, = [r for r in expected["records"] if r["id"] == target]
    for key, value in values.items():
        record["fields"][key] = {"entered":{"source":source,"value":value}}
    if name == "extension":
        rows = [entered("node", "c", location(3, 1)),
                entered("pipe", "next", dict(from_node="b", to_node="c", material="material", section="section",
                                             local_y_x=q(0, "1"),local_y_y=q(1, "1"),local_y_z=q(0, "1")))]
        for row in rows:
            row["source"] = source
            for cell in row["fields"].values():
                cell["entered"]["source"] = source
        expected["records"][:0] = rows
        frame = after["scene"]
        members = {json.loads(m["key"])[1]:position(frame,m) for m in frame["meshes"] if m["role"] == "pipe"}
        require(members == {"span":[1.125,0,0], "next":[2.625,.5,0]}, "missed the native extension")
    require(after["view"]["document"] == expected, "unexpected change for " + name)


def withdrawn(report, palette):
    before, after = report["before"], report["after"]
    solve = report["steps"][0]["solve"]["native"]
    require(solve["revision"] == solve["solved"] == 1 and solve["phase"] == "completed" and solve["current"],
            "no current solve before the edit")
    require(len(before["legend"]) == 1 and "Current revision" in before["legend"][0].splitlines() and
            "Support on pipe · global axes" in before["legend"][0], "missing current legend")
    require(before["colour"] == ["Nodal displacement Y · load_case:tip-load"], "wrong colour key")
    colour(before["scene"], palette)
    drawn = [m for m in before["scene"]["meshes"] if m["layer"] == "result"]
    shafts = {(m["name"], json.loads(m["key"])[1]) for m in drawn if m["name"].endswith("-shaft")}
    require(shafts == {("viewport-reaction-force-shaft","fixed"), ("viewport-reaction-moment-shaft","fixed"),
                       ("viewport-reaction-force-shaft","spring")}, "missing reactions before edit")
    displaced = {json.loads(m["key"])[1]:position(before["scene"],m) for m in drawn
                 if m["role"]=="deformedShape" and json.loads(m["key"])[0]=="node"}
    require(displaced.keys()=={"a","b"} and displaced["a"]==[0,0,0] and
            displaced["b"][1]>0 and displaced["b"][2]<0, "missing displaced shape")
    require(not after["legend"] and not after["colour"], "stale drawing key")
    meshes = after["scene"]["meshes"]
    require(all(m["layer"] != "result" for m in meshes), "stale overlay")
    require(not after["scene"]["leaders"], "stale support attachment")
    require(len({m["colour"] for m in meshes if m["role"] == "node"}) == 1, "stale colour")
    require(before["image"] != after["image"], "unchanged drawing after the edit")


def check_revisions(work):
    product = work / "product"
    palette = json.loads((product / "window/shell/src/design/tokens.json").read_bytes())["color"]
    jobs = set()
    for name in ("symbols", "extension", *EDITS):
        report = json.loads((work / f"revision-{name}.json").read_bytes())

        def verify(value):
            check_edit(value, name, symbols() if name == "symbols" else spring(product))
            if name == "symbols":
                catalogue(value["before"],value["after"])
            if name in EDITS:
                withdrawn(value,palette)

        def reject(change):
            trial = deepcopy(report)
            change(trial)
            try:
                verify(trial)
            except ValueError:
                return
            raise ValueError("Missed an altered drawing for " + name)

        verify(report)
        for key in ("before", "after"):
            sample = report[key]
            picture(work, name + "-" + key, sample["image"], sample["scene"])
        reject(lambda t: t["after"]["scene"].update(width=2,height=2))
        reject(lambda t: t["after"]["scene"].update(revision=1))
        if name == "symbols":
            def duplicate(t):
                shapes = t["before"]["positions"]
                shapes["symbol-guide"] = shapes["symbol-line_stop"]
            reject(duplicate)
        if name == "extension":
            reject(lambda t: t["after"]["scene"]["meshes"].remove(next(
                m for m in t["after"]["scene"]["meshes"] if json.loads(m["key"]) == ["pipe","next"])))
        if name in EDITS:
            jobs.add(report["steps"][0]["solve"]["native"]["id"])
            reject(lambda t: t["after"].update(legend=t["before"]["legend"]))
            reject(lambda t: t["after"]["scene"]["meshes"].extend(
                m for m in t["before"]["scene"]["meshes"] if m["layer"]=="result"))
            reject(lambda t: t["after"]["scene"].update(leaders=[[0,0,0],[0,1,0]]))
            reject(lambda t: next(m for m in t["after"]["scene"]["meshes"] if m["role"]=="node").update(colour=-1))
    require(len(jobs)==len(EDITS), "a spring solve was reused")
    print("Checked all 24 symbol kinds, a guide changed in place, two successive native edits and four fresh spring solves")
    return len(EDITS) + 2


def review_images(work):
    """Keep images of the measured frames in the disposable export for independent examination."""
    def save(name, entry):
        frame = entry["scene"]
        require(entry["sequence"] == frame["sequence"] and min(frame["width"],frame["height"]) > 2,
                "missing or stale frame for " + name)
        picture(work, name, entry["image"], frame)

    spans = json.loads((work / "five-spans.json").read_bytes())
    steps = {row["id"]:row for row in spans["steps"]}
    for tag in ("first", "other", "again"):
        save(tag+"-submitted-reactions", steps[tag+"-submitted-reactions"])
        for axis in "XYZ":
            name = f"{tag}-{axis}-case-frame"
            save(name, steps[name])
    for quantity in ("rotation", "force", "moment", "stress"):
        name = f"out-peak-{quantity}-place-frame"
        save(name, steps[name])
    save("back-peak-moment-place-frame", steps["back-peak-moment-place-frame"])
    overlays = json.loads((work / "overlay.json").read_bytes())
    for support in ("s10","s11","s12","s13","s14","s15"):
        save(support, overlays["supports"][support])
    reactions = json.loads((work / "reactions.json").read_bytes())
    frames = {row["id"]:row for row in reactions["steps"]}
    for case in ("out", "back"):
        for support in ("clamp", "hold", "slide"):
            name = case + "-" + support + "-reaction-frame"
            save(name, frames[name])
    for basis in ("load_case:east","load_case:west","combination:sum","combination:abs","combination:rss","envelope:peak"):
        save(basis.replace(":","-"), overlays["groups"][basis])
    for index in range(2):
        save(f"earlier-{index+1}", overlays["changes"][index]["snapshot"])
