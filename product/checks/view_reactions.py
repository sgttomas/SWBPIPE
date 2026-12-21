"""Compare two anchored ends and a sliding guide with a force-method calculation."""
from copy import deepcopy
from fractions import Fraction
import json
import struct

from product.reference.comparison import compare_expected
from .view_drawing import shape, single
from .view_readings import binary, displayed, require, sign
from .view_spans import ACTIONS, NODES, PIPES, POINTS, check_inputs, reject
from .view_supports import directions, in_profile, profile_context

SUPPORTS = {"clamp": 0, "slide": 4, "hold": 5}
ATTACHMENTS = {key: POINTS[i] for key, i in SUPPORTS.items()}
ON_PIPE = "Support on pipe · global axes"
ON_SUPPORT = "Pipe on support · global axes"


def add(*vectors):
    return tuple(map(sum, zip(*vectors, strict=True)))


def times(factor, vector):
    return tuple(factor * x for x in vector)


def dot(a, b):
    return sum(x * y for x, y in zip(a, b, strict=True))


def cross(a, b):
    return tuple(a[i-2]*b[i-1] - a[i-1]*b[i-2] for i in range(3))


def movements(at, load):
    """Return EI times the eight restrained movements after releasing the guide and far anchor."""
    points = [tuple(Fraction(str(x)) for x in point) for point in POINTS]
    translation = rotation = (0, 0, 0)
    held = []
    for i, (start, end) in enumerate(zip(points[:-1], points[1:], strict=True)):
        axis = add(end, times(-1, start))
        require(dot(axis, axis) == 1, "the hand calculation requires one-metre members")
        if i < at:
            force = load[:3]
            moment = add(load[3:], cross(add(points[at], times(-1, start)), force))
            # Why: EI/GJ is 1.3 and I/A is 181/40000 square metres for this uniform tube.
            curvature = add(moment, times(Fraction(3, 10) * dot(moment, axis), axis))
            gradient = cross(force, axis)
            integral = add(rotation, times(Fraction(1, 2), curvature), times(Fraction(1, 6), gradient))
            axial = times(Fraction(181, 40000) * dot(force, axis), axis)
            translation = add(translation, cross(integral, axis), axial)
            rotation = add(rotation, curvature, times(Fraction(1, 2), gradient))
        else:
            translation = add(translation, cross(rotation, axis))
        if i + 1 == SUPPORTS["slide"]:
            held.extend(translation[1:])
    return tuple(held) + translation + rotation


def reactions(load):
    """Find the actions on the pipe by enforcing eight restraints and taking equilibrium about n0."""
    restrained = [(4, 1), (4, 2)] + [(5, i) for i in range(6)]
    columns = [movements(n, tuple(int(i == j) for j in range(6))) for n, i in restrained]
    unrestrained = movements(2, load)
    equations = [tuple(row) + (-rhs,) for row, rhs in zip(zip(*columns, strict=True), unrestrained, strict=True)]
    for i in range(len(equations)):
        row = equations[i]
        require(row[i] > 0, "singular support flexibility")
        pivot = times(Fraction(1, row[i]), row)
        equations = [pivot if j == i else add(r, times(-r[i], pivot)) for j, r in enumerate(equations)]
    values = tuple(r[-1] for r in equations)
    guide, end = (0, *values[:2], 0, 0, 0), values[2:]
    require(not any(add(unrestrained, movements(4, guide), movements(5, end))), "support movement")
    force = times(-1, add(load[:3], guide[:3], end[:3]))
    moments = [cross(tuple(Fraction(str(x)) for x in POINTS[n]), v[:3]) for n, v in
               [(2, load), (4, guide), (5, end)]]
    couple = times(-1, add(*moments, load[3:], end[3:]))
    return {"clamp": force + couple, "slide": guide, "hold": end}


def check_vectors(frame, support, revision, draws):
    """Compare the drawing with the unrounded reader vectors for the stated body."""
    bodies = [text for text in frame.get("bodies") or [] if text in (ON_PIPE, ON_SUPPORT)]
    owners = ", ".join(draws)
    require(bodies, f"{frame['id']} missing body for supports {owners}")
    require(len(bodies) == 1, f"{frame['id']} conflicting bodies for supports {owners}")
    sense = 1 if bodies[0] == ON_PIPE else -1
    signed = {key: times(sense, vector) for key, vector in draws.items()}
    try:
        directions(frame["scene"], signed, revision=revision, focus=support, attachments=ATTACHMENTS)
    except ValueError as error:
        raise ValueError(f"{frame['id']} {error}") from error
    return sense


