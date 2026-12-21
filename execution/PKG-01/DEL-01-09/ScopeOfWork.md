---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-09
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-197]
package_objective_refs: [OBJ-013]
---

# Advisory coverage for independent review

## Purpose and Objective Traceability

Reviewers need to see which changed behaviour has been exercised
and where to look for a missing test. A compiler or runtime can report
execution. The reviewer checks whether the test would detect a wrong
answer. The distinction matters when a failure path could leave a
model half edited or the wrong case on screen.

DEL-01-09 contributes to OBJ-013 in PKG-01, phase 1. Under PRD/CON-04,
each change must pass the checks it bears on before merge (SOW-197).
The basis is the [decomposition](../../_Decomposition/DECOMPOSITION.md)
§§10, 15–16 and 19. DL-71 supersedes the coverage, mutation and
review-exception provisions of the selected Library for this project.

## Deliverable Definition — Ontology

- **OUT-001** — Commands and guidance under product/checks/ for producing native reports outside the repository. Serves SOW-197.
- **OUT-002** — Examples and controls showing what a report can and cannot establish. Serves SOW-197.

- **CLM-001** — The subject is Rust and TypeScript product code in the parts of §13. Tests, tooling, reference data and the reference runner are outside that population. DEL-01-10 supplies the comparison. DEL-01-02 selects the affected tests.
- **CLM-002** — Use Rust compiler coverage and the JavaScript runtime’s coverage of compiled window code. Retain their own units of observation. Indicate where generated code, macro expansion or absent source maps prevent attribution. Do not implement a second source analyser, insert project probes or enumerate mandatory mutations.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Give reviewers a reproducible way to measure the relevant tests on the committed head. Identify the comparison, files, tools and tests used. Keep the reports outside the repository and the required verdict.
- **REQ-002** — Show measurable gaps and limitations. Distinguish absent or failed measurement, an unobserved file and a measured zero. Do not infer source coverage from an unrelated test or silently reuse earlier output.
- **REQ-003** — Require independent examination of the affected behaviour. Use the report where available. An uncovered line alone cannot block a merge. A missing decisive test, failed required check or unmet criterion still blocks the affected pull request. The author or reviewer may use a targeted fault or a standard mutation tool to investigate a specific risk.
- **REQ-004** — Remove the custom instrumentation, mutation engines, scoring and assignment logic, mandatory runs and their exclusive checks. Preserve committed export for native and window trials, the Node test reporter, the historical hash inputs, exclusion checks, configured test profiles and the protections of DEL-10-09.

- **AC-001** — A reviewer can reproduce Rust and window observations on an identified head with the normal locked toolchains and their coverage facilities. A clean run does not edit tracked inputs. Verified by VER-001.
- **AC-002** — A partial or unavailable report identifies its limits and never counts as test success. Neither its absence nor a numerical coverage threshold determines the required verdict. Verified by VER-002.
- **AC-003** — A passing test that observes no relevant result does not establish the criterion. A demonstrated fault leads to an effective regression test. No mandatory run or exception depends on mutation or coverage. Verified by VER-003.
- **AC-004** — The workspace, reader and installed application checks still consume the same committed inputs and account for real test results. No command, configuration, selector or trial depends on the retired engines. Verified by VER-004.

## Production and Verification Method — Praxeology

- **VER-001** — Trial by use. Use a small real Rust test and a compiled window test. Identify the exact revisions, explain where the tools locate the exercised code and compare with the source and test. Check the working tree afterwards.
- **VER-002** — Executable check and trial by use. Omit a file, withhold a tool and offer stale output separately. Check how the report identifies each limit. Hold required outcomes fixed and show that the absence of coverage cannot change the verdict. A failing required test still fails.
- **VER-003** — Judgment by the independent reviewer. Exercise a boundary with a weak assertion, change the behaviour in a disposable copy, then require a specific assertion to catch it. Check that the gate requires review both with and without coverage. This example exercises the guidance. Routine work does not require a planted change.
- **VER-004** — Executable check and independent examination. Inspect both workflows, the source and consumers, test collection and specification reader permissions. Run export, asset, profile, exclusion and test-result controls. Include altered checkout bytes, a missing test result and an invalid desktop asset. Verify the retired implementations and their exclusive readers are gone.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer a test that distinguishes the correct answer from a plausible mistake. A missing rollback check needs a behaviour test. A new numerical case needs independent grounds for its expected result.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-013 | REQ-001, CLM-001 | AC-001 | VER-001 | The observations belong to the stated run and the reviewer can identify the exercised behaviour. |
| OUT-001 | OBJ-013 | REQ-002, CLM-002 | AC-002 | VER-002 | Silent reuse, fabricated coverage or a required verdict changed by an advisory report fails. |
| OUT-002 | OBJ-013 | REQ-003 | AC-003 | VER-003 | Execution without an effective assertion leaves the criterion unproved. |
| OUT-002 | OBJ-013 | REQ-004 | AC-004 | VER-004 | Keeping an unused custom engine or losing a live protection fails examination. |
