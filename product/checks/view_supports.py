"""Check the submitted geometry, visible support states and the reversible image change."""
import json
from collections import Counter
from math import ceil, dist, floor, hypot

from .view_readings import require, sign
from .view_sample import AXES, NODES, SUPPORTS

# Why: The supplied drawing trial fits these two moment arrows in profile, then returns to Front.
PROFILES = {"s14", "s15"}
SAMPLE_PIPES = tuple(f"p{i}" for i in range(10, 15))


def selected(mark, kind, name, *, revision=1, open_key=None):
    expected = open_key or {"kind": kind, "id": name}
    require(mark["revision"] == revision and mark["selected"] == expected, "selection changed the wrong revision")
    require([json.loads(key) for key in mark["keys"]] == [[kind, name]], "highlighted the wrong object")
    require(mark["pressed"] == [f"Select {kind} {name} in drawing"], "selection label")


def selection(report):
    for trial, (kind, first, other) in zip(report["selections"], [
        ("node", "n10", "n13"), ("pipe", "p10", "p13"), ("support", "s10", "s14"),
    ], strict=True):
        selected(trial["given"], kind, first)
        selected(trial["returned"], kind, other)
        require(trial["returned"]["sequence"] > trial["given"]["sequence"], "no new selected frame")


def position(scene, mesh):
    return [scene["origin"][axis] + mesh["matrix"][12 + i] for i, axis in enumerate("xyz")]


def emphasis(mesh, faded, normal=1):
    require(mesh["name"].endswith("-dimmed") == faded and mesh["opacity"] == (.2 if faded else normal),
            "wrong emphasis on " + mesh["name"] + " at " + mesh["key"])
    if faded:
        require(mesh["transparent"] is True and mesh["depthWrite"] is False,
                "dimmed geometry obscures the profile " + mesh["key"])


def profile_context(scene, focus, supports, pipes):
    """These trials colour nodes. Only the uncoloured displaced pipes fade with the other supports."""
    markers, displaced = [], []
    for mesh in scene["meshes"]:
        kind, key = json.loads(mesh["key"])
        if kind == "support" and mesh["layer"] == "model" and mesh["name"].startswith("symbol-"):
            markers.append(key)
            emphasis(mesh, focus is not None and key != focus)
        if kind == "pipe" and mesh["layer"] == "result" and mesh["role"] == "deformedShape":
            displaced.append(key)
            emphasis(mesh, focus is not None)
    require(sorted(markers) == sorted(supports), "wrong support symbols in profile")
    require(sorted(displaced) == sorted(pipes), "wrong displaced pipes in profile")


def check_arrow(scene, mesh, vector, point, outward, where):
    axis = mesh["matrix"][4:7]
    length = hypot(*axis)
    require(length > 0, "collapsed " + where)
    # Why: The instance matrix uses binary32, while the native readings retain binary64 precision.
    unit = [v / hypot(*vector) for v in vector]
    signed = all(sign(v) == sign(d) for v, d in zip(vector, axis, strict=True) if v)
    require(signed and dist(unit, [d / length for d in axis]) <= 2**-22, "wrong direction of " + where)
    offset = [x - origin for x, origin in zip(position(scene, mesh), point, strict=True)]
    along = sum(d*v for d, v in zip(offset, unit, strict=True))
    require(outward * along > 0 and dist(offset, [along * v for v in unit]) <= 2**-20,
            "wrong attachment or sense of " + where)


