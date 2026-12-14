"""Inputs and original selectors of the carried T4-I6 and T4-I9 fixtures."""

import ast
import json
import math
import struct
import subprocess
from fractions import Fraction

from product.reference.archive import identity, inventory
from product.reference.carriage.manifests import BASE as OLDER
from product.reference.direct import inventory as direct

T6 = "validation/references/t4_i6/"
T9 = "validation/references/t4_i9/"
BASE = T6 + "u1_reference_cases.json"
R01 = T6 + "round_01/u1_reference_cases_r01.json"
SECTION = (200e9, 80e9, 0.005969026041820614, 2.700984283923829e-05, 5.401968567847658e-05)
MEMBER_SPRINGS = [[3, 1e6], [4, 1e6], [5, 1e6]]
MOMENTS = [[9, 1.0], [10, 1.0], [11, 1.0]]
ORIGIN = [0.0, 0.0, 0.0]
TRANS = [5e6, 3.5e6, 0.0]


def read(name, earlier, moved):
    if not name.startswith((T6, T9)):
        raise ValueError(name)
    data = (direct.REFERENCE / name).read_bytes()
    frozen = subprocess.check_output(
        ["git", "--no-replace-objects", "-C", earlier, "show", OLDER + ":" + name]
    )
    if data != frozen or data != (moved / "product/reference" / name).read_bytes():
        raise ValueError(f"{name}: baseline mismatch")
    return data.decode()


def section(row):
    return [row[c] for c in "EGAIJ"]


def element(nodes, R, y, s=SECTION, factors=(1.0, 1.0)):
    return [float(v) for v in (*nodes[0], *nodes[1], R, *y, *s, *factors)]


def shapes(read):
    first = json.loads(read(BASE))
    second = json.loads(read(R01))
    for path, key, group in [
        (BASE, "cases", first["cases"]),
        (R01, "acceptance_range_samples", second["acceptance_range_samples"]),
    ]:
        for index, row in enumerate(group):
            inputs = row["inputs"]
            params = row if key == "cases" else inputs
            factors = (params["k_in"], params["k_out"])
            ref = [list(map(float, v)) for v in row["K_global"]]
            evaluations = {}
            for x, pair in row["nodes_by_X"].items():
                if isinstance(pair, dict):
                    pair = [pair["x_i"], pair["x_j"]]
                assert [b - a for a, b in zip(*pair)] == inputs["d"]
                evaluations[x] = element(pair, inputs["R"], inputs["y_reference"], section(inputs), factors)
            yield path, f"{key}[{index}]", row["id"], ref, evaluations
    for i, u in enumerate(first["utm_controls_refused_today"]["cases"]):
        args = element(
            [u["x_i"], u["x_j"]], u["R"], u["y_reference"], [u["section"][s] for s in "egaij"], [u["k"]] * 2
        )
        yield (
            BASE,
            f"utm_controls_refused_today.cases[{i}]",
            f"UTM-{i}",
            [list(map(float, r)) for r in u["K_global"]],
            {str(u["X"]): args},
        )
    for file in ("t4_i14_l30_matrix", "t4_i15_short_arc_matrices"):
        path = T6 + file + ".stdout.txt"
        lines = read(path).splitlines()
        for i, line in enumerate(lines):
            if not line.startswith(("nominal ", "arc ")):
                continue
            name, fields = line.split(" d ")
            d = list(map(float, ast.literal_eval(fields.split(" y ")[0])))
            short = line.startswith("arc ")
            y = ast.literal_eval(fields.split(" y ")[1].split(" phi ")[0]) if short else [0.0, 1.0, 0.0]
            radius = 0.3 if short else float(name.split(" R ")[1])
            ref = ast.literal_eval("\n".join(lines[i + 1 : i + 15]))
            evaluations = {}
            for xi in [ORIGIN, TRANS] if short else [ORIGIN]:
                xj = [x + dx for x, dx in zip(xi, d)]
                assert [b - a for a, b in zip(xi, xj)] == d
                evaluations[str(xi[0])] = element([xi, xj], radius, y)
            yield path, str(i + 1), name, ref, evaluations


def vector_component(words):
    """Keep the original four-term sum, its leading binary64 and the upward error bound."""
    if len(words) != 5:
        raise ValueError("incomplete arc reference")
    *terms, bound = [struct.unpack(">d", bytes.fromhex(word))[0] for word in words]
    exact = sum(map(Fraction, terms))
    if float(exact) != terms[0] or bound < 0:
        raise ValueError("inconsistent arc reference")
    return terms[0], exact, Fraction(bound)


