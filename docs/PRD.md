---
name: swbpipe-prd
description: State what SWBPIPE is for, what it must do and what it must not, as the basis for rebuilding it.
metadata:
  kind: instruction
  surface: requirements
---
# SWBPIPE: product requirements

**Standing:** accepted by the owner on 2026-12-04 as the basis for the
rebuild. It was written by the owner and Agent 0 together. Pull request 717
quotes the owner's direction and acceptance. Pull request 719 records the
revision of REQ-033, CON-01 and sections 7 and 8 that followed the owner's
direction of 2026-12-05. Pull request 723 records the addition of REQ-078
and the revision of section 8 that followed the owner's direction of
2026-12-06.

**What this replaces.** The PRD of the line that stopped at commit
`a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1` (1,875 lines, in Git at that
commit). This document is written fresh from the owner's direction. It is not
an edit of that one, and nothing in that one binds the rebuild unless it is
written here.

## 1. Purpose

SWBPIPE is a desktop application in which a piping engineer models a piping
system, solves it for stresses, displacements and support loads, and gets
results good enough to put their name to.

SWBPIPE models the piping. The engineer decides what acceptable means.
SWBPIPE's part is to give the engineer insight into the model, by methods
they can see and outputs they can use.

Three things set it apart:

- **Its mechanics are open.** Anyone can read how a number was computed, and
  the results can be checked independently in another program.
- **Its interface is built for the engineer's judgment.** It asks for what it
  needs where the thing is made, supplies nothing silently, and says plainly
  what it did.
- **It has an assistant that works the model as the engineer can**, under the
  engineer's eye.

> Open the mechanics; protect the standards; empower the engineer.

## 2. Who it is for, and who is responsible

**The user** is a practising piping stress engineer, working alone or in a
small group, who today would use a commercial pipe stress program. The first
user is the owner, on their own work. Other engineers follow soon after.

**The engineer is responsible for the result.** SWBPIPE computes mechanics from
what the engineer entered and evaluates the engineer's own rules. It does not
certify, approve or establish compliance with any code, and it never says that
it does. The engineer is equally responsible for what they do with anything
the assistant produced.

## 3. What a person does with it

These five activities are the product. Each must work from start to finish.

**A. Model and solve a system.** The engineer builds the system, enters the
engineering data, passes through a setup step that asks for anything missing,
solves, and reads the results in tables and on the 3D model.

**B. Check the engineer's own criteria.** The engineer writes a rule pack: their
own limits and the expressions that test results against them. SWBPIPE
evaluates it and shows where each result is within the engineer's limit and
where it exceeds it.

**C. Have the results checked independently.** The engineer exports the model
to CAEPIPE's file format, solves it there, brings CAEPIPE's results back, and
sees the two sets side by side. This is how a person other than SWBPIPE's
authors can confirm a result.

**D. Bring an existing model in.** The engineer imports a CAEPIPE model and
continues working on it in SWBPIPE.

**E. Work with the assistant.** The engineer asks the assistant to read,
build or change the model, to solve it, and to explain results. The assistant
does the work directly. The engineer can see every change it made and undo it.

A sixth follows from all of them: **produce a report** that states the model,
the cases, the results and the outcome of the engineer's rules, in a form the
engineer can issue.

## 4. Requirements

Each requirement has a stable reference. "The person" is whoever is using the
application.

### 4.1 The model

- **REQ-001** The person can model a piping system as nodes joined by straight
  pipes, bends, tees and branches, reducers, valves, flanges, expansion
  joints and rigid elements, and can place supports, hangers and snubbers on
  it.
- **REQ-002** The engineering data is entered, not supplied: pipe dimensions,
  material properties, flexibility factors and stress intensification
  factors come from the person, or from the assistant at the person's
  request. Each entered value can carry a note of where it came from, and
  the report shows it. SWBPIPE takes no such value from a published standard.
  Example models use invented values and say so.
- **REQ-003** Nothing is supplied silently. Where SWBPIPE offers a default, it
  shows it as a default in the place the value is entered, and it enters the
  model only when the person or the assistant puts it there. A missing value
  is reported in place, by name.
