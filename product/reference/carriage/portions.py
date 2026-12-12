"""Apply the within-package exclusions in ReferenceClassification.csv at a47e75ffc9.

Paths and line numbers refer to that fixed source tree. The frozen T4-I6
and T4-O13 records contain reference arithmetic and historical diagnostics.
Their product guard hooks and verdict, like the pressure-free bindings of
RT-G5 S2, are in the consumers. Leave these archives and stated comparison
criteria alone. The active manifests are checked separately.
"""

import json


BASE = "validation/references/"
EXCLUDED = {
    BASE + "t4_i9/arc_certificate_pins.txt": "T4-I9 certificate pins",
    BASE + "t4_i9/t4_i17_bit_pins.py": "T4-I9 generator of certificate pins only",
    BASE + "t4_i9/_run_records/arc_cert_probe_r01.py": "T4-I9 certificate implementation for pins only",
}


def excluded(path: str) -> str | None:
    return EXCLUDED.get(path)


def _subtraction(data):
    del data["g1"]
    checks = data["cross_checks"]
    checks["binary64_substitution_outcomes"] -= checks.pop("g1_rows")
    for pair in data["pairs"]:
        for key in ("g1_contained", "control_primitives_only_g1_contained", "g2_same_basis", "outcome"):
            del pair[key]


def _completed(data):
    del data["supersedes"], data["frozen_outcome_mapping"]
    gates = data["carried"].pop("gate_rows")
    witnesses = data["builder_witnesses"]
    seismic = next(row for row in witnesses if row["id"] == "X5")
    if any(row["mechanical"]["kind"] != "none" for row in [*gates, seismic]):
        raise ValueError("mechanical value in admission-only rows")
    witnesses.remove(seismic)
    for row in data["carried"]["pairs"] + data["added"] + witnesses:
        del row["admission"], row["stiffness_readings"]
        row.pop("frozen_outcome", None)
        # Some analytical notes include a separate policy conclusion.
        mech = row["mechanical"]
        if row["id"] in ("K1", "W10"):
            del mech["divergence"]
        elif row["id"] == "W8":
            mech["divergence"] = mech["divergence"].split("; ")[1]
        elif row["id"] == "W11":
            mech["divergence"] = mech["divergence"].split(" Under R")[0]
        elif row["id"] in ("X1", "X4", "X6"):
            mech["divergence"] = mech["divergence"].split("; ")[0]
    counts = data["cross_checks"]
    for key in list(counts):
        if key.startswith("verdict_") or key in ("carried_gate_rows", "stiffness_readings_differ"):
            del counts[key]
    counts["builder_witnesses"] = len(witnesses)


def _values(package, original):
    indent = 2 if package == "op1b_difference_basis" else 1

    def encode(obj):
        return (json.dumps(obj, indent=indent, sort_keys=True) + "\n").encode()

    data = json.loads(original)
    if encode(data) != original:
        raise ValueError(f"{package}: cannot preserve original JSON spelling")
    if package == "exact_difference_basis":
        _subtraction(data)
    elif package == "exact_difference_basis_completed":
        _completed(data)
    else:
        del data["g1"]
    return encode(data)


# Inclusive spans in the original generator or README. Only join text
# where a line or record also contains material that carries.
def _edit(original, cuts, replacements, tables=()):
    lines = original.decode().splitlines(keepends=True)
    for start, stop, columns in tables:
        for i in range(start - 1, stop):
            cells = lines[i].split("|")
            lines[i] = "|" + "|".join(cells[j] for j in columns) + "|\n"
    for first, last in cuts:
        for i in range(first - 1, last):
            lines[i] = ""
    for number, text in replacements.items():
        lines[number - 1] = text + "\n"
    return "".join(lines).encode()


