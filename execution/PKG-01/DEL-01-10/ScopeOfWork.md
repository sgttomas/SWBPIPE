---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-10
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197]
package_objective_refs: [OBJ-013]
---

# Tracked paths and review triggers

## Purpose and Objective Traceability

A reviewer needs to see which parts a change reaches and which rules it
affects. Account for every tracked path and identify all reasons for
independent examination. Distinguish ordinary implementation work from
other changes with no reported reason.

DEL-01-10 contributes to OBJ-013 in PKG-01, phase 1. Under PRD/CON-04,
each change must pass the checks it bears on before merge (SOW-197).
The basis is the [decomposition](../../_Decomposition/DECOMPOSITION.md)
§§10, 15–16 and the selected Library’s software activation method.

## Deliverable Definition — Ontology

- **OUT-001** — The committed change reader in product/checks/changeset.py and its tests. Serves SOW-197.
- **OUT-002** — The ownership and review check, outside inventory, tests and usage under product/checks/. Serves SOW-197.
- **OUT-003** — The separate comparison for source-line checks in product/checks/lineage.py and its tests. Supply this after OUT-001 and before hygiene or assurance, including the planned entry files tested by test_planned_moves.py. Serves SOW-197.

- **CLM-001** — DEL-01-02 chooses tests, DEL-01-03 checks the build order and live departures, DEL-01-08 identifies source suppressions and skips, and DEL-01-07 integrates the reports. These checks are outside the product. Register test_policy.py in SPEC_READERS only to read specification data for its fixtures. Execution from that tree remains forbidden.
- **CLM-002** — Supply OUT-001 first, then OUT-003. Neither needs the policy report or hygiene results. DEL-01-08 and DEL-01-09 use both before this piece finishes. The completed policy report consumes the hygiene facts. DEL-01-09 reuses its classification when checking for ordinary changes.
- **CLM-003** — An owner here is a product part or a named outside location, distinct from the pieces of work whose code paths may overlap. The source of the parts, their published entries and consequence flags is execution/PRODUCT_STRUCTURE.md. Use the existing reader in product/checks/structure.py for committed specification data.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Resolve the checked-out head and the intended comparison base from Git. Read original committed objects throughout, ignoring local replacement objects. For pull requests and merge groups require the unique merge base. Compare a local pre-submission change directly to its explicit base. Require an explicit nonzero before revision on every push. Only schedule and dispatch may use the first parent when no base is supplied.
- **REQ-002** — Assign every tracked path in the compared revisions exactly once using §13, the workspace and active departure records. Use product/checks/outside.json for explicit outside locations not already there. The most specific outside location wins. Never allow an outside entry to mask a product part.
- **REQ-003** — Report each applicable class independently with its path and reason. Class 1 covers modifying, weakening or removing existing checks, fixtures, expected values or lint, CI, gate and exclusion configuration, and adding skips, ignores or suppressions even with reasons. Class 2 covers PRODUCT_STRUCTURE.md, published interfaces, their definitions and routed paths, external pins or lock entries and departures.
- **REQ-004** — Class 3 covers scope commitments, acceptance and verification, using the entire ScopeOfWork.md unless factual descriptions are mechanically isolated. Class 4 covers every part marked high consequence. Class 5 covers standing authority, roles, workflows and other governing prose. A needs or path reconciliation alone is not a class 3 or 5 change.
- **REQ-005** — Publish a deterministic report of the comparison and its classifications. Require positive evidence for any ordinary candidate under product/checks/POLICY.md. An empty trigger list alone never suffices.
- **REQ-006** — For hygiene, coverage and mutation alone, compare a proven move of ordinary source from core/ or apps/ into product/ in the same language with its original blob. Require the same source path, mode and bytes at the base as at a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1, the destination absent at the base except for the planned entry file below, the source gone at the head and a unique one-to-one move preserving bytes and mode in the committed history before any edits. Require the original source unchanged up to the move and the destination continuous from the move to the head. Only ordinary edits may follow. Recreating the source or deleting the moved file breaks this proof. No author assertion or list can confer this treatment.

  The only permitted existing destination is the unchanged 100644 entry file from the original workspace at 17a512f77c61319cc9ba611a4dcde509c9678da4, still at the same module root marked planned in the base §13. It is either an empty Rust `src/lib.rs` or the TypeScript `index.ts` containing exactly `export {};` followed by one LF. Remove it in a separate preceding commit limited to those entry file removals (DEL-01-01/VER-005). Then require the same unique byte-preserving move before any edits.

