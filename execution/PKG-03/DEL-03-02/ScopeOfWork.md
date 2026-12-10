---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-03-02
package_id: PKG-03
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-196]
package_objective_refs: [OBJ-008]
---

# Certifying machinery out, first part

## Purpose and Objective Traceability

"Numerics are shown to engineering practice, and no further. Agreement with
independent references and worked calculations is the standard, and CON-02
states it as a rule. Machinery that
certifies results beyond that is not built. What the earlier version had of it
is taken out of the kept solver. Because some of it supplied values the earlier
version gave, every recorded case that CON-01 covers is held to CON-01's test
before and after it goes." (`docs/PRD.md` §6, PRD/CON-03.) The certifying
machinery is among what is not carried (PRD/CON-10).

The certifying machinery comes out in two pieces of work and five steps, each
held to PRD/CON-01 case by case (decomposition section 11; DL-13). This piece
makes the first two steps: "(a) parts that change no value; (b) source
recovery" (section 11, "Where a kept part shares a place with something not
carried"). DEL-03-12 makes the other three. The engineer gains a kept solver
whose published values come from its ordinary calculation, with nothing moved
that PRD/CON-01 holds and every carried model still meeting its expected
values.

The piece of work is DEL-03-02 in PKG-03, "Piping mechanics", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 11, 15, 16 and 19). It is in phase 3,
"second path", and of size M (`ContextBudgetQA.csv`). Its description in
`Deliverables.csv`: "The certifying parts that change no published value, and
the source recovery that rewrites selected cases, are out of the kept solver;
every recorded case passes CON-01's test before and after each removal; each
carried model outside CON-01 that the exact route can then solve is held to its
expected values, and each it cannot yet solve is named with the first piece of
work that can."

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-196 | "What the earlier version had of certifying machinery is taken out of the kept solver, and every recorded case that CON-01 covers is held to CON-01's test before and after it goes." This piece takes out steps (a) and (b); DEL-03-12, which shares the item, takes out the rest. | OBJ-008 | PRD/CON-03 |

OBJ-008: "The kept solver's results agree with its recorded results under
CON-01's test: after the rebuild, after the certifying machinery is taken out,
and after every change to it." Its check is "CON-01's comparison on every
recorded case (the bound set, G1 to G3, section 11)" (section 16, "Each
objective").

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3, section 11), with this
piece's own:

- The **certifying machinery**, for this piece, is what account row X-02 of
  `EarlierVersionAccount.csv` names, "Certifying publication, combination
  certificate, source recovery and receipts, formation guard", at
  `core/product_physics/src/` `certified_publication.rs`,
  `combination_certificate.rs`, `source_recovery*`, `source_receipt*`,
  `formation_guard.rs` and `membrane_publication_range.rs` at `a47e75ffc9`,
  "left", "Each removal replaced by the ordinary value the code already
  computes; topology's use of formation_guard::Bodies moves first", done by
  "DEL-03-02; DEL-03-12". DEL-03-01 moves these files into case solving (MOD-07)
  with the mechanics adapter. X-02 is the only row of the account that names
  this piece.
- **Step (a)** takes out the "parts that change no value"; **step (b)** takes
  out "source recovery", "the source recovery that rewrites selected cases"
  (section 11; `Deliverables.csv`). **Steps (c) to (e)** are DEL-03-12's: "(c)
  the formation check with certified publication and maxima; (d) confirmation
  and the exact gap check; (e) the refusal gates" (section 11).
- A **published value** is what a solve gives a person to read: each number of
  a result row, of a case or of a combination, the end state of each support
  that can change state, and each case's outcome. The text of a diagnostic and
  the contract evidence are not values.
- The **bound set**, a **recorded case**, its **record**, the **list** of
  captured requests with nothing recorded, the **comparison** that applies
  PRD/CON-01's test, a **release** and the **translator** are as DEL-02-01
  defines them (`DEL-02-01/OUT-002`, `DEL-02-01/OUT-003`, `DEL-02-01/OUT-005`).
  The bound set is G1 to G3, 1,828 requests (2,139 cases) (section 11, "The
  bound set").
- A **carried model outside PRD/CON-01** is a request on DEL-02-01's list as
  held to its expected values only: G4, 86 requests (91 cases), and those that
  declare none, 1,171 (1,440); 1,257 (1,531) in all (section 11; section 19,
  R-1).
- The **never-solved packages** are the seven section 11 names:
  `annular_bend_elasticity`, `exact_difference_basis`,
  `exact_difference_basis_completed`, `friction_lift_off_normal`, `kd5_gap`,
  `rt_a3_friction_pressure`, `snubber_static`. The **direct-kernel benchmarks**
  are the five it names: `t4_i6`, `t4_i9`, `mechanics`, `nonlinear`,
  `numerical_robustness`.
- The **expected values** are those of the carried reference packages and
  benchmark models (DEL-02-02) and of any new reference set (DEL-02-03,
  DEL-02-04) present at this piece's base commit, each with **its entry point**,
  as `DEL-02-02` defines it: a solved package's model translated from its
  captured request, solved; a never-solved package's or direct-kernel
  benchmark's own inputs, run against the moved parts. The **package runner**
  is DEL-02-02's (`DEL-02-02/OUT-003`). Whether a value is independent is as
  DEL-02-03 and DEL-02-04 state it (`DEL-02-04/CLM-002`).
- **Agreement with an expected value** is PRD/CON-02's rule, as `docs/PRD.md`
  states it, for every expected value a reference gives for a solved result,
  carried or new, in place of any tolerance the reference states and of any
  criterion that rests on machinery PRD/CON-03 excludes; it includes the
  rule's clauses on the case solving, on a result being given for every
  expected value a requirement asks for, on the final states of the supports
  that can change state, and on a load the reference gives as a range. Three
  things keep the criterion their reference states, as PRD/CON-02 says: a
  quantity formed without a solve (and the forming of a combination from
  given results), which takes the rule where the reference states none; where
  along a member a stress is greatest; and a value of a reference that, as
  carried, says it asserts no accuracy, which is excepted from the rule.
- The **runner's solve** is the command-line runner's `solve` verb (P-19a),
  moved by DEL-03-01 to `product/runner/`, outside the product
  (`execution/PRODUCT_STRUCTURE.md` §13, Locations), through which DEL-02-01
  records the earlier version's results. The runner "calls the earlier
  version's value entry as its product's own solve does" (`Deliverables.csv`,
  DEL-02-01), the captured entry through which source recovery is reached
  (CLM-004).
