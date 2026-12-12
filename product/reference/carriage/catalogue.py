"""Only the invented reference-system catalogue in the separate P66 change."""
P66_CATALOGUE = {
    "commit": "caf07ac1b4467dfcb1f728ba3e06183873cfbf92",
    "sha256": "291e62ae7b6238e82058e35018da1a0dbf8d069db8544f49ea7ccef09949f239",
    "source_name": "SWBPIPE reference system, invented hanger catalogue for the private import test",
    "source_location": "fixtures/reference_system/invented_hanger_catalogue.json",
    "source_license": "Project-original invented test fixture, MIT (LICENSE at caf07ac1b4, copyright 2026 Ryan C Tufts)",
    "contributor": "SWBPIPE project",
    "contributor_certification": (
        "The catalogue identifies SWBPIPE's invented records. The specification and import test "
        "document the test data and simulated private import. This entry attributes the identical "
        "fixture to those project sources. No supplier, standard or private project content was added."
    ),
    "redistribution_status": "public_permissive",
    "review_status": "pending",
    "evidence": (
        ("fixtures/reference_system/SPECIFICATION.md", "16–20 and §8.8 lines 371–377"),
        ("tests/test_hanger_sizing_reference_catalogue.py", "1–4, 23–28, 31–50"),
        ("fixtures/reference_system/invented_hanger_catalogue.json", "1–15"),
        ("LICENSE", "1–17"),
    ),
    "limitations": (
        "Only this byte-identical invented test object. Its private_only, private_user_supplied, "
        "unknown source license and pending review fields remain intact. The test requests private "
        "visibility and checks PRIVATE_LOCAL_ONLY. No change to the import boundary, no authority "
        "to redistribute any user library and no acceptance or legal determination."
    ),
}
