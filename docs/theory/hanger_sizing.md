---
name: swbpipe-theory-hanger-sizing
description: Explain hanger-sizing mechanics, evidence and current limits.
metadata:
  kind: explanation
  surface: reference
---

# Hanger Sizing

## Purpose and boundary

This note explains how SWBPIPE sizes variable spring hangers and constant-effort
supports from the user's own hanger catalogue. It covers the inputs, the method,
its assumptions and its limitations. It is written from the implemented engine
(`core/analysis/hanger_sizing`) and its governing scope
(`execution/PKG-04/DEL-04-11/ScopeOfWork.md`); where the two are cited, the
scope governs and the code follows it.

Every rule below is a mechanics or arithmetic statement written for SWBPIPE. No
supplier catalogue, supplier selection procedure or standards text is used, and
none ships. The load-variation limit, the travel allowance and the selection rule
are the user's inputs. A selected record is the record that meets the user's own
tests on the user's own model. Sizing does not judge whether a hanger is suitable for
a service, and it does not determine code compliance.

## What is built, and what is not yet

| Capability | State |
|---|---|
| The sizing arithmetic, fit tests, selection and verification arithmetic | Built (slice 1a) |
| Hanger library format 1.1.0, with a per-record working load range | Built (slice 1b) |
| The derived solves on the pressure-free route, the full sizing run and the library reader | Built (slice 1c) |
| A published result document, its Rust reader and test-only Python verifier, and a headless runner entry (`openpipestress-runner size-hangers`) | Built (slice 1d-α); the user guide's §7.1 describes the entry |
| The hanger table's CSV export | Built (increment 3) |
| Recording a sizing as an analysis run | Not built; awaits the joint analysis-run design |
| The desktop request form, hanger table, detail view and application of a run's selections | Built (increment 3); the user guide's §7.1 describes them |
| The report's hanger-sizing section | Not built |
| Sizing on the exact pressure route, load/reference-state documents included (see *The exact pressure route*) | Built in the engine, the result document and the headless entry (increment 4) |
| A variable spring carrying its cold load in the model's own solve (preload) | Built (DEL-04-11 REQ-014), on both routes |
| Forming the hot-load basis in the design operating case's support state | Not built; waits for the solve to hold another case's support states |

A sizing run publishes a result document, shown in the desktop and returned by the
headless runner; nothing is published to a report yet. This note describes the method,
not a desktop screen.

## Inputs

Every input is required. The engine supplies no value for any of them.

- **The library:** one imported hanger library (see *Library records*).
- **The candidates:** support ids, each with its family policy:
  - `variable`: variable spring records only;
  - `constant`: constant-effort records only;
  - `variable_else_constant`: constant-effort records only when no variable record
    fits.
- **The weight case:** a load case of the model.
- **The support state of the weight solve:** only the weight case's own converged
  state is admitted today.
- **The design operating case,** and any further operating cases to check (stated,
  even when there are none).
- **The load design:** hot or cold.
- **The variation limit** λ, a positive ratio, and its reference load: each case's
  operating load, or the hot-load basis.
- **The travel allowance** a, a length of at least zero, added at each end of the
  travel span.
- **The selection rule:** smallest capacity, or least variation.
- **The solver mode** of the user's own solve of these cases.

A named case must be a load case, not a combination. It may not carry a test
condition, because a hydrotest holds its springs, which is not the state a hanger is
sized in. A case may be named in only one role.

The weight case's content is the user's. Sizing does not check that it holds only
weight, and every load it carries enters W. The run returns the load categories each
named case carries as authored, so that a weight case with thermal or other loads can
be seen as such.

## Candidates