- The **list of requests the two entries solve differently** is DEL-02-01's:
  each bound request "is also solved through the typed entry its tests may
  use, and every request where the two entries differ is listed by name, with
  how they differ: values, rows, or whether the case solves"
  (`Deliverables.csv`, DEL-02-01).
- The **admission check** is case solving's check, published in IF-06, that
  run alone, without solving, gives the refusals a solve of the model would
  make (section 14, IF-06; section 15).
- The **base commit** is the commit this piece's change starts from, with
  DEL-03-13 landed (CLM-002).

Outputs:

- **OUT-001** — Step (a): the parts of the certifying machinery that change no published value, with their tests, taken out of case solving (MOD-07) at `product/crates/case-solving/` and of the solver kernel (MOD-03) at `product/crates/solver-kernel/` (`execution/PRODUCT_STRUCTURE.md` §13, Locations; planned). Serves SOW-196.
- **OUT-002** — Step (b): source recovery and its receipts (`source_recovery*`, `source_receipt*`), with their tests, taken out of case solving (MOD-07), so that every case is published from the ordinary calculation. Serves SOW-196.
- **OUT-003** — The per-case comparison of each step (`Deliverables.csv`, anticipated artifacts "removals; per-case comparison"): PRD/CON-01's comparison on every recorded case before and after each step, the expected values of every carried and new reference set solvable at the base commit before and after each step, and the list of what is not yet solvable with the piece of work that first makes it solvable, recorded in the pull request of each step. Serves SOW-196.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation; `execution/PRODUCT_STRUCTURE.md` §15): "MOD-03 removes; MOD-07 removes". MOD-03 (solver kernel) and MOD-07 (case solving) are stewarded by PKG-03 and are high consequence (section 13). This piece defines no published entry (section 14) and removes no departure from the order (section 13, D-1 to D-9). It changes what IF-03 (forming and solving the assembled system; support laws) and IF-06 (solve a case) give, and both must hold: IF-03, "Every change holds CON-01's test on every recorded value and support state, except an individual result a requirement changes, named with its case and requirement"; IF-06, "One of three outcomes per case; a failed case withholds nothing; the admission check run alone gives every refusal a solve makes before forming a stiffness and in its load generation function, and refuses nothing a solve admits; from DEL-03-14 on, it gives exactly the refusals a solve would give ...; held to CON-01" (section 14). DEL-03-14 comes after this piece in MOD-07's order, so at this piece the first form holds. Section 15's "What CON-01 releases" names no result of this piece, so nothing is released: every recorded value and support state stays held, and "only the owner releases one" (section 11, step (b)). It changes numerical meaning, one of the kinds `AGENTS.md` ("Verification") singles out (praxeology).
- **CLM-002** — Where it stands in each order, and when it may start (section 15). MOD-03 order: DEL-03-01 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-08 > DEL-03-04 > DEL-03-05 > DEL-03-06. MOD-07 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-07 > DEL-03-08 > DEL-04-01 > DEL-03-04 > DEL-03-05 > DEL-03-06 > DEL-03-14 > DEL-05-05. In both, DEL-03-13 is the piece before this one and DEL-03-12 the piece after; each order is of changes to one part, "one at a time, each held to CON-01 before the next starts" (MOD-07's treatment). The earlier version's results are recorded (DEL-02-01) and the reference packages moved (DEL-02-02) before any piece of work that changes solver code (DL-14). DEL-03-11 and DEL-03-13 "come before any certifying machinery is removed" (section 11), so every removal step is checked against the expected values of the models they make solvable when it is made (section 19, R-1, "When each is first checked"). Before step (b), DEL-02-01's list of requests the two entries solve differently must exist and be read (section 11, step (b); section 16, DEL-03-02). The second path waits on this piece (section 16, "What follows it", item 1). The sources say no more about when the work may start.
- **CLM-003** — How the machinery is split between this piece and DEL-03-12. The account gives X-02 to both pieces (`DoneBy` "DEL-03-02; DEL-03-12"); section 11's steps split it. Source recovery and its receipts (`source_recovery*`, `source_receipt*`) are step (b). The certified publication (`certified_publication.rs`) is step (c), DEL-03-12's ("the formation check with certified publication and maxima"; DEL-03-12's description in `Deliverables.csv`, "The formation check, the certified publication and maxima ... are out"). The other rows of the certifying machinery are DEL-03-12's alone: P-01b, the kernel's certifying checks; P-04d, confirmation and the exact gap check; X-01, the load pushes in `certified_loads.rs`; and the parts of P-01a and P-02a that carry bounds (`EarlierVersionAccount.csv`). Where X-02's `combination_certificate.rs`, `formation_guard.rs` and `membrane_publication_range.rs` fall is not settled by the sources (below).
- **CLM-004** — What the earlier version's code holds, read at `a47e75ffc9` and run where reading did not settle it (file and line at that commit):
  - `membrane_publication_range.rs` is compiled only in test builds (`core/product_physics/src/lib.rs:172-173`, under `#[cfg(test)]`); its own header says "no public solve is run". `combination_certificate::publish` (`combination_certificate.rs:412-624`, called at `lib.rs:3488`) writes the combination certificate into the contract evidence and adds diagnostics (`combination_certificate.rs:620-623`); it writes no result row.
  - By its eligibility predicate, source recovery is offered to a case only on the solver's captured entry. The value entry `run_linear_static_preview_value_with_mode` (`lib.rs:2796`), which the runner's solve calls, parses the request through `source_receipt::CapturedInvocation::parse` (`lib.rs:2804`) and passes the capture on; the typed entry `run_linear_static_preview_with_mode` (`lib.rs:2786`) passes none. A case is eligible only with a capture, on the exact route, with no nonlinear supports, no combinations, no inclined basis and no moved spring base (`lib.rs:1627-1629`, called at `lib.rs:4991-4996`); it is attempted only when its ordinary report is Sensitive, its ordinary attempt errs, or the formation guard's load-row finding fires (`lib.rs:1649-1655`, `lib.rs:4975-4978`), and only for a system of at most 256 degrees of freedom (`source_recovery.rs:32`; `lib.rs:5006`). On `fixtures/product_preview/pressure_source/load_reference_source/n05.request.json` in sparse mode, solved by a small program built against `core/product_physics` at that commit, the value entry publishes `pressure-source-1` with 132 result rows and a `SOURCE_BLOCK_RECOVERY_SELECTED` diagnostic, and the typed entry publishes `pressure-3` with 145 rows (as `DEL-02-01`'s scope also reports). On the 49 committed carried requests in the current format run the same way (the 38 of `core/runner/headless/tests/t4_u5b_requests/` and the 11 of `validation/references/rt_a3_s6/requests/`), both entries publish `pressure-3`. The earlier version's own census test of `t3_r1`'s cases (`source_recovery/j7_rf_census.rs:1-30`, inputs `fixtures/results/j7_rf_census_inputs.json`), run at that commit, passes, and pins exactly two cases, `RF-SKEW-T-PIN-OFF-345-r1e-08` and `RF-SKEW-T-PIN-OFF-345-r1e-12`, as published by source recovery (`pressure-source-1`) in both solver modes (`fixtures/results/j7_rf_census_expected.json`). Section 11 counts `t3_r1`'s census inputs among G1's committed generated fixtures, in the bound set; `ReferenceClassification.csv` gives `t3_r1` 124 requests in G1.
  - The formation guard bears on source recovery: its load-row finding sends a case to source recovery and declines a selected response (`lib.rs:1634-1655`); otherwise it amends the case's integrity diagnostic (`formation_guard.rs:578-599`). Topology's model checks build their bodies with `formation_guard::Bodies` (`topology.rs:13`, `:76`).
  - Removing the receipts touches every request on the value entry: its request parse is `source_receipt::CapturedInvocation::parse` (`lib.rs:2804`), and a selected source that cannot finalize turns the whole solve into the refusal `SOURCE_BLOCKS_FINALIZATION_FAILED` (`lib.rs:2810-2812`). Hanger sizing's request parse (P-18b, `source_admission.rs`, which hanger sizing calls at `core/analysis/hanger_sizing/src/derived.rs:11`) calls the same parse (`source_admission.rs:181`). That parse refuses, before any solve, a request holding an integral number beyond the range its checked JSON takes (`source_receipt.rs:107`, in the parse at `:122`); the census test classes such refusals of `t3_r1`'s cases as "captured request (checked JSON, before solve)" (`source_recovery/j7_rf_census.rs:277-279`), and section 11 counts 29 requests of `t3_r1` "refused before any result ... for numbers beyond the range the request entry takes".
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's. Steps (c) to (e), the certified publication, the kernel's certifying checks (P-01b), confirmation and the exact gap check (P-04d), the load pushes (X-01), the bound records of P-01a and P-02a, a point load inside a span, and naming `t4_u5b` case AS-F-R as a finding are `DEL-03-12`'s (`Deliverables.csv`; account; section 11). The pressure-free route is `DEL-03-11`'s, and the exact-route admission of imposed support motion, operating conditions, inclined linear supports and a declared difference is `DEL-03-13`'s. The recorded results, the list, the list of requests the two entries solve differently, the translator and PRD/CON-01's comparison are `DEL-02-01`'s; completing the admission check so that it gives exactly the refusals a solve would give is `DEL-03-14`'s (section 14, IF-06; account, P-12); releasing a recorded value is the owner's (section 11, step (b)); the carried packages, their entry points and the package runner `DEL-02-02`'s; new expected values `DEL-02-03`'s and `DEL-02-04`'s. Making a package solvable, and its first run, is the piece's that first makes it solvable (section 16, DEL-02-02's row). The result records' modules that the account says go, among them the combination certificate's reader (P-35a), are `DEL-07-01`'s; the greatest stress along a bend, written again in place of the arc certificate (P-01c), is `DEL-03-08`'s; writing hanger sizing's request parse again without the receipts (P-18b) is `DEL-03-10`'s. Removing the earlier version's code where it stands is `DEL-01-06`'s, and running a change's tests in the change check `DEL-01-02`'s. A tolerance for PRD/CON-01's comparison is the owner's to decide (CLM-006).
- **CLM-006** — The two comparisons, and what they show. Agreement with an expected value is PRD/CON-02's rule as `docs/PRD.md` states it (ontology); "Adopting this rule changes no reference's files and no expected value" (PRD/CON-02). Agreement with the earlier version's recorded results is PRD/CON-01's test as `docs/PRD.md` states it; a tolerance for that comparison is the owner's to decide, on a proposal Agent 0 owes (section 19, "Tolerances"), and until the owner decides the test stays as the PRD has it. Where a value has both a record and an expected value, it is held to both. This scope copies no number from either and sets none. Agreement with the recorded results shows consistency with the earlier version, not correctness; the comparison with independent expected values stands beside PRD/CON-01's test and is not replaced by it (PRD/CON-01). `t4_u5b` case AS-F-R is named at step (c), DEL-03-12's (section 11; section 19, point 3); at this piece it is held to PRD/CON-02's rule like any other expected value.
- **CLM-007** — The risk the owner carries (section 19, R-1). For the 1,257 requests (1,531 cases) outside the bound set nothing is recorded, so a difference from the earlier version cannot be detected; a removal is checked on them against an independent reference, which "shows the result is right within that reference's tolerance, not that nothing changed". The risk is greatest for moderately ill-conditioned cases and a gap closing exactly at its clearance: `numerical_integrity`'s constructed ill-conditioned cases, `w16_nonlinear_motion`'s gaps and imposed motions and `kd5_nonlinear`'s nonlinear-support requests are held to expected values, and `t3_r1`'s scale cases are in the bound set. "Each of these pieces of work names, in its check, which of its models are outside CON-01."
- **CLM-008** — The risk to the recorded results from removing source recovery (section 19, "A risk to CON-01's recorded results"). "The earlier product's own solve passes some cases through retained-source recovery, which the rebuild removes (DEL-03-02); the other entry, which its tests sometimes use, does not. CON-01 can then fail in two ways: a recorded case no longer solves, which no condition estimate exempts, or a value moves beyond the allowance in a case that is not exempt." Of the committed documents in the current format, the two entries agree on every one in a carried package and differ on retained-source fixtures, none carried; a case a maintained test generates (`w16_exact_equivalent_static`'s seismic companion) also differs. "Whether any bound request differs, and how, is listed by the capture (DEL-02-01), and before source recovery is removed a bound request on that list is brought to you" (the owner). The step reads that list first, and "a bound request on it is brought to the owner before the step, because CON-01 binds its recorded values and only the owner releases one" (section 11, step (b); section 16, DEL-03-02). Until the owner releases a value, PRD/CON-01 binds it, and a case that fails is a finding, not a pass (CLM-001).

Not allocated by the decomposition:

- **TBD-001** — Taking out of the result records (MOD-04) the modules that serve only the source recovery this piece removes: `core/reporting/result_export/src/source_blocks.rs`, `physics_source.rs` and `load_reference_source.rs`, which by their own headers check the `pressure-source-1` composite and retained-source records, with their tests. X-02 names only the case-solving files; the account's row for the result records, P-35a (DEL-07-01), names the modules that go ("The reader verdicts, retained-precision, combination-certificate and pressure-free modules") and not these; section 15 gives this piece no landing in MOD-04. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: nothing of this scope's criteria; this piece leaves those modules in place.
- **TBD-002** — Changing the command-line runner (P-19a, `core/runner/headless/` at `a47e75ffc9`, moved by DEL-03-01 to `product/runner/`) where it binds or tests source recovery's output once source recovery is out: for example its test `tests/exact_admission_seam.rs:169-196`, which requires a selected case to publish `pressure-source-1`, and `tests/physics_source_connected.rs`. The runner is outside the product and belongs to no part (`execution/PRODUCT_STRUCTURE.md` §13, Locations); P-19a gives its changes to DEL-02-01 and DEL-03-01 and names what goes from it ("its bindings to verdicts and redaction go") without these; and section 15 gives this piece landings in MOD-03 and MOD-07 only. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-002, AC-002 and VER-003, so far as step (b) cannot pass the change check while the runner's tests require source recovery's output; VER-001 runs through the runner's solve and needs it to solve.
- **TBD-003** — The measurement PRD/CON-02's last paragraph requires before any of the machinery PRD/CON-03 excludes is taken out, and what the pieces that take machinery out compare as each part goes. PRD/CON-02: "Before any of the machinery CON-03 excludes is taken out, every carried reference the solver can then solve is measured against this rule with none of that machinery supplying a value the solver gives. Each reference's largest use of the rule is reported." What it brings to the owner first, with the cause, is stated there, and "The states before and after are compared as each part of the machinery is taken out, and a change is brought to the owner in the same way." This piece's step (a) is the first removal (section 11; section 15, both orders). The accepted decomposition does not yet say which piece makes that measurement, how it is made with none of the machinery supplying a value, what counts as a part of the machinery for the comparison of states, or what else the pieces that take machinery out compare as each part goes; a follow-up to the decomposition, which the owner approves, will. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, say so; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. This piece does not make the measurement. What waits on it here: REQ-014 so far as it rests on the measurement's maker and form and on what a part is; AC-015 and VER-016, which cannot be examined until it is settled and are not passed meanwhile; AC-016 and VER-017 so far as the parts they compare around are concerned; and step (a) itself, which PRD/CON-02 does not let start before the measurement.

Not settled by the sources, and stated here as such:

- Which step, and so which piece, takes out `combination_certificate.rs`,
  `formation_guard.rs` and `membrane_publication_range.rs`. The account gives
  X-02 to both pieces, and section 11's step descriptions name source
  recovery and the certified publication but none of these three. The first
  is compiled only for tests, and the second writes no result row (CLM-004);
  the formation guard sends cases to source recovery and amends a
  diagnostic (CLM-004). This scope holds either placement: a part taken out
  here as step (a) is shown to change no published value (REQ-001), and a
  part left is named in the pull request as left for DEL-03-12 (REQ-003). Whichever piece takes out `formation_guard.rs` moves topology's
  use of its bodies first (X-02).
- What this piece takes out of the solver kernel (MOD-03). Section 15 says
  "MOD-03 removes"; X-02, the only account row naming this piece, lists
  files of case solving only, and the kernel's certifying checks (P-01b,
  among them the exact boundary that source recovery calls) are DEL-03-12's
  alone. This scope requires nothing particular of the kernel: whatever this
  piece takes out of it is held to the same checks as the rest, and whatever
  it leaves is DEL-03-12's.
