---
name: swbpipe-prd
description: State what SWBPIPE is for, what it must do and what it must not, as the basis for rebuilding it.
metadata:
  kind: instruction
  surface: requirements
---
# SWBPIPE: product requirements

**Standing:** candidate, not accepted. It is being written by the owner and
Agent 0 together and becomes the basis for the rebuild only when the owner
accepts it. Until then the PRD on `main` is the stopped line's.

**What this replaces.** The PRD of the line that stopped at commit
`a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1` (1,875 lines, in Git at that
commit). This document is written fresh from the owner's direction. It is not
an edit of that one, and nothing in that one binds the rebuild unless it is
written here.

## 1. Purpose

SWBPIPE is a desktop application in which a piping engineer models a piping
system, solves it for stresses, displacements and support loads, and gets
results good enough to put their name to.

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
to CAEPIPE's file format, solves it there, and compares. This is how a person
other than SWBPIPE's authors can confirm a result.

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
  pipes, bends, tees and branches, reducers, valves and flanges, and can place
  supports, hangers and snubbers on it.
- **REQ-002** The person enters the engineering data themselves: pipe
  dimensions, material properties, flexibility factors and stress
  intensification factors. SWBPIPE takes no such value from a published
  standard. Example models use invented values and say so.
- **REQ-003** Nothing is supplied silently. Where SWBPIPE offers a default, it
  shows it as a default in the place the person enters the value, and it
  enters the model only by the person's act. A missing value is reported in
  place, by name.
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

### 4.2 Loads and cases

- **REQ-010** Loads: weight of pipe, contents, insulation, lining, coating and
  components; internal pressure, with its lengthening of the pipe as an
  option; temperature; forces and moments applied at a point; imposed
  movement and rotation at supports and anchors; wind, varying with
  elevation; and occasional loads, including seismic as an equivalent static
  acceleration.
- **REQ-011** The person defines load cases and combinations of cases, by
  algebraic sum, absolute sum or square root of the sum of squares, and can
  define more than one operating condition, each with its own temperature,
  pressure and contents.
- **REQ-012** A hydrostatic test case can be defined and solved. It is not
  combined with other cases.

### 4.3 Supports

- **REQ-020** Supports behave as real ones do: anchors, guides, line stops,
  rests that lift off, gaps, friction, linear springs, variable springs and
  constant-effort hangers, each acting along a direction the person chooses,
  inclined directions included.
- **REQ-021** A snubber restrains nothing in a case unless the person has
  marked that case as one in which snubbers act. Every result says, for each
  snubber and case, whether it acted.
- **REQ-022** SWBPIPE can size a spring hanger from the solved loads and
  movements, and shows the load and travel the person must select hardware
  for.

### 4.4 Solving

- **REQ-030** SWBPIPE solves the model statically for every case and
  combination the person asks for.
- **REQ-031** Each solve ends in one of three outcomes, stated plainly:
  solved; solved, with a named warning; or not solved, with the reason and
  where in the model it lies.
- **REQ-032** A result belongs to the model as it was when solved. After any
  change to the model, SWBPIPE does not present the old result as current.
- **REQ-033** A model of 1,000 nodes solves in a time a person will wait for
  without leaving their desk, with the tables and the 3D view staying
  responsive. A model of 2,000 nodes solves and is not refused. Larger models
  are not a goal. The times that make this assessable are open (OQ-2).
- **REQ-034** The same model, solved again with the same version of SWBPIPE,
  gives the same results.

### 4.5 Results

- **REQ-040** For each case and combination the person can read
  displacements and rotations, forces and moments in every member, stresses,
  and the load on every support, in tables that can be sorted, filtered and
  searched.
- **REQ-041** The same results can be shown on the 3D model: the displaced
  shape, colour by a chosen quantity, and the loads on supports.
- **REQ-042** Every number can be traced to the case, the member or node and
  the inputs it came from.
- **REQ-043** Any table of results can be saved as a CSV file.

### 4.6 The engineer's own rules

- **REQ-050** The person can write, save and reuse a rule pack: named limits,
  the data they need, and expressions that test results against them.
  Expressions are unit-aware and can use arithmetic, conditions, minimum and
  maximum, interpolation and table lookup. Evaluating a rule pack can read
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

- **REQ-060** The person can export a model to CAEPIPE's model file format so
  that it opens and solves there. What cannot be carried across is listed for
  the person at export, by name.
- **REQ-061** The person can import a CAEPIPE model file. What cannot be
  brought in is listed at import, by name, and the rest is imported.
- **REQ-062** SWBPIPE's public text says nothing about how CAEPIPE performs or
  how closely the two agree. It states file-format facts only.

### 4.8 The assistant

- **REQ-070** The assistant can do in the model whatever the person can: read
  it, add, change and delete anything in it, define cases, solve, and read
  results. It acts directly, without waiting for approval of each change.
- **REQ-071** Every change the assistant makes is recorded as the assistant's,
  is shown to the person, and can be undone, singly or as the whole of what it
  did in answer to one request.
- **REQ-072** The person can stop the assistant at any moment, and what it
  had completed up to then stands and is shown.
- **REQ-073** The assistant runs on a model provider the person chooses and
  configures. The person's key is held by the operating system's keychain and
  never by the assistant. Nothing leaves the machine except to that provider.