- **REQ-004** A setup step lists what the model still needs before it can be
  solved, takes the person to each item, and can be bypassed.
- **REQ-005** Every quantity carries its unit. The person can work in SI or
  US customary units and can mix them.
- **REQ-006** The person can build the model by drawing in the 3D view, by
  filling a table, or by both, and each shows the other's changes at once.
- **REQ-007** Every change can be undone and redone, whoever made it.
- **REQ-008** Everything in the model has an identity that stays the same
  through edits, saving and exchange, so that a result, a report and a
  recorded change each say exactly what they refer to.
- **REQ-009** The person can keep their own libraries of materials, pipe
  sections, components and hanger hardware, in files they control, and use
  them in any project.

### 4.2 Loads and cases

- **REQ-010** Loads: weight of pipe, contents, insulation, lining, coating and
  components; internal pressure, with its lengthening of the pipe as an
  option; temperature; forces and moments applied at a point; imposed
  movement and rotation at supports and anchors; wind, varying with
  elevation; and occasional loads, including seismic as an equivalent static
  acceleration.
- **REQ-011** A load case is a set of loads applied together and solved as
  one, so that every support responds to the whole of it. A combination
  combines the results of solved cases, by algebraic sum, absolute sum or
  square root of the sum of squares. It takes each quantity on its own: the
  combined value of a quantity is formed from the cases' values of that same
  quantity and from nothing else. So under an absolute sum or a square root
  of the sum of squares, a total such as the total longitudinal stress is
  combined from the cases' totals and need not equal the sum of its combined
  parts. Every number that comes from a combination says which cases it
  combined and how.
- **REQ-012** The person can define more than one operating condition, each
  with its own temperature, pressure and contents, and a hydrostatic test
  case.

### 4.3 Supports

- **REQ-020** Supports behave as real ones do: anchors, guides, line stops,
  rests that lift off, gaps, friction, linear springs, variable springs and
  constant-effort hangers, each acting along a direction the person chooses,
  inclined directions included.
- **REQ-021** A snubber restrains nothing in a case unless that case is
  marked as one in which snubbers act. Every result says, for each
  snubber and case, whether it acted.
- **REQ-022** SWBPIPE can size a spring hanger from the solved loads and
  movements, and shows the load and travel that hardware must be selected
  for. Where a library holds hanger hardware, a selection can be made from it
  and placed in the model.

### 4.4 Solving

- **REQ-030** SWBPIPE solves the model statically for every case the person
  asks for, and forms every combination asked for from those solves. A
  combination is formed only when every case in it solved. Otherwise it is
  not formed, and SWBPIPE says which case did not solve.
- **REQ-031** Each solve ends in one of three outcomes, stated plainly:
  solved; solved, with a named warning; or not solved, with the reason and
  where in the model it lies.
- **REQ-032** A result belongs to the model as it was when solved. After any
  change to the model, SWBPIPE does not present the old result as current.
- **REQ-033** A model of 1,000 nodes, with gaps, friction and lift-off among
  its supports, is solved and its results are shown within 60 seconds of the
  person asking, on the least machine SWBPIPE is built for: a MacBook Air
  with an Apple M3 and 16 GB of memory. SWBPIPE uses no more than 8 GiB of
  that memory at any moment. The window stays responsive throughout. While
  the solve runs, a selection shows within 100 milliseconds and the 3D view
  draws a frame within 33.3 milliseconds as it is turned. Afterwards, with
  the results open, the same two hold with a result shown in colour on the 3D
  view, and a table of results is sorted, filtered or searched within one
  second. Each limit on responsiveness is met by at least 95% of its
  measurements.
  Section 7 says how each of these is measured. The machine SWBPIPE is aimed
  at has 32 GB. Larger models are not a goal of the first release.
- **REQ-034** The same model, solved again with the same version of SWBPIPE,
  gives the same results.
- **REQ-035** SWBPIPE keeps a history of the model's saved states and of the
  solves recorded against them, so that a person can always tell which model
  gave which result.

