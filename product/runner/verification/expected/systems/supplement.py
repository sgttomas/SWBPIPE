import hashlib
import json
import math
import subprocess as sp
from collections import Counter

from product.reference.archive import inventory

from .. import live
from . import t3
from .system_common import REF, ROOT, Observations, compare, one, quantity, ref, require

ids = {
    r["id"]: r
    for r in inventory()
    if "t3_r1" in r["packages"] and r.get("reason") in ("runner refusal", "dense only")
}
table = ref("t3_r1/REFERENCES")["cases"]


O13 = REF / "t4_o13/o13_candidates.json"
O13_BLOB = "ef97690354cdeb2664ae4dde928549eaa05fecd8"
O13_IDS = {"invented:o13:p1": ["M2"], "invented:o13:p4": ["M2"], "invented:o13:p6": ["M1", "M2"]}
SOURCE = "validation/references/t3_r1/REFERENCES/references.json"
DIM = [
    "axial_force",
    "shear_force_y",
    "shear_force_z",
    "torsional_moment",
    "bending_moment_y",
    "bending_moment_z",
]


def transformed(item, envs):
    model = item["request"]["model"]
    project = model["project"]["id"]
    candidates = json.loads(O13.read_bytes())["model_rows"]
    label = (
        "ARC-ONLY-INPLANE RF-CANCEL-M-G1e80-GnG-INPLANE"
        if project == "invented:o13:p6"
        else "ARC-INPLANE RF-CANCEL-M-G1e80-GnG-INPLANE R=1 side=1"
    )
    expected = []
    reads = []
    for member in O13_IDS[project]:
        source = one(
            (
                x
                for x in candidates
                if x["label"] == label
                and x["mode"] == "SparseInteractive"
                and x["pipe"] == member
                and x["case"] == "case"
            ),
            member,
        )
        geom = one(
            (c["geometry"] for c in model["components"] if c["geometry"]["bend_pipe_ref"] == member), member
        )
        require(geom["bend_radius"] == {"unit": "m", "value": 1}, member + " radius")
        span = one((x for x in model["pipe_segments"] if x["id"] == member), member)
        nodes = {n["id"]: [n["position"][a] for a in "xyz"] for n in model["nodes"]}
        require(math.dist(nodes[span["from"]], nodes[span["to"]]) == 1, member + " chord")
        s = 0.5
        cos = math.sqrt(1 - s * s)
        chord = list(map(float, source["f_star"]))
        require(len(chord) == 12, member + " f_star")
        for n, location in enumerate(["end_i", "end_j"]):
            for block, kind in enumerate(("force", "moment")):
                start = 6 * n + 3 * block
                x, y, z = chord[start : start + 3]
                sign = 1 if n == 0 else -1
                rotated = (cos * x + sign * s * y, sign * s * x - cos * y, -z)
                for field, value in zip(DIM[3 * block : 3 * (block + 1)], rotated, strict=True):
                    key = f"{member}.{location}.{field}"
                    expected.append(quantity(key, kind, value))
                    reads.append(
                        lambda o, field=field, member=member, kind=kind, location=location: o.read(
                            "case", "element_local_" + field, member, kind, location=location
                        )
                    )
    if project == "invented:o13:p4":
        # Why: The second body is an independent translated copy of the cancellation model.
        loads = model["load_cases"][0]["primitive_loads"]
        require([l["magnitude"]["value"] for l in loads[4:]] == [0.2, 1e8, 100000000.875], "P4 UDL levels")
        require(
            [(p["id"], p["from"], p["to"]) for p in model["pipe_segments"][-2:]]
            == [("uA", "uS0", "uS1"), ("uB", "uS1", "uS2")],
            "P4 members",
        )
        for idx, nid in enumerate(["uS0", "uS1", "uS2"]):
            require(nodes[nid] == [100 + 2 * idx, 0, 0], nid + " location")
        for q in t3.expected(table["RF-CANCEL-UDL-W1e8"]):
            key = q["id"]
            tokens = key.split(".")
            expected.append(dict(q, id="u-body/" + key))
            if tokens[0] == "R":
                support = {"S0": "ua0", "S1": "up1", "S2": "ua2"}[tokens[1]]
                component = ("F" if tokens[2][0] == "U" else "M") + tokens[2][-1].lower()
                reads.append(lambda o, s=support, c=component: o.reaction("case", s, c))
            else:
                tokens[1] = "u" + tokens[1]
                reads.append(lambda o, k=".".join(tokens): t3.observation(o, "case", model, k))

    def reader(o):
        return [quantity(row["id"], row["kind"], get(o)) for row, get in zip(expected, reads, strict=True)]

    return compare(item, "t4_o13/" + project, "case", expected, reader, {}, envs)


