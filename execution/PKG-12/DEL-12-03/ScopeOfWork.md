---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-12-03
package_id: PKG-12
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-225]
package_objective_refs: [OBJ-007, OBJ-014]
---

# Notes on the theory

## Purpose and Objective Traceability

SWBPIPE's mechanics are open: "Anyone can read how a number was computed, and
the results can be checked independently in another program" (`docs/PRD.md`
§1). The first release comes "with a user guide and notes on the theory it
implements" (`docs/PRD.md` §9). This piece of work writes those notes: "Notes
on the theory set out how every number is computed, so anyone can read it"
(`Deliverables.csv`, DEL-12-03). Before publication the reviewer repeats the
formula trace at the release candidate the owner names (§16).
The notes set out SWBPIPE's own open mechanics,
in the project's words, and hold to the product's other half of the same
principle, "protect the standards" (`docs/PRD.md` §1): they reproduce and
interpret no published code or standard, and claim no code compliance.

The piece of work is DEL-12-03 in PKG-12, "Release and fitness for use", of
the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 15 and 16). It is in phase 5, release, of size
M, of type documentation.

| Scope item | What this piece contributes | Objectives | PRD |
|---|---|---|---|
| SOW-225 | "The first release has notes on the theory it implements, so that anyone can read how a number was computed." The notes, setting out how every number SWBPIPE computes is computed, each formula traced to the code that computes it. | OBJ-007, OBJ-014 | `docs/PRD.md` §9; `docs/PRD.md` §1 |

Its objectives (decomposition section 4):

- **OBJ-007**: "Solver results agree with the independent expected values of
  the reference packages and benchmark models that carry over, and anyone can
  read how a number was computed." This piece contributes the last clause
  only. DEL-02-01 supplies the comparison. DEL-03-01 and each piece that
  first makes a reference solvable apply it. DEL-02-02 carries the existing
  references and DEL-02-03 and DEL-02-04 supply new independent values
  (§16, OBJ-007).
- **OBJ-014**: "The first release is a signed and notarized macOS application
  for macOS 15 or later on Apple silicon, with a user guide and notes on its
  theory, built so that Windows is not made harder." Its check, "A signed and
  notarized build on macOS 15; the guide and notes reviewed", is carried by
  DEL-12-01 to DEL-12-03 (section 16); this piece carries "the notes
  reviewed".

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this
piece's own:

- **The notes** are the notes on the theory SWBPIPE implements (`docs/PRD.md`
  §9), at `product/docs/theory/` (`execution/PRODUCT_STRUCTURE.md`,
  Locations: "The notes on the theory (DEL-12-03)").
- **A number SWBPIPE computes** is a value SWBPIPE gives the person that it
  computed, as against a value the person or the assistant entered, which
  SWBPIPE does not compute and takes from no published standard
  (PRD/REQ-002).
- **A way of computing** a number: where the code computes one kind of number
  differently by element, by support, by section or for a single case and a
  combination, each is a way of computing it. "How every number is computed"
  (`Deliverables.csv`) is set out for each way.
- **The work's head** is the commit of the pull request that carries the
  notes, as reviewed.
- **The release candidate** is the exact revision the owner names for
  release, examined before publication (§16). The notes must still describe
  that revision's computations (SOW-225). Naming the candidate and
  publishing a release are the owner's acts.

**The population.** "Every number" (`Deliverables.csv`) is the numbers the
PRD asks SWBPIPE to compute, listed here with the clause that asks for each,
together with every other kind of number SWBPIPE gives the person at the
work's head or the release candidate. Each examination starts from the
corresponding code and the following list.

