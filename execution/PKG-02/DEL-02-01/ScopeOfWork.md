---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-02-01
package_id: PKG-02
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-189]
package_objective_refs: [OBJ-008]
---

# The earlier version's results, recorded

## Purpose and Objective Traceability

The rebuild keeps the earlier version's frame solver, on its exact pressure
route, and holds its results after the rebuild, and after every change to it,
to agreement with what it gave before (`docs/PRD.md` §6, PRD/CON-01). This
piece makes that agreement something a check can show. It records, once, what
the earlier version gives at commit `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`
(`a47e75ffc9`) for the requests PRD/CON-01 binds; it supplies the comparison
that applies PRD/CON-01's test to any later solve; and it supplies the one
translator that turns each captured request into a model in the rebuilt
format. The engineer gains a kept solver whose every change is shown not to
have moved a result it was not meant to move.

What this piece records wrongly, or leaves out, cannot be found afterwards.
The earlier version stops building on `main` from the first move of a kept
part and runs only at `a47e75ffc9` (section 19, OI-10), and for any request
with nothing recorded a difference from the earlier version is not detected
(section 11, "The bound set"; section 19, R-1).

The piece of work is DEL-02-01 in PKG-02, "Expected values and recorded
results", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 11, 15, 16 and 19). It is in phase 1,
foundation, and of size L, kept whole because its four components, the capture
with its request serializer, the recording run, the translator and the
comparison, are each examined only through the others (`ContextBudgetQA.csv`).
Its description in `Deliverables.csv`: "CON-01's recorded results exist for the
requests CON-01 binds, and for no others."

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-189 | The recorded results of the earlier version for the bound set, and the comparison that applies PRD/CON-01's agreement test to a later solve. That the solver's results after the rebuild agree, and that every change to the solver is held to the test, is shown by the pieces of work that change the solver and the paths its results pass through, each running this comparison (section 15, "CON-01 travels with consequence"). | OBJ-008 | PRD/CON-01 |

OBJ-008: "The kept solver's results agree with its recorded results under
CON-01's test: after the rebuild, after the certifying machinery is taken out,
and after every change to it." Its check is "CON-01's comparison on every
recorded case (the bound set, G1 to G3, section 11)", carried by DEL-02-01 and
by every piece of work that changes MOD-02 to MOD-07, the solve process
(DEL-10-01), the project file (DEL-06-01) or hanger sizing (DEL-03-10)
(section 16, "Each objective").

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3, section 11), with this
piece's own:

- A **request** is what the earlier version's solver is asked to solve: a
  model with its load cases, passed to the solver's one request entry point.
  A **model** here is a request the earlier version actually solves for a
  carried package, and the case where its tests solve one case at a time
  (section 11, "What counts as a model").
- A **carried package** is a reference package, benchmark crate, hand
  calculation or reference system that carries under PRD/CON-02
  (`ReferenceClassification.csv`, column `CON02`).
- A **captured request** is a request written out at the entry point, at
  `a47e75ffc9`, while the earlier version's maintained tests run, through a
  serializer for the request added there for the capture (`Deliverables.csv`).
  The **inventory** is the set of captured requests, each counted once by its
  complete input, with the packages whose tests solve it and its group.
- A request **declares a pressure treatment** when it declares how its
  pressure is to be treated, which the earlier version solves on its exact
  pressure route (section 3; PRD/CON-01).