- Whether steps (a) and (b) are one pull request or two, and in what order.
  The sources list them "(a) ...; (b) ..." and ask for PRD/CON-01's test
  "before and after each step"; this scope asks for the comparison around
  each step, however they are grouped.
- What a "value" is. `Deliverables.csv` says "change no published value" and
  section 11 "change no value". This scope reads it as the published values
  defined above, not the text of diagnostics or evidence, which step (a)
  removes with the parts that write them.
- How hanger sizing's request parse is kept between the steps. The account
  has DEL-03-10, in phase 4, write P-18b again "without the receipt machinery
  it rests on"; step (b), in phase 3, takes the receipts out first, and P-18b
  calls their request parse (CLM-004). This scope keeps a request parse and
  the closed-record refusal for every request (REQ-002), so that what calls
  the parse keeps one; writing P-18b again stays DEL-03-10's.
- Whether the receipt parse's refusal of an integral number beyond its
  checked range (CLM-004) stays when the receipts go. It is a refusal a solve
  makes before any stiffness is formed, and section 11 counts the requests it
  refuses as refused before any result, not recorded. The sources neither keep
  nor remove it. This scope passes either: whichever it is, the solve and the
  admission check run alone agree on it, as IF-06 requires (REQ-013), and no
  recorded case is affected, since a refused request has no record.
  `DEL-03-01/TBD-001` notes that no piece is given P-18b's removal from case
  solving.
