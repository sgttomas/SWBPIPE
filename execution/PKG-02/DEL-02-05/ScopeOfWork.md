---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-02-05
package_id: PKG-02
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-099]
package_objective_refs: [OBJ-009]
---

# The 1,000-node rack committed

## Purpose and Objective Traceability

Every measurement of speed and memory (PRD/REQ-033) uses one model: "an
invented pipe rack of 1,000 nodes with bends, committed to the repository, in
which under its loads some gaps close, some rests lift off and some friction
supports slide. It is solved for one sustained case, two operating cases and
the three differences between them" (`docs/PRD.md` §7). This piece of work
puts that rack in the repository, in the rebuilt model format, with a check
that solving it shows those three things happen (`Deliverables.csv`,
DEL-02-05). The pieces that measure speed and memory then measure this rack
and no other. They open the generated inputs unchanged, without a cached
solve, first through the model file and later through the project file.

The piece of work is DEL-02-05 in PKG-02, "Expected values and recorded
results", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 7, 15 and 16). It is of size S, in phase 3,
"second path", and its type is a test suite. It serves OBJ-009: the limits of PRD/REQ-033 on time, memory and
responsiveness "are met on the least machine, measured on the committed
1,000-node model as section 7 says" (section 4).
OBJ-009's own check, "Section 7's measurements on the least machine, with the
regression between", is carried by DEL-12-05 and DEL-10-07 (section 16); this
piece supplies the model they measure.

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-099 | The rack itself, committed, in the rebuilt model format: 1,000 nodes with bends; gaps, friction supports and rests that lift off; one sustained case, two operating cases and the three differences between them; and the check that under its loads some gaps close, some rests lift off and some friction supports slide. Measuring it is not this piece's (CLM-003). | OBJ-009 | `docs/PRD.md` §7; PRD/REQ-033 |

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- **The rack** is the invented 1,000-node pipe-rack model of `docs/PRD.md`
  §7. It comes from outside the repository: "The invented 1,000-node
  pipe-rack model, and the tools used for the PRD's measurements", held by
  "Agent 0, outside the repository, on the shared development host", for
  DEL-02-05 and DEL-10-07, standing "Invented. The rack is committed by
  DEL-02-05 with its generator; DEL-10-07 commits the measurement tools it
  uses, with nothing private in them" (section 7, NI-01).
- **The rebuilt model format** uses IF-02 (DEL-05-01) including the stated
  signed up axis and weight basis. The committed input opens as a model
  file under IF-15 (DEL-06-04). DEL-06-01 keeps that same input readable
  when storage changes to the project file.
- **The three cases** are the rack's one sustained case and two operating
  cases. **The three differences** are combinations of them; "A difference
  between two cases is an algebraic sum", and in a combination "Nothing is
  solved again" (section 3, "combination").
- **A support state** is how a support that can change state ended a case:
  "resting or lifted off, open or closed, holding, sliding or out of contact"
  (section 3, "support state"; PRD/REQ-023). A gap that **closes** ends a case
  closed; a rest that **lifts off** ends it lifted off; a friction support
  that **slides** ends it sliding.

Outputs:

- **OUT-001** — The rack, committed in the rebuilt model format. Planned location: `product/reference/`, which holds "The reference packages and benchmark models, the earlier version's recorded results, the new expected values and the committed rack (the pieces of work of PKG-02)" (`execution/PRODUCT_STRUCTURE.md` §13, Locations: outside the product, belonging to no part). Serves SOW-099.
- **OUT-002** — The rack's generator, adapted from the earlier version's 1,000-node rack generator (P-19c of `EarlierVersionAccount.csv`). Planned location: `product/reference/`. Serves SOW-099.
- **OUT-003** — The rack's property check: the rack solved, and its support states read. Planned location: `product/reference/`. Serves SOW-099.

Claims:

- **CLM-001** — Where the work lands and what is carried. DEL-02-05 lands in no part of the product: "none (reference data)" (section 15, Allocation). It defines no published entry (section 14), removes no departure from the order (section 13) and is in no order of section 15. One row of `EarlierVersionAccount.csv` names it: P-19c, "1,000-node rack generator", at `core/solver/performance_harness/rack/rack_model.py` at `a47e75ffc9`, disposition adapted ("moved with its history, then changed as the row says", section 11). What changes: "Produces the rack of section 7; its pressure-free profile goes" (serving PRD/REQ-033). At `a47e75ffc9` the generator has four profiles, `baseline-one-case-ex`, `linear-ex`, `nonlinear-ex` and `nonlinear-pf`; `nonlinear-pf` is the one on the pressure-free route (`rack_model.py:133-171`, `"route": "PF"` at `:151`). It writes the earlier version's model document, reading that document's version from `core/product_physics/src/model_format.rs` (`rack_model.py:59-70`, `:611-612`). The rest of `core/solver/performance_harness/`, and `core/solver/release_timing/`, are P-19b, disposition left, removed by DEL-01-06. No row of `ReferenceClassification.csv` names this piece: it uses no reference package.
- **CLM-002** — In phase 3, use IF-02, the generator comparison of DEL-01-02 and the exact route moved by DEL-03-01. Run the property check against the outcomes and states available at the head. Where the cases need an operating-condition use restored by DEL-03-13, it must be present for that check. DEL-03-09 supplies the three outcomes, separate cases and both axis sets as IF-06 develops. Repeat the state check on those records when available. DEL-03-03 gives each case its own operating condition through this generator in phase 4. Every measurement opens the committed inputs at its head. The phase 3 probe and subsequent regression belong to DEL-10-07, project storage checks to DEL-06-01 and final measurements with all capabilities to DEL-12-05 (sections 15 and 16).
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's: measuring the rack on the least machine (the probe of its open, solve time, peak memory and frame time, and the regression of its solve time and peak memory) is `DEL-10-07`'s, and section 7's measurements in full, the three differences and the sort, filter and search of the largest table among them, are `DEL-12-05`'s (section 16); opening the rack through the model file on first availability is `DEL-06-04`’s, retaining that path through the project format change and measuring the project file’s size and memory on the rack is `DEL-06-01`'s (section 16); forming the three differences by the rules of PRD/REQ-018 is `DEL-04-01`'s (section 16, DEL-10-07's row); solving each case with its own operating condition's temperature, pressure and contents, and giving the committed rack's cases each its own operating condition through the rack's generator, are `DEL-03-03`'s (section 11; section 16, DEL-03-03's row; `Deliverables.csv`, DEL-03-03); restoring the earlier version's uses of operating conditions on the kept route is `DEL-03-13`'s (`Deliverables.csv`, DEL-03-13); committing the measurement tools it uses is `DEL-10-07`'s (section 7, NI-01; section 16, DEL-10-07's row); updating the rack's generator when a later piece of work changes the form of the model's records is that piece's, as it updates the translator (`Deliverables.csv`, DEL-02-05: "a change to the records updates the generator as it does the translator"; section 15, "Shared things outside the product"; DL-50, A12); the definition of the model's records is `DEL-05-01`'s (section 14, IF-02); moving the solver, and the published entry that solves a case, are `DEL-03-01`'s (section 14, IF-06); turning the solver's findings into plain outcomes and support states is `DEL-03-09`'s (`Deliverables.csv`); checking generated files against their generators is `DEL-01-02`'s (section 16; PRD/CON-04); the scans for protected standards content and private data are `DEL-01-05`'s; removing the rest of the performance harness and the release timing (P-19b, left) is `DEL-01-06`'s (`EarlierVersionAccount.csv`).
- **CLM-004** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): it lands in no part section 15 names among the parts that comparison travels with, and section 16 gives it none. Its check compares no computed number with an expected one; it reads support states. It sets no tolerance or threshold. Where a solved result is held to an expected value, PRD/CON-02's rule is the criterion, and PRD/CON-01's test is unchanged (section 19, "Tolerances"; DL-50); this piece applies neither.

Not settled by the sources, and stated here as such:

- Which case of each pair is subtracted from which, in the three
  differences. `docs/PRD.md` §7 says "the three differences between them".
- In which of the three cases each of the three properties must show,
  whether "some" means more than one, and whether it also means "not all".
  AC-004 asks for at least one of each, the least the word can mean; a
  rack with one of each is not thereby shown to be what `docs/PRD.md` §7
  describes.
- What the two operating cases differ by, within what the kept route solves
  by phase 3 (REQ-009).
- How the rack names which case is sustained and which are operating.
- P-19c says the generator's pressure-free profile goes; it does not say
  whether its other three profiles stay.
- Whether NI-01's model, in the rebuilt format, is exactly what the adapted
  generator writes, and which governs if they differ.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The rack is an invented pipe rack of 1,000 nodes with bends, among whose supports are gaps, friction supports and rests that lift off. Source: SOW-099; `docs/PRD.md` §7 ("an invented pipe rack of 1,000 nodes with bends"; "some gaps close, some rests lift off and some friction supports slide"); PRD/REQ-033 ("A model of 1,000 nodes, with gaps, friction and lift-off among its supports"); section 7, NI-01.
