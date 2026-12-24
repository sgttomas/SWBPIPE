"""Expected preview changes on dry models and restored condition inputs."""


def blocking(identifier, code, message, reference):
    return dict(id="diagnostic:" + identifier, code=code, message=message, severity="blocking",
                affected_refs=[reference], source="core/product_physics")


def current(row, *, replay=False):
    """Keep the browser answer unless a specific input now has a different requirement."""
    original = row["preview"]
    if row["kind"] != "condition":
        return original
    name = row["pointer"]
    if name == "/rows/4/model":
        # Why: Once temperature is supported, the missing set on the member blocks resolution.
        issue = blocking("load-case:case:condition:temperature:independent-member:set-missing",
                         "OPERATING_CONDITION_SET_MISSING",
                         "load case `case` uses temperature from conditions and pipe `independent-member` "
                         "carries no condition set; no pipe is skipped and no value is assumed, so nothing is solved",
                         "case")
        issue["affected_refs"].extend(["independent-member", "temperature"])
        findings = [issue]
    elif replay:
        return original
    elif name in ("/rows/12/model", "/rows/13/model", "/cases/11/base_model"):
        # Why: A dry section needs no allowance or empty region list. An invalid contract still blocks.
        retired = {"EXACT_PRESSURE_CORROSION_ALLOWANCE_REQUIRED", "EXACT_PRESSURE_REGIONS_REQUIRED"}
        findings = [item for item in original["diagnostics"] if item["code"] not in retired]
    elif name in ("/cases/14/base_model", "/cases/19/base_model"):
        # Why: The hydrostatic case now reaches its missing contents selection.
        findings = [blocking("load-case:HT:test:contents-unselected", "LOAD_CASE_TEST_CONTENTS_UNSELECTED",
                             "hydrostatic test case `HT` selects no contents density; a test case takes its "
                             "contents from the condition its condition_use.contents_density names and none "
                             "is assumed, so nothing is solved", "HT")]
    else:
        return original
    return dict(document_kind="openpipestress.operating_condition_preview", cases=[],
                diagnostics=findings, resolved=not findings)
