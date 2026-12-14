---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-09
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197]
package_objective_refs: [OBJ-013]
---

# Coverage and mutation on changed product code

## Purpose and Objective Traceability

A passing test can exercise an expression without noticing a wrong result.
Check both what the tests execute and which changes of behaviour they
detect, on the exact change that introduces the code.

DEL-01-09 contributes to OBJ-013 in PKG-01, phase 1. Under PRD/CON-04,
each change must pass the checks it bears on before merge (SOW-197).
The basis is the [decomposition](../../_Decomposition/DECOMPOSITION.md)
§§10, 15–16 and the selected Library’s software activation method.

## Deliverable Definition — Ontology

- **OUT-001** — Changed-line and branch coverage from both native test runs under product/checks/. Serves SOW-197.
- **OUT-002** — Mutation trials and a result for each eligible site, with disposable workspace controls and local usage. Serves SOW-197.

- **CLM-001** — Product source is Rust and TypeScript shipped from the product parts in §13. Tests, checks, development tools, the reference data and command-line reference runner are outside this population. A generated label gives no exemption. Only proven unchanged lines under DEL-01-10/AC-006 fall outside changed-line checks. DEL-03-01/VER-007 still applies.
- **CLM-002** — DEL-01-10 supplies the shared committed change reader. Use its completed classification of the raw diff when testing for the ordinary code exception. DEL-01-08 supplies pinned syntax parsers. DEL-01-02 selects affected tests. DEL-01-07 connects the commands and their trials to the jobs. Register test_assurance_trials.py in SPEC_READERS only for reading fixture specifications. No execution from the specification tree is allowed.
- **CLM-003** — A mutation changes one eligible site at a time. A test detects it only if the unmodified control passes and the changed behaviour makes a test fail. A compilation error, missing test or timeout cannot establish detection.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Derive applicable files from the exact committed diff, §13 locations, live departures and locked workspaces. Enumerate changed executable lines and branch outcomes independently of the coverage actually returned.
- **REQ-002** — Run affected tests with coverage on pull requests, merge groups, main, local pre-submission, scheduled and dispatched runs. Require every applicable changed line and branch outcome to be exercised. Use the checked candidate and preserve original files.
- **REQ-003** — On changed executable lines enumerate all eligible arithmetic, comparison and boundary, Boolean, assignment and scalar literal replacements. Change one occurrence at a time. Where no such site exists prefer a type-correct behaviour replacement when possible. Label and count interruption-only probes separately as execution evidence.
- **REQ-004** — Run full diff-scoped mutation locally before submission and on every push to main. Also run it on the effective scheduled and dispatched diff and for ordinary pull request or merge group candidates with coverage probes and an ordinary mutant in every changed implementation file. Bound runtime explicitly and fail on incomplete execution rather than sampling.
- **REQ-005** — Supply repeatable, independent controls before any real product unit relies on the checks. Use the actual workspace and language tools without committing the planted product changes.

- **AC-001** — Include every new or changed executable product line and each outcome of changed decisions in both languages. Check the whole destination unless the shared comparison proves a relocation. For those moves check every changed line and branch and report lineage. An unchanged-only move has no applicable changed sites. A change with no applicable sites says so explicitly, without claiming a passing test. Verified by VER-001.
- **AC-002** — Each language passes with complete tests, fails with a missed line and fails independently with one missed outcome even if its line was hit. Missing, stale or incomplete applicable evidence fails. Verified by VER-002.
- **AC-003** — Each ordinary mutation has a site, change and verdict. Every survivor fails, even if suspected to be equivalent. An interruption cannot stand in for an ordinary mutation. An exercised but unchecked result leaves a survivor. A control with no applicable evidence cannot pass as tested. Verified by VER-003.
- **AC-004** — The committed local comparison and hosted modes name their base, head, files, lines, branches, mutants, detections and lineage. Every mode runs coverage. Local pre-submission, push, schedule and dispatch also run mutation. For a pull request or merge group, report an ordinary review result only for DEL-01-10’s candidate after coverage and full mutation succeed, with probes and at least one ordinary mutation in each implementation file. Missing applicable sites leave the change subject to review. A multi-commit push includes the whole pushed change. Missing tools, builds that fail, timeouts, survivors and missing or empty applicable reports give nonzero status and name the problem. Verified by VER-004.
- **AC-005** — The drill reports positive Rust and TypeScript counts separately for missed lines, missed branches and surviving ordinary mutations. Each clean companion passes. The check leaves no modified input or result file in the repository. Verified by VER-005.