def _exact_script(source):
    # Preserve the original field names as keys into the 17 sets of values.
    return _edit(source, [(666, 872), (933, 937), (954, 961), (1004, 1005),
                          (1107, 1111), (1135, 1136), (1162, 1162)], {
        3: "(DEL-05-02 REQ-012, AC-003, AC-012).",
        954: '           }',
        1004: '    field = ("withheld_would_be_difference" if not same_basis else',
        1005: '             "undeclared_subtraction" if "/pressure_change/" in pid else "difference")',
        1006: '    rec["row_text"] = ROW_TEXT if field == "difference" else None\n    rec["values_field"] = field',
        1106: "def substitution_check():",
        1115: '    CHECKS["binary64_substitution_outcomes"] += 2',
        1136: '    substitution_check()',
    })


def _completed_script(source):
    # Tuples in added_rows and builder_witnesses lose the reason, gate flag
    # and gate explanation. Keep both case sides and the analytical result.
    lines = source.decode().splitlines()

    def before(number, marker):
        return lines[number - 1].split(marker, 1)[0]
    return _edit(source, [
        (11, 14), (29, 29), (616, 941), (961, 967), (983, 983), (985, 993),
        (1171, 1174), (1196, 1196), (1226, 1227), (1245, 1246), (1261, 1262),
        (1286, 1287), (1302, 1303), (1315, 1315), (1325, 1325), (1347, 1348),
        (1353, 1353), (1362, 1363), (1391, 1392), (1415, 1416), (1419, 1420),
        (1427, 1427), (1482, 1488), (1500, 1502), (1531, 1532), (1542, 1543),
        (1566, 1575), (1580, 1581), (1585, 1588), (1599, 1601), (1604, 1604),
        (1619, 1621), (1634, 1635), (1652, 1654), (1661, 1672), (1680, 1683),
        (1686, 1686), (1693, 1693), (1702, 1702), (1708, 1717), (1722, 1722),
        (1726, 1729), (1733, 1740),
    ], {
        2: "(DEL-05-02 REQ-012, AC-003), the frozen package's numerical pairs,",
        3: "the added witnesses W1 to W11, F1, F2, F2b and K1, and X1 to X4 and X6.",
        1006: '                "frozen_values_field": ("withheld_would_be_difference" if not same_operator else',
        1007: '                                        "undeclared_subtraction" if "/pressure_change/" in pid else "difference"),',
        1021: '        out.append({"id": pid, "model": m, "sustained": s_side, "operating": o_side,',
        1022: '                    "mechanical": mech})',
        1354: '                  "divergence": "the exact recipes differ by -2^-56 N/m"}))',
        1412: '    for rid, title, s_args, o_args, expected in (',
        1414: lines[1413].removesuffix(",") + "),",
        1418: lines[1417].removesuffix(",") + ")):",
        1426: before(1426, " reason,"),
        1432: '    # K1: the selection record alone differs',
        1499: before(1499, " Under R") + '"})',
        1541: lines[1540].removesuffix(",") + "})",
        1579: lines[1578].removesuffix(",") + "})",
        1603: before(1603, ";") + '"}))',
        1640: '    # X4: a free-length state with a constant zero law and unequal temperatures',
        1659: before(1659, ";") + '"}))',
        1685: before(1685, ";") + '"}))',
        1699: '    for rid, title, s, o, mech in rows:',
        1703: '                    "mechanical": mech})',
        1771: '        "carried": {"pairs": pairs},',
    })


