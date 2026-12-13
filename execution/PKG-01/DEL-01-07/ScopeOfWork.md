---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-07
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197, SOW-198]
package_objective_refs: [OBJ-013]
---

# The required check and its adverse trials

## Purpose and Objective Traceability

A passing change must mean that the checks selected for that change ran
on its actual head and that the evidence belongs to it. Prove this on
both the document and product routes before dependent work begins.

DEL-01-07 contributes to OBJ-013 in PKG-01, phase 1. Under PRD/CON-04,
each change must pass the checks it bears on before merge (SOW-197).
Generated files must agree with their generators (SOW-198).
The basis is the [decomposition](../../_Decomposition/DECOMPOSITION.md)
§§10, 15–16 and the selected Library’s software activation method.

## Deliverable Definition — Ontology

- **OUT-001** — The required jobs and their step warrants in the hosted workflows and actions, with checks under product/checks/ and tools/. Serves SOW-197.
- **OUT-002** — Permanent adverse trials and a representative client under product/checks/, exercising the real check configuration. Serves SOW-197 and SOW-198.

- **CLM-001** — DEL-01-01 supplies the workspace and hosted check, DEL-01-02 selects tests and checks generated files, and DEL-01-03 enforces build order. DEL-01-08, DEL-01-09 and DEL-01-10 supply the source, test and review checks. This piece connects and exercises them. All work here is outside the product.
- **CLM-002** — Limit changes to validate_conflict_markers.py to diagnostic handling. Register test_gate_trials.py only as a data reader in SPEC_READERS. No execution permission changes. A warrant is one adjacent line above a required run or action step saying which criterion, interface invariant, boundary rule or fixed defect it holds and how. The actual workflows and local actions determine the steps.
- **CLM-003** — DEL-01-04 supplies the real-window runner in phase 2. DEL-01-05 retains the wider content and all-commit checks. Neither those steps nor the owner's sign-off are established by the trials here.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Preserve the required harness result on the exact revision. Keep both routes and all existing protections. Run the required check on every push to main and the full suite nightly and on dispatch. Retain the nightly issue report and the main-first check. The standing duty to disarm remains with agents. No check changes review authority.
- **REQ-002** — Require a one-line `# Warrant:` immediately above every required run or action step in the gate, nightly and main-watch workflows and their local composite actions. Preserve the existing check names and permissions.
- **REQ-003** — Check all changed candidate blobs on every route, including binary data and link targets. Preserve conflict, credential, link, private-term and repository boundary protections. Do not print sensitive content.
- **REQ-004** — Install the pinned dependencies in every job that runs a check or its regressions. Supply full history, including move evidence for both hygiene and assurance. Check safety, ownership and all review triggers on the raw change. Run changed-product coverage on pull requests, merge groups, main, schedule and dispatch. Run mutation on each push to main, on the effective scheduled or dispatched change, and for ordinary pull request and merge group candidates with the applicable sites required by DEL-01-09.
- **REQ-005** — Run the permanent trials for changes to the gate, its configuration or checks, ownership, boundaries, hygiene, exclusions or routing, and in the full suite. Exercise the live commands and the configuration that selects them.
- **REQ-006** — Exercise a representative cross-boundary path with deterministic evidence tied to the checked head. Keep generated bindings under the generator comparison.

- **AC-001** — Safety runs on both routes. Required jobs, including readers of changed documents, must succeed. A missing, failed, cancelled or wrongly skipped required job prevents success. Each applicable review reason appears even when the checks pass. An empty list alone cannot qualify a change for reduced review. Only the same ordinary candidate from DEL-01-10 and passing mutation and coverage evidence from DEL-01-09 on the exact comparison can qualify it under the standing rules. The permitted document-only workspace skip still works. Verified by VER-001.
- **AC-002** — The step inventory matches the workflow and action definitions. A missing, empty, detached or generic warrant fails. Each warranted step has a specific purpose its command serves. The existing check names and workflow and job permissions are preserved. Only the default-branch watcher may write issues. Verified by VER-002.
- **AC-003** — Refuse `.env` and `.env.*` files except `.env.example`, private key stores and compiled executables or libraries by signature, even renamed. Reject a detected credential regardless of suffix and an escaping link. Safe examples and permitted data remain usable. Verified by VER-003.
- **AC-004** — On clean supported runners each command sees the intended revisions. Missing tools, a wrong base or failed assurance cannot yield green. Each event runs the comparisons in REQ-004. A failed main run reaches the existing nightly issue report. Once the issue is open, the main-first check fails on a subsequent unrelated pull request. Verified by VER-004.
- **AC-005** — Each adverse case has a passing control and reaches its intended check. Cover disallowed dependencies, unowned and ambiguous paths, an outside location masking a part, lost move evidence, omitted tests or verdicts, stale bindings and a broken client or stale result under AC-006. Include missed lines and branches, surviving mutations, conflict markers, credentials, forbidden files and binaries, escaping symlinks, each hygiene rule, missing warrants and each review trigger. Verified by VER-005.
- **AC-006** — A disposable client enters a signed tip force, saves, reopens and reads it. The check rejects failure, changed content, missing output or evidence from another run or revision. Hand-edited or stale generated bindings fail independently. Verified by VER-006.

