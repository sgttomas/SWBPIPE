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
pressure-free one, kept only for replay through DEL-03-02’s measurement. This piece of work makes the exact route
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
after. Keep the held solve executable on the original requests until measurement."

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
  be treated; **the pressure-free route** is its other route, isolated for tests under D-4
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
- **The requests of the four kinds** are all those DEL-03-11 identifies by
  input in the reproduced undeclared inventory, including overlaps. The
  following breakdown is the original trial only (section 11). With the
  missing pressure data supplied the exact route refused (a) 152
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
  These are **the nine packages** of that trial. In all checks below,
  include them and every additional package of these kinds identified
  by DEL-03-11. Never extrapolate the table to the new inventory.
  Every request of the four kinds declares
  no pressure treatment, so each is outside PRD/CON-01's comparison and held
  to its independent expected values alone (PRD/CON-01, last sentence;
  section 11, "The bound set"; section 19, R-1).
- **A model** is a request the earlier version actually solves for a carried
  package (section 11, "What counts as a model"). Each is solved here as the
  model DEL-02-02 generates with DEL-02-01's translator from its captured
  request. A package without a recorded solve, or a benchmark that
  calls the solver's parts directly, runs on its own inputs (section 15,
  "Shared things outside the product").
- **The base commit** is the commit this piece's pull request starts from.
  **An exact-route model** is every model of the evidence (the translated
  models in `product/reference/` and the models the moved solver's tests
  solve) that solves on the exact route at the base. DEL-03-11 leaves only
  this route in the product. Original inputs still reach the complete old
  route in test builds, including cases not yet admitted in the product.
- **The solve entry** is the earlier version's value entry, as moved: the
  command-line runner's `solve` "calls the earlier version's value entry as its
  product's own solve does", and DEL-02-01 records through it
  (`Deliverables.csv`, DEL-02-01). Until DEL-03-02 removes source recovery,
  that entry and the typed entry its tests may use can publish a case
  differently: source recovery is offered to a case only through the value
  entry (`core/product_physics/src/lib.rs:2786-2804`; eligibility at
  `lib.rs:1627-1629`, called at `lib.rs:4991-4996`). Use that value entry
  for product solves. Exercise replay and direct models at their own entries.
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
  are as DEL-02-01's scope defines them: the one comparison applies PRD/CON-01's
  test to a later solve of a recorded case of the bound set (G1 to G3,
  section 11; DEL-02-01/REQ-008) and PRD/CON-02's rule, in full, to any solved
  result against its expected values (DEL-02-01/REQ-014, DEL-02-01/AC-017, DEL-02-01/AC-018); "every
  piece of work uses it" (`Deliverables.csv`, DEL-02-01).

Outputs:

- **OUT-001** — Case solving (MOD-07) and the solver kernel's inclined-direction gate and dense motion boundary iteration (MOD-03) as this piece leaves them: the exact route admits and solves the four kinds, with the carried code of the operating conditions (P-09b) and of the inclined supports (P-11a) in the new structure with its history, and the resolution of a case's operating condition (P-09c) written again on the exact route. Keep D-4 runnable on the original inputs. Planned locations: `product/crates/case-solving/` (MOD-07) and `product/crates/solver-kernel/` (MOD-03) (`execution/PRODUCT_STRUCTURE.md`, Locations). Serves SOW-057 and SOW-190.
- **OUT-002** — The checks: every request of the four kinds solved on the exact route; each carried package and benchmark run against its expected values; the operating-minus-sustained difference formed by the check from the solved cases of each request of kind (d); identical results on every exact-route model and replay reaching the held solve; PRD/CON-01's comparison on every recorded case (`Deliverables.csv`, anticipated artifacts "tests against expected values"; section 16). They are tests a change to case solving or the solver kernel bears on. Serves SOW-190 and SOW-057.

Claims:

- **CLM-001** — Section 15 assigns to MOD-03 the inclined-direction gate and one residual correction at a recurring dense contact boundary under prescribed motion (DL-81), and to MOD-07 the case inputs and solve. Kind (a) needs that correction in dense mode, as the solver choices below describe. MOD-03 is the solver kernel and MOD-07 case solving; both are high consequence (section 13). This piece defines no published entry and removes no departure from the order (sections 13 and 14). It changes MOD-03 and MOD-07, whose entries IF-03 (forming and solving the assembled system; support laws) and IF-06 (solve a case) change "free (held to CON-01)" (section 14); IF-03 must hold: "Every change holds CON-01's test on every recorded value and support state, except an individual result a requirement changes, named with its case and requirement". IF-06 publishes, besides the solve of a case, "The admission check, run alone without solving", which the audit (MOD-10) reads, and still gives the refusals before forming a stiffness and in load generation, refusing nothing a solve admits; IF-06 is defined by DEL-03-01, which moves that part of the check, and DEL-03-14 completes it later (section 14; section 15, "The admission check and the audit, stated once"). If an interim sum path has separate authority under §15, repeat its comparisons as cases become solvable (VER-002). Distinguish a sum published by the product from a difference formed only by the check (VER-004).
- **CLM-002** — Where it stands in each order (section 15). "MOD-03 order: DEL-03-01 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-15 > DEL-03-09 > DEL-03-03 > DEL-03-08 > DEL-03-04 > DEL-03-05 > DEL-03-06". "MOD-07 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-07 > DEL-03-08 > DEL-04-01 > DEL-03-04 > DEL-03-05 > DEL-03-06 > DEL-03-14 > DEL-05-05". MOD-07 is changed "one at a time, each held to CON-01 before the next starts". So DEL-03-01 (in MOD-03) and DEL-03-11 (in MOD-07) land before this piece, and DEL-03-02, the first removal of certifying machinery, comes after it in both. The earlier version's results are recorded (DEL-02-01) and the reference packages moved (DEL-02-02) before any piece of work that changes solver code (section 21, DL-14). Section 19 (point 7; R-1, "When each is first checked") and DL-43 place this piece in phase 3, after DEL-03-11 and before DEL-03-02. The kernel at this piece’s base also includes the DL-74 main repair to full-span end actions. That correction leaves the support gate and the MOD-07 order intact. Use the corrected product readings and retain the original D-4 replay.
- **CLM-003** — What the account says is to change (`EarlierVersionAccount.csv`). P-04c, nonlinear solve loop, `core/solver/nonlinear_integration/`, adapted, by DEL-03-13 among others: "One residual correction at a recurring dense contact boundary under prescribed motion is added at DEL-03-13." DEL-03-01 moved it. P-09b, operating conditions, `core/product_physics/src/operating_conditions.rs`, adapted, by DEL-03-13 and DEL-03-03: "Conditions become solve input on the kept route, as the earlier version used them (refused today, operating_conditions.rs:399-405), by DEL-03-13 before any certifying machinery is removed; DEL-03-03 then adds each case's own pressure and contents, and per-case support behaviour." P-09c, resolving a case's operating condition, `core/product_physics/src/operating_conditions/resolution.rs`, written again, by DEL-03-13 and DEL-03-03: "Rebuilt on the exact route by DEL-03-13; DEL-03-03 adds the resolution of each case's own pressure and contents (refused today, resolution.rs:195-204)." P-11a, supports along an inclined direction, `core/product_physics/src/skew.rs`, adapted, by DEL-03-13 and DEL-03-04: "Inclined linear supports are admitted on the kept route by DEL-03-13, before any certifying machinery is removed (the gate is restraint_basis.rs:456; the message, document_members.rs:872-873); DEL-03-04 then admits inclined nonlinear supports. The solve code already runs in the shared case solve." Adapted means moved with its history, then changed as the row says (section 11); written again means new code replaces the old.
- **CLM-004** — Where the exact route refuses the four kinds at `a47e75ffc9`: (a) a support-targeted imposed displacement on a model with a pressure contract, `EXACT_IMPOSED_DISPLACEMENT_PRIMITIVE_UNSUPPORTED` (`core/product_physics/src/imposed_motion.rs:222-230`); (b) a load case's use of a condition, other than a hydrostatic test case's contents, `LOAD_CASE_CONDITION_USE_EXACT_UNSUPPORTED` (`core/product_physics/src/operating_conditions.rs:399-405`), for each of the temperature, added-weight, wind-exposure and pressure uses; (c) an inclined record in a model with a pressure contract, `SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED` (`core/solver/frame_kernel/src/restraint_basis.rs:456-457`, stated at `core/product_physics/src/document_members.rs:872`); a model with a nonlinear support is refused at the next step of the same gate (`restraint_basis.rs:459-460`), which is DEL-03-04's; (d) a combination declaring a difference basis on a model with a pressure contract, `LOAD_COMBINATION_DIFFERENCE_BASIS_EXACT_UNSUPPORTED` (`core/product_physics/src/document_members.rs:896-911`). The earlier version's tests of these refusals are `s_k1_refusals_are_named` (`core/product_physics/tests/skew_restraints_references.rs`), `e6_the_exact_route_refuses_every_use_and_the_blanket_code_is_gone` (`core/product_physics/tests/model_document_0_9_0_s2.rs`), `the_exact_route_refuses_support_targeted_primitives` (`core/product_physics/tests/w16_imposed_motion.rs`) and `v5_the_member_on_the_exact_route_is_refused_by_name` (`core/product_physics/tests/op1b_difference_basis.rs`). The pressure-free route resolves the temperature, added-weight and wind-exposure uses at `resolution.rs:205-240`; `rt_g5_s2_conditions` holds a mechanics case for each use, which the earlier version's `mechanics_*` tests in `core/product_physics/tests/model_document_0_9_0_s2.rs` compare with it. An inclined support's along-direction row is published at `core/product_physics/src/preview_physics.rs:273`.
- **CLM-005** — PRD/CON-01 and what it releases. This piece changes MOD-03 and MOD-07, so it carries PRD/CON-01's comparison (DEL-02-01) on the recorded cases, run through case solving as it leaves it, alongside the carried and new expected values (section 15, "Numerical changes"). Section 15 foresees no release by this piece ("What CON-01 releases"): every recorded value and support state stays held. The requests of the four kinds are all outside the bound set, so nothing recorded binds them and a difference from the earlier version in them is not detected (section 19, R-1). A solved result is compared with an expected value by PRD/CON-02's rule (ontology), and a recorded case with the earlier version's recorded results by PRD/CON-01's test as `docs/PRD.md` states it; where both apply to a value, both hold, and neither replaces the other (PRD/CON-01: "The comparison with independent expected values (CON-02) stands beside this test and is not replaced by it"). This scope copies neither clause's numbers. Agreement under PRD/CON-02 shows a result right to that rule, not that nothing changed (R-1).
- **CLM-006** — The expected values this piece is held to, in the words of the scopes that provide them: the carried reference packages and benchmark models, moved with their translated models by DEL-02-02: "Nothing in this piece runs against product parts: each package is run, and held to CON-02's rule, by the piece of work that first makes it solvable" (`Deliverables.csv`, DEL-02-02), so this piece runs every package on DEL-03-11's reconciled list, each by its entry point, through DEL-02-01's comparison. Two of the original nine are among the sets whose stated criterion for solved results is the certifying machinery's own bound, known today and confirmed by DEL-02-02 when it moves them (`Deliverables.csv`, DEL-02-02; DEL-02-02/REQ-012, DEL-02-02/OUT-005; DL-50): in `w16_nonlinear_motion`, "For every solved result, those rows and the displacements and reactions alike, CON-02's rule is the criterion in place of what the set states; the prescribed DOFs, which are imposed, keep theirs", and in `kd5_nonlinear` the certified rows "for those solved results CON-02's rule is their criterion"; and `skew_restraints`' "bound-containment test (skew_tests.rs) uses the certifying machinery's own bound and falls away; its product comparison's value criterion is replaced for solved results by CON-02's rule" (`ReferenceClassification.csv`, `Reason`). At this piece the certifying machinery is still in, so those values are compared by the rule with it supplying values; the measurement without it is DEL-03-02's (CLM-009). For kind (d), `op1b_difference_basis`'s V-1 and V-2, "independent signed operating-minus-sustained displacements, member forces and support reactions as a gap closes and a rest lifts" (`ReferenceClassification.csv`; its G-1 admission verdicts do not carry); and the earlier version's recorded results for the bound set, with the comparison (DEL-02-01). The new expected values of DEL-02-03 and DEL-02-04 check other mechanics (`Deliverables.csv`, DEL-02-03 and DEL-02-04); those present and solvable at the base commit are run with the rest (REQ-005), and those that arrive later are not a condition of this piece.
- **CLM-007** — What neighbouring pieces own, which a builder might take for this piece's. Isolating the pressure-free route for replay, moving first the helpers the exact route shares with it, settling the requests whose solvability is not settled, and admitting the element families and the geometry-only bend are `DEL-03-11`'s (`Deliverables.csv`). Each case's own pressure and contents, per-case support behaviour and the hydrostatic test case's held supports are `DEL-03-03`'s (account, P-09b, P-09c, P-09d). Inclined nonlinear supports, friction and lift-off along an inclined direction, and friction in the plane of the support are `DEL-03-04`'s (account, P-11a, P-04b). Forming the operating-minus-sustained values of V-1 and V-2 in the product, writing combination forming again by PRD/REQ-018's rules (account, P-13b), and taking it out of case solving (departure D-3), are `DEL-04-01`'s (`Deliverables.csv`; section 16, DEL-04-01's row; section 13). Taking out the certifying machinery is `DEL-03-02`'s and `DEL-03-12`'s. Wind varying with elevation is `DEL-03-07`'s. Outcomes and results in each set of axes are `DEL-03-09`'s. Moving the kept solver, the solver kernel with its restraint basis (P-01a) and the command-line runner is `DEL-03-01`'s. The model's record fields, conditions, directions and combinations among them, are `DEL-05-01`'s (section 15, MOD-02). The capture, the recorded results, the translator and the one comparison are `DEL-02-01`'s; the measurement before any certifying machinery is taken out and removal of D-4 is `DEL-03-02`'s; carrying the reference packages and their translated models, naming the sets judged only by the certifying machinery's bound and crediting references with showing a physical effect are `DEL-02-02`'s; new expected values are `DEL-02-03`'s and `DEL-02-04`'s. Establishing the native condition preview and its comparison with captured browser answers is `DEL-10-09`'s; entering conditions in the window, `DEL-10-05`'s. Making the admission check run alone give every refusal a solve makes from the model and its cases, and its refusal of an unclassified component or an undefined support, are `DEL-03-14`'s; the setup step that reads the admission check, and moving out the model checks that only warn or inform, are `DEL-05-05`'s (`Deliverables.csv`; section 15, "The admission check and the audit, stated once"). Removing the earlier version's code, and the history check over every carried part, are `DEL-01-06`'s. Any change to PRD/CON-02's rule or PRD/CON-01's test, to `docs/PRD.md` or to the decomposition, and widening PRD/CON-02's exception for a reference that asserts no accuracy, are the owner's (PRD/CON-02; `AGENTS.md`, "The owner's").
- **CLM-008** — The expectations of a refusal in the packages this piece runs, and which are held. PRD/CON-02 carries a reference's expected values "where they bear on a requirement here"; an expectation that a model be refused, where the PRD removes that refusal, bears on none and is not held. No expected file is changed, and the pull request lists each expectation not held for the owner, with the clause that removes it. In `skew_restraints`' `negatives` (`validation/references/skew_restraints/references.json` at `a47e75ffc9`, fourteen codes):
  - not held, the refusal removed by the PRD: `SUPPORT_DIRECTION_SKEW_EXACT_UNSUPPORTED` (PRD/REQ-020, "inclined directions included", with PRD/CON-09; lifted by this piece, account P-11a); `SUPPORT_DIRECTION_SKEW_NONLINEAR_MODEL_UNSUPPORTED` (PRD/REQ-020, PRD/CON-09; account P-11a, DEL-03-04); `SUPPORT_DIRECTION_RECORD_UNSUPPORTED` in every input it names: another family than a line stop, spring or snubber (an anchor, a guide), an inferred family, a nonlinear member, a record acting on more than one degree of freedom (`core/product_physics/src/document_members.rs:38`, `:410-419`); PRD/REQ-020 asks that anchors, guides, line stops and the other kinds, each of which is one of the nine whether its family is written or inferred and whatever the degrees of freedom it restrains, act "along a direction the person chooses, inclined directions included", and PRD/CON-09 makes the refusal work to do; `SUPPORT_SKEW_STOPS_PER_NODE_UNSUPPORTED` (PRD/REQ-020, PRD/CON-09); `IMPOSED_DISPLACEMENT_SKEW_SUPPORT_UNSUPPORTED` and `SUPPORT_SKEW_NODE_PRESCRIBED_MOTION_UNSUPPORTED` (PRD/REQ-010, "imposed movement and rotation at supports and anchors", with PRD/REQ-020 and PRD/CON-09); `SUPPORT_DIRECTION_RANGE_UNSUPPORTED`, a direction with a component subnormal after the earlier version's canonical scaling (`document_members.rs:50`), which is still a direction the person chooses (PRD/REQ-020, PRD/CON-09). DEL-03-04's scope lifts the refusals of the nonlinear-model, record, stops-per-node, imposed-displacement and prescribed-motion codes and the range refusal (§16);
  - held, the input being one no requirement asks to be solved or one the PRD has prevent a solve: `SUPPORT_DIRECTION_INVALID` and `SUPPORT_DIRECTION_ZERO` (no direction is given); `SUPPORT_DIRECTION_NODE_UNCONNECTED` (a support at a node no element joins); `SUPPORT_DIRECTION_ROTATIONAL_UNSUPPORTED` (`document_members.rs:40`, `:420-421`: a direction on a record restraining a rotation alone; none of the nine kinds PRD/REQ-020 names is a lone rotational restraint, and no requirement asks one along an inclined axis); `SUPPORT_CONSTRAINT_REDUNDANT` (`document_members.rs:58`: a node's constraint rank below its row count, as in the four cases `K2_parallel`, `K2_antiparallel_scaled`, `K2_axis_plus_two_stops_redundant` and `P_K2_parallel` and in `R4_redundant_axes` and `P_R4_redundant`; the load each of two rigid restraints along one line at one node carries is then not determined by the model, the package's README saying that λ must be unique; PRD/REQ-093 names "two supports acting in the same direction at one point" as a finding that prevents a solve "only where the model cannot be solved as it stands", and PRD/REQ-003 has nothing supplied silently); `SUPPORT_SKEW_REACTION_RANGE_UNSUPPORTED` (`document_members.rs:64`: a published value outside the number type, which no product can give; PRD/REQ-031, "not solved, with the reason and where in the model it lies");
  - not held, by Agent 0's decision: `SUPPORT_DIRECTION_SKEW_FORCE_SCALED_UNSUPPORTED` (`document_members.rs:62`: a model with an inclined support whose ordinary formation leaves the number type). Agent 0 settled it: the rescaled solve on a model with an inclined support "is solved. PRD/REQ-020 asks for every kind of support along an inclined direction, and PRD/CON-09 says a refusal of what a requirement asks for is work to do and that no limitation of the earlier version carries over. The refusal is not held." (`AGENTS.md`, "The owner's": HELP_HUMAN "may settle a matter of precision or detail … recording the resolution and its reason in the governing scope".) DEL-03-04 lifts it (§16).

  Agent 0 confirmed the two readings held above: two rigid supports along one line at one node stay a refusal, and a lone rotational restraint along an inclined axis stays one.

  In `rt_g5_s2_conditions`' `temperature_differences`, the `refused_*` rows: `OPERATING_CONDITION_QUANTITY_INVALID` (a temperature below zero kelvin, which no temperature is) held; `OPERATING_CONDITION_TEMPERATURE_RANGE_UNSUPPORTED` (a temperature or installation temperature outside the range the earlier version's resolution took) not held: PRD/REQ-012 gives each condition "its own temperature", PRD/CON-09 makes the refusal work to do, and PRD/REQ-093 is where input that looks wrong is pointed out; DEL-03-03 lifts it (§16). The tests' refusal controls of the four kinds (section 11, "Also counted, and not recorded") refused on the exact route for one of the four kinds are not held: PRD/REQ-010, PRD/REQ-012, PRD/REQ-020 and PRD/REQ-011 (a difference between two cases is a combination), each with PRD/CON-09; a control refused by a code named above takes that code's place in this list, and the reviewer identifies any additional code (VER-008). The owner delegated the classification of the 319 historical trials to Agent 0 on 22 December 2026 with the safeguards below. Refer any further unclassified refusal to the owner. AC-013 remains open for it until the decision. `hanger_sizing`'s `HANGER_SIZING_LOAD_NOT_POSITIVE` is a sizing outcome, run through the sizing path, which is DEL-03-10's; this piece's checks do not run it.

  The 319 trials are distinct by input, entry and mode. Keep the original
  caller and fault on each. Require the original refusal for an invalid,
  incomplete or conflicting input. Where an earlier blanket refusal
  masked a specific defect, require the actual remaining blocker and
  its location. A warning cannot replace a required refusal. For every
  reversal compare the actual reply at the original entry and mode
  independently, as well as checking its translated reference input.
  A prescribed value alone gives no evidence of the frame's response.
  For the W16 frame with only a 1 mm translation at D, keep that exact
  displacement check and use the independent W16 force method and its
  direct stiffness check for both anchors, the free corner and the
  section actions at all five stations on each leg.

  * Twelve trials lose restrictions on imposed motion, condition use,
    inclined linear restraints or a declared difference under REQ-010,
    REQ-012, REQ-020 or REQ-011 of the PRD with CON-09. A dry case
    also needs no pressure data under CON-01. Require the exact cases
    and independent checks of the corresponding signed responses.
  * Four trials share valid inputs with tests that damage a support law
    after solving. Compare each intact input at its original entry and
    in its original solver mode with the independent displacements,
    rotations, signed support reactions and states of every case. A
    comparison in a different mode cannot supply that evidence. Require
    every original injection to block with `NONLINEAR_SUPPORT_LAW_UNMET`.
    In the intact B3 and C7 friction controls, also check that the
    reported normal is the magnitude of its guide's published Y reaction
    bit for bit. C7 now publishes the spring's separate reaction. It
    enters the existing case force scale, but cannot supply the normal.
  * Three A-1 trials converged at first contact in the original change.
    The fourth, the sparse translation, must also converge after the
    separate repair in CLM-011. Require convergence,
    no outstanding residual, the exact prescribed value, an admitted
    state combination and independent cantilever displacements, rotations
    and reactions. A case still alternating must report nonconvergence
    and publish no result. It earns no solve credit.