def check_case(report, event, case, identity, expected):
    steps = {step["id"]:step for step in report["steps"]}
    array = event["array"]
    require(event["current"] and array["identity"] == identity and array["place"] == "support" and
            array["combine"] == "signed_component", "wrong reaction array")
    values, ids = {}, {}
    for entry, (ordinal, raw, si) in zip(array["entries"], event["bits"], strict=True):
        row = entry["row"]
        meta, support = row["metadata"], row["entity_ref"]
        key = meta["component"]
        pair = (support, key)
        tag = case + "-" + support + "-"
        unit = "N" if key.startswith("F") else "N*m"
        require(row["kind"] == "support_reaction_component_v2" and row["basis_ref"] == dict(ref_type="load_case", ref_id=case) and
                meta["coordinate_system"] == "global" and meta["location"] == "node", tag + key + " axes")
        require(pair not in values and ordinal == entry["ordinal"] and row["unit"] == entry["si_unit"] == unit
                and binary(si) == binary(raw), tag + key + " units or identity")
        require((meta.get("sign_convention") or "").startswith("support-on-pipe;"), tag + key + " body")
        values[pair], ids[pair] = binary(raw), row["id"]
        label = displayed(values[pair]) + " " + unit
        for read in ["table-" + tag + key + "-value", tag + key]:
            require(steps[read]["observed"][0]["value"] == entry["shown"] == label, read)
    wanted = {(s,k):float(x) for s,vector in expected.items() for k,x in zip(ACTIONS, vector, strict=True)}
    require(values.keys() == wanted.keys() and len(set(ids.values())) == 18, case + " missing component")

    def reference(readings):
        return dict(reference="two anchors and a guide", solved=True, states={}, request=identity["state"], case=case,
                    values=[dict(id=s+"-"+k, kind="force" if k.startswith("F") else "moment",
                                 unit="N" if k.startswith("F") else "N*m", value=v)
                            for (s,k),v in readings.items()])

    checked = compare_expected(reference(wanted), reference(values))
    require(checked.passed and len(checked.measurements) == 18, case + " reaction comparison " + str(checked.failures))
    draws = {key:[values[key,c] for c in ACTIONS] for key in SUPPORTS}
    for support, vector in draws.items():
        require(min(vector[:3]) < 0 < max(vector[:3]), case + " force signs " + support)
        if support == "slide":
            require(vector[0] == 0 and not any(vector[3:]), case + " guide reaction on a free axis")
        else:
            require(min(vector[3:]) < 0 < max(vector[3:]), case + " moment signs " + support)
    for start in (0,3):
        require(any(draws["hold"][i] * draws["clamp"][i] < 0 for i in range(start, start+3)), case + " ambiguous anchors")
    for support, n in SUPPORTS.items():
        tag = case + "-" + support + "-"
        require(steps[tag+"node"]["observed"][0]["value"] == NODES[n], tag + " attachment")
        frame = steps[tag+"reaction-frame"]
        shape(frame["scene"], report["model"], focus=support)
        sense = check_vectors(frame, support, identity["revision"], draws)
        for key in ACTIONS:
            require(sign(values[support, key]) == sense * sign(wanted[support, key]),
                    f"{frame['id']} {key} sign for stated body")
        in_profile(frame["scene"], support)
        profile_context(frame["scene"], support, SUPPORTS, PIPES)
    return draws


def distinct_directions(view, cases):
    """Distinguish both case selections and both end actions from a substitution of member axes."""
    for start, kind, supports in ((0, "force", SUPPORTS), (3, "moment", ("clamp", "hold"))):
        patterns = {tuple(map(sign, loads[key][start:start+3])) for loads in cases.values() for key in supports}
        require((0, 0, 0) not in patterns and len(patterns) == 2 * len(supports),
                "indistinguishable " + kind + " directions")
    p1 = next(row["fields"] for row in view["document"]["records"] if row["id"] == "p1")
    x = add(POINTS[1], times(-1, POINTS[0]))
    require(all(x), "p1 must be skew to all model axes")
    y = (-.8, .6, 0)
    for axis, value in zip("xyz", y, strict=True):
        require(p1["local_y_"+axis]["entered"]["value"] == dict(unit="1", value=value), "p1 reference axis")
    axes = (x, y, cross(x, y))
    for case, loads in cases.items():
        for start in (0, 3):
            model = loads["clamp"][start:start+3]
            member = [dot(axis, model) for axis in axes]
            require(list(map(sign, member)) != list(map(sign, model)), case + " ambiguous member axes " + ACTIONS[start])
    return axes