def directions(scene, reactions, *, revision=1, attachments=None, focus=None):
    """Each available force arrives at its own support and each moment points outwards."""
    require(scene["calls"] > 0 and scene["revision"] == revision, "wrong submitted scene")
    if focus is None:
        require(scene["leaders"] == [], "a support leader remained after leaving the profile")
    faults = {}
    for name, start, outward in [("force", 0, -1), ("moment", 3, 1)]:
        vectors = {}
        for support, values in reactions.items():
            if values is not None:
                vector = values[start:start+3]
                if None not in vector and any(vector):
                    vectors[support] = vector
        for part in ("shaft", "head"):
            label = f"viewport-reaction-{name}-{part}"
            meshes = [mesh for mesh in scene["meshes"] if mesh["layer"] == "result"
                      and mesh["name"].removesuffix("-dimmed") == label]
            count = 2 if name == "moment" and part == "head" else 1
            expected = Counter(dict.fromkeys(vectors, count))
            actual = Counter()
            for mesh in meshes:
                owner = json.loads(mesh["key"])
                require(isinstance(owner, list) and len(owner) == 2 and owner[0] == "support" and isinstance(owner[1], str),
                        f"{label} has invalid owner {owner}")
                actual[owner[1]] += 1
            if actual != expected:
                differences = [f"{reason} {name} {part} at support {key} ({number})"
                               for reason, delta in (("missing", expected - actual), ("extra", actual - expected))
                               for key, number in delta.items()]
                raise ValueError(", ".join(differences))
            for mesh in meshes:
                support = json.loads(mesh["key"])[1]
                where = f"{name} {part} at support {support}"
                point = NODES[SUPPORTS[support][0]] if attachments is None else attachments[support]
                try:
                    check_arrow(scene, mesh, vectors[support], point, outward, where)
                    emphasis(mesh, focus is not None and support != focus, 1 if name == "force" else .9)
                except ValueError as error:
                    # Why: An exchange can affect both anchors. Report each vector once even when both heads fail.
                    faults.setdefault((name, support), str(error))
    require(not faults, ", ".join(sorted(faults.values())))


def in_profile(scene, support):
    """The fitted support is centred and its arrows lie in the camera plane."""
    meshes = [m for m in scene["meshes"] if json.loads(m["key"]) == ["support", support]]
    marker, = [m for m in meshes if m["layer"] == "model" and m["name"].startswith("symbol-")]
    view = scene["view"]
    origin = marker["matrix"][12:15]

    def project(matrix, point):
        return [sum(a*b for a,b in zip(matrix[i::4], point, strict=True)) for i in range(4)]

    def visible(point):
        camera = project(view, [*point, 1])
        x, y, z, w = project(scene["projection"], camera)
        require(camera[2] < 0 and max(abs(x), abs(y), abs(z)) < w, "outside reaction view " + support)
        return camera

    center = visible(origin)
    require(max(abs(center[0]), abs(center[1])) <= 2**-18, "support not centred " + support)
    shafts = [m for m in meshes if m["name"].endswith("-shaft")]
    require(shafts, "no signed arrows at " + support)
    ends = []
    for mesh in meshes:
        if mesh["layer"] == "result" and mesh["name"].startswith("viewport-reaction-"):
            for at in (-.5, .5):
                visible([mesh["matrix"][i+12] + at * mesh["matrix"][i+4] for i in range(3)])
        if mesh["name"] not in {"viewport-reaction-force-head", "viewport-reaction-moment-shaft"}:
            continue
        factor = .5 if mesh["name"].endswith("-head") else -.5
        ends.append([mesh["matrix"][i+12] + factor * mesh["matrix"][i+4] for i in range(3)])
    points = scene["leaders"]
    require(len(points) == 2 * len(ends) == 2 * len(shafts), "missing support leader " + support)
    for start, end, wanted in zip(points[::2], points[1::2], ends, strict=True):
        require(dist(start, origin) <= 2**-20 and dist(end, wanted) <= 2**-20,
                "wrong support leader " + support)
    for mesh in shafts:
        axis = mesh["matrix"][4:7]
        depth = sum(a*b for a,b in zip(view[2:11:4], axis, strict=True))
        require(abs(depth) <= 2**-17 * hypot(*axis), "end-on arrow at " + support)


def visibility(images):
    selected(images["mark"], "support", "s12")
    selected(images["selected"]["mark"], "support", "s11")
    regular = arrow_pixels(images)
    locked = arrow_pixels(images["selected"])
    require(regular == locked, "selection obscured the spring reaction")


