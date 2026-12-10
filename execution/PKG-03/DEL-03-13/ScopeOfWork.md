---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-03-13
package_id: PKG-03
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-057, SOW-190]
package_objective_refs: [OBJ-001, OBJ-008]
---

# Every kind the earlier version solved, on one route

## Purpose and Objective Traceability

The rebuild keeps one solve route, the earlier version's exact pressure route,
and solves a model with no pressure on it (`docs/PRD.md` §6, PRD/CON-01). The
earlier version solved some kinds of model only on its other route, the
pressure-free one, which is not kept. This piece of work makes the exact route
solve those kinds, and holds them to their expected values, before any of the
certifying machinery is taken out, so that every removal step is checked
against them when it is made (decomposition section 11, "Requests held to
expected values that the earlier version's exact route refuses"; section 19,
risk R-1 and point 7). The engineer gains one route that solves imposed
support motion, operating conditions as the earlier version used them, linear
supports along an inclined direction, and the cases of a declared
operating-minus-sustained difference.

Its description in `Deliverables.csv`: "Before any certifying machinery is
removed, each kind of model the earlier version solved only on its
pressure-free route is solved on the exact route and held to its expected
values: imposed support motion, operating conditions in the uses the earlier
version admitted (not yet each case's own pressure and contents, which is
DEL-03-03), and supports along an inclined direction in linear models; a model
whose request declares an operating-minus-sustained difference has its cases
solved, and its check forms the difference from them until DEL-04-01 forms it
in the product. Every exact-route model gives identical results before and
after."

The piece is DEL-03-13 in PKG-03 of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is in phase
3, second path, and of size L, kept whole: "Three kinds of input brought onto
one route within case solving; kept whole because each removal of certifying
machinery after it needs all three solvable" (`Deliverables.csv`;
`ContextBudgetQA.csv`: "held to CON-01 on recorded cases and to each kind's
expected values").

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-057 | "The person can define more than one operating condition, each with its own temperature, pressure and contents." This piece makes operating conditions solve input on the exact route in the uses the earlier version admitted. Each case's own pressure and contents is DEL-03-03's; entering conditions in the window is DEL-10-05's. | OBJ-001: activity A works from start to finish in the real window. | PRD/REQ-012 |
| SOW-190 | "A model with no pressure is solved on the exact pressure route." This piece does it for the four kinds of the ontology; DEL-03-11 does it for the rest. | OBJ-001; OBJ-008: the kept solver's results agree with its recorded results under PRD/CON-01's test, after every change to it. | PRD/CON-01 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with this piece's own:

- **The earlier version** is the code at commit
  `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1` (`a47e75ffc9`). **The exact
  route** is the route it took when a model declared how its pressure was to
  be treated; **the pressure-free route** is its other route, not kept
  (section 3; PRD/CON-01).
- **The four kinds** this piece brings onto the exact route, lettered so that a
  criterion over them names the list (`Deliverables.csv`; section 11):
  - (a) imposed support motion;
  - (b) operating conditions in the uses the earlier version admitted, which
    are, at `a47e75ffc9`, a load case's use of a condition's temperature, of
    its set's added weight and of its set's wind exposure
    (`core/product_physics/src/operating_conditions/resolution.rs:1-16`,
    `:205-240`), and on the exact route a hydrostatic test case's selection of
    contents (`core/product_physics/src/operating_conditions.rs:397-405`,
    `core/product_physics/src/hydrostatic.rs:230`); not
    yet each case's own pressure and contents;
  - (c) supports along an inclined direction in models whose supports are all
    linear;
  - (d) a model whose request declares an operating-minus-sustained
    difference: its cases solved, and the difference formed by the check.
- **The requests of the four kinds** are the carried requests that declare no
  pressure treatment and that section 11 counts as refused by the exact route,
  with the missing pressure data supplied, for one of the four kinds: (a) 152
  requests (215 cases), 125 of them in `w16_nonlinear_motion`; (b) 15 (32);
  (c) 42 (48), all in models with linear supports only; (d) 27 (74). Seven
  requests are in more than one kind and are counted under each. Per package
  (`ReferenceClassification.csv`, column `CON01`):

  | Package | (a) | (b) | (c) | (d) |
  |---|---|---|---|---|
  | `w16_nonlinear_motion` | 125 (179) | | | |
  | `w16_imposed_motion` | 15 (18) | | | |
  | `hanger_sizing` | 8 (8) | | 13 (15) | 1 (2) |
  | `kd5_nonlinear` | 2 (6) | | | |
  | `op1b_difference_basis` | 1 (3) | 1 (4) | | 16 (35) |
  | `w9_benchmarks` | 1 (1) | | | |
  | `rt_g5_s2_conditions` | | 10 (27) | 1 (4) | 11 (41) |
  | `seismic_component_weight` | | 5 (5) | | |
  | `skew_restraints` | | | 28 (29) | |

  One request (project `invented:rt-g5-s2`, cases OPE, SUS, WIND and PLAIN) is
  solved by the tests of both `op1b_difference_basis` and
  `rt_g5_s2_conditions` and counted under both, once in section 11's totals.
  These are **the nine packages**. Every request of the four kinds declares
  no pressure treatment, so each is outside PRD/CON-01's comparison and held
  to its independent expected values alone (PRD/CON-01, last sentence;
  section 11, "The bound set"; section 19, R-1).
- **A model** is a request the earlier version actually solves for a carried
  package (section 11, "What counts as a model"). Each is solved here as the
  model DEL-02-02 generates with DEL-02-01's translator from its captured
  request; a package the earlier version never solved, or a benchmark that
  calls the solver's parts directly, runs on its own inputs (section 15,
  "Shared things outside the product").
- **The base commit** is the commit this piece's pull request starts from.
  **An exact-route model** is every model of the evidence (the translated
  models in `product/reference/` and the models the moved solver's tests
  solve) that solves at the base commit. DEL-03-11 lands before this piece,
  so at the base commit no other route remains, and the requests of the four
  kinds are refused there.
- **The solve entry** is the earlier version's value entry, as moved: the
  command-line runner's `solve` "calls the earlier version's value entry as its
  product's own solve does", and DEL-02-01 records through it
  (`Deliverables.csv`, DEL-02-01). Until DEL-03-02 removes source recovery,
  that entry and the typed entry its tests may use can publish a case
  differently: source recovery is offered to a case only through the value
  entry (`core/product_physics/src/lib.rs:2786-2804`; eligibility at
  `lib.rs:1627-1629`, called at `lib.rs:4991-4996`). Every solve this scope's checks make is
  through the solve entry.