- The **groups**, of requests that declare a pressure treatment and solve on
  the exact route in sparse mode (section 11):
  - **G1, committed and declared:** the request and its declaration are in a
    committed file (request files, fixtures, and committed generated fixtures
    such as `t3_r1`'s census inputs), solved as committed or after the tests
    convert its format;
  - **G2, test variants of G1:** the tests derive the request from a G1
    request by changing values, options or cases (pressure elongation on or
    off, mutants, controls);
  - **G3, built by the tests where no committed model exists:** the tests
    build the request, with its declaration, from reference data,
    generators, sweeps or models written in the test code;
  - **G4, the declared form of a model committed without one:** the tests
    build the request with a declaration from a model that is a committed
    file or reference record declaring no pressure treatment, including the
    tests' edits of it.
  A request that declares no pressure treatment is in none of the four: it
  **declares none**.
- The **bound set** is G1, G2 and G3, the requests PRD/CON-01 binds (the
  owner's answer C, section 19; DL-46).
- A **recorded case** is a case of a request of the bound set that the
  earlier version solves in sparse mode; its **record** is what REQ-005 says.
- The **list** is the list of captured requests for which nothing is
  recorded, each with the reason section 11 gives for it.
- The **comparison** applies PRD/CON-01's test, as `docs/PRD.md` states it, to
  a **later solve**: the rebuilt solver's results for a recorded case, through
  whichever path a piece of work runs it.
- A **release** names a single recorded result that a requirement changes, or
  whose refusal it overturns (PRD/CON-09), with its case and the requirement;
  that result alone no longer binds (section 15, "What CON-01 releases").
- The **translator** is the program that turns each captured request into a
  model in the rebuilt format (section 3).

Outputs:

- **OUT-001** — The capture: the serializer for the request and what writes out each request at the entry point, added to a checkout of `a47e75ffc9` for the capture; the captured requests; and the inventory, which sorts every captured request that solves in sparse mode into G1, G2, G3, G4 or declaring none, and lists every captured request that publishes no result, in none of the five, with the runner's own outcome for it (REQ-003). Planned location: `product/reference/`, which holds "the earlier version's recorded results" among the work of PKG-02 (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-189.
- **OUT-002** — The recorded results: one record for every recorded case of the bound set. Planned location: `product/reference/`. Serves SOW-189.
- **OUT-003** — The list of the captured requests for which nothing is recorded, with each one's reason; those outside the bound set are listed as held to their expected values only. Planned location: `product/reference/`. Serves SOW-189.
- **OUT-004** — The translator. Planned location: `product/reference/translator/` ("The translator that turns each captured request into a model in the rebuilt format (DEL-02-01). A piece of work that changes the form of the model's records updates it", `execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-189.
- **OUT-005** — The comparison, with its own tests. Planned location: `product/reference/`. Serves SOW-189.

Claims:

- **CLM-001** — Where the work lands (section 15, Allocation): "none (reference data and the translator)". This piece lands in no part of the product, defines no published entry (section 14), removes no departure from the order (section 13), and no order of section 15 names it. Its outputs sit outside the product in `product/reference/` (`execution/PRODUCT_STRUCTURE.md` §13). One row of `EarlierVersionAccount.csv` names it: P-19a, the command-line runner at `core/runner/headless/`, which "DEL-02-01 runs ... as it is at a47e75ffc9 to record results"; DEL-03-01 moves it. This piece moves and adapts nothing of the earlier version, so it carries no move with history (PRD/CON-07); the translator and the comparison are new code. It changes reference data, one of the kinds `AGENTS.md` ("Verification") singles out (praxeology).
- **CLM-002** — Where things are at `a47e75ffc9`, as read and run there. The solver crate's public entries `run_linear_static_preview`, `run_linear_static_preview_with_mode` and `run_linear_static_preview_value_with_mode` (`core/product_physics/src/lib.rs:2782-2817`) each reach `run_linear_static_preview_captured_once` (`lib.rs:2895`); the runner's `solve` verb calls the value entry (`core/runner/headless/src/bin/openpipestress-runner.rs:1052`, `core/runner/headless/src/lib.rs:733`). The request type `LinearStaticPreviewRequest` (`lib.rs:1163-1189`) and its model `PreviewModel` (`lib.rs:230-231`) have no serializer: a build that serializes the request fails. The solver's default mode is the sparse one (`PreviewSolverMode::SparseInteractive`, `lib.rs:1228-1232`), and the runner's `solve` verb without `--solver-mode` solves in it. A request declares its pressure treatment in its pressure contract (`model.pressure_contract`): the committed request `validation/references/rt_a3_s6/requests/c1_linear.json` solves on the exact route (producer `pressure-3`) and, with its pressure contract removed, goes to the pressure-free route (producer `preview-physics-2`). For each case, the runner's output carries, in the case's numerical-integrity diagnostic (`diagnostic:numerical-integrity:<case>`), the reciprocal condition estimate and the statement of how the case's values were published, which differs by path (`lib.rs:5502-5520`; for example between `rt_a3_s6/requests/c1.json` and `c1_gap.json`); and it gives the end state of each support that can change state as `nonlinear_support_active_set_state_code` rows.
- **CLM-003** — The counts, as section 11 gives them, with their stated limits. They were made by logging every solve at the one function every request passes through while the earlier version's maintained tests ran at `a47e75ffc9` (those of every crate that solves a carried package's request, and the Python tests that reach the runner), counting each request once by its complete input across all packages whose tests solve it, and solving again in sparse mode a request the tests solved only in dense mode. They are exact for the suites run; the requests refused before any result are a lower bound (DL-39).
  - G1: 451 requests (531 cases); G2: 292 (377); G3: 1,085 (1,231), at least 669 of which the tests also solve without a declaration; G4: 86 (91). Declaring none: 1,171 (1,440).
  - The bound set, G1 to G3: 1,828 requests (2,139 cases). Left out: G4 and those declaring none, 1,257 (1,531).
  - Ten packages have nothing bound (counted among the 47 packages and groups whose requests are counted on their own): `demo_friction_reversal_preload`, `op1b_difference_basis`, `rt_g5_s2_conditions`, `skew_restraints`, `t4_o13`, `w16_nonlinear_motion`, `numerical_integrity` and `physics_audit_regression`, because every request of theirs declares none; and `kd5_nonlinear` and `kd5_nonlinear_preload`, whose declaring requests are all G4. Beyond those 47, `w16_nonlinear_motion_preload`, whose values are checked on another package's solve, and the packages with no request of their own also have nothing bound.
  - Counted and not recorded: 3 requests that solve only in dense mode and refuse in sparse (one each in `friction_one_way_normal`, `rt_a3_s6` and `t3_r1`); 349 declaring and 244 pressure-free refusal controls, which publish no result; at least 46 requests refused before any result (29 of them in `t3_r1`, for numbers beyond the range the request entry takes); the three reference-system packages' staged data, which their generators read; the benchmarks that call the solver's parts directly (`t4_i6`, `t4_i9`, `mechanics`, `nonlinear`, `numerical_robustness`); and the seven carried packages the earlier version never solved (`annular_bend_elasticity`, `exact_difference_basis`, `exact_difference_basis_completed`, `friction_lift_off_normal`, `kd5_gap`, `rt_a3_friction_pressure`, `snubber_static`).
  - Not settled: one two-case request of `t4_u5b` (its MO-F model with a second case, built at `w16_exact_combinations.rs:802-815`) may also be counted under `w16_exact_combinations`, in which case G1 and the bound set fall by one request and two cases; `t4_i7` may hold 324 requests, not 325. Whether the tests' edits of an undeclared model belong in G4 or G3 is a reading; G4 includes them, so they are not bound.
  - The per-package counts, and for each package whether anything is bound, are in `ReferenceClassification.csv`, column `CON01`.
- **CLM-004** — When this piece may start, and what waits on it. It is in phase 1 (section 10) and starts when the build starts, on the owner's word (section 1). No order of section 15 names it, since it lands in no part. The earlier version's results are recorded before any piece of work that changes solver code (DL-14; section 6, F-04), and the certifying machinery comes out only after they are recorded (section 11, "What the code showed that bears on the order"). Waiting on it: every piece of work that carries PRD/CON-01's comparison, which are those that change model records (MOD-02), the solver kernel (MOD-03), result records (MOD-04), loads (MOD-05), stress recovery (MOD-06), case solving (MOD-07), the solve process (MOD-18; DEL-10-01), the project file (MOD-14; DEL-06-01) and hanger sizing (DEL-03-10) (section 15); DEL-02-02, whose packages' models are generated by this piece's translator from the captured requests; DEL-01-02, which checks the translated models against the translator; and DEL-05-01, which updates the translator where the revised records change the form of a model (`execution/PKG-05/DEL-05-01/deliverable.yaml`). The sources say no more about when it may start.
- **CLM-005** — What neighbouring pieces own, which a builder might take for this piece's. Moving the carried reference packages and benchmarks with their history, generating each carried package's models with this translator from its captured requests, the package runner, and running the packages the earlier version never solved and the benchmarks that call the solver's parts directly on their own inputs are `DEL-02-02`'s; the new expected values are `DEL-02-03`'s and `DEL-02-04`'s, and the committed rack `DEL-02-05`'s (`Deliverables.csv`). Checking each generated file, the translated models among them, against its generator, and running a change's tests in the change check, are `DEL-01-02`'s. Pointing `harness` at the new structure and retiring the earlier version's own build and tests are `DEL-01-01`'s, and removing the earlier version's code `DEL-01-06`'s. Moving the runner and the kept solver is `DEL-03-01`'s (P-19a). Running the comparison through a path a piece of work changes, and naming each result a requirement releases, are that piece's: among them `DEL-05-01`, `DEL-05-05`, `DEL-03-02`, `DEL-03-12`, `DEL-03-13`, `DEL-03-04`, `DEL-03-08`, `DEL-10-01`, `DEL-06-01` and `DEL-03-10` (section 15; section 16). Updating the translator where a change to the model records changes the form of a model is the changing piece's, first `DEL-05-01` (`execution/PRODUCT_STRUCTURE.md` §13). Holding the requests outside the bound set to their expected values when the certifying machinery and the pressure-free route are removed is `DEL-03-11`'s, `DEL-03-13`'s, `DEL-03-02`'s and `DEL-03-12`'s (section 16). Capturing the browser copy's answers at `a47e75ffc9` is `DEL-10-09`'s. Any tolerance or threshold is the owner's (CLM-006).
- **CLM-006** — Tolerances, and what the comparison shows. Thresholds for the reference sets' criteria, and a tolerance for PRD/CON-01's comparison, are to be set to engineering practice on a proposal Agent 0 owes the owner; the latter would be a revision of `docs/PRD.md`. Until the owner decides, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19, "Tolerances"; DL-47). This scope copies no threshold. Agreement with the earlier version's recorded results shows consistency with it, not correctness; the comparison with independent expected values (PRD/CON-02) stands beside PRD/CON-01's test and is not replaced by it (PRD/CON-01). For the 1,257 requests (1,531 cases) left out of the bound set, nothing is recorded and a difference from the earlier version cannot be detected; the owner carries that risk (section 19, R-1).
- **CLM-007** — Recorded once. The earlier version's results are captured once, by this piece; capturing them again is a change to reference data (section 15, "Shared things outside the product"; `AGENTS.md`, "Verification"). An expected value is never changed to make a comparison pass (`AGENTS.md`, "Verification").

Not settled by the sources, and stated here as such:

- Which format "the rebuilt format" is when this piece lands. The model's
  records are defined by DEL-05-01, in phase 2 (section 14, IF-02), and
  section 16 asks that each bound request's translation "solves there", at
  `a47e75ffc9`, "with the same results". The sources say no more. This scope
  requires both, as section 16 states them.
- Which of the kinds of value the earlier version gives are a displacement,
  rotation, force, moment, stress or support load that PRD/REQ-040 or
  PRD/REQ-044 asks for. PRD/CON-01 binds those values; the sources give no
  list, so the work states the classification and it is judged (REQ-005).
- Which suites are "the earlier version's maintained tests" beyond section
  11's words: "those of every crate that solves a carried package's request,
  and the Python tests that reach the runner". The work names the suites it
  runs (REQ-001).
- How a request refused before the capture's place is found and listed. The
  capture sits at the one function every request passes through, but the
  public value entry refuses a request with an undeclared key before it
  reaches that function (`core/product_physics/src/lib.rs:2800-2803`), so
  such a request is never written out and VER-009 cannot solve it again.
  Section 11 gives its count of requests "refused before any result" as a
  lower bound. The sources do not say how such a request is found. This
  scope lists those the capture run can show, each with the runner's
  outcome, and calls that list a lower bound, as section 11 does.
- Whether solving through the runner gives what a request's tests saw. The
  description in `Deliverables.csv` says "Each request of the bound set is
  solved there in sparse mode through the command-line runner, case by case
  as its tests solve it"; section 16 says "every request of the bound set (G1
  to G3, section 11) is solved in sparse mode, case by case as its tests
  solve it"; section 11 says "A model here is a request the earlier version
  actually solves for a carried package, and the case where its tests solve
  one case at a time." At `a47e75ffc9`, the entry a request is solved through
  can change what is published: in `core/product_physics/src/lib.rs`, the
  value entry `run_linear_static_preview_value_with_mode` (`lib.rs:2796`),
  which the runner's `solve` calls, passes a captured invocation, and the
  typed entry `run_linear_static_preview_with_mode` (`lib.rs:2786`) passes
  none, and a case is offered to retained-source recovery only with one
  (`source_eligible`, `lib.rs:1627-1629`, called at `lib.rs:4991-4996`). On
  `fixtures/product_preview/pressure_source/load_reference_source/n05.request.json`,
  in sparse mode, the value entry publishes on the retained-source path
  (producer `pressure-source-1`, 132 result rows) and the typed entry on
  `pressure-3` (145 rows), and 19 of the rows both give differ in value. It is
  reproduced by a small Rust program, built against
  `core/product_physics` of a checkout of `a47e75ffc9`, that solves the
  request through both entries in sparse mode and compares the producer, the
  row count and each shared row's value by its `id` and case. Of the
  committed carried requests in the current format (schema 0.9.0, exact
  pressure contract), all 50 run (the 38 of `t4_u5b` under
  `core/runner/headless/tests/t4_u5b_requests/`, the 11 of
  `validation/references/rt_a3_s6/requests/`, and
  `fixtures/reference_system/reference_system.json`) gave the same producer,
  the same rows and the same values through both entries. The requests the
  tests build were not checked, nor which entry each test uses. Which entry's
  result is the earlier version's for such a request the sources do not
  say. Meanwhile this scope records through the runner, as the description
  states (REQ-004), and the record keeps the path that published each case
  (REQ-005).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Every request the earlier version's maintained tests solve for a carried package is captured at `a47e75ffc9`, at its one request entry point, while those tests run: those of every crate that solves a carried package's request, and the Python tests that reach the runner, each suite named. Each request is counted once by its complete input, across all the packages whose tests solve it, and each names those packages. Source: `Deliverables.csv`, DEL-02-01; section 11, "What counts as a model"; section 16, DEL-02-01; SOW-189.
- **REQ-002** — Each captured request is written out by a serializer for the request added at `a47e75ffc9` for the capture, and is the request that reached the entry point. The serializer and what writes out each request are added to a checkout of `a47e75ffc9` made for the capture; the earlier version's code in the repository is not edited. Source: `Deliverables.csv`, DEL-02-01 ("through a serializer for the request added there for the capture (the earlier version has none)"); PRD/CON-07 ("That code is not edited where it stands"); CLM-002.
- **REQ-003** — Every captured request that solves in sparse mode is sorted into exactly one of G1, G2, G3, G4 or declaring none, by the definitions of section 11 (ontology), with the tests' edits of an undeclared model in G4. A captured request that publishes no result is in none of the five, since each of the four groups is of requests that solve: the refusal controls, declaring and pressure-free, the requests refused before any result, and the requests that solve only in dense mode are each listed (REQ-006) with the runner's own outcome for it and the reason section 11 gives for requests of its kind, and section 11's counts of them are compared as its other counts are. The totals and the per-package counts are compared with section 11 and `ReferenceClassification.csv`; each difference is named, and a difference outside the points section 11 leaves unsettled is a finding for the owner through Agent 0, since the owner decided the bound set on those counts. Source: `Deliverables.csv`, DEL-02-01; section 11, "Four groups" and "The bound set"; section 16, DEL-02-01; section 19, point 2; CLM-003.
- **REQ-004** — Every request of the bound set is solved at `a47e75ffc9` in sparse mode, through the command-line runner as it is at that commit, as it was captured (one case or several, case by case as its tests solve it). It is recorded if it solves and listed if it refuses. A request that solves only in dense mode and refuses in sparse is listed, not recorded. Source: `Deliverables.csv`, DEL-02-01; section 16, DEL-02-01; `EarlierVersionAccount.csv`, P-19a; PRD/CON-01 ("in its default solver mode, the sparse one").
- **REQ-005** — The record of a recorded case holds what PRD/CON-01's test reads, as the runner gave it: that the case solved; every displacement, rotation, force, moment, stress and support load the earlier version gave for it, each identified by its case, its kind, the node, member or support and the place on it, its component, its axes and, where it has one, its section, with its unit, so that it can be stated in SI units; for each, which of PRD/CON-01's kinds it is (a support load being a force or a moment) and whether PRD/REQ-040 or PRD/REQ-044 asks for it; the end state of every support that can change state, whether a rest that lifts off, a gap or friction; the reciprocal condition estimate the earlier version recorded for the case; and the path that published the case. Each record names its request, its group and its packages. Source: PRD/CON-01; `Deliverables.csv`, DEL-02-01 ("with the path that published each case and the condition estimate kept beside the values"); section 11; CLM-002.
- **REQ-006** — For every captured request outside the bound set nothing is recorded, on either route. Each such request is listed as held to its expected values only: G4, and those declaring none. The requests section 11 counts and does not record, and the bound requests that refuse in sparse mode (REQ-004), are listed with the reason section 11 or REQ-004 gives. Source: `Deliverables.csv`, DEL-02-01; section 11, "The bound set" and "Also counted, and not recorded"; section 16, DEL-02-01; section 19, OI-04 (DL-35) and point 2 (DL-46).
- **REQ-007** — One translator, at `product/reference/translator/`, turns each captured request into a model in the rebuilt format. For every request of the bound set, its translation solves at `a47e75ffc9`, in sparse mode, with the same results as its record: the same outcome, every recorded value the same, and every support state the same. The translator is kept so that a piece of work that changes the form of the model's records updates it and generates each affected model again from its captured request, without capturing anything again. Source: `Deliverables.csv`, DEL-02-01; section 3, "translator"; section 15, "Shared things outside the product"; section 16, DEL-02-01; DL-31; `execution/PRODUCT_STRUCTURE.md` §13, Locations.
- **REQ-008** — The comparison applies PRD/CON-01's test, as `docs/PRD.md` states it, to a later solve of every recorded case it is given. For each case it holds all of PRD/CON-01's clauses: the case still solves; every value of the kinds PRD/CON-01 names that the earlier version gave for it, and PRD/REQ-040 or PRD/REQ-044 asks for, is given; every support that can change state ends in the same state; and each of those values, in SI units, differs from the recorded one by no more than PRD/CON-01 allows: the fraction it states of the largest recorded magnitude among all values of that kind in that case, plus the allowance it states for the kind. A case whose recorded reciprocal condition estimate is below the limit PRD/CON-01 states is held to all but the last clause. Combinations are not part of the test and are not compared. A quantity the earlier version did not give for a case is not in its record and is not compared. Source: PRD/CON-01; `Deliverables.csv`, DEL-02-01 ("A comparison applies CON-01's test to any later solve"); section 15, "What CON-01 releases"; CLM-006.
- **REQ-009** — The comparison exempts a recorded result only where a release names that single result, its case and the requirement that changes it or overturns its refusal; every other value and support state in that case stays compared. A release names no whole case. Source: PRD/CON-01 ("that recorded result alone does not bind"); section 14, IF-03; section 15, "What CON-01 releases"; section 19, point 6 (DL-41).
- **REQ-010** — The comparison runs from the recorded results and the later solve alone, with no build or checkout of the earlier version, so that it can run on every change that carries it. Source: section 16, DEL-02-01 ("the comparison itself is cheap"); section 19, OI-10 (the earlier version runs only at `a47e75ffc9`); section 15, "CON-01 travels with consequence".
- **REQ-011** — The capture can be repeated at `a47e75ffc9` at any time from what this piece commits, and repeated, it captures the same requests into the same groups. The captured requests and the recorded results are written only by the capture and the recording run, never by hand. Source: `Deliverables.csv`, DEL-02-01 ("the capture can be repeated at a47e75ffc9 at any time"); section 11; CLM-007; `AGENTS.md`, "Verification".
- **REQ-012** — DEL-02-01 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-005 belong to `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-02-05`, `DEL-01-01`, `DEL-01-02`, `DEL-01-06`, `DEL-03-01`, `DEL-05-01`, `DEL-05-05`, `DEL-03-02`, `DEL-03-04`, `DEL-03-08`, `DEL-03-10`, `DEL-03-11`, `DEL-03-12`, `DEL-03-13`, `DEL-06-01`, `DEL-10-01` and `DEL-10-09`, and to the owner; each is cited to its owner in CLM-005 and CLM-006. Source: section 15, Allocation and "CON-01 travels with consequence"; section 16; `Deliverables.csv`.

- **AC-001** — Every call of the entry point made while the named suites run at `a47e75ffc9` corresponds to exactly one captured request, and every captured request to at least one call; a request reached by two packages' tests is captured once and names both. Verified by VER-001.
- **AC-002** — The inventory's totals for G1, G2, G3, G4 and declaring none, and its counts for each package, are set against section 11 and `ReferenceClassification.csv`, and each difference is named, with the points section 11 leaves unsettled named as such. Verified by VER-002.
- **AC-003** — Each captured request, read back by the earlier version's own reader, is the request that reached the entry point. Verified by VER-003.
- **AC-004** — The pull request changes no file of the earlier version's code in the repository. Verified by VER-004.
- **AC-005** — Every captured request that solves in sparse mode is in exactly one group, sorted by section 11's definitions; every captured request that publishes no result is in no group and is in the list with the runner's own outcome for it. Verified by VER-002, VER-005 and VER-009.
- **AC-006** — The recording run uses the runner built from `a47e75ffc9` with no change, in sparse mode; every request of the bound set is either recorded, case by case as captured, or listed as refusing in sparse mode, and none is both. Verified by VER-006.
- **AC-007** — For every request of the bound set that solves, the records hold every case the runner solves for it, and no other: the cases are those of the captured request and of the runner's unchanged output. For every recorded case, the record holds everything REQ-005 names, and each value, support state, outcome, condition estimate and publication path in it is the runner's own for that case, unchanged. Verified by VER-007 and VER-008.
- **AC-008** — No record exists for any captured request outside the bound set; every such request is in the list as held to its expected values only, and every other request REQ-006 names is in the list with its reason. Every package with nothing bound has no record. Verified by VER-009 and VER-010.
- **AC-009** — The translator turns every captured request into a model in the rebuilt format, and for every request of the bound set its translation, solved at `a47e75ffc9` in sparse mode, gives the outcome, every value and every support state of its record, the same. Verified by VER-011.
- **AC-010** — A fresh solve by the runner at `a47e75ffc9`, of every request of the bound set, passes the comparison on every recorded case. Verified by VER-012.
- **AC-011** — The comparison fails a later solve in which a recorded case no longer solves; in which a recorded value is missing; in which a support that can change state ends in another state; or in which one value lies beyond its allowance. It passes one in which every value lies within its allowance, and one that adds a value the record lacks or changes a combination. On a case whose recorded condition estimate is below PRD/CON-01's limit, it passes a value beyond its allowance and still fails a changed support state and a missing value; which cases those are is read from the recorded estimate, never from the later solve's. Each allowance is scaled by the largest recorded magnitude of the kind in that one case, not across the cases of a request, and a support load counts with the forces or the moments. Verified by VER-013.
- **AC-012** — With a release naming one result, its case and its requirement, the comparison passes a later solve that changes only that result, and fails one that also changes another value or support state of the same case; a release that names a case without a single result exempts nothing. Verified by VER-014.
- **AC-013** — The comparison runs to its verdict with no build or checkout of the earlier version present. Verified by VER-015.
- **AC-014** — Repeated at `a47e75ffc9` from what this piece commits, the capture gives the committed captured requests and inventory, each in the same group. Verified by VER-016.
- **AC-015** — The work contains none of the acts CLM-005 gives to other pieces of work or to the owner. Verified by VER-017.

## Production and Verification Method — Praxeology

Choices that define the product:

- The capture is made where every request passes, at the entry point, while
  the maintained tests run, so that requests the tests build, convert or vary
  are captured as the solver received them (section 11). How the serializer
  and the writing out are built is the work's.
- The recorded results come from the earlier version alone, solved by its own
  runner as it is at `a47e75ffc9` (P-19a); the comparison reads them and
  computes nothing the earlier version should have given.
- Section 16 marks this piece's check as not cheap ("one full run of the
  earlier version"); the full capture and recording run is made once at the
  end of the work, and a small model is used for every change (section 19,
  "Expensive checks"). The comparison itself, and its tests (VER-013 to
  VER-015), are cheap. Running them on every change that bears on them is
  the change check's criterion, not this piece's (`DEL-01-02/CLM-003`,
  `DEL-01-02/AC-003`), and it is declared where a criterion depends on it:
  the change check's need on this piece, in
  `execution/PKG-01/DEL-01-02/deliverable.yaml`.
- This piece changes reference data (`AGENTS.md`, "Verification"). Its
  targeted regression check is the comparison's own tests, VER-013 and
  VER-014, which fail on a deliberately perturbed value and on each breach of
  PRD/CON-01's clauses. The decisive comparison the reviewer runs at the
  reviewed head is VER-012, with VER-007 and VER-016: the earlier version
  solved again at `a47e75ffc9`, and the capture repeated, against what is
  committed.

- **VER-001** — Executable check (observes every call of the entry point during the capture run, logged apart from the inventory, against the inventory): each call maps to one captured request, each captured request to a call, and each request solved by several packages' tests appears once naming them all.
- **VER-002** — Comparison with a named reference (the group totals of decomposition section 11 and the per-package counts of `ReferenceClassification.csv`, column `CON01`): each total and each package's count equal, or the difference named with the requests behind it; run by the author and again by the reviewer.
- **VER-003** — Executable check (observes, at the entry point during the capture, every captured request read back by the earlier version's reader against the request that reached the entry point): identical for every request, the run failing by name on any that is not.
- **VER-004** — Executable check (observes the pull request's diff against the paths of the earlier version's code at `a47e75ffc9`): no such path changed.
- **VER-005** — Judgment by the independent reviewer (reads the sorting rule against section 11's definitions of G1 to G4, and the requests behind every difference VER-002 names, and says whether each is sorted as section 11 defines).
- **VER-006** — Executable check (observes the recording run's build source against `a47e75ffc9`, its solver mode, and the records and the list against the bound set of the inventory): source unchanged, sparse mode throughout, and each bound request in exactly one of the records or the list.
- **VER-007** — Comparison with a named reference (the captured request, and the runner's own output for it at `a47e75ffc9`, solved again by the reviewer, for every request of the bound set that solves): the cases recorded for the request are exactly the cases the captured request names and the output gives, a record with one solved case left out failing; and for every recorded case the record holds every value, support state, outcome, condition estimate and publication path of the output, unchanged, and nothing the output lacks.
- **VER-008** — Judgment by the independent reviewer (reads the classification of every kind of value the earlier version gives against PRD/CON-01's kinds and PRD/REQ-040 and PRD/REQ-044, and names any kind misplaced or left out).
- **VER-009** — Executable check (observes the records and the list against the whole inventory): each captured request is in the records or the list, never both, and no record exists for a request outside G1 to G3; each listed request carries its reason, and for a request listed as refusing or as publishing no result the outcome stated is the runner's own for that request at `a47e75ffc9`, solved again by the check; a list entry with its reason removed, and one whose stated outcome is changed, each fail.
- **VER-010** — Comparison with a named reference (decomposition section 11's packages with nothing bound and `ReferenceClassification.csv`, column `CON01`): every package with nothing bound has no record, and every package with something bound has records.
- **VER-011** — Executable check (observes the translator run over every captured request, and each bound request's translation solved at `a47e75ffc9` in sparse mode against its record): every request translated, the run failing by name on any that is not; every translation's solve gives exactly the cases of the captured request it was made from, taken from the captured request and not from the record, a translation that drops a case failing; and every translation's outcome, values and support states are identical to its record.
- **VER-012** — Comparison with a named reference (this piece's recorded results, against a fresh solve of every request of the bound set by the runner at `a47e75ffc9`): the fresh solve gives every case its captured request names, each of them is a recorded case, and the comparison passes on every one; run by the author and again by the reviewer at the reviewed head.
- **VER-013** — Executable check (observes the comparison's verdict on fixtures made from recorded cases: a case refused, a value removed, a support state changed, and one value of each kind moved just outside and just inside its allowance, in a case whose largest magnitude of that kind is far from the value moved; a value added; a combination changed; an ill-conditioned case with a value moved out of allowance, then a state changed, then a recorded value removed; a case whose recorded reciprocal condition estimate is below PRD/CON-01's limit and whose later solve's estimate is above it, with a value moved out of allowance, and the reverse, recorded above and later below, with the same; a request of two cases whose largest recorded magnitudes of one kind differ, with a value of the case with the smaller one moved to lie between the two cases' allowances; a case whose largest recorded force is a support load, with a member force moved to lie between the allowance scaled by that support load and the allowance scaled by the largest member force; and a case whose largest recorded moment is a support moment, with a member moment moved to lie between the allowance scaled by that support moment and the allowance scaled by the largest member moment): fail, fail, fail, fail and pass, pass, pass, pass then fail then fail, pass, fail, fail, pass, pass.
- **VER-014** — Executable check (observes the comparison's verdict with a release naming one result, its case and its requirement, on a later solve that changes only that result, one that also changes another value of the case, one that also changes a support state, and the first solve again with a release naming only the case): pass, fail, fail, fail.
- **VER-015** — Executable check (observes the comparison run in the new structure's environment with no checkout or build of `a47e75ffc9` reachable): it reaches its verdict.
- **VER-016** — Comparison with a named reference (the committed captured requests and inventory, against the capture repeated at `a47e75ffc9` by the reviewer from what this piece commits): the same requests, each counted once and in the same group.
- **VER-017** — Judgment by the independent reviewer (reads the pull request's diff against CLM-005 and CLM-006 and names any act that belongs to another piece of work or to the owner).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less kept by hand: requests captured where the solver receives them, results taken from the earlier version's own runner, and every reference model generated by the one translator. That may never be gained by a recorded case, value, support state, condition estimate or publication path that the earlier version gave being left out or changed.
- **AX-002** — Better is a comparison cheap enough to run on every change that carries it, reading only what is recorded. That may never be gained by leaving out any clause of PRD/CON-01's test, by holding a value more loosely than PRD/CON-01 states, or by exempting more than a named single result.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-008 | REQ-001, CLM-002, CLM-003 | AC-001 | VER-001 | The calls are logged apart from the inventory, so a capture that drops a request, or keeps two copies of one, shows a call with no request or a request twice. Which suites are run is examined with VER-002: a suite left out shows as a missing count, not here. |
| OUT-001 | OBJ-008 | REQ-003, CLM-003 | AC-002 | VER-002 | The counts come from section 11 and `ReferenceClassification.csv`, made independently of the work's capture, so a capture that misses a suite or a package's tests shows a lower total by name. Agreement shows the inventory matches what the owner decided on; a difference is not absorbed, and goes to the owner through Agent 0. |
| OUT-001 | OBJ-008 | REQ-002, CLM-002 | AC-003 | VER-003 | A lossy serializer passes every later check that starts from the captured request, since the recording and the translation both read it; read back at the entry point against the request the tests passed, it fails by name. |
| OUT-001 | OBJ-008 | REQ-002 | AC-004 | VER-004 | A serializer added to the earlier version's code where it stands shows in the diff. |
| OUT-001 | OBJ-008 | REQ-003, CLM-003 | AC-005 | VER-002, VER-005, VER-009 | A rule that sorts by where a request was found rather than where it came from moves requests between G3 and G4 and changes the bound set; the counts show the size of a move and the reviewer judges the rule and every difference. A request that publishes no result fits none of the five groups; it is listed with the runner's own outcome, which the check solves again, so a list that drops a reason or misstates an outcome fails. |
| OUT-002 | OBJ-008 | REQ-004, CLM-001 | AC-006 | VER-006 | A recording made in dense mode, or with a runner changed for the capture, fails on its build source or mode; a bound request silently dropped is in neither the records nor the list. |
| OUT-002 | OBJ-008 | REQ-005, CLM-002 | AC-007 | VER-007, VER-008 | A record that keeps only some kinds, drops the condition estimate or the publication path, or rounds a value, differs from the runner's own output solved again. Which kinds PRD/CON-01 binds is a judgment, since the sources give no list (ontology). The reference is the runner's output, so a request whose tests solved it through the typed entry and saw other values passes unnoticed (ontology, the entry a request is solved through). |
| OUT-003 | OBJ-008 | REQ-006, CLM-003, CLM-006 | AC-008 | VER-009, VER-010 | Recording G4, or a request that declares none, shows as a record outside G1 to G3; a package with nothing bound that has records, or one bound that has none, shows against the classification. For every listed request, nothing recorded means a difference from the earlier version is not detected (R-1). |
| OUT-004 | OBJ-008 | REQ-007 | AC-009 | VER-011 | A translator that drops a field gives a model that solves differently from its record, or refuses; one that handles only the bound set fails by name on another captured request. A recorder and a translator that both leave out one solved case of a request agree with each other; the cases are therefore taken from the captured request (VER-007, VER-011). Whether a translation outside the bound set is faithful is not examined, since nothing is recorded for it. While the rebuilt format is what the kept solver reads (unsettled, ontology), a translator that changes nothing passes; the check binds once the records' form changes. |
| OUT-005 | OBJ-008 | REQ-008, CLM-006 | AC-010 | VER-012 | The earlier version solved again is the reference: a comparison that misreads a unit, a place or a kind fails a solve that is the earlier version's own. A comparison that passes everything passes here too, which VER-013 closes. |
| OUT-005 | OBJ-008 | REQ-008, CLM-006 | AC-011 | VER-013 | Each fixture breaks one clause, so a comparison that leaves one out passes that fixture and fails. A value moved far from the case's largest magnitude tells an allowance scaled by that magnitude from one that is not. The added value and the changed combination fail a comparison stricter than PRD/CON-01; the ill-conditioned case fails one that drops the support state, or the presence of a value, with the numerical clause. The two cases whose recorded and later estimates lie on opposite sides of the limit fail a comparison that reads the later solve's estimate. The two-case request fails an allowance scaled across the cases of a request, and the cases whose largest force and largest moment are a support's fail one that keeps support loads apart from forces or from moments. The allowances are PRD/CON-01's as `docs/PRD.md` states them; none is set here. |
| OUT-005 | OBJ-008 | REQ-009 | AC-012 | VER-014 | A comparison that exempts the whole case passes the solve that also changes another value, and fails. |
| OUT-005 | OBJ-008 | REQ-010 | AC-013 | VER-015 | A comparison that solves the earlier version again to compare cannot run where the earlier version does not build. |
| OUT-001 | OBJ-008 | REQ-011, CLM-007 | AC-014 | VER-016 | A capture that cannot be repeated from what is committed, or that depends on the order the tests ran in, gives another inventory. A record edited by hand differs from the runner's output (VER-007). |
| OUT-005 | OBJ-008 | REQ-012, CLM-005, CLM-006 | AC-015 | VER-017 | The owners come from section 15, section 16 and `Deliverables.csv`; the reviewer's reading establishes the boundary; no test does. |
