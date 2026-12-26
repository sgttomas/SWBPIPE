"""Replay the dense S6 packet and both operands of CE2's typed large-factor exercise."""

from pathlib import Path

from product.reference import frozen
from product.reference.archive import DATA, identity, inventory, lines

from .common import Compare, reference, require
from .effort import add_block, pressure_set
from .special import s6_inputs, support_values

HERE = Path(__file__).resolve().parent
CE = "rt_a3_constant_effort"
S6 = "rt_a3_s6"
IDS = {
    CE: "52ef2c24efc36e00ae62bf5874e3fdab3ed061e1cf655be95e63efa9926404a8",
    S6: "bd455dfeb9fbc2a8bdf7b5f42806129edcfcacdd0fd2ddc5135b1622e71bba28",
}
RAW = "c7130febead2f826b11bce1da71bee63c1c06c9be0ce02eb134119ba8a52e076"
VALUE = "7b8dbabf271cd6adbea985952e73db00488fe3a5f434b59febce7cc32390d98f"


def confirm_origins(items):
    packet = frozen.inventory()[CE]
    require(
        packet["label"] == "CE2"
        and packet["combination"] == 8
        and packet["stated"]["exact_factor_sum"] == "0",
        CE,
    )
    for mode in ("DenseScrutiny", "SparseInteractive"):
        require(
            packet["original_inputs"]["typed"][mode] == IDS[CE]
            and packet["original_inputs"]["value"][mode] == VALUE,
            CE,
            mode,
        )
    (spec,) = items[CE]["request"]["model"]["combinations"]
    require(
        spec["id"] == "combination:ce2-p53"
        and [(x["load_case"], x["factor"]) for x in spec["terms"]]
        == [("case:A", 2**53), ("case:B", -(2**53))],
        CE,
        spec,
    )
    require(s6_inputs(S6, reference(S6))[IDS[S6]] == {("ls1_a1", None)}, S6)
    actual = [r for r in lines(DATA / "calls.jsonl.gz") if r["request"] == IDS[S6]]
    require(
        len(actual) == 2 and {r["mode"] for r in actual} == {"DenseScrutiny", "SparseInteractive"},
        S6,
        "original modes",
    )
    for call in actual:
        require(
            call["input"] == RAW
            and call["entry"] == "value"
            and call["test"] == "committed_nonlinear_documents_publish_untouched"
            and call["site"] == "tests/support_law_gate.rs:23",
            S6,
            "original caller",
        )
        require(
            call["outcome"]["mechanics"]
            == ("MECHANICS_SOLVED" if call["mode"] == "DenseScrutiny" else "MODEL_INCOMPLETE"),
            S6,
            "outcome",
        )
    for call in lines(DATA / "calls.jsonl.gz"):
        if call["test"] != frozen.CE_TEST:
            continue
        if call["entry"] == "typed":
            require(
                call["site"] == "tests/rt_a3_constant_effort_references.rs:853"
                and call["outcome"]["mechanics"] == "MECHANICS_SOLVED",
                CE,
                call["mode"],
            )
        else:
            require(
                call["outcome"]["error"].startswith("CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT"),
                CE,
                call["mode"],
            )
    for name, item in items.items():
        require(
            identity(item["request"]) == IDS[name] and item["packages"] == [name] and "group" not in item,
            name,
        )


def replay(pkg, item, manifest, answers, *, observe=Compare):
    mode = manifest["supplement_mode"]
    require(mode == ("dense_scrutiny" if pkg == S6 else "sparse_interactive"), pkg, mode)
    outputs = answers[item["id"]]
    cases = {c["id"] for c in item["request"]["model"]["load_cases"]}
    for env in outputs:
        rows = env["results"]
        require(len(rows) == int(manifest["rows"]) and len({x["id"] for x in rows}) == len(rows), pkg, "rows")
        require(
            env["status"]["mechanics"] == manifest["supplement_outcome"] == "MECHANICS_SOLVED",
            pkg,
            "outcome",
        )
        require(
            {q["basis_ref"]["ref_id"] for q in rows if q.get("basis_ref", {}).get("ref_type") == "load_case"}
            == cases,
            pkg,
            "cases",
        )
    print(
        pkg,
        IDS[pkg],
        mode,
        len(rows),
        "rows",
        len(cases),
        "cases",
        manifest.get("current_sha256", manifest.get("paired_sha256")),
    )
    if pkg == S6:
        ref = reference(pkg)["requests"]["ls1_a1"]["cases"]
        require(
            cases - set(ref) == {"load:BOUNDARY", "load:ROT-BOUNDARY"} and len(ref) == 4,
            pkg,
            "S6 population",
        )
        for key, record in ref.items():
            states = {s: {"inactive": 0, "active": 1}[v] for s, v in record["states"].items()}
            c = Compare(pkg, "ls1_a1", item, outputs, key, states)
            support_values(c, record, item)
            yield c
        print("S6 boundary cases have no S6 expected packet", sorted(cases - set(ref)))
    else:
        ref = reference(pkg)["cases"][10]
        require(cases == {"case:A", "case:B"}, pkg, "case identities")
        for e in outputs:
            require(
                not any(q.get("basis_ref", {}).get("ref_id") == "combination:ce2-p53" for q in e["results"]),
                pkg,
                "unexpected combination publication",
            )
            (gate,) = [
                g["gate"]
                for g in e["contract_evidence"]["exact_combinations"]
                if g["combination_id"] == "combination:ce2-p53"
            ]
            require(
                gate == {"withheld": True, "reason": "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE"},
                pkg,
                "gate parity",
            )
        for key in ("A", "B"):
            c = observe(pkg, "CE2", item, outputs, "case:" + key)
            add_block(
                c,
                ref,
                ref["results"]["case_" + key],
                pressure_set(ref["inputs"]["load_cases"][key]),
                True,
            )
            yield c
        print("CE2 typed publication absent for combination:ce2-p53")


def check(manifest, answers, *, observe=Compare):
    rows = [r for r in manifest if r["packages"] in IDS]
    require(len(rows) == 2 and {r["request"] for r in rows} == set(IDS.values()), "supplement population")
    items = {i["packages"][0]: i for i in inventory() if i["id"] in IDS.values()}
    confirm_origins(items)
    for row in rows:
        pkg = row["packages"]
        jobs = list(replay(pkg, items[pkg], row, answers, observe=observe))
        require(
            [len(c.expected["values"]) for c in jobs] == ([53, 71] if pkg == CE else [31] * 4),
            pkg,
            "missing reference value",
        )
        require(sum(len(c.expected["states"]) for c in jobs) == (0 if pkg == CE else 4), pkg, "missing state")
        for c in jobs:
            c.verify(adverse=True)
