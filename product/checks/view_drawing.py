"""Compare the product's direct drawing edits to the inputs in the real-window steps."""
from copy import deepcopy
import json
import math
import re
import struct

from .view_readings import require


RUN = ("pipe", "bend", "tee", "branch", "reducer", "valve", "flange", "expansion_joint", "rigid",
       "pipe", "pipe", "pipe", "pipe")
SUPPORT = ("anchor", "guide", "line_stop", "rest", "gap", "friction", "linear_spring",
           "variable_spring_hanger", "constant_effort_support", "snubber")
SOURCE = {"author":"person", "pending":False, "origin":{"kind":"entered"}}
NAMES = {"start_id", "end_id", "element_id", "support_id", "start_node", "end_node",
         "kind", "start_unit", "end_unit", "start_x", "start_y", "start_z", "end_x", "end_y", "end_z"}


def entered(kind, identifier, values):
    fields = {key: {"entered":{"source":SOURCE, "value":value}} for key,value in values.items()}
    return dict(kind=kind,id=identifier,source=SOURCE,fields=fields)


def fields(steps, tag):
    values = {}
    for step in steps:
        if not step["id"].startswith(tag + "-"):
            continue
        action = step.get("select",step.get("enter"))
        if not action:
            continue
        label = action["label"].removeprefix("Draw ").lower().replace(" ","_")
        require(label not in values, "repeated drawing field " + label)
        values[label] = action["text"]
    return values


def inputs(steps,tag,kind):
    data = fields(steps,tag)
    require(data.get("kind","Pipe").lower().replace(" ","_")==kind, "wrong drawing tool " + tag)
    values = {}
    for name,text in data.items():
        if name in NAMES:
            continue
        if name == "local_y":
            for axis,value in zip("xyz",text.split(),strict=True):
                values["local_y_"+axis] = dict(value=float(value),unit="1")
        elif name == "restraints":
            values[name] = [] if text == "-" else text.split()
        elif name in ("use_pipe_section", "includes_pressure_dependent_tangent"):
            values[name] = json.loads(text)
        elif name == "replaced_span_id":
            values["replaces_span"] = text
        elif re.fullmatch(r"[+-]?[0-9]+(?:\.[0-9]+)? [^ ]+",text):
            magnitude,unit = text.split()
            values[name] = dict(value=float(magnitude),unit=unit)
        else:
            values[name] = text
    if tag.startswith("support-"):
        require(data["support_id"]==tag, "support ID")
        values.update(family=kind,node=data["start_node"])
        return [entered("support",tag,values)]
    require(data["element_id"]==tag, "element ID")
    added = []
    if tag == "run-1":
        require(any(s.get("click")=="Select node origin in drawing" for s in steps), "no existing start picked")
        data["start_node"]="origin"
    for end,field in [("start","from_node"),("end","to_node")]:
        if end+"_node" in data:
            values[field] = data[end+"_node"]
        else:
            node = data[end+"_id"]
            point = {axis:dict(value=float(data[end+"_"+axis]),unit=data[end+"_unit"]) for axis in "xyz"}
            added.append(entered("node",node,point))
            values[field]=node
    if kind == "expansion_joint":
        span = {name:values[name] for name in ("from_node","to_node","material","section","local_y_x","local_y_y","local_y_z")}
        added.append(entered("pipe", values["replaces_span"],span))
    added.append(entered(kind,tag,values))
    return added


def number(row,key):
    q = row["fields"][key]["entered"]["value"]
    return q["value"] * {"m":1., "mm":.001}[q["unit"]]


def single(value):
    return struct.unpack(">f",struct.pack(">f",value))[0]