- **REQ-074** The assistant can reach nothing on the machine but the model
  that is open. It has no shell, no file access of its own and no network
  access but its provider.
- **REQ-075** When the assistant's session ends for any reason, the person is
  told why, in words, and the model is left consistent.

### 4.9 Files and reports

- **REQ-080** A project is a file the person saves where they choose. No copy
  of it leaves the person's machine. SWBPIPE sends nothing to any service and
  collects no telemetry.
- **REQ-081** Work is not lost: SWBPIPE recovers unsaved work after a crash
  and keeps a backup when it overwrites a file.
- **REQ-082** The person can produce a report of the model, the cases, the
  results and the rule outcomes, and choose what goes in it. The report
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
- It does not need to open files written by the stopped line. No one outside
  holds any.

## 6. Conditions on how it is built

These bind the rebuild as much as the requirements do.

- **CON-01 The solver is kept.** The frame solver of the stopped line, on its
  exact pressure route, is retained or lightly refactored, not rewritten. Its results after the rebuild
  agree with its recorded results before it, within a stated tolerance (OQ-1).
- **CON-02 The expected values are kept.** The reference packages, whose
  expected values were produced without product code, and the benchmark models
  carry over. An expected value changes only on independent grounds.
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
  the stopped line's code, which is not edited and is removed when nothing new
  depends on it.
- **CON-08 Platform.** macOS 15 or later on Apple silicon. Windows follows
  the first release and must not be made harder by how the first is built.

## 7. How we will know

**That it does what this says.** Each requirement is shown by using the
product, in the real application window, on a model built for the purpose.
Solver results are shown against the reference packages and the benchmark
models. Exchange is shown by round trip through CAEPIPE's file format, and
the comparison of results stays private.

**That it is fit to use.** The owner works a real system through activities A
to E and the report, and says yes or no. Before the owner is asked, two
independent reviewers score the interface, and each category must reach 4 of 5
from both.

## 8. Open questions

| | Question | Why it matters | Who settles it | Needed by |
| --- | --- | --- | --- | --- |
| OQ-1 | What tolerance defines "the solver's results agree"? The stopped line's results cannot be reproduced to the last digit without machinery CON-03 excludes. | It is the test every solver change is held to. | Owner, on Agent 0's measurements | Before the solver's part is decomposed |
| OQ-2 | What solve times make REQ-033 assessable? | A number chosen without measurement is not a requirement. | Agent 0, by measuring the kept solver early; owner confirms | Before REQ-033 is used as a criterion |
| OQ-3 | Which further components belong in the first release: expansion joints, mitre bends, rigid elements? | Each is a part of the solver and the interface. | Owner | Decomposition |
| OQ-4 | Which assistant harnesses must the first release support, and may a harness report its own use to its supplier where the person's settings in it allow? | The Engine is being rebuilt to offer three. Whether SWBPIPE can hold all three to REQ-073 and REQ-074 is not yet shown, and REQ-073 as written forbids such reporting. | Owner, on the Engine's results | Before the assistant's part is decomposed |
| OQ-5 | Is any act kept for the person alone, such as saving over a file, exporting or deleting a project? | REQ-070 gives the assistant everything inside the model. Acts on files are outside the model. | Owner | Decomposition |
| OQ-6 | How much of CAEPIPE's model format must exchange cover, and must results be imported as well as models? | It bounds REQ-060 and REQ-061. | Owner, on what the stopped line's exchange already carries | Decomposition |
| OQ-7 | Does the first release keep a history of saved model states and recorded solves, and compare two of them side by side? | The stopped line built the history and part of the comparison. Without the history, a person has no record of which model gave which result once the model changes. | Owner | Decomposition |
| OQ-8 | What form does a report take: a document to print, a file to send, or both? | It shapes REQ-082. | Owner | Before the report's part is decomposed |
| OQ-9 | Can the person keep their own libraries of materials, pipe sections, components and hanger hardware, and reuse them across projects? | The stopped line built them. Without them every project re-enters the data REQ-002 asks for. | Owner | Decomposition |
| OQ-10 | Does each entered factor and property carry a note of where it came from, shown in the report? | The stopped line required it. It is what lets a reviewer check an entered value. | Owner | Decomposition |
| OQ-11 | Which of the stopped line's other outputs carry over: a handoff package with its manifest, PCF and review-geometry export, handoff to local finite-element analysis, and checks of the route against clearances, slopes and corridors? | Each was promised and at least partly built. None is in this draft. | Owner | Decomposition |
| OQ-12 | May the assistant enter the engineering data of REQ-002, mark a case for snubbers and apply a hanger selection? | REQ-070 says it can do whatever the person can. The stopped line kept each of these for the person alone, on the owner's rulings. | Owner | Before the assistant's part is decomposed |
| OQ-13 | May agreement with CAEPIPE on the benchmark models be published? | The stopped line reserved that to the owner and planned to publish it. REQ-062 as written forbids it. | Owner | Before the first public release |

## 9. Delivery

The first release is for the owner's own use, as a signed macOS application
with a user guide and notes on the theory it implements. Releases to other
engineers follow. Publishing any release, and its licence, are the owner's.