- Whether every request on DEL-02-01's list has expected values. Section 11
  holds each to "its independent expected values"; a request built by a
  package's tests (a variant, a control or a sweep) may have none of its own.
  This scope asks for each to be compared with the expected values its
  package's checks compare it with, and any with none to be named.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Step (a): the parts of the certifying machinery that change no published value are taken out of case solving and the kernel, with their tests, and taking them out changes no published value of any model the solver solves. Source: `Deliverables.csv` ("The certifying parts that change no published value ... are out of the kept solver"); section 11, step (a); X-02; PRD/CON-03; PRD/CON-10.
- **REQ-002** — Step (b): source recovery and its receipts (X-02, `source_recovery*` and `source_receipt*`) are taken out of case solving, with their tests; every case is then published from the ordinary calculation the code already makes, and every request keeps a request parse and the closed-record refusal. Source: `Deliverables.csv` ("the source recovery that rewrites selected cases"); section 11, step (b); X-02 ("Each removal replaced by the ordinary value the code already computes"); PRD/CON-03; CLM-004.
- **REQ-003** — Every location of X-02 is accounted for at the end of this piece: taken out in step (a) or (b), or left for DEL-03-12; source recovery and its receipts are step (b) and are not left, and the certified publication is step (c) and is not taken out here. Source: X-02; section 11; CLM-003.
- **REQ-004** — Every recorded case of the bound set passes PRD/CON-01's test, as `docs/PRD.md` states it, by DEL-02-01's comparison, before and after each step, run through the runner's solve, the entry through which the record was made and source recovery is reached. Nothing is released by the work: every recorded value and support state of every recorded case stays held unless the owner releases it (REQ-012). Source: PRD/CON-01; PRD/CON-03; SOW-196; `Deliverables.csv`; section 11; section 14, IF-03 and IF-06; section 15, "CON-01 travels with consequence" ("run through the path it changes") and "What CON-01 releases"; section 16, DEL-03-02; CLM-004.
- **REQ-005** — Every carried and new reference package and benchmark model solvable at the base commit agrees with its expected values by PRD/CON-02's rule (with the three exceptions PRD/CON-02 states, ontology), through its own entry point, before and after each step; the set is fixed at the base commit, so a model that solves before a step and not after it fails. Among them, each carried model outside PRD/CON-01 that the exact route solves is held to its expected values, and the check names it as outside PRD/CON-01. Expected values that arrive in a later phase are not a condition of this piece. Source: `Deliverables.csv`; section 15, "CON-01 travels with consequence" ("together with the carried and new expected values"); section 16, DEL-03-02; section 11; section 19, R-1 ("Each of these pieces of work names, in its check, which of its models are outside CON-01"); PRD/CON-01; PRD/CON-02.
- **REQ-006** — Each carried model outside PRD/CON-01 that the exact route cannot yet solve, and each of the seven never-solved packages, is named with the first piece of work that can solve it, by the decomposition. Source: `Deliverables.csv`; section 16, DEL-03-02 ("the packages the earlier version never solved are named with the piece of work that first makes them solvable"); section 11; section 19, R-1.
- **REQ-007** — Code this piece changes keeps its history: what remains of case solving and the kernel is changed where DEL-03-01 moved it, and is not written again. Source: PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; section 11, "Adapted"; account, P-06.
- **REQ-008** — Whichever piece takes out `formation_guard.rs`, topology's use of its bodies moves first, and topology's model checks give the same findings after the removal as before. Source: X-02 ("topology's use of formation_guard::Bodies moves first").
- **REQ-009** — No expected value, reference file, criterion a reference states, recorded result, or way either comparison is applied (PRD/CON-01's test, PRD/CON-02's rule) is changed by this piece. Source: PRD/CON-02 ("An expected value changes only on independent grounds"; "Adopting this rule changes no reference's files and no expected value"); `AGENTS.md`, "Verification" ("An expected value is never changed to make a comparison pass"); PRD/CON-01; CLM-006.
- **REQ-010** — This piece changes numerical meaning: its author adds the targeted regression check of VER-010, and its independent reviewer runs the decisive comparisons, VER-001 and VER-004, itself at the reviewed head. Source: `AGENTS.md`, "Verification"; CLM-001.
- **REQ-011** — DEL-03-02 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-03-12`, `DEL-03-11`, `DEL-03-13`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-03-14`, `DEL-07-01`, `DEL-03-08`, `DEL-03-10`, `DEL-01-06` and `DEL-01-02`, and to the owner; each is cited to its owner in CLM-005 and CLM-006. The acts of TBD-001, TBD-002 and TBD-003 are given to no piece, and this piece does not take them. Source: section 15, Allocation; section 16; `Deliverables.csv`; the account's `DoneBy` column.
- **REQ-012** — Before step (b) is made, DEL-02-01's list of requests the two entries solve differently is read, and each bound request on it, with how the two entries differ for it, is brought to the owner, through Agent 0, before the step; step (b) releases no recorded value of such a request unless the owner releases it, and otherwise every recorded value of it stays bound by PRD/CON-01. Source: section 11, step (b) ("before which the capture's list of requests the two entries solve differently (DEL-02-01) is read, and a bound request on it is brought to the owner before the step, because CON-01 binds its recorded values and only the owner releases one"); section 16, DEL-03-02; section 19, "A risk to CON-01's recorded results"; CLM-008.
- **REQ-013** — After each step, IF-06 holds as it stands before DEL-03-14: the admission check run alone gives every refusal a solve makes before forming a stiffness and in its load generation function, and refuses nothing a solve admits. Source: section 14, IF-06; section 15, the MOD-07 order (DEL-03-14 after this piece); account, P-12; CLM-001; CLM-004.
- **REQ-014** — Step (a) is not made before every carried reference the solver can then solve has been measured against PRD/CON-02's rule with none of the machinery PRD/CON-03 excludes supplying a value the solver gives, each reference's largest use of the rule reported, and each result, support state and combination of states that the paragraph names brought to the owner first, with the cause. As each part of the machinery this piece takes out goes, the final states of the supports that can change state are compared before and after, and a change is brought to the owner in the same way. Who makes the measurement, how, and what a part is wait on TBD-003. Source: PRD/CON-02, its last paragraph; PRD/CON-03.

