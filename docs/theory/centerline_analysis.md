---
name: swbpipe-theory-centerline-analysis
description: Explain the centerline-analysis model and its engineering limits.
metadata:
  kind: explanation
  surface: reference
---

# Classical To Modern Centerline Analysis

## Purpose And Boundary

These notes explain why SWBPIPE treats routine global piping analysis as
a 3D centerline/frame problem and where that model stops. The intent is
educational: give users and contributors a shared mechanics vocabulary for the
model, solver results, rule-pack checks, validation evidence, and local FEA
handoff boundary.

This document is not a design-code guide. It does not reproduce protected
standards text, protected examples, standards tables, material allowables,
stress-intensification-factor tables, flexibility-factor tables, copied code
formulas, proprietary vendor data, private owner data, or private rule-pack
values. Mechanics statements are project-derived unless a source is identified
in the source notes. Public-source support added for this revision is
claim-limited: open mechanics and finite-element sources support general
statics, frame, and FEA context, not code-specific piping practice. External
public sources for the detailed history of classical piping flexibility
practice remain `TBD`. Extracted equations and explanatory narrative require
source verification before reliance; unverified extraction is not an accepted
design basis. Preserve the source, applicable assumptions, coordinate and unit
conventions, and the distinction between explanation and implemented behavior.

SWBPIPE outputs are software evidence for review. A mechanics solve,
user-rule check, report, or agent draft is not professional acceptance for a
project-specific piping design.

## The Centerline Idea

For SWBPIPE, the useful centerline idea is a practical abstraction: a
piping system can be represented by its connected centerline, with components,
supports, anchors, loads, and restraints attached to that line. Instead of
making every global study a wall-by-wall continuum model, the global model asks
how the connected run moves, what reactions develop, and what force and moment
resultants are recovered at engineering stations.

Open educational statics sources support the ordinary mechanics vocabulary used
here: forces, moments, equilibrium, internal reactions, and internal resultants.
Public NASA and MIT finite-element sources support the broader structural
analysis context in which a structure is idealized into connected elements or
model parts, loads are applied to the model, and displacements or resultants are
recovered. Those sources do not establish a detailed history of piping
flexibility practice; that historical lineage remains `TBD-public-history`.

For this note, the important modeling move is not a particular software
implementation or a protected method. It is the separation between:

- global flexibility of the connected piping network;
- local component behavior represented through user-supplied section,
  stiffness, flexibility, stress, or manufacturer data;
- acceptability checks that depend on the user's selected rules and project
  basis.

SWBPIPE preserves that separation. The public project may define schema
slots and mechanics interfaces for component modifiers and rule inputs, but it
does not bundle protected code values or proprietary component libraries.
User-supplied SIFs, flexibility factors, stress indices, allowables, load
combinations, component dimensions, and manufacturer stiffnesses remain input
data with provenance, not public defaults.

## Modern 3D Frame Interpretation

SWBPIPE maps the centerline idea to a 3D frame model. In the project
architecture, the primary global analysis model is a connected line-element
system. Nodes carry translational and rotational degrees of freedom. Elements
connect nodes, carry local axis definitions, contribute stiffness to a global
system, and recover local force and moment resultants after solving.

This is a conceptual bridge from the general finite-element/frame context into
the SWBPIPE architecture. NASA NTRS material for NASTRAN and MIT OCW
finite-element course material support the general idea of finite-element
structural modeling and finite-element procedures. SWBPIPE-specific
degree-of-freedom ordering, element contracts, diagnostics, result envelopes,
and source controls remain governed by the project documents named in the
source notes.

The current theory vocabulary is:

| Concept | Centerline meaning | SWBPIPE boundary |
|---|---|---|
| Node | A point on the analytical centerline where elements, supports, loads, or components meet. | Carries explicit mechanical degrees of freedom and must be backed by unit-aware model data. |
| Element | A centerline segment or component representation between nodes. | Provides mechanics behavior such as axial, torsional, bending, thermal, load, and recovery behavior as implemented by assigned solver slices. |
| Local frame | Element-specific coordinate basis used to express element behavior and result recovery. | Must transform consistently to the global model; unresolved conventions remain explicit `TBD`s, not hidden defaults. |
| Global frame | Common coordinate basis for assembly, supports, loads, displacements, reactions, and reporting. | Must remain unit-aware and deterministic for a stated model and solver basis. |
| Support or restraint | A boundary condition or stiffness contribution that limits motion or adds a reaction path. | Missing, invalid, or unsupported support data becomes a diagnostic, not an invented assumption. |
| Load case | A stated mechanical loading basis, such as weight, thermal change, pressure metadata, imposed displacement, or user-supplied loads. | Code-specific load combinations are not public defaults; rule-pack or project inputs provide them. |
| Resultant | A recovered force, moment, displacement, reaction, or mechanics stress component. | Resultants are mechanics outputs; code-category interpretation belongs to user rule packs and human review. |

This frame interpretation lets the project keep global mechanics testable and
auditable. A straight pipe element can be verified against open mechanics
benchmarks without importing protected standards data. Load application,
support behavior, stress recovery, and diagnostics can each be tested as
bounded software surfaces.

## What The Global Model Is Good For

The global centerline model is intended for system-level piping behavior:

- displacement and rotation response of the connected run;
- support, anchor, spring, guide, line-stop, and equipment terminal reactions;
- element force and moment resultants;
- mechanics-only stress recovery from open quantities and user-supplied section
  or pressure basis data;
- deterministic diagnostics for incomplete models, invalid restraints,
  singular systems, nonconvergence, or unresolved assumptions;
- reproducible report evidence for a competent reviewer.

The model is especially useful because it keeps the entire system connected.
Thermal growth, imposed displacements, restraint layout, support stiffness,
weight distribution, and load-case algebra are global effects. A local shell or
solid mesh can answer a different question in more detail, but it does not
replace the need to understand the whole line's load path.

The source support for this section is conceptual. It relies on public statics
and finite-element sources for ordinary mechanics vocabulary and structural
modeling context, while project governance defines which SWBPIPE
results, diagnostics, and provenance records are exposed to users.

## Operating Conditions And Thermal Strain

A real line runs at several operating modes (design, operating, hydrotest,
upset), and each line segment has its own temperature in each mode. Model
document 0.9.0 lets a user state those values once, in named operating-condition
sets, and lets a load case say which condition it uses. DEL-02-01 owns the design and its numerical policy, and
DEL-05-01 records how it relates to a
typed temperature change.

The principle is that a condition set is a source of values, not new mechanics.
On the pressure-free route a case's use of conditions resolves, before anything
else in the solve, into exactly the records an ordinary case carries:

- **Temperature.** For each pipe, the temperature change ΔT = T − T₀ between the
  case's condition temperature T and the pipe's set installation temperature T₀
  becomes an ordinary thermal primitive in kelvin. Assume small strain,
  linear elasticity, a uniform ΔT along the element, a constant user-entered
  expansion coefficient α (1/K), a uniform section of area A (m²) and modulus
  E (Pa), and axial force N (N) positive in tension. The axial strain is then
  ε = N/(E·A) + α·ΔT. A free element (N = 0) has the free thermal strain
  ε = α·ΔT and grows by δ = ε·L = α·ΔT·L. An element whose ends are held
  (ε = 0) carries N = −E·A·α·ΔT: compression when it is heated (ΔT > 0).
  The frozen `restrained_thermal` case of `validation/references/rt_g5_s2_conditions/`
  corroborates the restrained case: a member force of E·A·α·ΔT in compression.
  That reference set records itself as candidate, pending refutation.
  Condition temperatures drive thermal strain only: the case's
  one elastic basis (`modulus_basis_ref` or `modulus_basis_temperature`) is
  unchanged, and no per-element E(T) is introduced.
- **Added weight.** Each set's uniform added weight (a line load the user types,
  with the axis it acts along, since the model has no vertical axis) becomes an
  ordinary weight primitive on each pipe carrying the set, beside the case's
  other weights.
