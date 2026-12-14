"""Use the fourteen independently worked hydrotest cases and their applicable rows on related controls."""

from collections import Counter
from decimal import Decimal
from math import fsum

from .system_common import UNITS, compare, one, quantity, require, si

UNITS_TO_KIND = {v: k for k, v in UNITS.items()}
PLACES = ("end_i", "quarter_1", "midspan", "quarter_3", "end_j")
HELD = "springs_and_constant_effort"


def lamé(e, case, pipe, station, component, surface, basis):
    comp = "lame_" + surface + "_" + component + "_stress"
    rows = e.select(case, "pipe_lame_" + component + "_stress_v2", pipe, location=station, component=comp)
    return si(
        one(
            (x for x in rows if "section_basis=" + basis in x["metadata"]["basis"]),
            (case, pipe, station, comp, basis),
        ),
        "stress",
    )


def cases(item, envs, table):
    m = item["request"]["model"]
    supports = {s["id"]: s for s in m["supports"]}
    pipes = {p["id"]: p for p in m["pipe_segments"]}
    positions = {n["id"]: n["position"]["x"] for n in m["nodes"]}
    require(m["project"]["units"]["length"] == "m", "hydrostatic length")
    total_length = max(positions.values()) - min(positions.values())
    states = {s["id"]: "inactive" for s in m["supports"] if s.get("nonlinear")}
    require(set(states) <= {"support:b-gap", "support:b"}, "unknown hydrostatic support")
    for load in m["load_cases"]:
        cid = load["id"]
        test = load.get("test_condition") or {}
        density = (
            one(
                (
                    x["contents_density"]["value"]
                    for s in m.get("condition_sets", [])
                    for x in s["conditions"]
                    if x["key"] == load["condition_use"]["contents_density"]
                ),
                cid,
            )
            if load.get("condition_use")
            else None
        )
        case = cid
        if cid == "HT-4S-TEST":
            case = (
                "HT-4S-TEST-HELD"
                if test.get("held_supports") == HELD
                else ("HT-4S-TEST-NONE" if density == 1015 else "HT-4S-ORDINARY")
            )
        if cid == "HT-4S-OPERATING":
            case = "HT-4S-ORDINARY"
        dry = cid == "HT-4S-DRY"
        data = table[case] if not dry else None
        regions = load.get("pressure_regions", [])
        p = regions[0]["pressure"]["value"] if regions else None
        require(p in (None, 0, 4700000, 7300000) and len(regions) <= 1, cid)
        if regions:
            require(
                regions[0]["pressure"]["unit"] == "Pa" and set(regions[0]["member_pipe_ids"]) == set(pipes),
                cid,
            )
        changed_supports = len(pipes) == 4 and set(supports) - {"support:b-gap"} != {
            "support:" + c for c in "abcde"
        }
        expected = []
        readers = []

        def add(key, kind, value, getter, **extra):
            expected.append(quantity(key, kind, value, **extra))
            readers.append(getter)

        if data and not changed_supports:
            for row in data["rows"]:
                if row["quantity"] == "pressure_stress":
                    continue
                entity, comp = row["id"].split(".")
                kind = UNITS_TO_KIND[row["unit"]]
                if comp == "uz":
                    getter = lambda e, n=entity: e.disp(cid, n, "UZ")
                else:
                    getter = lambda e, s=entity, c=comp: e.reaction(cid, s, c.capitalize())
                add(case + "/" + row["id"], kind, Decimal(row["decimal"]), getter)
        if regions:
            stress = table["HT-4S-ORDINARY" if p == 4700000 else "HT-4S-TEST-HELD"]
            for row in stress["rows"]:
                if row["quantity"] != "pressure_stress":
                    continue
                for pipe in sorted(pipes):
                    for station in PLACES:
                        add(
                            "/".join((cid, pipe, station, row["id"])),
                            "stress",
                            Decimal(row["decimal"]) if p else 0,
                            lambda e, i=pipe, k=station, r=row: lamé(
                                e, cid, i, k, r["component"], r["surface"], r["basis"]
                            ),
                        )
        else:
            for obs in envs:
                require(not any(x["kind"].startswith("pipe_lame_") for x in obs.cases[cid]), cid)
        w = 0 if dry else data["weight_per_length"]["value"]

        def summed(e, moment):
            return fsum(
                e.reaction(cid, k, "Fz") * (positions[r["node"]] if moment else 1)
                for k, r in supports.items()
            )

        add("hydro/weight", "force", w * total_length, lambda e: summed(e, False))
        add("hydro/weight-moment", "moment", w * total_length**2 / 2, lambda e: summed(e, True))
        held = {
            k
            for k, s in supports.items()
            if test.get("held_supports") == HELD
            and s.get("family") in ("spring", "constant_effort_support", "variable_spring_hanger")
        }
        for obs in envs:
            exact = one(
                (r for r in obs.env["contract_evidence"]["exact_cases"] if r["load_case_id"] == cid), cid
            )
            mark = exact.get("test_condition")
            require(bool(mark) == bool(test), cid + " test mark")
            if not test:
                continue
            require(
                mark["kind"] == test["kind"]
                and mark["held_supports"] == test["held_supports"]
                and sorted(mark["held_support_refs"]) == sorted(held),
                cid + " hold",
            )
            if density is not None:
                resolutions = mark["contents_resolution"]
                require(Counter(z["pipe_id"] for z in resolutions) == Counter(pipes.keys()), cid + " density")
                for z in resolutions:
                    require(
                        z["contents_density"] == {"value": density, "unit": "kg/m^3"},
                        cid + " resolved density",
                    )
                    require(abs(z["applied_n_per_m"] + w) <= 1e-9 * w, cid + " applied weight")
        for key, s in supports.items():
            if s.get("family") != "constant_effort_support":
                continue
            if key in held:
                for obs in envs:
                    require(
                        not obs.select(cid, "constant_effort_support_applied_load", key),
                        cid + " held constant effort",
                    )
            else:
                effort = one(
                    (
                        v
                        for v in table["HT-4S-ORDINARY" if len(pipes) == 4 else "HT-2S-CE-NONE"][
                            "expected_outcome"
                        ]["constant_effort_applied_force"]
                        if v["support"] == key
                    ),
                    key,
                )["applied_force"]["value"]
                add(
                    key + "/effort",
                    "force",
                    effort,
                    lambda e, k=key: e.read(cid, "constant_effort_support_applied_load", k, "force"),
                )
        yield (
            case,
            compare(
                item,
                "hydrostatic_test",
                cid,
                expected,
                lambda e: [
                    quantity(q["id"], q["kind"], get(e)) for q, get in zip(expected, readers, strict=True)
                ],
                states,
                envs,
            ),
        )
