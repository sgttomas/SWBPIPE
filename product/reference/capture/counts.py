"""VER-002. Preserve the audit comparison and check the corrected census."""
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


# Register cells count complete inputs and cases, except the two refusal
# columns which count distinct inputs before and after typed capture.
COLUMNS = {
    "G1": "G1", "G2": "G2", "G3": "G3", "G4": "G4", "Bound": "bound",
    "Undeclared": "none", "DenseOnly": "dense only",
    "DeclaringControls": "declared control", "UndeclaredControls": "undeclared control",
    "RawRefusals": "before result", "ValueRefusals": "runner refusal",
}


def current_counts(groups):
    """Render from the inventory, never from the disclosed differences."""
    result = {}
    for column, category in COLUMNS.items():
        members = groups.get(category, {})
        result[column] = str(len(members))
        if column not in ("RawRefusals", "ValueRefusals"):
            result[column] += f"/{sum(members.values())}"
    return result


def package_name(path):
    return path if path.startswith("fixtures/") else path.split("/")[-1]


def check_packages(rows, observed):
    unseen = set(observed) - {"all"}
    for row in rows:
        path = row["Location"]
        package = package_name(path)
        counted = row["CON01"].startswith("Counted") or path == "validation/references/t4_i6"
        if not counted:
            if any(row[k] != "" for k in COLUMNS):
                raise ValueError(f"{path}: unexpected request counts")
            continue
        if package not in unseen or not row["CON02"].startswith("carries"):
            raise ValueError(f"{path}: absent, duplicate or excluded package")
        unseen.remove(package)
        for column, actual in current_counts(observed[package]).items():
            if row[column] != actual:
                raise ValueError(f"{path}/{column}: register {row[column]!r}, observed {actual}")
    if unseen:
        raise ValueError(f"missing census rows: {sorted(unseen)}")


def global_counts(document, groups, other):
    """Read both columns of the section 11 table. Return the old comparison targets."""
    section = document.partition("## 11.")[2].partition("## 12.")[0]
    header = "| Population | Original audit | Reproduction |"
    if section.count(header) != 1:
        raise ValueError("missing or duplicate census table")
    table = section.split(header)[1].strip().split("\n\n", 1)[0].splitlines()[1:]
    solved = {g: (len(groups[g]), sum(groups[g].values())) for g in (*GROUPS, "bound")}
    solved["expected only"] = tuple(sum(pair) for pair in zip(solved["G4"], solved["none"]))
    controls = ("dense only", "declared control", "undeclared control", "before result", "runner refusal")
    actual = {**solved, **{k: len(groups[k]) for k in controls}, **other}
    original = {}
    for line in table:
        name, old, current = (cell.strip() for cell in line.strip("|").split("|"))
        if name not in actual:
            raise ValueError(f"unknown or duplicate census row: {name}")
        observed = actual.pop(name)
        rendered = "/".join(f"{n:,}" for n in observed) if isinstance(observed, tuple) else f"{observed:,}"
        if current != rendered:
            raise ValueError(f"section 11/{name}: {current}, observed {rendered}")
        if name in other or name == "runner refusal":
            if old != "—":
                raise ValueError(f"no original count for {name}")
        elif name in solved:
            requests, cases = old.replace(",", "").split("/")
            original[name] = (int(requests), int(cases))
        else:
            original[name] = int(old.replace(",", ""))
    if actual:
        raise ValueError(f"missing census rows: {sorted(actual)}")
    if original.pop("expected only") != tuple(sum(pair) for pair in zip(original["G4"], original["none"])):
        raise ValueError("inconsistent audit total outside the bound set")
    return original


def reference_counts(rows, totals):
    """Reconstruct the original audit targets for the immutable differences file."""
    expected = {}
    direct = None
    for row in rows:
        text = row["CON01"]
        if row["Location"] == "validation/references/t4_i6":
            direct = row
        if not text.startswith("Counted"):
            continue
        path = row["Location"]
        package = package_name(path)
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
    # The historical table assigned no requests to this direct-kernel
    # package. The public upper-level tests exercised five as well.
    if not direct or not direct["CON01"].startswith("direct-kernel:") or direct["CON02"] != "carries":
        raise ValueError("reconcile the changed T4-I6 classification")
    expected["t4_i6"] = {"none": (0, 0), "bound": (0, 0)}
    expected["all"] = totals
    return expected


def check_summaries(document, observed):
    # Package counts include shared requests once per consumer. R-1 does not.
    text = " ".join(document.split())
    packages = [g["bound"] for key, g in observed.items() if key != "all"]
    outside = [observed["all"][k] for k in ("G4", "none")]
    for label, sets in (("The bound package sum is", packages),
                        ("the reproduced set outside CON-01 is", outside)):
        requests = sum(len(s) for s in sets)
        cases = sum(sum(s.values()) for s in sets)
        phrase = f"{label} {requests:,} requests ({cases:,} cases)"
        if text.count(label) != 1 or phrase not in text:
            raise ValueError(f"expected {phrase}")


def compare(data, details):
    declaring, undeclared, incomplete = [], [], []
    typed_only = set()
    typed_calls = 0
    incidental = set()
    observed = defaultdict(lambda: defaultdict(dict))
    for row in inventory(data):
        if not row["packages"]:
            continue
        category = row.get("group") or row["reason"]
        count = len(row["request"]["model"]["load_cases"])
        # Raw refusals before typed capture and later value refusals of a
        # typed input are different populations. CE2 occurs in both.
        if category == "runner refusal":
            if row["typed"] == "MECHANICS_SOLVED":
                target = undeclared if row["origin"] == "none" else declaring
                target.append(count)
            elif row["typed"] == "MODEL_INCOMPLETE":
                incomplete.append(row["id"])
            else:
                raise ValueError(f"unclassified typed outcome for {row['id']}")
        if category == "typed only":
            typed_only.add(row["id"])
            category = "undeclared control" if row["origin"] == "none" else "declared control"
        for p in [*row["packages"], "all"]:
            observed[p][category][row["id"]] = count
            if category in GROUPS[:3]:
                observed[p]["bound"][row["id"]] = count
    for event in lines(data / "calls.jsonl.gz"):
        if event["request"] in typed_only:
            typed_calls += 1
        if event["request"] is None and not event["packages"]:
            incidental.add(event["input"])
        if event["request"] is None and event["packages"]:
            for package in [*event["packages"], "all"]:
                observed[package]["before result"][event["input"]] = 0

    with REGISTER.open() as stream:
        rows = list(csv.DictReader(stream))
    check_packages(rows, observed)
    document = DECOMPOSITION.read_text()
    totals = global_counts(document, observed["all"], {
        "typed success declaring": (len(declaring), sum(declaring)),
        "typed success undeclared": (len(undeclared), sum(undeclared)),
        "typed incomplete": len(incomplete),
        "incidental raw": len(incidental),
        "typed only": len(typed_only),
        "typed calls": typed_calls,
        "linked refusals": len(json.loads((data / "refusal-links.json").read_text())),
    })
    check_summaries(document, observed)
    expected = reference_counts(rows, totals)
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
    return json.loads(json.dumps(misses)), len(expected)


def report(data=DATA, details=False):
    # record.produce serializes just the comparison with the original audit.
    return compare(data, details)[0]


if __name__ == "__main__":
    import sys
    # A difference remains visible even when it has been investigated.
    actual, checked = compare(DATA, details="--details" in sys.argv)
    if actual != json.loads((DATA / "differences.json").read_text()):
        raise SystemExit("Census differences changed")
    print(json.dumps({"passed": checked, "failed": 0, "skipped": 0}))