- **An expected value** is independent when it was produced without product
  code, and **output of product code** is anything product code produced,
  DEL-02-01's recorded results among it, as DEL-02-03's scope defines both
  terms. **A criterion of agreement** for a solved result against an
  expected value a reference gives, carried or new, is PRD/CON-02's rule, in
  place of any tolerance the reference states; this scope copies none of its
  numbers. The rule's own words keep a reference's stated criterion for a
  quantity formed without a solve (a displacement imposed at a support among
  them, which kind (a) gives), for the forming of a combination from given
  results, and for where along a member a stress is greatest; and the rule
  does not apply where the reference as carried says it asserts no accuracy
  (PRD/CON-02). The rule's clauses on the final states of supports that can
  change state, and on a load a reference gives as a range, are part of it.
- **A recorded case**, **the bound set**, **the comparison** and **a release**
  are as DEL-02-01's scope defines them: the comparison applies PRD/CON-01's
  test to a later solve of a recorded case of the bound set (G1 to G3,
  section 11).

Outputs:

- **OUT-001** — Case solving (MOD-07) and the solver kernel's inclined-direction gate (MOD-03) as this piece leaves them: the exact route admits and solves the four kinds, with the carried code of the operating conditions (P-09b) and of the inclined supports (P-11a) in the new structure with its history, and the resolution of a case's operating condition (P-09c) written again on the exact route. Planned locations: `product/crates/case-solving/` (MOD-07) and `product/crates/solver-kernel/` (MOD-03) (`execution/PRODUCT_STRUCTURE.md`, Locations). Serves SOW-057 and SOW-190.
- **OUT-002** — The checks: every request of the four kinds solved on the exact route; each carried package and benchmark run against its expected values; the operating-minus-sustained difference formed by the check from the solved cases of each request of kind (d); identical results on every exact-route model; PRD/CON-01's comparison on every recorded case (`Deliverables.csv`, anticipated artifacts "tests against expected values"; section 16). They are tests a change to case solving or the solver kernel bears on. Serves SOW-190 and SOW-057.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation): "MOD-03 changes (the gate that refuses an inclined direction on the exact route, `restraint_basis.rs:456`); MOD-07 changes". MOD-03 is the solver kernel and MOD-07 case solving; both are high consequence (section 13). This piece defines no published entry and removes no departure from the order (sections 13 and 14). It changes MOD-03 and MOD-07, whose entries IF-03 (forming and solving the assembled system; support laws) and IF-06 (solve a case) change "free (held to CON-01)" (section 14); IF-03 must hold: "Every change holds CON-01's test on every recorded value and support state, except an individual result a requirement changes, named with its case and requirement". IF-06 publishes, besides the solve of a case, "The admission check, run alone without solving", which the audit (MOD-10) reads, and must hold that "the admission check run alone gives every refusal a solve makes before forming a stiffness and in its load generation function, and refuses nothing a solve admits"; IF-06 is defined by DEL-03-01, which moves that part of the check, and DEL-03-14 completes it later (section 14; section 15, "The admission check and the audit, stated once").
- **CLM-002** — Where it stands in each order (section 15). "MOD-03 order: DEL-03-01 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-08 > DEL-03-04 > DEL-03-05 > DEL-03-06". "MOD-07 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-07 > DEL-03-08 > DEL-04-01 > DEL-03-04 > DEL-03-05 > DEL-03-06 > DEL-03-14 > DEL-05-05". MOD-07 is changed "one at a time, each held to CON-01 before the next starts". So DEL-03-01 (in MOD-03) and DEL-03-11 (in MOD-07) land before this piece, and DEL-03-02, the first removal of certifying machinery, comes after it in both. The earlier version's results are recorded (DEL-02-01) and the reference packages moved (DEL-02-02) before any piece of work that changes solver code (section 21, DL-14). Section 19 (point 7; R-1, "When each is first checked") and DL-43 place this piece in phase 3, after DEL-03-11 and before DEL-03-02. The orders order changes to the two parts; the sources say no more about when the work may start.
- **CLM-003** — What the account says is to change (`EarlierVersionAccount.csv`). P-09b, operating conditions, `core/product_physics/src/operating_conditions.rs`, adapted, by DEL-03-13 and DEL-03-03: "Conditions become solve input on the kept route, as the earlier version used them (refused today, operating_conditions.rs:399-405), by DEL-03-13 before any certifying machinery is removed; DEL-03-03 then adds each case's own pressure and contents, and per-case support behaviour." P-09c, resolving a case's operating condition, `core/product_physics/src/operating_conditions/resolution.rs`, written again, by DEL-03-13 and DEL-03-03: "Rebuilt on the exact route by DEL-03-13; DEL-03-03 adds the resolution of each case's own pressure and contents (refused today, resolution.rs:195-204)." P-11a, supports along an inclined direction, `core/product_physics/src/skew.rs`, adapted, by DEL-03-13 and DEL-03-04: "Inclined linear supports are admitted on the kept route by DEL-03-13, before any certifying machinery is removed (the gate is restraint_basis.rs:456; the message, document_members.rs:872-873); DEL-03-04 then admits inclined nonlinear supports. The solve code already runs in the shared case solve." Adapted means moved with its history, then changed as the row says (section 11); written again means new code replaces the old.
- **CLM-004** — Where the exact route refuses the four kinds at `a47e75ffc9`: (a) a support-targeted imposed displacement on a model with a pressure contract, `EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED` (`core/product_physics/src/imposed_motion.rs:222-230`); (b) a load case's use of a condition, other than a hydrostatic test case's contents, `LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED` (`core/product_physics/src/operating_conditions.rs:399-405`), for each of the temperature, added-weight, wind-exposure and pressure uses; (c) an inclined record in a model with a pressure contract, `SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED` (`core/solver/frame_kernel/src/restraint_basis.rs:456-457`, stated at `core/product_physics/src/document_members.rs:872`); a model with a nonlinear support is refused at the next step of the same gate (`restraint_basis.rs:459-460`), which is DEL-03-04's; (d) a combination declaring a difference basis on a model with a pressure contract, `LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED` (`core/product_physics/src/document_members.rs:896-911`). The earlier version's tests of these refusals are `s_k1_refusals_are_named` (`core/product_physics/tests/skew_restraints_references.rs`), `e6_the_exact_route_refuses_every_use_and_the_blanket_code_is_gone` (`core/product_physics/tests/model_document_0_9_0_s2.rs`), `the_exact_route_refuses_support_targeted_primitives` (`core/product_physics/tests/w16_imposed_motion.rs`) and `v5_the_member_on_the_exact_route_is_refused_by_name` (`core/product_physics/tests/op1b_difference_basis.rs`). The pressure-free route resolves the temperature, added-weight and wind-exposure uses at `resolution.rs:205-240`; `rt_g5_s2_conditions` holds a mechanics case for each use, which the earlier version's `mechanics_*` tests in `core/product_physics/tests/model_document_0_9_0_s2.rs` compare with it. An inclined support's along-direction row is published at `core/product_physics/src/preview_physics.rs:273`.
- **CLM-005** — PRD/CON-01 and what it releases. This piece changes MOD-03 and MOD-07, so it carries PRD/CON-01's comparison (DEL-02-01) on the recorded cases, run through case solving as it leaves it, "together with the carried and new expected values" (section 15, "CON-01 travels with consequence"). Section 15 foresees no release by this piece ("What CON-01 releases"): every recorded value and support state stays held. The requests of the four kinds are all outside the bound set, so nothing recorded binds them and a difference from the earlier version in them is not detected (section 19, R-1). A solved result is compared with an expected value by PRD/CON-02's rule (ontology), and a recorded case with the earlier version's recorded results by PRD/CON-01's test as `docs/PRD.md` states it; where both apply to a value, both hold, and neither replaces the other (PRD/CON-01: "The comparison with independent expected values (CON-02) stands beside this test and is not replaced by it"). This scope copies neither clause's numbers. Agreement under PRD/CON-02 shows a result right to that rule, not that nothing changed (R-1).
- **CLM-006** — The expected values this piece is held to, in the words of the scopes that provide them: the carried reference packages and benchmark models, with their package runner, each run by its entry point (DEL-02-02); for kind (d), `op1b_difference_basis`'s V-1 and V-2, "independent signed operating-minus-sustained displacements, member forces and support reactions as a gap closes and a rest lifts" (`ReferenceClassification.csv`; its G-1 admission verdicts do not carry); and the earlier version's recorded results for the bound set, with the comparison (DEL-02-01). The new expected values of DEL-02-03 and DEL-02-04 check other mechanics (DEL-02-03's and DEL-02-04's scopes, CLM-002 and CLM-004 there); those present and solvable at the base commit are run with the rest (REQ-005), and those that arrive later are not a condition of this piece.
- **CLM-007** — What neighbouring pieces own, which a builder might take for this piece's. Removing the pressure-free route, moving first the helpers the exact route shares with it, settling the requests whose solvability is not settled, and admitting the element families and the geometry-only bend are `DEL-03-11`'s (`Deliverables.csv`). Each case's own pressure and contents, per-case support behaviour and the hydrostatic test case's held supports are `DEL-03-03`'s (account, P-09b, P-09c, P-09d). Inclined nonlinear supports, friction and lift-off along an inclined direction, and friction in the plane of the support are `DEL-03-04`'s (account, P-11a, P-04b). Forming the operating-minus-sustained values of V-1 and V-2 in the product, writing combination forming again by PRD/REQ-018's rules (account, P-13b), and taking it out of case solving (departure D-3), are `DEL-04-01`'s (`Deliverables.csv`; section 16, DEL-04-01's row; section 13). Taking out the certifying machinery is `DEL-03-02`'s and `DEL-03-12`'s. Wind varying with elevation is `DEL-03-07`'s. Outcomes and results in each set of axes are `DEL-03-09`'s. Moving the kept solver, the solver kernel with its restraint basis (P-01a) and the command-line runner is `DEL-03-01`'s. The model's record fields, conditions, directions and combinations among them, are `DEL-05-01`'s (section 15, MOD-02). The capture, the recorded results, the translator and the comparison are `DEL-02-01`'s; carrying the reference packages, their translated models and the package runner are `DEL-02-02`'s; new expected values are `DEL-02-03`'s and `DEL-02-04`'s. Comparing the native condition preview with the browser copy's captured answers is `DEL-10-09`'s; entering conditions in the window, `DEL-10-05`'s. Making the admission check run alone give every refusal a solve makes from the model and its cases, and its refusal of an unclassified component or an undefined support, are `DEL-03-14`'s; the setup step that reads the admission check, and moving out the model checks that only warn or inform, are `DEL-05-05`'s (`Deliverables.csv`; section 15, "The admission check and the audit, stated once"). Removing the earlier version's code, and the history check over every carried part, are `DEL-01-06`'s. Any change to PRD/CON-02's rule or PRD/CON-01's test, to `docs/PRD.md` or to the decomposition, and widening PRD/CON-02's exception for a reference that asserts no accuracy, are the owner's (PRD/CON-02; `AGENTS.md`, "The owner's").
- **CLM-008** — The expectations of a refusal in the packages this piece runs, and which are held. PRD/CON-02 carries a reference's expected values "where they bear on a requirement here"; an expectation that a model be refused, where the PRD removes that refusal, bears on none and is not held. No expected file is changed, and the pull request lists each expectation not held for the owner, with the clause that removes it. In `skew_restraints`' `negatives` (`validation/references/skew_restraints/references.json` at `a47e75ffc9`, fourteen codes):
  - not held, the refusal removed by the PRD: `SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED` (PRD/REQ-020, "inclined directions included", with PRD/CON-09; lifted by this piece, account P-11a); `SUPPORT_DIRECTION_SKEW_NONLINEAR_MODEL_UNSUPPORTED` (PRD/REQ-020, PRD/CON-09; account P-11a, DEL-03-04); `SUPPORT_DIRECTION_RECORD_UNSUPPORTED` for an anchor, a guide or a nonlinear member (PRD/REQ-020 names anchors, guides and the nonlinear kinds, "each acting along a direction the person chooses"; PRD/CON-09); `SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED` (PRD/REQ-020, PRD/CON-09); `IMPOSED_DISPLACEMENT_SKEW_SUPPORT_UNSUPPORTED` and `SUPPORT_SKEW_NODE_PRESCRIBED_MOTION_UNSUPPORTED` (PRD/REQ-010, "imposed movement and rotation at supports and anchors", with PRD/REQ-020 and PRD/CON-09). DEL-03-04's scope lifts the refusals of the last five (its REQ-003);
  - held, no clause of the PRD removing the refusal: `SUPPORT_DIRECTION_INVALID`, `SUPPORT_DIRECTION_ZERO`, `SUPPORT_DIRECTION_NODE_UNCONNECTED`;
  - open for the owner (TBD-003): `SUPPORT_DIRECTION_RECORD_UNSUPPORTED` for an inferred family or for a record restraining two degrees of freedom with a direction; `SUPPORT_DIRECTION_ROTATIONAL_UNSUPPORTED`; `SUPPORT_DIRECTION_RANGE_UNSUPPORTED`; `SUPPORT_CONSTRAINT_REDUNDANT`; `SUPPORT_SKEW_REACTION_RANGE_UNSUPPORTED`; `SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED`.

  In `rt_g5_s2_conditions`' `temperature_differences`, the `refused_*` rows: `OPERATING_CONDITION_QUANTITY_INVALID` (below zero kelvin) held; `OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED` open (TBD-003). The tests' refusal controls of the four kinds (section 11, "Also counted, and not recorded") refused on the exact route for one of the four kinds are not held: PRD/REQ-010, PRD/REQ-012, PRD/REQ-020 and PRD/REQ-011 (a difference between two cases is a combination), each with PRD/CON-09; a control refused by a code named above takes that code's place in this list, and one refused by a code not named here is open (TBD-003). `hanger_sizing`'s `HANGER_SIZING_LOAD_NOT_POSITIVE` is a sizing outcome, run through the sizing path, which is DEL-03-10's; this piece's checks do not run it.

Open conditions, acts the accepted decomposition gives to no piece of work:

- **TBD-001** — The measurement PRD/CON-02's last paragraph requires: before any of the machinery PRD/CON-03 excludes is taken out, every carried reference the solver can then solve is measured against PRD/CON-02's rule with none of that machinery supplying a value, each reference's largest use of the rule reported, and what that paragraph names brought to the owner first, with the cause. This piece makes the requests of the four kinds solvable before the first removal (DEL-03-02), so their packages are among the references that measurement covers. The accepted decomposition does not yet say which piece makes the measurement or how; a follow-up to it, which the owner approves, will. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-014, AC-012 and VER-012. This piece does not make the measurement.
- **TBD-002** — The one comparison by which a solved result is compared with its expected value under PRD/CON-02's rule, for the carried and new references. The decomposition gives DEL-02-02 the package runner (`Deliverables.csv`, DEL-02-02, anticipated artifacts), whose scope, written before the rule, has each package "compared with its expected values by its criterion" (`DEL-02-02/REQ-007`); it gives the comparison under the rule to no piece, as `DEL-03-01/TBD-003` also records. This piece does not write it. It is settled when a follow-up to the decomposition, which the owner approves, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to a piece; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: the comparison VER-002, VER-003 and VER-004 run, and with it AC-002, AC-003, AC-004 and AC-005, which are not passed meanwhile; REQ-005's and REQ-006's criterion, PRD/CON-02, stands.
- **TBD-003** — Whether the PRD removes the refusals CLM-008 lists as open: an inclined direction on an inferred family or on a record restraining two degrees of freedom, an inclined rotational restraint, a direction outside the range the earlier version's arithmetic took, a redundant constraint, a reaction or a formation leaving the range of the number type, and a temperature outside the range its resolution took. PRD/REQ-020, PRD/REQ-012 and PRD/CON-09 bear on them and do not say; no accepted decision does. The owner decides, through Agent 0; the decision is recorded in the decomposition or the PRD, and a pull request then reconciles this scope and removes this entry. What waits on it here: AC-013's part on those expectations and VER-013's, which are not passed meanwhile.

Not settled by the sources, and stated here as such:

- What the product gives for a declared operating-minus-sustained combination
  itself until DEL-04-01 forms it: forming it, saying it is not formed and
  why, or leaving it out. The exact route's combination code already takes a
  combination of basis `result_state_subtraction`
  (`core/product_physics/src/exact_combinations.rs:911`, and its test at
  `:1377-1393`), and combinations are formed inside case solving until
  DEL-04-01 removes departure D-3, so lifting the refusal may let it form.
  The sources say only that its cases are solved and the check forms the
  difference. This scope's checks pass either reading: they require the cases
  solved and their results given, and form the difference in the check.
- What the check forms for a declared difference whose subtrahend is to take
  the minuend's final support states (`subtrahend_support_state:
  minuend_final`, read at `core/product_physics/src/document_members.rs:291-303`).
  Holding every support's state is not carried (`ReferenceClassification.csv`,
  `op_mf_held_status`; account, X-03, `held_status.rs` left), and a case on
  another case's lifted rests is DEL-03-06's. The check forms the difference
  from the cases as solved and names each such request; no carried expected
  value bears on it.
- What a difference outside V-1 and V-2 is compared with. No carried value
  holds the differences of `rt_g5_s2_conditions`, of `hanger_sizing`, or of
  `op1b_difference_basis` beyond V-1 and V-2, so PRD/CON-02's rule has no
  expected value to apply to (DEL-02-04/TBD-001 gives combinations of
  quantities other than the stress parts to no piece). The check forms and
  lists them; their cases are held to their packages' values.
- Whether DEL-10-09's comparison of the native condition preview with the
  browser copy's captured answers still holds after this piece rebuilds the
  resolution (DEL-10-09's scope leaves it unsettled). Where that comparison
  exists it is a test this change bears on (PRD/CON-04), and the reviewer
  reads each captured answer it names as changed (VER-008); how such a change
  is released is not settled.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every request of the four kinds, as the model DEL-02-02 translates from its captured request, solves on the exact route as this piece leaves case solving: each of its cases solves, with no pressure data asked for that it does not need. Source: `Deliverables.csv`, DEL-03-13; SOW-190; PRD/CON-01 ("a model with no pressure is solved on the exact pressure route"); section 11; section 16, DEL-03-11's row ("the models left for DEL-03-13 ... named").
- **REQ-002** — Operating conditions are solve input on the exact route in each use the earlier version admitted: a case's use of a condition's temperature, of its set's added weight and of its set's wind exposure each acts in that case's solve, and a hydrostatic test case's selection of contents acts as it did. Each case's own pressure and contents is not this piece's (CLM-007). Source: SOW-057; PRD/REQ-012; `Deliverables.csv`; account, P-09b and P-09c; CLM-003, CLM-004.
- **REQ-003** — A support along an inclined direction is admitted on the exact route in a model whose supports are all linear; the gate in the solver kernel that refuses it there (`restraint_basis.rs:456`) no longer does. Source: PRD/REQ-020 ("each acting along a direction the person chooses, inclined directions included"); PRD/CON-09; section 15, Allocation; account, P-11a.
- **REQ-004** — Imposed support motion solves on the exact route, on models with linear and with nonlinear supports, as the requests of kind (a) carry it. Source: PRD/REQ-010 ("imposed movement and rotation at supports and anchors"); `Deliverables.csv`; section 11; section 19, R-1 (`w16_nonlinear_motion`'s "gaps and imposed motions").
- **REQ-005** — Each request of the four kinds meets the expected values its carried package gives for it, by PRD/CON-02's rule (ontology), through the package's entry point; and every carried and new reference package and benchmark that is solvable at the base commit still meets its expected values after the change. Source: `Deliverables.csv` ("held to its expected values"); section 16, DEL-03-13's row ("The expected values of every carried model with imposed support motion, operating conditions or inclined linear supports, solved on the exact route"); section 15 ("together with the carried and new expected values"); PRD/CON-02 (its rule of agreement); PRD/CON-01 ("The comparison with independent expected values (CON-02) stands beside this test and is not replaced by it"); CLM-006.
- **REQ-006** — For every request of kind (d), its cases are solved and the check forms the operating-minus-sustained difference the request declares from them; the differences of `op1b_difference_basis` V-1 and V-2 so formed meet their expected values by PRD/CON-02's rule, the largest magnitude taken within each difference, since each is a combination compared with an independently worked result (PRD/CON-02). DEL-04-01 forms V-1 and V-2 in the product and, in the pull request that does it, replaces this check's forming of them with its comparison of the product's own and reconciles this scope (DEL-04-01/REQ-012). Source: `Deliverables.csv` ("its check forms the difference from them until DEL-04-01 forms it in the product"); section 16, DEL-03-13's row ("the operating-minus-sustained differences of `op1b_difference_basis` V-1 and V-2 and of `rt_g5_s2_conditions` formed by the check from their solved cases"); section 16, DEL-04-01's row; PRD/REQ-011.
- **REQ-007** — Every exact-route model gives identical results, byte for byte, before and after the change. Source: `Deliverables.csv` ("Every exact-route model gives identical results before and after"); section 16, DEL-03-13's row ("identical results on every exact-route model before and after"; "result bytes"); PRD/REQ-034.
- **REQ-008** — Every recorded case of the bound set, solved through case solving as this piece leaves it, passes DEL-02-01's comparison, with no release. Source: PRD/CON-01; OBJ-008; section 15, "CON-01 travels with consequence" and "What CON-01 releases"; section 16, DEL-03-13's row ("CON-01 per case"); section 14, IF-03; CLM-005.
- **REQ-009** — The carried code of P-09b and P-11a is in the new structure with its history: the history of files at the new locations reaches `core/product_physics/src/operating_conditions.rs` and `core/product_physics/src/skew.rs` at `a47e75ffc9`, whichever piece of work moved them; it is then changed there as the account says. P-09c is written again and carries no history criterion. Source: PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; account, P-09b, P-09c, P-11a; section 11, the dispositions; DEL-01-06's declared need on this piece.
- **REQ-010** — The work lands after DEL-03-01 and DEL-03-11 and before DEL-03-02, and is held to PRD/CON-01 before the next change to MOD-03 or MOD-07 starts. Source: section 15, the MOD-03 and MOD-07 orders; section 19, point 7 and R-1; DL-43; CLM-002.
- **REQ-011** — This is a change to the solver kernel and case solving, where a change bears on numerical meaning (section 13, high consequence). Its author adds the targeted regression checks VER-001, VER-004, VER-005 and VER-011; its independent reviewer runs the decisive comparisons VER-002, VER-005 and VER-006 itself at the reviewed head and records what they showed. No expected value and no criterion of agreement is changed to make a comparison pass. Source: `AGENTS.md`, "Verification"; PRD/CON-02 ("An expected value changes only on independent grounds"); CLM-005.
- **REQ-012** — DEL-03-13 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-007 belong to `DEL-03-11`, `DEL-03-14`, `DEL-05-05`, `DEL-03-03`, `DEL-03-04`, `DEL-04-01`, `DEL-03-02`, `DEL-03-12`, `DEL-03-07`, `DEL-03-09`, `DEL-03-01`, `DEL-05-01`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-10-09`, `DEL-10-05` and `DEL-01-06`, and to the owner; each is cited to its owner in CLM-007. Source: section 15, Allocation; section 16; `Deliverables.csv`; the account's `DoneBy` column.
- **REQ-013** — The admission check that case solving publishes in IF-06, run alone without solving, holds what IF-06 states as this piece leaves case solving: it refuses none of the requests of the four kinds, which a solve now admits, and it still gives every refusal a solve makes before forming a stiffness and in its load generation function, among them the refusals this piece leaves in place (an inclined support in a model with a nonlinear support, which is DEL-03-04's; a case's use of a condition's pressure or contents, which is DEL-03-03's) wherever a solve makes them at those stages. Source: section 14, IF-06 ("refuses nothing a solve admits"); section 15, "The admission check and the audit, stated once"; `Deliverables.csv`, DEL-03-01; CLM-001.
- **REQ-014** — The packages of the requests of the four kinds are among the carried references measured under PRD/CON-02's last paragraph before any of the machinery PRD/CON-03 excludes is taken out, and what that paragraph names is brought to the owner. Who makes the measurement, and how, waits on TBD-001. Source: PRD/CON-02 ("Before any of the machinery CON-03 excludes is taken out, every carried reference the solver can then solve is measured against this rule with none of that machinery supplying a value the solver gives"); section 19, R-1 ("When each is first checked"); TBD-001.
- **REQ-015** — Each expectation of a refusal in the packages this piece runs is held or not as CLM-008 says: one whose refusal the PRD removes is not held and is listed for the owner; one no clause of the PRD removes is held; one the sources leave open waits on TBD-003. Source: PRD/CON-02 ("where they bear on a requirement here"); PRD/CON-09; PRD/REQ-010, PRD/REQ-011, PRD/REQ-012, PRD/REQ-020; CLM-008.

- **AC-001** — Every request of the four kinds, the population taken per package and kind from `ReferenceClassification.csv` (column `CON01`) and section 11 and from the requests DEL-03-11's check names as left for this piece, never from what solves, solves on the exact route with every case solved; the number run for each package and kind equals the classification's count. Verified by VER-001 and VER-008.
- **AC-002** — For each of the temperature, added-weight and wind-exposure uses of a condition, a model on the exact route whose case takes that use alone solves and meets `rt_g5_s2_conditions`' mechanics values for that use by PRD/CON-02's rule; each use's reference case shows that use as PRD/CON-02 says a reference shows a physical effect, and a use whose case does not is named and this criterion is not passed for it; not passed until TBD-002 is settled. Verified by VER-002 and VER-003.
- **AC-003** — Run by DEL-02-02's package runner through each package's entry point, each of the nine packages meets its expected values on its requests of the four kinds by PRD/CON-02's rule, its clause on the final states of supports that can change state included, or by the reference's own criterion where PRD/CON-02 keeps it (a displacement imposed at a support among them); each request of the four kinds is compared with at least one expected value of its own, or is named as having none, which its package's tests at `a47e75ffc9` confirm; none of those requests is listed as not yet solvable for a refusal of one of the four kinds, and a package listed as not yet runnable for another reason names the piece of work that first makes it so, which the decomposition confirms; a missed value is unmet, and is reported by name for what PRD/CON-02's last paragraph brings to the owner (TBD-001); not passed until TBD-002 is settled. Verified by VER-002 and VER-008.
- **AC-004** — Every carried and new reference package and benchmark solvable at the base commit, the list fixed by running them at the base commit before the change, holds every expected value of a solved result it gives after the change, each by PRD/CON-02's rule (or the reference's own criterion where PRD/CON-02 keeps it) and by its own entry point: a value met at the base commit and missed after fails; a value missed at the base and still missed after is reported by name as an inherited miss, unmet, not excused and not counted as this piece's regression, whether it stops the piece waiting on TBD-001; one that solved before and does not after fails; and each of the seven packages the earlier version never solved is tried by its own entry point after the change, any that solves is run against its expected values in the same way, its difference rows formed by the check as V-1's and V-2's are, and any that does not is listed with the refusal by name and the piece of work that first makes it solvable; not passed until TBD-002 is settled. Verified by VER-002 and VER-008.
- **AC-005** — For every request of kind (d), the 27 by package from the classification, the check forms the declared operating-minus-sustained difference from the request's solved minuend and subtrahend cases, value by value; for V-1's three twins and V-2's two, the formed displacements, member forces and support reactions meet `op1b_difference_basis`' expected values by PRD/CON-02's rule, the largest taken within each difference; each other request of kind (d), and each whose subtrahend is to take the minuend's final support states, is listed by name as formed with no carried value to compare; not passed until TBD-002 is settled. Verified by VER-004.
- **AC-006** — Every exact-route model, the list taken by solving the whole evidence by the solve entry at the base commit before the change, gives byte-identical results by the same entry after it; a model that no longer solves, or is missing from the run after, fails by name. Verified by VER-005.
- **AC-007** — Every recorded case of the bound set, solved by the solve entry through case solving as this piece leaves it, passes DEL-02-01's comparison with no release named. Verified by VER-006.
- **AC-008** — Files in the new structure have history (`git log --follow`) reaching `core/product_physics/src/operating_conditions.rs` and `core/product_physics/src/skew.rs` at `a47e75ffc9`. Verified by VER-007.
- **AC-009** — At the reviewed head, DEL-03-01's and DEL-03-11's changes have merged and none of DEL-03-02's removals has; the pull request records the reviewer's own runs of VER-002, VER-005 and VER-006 at that head, and changes no expected value and no stated criterion of agreement. Verified by VER-009.
- **AC-010** — The work contains none of the acts CLM-007 gives to other pieces of work or to the owner. Verified by VER-010.
- **AC-011** — Run alone without solving, IF-06's admission check gives no refusal for any request of the four kinds (the population of AC-001); and on a model with an inclined support in a model with a nonlinear support, and on one whose case uses a condition's pressure, each of which a solve refuses, it gives the refusal the solve gives where the solve makes it before forming a stiffness or in its load generation function. Verified by VER-011.
- **AC-012** — The packages of the requests of the four kinds are among the references measured under PRD/CON-02's last paragraph before the first removal of machinery, with what that paragraph names brought to the owner; this waits on TBD-001 and is not passed meanwhile. Verified by VER-012.
- **AC-013** — After the change, each expectation of a refusal CLM-008 holds is met, the input refused by that code; each CLM-008 does not hold is listed for the owner with the clause that removes it and is not a ground for holding the pull request; each CLM-008 lists as open waits on TBD-003 and is not passed meanwhile. Verified by VER-013.