A candidate is a support of the model that:
- acts on exactly one translational DOF (UX, UY or UZ): its single rigid restraint,
  or, for a variable spring hanger with no rigid restraint, the DOF its stiffness
  declares (its top-level stiffness or else its hanger's, as the solver takes it). A
  single restraint whose stiffness declares another DOF acts on two, and is refused
  (`HANGER_SIZING_CANDIDATE_DOF_UNSUPPORTED`);
- has a record that carries no direction;
- is not nonlinear, a snubber or an anchor;
- shares its node and DOF with no other support. "Shares" counts every DOF another
  support acts on: its rigid restraints, its nonlinear DOF, and its stiffness DOF,
  taken from its top-level stiffness or else its hanger's, as the solver takes it;
- is not referenced by another model object: a load targeted at the support,
  another support's friction normal-reaction source, or a reference to it in a case's
  analysis state other than its own support state;
- on a load/reference-state document, has in every named case exactly one ordinary
  support state: active, with no boundary motion, base motion or device reference
  (`HANGER_SIZING_CANDIDATE_MOVED` otherwise, a missing or repeated state included).
  Sizing names a missing state itself: the force solves remove the candidate, so the
  operating cases' solves would never observe it.

Apart from its DOF, the candidate's present family and hanger data are not read,
because every derived solve replaces the candidate. A placeholder support can
therefore be sized before any hanger data exists, and an authored or applied variable
spring hanger or constant-effort support is sized again.

A candidate's force acts along the **positive axis of its DOF**, the convention the
constant-effort support already uses. Nothing infers "up". In a model whose vertical
axis is +Z, a hanger candidate restrains UZ and its force is positive upward.

## The installed position and the spring law

All positions are measured from the model's drawn geometry, u = 0, along the
candidate's positive DOF axis. The drawn geometry is taken as the **installed
position**: the pipe is erected at its drawn position, and the spring is set there.

A variable spring of rate k set to the load F_cold at the installed position carries

  F(u) = F_cold − k·u

at any position u. The same law is used everywhere: in the sizing arithmetic, in the
verification pass, and in the model's own solve (DEL-04-11 REQ-014).

**This is an assumption.** Setting a spring at a settled cold position, or with an
erection offset, is outside this method, and SWBPIPE offers neither. Where the cold-condition position u_C is not
zero, the installed setting F_cold and the cold-condition load F_C differ. The engine
returns both, and only F_cold is a setting. The published result states the
assumption in its basis statement, and the desktop's hanger table labels the two
loads separately.

## The method

### Hot-load basis

The weight case is solved with every candidate made a rigid restraint of its DOF.
Each candidate's reaction along its DOF is its **hot-load basis** W: the load the
hanger must carry where the rigid support was.

A W that is not positive refuses the whole request, naming each such candidate
(`HANGER_SIZING_LOAD_NOT_POSITIVE`). Such a reaction would put the hanger in the
opposite sense, and sizing never flips a sign.

### Positions

The weight case and each operating case are then solved with every candidate
removed and replaced by a nodal force W along its DOF, with no stiffness. The
candidate's displacement there is its position:
- u_C in the weight case, the **cold condition**;
- u_i in each operating case i, and u_D in the design operating case.

In a linear model, u_C is zero at every candidate up to rounding, because the force W
equals the rigid reaction. With lift-off, gaps or friction it need not be. It is
never subtracted: it enters the loads and the travel span as a position in its own
right.

Every candidate is replaced at once, so each W and each position already includes the
other candidates being rigid, or being replaced by forces.

### Derived solves

Each of these solves is a modified copy of the user's own solve request, sent
through the product's ordinary solve entry, the same one the model's own cases use.
Solve-time processing of the case, such as resolving operating-condition sets,
therefore applies exactly as in the model's own solve. A copy keeps only the case it
solves. It is never saved, never returned as a model and never passes through the
operation route, so the stored model is unchanged by a sizing run.

Before projection, the product's `admit_source_before_assembly` entry checks the
complete source after the candidate eligibility checks and their permitted
neutralisation. Only the named candidates become rigid guides on their admitted
DOF, with their hanger, stiffness and nonlinear members removed. No case,
combination, support, state, load or reference is removed for source admission.
The source the result binds remains the unchanged authored request.

The entry reuses ordinary product checks and effective-case resolution without
another solve. An excluded ledger primitive stays excluded. A refusal uses
`HANGER_SIZING_DERIVED_SOLVE_FAILED`, names `source`, and carries the product's own
diagnostic codes and affected identities. Admission has a cost: it parses and
normalises a working copy, resolves cases and selected material bases, and prepares
their effective loads. It does not establish convergence, stability or the later
computed-quantity checks of a case sizing does not solve; every selected derived
solve still performs the ordinary solve's checks. Document kind and version are
unchanged by projection and are checked by the first derived solve.

If a derived solve is refused, fails to converge, publishes a blocking diagnostic or
omits a value sizing needs, the whole request is refused, carrying that solve's
diagnostics (`HANGER_SIZING_DERIVED_SOLVE_FAILED`). No partial table is produced. A
candidate whose removal leaves the model without stability is reported this way: it
was carrying stability, not only load.

### The exact pressure route

A request on the exact pressure route (a model with a `pressure_contract`) is sized as
one on the pressure-free route, and the result states its route: `pressure_free` or
`exact_pressure`. Each derived solve keeps the model's route and the settings that
apply to its retained case. Pressure elongation is included precisely when the
authored selection names that case: the derived selection then names only that case.
Otherwise the derived document omits the setting, whose absent form means off;
it never writes an empty selection. Other model settings are preserved.

On a load/reference-state document each case carries a ledger of the stored loads it
applies (`load_sources`) and a state for every support. A derived document keeps them
consistent:
- a candidate made rigid or a spring keeps its support state;
- a candidate replaced by a force loses its support state with the support;
- each added force (the replacement force, and a spring's cold-load force in the
  verification) is entered in that case's ledger at factor 1.

Without the ledger entry the added force would not act, and a kept state of a removed
support is refused by the solve; the tests show both. A case without an analysis
state applies its stored loads, as on the pressure-free route, and nothing of this
applies.

### Nonlinear supports

Each derived solve is a full solve of its case, and lift-off, gaps, one-way supports
and friction converge to the states that case produces. Friction is the solve's
static, history-free friction. W is formed in the weight case's own state.

Forming W in the design operating case's state is outside this method for now. A
support that lifts off in the hot position carries no weight there, and the reactions
can redistribute, which may increase a nearby hanger's load. SWBPIPE does not form W
that way yet. The result warns, by name, of every nonlinear
support whose state differs between the weight solve and the design operating solve
(`HANGER_SIZING_SUPPORT_STATE_DIFFERS`), so the user can judge whether W represents
the hot condition. It warns in the same way where replacing the candidates by their
forces found another equilibrium in the weight case
(`HANGER_SIZING_COLD_REFERENCE_STATE_DIFFERS`).

A derived solve also carries its own numerical standing. A solve the solver's
own checks found nothing against stands as `solver_checks_passed`: that is the
solver's report, and asserts no verified error bound. SWBPIPE does not verify
the bound the ordinary solve's integrity check rests on, so every sized result
states `integrity_bound` as `not_verified` (`inverse_norm_bound_not_verified`,
LIM-026) whatever its solves' standings. Where a solve's standing is anything
other than `solver_checks_passed`, the result discloses it by the solve's label
with the exact standing token and that unverified bound
(`HANGER_SIZING_DERIVED_SOLVE_INTEGRITY`). Where the product could not form a
case's displacement correction, its warning is carried by the solve's label with the
product's message unchanged (`DISPLACEMENT_CORRECTION_UNAVAILABLE`). Neither refuses
the request; the sized values inherit that solve's standing.

Every derived solve states its standing positively as `solver_standing`, the same
token its integrity disclosure carries when it has one, and beside its nonlinear
supports' states its `support_state_confirmation`: what the solver's integrity record
of that solve's case says of the converged support state, read from the producer's
fixed text at the record's end. A solve with nonlinear supports reads
`solver_reported_established` when the record holds the confirmed-state line once
and, after it and the clause on support relative-displacement rows if present,
ends or continues with the case's S11-G recovery-guard prefix
(`" S11-G recovery guard (R-b'): load case <case> is Sensitive because "`). The
prefix is matched by its start, as the report standing matches it, so the text
after it is not read; issue #609 tracks tightening both. The solve reads
`not_attempted_reason_not_recorded` or `not_established_detail_quoted` (with the
solver's one reason quoted as `detail`) when the record ends with the
not-established sentence, and `no_confirmation_record` for every other record,
such as one ending with the displacement-correction-unavailable sentence. A solve
without any reads `not_applicable`. This is the rule the report standing uses,
with two deliberate differences: the report standing does not recognise the
relative-displacement clause, which sizing reads as established (issue #609); and
a blank reason, which the producer never forms, is `no_confirmation_record` here
rather than quoted. The producer withdraws a case's confirmed state when its
displacement correction fails, so a solve with a
`DISPLACEMENT_CORRECTION_UNAVAILABLE` disclosure never reads
`solver_reported_established`; every reader refuses a result that pairs them. A reason is blank
when it consists only of the 30 code points that Rust, Python or JavaScript treats as
whitespace (U+0009–U+000D, U+001C–U+0020, U+0085, U+00A0, U+1680, U+2000–U+200A,
U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF); the engine, every reader, the schema
and the desktop use that one set. An established
state is the solver's report and rests on the same unverified bound; it is not an
independently verified confirmation.

### Variable spring loads

For a variable record of rate k:
- **Hot design** sets the spring to carry W in the design operating case:
  F_cold = W + k·u_D.
- **Cold design** sets it to carry W in the cold condition: F_cold = W + k·u_C.

From the law, F_C = F_cold − k·u_C, and F_i = F_cold − k·u_i in each operating case.

The **load variation** of case i is the change of load between the cold condition and
that case, over the chosen reference load R_i (F_i, or W):

  v_i = |F_C − F_i| / R_i = k·|u_i − u_C| / R_i.

### Travel span and allowance

The travel span runs from the least to the greatest of {0, u_C, u_1 … u_n}. It
includes the installed position and the cold condition. The required travel is the
span plus 2a, the allowance at each end. For a variable record, the loads at the ends
of the span, widened by k·a at each end, form the load envelope:

  [F_cold − k·(max + a), F_cold − k·(min − a)].

### Fit tests and selection

Records are tested in a fixed order, and a record's first failed test is its reason.

**Variable record:**
- **E1:** it carries a rate, a working load range and a travel range;
- **E2:** its stiffness DOF is the candidate's DOF;
- **V0:** F_C and every F_i are positive;
- **L:** the load envelope lies within the working load range;
- **T:** the required travel is within the travel range;
- **V:** every variation is within λ.

**Constant-effort record:**
- **E1:** it carries a working load range and a travel range;
- **L:** W lies within the range;
- **T:** the required travel is within the travel range.

A constant-effort support carries W in every position, so it has no variation test.

Among the fitting records:
- **smallest capacity** chooses the smallest range maximum, then the smallest
  governing variation, then the smallest `hanger_id` in byte order;
- **least variation** chooses the smallest governing variation, then the smallest range
  maximum, then the smallest `hanger_id`.

A record's governing variation is the largest of its v_i over the operating cases. A
constant-effort record's is zero.

The tie-breaks make every selection deterministic.

**No fit.** When no record fits, the outcome is "no record fits", with the count of
records failing each test in each family tested. Nothing is assumed in the
candidate's place.

### Verification

Sizing estimates loads from positions found with the candidates rigid or replaced by
forces, but a spring's rate redistributes load. The selections are therefore checked
by solving the weight case and every operating case again, with:
- each selected variable record as a spring of its rate plus the force F_cold, which
  is the law F(u) = F_cold − k·u;
- each selected constant-effort record as the force W;
- each candidate with no fit left as the force W.

The verification returns:
- for every selected family, the verified positions, travel span and travel test.
  A constant-effort support pushed further by a neighbouring spring is caught here;
- for a variable selection, the verified loads F_C^v and F_i^v and the verified
  variation |F_C^v − F_i^v| / R_i^v. Where a verified reference load is not positive,
  no ratio is formed; the V0 failure reports it, and V is judged on the ratios that are
  formed;
- the departure from W: F_D^v − W under hot design, F_C^v − W under cold design.

The engine returns each test that the verified values fail, by name. The published
result lists them in each candidate's `verification.failed_tests` (slice 1d-α). No selection is changed
automatically, because no convergence rule for re-sizing is offered. When any
candidate has no fit, the verification is marked **conditional**. It assumed a
force W at that candidate, and applying the selected records alone does not
reproduce that configuration.

## Library records

A hanger library is the user's own imported private data. Format 1.1.0 adds to each
record an optional working load range, `{minimum, maximum}`. Format 1.0.0 documents
still import, and their records are "not sizable: no working load range". A 1.1.0
record without a range is not sizable either.

The import boundary refuses:
- a range in a 1.0.0 document, as an unknown field;
- a range whose ends are in different units;
- a range whose minimum is not below its maximum, compared as binary64 numbers, the
  values sizing computes with.

Sizing reads each record's quantities into SI through the unit catalog. A quantity
it cannot read is left absent, so the record fails E1. It never takes a value in the
quantity's place.

A constant-effort record is selected by its range; its own `constant_load` is not
read. A record's `movement_limit` is not read.

## Cost

A request with n operating cases runs 2n + 3 ordinary solves, one after another:
- S_W, the weight case with the candidates rigid;
- S_C and the n operating solves, with the candidates replaced by forces;
- the n + 1 verification solves.

On either route each derived solve costs what the model's own ordinary solve of that
case costs on that route; the exact route adds no solve. Only the values sizing needs
are kept after each solve. Each solve currently pays its
full ordinary publication, which the sizing then discards.

## Assumptions and limitations

- **The installed position** is the drawn geometry. Settled-position and
  erection-offset settings are not offered.
- **Candidates** have a single translational DOF, and their records carry no direction.
- **The weight case's own support state** forms W.
- **The exact pressure route** is sized as the pressure-free route is. Sizing adds no
  pressure mechanics: every pressure effect in a sized value is the derived solves' own.
- **The model's own solve applies a variable spring's cold load** by the same law,
  along its line of action, in every case that does not hold it. The line of action is
  its record's direction, the way the hanger pushes the pipe, or the positive axis of its
  stiffness DOF where the record has none. Sizing takes only a candidate with no
  direction, which pushes along that positive axis; an inclined hanger is solved where a
  skewed restraint is (LIM-054).
- **No automatic re-sizing:** the user re-runs sizing after applying selections.
- **The weight case's content** is not checked: every load it carries enters W.
- **Inherited premises:** a sizing result inherits every premise of the solves it
  uses. It bounds no modelling, input or physical error.

## Evidence

Each set of references below is frozen under `validation/references/hanger_sizing/`.
A generator that reads no product code derived it, and the engine's tests compare
against it:
- **R-1:** rigid reactions of two-span, three-span and unequal-span continuous beams;
- **R-2:** the growth of a free riser;
- **R-3:** the loads, fit tests and selection over an invented catalogue, including:
  - hot and cold design;
  - both reference loads;
  - nonzero cold positions;
  - boundary equality;
  - fallback and no fit;
  - non-positive loads;
- **R-4:** the verification arithmetic, including absent ratios;
- **R-5:** lift-off that opens in the operating case, and lift-off that holds,
  including the support states in every solve;
- **EXS-A, EXS-B** (`ex_sizing.json`): sizing on the exact pressure route, on a
  pressurised load/reference-state document with a case ledger, a stored load no case
  includes and moved non-candidate supports, and on a riser with no pressurised
  region: W, every force-solve position, every load, variation, fit outcome, selection
  and the verification pass, in both solver modes
  (`core/analysis/hanger_sizing/tests/ex_references.rs`), with the ledger entry shown
  to matter. The reference does not test pressure mechanics.

The refusal and disclosure tests, and R-1, R-2 and R-5, run on the pressure-free
route, on its exact-route twin and on its load/reference-state twin.

Selection outcomes, record ids, failure counts and failed tests are compared exactly.
Values are compared at 1e-9 relative, with an absolute allowance:
- in `core/analysis/hanger_sizing/tests/r3_references.rs`, the allowance is 1e-12;
- in `tests/derived_solves.rs` and `tests/ex_references.rs`, positions get an
  allowance of 1e-9 of the case's largest expected position, never below 1e-12 m,
  because a closed-form zero cannot be judged by a relative tolerance; in
  `tests/ex_references.rs` a force gets 1e-9 of its candidate's hot-load basis W,
  never below 1e-12 N, and a ratio 1e-12.

A selected spring's verification is also checked against a closed-form pinned-span
solution in `tests/derived_solves.rs`.

## Source notes

- Commitments: `execution/PKG-04/DEL-04-11/ScopeOfWork.md`.
- Implementation:
  - `core/analysis/hanger_sizing/src/lib.rs` (arithmetic);
  - `src/derived.rs` (derived solves);
  - `src/library.rs` (records).
- Library format: `schemas/hanger.schema.yaml` (DEL-03-02 CLM-030).
- The beam, frame and spring relations used here are classical Euler–Bernoulli
  statics and are stated without external source. The independent references derive
  them in closed form.