def shape(scene,view,*,fittings=RUN,focus=None):
    require(scene["revision"]==view["revision"], "stale drawing")
    records = view["document"]["records"]
    positions = {r["id"]:[number(r,a) for a in "xyz"] for r in records if r["kind"]=="node"}
    projected = {p["id"]:p["metres"] for p in view["geometry"]["points"]}
    require(projected == positions, "wrong native coordinates")
    symbols = {}
    points = {}
    for mesh in scene["meshes"]:
        if mesh["layer"]!="model":
            continue
        kind, identifier = json.loads(mesh["key"])
        if kind=="node":
            target=points
        elif mesh["name"].startswith("symbol-"):
            target=symbols
        else:
            continue
        require(identifier not in target,"duplicate "+identifier)
        target[identifier]=mesh
    require(positions.keys()==points.keys(),"wrong node population")
    origin = [scene["origin"][axis] for axis in "xyz"]
    def local(node):
        return [v-o for v,o in zip(positions[node],origin,strict=True)]
    for key,mesh in points.items():
        require(mesh["matrix"][12:15]==list(map(single,local(key))),"wrong drawn position "+key)
    drawn = set()
    for row in records:
        kind, key = row["kind"], row["id"]
        def value(field):
            return row["fields"][field]["entered"]["value"]
        if kind=="support":
            at=local(value("node"))
            symbol=value("family")
            if focus is not None and key != focus:
                symbol += "-dimmed"
        elif kind in fittings and kind!="pipe":
            start,end=local(value("from_node")),local(value("to_node"))
            at=[a/2+b/2 for a,b in zip(start,end,strict=True)]
            symbol=kind
        else:
            continue
        require(key in symbols and symbols[key]["name"]=="symbol-"+symbol,"wrong symbol "+key)
        require(symbols[key]["matrix"][12:15]==list(map(single,at)),"misplaced "+key)
        drawn.add(key)
    require(symbols.keys()==drawn,"unexpected symbol")


def existing_run(view):
    rows = {row["id"]:row for row in view["document"]["records"]}
    for key,kind in (("upstream","node"),("origin","node"),("feed","pipe"),("Alloy","material"),
                     ("Heavy","section"),("duty","condition"),("feed-duty","operating_values")):
        require(rows.get(key,{}).get("kind")==kind, "missing existing "+key)
    require([number(rows["upstream"],axis) for axis in "xyz"]==[-3,0,0], "existing start")
    require([number(rows["origin"],axis) for axis in "xyz"]==[0,0,0], "existing end")
    for key,wanted in (
        ("feed",dict(from_node="upstream",to_node="origin",material="Alloy",section="Heavy")),
        ("feed-duty",dict(element="feed",condition="duty",temperature=dict(value=180,unit="degC"),
                          pressure=dict(value=2,unit="bar"))),
    ):
        for name,value in wanted.items():
            field = rows[key]["fields"].get(name,{})
            require(field.get("entered",{}).get("value")==value, "wrong existing "+key+"."+name)


def straight_offsets(steps):
    first = fields(steps,"run-10")
    require(first.get("start_id")=="fresh" and first.get("end_id")=="n10" and
            first.get("end_unit")=="m", "missing fresh run")
    point = [float(first["end_"+axis]) for axis in "xyz"]
    for i,delta in enumerate(([2,0,0],[0,-3,0],[0,0,4]),11):
        entry = fields(steps, f"run-{i}")
        require(entry.get("start_node")==f"n{i-1}" and entry.get("end_id")==f"n{i}" and
                entry.get("end_unit")=="m", f"missing straight span {i}")
        point = [a+b for a,b in zip(point,delta,strict=True)]
        require([float(entry["end_"+axis]) for axis in "xyz"]==point, f"wrong drawn direction {i}")


def compare_document(view,before,changes):
    expected = {**before,"records":[*before["records"],*changes]}
    for actual,wanted in zip(view["document"]["records"],expected["records"]):
        require(actual["id"]==wanted["id"], "unexpected record at "+wanted["id"])
        for name in sorted(actual["fields"].keys() | wanted["fields"].keys()):
            require(actual["fields"].get(name)==wanted["fields"].get(name),
                    "unexpected change to "+wanted["id"]+"."+name)
    require(view["document"]==expected, "unexpected native change " + changes[-1]["id"])