- **CLM-009** — The measurement before removal. DEL-03-02 makes it: "Before any of the certifying machinery is taken out, every carried reference the solver can then solve is measured against CON-02's rule with none of that machinery supplying a value, through a test driver that turns all of it off" (`Deliverables.csv`, DEL-03-02; section 11; PRD/CON-02). This piece lands before DEL-03-02’s measurement and removals in both orders (CLM-002), so all packages of the four kinds, and every additional case or operand now solvable, are among the references that measurement covers; this piece does not make it.
- **CLM-010** — DEL-02-01's comparison reads the list of inherited misses in `product/reference/`. Only the owner changes that list, recording the decision beside each entry (§15). AC-004 applies it to expected values only. Apply §15 throughout this scope. An unlisted inherited miss can proceed only on proof of exact preservation under that section and remains unmet.

- **CLM-011** — Correction of the contact decision under imposed motion.
  The four kinds entered the combined work at `0890d6033a` and
  reached main at `c7b4e980ce`. D-4 retirement at `fb6e8fb10f` reached
  main at `14202ac8de`. Check REQ-010's order on the original
  introduction. Keep both historical comparisons. REQ-011 and the
  review and diff checks of AC-009 and VER-009 also apply at the
  subsequent repair, which uses the ordinary route. Neither introduction
  nor removal authorizes a change to an existing solve.

  On 31 December 2026 the owner allowed the corrected B1 result in both
  cases and modes, subject to independent verification (section 15).
  This applies only to `support:LIFT` in `load:BOUNDARY` of the W16
  `b1_translated` request and its isolated boundary case, in sparse and
  dense mode. Both had reported contact and a sensitive result. The
  historical section admits either state at first contact. The section
  formed from the entered dimensions has a second moment of area one
  binary64 step higher. At that section the reaction needed to hold
  contact is negative. Require lift-off. The opening is positive before
  the absolute tip position rounds to the seat. Clear the sensitivity
  warning only if the solver's existing 128-bit sign check establishes
  the unrounded opening, every other quality check passes and VER-005
  independently confirms the decision. No entire case is exempt.

  On the same date the owner delegated engineering and implementation
  decisions to Agent 0 and reserved product posterity decisions. Under
  that delegation Agent 0 determined that the isolated
  W16 A-1 `load:BOUNDARY` and the six-case `rt_a3_s6/ls1_a1` request
  must solve in sparse mode. The earlier iterations stopped without
  results. The same signed balance establishes release at first contact
  on the formed section. Check each complete response independently.
  Keep both dense replies unchanged. S6 has no recorded sparse result.
  Keep every result held by PRD/CON-01, the rule of PRD/CON-02 and all
  references unchanged.

  Agent 0 also determined that the D1 regression must require the
  physical response at the second binary64 value below the signed
  `load:BOUNDARY` force (−4043.1266525153123 N). At that force the
  formed section requires a positive holding moment. Check contact in
  both modes. Retain the refusal and empty result checks on cases that
  keep alternating. Keep the iteration limit, sign test, support laws and
  the DL-81 conditions for the single dense correction unchanged.
  These decisions permit no baseline recapture, PRD/CON-01 release,
  wider eligibility for DL-81, reinstatement of D-4 or waiver of any
  later measurement, comparison or review.

  Identify the inputs by SHA-256 of the exact request bytes in each form.
  The first digest in each pair identifies the translated request for
  the value and typed entries. The second is the original caller's input to the
  value entry. The digests identify inputs only. The checks derive the
  answers independently.

  * W16 `b1_translated`, all three cases, both modes
    `9ef75b4df2b07634984906bca0846d88ba724107c7c863e6dd8211fb1a023d60`
    `2f7b00dc87238688a450949f6a95c88a5c9d2f6e3b0677926d7ca3ef0ed9b243`.
  * W16 `b1_translated`, isolated `load:BOUNDARY`, both modes
    `e768b8bbb0910e91df95531d118b90c6b4a6f36f27c8646e09633ad3d92bdab0`
    `dd1c758f02843943fb669d8bc8bafc382a359fa596cb6a5556c307f977d91aae`.
  * Isolated A-1 `load:BOUNDARY`, sparse correction only
    `465ed73c0c2f9c5a61f998c580e8873d6df86c26f9a2d96c68dfd229ec84fe9d`
    `fca85e73cdca7af2639c842371f7ba27bc9522d257f92feb33949095a1a38708`.
  * S6 `rt_a3_s6/ls1_a1`, all six cases, sparse correction only
    `bd455dfeb9fbc2a8bdf7b5f42806129edcfcacdd0fd2ddc5135b1622e71bba28`
    `c7130febead2f826b11bce1da71bee63c1c06c9be0ce02eb134119ba8a52e076`.
  * Isolated A-1 `load:ROT-BOUNDARY`, unchanged in both modes
    `7a6ed678bf675346b630ba31b73a8782bf0704323b8676b3b8dd0f3151bc2aaf`
    `9557bd5ace5cf60f216ebf0efe4d128f01577873c0bdd0d874a81f293a647d0b`.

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
  `op_mf_held_status`; account, X-03, `held_status.rs` retained only for measurement), and a case on
  another case's lifted rests is DEL-03-06's. The check forms the difference
  from the cases as solved and names each such request; no carried expected
  value bears on it.
