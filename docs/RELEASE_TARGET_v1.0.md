---
name: swbpipe-release-target-v1-0
description: Set the v1.0 capability target, verification criteria and reserved decisions.
metadata:
  kind: instruction
  surface: requirements
---
# SWBPIPE v1.0 (publication-ready): release target

**Not in force (owner, 2026-12-04).** Development toward this target stopped at
commit `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. The owner is rebuilding
SWBPIPE from a newly authored PRD, and of this target said: "it's rewritten
with the PRD (but would serve as inspiration for the new target)." The text
below is kept as the account of what the stopped line aimed at. Its opening
duty and its exit criteria bind no one, and what it lets Agent 0 decide under
the grant in `AGENTS.md` is no longer Agent 0's; `AGENTS.md` ("Present state")
governs. One thing in it still stands. What "Reserved to the owner" reserves
to the owner stays reserved; what that section lets Agent 0 decide is no
longer Agent 0's. Its "Benchmark method" no longer says what may be
published: the PRD the owner accepted on 2026-12-04 (`docs/PRD.md`, REQ-062)
forbids publishing anything about agreement with CAEPIPE.

**Status:** PRD companion (`docs/PRD.md` §24 V1). It is the target for the
first publication-ready release, accepted by the owner on 2026-10-28. It
comprises the direction, the benchmark method and the exit criteria. The exit
criteria are the definition of done. Capability and status are not kept here:
each criterion names the deliverables that own it, and their `ScopeOfWork.md`
states what each commits to and what is undecided. Meeting the exit criteria
is evidence for the owner's release decision, not the decision: acceptance,
issuance and release remain the owner's acts (F-PIP-3). SWBPIPE computes mechanics from recorded inputs and evaluates
the user's own rule packs; it does not certify, approve or establish code
compliance. Standard claim fence applies (claims taxonomy per DEC-081).

Paths are relative to the repository root. **PF** is the pressure-free solve
route (a model with no `pressure_contract`); **EX** is the exact pressure route
(`3.0.0/exact_pressure_v3`). Labels such as `RT-A7` in code and records name rows of
an earlier capability table, removed from this file on 2026-11-10 and kept in
Git history; the owning deliverable holds the current account. Labels OC-1 to
OC-10 in records name ten choices the owner settled on 2026-10-28; Direction
states what each decided.

## Direction

**Target.** Development is a hill climb to the first publication-ready release,
v1.0. Publication-ready means "a version good enough to publish engineering
results with".

- **The goal.** An app on par with or superior to CAEPIPE and other industry
  applications in modelling and user interface, given real thought for user
  experience and human factors in the design and taste in the aesthetics.
  CAEPIPE is the validation to SWBPIPE: a benchmark set compares non-code
  outputs across as wide a range as practicable (Benchmark method, below).
- **Scope for the climb.** Agent 0 may make a change or expansion in scope
  that clearly benefits the climb: one that fixes a mistake, plugs an obvious
  gap, or makes the product more accurate, truthful or capable without
  considerable risk of any sort. It decides such changes under the grant in
  `AGENTS.md` ("Posture for this phase"), including commitment and
  acceptance-criterion text and the reversal of earlier deferrals to v0.2. It
  approves feature proposals and reports what it adopted, deferred and why.
  The governing text records each decision and its reason.
- **What is published.** The user's engineer issues SWBPIPE's mechanics
  results under their own responsibility: support and equipment loads,
  displacements and fundamental stresses, and frequencies once modal analysis
  follows after v1.0 (Seismic, below). SWBPIPE does the design
  iteration and does not proclaim code compliance; the user goes to CAEPIPE
  for that.
- **Analyses.** Sustained, expansion, operating, hydrostatic test and static
  seismic, with the others exit criterion 1 lists as standard.
- **One route.** EX is to be the product's one route for static analysis, and
  PF is being retired from what a person can create. The owner decided this on
  2026-12-03, asked whether the pressure-free route should be retired from
  what a person can create: "Yes, retire it." It replaces "EX is extended and
  PF gets no pressure", under which PF stayed the route of a new blank model.
  What this requires:
  - File > New Blank Project makes an EX model and asks nothing about
    pressure; a new case states an empty list of pressure regions. The section
    and material values EX requires reach the document as DEL-07-03 REQ-010
    provides, under DEL-02-01 REQ-015 and `docs/CONTRACT.md` OPS-K-DATA-2: a
    material form asks for the elastic modulus and Poisson's ratio, and a
    pipe's corrosion allowance and mill tolerance are prefilled with zero,
    shown as a default and written by the person's Apply; no engineering value
    is supplied silently.
  - Nothing new is built on PF. One exception stands, by Agent 0's decision of
    2026-12-03: pull request 688, written before this Direction, admits a
    hanger along an inclined direction on PF with a skewed restraint's reach.
    It is kept, and EX admits it with the skewed support ("Engineering
    features", item 1). A refusal that exists only on PF (LIM-016,
    LIM-034, LIM-044) is settled by PF's retirement, not by building on PF.
  - Before release EX admits what PF has that one route should have, including
    a skewed support (LIM-057), operating-condition use (LIM-046), and the
    declared difference basis with its held-status subtrahend (LIM-038,
    LIM-004). DEL-04-03 REQ-010 still describes skewed records on the exact
    route as undecided, and the reference system's specification
    (`fixtures/reference_system/SPECIFICATION.md`) still states the declared
    basis as following after v1.0. REQ-010 is corrected when the skewed
    support is built. The specification's two rows are corrected, with the
    generator's ledger and the authoring record it writes, in a change of
    their own that does not wait for the capability.
  - Until EX admits what an existing PF document uses, that document opens and
    solves as it does today. After that a PF document is no longer solved as
    such; what a person who opens one is offered is decided with the change
    that stops solving PF documents.
  - While PF results can still be made, exit criterion 4 and LIM-016 describe
    their report coverage as written. Agent 0 reconciles exit criterion 4 and
    withdraws LIM-016, LIM-034 and LIM-044, in a pull request of its own, when
    PF documents stop being solved.
  - PRD §12.9 had modal analysis, which follows after v1.0, admit both routes.
    It was amended on 2026-12-03, on the owner's direction ("Revise the PRD
    accordingly."), to admit EX as the one route. DEL-04-09 and DEL-04-10
    still admit both; their scopes are corrected when that work is taken up
    after v1.0.

  PF and EX share the ordinary static assembly and the nonlinear loop, and
  each has paths of its own. On racks solved both ways without pressure, EX
  published more rows and took more elapsed time and peak memory; the figures
  are in pull request 694. Agent 0 found in this no reason for a second route.
- **No holes.** Where the product does a thing for the neighbouring cases of a
  capability v1.0 has (another support, load or component kind, another
  output) and refuses it for one, Agent 0 has the missing case built on EX
  before release and does not declare its refusal acceptable. The owner, on
  2026-12-03, asked why a limitation stands where the product does the thing
  for most cases: "Why not just do it for the 8th? Yes it will take more time,
  but putting out a product that has holes in it (so to speak) isn't helpful
  either. The notion for v1.0 is that is approximates parity with Caesar II or
  CAEPIPE." Agent 0 judges whether a refusal is such a hole. It is not one
  where a recorded decision places the capability after v1.0 as a whole, where
  the refusal is a deliberate boundary (what the embedded agent may author,
  what leaves the machine in a released package), where the case is not well
  posed, or where exit criterion 9 governs: no node count is required, and
  refactoring for scale is deferred. Those four are not the only cases; a
  fixed resource limit of the host, a solver's failure to converge on a
  narrow class and a limit of binary64 range are among the others Agent 0
  judges one by one. Every standing refusal stays listed in
  `docs/RELEASE_LIMITATIONS_v1.0.md` as that document provides; a hole is
  recorded there as declared not acceptable by Agent 0 until the change that
  closes it withdraws the entry. Agent 0 brought to the owner for review the
  engineering features deferred earlier that parity may call for;
  "Engineering features", below, states what was decided.
- **Outputs.** The owner, on 2026-12-03, of the product's outputs: "it ought
  to be able to report even when things resolve with errors or limitations."
  As direction before release, each report, export and comparison of a solved
  result the product reads states that result's numerical standing, with exit
  criterion 18's statement that the bound is not verified, and does not refuse
  on standing alone; Agent 0 has ruled the same for the viewport's result
  overlays and for the rule check. A refusal of an unreadable or unsolved
  result, and the gates of source binding, custody, export context and
  redaction, are untouched. On EX the rendered report, the report package and
  the user release already admit a result at any standing (DEL-08-01 REQ-024).
  For every other output, the scope that governs it still does until the
  change that opens the output lands and amends that scope with its review:
  DEL-04-08 REQ-006 (c) for the desktop's exports and its admission of the
  rule check, DEL-14-04 for comparisons, DEL-07-05 REQ-016 and REQ-017 for
  the viewport, and DEL-06-03 (its Eligibility term and AC-004) for the rule
  check.
- **First use.** The owner, on 2026-12-03: "First use should be once the nine
  use cases and interface scoring pass." So the owner first uses the product
  when File > New Blank Project makes an EX model, the use cases of exit
  criterion 8 complete in the desktop by its own controls, and the interface
  gate of exit criterion 8 passes on that revision. The embedded agent's runs
  of the use cases (DEL-07-06 REQ-016) precede the request for the owner's
  verdict, not the first use. A hole the use cases do not reach may be closed
  after first use and before release, and the verdict is asked on the
  release-bound revision. This Direction does not change which revision the
  interface gate is met on: DEL-07-06 AC-008 has it met at the revision a
  person is asked to use, so the first pass serves the first use, and the
  gate is met again at the release-bound revision before the verdict is asked
  on it.
- **Engineering features.** On 2026-12-03 the owner reviewed with Agent 0 the
  engineering features deferred earlier. None of what follows is built at
  this record unless it says so.
  - *One queue.* Agent 0 proposed ordering what follows the first use as one
    queue, by how often a feature is used, in place of settling it item by
    item, and the owner agreed ('I agree with your approach "instead of
    arguing item by item".'). Agent 0 keeps the order and may change it as
    sizes and dependencies become known. The engine's part of it, in order:
    1. a skewed support on EX (LIM-057), a hanger along an inclined
       direction among them, with a skewed support beside a nonlinear support
       and the skewed guide;
    2. a snubber left out of every static case, with each result saying so
       (LIM-036; DEL-04-10 REQ-005);
    3. friction limited as a resultant in the plane of a rest (LIM-049);
    4. a load case's use of an operating condition, the contents density it
       gives among what the case takes (LIM-046);
    5. a reducer whose neighbour in a pressure region is an elbow or a tee
       (LIM-058);
    6. hanger sizing where the hanger's attachment moves (LIM-061);
    7. lining, refractory and coating weight (LIM-007);
    8. a snubber acting in the load cases the person marks (PRD §12.4;
       SCA-016);
    9. hanger sizing for a hanger whose record carries a direction (LIM-063);
    10. wind pressure that varies with elevation.

    Items 1 to 9 are built before release. Item 10 is last and the release
    does not wait for it (LIM-065). One load case carries a wind that steps
    with elevation today: the person applies each band's intensity once, as
    a uniform line load on that band's members or, for one band only, as the
    case's generated wind, and a band boundary needs a node. A sum of one case for each band is withheld in a model
    with a nonlinear or a constant-effort support (DEL-05-02 REQ-011), so the
    user guide is to describe the one-case form. What "One route" requires of EX and this list does not
    name (LIM-038, LIM-004) is built before release as "One route" says. The
    confirmation of supports that share a degree of freedom (LIM-048) follows
    the confirmation of coupled friction. Until the change that builds an
    item lands, the scope that governs it stands as written, and that change
    revises the scope with its review.
  - *Snubbers.* The owner: "Snubber in static seismic would indeed behave
    rigidly (that's a conservative approximation) so why not include it if
    that's how it's typically modelled?" PRD §7 item 15, §12.4 and the snubber
    clause of §12.9 were amended for it on 2026-12-03 (SCA-016). The engine does not infer that a case is
    seismic: each load case carries the person's mark that snubbers act in it,
    set only by the person's own Apply and never by adding a load. In a
    marked case a snubber holds at the position the piping has in that case
    without its occasional loads; seismic input, wind and loads of the
    occasional category are occasional by their kind, and each boundary
    motion of a marked case carries the person's own statement of whether it
    is, with no default. These are Agent 0's design decisions, recorded in
    SCA-016 and not in the PRD. DEL-04-10 REQ-005, REQ-007 and AC-003 and
    DEL-04-07 CLM-001 state today that every static solve leaves a snubber
    out; they govern item 2, and the change that builds item 8 revises them
    with its review. The frozen reference
    `validation/references/snubber_static` is not revised. Its comparisons,
    that a static result equals the model without the snubber, stay the
    evidence for a case that is not marked; its disclosure wording
    ("dynamic-only restraint, not active in static cases") belongs to item 2;
    and item 8 adds an independent reference for marked cases and verifies
    the per-case statement for a marked and an unmarked case. Whether the reference system's snubber then
    enters its fixture, and exit criterion 1 with it, is decided with that
    design.
  - *Full vacuum.* The owner asked for external pressure so that a line can be
    analysed at full vacuum, and allowed a vacuum-only scope if the other
    uses of external pressure do not come with it ("If not we can be more
    limited in external pressure for vacuum only"). Agent 0 judged that they
    do not, and that what EX has is sufficient for the vacuum load case: a pressure
    is a signed internal differential, a negative one solves as a load, and
    every EX result states "A negative differential is admitted, but
    external-pressure stability and collapse are not assessed." Agent 0
    decided that nothing is built for it. A change of the pressure outside the pipe as a basis of its
    own (a jacketed, submerged or buried line) is not built for v1.0, and the
    product makes no collapse or buckling check, which is a code check.
  - *Not built for v1.0, by the owner's decision.* Mitre bends ("it can come
    later, the uses of it are sufficiently rare"; PRD §7 item 18), so a
    pressure region still cannot run through a corner that is not a realized
    bend, and a realized bend's end off tangent stays refused; two regions
    that end at the corner are admitted (LIM-059). A one-way support or a gap
    along an inclined direction (LIM-060). Hinge and gimbal hardware ("Don't
    change the PRD."; PRD §7 item 19): the hardware stays recorded as a
    reference, with no mechanics (LIM-062). Agent 0
    places after v1.0, and told the owner so: a support connected to another
    node, a cold spring tool, rod hangers with large rotation, structural
    steel, harmonic and time-history analysis, and the import of another
    program's neutral file other than CAEPIPE's model file (LIM-062; what
    the CAEPIPE import refuses of these is LIM-064, which Agent 0 declares
    when the round trip of exit criterion 6 is taken up).
  - *Entered by the person.* The owner: "For the materials properties and
    piping dimensions keep that as user-entered materials and keep
    user-entered k-factors and SIFs too. Those are all easy for users to refer
    to their own private materials and enter through a suitable UI." For an
    engineering model the person supplies pipe dimensions, material
    properties, flexibility factors and SIFs. A proposal to compute a default
    flexibility factor is withdrawn. The owner, of the
    desktop: 'We should have a "setup" that can be bypassed but prompts the
    user to provide the missing information for k, SIF, dimensions, material
    properties, (and anything else the user is expected to provide, like maybe
    hangar or expansion joint design in some cases?).' The desktop lane
    designs it from the engine's own account of what a solve refuses without
    and what it solves without. Where a solve runs without a value the person
    did not enter, the result is to say so before release.
- **Seismic.** Static seismic is v1.0's seismic analysis: three-axis static
  seismic with SRSS and absolute-sum combination, and seismic anchor movement
  (exit criterion 1). Modal analysis and response-spectrum analysis, with
  user-entered spectra, modal and directional combination, a missing-mass
  correction and snubbers in the dynamic basis (DEL-04-09, DEL-04-10;
  scope changes SCA-013 and SCA-014), follow after v1.0. A snubber in static
  load cases is v1.0's ("Engineering features"; SCA-016). The work already done
  on them stays in the repository and is not withdrawn. Agent 0 decided this on
  2026-11-20 under the grant in `AGENTS.md` and the owner's instruction:
  "Static seismic is enough for v1.0 but response spectrum will follow later
  so keep what's there." Response spectrum follows because CAEPIPE has it; the
  vendor's public manual describes response-spectrum analysis with mode and
  directional combination and missing mass
  ([dynamic analysis](https://docs.sstcae.com/tech_manual/dynamic_analysis.htm),
  [spectrums](https://docs.sstcae.com/users_manual/spectrums.htm),
  [load cases](https://docs.sstcae.com/users_manual/load_cases.htm)).
  `docs/RELEASE_LIMITATIONS_v1.0.md` LIM-035 states the omission.
- **Hangers.** v1.0 sizes hangers from the user's private catalogue (invented
  example records only) and produces a hanger table.
- **Hydrotest.** A flagged test condition with test pressure, test contents
  density and spring supports held, marked as a test case in results and
  reports. It is in v1.0 as a load case of its own, and no combination
  includes it (LIM-003). The owner, 20 November 2026: "Hydrotest is an
  essential part of stress analysis so it must be in." and "No combined
  envelope. They are separate cases."
- **Rule packs.** What is built is kept as a design aid. The extensions C2,
  E1, E2, E5 and E6 are deferred, and E3 (fatigue usage) and E4
  (pressure-design thickness) are dropped from the roadmap. User-rule outcomes
  are shown as "within / exceeds user limit" rather than pass/fail, so that no
  outcome reads as compliance.
- **Pressure effects.** Pressure elongation is a Should option for v1.0, off
  by default, applied only in the operating load cases the user names and
  stated on the result of each case that has pressure regions (DEL-04-07). Its
  correspondence with the Bourdon flag of a CAEPIPE model file is a benchmark
  hypothesis. The opening of a bend under pressure, which some texts also call
  the Bourdon effect, and pressure-dependent flexibility and SIF corrections
  are out of scope: users enter their own k and SIF.
- **Numerical claims.** For v1.0 the product makes no verified-bound claim it
  cannot support. A result says what the solver's checks found, and that
  those checks do not measure the error, rather than that it passed an
  integrity check; a converged nonlinear support state is stated as the
  solver's report, not as confirmed (exit criterion 18). Such a result is
  still read, checked against the user's rules, exported and reported. The full proof, the verified inverse-norm bound
  (DEL-04-01/REQ-015), follows after v1.0. Agent 0 decided this on 2026-11-20 under the grant in
  `AGENTS.md`; LIM-026 states the present defect.
- **Exact-route results under user release.** Route 010 admits exact-route results with exact source binding, exact sections and limitations, Diagnostics binding and producer item 9 (DEL-08-01, REQ-019).
- **Usability.** Agent 0 uses its own judgment on typical use cases an
  engineer would go through, and puts the desktop through them thoroughly
  before the owner is asked (exit criterion 8). The owner gets actual user
  testing after that.
- **Release path.** Straight to v1.0, on macOS first: macOS 15 or later on
  Apple silicon (the owner: "minimum MacOS version 15 (M1 chip era)" and
  "apple silicon only"). Windows is revisited immediately after.
- **Licence.** MIT.
- **Benchmarks.** Agent 0 first screens the results with the tolerance profile
  and flags anything of merit; the owner then reviews the full record.
  Benchmark agreement with CAEPIPE is published, because the whole point is
  to feed the same models into CAEPIPE and expect the results to come out the
  same, validated to Code and to the reputation of CAEPIPE. Publication is
  subject to the owner's check of the CAEPIPE licence for benchmark clauses.
- **Review holds.** The 23 human-disposition and review holds (RF-001/RF-002,
  PDU-019, PDU-035 and PDU-060 findings) do not gate v1.0; they are
  dispositioned in one batch.
- **Public repository.** The independent public repository `sgttomas/SWBPIPE`
  is SWBPIPE's public home, replacing the sanitized-export mechanism. The
  verified import may be published before scan signature. The owner-signed
  D-20/DEC-058 repository scan, including the full private-term scan and
  finding dispositions, gates v1.0 (DEL-10-04:1; exit criterion 16).
- **Embedded agent.** The shared Chirality engine's agent integration is
  embedded in the desktop, and the agent runs on a harness installation the
  person selects or asks SWBPIPE to install (DEL-16-06). The aim is an agent
  in SWBPIPE that operates the application effectively, ahead of workflow
  governance working perfectly.
  Earlier designs, DEC-041 among them, are historical context only: note what
  was done, but do not take from it, because there are better examples
  elsewhere now and the connection is better designed from fresh ideas. The
  connection is recorded in the owning scope (DEL-16-06).

**Opening duty.** At session start, Agent 0 reports the path from the current
state to that target, the work that can proceed independently, what it needs
from the owner to keep that work moving (decisions, credentials, host
conditions) and any open `nightly` issue. Once the owner has steered, it runs
the independent work in parallel, starting each Type 1 agent in a new thread.

**Working posture.** Agent 0's top priority is to keep productive work moving
toward the publication goals. Testing and documenting are necessary and easy
to get absorbed in, so repeated cycles of them are not allowed to stall
development. The INTERLOCUTOR, where one is selected, reminds Agent 0 of this
when the circumstances arise. In practice:

- Testing and documenting serve the next step, not their own completeness.
- Group known CI failures by cause instead of re-examining each job.
- Use CI waits for other work.
- When something outside Agent 0's authority blocks work (the host, another
  project, a reserved choice), bring it to the owner at once as one decision
  with a recommendation, and keep the other lanes moving.
- Act on authority already given. Do not re-ask a settled decision.
- Budgets, caps and gates that Agent 0 sets itself are its own to change.
  Label them as its own when stating them.

**Testing.** Agent 0 decides and orchestrates the tests a change needs; the
owner does not approve each test. Agent 0 either tests as it sees fit or puts
controls in place that it can manage itself, because its role is to keep
productive work moving. Controls it adds are its own, under the posture above.

## Benchmark method (summary)

The validation lane proposes the set; this section records the method only:
- **Scope.** Mechanics only: displacements, rotations, element forces and
  moments, support loads, frequencies, mode shapes and spectrum responses.
  Stresses and code checks are left out.
- **Models.** All invented. A seeded generator covers model families from
  straight spans to nonlinear supports, hangers and dynamics. Closed-form
  members give an independent third value. Where no closed form exists, the
  comparison with the program is the validation: in the owner's words of
  14 November 2026, CAEPIPE is "a trusted validator model".
- **Inputs.** Each code-dependent input that changes mechanics is held equal on
  both sides. Where it cannot be held equal, it is named and carried by a
  one-parameter series. Comparisons are used to find and fix SWBPIPE's defects;
  no factor, default or tolerance is set in SWBPIPE only to make a result
  agree.
- **Screening profile.** Agent 0 screens with these values, proposed by the
  validation lane. The owner's review of the full record decides, not the profile. Each
  is a relative tolerance, plus a printed-resolution floor per result kind:

  | Class | Tolerance |
  |---|---|
  | Every input held exactly | 1e-4 |
  | A named inexact input remains | 5e-3 |
  | Nonlinear | 2e-2, and support status must match exactly |
  | Modal | 5e-3 on frequencies, MAC ≥ 0.99 |
  | Spectrum | 1e-2 on displacements and rotations; 5e-3 on element forces, moments and support loads |

  The modal and spectrum classes, and the references frozen for them, apply
  when those analyses are taken up after v1.0 (Direction, "Seismic").

  The spectrum class was set before any spectrum comparison run, from its
  closed-form references alone, never from comparison results, and was
  reported to the owner. It applies to combined magnitudes whose two sides
  correspond: the same periodic modes, matched mode by mode, with no repeated
  cluster; the same modal, directional and rigid-response rules; and every
  periodic mode and the rigid frequency inside the spectrum's tabulated range.
  A row that fails one of these conditions, including a repeated-cluster or
  mode-set mismatch, is a finding, not a tolerated difference. On the
  references' own computation, with no product result involved, SWBPIPE's
  stated formulation has a smallest margin of 5.87 over the consistent-mass
  combined and rigid-response population at 8 members or more (a force under
  the missing-mass correction with the continuum's periodic classification,
  8.52e-4 as summarized), and 34.3 on the benchmark pipe's case C at 8 members
  (the tip support reaction under the absolute sum, TWO spectrum). DEL-04-10
  REQ-008 states its derivation, applicability and governing rows. The formulation
  difference predicted with the references before any comparison is a frozen
  reference and is changed only on independent grounds. Values are only
  tightened.
- **Findings.** Any result outside the profile, an unmatched row, or a status,
  refusal or mode-count mismatch is a finding.
  - Triage order: mapping check, closed form, then SWBPIPE's own invariants,
    then a convention series.
  - Each finding is classed as SWBPIPE's to fix, a documented convention
    difference, or unexplained.
- **Review and publication.** Agent 0 screens against the profile each run
  that exit criterion 11 counts as screenable, names every other run with its
  reason, and flags anything of merit; the owner then reviews the full record,
  unmatched results included.
  Agreement is published once the owner has checked the CAEPIPE licence for
  benchmark clauses, and `docs/IP_AND_DATA_BOUNDARY.md` §6.2 is amended to
  match. Other evaluation stays private.

## Exit criteria

Criteria 7 and 9 are met by a reported measurement, not by a threshold. The
30-minute aim in criterion 7 and the comparison times in criterion 9 are
Agent 0's values, set from intended use and representative examination; a
revision explains why the value remains adequate. Exceeding one does not
alone justify relaxing it.

1. **One model, every required analysis.** An invented reference system solves on
   EX in the desktop with no admitted family refused. It contains:
   - pressure, realized bends, a tee with user modifiers, an eccentric reducer,
     valves and flanges, and an expansion joint with tie rods;
   - linear restraints, a gap, lift-off, friction, a variable spring and a
     constant-effort support.

   The analyses are: sustained, operating, expansion as the operating minus
   sustained difference, hydrotest, wind, three-axis static seismic with SRSS
   and absolute-sum combination, seismic anchor movement and hanger sizing.
   The declared basis of the expansion difference on EX is built before
   release (Direction, "One route"), and the reference system's RS-EXP then
   declares it; until then RS-EXP is published as a plain subtraction
   (LIM-038). The held-status subtrahend (LIM-004) is shown on references of
   its own, not by the reference system. Modal and response-spectrum analysis follow
   after v1.0 (Direction, "Seismic").

   *Owning deliverables:* DEL-04-07 (one route); DEL-03-03 to DEL-03-06 (components); DEL-04-03 and DEL-04-04 (supports); DEL-05-01 and DEL-05-02 (loads, cases, combinations); DEL-04-11 (hanger sizing).
2. **Benchmarks.** Each analysis in criterion 1 passes closed-form or
   hand-calculation benchmarks on invented cases that exercise that analysis,
   using references frozen in `validation/references/` with an independent
   generator.

   In both solver modes, the solved reference-system fixture passes every
   reference check that its cases admit (DEL-09-01 AC-009). The fixture
   specification names them (`fixtures/reference_system/SPECIFICATION.md`
   §9). An applicable check counts as met only when demonstrated. Checks that
   require pending cases apply when those cases are admitted.
   - The checks include support force and moment balance against case
     weight, including hydrotest weight. The change in support force and
     moment resultants from sustained balances each wind or static seismic
     load resultant. The anchor-movement reaction difference is
     self-equilibrated. The expansion difference and the static seismic SRSS
     and absolute-sum combinations are checked against their definitions.
     The checks also include the presence of the specified tee stress rows
     and agreement of the constant-effort support's published applied load and
     support action with its entered load in cases that use that load.
   - For numerical comparisons, use independent references applicable to the
     fixture revision under test. The packages `reference_system`,
     `reference_system_r1_ce`, `reference_system_pending_cases`,
     `reference_system_arrangement`, `reference_system_generated_loads` and
     `reference_system_generated_loads_r2` state their respective bases and
     status. `reference_system_generated_loads` holds per-load and warning
     references for the wind and static seismic cases;
     `reference_system_pending_cases` remains the reference for EQ-6.
     Section 9 also defines identities that require no package.
   - No independent solution of the full system's response is frozen, so
     these checks do not establish the response throughout the system.

   *Owning deliverables:* each analysis's deliverable under criterion 1, with DEL-09-01 for the reference system.
3. **Limitations.** Every remaining refusal of a capability these criteria require is listed in the
   release limitations and declared acceptable by Agent 0. What is shown to
   the owner with the request for the verdict is one short list: each entry
   names the requirement the refusal affects and says in a few sentences what
   a user meets, the reason, and what the user does instead. An entry
   written earlier at greater length is cut to that form once, before the
   request, when the product's behaviour has settled; what it established in
   detail stays in the pull request and the tests that established it.
   Declaring a refusal acceptable is a limitation
   decision: it does not demonstrate the refused capability, and it does not
   make an unmet criterion met.

   *Owning deliverables:* the deliverable that owns each refusal; the list is `docs/RELEASE_LIMITATIONS_v1.0.md`.
4. **Shareable report.** A user releases, saves and prints a report for results
   on either route, with the §19.3 notice and a reproducible canonical hash.

   *Owning deliverables:* DEL-08-01, DEL-12-02.
5. **CSV export.** Every results table in the desktop exports to CSV.

   *Owning deliverables:* DEL-08-04.
6. **MBF round trip.**
   - The desktop saves the reference system as MBF with no family of criterion 1's
     reference system omitted
     or unsupported in the loss report.
   - The desktop imports it back with the same entity identities.
   - **Family list.**
     DEL-17-04 excludes
     combinations, which combine solved results, from criterion 6's families.
     Combination coverage is judged under criterion 1 (DEL-05-02). The other refusals in DEL-17-04
     still stand; criterion 6 remains
     unmet.

   *Owning deliverables:* DEL-17-04, DEL-07-12.
7. **Authoring time.** After the interface gate of criterion 8 is passed, a
   person enters the reference system from blank by run sheet and solves it,
   once, and the time is reported to the owner before the verdict. Thirty
   minutes is the aim the interface work serves. It is not a threshold.
   Criterion 7 is met when the owner receives the entry time, solve waiting
   time and total for the unassisted entry and completed static solve defined
   by DEL-07-02 AC-010 and VER-007, before giving the criterion 8 verdict.
   Agent 0 set this on 28 November 2026;
   the run sheet's own estimate for the fixture as it stood was about 76
   minutes, and a number no one has timed is a poor gate.

   *Owning deliverables:* DEL-07-02, DEL-07-06.
8. **Usability.**
   - Every use case in DEL-07-06's acceptance criteria completes in the desktop
     with no step outside it. This is tested thoroughly before the owner is
     asked.
   - Before the owner or any other person is asked to use the desktop, two
     independent reviewers each score its interface, from a walkthrough of
     those use cases in the launched application, on DEL-07-06's nine
     interface criteria. Both give at least 4 overall on every criterion, and
     neither gives any use case less than 3 on any criterion that applies to
     it, with no applicable criterion left unscored (DEL-07-06 REQ-017 and
     AC-008).
   - The owner then uses the desktop (Direction, "First use"), and, when asked
     for the verdict on the release-bound revision, answers yes or no on
     whether it is ready. The criterion is met on yes.

   *Owning deliverables:* DEL-07-06.
9. **Performance.** On the 16 GiB base machine, DEL-04-05 measures the time
   from desktop run request to verified first paint at a series of rack sizes
   for each exact-route profile, linear static and nonlinear operating. The
   release limitations identify the racks and their omissions, give the
   whole-clock time at each completed size, and identify any refused or
   stopped runs. For each profile they state the largest measured size that
   completed within the 12 GiB per-invocation budget, or that none did. Among
   those completed runs they also state the largest measured size within the comparison time,
   or that none reached it. The comparison times are 10 s for linear static
   and 60 s for nonlinear operating. They are aims for later releases.
   Criterion 9 is met when the measured series for both profiles is reported.
   No particular node count is required. Solver refactoring to increase the
   measured sizes is deferred beyond v1.0. The owner,
   28 November 2026: "I
   think we can scale back what we're solving in v1.0 to something less
   ambitious because initial use and testing won't probably go so large.
   Subsequent releases could improve the efficiency of the solve."

   *Owning deliverables:* DEL-04-05.
10. **Autosave.** It is on by default; a crash loses at most one interval.

    *Owning deliverables:* DEL-02-05.
11. **Benchmark set.** A run is screened against the benchmark method's
    tolerance profile, and its findings are triaged, where the benchmark
    manifest gives it a SWBPIPE counterpart, the conditions it names for that
    run are met, and a print of the run exists that meets DEL-17-05's
    comparison requirements for its route, batch or window. Such a run is
    screened in every value that can be compared, and its unmatched results
    are findings. Any other run is named with its reason in the full record
    and is not counted as screened: a run without a counterpart, such as an
    NRL mode-sum run or the member of an alternative pair that was not
    analysed, one whose conditions are not met, or one with no such print. A
    dynamics run with a counterpart that was captured is kept as a reference
    and is screened when modal and response-spectrum analysis are taken up
    after v1.0; one that was not captured is named with its reason in the
    full record. Unmatched results stay in the full record, which the owner
    has reviewed.

    *Owning deliverables:* DEL-17-05.
12. **Reproduction.** A fresh reproduction bundle exists at the release
    candidate.

    *Owning deliverables:* DEL-09-04.
13. **Documentation.** The user guide and theory notes cover every analysis
    in criterion 1: inputs, method, assumptions and limitations. They state that
    SWBPIPE does not determine code compliance.

    *Owning deliverables:* DEL-11-01, DEL-11-03.
14. **Content check.** The release-candidate protected-content scan is signed
    off by the owner (DEL-08-05:2).

    *Owning deliverables:* DEL-08-05.
15. **Build and licence.** The build is signed and notarized, and MIT is
    recorded consistently.

    *Owning deliverables:* DEL-10-04.
16. **Public repository.** `sgttomas/SWBPIPE` is SWBPIPE's independent public
    home, with the release candidate bound to its repository revision and
    standalone build/test/CI verification. Before v1.0 release, the owner has
    completed and signed the D-20/DEC-058 scan of that repository, including
    the full private-term scan and per-finding dispositions; unresolved
    blocking findings prevent release. The verified migration import may be
    pushed before signature. A merge, passing check or unsigned scan
    does not supply the owner's signature or release acceptance (DEL-10-04:1).

    *Owning deliverables:* DEL-10-04.
17. **Embedded agent.** From a person's request in the desktop's conversation
    panel, the embedded agent builds the reference system, solves it and
    reports its key results, through SWBPIPE's capability catalog. Every change
    goes through the one operation route and is applied on the person's
    acceptance or within autonomy the person granted; the agent records no
    acceptance, approval or reliance (F-PIP-3).

    *Owning deliverables:* DEL-16-06.
18. **Numerical claims.** A case governed by DEL-04-01/REQ-015 that is
    presented as having passed its integrity check, or as established, has the
    bound and standing that requirement states. Only the modal eigenproblem's
    integrity checks governed by DEL-04-09/REQ-003 and REQ-004 are outside
    this criterion. A static state-case solve used by a modal analysis,
    including its nonlinear support-state confirmation, remains within this
    criterion. The error-bound argument is justified under its stated
    arithmetic model, and the product establishes its case-dependent
    conditions; an unproved multiple of a condition estimate does not
    establish an upper bound. Where the integrity check finds sensitivity, or
    is unavailable for a reason DEL-04-01/REQ-015 names, the solve is reported
    as numerically sensitive with its named reason. Where the solver's checks
    find nothing against a case and the bound they rest on is not verified for
    that case, a person is told what was done and found: that the solver's
    checks found no problem, and that these checks look for numerical trouble
    and do not measure the error. The case is not reported as numerically
    sensitive on that ground, and it is not presented as having passed an
    integrity check, as verified or as established. A converged nonlinear
    state is presented as confirmed only when DEL-04-01/REQ-016's enclosures
    establish every nonlinear support's state, as DEL-04-04/REQ-013 and
    DEL-04-07/CLM-002 require. Where the solver's confirmation reports a state
    established while the bound its enclosures rest on is not verified, a
    person is told that the solver reports it established and that the
    confirmation rests on the solver's own error estimate; where the
    confirmation did not run or did not establish a state, that is said with
    its named reason. Readers and consumers preserve these outcomes and apply
    the standing and admission rules their scopes state (Direction, "Outputs",
    says where numerical standing alone stops being a ground for refusal);
    admission asserts no bound.
    That the bound is not verified is carried as a field in every verdict and
    file output a consumer reads. A verdict here is a statement of a result's or
    a case's numerical standing. An admission, which answers only whether a
    result or a row may be used, is not a verdict and carries no field, and a
    reply that reports facts about rows states no standing and carries none;
    every file output made from an admitted use carries the field. The result
    document is the solver's own report: readers and carriers consume it, it is
    not a file output in this sense, and it carries no field. For v1.0 the
    product verifies the bound for
    no case (LIM-026). A claim derived from a case's bound, such as a
    combination certificate's verdict over its operand cases or a statement
    that a case is stress-free within a stated bound, is the solver's own
    message and is shown as one, under the statement that SWBPIPE has not
    independently checked the error bound it rests on. A capability these criteria require that is refused on this ground is
    a refusal under criterion 3; declaring that refusal acceptable does not
    make an unmet criterion met.

    *Owning deliverables:* DEL-04-01 (integrity bound and nonlinear enclosures); DEL-04-04 and DEL-04-07 (support-state confirmation and publication); DEL-05-02 (ordinary product reader); DEL-04-08 (retained-result reader, reader bindings and test verifier). The viewer, report, export, rule-binding and modal-state consumers apply their existing rules under their own deliverables (DEL-07-05, DEL-08-01, DEL-08-04, DEL-06-03, DEL-04-09).

## Reserved to the owner

- Acceptance, issuance and release, and the verdict on the product: the
  owner's yes or no under exit criterion 8.
- Publishing a release, and publishing benchmark agreement.
- Licence, legal and professional sign-off: the content and repository scans
  of exit criteria 14 and 16, the check of the CAEPIPE licence for benchmark
  clauses, and signing the build.
- The owner's review of the full benchmark record (exit criterion 11). Agents
  operate the owner's CAEPIPE, read its results and compare them privately; what
  is reserved is the owner's review of the benchmark record and the licence
  check before any agreement is published.
- Purchases, credentials, and repository protections and settings.
- Release authority: waiving a release gate, or accepting a risk as the act of
  releasing.
- The native-smoke `expected.json` values.
- Amending `docs/PRD.md`.

For the native-smoke `expected.json` values only: where a value must change
solely as the direct consequence of a decision Agent 0 has made on the
product's own grounds, Agent 0 may make the change, with independent review,
and states it in the pull request. The owner, on 2026-11-20: "You can have my
delegated authority in matters consistent with this pattern I've just
provided. (coherent and consistency in those four aspects in support of
engineering judgment to keep the design implementation moving forward)"; the
four aspects are what the application is, what it can know, what it does and
what it values. Every other item listed above stays the owner's: acceptance,
issuance, release and the verdict on the product; publication, including
benchmark agreement; licence, legal and professional sign-off; the review of the
full benchmark record; purchases,
credentials, and repository protections and settings; release authority; and
amending `docs/PRD.md`. An expected value still never changes to fit the
implementation.

Agent 0 decides what else the target needs, under the grant in `AGENTS.md`
("Posture for this phase"): changing an exit criterion or its value on product
grounds, declaring a remaining refusal acceptable (criterion 3), technical
risk decisions and technical holds, however near release is. Agent 0 may
revise what the target requires; it may not treat an unmet requirement as
passed, and it does not exercise the owner's release authority. A hold that
waits on evidence still waits on it. A numerical reference expectation is
changed only on independent grounds, never to fit the implementation. The
release limitations that criterion 3 refers to are kept in
`docs/RELEASE_LIMITATIONS_v1.0.md`, where lanes draft entries.

Decisions edit the text they govern. This file is not a log and holds no
status; Git keeps its history.
