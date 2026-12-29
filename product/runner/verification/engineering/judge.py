"""Keep unchanged misses separate from product agreement."""

from dataclasses import dataclass, field
import math
import struct

from product.reference.archive import encode
from product.reference.comparison import compare_change, compare_expected
from ..expected.population import require

KINDS = {"N": "force", "N*m": "moment", "m": "displacement", "rad": "rotation", "Pa": "stress",
         "N/m": "force_per_length"}


def bits(number):
    require(type(number) in (int, float) and math.isfinite(number), f"invalid reading {number}")
    return struct.pack(">d", number).hex()


@dataclass
class Reading:
    expected: dict = field(default_factory=dict)
    actual: dict = field(default_factory=dict)
    original: dict = field(default_factory=dict)
    states: dict = field(default_factory=dict)
    expected_states: dict = field(default_factory=dict)

    def add(self, key, unit, target, value, *, source=None, origin="solved", band=None):
        require(key not in self.expected, f"duplicate reading {key}")
        bits(target)
        bits(value)
        row = dict(id=key, unit=unit, kind=KINDS[unit])
        if band is not None:
            row.update(kind="station", origin="stress_place", criterion=band)
        self.expected[key] = dict(row, value=target, origin=row.get("origin", origin))
        self.actual[key] = dict(row, value=value)
        self.original[key] = source if source is not None else dict(value=value, unit=unit, bits=bits(value))

    def vector(self, key, unit, target, values, **options):
        require(len(target) == len(values) == 3, f"{key} needs three components")
        for axis, wanted, observed in zip("xyz", target, values, strict=True):
            self.add(f"{key}.{axis}", unit, wanted, observed, **options)

    def evidence(self, key):
        row = self.actual[key]
        return dict(value=row["value"], unit=row["unit"], bits=bits(row["value"]),
                    publication=self.original[key])


def judge(address, old, new, count):
    """Return both readings for every miss, including a later resolution."""
    require(new is not None, f"lost solve {address}")
    for side in (new,) if old is None else (old, new):
        require(len(side.expected) == count and side.expected.keys() == side.actual.keys() == side.original.keys(),
                f"missing results {address}")
    target = old if old is not None else new
    require(encode(target.expected) == encode(new.expected) and target.expected_states == new.expected_states,
            f"changed expectation {address}")
    expected = dict(**address, values=list(target.expected.values()), states=target.expected_states)

    def actual(group):
        return dict(**address, solved=True, values=list(group.actual.values()), states=group.states)

    if old is None:
        result = compare_expected(expected, actual(new))
        require(result.passed and len(result.measurements) == count,
                f"newly available result missed {address} {result.failures[:2]}")
        return []
    pair = compare_change(expected, actual(old), actual(new))
    for report in (pair.base, pair.head):
        require(not report.issues and len(report.measurements) == count, f"{address} {report.issues}")
    earlier = {m.result: m for m in pair.base.measurements}
    misses = []
    for measurement in pair.head.measurements:
        key = measurement.result
        prior = earlier[key]
        if prior.passed and measurement.passed:
            continue
        before, after = old.evidence(key), new.evidence(key)
        if not measurement.passed:
            require(not prior.passed, f"new miss {address} {key} {after}")
            require(prior.criterion == measurement.criterion and before["publication"]
                    and encode(before) == encode(after) and old.states == new.states,
                    f"changed inherited miss {address} {key} {before} -> {after}")
        misses.append(dict(**address, result=key, expected=target.expected[key]["value"],
                           criterion=measurement.criterion, base=before, head=after,
                           states=new.states, met=measurement.passed))
    return misses