- What a difference outside V-1 and V-2 is compared with. No carried value
  holds the differences of `rt_g5_s2_conditions`, of `hanger_sizing`, or of
  `op1b_difference_basis` beyond V-1 and V-2, so PRD/CON-02's rule has no
  expected value to apply to. The check forms and
  lists them; their cases are held to their packages' values.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every request of the four kinds, as the model DEL-02-02 translates from its captured request, solves on the exact route as this piece leaves case solving: each of its cases solves, with no pressure data asked for that it does not need. Source: `Deliverables.csv`, DEL-03-13; SOW-190; PRD/CON-01 ("a model with no pressure is solved on the exact pressure route"); section 11; section 16, DEL-03-11's row ("the models left for DEL-03-13 ... named").
- **REQ-002** — Operating conditions are solve input on the exact route in each use the earlier version admitted: a case's use of a condition's temperature, of its set's added weight and of its set's wind exposure each acts in that case's solve, and a hydrostatic test case's selection of contents acts as it did. Each case's own pressure and contents is not this piece's (CLM-007). Source: SOW-057; PRD/REQ-012; `Deliverables.csv`; account, P-09b and P-09c; CLM-003, CLM-004. Keep the original browser answers. When this change alters a condition answer, identify the case, governing requirement and changed fields. Compare current preview against actual admission and resolution and retain unchanged controls (P-09c, PRD/CON-04).
- **REQ-003** — A support along an inclined direction is admitted on the exact route in a model whose supports are all linear; the gate in the solver kernel that refuses it there (`restraint_basis.rs:456`) no longer does. Source: PRD/REQ-020 ("each acting along a direction the person chooses, inclined directions included"); PRD/CON-09; section 15, Allocation; account, P-11a.
- **REQ-004** — Imposed support motion solves on the exact route, on models with linear and with nonlinear supports, as the requests of kind (a) carry it. Source: PRD/REQ-010 ("imposed movement and rotation at supports and anchors"); `Deliverables.csv`; section 11; section 19, R-1 (`w16_nonlinear_motion`'s "gaps and imposed motions").
- **REQ-005** — Each request of the four kinds meets the expected values its carried package gives for it, by PRD/CON-02's rule (ontology), through the package's entry point and DEL-02-01's comparison; and every carried and new reference package and benchmark that is solvable at the base commit still meets its expected values after the change. Repeat `DEL-03-01/VER-015` at the base and the head, retaining each available operand and distinguishing any new capability. Source: `Deliverables.csv` ("held to its expected values"); section 16, DEL-03-13's row ("The expected values of every carried model with imposed support motion, operating conditions or inclined linear supports, solved on the exact route"); section 15 (numerical changes); PRD/CON-02 (its rule of agreement); PRD/CON-01 ("The comparison with independent expected values (CON-02) stands beside this test and is not replaced by it"); CLM-006.
- **REQ-006** — For every request of kind (d), its cases are solved and the check forms the operating-minus-sustained difference the request declares from them; the differences of `op1b_difference_basis` V-1 and V-2 so formed meet their expected values by PRD/CON-02's rule, the largest magnitude taken within each difference, since each is a combination compared with an independently worked result (PRD/CON-02). DEL-04-01 forms V-1 and V-2 in the product and, in the pull request that does it, replaces this check's forming of them with its comparison of the product's own and reconciles this scope (DEL-04-01/REQ-012). Source: `Deliverables.csv` ("its check forms the difference from them until DEL-04-01 forms it in the product"); section 16, DEL-03-13's row ("the operating-minus-sustained differences of `op1b_difference_basis` V-1 and V-2 and of `rt_g5_s2_conditions` formed by the check from their solved cases"); section 16, DEL-04-01's row; PRD/REQ-011.
- **REQ-007** — Every exact-route model gives identical results, byte for byte, across the introduction of the four kinds. For the separate repair in CLM-011, require byte equality except for the independently verified consequences specified in VER-005. Source: `Deliverables.csv` ("Every exact-route model gives identical results before and after"); section 16, DEL-03-13's row ("identical results on every exact-route model before and after"; "result bytes"); PRD/REQ-034. Preserve test replay of the complete pressure-free route, including held solves and standings on original inputs through DEL-03-02’s measurement.
- **REQ-008** — Every recorded case of the bound set, solved through case solving as this piece leaves it, passes DEL-02-01's comparison, with no release. Source: PRD/CON-01; OBJ-008; section 15, "Numerical changes" and "What CON-01 releases"; section 16, DEL-03-13's row ("CON-01 per case"); section 14, IF-03; CLM-005.
- **REQ-009** — The carried code of P-09b and P-11a is in the new structure with its history: the history of files at the new locations reaches `core/product_physics/src/operating_conditions.rs` and `core/product_physics/src/skew.rs` at `a47e75ffc9`, whichever piece of work moved them; it is then changed there as the account says. P-09c is written again and carries no history criterion. Source: PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; account, P-09b, P-09c, P-11a; section 11, the dispositions; DEL-01-06's declared need on this piece.
- **REQ-010** — The work lands after DEL-03-01, DEL-03-11 and the DL-74 main repair, before DEL-03-02’s measurement and removals, and is held to PRD/CON-01 before the next change to MOD-03 or MOD-07 starts. Source: section 15, the MOD-03 and MOD-07 orders; section 19, point 7 and R-1; DL-43; CLM-002.
- **REQ-011** — This is a change to the solver kernel and case solving, where a change bears on numerical meaning (section 13, high consequence). Its author adds the targeted regression checks VER-001, VER-004, VER-005 and VER-011; its independent reviewer runs the decisive comparisons VER-002, VER-005 and VER-006 itself at the reviewed head and records what they showed. No expected value and no criterion of agreement is changed to make a comparison pass. Source: `AGENTS.md`, "Verification"; PRD/CON-02 ("An expected value changes only on independent grounds"); CLM-005.
- **REQ-012** — DEL-03-13 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-007 belong to `DEL-03-11`, `DEL-03-14`, `DEL-05-05`, `DEL-03-03`, `DEL-03-04`, `DEL-04-01`, `DEL-03-02`, `DEL-03-12`, `DEL-03-07`, `DEL-03-09`, `DEL-03-01`, `DEL-05-01`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-10-09`, `DEL-10-05` and `DEL-01-06`, and to the owner; each is cited to its owner in CLM-007. Source: section 15, Allocation; section 16; `Deliverables.csv`; the account's `DoneBy` column.
- **REQ-013** — The admission check that case solving publishes in IF-06, run alone without solving, holds what IF-06 states as this piece leaves case solving: it refuses none of the requests of the four kinds, which a solve now admits, and it still gives every refusal a solve makes before forming a stiffness and in its load generation function, among them the refusals this piece leaves in place (an inclined support in a model with a nonlinear support, which is DEL-03-04's; a case's use of a condition's pressure or contents, which is DEL-03-03's) wherever a solve makes them at those stages. Source: section 14, IF-06 ("refuses nothing a solve admits"); section 15, "The admission check and the audit, stated once"; `Deliverables.csv`, DEL-03-01; CLM-001.
- **REQ-015** — Hold each expectation as CLM-008 specifies. A refusal stands unless a clause of the PRD removes it. List each removed refusal and the clause for the owner. The owner’s delegation of 22 December in CLM-008 covers only the historical controls described there. An unclassified refusal outside that decision still requires the owner’s determination. On 31 December the owner delegated engineering and implementation decisions to Agent 0, reserving product posterity decisions and all standing owner choices. Agent 0 applied that delegation to the A-1 and S6 convergence checks and the D1 regression in CLM-011. The owner separately allowed the two B1 corrections subject to independent verification. Keep AC-013 open for any further unclassified refusal. Basis in PRD/CON-02, PRD/CON-09, PRD/REQ-010 to REQ-012, PRD/REQ-020, CLM-008 and CLM-011.

- **AC-001** — Every request of the four kinds, the population taken per package and kind from the full list DEL-03-11 reconciles with section 11 and `ReferenceClassification.csv`, never from what solves, solves on the exact route with every case solved; the identities and number run for each package and kind match the full list fixed by DEL-03-11, with each difference from the historical count reconciled under DEL-03-11 VER-004. Verified by VER-001 and VER-008.
- **AC-002** — For each of the temperature, added-weight and wind-exposure uses of a condition, a model on the exact route whose case takes that use alone solves and meets `rt_g5_s2_conditions`' mechanics values for that use by PRD/CON-02's rule through DEL-02-01's comparison; each use's reference case is among the carried references DEL-02-02 credits with showing that physical effect (DEL-02-02/OUT-006, DEL-02-02/AC-013), and a use whose case is not credited is named and this criterion is not passed for it. Verified by VER-002 and VER-003. Native preview and actual condition resolution agree on each input. Account for every difference from DEL-10-09’s capture by requirement, with no unrelated change.
- **AC-003** — Run by this piece through each package's entry point and DEL-02-01's comparison, each package of the four kinds, including the nine in the trial, meets its expected values on its requests of the four kinds by PRD/CON-02's rule, its clause on the final states of supports that can change state included, or by the reference's own criterion where PRD/CON-02 keeps it (a displacement imposed at a support among them); each request of the four kinds is compared with at least one expected value of its own, or is named as having none, which its package's tests at `a47e75ffc9` confirm; none of those requests is listed as not yet solvable for a refusal of one of the four kinds, and a package listed as not yet runnable for another reason names the piece of work that first makes it so, which the decomposition confirms; a missed value is unmet and is reported by name. Verified by VER-002 and VER-008.
- **AC-004** — Every carried and new reference package and benchmark solvable at the base commit, the list fixed by running them at the base commit before the change, holds every expected value of a solved result it gives after the change, each by PRD/CON-02's rule (or the reference's own criterion where PRD/CON-02 keeps it) and by its own entry point: a value met at the base commit and missed after fails, and so does one missed at the base whose miss is larger after; an inherited miss is reported by name with both values and stays unmet for the product. Apply §15 (CLM-010). A listed miss that grows fails. Losing a solve fails. Try each of the seven packages without recorded solves at both commits. Compare every available case and operand under the same rules. Check applicable differences by test arithmetic as for V-1 and V-2, giving no credit for product subtraction. List each outstanding capability with the refusal where reached and the first responsible piece. Verified by VER-002 and VER-008.
- **AC-005** — For every request of kind (d) on DEL-03-11's reconciled list, the check forms the declared operating-minus-sustained difference from the request's solved minuend and subtrahend cases, value by value; for V-1's three twins and V-2's two, the formed displacements, member forces and support reactions meet `op1b_difference_basis`' expected values by PRD/CON-02's rule, the largest taken within each difference; each other request of kind (d), and each whose subtrahend is to take the minuend's final support states, is listed by name as formed with no carried value to compare. Verified by VER-004.
- **AC-006** — Every exact-route model, the list taken by solving the whole evidence by the solve entry at the base commit before introduction of the four kinds, gives byte-identical results by the same entry after it; a model that no longer solves, or is missing from the run after, fails by name. D-4 replay reaches the held solve and standing on original inputs through the measurement. At the repair the only permissible changes to existing solves are individually justified consequences of releasing `support:LIFT` in `load:BOUNDARY` in the two `b1_translated` requests and modes identified in CLM-011. Every other byte must agree, including unaffected fields of a changed row. Verified by VER-005.
- **AC-007** — Every recorded case of the bound set, solved by the solve entry through case solving as this piece leaves it, passes DEL-02-01's comparison with no release named. Verified by VER-006.
- **AC-008** — Files in the new structure have history reaching `core/product_physics/src/operating_conditions.rs` and `core/product_physics/src/skew.rs` at `a47e75ffc9`. Verified by VER-007.
- **AC-009** — At introduction, DEL-03-01, DEL-03-11 and the DL-74 repair had to precede this work and DEL-03-02's measurement and removals had to follow it (REQ-010). At both introduction and the CLM-011 repair require the independent reviewer's own runs of VER-002, VER-005 and VER-006 on the respective reviewed head and their results in the pull request. At the repair also require VER-013 and the S6 checks. Both changes must preserve the expected values, PRD/CON-01 and PRD/CON-02 rules and stated criteria of agreement. The repair must also leave every reference file unchanged. Verified by VER-009.
- **AC-010** — The work contains none of the acts CLM-007 gives to other pieces of work or to the owner. Verified by VER-010.
- **AC-011** — Run alone without solving, IF-06's admission check gives no refusal for any request of the four kinds (the population of AC-001); and on a model with an inclined support in a model with a nonlinear support, and on one whose case uses a condition's pressure, each of which a solve refuses, it gives the refusal the solve gives where the solve makes it before forming a stiffness or in its load generation function. Verified by VER-011.
- **AC-013** — After the change, the input of each expectation of a refusal CLM-008 holds is not solved and is refused by that code, or by a refusal CLM-008 does not hold that the same input meets first and a later piece lifts, named; each expectation CLM-008 does not hold is listed for the owner with the clause that removes it and is not a ground for holding the pull request. Verified by VER-013.
  Keep all 319 original controls with their inputs, entries, modes and
  historical classifications. At the repair, only the sparse A-1 boundary
  trial in CLM-011 changes from a required refusal to a required solve.
  Preserve the other 318 complete replies under VER-013. Check each
  newly solved case independently. Invalid inputs and actual
  support-law faults must publish no result.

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
  `docs/PRD.md` states it (CLM-005). Both are applied by DEL-02-01's one
  comparison (DEL-02-01/REQ-008, DEL-02-01/REQ-014).
- Each product solve is through the solve entry (ontology), so that a
  change to which cases source recovery publishes is seen.
- The check forms the declared differences from the solved cases until
  DEL-04-01 forms them in the product (REQ-006).
- The checks are cheap (section 16, "yes"), and run on every change that
  bears on them.
- This piece changes numerical meaning in high-consequence parts (REQ-011):
  VER-001, VER-004 and VER-005 are the targeted regression checks its author
  adds, and the reviewer runs VER-002, VER-005 and VER-006 at the reviewed
  head as the decisive comparisons.

An authored `analysis_state` specifies the thermal state of each element
and the sources of the case loads. Refuse condition temperature or added
weight in that case and identify the conflicting source. Wind exposure
can still select members because it supplies neither of those inputs.
DEL-03-03 takes up the resolution of each case's own condition (REQ-001).

For a support-targeted imposed movement or rotation entered as a
primitive load, changing the last bit of a section property
can put two consecutive dense iterations on opposite sides of zero.
Keep the exact route's section. If the same boundary recurs with a
released contact, use one correction from the existing dense factor
within the ordinary residual and iteration limits. This applies only
to independent one-way supports or lifting rests with a nonzero
prescribed or ground motion. A motion in `analysis_state` alone,
gaps, friction and shared directions keep their own iteration.
Require neighbouring loads on both sides
to retain their distinct responses. No tolerance or branch is inferred
from the case name.

A first product solve may select a different weak contact state from
historical replay only where the base product refused the input and
the reference permits both whole state combinations. Compare historical
replay with historical replay byte for byte, name both choices and
check the product independently against the original alternatives.
Keep every existing product solve under VER-005. The separate B1
correction in CLM-011 requires the owner’s decision even though the
reference admits both states. No result is released at measurement or
removal.

Keep separately the 26 undeclared inputs the value entry refused but
the typed entry could read. At the base, the product typed entry
solves 21 of them. Preserve their replies in both modes. Compare the
three newly admitted inclined supports with their independent answers
at the product typed entry in both modes. The two other inputs still
refuse. Preserve historical replay separately (VER-002, VER-005).

- **VER-001** — Executable check (observes each request of the four kinds, as DEL-02-02's translated model, solved by the solve entry on the exact route as this piece leaves case solving; the population is read per package and kind from `ReferenceClassification.csv` and from DEL-03-11's named list, not from what solves): it fails naming any request with a case not solved, any departure from DEL-03-11's reconciled list by identity or per-package and per-kind count, or any unexplained difference from the original trial; run at the base commit, it fails on every one of them.
- **VER-002** — Comparison with a named reference (each carried package's expected values, and each new package's present at the base commit, by PRD/CON-02's rule, its clauses on support states and on loads given as a range included, or by the reference's own criterion where PRD/CON-02 keeps it, the clause named for each such value, through each package's entry point solved by the solve entry, by DEL-02-01's comparison): the list of packages solvable at the base commit is fixed by running there before the change; after it, every one of those, every package of the four kinds, including the original nine, and each entry of the seven packages without recorded solves is run or tried, a value met at the base and missed after fails, a value missed at the base and missed by more after fails, an inherited miss is reported by name with both values and judged under §15 (CLM-010), a value of a request of the four kinds missed after is reported by name as unmet, a package solvable before and not after fails, a request of the four kinds listed as not yet solvable fails, each request of the four kinds is reported with the number of expected values compared for it and each with none is named, and any other listing gives the refusal by name with the piece of work that first makes it runnable; it is shown to fail on one perturbed expected value of each package of the four kinds, including the original nine; the author runs it, and the reviewer runs it again at the reviewed head. Exercise direct entries independently. Revisit all 201 `numerical_robustness` fixtures, including directional spring deferrals, and separately account for the additional 12 RF-LARGE generated inputs, distinct from the 12 plus 6 parity runs. Check newly solvable cases against their applicable values and name remaining deferrals with the first piece to measure them. Preserve the first correction assignments of DEL-03-01 VER-005. DEL-03-02 addresses the eleven RF-RANGE inputs and DEL-03-15 the four large systems and bend. Fix the available cases and operands of all seven packages at the base, including the `exact_difference_basis` pairs already runnable at DEL-03-01. Compare the operands again at the head. Detect a lost operand even when another input still solves. Distinguish differences computed in the check from product combinations at DEL-04-01.
- **VER-003** — Comparison with a named reference (`rt_g5_s2_conditions`' mechanics values, by PRD/CON-02's rule through DEL-02-01's comparison, solved by the solve entry), and judgment by the independent reviewer: for each of the temperature, added-weight and wind-exposure uses, its mechanics model with a pressure contract and that use alone solves on the exact route and meets the value; the reviewer reads DEL-02-02's credited references (DEL-02-02/OUT-006) for each use's case and names any use whose case is not credited with that effect. Executable check (observes preview and actual resolution). Replay DEL-10-09’s preserved browser inputs, add each newly admitted use and include unchanged hydrostatic and still-invalid controls. Compare case identities, resolution, generated temperatures and weights, wind exposure and diagnostics to admission and the solve’s actual condition plan (`operating_conditions.rs:399–405,476–488,513–524`). Translate records where necessary without changing their meaning. Give each changed input, original and new answers and governing requirement (PRD/REQ-012 for condition uses). Unaffected answers must match the captures. Successful resolution alone cannot establish a solve. An obsolete exact-route veto, an altered unrelated field or a preview disagreeing with actual resolution fails.
- **VER-004** — Comparison with a named reference (`op1b_difference_basis`' V-1 and V-2, by PRD/CON-02's rule, the largest taken within each difference, the cases solved by the solve entry, by DEL-02-01's comparison): for each request of kind (d) on DEL-03-11's reconciled list, the check forms the declared difference from the solved cases the request names as minuend and subtrahend, reading them from the case results and not from any combination the product gives; it compares V-1's and V-2's formed values with the expected values, fails naming a request whose difference cannot be formed, lists every other by name, and is shown to fail when it forms subtrahend minus minuend.
- **VER-005** — Executable check across introduction of the four kinds. Fix the list of solved exact-route models and the results at the base commit. Compare the same models solved by the same entry after the change. Fail by name on a difference of one byte, a lost solve or a missing model. In a test build replay the original undeclared requests through DEL-03-11’s entry. Compare results and states to the base and trace each applicable held operand through `held_status::held_solve` and the standing calculation. Bypassing either fails even if product bytes agree.

  For the later repair, run the complete population afresh on the
  exact base and repair revisions. Establish the side of the repair
  from the reviewed history, never from an answer. Require byte equality
  between runs on the same side. Do not recapture a baseline or add
  earlier replies to the repository. Match every original caller,
  input, entry and mode. Apply each of the five pairs of input digests
  in CLM-011, in order `9ef75b4d/2f7b00dc`, `e768b8bb/dd1c758f`,
  `465ed73c/fca85e73`, `bd455dfe/c7130feb` and `7a6ed678/9557bd5a`,
  by the full digests there. In each mode on each side require identical
  bytes from the original caller and translated value entry, empty
  admission findings and exactly the typed reply inside the value reply.
  Keep the original D-4 comparison on its original revisions.

  For every comparison reject a wrong sign, a missing or extra row, an
  unjustified quality change or any unexplained difference. Compare
  serialized bytes throughout, including key and row order, number
  spelling and zero signs. Parsed equality cannot establish this.
  Derive each necessary difference independently. Every unaffected
  byte must agree, including fields within changed rows and the rest
  of the reply outside the results. Check the request, model, admission,
  producer, status and professional boundary. Require unchanged
  `accuracy_evidence` of `not_claimed` on solved cases.

  * For both `b1_translated` inputs derive the holding reaction and
    free displacement from the entered loads, geometry, support
    movements and formed section without using the solver's answers.
    Check the unrounded opening and its error bound. Require lift-off
    in `load:BOUNDARY`. Only the consequences of that release at
    `support:LIFT` may change. Preserve the complete `load:ACTIVE`
    and `load:LIFTED` replies where present and every other B1 input,
    including untranslated, spring and rotational cases.
  * Verify one earlier pass and two corrected passes, convergence and
    zero final residual count. Derive the four inserted maximum changes
    in order, for translation, rotation, force reaction and moment
    reaction. From the final equilibrium vector check the free force,
    moment and work residuals and the governing degree of freedom for
    work in `metadata.basis`. Check the state code, displacement,
    reaction and relative displacement and all four `final_state`
    changes in the support rows' `metadata.basis`. The absolute
    displacement rounds to the seat and the displayed relative
    displacement to zero. Verify both metadata
    changes even where those numbers are unchanged.
  * Check signed actions at both ends and each station, anchor and
    support reactions, motions, stresses, bounds and maxima. Account
    for small end-j moment and stress residuals by recovery in the same
    mode and comparison with the corresponding released control.
    Derive the sign and exact spelling of each zero separately from
    the signed cuts, stress transformations and publication rules.
    Test that changing any one of these signs or using another spelling
    of an equal number fails. No count of changed values, list of
    fields or tolerance alone justifies a difference.
  * Verify `contract_evidence.exact_cases` for the boundary pipe's
    `pipe_stress_extrema`, including `value_lower_pa`, `value_upper_pa`,
    `global_upper_bound_pa` and `certified_gap_pa`. Keep all other
    contract evidence unchanged. Check the governing elastic maximum
    against `summary.max_open_formula_stress_nominal_section.value`.
    Verify the tie rule keeps the boundary result reference even
    alongside `load:LIFTED`. Preserve its location and unit, the
    maximum displacement and all other summary fields.
  * Check `numerical_quality` for the boundary case's `solve_quality`
    and the overall `status`. Require the move from `sensitive` to
    `checks_passed` only on the evidence in CLM-011. Verify the loop
    and state messages and the numerical integrity diagnostic, including
    its change from `NUMERICAL_INTEGRITY_SENSITIVE` to
    `NUMERICAL_INTEGRITY_CHECKS_PASSED`, warning to information, and
    exact message. Preserve all other diagnostics. Check adjacent forces
    and retain sensitivity whenever the sign cannot be established.
  * For A-1 and S6 reproduce both earlier sparse refusals, their full
    blocking reasons and places and absence of results. Require
    convergence with no residual support changes on the repair. Check
    every case's complete state combination, prescribed movements,
    reactions, displacements, rotations, member actions and stresses
    independently. Verify every iteration difference, free force,
    moment and work residual, governing degree of freedom, stress
    extremum and bound, diagnostic, summary field and professional
    boundary. Check `checks_passed` in each case and overall against
    the quality evidence. Verify the full contract evidence, including
    the sparse mode and recovery method in S6's `load_reference_states`.
    Exercise the support-law check on published S6 results, including
    both boundary cases. Damage each boundary reaction in each mode
    and require the named support-law refusal without rows. Preserve
    both dense replies and both replies to the separate rotational
    A-1 input byte for byte.
  * For D1 require the positive tip moment of 2⁻⁴⁵ N·m, the reactions
    and motions from equilibrium and compatibility. Exercise loads on
    either side of contact and a constructed exact tie. On a continuing
    cycle require the unchanged iteration limit, the identified support,
    `NONLINEAR_SUPPORT_NONCONVERGENCE` then `SOLVER_SYSTEM_BLOCKED`,
    and no result.

  The author and independent reviewer each run VER-002, VER-005,
  VER-006 and VER-013, including S6, on the repair itself. Apply
  VER-009 to its diff and record the runs in the pull request. Original
  measurements and comparisons for later removals remain separate.
- **VER-006** — Comparison with a named reference (DEL-02-01's recorded results for the bound set, by DEL-02-01's comparison): every recorded case solved by the solve entry through case solving as this piece leaves it passes, with no release; the author runs it, and the reviewer runs it again at the reviewed head.
- **VER-007** — Executable check. Trace the files through all merge parents back to `a47e75ffc9`. The whole of `core/product_physics/src/operating_conditions.rs` moved first to MOD-07 and then to MOD-02. The records stayed in MOD-02. Trace the solver statements for judgement, lowering and preview through their extraction back into MOD-07 with `git blame -C`, since following the records alone misses a replacement of the solver. Follow MOD-07’s `skew.rs` to `core/product_physics/src/skew.rs` and MOD-03’s inclined restraint gate to `core/solver/frame_kernel/src/restraint_basis.rs`. Show that a copy without history fails even when the records retain both moves. P-09c remains outside this check.
- **VER-008** — Judgment by the independent reviewer (reads VER-001's per-package counts against `ReferenceClassification.csv` and DEL-03-11's named list, each request VER-001 lists that the classification does not count or the reverse, each refusal control of the four kinds, with its outcome, against CLM-008, each package VER-002 lists as not yet runnable, against the piece of work the decomposition gives that capability, each request of the four kinds VER-002 names as having no expected value of its own, against its package's tests at `a47e75ffc9`, and each condition-preview answer DEL-10-09's comparison names as changed): names any request left out of the population, any difference not traced to a request, and any listing the decomposition does not support.
- **VER-009** — The independent reviewer checks the original order in main's history under REQ-010 and CLM-011. On both the introduction and the subsequent repair, inspect the respective diff for any change to an expected value, CON-01 or CON-02 rule or stated criterion of agreement. Check the repair diff also for any changed reference file. Run VER-002, VER-005 and VER-006 at the reviewed head under REQ-011 and record the results in the pull request. On the repair also run VER-013, including its separate S6 check. Name each unmet condition of AC-009.
- **VER-010** — Judgment by the independent reviewer (reads the pull request's diff against CLM-007 and names any act that belongs to another piece of work or to the owner).
- **VER-011** — Executable check (observes IF-06's admission check run alone, against a solve of the same model): for every request of AC-001's population, the check alone gives no refusal while the solve admits it; for the two models a solve still refuses, it compares the refusal the check alone gives with the solve's, by code and by the case and item named, at the stages IF-06 names; it is shown to fail on a branch that leaves one of the four kinds' refusals in the check alone, and on one that lifts the inclined-support refusal from the check alone for a model with a nonlinear support.
- **VER-013** — Executable check (observes, solved by the solve entry at the base commit and after the change, each case the package names as the input of an expectation of a refusal in `skew_restraints`' `negatives` and `rt_g5_s2_conditions`' `refused_*` rows, and reports for each whether it is solved and the code it is refused by): for each expectation CLM-008 holds, it fails on an input that solves or is refused by any other code than its own or a named earlier refusal CLM-008 does not hold; it lists each expectation CLM-008 does not hold with its clause and outcome at both commits; an expectation for which the package names no case is reported as having none; it is shown to fail on a branch that admits a zero direction and on one that solves `K2_parallel` by splitting its load between the two stops.
  Separately exercise the 319 captured controls in CLM-008. Reconcile the
  original callers and blocking reasons, including failures before parsing.
  Check each newly solved reply in its original mode and repeat the
  comparison on the translated study. Reject a missing case, an unmatched
  mode or a comparison confined to a prescribed value. Repeat the 116
  support-law injections. Require the named blocking finding and no
  publication. Challenge the checks with changed reactions, displacements,
  states and friction normals. At the CLM-011 repair compare the fourth
  A-1 trial under VER-005. For the other 318 controls require identical
  assignments, callers, entries, modes, inputs, blocking codes and
  places and the entire serialized replies byte for byte. Include
  every refusal even where the input never reached the solve.
  Run the S6 support-law and reply checks in VER-005 separately from
  the 319.

## Governing Values and Decisions — Axiology

- **AX-001** — Prefer one route with fewer refusals, admitting each kind through the existing exact solver. At introduction every existing exact-route result must stay identical. At the subsequent repair only independently verified consequences of the owner's two `b1_translated` decisions in CLM-011 may change an existing solve. Neither change may lose a recorded value or support state under PRD/CON-01 or alter an expected value or agreement criterion to pass.
- **AX-002** — Better is a population read from the registers before the change, so that a request the change breaks shows by name. That may never be gained by listing a request of the four kinds as not yet solvable.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-001, OBJ-008 | REQ-001, REQ-003, REQ-004, CLM-003, CLM-004 | AC-001 | VER-001, VER-008 | The population is DEL-03-11's full input list by package and kind, reconciled with the historical trial before this piece starts, so an implementation that admits only some kinds, or only the inclined supports of one package, fails by name, and a runner that drops a refused request shows a short count. Run at the base commit the check fails on every request, which shows it can fail. A request counted differently is judged by the reviewer, not absorbed. |
| OUT-001 | OBJ-001 | REQ-002, CLM-003, CLM-004, CLM-006 | AC-002 | VER-002, VER-003 | Each use's reference case is credited by DEL-02-02 with showing its use as PRD/CON-02 requires of a reference, established from the reference without running the product, so a resolution that admits a use and applies nothing, or applies part of it, misses that case's value under the rule and fails; one that resolves a use wrongly misses it too. Each use is a model of its own, so one use cannot stand in for another. A reference case not credited with its use is named by the reviewer and the use is not passed. The hydrostatic test case's exact-route contents are held by identical results (VER-005). The mechanics values' README says "Their author also implemented the product change and had read the product code, so a separate refutation must precede any reliance on them"; section 11 says only that no carried value comes from product code "as far as a search of every generator shows", and no piece of work is given that refutation. A stale preview, an unexplained change from the capture or mismatch against the resolved case fails. |
| OUT-002 | OBJ-001, OBJ-008 | REQ-005, CLM-006 | AC-003 | VER-002, VER-008 | All packages of the four kinds come from DEL-03-11's reconciled list; a request of the four kinds listed as not yet solvable fails, so the check cannot pass by postponing. A package whose values come only through another path (for example `hanger_sizing`'s sizing values, run through DEL-03-10's sizing path) is listed with that piece and the refusal by name, and the reviewer confirms it. A request with no expected value of its own (for example a test variant of a committed request) would pass over an empty set; it is now counted and named, and the reviewer confirms each against its package's tests, so an imposed-motion implementation wrong only on such variants is shown as unchecked rather than passed. An imposed displacement at a support, among them `w16_nonlinear_motion`'s prescribed DOFs, is held to its reference's criterion, not the rule (PRD/CON-02); the rows `w16_nonlinear_motion` and `kd5_nonlinear` judged by the machinery's own bound, and their stated tolerances, are judged by the rule instead, so a value inside a looser stated tolerance but outside the rule fails (DEL-02-01/AC-018). Agreement under PRD/CON-02's rule does not show that nothing changed (R-1). |
| OUT-002 | OBJ-001, OBJ-008 | REQ-005, CLM-005, CLM-006 | AC-004 | VER-002, VER-008 | The list is fixed by running at the base commit, so a package the change breaks cannot be listed as not yet solvable after it. Every applicable value is held, not only those met at the base: a value this change breaks, or a miss it makes larger, fails; an inherited miss is reported with both values. A changed unlisted miss fails even if smaller. Omitting the value fails as a missing result. Trying the seven packages at both commits distinguishes previously available operands from new ones. Losing an operand fails even if the package still runs. The reviewer checks every remaining refusal. The test difference gives no evidence of product subtraction. New packages that arrive after this piece are not a condition of it. |
| OUT-002 | OBJ-001 | REQ-006, CLM-006 | AC-005 | VER-004 | The reconciled list fixes kind (d) before this change. Omitting any input fails even if the total matches the historical trial. V-1's and V-2's values were produced without product code; a check that forms the difference the wrong way round, or from the wrong cases, fails V-1's closing twin, whose difference is not zero. Whether the product itself also gives the combination is not settled (ontology); the check forms its own from the case results either way. The other differences have no carried value and are only listed (ontology, not settled), so a wrong one among them is not detected. |
| OUT-002 | OBJ-008 | REQ-007, REQ-002, CLM-001, CLM-011 | AC-006 | VER-005 | During introduction of the four kinds, compare every exact-route solve from the base commit. Losing a solve, omitting a model or changing one byte fails by name. A hydrostatic test case's selection of contents, which the exact route already took, is held here (REQ-002). Both runs use the solve entry, the one source recovery is reached through, so a change that moves a case into or out of source recovery (for example by touching the eligibility that turns on a model's basis and combinations) changes that case's bytes and fails; through the typed entry it would not be seen. Replay must independently reach the old held solve through measurement. At the CLM-011 repair, require both `b1_translated` corrections in both modes and both new sparse solves. Verify each consequence of `support:LIFT` releasing in `load:BOUNDARY` separately. Fail any other byte change anywhere in either reply or any other difference. |
| OUT-002 | OBJ-008 | REQ-008, CLM-005 | AC-007 | VER-006 | The reference is the earlier version's recorded results, output of product code, so it shows consistency with the earlier version, not correctness. No release is named, so any changed recorded value or support state fails. The later solve uses the entry the record was made through, so a case whose publication by source recovery the change alters is compared as recorded; the typed entry would compare it against a publication it never makes. A case below PRD/CON-01's condition limit is held to all but the last clause, as the PRD states. None of the four kinds is in the bound set. |
| OUT-001 | OBJ-001 | REQ-009, CLM-003 | AC-008 | VER-007 | A rewrite or copy of `operating_conditions.rs` or `skew.rs` without history fails; either piece of work having moved them passes. The resolution (P-09c) is written again and is not examined for history. |
| OUT-001 | OBJ-008 | REQ-010, REQ-011, CLM-002, CLM-011 | AC-009 | VER-009 | Verify REQ-010's order at introduction. On each pair check the diff for changed expectations, rules and criteria and verify the reviewer's own VER-002, VER-005 and VER-006 runs. The later repair must also preserve reference files and pass VER-013 and the S6 checks. Retain the original comparisons. |
| OUT-001 | OBJ-001, OBJ-008 | REQ-013, CLM-001 | AC-011 | VER-011 | The check alone is compared with a solve of the same model, so a change that lifts a refusal from the solve and leaves it in the check alone, which the audit would then show as preventing a solve the product makes, fails; one that strips every refusal from the check alone fails on the two models a solve still refuses. Which stages the earlier check alone covered is IF-06's statement; the stages a solve refuses later are DEL-03-14's, and where a kept refusal is made only at those later stages the comparison does not reach it until DEL-03-14. |
| OUT-001 | OBJ-001 | REQ-015, CLM-008, CLM-011 | AC-013 | VER-013 | The held refusals come from the package's own `negatives` and rows, classified in CLM-008 from the PRD, so a change that lifts a refusal the PRD keeps (a zero or invalid direction, a support on a node with no element, a lone rotational restraint along an inclined axis, two rigid restraints along one line at one node, a temperature below zero kelvin) fails by its code; a correct change that lifts the inclined-direction refusal on the exact route passes, since that expectation is not held, and so does one under which `K2_parallel` is still refused first by the stops-per-node code, which DEL-03-04 lifts later. The expectations not held, the force-scaled one among them by Agent 0's decision, are reported at both commits with their outcome, so a change to them is seen; DEL-03-04 lifts the direction range and scaled-force refusals and DEL-03-03 lifts the temperature range refusal. Lifting a refusal that is DEL-03-04's is also checked at the boundary (VER-010). The captured controls distinguish a valid input from a damaged result and test both independently. Preserve 318 complete replies and callers, compare the changed sparse A-1 trial under VER-005 and check S6 separately. |
| OUT-001 | OBJ-001 | REQ-012, CLM-007 | AC-010 | VER-010 | The owners come from sections 13 and 15, `Deliverables.csv` and the account; the reviewer's reading establishes the boundary; no test does. A diff that rewrites how combinations are formed, admits inclined nonlinear supports, or admits a case's own pressure or contents, fails review. |
