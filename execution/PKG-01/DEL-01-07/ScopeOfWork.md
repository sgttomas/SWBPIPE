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

- **CLM-001** — DEL-01-01 supplies the workspace and hosted check, DEL-01-02 selects tests and checks generated files, and DEL-01-03 enforces build order. DEL-01-08 and DEL-01-10 supply hygiene, ownership and review evidence. DEL-01-09 informs reviewers separately. This piece connects and exercises the required checks outside the product. DL-71 records the departure from the selected Library. This scope defines the replacement. The previous checks and standing rule govern until the implementation and standing instructions merge together.
- **CLM-002** — Limit changes to validate_conflict_markers.py to diagnostic handling. Register test_gate_trials.py only as a data reader in SPEC_READERS. No execution permission changes. A warrant is one adjacent line above a required run or action step saying which criterion, interface invariant, boundary rule or fixed defect it holds and how. The actual workflows and local actions determine the steps.
- **CLM-003** — DEL-01-04 supplies the real-window runner in phase 2. DEL-01-05 retains the wider content and all-commit checks. Neither those steps nor the owner's sign-off are established by the trials here.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Preserve the required harness verdict on the exact revision, both routes and their safety checks. On each push to main select over the entire pushed change. Follow DEL-01-02 REQ-002, REQ-003 and REQ-011 for the PR suite selection, verified documents and prior evidence. Run the full suite nightly and on dispatch. Preserve the failing-main report and independent review of every pull request. Neither the time target nor a coverage report can grant or withhold a pass.
- **REQ-002** — Require a one-line `# Warrant:` immediately above every required run or action step in the gate, nightly and main-watch workflows and their local composite actions. Keep the names of retained checks and the existing permissions. When retiring the mandatory assurance job, keep the native build and window asset check (DEL-10-09/AC-008) required on both routes and on full runs, except for independently verified documents without product work and the previous-run exception in REQ-001. Keep the selected default and feature-enabled tests, including all-feature checks for units with features, except where DEL-01-02 REQ-002 lets a pull request leave the case-solving and solver-kernel repeat to the nightly run.
- **REQ-003** — Check all changed candidate blobs on every route, including binary data and link targets. Preserve conflict, credential, link, private-term and repository boundary protections. Do not print sensitive content.
- **REQ-004** — Use the pinned dependencies and complete source history required by each check. Keep the raw change for safety, ownership and review. Report each unsuccessful main attempt, including an earlier attempt followed by a successful retry. Preserve the existing exclusions for skipped and superseded watch events. A confirmed material regression found anywhere blocks. Agent 0 distinguishes failure of a required check or a product assertion from missing evidence using the actual jobs and logs. A reported failure cannot be dismissed as an interruption without evidence. A failed or missing required result blocks the pull request. On main, Agent 0 retries missing required evidence once on the same commit. The reporter retains read-only access to workflow runs. Until recovery, block affected changes and disarm affected merges. Block all when exposure is uncertain, including loss of a shared safeguard. Incomplete supplementary work alone opens an issue without stopping merges. Preserve the repair route and owner reservations.
- **REQ-005** — Run the permanent trials for changes to the gate, its configuration or checks, ownership, boundaries, hygiene, exclusions or routing, and in the full suite. Exercise the live commands and the configuration that selects them.
- **REQ-006** — Exercise a representative cross-boundary path with deterministic evidence tied to the checked head. Keep generated bindings under the generator comparison.
- **REQ-007** — Use the recorded product route and numerical selection alongside the hosted job times. Check the actual selector output for the same revision and attempt. Job names alone cannot establish selection. Exclude document routes, schedules and manual full runs from both cohorts. Report the time window, sample count and median active minutes separately for product changes without and with the numerical comparison. Target 20 and 60 minutes respectively. A single attempt over 30 minutes without the comparison or 75 minutes with it requires an owner decision on the obligation. Allow one bounded repair for measured duplication or a concrete defect. Do not start a second capacity or reliability repair of the same control within 30 days before that decision. Separate scheduling delay from execution. A timeout never counts as success.

- **AC-001** — Safety runs on both routes. All required jobs, including readers of changed documents, must succeed. A missing, failed, cancelled or wrongly skipped required job prevents success. The permitted document-only workspace skip still works. Every pull request requires independent review even with no reported risk. Verified by VER-001.
- **AC-002** — The step inventory matches the workflow and action definitions. A missing, empty, detached or generic warrant fails. Each warranted step has a specific purpose its command serves. Retained check names and workflow and job permissions are preserved. Both workflows require `product.checks.native_build` on the exact head with full history, offline Git reads and the existing pinned tools on macOS ARM64. Only the default-branch watcher may write issues. Verified by VER-002.
- **AC-003** — Refuse `.env` and `.env.*` files except `.env.example`, private key stores and compiled executables or libraries by signature, even renamed. Reject a detected credential regardless of suffix and an escaping link. Safe examples and permitted data remain usable. Verified by VER-003.
- **AC-004** — All required checks use the intended revisions and tools. The verdict rejects incomplete required evidence. Report failures and interruptions separately, even on the same commit. A retry may recover missing evidence. It cannot erase a confirmed failure. Uncertain classification cannot release a blocker. The main-first check and Agent 0 together enforce REQ-004. Record the affected work and the grounds for any narrower block on the issue. Neither another commit nor completion of a different job supplies the missing evidence. Verified by VER-004.
- **AC-005** — Each adverse case has a passing control and reaches its intended check. Cover disallowed dependencies, unowned and ambiguous paths, an outside location masking a part, lost move evidence, omitted tests or verdicts, stale bindings and a broken client or stale result under AC-006. Include missed changes within a push, conflict markers, credentials, forbidden files and binaries, escaping symlinks, each hygiene rule, missing warrants and each review trigger. Verified by VER-005.
- **AC-006** — A disposable client enters a signed tip force, saves, reopens and reads it. The check rejects failure, changed content, missing output or evidence from another run or revision. Hand-edited or stale generated bindings fail independently. Verified by VER-006.
- **AC-007** — For a completed attempt use the length of the longest required chain, summing serial jobs and counting parallel jobs by their longest duration. Identify the attempt and report elapsed time and waiting separately. Keep faults, retries and missing timing visible. At an overrun and before a second capacity or reliability repair of one control within 30 days, Agent 0 gives the owner the failure it protects against, distinct findings, execution and waiting costs, maintenance, risk and cheaper alternatives. At phase close reconsider checks without demonstrated incremental protection. Zero catches alone does not retire a safety boundary. Consider the severity and a credible adverse trial. Verified by VER-007.