def pieces(frame, support, role):
    parts = [m for m in frame["scene"]["meshes"]
             if m["role"] == role and json.loads(m["key"]) == ["support", support]]
    require(len(parts) == (2 if role == "reactionForce" else 3), f"incomplete {role} control at {support}")
    return parts


def move_arrow(mesh, source, target):
    mesh["key"] = json.dumps(["support", target])
    for i in range(3):
        mesh["matrix"][12+i] += ATTACHMENTS[target][i] - ATTACHMENTS[source][i]


def local_attachment(scene, owner):
    return [at - scene["origin"][axis] for at, axis in zip(ATTACHMENTS[owner], "xyz", strict=True)]


def reverse_actions(scene):
    """Turn the arrows about their attachments, keeping forces incoming and moments outgoing."""
    for mesh in scene["meshes"]:
        if mesh["role"] in ("reactionForce", "reactionMoment"):
            pose = mesh["matrix"]
            pose[4:7] = times(-1, pose[4:7])
            pose[8:11] = times(-1, pose[8:11])
            center = local_attachment(scene, json.loads(mesh["key"])[1])
            pose[12:15] = add(times(2, center), times(-1, pose[12:15]))
    for start, end in zip(scene["leaders"][::2], scene["leaders"][1::2], strict=True):
        end[:] = add(times(2, start), times(-1, end))


def reaction_controls(report, event, case, identity, expected, axes, draws):
    """Change one claim at a time without changing the readings or the other frames."""
    frames = {s["id"]: s for s in report["steps"]}
    original = frames[case + "-clamp-reaction-frame"]
    guide = frames[case + "-slide-reaction-frame"]

    def rejected(frame, reason):
        trial = dict(report, steps=[frame if s["id"] == frame["id"] else s for s in report["steps"]])
        try:
            check_case(trial, event, case, identity, expected)
        except ValueError as error:
            require(str(error) == f"{frame['id']} {reason}", f"{case} expected {reason}, got {error}")
            return
        raise ValueError(f"{case} failed to detect {reason}")

    missing = deepcopy(original)
    for mesh in pieces(missing, "slide", "reactionForce"):
        missing["scene"]["meshes"].remove(mesh)
    rejected(missing, "missing force shaft at support slide (1)")

    extra = deepcopy(original)
    for mesh in deepcopy(pieces(original, "hold", "reactionMoment")):
        move_arrow(mesh, "hold", "slide")
        extra["scene"]["meshes"].append(mesh)
    rejected(extra, "extra moment shaft at support slide (1)")

    reversed_force = deepcopy(original)
    for mesh in pieces(reversed_force, "slide", "reactionForce"):
        mesh["matrix"][4:7] = [-v for v in mesh["matrix"][4:7]]
    rejected(reversed_force, "wrong direction of force shaft at support slide")

    misplaced = deepcopy(original)
    for mesh in pieces(misplaced, "slide", "reactionForce"):
        mesh["matrix"][12] += .1
    rejected(misplaced, "wrong attachment or sense of force shaft at support slide")

    dropped = deepcopy(guide)
    for mesh in pieces(dropped, "hold", "reactionMoment"):
        dropped["scene"]["meshes"].remove(mesh)
    rejected(dropped, "missing moment shaft at support hold (1)")

    swapped = deepcopy(guide)
    for role in ("reactionForce", "reactionMoment"):
        clamp = pieces(swapped, "clamp", role)
        hold = pieces(swapped, "hold", role)
        for mesh in clamp:
            move_arrow(mesh, "clamp", "hold")
        for mesh in hold:
            move_arrow(mesh, "hold", "clamp")
    swap_errors = [f"wrong direction of {kind} shaft at support {key}"
                   for kind in ("force", "moment") for key in ("clamp", "hold")]
    rejected(swapped, ", ".join(swap_errors))

    for kind, role in (("force", "reactionForce"), ("moment", "reactionMoment")):
        local = deepcopy(guide)
        center = local_attachment(local["scene"], "clamp")
        for mesh in pieces(local, "clamp", role):
            pose = mesh["matrix"]
            for start in (0, 4, 8):
                pose[start:start+3] = [dot(axis, pose[start:start+3]) for axis in axes]
            offset = add(pose[12:15], times(-1, center))
            pose[12:15] = add(center, [dot(axis, offset) for axis in axes])
        rejected(local, f"wrong direction of {kind} shaft at support clamp")

    others = [text for text in original["bodies"] if text != ON_PIPE]
    rejected(dict(original, bodies=others), "missing body for supports clamp, slide, hold")
    rejected(dict(original, bodies=original["bodies"]+[ON_SUPPORT]), "conflicting bodies for supports clamp, slide, hold")
    opposite = dict(original, bodies=others+[ON_SUPPORT])
    rejected(opposite, ", ".join(sorted(swap_errors + ["wrong direction of force shaft at support slide"])))
    opposite = deepcopy(opposite)
    reverse_actions(opposite["scene"])
    check_vectors(opposite, "clamp", identity["revision"], draws)
    in_profile(opposite["scene"], "clamp")
    rejected(opposite, "Fx sign for stated body")