- **Wind exposure.** The pipes whose set is marked wind-exposed become the
  case's exposed pipes; the wind pressure, shape factor and direction remain the
  case's own entered inputs. The line load (N/m) is the load model's
  definition (DEL-05-01): the entered pressure (Pa) times the entered shape
  factor (dimensionless) times the pipe's exposed diameter (m). It is a
  definition, not an aerodynamic derivation. The pressure and the shape factor
  are the user's, and whether the model suits a line is the user's engineer's
  judgement.

**The temperature difference is exact, then rounded once.** Each authored
temperature is read as the decimal the user typed (its shortest round-trip
decimal; ties between 16- and 17-digit candidates go to the even digit), converted
to kelvin by its unit's exact definition (degC adds 273.15, degF is
(x + 459.67)·5/9, degR is x·5/9) and subtracted exactly in integer arithmetic;
the difference is rounded once to the nearest binary64. So 20.3 degC − 20.1 degC
gives the binary64 nearest 0.2, where a floating conversion of each temperature
before subtracting gives 0.19999999999998863. A temperature change typed
directly in degF or degR keeps its existing interval conversion (the value times
the binary64 5/9), so the two routes can differ in the last bit for the same
change: a typed 7 degF gives 3.8888888888888893 K, while 77 degF − 70 degF from
conditions gives 3.888888888888889 K. Typed K and degC changes of up to 15
significant digits agree exactly with the condition route. Absolute
temperatures are admitted within |value| ≤ 10⁶ in their own unit with a decimal
exponent of at least −24; anything outside, or below zero kelvin, is refused by
name.

Nothing is defaulted. A pipe without a set, a missing key, value or installation
temperature, a case that states temperature or wind exposure both through
conditions and through its own records, and a wind-exposure use without wind
inputs each refuse the case by name. These are mechanics inputs; they do not
encode any piping code's operating, design or occasional load definitions,
which remain the user's rule packs and professional judgment. The closed-form
checks of `validation/references/rt_g5_s2_conditions/` (restrained and free
thermal expansion, cantilevers under added weight and wind from conditions)
verify the connected resolution against hand formulas.

## Hydrostatic Test Reference And Device Replacement

The hydrotest contract in DEL-05-01 is solved on the exact route: a load case
declaring a hydrostatic test condition is admitted there and refused on the
pressure-free route. Its reference is the authored model geometry: a held
device has zero global displacement or rotation from that geometry, even when
the node's plant coordinates are nonzero. No preceding solved state or spring
load metadata supplies another datum. Holding replaces the device, suppressing
both spring stiffness and force/preload action, and recovers the replacement
reaction under the original support identity. At a prescribed zero a lingering
spring term may be numerically invisible, so source/plan and ledger checks are
needed alongside independent active/held numerical comparisons.

Contents are one per-case mass source shared with self-weight and eventual
modal mass. The authoritative authored case/condition context must survive
creation of another target case and inspection under a scratch case name; the
name of that temporary target does not choose a fluid density. No-use inputs
retain their section-density mechanics and dependency bytes. Test pressure is
explicit user input. No code-derived test factor, acceptance tolerance or code
compliance follows from a marked test result. A held test case beside static
seismic cases in one saved document is not yet shown (DEL-05-01).

## What The Global Model Does Not Decide

The global model is not a private rule library, a standards database, a
professional approval workflow, or a local-detail substitute. It does not
decide:

- which design code, owner standard, edition, or project basis applies;
- what protected code values, allowables, SIFs, flexibility factors, stress
  indices, component dimensions, or load combinations should be used;
- whether a user has the right to redistribute private or licensed source data;
- whether a local component detail is adequately represented by a line-element
  abstraction;
- whether a report is acceptable for professional reliance.

Those questions require user-supplied data, provenance, rule-pack evaluation,
private project governance, and competent human review.

## Rule-Pack Checks Are A Separate Layer

