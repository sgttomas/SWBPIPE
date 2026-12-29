"""Compare the native reading, its source and the corresponding signed or unsigned drawing."""
from copy import deepcopy
from hashlib import sha256
import json
from math import dist

from .view_readings import binary, displayed, require
from .view_sample import AXES, NODES, REACTION, SUPPORTS, model, readings
from .view_supports import (
    PROFILES, SAMPLE_PIPES, directions, position, profile_context, selected, selection, support_states, visibility,
)


def native(report, events):
    opened, job = report["open"], report["job"]
    state = sha256(json.dumps(model(), sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    require(opened["revision"] == 1 and opened["document"] == model() and opened["state"] == state,
            "different opening model")
    identity = dict(solve=job["solve"], revision=1, state=state)
    status = job["report"]
    require(job["current"] and job["revision"] == 1 and status["job_id"] == identity["solve"] and
            status["state"] == "completed" and status["result_available"] and
            status["resource"]["worker_pid"] is None and not status["resource"]["received"], "not a supplied table")
    rows = list(readings())
    seen, previous = {}, set()
    for event in events:
        array = event["array"]
        require(array["identity"] == identity, "array from a different solve")
        kind = event["kind"]
        require(array["place"] == ("support" if kind == REACTION else "node"), "wrong array place")
        require(bool(array["entries"]), "empty sample array")
        basis = array["entries"][0]["row"]["basis_ref"]
        expected = [i for i, row in enumerate(rows) if row["kind"] == kind and row["basis_ref"] == basis]
        require([e["ordinal"] for e in array["entries"]] == expected, "wrong array positions")
        for entry, (ordinal, stored, converted) in zip(array["entries"], event["bits"], strict=True):
            row = entry["row"]
            require(row == rows[entry["ordinal"]] and ordinal == entry["ordinal"], "different native component")
            value = row["value"]
            unit = row["unit"]
            require(entry["si_unit"] == ("m" if unit == "mm" else unit), "wrong SI unit")
            if value is None:
                require(stored is converted is entry["si_value"] is entry["shown"] is entry["si_shown"] is None,
                        "unavailable value became a reading")
            else:
                si = value * .001 if unit == "mm" else value
                require(binary(stored) == value and binary(converted) == entry["si_value"] == si, "wrong native bits")
                require(entry["shown"] == f"{displayed(value)} {unit}" and
                        entry["si_shown"] == f"{displayed(si)} {entry['si_unit']}", "wrong native rounding")
            if not event["current"]:
                previous.add(row["id"])
            else:
                seen[row["id"]] = entry
    require(set(seen) == {r["id"] for r in rows}, "incomplete native arrays")
    require(previous == {r["id"] for r in rows if r["basis_ref"]["ref_id"] in ("east", "nested")}, "earlier arrays")
    return seen, identity


def definitions(case):
    signed = "Factors multiply signed components before addition."
    unsigned = "Unsigned components have no direction."
    roots = "Square root of the sum of squares (SRSS)"
    terms = ["2 × east", "-1 × west"]
    groups = {
        "sum": ["sum", "Linear combination", signed, *terms],
        "abs": ["abs", "Absolute sum", unsigned, *terms],
        "rss": ["rss", roots, unsigned, *terms],
        "peak": ["peak", "Envelope", "Different cases can govern each component.", "east", "west"],
    }
    if case == "nested":
        return [["nested", roots, unsigned, "-0.5 × sum", "1.25 × abs"], groups["sum"], groups["abs"]]
    return [groups[case]] if case in groups else []


def visible(sample, basis, support, entries, identity, *, earlier=False, focus=None):
    labels, legend = sample["labels"], sample["legend"]
    case = basis.split(":")[1]
    require(labels["Drawing results"] == ("Earlier revision" if earlier else "Current revision"), "currency")
    require(identity["state"] in legend and "Revision 1 · " + identity["solve"] in legend, "wrong displayed solve")
    require(basis in legend and "Support on pipe · global axes" in legend, "case, axes or body")
    ids = [f"{case}/n15/{axis}" for axis in "xyz"]
    if support != "s13":
        ids.extend(f"{case}/{support}/{key}" for key in AXES)
    expected = []
    for key in ids:
        entry = entries[key]
        row = entry["row"]
        metadata = row["metadata"]
        component = metadata["component"]
        label = "3D " + (component if component in AXES else "U" + component[-1].upper())
        require(labels[label] == (entry["shown"] or "Unavailable"), "different reading " + key)
        require(sample["si"][label] == (entry["si_shown"] or "Unavailable"), "different SI reading " + key)
        require(metadata["basis"] in legend and metadata["sign_convention"] in legend, "lost source " + key)
        expected.append([key, *row.get("source_result_refs", [])])
    require(sample["sources"] == expected, "source rows exchanged")
    require(labels["Colour peak at"] == "n15" and sample["peak"] == expected[1], "peak source")
    require(sample["definitions"] == definitions(case), "wrong definition for " + case)
    if case == "peak":
        require(legend.count("Reported envelope source") == len(ids) + 1, "unidentified envelope source")
    require(sample["scene"]["revision"] == identity["revision"] and sample["scene"]["calls"] > 0, "wrong solved geometry")
    if case in {"abs", "rss", "nested", "peak"}:
        require(" · signed component · " not in legend and "No simultaneous signed displacement" in legend,
                "invented simultaneous result")
        require(not any(m["layer"] == "result" for m in sample["scene"]["meshes"]), "invented arrows or shape")
        require(not sample["scene"]["leaders"], "invented support attachment")
        return
    shape = {json.loads(m["key"])[1]: position(sample["scene"], m) for m in sample["scene"]["meshes"]
             if m["role"] == "deformedShape" and json.loads(m["key"])[0] == "node"}
    require(set(shape) == set(NODES), "missing displaced nodes")
    for key, xyz in NODES.items():
        for i, axis in enumerate("xyz"):
            delta = shape[key][i] - xyz[i]
            value = entries[f"{case}/{key}/{axis}"]["si_value"]
            require((value == 0 and delta == 0) or value * delta > 0, "wrong displacement direction")
    forces = {"s10": [entries[f"{case}/s10/{axis}"]["si_value"] for axis in AXES]}
    if case == "east":
        forces.update({name: values for name, (_, _, values) in SUPPORTS.items() if name != "s10"})
    directions(sample["scene"], forces, focus=focus)


def marker(mark, scene, expected):
    require(mark["sequence"] == scene["sequence"] and len(mark["points"]) == 1, "missing selection marker")
    point = [value + scene["origin"][axis] for axis, value in zip("xyz", mark["points"][0], strict=True)]
    require(dist(point, expected) <= 2**-20, "selection marker at wrong position")


def earlier_support(sample, support, basis, entries, identity):
    scene = sample["scene"]
    node, family, _ = SUPPORTS[support]
    require(sample["support"] == support and sample["labels"]["Reaction node"] == node, "wrong earlier attachment")
    selected(sample["mark"], "support", support, open_key={"kind":"node","id":"n11"})
    symbols = [position(scene, m) for m in scene["meshes"] if json.loads(m["key"]) == ["support", support]
               and m["layer"] == "model" and m["name"] == "symbol-" + family]
    require(symbols == [list(NODES[node])], "wrong earlier support symbol")
    # Why: Support cues sit below the attachment along the model's positive Y up axis.
    x, y, z = NODES[node]
    marker(sample["mark"], scene, [x, y - .26, z])
    require(("Locked in this case" in sample["body"][-1]) == (support == "s11"), "wrong earlier lock state")
    visible(sample, basis, support, entries, identity, earlier=True)


def earlier_solves(report, entries, identity):
    document = model()
    rows = document["records"]
    for number, trial in enumerate(report["changes"], 2):
        if number == 2:
            rows.remove(next(row for row in rows if row["id"] == "s11-east"))
            for support, node in (("s10", "n15"), ("s11", "n14")):
                row = next(row for row in rows if row["id"] == support)
                row["fields"]["node"]["entered"]["value"] = node
        else:
            rows[:] = [row for row in rows if row["id"] not in ("s10", "s11")]
        current = trial["current"]
        require(current == trial["inspected"] == trial["after"] and current["revision"] == number and
                current["document"] == document,
                "inspecting an old result changed the open revision")
        selected(trial["live"], "node", "n11", revision=number)
        earlier_support(trial["spring"], "s11", "load_case:east", entries, identity)
        earlier_support(trial["snapshot"], "s10", "load_case:east", entries, identity)
        earlier_support(trial["nested"], "s10", "combination:nested", entries, identity)
        selected(trial["back"], "node", "n11", revision=number)
        scene = trial["scene"]
        marker(trial["back"], scene, NODES["n11"])
        live = {json.loads(m["key"])[1]: position(scene, m) for m in scene["meshes"]
                if m["layer"] == "model" and m["name"].startswith("symbol-") and json.loads(m["key"])[1] in ("s10", "s11")}
        require(live == ({"s10":[10,0,0], "s11":[8,0,0]} if number == 2 else {}), "stale support on return")
        require(not any(m["layer"] == "result" for m in scene["meshes"]), "stale result on return")
    require(len(report["changes"]) == 2, "both the move and deletion are required")


def verify(report, events):
    entries, identity = native(report, events)
    selection(report)
    support_states(report["supports"])
    before, after = report["supports"]["s15"]["scene"], report["revealed"]["scene"]
    selected(report["revealed"]["mark"], "support", "s15")
    require(after["sequence"] > before["sequence"] and after["view"] == before["view"]
            and after["projection"] == before["projection"], "Show all must present the same camera again")
    profile_context(after, None, SUPPORTS, SAMPLE_PIPES)
    directions(after, {key: values for key, (_, _, values) in SUPPORTS.items()})
    visibility(report["images"])
    for support, sample in report["supports"].items():
        visible(sample, "load_case:east", support, entries, identity, focus=support if support in PROFILES else None)
    require(set(report["groups"]) == {"load_case:east", "load_case:west", "combination:sum", "combination:abs",
                                      "combination:rss", "combination:nested", "envelope:peak"}, "missing case or combination")
    for basis, sample in report["groups"].items():
        visible(sample, basis, "s10", entries, identity)
    earlier_solves(report, entries, identity)


def check_overlays(work):
    report = json.loads((work / "overlay.json").read_bytes())
    events = [json.loads(row) for row in (work / "overlay.readings").read_bytes().splitlines()]
    verify(report, events)

    def reject(name, change):
        trial, data = deepcopy(report), deepcopy(events)
        change(trial, data)
        try:
            verify(trial, data)
        except ValueError as error:
            return str(error)
        raise ValueError("Undetected change to " + name)

    def suppress(trial, _):
        meshes = trial["supports"]["s11"]["scene"]["meshes"]
        meshes[:] = [m for m in meshes if m["role"] != "reactionForce" or json.loads(m["key"])[1] != "s11"]
    reject("locked force", suppress)
    def hide_spring_moment(trial, _):
        meshes = trial["supports"]["s15"]["scene"]["meshes"]
        meshes[:] = [m for m in meshes if m["role"] != "reactionMoment" or json.loads(m["key"])[1] != "s15"]
    reason = reject("moment at a non-anchor support", hide_spring_moment)
    require(reason == "missing moment shaft at support s15 (1)", "wrong spring diagnostic " + reason)
    reject("missing moment attachment", lambda t, _: t["supports"]["s14"]["scene"]["leaders"].clear())
    def alter_emphasis(trial, role, name, faded):
        scene = trial["supports"]["s14"]["scene"]
        mesh = next(m for m in scene["meshes"] if m["layer"] == role and json.loads(m["key"])[1] == name)
        mesh.update(opacity=.2 if faded else 1, name=mesh["name"].removesuffix("-dimmed") + ("-dimmed" if faded else ""))
    reject("dimmed chosen anchor", lambda t, _: alter_emphasis(t, "model", "s14", True))
    reject("bright neighbouring guide", lambda t, _: alter_emphasis(t, "model", "s12", False))
    reject("bright displaced pipe", lambda t, _: alter_emphasis(t, "result", "p10", False))
    reject("Show all left the profile", lambda t, _: t["revealed"].update(scene=t["supports"]["s15"]["scene"]))
    for group in ("load_case:west", "combination:rss"):
        reject("stale leader in " + group, lambda t, _: t["groups"][group]["scene"].update(
            leaders=t["supports"]["s15"]["scene"]["leaders"]))
    reject("unknown component", lambda t, _: t["supports"]["s14"]["labels"].update({"3D Fy":"0.00000 N"}))
    reject("omitted support", lambda t, _: t["supports"]["s13"]["labels"].update({"3D Fx":"0.00000 N"}))
    reject("binding", lambda _, d: d[0]["array"]["identity"].update(solve="other"))
    def swap_sources(trial, _):
        row = trial["groups"]["combination:nested"]["sources"][1]
        row[1], row[2] = row[2], row[1]
    reject("nested sources with equal magnitudes", swap_sources)
    def change_factor(trial, _):
        trial["groups"]["combination:nested"]["definitions"][1][-1] = "1 × west"
    reject("inner factor", change_factor)
    def change_winner(trial, _):
        trial["groups"]["envelope:peak"]["sources"][1][1] = "west/n15/y"
    reject("governing source", change_winner)
    reject("peak source", lambda t, _: t["groups"]["envelope:peak"].update(peak=["peak/n15/y", "west/n15/y"]))
    reject("new geometry on earlier combination", lambda t, _: t["changes"][0]["nested"]["scene"].update(revision=2))
    reject("unsigned shape", lambda t, _: t["groups"]["combination:abs"].update(scene=t["supports"]["s10"]["scene"]))
    reject("support pixels", lambda t, _: t["images"]["columns"].clear())
    reject("selected spring pixels", lambda t, _: t["images"]["selected"]["pixels"].clear())
    reject("open selection", lambda t, _: t["changes"][1]["back"]["selected"].update(id="s10"))
    reject("earlier support", lambda t, _: t["changes"][0]["snapshot"]["labels"].update({"Reaction node":"n15"}))
    def move_marker(trial, _):
        trial["changes"][0]["spring"]["mark"]["points"][0][0] += 6
    reject("marker at moved spring", move_marker)
    def lose_lock(trial, _):
        body = trial["changes"][1]["spring"]["body"]
        body[-1] = body[-1].replace("Locked in this case", "")
    reject("lost earlier lock", lose_lock)
    reject("stale spring picker", lambda t, _: t["changes"][0]["snapshot"].update(support="s11"))
    reject("replaced live selection", lambda t, _: t["changes"][1]["spring"]["mark"].update(
        selected={"kind":"support", "id":"s11"}))
    def swap_zero_source(trial, _):
        trial["changes"][1]["spring"]["sources"][3][0] = "east/s12/Fx"
    reject("other support's zero", swap_zero_source)
    print("Checked drawing selections, Show all, two earlier model views, six support states, seven bases and 27 false outcomes")
    return 1
