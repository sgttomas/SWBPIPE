---
name: swbpipe-docs
description: Map product documentation and its authority boundaries.
metadata:
  kind: explanation
  surface: reference
---
# SWBPIPE documentation

[Chirality thesis](https://github.com/sgttomas/chirality-library/blob/main/docs/thesis/README.md) develops the reasons for this engineering
design environment and its place in the Chirality approach. It is explanatory
research; the PRD and adopted product documents retain their authority.

SWBPIPE computes open, auditable piping mechanics. The responsible engineer
supplies the governing data and accepts engineering reliance.

- [v1.0 release target](RELEASE_TARGET_v1.0.md) and [release limitations](RELEASE_LIMITATIONS_v1.0.md): what the stopped line had to meet before publication and what it refused. Neither is in force; neither claims completed delivery. Older 0.1.0 guides retain their stated source basis.
- [PRD](PRD.md): what SWBPIPE is for and what it must do. Accepted by the owner in December 2026 as the basis for the rebuild.
- [Contract](CONTRACT.md), [specification](SPEC.md), [types](TYPES.md): product invariants and interfaces.
- [User guide](user_guide/index.md), [developer guide](developer_guide/index.md), [contributor guide](contributor_guide/index.md).
- [Build and release](BUILD_AND_RELEASE.md), [CI](CI_STRATEGY.md), [release quality](RELEASE_QUALITY_GATES.md), [historical 0.1.0 release notes draft](RELEASE_NOTES_v0.1.0_DRAFT.md).
- [Completeness and reconciliation map](COMPLETENESS_MAP.md): which PRD outcomes are delivered today, document drift and the proposed work plan (replaceable, basis commit stated).
- [Validation strategy](VALIDATION_STRATEGY.md), [validation manual](validation_manual/index.md), [theory](theory/centerline_analysis.md), [hanger sizing theory](theory/hanger_sizing.md).
- [IP and data boundary](IP_AND_DATA_BOUNDARY.md), [claims](claims_registry.md), [security](security/threat_model.md).

Start at the repository's [AGENTS.md](../AGENTS.md): development toward v1.0
has stopped and the product is being rebuilt, so the documents listed here,
the PRD excepted, describe the line that stopped.
Its commitments and dependency conditions live in the deliverable
folders. From the repository root, use `python3 -m tools.deliverables --help`
for neighbourhood, impact, changed-path and dependency queries. Historical
plans, registers and source editions remain recoverable through Git/archive tags.