### 4.5 Results

- **REQ-040** For each case and combination the person can read
  displacements and rotations, forces and moments in every member, stresses,
  and the load on every support, in tables that can be sorted, filtered and
  searched.
- **REQ-044** The stresses are the parts a check of the person's own is
  built from, each as its own number: from pressure, the hoop, radial and
  longitudinal stress; from the forces and moments, the axial, bending,
  torsional and shear stress; the total longitudinal stress, which is the
  pressure and axial parts together; and the bending stress with the
  person's intensification factors applied as well as without. The axial
  part is taken from the forces without the pressure, so that the two parts
  add to the total. Each is given
  at both ends of every member and where it is greatest along the member, on
  the nominal section and on the section reduced by the corrosion allowance
  and mill tolerance the person entered, and says which. SWBPIPE forms no
  equivalent stress of its own; a rule pack can form one from these parts.
  These, with the other results, are what a rule pack can test.
- **REQ-041** The same results can be shown on the 3D model: the displaced
  shape, colour by a chosen quantity, and the loads on supports.
- **REQ-042** Every number can be traced to the case, the member or node and
  the inputs it came from.
- **REQ-043** Any table of results can be saved as a CSV file.

### 4.6 The engineer's own rules

- **REQ-050** The person can write, save and reuse a rule pack: named limits,
  the data they need, and expressions that test results against them.
  Expressions are unit-aware and can use arithmetic with powers and roots,
  conditions, minimum and maximum, interpolation and table lookup. Evaluating a rule pack can read
  nothing but the results and the data the pack names, and can change
  nothing.
- **REQ-051** SWBPIPE reports a rule's outcome only when every value the rule
  needs is present. A model can be solved for mechanics without any rule
  pack.
- **REQ-052** A rule's outcome reads as within or exceeding the person's
  limit. It is labelled as the outcome of the person's rule pack, by its
  name, and never as pass or fail or as compliance with a code.
- **REQ-053** SWBPIPE ships no rule pack that reproduces a published code or
  standard. Example packs use invented rules.

### 4.7 Exchange with CAEPIPE

- **REQ-060** The person can export a model as a CAEPIPE model batch file
  (MBF) so that it opens and solves there. What cannot be carried across is
  listed for the person at export, by name.
- **REQ-061** The person can import a CAEPIPE model batch file. What cannot
  be brought in is listed at import, by name, and the rest is imported.
- **REQ-063** The person can import the results file CAEPIPE prints for a
  model (CSV) and see its displacements, support loads and member forces and
  moments beside SWBPIPE's own for the same nodes, members, supports and
  cases, with the difference between them. CAEPIPE's stresses are computed to
  a code chosen there and are not imported. What in the file cannot be read
  or matched is listed by name.
- **REQ-064** Exchange covers everything a SWBPIPE model can express that
  CAEPIPE's format can hold. SWBPIPE records each export against the state of
  the model it was made from (REQ-035). When results are imported, the person
  is shown which state they are compared with. Where SWBPIPE cannot establish
  that from the file, the person chooses, and the comparison says that they
  did.
- **REQ-065** Imported results are the person's data, as their own results
  are: they stay in the project, and the person may save, report or discuss
  them as they choose. SWBPIPE itself sends them nowhere.
- **REQ-062** SWBPIPE's public text says nothing about how CAEPIPE performs or
  how closely the two agree. It states file-format facts only.

### 4.8 The assistant

- **REQ-070** The assistant can do whatever the person can with what is open
  in SWBPIPE: read the model, add, change and delete anything in it, enter
  engineering data, work through the setup step, define and mark cases,
  solve, size and select hangers, read results, and read, write and evaluate
  rule packs and use libraries. It acts directly, without waiting for
  approval of each change.
- **REQ-071** Every change the assistant makes is recorded as the assistant's,
  is shown to the person, and can be undone, singly or as the whole of what it
  did in answer to one request. A value the assistant entered stays marked as
  entered by the assistant until the person changes or confirms it.
