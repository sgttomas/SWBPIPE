"""Compare every independent robustness row against fresh kernel observations."""

import json
import math
import struct
from copy import deepcopy
from decimal import Decimal
from fractions import Fraction
from pathlib import Path

from product.reference.direct.inventory import REFERENCE, ROBUST, SOLVE

from .generate import private_models
from . import deferred
from .binding import published
from .live import agreed, judge
from .population import require
from .runtime import HERE

SUITE = Path(ROBUST).parent
UNITS = {
    "translation": ("displacement", "m"),
    "extension": ("displacement", "m"),
    "rotation": ("rotation", "rad"),
    "twist": ("rotation", "rad"),
    "force": ("force", "N"),
    "moment": ("moment", "N·m"),
}


def build(tool, target):
    root = (tool.root if tool.earlier else tool.root / "product/reference") / SUITE
    folder = target / ("historical" if tool.earlier else "candidate")
    folder.mkdir()
    names = ["serde_json", "open_pipe_stress_frame_kernel"]
    bindings = "use crate::cases;\n"
    if tool.earlier:
        names.extend(["open_pipe_stress_sparse_direct", "open_pipe_stress_nonlinear_integration"])
    else:
        bindings += "use open_pipe_stress_frame_kernel::open_pipe_stress_sparse_direct;\n"
        bindings += "use open_pipe_stress_frame_kernel::open_pipe_stress_nonlinear_integration;\n"
    main = []
    for module in ("sha256", "exact", "cases", "parity"):
        rel = Path("src") / (module + ".rs")
        source = root / rel
        require(source.read_bytes() == (REFERENCE / SUITE / rel).read_bytes(), f"changed RF reader {module}")
        if module == "parity":
            # Why: the frozen input builder is private to the parity module.
            original = source.read_text()
            source = folder / "parity.rs"
            source.write_text(
                original + "\n" + bindings + "include!(" + json.dumps(str(HERE / "robustness.rs")) + ");\n"
            )
        main.append(f"#[path={json.dumps(str(source))}] mod {module};")
    driver = folder / "observe.rs"
    driver.write_text("\n".join(main) + "\nfn main(){ parity::drive() }\n")
    return tool.probe(driver, names, folder / "observe", root)


def inputs(fixtures, *tools):
    selected = {f["name"]: f for f in fixtures if f["entry"] == SOLVE}
    seen = set()
    for source in sorted({f["source"] for f in selected.values()}):
        data = (REFERENCE / source).read_bytes()
        for tool in tools:
            root = tool.root if tool.earlier else tool.root / "product/reference"
            require((root / source).read_bytes() == data, f"{source} changed")
        for line, raw in enumerate(data.splitlines(), 1):
            case = json.loads(raw)
            name = case["id"]
            fixture = selected[name]
            require(
                name not in seen
                and (source, str(line), case["k4src_sha256"])
                == (fixture["source"], fixture["selector"], fixture["k4src_sha256"]),
                f"RF identity {name}",
            )
            seen.add(name)
            yield fixture, case, raw
    require(seen == selected.keys() and len(seen) == 213, "RF identities missing")


def convert(case, reading=None):
    require(case["units"] in ("m", "mm"), "unrecognized RF units")
    keys = [r[0] for r in case["rows"]]
    require(len(keys) == len(set(keys)), "duplicate quantity " + case["id"])
    if reading is not None:
        require(reading["id"] == case["id"] and reading["status"] == "solved", "wrong RF solve")
        require(
            not reading["missing"] and set(keys) == reading["observed"].keys(),
            "incomplete RF observations " + case["id"],
        )
    values = []
    for key, decimal, tag, _ in case["rows"]:
        kind, unit = UNITS[tag.split("@")[0]]
        scale = 1000 if case["units"] == "mm" and kind in ("displacement", "moment") else 1
        row = dict(id=key, kind=kind, unit=unit)
        if reading is None:
            row["value"] = Fraction(Decimal(decimal)) / scale
        else:
            raw = struct.unpack(">d", bytes.fromhex(reading["observed"][key]))[0]
            native = unit if scale == 1 else {"displacement": "mm", "moment": "N·mm"}[kind]
            row["published"] = [published(dict(id=key, unit=native, value=raw))]
            row["value"] = raw / scale
        values.append(row)
    return dict(
        reference=SUITE.as_posix(),
        request=case["k4src_sha256"],
        case=case["id"],
        states={},
        values=values,
        solved=True,
    )


def run_pair(tools, programs, large, raw, mode, parity):
    values = [
        json.loads(tool.invoke(program, large, mode, "parity" if parity else "single", data=raw))
        for program, tool in zip(programs, tools, strict=True)
    ]
    for observation in values:
        require(
            observation["id"] == json.loads(raw)["id"] and ("parity" in observation) == parity,
            "RF probe returned a different case or parity set",
        )
    return values