1. How a case is solved, on which every number of a case rests: the
   stiffness of each element PRD/REQ-001 names (straight pipe, bend, tee or
   branch, reducer, valve, flange, expansion joint, rigid element), with the
   flexibility and stress intensification factors the person entered
   (PRD/REQ-002); the assembled system and its solution; the support laws of
   PRD/REQ-020 (anchors, guides, line stops, rests that lift off, gaps,
   friction, linear springs, variable springs, constant-effort hangers),
   along any direction; springs acting as designed, locked or left out, and
   friction acting or not, per case (PRD/REQ-016); how the state each
   support ends in is found (PRD/REQ-023); a case solved on another case's
   lifted rests (PRD/REQ-017). Explain individual friction overrides,
   loss of contact, one-dimensional friction under physical confinement and
   the in-plane resultant otherwise. A snubber acts only in a marked case.
   Explain the starting position without the specified occasional
   loads or snubbers, and the full second step (PRD/REQ-021).
2. The loads of a case (PRD/REQ-010): the weight of pipe, contents,
   insulation, lining, coating and components; internal pressure, with its
   lengthening of the pipe as an option; temperature; forces and moments at
   a point; imposed movement and rotation at supports and anchors; wind,
   varying with elevation; seismic load as an equivalent static
   acceleration; with the operating conditions and the hydrostatic test case
   (PRD/REQ-012). Show independent test pressure and contents, temperature
   when applicable and explicit reuse. Explain how the signed up axis fixes
   gravity and elevation, how the chosen bare weight and mass are related,
   and how gravity and seismic inertia count each layer and applicable
   contents once. Include forces and moments within a span.
3. Displacements and rotations, forces and moments at both ends of every
   member, the load on every support, and any magnitude shown for these
   quantities (PRD/REQ-040, PRD/REQ-044, PRD/REQ-018). Explain transformations
   between model and local axes for member actions and support loads, the
   body and end, axes and signs, including tension and positive torsion
   (PRD/REQ-046). Keep locked and left-out states distinct from true zero.
4. The stress parts (PRD/REQ-044): the hoop, radial and longitudinal stress
   from pressure; the axial stress, taken from the forces without the
   pressure; the bending, torsional and shear stress; the total longitudinal
   stress; the bending stress with the person's intensification factors
   applied as well as without; each at both ends of every member and where
   it is greatest along it, on the nominal section and on the section
   reduced by the corrosion allowance and mill tolerance the person entered.
   Distinguish wall membrane stress Nw/As, axial stress excluding pressure,
   longitudinal pressure stress and the total counting pressure once.
   Explain the section, signed actions, position and side used in recovery,
   including the bend search and the absence of stresses without a pipe section.
5. Combinations (PRD/REQ-011, PRD/REQ-018). Apply each factor at a common
   place on the same section in the reported axes. Algebraic sums combine
   signed components and recover resultants from them through the same
   formulas as single cases. Absolute sums and square roots of sums of
   squares combine each quantity independently. Explain how the greatest
   value and its place are found from combined values, including between
   samples and on both sides of jumps, without another solve. Declared
   envelopes require all named operands and identify each extreme's
   source (PRD/REQ-013, PRD/REQ-030). Distinguish the automatic support
   summary over available loads, with its sources and omissions
   (PRD/REQ-045). Mixed sources do not imply simultaneous loads.
6. Hanger sizing (PRD/REQ-022): the load with the hanger held rigid, the
   travel with that load applied in the cases named, and the variation in
   load with a selected hanger in place.
7. The totals of PRD/REQ-094: the weight of the system and its centre of
   gravity, empty and with the contents of each operating condition and of
   the test; and for each solved case the sum of the support loads beside
   the sum of the loads applied, as forces along the model's axes and as
   moments about one stated point. Trace weight and centre of gravity to
   the same resolved weights as the loads. Trace the applied totals to
   contributions recorded for the solved case, including point and eccentric
   forces at their application points and applied couples. Count the acting
   snubber's reaction and its moment once on the support side.
8. Conversion between SI and US customary units (PRD/REQ-005).
9. A rule pack's evaluation (PRD/REQ-050): unit-aware arithmetic with powers
   and roots, conditions, minimum and maximum, interpolation and table
   lookup, and the outcome, only for complete inputs, as within or
   exceeding the person's limit
   (PRD/REQ-052).
