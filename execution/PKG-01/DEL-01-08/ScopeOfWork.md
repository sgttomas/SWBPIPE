---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-08
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197]
package_objective_refs: [OBJ-013]
---

# Source hygiene

## Purpose and Objective Traceability

Keep source changes readable and make exceptions visible to the reviewer.
Check every new or modified line, including edits after a verified move.
Apply the checks to test and tooling changes as well as shipped code.

DEL-01-08 contributes to OBJ-013 in PKG-01, phase 1. Under PRD/CON-04,
each change must pass the checks it bears on before merge (SOW-197).
The basis is the [decomposition](../../_Decomposition/DECOMPOSITION.md)
§§10, 15–16 and the selected Library’s software activation method.

## Deliverable Definition — Ontology

- **OUT-001** — The source check and pinned parser inputs under product/checks/, with regression job installation. Serves SOW-197.
- **OUT-002** — Findings and independent review reasons by path, line and rule, with tests and usage. Serves SOW-197.

- **CLM-001** — DEL-01-10 supplies committed changes before its review report needs the findings here. DEL-01-07 connects the check to the required jobs and checks step warrants. This piece supplies the parser dependencies and their installation for the existing regression jobs.
- **CLM-002** — Source includes Python and stubs, Rust, JavaScript and TypeScript including JSX, TSX and both module forms, under product/, tools/, tests/, .github/ and in root project scripts. Executable reference tools are included. Workflow YAML is outside these source families. DEL-01-07 checks workflow and composite step warrants.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Use the committed change reader and language-aware parsing. Examine every added or changed source line in context, using DEL-01-10/OUT-003 for verified moves only. Check ordinary new destinations in full. Apply CLM-002 to fixtures as well. No exclusion is enabled. Any future intentional negative-test exception must name its exact path or pattern in reviewed configuration in hygiene.py, subject to review trigger 1. Run without a network fetch at analysis time.
- **REQ-002** — Reject TODO, FIXME, HACK, XXX, WORKAROUND and DEPRECATED as bare source markers or in comments, including a TODO identifier and Rust todo!(). No hold or issue format is authorized here. Reject commented-out code and workflow or session narration, including pull request numbers, deliverable and scope item IDs and review rounds.
- **REQ-003** — Keep comments to necessary compiler or tool annotations, extracted public API documentation and brief one-line local reasons for a non-obvious constraint. Recognize step warrants only in their check or build context.
- **REQ-004** — Reject bare or blanket suppressions. Require the affected rule and a specific reason, including for Python ignores, Rust lint attributes and JavaScript or TypeScript directives. Report each new suppression even when justified, and every added test skip or ignore, to DEL-01-10.
- **REQ-005** — Install the hash-pinned parser dependencies in the existing pull request and nightly regression jobs. Keep the same dependency input usable by policy, coverage and trial jobs.

- **AC-001** — Changed violations are found even in a comment starting on an earlier line. Literal data and URLs resembling comments are left alone. An unrelated change beside an unchanged old violation passes. A fixtures directory grants no exemption. An explicit exception, if authorized, covers only the named test data. Unavailable analysis fails visibly. Verified by VER-001.
- **AC-002** — Each prohibited form fails independently. A comment that leaves disabled statements among prose still fails. Inline narration of the work is rejected. Verified by VER-002.
- **AC-003** — An ordinary narrative comment fails. A required annotation or a one-line Why: invariant passes without concealing another forbidden form. Each exception has its claimed purpose. Verified by VER-003.
- **AC-004** — Unqualified or unexplained suppression fails. A qualified, reasoned one still appears in the review facts, as does an added skip. Reports identify the revisions, checked file count and affected paths, lines and rules without source excerpts. The command distinguishes clean, findings and unavailable analysis with exit codes 0, 1 and 2. Include the lineage report from DEL-01-10/AC-006 even when a move adds no lines. Verified by VER-004.
- **AC-005** — The clean supported Python 3.13 environments install the declared wheels with hashes. Missing or mismatched dependencies stop the job. The tests and checker do not install packages themselves. Verified by VER-005.

## Production and Verification Method — Praxeology

- **VER-001** — Executable check. Run python3 -B -m product.checks.hygiene with the event, base and head on committed samples for every source family, including moves, multiline comments, strings, mixed code and comments, and unavailable parsers. Pair a verified move with the same move followed by a new violation, and an unverified copy containing that violation. Compare paths and line numbers with the planted population. Plant the same violation in a fixture, its sibling and ordinary source. All must fail. Keep inert data literals as controls. For any later configured exception repeat a matching and adjacent nonmatching case and require only the matching data to be excluded.
- **VER-002** — Executable check. Plant each marker in code and comments, and each forbidden comment kind separately in every applicable language, alongside clean code, strings and permitted annotations. Require the intended rule on each changed line.
- **VER-003** — Executable check and judgment by the independent reviewer. Plant a nonempty comment that merely describes the next statement and require rejection. Pair an allowed annotation, public description, local invariant and warrant with a misplaced or empty example and one hiding a forbidden form. The independent reviewer checks the actual need for each exception and any explicit exclusion.
- **VER-004** — Executable check. Pass changed records to inspect_changes and through the command. Compare findings and review facts independently on bare, code-only, reasoned and blanket directives, skip and ignore forms and ordinary strings with the same text. Require a reasoned suppression to remain visible on an otherwise clean change. Check the line of a suppression even on a relocated source, where review uses the full change.
- **VER-005** — Executable check. Run the clean installation and the regression commands and repeat with an incorrect hash and a missing parser. Check the actual job definitions and demonstrate analysis without downloading at runtime.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer fewer exceptions and clearer source. Never reduce findings by skipping a source family or hiding suppressions from review.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001 | AC-001 | VER-001 | A missed edit, an unreported move, a finding on unchanged relocated text or literal data, or a parser failure reported as clean fails. DEL-03-01/VER-007 still applies. |
| OUT-001 | OBJ-013 | REQ-002 | AC-002 | VER-002 | A check recognizing only one marker or a single comment delimiter misses a planted case. A blanket failure rejects the controls. |
| OUT-001 | OBJ-013 | REQ-003 | AC-003 | VER-003 | A prefix by itself cannot justify a workaround. Syntax alone cannot establish that a constraint is real. |
| OUT-002 | OBJ-013 | REQ-004 | AC-004 | VER-004 | A filter that silently accepts an explained suppression or suppresses review when a finding exists loses a required fact. |
| OUT-001 | OBJ-013 | REQ-005 | AC-005 | VER-005 | Preinstalled libraries cannot be the only reason a clean job succeeds. A fallback to a weaker scan fails. |