## Production and Verification Method — Praxeology

Choices that define the product:

- One route. The four kinds are admitted by lifting the exact route's
  refusals of them and solving them with the code the route already has, as
  the account rows say (CLM-003); how is the work's.
- The populations are read from the registers and section 11, and from what
  solves at the base commit before the change, never from what the changed
  code solves (section 11; the method's rule that completeness is examined
  from the sources).
- The criterion of agreement with an expected value is PRD/CON-02's rule,
  with the reference's own criterion only where PRD/CON-02 keeps it
  (ontology); the comparison with the recorded results is PRD/CON-01's test as
  `docs/PRD.md` states it (CLM-005). No program applying PRD/CON-02's rule is
  yet given to a piece (TBD-002).
- Every solve the checks make is through the solve entry (ontology), so that a
  change to which cases source recovery publishes is seen.
- The check forms the declared differences from the solved cases until
  DEL-04-01 forms them in the product (REQ-006).
- The checks are cheap (section 16, "yes"), and run on every change that
  bears on them.
- This piece changes numerical meaning in high-consequence parts (REQ-011):
  VER-001, VER-004 and VER-005 are the targeted regression checks its author
  adds, and the reviewer runs VER-002, VER-005 and VER-006 at the reviewed
  head as the decisive comparisons.