10. The difference between CAEPIPE's values and SWBPIPE's for the same nodes,
    members, ends, supports and cases (PRD/REQ-063). Explain matching the
    state, solve and applicable export, unit and axis transformations and
    subtraction order. Give arithmetic only
    (PRD/REQ-062).
11. The distances and lengths the setup step compares with the person's
    limits (PRD/REQ-093), and, at the import of a layout, a bend's radius
    determined by its points and the joining of ends within a distance
    (PRD/REQ-066).

What the PRD leaves out of the product is no part of the population:
dynamic analysis (`docs/PRD.md` §5), an equivalent stress formed by SWBPIPE
(PRD/REQ-044), and CAEPIPE's stresses (PRD/REQ-063). Nor is the rule by
which a solved result is held to an expected value (PRD/CON-02, which
PRD/CON-03 makes the standard): it is how the project's checks judge
SWBPIPE's numbers, not a number SWBPIPE computes and gives the person, and
the sources of this piece (SOW-225; `Deliverables.csv`, DEL-12-03) ask the
notes for the second only.

Outputs:

- **OUT-001** — The notes, at `product/docs/theory/` (`execution/PRODUCT_STRUCTURE.md`, Locations, outside the product and belonging to no part), setting out how every number of the population is computed, in each way the code computes it. Serves SOW-225.

Claims:

- **CLM-001** — DEL-12-03 is phase 5 documentation outside product parts (§§10, 15). It defines no published entry and removes no departure. No §15 order names it. The complete trace runs at the reviewed head and the reviewer repeats it at the release candidate the owner names before publication (§§16, 19).
- **CLM-002** — The notes under `docs/theory/` at `a47e75ffc9` are evidence only (§1). No row of `EarlierVersionAccount.csv` carries them. This work describes the theory implemented by the rebuilt product under `product/docs/theory/`.
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's. How each number is computed, in the code, and any change to it, is the piece's that the scope item for that number names (`ScopeLedger.csv`): `DEL-03-01` (the kept solver: elements, the assembled system, supports' laws, pressure, temperature, point loads, imposed movement, seismic load; and units), `DEL-03-02` and `DEL-03-12` (ordinary computation and publication, including point loads within a span), `DEL-03-13` and `DEL-03-03` (operating conditions; support behaviour per case and the hydrostatic test case), `DEL-03-04` (friction and supports along any direction), `DEL-03-05` (snubbers), `DEL-03-06` (a case on another's lifted rests), `DEL-03-07` (resolved weights, generated contributions, wind and the applied load basis for each solved case), `DEL-03-08` (stress recovery for cases and algebraic sums), `DEL-03-09` (case outcomes, support states and axes), `DEL-03-10` (hanger sizing), `DEL-04-01` (combinations), `DEL-04-02` (envelopes and automatic support extrema), `DEL-05-05` (the setup step's findings, and the weight and centre of gravity), `DEL-07-01` (result kinds, declared through IF-05), `DEL-07-02` (the support table across cases, the sums of support loads and applied loads, axes and signs where they are read), `DEL-08-01` (the rule language and its evaluation), `DEL-09-03` (CAEPIPE's results side by side) and `DEL-09-04` (the import of a layout). That the solver's results agree with independent expected values, held by PRD/CON-02's rule, is shown through `DEL-02-01`'s one comparison, which applies that rule (DEL-02-01/REQ-014; `Deliverables.csv`, DEL-02-01), by `DEL-03-01`, which runs every carried package and benchmark the moved solver solves (DEL-03-01/REQ-004; `Deliverables.csv`, DEL-03-01), and by each piece that first makes a package solvable; the packages are carried by `DEL-02-02`, which runs nothing against product parts, and the new expected values are `DEL-02-03`'s and `DEL-02-04`'s (section 16, OBJ-007; DL-50); the comparison with the earlier version's recorded results is `DEL-02-01`'s, carried by the pieces section 15 names. The repository scans for protected standards content, compliance wording and text on CAEPIPE are `DEL-01-05`'s change checks. The content and repository scans for release sign-off remain the owner's. The user guide is `DEL-12-02`'s. Packaging the application is `DEL-12-01`'s. Retiring files assigned for removal once nothing new depends on them is `DEL-01-06`'s. The report's statement that it is not a statement of code compliance is `DEL-07-03`'s.
- **CLM-004** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): it lands in no part section 15 names among the parts that comparison travels with, and section 16 gives it none. It uses no reference package and computes no number. It compares no solved result with an expected value, so the rule of agreement PRD/CON-02 states does not apply to its checks; it copies none of that rule's numbers, and no tolerance or threshold. It changes no numerical meaning, reference data, persistence, permissions or export controls, and is no destructive operation (`AGENTS.md`, Verification), so it adds no targeted regression check.