def reader_direction_control(report, event, identity, expected):
    """A permissible change in the solved force can exceed scene rounding in its direction."""
    trial, data = deepcopy(report), deepcopy(event)
    entry, bits = next((e, b) for e, b in zip(data["array"]["entries"], data["bits"], strict=True)
                       if e["row"]["entity_ref"] == "clamp" and e["row"]["metadata"]["component"] == "Fy")
    fy = float(expected["clamp"][1]) + .00036
    scale = fy / binary(bits[1])
    bits[1] = bits[2] = list(struct.pack(">d", fy))
    entry["row"]["value"] = entry["si_value"] = fy
    entry["shown"] = entry["si_shown"] = displayed(fy) + " N"
    for step in trial["steps"]:
        if step["id"] in ("table-out-clamp-Fy-value", "out-clamp-Fy"):
            step["observed"][0]["value"] = entry["shown"]
        if step["id"].startswith("out-") and step["id"].endswith("-reaction-frame"):
            y = local_attachment(step["scene"], "clamp")[1]
            for mesh in pieces(step, "clamp", "reactionForce"):
                pose = mesh["matrix"]
                pose[5] = single(pose[5] * scale)
                pose[13] = single(y + (pose[13] - y) * scale)
            if step["id"] == "out-clamp-reaction-frame":
                tip = step["scene"]["leaders"][1]
                tip[1] = single(y + (tip[1] - y) * scale)
    check_case(trial, data, "out", identity, expected)


def guide_refusal(report, event, original):
    model, page = report["model"], report["page"]
    required = deepcopy(original["document"])
    slide = next(row for row in required["records"] if row["id"] == "slide")
    slide["fields"]["restraints"]["entered"]["value"].append("RX")
    require(model["document"] == required and model["state"] != original["state"],
            "guide trial must differ only in RX")
    refused, current = report["steps"]
    solve = refused["solve"]
    require(refused["observed"] == [{"label":"Model revision", "value":str(model["revision"])}] and
            current["observed"] == [{"label":"Revision", "value":str(model["revision"])}],
            "guide refusal and open model have different revisions")
    identity = dict(solve=solve["job"], revision=model["revision"], state=model["state"])
    require(report["opened"] == solve["native"]["solved"] == model["revision"] and
            solve["native"]["current"] and page["current"] and page["identity"] == event["identity"] == identity,
            "wrong solve for guide refusal")
    require(page["total"] == 0 and page["rows"] == [], "the restrained guide produced a result")
    context = event["context"]
    require(context["status"]["mechanics"] == "MODEL_INCOMPLETE" and
            any(d["code"] == "SUPPORT_INPUT_INVALID" and d["severity"] == "blocking" and
                d.get("affected_refs") == ["slide"] and "rx" in d["message"].lower()
                for d in context["diagnostics"]), "missing native refusal naming the guide and axis")