- **VER-001** — Executable check (observes each request of the four kinds, as DEL-02-02's translated model, solved by the solve entry on the exact route as this piece leaves case solving; the population is read per package and kind from `ReferenceClassification.csv` and from DEL-03-11's named list, not from what solves): it fails naming any request with a case not solved, and any package and kind whose number of requests run differs from the classification's count; run at the base commit, it fails on every one of them.
- **VER-002** — Comparison with a named reference (each carried package's expected values, and each new package's present at the base commit, by PRD/CON-02's rule, its clauses on support states and on loads given as a range included, or by the reference's own criterion where PRD/CON-02 keeps it, the clause named for each such value, through each package's entry point solved by the solve entry; the program applying the rule waits on TBD-002 and until then this entry is not passed): the list of packages solvable at the base commit is fixed by running there before the change; after it, every one of those, each of the nine packages and each of the seven never-solved packages is run or tried, a value met at the base and missed after fails, a value missed at both is reported by name as an inherited miss, a value of a request of the four kinds missed after is reported by name as unmet, a package solvable before and not after fails, a request of the four kinds listed as not yet solvable fails, each request of the four kinds is reported with the number of expected values compared for it and each with none is named, and any other listing gives the refusal by name with the piece of work that first makes it runnable; it is shown to fail on one perturbed expected value of each of the nine packages; the author runs it, and the reviewer runs it again at the reviewed head.
- **VER-003** — Comparison with a named reference (`rt_g5_s2_conditions`' mechanics values, by PRD/CON-02's rule, solved by the solve entry; the program applying the rule waits on TBD-002 and until then this entry is not passed), and judgment by the independent reviewer: for each of the temperature, added-weight and wind-exposure uses, its mechanics model with a pressure contract and that use alone solves on the exact route and meets the value; the reviewer reads the reference's own derivation of each use's case and says whether it shows the use as PRD/CON-02's sentence on showing a physical effect requires, naming any that does not.
- **VER-004** — Comparison with a named reference (`op1b_difference_basis`' V-1 and V-2, by PRD/CON-02's rule, the largest taken within each difference, the cases solved by the solve entry; the program applying the rule waits on TBD-002 and until then this entry is not passed): for each of the 27 requests of kind (d), taken from the classification, the check forms the declared difference from the solved cases the request names as minuend and subtrahend, reading them from the case results and not from any combination the product gives; it compares V-1's and V-2's formed values with the expected values, fails naming a request whose difference cannot be formed, lists every other by name, and is shown to fail when it forms subtrahend minus minuend.
- **VER-005** — Executable check (observes the results of every exact-route model solved by the solve entry, the list and the results taken at the base commit before the change, against the same models solved by the same entry after it): byte-identical for every one; it fails naming a model whose results differ by one byte, one that no longer solves, and one absent from the run after.
- **VER-006** — Comparison with a named reference (DEL-02-01's recorded results for the bound set, by DEL-02-01's comparison): every recorded case solved by the solve entry through case solving as this piece leaves it passes, with no release; the author runs it, and the reviewer runs it again at the reviewed head.
- **VER-007** — Executable check (observes `git log --follow` of the files at the new locations of MOD-07 and MOD-03): history reaches `core/product_physics/src/operating_conditions.rs` and `core/product_physics/src/skew.rs` at `a47e75ffc9`; it is shown to fail on a branch where one of them is replaced by a copy without history.
- **VER-008** — Judgment by the independent reviewer (reads VER-001's per-package counts against `ReferenceClassification.csv` and DEL-03-11's named list, each request VER-001 lists that the classification does not count or the reverse, each refusal control of the four kinds, with its outcome, against CLM-008, each package VER-002 lists as not yet runnable, against the piece of work the decomposition gives that capability, each request of the four kinds VER-002 names as having no expected value of its own, against its package's tests at `a47e75ffc9`, and each condition-preview answer DEL-10-09's comparison names as changed): names any request left out of the population, any difference not traced to a request, and any listing the decomposition does not support.
- **VER-009** — Judgment by the independent reviewer (reads `main`'s history at the reviewed head for DEL-03-01's, DEL-03-11's and DEL-03-02's merges, the pull request's record of the reviewer's own runs of VER-002, VER-005 and VER-006 at that head, and the diff for any changed expected value or stated criterion of agreement): names any that fails AC-009.
- **VER-010** — Judgment by the independent reviewer (reads the pull request's diff against CLM-007 and names any act that belongs to another piece of work or to the owner).
- **VER-011** — Executable check (observes IF-06's admission check run alone, against a solve of the same model): for every request of AC-001's population, the check alone gives no refusal while the solve admits it; for the two models a solve still refuses, it compares the refusal the check alone gives with the solve's, by code and by the case and item named, at the stages IF-06 names; it is shown to fail on a branch that leaves one of the four kinds' refusals in the check alone, and on one that lifts the inclined-support refusal from the check alone for a model with a nonlinear support.
- **VER-012** — Judgment by the independent reviewer of the pull request that makes the measurement PRD/CON-02's last paragraph requires (reads its report for each of the nine packages, its largest use of the rule, and what it brought to the owner): cannot be made until TBD-001 is settled.
- **VER-013** — Executable check (observes, solved by the solve entry after the change, each input of an expectation of a refusal CLM-008 holds, from `skew_restraints`' `negatives` and `rt_g5_s2_conditions`' `refused_*` rows): each is refused by its code; it lists each expectation CLM-008 does not hold with its clause, and each open one as waiting on TBD-003; it is shown to fail on a branch that admits a zero direction.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is one route with fewer refusals: each kind admitted by lifting its refusal and solving it with the code the exact route already has, rather than by new machinery beside it. That may never be gained by a change to any exact-route model's results, by a recorded value or support state that no longer passes PRD/CON-01's test, or by an expected value or criterion of agreement changed to pass.
- **AX-002** — Better is a population read from the registers before the change, so that a request the change breaks shows by name. That may never be gained by listing a request of the four kinds as not yet solvable.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-008 | REQ-001, REQ-003, REQ-004, CLM-003, CLM-004 | AC-001 | VER-001, VER-008 | The population is the classification's counts per package and kind and DEL-03-11's named list, made without this piece's code, so an implementation that admits only some kinds, or only the inclined supports of one package, fails by name, and a runner that drops a refused request shows a short count. Run at the base commit the check fails on every request, which shows it can fail. A request counted differently is judged by the reviewer, not absorbed. |
| OUT-001 | OBJ-001 | REQ-002, CLM-003, CLM-004, TBD-002 | AC-002 | VER-002, VER-003 | Each use's reference case shows its use as PRD/CON-02 requires of a reference, so a resolution that admits a use and applies nothing, or applies part of it, misses that case's value under the rule and fails; one that resolves a use wrongly misses it too. Each use is a model of its own, so one use cannot stand in for another. A reference case that does not show its use is named by the reviewer and the use is not passed. The hydrostatic test case's exact-route contents are held by identical results (VER-005). The mechanics values' README says "Their author also implemented the product change and had read the product code, so a separate refutation must precede any reliance on them"; section 11 says only that no carried value comes from product code "as far as a search of every generator shows", and no piece of work is given that refutation. Not passed until the comparison under the rule exists (TBD-002). |
| OUT-002 | OBJ-001, OBJ-008 | REQ-005, CLM-006, TBD-002 | AC-003 | VER-002, VER-008 | The packages are named from the classification, not from what runs; a request of the four kinds listed as not yet solvable fails, so the check cannot pass by postponing. A package whose values come only through another path (for example `hanger_sizing`'s sizing values, run through DEL-03-10's sizing path) is listed with that piece and the refusal by name, and the reviewer confirms it. A request with no expected value of its own (for example a test variant of a committed request) would pass over an empty set; it is now counted and named, and the reviewer confirms each against its package's tests, so an imposed-motion implementation wrong only on such variants is shown as unchecked rather than passed. An imposed displacement at a support is held to its reference's criterion, not the rule (PRD/CON-02). The package runner judges by each set's own tolerance in DEL-02-02's scope; the comparison under the rule waits on TBD-002 and is not passed meanwhile. Agreement under PRD/CON-02's rule does not show that nothing changed (R-1). |
| OUT-002 | OBJ-001, OBJ-008 | REQ-005, CLM-005, CLM-006, TBD-002 | AC-004 | VER-002, VER-008 | The list is fixed by running at the base commit, so a package the change breaks cannot be listed as not yet solvable after it. Every applicable value is held, not only those met at the base: a value this change breaks fails, and one already missed at the base is reported as an inherited miss rather than filtered out or counted against this piece; whether it stops the piece is the measurement's question (TBD-001). Each never-solved package's entry point is tried after the change, so one this piece first makes solvable (for example `exact_difference_basis`, whose subtraction rows the declared difference bears on) is run here, as section 16 has each run by the piece that first makes it solvable, and is not left for a later piece to find solvable at its base; one that still refuses is listed by name and the reviewer confirms it. New packages that arrive after this piece are not a condition of it. Not passed until the comparison under the rule exists (TBD-002). |
| OUT-002 | OBJ-001 | REQ-006, CLM-006, TBD-002 | AC-005 | VER-004 | The 27 come from the classification. V-1's and V-2's values were produced without product code; a check that forms the difference the wrong way round, or from the wrong cases, fails V-1's closing twin, whose difference is not zero. Whether the product itself also gives the combination is not settled (ontology); the check forms its own from the case results either way. The other differences have no carried value and are only listed (ontology, not settled), so a wrong one among them is not detected. Not passed until the comparison under the rule exists (TBD-002). |
| OUT-002 | OBJ-008 | REQ-007, REQ-002, CLM-001 | AC-006 | VER-005 | The models and their results are taken at the base commit, so an exact-route model the change stops solving, or whose results move by one byte, fails by name, and one dropped from the run after fails as absent. A hydrostatic test case's selection of contents, which the exact route already took, is held here (REQ-002). Both runs use the solve entry, the one source recovery is reached through, so a change that moves a case into or out of source recovery (for example by touching the eligibility that turns on a model's basis and combinations) changes that case's bytes and fails; through the typed entry it would not be seen. |
| OUT-002 | OBJ-008 | REQ-008, CLM-005 | AC-007 | VER-006 | The reference is the earlier version's recorded results, output of product code, so it shows consistency with the earlier version, not correctness. No release is named, so any changed recorded value or support state fails. The later solve uses the entry the record was made through, so a case whose publication by source recovery the change alters is compared as recorded; the typed entry would compare it against a publication it never makes. A case below PRD/CON-01's condition limit is held to all but the last clause, as the PRD states. None of the four kinds is in the bound set. |
| OUT-001 | OBJ-001 | REQ-009, CLM-003 | AC-008 | VER-007 | A rewrite or copy of `operating_conditions.rs` or `skew.rs` without history fails; either piece of work having moved them passes. The resolution (P-09c) is written again and is not examined for history. |
| OUT-001 | OBJ-008 | REQ-010, REQ-011, CLM-002 | AC-009 | VER-009 | The order comes from section 15. Landed after DEL-03-02, the removal of certifying machinery would have gone unchecked against the four kinds, and the reviewer names it. An expected value or criterion changed in the diff is found by reading it. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-013, CLM-001 | AC-011 | VER-011 | The check alone is compared with a solve of the same model, so a change that lifts a refusal from the solve and leaves it in the check alone, which the audit would then show as preventing a solve the product makes, fails; one that strips every refusal from the check alone fails on the two models a solve still refuses. Which stages the earlier check alone covered is IF-06's statement; the stages a solve refuses later are DEL-03-14's, and where a kept refusal is made only at those later stages the comparison does not reach it until DEL-03-14. |
| OUT-002 | OBJ-008 | REQ-014, TBD-001 | AC-012 | VER-012 | The measurement is given to no piece (TBD-001). The criterion cannot be examined until TBD-001 is settled and is not passed meanwhile; this piece's part is to have the four kinds solvable before the first removal (AC-001, AC-009). |
| OUT-001 | OBJ-001 | REQ-015, CLM-008, TBD-003 | AC-013 | VER-013 | The held refusals come from the package's own `negatives` and rows, classified in CLM-008 from the PRD, so a change that lifts a refusal the PRD keeps (a zero or invalid direction, a support on a node with no element, a temperature below zero kelvin) fails by its code; a correct change that lifts the inclined-direction refusal on the exact route passes, since that expectation is not held. The open ones are not passed until the owner decides (TBD-003). Lifting a refusal that is DEL-03-04's is not seen here; it is the boundary's (VER-010). |
| OUT-001 | OBJ-001 | REQ-012, CLM-007 | AC-010 | VER-010 | The owners come from sections 13 and 15, `Deliverables.csv` and the account; the reviewer's reading establishes the boundary; no test does. A diff that rewrites how combinations are formed, admits inclined nonlinear supports, or admits a case's own pressure or contents, fails review. |