## Production and Verification Method — Praxeology

- **VER-001** — Comparison with a named reference. Compare candidate files, lines and outcomes with a hand-enumerated pair of temporary Rust and TypeScript units in the real workspace. Exercise new, modified and generated source, a test-only edit and unchanged neighbouring lines. Pair a proven move with an ordinary copy and an edited move. Check the reported moves, coverage sites and mutation sites against the actual edits.
- **VER-002** — Executable check. Use the locked native Rust and Node test paths in disposable workspaces. Exercise both outcomes, omit one and then omit a changed statement. Remove a file from the observations and substitute a report from another head. Compare the input tree before and after.
- **VER-003** — Executable check. In both languages check representative sites in each operator family against an independently prepared list. Run effective assertions, then exercise the same changed boundary without checking its equality case. Require the changed comparison to survive the weak tests and be detected once the equality assertion is restored. Compare the full enumerated site list with attempted mutations, including multiple occurrences on one line. Distinguish interruption-only cases. In each language run an already failing control, a zero-test run and a clean control followed by a mutant that fails to compile or type-check. Require nonzero status naming each failure, with no detection credit.
- **VER-004** — Executable check. Run python3 -B -m product.checks.assurance with --event, --base and --head for each mode. Compare the observed lines and branches for pull request and merge group with the known population. Require the same coverage plus the full mutation results locally before submission and on push, schedule and dispatch. Compare a qualifying ordinary change with an uncovered branch, an undetected mutation and an extra type-only file in turn. Require no exception on any of the latter three. Check the effective revisions, including the first-parent default only for schedule and dispatch without a supplied base. Place a survivor before the final commit of a push and require failure against the explicit before revision. Interrupt work, exceed the deadline and remove a tool. Remove the mutation report, empty it and omit an individual verdict on applicable code. Check that each gives a named nonzero failure and no false detection, and that no partial run reports success.
- **VER-005** — Executable check. Run python3 -B -m product.checks.test_assurance_trials on the candidate. Inspect each of the six control outcomes, repeat with a required case removed, and compare the workspace with its state before the run.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer short, reproducible runs using the existing language tools. Reduce repeated builds without sampling sites, accepting survivors or turning a missing observation into success.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001 | AC-001 | VER-001 | A report populated only from executed files loses an entirely unexecuted changed file. A global coverage threshold cannot establish the result. |
| OUT-001 | OBJ-013 | REQ-002 | AC-002 | VER-002 | A line-only check misses the single-outcome defect. An old report or a probe that tests an unrelated build cannot satisfy the check. |
| OUT-002 | OBJ-013 | REQ-003 | AC-003 | VER-003 | A test that checks only for a crash misses the boundary error. Dropping a site, changing two together or counting an interruption as behavioural detection fails. |
| OUT-002 | OBJ-013 | REQ-004 | AC-004 | VER-004 | A last-commit-only comparison, automatic empty scheduled diff or silent limit on trials misses planted changes. Build or tool failure, a failed control or a missing test or verdict cannot count as a killed mutant. |
| OUT-002 | OBJ-013 | REQ-005 | AC-005 | VER-005 | Missing roots or tests cannot produce a successful empty demonstration. DEL-01-07 also exercises this drill through the gate. |