SWBPIPE separates mechanics from rule checks. The solver computes
mechanics quantities such as model findings, displacements, rotations,
reactions, forces, moments, stresses, convergence facts, and diagnostics.
Rule-pack evaluation is a separate user-data computation. It may map mechanics
results into user-defined categories, check required inputs, evaluate
user-supplied expressions, and report user-rule outcomes.

This separation matters because a mechanically solved model can still be
incomplete for rule checking. For example, a model may have enough information
to solve displacements and reactions while still missing a user-required
allowable, SIF, flexibility factor, component source, load-combination mapping,
or provenance field. In that case, the appropriate software behavior is an
explicit finding, not a silent default.

## Mechanics Verification And Validation

Mechanics verification asks whether the software solves the stated mechanics
problem correctly within declared tolerances. The current project validation
strategy names frame mechanics, piping loads, stress recovery, nonlinear
supports, rule packs, and reports as separate benchmark families. This is
deliberate: a passing frame benchmark does not prove a user-rule pack is
complete, and a user-rule check does not prove professional acceptance.
Validation asks whether the model and its assumptions adequately represent the
intended physical application, using applicable independent evidence and human
judgment. Numerical verification, conceptual explanation and reference-software
comparison do not by themselves establish that application validity or
professional acceptance.

For centerline analysis, useful verification evidence includes:

- simple beam and frame fixtures with invented or permissively sourced values;
- transformation checks for inclined members and local/global result recovery;
- thermal-growth and imposed-displacement cases;
- support reaction and singular-model diagnostics;
- stress recovery checks for open mechanics components;
- protected-content and provenance review for public examples and report
  templates.

Open educational and public-domain mechanics sources may support the concepts
behind a fixture family, but they do not authorize copying textbook examples,
source formulas, tables, or values into public validation files. Public fixtures
still need original, invented, public-domain, or otherwise permissively cleared
provenance.

Apply the accepted solver strategy in DEC-023 and the governed tolerance
records under DEC-026 at their stated reach. Unmeasured tolerance entries,
application-specific validation and remaining release evidence retain their
own verification and acceptance requirements; the theory note supplies none
of those outcomes.

## Local FEA Handoff Boundary

Local FEA is a handoff path for questions that are not well answered by a
global centerline model alone. Typical local-analysis subjects include nozzles,
trunnions, lugs, branch details, attachments, specialty components, or local
load introduction regions. In those cases, the global model can provide
boundary loads, displacements, reactions, or context, while the local shell or
solid model studies local stress distribution, geometric detail, contact,
load introduction, or component-specific behavior.

The handoff boundary should preserve:

- the model and result basis used to derive local loads or displacements;
- units, coordinate frames, sign conventions, and load-case identity;
- source and provenance for component, material, and rule data;
- warnings, assumptions, incomplete inputs, and limitations;
- hash or version references where the project supports them.

The handoff should not imply that SWBPIPE has performed the local FEA,
accepted the local model, or made the professional judgment for the project.
External FEA setup, meshing, boundary conditions, material modeling, local
acceptance criteria, and final interpretation remain outside the global solver
authority unless a future governed integration explicitly implements and
validates them.

The public sources cited here support local FEA only as a broad finite-element
analysis context. They do not provide SWBPIPE acceptance criteria,
mesh-quality policy, local-model validation, external-solver endorsement, or
professional approval.

## Practical Reading Of Results

A centerline result should be read as an answer to a declared model, not as a
property of the physical plant by itself. Review should consider:

- whether the physical centerline, nodes, components, supports, and restraints
  match the intended project abstraction;
- whether units, material properties, section properties, load definitions,
  support stiffnesses, and component inputs are complete and sourced;
- whether missing values are solve-blocking, rule-check-blocking, or review
  limitations;
- whether stress recovery quantities are open mechanics components or
  user-rule categories;
- whether local details require a shell/solid handoff;
- whether the report preserves warnings, provenance, assumptions, hashes, and
  limitations.

The intended workflow is transparent review, not black-box acceptance.

## Source Notes

Source inventory status for this draft:

