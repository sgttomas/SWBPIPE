---
name: swbpipe-overview
description: Introduce SWBPIPE, its development status and documentation.
metadata:
  kind: explanation
  surface: reference
---

# SWBPIPE

SWBPIPE is a code-neutral piping design engine and stress-model authoring
workbench. It computes open, auditable piping mechanics. The responsible
engineer supplies the governing data and decides whether to rely on the results.

Use the desktop to author piping models, organize loads, inspect mechanics
results and diagnostics, and prepare reports and supported downstream handoffs.
Available analyses and export routes have explicit scope and limitations.
SWBPIPE does not establish code compliance or professional approval.

> **Open the mechanics; protect the standards; empower the engineer.**

## Development status

Development toward the first publication-ready **v1.0** stopped in December
2026. SWBPIPE is being rebuilt from a new product definition before any
release; the code here is the line that stopped, and the rest of this section
describes it.
The release baseline is **macOS 15 or later on Apple silicon**; Windows development does
not yet establish a qualified Windows release. Source builds and passing CI
are development evidence, not a released or accepted engineering product.

The [v1.0 release target](docs/RELEASE_TARGET_v1.0.md) is no longer in force.
It records the capabilities and exit criteria that line aimed at; it is not a
list of features delivered.
The [release limitations](docs/RELEASE_LIMITATIONS_v1.0.md) record the
refusals listed there and whether Agent 0 had declared each acceptable. Package
version strings and older 0.1.0 documentation are not evidence of a release.

**Known numerical defect on development main:** the solver's integrity check
rests on an inverse-norm bound the product does not verify, so that check
establishes no error bound, and no nonlinear support-state confirmation
resting on it, for any solve. The retained-precision and pressure-source
recovery certificates are separate and are not affected. The desktop says
what the solver's checks found and that they do not measure the error, and
the result reader's verdict carries the bound as not verified; a result
document's own tokens, the file outputs and the rendered report's diagnostics
table do not yet carry that status. Exit criterion 18 is not met;
[LIM-026](docs/RELEASE_LIMITATIONS_v1.0.md#lim-026--swbpipe-does-not-verify-the-ordinary-solves-error-bound-a-result-says-what-the-solvers-checks-found-not-that-it-passed)
names the maintained false-pass and false-state witness and what remains. The
solver's tokens are not independent assurance.

A separate [structured quantity-edit defect, LIM-027](docs/RELEASE_LIMITATIONS_v1.0.md#lim-027--a-bare-structured-quantity-edit-can-store-its-number-beside-the-old-unit),
can store a bare entered number beside the old unit and publish a result for
that unintended physical input. The entry identifies the executed witness and
which authoring paths it does and does not establish.

## Start here

- [User guide](docs/user_guide/index.md): model workflows, result interpretation and documented limitations; check each section's stated implementation basis.
- [Build and release guide](docs/BUILD_AND_RELEASE.md): source-build prerequisites, verification and packaging procedures.
- [Validation strategy](docs/VALIDATION_STRATEGY.md) and [theory](docs/theory/centerline_analysis.md): calculation basis and verification approach.
- [Documentation index](docs/README.md): product contracts, developer guides and validation references.

The product is defined by the [PRD](docs/PRD.md), which the owner accepted in
December 2026 as the basis for the rebuild. The stopped line's commitments
are in its own PRD, in Git history, and in its release target and deliverable
contracts; no one is working toward them.
Source development and passing checks do not
establish an engineering approval or product release.

## Layout

| Path | Contents |
|---|---|
| [core/](core/) | Engineering implementation in Python and Rust |
| [apps/](apps/) | Application and authoring interfaces |
| [api/](api/), [schemas/](schemas/) | Application boundaries and structured formats |
| [tests/](tests/), [fixtures/](fixtures/) | Maintained tests and invented fixtures |
| [validation/](validation/) | Numerical references and qualification support |
| [tools/](tools/) | Build, checking and release-preparation tools |
| [docs/](docs/) | Product basis, guides, theory and validation strategy |
| [execution/](execution/) | ScopeOfWork, Work and dependency conditions |

## Contributing

Read the [repository instructions](AGENTS.md), then locate the affected
`execution/PKG-nn/DEL-nn-nn/` folder. `ScopeOfWork.md` states commitments and
acceptance criteria, and `deliverable.yaml` states dependency conditions and
code/check pointers.

From the SWBPIPE repository root, query the relevant inputs and consumers:

```sh
python3 -m tools.deliverables --project . neighborhood DEL-nn-nn
```

Replace `DEL-nn-nn` with the affected deliverable ID. The
[deliverables tool guide](tools/deliverables/README.md) covers impact,
changed-path and dependency queries. Run `python3 -B -m product.checks.local` for local feedback.
[Local checks](product/checks/README.md#local-feedback) explains planning,
integration and the [registered checks](software-workflow.json).

Earlier decomposition registers, lifecycle procedures and agent-run records
remain recoverable through Git and archive tags.

## License and professional boundaries

See the [MIT License](LICENSE), [IP and data boundary](docs/IP_AND_DATA_BOUNDARY.md)
and [validation strategy](docs/VALIDATION_STRATEGY.md). Product claims retain their
stated scope and qualification limits.

T3 Code served as a design reference for SWBPIPE's agent interface.
**SWBPIPE is an independent, unofficial project. It is not affiliated with,
endorsed by, or maintained by T3 Tools, Inc.**
See the [third-party notices](docs/THIRD_PARTY_NOTICES.md#t3-code) for
the T3 Code MIT license.
