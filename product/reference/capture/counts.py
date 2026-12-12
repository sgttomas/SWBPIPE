"""VER-002. Compare the frozen population with the accepted, independent census."""
from collections import defaultdict
import csv
import json
from pathlib import Path
import re

from ..archive import DATA, inventory, lines

REGISTER = Path("execution/_Decomposition/ReferenceClassification.csv")
DECOMPOSITION = Path("execution/_Decomposition/DECOMPOSITION.md")
GROUPS = ("G1", "G2", "G3", "G4", "none")
PAIR = r"(\d[\d,]*) (?:requests? )?\((\d[\d,]*) cases?\)"


def figures(text, pattern):
    match = re.search(pattern, text)
    if not match:
        return (0, 0)
    return tuple(int(x.replace(",", "")) for x in match.groups())


def carried_locations():
    with REGISTER.open() as stream:
        return {r["Location"] for r in csv.DictReader(stream) if r["CON02"].startswith("carries")}


def reference_counts():
    expected = {}
    direct = None
    with REGISTER.open() as stream:
        for row in csv.DictReader(stream):
            text = row["CON01"]
            if row["Location"] == "validation/references/t4_i6":
                direct = row
            if not text.startswith("Counted"):
                continue
            path = row["Location"]
            package = path if path.startswith("fixtures/") else path.split("/")[-1]
            counts = {g: figures(text, g + r" [^;]*? " + PAIR) for g in GROUPS[:4]}
            if package == "fixtures/reference_system":
                counts["G1"] = figures(text, PAIR)
            counts["none"] = figures(text, r"under every answer: " + PAIR)
            counts["dense only"] = figures(text, PAIR + " solved in dense mode only refuse")
            for token, category in (("declaring", "declared control"), ("pressure-free", "undeclared control")):
                counts[category] = figures(text, PAIR + " " + token)
            above = re.search(r"(\d+) (?:further census )?requests? (?:are )?refused before any result", text)
            counts["before result"] = int(above[1]) if above else 0
            counts["bound"] = tuple(sum(counts[g][i] for g in GROUPS[:3]) for i in (0, 1))
            expected[package] = counts

    if len(expected) != 47:
        raise ValueError(f"unexpected number of packages: {len(expected)}")
    section = " ".join(DECOMPOSITION.read_text().split("**Four groups of requests")[1]
                       .split("**The risky cases.")[0].split())
    groups = section.split("**The bound set")[0]
    totals = {g: figures(groups, rf"\*\*{g}, .*?: ([\d,]+) requests, ([\d,]+) cases") for g in GROUPS[:4]}
    totals["none"] = figures(section, r"as are the " + PAIR)
    totals["bound"] = figures(section, "G3: " + PAIR)
    for key, pattern in (("dense only", r"(\d+) requests that solve only in dense"),
                         ("declared control", r"(\d+) declaring and"),
                         ("undeclared control", r"(\d+) pressure-free refusal controls"),
                         ("before result", r"at least (\d+) requests refused before any result")):
        totals[key] = int(re.search(pattern, section)[1])
    if not all(totals[k][0] for k in (*GROUPS, "bound")):
        raise ValueError("cannot read section 11")
    # The historical table assigned no requests to this direct-kernel
    # package. The public upper-level tests exercised five as well.
    if not direct or not direct["CON01"].startswith("direct-kernel:") or direct["CON02"] != "carries":
        raise ValueError("reconcile the changed T4-I6 classification")
    expected["t4_i6"] = {"none": (0, 0), "bound": (0, 0)}
    expected["all"] = totals
    return expected


def report(data=DATA, details=False):
    expected = reference_counts()
    observed = defaultdict(lambda: defaultdict(dict))
    for row in inventory(data):
        if not row["packages"]:
            continue
        category = row.get("group") or row["reason"]
        count = len(row["request"]["model"]["load_cases"])
        # Raw refusals before typed capture and later value refusals of a
        # typed input are different populations. CE2 occurs in both.
        if category == "typed only":
            category = "undeclared control" if row["origin"] == "none" else "declared control"
        for p in [*row["packages"], "all"]:
            observed[p][category][row["id"]] = count
            if category in GROUPS[:3]:
                observed[p]["bound"][row["id"]] = count
    for event in lines(data / "calls.jsonl.gz"):
        if event["request"] is None and event["packages"]:
            for package in [*event["packages"], "all"]:
                observed[package]["before result"][event["input"]] = 0

    for package in observed.keys() - expected.keys():
        raise ValueError(f"unregistered package {package}")
    misses = {}
    for package, counts in expected.items():
        refusals = observed[package]["runner refusal"]
        if refusals:
            print(package, "typed inputs refused by value runner", len(refusals))
            if details:
                print(*sorted(refusals))
        for name, old in counts.items():
            members = observed[package][name]
            new = (len(members), sum(members.values())) if isinstance(old, tuple) else len(members)
            if new != old:
                misses[f"{package}/{name}"] = [old, new]
                if details:
                    print(package, name, "IDs", *sorted(members))
            if package == "all" or new != old:
                print(package, name, old, "->", new)
    return json.loads(json.dumps(misses))


if __name__ == "__main__":
    import sys
    # A difference remains visible even when it has been investigated.
    actual = report(details="--details" in sys.argv)
    if actual != json.loads((DATA / "differences.json").read_text()):
        raise SystemExit("Census differences changed")
    print(json.dumps({"passed": len(reference_counts()), "failed": 0, "skipped": 0}))