- **REQ-002** — The rack is committed to the repository in the rebuilt model format, and the product reads it as it reads any model in that format, with no reader of its own. It contains inputs only, ready to open unchanged with no stored result or cached solve. Source: `Deliverables.csv`, DEL-02-05 ("in the repository in the rebuilt model format"); section 6, F-05 ("DEL-02-05 commits it in the rebuilt format"); `docs/PRD.md` §7 ("committed to the repository"); section 14, IF-02; section 16, "What follows it", item 2 (DEL-10-07 "opens the committed rack").
- **REQ-003** — The rack holds one sustained case, two operating cases, and three differences, each the difference between two of those three cases. Source: SOW-099; `docs/PRD.md` §7 ("It is solved for one sustained case, two operating cases and the three differences between them"); section 3 ("combination": "A difference between two cases is an algebraic sum").
- **REQ-004** — Under its loads, solving the rack shows some gaps closing, some rests lifting off and some friction supports sliding, and the property check shows it by solving the three cases and reading the support states the solve reports. Each of the three cases solves. Source: SOW-099; `docs/PRD.md` §7; PRD/REQ-033 ("is solved"); PRD/REQ-031 (the three outcomes); `Deliverables.csv`, DEL-02-05 ("with a check that under its loads some gaps close, some rests lift off and some friction supports slide"); section 16, DEL-02-05's row ("solving it, some gaps close, some rests lift off, some friction supports slide"; observes "support states"). The differences are not solved (section 3, "combination"), so the check reads the states of the three cases.
- **REQ-005** — Every value in the rack is invented. It holds no protected standards content and no private data. Source: `docs/PRD.md` §7 ("an invented pipe rack"); section 7, NI-01 ("Invented"); PRD/CON-05.
- **REQ-006** — The rack is one model: the rack NI-01 names is the one committed, the adapted generator produces it, and the committed file is what the generator writes, checked against the generator and kept correct by no hand. A later change to the form of the model's records updates the generator, as it updates the translator, and the generator comparison then fails a committed rack the generator no longer writes. Source: `Deliverables.csv`, DEL-02-05 ("produced by its generator and checked against it, so that a change to the records updates the generator as it does the translator"); section 16, DEL-02-05's row ("The committed rack produced by its generator in the rebuilt model format and checked against it (DEL-01-02)"); DL-50, A12; `docs/PRD.md` §7 ("One model is used for every measurement"); section 7, NI-01 ("The rack is committed by DEL-02-05 with its generator"); P-19c of `EarlierVersionAccount.csv` ("Produces the rack of section 7"); PRD/CON-04 ("Generated files are checked against their generators. Nothing is kept correct by hand"); DEL-01-02/REQ-005.
- **REQ-007** — The generator is moved with its history from `core/solver/performance_harness/rack/rack_model.py` into `product/reference/` and changed only there: it produces the rack of section 7, in the rebuilt model format, and its pressure-free profile goes. Source: P-19c of `EarlierVersionAccount.csv`; PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"); `Deliverables.csv`, DEL-02-05; `execution/PRODUCT_STRUCTURE.md` §13, Locations.
- **REQ-008** — DEL-02-05 shall perform no act owned by another deliverable: the acts named in CLM-003 belong to `DEL-10-07`, `DEL-12-05`, `DEL-06-04`, `DEL-06-01`, `DEL-04-01`, `DEL-03-03`, `DEL-03-13`, `DEL-05-01`, `DEL-03-01`, `DEL-03-09`, `DEL-01-02`, `DEL-01-05` and `DEL-01-06`; each is cited to its owner in CLM-003. Source: decomposition section 15, Allocation; section 16; `Deliverables.csv`; `EarlierVersionAccount.csv`.
- **REQ-009** — The rack's cases use only what the kept route solves by phase 3, the uses of operating conditions DEL-03-13 restores among them. Each case's own operating condition is not given by this piece: DEL-03-03 adds it, through this piece's generator, when it lands. Source: `Deliverables.csv`, DEL-02-05 ("its cases use only what the kept route solves by phase 3, the uses of operating conditions DEL-03-13 restores among them, and each case's own operating condition is added when DEL-03-03 lands"); section 16, DEL-02-05's and DEL-03-03's rows; `Deliverables.csv`, DEL-03-03; DL-50, point 6.