def _exact_readme(source):
    # Drop the admission column, keeping each pair's mechanical description,
    # the mixed-basis distinction, the publication comparison and all tolerances.
    return _edit(source, [(5, 5), (19, 21), (168, 170), (201, 204), (210, 211),
                          (322, 387), (395, 396), (400, 407), (462, 464), (474, 474),
                          (481, 483)], {
        4: "declared `operating_minus_sustained` on the exact pressure route under",
        19: "operand, difference, magnitude and hand value with exact rational equality.",
        27: "| `generators/exact_difference_basis_reference.py` | exact arithmetic, two solution methods |",
        28: "| `references.json` | inputs, derived quantities, 17 numerical pairs, M1 hand values and cross-check counts |",
        167: "- the rows, under the field the pair's `values_field` names. The historical keys",
        168: "  are `difference`, `undeclared_subtraction` and `withheld_would_be_difference`.",
        209: "both readings.",
        384: "### Open readings as they now stand\n",
        389: '  (see "Pressure on these models"). The pressure-change pairs are where',
        400: "The same-basis twin on `HOT` gives the thermal response with",
        401: "E = 187 062 500 000 Pa and G = 73 000 000 000 Pa.",
        462: "   The two bases' moduli are binary64 and differ.",
        473: "- Tolerances, refusal codes and row identities are not set here.",
        480: "- No numerical pair carries a generated load or a prescribed motion.",
    }, [(190, 199, (1, 3, 4))])


def _completed_readme(source):
    return _edit(source, [
        (8, 11), (18, 23), (36, 47), (51, 324), (336, 339), (374, 386),
        (413, 415), (438, 438), (450, 456), (484, 488), (492, 493),
        (512, 512), (515, 521), (525, 527),
    ], {
        1: "# Exact-route references for the declared difference",
        3: "Exact analytical values for the declared difference, computed",
        8: "predecessor's 17 pair comparisons and adds new witnesses.",
        18: "precedes freezing.\n",
        26: "| `generators/exact_difference_basis_completed_reference.py` | exact arithmetic, frame and bar solutions |",
        27: "| `references.json` | the inputs, mechanical entries and cross-check counts |",
        335: "",
        349: "Case sides contain normalized operands. Numerical values may be exact rational",
        373: "",
        402: "**Default inputs for W1 to W10, X1 to X4 and X6.** The row descriptions give any overrides.",
        413: "The mechanical result is O − S unless the row says otherwise.\n",
        437: "2. W6, W7a and W7b compare different model-level support definitions.",
        448: "6. K1 uses M1 and synthetic selection records,",
        450: "   without a fraction. K1 has zero analytical difference on the common M1 operator.",
        491: "the uniform free strain 475/524288 on all 84 output rows. The package records it as a",
        498: "established here (note 7).",
        524: "The bar witnesses are axial. K1 and W11 use the M1 frame. No certificate bound is supplied.",
    }, [(416, 433, (1, 2, 3, 5)), (506, 513, (1, 2, 3, 5))])


def adapt(path: str, original: bytes) -> bytes:
    if not path.startswith(BASE):
        return original
    package, _, file = path[len(BASE):].partition("/")
    if package == "t4_i9" and file == "README.md":
        return _edit(original, [(15, 19), (31, 35)], {
            1: "# T4-U1b references for the stable small-angle load vector",
            3: "Consumed by CB `src/load_vector_tests.rs` (T4-RV8 C-1).",
            4: "",
        })
    if package not in {"op1b_difference_basis", "exact_difference_basis", "exact_difference_basis_completed"}:
        return original
    if file == "references.json":
        return _values(package, original)
    if package == "op1b_difference_basis" and file == "generators/op1b_reference.py":
        return _edit(original, [(3, 3), (18, 18), (63, 100), (114, 115)], {
            2: "operating-case.md section 1.5, V-1 and V-2).",
            116: '    references = {"v1": hexed(v1_cases()), "v2": hexed(v2_cases())}',
        })
    if file == "README.md" and package == "op1b_difference_basis":
        return _edit(original, [(6, 6), (34, 39)], {
            5: "§1.5 (V-1 and V-2). Read by",
            10: "library only (exact `fractions.Fraction`) and reads no",
            19: "| `generators/op1b_reference.py` | V-1's three bar twins and V-2's two anchor rises as exact rationals |",
        })
    if package == "op1b_difference_basis":
        return original
    if file == "README.md":
        return (_exact_readme if package == "exact_difference_basis" else _completed_readme)(original)
    if file == f"generators/{package}_reference.py":
        return (_exact_script if package == "exact_difference_basis" else _completed_script)(original)
    return original
