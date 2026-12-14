"""Check separate load generation against its source records and each live invocation."""

import json
import struct
import subprocess
from collections import Counter
from pathlib import Path

from product.reference.archive import encode, identity
from product.reference.translator.weight import materialize

from .. import binding, live
from ..live import bins
from .system_common import ROOT, one, quantity, require

HERE = Path(__file__).resolve().parent


def refresh(item, folder):
    lines = (ROOT / "models/generated/reference_system_full.jsonl").read_text().splitlines()
    record = one((json.loads(s) for s in lines if json.loads(s)["id"] == item["id"]), "RS full")

    def weight(m, req):
        return json.loads(subprocess.check_output([folder / "weight"], input=encode([m, req])))

    result = materialize(record["input"], weight)
    require(identity(result) == item["id"], "regenerated system changed")
    return result["model"]


def parameters(m, c):
    cid = c["id"]
    seg = m["pipe_segments"]
    inputs = c["equivalent_static"]
    source = dict(case=cid, axis=cid[-1].lower() if cid != "load:RS-WIN" else "x")
    if "wind" in inputs:
        wind = inputs["wind"]
        require(
            wind["direction"] == "global_x"
            and wind["pressure"]["unit"] == "kPa"
            and wind["shape_factor"]["unit"] == "1",
            "wind units",
        )
        source["parameters"] = [wind["pressure"]["value"] * 1000, wind["shape_factor"]["value"]]

        def diameter(pipe):
            sec = pipe["section"]
            a = sec["outside_diameter"]
            b = sec["insulation_thickness"]
            require(a["unit"] == b["unit"] == "mm", pipe["id"])
            return a["value"] * 0.001 + 2 * (b["value"] * 0.001)

        refs = wind["exposed_pipe_refs"]
        source["entries"] = [[i, diameter(p)] for i, p in enumerate(seg) if p["id"] in refs]
        require(len(source["entries"]) == len(refs) == 14, cid)
    else:
        seismic = inputs["seismic"]
        g = seismic["gravity_acceleration"]
        f = seismic["g_factor_" + source["axis"]]
        require(g["unit"] == "m/s^2" and f["unit"] == "1", cid)
        source["parameters"] = [g["value"], f["value"]]
        masses = {}
        for load in c["primitive_loads"]:
            data = json.loads(load["provenance"])
            if "mass_kg_per_m" not in data:
                continue
            require(
                data["mass_method"] == "source_od_nominal_wall_pressure_bore_areas/v1"
                and data["pipe_id"] not in masses,
                cid,
            )
            masses[data["pipe_id"]] = data["mass_kg_per_m"]
        source["entries"] = [[i, masses[p["id"]]] for i, p in enumerate(seg) if p["id"] in masses]
        require(len(source["entries"]) == len(masses) == 21, cid)
    return source


def check(item, envs, refs):
    data = refs["gen"]["cases"]
    systems = [refresh(item, b) for b in bins]
    binaries = [
        tool.probe(
            HERE / "generate.rs",
            ["open_pipe_stress_primitive_loads", "serde_json"],
            live.work / f"generate-{side}",
        )
        for side, tool in enumerate(live.builds)
    ]
    for name, source in data.items():
        cid = "load:" + name
        expected = []
        for row in source["generated_loads"]:
            if row["kind"] == "distributed_on_member":
                value = row["intensity_N_per_m"]["value"]
                require(row["span_fraction"] == [0, 1], cid)
                expected.append(
                    quantity(
                        row["target"],
                        "intensity",
                        value,
                        unit="N/m",
                        origin="without_solve",
                        criterion=abs(value) * 1e-9,
                    )
                )
            else:
                value = row["binary64_by_formation"]["value"]
                require(
                    struct.pack(">d", value).hex() == row["binary64_by_formation"]["bits"],
                    cid + " inconsistent binary64 target",
                )

                def bits(want, got):
                    return got == 0 if want == 0 else struct.pack(">d", got) == struct.pack(">d", want)

                kind = "force" if row["kind"] == "component_force" else "moment"
                expected.append(
                    quantity(
                        row["component"] + "/" + row.get("axis", "force"),
                        kind,
                        value,
                        origin="without_solve",
                        criterion=bits,
                    )
                )

        def run(obs, model, binary):
            case = one((c for c in model["load_cases"] if c["id"] == cid), cid)
            args = parameters(model, case)
            fresh = json.loads(subprocess.check_output([binary], input=encode(args)))
            generated = one(
                (
                    r["equivalent_static"]
                    for r in obs.env["contract_evidence"]["exact_cases"]
                    if r["load_case_id"] == cid
                ),
                cid,
            )
            keys = [r[0] for r in fresh]
            values = []
            components = {x["component_ref"]: x for x in generated.get("component_forces", [])}
            for r in source["generated_loads"]:
                if r["kind"] == "distributed_on_member":
                    key, i, val = one(
                        (t for t in fresh if model["pipe_segments"][t[1]]["id"] == r["target"]), r["target"]
                    )
                    require(
                        r["direction"] == "+" + args["axis"].upper()
                        and key
                        == cid
                        + ":generated:"
                        + ("wind" if name == "RS-WIN" else "seismic")
                        + ":global-"
                        + args["axis"]
                        + ":element-"
                        + str(i),
                        key,
                    )
                    original = binding.published(dict(id=key, unit="N/m", value=val))
                    values.append(quantity(r["target"], "intensity", val, unit="N/m", published=[original]))
                else:
                    c = components[r["component"]]
                    require(
                        c["node_ref"] == r["target"] and c["axis"] == "global_" + args["axis"], r["component"]
                    )
                    if r["kind"] == "component_force":
                        require(r["direction"] == "+" + args["axis"].upper(), r["component"])
                        rec = c["force"]
                        kind = "force"
                    else:
                        rec = next((x for x in c["moments"] if x["axis"] == "global_" + r["axis"]), None)
                        kind = "moment"
                    if rec is None:
                        require(
                            r["binary64_by_formation"]["value"] == 0 and not r["required_nonzero"],
                            cid + " omitted nonzero",
                        )
                        val = 0
                        # Why: An omitted zero has no row. Retain the actual component loads that establish absence.
                        sources = [binding.published(binding.generated_load(c["force"], "N"))]
                        sources.extend(
                            binding.published(binding.generated_load(row, "N*m")) for row in c["moments"]
                        )
                    else:
                        keys.append(rec["load_id"])
                        raw = binding.generated_load(rec, "N" if kind == "force" else "N*m")
                        val = raw["value"]
                        sources = [binding.published(raw)]
                    values.append(
                        quantity(r["component"] + "/" + r.get("axis", "force"), kind, val, published=sources)
                    )
            require(Counter(keys) == Counter(generated["generated_load_ids"]), cid + " identity mismatch")
            return dict(request=item["id"], case=cid, solved=True, states={}, values=values)

        observed = [run(o, m, b) for o, m, b in zip(envs, systems, binaries, strict=True)]
        exp = dict(
            request=item["id"],
            case=cid,
            values=expected,
            reference="reference_system_generated_loads_r2",
            states={},
        )
        yield exp, observed