- **REQ-072** The person can stop the assistant at any moment, and what it
  had completed up to then stands and is shown.
- **REQ-073** The assistant runs on a model provider the person chooses and
  configures. The person's key is held by the operating system's keychain and
  never by the assistant. Nothing leaves the machine except to that provider.
- **REQ-074** The assistant can reach nothing on the machine but what the
  person has open in SWBPIPE: the model, its results, and the rule packs and
  libraries the person has opened. It has no shell, no file access of its own
  and no network access but its provider.
- **REQ-075** When the assistant's session ends for any reason, the person is
  told why, in words, and the model is left consistent.
- **REQ-076** Acts on files stay with the person: opening, importing,
  saving, exporting and deleting a file of any kind. What the assistant
  changed reaches a file the person keeps only when the person saves it.
  Unsaved work held for crash recovery (REQ-081) includes the assistant's.
- **REQ-077** The assistant can explain the model and its results to the
  person in words, naming the cases, members and values it refers to.
- **REQ-078** In the first release the assistant can run on each of the
  three harnesses the Chirality Engine offers: Codex, Claude Code and
  Antigravity. The person chooses which one to use and can change that
  choice; only the chosen one need be present on the machine. Every
  requirement in this section holds whichever is chosen. A harness works only
  with the model providers it supports, and SWBPIPE shows which those are
  where the person chooses.

### 4.9 Files and reports

- **REQ-080** A project is a file the person saves where they choose. Apart
  from what the assistant sends to the person's model provider (REQ-073),
  nothing of it leaves the person's machine, and SWBPIPE collects no
  telemetry.
- **REQ-081** Work is not lost: SWBPIPE recovers unsaved work after a crash
  and keeps a backup when it overwrites a file.
- **REQ-082** The person can produce a report of the model, the cases, the
  results and the rule outcomes, as a PDF to print or send, and choose what
  goes in it. The report
  identifies the SWBPIPE version, the model and the solve it reports, so that
  a reviewer can tie it to one exact result, and states that it is not a
  statement of code compliance.

## 5. What it is not

- It does not ship, reproduce or interpret published codes and standards.
- It does not perform dynamic analysis in its first release. Modal and
  response-spectrum analysis come later.
- It is not a multi-user or cloud product. There are no accounts.
- It does not do local shell or solid finite-element analysis, fabrication,
  inspection or testing records.
- It does not model buried pipe, jacketed pipe or non-metallic pipe, slug flow
  or other transient loads, fatigue cycle counting, or the flexibility of
  nozzles.
- It does not, in its first release, model mitre bends, compare two states
  of a model side by side, produce a handoff package, export PCF or review geometry, hand off to
  local finite-element analysis, or check a route against clearances, slopes
  and corridors.
- It does not need to open files written by the stopped line. No one outside
  holds any.

## 6. Conditions on how it is built

These bind the rebuild as much as the requirements do.

- **CON-01 The solver is kept.** The frame solver of the stopped line, on its
  exact pressure route, is retained or lightly refactored, not rewritten. Its results after the rebuild
  agree with its recorded results before it, and every change to the solver
  is held to that. The recorded results are those the stopped line gives at
  the commit named above, in its default solver mode, the sparse one, for the
  models CON-02 carries over. For every load case of those models that the
  stopped line solved, agreement means all of these:
  - the case still solves;
  - every displacement, rotation, force, moment, stress and support load the
    stopped line gave for it, and REQ-040 or REQ-044 asks for, is given;
  - every support that can change state, whether a rest that lifts off, a gap
    or friction, ends in the same state;
  - each of those values, in SI units, differs from the recorded one by no
    more than 1e-8 of the largest recorded magnitude among all values of its
    kind in that case, plus an allowance. The kinds and their allowances are
    displacement, 1e-12 m; rotation, 1e-12 rad; force, 1e-4 N; moment,
    1e-4 N·m; and stress, 0.1 Pa. A support load is a force or a moment.

  A case for which the stopped line recorded a reciprocal condition estimate
  below 1.5e-8 is held to all but the last. Combinations are not part of this
  test: they are formed from the cases as REQ-011 says. Where a requirement
  here changes what is computed, or overturns something the stopped line
  refused (CON-09), that recorded result alone does not bind. The comparison with
  independent expected values (CON-02) stands beside this test and is not
  replaced by it.