def cases(item, envs):
    project = item["request"]["model"]["project"]["id"]
    if project in O13_IDS:
        return transformed(item, envs)
    name = project.split(":")[-1]
    require(name in table and not item["request"]["model"]["components"], name)
    return one(t3.cases(item, envs, table), project)


def verify_binding():
    from product.reference.archive import lines as events

    joined = Counter()
    for row in events(ROOT / "baseline/calls.jsonl.gz"):
        if row.get("request") in ids and row["outcome"].get("mechanics") == "MECHANICS_SOLVED":
            joined[row["request"], row["entry"], row["mode"]] += 1
    fixture = "tests/fixtures/s11f/rf_cancel_cases.json"
    if live.builds[0].earlier:
        source = json.loads(
            sp.check_output(
                [
                    "git",
                    "--no-replace-objects",
                    "-C",
                    live.roots[0],
                    "show",
                    "a47e75ffc9:core/product_physics/" + fixture,
                ]
            )
        )
    else:
        source = json.loads((live.roots[0] / "product/crates/case-solving" / fixture).read_bytes())
    require(
        source["inputs"]["references_json_sha256"]
        == hashlib.sha256((REF / "t3_r1/REFERENCES/references.json").read_bytes()).hexdigest(),
        "S11F source pin",
    )
    for k, item in ids.items():
        model = item["request"]["model"]
        proj = model["project"]["id"]
        if item["reason"] == "dense only":
            require(joined[k, "value", "DenseScrutiny"] and proj.startswith("invented:j7-census:"), k)
            continue
        require(joined[k, "typed", "SparseInteractive"] > 0, k)
        if proj in O13_IDS:
            continue
        name = proj.rpartition(":")[2]
        record = one((c for c in source["cases"] if c["id"] == name), name)
        authored = record["request"]["model"]
        for field in ("nodes", "pipe_segments", "supports"):
            require(model[field] == authored[field], (k, field))
        require(
            model["load_cases"][0]["primitive_loads"] == authored["load_cases"][0]["primitive_loads"],
            k + " physical loads",
        )
        for material, actual in zip(authored["materials"], model["materials"], strict=True):
            require(
                all(actual[key] == v for key, v in material.items()) and not actual["temperature_points"],
                k + " material",
            )
        require(
            Counter(q["key"] for q in record["rows"]) == Counter(q["id"] for q in t3.expected(table[name])),
            k + " reference keys",
        )


def check(answers):
    require(len(ids) == 15, "T3 alternate population")
    verify_binding()
    blob = O13.read_bytes()
    require(hashlib.sha1(f"blob {len(blob)}\0".encode() + blob).hexdigest() == O13_BLOB, "O13 changed")
    rows = 0
    for key, item in ids.items():
        envs = [Observations(e) for e in answers[key]]
        exp, observed = cases(item, envs)
        change = live.compare(
            "J7 dense value" if item["reason"] == "dense only" else "S11 typed sparse", exp, *observed
        )
        require(all(len(exp["values"]) == len(r.measurements) for r in live.reports(change)), key)
        rows += len(exp["values"])
    require(rows == 553, "missing supplemental quantities")