- **AC-001** — After step (a), no part taken out as step (a), nor any test of it, remains in case solving or the kernel, and every published value of every model translated from DEL-02-01's captured requests that solves at the base commit is identical, bit for bit, before and after the step. Verified by VER-002 and VER-007.
- **AC-002** — After step (b), no file at the locations `source_recovery*` and `source_receipt*` and nothing that selects or finalizes a source-recovered case remains in case solving; no case of any model is published by source recovery; every case that the base commit publishes by source recovery is published by the ordinary calculation, and every request that the base commit solves still solves. Verified by VER-003 and VER-007.
- **AC-003** — Each of the six locations X-02 names is, at the end of this piece, taken out in step (a) or (b), or present and named in the pull request as left for DEL-03-12; source recovery and its receipts are not left, and the certified publication is not taken out; `combination_certificate.rs`, `formation_guard.rs` and `membrane_publication_range.rs` pass either way. Verified by VER-006.
- **AC-004** — Run through the runner's solve, every recorded case of the bound set, taken from DEL-02-01's records, passes DEL-02-01's comparison at the base commit and after each step, with no release but one the owner has made (REQ-012). Verified by VER-001.
- **AC-005** — Every carried and new reference package and benchmark model that solves at the base commit agrees with its expected values by PRD/CON-02's rule after each step, through its own entry point, and the run names each model outside PRD/CON-01 as such. Verified by VER-004.
- **AC-006** — Each carried model outside PRD/CON-01 and each never-solved package that does not solve after this piece is named with the first piece of work the decomposition gives its capability to. Verified by VER-005.
- **AC-007** — Every file of case solving and the kernel at the base commit is, after this piece, either present with history reaching its location at `a47e75ffc9`, or absent and one of the parts this piece takes out or its tests. Verified by VER-008.
- **AC-008** — If this piece takes out `formation_guard.rs`, topology's findings on every model of the evidence are identical before and after; if it does not, the criterion is DEL-03-12's. Verified by VER-009.
- **AC-009** — The pull request changes no expected value, reference file, criterion a reference states, recorded result, or the way PRD/CON-01's test or PRD/CON-02's rule is applied. Verified by VER-011.
- **AC-010** — A targeted regression check, run in the change check, fails if a case that the base commit published by source recovery is published otherwise than by the ordinary calculation, or no longer passes the comparison against its record or its expected values. Verified by VER-010.
- **AC-011** — The independent reviewer runs VER-001 and VER-004 at the reviewed head and records the result in the pull request. Verified by VER-012.
- **AC-012** — The work contains none of the acts CLM-005 gives to others, nor the acts of TBD-001, TBD-002 and TBD-003. Verified by VER-013.
- **AC-013** — Before the commit that makes step (b), the pull request records DEL-02-01's list of requests the two entries solve differently as read, names each bound request on it with how the entries differ, and records that each was brought to the owner before the step, with the owner's answer; no recorded value of any of them is treated as released without the owner's release. Verified by VER-014 and VER-001.
- **AC-014** — At the base commit and after each step, on every request DEL-02-01 captured, those it lists as refused before any result among them, the admission check run alone gives every refusal the runner's solve makes before forming a stiffness or in its load generation function, by code and by what it names, and refuses no request the solve admits. Verified by VER-015.
- **AC-015** — Before the commit that makes step (a), the measurement PRD/CON-02 requires exists for every carried reference the solver can then solve, reports each one's largest use of the rule, and each item it brings to the owner was brought with its cause. It cannot be examined until TBD-003 is settled and is not passed meanwhile. Verified by VER-016.
- **AC-016** — For every model of VER-002 and every carried reference the solver runs by its own inputs, the final states of the supports that can change state are compared before and after each part this piece takes out, every change is listed with its case and support, and each change was brought to the owner with its cause before that part's removal merged. Verified by VER-017.

