"""Fresh request pairs for a single run, using the captured inputs as the census."""

import json

from product.reference.archive import encode, identity, inventory
from product.reference.direct.inventory import REFERENCE
from product.reference.translator import translate
from product.reference.translator.weight import materialize

from .population import require

roots = []
bins = []
builds = []
observed = set()


def start(tools, result, folder):
    global work, report
    require(not builds, "start a fresh verification process")
    work = folder
    report = result
    for tool in tools:
        builds.append(tool)
        roots.append(tool.root)
        bins.append(tool.bin)


def compare(entry, expected, before, after):
    return report.compare(entry, expected, before, after)


def regenerate(item, side=1):
    request = item["request"]
    if request["model"]["project"]["id"] == "project:RS":
        matches = []
        for path in (REFERENCE / "models/generated").rglob("*reference_system*.jsonl"):
            for line in path.read_text().splitlines():
                if item["id"] in line:
                    row = json.loads(line)
                    if row["id"] == item["id"]:
                        matches.append(row["input"])
        require(matches and all(row == matches[0] for row in matches), "ambiguous weight recipe")

        def weight(model, instruction):
            raw = builds[side].invoke("weight", data=encode([model, instruction]))
            return json.loads(raw)

        request = materialize(matches[0], weight)
    require(identity(request) == item["id"], "wrong reconstructed request")
    return translate(request) if side else request


def lookup(item):
    results = []
    for side, tool in enumerate(builds):
        data = encode(regenerate(item, side))
        results.append(tool.invoke("value", data=data))
    if results[0] != results[1]:
        report.issues.append(dict(request=item["id"], reason="changed public response"))
    readings = [json.loads(b)[1]["Ok"] for b in results]
    require(
        all(r["status"]["mechanics"] == "MECHANICS_SOLVED" for r in readings),
        item["id"] + " no longer solves",
    )
    observed.add(item["id"])
    return readings


def pairs(names):
    for item in inventory():
        if item.get("group") and (names & set(item["packages"])):
            yield item, *lookup(item)