- **AC-001** — Read through the product's own reading of the model records, the committed rack has exactly 1,000 nodes and at least one bend, and among its supports at least one gap, one friction support and one rest that lifts off. Verified by VER-001.
- **AC-002** — The committed rack is read by the same reading of the model records by which the translated reference models are read, and no code reads the rack alone. Opening the committed file through the model-file path gives the same canonical inputs, identities and hash and no results. Repeat that comparison through the project store when it replaces the model-file path. Verified by VER-001.
- **AC-003** — Read the same way, the rack holds one case named sustained and two named operating, and three combinations, each the algebraic sum of a distinct pair of those three cases with the factors one and minus one. Verified by VER-001.
- **AC-004** — Each of the rack's three cases, solved by case solving (IF-06), solves on the exact route, with any warning named, and the support states reported for the three cases include at least one gap closed, at least one rest lifted off and at least one friction support sliding. Verified by VER-002 and VER-003.
- **AC-005** — Every value in the generator and the committed rack is invented: none comes from a library, a supplier, a published standard or a project. Verified by VER-004.
- **AC-006** — The committed rack is, byte for byte, what the generator writes, and the generator comparison of DEL-01-02 holds it: it fails, naming the file, when the committed rack is edited by hand. Verified by VER-005.
- **AC-007** — The committed rack is NI-01's model in the rebuilt model format. Verified by VER-006.
- **AC-008** — The generator at its place in `product/reference/` has a history that `git log --follow` traces to `core/solver/performance_harness/rack/rack_model.py` at `a47e75ffc9`. Verified by VER-007.
- **AC-009** — The generator has no profile on the pressure-free route, the one `nonlinear-pf` was at `a47e75ffc9`. Verified by VER-008.
- **AC-010** — The work contains none of the acts CLM-003 gives to other pieces of work. Verified by VER-009.
- **AC-011** — At this piece's head, before DEL-03-03 lands, each of the rack's three cases solves through case solving (IF-06), and no case carries an operating condition in a use other than those DEL-03-13 restores. Verified by VER-002 and VER-010.

## Production and Verification Method — Praxeology

Choices that define the product:

- The rack is generated, and the committed file is the generator's output
  (REQ-006). It is reference data, not product code: it lands in no part
  (section 15).
