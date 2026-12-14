"""Show the ordinary typed answers behind the two recorded source-recovery publications."""
import json

from product.reference.archive import encode, inventory, recorded_cases
from product.reference.comparison import compare_expected
from product.reference.raw.sources import MODES
from .expected.population import require
from .expected.systems import t3
from .expected.systems.system_common import Observations, ref


def requests(data):
    """Check the recorded paths against the independent inventory of differing entries."""
    recovered = {c["request"] for c in recorded_cases(data=data) if c["path"].get("recovery_method")}
    differences = json.loads((data / "entries.json").read_bytes())
    require(len(recovered) == 2 and recovered == {k for k, r in differences.items() if "values" in r},
            "unreconciled source-recovery requests")
    rows = [r for r in inventory(data) if r["id"] in recovered]
    require({r["id"] for r in rows} == recovered and len(rows) == len(recovered),
            "missing or duplicate source-recovery input")
    return rows


def reading(expected, observed):
    result = compare_expected(expected, observed)
    require(not result.issues and len(result.measurements) == len(expected["values"]) == 28,
            f"{expected['request']}: incomplete comparison behind source recovery")
    return {
        "largest_use": max(float(m.error / m.allowance) for m in result.measurements),
        "misses": {m.result: m.actual for m in result.measurements if not m.passed},
    }


def compare(builds):
    """Measure both entries in both modes without using the typed test as a product result."""
    first, second = builds
    table = ref("t3_r1/REFERENCES")["cases"]
    checks = []
    for item in requests(second.root / "product/reference/baseline"):
        data = encode(item["request"])
        for mode in MODES.values():
            answers = {}
            for entry in ("value", "typed"):
                left, right = [b.call(entry, data, mode) for b in (first, second)]
                require(left == right, f"{item['id']} {entry} {mode}: changed source-recovery trial")
                payload = json.loads(right)
                envelope = payload[1]["Ok"] if entry == "value" else payload
                (expected, (observed,)), = t3.cases(item, [Observations(envelope)], table)
                answers[entry] = reading(expected, observed)
            require(not answers["value"]["misses"], f"{item['id']}: source-recovered answer missed")
            checks.append(dict(request=item["id"], reference=expected["reference"], mode=mode, **answers))
    return checks