def arrow_pixels(images):
    shown, hidden, restored = images["frames"]
    require(shown["sequence"] < hidden["sequence"] < restored["sequence"], "reused support image")
    for key in ("origin", "view", "projection", "width", "height"):
        require(shown[key] == hidden[key] == restored[key], "changed camera or canvas " + key)
    forces = {name: data[2] for name, data in SUPPORTS.items()}
    directions(shown, forces)
    directions(hidden, {})
    directions(restored, forces)

    def multiply(matrix, point):
        return [sum(matrix[i + 4*j] * v for j, v in enumerate(point)) for i in range(4)]

    def project(xyz):
        local = [x - shown["origin"][axis] for x, axis in zip(xyz, "xyz", strict=True)]
        point = multiply(shown["view"], [*local, 1])
        x, y, _, w = multiply(shown["projection"], point)
        require(w > 0, "support behind camera")
        return shown["width"] * (1 + x / w) / 2, shown["height"] * (1 + y / w) / 2

    # Why: Two metres between nodes in front view separates arrows shorter than a metre.
    locations = {node: project(xyz)[0] for node, xyz in NODES.items()}
    require(all(a < b for a, b in zip(list(locations.values()), list(locations.values())[1:])), "obscured support")
    changed = {min(locations, key=lambda key: abs(locations[key] - x - .5)) for x in images["columns"]}
    require(changed == {"n10", "n11", "n14", "n15"}, "load pixels at wrong supports")

    # Why: A halo can hide the arrowhead while a few pixels of its tail still change.
    width = shown["width"]
    spring = {divmod(i, width) for i in images["pixels"]
              if min(locations, key=lambda key: abs(locations[key] - i % width - .5)) == "n11"}
    rows = Counter(y for y, _ in spring)
    shapes = {m["name"]: m for m in shown["meshes"] if json.loads(m["key"]) == ["support", "s11"]}

    def ordinate(part, at):
        shape = shapes["viewport-reaction-force-" + part]
        axis = shape["matrix"][4:7]
        return project([p + at * d for p, d in zip(position(shown, shape), axis, strict=True)])[1]

    tail, neck, tip = ordinate("shaft", -.5), ordinate("head", -.5), ordinate("head", .5)
    require(tail < neck < tip, "the locked support must point up in the front view")
    require(all(rows[y] for y in range(ceil(tail), floor(tip))), "missing pixels along the locked force")
    require(max((rows[y] for y in range(floor(neck), ceil(tip))), default=0) > rows[floor(ordinate("shaft", 0))] > 0,
            "the locked force has no visible arrowhead")
    return spring


def support_states(samples):
    require(set(samples) == set(SUPPORTS), "support population")
    for support, sample in samples.items():
        selected(sample["mark"], "support", support)
        require(sample["labels"]["Reaction node"] == SUPPORTS[support][0], "attachment " + support)
        bodies = sample.get("body") or []
        require(bodies and "Support on pipe · global axes" in bodies[-1], "missing or wrong body at support " + support)
        body = bodies[-1]
        require(("Locked in this case" in body) == (support == "s11"), "locked state")
        require(("Left out of this case" in body) == (support == "s13"), "omitted state")
        if support == "s13":
            require(not any("3D " + key in sample["labels"] for key in AXES), "invented omitted support result")
        if support == "s12":
            require("Force is zero · Moment is zero" in body, "true zero lost")
        if support == "s14":
            require("Force has no complete signed vector · Double arrow for moment" in body, "partial force")
        if support == "s15":
            require("Force is zero · Double arrow for moment" in body, "missing rotational spring moment")
        directions(sample["scene"], {key: values for key, (_, _, values) in SUPPORTS.items()},
                   focus=support if support in PROFILES else None)
        if support in PROFILES:
            in_profile(sample["scene"], support)
        profile_context(sample["scene"], support if support in PROFILES else None, SUPPORTS, SAMPLE_PIPES)