## Production and Verification Method — Praxeology

Choices that define the product:

- Each published value a removed part supplied comes from the ordinary
  calculation the code already makes; nothing new is computed in its place
  (X-02). How the hooks are cut is the work's.
- The comparison runs through the runner's solve because source recovery is
  reached only through the captured entry (CLM-004); a comparison through the
  typed entry would not see step (b).
- Before each step, the base commit is run and its outcomes kept: which
  recorded cases pass, which reference sets meet their values, and which cases
  are published by source recovery. These fix the population the step is
  judged on, so that a case the step breaks cannot be listed afterwards as not
  yet solvable.
- Section 16 marks this piece's check as cheap. The comparison and the package
  runs are made in full around each step; running them on every change that
  bears on them is the change check's (`DEL-01-02`).
- This piece changes numerical meaning (`AGENTS.md`, "Verification"). Its
  targeted regression check is VER-010. The decisive comparisons the reviewer
  runs at the reviewed head are VER-001 and VER-004.

- **VER-001** — Comparison with a named reference (DEL-02-01's recorded results for every recorded case of the bound set, by DEL-02-01's comparison applying PRD/CON-01's test as `docs/PRD.md` states it): every recorded case, the population read from DEL-02-01's records and not from the run's output, is solved through the runner's solve at the base commit and after each step; a recorded case absent from the run, refused, or failing any clause fails by name; no release is applied but one the owner has made under REQ-012, naming the single result, its case and the owner's decision; run by the author and again by the independent reviewer at the reviewed head.
- **VER-002** — Executable check (observes every published value of every model translated from DEL-02-01's captured requests that solves at the base commit, solved through the runner's solve before and after step (a)): each value, support state and outcome identical bit for bit, any difference failing by name, the population read from DEL-02-01's capture and not from the run; shown to fail on a run in which one published value is perturbed.
- **VER-003** — Executable check (observes, from the base commit's run of every model of VER-002 through the runner's solve, each case whose publication path is source recovery, and that case after step (b)): the cases are named in the pull request with their count, and include every recorded case whose record gives source recovery as the path that published it (`DEL-02-01/REQ-005`), the base run failing by name if one is missing; after the step each is published by the ordinary calculation, every request that solved at the base commit solves, and no case of any model is published by source recovery; shown to fail on a branch where one entry still reaches source recovery.
- **VER-004** — Comparison with a named reference (each carried and new reference package's and benchmark's expected values, by PRD/CON-02's rule as `docs/PRD.md` states it, its three exceptions kept as PRD/CON-02 states them): DEL-02-02's package runner runs each by its entry point, a solved package's models through the runner's solve, the path step (b) changes, at the base commit and after each step; every model that solves at the base commit, the set fixed then, meets its values after each step, one that no longer solves or misses its values failing by name, and one that already missed them at the base commit named as a finding and not passed; each request on DEL-02-01's list that solves is compared with the expected values its package's checks compare it with and named as outside PRD/CON-01, a request said to have none named, and the reviewer confirms each such against its package's tests at `a47e75ffc9`; shown to fail on one perturbed expected value; run by the author and again by the independent reviewer at the reviewed head.
- **VER-005** — Comparison with a named reference (the decomposition's sections 11, 15 and 16 and `Deliverables.csv`, for which piece of work each capability belongs to): for each request on DEL-02-01's list that does not solve after this piece, and each of the seven never-solved packages, the listing names the first piece of work that can solve it; the check fails on a listed model that solved at the base commit, and tries each listed entry point against the parts present and fails where it solves; for one that refuses, the listing gives the refusal by the name the solver gives it; the independent reviewer confirms each named piece against the decomposition.
- **VER-006** — Judgment by the independent reviewer (reads, for each of the six locations X-02 names, what the work did with it against section 11's descriptions of steps (a) to (e) and DEL-03-12's row of `Deliverables.csv`, and names any location neither taken out nor named as left, any part of source recovery or its receipts left, and any part of the certified publication taken out).
- **VER-007** — Executable check (observes the source of case solving and the kernel after each step, searching for each file and symbol of the parts the step takes out and their tests): none remains, the build of both parts passes, and the check is shown to fail on a branch where one such file is left.
- **VER-008** — Executable check (observes `git log --follow` of every file of case solving and the kernel present at the base commit, against the tree after the change): each is present with history reaching its location at `a47e75ffc9`, or absent and one of the parts taken out or their tests; shown to fail on a branch where one changed file is deleted and written again.
- **VER-009** — Executable check (observes topology's findings on every model of VER-002, before and after `formation_guard.rs` is taken out, where this piece takes it out): identical, a changed or missing finding failing by name; shown to fail on a run with one finding removed.
- **VER-010** — Executable check (observes, in the change check, each case that the base commit published by source recovery, as VER-003 names them, solved through the runner's solve): it is published by the ordinary calculation and passes DEL-02-01's comparison against its record where it is a recorded case, and its expected values by PRD/CON-02's rule where its package gives them; shown to fail on a branch where source recovery is restored.
- **VER-011** — Executable check (observes the pull request's diff under `product/reference/`, in DEL-02-01's comparison and in the comparison by PRD/CON-02's rule), with judgment by the independent reviewer: no expected value, reference file, stated criterion, recorded result or rule of either comparison changed; the reviewer reads every other change there and names any that bears on one.
- **VER-012** — Judgment by whoever integrates the work (reads the pull request for the reviewer's own record of running VER-001 and VER-004 at the reviewed head, with the head named).
- **VER-013** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005, CLM-006, TBD-001, TBD-002 and TBD-003, and names any act that belongs to another piece of work, to the owner, or to no piece yet).
- **VER-014** — Judgment by whoever integrates the work (reads DEL-02-01's committed list of requests the two entries solve differently, independently of the pull request, takes from it every bound request, compares that set with the requests the pull request names, and confirms from the pull request's record and the history that each was brought to the owner before the commit making step (b), and that any value treated as released has the owner's release; names any bound request missing or brought after).
- **VER-015** — Executable check (observes, for every request DEL-02-01 captured, the population read from the capture, the admission check run alone and the runner's solve, at the base commit and after each step): each refusal the solve makes before forming a stiffness or in its load generation function is given by the admission check with the same code and what it names, and the admission check refuses no request the solve admits, any mismatch failing by name; shown to fail on a branch where one refusal is taken out of the solve and left in the admission check.
- **VER-016** — Judgment by whoever integrates the work (reads the measurement PRD/CON-02 requires, the population of carried references taken from `ReferenceClassification.csv` and not from the measurement, and the history: names any carried reference the solver could solve that is not measured, a reference with no largest use reported, any item the paragraph names not brought to the owner with its cause, and a measurement made after step (a)'s commit); cannot be made until TBD-003 is settled.
- **VER-017** — Executable check (observes the final states of the supports that can change state, for every model of VER-002 and every carried reference the solver runs by its own inputs, before and after each part taken out): every change is listed by case and support, and is shown to be found on a run with one state flipped; with judgment by whoever integrates that each listed change was brought to the owner with its cause before the removal merged.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code: every published value from the one ordinary calculation, the machinery and its tests deleted rather than bypassed or switched off. That may never be gained by a recorded value or support state moving outside PRD/CON-01's test, a carried expected value missed, or a solved case refusing.
- **AX-002** — Better is a removal whose every effect is seen: each step small enough to compare case by case, before and after, through the path that publishes results. That may never be gained by narrowing the cases compared, by weakening a criterion, or by listing a case the step broke as not yet solvable.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-008 | REQ-001, CLM-003, CLM-004 | AC-001 | VER-002, VER-007 | A part that changes a value, taken out as step (a), changes at least one published value of the evidence and fails VER-002 by name, since the population is DEL-02-01's capture and not the run; a value inside PRD/CON-01's allowance still fails, because step (a) is held to no change at all. A part bypassed but left in place, or its tests left, fails VER-007. Which parts are step (a) is not settled (ontology); either placement passes if the values are identical. |
| OUT-002 | OBJ-008 | REQ-002, CLM-004, TBD-002 | AC-002 | VER-003, VER-007 | A removal that leaves source recovery reachable through some entry still publishes a case by it and fails VER-003; one that drops a case the ordinary attempt cannot solve shows a request that solved and no longer does. The cases published by source recovery are taken from the base commit's run, not the work's account, and must include every recorded case whose record gives that path, so a base run made through an entry that never reaches source recovery finds none and fails; the earlier version's census names two such cases of `t3_r1`, which VER-001 then also compares. A recorded case whose condition estimate is below PRD/CON-01's limit is held to all but the last clause, so a value step (b) changes in it is seen only against its expected values (VER-004). Step (b) waits on TBD-002 so far as the runner's tests require source recovery's output. |
| OUT-002 | OBJ-008 | REQ-003, CLM-003 | AC-003 | VER-006 | The split between the pieces is a reading of section 11; no test establishes it. The population is the six locations of X-02, read from the account, so a location the work neither removes nor names is found. Source recovery left in place, or the certified publication taken out here, is named by the reviewer, since section 11 places both. The three files the sources do not place pass either way (ontology). |
| OUT-003 | OBJ-008 | REQ-004, CLM-001, CLM-006 | AC-004 | VER-001 | The population is DEL-02-01's records, so a recorded case the run drops fails. Run through the typed entry, a case published by source recovery would agree before and after step (b) and hide the change; the runner's solve is the entry the record was made through. A case whose recorded condition estimate is below PRD/CON-01's limit is held to all but the last clause, so a value it changes is seen only against expected values. That the comparison can fail is shown by DEL-02-01's own tests (`DEL-02-01/AC-011`); a "before" taken from the record instead of a run at the base commit cannot tell a step's effect from an earlier one's. The allowances are PRD/CON-01's; none is set here. |
| OUT-003 | OBJ-008 | REQ-005, CLM-006, CLM-007 | AC-005 | VER-004 | The set is every model that solves at the base commit, fixed then, so a model that solves before a step and refuses after it fails, and cannot be moved to the not-yet-solvable list (VER-005 also fails on that); a model that already missed its values at the base commit is a finding, not a pass. Solved through the typed entry, a model source recovery publishes would not change at step (b); the runner's solve is required. The perturbed value shows the runner compares. Agreement by PRD/CON-02's rule does not show that nothing changed (R-1). A comparison that applies a reference's own tolerance where PRD/CON-02's rule replaces it, or the rule where a reference keeps its own criterion (where a stress is greatest along a member, a quantity formed without a solve), applies the wrong criterion and is named by the reviewer. `t4_u5b` AS-F-R is held to the rule; naming it is DEL-03-12's at step (c). A request on the list with no expected value of its own is named, not passed. |
| OUT-003 | OBJ-008 | REQ-006, CLM-007 | AC-006 | VER-005 | A listing that postpones a model whose entry point already solves fails, since the check tries it. A wrong piece named is caught by the reviewer against the decomposition. |
| OUT-001 | OBJ-008 | REQ-007 | AC-007 | VER-008 | The population is the base commit's tree, not the diff, so a file rewritten from scratch under the same path, or replaced by a new file, shows history that stops at this piece and fails. |
| OUT-001 | OBJ-008 | REQ-008, CLM-004 | AC-008 | VER-009 | Topology built on a body count that changed with the guard gives other findings and fails. If DEL-03-12 takes out the guard, the check is its, and this piece passes either reading. |
| OUT-003 | OBJ-008 | REQ-009, CLM-006 | AC-009 | VER-011 | A loosened comparison or an edited expected value, reference file or record shows in the diff. A change hidden in a generator's constant is named by the reviewer. |
| OUT-002 | OBJ-008 | REQ-010 | AC-010 | VER-010 | Restoring source recovery publishes the named cases by it again and fails the check. If no case is named (VER-003 found none), the check holds nothing and says so. |
| OUT-003 | OBJ-008 | REQ-010 | AC-011 | VER-012 | Without the reviewer's own run at the reviewed head the decisive comparison is the author's alone and the criterion is unmet. |
| OUT-003 | OBJ-008 | REQ-011, CLM-005, TBD-001, TBD-002, TBD-003 | AC-012 | VER-013 | The owners come from sections 11, 15 and 16, `Deliverables.csv` and the account; the reviewer's reading establishes the boundary; no test does. |
| OUT-002 | OBJ-008 | REQ-012, CLM-008 | AC-013 | VER-014, VER-001 | The bound requests are taken from DEL-02-01's list, not from the pull request, so a request left off the work's account is found; the commit history shows whether the owner was asked before the step. A step that treats a differing request's values as released without the owner still meets VER-001, which applies no release and fails any recorded case that no longer solves or whose value moves beyond the allowance in a case that is not exempt (section 19). Whether a request is on the list is DEL-02-01's to show; until its list exists, step (b) cannot be made and the criterion is not passed. |
| OUT-002 | OBJ-008 | REQ-013, CLM-004 | AC-014 | VER-015 | The population is DEL-02-01's capture, among it the requests refused before any result, so a refusal the receipt parse made (CLM-004) is seen on both sides: removed from the solve and kept in the admission check, or the reverse, it fails. Whether that refusal stays is not settled (ontology); either way passes when the two agree. The check of exactly the refusals a solve would give is DEL-03-14's, after this piece. |
| OUT-003 | OBJ-008 | REQ-014, TBD-003 | AC-015 | VER-016 | The population is the classification's carried references, so a measurement that leaves out a reference the solver can solve is found; the history shows whether it came before step (a). Who makes it and how is not settled (TBD-003): the criterion cannot be examined until then and is not passed meanwhile, and step (a) does not start before it. |
| OUT-003 | OBJ-008 | REQ-014, TBD-003 | AC-016 | VER-017 | States are compared on every model of VER-002, not only the recorded cases, so a state that changes in a model outside PRD/CON-01 is found; the flipped state shows the comparison can fail. Comparing only around each step passes where a step is one part and may miss a change between parts where it is several; what a part is waits on TBD-003, and the comparison is then made around each part it names. |