Not settled by the sources, and stated here as such:

- Whether the notes are delivered inside the application or beside it.
  `docs/PRD.md` §9 says the first release comes with them; packaging is
  DEL-12-01's (`Deliverables.csv`) and publishing a release is the owner's
  (`AGENTS.md`, "The owner's"). REQ-007 holds of the notes at their location
  in the repository, which either reading satisfies.
- Whether the notes are shipped text in P-39a's sense, and so within the
  population of DEL-01-05's linter (DEL-01-05/AC-008, which DEL-01-05's scope
  also states as undecided). Protected standards content in them is refused
  either way (REQ-004; DEL-01-05/REQ-003).
- Whether any of the earlier version's notes (CLM-002) may be carried into
  `product/docs/theory/` with its history, or the notes are written afresh.
  No row of the account carries them. Every criterion here holds of the
  notes' content and location, which either reading can satisfy.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The notes set out how every number of the population is computed, in each way the code computes it, at the work's head and at the release candidate. Source: SOW-225; `Deliverables.csv`, DEL-12-03 ("set out how every number is computed"); `docs/PRD.md` §1; `docs/PRD.md` §9; section 4, OBJ-007.
- **REQ-002** — Each formula and procedure in the notes is traced to the code that computes it, at the work's head and again by the reviewer at the release candidate named by the owner before publication. That code computes what the notes say. The notes set out no computation SWBPIPE does not make, so nothing the PRD leaves out (ontology) is set out as computed. Source: section 16, DEL-12-03 (the reviewer repeats the full trace before publication); SOW-225 ("The first release has notes on the theory it implements"); section 19 ("the expensive run is made once at the end of the work").
- **REQ-003** — Anyone can read the notes: a reader who did not write them, and did not build the code, can tell from the notes alone what each number of the population is computed from and by what steps, at the work's head and at the release candidate. Source: SOW-225 ("so that anyone can read how a number was computed"); `Deliverables.csv`, DEL-12-03 ("so anyone can read it"); `docs/PRD.md` §1; section 16, OBJ-014 ("the guide and notes reviewed").
- **REQ-004** — The notes reproduce no published code or standard, and interpret none: no text, table, figure, example, commentary, formula or value taken from one, code-specific load combinations, allowables, stress intensification factors, flexibility factors and acceptance criteria among them. Source: `docs/PRD.md` §5 ("It does not ship, reproduce or interpret published codes and standards"); PRD/CON-05 ("No protected standards content and no user's private data enter the repository"); PRD/REQ-002; `docs/IP_AND_DATA_BOUNDARY.md` §3, which `AGENTS.md` ("Boundaries") makes governing.
- **REQ-005** — The notes say nothing that proclaims code compliance: they do not say that SWBPIPE, its results, the notes or a rule outcome certifies, approves, complies with or establishes compliance with any code, and a rule's outcome is set out only as within or exceeding the person's limit. Source: `docs/PRD.md` §2 ("It does not certify, approve or establish compliance with any code, and it never says that it does"); PRD/REQ-052; `AGENTS.md`, "Boundaries" ("SWBPIPE does not proclaim code compliance").
- **REQ-006** — The notes say nothing about how CAEPIPE performs or how closely the two programs agree; where they name CAEPIPE, they state file-format facts only. Source: PRD/REQ-062; PRD/CON-05; `docs/IP_AND_DATA_BOUNDARY.md` §6.2.
- **REQ-007** — The notes are at `product/docs/theory/`; the earlier version's notes at `docs/theory/` are not the notes. Source: `execution/PRODUCT_STRUCTURE.md`, Locations; decomposition section 1; CLM-002.
- **REQ-008** — DEL-12-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-03-01`, `DEL-03-02`, `DEL-03-12`, `DEL-03-13`, `DEL-03-03`, `DEL-03-04`, `DEL-03-05`, `DEL-03-06`, `DEL-03-07`, `DEL-03-08`, `DEL-03-09`, `DEL-03-10`, `DEL-04-01`, `DEL-04-02`, `DEL-05-05`, `DEL-07-01`, `DEL-07-02`, `DEL-08-01`, `DEL-09-03`, `DEL-09-04`, `DEL-02-01`, `DEL-02-02`, `DEL-02-03`, `DEL-02-04`, `DEL-01-05`, `DEL-12-02`, `DEL-12-01`, `DEL-01-06` and `DEL-07-03`; each is cited to its owner in CLM-003. A difference the trace finds between what the notes would say and what the code computes is set out as the code computes it; where the code departs from its own scope, that is a finding reported to the piece that owns the code (`AGENTS.md`, "How the work is organised"). Source: decomposition section 15, Allocation ("none (documentation)"); `ScopeLedger.csv`; section 16.

- **AC-001** — For every member of the population (each of the eleven entries the ontology lists, each kind of result declared through IF-05, and each other kind of number SWBPIPE gives the person), in each way the code computes it, the notes set out how it is computed, at the work's head and at the release candidate; a member the notes do not set out is named. Verified by VER-002 and VER-007.
- **AC-002** — Every formula and procedure in the notes is traced to the code that computes it, at the work's head and again by the reviewer at the release candidate named by the owner before publication. That code computes what the notes say, in its terms, factors, signs, units and conditions; a formula that differs from the code, or that no code computes, is named. Verified by VER-001 and VER-007.
- **AC-003** — A reader who did not write the notes or build the code accounts, from the notes alone, for every member of the population, what it is computed from and by what steps, and each account agrees with the code, at the work's head and at the release candidate. Verified by VER-003 and VER-007.
- **AC-004** — The notes hold nothing reproduced from a published code or standard and no interpretation of one. Verified by VER-004.
- **AC-005** — The notes hold no statement that SWBPIPE, its results, the notes or a rule outcome certifies, approves, complies with or establishes compliance with a code, and set out a rule's outcome only as within or exceeding the person's limit. Verified by VER-004.
- **AC-006** — The notes hold nothing about how CAEPIPE performs or how closely it and SWBPIPE agree; what they say of CAEPIPE is file-format fact. Verified by VER-004.
- **AC-007** — The notes examined under AC-001 to AC-006 are the files under `product/docs/theory/` at the work's head, and none is under `docs/`. Verified by VER-005.
- **AC-008** — The work contains none of the acts CLM-003 gives to other pieces of work, and changes no file of a part of the product. Verified by VER-006.

## Production and Verification Method — Praxeology

Choices that define the product:

- The notes follow the code: they set out how SWBPIPE computes each number
  at the work's head and at the release candidate, not how it ought to
  (REQ-002; REQ-008). Whether the
  code computes rightly is shown by the expected values and the comparison
  with recorded results, which other pieces carry (CLM-003, CLM-004).
- When the work may start: in phase 5 (section 10); no order of section 15
  names it, and the sources say no more. AC-001 to AC-003 can pass only at a
  head where the code of every member of the population has landed; the
  pieces that write that code are in phases 2 to 4 (section 10).
- AC-004 to AC-008 and the head portions of AC-001 to AC-003 can be
  examined on the pull request (VER-001 to VER-006). Before publication the
  independent reviewer repeats the full formula trace at the release
  candidate named by the owner (§16, VER-007). The candidate portions of
  AC-001 to AC-003 remain open until that examination. A new candidate
  requires the check at its own revision.
- Before the pull request merges, its author makes the trace and the
  completeness count, and records in the pull request what was examined and
  what it showed (`AGENTS.md`, Verification). The reviewer repeats them
  (VER-001, VER-002); no agent approves its own work (`AGENTS.md`, How agents
  are organised).
- A judgment can pass a reviewer who did not look. VER-001 and VER-004 each
  carry a control: discrepancies or items another agent has planted in a
  copy of the notes, which the reviewer is not told of and must name.
  VER-003's reader is first given a copy with one member's computation
  removed, and must name it as one it cannot account for. Every
  planted item is invented; none is taken from a published code or
  standard, or from anything that evaluates CAEPIPE (REQ-004; REQ-006).

- **VER-001** — Judgment by the independent reviewer of the pull request (an agent that did not write the notes), at the work's head: for each formula and procedure in the notes, reads the code that computes it and confirms it computes what the notes say, in terms, factors, signs, units and conditions, naming each formula that differs or that no code computes; as a control, the reviewer is first given a copy of the notes into which another agent has put changes the reviewer is not told of (a changed sign, a changed factor, a dropped term) and names each.
- **VER-002** — Judgment by the independent reviewer, at the work's head, taking the population before reading the notes, from three sources: the eleven entries of this scope's ontology, each kind of result declared through IF-05 (MOD-04's extension point), and the code that computes each number the window, the report, a results CSV and the assistant's tools give the person, with each way the code computes a kind differently (by element, support, section, or single case and combination); then names each member the notes do not set out.
- **VER-003** — Judgment by a reader (a fresh agent that wrote none of the notes and built none of the code, and is given none of the author's conclusions), commissioned by the author or the reviewer and started by whoever may start agents (`AGENTS.md`, How agents are organised), given only a copy of `product/docs/theory/`, who writes for each member of the population what it is computed from and by what steps, naming for each account the passages of the notes it rests on; as a control, the reader is first given a copy from which another agent has removed one member's computation, without saying which, and a reader who does not name that member as one it cannot account for fails the control and its reading is not used; the independent reviewer reads the reader's own return, compares each account with the passages it names and with the code at the work's head, and names each member the reader could not account for, accounted for from anything but the passages it names, or accounted for otherwise than the code computes it.
- **VER-004** — Executable check (observes DEL-01-05's repository scans on the change that adds the notes: they pass) and Judgment by the independent reviewer (reads every note for text, tables, figures, examples, commentary, formulas or values reproduced from a published code or standard, an interpretation of one, a statement that SWBPIPE, its results, the notes or a rule outcome certifies, approves, complies with or establishes compliance with a code, and anything on how CAEPIPE performs or how closely the two agree; as a control, names each invented item of these kinds another agent has planted in a copy the reviewer is not told of).
- **VER-005** — Executable check (observes the repository at the work's head): the files VER-001 to VER-004 examined are those under `product/docs/theory/`, and the change adds or changes no note under `docs/`.
- **VER-006** — Executable check (observes the pull request's changed paths: none lies in the location of a part of the product, `execution/PRODUCT_STRUCTURE.md`, Locations) and Judgment by the independent reviewer (reads the diff against CLM-003 and names any act that belongs to another piece of work).
- **VER-007** — Judgment by the notes' independent reviewer before publication at the exact release candidate named by the owner (§16). Identify the candidate revision and compare its product and theory paths with the reviewed head using `git diff`. Rebuild the complete population by VER-002 and repeat VER-001 for every formula and procedure at the candidate under their original controls, even with an empty diff. Record each passage and the corresponding computation, including the conditions, units, terms, factors and signs checked. Name every missing, extra or inconsistent computation. Repeat VER-003 with its control for each formula or procedure in a changed note and each new or affected member, including indirect changes to its calculation. Check unchanged accounts against the candidate population. Without the named candidate and complete trace the candidate checks cannot pass.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer words for the reader: each computation set out once, where every number that rests on it can point to it, so that a reader reaches how a number was computed by the shortest path. That may never be gained by leaving a member of the population unexplained, or by a formula that differs from the code.
- **AX-002** — Better is notes in the project's own words and symbols, built from open mechanics, that a reader can follow without any published code to hand. That may never be gained by reproducing or interpreting a published code or standard, or by a word that claims compliance.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-007, OBJ-014 | REQ-001, CLM-001 | AC-001 | VER-002, VER-007 | The population comes from the PRD, from IF-05's declarations and from the code, never from the notes, so notes that explain well what they cover but leave out a kind (the totals of PRD/REQ-094, say) fail by name. Counting each way of computing makes notes that set out the bending stress of a straight pipe only, where the code computes a bend's differently, or the nominal section only, fail. Kinds the code computes and the PRD does not name are found from the code, so the eleven entries are a floor. A member the notes themselves call not applicable counts as not set out, unless the ontology's list of what the PRD leaves out names it. A kind added after the work's head is found by VER-007 at the owner-named release candidate and fails if the notes do not set it out. |
| OUT-001 | OBJ-007, OBJ-014 | REQ-002, CLM-001 | AC-002 | VER-001, VER-007 | Section 16's trace, made against the code at the work's head and not at an earlier commit. Notes that cite code for each formula, where the code computes something else (a sign, a factor, a missing term), fail by the reviewer's reading, not by the citation's existing; notes that set out a computation no code makes (dynamic analysis, an equivalent stress) fail. The planted control shows the reading can fail; a reviewer who names none of the planted changes fails the check. A sign reversed in a note or in the implementing code fails the repeated trace. Require the reviewer’s complete passage-to-code comparison at the owner-named candidate even when neither file changed. A diff alone or a trace at a different revision fails. |
| OUT-001 | OBJ-007, OBJ-014 | REQ-003 | AC-003 | VER-003, VER-007 | The reader has the notes and nothing else, so notes that point to code (a path and a function) without setting out the computation leave it without an account and fail; an account the reader takes from the code, by following such pointers, rests on no passage of the notes that sets the computation out, and the reviewer, reading the reader's own return against the passages it names, does not count it. A reader that fills gaps from its own knowledge of mechanics accounts for the member removed in the control copy and is not used, and an account whose steps are not in the passages it names is not counted. Good notes read by a fresh agent given only the notes pass: each account names the passage it comes from and agrees with the code. Formulas with undefined terms fail; notes that read well but mislead fail when the reader's account is compared with the code. The reader is taken through every member, not a sample, and again at the release candidate for every new or affected member and every formula or procedure in a changed note (VER-007). |
| OUT-001 | OBJ-014 | REQ-004 | AC-004 | VER-004 | The scans show only that they find none of the forms they recognise; the reviewer's reading establishes the absence, and the planted control shows the reading can fail. Notes that give a published code's stress intensification or flexibility formula as a reference, or say which of SWBPIPE's numbers a code's check uses, fail. |
| OUT-001 | OBJ-014 | REQ-005 | AC-005 | VER-004 | A sentence saying the stresses satisfy a code, or a rule outcome described as pass or fail, fails by the reviewer's reading and, where the scan recognises it, by DEL-01-05's scan; the planted control shows the reading can fail. Stating that the person's own rule pack gives within or exceeding passes. |
| OUT-001 | OBJ-014 | REQ-006 | AC-006 | VER-004 | A note on the side-by-side that states how closely the two programs agree, or anything of CAEPIPE's behaviour beyond file format, fails; setting out that the difference is one value less the other, for the same node, member, support and case, passes. The planted control shows the reading can fail. |
| OUT-001 | OBJ-014 | REQ-007, CLM-002 | AC-007 | VER-005 | Notes written into the earlier version's `docs/theory/`, with a stub at `product/docs/theory/`, fail, because the files examined must be those at the planned location. Whether the notes also go inside the application is undecided (ontology) and not examined. |
| OUT-001 | OBJ-007, OBJ-014 | REQ-008, CLM-003, CLM-004 | AC-008 | VER-006 | A change that edits the code to match the notes, or adds a reference package, fails by its changed paths; the reviewer's reading establishes the rest of the boundary. |