def check(report, tools, fixtures, target, prepared=None):
    programs = [build(t, target) for t in tools]
    large = private_models(target, prepared)
    outcomes = []
    recovered = {}
    outside = json.loads((REFERENCE / ROBUST / "absolute_range_rows.json").read_bytes())
    legacy = json.loads((REFERENCE / ROBUST / "expected_unresolved.json").read_bytes())["entries"]
    for f, case, raw in inputs(fixtures, *tools):
        name = case["id"]
        pair = run_pair(tools, programs, large, raw, "actual", f["parity_only"])
        entry = "RF direct sparse"
        summary = dict(
            case=name,
            source=f["source"],
            line=f["selector"],
            request=f["k4src_sha256"],
            generated=case["model"] is None,
            basis=case["basis"],
            quantities=len(case["rows"]),
            original_adapter=[r.get("reason", r.get("quality")) for r in pair],
            parity=pair[0].get("parity"),
            outside_range=[r["key"] for r in outside if r["case"] == name],
            historical_unresolved=any(r["case"] == name for r in legacy),
        )
        outcomes.append(summary)
        if f["directional_springs"]:
            require(all(r.get("reason") == "a directional spring has no binary64 form" for r in pair), name)
            pair = run_pair(tools, programs, large, raw, "directional", False)
            entry = "RF supplemental directional"
        elif not case["refuse"] and pair[0]["status"] in {"formation", "allowances", "refusal"}:
            # Why: Only a refusal at the direct entry selects a supplementary route, never a measured error.
            require(agreed(pair), name + " changed original sparse outcome")
            summary["direct_sparse"] = pair
            summary["supplementary"] = {}
            for mode in ("scaled", "dense"):
                if mode == "dense" and (case["model"] is None or len(case["model"]["members"]) > 100):
                    break
                trial = run_pair(tools, programs, large, raw, mode, False)
                require(agreed(trial), name + " changed solve_with_force_scaling " + mode)
                summary["supplementary"][mode] = [
                    {k: v for k, v in r.items() if k != "observed"} for r in trial
                ]
                if trial[0]["status"] == "solved":
                    pair = trial
                    require(case["basis"] == "intended" and case["units"] == "m", name + " RF basis")
                    recovered[name] = trial[0]["mode"]
                    entry = "RF solve_with_force_scaling " + trial[0]["mode"]
                    break
        summary["entry"] = entry
        summary["outcomes"] = [
            {k: v for k, v in r.items() if k not in ("observed", "id", "parity")} for r in pair
        ]
        if not agreed(pair):
            report.issues.append(dict(entry=entry, case=name, reason="direct responses differ"))
        if case["refuse"]:
            require(
                not case["rows"] and all(r["status"] == "refusal" for r in pair), name + " required refusal"
            )
            summary["result"] = "required refusal"
        elif any(r["status"] != "solved" for r in pair):
            summary.update(result="unresolved", **deferred.assignment(str(SUITE), name))
            report.absent(str(SUITE), case["k4src_sha256"], name, convert(case)["values"], *pair)
        else:
            change = report.compare(entry, convert(case), *(convert(case, r) for r in pair))
            summary.update(result="measured", misses=len(change.head.failures))
            if name in ("RF-RANGE-CHAIN-E-1000", "RF-RANGE-CONT-E-1000"):
                observations = [convert(case, r) for r in pair]
                exponent = pair[-1]["force_scale_exponent"]
                require(exponent != 0 and change.passed, "missing RF scaling trial")
                keys = ["S.N0.0.MX", "T.M1"] if name.startswith("RF-RANGE-CHAIN") else ["R.S0.UY"]
                for key in keys:
                    wrong = deepcopy(observations[-1])
                    (value,) = [x for x in wrong["values"] if x["id"] == key]
                    value["value"] = math.ldexp(value["value"], exponent)
                    changed = judge(convert(case), *observations[:-1], wrong)
                    require({x.result for x in changed.head.failures} == {key}, "scaled action accepted")
                report.controls.append(dict(entry=entry, case=name, scaled_actions=keys))
            if name == "RF-CHAIN-T-n03-r1e-04":
                controls(case, pair, report)
            if case["family"] == "RF-CANCEL":
                joined = run_pair(tools, programs, large, raw, "ledger", False)
                require(agreed(joined), name + " changed ledger control")
                changes = judge(convert(case), *(convert(case, r) for r in joined))
                summary["ledger_control"] = dict(
                    distinct_assembly=pair[0]["force_rounding_difference"],
                    compared=len(changes.head.measurements),
                    passed=changes.passed,
                )
                if not changes.passed:
                    report.issues.append(dict(case=name, reason="ledger control failed"))
    require(
        len(outcomes) == 213 and sum(bool(r["parity"]) for r in outcomes) == 18,
        "RF fixture or parity omission",
    )
    required = {
        f"RF-RANGE-{family}-{kind}": "sparse_interactive"
        for family in ("CHAIN", "SKEW", "CONT")
        for kind in ("E-1000", "LEF-large")
    }
    required["RF-RANGE-THIN-B"] = "sparse_interactive"
    required["RF-SKEW-T-CANT-OFF-122-r1e-12"] = "dense_scrutiny"
    require(recovered == required, "changed RF supplementary solve population or mode")
    return outcomes


def controls(case, pair, report):
    expected = convert(case)
    records = [convert(case, r) for r in pair]
    after = records[-1]
    require(judge(expected, *records).passed, "RF control must start with agreement")
    subject = "th.N0.RX"
    broken = deepcopy(pair[-1])
    del broken["observed"][subject]
    try:
        convert(case, broken)
    except ValueError as exc:
        require("incomplete RF observations" in str(exc), "wrong omission diagnostic")
    else:
        raise ValueError("RF observation omission accepted")
    for field in ("expected", "observation"):
        changed = deepcopy(expected if field == "expected" else after)
        (item,) = [r for r in changed["values"] if r["id"] == subject]
        item["value"] += 1
        test = judge(changed, *records) if field == "expected" else judge(expected, *records[:-1], changed)
        require(
            not test.passed and {m.result for m in test.head.failures} == {subject},
            "RF perturbation accepted",
        )
    report.controls.append(
        dict(entry="RF", case=case["id"], checks=["omission", "perturbed expectation", "perturbed result"])
    )
