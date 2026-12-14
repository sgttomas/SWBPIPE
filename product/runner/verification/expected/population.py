"""Freeze the request affiliations and direct selectors independently of solver output."""

import csv
from collections import Counter
from dataclasses import asdict
from hashlib import sha256

from product.reference.archive import DATA, identity, inventory
from product.reference.direct.inventory import REFERENCE
from product.reference.direct.inventory import inventory as fixtures

DIRECT = {"t4_i6": 171, "t4_i9": 79, "mechanics": 24, "nonlinear": 28, "numerical_robustness": 213}
FIRST = {
    "annular_bend_elasticity": "DEL-03-01 thin bend inputs; no identified exact semicircle remedy",
    "friction_lift_off_normal": "DEL-03-01 contact operands",
    "kd5_gap": "DEL-03-01 gap operands",
    "rt_a3_friction_pressure": "DEL-03-01 pressure shoe operands",
    "exact_difference_basis": "DEL-03-01 operands; DEL-04-01 AC-022 product subtraction",
    "exact_difference_basis_completed": "DEL-03-01 operands; DEL-04-01 AC-022 product subtraction",
    "snubber_static": "DEL-03-05 AC-001, VER-001",
}
REQUESTS = "e9b68afce66a8b1cdb62888d46791050c36146f2950c4c243eecbc6624ef5767"
FIXTURES = "e884ee64cadb1a1c8a6d23f44fd054491d1fc03f1b4833819b45f701e9d5decc"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def direct_inventory(rows):
    addresses = [(r.source, r.selector, r.name, r.expected) for r in rows]
    require(len(set(addresses)) == len(rows), "duplicate direct fixture")
    require(Counter(r.source.split("/")[2] for r in rows) == DIRECT, "direct population changed")
    require(identity([asdict(r) for r in rows]) == FIXTURES, "direct identity, criterion or selector changed")
    rf = [f for f in rows if f.k4src_sha256]
    require(
        len(rf) == 213 and len({f.name for f in rf}) == 213 and len({f.source for f in rf}) == 10,
        "wrong robustness inputs",
    )
    require(sum(bool(f.model_sha256) for f in rf) == 12, "incomplete generated population")
    require(
        Counter(f.name.split("-")[1] for f in rf if f.parity_only) == {"LARGE": 12, "MECH": 6},
        "wrong parity subset",
    )
    return rows


def requests():
    require(
        sha256((DATA / "requests.jsonl.gz").read_bytes()).hexdigest() == REQUESTS,
        "request inventory differs from the frozen capture",
    )
    seen = set()
    for row in inventory():
        key = row["id"]
        require(identity(row["request"]) == key and key not in seen, "changed or duplicate request " + key)
        seen.add(key)
        yield row
    require(len(seen) == 4617, "incomplete request inventory")


def carried():
    path = REFERENCE.parents[1] / "execution/_Decomposition/ReferenceClassification.csv"
    with path.open(encoding="utf-8", newline="") as f:
        rows = [
            dict(
                line=i, location=r["Location"], scope=r["CON02"], basis=r["Reason"], requirements=r["BearsOn"]
            )
            for i, r in enumerate(csv.DictReader(f), 2)
            if r["CON02"].startswith("carries")
        ]
    require(len({r["location"] for r in rows}) == len(rows) == 69, "carried locations differ")
    return rows


def freeze():
    members = []
    for r in requests():
        members.append(
            {
                k: r[k]
                for k in (
                    "id",
                    "packages",
                    "origin",
                    "group",
                    "outcome",
                    "reason",
                    "typed",
                    "dense",
                    "replay",
                )
                if k in r
            }
        )
    solved = [r for r in members if r.get("group")]
    affiliations = Counter(p for r in solved for p in r["packages"])
    require(
        len(solved) == 3147 and len(affiliations) == 48 and affiliations.total() == 3149,
        "solved request affiliations differ",
    )
    require(affiliations["t4_i6"] == 5, "missing undeclared elbow inputs")
    sources = carried()
    for r in sources:
        name = r["location"]
        package = name if name.startswith("fixtures/") else name.split("/")[-1]
        r["solved_requests"] = 0 if "/hand_calcs/" in name else affiliations[package]
        if package in FIRST:
            r["first"] = FIRST[package]
    require(sum(r["solved_requests"] for r in sources) == 3149, "unmapped reference")
    return dict(
        obligations=obligations(),
        criteria=criteria(sources),
        requests=members,
        affiliations=dict(affiliations),
        locations=sources,
        direct=[asdict(r) for r in direct_inventory(list(fixtures()))],
    )


def obligations():
    """Count fixed reference sites independently of measurements or published responses."""
    from . import components, hanger, loads
    from .combination import check as combination
    from .fittings.check import FAMILIES, SITES
    from .support import check as support
    from .systems import check as systems

    def blocks(table):
        return {k: dict(groups=n, values=m) for k, (n, m) in table.items()}

    return dict(
        components={k: dict(requests=n, cases=m, values=v) for k, (n, m, v) in components.COUNTS.items()},
        loads={
            k: dict(cases=c, source_rows=v, requests=r, solved_cases=s)
            for k, (c, v, r, s) in loads.EXPECTED.items()
        },
        fittings=blocks(dict(zip(FAMILIES, SITES, strict=True))),
        combinations=blocks(combination.OBLIGATIONS),
        supports={
            k: dict(comparisons=n, measurements=m, states=s, variants=v, range_endpoints=b)
            for k, (n, m, s, v, b) in support.EXPECTED.items()
        },
        systems=blocks(systems.OBLIGATIONS),
        hanger=blocks(hanger.OBLIGATIONS),
        direct=DIRECT,
        undeclared_elbows=dict(requests=5, values=45),
        numerical_integrity=dict(requests=9, values=21),
        physics_audit_regression=dict(requests=14, cases=17, combinations=2, values_per_entry=72),
        alternate=dict(dense_only=3, runner_refusals=33, typed_solved=28, typed_incomplete=5),
    )


def criteria(sources):
    """Join each retired standing or machinery clause to the carried classification."""
    path = REFERENCE / "criteria/README.md"
    text = path.read_text()
    section = text.split("### Where the product supplied the error bound")[1].split("## Physical effects")[0]
    by_name = {r["location"].split("/")[-1]: r for r in sources if "DL-50" in r["basis"]}
    named = {}
    for line in section.splitlines():
        if line.startswith("| `"):
            _, label, rule, _ = line.split("|")
            name = label.strip(" `")
            named[name] = dict(classification=by_name[name]["line"], clause=rule.strip())
    require(len(named) == 9 and named.keys() == by_name.keys(), "changed criteria population")
    return dict(
        named=named,
        other_clauses=section.split("The following additional clauses and limits also apply.")[1].strip(),
        source="product/reference/criteria/README.md",
        retained="CON-02 per case or combination. Keep stated stress-location, non-solve and supplied-case criteria.",
        removed_gate="Runner standing alone no longer withholds a document. Compare the actual mechanics and verify the document separately.",
    )
