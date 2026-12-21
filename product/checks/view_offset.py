"""Check each side of a layout edit against coordinates entered through the other side."""
from copy import deepcopy
import json
import math

from .view_drawing import fields, number, shape
from .view_readings import require


def check_frame(step, points, revision):
    view = step["snapshot"]["view"]
    history = step["snapshot"]["history"]
    require(view["revision"] == history["model"] == revision, "revision tracking")
    records = {r["id"]: r for r in view["document"]["records"]}
    actual = {k: [number(row, axis) for axis in "xyz"] for k, row in records.items() if row["kind"] == "node"}
    require(actual == points, "unexpected node move")
    shape(step["scene"], view)
    rows = step["rows"]
    require(len(rows) == len(points) - 1, "missing layout row")
    start = "origin"
    for index, cells in enumerate(rows, 1):
        end = f"n{index}"
        pipe = f"p{index}"
        require(cells[:4] == [pipe, "Straight pipe", start, end], "wrong row or endpoints")
        member = records[pipe]
        require(member["kind"] == "pipe" and [
            member["fields"][key]["entered"]["value"] for key in ("from_node", "to_node")
        ] == [start, end], "unexpected pipe connection")
        delta = [to - origin for origin, to in zip(points[start], points[end], strict=True)]
        require([float(field) for field in cells[5:8]] == delta, "incorrect visible offset")
        start = end
    elapsed = step["elapsed"]
    require(type(elapsed) in (int, float) and math.isfinite(elapsed) and elapsed >= 0, "missing update time")


def verify(document, report):
    steps = document["steps"]
    actual = report["steps"]
    require([s["id"] for s in actual] == [s["id"] for s in steps], "wrong update sequence")
    by_id = {step["id"]: step for step in actual}
    inputs = {step["id"]: step for step in steps}
    require(inputs["offset-inspect"]["click"] == "Inspect p2" and
            inputs["offset-apply"]["click"] == "Apply offset", "second offset not edited")
    points = {"origin": [0, 0, 0]}
    revision = 2
    times = {}

    def check(key, expected):
        nonlocal revision
        revision += 1
        check_frame(by_id[key], expected, revision)
        times[key] = by_id[key]["elapsed"]
        return by_id[key]["snapshot"]

    for index in range(1, 7):
        tag = f"offset-pipe-{index}"
        given = fields(steps, tag)
        start = "origin" if index == 1 else f"n{index-1}"
        require(given["element_id"] == f"p{index}" and given["end_id"] == f"n{index}" and
                given["start_node"] == start and given["end_unit"] == "m", "wrong drawn member")
        points[given["end_id"]] = [float(given["end_" + axis]) for axis in "xyz"]
        before = check(tag + "-commit", points)
        if index != 4:
            continue
        require(points == {"origin": [0, 0, 0], "n1": [2, 0, 0], "n2": [2, 3, 0],
                           "n3": [2, 3, 4], "n4": [5, 3, 4]}, "run must change direction")
        require(inputs["offset-unit"]["select"] == {"label": "Offset unit", "text": "mm"} and
                inputs["offset-y"]["enter"] == {"label": "Offset Y", "text": "-1500"}, "wrong replacement offset")
        original = deepcopy(points)
        replacement = float(inputs["offset-y"]["enter"]["text"]) / 1000
        shift = points["n1"][1] + replacement - points["n2"][1]
        moved = ["n2", "n3", "n4"]
        for key in moved:
            points[key][1] += shift
        after = check("offset-apply", points)
        prior = before["history"]["steps"]
        edits = after["history"]["steps"]
        require(edits[:-1] == prior and edits[-1]["applied"] and edits[-1]["author"] == "person" and
                edits[-1]["request"] == "window" and
                sorted(row["target"] for row in edits[-1]["changes"]) == moved, "offset is not one person edit")
        expected = deepcopy(before["view"]["document"])
        for row in expected["records"]:
            if row["id"] in moved:
                row["fields"]["y"]["entered"]["value"] = {"value": points[row["id"]][1], "unit": "m"}
        require(after["view"]["document"] == expected, "offset modified other fields")
        undo = check("offset-undo", original)
        require(undo["view"]["document"] == before["view"]["document"], "undo did not restore the run")
        redo = check("offset-redo", points)
        require(redo["view"]["document"] == expected, "redo did not restore the new offset")
    return times


def check_offsets(work):
    steps = json.loads((work / "product/checks/real-window/steps/DEL-10-03/offset.json").read_bytes())
    report = json.loads((work / "offset.json").read_bytes())
    times = verify(steps, report)
    print("Elapsed milliseconds from action to observation", times)
    for fault in ("old point", "duplicate point", "wrong row", "wrong kind", "second edit", "time", "partial undo"):
        changed = deepcopy(report)
        by_id = {step["id"]: step for step in changed["steps"]}
        edit = by_id["offset-apply"]
        meshes = edit["scene"]["meshes"]
        tip, = (item for item in meshes if json.loads(item["key"]) == ["node", "n4"])
        if fault == "old point":
            tip["matrix"][13] = 3 - edit["scene"]["origin"]["y"]
        elif fault == "duplicate point":
            meshes.append(deepcopy(tip))
        elif fault == "wrong row":
            by_id["offset-pipe-6-commit"]["rows"][-1][6] = "-4"
        elif fault == "wrong kind":
            by_id["offset-pipe-3-commit"]["rows"][2][1] = "Tee"
        elif fault == "second edit":
            edits = edit["snapshot"]["history"]["steps"]
            edits.append(edits[-1])
        elif fault == "time":
            edit["elapsed"] = -1
        else:
            by_id["offset-undo"]["snapshot"]["view"]["document"] = edit["snapshot"]["view"]["document"]
        try:
            verify(steps, changed)
        except ValueError:
            continue
        raise ValueError("missed offset fault " + fault)
    return len(steps["steps"])