- The property check observes what the solve reports, not what the rack
  holds: a gap in the model is not a gap that closed. It is cheap, about 30
  seconds (section 16, DEL-02-05's row), so it can run on every change that
  bears on it.
- The check compares no number with an expected value, so no criterion of
  agreement is needed or set (CLM-004).
- This is a change to reference data (`AGENTS.md`, Verification; section 15,
  "none (reference data)"). The author adds VER-002 and VER-003 as the
  targeted regression check, with VER-005. The reviewer runs the decisive
  comparison at the reviewed head: the generator run again and its output
  compared with the committed rack (VER-005), and the property check with its
  controls (VER-002, VER-003).

- **VER-001** — Executable check (observes the committed rack as the product's own reading of the model records returns it, the reading the translated reference models also go through): counts its nodes (1,000 exactly), its bends, and its gaps, friction supports and rests that lift off (at least one each); finds one case named sustained, two named operating, and three combinations, each the algebraic sum of a distinct pair of the three cases with factors one and minus one; and a search of the code finds no reader of the rack alone. Compare the canonical inputs, identities and hash after opening the exact committed file in a fresh session with the generated inputs. Check the absence of results and of any solve on open. Reject a changed load or attached solve even if every count matches. Repeat on the project format transition in DEL-06-01.
- **VER-002** — Executable check (observes the outcome and support states case solving reports for each of the rack's three cases, read from the solve's output and not from the model): each case solved, or solved with a named warning, and across the three cases at least one gap closed, one rest lifted off and one friction support sliding, each reported by its support. Start a fresh solve from the opened inputs and repeat against the independent case outcomes when DEL-03-09 supplies them.
- **VER-003** — Executable check (the control of VER-002, on copies of the committed rack the check makes when it runs): for each of the three properties in turn, a copy in which the supports of that kind are kept but changed so that none can end in that state, all else unchanged, makes VER-002 fail naming that property.
- **VER-004** — Judgment by the independent reviewer (reads the generator's inputs and the committed rack, and names any value that comes from a library, a supplier, a published standard or a project), with DEL-01-05's scans run on the change where they exist.
- **VER-005** — Executable check (DEL-01-02's generator comparison, observing the committed rack against the generator's output): passes on the rack as the generator writes it, and fails naming the file on a copy edited by hand.
- **VER-006** — Comparison with a named reference (NI-01's invented rack, held by Agent 0 outside the repository): Agent 0 compares, after each is read into the same form, every engineering input of the committed rack with NI-01's model, taken from all that the two hold and not from a list of fields: nodes, elements, materials and their properties, sections, supports and their settings, loads, cases, differences and the model's settings among them; anything one holds and the other lacks, and any value that differs, is named; only the file's format, and the origin the records hold with each entered value (IF-02), are set aside.
- **VER-007** — Executable check (observes `git log --follow` on the generator at its place in `product/reference/`): its history reaches `core/solver/performance_harness/rack/rack_model.py` at `a47e75ffc9`.
- **VER-008** — Judgment by the independent reviewer (reads the generator against `rack_model.py` at `a47e75ffc9`, and names any profile left that produces a model for the pressure-free route).
- **VER-009** — Judgment by the independent reviewer (reads the pull request's diff against CLM-003 and names any act that belongs to another piece of work).
- **VER-010** — Judgment by the independent reviewer (reads each case of the committed rack and the generator against the uses of operating conditions DEL-03-13 restores, as DEL-03-13's scope states them, and names any case that carries its own operating condition beyond them).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is less: one generator, one committed rack, one check that reads only the support states the criterion names, with the earlier generator carried rather than a second one written. That may never be gained by a rack that is not the one model every measurement uses, by a check that reads the model instead of the solve, or by a committed file kept correct by hand.
- **AX-002** — Better is a faster property check, so it can run on every change that bears on it. That may never be gained by solving a smaller model than the committed rack, or by fewer cases than its three.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-009 | REQ-001, REQ-002, REQ-003 | AC-001, AC-002, AC-003 | VER-001 | The counts and the case set come from `docs/PRD.md` §7 and PRD/REQ-033, not from the rack. A rack in a format the records' own reading cannot read fails to load; one read by a reader of its own fails the search. An input changed during opening or a cached solve fails even if the support-state check would pass. A rack of 999 or 1,001 nodes, without a support family, or with the earlier `nonlinear-ex` case set (one operating case alone) fails. Which case is subtracted from which is not settled (ontology) and not examined. |
| OUT-003 | OBJ-009 | REQ-004 | AC-004 | VER-002, VER-003 | VER-002 reads fresh results before and after the transition to per-case outcomes, so a check that counts supports in the model fails it; a case that refuses fails it. VER-003 keeps each kind of support and stops only its change of state, so a check that passes on presence, or on any one property, fails the control. In which case each property must show is not settled (ontology); the check reads the three cases together. |
| OUT-001 | OBJ-009 | REQ-005 | AC-005 | VER-004 | Whether a value is invented is judged by a reviewer reading the generator's inputs; a scan recognises only the forms it holds. |
| OUT-001 | OBJ-009 | REQ-006 | AC-006 | VER-005 | The generator is run again, so a committed rack that differs from its output, or is edited by hand, fails by name; after a later change to the records updates the generator, a rack not written again fails the same way. |
| OUT-001 | OBJ-009 | REQ-006 | AC-007 | VER-006 | NI-01's model is outside the repository and held by Agent 0, so only Agent 0, or one given it, can compare; a reviewer without it cannot. Which governs if NI-01's model and the generator's output differ is not settled (ontology). |
| OUT-002 | OBJ-009 | REQ-007, CLM-001 | AC-008 | VER-007 | A generator written afresh in `product/reference/` has no history reaching `a47e75ffc9` and fails; finding the code in its new place is not enough. |
| OUT-002 | OBJ-009 | REQ-007, CLM-001 | AC-009 | VER-008 | The pressure-free profile is identified at `a47e75ffc9` (`rack_model.py:150-151`). Whether the other three profiles stay is not settled (ontology) and not examined. |
| OUT-001 | OBJ-009 | REQ-008, CLM-003, CLM-004 | AC-010 | VER-009 | The owners come from section 15, section 16, `Deliverables.csv` and `EarlierVersionAccount.csv`. The reviewer's reading establishes the boundary; no test does. |
| OUT-001 | OBJ-009 | REQ-009, CLM-002 | AC-011 | VER-002, VER-010 | VER-002 at this piece's head fails a rack whose case the phase-3 kept route refuses; VER-010 fails a rack that gives a case its own operating condition beyond DEL-03-13's uses, which a solve that does not refuse it would let through. What else the two operating cases differ by is not settled (ontology) and not examined. |