def vectors(read):
    path = T9 + "arc_load_references.txt"
    lines = read(path).splitlines()

    def bits(word):
        return struct.unpack(">d", bytes.fromhex(word))[0]

    for i, line in enumerate(lines):
        if not line.startswith("case "):
            continue
        args = [bits(s) for s in lines[i + 2].split()[1:]]
        assert len(args) == 20
        reference = []
        exact = []
        for component in range(12):
            fields = lines[i + 3 + component].split()
            assert fields[:2] == ["ref", str(component)] and len(fields) == 7
            first, value, bound = vector_component(fields[2:])
            reference.append(first)
            exact.append((value, bound))
        assert lines[i + 15] == "end"
        yield path, str(i + 1), line[5:], reference, args, exact


def assembled(nodes, elements, free, loads, springs, entry="solve_assembled", matrix=None):
    rigid = sorted(set(range(6 * len(nodes))) - set(free))
    assert len(rigid) + len(free) == 6 * len(nodes)
    return dict(
        nodes=nodes, elements=elements, loads=loads, springs=springs, rigid=rigid, entry=entry, matrix=matrix
    )


def t3(row, by_name):
    # Why: The reference generator supplies geometry and soft springs omitted from the output.
    name = row["model"]
    if name in ("E1", "E6"):
        if name == "E1":
            xy = [
                (0, 0),
                (1.5, 0),
                (3, 0),
                (4.5, 0),
                (6, 0),
                (6.3, 0.3),
                (6.3, 1.8),
                (6.3, 3.3),
                (6.3, 4.8),
                (6.3, 6.3),
            ]
            spring = [14, 44]
            loads = [[k, -1500.0] for k in range(8, 51, 6)] + [[30, 800.0]]
        else:
            xy = [
                (0, 0),
                (3, 0),
                (6, 0),
                (9, 0),
                (9.3, 0.3),
                (9.3, 3),
                (9.6, 3.3),
                (11.1, 3.3),
                (12.6, 3.3),
                (12.9, 3),
                (12.9, 0.3),
                (13.2, 0),
                (16.2, 0),
                (19.2, 0),
                (22.2, 0),
            ]
            spring = [8, 32, 44, 62, 74]
            loads = [[k, -1500.0] for k in [8, 14, 20, 32, 44, 56, 74, 80]] + [[66, 5000.0]]
        nodes = [[x, y, 0.0] for x, y in xy]
        bends = {tuple(b["member"]): b for b in row["regenerated_bend_inputs"]}
        elements = []
        for i in range(len(nodes) - 1):
            bend = bends.pop((i, i + 1), None)
            elements.append(
                element(
                    nodes[i : i + 2],
                    bend["R"] if bend else 0.0,
                    bend["y_reference"] if bend else [0.0, 0.0, 1.0],
                )
            )
        assert not bends
        return assembled(nodes, elements, range(6, 6 * (len(nodes) - 1)), loads, [[k, 2e5] for k in spring])
    planar = [ORIGIN, [0.25980762113533157, 0.14999999999999997, 0.0]]
    tip = [0.14142135623730948, -0.00693503541210147, -0.06377564270655325]
    u = 1 / math.sqrt(2)
    angle = math.radians(10)
    tip10 = [
        0.3 * n + 0.3 * (t * math.sin(angle) - n * math.cos(angle))
        for t, n in zip((4 / 3 * u, -u / 3, -u / 3), (0.0, u, -u))
    ]
    geometry = {
        "CPLANAR_60": planar,
        "CSKEW_30_N122": [ORIGIN, tip],
        "PP_UTM_2": [[500000.0, 350000.0, 0.0], [500000.010469849, 350000.0001827519, 0.0]],
        "RV5_CANT90_PLANAR": [ORIGIN, [0.3, 0.3, 0.0]],
        "RV5_CANT60_PLANAR": planar,
        "RV5_CANT30_SKEW": [ORIGIN, tip],
        "RV5_CANT10_SKEW": [ORIGIN, tip10],
        "RV5_PP_UTM": by_name["PP_UTM_5E6 (formation_check_runtime.rs:379)"]["nodes"],
    }
    kx = {
        "CSKEW_8_5": 8.5,
        "CSKEW_9": 9.0,
        "CSKEW_10": 10.0,
        "CSKEW_30_RADIUS_MISMATCH": 30.0,
        "RV5_CSKEW30_K30": 30.0,
    }.get(name)
    if "nodes" in row:
        nodes = row["nodes"]
        radius, y = 0.3, [0.0, 1.0, 0.0]
    else:
        nodes = [ORIGIN, [0.3, 0.0, 0.3]] if kx else geometry[name]
        (bend,) = row["regenerated_bend_inputs"]
        assert bend["k"] == 1.0
        radius, y = bend["R"], bend["y_reference"]
    springs = [[3, kx or 1e6], [4, 1e6], [5, 1e6]]
    loads = [[9, kx * 1e-6]] if kx else MOMENTS
    return assembled(nodes, [element(nodes, radius, y)], range(3, 12), loads, springs)