## Production and Verification Method — Praxeology

- **VER-001** — Executable check. Exercise both route decisions and their aggregates with clean, failed, missing, cancelled and improperly skipped jobs, including an external reader selected only by its document input. Compare runs with the exact revision and job set. Observe safety on both routes and remove it from each in turn. On both routes require review without a positive ordinary result. In a built window module compare a passing change and companion test with a test that exercises both branches but misses a boundary error. Require a surviving mutation to fail the job. Include a change with one unmeasured implementation file and require review. Compare each applicable trigger, path and reason, including an empty list when none applies. Exercise merge groups on synthetic Git histories without enabling a hosted queue.
- **VER-002** — Executable check and judgment by the independent reviewer. Run python3 -B -m product.checks.warrants on the actual definitions and on copies with new steps and removed, empty, generic and detached warrants. Independently compare check names and workflow and job permissions to the base. Plant a rename and added write access separately and require rejection. The independent reviewer compares each warrant with the work the step performs. A step with no governing purpose fails this examination.
- **VER-003** — Executable check. Pass inert files through the actual scanner and both routes. Include text, binary and symlink cases, conflicting edits, forbidden paths, disguised ELF, Mach-O, PE and WebAssembly, and clean image and compressed data. On both routes pair a clean non-UTF-8 image producing a whitespace diagnostic with genuine conflict markers. Check that detection survives and that no diagnostic discloses source bytes or sensitive fragments.
- **VER-004** — Executable check. Start from clean job environments. Compare installed tools and invocations to the selected checks. Exercise actual workflow commands and job and step conditions on applicable code for a pull request, synthetic merge group, main push, schedule and both dispatch entries. Check the event, base, head and results against DEL-01-09/AC-004. Require coverage for every case and mutation for push, schedule and dispatch. Omit a step or route, remove the mode and substitute a wrong mode separately. Each omission or mismatch must be detected. Feed success and failure through the actual job and watcher logic in isolated trials, including a synthetic multi-commit push with a surviving mutation followed by a document-only commit. Trace the failed reader through harness to the simulated issue and main-first check. Inspect hosted runs for the jobs applicable at this head.
- **VER-005** — Executable check. Run python3 -B -m product.checks.gate_trials in a disposable checkout. Change one fact at a time. Compare failure and review reasons with the planted paths and rules. For each adverse case, disable the responsible sub-control in isolation in a test copy. For routing also omit the expected trigger from a report. The trial must now fail. Verify selection on relevant changes and in the full run. Include test_lineage.py and test_planned_moves.py. A missing control suite fails. Show the regression job selects test_run_record_leaks.py.
- **VER-006** — Executable check. Drive a separate process through the real verdict check with fresh output, a deliberately reversed sign, a failed process and missing, reused and stale results. Change a generated binding, its input and its generator separately, checking both stale and regenerated states.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer fewer steps and shorter checks by using the existing jobs and verdicts. Never trade away an affected test, a failure signal or required independent examination.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001 | AC-001 | VER-001 | Each intended route passes its control. An omitted reader, missing review reason or false success after dropping safety fails. |
| OUT-001 | OBJ-013 | REQ-002 | AC-002 | VER-002 | A boilerplate line or a warrant attached to another step cannot hide an extra step. Check names and permissions against the base even if candidate tests change. Judgment checks meaning beyond syntax. |
| OUT-001 | OBJ-013 | REQ-003 | AC-003 | VER-003 | The intended finding must explain rejection without exposing a sample. Extension-only filtering or rejecting all binary inputs fails. |
| OUT-001 | OBJ-013 | REQ-004 | AC-004 | VER-004 | A job relying on a prior installation, a last-commit-only push, a missing event comparison or an aggregate ignoring failed mutation is detected. No settings change or live failure on main is needed. |
| OUT-002 | OBJ-013 | REQ-005 | AC-005 | VER-005 | The clean case must pass. A wrong failure reason, absent trigger or disabled sub-control makes its trial fail even if another check rejects the same change. |
| OUT-002 | OBJ-013 | REQ-006 | AC-006 | VER-006 | The path cannot pass on a process exit alone or a previous artifact. This proves the evidence check only. Repeat with real runner evidence when DEL-01-04 lands. |
