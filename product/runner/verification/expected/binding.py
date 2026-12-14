"""Keep scale and identity checks outside the generic numerical comparator."""

from contextlib import contextmanager
from contextvars import ContextVar
import math
import re
import struct

from .population import require

SI = {
    "force": {"N"},
    "moment": {"N*m", "N·m", "N-m"},
    "stress": {"Pa"},
    "displacement": {"m"},
    "rotation": {"rad"},
    "temperature_change": {"K"},
    "intensity": {"N/m"},
    "force_per_length": {"N/m"},
    "line_load": {"N/m"},
    "linear_stiffness": {"N/m"},
    "mass_per_length": {"kg/m"},
    "area": {"m2", "m^2"},
    "section_modulus": {"m3", "m^3"},
    "section_inertia": {"m4", "m^4"},
    "second_moment_area": {"m^4"},
    "thermal_expansion_coefficient": {"1/K"},
    "station_fraction": {None},
    "lift_off_factor": {None},
    "direction": {None},
    "fraction": {None},
    "shear_factor": {None},
    "count": {"count"},
    "ratio": {"ratio"},
}


def check_unit(row):
    kind = row["kind"]
    allowed = SI.get(kind, set())
    if kind.startswith("stiffness:"):
        unit = kind.split(":", 1)[1]
        allowed = {unit} & {"N/m", "N/rad", "N*m/m", "N*m/rad"}
    if kind.startswith("material/"):
        field = kind.split("/")[-1]
        if field in ("E_Pa", "selected_E_pa", "derived_G_pa"):
            allowed = {"Pa"}
        if field in ("temperature_K", "operating_temperature_k", "material_selection_temperature_k"):
            allowed = {"K"}
        if field in ("nu", "selected_nu", "thermal_strain", "total_eigenstrain", "interpolation_fraction"):
            allowed = {None}
    require(
        "unit" in row and row["unit"] in allowed, f"{row['id']}: non-SI or unknown {kind} {row.get('unit')}"
    )


def address(case):
    key = (case["request"], case["case"], case.get("combination", False))
    require(
        all(isinstance(v, str) and v for v in key[:2]) and isinstance(key[2], bool),
        "incomplete comparison address",
    )
    return key


def validate(expected, *observed):
    key = address(expected)
    for case in (expected, *observed):
        require(address(case) == key, "mixed requests, cases or combinations")
        require(case.get("reference", expected["reference"]) == expected["reference"], "mixed references")
        for group in [case, *case.get("readings", [])]:
            rows = group["values"]
            require(len({v["id"] for v in rows}) == len(rows), "duplicate result")
            for row in rows:
                check_unit(row)
                for k, v in zip(("request", "case", "combination"), key):
                    require(row.get(k, v) == v, "result from another " + k)


def readings(request, case, combination, rows):
    """Reject mixed publication rows before they lose their original basis."""
    result = []
    for row in rows:
        basis = row["basis_ref"]
        require(
            basis["ref_id"] == case and basis["ref_type"] == ("combination" if combination else "load_case"),
            f"{request}: result from a different case or combination",
        )
        result.append(row)
    return result


def published(row):
    """Capture the entry's own numeric representation before any conversion or arithmetic."""
    require(isinstance(row.get("id"), str) and row["id"], "missing publication identity")
    require("unit" in row, f"{row['id']}: missing published unit")
    value = row["value"]
    if type(value) is float and math.isfinite(value):
        representation = {"binary64": struct.pack(">d", value).hex()}
    elif type(value) is int:
        representation = {"integer": str(value)}
    else:
        raise ValueError(f"{row['id']}: expected a finite published number")
    return dict(id=row["id"], unit=row["unit"], **representation)


def direct(row):
    """Use only for quantities read unchanged in the entry's own unit."""
    return dict(row, published=[published(row)])


def generated_load(record, unit):
    """Read the stored force or couple at its original load identity."""
    field = {"N": "value_N", "N*m": "value_N_m"}[unit]
    require({"value_N", "value_N_m"}.intersection(record) == {field}, "wrong generated load quantity")
    (number,) = struct.unpack(">d", bytes.fromhex(record[field]))
    return dict(id=record["load_id"], unit=unit, value=number)


def publication(row):
    """A digest of missing evidence on both sides cannot prove exact preservation."""
    raw = row.get("published")
    require(isinstance(raw, list) and raw, f"{row['id']}: missing publication")
    for item in raw:
        require(
            isinstance(item, dict) and isinstance(item.get("id"), str) and item["id"].strip(),
            f"{row['id']}: missing publication identity",
        )
        unit = item.get("unit")
        unitless = unit is None and row["unit"] is None
        require(
            "unit" in item and (unitless or isinstance(unit, str) and unit.strip()),
            f"{row['id']}: missing published unit",
        )
        if "binary64" in item:
            bits = item["binary64"]
            require(
                set(item) == {"id", "unit", "binary64"}
                and isinstance(bits, str)
                and re.fullmatch("[0-9a-f]{16}", bits)
                and math.isfinite(struct.unpack(">d", bytes.fromhex(bits))[0]),
                f"{row['id']}: invalid published bits",
            )
        else:
            require(
                set(item) == {"id", "unit", "integer"}
                and isinstance(item["integer"], str)
                and re.fullmatch(r"0|-?[1-9][0-9]*", item["integer"]),
                f"{row['id']}: invalid integer",
            )
    return raw


# Why: One derived value can read several rows across multiple load cases or models.
_sources = ContextVar("publication_sources", default=None)


@contextmanager
def capture():
    """Collect source rows for exactly one reading, restoring the caller even on refusal."""
    rows = []
    token = _sources.set(rows)
    try:
        yield rows
    finally:
        _sources.reset(token)


def source(row):
    """Record the original number while selecting it, before the reader transforms it."""
    active = _sources.get()
    if active is not None:
        active.append(published(row))
    return row


def field(key, unit, value):
    """Capture a scalar identified by its field in a structured publication."""
    return source(dict(id=key, unit=unit, value=value))["value"]


def sources(observation, result):
    rows = [v for v in observation["values"] if v["id"] == result]
    return rows[0].get("published") if len(rows) == 1 else None
