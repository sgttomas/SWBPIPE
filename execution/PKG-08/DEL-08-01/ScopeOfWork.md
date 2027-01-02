---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-08-01
package_id: PKG-08
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-002, SOW-117, SOW-118, SOW-119, SOW-121, SOW-122, SOW-123, SOW-145, SOW-146, SOW-147, SOW-155, SOW-166]
package_objective_refs: [OBJ-001, OBJ-002, OBJ-005, OBJ-011]
---

# Rule language and evaluation

## Purpose and Objective Traceability

The engineer writes their own limits and the expressions that test results
against them, and SWBPIPE "evaluates it and shows where each result is within
the engineer's limit and where it exceeds it" (`docs/PRD.md` §3, activity B).
This piece of work gives SWBPIPE the language those expressions are written
in and the evaluation of them: what an expression can compute, which cases
and combinations a rule applies to, what evaluation may read and change,
when an outcome is reported, and how it reads. The engineer stays
responsible: an outcome is the outcome of the person's own rule pack, and
SWBPIPE never says it certifies, approves or establishes compliance with a
code (`docs/PRD.md` §2).

The piece of work is DEL-08-01 in PKG-08, "The engineer's own rules", of the
[accepted decomposition](../../_Decomposition/DECOMPOSITION.md). It is in
phase 4, capability, and of size M. Both actors read, write and change the
working pack through the same list. Drafts have their own revisions, but
one request can undo changes across the model and pack (OBJ-005).

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-117 | The rule language: unit-aware expressions with arithmetic, powers and roots, conditions, minimum and maximum, interpolation and table lookup. | OBJ-002 | PRD/REQ-050 |
| SOW-118 | Evaluation reads nothing but the results and the data the pack names, and changes nothing. | OBJ-002 | PRD/REQ-050 |
| SOW-119 | A rule applies to the cases and combinations it names, or to those of a category it names. | OBJ-002 | PRD/REQ-050; PRD/REQ-014 |
| SOW-121 | An outcome is reported only when every value the rule needs is present. | OBJ-002 | PRD/REQ-051 |
| SOW-122 | A model is solved for mechanics without any rule pack. | OBJ-001 | PRD/REQ-051 |
| SOW-123 | An outcome reads as within or exceeding the person's limit, labelled as the outcome of the person's rule pack by its name, never as pass or fail or compliance with a code. | OBJ-002; OBJ-011 | PRD/REQ-052 |
| SOW-002 | Nothing this piece produces says that SWBPIPE certifies, approves or establishes compliance with a code. DEL-07-03 shares the item: the report states that it is not a statement of code compliance. | OBJ-011 | `docs/PRD.md` §2; PRD/REQ-052; PRD/REQ-082 |
| SOW-145, SOW-146, SOW-147 | Show assistant edits as made, keep marks until personal change or confirmation and undo one change or one request across documents. | OBJ-005 | PRD/REQ-071 |
| SOW-155, SOW-166 | Keep acknowledged unsaved drafts and history recoverable. Only the person saves files. | OBJ-005, OBJ-001 | PRD/REQ-076, PRD/REQ-081 |