def verify_drawing(document,report):
    steps = document["steps"]
    require([s["id"] for s in report["steps"]]==[s["id"] for s in steps], "wrong drawing sequence")
    actual = {s["id"]:s for s in report["steps"]}
    prior = actual["existing-start"]["snapshot"]
    require(prior["view"]["revision"]==2 and len(prior["history"]["steps"])==1,"wrong starting history")
    existing_run(prior["view"])
    shape(actual["existing-start"]["scene"],prior["view"])
    straight_offsets(steps)
    kinds = [(f"run-{i}",kind) for i,kind in enumerate(RUN,1)]
    kinds.extend((f"support-{i}",kind) for i,kind in enumerate(SUPPORT,1))
    for i,(tag,kind) in enumerate(kinds):
        changes = inputs(steps,tag,kind)
        if tag.startswith("support-"):
            node = changes[-1]["fields"]["node"]["entered"]["value"]
            require(node=="n"+tag.removeprefix("support-"), "wrong drawn node for "+tag)
        before = prior["view"]["document"]
        require(len(changes)==(3 if tag in ("run-8","run-10") else 2 if tag.startswith("run-") else 1),
                "a drawn end was copied or lost at "+tag)
        for j,suffix in enumerate(("-commit","-undo","-redo"),1):
            step = actual[tag+suffix]
            snap = step["snapshot"]
            view = snap["view"]
            require(view["revision"]==2+3*i+j and snap["history"]["model"]==view["revision"],"wrong revision "+tag)
            log = snap["history"]["steps"]
            require(len(log)==i+2 and log[-1]["author"]=="person" and log[-1]["request"]=="window", "batch "+tag)
            require([r["target"] for r in log[-1]["changes"]]==[r["id"]for r in changes],"wrong transaction "+tag)
            require(log[-1]["applied"]==(suffix!="-undo"),"wrong undo state "+tag)
            if suffix=="-undo":
                require(view["document"]==before,"one undo did not restore "+tag)
            else:
                compare_document(view,before,changes)
            shape(step["scene"],view)
            require(math.isfinite(step["elapsed"]) and step["elapsed"]>=0,"invalid display time")
            prior=snap
    return len(steps)


def check_drawing(work):
    path = work / "product/checks/real-window/steps/DEL-10-03/drawing.json"
    document = json.loads(path.read_bytes())
    report = json.loads((work / "drawing.json").read_bytes())
    count = verify_drawing(document,report)
    rows = {s["id"]:s for s in report["steps"]}
    for key,record,field in (("existing-start","feed-duty","temperature"),("run-1-commit","feed","section"),
                             ("run-1-commit","run-1","from_node"),("run-11-commit","n11","x"),
                             ("run-13-redo","run-13","imported_weight")):
        trial = deepcopy(rows[key])
        records = {r["id"]:r for r in trial["snapshot"]["view"]["document"]["records"]}
        changed = records[record]["fields"]
        if field=="x":
            changed["x"],changed["y"] = changed["y"],changed["x"]
        elif field=="imported_weight":
            changed[field] = entered("pipe",record,{field:dict(value=4,unit="kg/m")})["fields"][field]
        else:
            changed[field]["entered"]["value"] = {"section":"S","from_node":"upstream",
                                                 "temperature":dict(value=80,unit="degC")}[field]
        altered = [trial if step["id"]==key else step for step in report["steps"]]
        try:
            verify_drawing(document,{"steps":altered})
        except ValueError as error:
            require(record+"."+field in str(error), "drawing fault did not identify "+record+"."+field)
        else:
            raise ValueError("Accepted a changed drawing field "+record+"."+field)
    for defect in ("coordinate","silent material","symbol","wrong node","stale","missing step"):
        trial = deepcopy(rows["support-1-commit"])
        view = trial["snapshot"]["view"]
        support = view["document"]["records"][-1]
        if defect == "coordinate":
            view["geometry"]["points"][-1]["metres"][0]+=1
        elif defect == "silent material":
            view["document"]["records"][0]["fields"]["unrequested"]={"value":1}
        elif defect == "symbol":
            glyph, = [m for m in trial["scene"]["meshes"] if m["name"]=="symbol-anchor"]
            glyph["name"]="symbol-guide"
        elif defect == "wrong node":
            support["fields"]["node"]["entered"]["value"]="origin"
        elif defect == "stale":
            trial["scene"]["revision"]-=1
        else:
            trial["snapshot"]["history"]["steps"].pop()
        altered = [trial if item["id"]==trial["id"] else item for item in report["steps"]]
        try:
            verify_drawing(document,{"steps":altered})
        except ValueError:
            pass
        else:
            raise ValueError("Accepted "+defect)
    return count
