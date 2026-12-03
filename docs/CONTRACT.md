---
name: swbpipe-contract
description: Define SWBPIPE product invariants and responsibility boundaries.
metadata:
  kind: instruction
  surface: requirements
---

# CONTRACT — OpenPipeStress Invariant Catalog

This document depends on [TYPES.md](TYPES.md); informs [SPEC.md](SPEC.md).

This document defines SWBPIPE product invariants. The repository's `AGENTS.md`
governs development; product safety, data and professional boundaries
below remain effective.

## 1. Invariant index

|ID|Invariant|Enforcement|
|---|---|---|
|OPS-K-HIER-1|Packages are flat work domains; deliverables are the smallest production units.|SOFTWARE_DECOMP coverage audit; human review|
|OPS-K-ID-1|Package, deliverable, scope, objective, decision, and issue IDs are stable and not reused.|Decomposition registers; review|
|OPS-K-IP-1|The public repository must not contain protected standards text, tables, figures, examples, copied code formulas, material allowables, SIF/flexibility tables, protected dimensional tables, or proprietary commercial data.|Contributor review; report linter; legal review|
|OPS-K-IP-2|Every public data contribution must include source, provenance, license/redistribution status, contributor certification, and review disposition.|Data import validator; contribution checklist|
|OPS-K-IP-3|Suspected protected content must be quarantined and escalated; agents must not paraphrase protected tables into public data.|Stop rule; human/legal review|
|OPS-K-DATA-1|Code-specific values are user-supplied or lawfully imported private data, not bundled public defaults.|Rule-pack completeness checker; library governance|
|OPS-K-DATA-2|Missing solve-required or rule-check-required values are explicit findings, never silent defaults.|GUI warnings; solver/rule engine validation|
|OPS-K-DATA-3|Materials, components, SIFs, flexibility factors, allowables, and rule-pack values carry provenance fields.|Schema validation|
|OPS-K-AUTH-1|Software and agents must not claim to certify, seal, approve, authenticate, or declare engineering code compliance for reliance.|Report templates; product-claims policy; review|
|OPS-K-AUTH-2|Human acceptance records, if used, bind to specific model/rule/report hashes and do not survive content changes without re-review.|Audit manifest; hash checks|
|OPS-K-MECH-1|The primary global analysis model is a 3D centerline/frame model; shell/solid FEA is a local-analysis handoff path.|Architecture review; docs|
|OPS-K-MECH-2|The solver computes mechanics; rule packs evaluate user-defined acceptability; professional compliance remains human judgment.|Analysis status model; reports|
|OPS-K-UNIT-1|All calculations, formulas, imported values, and exports must be unit-aware and dimensionally checked.|Unit tests; schema validation; rule evaluator|
|OPS-K-SOLVER-1|Solver changes require deterministic verification tests before release.|CI; V&V gate|
|OPS-K-SOLVER-2|Nonlinear support behavior must report convergence, active-set state, and unresolved non-convergence.|Solver tests; result schema|
|OPS-K-RULE-1|Public rule-pack examples must use invented non-code values and clear non-engineering notices.|Contribution review; report linter|
|OPS-K-RULE-2|The expression evaluator is sandboxed; rule packs cannot execute arbitrary code.|Security tests; architecture review|
|OPS-K-RULE-3|Rule packs are versioned, checksummed, source-noted, and marked public/private.|Rule-pack schema validation|
|OPS-K-REPORT-1|Reports must disclose model version, solver version, rule-pack checksum, source/provenance notes, warnings, assumptions, and limitations.|Report generator tests|
|OPS-K-REPORT-2|Public report templates and examples must not reproduce protected standards content.|Report protected-content linter; human review|
|OPS-K-PRIV-1|Private project, material, component, and rule-pack data must not be committed to the public repository. Per `D-T0-04` (open residency) / `DEC-051`, the app does not enforce data residency on the agent / model-provider channel: when the owner configures a model provider (local, Anthropic, or other), private project/model and Class-B data may be transmitted to it, with no further app-side guard, opt-in gate, or indicator. The public-commit and third-party-IP prohibitions (`OPS-K-IP-1/2/3`, `IP_AND_DATA_BOUNDARY`) and telemetry-off-by-default (`OPS-K-PRIV-2`) are unaffected.|Public-commit CI checks; user-controlled provider configuration; review|
|OPS-K-PRIV-2|Telemetry is off by default and cannot include private engineering/code data. (This telemetry guarantee is preserved under `D-T0-04`/`DEC-051`; the separate agent / model-provider channel is governed by `OPS-K-PRIV-1`, not this invariant.) (A harness the embedded agent runs on may report its own use to its supplier under the person's settings in it; that reporting is the harness's and is not this invariant's telemetry (DEL-16-06, the owner's decision, which narrows PRD §20.5 and §20.3).)|Security review; telemetry tests|
|OPS-K-GOV-1|The human project authority selected `MIT` as the project license on 2026-09-22 (`D-74`), superseding the 2026-06-03 selection of `PolyForm-Noncommercial-1.0.0`; governance and release records must state the selected license without treating it as legal advice, professional approval, certification, sealing, authentication, or a code-compliance claim.|Maintainer policy; release review|
|OPS-K-GOV-2|Maintainer authority, release authority, and public-governance decisions must be recorded in public governance artifacts before they are treated as project policy.|Maintainer policy; decision records|
|OPS-K-GOV-3|Public releases must disclose scope, validation status, known limitations, data-boundary constraints, and professional-responsibility limitations.|Release checklist; human review gate|
|OPS-K-GOV-4|Maintainers must apply IP, provenance, privacy, and protected-content review before accepting public repository contributions.|Contribution review; protected-content gate|
|OPS-K-AGENT-1|Agents must not invent engineering values, scope, source citations, or legal conclusions; unknowns become `TBD`.|Agent instructions; review|
|OPS-K-AGENT-2|Agents must surface conflicts and gaps rather than silently resolving them.|Review; conflict/open issue registers|
|OPS-K-AGENT-3|Development work stays within authorized scope; use current deliverable sources.|Root AGENTS.md|
|OPS-K-AGENT-4|Owner-reserved commitments, risk acceptance and releases require owner direction; ordinary development follows the standing Git grant.|Root AGENTS.md|

## 2. Enforcement map

| Enforcement point | Invariants checked |
|---|---|
| Decomposition review | OPS-K-HIER-1, OPS-K-ID-1, OPS-K-AGENT-3 |
| Schema validation | OPS-K-DATA-2, OPS-K-DATA-3, OPS-K-UNIT-1, OPS-K-RULE-3 |
| CI/test suite | OPS-K-UNIT-1, OPS-K-SOLVER-1, OPS-K-SOLVER-2, OPS-K-RULE-2, OPS-K-REPORT-2 |
| Contributor review | OPS-K-IP-1, OPS-K-IP-2, OPS-K-IP-3, OPS-K-RULE-1 |
| Report generation | OPS-K-AUTH-1, OPS-K-MECH-2, OPS-K-REPORT-1, OPS-K-REPORT-2 |
| Human review gate | OPS-K-AUTH-1, OPS-K-AUTH-2, OPS-K-AGENT-4 |
| Security/privacy review | OPS-K-PRIV-1, OPS-K-PRIV-2, OPS-K-RULE-2 |
| Maintainer/release governance | OPS-K-GOV-1, OPS-K-GOV-2, OPS-K-GOV-3, OPS-K-GOV-4, OPS-K-IP-1, OPS-K-IP-2, OPS-K-IP-3, OPS-K-AUTH-1 |

## 3. Retired invariants

None.