| Source ID | Status | Locator and source section | License / redistribution status | Claim scope | Review notes |
|---|---|---|---|---|---|
| `SRC-OPS-GOV` | `ACCEPTED` | `docs/PRD.md`; `docs/CONTRACT.md`; `docs/TYPES.md`; `docs/SPEC.md`; `docs/IP_AND_DATA_BOUNDARY.md`; `docs/VALIDATION_STRATEGY.md`; `docs/architecture/code_neutral_analysis_boundary.md`; `docs/architecture/analysis_status_semantics.md`; `execution/_Decomposition/SOFTWARE_DECOMP.md` and its accepted decision register. | Project-authored repository governance and architecture basis. | SWBPIPE scope, authority boundaries, source/provenance controls, protected-content exclusions, centerline/frame architecture, rule-pack separation, validation family separation, and professional-boundary wording. | Accepted for project-specific claims only. Does not supply external piping-history evidence. |
| `SRC-NASA-NTRS-NASTRAN-USER` | `ACCEPTED` | [NASA NTRS, "The NASTRAN user's manual," Document ID `19840013831`](https://ntrs.nasa.gov/citations/19840013831), metadata/abstract. | NTRS marks distribution as public and copyright as "Work of the US Gov. Public Use Permitted." | General finite-element structural-analysis context: structural models can be idealized with connected finite elements/grid points, with loads applied and displacements calculated. | Conceptual support only. No cards, procedures, formulas, examples, tables, or NASTRAN-specific implementation details are copied or adopted. Not used as piping-code history. |
| `SRC-MIT-OCW-FEA` | `ACCEPTED` | [MIT OCW, "Finite Element Procedures for Solids and Structures"](https://ocw.mit.edu/courses/res-2-002-finite-element-procedures-for-solids-and-structures-spring-2010/), course overview; [MIT OCW Privacy and Terms of Use](https://ocw.mit.edu/pages/privacy-and-terms-of-use/), Creative Commons license section. | MIT OCW states CC BY-NC-SA 4.0 for OCW materials unless otherwise marked. | General finite-element analysis context, assumptions, and linear/nonlinear procedure framing for engineering structures. | Citation support only. No course text, videos, images, formulas, examples, or third-party course media are reused. |
| `SRC-ENG-STATICS` | `ACCEPTED` | [Open Textbook Library, "Engineering Statics: Open and Interactive"](https://open.umn.edu/opentextbooks/textbooks/1047), book metadata and conditions of use. | Open Textbook Library lists CC BY-NC-SA conditions of use. | General statics vocabulary: forces, vectors, equilibrium, internal reactions, internal forces, and geometrical properties. | Citation support only. No examples, tables, steel-section properties, formulas, or values are copied. |
| `TBD-public-history` | `TBD` | Public/permissive source for historical development of piping flexibility analysis terminology. | `TBD`. | Historical lineage claims about classical piping flexibility practice. | Do not invent or overstate history. Current prose avoids detailed historical claims. |
| `TBD-open-frame-reference` | `TBD` | Public/permissive structural-analysis source for formula-level 3D frame element details if future theory prose adds formulas or derivations. | `TBD`. | Formula-level or derivation-level frame theory beyond the conceptual FEA/frame context cited above. | Current prose states a few relations (the thermal strain, growth and restrained force, and the wind load model's definition), each derived in the note or stated as the method's definition under DEL-11-03 REQ-004. It holds no formula-level frame theory, and no relation in it is taken from a source example. |
| `TBD-local-fea-reference` | `TBD` | Public/permissive source for local shell/solid handoff practice if future prose expands beyond project boundary language. | `TBD`. | Practice-specific guidance for local FEA handoff beyond the general FEA concept. | Current prose stays at boundary level and does not claim local FEA acceptance or professional adequacy. |

Rejected or excluded source classes for this draft:

- Protected standards text, figures, examples, code formulas, material
  allowables, SIF/flexibility tables, protected dimensional tables, and
  code-specific values.
- Proprietary commercial software examples, vendor benchmark data, private
  owner data, private rule-pack values, and uncleared manufacturer data.
- Any source whose license, redistribution status, or protected-content status
  is unclear enough that it cannot be cited in public documentation.
