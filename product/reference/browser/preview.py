"""DEL-10-09 REQ-004. Check the ten named changes at the switch to one solve route."""


def blocking(identifier, code, message, reference):
    return dict(id="diagnostic:" + identifier, code=code, message=message, severity="blocking",
                affected_refs=[reference], source="core/product_physics")


def deferred(case):
    return blocking(f"load-case:{case}:condition-use", "LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED",
                    f"load case `{case}` uses operating conditions that the exact route cannot yet resolve, "
                    "so nothing is solved", case)


def current(row):
    """Keep every capture intact. D-4 still has to reproduce each one in full."""
    original = row["preview"]
    if row["kind"] != "condition":
        return original
    name = row["pointer"]
    if name in ("/rows/12/model", "/rows/13/model", "/cases/11/base_model"):
        # CON-01, DEL-03-11 REQ-004. A dry section no longer needs a corrosion
        # allowance or an empty region list. An invalid contract is still invalid.
        retired = {"EXACT_PRESSURE_CORROSION_ALLOWANCE_REQUIRED", "EXACT_PRESSURE_REGIONS_REQUIRED"}
        findings = [item for item in original["diagnostics"] if item["code"] not in retired]
    elif name in ("/cases/14/base_model", "/cases/19/base_model"):
        # REQ-012. The hydrostatic case now reaches its missing contents selection.
        findings = [blocking("load-case:HT:test:contents-unselected", "LOAD_CASE_TEST_CONTENTS_UNSELECTED",
                             "hydrostatic test case `HT` selects no contents density; a test case takes its "
                             "contents from the condition its condition_use.contents_density names and none "
                             "is assumed, so nothing is solved", "HT")]
    elif name in ("/rows/0/model", "/rows/1/model", "/rows/2/model", "/rows/5/model"):
        # DEL-03-11 REQ-001 and REQ-010. The exact route defers both uses to DEL-03-13.
        findings = [] if name == "/rows/5/model" else [deferred(case) for case in ("OPE", "SUS", "WIND")]
        findings.append(blocking("combination:C-DB:difference-basis-exact",
                                 "LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED",
                                 "combination `C-DB` declares a difference basis that the exact route "
                                 "cannot yet resolve", "C-DB"))
    elif name == "/cases/7/base_model":
        findings = [deferred("SUS")]
    else:
        return original
    return dict(document_kind="openpipestress.operating_condition_preview", cases=[],
                diagnostics=findings, resolved=not findings)
