---
name: swbpipe-prd
description: State SWBPIPE's purpose, first-release requirements and limits, and how experience in practice can direct its development.
metadata:
  kind: instruction
  surface: requirements
---
# SWBPIPE: product requirements

**Standing.** The PRD on `main` is the basis the owner has accepted.

**How to read this document.** Sections 1 and 2 describe the enduring
purpose of SWBPIPE, the engineer's responsibility and
[where SWBPIPE's work ends](#swbpipe-and-other-applications).
Sections 3 to 9 define the first release and the conditions on the
rebuild. The [product intentions](#10-product-intentions) and
[inquiries](#11-how-we-learn-from-use) guide further development within
those boundaries. The examples and the direction for further development
add no first-release requirements or acceptance tests. All existing
commitments and safeguards stand. Changing one requires the owner's
decision on a revision of this PRD. The owner delegates revisions to CI
scheduling and execution for performance under CON-04. This delegation
leaves engineering criteria and release decisions with the owner.

**Basis of the rebuild.** The owner accepted the original PRD for the
rebuild on 2026-12-04. The owner and Agent 0 wrote it together.
Pull request 717 quotes the owner's direction and acceptance. Pull request
719 records the revision of REQ-033, CON-01 and sections 7 and 8 that
followed the owner's direction of 2026-12-05. Pull request 723 records the
addition of REQ-078 and the revision of section 8 that followed the
owner's direction of 2026-12-06. Pull request 733 records the revision
that followed the owner's direction of 2026-12-06 to 2026-12-09: the work
of section 3 set out as the engineer does it, the requirements that work
asks for, the answers the owner gave at the first checkpoint of the
decomposition, the import of a layout from plant design software, CON-10
on what is carried over, and two open questions in section 8. Pull request
735 records the revision that wrote in what the owner decided at the first
two checkpoints of the decomposition, on 2026-12-09: REQ-014, REQ-016, two
sentences of REQ-040, REQ-080 with OQ-5, one sentence of CON-01, and step
4 of section 3. Pull request 737 records the revision of REQ-066, one
sentence of section 7 and section 8 that followed what the owner decided
on 2026-12-09 and 2026-12-10 about the import of a layout. Pull request
740 records the revision of CON-02 and one sentence of CON-03 that
followed what the owner decided on 2026-12-10 about agreement with
expected values. Pull request 790 records the proposal for SWBPIPE's
enduring purpose and continuing development following the owner's
direction of 2026-12-13. Pull request 932 records the revision that
names piping designers as users beside piping stress engineers, following
the owner's direction of 2026-12-23.

**The earlier version.** SWBPIPE was first developed up to commit
`a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`, where the owner stopped that
work in order to rebuild it. This document calls the code and documents as
they stood at that commit the earlier version of SWBPIPE.

**What this replaces.** The PRD of the earlier version (1,875 lines, in Git
at that commit). This document is written fresh from the owner's direction.
It is not an edit of that one, and nothing in that one binds the rebuild
unless it is written here.

## 1. Purpose

SWBPIPE exists to extend what piping engineers and designers can
understand, design, examine and responsibly undertake.

An engineer may start with a line to design, a movement in the plant
that nobody has explained, or a question about a calculation made years
ago. In the course of the work they can develop their understanding of
the system, change the piping itself and improve the instruments they
use to examine it. A new way of seeing a result can suggest an arrangement
they had never considered. Trying that arrangement can expose a question
their calculations cannot yet answer.

### What is holding the line in place?

Two crews plan to work on the same line. Each will temporarily remove
a different axial restraint. The engineer has solved a case for each
job separately. In the original case neither restraint carries any
load. Can the jobs overlap?

Consider a simple model of the whole line, a straight horizontal pipe.
Two axial springs, one at each end, resist movement along the pipe.
The other supports allow it to slide freely in that direction. Each
study counted on the spring the other crew would remove. With both
removed, the pipe can move bodily along its axis. Even with no axial
load, the static calculation cannot determine its axial position.
An independent axial restraint could change that answer.

The engineer now has reasons to look at the support details, ask when
the first crew will actually restore its spring, and examine a condition
missing from both studies. The useful outcome might be a different work
sequence, a change to the piping or a better way to recognise what
several studies have taken for granted.

For instance, the engineer might use a spreadsheet to list the restraints
each study relied on and try the table on the next job. A colleague
might find a case where the table misses a restraint that only acts
after a gap closes. Between them they have begun to engineer the means
of examining the line.

### What sets SWBPIPE apart

SWBPIPE is a desktop application for modelling a piping system and
solving it for stresses, displacements and support loads. A piping designer
can use it to develop an arrangement. A piping stress engineer can use it to
analyse the system and get results good enough to put their name to.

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

**The users** are practising piping stress engineers and piping designers,
working alone or in small groups. Today the stress engineer would use a
commercial pipe stress program. The designer develops the route and proposes
where the line is supported, usually in plant design software. The first
user is the owner, on their own work. Other engineers and designers follow
soon after.

### Between the designer and the stress engineer

SWBPIPE sits between these two users in the design and engineering cycle,
where a line can go back and forth before both are satisfied with it. It can
be useful to either of them alone, or to both.

Suppose a line loads a pump nozzle more than the stress engineer will accept.

- **The designer** tries a longer leg or moves a support, solves again and
  reads the new movements and loads before passing the line on.
- **The stress engineer** checks the cases, examines what the model
  represents and decides what is acceptable.
- **Both** can work on the same model, one after the other. Either can give
  the other the project file. A rule pack is a separate file and can carry
  the engineer's limits to the designer.

SWBPIPE has no accounts (section 5). In the first release both have the same
capabilities. A layout can come in from plant design software (REQ-066). The
designer takes any change back there by hand, because the first release
exports no PCF file.

This document often says "the engineer" for the person doing the work. A
designer can do the same work, including writing a rule pack and producing a
report. Where a passage concerns who answers for a result, decides what is
acceptable for it or issues the report, it means the engineer who takes that
responsibility.

### Who is responsible

**The engineer is responsible for the result.** SWBPIPE computes mechanics from
what the engineer entered and evaluates the engineer's own rules. It does not
certify, approve or establish compliance with any code, and it never says that
it does. The engineer is equally responsible for what they do with anything
the assistant produced.

A designer can solve a model and use what it shows to develop the
arrangement. They answer for how they use the results in their design.
Until an engineer takes responsibility for a result, it is the designer's
working information. An engineer who takes responsibility for a result takes
it for the whole model, whoever entered it. A completed solve is no evidence
that an engineer has examined the model. An outcome within a rule pack's
limits is not approval by the engineer who wrote the pack.

The engineer judges whether the model represents the circumstances that
matter. A second calculation can reproduce a result while sharing the
same mistaken assumption. A drawing, a field observation or a question
from the person who will use the result can give the engineer reason to
reopen the analysis.

An engineer can also be the author of an instrument another person uses.
For example, the author of a rule pack can explain what they mean by a
support load and which cases they intended the rule to cover. The
engineer using the pack judges whether it applies and remains responsible
for the result.

### SWBPIPE and other applications

SWBPIPE develops what is particular to piping engineering. It makes
its capabilities available through defined interfaces and draws on
other software for capabilities of more general use. An engineer can
work directly in SWBPIPE with the assistant closed.

**What SWBPIPE owns.** SWBPIPE defines the meaning of its model records,
which operations are valid and how it calculates and reports a result.
It answers for the integrity, history and recovery of the work it holds.
It enforces the limits on what the person and the assistant may each
read and change, and accounts for what took effect.

**What an interface offers.** Take a support load. Which support, case,
model state and solve does it belong to? What are the units and axes?
Which body does the force act on? SWBPIPE supplies the means to answer
those questions. An exported table can be the whole interface between
two applications. Where SWBPIPE offers an operation, it defines the
inputs, the conditions for acting and how to establish the outcome.

Before committing SWBPIPE to a new exchange, specify what it supplies,
what it needs from the other program, who may act and what happens if
either side cannot do its part. Each project makes its own commitments.
Another product's plans create no dependency here.

**What comes from elsewhere.** Chirality Engine supplies the assistant's
harnesses, their installation and launch, and the means by which the
assistant calls SWBPIPE's tools. SWBPIPE supplies those tools, sets the
limits on what a harness can reach, keeps the key in the operating
system's keychain and carries the connection to the chosen provider
(section 4.8 and CON-06).

An engineer might develop a comparison in Chirality App, a general-purpose
scratchpad, and a planner might try a different sequence in a scheduling
application. SWBPIPE requires neither. General facilities for developing
software, composing interactions, directing teams of agents, coordinating
work across applications and managing projects belong outside SWBPIPE.

**When something is missing.** Seek a general capability first in the
program best placed to supply it. SWBPIPE's developers can contribute
to that program. A missing capability elsewhere does not oblige SWBPIPE
to build or maintain it. If the gap prevents SWBPIPE from meeting a
requirement, that requirement still stands. Bring the conflict to the
owner with the evidence and the available choices.

## 3. What a person does with it

These five activities are the product. Each must work from start to finish.

**A. Model and solve a system.** This is most of the work, and it goes round
more than once:

1. *Enter the line.* The engineer types a run of piping row by row, or draws
   it, and sees it take shape as they go, with the engineering data on it.
2. *Audit it.* They list what they entered by kind, and pass through a setup
   step that asks for anything missing and points out what looks wrong.
3. *Set up the cases.* They define the operating conditions, and the load
   cases and combinations to solve.
4. *Solve and read.* They read the results in tables, sorting any table by
   any column to bring the largest values first, and on the 3D model, and go
   from any number to the place in the model it came from.
5. *Change and solve again.* They change a support, solve again, and keep the
   change or undo it.
6. *Size the hangers* from the solved loads and movements.
7. *Hand off.* They give the support loads to whoever designs the supports
   and the structure.

An example of step 3, for a line with two operating conditions and seismic
loads. The engineer defines a weight case (weight and pressure), a case for
each operating condition (weight, pressure and temperature), and a case for
the seismic load in each direction. From their results the engineer forms
the difference between an operating case and the weight case, the difference
between the two operating cases, the square root of the sum of squares of
the three seismic cases, the absolute sum of that and the weight case, and
an envelope of the support loads over the weight case and the operating
cases. Each carries the category the engineer gives it. Where supports can
lift or slide, the engineer may instead, for a seismic direction and sense,
solve the operating and seismic loads together as one case, and take away
the operating case to read what the seismic load added.

**B. Check the engineer's own criteria.** The engineer writes a rule pack: their
own limits and the expressions that test results against them. SWBPIPE
evaluates it and shows where each result is within the engineer's limit and
where it exceeds it.

**C. Have the results checked independently.** The engineer exports the model
to CAEPIPE's file format, solves it there, brings CAEPIPE's results back, and
sees the two sets side by side. This is how a person other than SWBPIPE's
authors can confirm a result.

**D. Bring an existing model in.** The engineer imports a CAEPIPE model, or
the layout of a line from plant design software, and continues working on it
in SWBPIPE.

**E. Work with the assistant.** The assistant works on the same model, by
the same changes the engineer makes. The engineer asks it to do any part of
the work above: enter a run from a description, lay out the cases, work
through what the audit found, try a change and say what moved, size the
hangers, explain a result, prepare a report. The assistant does the work
directly. The engineer sees every change as it is made, can stop it at any
moment, and can undo one change or everything it did for one request. Files
stay with the engineer.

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
- **REQ-006** The person can build the model by typing it into a layout
  table, by drawing in the 3D view, or by both, and each shows the other's
  changes at once. In the layout table each element of the piping is a row
  ending at a node: the person gives the offset from the node before and
  what the element is, a node number is offered, and a branch starts from a
  node already entered. What is selected in one is selected in the other.
- **REQ-007** Every change can be undone and redone, whoever made it.
- **REQ-008** Everything in the model has an identity that stays the same
  through edits, saving and exchange, so that a result, a report and a
  recorded change each say exactly what they refer to.
- **REQ-009** The person can keep their own libraries of materials, pipe
  sections, components and hanger hardware, in files they control, and use
  them in any project.
- **REQ-090** In the layout table the material, the section and what a run
  of pipe carries with it (its temperature and pressure, contents,
  insulation, lining, coating and exposure to wind) are offered from the row
  above for the next row and shown as carried. They enter the model with the
  row, when the person enters it, and the person can see everywhere a
  carried value went.
- **REQ-091** Nodes, lines and supports carry the numbers, names and tags the
  person gives them, and the person can rename them. These are labels. The
  identity of REQ-008 does not change when a label does.
- **REQ-092** The person can change many things at once: generate a run or
  repeat a pattern, copy, mirror, rotate and split, renumber the nodes of a
  run or a range, and find and change a value over a chosen range. Each is
  undone as one change, and what is joined stays joined.
- **REQ-093** SWBPIPE points out input that is complete but looks wrong: a
  change of direction along a run with no bend; two nodes that are not
  joined, at one place or closer than a distance the person can see and
  change; an element shorter than a length the person can see and change; a
  change of size along a run with no reducer; two supports acting in the
  same direction at one point; a part of the piping joined to nothing or
  held by nothing; and an end under pressure with no closure. The setup step
  (REQ-004) lists each such finding beside each missing value, and grades
  every item as one that prevents a solve, a warning or a note. An item
  prevents a solve only where the model cannot be solved as it stands. Each
  names what it concerns and takes the person there. The person can mark a
  finding as intended, and it is then shown as such.
- **REQ-094** SWBPIPE shows the totals an engineer checks a model by: the
  weight of the system and its centre of gravity, empty and with the
  contents of each operating condition and of the test; and for each solved
  case the sum of the support loads beside the sum of the loads applied, as
  forces along the model's axes and as moments about one stated point.
- **REQ-095** The person can list what is in the model by kind, such as all
  bends, all supports, all valves, all materials, all sections and all
  loads, change an entry there, and go from it to its place in the layout
  table and the 3D view.

### 4.2 Loads and cases

- **REQ-010** Loads: weight of pipe, contents, insulation, lining, coating and
  components; internal pressure, with its lengthening of the pipe as an
  option; temperature; forces and moments applied at a point; imposed
  movement and rotation at supports and anchors; wind, varying with
  elevation; and occasional loads, including seismic as an equivalent static
  acceleration.
- **REQ-011** The person defines the load cases and the combinations. A load
  case is a set of loads the person puts together, applied together and
  solved as one, so that every support responds to the whole of it. Any set
  of loads can be a case: SWBPIPE has no fixed kinds of case. REQ-017 and
  REQ-021 say where solving a case takes an earlier solve. A combination is
  arithmetic on the results of solved cases, or of other combinations: the
  person names what is combined, gives each a factor, and chooses an
  algebraic sum, an absolute sum or a square root of the sum of squares. An
  envelope (REQ-013) is a fourth kind, with no factors. Nothing is solved
  again. A factor is the person's to enter; SWBPIPE offers
  one only as REQ-015 says. SWBPIPE checks that a combination can be formed
  mathematically, as REQ-018 sets out. Whether it is the right combination
  is the engineer's to judge. Every number that comes from a combination
  says what it combined, with what factors and how.
- **REQ-012** The person can define more than one operating condition, each
  with its own temperature, pressure and contents, and a hydrostatic test
  case.
- **REQ-013** A combination can also be an envelope: the greatest and the
  least value of each quantity over the cases and combinations the person
  names, each saying which one gave it. An envelope can take other
  envelopes. Where the components of one load come from different cases or
  combinations, the envelope says so, so that it is not read as one load
  acting at one time.
- **REQ-014** Each load case and combination carries a category the person
  gives it. SWBPIPE offers sustained, operating, expansion, occasional and
  test, and the person can give any other name. SWBPIPE attaches no check
  and no limit to a category. A rule pack can
  choose the cases and combinations it applies to by category (REQ-050).
- **REQ-015** From the operating conditions and loads the person has
  entered, SWBPIPE can propose load cases and combinations of them: for
  example weight with pressure, a case for each operating condition, the
  difference between an operating case and the weight case, and a case for
  each test, wind or occasional load entered. It proposes no set of cases
  and no factor taken from a published code, and the only factors it offers
  are one and minus one. A proposal is shown as SWBPIPE's proposal, and
  enters the model only when the person or the assistant puts it there.
  What is put there records that it came from a proposal and who put it
  there.
- **REQ-016** For each load case the person states how the supports behave in
  it: whether each linear spring, variable spring and constant-effort hanger
  acts as designed, is locked or is left out, and whether friction acts.
  Locked means held rigid where it was installed, with neither its spring
  nor its load acting. Left out means it neither restrains nor loads the
  pipe. Acting as designed is offered as the default and shown as one.
  Whether friction acts is one choice for the case, covering every friction
  support, which the person can change for any individual friction support
  in that case; SWBPIPE shows the case's choice and each support changed
  from it. A hydrostatic test case is one such case. Snubbers follow
  REQ-021. No choice is applied silently.
- **REQ-017** The person can have a load case solved with the rests that
  lifted off in another, solved, case left out, so that weight can be solved
  on the supports that carry it in operation. Every other support responds
  to the case's own loads as it otherwise would. The result names the other
  case and the rests left out. If the other case did not solve, this one is
  not solved and says so. A case cannot rest, through others, on itself.
- **REQ-018** How a combination is formed.
  - Values are combined at the same node or the same place along a member,
    on the same section, and in the axes in which they are reported. In an
    algebraic sum, an absolute sum or a square root of the sum of squares,
    each thing combined is multiplied by its factor before the sum is
    formed.
  - An algebraic sum, of which the difference between two cases is one,
    takes solved cases and other algebraic sums. It is formed on the signed
    components: displacements and rotations; the forces and moments in a
    member; the force and moment components on a support; and the stresses
    that have a sign, which are the hoop, radial and longitudinal stresses
    from pressure, the axial stress, the torsional stress and the total
    longitudinal stress. A quantity that is a resultant of components is
    then formed from the combined components, as it is for a single case:
    the bending stress, with and without intensification, from the combined
    moments; the shear stress from the combined shear forces; and any
    magnitude shown for a displacement, a force, a moment or a support load.
    Where a stress is greatest along a member is found from the combined
    values along it.
  - An absolute sum or a square root of the sum of squares takes solved
    cases and other combinations, but not an envelope (REQ-013), which has
    two values for each quantity. It takes each reported quantity on its
    own, at each place: the combined value of a quantity is formed from the
    values of that same quantity at that place and from nothing else. So a
    total such as the total longitudinal stress is combined from the totals
    of what is combined and need not equal the sum of its combined parts.
    The greatest value along a member is the greatest of the combined values
    along it, with its place.
  - A combination cannot rest, directly or through others, on itself.
  - A combination that cannot be formed is not formed, and SWBPIPE says why
    (REQ-030).

### 4.3 Supports

- **REQ-020** Supports behave as real ones do: anchors, guides, line stops,
  rests that lift off, gaps, friction, linear springs, variable springs and
  constant-effort hangers, each acting along a direction the person chooses,
  inclined directions included.
- **REQ-021** A snubber restrains nothing in a case unless that case is
  marked as one in which snubbers act. In a marked case the person says
  which of the case's loads are the occasional ones a snubber resists;
  SWBPIPE offers the seismic and other occasional loads of REQ-010 as such.
  The case is then solved in two steps. First it is solved without those
  loads and without the snubbers, which gives the position each snubber
  starts from. Then it is solved whole, with each snubber resisting movement
  from that position along the direction the person chose, rigidly or with
  the stiffness the person entered. If the first step does not solve, the
  case is not solved and says so. Every result says, for each snubber and
  case, whether it acted.
- **REQ-022** SWBPIPE can size a spring hanger. The person names the cases
  that give the load it carries and the travel, and enters the criteria,
  such as the variation in load allowed, or takes them from the hardware in
  their library. SWBPIPE supplies none. It finds the load with the hanger
  held rigid, finds the travel with that load applied in the cases named,
  and shows the load and travel that hardware must be selected for, whether
  or not a library is open. Where a library holds hanger hardware, a
  selection can be made from it and placed in the model, and SWBPIPE then
  solves with the selected hanger in place and shows the variation in load
  beside the limit entered. The outcome is a hanger schedule, which names
  the cases used and which the person can read, save as a table and put in
  a report.
- **REQ-023** Every result says, for each solved case, the state in which
  each support that can change state ended: a rest resting or lifted off, a
  gap open or closed, a friction support holding, sliding or out of contact.
  A support locked or left out in that case (REQ-016, REQ-017) is shown as
  such, and not as one that carried no load.

### 4.4 Solving

- **REQ-030** SWBPIPE solves the model statically for every case the person
  asks for, and forms every combination asked for from those solves. A
  combination is formed only when it meets REQ-018, every case in it solved
  and every combination in it was formed. Otherwise it is not formed, and
  SWBPIPE says why: which rule of REQ-018 it breaks, which case did not
  solve, or which combination was not formed. A case that does not solve
  does not withhold the results of the cases that did.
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
- **REQ-034** The same model, solved again with the same build of SWBPIPE
  on the same platform, gives identical results. Nothing is promised between
  platforms.
- **REQ-035** SWBPIPE keeps a history of the model's saved states and of the
  solves recorded against them, so that a person can always tell which model
  gave which result.

### 4.5 Results

- **REQ-040** For each case and combination the person can read
  displacements and rotations, forces and moments in every member, stresses,
  and the load on every support, in tables that can be sorted by any column,
  filtered and searched. The person finds the largest values by sorting a
  table: beyond the greatest and least support loads of REQ-045, SWBPIPE
  gives no separate summary of them.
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
  These, with the other results, are what a rule pack can test. A member
  with no pipe section of its own, such as a rigid element or an expansion
  joint, has forces and moments and no stresses, and SWBPIPE says so in
  place. Whether a valve or a flange is given a pipe section is the person's
  choice where it is made.
- **REQ-041** The same results can be shown on the 3D model: the displaced
  shape, colour by a chosen quantity, and the loads on supports. Choosing a
  number in a table shows the node, member or support it belongs to on the
  3D model.
- **REQ-042** Every number can be traced to the case, the member or node and
  the inputs it came from.
- **REQ-043** Any table of results can be saved as a CSV file.
- **REQ-045** The person can read a support, or every support, across every
  case and combination: its loads in each, the greatest and the least of
  each component, and which case or combination gave each. This is the
  table handed to whoever designs the support.
- **REQ-046** Forces, moments and support loads can be read in the model's
  axes and in the axes of the member or the support. What a signed number
  means is stated where it is read: which body the load acts on, which end
  of the member and which axis; for each normal stress, the radial stress
  included, which sign is tension; and for a torsional stress, the axis and
  which direction is positive.

### 4.6 The engineer's own rules

- **REQ-050** The person can write, save and reuse a rule pack: named limits,
  the data they need, and expressions that test results against them.
  Expressions are unit-aware and can use arithmetic with powers and roots,
  conditions, minimum and maximum, interpolation and table lookup. Evaluating a rule pack can read
  nothing but the results and the data the pack names, and can change
  nothing. A rule says which cases and combinations it applies to, by name
  or by category (REQ-014). A rule pack is a file the person controls and
  can use in any project, as a library is (REQ-009).
- **REQ-051** SWBPIPE reports a rule's outcome only when every value the rule
  needs is present. A model can be solved for mechanics without any rule
  pack.
- **REQ-052** A rule's outcome reads as within or exceeding the person's
  limit. It is labelled as the outcome of the person's rule pack, by its
  name, and never as pass or fail or as compliance with a code.
- **REQ-053** SWBPIPE ships no rule pack that reproduces a published code or
  standard. Example packs use invented rules.

### 4.7 Exchange with CAEPIPE, and import of a layout

- **REQ-060** The person can export a model as a CAEPIPE model batch file
  (MBF) so that it opens there and can be solved there. What cannot be
  carried across is listed for the person at export, by name. The format
  holds no choice of which load cases to analyse, so that choice is made in
  CAEPIPE, and the list says so. The options the file carries, the piping
  code option among them, are the person's choice at export. SWBPIPE shows
  them, says which of them the format's own documentation gives an effect
  on the mechanics or on the cases CAEPIPE offers, and names what the person
  should confirm in CAEPIPE. It writes the flexibility and stress
  intensification factors the person entered wherever the format and the
  options chosen can hold them, and lists each one they cannot.
- **REQ-061** The person can import a CAEPIPE model batch file. What cannot
  be brought in is listed at import, by name, and the rest is imported. A
  value the file does not hold, such as a flexibility or stress
  intensification factor that CAEPIPE would take from a code, is not
  supplied: the setup step lists it as missing (REQ-004).
- **REQ-063** The person can import the results file CAEPIPE prints for a
  model (CSV) and see its displacements, support loads and member forces and
  moments beside SWBPIPE's own for the same nodes, members, supports and
  cases, with the difference between them. CAEPIPE's stresses are computed to
  a code chosen there and are not imported. What in the file cannot be read
  or matched is listed by name.
- **REQ-064** Exchange follows the file formats of CAEPIPE 15.10, and covers
  everything a SWBPIPE model can express that those formats can hold.
  SWBPIPE records each export against the state of the model it was made
  from (REQ-035). When results are imported, the person
  is shown which state they are compared with. Where SWBPIPE cannot establish
  that from the file, the person chooses, and the comparison says that they
  did.
- **REQ-065** Imported results are the person's data, as their own results
  are: they stay in the project, and the person may save, report or discuss
  them as they choose. SWBPIPE itself sends them nowhere.
- **REQ-062** SWBPIPE's public text says nothing about how CAEPIPE performs or
  how closely the two agree. It states file-format facts only.
- **REQ-066** The person can import the layout of a line, or of several, from
  plant design software, as PCF files.
  - The geometry always comes in: straight pipe, bends and elbows, tees,
    olets and other branch connections, reducers, valves, flanges, in-line
    instruments, caps and the other components in the line. Each end keeps
    the nominal size the file records for it, as a label. A bend takes the
    radius its points determine. Where they do not determine one, it takes
    a radius the file states as a length, marked as from the file, and
    where the file gives neither its radius stays missing. A branch
    connection comes in with its ends at the points the file gives, and
    SWBPIPE assigns it no flexibility or stress intensification factor. A
    component SWBPIPE cannot classify comes in at its place, with each of
    its ends where the file puts it, for the person to classify. That
    includes a mitre bend (section 5) and a component with more than two
    ends that is not a branch connection: a three-way valve, or an elbow, a
    reducer or an instrument with a branch on it.
  - Components and lines are joined where their ends meet within a distance
    the person can see and change. A branch connection is joined to its run
    at the point the file gives, where that run is in the model. Where it
    is not, the connection stays open, and SWBPIPE says so at import. Where
    the file bridges two lines that are not connected, they stay unjoined,
    even within that distance.
  - A support comes in as a place on the line with the name and symbol the
    file gives it. SWBPIPE gives it no restraint: what it restrains is not
    defined until the person defines it. An end the file connects to
    equipment, or gives as a nozzle, comes in named as the file names it,
    with no restraint. An end the file closes comes in closed.
  - Beyond the layout, four values the file states in entries the format
    defines for them are entered and marked as from the file, and no
    others: the weight of a component, the weight of pipe per unit length,
    an outside diameter and a wall thickness. Where the file does not state
    a value's unit, as the format states none for the last two, the person
    is asked once for the file, and SWBPIPE assumes none (REQ-005). A value
    the file does not state stays missing. SWBPIPE does not turn a nominal
    size into pipe dimensions, and puts no material, wall thickness, weight
    or restraint in place of one the file lacks (REQ-002, REQ-003). An
    entered value that looks wrong on the evidence of the file and the model
    alone, such as one weight repeated across unlike components, is a
    finding (REQ-093).
  - Whatever else the file says of a line, a component or a support, a
    numbered or free-text attribute that holds a pressure, a temperature, a
    material name or a wall thickness included, is kept with it as the file
    wrote it and cannot be changed. The person reads it in the tables
    (REQ-095) and can choose by it what a change applies to (REQ-092). The
    assistant can read it and use it as the person can (REQ-070). SWBPIPE
    does not interpret it.
  - Whatever is not brought in is listed at import, by name: the items that
    belong only to the drawing or to fabrication, such as bolts, welds and
    drawing notes; what the file carries of a neighbouring line only for
    the drawing; and the component the format uses to bridge two lines that
    are not connected.
  - The one exception to the first and third bullets is the person's choice.
    At import the person can have SWBPIPE leave out every component all of
    whose ends are below a nominal size the person gives, and the supports
    on those components. The size is given in the file's own sizes, inch or
    millimetre, and SWBPIPE does not convert one to the other. A branch
    connection the file gives as a point on its run and a branch end goes by
    the size of its branch end, whatever the file records at the run. Any
    other component with an end whose size the file does not record comes
    in. SWBPIPE leaves nothing out this way unless the person chooses it,
    lists what it left out with the rest, and does not join the ends that
    remain across what it left out, even within the joining distance.
  - An imported component still unclassified, and an imported support
    neither defined nor removed, are not yet defined. SWBPIPE does not solve
    as though they were absent, so with one in it the model cannot be solved
    as it stands, and each prevents a solve (REQ-093). The setup step lists
    them with whatever else the solve needs (REQ-004).
  - The reader is written in this public repository from the facts of the
    format, each cited to its publisher's reference where that covers it and
    otherwise stated as observed in files, and reproduces none of that
    reference. The first release is shown on invented files and on files
    from AutoCAD Plant 3D, and says that these are the files it has been
    shown on.

### 4.8 The assistant

- **REQ-070** The assistant can do whatever the person can with what is open
  in SWBPIPE: read the model, add, change and delete anything in it, enter
  engineering data, work through the setup step, define and mark cases,
  solve, size and select hangers, read results, read, write and evaluate
  rule packs, use libraries, and choose what a report or a table of results
  shows. It acts directly, without waiting for approval of each change.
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
  saving, exporting, printing and deleting a file of any kind. The assistant
  can prepare what a file will hold; the person makes the file. What the
  assistant changed reaches a file the person keeps only when the person
  saves it.
  Unsaved work held for crash recovery (REQ-081) includes the assistant's.
- **REQ-077** The assistant can explain the model and its results to the
  person in words, naming the cases, members and values it refers to.
- **REQ-078** In the first release the assistant can run on each of the
  three harnesses the Chirality Engine offers: Codex, Claude Code and
  Antigravity. The person chooses which one to use and can change that
  choice; only the chosen one need be present on the machine. Every
  requirement in this section holds whichever is chosen. A harness works only
  with the model providers it supports, and SWBPIPE shows which those are
  where the person chooses. SWBPIPE shows which harnesses are present and
  offers the Chirality Engine's installation and update for the one the
  person chooses. It builds no installer of its own, and installing is the
  person's act.

### 4.9 Files and reports

- **REQ-080** A project is a file the person saves where they choose. That
  one file holds the model, the history of its saved states (REQ-035), the
  solves recorded against them with their results, the record of each export
  (REQ-064) and the results the person imported (REQ-065), so that moving or
  copying the file moves all of it. Libraries and rule packs are files of
  their own (REQ-009, REQ-050), and for each value taken from a library and
  each outcome a rule pack gave, the project records which file it came from
  and which version of it. What is held for crash recovery, and backups
  (REQ-081), are kept on the person's machine and not in the project file.
  Apart from what the assistant sends to the person's model provider
  (REQ-073), nothing of a project leaves the person's machine, and SWBPIPE
  collects no telemetry.
- **REQ-081** Work is not lost: SWBPIPE recovers unsaved work after a crash
  and keeps a backup when it overwrites a file.
- **REQ-082** The person can produce a report of the model, the cases, the
  results and the rule outcomes, as a PDF to print or send, and choose what
  goes in it: a listing of the input with where each value came from, the
  cases and combinations, the results, the hanger schedule, the warnings and
  the rule outcomes. The report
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
- Nor does it, in its first release, model rod hangers, cold spring, or a
  support whose other end is attached to another node of the piping, such as
  a hanger hung from the pipe above.
- It does not need to open files written by the earlier version of SWBPIPE.
  No one outside the project holds any.

## 6. Conditions on how it is built

These bind the rebuild as much as the requirements do.

- **CON-01 The solver is kept.** The frame solver of the earlier version, on
  its exact pressure route, is retained or lightly refactored, not
  rewritten. That is the route the earlier version took when a model
  declared how its pressure was to be treated, and it also solved cases with
  no pressure. Its results after the rebuild
  agree with its recorded results before it, and every change to the solver
  is held to that. The recorded results are those the earlier version gives at
  the commit named above, in its default solver mode, the sparse one, for the
  models CON-02 carries over. For every load case of those models that the
  earlier version solved, agreement means all of these:
  - the case still solves;
  - every displacement, rotation, force, moment, stress and support load the
    earlier version gave for it, and REQ-040 or REQ-044 asks for, is given;
  - every support that can change state, whether a rest that lifts off, a gap
    or friction, ends in the same state;
  - each of those values, in SI units, differs from the recorded one by no
    more than 1e-8 of the largest recorded magnitude among all values of its
    kind in that case, plus an allowance. The kinds and their allowances are
    displacement, 1e-12 m; rotation, 1e-12 rad; force, 1e-4 N; moment,
    1e-4 N·m; and stress, 0.1 Pa. A support load is a force or a moment.

  A case for which the earlier version recorded a reciprocal condition estimate
  below 1.5e-8 is held to all but the last. Combinations are not part of this
  test: they are formed from the cases as REQ-011 and REQ-018 say. Where a requirement
  here changes what is computed, or overturns something the earlier version
  refused (CON-09), that recorded result alone does not bind. The comparison with
  independent expected values (CON-02) stands beside this test and is not
  replaced by it. The earlier version's other route, the pressure-free one,
  which took only models with no pressure at all, is not kept: a model with
  no pressure is solved on the exact pressure route. A carried model that
  did not declare how its pressure was to be treated is not part of this
  test, however the earlier version solved it, and is held to its
  independent expected values (CON-02) alone.
- **CON-02 The expected values are kept.** The reference packages, whose
  expected values were produced without product code, and the benchmark models
  carry over where they bear on a requirement here. Those for dynamic
  analysis wait with it. Those that exist only to test the pressure-free
  route or machinery CON-03 excludes do not carry. An expected value changes
  only on independent grounds.

  A solved result agrees with its expected value when, in SI units, it
  differs from it by no more than the allowance CON-01 gives its kind plus
  the larger of 1e-6 of the expected value's magnitude and 1e-8 of the
  largest expected magnitude among the values of its kind compared under
  this rule in that case. The case solves, and a result is given for every
  expected value of a quantity a requirement here asks for. For a
  combination compared with an independently worked result, the largest is
  taken within that combination. A result of a kind CON-01 does not name,
  such as a ratio, is compared among the values of its own quantity, with an
  allowance of 1e-9 where it has no unit and none where it has one. Where
  along a member a stress is greatest is checked by the criterion its
  reference states, which this rule does not replace, and a reference that
  gives that place states one. In each solved case the final states of the
  supports that can change state, taken together, are a combination the
  reference admits on at least one of the readings it gives. A load the
  reference gives as a range for that combination is held to the range, each
  end it has taken as an expected value under this rule; every other load
  and total it gives for that combination is held to this rule.

  This holds for every expected value a reference gives for a solved result,
  carried or new, except where the reference as carried says it asserts no
  accuracy; that exception is not widened without the owner. For solved
  results it is the criterion in place of any tolerance a reference states,
  and of any criterion that rests on machinery CON-03 excludes. Adopting
  this rule changes no reference's files and no expected value. A quantity
  formed without a solve, such as an element's matrix, a generated load or a
  displacement imposed at a support, and the forming of a combination from
  given results, keep the criterion their reference states, and take this
  rule where it states none. A reference shows a physical effect by a case
  in which leaving that effect out would change at least one response
  compared by at least a hundred times the error allowed for it.

  Before any of the machinery CON-03 excludes is taken out, every carried
  reference the solver can then solve is measured against this rule with
  none of that machinery supplying a value the solver gives. Each
  reference's largest use of the rule is reported. A result that uses more
  than a tenth of it, a support whose state differs between that measurement
  and the solve with the machinery, and a final combination of states the
  reference does not admit are each brought to the owner first, with the
  cause. The states before and after are compared as each part of the
  machinery is taken out, and a change is brought to the owner in the same
  way. A carried reference the solver cannot yet solve, or a value it cannot
  yet give without that machinery, is measured, reported and brought to the
  owner in the same way when it first can.
- **CON-03 Numerics are shown to engineering practice, and no further.**
  Agreement with independent references and worked calculations is the
  standard, and CON-02 states it as a rule. Machinery that certifies results
  beyond that is not built. What the earlier version had of it is taken out
  of the kept solver. Because some of it supplied values the earlier version
  gave, every recorded case that CON-01 covers is held to CON-01's test
  before and after it goes.
- **CON-04 The change is what gets proved.** Before merge, check what the
  change can affect. Run repository safeguards on every change. Documents
  with no product or test consumers need no product build. For ordinary
  source edits, build all parts and run the tests of the changed parts,
  their direct consumers and the readers of changed data. The full suite
  runs nightly and on demand. Tests of indirect consumers alone may wait
  for it. Keep affected end-to-end checks, numerical comparisons, checks
  against generators and the decisive test of a repair due before merge.
  Unknown impact requires the full selection or a failed check. Nothing
  is kept correct by hand.
- **CON-05 Standards content and private data stay out.** No protected
  standards content and no user's private data enter the repository. Nothing
  that evaluates CAEPIPE is committed.
- **CON-06 The assistant's harness comes from the Chirality Engine.** SWBPIPE
  supplies the tools the assistant uses on a model, decides what it may
  reach, keeps the person's key in the operating system's keychain, carries
  the connection to the provider, and sets the limits on what a harness can
  reach on the machine. The Engine supplies the harnesses, their
  installation and launch, and the means by which SWBPIPE's tools reach
  them.
- **CON-07 One repository.** The rebuild happens in this repository, beside
  the earlier version's code. That code is not edited where it stands. What is
  kept is moved into the new structure, keeping its history, and is changed
  only there. What is left is removed when nothing new depends on it.
- **CON-08 Platform.** macOS 15 or later on Apple silicon. Windows follows
  the first release and must not be made harder by how the first is built.
- **CON-09 The requirements lead, not the past.** Where the earlier version
  refused something a requirement here asks for, the requirement stands and
  the refusal is work to do. None of the earlier version's limitations carries
  over. A limitation of the rebuilt product is decided afresh by the owner
  and stated here.
- **CON-10 What works is adapted, not started over.** Beyond the solver, the
  rebuild adapts and keeps improving what the earlier version built that works
  and serves a requirement here. That includes its mechanics, the operations
  that change a model, the native side of the desktop, the 3D view, the
  tables, the layout table, the one selection shared by every view, the
  reading of results, the content of the report, the rule packs and
  libraries, the exchange with CAEPIPE, and SWBPIPE's side of the assistant:
  its tools, the keeping of the key, the limits on a harness and the
  conversation panel. The interface is improved from what works in it and is
  not begun again. For each area the decomposition says which working parts
  are moved with their history (CON-07), which are adapted or written again,
  which are left, and the requirement each serves, and the owner accepts
  that account. Carrying a part carries none of the earlier version's limits:
  CON-03, CON-06, CON-09 and section 5 still hold. Not carried: the
  certifying and release machinery, the second solve route, the second copy
  of the core made for a browser, the queue in which a person approved each
  of the assistant's changes, and anything that supplies a value silently.

## 7. How we will know

**That it does what this says.** Each requirement is shown by using the
product, in the real application window, on a model built for the purpose.
Solver results are shown against the reference packages and the benchmark
models. Exchange is shown by round trip through CAEPIPE's file format, and by
the owner opening an exported file of an invented model in CAEPIPE 15.10 and
running there the cases the export listed for choosing. Importing a layout
is shown on invented PCF files, which can be committed, and on files from
AutoCAD Plant 3D that the owner supplies, which stay private.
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
each criterion must reach 4 from both. The reviewers are two fresh agents on
different models, neither of which built the interface. The criteria are
written by an agent that did not build it, and are fixed in the repository
before either reviewer scores.

## 8. Open questions

OQ-1 and OQ-2 are settled in CON-01 and REQ-033, OQ-4 in REQ-078, OQ-5 in
REQ-080 and OQ-6 in REQ-066. None is open.

## 9. Delivery

The first release is for the owner's own use, as a signed and notarized
macOS application with a user guide and notes on the theory it implements. Releases to other
engineers and to piping designers follow. Signing, notarizing and publishing any release, and its
licence, are the owner's.

## 10. Product intentions

Understanding the system, developing the arrangement and keeping the
grounds of judgment accessible are central to SWBPIPE (INT-01, INT-02
and INT-04). INT-03 describes SWBPIPE's contribution to instruments
engineers may develop here or elsewhere. INT-05 concerns what others
can learn through its interfaces. The owner decides which capabilities
to pursue within the boundaries in section 2.

### INT-01 · Understand how the system behaves

Let an engineer follow a surprise as far as the question takes them.
From a movement at a nozzle they might trace the forces along the line,
find which restraints have come into contact and ask which change in
temperature or support behaviour would distinguish two explanations.
Sometimes the next useful step is to find out how the line was installed.

### INT-02 · Develop the physical arrangement

Give the designer and the engineer room to discover alternatives while
working. Moving a support may improve access, increase movement at an
equipment connection and change what the supporting structure has to
carry. Let them follow those consequences, try another arrangement and
reconsider the original aim with the people it affects. They may decide
to leave the line where it is.

### INT-03 · Make piping calculations useful in new instruments

An engineer investigating how loads redistribute might want to relate
the movement at one point to the reactions at several others. They
could try a rule pack in SWBPIPE or plot exported readings in a
workbook. Make it practical for an engineer who has never developed
software to try a new reading of the results and question it.

SWBPIPE can supply an instrument itself where the work is particular
to piping. Evaluating the engineer's own rules is one example. A new
way to show how load passes from the pipe into its supports might be
another.

For a plot made elsewhere, SWBPIPE supplies the readings and their
basis. The author of the plot answers for how they combined those
readings. Can the engineer tell which quantities came from the solve
and which the author derived?

Making or keeping an instrument gives it no authority over the model.
SWBPIPE controls what can run inside it and applies its own checks to
every operation it offers.

### INT-04 · Keep the grounds of judgment accessible

Help another engineer establish from the work SWBPIPE holds what was
examined and what the answer rests on, even after the original
conversation is gone. Which version of the line was solved? Which data
and assumptions entered that solve? Which rule was applied afterwards?
What still needs to be established about the installation?

A change to a limit can alter an evaluation while leaving the mechanics
intact. A new observation can call the model into question while leaving
the earlier calculation a faithful account of what was examined. Help
the engineer identify which conclusions warrant another look.

### INT-05 · Identify the piping work another decision relies on

The planner and the piping engineer may use different names for the
same support, or the same name for two different supports. Make the
support, its location and the condition examined clear in what the
engineer takes from SWBPIPE. The two people can then challenge the
match. The planner establishes which activity relies on that support.
The people responsible for the plant establish when it is in service.

SWBPIPE remains a single-user desktop application. The engineer chooses
what to export and whether to send it to the planner. A reference to a
result grants no access to the project.

Chirality Engine is exploring ways for people and agents to point to
work and examine the effects of an action across programs in its
standard sessions. SWBPIPE's assistant runs in a contained session,
limited to the work the person has open in SWBPIPE. Its authority
remains as REQ-070 to REQ-078, REQ-080 and CON-06 specify.

If a live exchange warrants a trial, keep it outside that session.
Establish which work the person means, who is asking and who may receive
the answer. A change of focus cannot choose another recipient. Even a
refusal could reveal a private model's existence. Could the inquiry be
conducted without disclosing that fact or sending material to another
program's model provider?

## 11. How we learn from use

**What has the engineer become better able to understand, undertake or
reconsider through using SWBPIPE?**

Section 7 sets out how the first release is judged. The owner can try the
following inquiries with practitioners to learn where to take the product.
Ordinary use requires no participation or report. Use invented material.
Give people the question before showing them a proposed solution. Where
useful, compare with their ordinary way of working, allowing the same
information, assistance and authority in each. The limits on publication
in REQ-062 and CON-05 still apply.

### Where a discovery belongs

An experiment can begin in SWBPIPE without becoming a permanent part of
it. Consider the table in section 1. If SWBPIPE cannot distinguish a
restraint left out of a case from one carrying zero load, the correction
belongs here. If the spreadsheet lost that distinction, fix the table.
If several applications lose track of which result a person indicated,
an interaction first tried in SWBPIPE might be worth developing with
the Engine team for use in several programs. The engineer may also
keep an experiment for one job or simply discard it.

Where the difficulty lies in SWBPIPE, the practitioner can invent an
example and choose to give it to the developers. Keep private data,
protected standards content and evaluations of CAEPIPE out of the
example (CON-05). SWBPIPE collects no telemetry.

Trace the difficulty back through the implementation, the scope of work,
the decisions behind it and the purpose it serves. Try a correction on
the original difficulty and on a case where the earlier method served
well. The people who first try an idea may be the ones best placed to
show its value. Decide separately who will maintain it and where.

### EXP-01 · What can the piping model establish?

Take a straight cantilever under a transverse tip load. In one model
an axial spring acts at the tip. In another the tip is rigidly restrained
along the pipe. Give the engineer the identical displacement and reaction
readings the two models can produce. Ask what they can establish and what
they would examine next. Offer the inputs and the means to try another
case. Can they find a load that distinguishes the two models? What
would establish which model represents the installation?

Now give them a table with no row for that support. Can they tell a
missing reading from a zero, a support deliberately left out of a case
and a case that never solved? What evidence is missing?

### EXP-02 · What does each job count on?

Give a planner and a piping engineer the two jobs in section 1 and
their separate studies. Ask what they would recommend for the morning's
work. Start with a table the engineer supplies. Can they discover the
common dependence and identify who can establish when each support is
back in service?

Repeat with independent axial restraint, then with the time of
reinstatement unknown. Could the engineer still establish the movement
at a particular point without knowing whether the first axial spring was
restored? What would remain open?

Have the planner change the sequence while the engineer's reply is on
its way. Can they tell which arrangement the reply concerns and challenge
a mistaken match? Ask the person relying on the answer to show which
study they used in the revised plan. Did the correction reach that work?

Did the table identify the piping condition well enough? What, if
anything, was lost between applications? What could only the people
responsible for planning or carrying out the work settle?

### EXP-03 · Can a colleague improve the instrument?

Invite an engineer to devise a way to find support loads worth examining.
Let them choose the instrument. Give a colleague the result and whatever
the engineer chose to keep, without the conversation. Offer a case in
which the force component with the greatest magnitude is negative.
Does the method look for a positive component or a magnitude? Which
body does the force act on? Which question matters to the support
designer?

Can the colleague discover the method's limits, change it and show where
the change helps and where it misleads? If the problem lies in SWBPIPE,
can they give its developers an example that distinguishes the proposed
behaviour from the old one, then examine the change in their own work?

### EXP-04 · What took effect?

Examine the interface between SWBPIPE and Engine. Ask the assistant to
make a change. Interrupt the exchange just before the change takes
effect, then in a separate trial just after it takes effect but before
the answer arrives. The engineer may see the same cancellation message
both times. Compare the message Engine delivered with the changes
SWBPIPE recorded. Can the engineer establish what happened, avoid
repeating a completed change and undo it without losing an independent
edit? Start a fresh request. Can a delayed call from the stopped
request still affect the work?

In a separate trial, ask the assistant to explain which support loads
exceed a rule's limit. Then change the rule alone. Before asking the
assistant to change a support in a new request, can the engineer tell
whether the reason for doing so still holds? Try an unrelated edit as
well. What could usefully proceed?

### What was gained, and by whom?

In each inquiry, look for what became harder too. Who now has to supply
information, notice an exception or maintain the instrument? Can someone
else recognise when the improved method itself needs changing? If the
ordinary way serves as well, keep it.