def witnesses(read):
    first = json.loads(read(BASE))
    second = json.loads(read(R01))
    by_name = {row["model"]: row for row in first["t3_models"]}
    for path, data, key, field in [
        (BASE, first, "t3_models", "u_int_new"),
        (BASE, first, "m31b_kill_and_mutant", "u_int"),
        (R01, second, "curved_true_positive_candidates", "u_int"),
        (R01, second, "k1f", "u_int"),
        (R01, second, "o4_kernel_test", "u_int_exact"),
        (R01, second, "acceptance_range_samples", "u_int"),
    ]:
        for i, row in enumerate(data[key]):
            name = row.get("model") or row["id"]
            target = row["acc_model"] if key == "acceptance_range_samples" else row
            expected = {int(d): float(v) for d, v in target[field].items()}
            if key == "t3_models":
                runs = {"origin": t3(row, by_name)}
            elif key == "o4_kernel_test":
                loads = [[int(k), float(v)] for k, v in row["load"].items()]
                matrix = [list(map(float, r)) for r in row["system_element_matrix_binary64"]]
                runs = {
                    "origin": assembled(
                        row["nodes"], [], row["free"], loads, [], "solve_structural_dense", matrix
                    )
                }
            elif key == "acceptance_range_samples":
                arg = row["inputs"]
                runs = {
                    x: assembled(
                        pair,
                        [
                            element(
                                pair, arg["R"], arg["y_reference"], section(arg), (arg["k_in"], arg["k_out"])
                            )
                        ],
                        range(3, 12),
                        target["loads"],
                        MEMBER_SPRINGS,
                    )
                    for x, pair in row["nodes_by_X"].items()
                }
            else:
                pair = row["nodes"]
                if key == "curved_true_positive_candidates":
                    m = row["member"]
                    e = element(
                        pair, m["bend_R"], m["y_reference"], section(row["section"]), (m["k_in"], m["k_out"])
                    )
                    assert row["rigid"] == [0, 1, 2]
                    springs = row["springs"]
                else:
                    e = element(
                        pair,
                        row["R"],
                        row["y_reference"],
                        section(row["section"]) if "section" in row else SECTION,
                    )
                    springs = MEMBER_SPRINGS
                runs = {"origin": assembled(pair, [e], range(3, 12), row.get("loads", MOMENTS), springs)}
            for args in runs.values():
                assert set(expected) == set(range(6 * len(args["nodes"]))) - set(args["rigid"])
            yield path, f"{key}[{i}]", name, expected, runs


def elbows(read, earlier):
    first = json.loads(read(BASE))
    mapping = {
        k: first["t3_models"][i]["u_int_new"]
        for i, k in enumerate(
            ["PP-UTM-5E5-PHI2", "PP-UTM-5E6-PHI5", "PP-UTM-5E6-PHI2", "PP-UTM-7.3E6-PHI10"], 15
        )
    }
    (k1,) = [r for r in first["m31b_kill_and_mutant"] if r["model"] == "K1-IP-1E-8-X5e6"]
    mapping["K1-IP-1E-8-X5E6"] = k1["u_int"]
    baseline = (earlier / "core/product_physics/tests/formation_check_runtime.rs").read_text()
    names = set()
    generated = [
        json.loads(line)
        for line in (direct.REFERENCE / "models/generated/t4_i6.jsonl").read_text().splitlines()
    ]
    observed = {r["id"]: r for r in inventory() if "t4_i6" in r["packages"]}
    assert len(generated) == len(observed) == 5
    for model in generated:
        item = observed.pop(model["id"])
        data = model["input"]
        assert identity(data) == item["id"] and item["group"] == "none"
        name = data["model"]["project"]["id"].removeprefix("invented:k-d5:")
        assert name not in names
        names.add(name)
        expected = mapping[name]
        blob = baseline.split('id: "' + name + '",', 1)[1].split("u_int: [", 1)[1].split("],", 1)[0]
        pairs = {i: v for i, v in ast.literal_eval("[" + blob + "]")}
        assert pairs == {int(i): float(v) for i, v in expected.items()}
        assert set(pairs) == set(range(3, 12))
        assert not any(r.get("nonlinear") for r in data["model"]["supports"])
        (case,) = data["model"]["load_cases"]
        yield item["id"], name, case["id"], pairs, data
    assert names == mapping.keys() and not observed