- **CON-02 The expected values are kept.** The reference packages, whose
  expected values were produced without product code, and the benchmark models
  carry over where they bear on a requirement here. Those for dynamic
  analysis wait with it. Those that exist only to test the pressure-free
  route or machinery CON-03 excludes do not carry. An expected value changes
  only on independent grounds.
- **CON-03 Numerics are shown to engineering practice, and no further.**
  Agreement with independent references and worked calculations is the
  standard. Machinery that certifies results beyond that is not built.
- **CON-04 The change is what gets proved.** Every change passes a check that
  runs the tests it bears on before it merges. Generated files are checked
  against their generators. Nothing is kept correct by hand.
- **CON-05 Standards content and private data stay out.** No protected
  standards content and no user's private data enter the repository. Nothing
  that evaluates CAEPIPE is committed.
- **CON-06 The assistant's harness comes from the Chirality Engine.** SWBPIPE
  supplies the tools the assistant uses on a model, and decides what it may
  reach. The Engine supplies the rest.
- **CON-07 One repository.** The rebuild happens in this repository, beside
  the stopped line's code. That code is not edited where it stands. What is
  kept is moved into the new structure, keeping its history, and is changed
  only there. What is left is removed when nothing new depends on it.
- **CON-08 Platform.** macOS 15 or later on Apple silicon. Windows follows
  the first release and must not be made harder by how the first is built.
- **CON-09 The requirements lead, not the past.** Where the stopped line
  refused something a requirement here asks for, the requirement stands and
  the refusal is work to do. None of the stopped line's limitations carries
  over. A limitation of the rebuilt product is decided afresh by the owner
  and stated here.

## 7. How we will know

**That it does what this says.** Each requirement is shown by using the
product, in the real application window, on a model built for the purpose.
Solver results are shown against the reference packages and the benchmark
models. Exchange is shown by round trip through CAEPIPE's file format.
Importing results is shown on result files the owner holds from earlier
validation, which stay private, and on invented files of the same layout,
which can be committed. Any comparison with CAEPIPE's results stays private.

**That it is fast enough (REQ-033).** One model is used for every
measurement: an invented pipe rack of 1,000 nodes with bends, committed to
the repository, in which under its loads some gaps close, some rests lift off
and some friction supports slide. It is solved for one sustained case, two
operating cases and the three differences between them. The time runs from
the person's request to solve until every result asked for can be read in
the tables and seen on the 3D model. Memory is the peak physical footprint of
SWBPIPE and every process it starts, taken together, from that request until
the last measurement below is made. A selection is of one node, member or
table row, timed from the person's action until it is shown in both the
tables and the 3D view. A frame is timed from one drawn frame to the next
while the view is turned. A table operation is a sort, a filter or a search
of the largest table of results, timed from the person's action until the
changed rows are shown. Selection and frames are measured during
the solve, on the model, and again afterwards with the results open and one
shown in colour; a sort, a filter and a search are each measured afterwards.
For selection, frames, sorting, filtering and searching, at least 100
measurements are taken for each in each phase it applies to, and at least 95%
of all the measurements for each in that phase must meet its limit.

**That it is fit to use.** The owner works a real system through activities A
to E and the report, and says yes or no. Before the owner is asked, two
independent reviewers score the interface from 1 (novice) to 5 (professional
grade) against one set of criteria written down before either scores, and
each criterion must reach 4 from both.

## 8. Open questions

None is open. OQ-1 and OQ-2 are settled in CON-01 and REQ-033, and OQ-4 in
REQ-078.

## 9. Delivery

The first release is for the owner's own use, as a signed macOS application
with a user guide and notes on the theory it implements. Releases to other
engineers follow. Publishing any release, and its licence, are the owner's.