OBJ-002 is activity B working from start to finish, whether the person or the
assistant does the work (decomposition section 4; PRD/REQ-070, "read, write
and evaluate rule packs"). OBJ-001 is activity A, which a model with no rule
pack must still complete. OBJ-011 is the engineer staying responsible: "A
rule outcome is the person's. Nothing claims code compliance" (section 4).

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with three of this
piece's own:

- A **rule pack** is "Named limits, the data they need, and expressions that
  test results" (section 3). Its working copy belongs to the native session
  and may be a never-saved draft. DEL-08-02 opens and saves files (IF-13).
- A **rule** is one test in a rule pack: an expression over results and the
  data the pack names, tested against a named limit, and the cases and
  combinations it applies to.
- An **evaluation** is one application of a rule to one case or combination
  it applies to. Its **outcome** reads "within" or "exceeding" the person's
  limit (section 3, "rule outcome": "Never "pass", "fail" or compliance").
- A **needed value** is a value an evaluation reads: a result of the case or
  combination, or a datum the pack names (a limit, a table, a value of the
  model). An evaluation is **complete** when every needed value is present.

Outputs:

- **OUT-001** — The rule language and its evaluation, in MOD-12, rules (the
  part that "Evaluates the person's rule packs on results and model data,
  reading nothing else and changing nothing" and hides "The rule language and
  the pack format", section 13), at the planned location
  `product/crates/rules/` (`execution/PRODUCT_STRUCTURE.md`, Locations). It
  publishes IF-12, the rule language and pure evaluation of an identified draft or saved version. It is built from the
  earlier version's expression evaluator, completeness checker, and rule
  runner and result selection (CLM-005). Serves SOW-117, SOW-118, SOW-119,
  SOW-121, SOW-123 and SOW-002.
- **OUT-002** — Evaluating rules as a capability on the one capability list
  (IF-29) in MOD-19, the application core, at `product/app/`, so that the
  window's command and the assistant's tool both reach it. Serves SOW-121 and
  SOW-123, for the person and the assistant (OBJ-002).
- **OUT-003** — The stress and ratio table, adapted from the earlier
  version's and added to the window as a panel through IF-28 in MOD-25, the
  window shell, at `product/window/shell/`. Serves SOW-123 and SOW-002.
- **OUT-004** — The rules' tests in MOD-12: the expression cases, the
  read-only and no-change test, the case-selection and completeness tests,
  the outcome-wording test, and the rules half of the records' validator's
  vocabulary test restored there (D-9);
  with the real-window step files for the capability, in this piece's own
  folder `product/checks/real-window/steps/DEL-08-01/`. They are this piece's targeted regression checks. Serves
  SOW-117, SOW-118, SOW-119, SOW-121, SOW-122 and SOW-123.
- **OUT-005** — Operations for a working pack in MOD-09 through IF-08
  (`product/crates/operations/`), grouped in IF-09 with model edits.
  Add read, write and change capabilities to MOD-19 through IF-29 and
  expose them to the person through IF-28 and to scripted tools. Include
  the steps in OUT-004. Serves SOW-145, SOW-146, SOW-147, SOW-155 and SOW-166.

Claims that define the piece of work and its boundary:

- **CLM-001** — Where the work lands (section 15, Allocation; kept current in
  `execution/PRODUCT_STRUCTURE.md`). MOD-12 defines IF-12. Add pack edits
  through IF-08 in MOD-09, capabilities through IF-29 in MOD-19 and panels
  through IF-28 in MOD-25. Add to MOD-04's reader a read of the warnings each
  held solve stores, by case (decomposition §21, DL-77). Each IF-05
  declaration states whether its kind can be negative. MOD-07 gains only
  a test of those declarations on solved cases and combinations (DL-83).
  The table uses MOD-04's rounding and CSV line. In MOD-19, DEL-10-01's
  session holds the working pack and DEL-07-01's CSV writer also serves
  this table with the same exclusive placement. MOD-21 follows the session type and states how to collect
  a paged answer once for the tool set (DL-84). IF-12 is pure
  in-process evaluation on an identified draft or saved version. It reads
  results and named data only, changes nothing and gives within or exceeding.
  It is free to change.
  MOD-12 depends on MOD-01, units, MOD-02, model records,
  and MOD-04, result records and reader; it is marked high consequence
  (section 13). IF-29, the one capability list, is defined by DEL-10-01, and
  IF-28, adding a panel to the window, by DEL-10-06, both in phase 2.
  This piece precedes DEL-08-02 in MOD-12. The native side supplies the
  working pack to IF-12 without a new dependency between MOD-09 and
  MOD-12. This piece removes
  one record of departure D-9 (section 13): "the records' validator's
  vocabulary test, which comes with the validator from the operation engine
  into the records (MOD-02), uses library import (MOD-11) and the rules
  (MOD-12) to show they share one vocabulary, and DEL-05-01 detaches it at
  the move, its library half and its rules half each with a record of its
  own", removed by "DEL-08-01 (its rules half, among the rules' tests)". A
  test detached at a move "is kept at its moved path, out of the build,
  until the piece named restores it, so its record names a path that
  exists", and "each removing piece of work shows its paths gone and its
  record removed together" (section 13). The moved path is in the records'
  location, MOD-02 (`product/crates/model-records/`), where section 15
  gives this piece no landing; DEL-05-01 (DEL-05-01/REQ-017, DEL-05-01/AC-021) keeps the library
  half and the rules half at separate moved paths, each with a D-9 record of
  its own, though the sources do not name the exact file paths.
- **CLM-002** — What relies on this piece. DEL-08-02 makes the rule pack a
  file the person controls and its check evaluates a pack reopened in
  another project, choosing cases by category; the walk
  through activity B (OBJ-002) is carried by DEL-08-02 (section 16). The
  report (MOD-17, DEL-07-03) depends on MOD-12 and includes the rule
  outcomes (section 13; PRD/REQ-082). DEL-06-01's check reopens "the file
  and version behind a library value and a rule outcome" (section 16).
  DEL-11-01 serves the assistant's tools from the one capability list.
  DEL-01-06's history check needs the parts named in CLM-005 in the new
  structure with history reaching their locations at `a47e75ffc9`
  (`execution/PKG-01/DEL-01-06/deliverable.yaml`).
- **CLM-003** — What neighbouring pieces own, which a builder might take for
  this piece's:
  - `DEL-08-02`: the rule pack file and its format (IF-13), opening,
    saving and reuse in any project, recording exact saved versions for
    outcomes (SOW-226), adapting P-31c for files after its move here,
    the pack editor and run panels (P-32),
    the expression cases kept at `fixtures/rule_expressions/` and the
    example pack, which uses invented rules (P-33); and no shipped pack
    reproducing a published code (SOW-124, SOW-125).
  - `DEL-06-01`: the project file, which keeps the record of the file and
    version behind a rule outcome.
  - `DEL-05-02` and `DEL-05-03`: the operation list and history including
    request groups. `DEL-06-02` recovers acknowledged work and
    `DEL-11-04` provides Stop and integrates the scripted Stop check.
  - `DEL-07-03`: the report, its rule outcomes and its statement that it is
    not a statement of code compliance.
  - `DEL-01-05`: the repository scan that refuses text claiming code
    compliance and planted protected content.
  - `DEL-05-01`: the model's records, among them the category each case and
    combination carries (section 15, MOD-02).
  - `DEL-04-03`: giving each case and combination its category, and the
    categories offered (SOW-061).
  - `DEL-04-01` and `DEL-04-02`: forming combinations and envelopes.
  - `DEL-03-08`: the stress parts a rule can test (PRD/REQ-044).
  - `DEL-07-01`: reading results, and the results tables; `DEL-07-02`: the
    tables of supports across cases.
  - `DEL-10-01`: the one capability list (IF-29) itself, and never
    presenting an old result as current (IF-22).
  - `DEL-10-06`: the panel extension point (IF-28).
  - `DEL-11-01`: serving the capability as a tool to a harness or scripted
    client.
  - `DEL-05-01`: detaching the records' validator's vocabulary test at its
    move into the records, and the record of each half (D-9);
    `DEL-06-03`: the test's library half, among the libraries' tests, and
    library apply, which removes departure D-7.
  - `DEL-01-03`: the build's order check.
  - `DEL-01-04`: the real-window runner itself and its scripted client;
    `DEL-10-01`: carrying the runner's hook into the product; `DEL-11-01`:
    pointing the scripted client at the real tool endpoint
    (`Deliverables.csv`, DEL-01-04).
  - `DEL-01-06`: removing the earlier version's code at CLM-005's locations
    once nothing new depends on it.
- **CLM-004** — Evaluate existing results through IF-04. Compare their
  presentation against the reader (§15). This work releases no recorded
  result. Any change to numerical results or their interpretation carries
  both comparisons under PRD/CON-01 and PRD/CON-02.
- **CLM-005** — What is carried from the earlier version
  (`EarlierVersionAccount.csv`, rows naming DEL-08-01):
  - P-31a, rule expression evaluator, at `core/rules/expression_evaluator/`,
    adapted: "Powers and roots with units are added; interval mode goes."
    The interval mode to be taken out is `evaluate_interval`
    (`src/lib.rs:2432`). REQ-002 also changes it: its arithmetic,
    comparisons, minimum and maximum take quantities of one kind only in
    matching units (`README.md:27`, `33`, `63-64`), and the person "can mix
    them" (PRD/REQ-005), while carrying a part carries none of the earlier
    version's limits (PRD/CON-10).
  - P-31b, completeness checker, at `core/rules/completeness_checker/`,
    moved.
  - P-31c, pack document, lifecycle and schema at
    `core/rules/rule_pack_document/`, `core/rules/rule_pack_lifecycle/`
    and `schemas/rule_pack.schema.yaml`, moves unchanged with history.
    Case and category selection belong to this piece. DEL-08-02 adapts
    the file representation and removes privacy and quarantine classes.
  - P-31d, rule runner and result selection, at `core/rules/rule_check_runner/`
    and `apps/desktop/src-tauri/src/rule_solver_selection.rs`, with its tests
    in `rule_solver_selection_tests.rs` beside it, adapted:
    "Model values are read from the model, not typed in; the bounds path and
    the whole-run mechanics gate go." The bounds path to be taken out is
    `run_rule_checks_with_bounds` (`core/rules/rule_check_runner/src/lib.rs:388`);
    the whole-run mechanics gate is `qualify_rule_mechanics_with_context`
    (`apps/desktop/src-tauri/src/lib.rs:4850`, called at line 4816). The
    relations by which a rule tests a quantity against its limit are kept,
    since the row does not change them: less than, less than or equal,
    greater than and greater than or equal
    (`core/rules/rule_check_runner/src/lib.rs:35-36`). Its default relation
    when a rule names none (line 37) is not carried, since it supplies a value
    silently (PRD/CON-10; PRD/REQ-003).
    Two more test files stand there, `rule_check_handle_tests.rs` and
    `rule_check_object_form_tests.rs`. They test the earlier native command,
    so they are carried with the evaluating capability, or named as not carried.
  - P-37c, stress and ratio table, at
    `apps/desktop/src/features/results/StressRatioTablePanel` and
    `stressRatioTable.ts`, adapted so that its ratios come only from
    rule-pack outcomes, worded as PRD/REQ-052 says.

  The runner and the rules half of the validator test use P-31c here.
  Use invented expression cases now. Run the carried corpus test against
  P-33 when DEL-08-02 moves it. The interim checks establish no coverage
  of that corpus.

Settled here, since the sources leave them open:

- An outcome is reported for one rule on one case or combination at one
  place. Where a needed value is missing, that evaluation gives no outcome.
  It says which value is missing, and the rule's other evaluations keep
  their outcomes.
- An evaluation without an outcome, whatever the reason, never counts as
  within. A total or a list over several evaluations states how many gave no
  outcome and names each by its rule, its case or combination and its place,
  so that none drops out unnoticed. A long list may be grouped by rule, case
  and reason, as in 996 of 1,000 pipes, with every name still available. The
  evaluation of a pack shows this first, then the capability, the table and
  the report wherever they summarise.
- The relation gives the outcome. A ratio only shows how near the value is to
  its limit, and never decides. Under an upper limit it is the value over the
  limit, and under a lower limit the limit over the value. One is formed only
  where the limit is above zero, the value is zero or more under an upper
  limit or above zero under a lower one, the quantity is not a reading on a
  temperature scale, and binary64 holds one number for it. Then a ratio above 1 is past the
  limit, and a ratio of 1 is past it only under a strict relation. A pack that
  limits the magnitude of a signed quantity may take its absolute value or
  state two rules. A one-sided limit uses the signed value as written.
- Where an evaluation has an outcome and no ratio, it gives the reason. The
  reasons and their words are one closed list in the rule language: the rule
  is a condition, the quantity is a reading on a temperature scale, the limit
  is zero, the limit is negative, the value is negative under an upper limit,
  the value is negative under a lower limit, the value is zero under a lower
  limit, and no one binary64 number holds the ratio. Where two apply, the
  first in this order is given.
- A value and a limit in different units are compared in the limit's unit.
  The evaluation gives the value in the unit its arithmetic gave and in the
  limit's, and each input in the unit it was entered or solved in. The
  comparison is exact. The converted number is rounded once and says so.
  Where no one binary64 number holds it, that is said in its place.
- A result that could not occur gives no outcome. That is a negative number
  for a kind declared never negative (IF-05), or for a signed component on a
  combination by absolute sum or SRSS. The reason says that the value looks
  wrong and names the result, its case and its place. Several evaluations state it first, with
  those that exceed, and apart from those that lack a value, since something
  is wrong and not absent.
- Over several evaluations, any whose value could not occur and any that
  exceeds and forms no ratio are stated first, by name. Then comes the
  greatest ratio found, and beside it, by name, every evaluation without an
  outcome and every one within that forms no ratio. Every evaluation whose
  ratio rounds to that same greatest displayed number is named, or only those
  that exceed where some do. A rule that chose no case or combination is named
  too. The greatest ratio is called governing only when every rule chose a
  case or combination, every evaluation has an outcome and none exceeds
  without a ratio.
- A name that two rules or two cases share is given with the id, so that none
  hides another.
- What a pack declares twice, or refers to and does not declare, gives no
  outcome wherever a rule needs it, whatever the order of the pack. A pack
  without a name or without rules is refused.
- A rule reads a result at one place it names, or at every record of a kind it
  names, at the stations it names, with an evaluation for each. The records
  are those of the solved model, never those that happen to have results. One
  that has no such result gives no outcome and is named. Inputs that read
  every record are read together only at the same records and stations.
  Otherwise the rule has no outcome. A place it reads besides is named too.
- A rule reads a value of the model from a record it names, or from the record
  at the place or of the case, and can follow one record to another through a
  field that refers to it. Other text that spells an id is not followed.
- A case solved with a named warning has its outcomes. Each refers to the
  warning by its code and its case, and one on a combination to those of the
  cases it is made of. The summary lists each such case once, with its codes,
  and the solve's warnings that name no case. The text stays with the solve.
- A power or root keeps the unit its arithmetic gives, whole or fractional.
  The square root of 9 m is 3 m^(1/2). Adding, comparing or choosing between
  quantities needs the same powers in both. Multiplying and dividing add and
  subtract powers, so two such roots give a length again. The exponent of a
  quantity with a unit is a number written in the expression, so that the
  unit never depends on a result.
- Arithmetic is exact and no tolerance is applied. A value read stands for the
  shortest decimal that gives it in binary64, as the product writes every
  number, whether a person wrote it or a solve gave it. That is the number
  the person wrote, and it keeps the order of any two binary64 values. A unit
  stands for its definition. What an expression computes from them is kept
  exactly, so the order of quantities never depends on the units they are in
  or on rounding. 39.99 ft is 479.88 in, 0.1 MPa and 0.2 MPa are 0.3 MPa, and
  1,000,000,000,000,001 N exceeds 1,000,000,000,000 kN.
- The value given out is the exact one rounded once to the nearest binary64
  number, and an expression case agrees when it is that number. A plain
  number that is not 1 but rounds to it is given as the binary64 number next
  to 1. A ratio therefore reads as 1 only when it is 1.
- Some answers are no fraction and no root of one: pi, since a degree is
  pi/180 of a radian, a sum of irrational roots, and some powers. These are
  enclosed between fractions. No value is given out unless both ends agree to
  1 part in 10^18 and round to the same binary64 number. A plain number that
  would read as 1 is given only when its order against 1 is known. An order
  stands only when it holds for everything between the ends. Otherwise there
  is no value, and the reason is given. A nonzero angle entered in degrees and
  one entered in radians always differ by at least 6.3 parts in 10^40, so
  their order always stands. After arithmetic on angles the ends decide.
- The work of one evaluation is bounded. An expression may have 10,000 parts
  and table rows together and nest 64 deep. Its numbers are kept exactly up
  to 16,384 bits and enclosed beyond. Work is counted, never timed, so an
  expression past the limit is refused alike on every machine.
- That one order serves each relation, a condition, the ends and keys of a
  table, minimum, maximum and the outcome. Minimum and maximum give an
  operand unchanged and in its own unit, whatever the order of the operands.
  Of equal ones they give the unit whose name comes first. They give no value
  when no operand is known to be the least or greatest of all.
- A condition needs both branches to be of one kind and every value they read
  to be present. A reason that depends on a value, such as a zero divisor,
  withholds the result only in the branch taken.
- A pressure read from the model is read as gauge or absolute, whichever the
  rule names. The model's records say which it is. Where the model holds the
  other, or either does not say, there is no value. A net pressure on a
  surface is neither, and gives its value only to a rule that names neither.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The rule language has arithmetic (addition, subtraction,
  multiplication, division), powers and roots, conditions, minimum and
  maximum, interpolation and table lookup. Powers and roots are new: the
  earlier version had neither. An argument outside an interpolation or
  lookup table gives no value: the table holds none there, and nothing is
  extrapolated or clamped in its place. Source: SOW-117; PRD/REQ-050;
  PRD/REQ-051 ("only when every value the rule needs is present");
  PRD/REQ-003 ("Nothing is supplied silently"); decomposition
  section 11 ("powers and roots (DEL-08-01)"; "Adapted"); account row P-31a;
  section 16, DEL-08-01's row.
- **REQ-002** — Expressions are unit-aware. Every quantity in an expression
  carries its unit, and the result of each function carries the unit its
  arithmetic gives; quantities of one kind entered in different units, SI
  and US customary mixed, are evaluated as the same quantity; quantities
  whose units cannot be combined are not combined into a number. Source:
  SOW-117 ("unit-aware"); PRD/REQ-005 ("Every quantity carries its unit. The
  person can work in SI or US customary units and can mix them"); IF-01
  ("Every quantity carries its unit"); account row P-31a ("Powers and roots
  with units").
- **REQ-003** — Evaluation reads nothing but the results and the data the
  pack names. Both documents, their revisions, results, history and files
  remain unchanged. Source: SOW-118, PRD/REQ-050, IF-12 and MOD-12 (sections 13
  and 14); `Deliverables.csv`, DEL-08-01.
- **REQ-004** — A rule applies to the cases and combinations it names, or to
  every case and combination carrying a category it names, whatever name the
  person gave the category; to those, and to no other. Source: SOW-119;
  PRD/REQ-050; PRD/REQ-014 ("A rule pack can choose the cases and
  combinations it applies to by category"); decomposition section 21, DL-11
  ("a rule pack chooses by whatever name was used").
- **REQ-005** — An outcome is reported only when every value the rule needs
  is present. Whether an evaluation is complete is decided for that
  evaluation: no gate over the whole run withholds the outcomes of complete
  evaluations, and a case solved with a named warning has its values.
  Source: SOW-121; PRD/REQ-051; PRD/REQ-031 ("solved; solved, with a named
  warning; or not solved"); account rows P-31b and P-31d
  ("the bounds path and the whole-run mechanics gate go"); section 16,
  DEL-08-01's row
  ("incomplete rules give no outcome").
- **REQ-006** — A value of the model that a rule needs is read from the
  model, not typed in for the evaluation. Source: account row P-31d ("Model
  values are read from the model, not typed in"); SOW-118.
- **REQ-007** — A model can be solved for mechanics without any rule pack.
  Source: SOW-122; PRD/REQ-051.
- **REQ-008** — An outcome reads as within or exceeding the person's limit
  and is labelled as the outcome of the person's rule pack, by the pack's
  name. No outcome, label or message of the evaluation, the capability or
  the stress and ratio table reads as pass or fail, or says that SWBPIPE
  certifies, approves or establishes compliance with a code. Source:
  SOW-123; SOW-002; PRD/REQ-052; `docs/PRD.md` §2; IF-12 ("within or
  exceeding, never pass or fail").
- **REQ-017** — A rule's outcome is decided by the test the rule states: a
  rule whose expression is a condition reads within where the condition
  holds and exceeding where it does not; a rule that tests a quantity
  against its limit by a relation reads within where the relation holds
  between them and exceeding where it does not, for each relation the
  language has, those of CLM-005 among them, a value equal to the limit
  included. Evaluation supplies no relation a rule does not state: a rule
  that names none gives no outcome. Whether a pack may leave the relation
  out is the pack format's, DEL-08-02's. Source: PRD/REQ-050 ("expressions
  that test results against them"; "conditions"); PRD/REQ-052; PRD/REQ-003;
  PRD/CON-10 ("anything that supplies a value silently" is not carried);
  account row P-31d; section 11 ("Adapted").
- **REQ-009** — Evaluating rules is a capability on the one capability list
  (IF-29), declared once, so that the person evaluates rules from the window
  and the assistant through its tools, and both reach the same evaluation.
  Source: section 15, Allocation ("MOD-19 adds (through IF-29)"); IF-29
  ("Commands and tools are served from the list, never declared again");
  PRD/REQ-070 ("read, write and evaluate rule packs"); OBJ-002;
  `Deliverables.csv`, DEL-10-01 (the list holds "evaluating rules").
- **REQ-010** — The stress and ratio table is added to the window through
  IF-28. A ratio it shows comes only from a rule pack's outcomes, and its
  outcomes are worded as REQ-008 says. The person saves recorded rule
  outcomes through DEL-07-01's shared CSV writer. Refuse occupied names,
  require Save As to a new one and protect any late claimant. Apply
  DEL-06-02's guard when available, including the exact prior backup for
  any future safe replacement. Source: account row P-37c; section
  15, Allocation ("MOD-25 adds (through IF-28)"); PRD/REQ-052.
- **REQ-011** — The evaluator's interval mode, the runner's bounds path and
  the whole-run mechanics gate are not carried. Source: account rows P-31a
  ("interval mode goes") and P-31d ("the bounds path and the whole-run
  mechanics gate go").
- **REQ-012** — The parts of CLM-005 are moved into the new structure with
  their history, and changed only there; the earlier version's code is not
  edited where it stands. P-31b and P-31c move unchanged; P-31a, P-31d and P-37c
  are moved and then changed as their rows say. After its move P-31c changes
  only where the language it encodes does: the codec reads and writes
  powers and roots, and the unit check follows the units REQ-002 combines.
  It also encodes how a rule here chooses its cases by category and reads a
  result at every record of a kind. The runner reads a reference to a value of
  the model and the number of a limit from the pack as it stands, until
  DEL-08-02 settles the file and its schema.
  Its schema stays as moved until DEL-08-02 adapts the file representation.
  Source: PRD/CON-07;
  PRD/CON-10; decomposition section 11 ("Moved", "Adapted"); account rows
  P-31a, P-31b, P-31c, P-31d and P-37c.
- **REQ-013** — The rules half of the records' validator's vocabulary test,
  which DEL-05-01 detaches at the move and keeps at its moved path out of
  the build, is restored among MOD-12's tests, where it runs with the order:
  it compares the vocabulary the rules (MOD-12) define with the one the
  records' validator (MOD-02) publishes through IF-02, and MOD-12 may depend on
  MOD-02. The moved path of the rules half is gone and D-9's record for it
  removed, together. Source: section 13, D-9 and the paragraph before the
  departures; DL-49 (A).
- **REQ-014** — Give every capability its real-window steps in OUT-004.
  Name each IN item shown and fail the step when the observed outcome is
  falsified (section 15, DEL-01-04 and `docs/PRD.md` §7).
- **REQ-015** — MOD-12 is high consequence, and this piece sets how a rule
  computes its outcome and what evaluation may read and change. Its author
  adds targeted regression checks (VER-001, VER-002), and its independent
  reviewer runs the decisive comparison itself at the reviewed head
  (VER-011). Source: `AGENTS.md`, "Verification"; section 13 (MOD-12, high
  consequence).
- **REQ-016** — DEL-08-01 shall perform no act owned by another deliverable:
  the acts named in CLM-003 belong to `DEL-08-02`, `DEL-06-03`, `DEL-06-01`,
  `DEL-07-03`, `DEL-01-05`, `DEL-05-01`, `DEL-04-03`, `DEL-04-01`,
  `DEL-04-02`, `DEL-03-08`, `DEL-07-01`, `DEL-07-02`, `DEL-10-01`,
  `DEL-05-02`, `DEL-05-03`, `DEL-06-02`, `DEL-11-04`, `DEL-10-06`, `DEL-11-01`, `DEL-01-03`, `DEL-01-04` and
  `DEL-01-06`; each is cited to its owner in CLM-003. Source: CLM-003;
  decomposition section 15, Allocation; `Deliverables.csv`.
- **REQ-018** — Either actor can read, write and change the open pack
  directly. Check the expected pack revision independently of the model.
  Attribute changes to author and request, preserving origin and pending
  marks. Undo and redo one change or all edits for one request across
  documents (IF-08, IF-09, IF-22, IF-29 and PRD/REQ-070 to PRD/REQ-072).
- **REQ-019** — Identify each evaluated version by actual content and
  draft or saved status. Guard and recover every acknowledged edit and
  its history even with a clean model. Editing and evaluation confer no
  file act (IF-12, §15, PRD/REQ-076 and PRD/REQ-081).

- **AC-001** — For every function the rule language defines, and for each of SOW-117's (addition, subtraction, multiplication, division, a power, a root, a condition, minimum, maximum, interpolation and table lookup), expression cases whose quantities carry units evaluate to the value and unit that their arithmetic gives, the cases for each function chosen so that a wrong reading of it gives another value: both branches of a condition; minimum and maximum each with the extreme first and with it last; interpolation between unequally spaced table points, away from any table point; table lookup at and between table points; a power with an exponent other than 2; and a root of a quantity with a unit, including the square root of a sum of squared stresses, which gives a stress. An argument outside an interpolation or lookup table gives no value. Verified by VER-001 and VER-011.
- **AC-002** — Expression cases evaluated once with their quantities in SI units and once with some of them in US customary units give the same outcome and the same value in a stated unit, for a sum, a power, a root, a minimum or maximum, and an interpolation and a lookup whose argument is in another unit than its table's, a temperature in °F among them against a table in °C; an expression combining two quantities whose units cannot be combined, such as a length added to a stress, gives no value and no outcome. Verified by VER-001 and VER-011.
- **AC-003** — Evaluating a rule pack leaves both documents, their revisions, the model's results, their change history and every file as they were before, the project file, the rule pack file and SWBPIPE's own folder among them; a rule that reads a datum the pack does not name gives no outcome, while the same rule with that datum named gives one, for each kind of datum in turn (a limit, a table and a value of the model); and evaluation has no access of its own to files, the network or the host. Verified by VER-002, VER-003 and VER-011.
- **AC-004** — On a model whose cases and combinations carry several categories, one of them a name the person typed and one whose name is the beginning of another's in the same letter case, a rule naming a category is evaluated on exactly the cases and combinations carrying it, and a rule naming cases and combinations is evaluated on exactly those. Verified by VER-004.
- **AC-005** — An evaluation with every needed value present reports an outcome; the same evaluation with one needed value absent (a result, a limit, a table or a model value, each in turn) reports none. Verified by VER-005.
- **AC-006** — On a model with one case solved, one solved with a named warning and one that did not solve, the rules on the two solved cases report their outcomes, and the rules that need the unsolved case report none for it. Verified by VER-005.
- **AC-007** — A rule that needs a value of the model reads it from the model: changing that value in the model changes the evaluation, and the evaluation takes no value typed in for it. Verified by VER-013.
- **AC-008** — A model in a project with no rule pack solves for mechanics, through the application core, with its results readable. Verified by VER-006.
- **AC-009** — Each outcome reads "within" where the rule's test holds and "exceeding" where it does not, and is labelled with the name of the rule pack that gave it, with two packs of different names evaluated on one model; no outcome, label or message of the evaluation, the capability or the stress and ratio table reads as pass or fail, or claims compliance with a code, in whatever words or signs. Verified by VER-007, VER-008 and VER-014.
- **AC-010** — Evaluating rules is a capability on the one capability list: the person, in the real window, and the scripted client, through the tool path, each evaluate an invented pack with one rule within its limit and one exceeding it on a solved model, and each obtain the outcomes that the result values and the limits determine; the step file names the requirements of `docs/PRD.md` that it shows. Verified by VER-008.
- **AC-011** — The stress and ratio table, added through IF-28, shows a ratio only for a rule pack's outcome, labelled with the pack's name and worded within or exceeding; with no pack evaluated it shows no ratio. Where an outcome has no ratio, the place of the ratio says why in a few words, such as "No ratio: negative value, upper limit", for every reason the rule language can give, enumerated from its own definition, and the outcome stays beside it. That place is never blank, a bare dash or 0. Where the value and the limit are in different units, or the inputs of the value are, the row says that a conversion was made and shows the value and the limit in their own units and the value in the unit compared in. Each input's original number and unit are one step away. A result that could not occur, such as a negative magnitude, is shown as a value that looks wrong, with the result, case and place it came from, and with no outcome. It stands first or beside the exceeding rows, never among those that lack a value. The table's CSV and the tool's reply to the assistant say the same as the table. For a recorded run the person's Save As preserves existing files and late claimants and places the chosen CSV exclusively under a new name. Verified by VER-008.
- **AC-012** — Neither the evaluator's interval mode, nor the runner's bounds path, nor a gate over a whole run is in the carried code. Verified by VER-003.
- **AC-013** — Every file that `a47e75ffc9` holds at each location CLM-005 gives (P-37c's `StressRatioTablePanel` read as the start of file names) is reached by the history of a file in the new structure, unless the pull request names it as not carried with the account's words that take it out; and no file at those locations is edited where it stands. Verified by VER-009.
- **AC-014** — The rules half of the records' validator's vocabulary test is among MOD-12's tests, compares the vocabulary the rules define with the one the records' validator in MOD-02 uses for them, and fails when either side is changed without the other; in the same pull request its moved path is gone and D-9's record for it is removed; and the build's order check passes. Other D-9 records are exactly those still live at base. Verified by VER-010.
- **AC-015** — The work contains none of the acts CLM-003 gives to other pieces of work. Verified by VER-012.
- **AC-016** — For each relation the rule language has, enumerated from its own definition and including the four of CLM-005, a rule testing a quantity against its limit by that relation reads within or exceeding as the relation gives, with the quantity below the limit, equal to it at an exactly representable value, and above it; a rule whose expression is a condition reads within where it holds and exceeding where it does not, each way; and a rule testing a quantity against its limit that names no relation gives no outcome. Verified by VER-015.
- **AC-017** — In the window and through scripted tools each actor reads, writes and changes the same working pack. A pack edit changes only the pack revision, a model edit only the model revision. Reject stale edits without changing either document or history. Show each assistant change immediately, with origin and pending mark. Only personal change or confirmation clears it. Verified by VER-016.
- **AC-018** — Undo and redo each edit and a whole interleaved request across the real model and pack. Preserve unrelated edits and independent revisions without partial application or silent loss of a dependent edit. Repeat after Stop, kill on acknowledgement and recovery. Verified by VER-017.
- **AC-019** — A result of 90 is within an inclusive upper limit of 100 and exceeds 80. With only that limit changed, the two outcomes identify their exact versions despite identical labels. The native guard covers the unsaved pack alone. Its edits, attribution and undo history survive a crash without writing a file the person keeps. Verified by VER-018.
- **AC-020** — Over several evaluations of which some give no outcome, for a value that is missing and for each reason the rule language withholds a value, enumerated from its own definition, no evaluation without an outcome is counted as within or as exceeding; the summary states how many there are and names each by its rule, its case or combination and its place; and it shows the greatest ratio found without calling it governing. When every rule chose a case or combination, every evaluation has an outcome, none exceeds without a ratio and at least one ratio is formed, the summary names no evaluation without an outcome and calls the greatest ratio governing. A ratio is formed only where the ontology allows one, and no outcome is taken from a ratio. An evaluation whose value could not occur, and one that exceeds and forms no ratio, are stated before any ratio, and then no ratio is called governing; one that is within and forms no ratio is named beside the ratio. A rule that chose no case or combination is named, and then no ratio is called governing. An outcome on a case solved with a warning, or on a combination made of one, refers to that warning by its code and its case, the summary lists the case once, and neither grows with the length of the warning. This holds wherever the evaluation, the capability or the stress and ratio table summarises. Verified by VER-019 and VER-008.

## Production and Verification Method — Praxeology

Choices that define the product:

- The evaluator, completeness checker and runner are carried into MOD-12 as
  CLM-005 says, not written again; powers and roots are added to the
  carried grammar, and what the account says goes is taken out (section 11;
  account rows P-31a, P-31b, P-31c, P-31d).
- The stress and ratio table is carried into the window as a panel of its
  own through IF-28, as the account's row P-37c says.
- Use the reader as in CLM-004. The expression
  cases' expected values are those that each case's own stated arithmetic
  gives, which the criterion itself determines, and agree as the
  ontology states.

- **VER-001** — Executable check (observes each expression case's computed value and unit against the value and unit its stated arithmetic gives, for every function enumerated from the rule language's own definition and from SOW-117's list, with AC-001's cases for each, AC-002's SI and US customary pairs for each function it names, an argument outside a table, and a pair of units that cannot be combined): the expression-case tests fail, by name, for a function with no case, for a SOW-117 function the language does not define, and for any case whose value or unit differs.
- **VER-002** — Executable check (observes the model's records, its results, its change history, the project file, the rule pack file and SWBPIPE's own folder, compared in full before and after evaluating a pack, and, for each kind of datum in turn, a limit, a table and a value of the model, the outcome of a rule reading a datum of that kind the pack does not name against the same rule with it named): the read-only test fails on any difference, and on an unnamed datum giving an outcome or a named one giving none. Include the pack, revision pair, marks and IF-09 position. Test a never-saved draft first and repeat on the identified saved version with IF-13. Compare before recording any returned outcome in the project. That separate act belongs outside IF-12.
- **VER-003** — Judgment by the independent reviewer (reads MOD-12, the capability added through IF-29 and the panel added through IF-28 for any read beyond the results and the data the pack names, any access to files, the network or the host, any change to the model, results or history, and any interval mode, bounds path or whole-run gate carried over).
- **VER-004** — Executable check (observes the set of cases and combinations each rule is evaluated on, on a model with cases and combinations in several categories, one of them a typed name and one whose name begins another's, against the set the rule's name or category selects): the case-selection test fails on any member missing or extra.
- **VER-005** — Executable check (observes whether each evaluation reports an outcome, for a complete evaluation, the same with each kind of needed value removed in turn, and a model with one case solved, one solved with a named warning and one unsolved): the completeness tests fail when an incomplete evaluation reports an outcome or a complete one reports none. Use IF-04 values for a signed combination, unsigned component and mixed-source envelope. Compare component, operation, factors and governing sources with the reader. Never treat unsigned or mixed components as one simultaneous signed load. Omit a required result and check that its evaluation alone loses the outcome.
- **VER-006** — Executable check (observes the solve outcome and the results read through the application core for a model in a project with no rule pack): the test fails if the solve does not complete or its results cannot be read.
- **VER-007** — Executable check (observes the outcome values and the label each outcome carries, and the text of every outcome, label and message of the evaluation and the capability, for two packs of different names on one model, each with one rule whose result is within its limit and one whose result exceeds it, the limits on either side of the result values and the expected outcome computed by the check from the result value and the limit, never taken from the evaluator): the outcome-wording test fails on an outcome other than the expected one, a value other than within or exceeding, an outcome naming another pack or none, or the words pass, fail or compliance.
- **VER-008** — Executable check (observes, in the real window through the capability's step file and through the scripted client on the tool path, the outcomes, ratios and labels shown in the stress and ratio table and returned by the tool, for an invented pack with one rule within its limit and one exceeding it on a solved model, against expected outcomes computed by the check from the result values and the limits, never taken from the evaluator, and the table with no pack evaluated, and with one evaluation that has no outcome): the step fails on any outcome, ratio or label that differs from the expected one, on pass, fail or compliance wording, on a ratio shown with no pack evaluated, or where the evaluation without an outcome is left out, counted as within or stands beside a ratio called governing. Write the draft through IF-29. Compare displayed inputs against the reader for solve, state, case, sign, axis, location, unit, conversion and stated rounding. Take the reasons for no ratio from the language's own definition. Show an outcome for each, and fail on a place left blank, a bare dash, 0 or another reason's words, and on a reason that has no case here. Compare a value in MPa with a limit in ksi, and a value made from inputs in MPa and ksi, beside a value and limit in one unit. Work the converted numbers out from the definitions of the units, and fail on a conversion that is not shown, is shown where none was made, or lacks an original number or unit. Give one never-negative result a negative number, and fail unless its row says that the value looks wrong, names the result, case and place, shows no outcome and stands before every row that lacks a value. A reason or a value that no solved model can produce is given to the table and the tool as a prepared evaluation, and the check says why it cannot arise. Compare the CSV and the tool's reply with the table, row by row. On the recorded run check refusal of an occupied name and of a name taken at placement, both files unchanged, then Save As under another free name with the same rows. Repeat through DEL-06-02/VER-012 when available, including prior and blocked backup checks on any future replacement. Falsify each outcome, reason and converted number and require step failure.
- **VER-009** — Executable check (traces Git history across all merge parents for the files in the new structure against every file `git ls-tree -r a47e75ffc9` lists at each location CLM-005 gives, and each of those files against its content at `a47e75ffc9`) and Judgment by the independent reviewer (reads each file the pull request names as not carried against the account's row): fails, naming the file, for one no file's history reaches and not so named, or one edited where it stands. Check unchanged P-31c contents at the move including both crates and the schema. Repeat the carried corpus test on P-33 at DEL-08-02.
- **VER-010** — Executable check (observes the restored test passing among MOD-12's tests and failing when the MOD-12 side or the MOD-02 validator's side is changed alone, the moved path of the rules half and D-9's record for it both absent at the pull request's head, and DEL-01-03's order check passing) and Judgment by the independent reviewer (reads that the MOD-02 side is the vocabulary the records' validator uses for the rules, not a copy held in MOD-12 or in the test). Compare checksum payload exclusions and reference members from the detached test via IF-02 against P-31c with independently supplied invented data, including stored and recomputed references. Compare the other D-9 records to the live set at base.
- **VER-011** — Executable check, run by the independent reviewer at the reviewed head (observes VER-001's and VER-002's tests, the reviewer working the power, root and unit-conversion cases by hand rather than from the evaluator): the reviewer runs this decisive comparison and reports any difference. Repeat VER-016 to VER-018 for the available paths.
- **VER-012** — Judgment by the independent reviewer (reads the pull request's diff against CLM-003 and names any act that belongs to another piece of work).
- **VER-014** — Judgment by the independent reviewer (reads every outcome, label and message the evaluation, the capability and the stress and ratio table can show, including text built at run time from a status, for anything that reads as pass or fail or claims compliance with a code, in any words or signs, such as OK, NG, a tick or a cross, satisfied, acceptable, compliant or conforms).
- **VER-015** — Executable check (observes the outcome of each rule against the outcome the check computes from the relation, the quantity and the limit, never taken from the evaluator, for every relation enumerated from the language's definition and failing by name for one of CLM-005's four absent from it, at a quantity below, equal to (an exactly representable value) and above the limit, for a condition rule true and false, and for a rule naming no relation): the test fails on any outcome other than the computed one, and on any outcome given to the rule naming no relation.
- **VER-013** — Executable check (observes the evaluation of a rule needing a value of the model, before and after that value is changed in the model, and the evaluation's inputs): the test fails when the evaluation does not follow the model or takes a typed-in value.
- **VER-016** — Executable check (observes IF-29 calls and both native revisions through IF-22). Write a new draft, change a limit and read it from the other layer. Reverse the actors. Advance each document independently and send an old edit for that document while the other revision is current. Inspect author, request, origin and displayed mark. Try assistant confirmation, personal change and personal confirmation separately. Only the last two clear the mark. Confirmation preserves origin and records the act. Undo restores the mark. Reject any bypass, approval queue, file write or stale mutation.
- **VER-017** — Executable check (compares both documents and IF-09 against independently derived states). In one scripted request edit a load, interleave an unrelated personal edit, then change a rule in that same request. Check single undo and redo and whole-request undo and redo from matched starting states, including attribution, origins, confirmations and marks. Leave the personal edit intact. Test a dependent edit and fail any silent loss or partial undo. Run first with actual pack operations here. When available repeat with Stop and a kill on acknowledgement before further recovery writes under DEL-06-02/AC-019 and DEL-11-04/AC-014. Falsify a group or mark and require step failure.
- **VER-018** — Executable check (observes draft identity and guard with a clean model). Evaluate the two invented limits in AC-019 against the same result through both layers. Verify unchanged inputs and history on evaluation. Attempt close and cancel after a pack-only edit. Repeat with a saved source and unsaved edit when DEL-08-02 lands. Check kept bytes unchanged until personal save. Under DEL-06-02/AC-018 kill immediately after each actor's acknowledgement and recover draft content, identity and undo history. A substituted version or missed change fails.
- **VER-019** — Executable check (observes the summary of several evaluations against counts, names, outcomes and ratios the check works out from the values, limits and relations, never taken from the evaluator). Each case below is placed first, in the middle and last among evaluations that form ratios: one evaluation withheld for a missing value and one for each reason the language can give for one evaluation through IF-12, each paired with complete cases where its ratio would have been the greatest and where it would not. A reason that affects the whole pack is exercised separately, and every affected evaluation is named, with no governing ratio. For a reason IF-12 cannot produce, the language is exercised directly, and why it cannot arise from a pack is established. Placed the same way are a lower limit of -100 with a value of -50, an upper limit of -10 with -50 and an upper limit of 100 with -500, each within and without a ratio; a lower limit of 10 with a value of 0, exceeding and without a ratio; each strict relation at a ratio of exactly 1, exceeding, beside an inclusive one at 1, within, where the strict one is shown; and a condition that exceeds beside a ratio of 0.9. A record of the kind a rule names has its result removed, then its value left empty, as the first record, one between and the last. A case is solved with warnings that name it, that name one of its results and that name nothing, one of them several megabytes long, beside a case without a warning. The test fails, naming the case, when an evaluation without an outcome is counted as within or exceeding, is not counted or named, or stands beside a ratio called governing; when a ratio is formed where none may be, or an outcome differs from its relation's; when an evaluation that exceeds without a ratio is not stated first, or a ratio is called governing beside it; when one within and without a ratio, or a rule that chose no case, is not named; when a record without a result or a value is not named; when a warned case is not said to be, its neighbour is, or an outcome or the summary changes with the length of a warning; when a reason in the definition has no case; and when a complete set that forms every ratio names one or withholds the word governing.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less code in the rules: the carried evaluator and
  runner, with powers and roots added and the interval mode, bounds path and
  whole-run gate taken out, rather than new machinery beside them. That may
  never be gained by an evaluation that reads beyond the results and the
  data the pack names, or changes anything.
- **AX-002** — Better is an outcome the engineer can trust as their own: it
  appears only when complete, reads within or exceeding, and names the pack
  that gave it. That may never be gained by withholding a complete
  evaluation's outcome, or by any wording of pass, fail or compliance.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-002 | REQ-001, REQ-015, CLM-005 | AC-001 | VER-001, VER-011 | The population is the language's own list of functions and SOW-117's list, not the cases the test happens to hold: an implementation missing powers or roots, or a function with no case, fails by name. The cases fail a condition that always takes one branch, a minimum or maximum that takes its first or last argument, an interpolation that looks up, takes the nearest point or averages, a power that adds, and an interpolation or lookup that extrapolates or clamps outside its table. A case whose expected result was taken from the evaluator's own output could not fail, so each expected result is the one its stated arithmetic gives; VER-011 works the power, root and unit cases by hand. How closely a computed value must agree is stated in the ontology. |
| OUT-001 | OBJ-002 | REQ-002, REQ-015 | AC-002 | VER-001, VER-011 | An evaluator that ignores units fails the mixed pairs. One that converts a power or root with the linear factor fails the power and root pairs; one that converts a temperature without its offset, or ignores the unit of a table's argument, fails the °F lookup; one that combines a length with a stress fails the incompatible pair. |
| OUT-001 | OBJ-002 | REQ-003, REQ-015, CLM-001 | AC-003 | VER-002, VER-003, VER-011 | An evaluation that writes to the model, results, history, the project file, the rule pack file or SWBPIPE's own folder differs before and after and fails. An evaluation that reads an unnamed limit, table or value of the model gives an outcome where the control gives none and fails; the named control shows the refusal is for that reason alone. Results are not among the kinds tested, since PRD/REQ-050 lets evaluation read the results beside the data the pack names. A write to a file outside those observed, and what the evaluation might reach without using, are the reviewer's reading. |
| OUT-001 | OBJ-002 | REQ-004 | AC-004 | VER-004 | Several categories, one typed and one whose name begins another's, tell selection apart: an implementation that ignores the category, matches only offered names, matches by prefix or by part of a name, or evaluates on every case fails on a missing or extra member. |
| OUT-001 | OBJ-002 | REQ-005, CLM-005 | AC-005 | VER-005 | Each kind of needed value is removed in turn from an evaluation that otherwise reports an outcome: an implementation that reports an outcome with a value missing, or reports none when complete, fails. |
| OUT-001 | OBJ-002 | REQ-005, REQ-011, CLM-005 | AC-006 | VER-005 | A gate over the whole run withholds the solved cases' outcomes and fails; a gate that holds back a case solved with a named warning fails on that case. Outcomes are reported for each evaluation (ontology), which the check observes. |
| OUT-001 | OBJ-002 | REQ-006, CLM-005 | AC-007 | VER-013 | An evaluation that reads a typed-in value does not follow the change to the model, and fails. |
| OUT-001 | OBJ-001 | REQ-007 | AC-008 | VER-006 | A solve or application core that requires a rule pack fails to complete, and fails. |
| OUT-001 | OBJ-002, OBJ-011 | REQ-008 | AC-009 | VER-007, VER-008, VER-014 | The criterion also covers the capability (OUT-002) and the stress and ratio table (OUT-003); VER-008 observes those two. An evaluator that swaps within and exceeding fails against outcomes the check computes; one that labels every outcome with one pack's name fails on the second pack; a status of checked or failed, an outcome with no pack name, or compliance wording fails the text and value comparison. A word search cannot find meaning, so other words or signs for pass, fail or compliance, and text built at run time, are VER-014's reading. The window is checked by what is shown with its label against the expected outcome, not by an outcome appearing. |
| OUT-001 | OBJ-002, OBJ-011 | REQ-005, REQ-008, REQ-010 | AC-020 | VER-019, VER-008 | The population is the language's own list of reasons, not those the test happens to hold. A summary that skips an evaluation without an outcome, counts it as within, or shows a count and no names fails for that reason by name. One that takes the greatest ratio of the complete evaluations as governing fails where the withheld one would have been the greatest, and where it would not, since a reader cannot know which. A ratio formed from a negative value or limit reads past the limit where the rule is within, or the reverse, and fails. An outcome read from the ratio fails at a strict relation and a ratio of 1. A condition that exceeds, hidden beside a ratio of 0.9, fails. One that never says governing fails on the complete set. |
| OUT-001 | OBJ-002 | REQ-017, CLM-005 | AC-016 | VER-015 | Expected outcomes are computed by the check from relation, quantity and limit, so an evaluator that treats every rule as result less than or equal to limit fails the greater-than relations, one that swaps strict and inclusive fails at the exactly representable equal value, one that drops a relation fails by name, one that ignores a condition rule's truth fails it, and one that supplies a default relation gives an outcome to the rule naming none and fails. |
| OUT-002 | OBJ-002 | REQ-009, REQ-014, CLM-001 | AC-010 | VER-008 | Each route's outcomes are compared with outcomes the check computes from the result values and the limits, with one rule each way, so a capability that swaps them, gives the same wrong outcome on both routes, or reaches the window and not the tool, fails; a step file that names no requirement fails. A capability not on the list cannot be called (IF-29), so the tool route reaching it shows it is on the list; that it is declared once is IF-29's, shown by DEL-10-01. The step creates its working pack through IF-29 and must fail on falsified outcomes. |
| OUT-003 | OBJ-002, OBJ-011 | REQ-010, CLM-005 | AC-011 | VER-008 | A table that forms a ratio of its own shows one with no pack evaluated and fails; a ratio worded checked or failed fails. The reasons are the language's own list, so a new one with no words fails by name. A conversion made and not shown fails, since a person could not check the row by hand. Verify recorded rows on Save As, refusal and late-claimant protection, and any future replacement under the shared guard. |
| OUT-001 | OBJ-002 | REQ-011, CLM-005 | AC-012 | VER-003 | The reviewer reads the carried code. A renamed interval mode or gate would pass a search, so no search is relied on. |
| OUT-001 | OBJ-002 | REQ-012, CLM-005 | AC-013 | VER-009 | The population is every file at the locations at `a47e75ffc9`, P-37c's included (OUT-003), not the files that happen to be moved: moving one file of a folder and writing the rest afresh fails, naming each file not reached. A file left out must be named with the account's words that take it out, such as the interval mode; the reviewer judges each. |
| OUT-004 | OBJ-002 | REQ-013, CLM-001 | AC-014 | VER-010 | A test that compares MOD-12's vocabulary with a copy held in MOD-12 or in the test does not fail when the validator's side changes alone, and fails; one that compares an unrelated term of MOD-02 is failed by the reviewer's reading. A restore that leaves the copy at the moved path, or removes the record while the path stays, fails DEL-01-03's check; one that removes the path but leaves the record live fails it too. A copied term or loss of any other live D-9 record fails. |
| OUT-001 | OBJ-002 | REQ-016, CLM-003 | AC-015 | VER-012 | The reading covers the whole diff, OUT-002 to OUT-004 included. The owners come from section 15 and `Deliverables.csv`. The reviewer's reading establishes the boundary; no test does. |
| OUT-005 | OBJ-002, OBJ-005 | REQ-018, REQ-014 | AC-017 | VER-016 | A shared revision, incorrect attribution or assistant-cleared mark fails even when the content matches. |
| OUT-005 | OBJ-005 | REQ-018, REQ-019 | AC-018 | VER-017 | A snapshot that drops the intervening change or undoes only one document fails. The first run cannot establish crash survival. |
| OUT-005 | OBJ-001, OBJ-002, OBJ-005 | REQ-003, REQ-019 | AC-019 | VER-018 | Equal labels expose version substitution. The pack-only change detects a guard or recovery keyed only to model edits. |