## Production and Verification Method — Praxeology

- **VER-001** — Executable check. Exercise both routes and aggregates with clean, failed, missing, cancelled and improperly skipped jobs, including an external reader selected only by a document. Remove safety from each in turn. Exercise a merge group on a synthetic history. Require independent review with and without reported reasons. No verdict may depend on coverage or a mutation score.
- **VER-002** — Executable check and judgment by the independent reviewer. Run python3 -B -m product.checks.warrants on the actual definitions and on copies with new steps and removed, empty, generic and detached warrants. Independently compare check names and workflow and job permissions to the base. Plant a rename of a retained job and added write access separately and require rejection. Remove the native build step on each route and in the full suite. Check that the trial fails. Exercise a unit with feature-only tests. The independent reviewer compares each warrant with the work the step performs. A step with no governing purpose fails this examination.
- **VER-003** — Executable check. Pass inert files through the actual scanner and both routes. Include text, binary and symlink cases, conflicting edits, forbidden paths, disguised ELF, Mach-O, PE and WebAssembly, and clean image and compressed data. On both routes pair a clean non-UTF-8 image producing a whitespace diagnostic with genuine conflict markers. Check that detection survives and that no diagnostic discloses source bytes or sensitive fragments.
- **VER-004** — Executable check and trial by use. Check the event, before commit or merge base, head and results on a pull request, merge group, multi-commit push ending in documentation, schedule and both dispatches. Reject a missing or stale required result. Exercise the real reporter and main-first decision on simulated runs. Include a confirmed regression, incomplete extra work, a mixed failure and an earlier incomplete issue followed by a confirmed regression on the same commit, a failed safety scan, an unreadable report and a repair. Exercise one retry at the same commit, recovery, continuing uncertainty, bounded impact and an unrelated change. Check Agent 0’s decisions separately from what GitHub can enforce with the current permissions.
- **VER-005** — Executable check. Run python3 -B -m product.checks.gate_trials in a disposable checkout. Change one fact at a time. Compare failure and review reasons with the planted paths and rules. For each adverse case, disable the responsible sub-control in isolation in a test copy. For routing also omit the expected trigger from a report. The trial must now fail. Verify selection on relevant changes and in the full run. Include test_lineage.py and test_planned_moves.py. A missing control suite fails. Show the regression job selects test_run_record_leaks.py.
- **VER-006** — Executable check. Drive a separate process through the real verdict check with fresh output, a deliberately reversed sign, a failed process and missing, reused and stale results. Change a generated binding, its input and its generator separately, checking both stale and regenerated states.

- **VER-007** — Comparison and judgment. Compare the reported times with hosted timestamps and the numerical selection recorded by the job for both selections. Reject classification by job name or duration alone. Include a schedule and a document change. Exercise a delayed parallel job, a retry, a missing time, and values on and above each threshold. Show the owner decision point for a second repair and a phase review. Narrowing, relocating, replacing or explicitly funding an obligation remains the owner’s choice.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer fewer steps and shorter checks by using the existing jobs and verdicts. Never trade away an affected test, a failure signal or required independent examination.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001 | AC-001 | VER-001 | Each intended route passes its control. An omitted reader, missing review reason or false success after dropping safety fails. |
| OUT-001 | OBJ-013 | REQ-002 | AC-002 | VER-002 | A boilerplate line or a warrant attached to another step cannot hide an extra step. Check names and permissions against the base even if candidate tests change. Judgment checks meaning beyond syntax. |
| OUT-001 | OBJ-013 | REQ-003 | AC-003 | VER-003 | The intended finding must explain rejection without exposing a sample. Extension-only filtering or rejecting all binary inputs fails. |
| OUT-001 | OBJ-013 | REQ-004 | AC-004 | VER-004 | Last-commit-only selection, a lost failure, a retry on the wrong head or a blanket stop for unfinished extra work fails the trial. |
| OUT-002 | OBJ-013 | REQ-005 | AC-005 | VER-005 | The clean case must pass. A wrong failure reason, absent trigger or disabled sub-control makes its trial fail even if another check rejects the same change. |
| OUT-002 | OBJ-013 | REQ-006 | AC-006 | VER-006 | The path cannot pass on a process exit alone or a previous artifact. This proves the evidence check only. Repeat with real runner evidence when DEL-01-04 lands. |
| OUT-001 | OBJ-013 | REQ-007 | AC-007 | VER-007 | Counting parallel work twice or including runner waits distorts the budget. A slow result cannot waive another check. |