- **AC-001** — The change contains both sides' paths, bytes and modes and the one-based added or changed lines in the new text. Preserve deletion paths. A move to a new path counts as deletion and addition, including every destination line. For an existing path keep the raw base-to-head modification. Dirty and untracked files cannot change the result. Missing history, a missing required base, an invalid or all-zero base, ambiguous merge base, mismatched head or unreadable input fails. Verified by VER-001.
- **AC-002** — The inventory matches Git including tests, configuration, documentation and other non-shipped files. Missing or ambiguous assignments, overlapping part and outside roots, or a combined unit fail. The separate self-weight plan has the loads part as its sole owner. Verified by VER-002.
- **AC-003** — Alterations, moves and deletions trigger the affected reasons on either side of the change. A public entry without an exact path mapping is covered conservatively by its part. No classification rests on a declaration by the author. Verified by VER-003.
- **AC-004** — Report all applicable classes even on a single path. A change to a consequence flag or a move out of a part cannot hide the previous classification. A factual needs-only change by itself leaves these two reasons absent. Verified by VER-004.
- **AC-005** — The policy command reports resolved base and head, tracked population and owners, review_required true, and all trigger numbers, paths and reasons. Only a whole change confined to ordinary TypeScript implementation and optional new companion tests in one already built, low-consequence window part with no published interface on either side may yield an ordinary candidate. Report the part and paths only with no triggers or hygiene findings and only if the head contains the supplied target commit. Withhold the candidate on a hunk with more lines removed than added or evidence of source inspection in a new test. Invalid inputs or missing hygiene facts fail. It grants no authority to approve, arm or merge. Verified by VER-005.
- **AC-006** — Keep every path and the separate deletion. Only a proven destination gets the original path, bytes and mode as its old side and the new line numbers changed from that blob. New paths keep every destination line for ordinary moves, copies and ambiguous or unproved moves. Unproved replacements of existing files retain the raw changed lines. Missing required Git evidence fails. The report identifies baseline, move count and each source, destination and changed-line count. A planned entry file qualifies only under REQ-006. Same-commit replacement never qualifies. Preserve OUT-001, all raw safety and review checks, Git history and DEL-03-01/VER-007. Verified by VER-006.

## Production and Verification Method — Praxeology

- **VER-001** — Comparison with a named reference. Compare the reader with independently enumerated Git trees and known changed lines on disposable histories, including divergent branches, a multi-commit push, a merge, mode-only changes, binary files, additions, deletions and moves. Test missing and ambiguous revisions, a mismatched head, an untracked file and a dirty working copy. Require identical results for the same committed inputs despite local edits.
- **VER-002** — Comparison with a named reference. Enumerate the tracked paths at both commits independently of the report. Check owners against the build roots, §13 and the explicit inventory. Plant a missing, duplicated, shadowed and nested location and exercise D-5 activation and closure with loads and the kernel always distinct.
- **VER-003** — Executable check. Change each class 1 and 2 subject independently, including a reasoned suppression, a fixture changed in place, a removed check, a changed pin, and an interface in an unmapped part. Compare the reports with expected trigger numbers and paths.
- **VER-004** — Executable check. Exercise each class, a high-consequence interface, a changed verification entry, standing prose and a needs-only control. Move a file across a boundary and change the flag in the same candidate. Compare all reasons with the planted set.
- **VER-005** — Executable check. Run python3 -B -m product.checks.policy --event pull_request --base origin/main --head HEAD and repeat on fixed histories with and without reasons. Compare repeat runs, including a missing input. Show that omitting any required trigger from the reported result fails the comparison. Pair a qualifying change with a planned part, another part, a publishing part, edits to existing tests, a declared reader input, a suppression, a move and a factual declaration change. Also try a target that gained a published interface after branching, a deleted guard beside new code and a test that inspects the function text. Require each to lose eligibility.
- **VER-006** — Comparison with a named reference. Pass known Git histories through lineage.for_source_checks and lineage.report. Pair an exact move with a subsequent single edit, a copy, a changed base, a different language or mode, twin candidates, a combined move and edit without a prior exact move, a deletion and recreation, and incomplete history. Compare original and adjusted records, including the report. In both languages remove the exact planned entry file first and show the move qualifies, then add an edit and require it checked. Deny attribution for wrong content, mode, location or standing, unrelated changes in the removal commit, same-commit replacement, ordinary overwritten destinations, copies and interrupted history. Use a local Git replacement to make a built root appear planned and require the original standing to govern. Compare git log --follow and confirm the raw report still sees the whole change.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer native build facts and one classification of each path. Reduce duplicate rules without hiding an owner, a changed line or any reason for review.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001 | AC-001 | VER-001 | The reader gives the committed changes only. A dropped path, wrong line, last-parent substitution or comparison of the wrong head fails. |
| OUT-002 | OBJ-013 | REQ-002 | AC-002 | VER-002 | Every tracked path occurs once with its correct owner. A tree count alone misses a substituted path. A nested outside entry selects its narrower location. |
| OUT-002 | OBJ-013 | REQ-003 | AC-003 | VER-003 | Removing an old path from the candidate cannot erase its reason. A justified suppression still appears. Missing or substituted reasons fail. |
| OUT-002 | OBJ-013 | REQ-004 | AC-004 | VER-004 | Reporting only the first reason, relying solely on the new tree or treating every declaration edit as a scope change fails. |
| OUT-002 | OBJ-013 | REQ-005 | AC-005 | VER-005 | The command cannot pass with partial evidence. The policy report alone never removes review. The report alone does not establish that a review happened. |
| OUT-003 | OBJ-013 | REQ-006 | AC-006 | VER-006 | Only the proven unchanged lines lose new-line status. Losing an edit, granting an ambiguous move or an ordinary replacement, losing a deletion or omitting a used move from the report fails. |