def check_reactions(work):
    report = json.loads((work / "reactions.json").read_bytes())
    events = [json.loads(row) for row in (work / "reactions.readings").read_bytes().splitlines()]
    view = report["model"]
    loads = {k:f+m for k,(f,m) in check_inputs(view, guided=True).items()}
    solve = report["steps"][0]["solve"]
    require(solve["native"]["current"] and solve["native"]["available"] and
            solve["native"]["solved"] == view["revision"], "wrong restrained model")
    identity = dict(solve=solve["job"], revision=view["revision"], state=view["state"])
    arrays = [e for e in events if e["kind"] == "support_reaction_component_v2"]
    require(len(arrays) == len(loads) == 2, "expected one support array for each loaded case")
    cases = {case: reactions(load) for case, load in loads.items()}
    axes = distinct_directions(view, cases)
    for i, (case, actions) in enumerate(cases.items()):
        data = (case, identity, actions)
        draws = check_case(report, arrays[i], *data)
        reaction_controls(report, arrays[i], *data, axes, draws)
        if case == "out":
            reader_direction_control(report, arrays[i], identity, actions)
        bad = deepcopy(arrays[i])
        for row in bad["array"]["entries"]:
            name = row["row"]["entity_ref"]
            row["row"]["entity_ref"] = {"hold":"clamp","clamp":"hold","slide":"slide"}[name]
        reject(check_case, report, bad, *data)
        bad = deepcopy(report)
        frame = next(s for s in bad["steps"] if s["id"] == case+"-slide-reaction-frame")
        arrow = next(m for m in frame["scene"]["meshes"] if m["role"] == "reactionMoment")
        arrow["key"] = json.dumps(["support","slide"])
        reject(check_case, bad, arrays[i], *data)
        wrong = next(s for s in report["steps"] if s["id"] == case+"-hold-reaction-frame")
        reject(in_profile, wrong["scene"], "clamp")
        for index in (0, 1):
            misplaced = deepcopy(wrong["scene"])
            misplaced["leaders"][index][0] += .1
            reject(in_profile, misplaced, "hold")
        reject(in_profile, dict(wrong["scene"], leaders=[]), "hold")
        behind = deepcopy(wrong["scene"])
        behind["view"][2::4] = [-entry for entry in behind["view"][2::4]]
        reject(in_profile, behind, "hold")
        cropped = deepcopy(wrong["scene"])
        cropped["projection"][0] *= 100
        reject(in_profile, cropped, "hold")
        bright = deepcopy(wrong["scene"])
        for mesh in bright["meshes"]:
            if mesh["role"] == "deformedShape" and json.loads(mesh["key"])[0] == "pipe":
                mesh.update(name="", opacity=1)
        reject(profile_context, bright, "hold", SUPPORTS, PIPES)
        for faded in (False, True):
            bad = deepcopy(report)
            frame = next(s for s in bad["steps"] if s["id"] == case+"-hold-reaction-frame")
            arrow = next(m for m in frame["scene"]["meshes"] if m["role"] == "reactionForce"
                         and m["name"].endswith("-dimmed") == faded)
            arrow["opacity"] = 1 if faded else .2
            reject(check_case, bad, arrays[i], *data)
        for change in (dict(transparent=False), dict(depthWrite=True)):
            bad = deepcopy(wrong["scene"])
            other = next(m for m in bad["meshes"] if m["name"].startswith("symbol-") and m["name"].endswith("-dimmed"))
            other.update(change)
            reject(profile_context, bad, "hold", SUPPORTS, PIPES)
    guide = json.loads((work / "guide.json").read_bytes())
    event = json.loads((work / "guide.diagnostics").read_bytes())
    guide_refusal(guide, event, view)
    for index in (0, 1):
        bad = deepcopy(guide)
        bad["steps"][index]["observed"][0]["value"] = "1"
        reject(guide_refusal, bad, event, view)
    bad = deepcopy(guide)
    bad["page"]["total"] = 1
    reject(guide_refusal, bad, event, view)
    bad = deepcopy(event)
    for diagnostic in bad["context"]["diagnostics"]:
        diagnostic["affected_refs"] = ["clamp"]
    reject(guide_refusal, guide, bad, view)
    print("Compared 36 signed reactions with the table, drawing and independent calculation and rejected a rotating guide")
    return len(report["steps"]) + len(guide["steps"])
