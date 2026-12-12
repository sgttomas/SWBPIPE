---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-02-03
package_id: PKG-02
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-194, SOW-238, SOW-239]
package_objective_refs: [OBJ-007]
---

# New expected values: how supports behave

## Purpose and Objective Traceability

The rebuilt solver is shown right, for the support behaviours the earlier
version lacked or refused, against expected values produced without product
code (`docs/PRD.md` §6, PRD/CON-02 and PRD/CON-03: "Agreement with independent
references and worked calculations is the standard, and CON-02 states it as a
rule"). Each package supplies its values before the change of mechanics it checks.
Independent derivations and isolated reproduction establish their basis.

The piece of work is DEL-02-03 in PKG-02, "Expected values and recorded
results", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 11, 15 and 16). It is in phase 3, second
path, and of size L. Several independent generators share the models
for support laws, local axes, inclined directions and hanger sizing.
The packages include the controls that distinguish the physical effects
and supply independent evidence for actual changes to friction results.

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-194 | "Solver results are shown against independent references and worked calculations (the reference packages and the benchmark models); that is the standard of numerical demonstration, and CON-02 states it as a rule." This piece supplies the independent references for how supports behave. DEL-02-02 (the carried packages) and DEL-02-04 (new values for loads, stresses and combinations) share the item. | OBJ-007 | PRD/CON-03; `docs/PRD.md` §7 |
| SOW-238 | "A solved result agrees with its expected value by the rule CON-02 states, in full; ...". Every expected value this piece gives for a solved result is held by that rule; a package states a criterion of its own only where PRD/CON-02 keeps one (REQ-008). DEL-02-01, DEL-02-02 and DEL-02-04 share the item. | OBJ-007 | PRD/CON-02 |
| SOW-239 | "A reference, carried or new, shows a physical effect by a case in which leaving that effect out would change at least one compared response by" the measure PRD/CON-02 gives. Each effect this piece's subjects name is shown so (REQ-006). DEL-02-02 and DEL-02-04 share the item. | OBJ-007 | PRD/CON-02 |

OBJ-007: "Solver results agree with the independent expected values of the
reference packages and benchmark models that carry over, and anyone can read
how a number was computed." Its check is "Every carried and new reference
package against the rebuilt solver", carried by "DEL-02-02 to DEL-02-04; each
piece of work that first makes a package solvable" (section 16, "Each
objective").

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- An **expected value** is a number, or a support state, that a solve of a
  stated model in a stated case must give. It is **independent** when it was
  produced without product code (PRD/CON-02; section 3, "reference packages,
  benchmark models": "Expected values produced without product code").
  **Product code** is the rebuilt product's code and the earlier version's code
  at `a47e75ffc9`, from which the kept solver comes (PRD/CON-01). **Output of
  product code** is anything product code produced: a solve of the rebuilt
  product or of the earlier version, and DEL-02-01's recorded results. A
  reference package's expected values were produced without product code
  (PRD/CON-02), so they are not output of product code.
- A **reference package** holds invented models, their expected values, the
  **generator** that computes the values, and a README.
- **Agreement** of a solved result with its expected value is the rule
  PRD/CON-02 states, in full (section 3, "reference packages, benchmark
  models"). A **criterion of agreement** stated by a package holds only where
  PRD/CON-02 keeps one: where along a member a stress is greatest, and a
  quantity formed without a solve or the forming of a combination from given
  results, which take the rule where their reference states none.
- The **subjects** are the items in `Deliverables.csv`, lettered here
  so that each criterion over them names the list:
  - (a) gaps, friction supports and rests that lift off, each acting along an
    inclined direction;
  - (b) friction acting in the plane of the support;
  - (c) a snubber in a case marked as one in which snubbers act;
  - (d) a case solved with the rests that lifted off in another, solved, case
    left out;
  - (e) a spring support locked in a case;
  - (f) a spring support left out of a case;
  - (g) friction switched off in a case;
  - (h) support loads in the support's own axes,
  - (i) inclined anchors, guides, line stops, linear and variable springs,
    constant-effort hangers and snubbers, two inclined stops at one node,
    imposed displacement at an inclined support and prescribed translation
    at an inclined stop's node, each in a model with a nonlinear support,
  - (j) sizing an inclined hanger and sizing with a weight case solved
    on another case's lifted rests.

  A **spring support**, for (e) and (f), is each kind PRD/REQ-016
  names: a linear spring, a variable spring and a constant-effort hanger
  (PRD/REQ-016; section 3, "locked, left out, acts as designed").

Outputs:

- **OUT-001** — The reference packages for subjects (a) to (j): invented models, their independent expected values, each package's generator and README. Planned code location: `product/reference/`, which holds "the new expected values" among the pieces of work of PKG-02 (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-194.
- **OUT-002** — Each package's own checks: the generator, run again apart from the product, writes the committed values; every subject has a package; every value is identified and held by PRD/CON-02's rule or by a criterion PRD/CON-02 keeps. They are tests a change to a package bears on. Serves SOW-194.

Claims:

- **CLM-001** — Where the work lands. DEL-02-03 lands in no part of the product: "none (reference data)" (section 15, Allocation). It defines no published entry (section 14), removes no departure (section 13), and no section 15 order names it. No row of `EarlierVersionAccount.csv` names it, so it moves nothing of the earlier version. No row of `ReferenceClassification.csv` names it; that register says the earlier version's `validation/references/op_mf_held_status/` "does not carry" and is "Read when" the expected values of PRD/REQ-017 "are written"; DL-18 says those values "are written new (DEL-02-03); the held-status package is read but does not carry", because it "holds every support's state" where PRD/REQ-017 "asks only that lifted rests be left out"; and that the carried `validation/references/snubber_static/` is used unchanged only for unmarked cases, including inclined ones, with no snubber action. Its alternative refusal and dynamic-only wording do not govern. It changes no path a recorded result passes through, so it carries no comparison under PRD/CON-01 (section 15, "Numerical changes"). A solved result is held to its expected values by the rule PRD/CON-02 states, which for solved results takes the place of any tolerance a reference states; PRD/CON-01's test is unchanged (section 3; section 19, "Tolerances"; DL-50). This scope copies none of the rule's numbers.
- **CLM-002** — The independent packages precede the mechanics they check (DL-14). Subject (h) precedes DEL-03-09 in phase 3. That piece runs the available cases through real records and checks further directions as they become solvable. Subjects (e) to (g) precede DEL-03-03, (a), (b) and the inclined constraints of (i) precede DEL-03-04, (c) and the acting inclined snubber of (i) precede DEL-03-05, (d) precedes DEL-03-06 and (j) precedes DEL-03-10. Before DEL-04-01 combines supplied rows, give DEL-02-04 the independently worked inputs for its shared inclined and snubber controls. Each first user runs the applicable package and later changes affecting values, states or interpretation carry both applicable comparisons through the affected paths, including DEL-02-01’s inherited-miss check (sections 15 and 16).
- **CLM-003** — What neighbouring pieces of work own, which a builder might take for this piece's. The mechanics the values check are `DEL-03-03`'s (support behaviour per case), `DEL-03-04`'s (inclined gaps, friction and lift-off; friction in the plane), `DEL-03-05`'s (the snubber's two-step solve) and `DEL-03-06`'s (a case on another case's lifted rests); producing support loads in the support's own axes and holding them to these values, and the support states with locked and left out among them, is `DEL-03-09`'s (`Deliverables.csv`; DL-50, (A9)). Running a package against the rebuilt solver is the piece's that first makes it solvable, and every later piece's that section 15 has carry PRD/CON-01's comparison (section 16, OBJ-007; section 15). Hanger sizing is `DEL-03-10`’s. Inclined supports in wholly linear models on the exact route are `DEL-03-13`'s, held to carried values (`Deliverables.csv`). The carried reference packages, the gap, friction, lift-off, inclined-restraint, hydrostatic-test and unmarked-snubber packages among them, are `DEL-02-02`'s. New expected values for wind with elevation, lining and coating weight, several operating conditions in one model, the hydrostatic test case, the stress parts, combinations and envelopes, the totals of PRD/REQ-094, point loads inside a span and the cancellation solve are `DEL-02-04`'s (`Deliverables.csv`; DL-50, (A10)); this piece's values for subjects (e) and (f) hold in a case of any kind and are not presented as the hydrostatic test case's values. The captured requests, the translator, the recorded results and the one comparison, which applies PRD/CON-01's test and PRD/CON-02's rule, are `DEL-02-01`'s. The committed 1,000-node rack is `DEL-02-05`'s. The model's record fields, per-case support behaviour and the snubber marking among them, are `DEL-05-01`'s (section 15, MOD-02). The generator comparison and the selection of the tests a change bears on are `DEL-01-02`'s; the scans for what must never enter the repository are `DEL-01-05`'s; removing the earlier version's code is `DEL-01-06`'s. The rule of agreement is PRD/CON-02's, and a change to it is the owner's.
- **CLM-004** — What is the owner's here: the rule of agreement and every threshold in it (PRD/CON-02), with the exception PRD/CON-02 makes for a carried reference that asserts no accuracy, which is not widened without the owner; a change to `docs/PRD.md` or to the decomposition; acceptance (`AGENTS.md`, "The owner's").

Not settled by the sources, and stated here as such:

- How a package gives its models to the piece that runs it: as models in the
  rebuilt format (the record fields are DEL-05-01's, defined in phase 2), or as
  inputs from which that piece's test builds them. Either way the expected
  values meet REQ-002. The piece that runs them applies PRD/CON-02's rule
  through DEL-02-01's one comparison (`Deliverables.csv`, DEL-02-01).
- Whether a value a generator holds as a stored number, and writes out
  without computing it from the package's models, counts as "reproduced by
  its own generator" (section 16). The sources do not say. What they do say
  is that each value is "produced without product code" (PRD/CON-02), and
  that independence which cannot be checked from what the repository holds
  is not shown (section 11 says so of one benchmark group's record, which
  "was never in the repository"). So this scope passes a number of that kind
  only where the repository holds a derivation that yields it, which the
  reviewer follows (AC-003, VER-004); a stated origin alone, such as "worked
  by hand", does not pass it. The same holds for a number the generator
  computes with that is itself a result rather than a statement of the
  model: a force, a moment, a displacement, a rotation, a stress or a
  support's state held in the generator or in a file it reads.
- What a README holds. `Deliverables.csv` names READMEs among the artifacts
  and the sources say nothing of their content. This scope's checks read from
  it the files the generator reads (VER-001).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Independent expected values exist for each of the subjects (a) to (j): in (a), for each of the gap, the friction support and the rest that lifts off; in (e) and (f), for each spring support. Source: `Deliverables.csv`, DEL-02-03; SOW-194; PRD/REQ-016, PRD/REQ-020, PRD/REQ-021, PRD/REQ-017, PRD/REQ-022, PRD/REQ-046; decomposition sections 11 and 16.
- **REQ-002** — Each expected value is produced without product code, by its package's own generator. The generator reads, imports and runs no product code and no output of product code (ontology). Reference data produced without product code may be read: no source bars it, and DL-18 has the held-status package read when the values of subject (d) are written. The values of subject (d) are written new: none is carried from the held-status package, which does not carry (DL-18). Source: PRD/CON-02 ("whose expected values were produced without product code"); section 3 ("Expected values produced without product code"); section 11, "Independence" ("none of the carried expected values comes from product code, as far as a search of every generator shows"); section 16, DEL-02-03's row ("reproduced by its own generator, independent of product code"); DL-18.
- **REQ-003** — Each package's generator, run again apart from the product, writes the package's committed expected values as committed. Source: section 16, DEL-02-03's row ("Each new package's values reproduced by its own generator"); PRD/CON-04 ("Generated files are checked against their generators").
- **REQ-004** — Each package lands on `main` before the piece of work whose mechanics it checks (CLM-002). Source: DL-14; sections 11 and 16.
- **REQ-005** — Each package holds the models its expected values belong to, its generator and a README. Each expected value names its model, case, place, quantity and unit, so that it can be compared with the rebuilt solver's value; a force, a moment or a support load names its axes and what its sign means: which body the load acts on, and which axis. Source: section 3 ("Expected values produced without product code, and the models they belong to"); `Deliverables.csv` ("reference packages with generators and READMEs"); section 16, OBJ-007 ("against the rebuilt solver"); PRD/REQ-046.
- **REQ-006** — Each physical effect a subject names, listed below for each subject, is shown as PRD/CON-02's sentence on a reference showing a physical effect says ("A reference shows a physical effect by a case in which leaving that effect out would change at least one response compared by" the measure it gives, against "the error allowed for it" by PRD/CON-02's rule), the separation established from the package's generator on the same inputs with the effect left out, never by running the product. Each behaviour a subject excludes, also listed below, gives a value that differs from the expected value by more than the error PRD/CON-02's rule allows for it. Source: `Deliverables.csv`, DEL-02-03 ("each physical effect is shown by a case in which leaving it out changes at least one compared response"); section 16, DEL-02-03's row; SOW-239; DL-50 ("New expected values show a physical effect as CON-02 says"); PRD/CON-02. For each subject:
  - (a): each support acts along a direction with components along at least two of the model's axes, and for each kind there are cases ending in each state PRD/REQ-023 names for it: a gap open and closed; a rest resting and lifted off; a friction support holding, sliding and out of contact. The effect is the inclination: for each of the gap, the friction support and the rest that lifts off, at least one case shows it, left out by taking the support's direction along the model's axis nearest it, and each support's direction has one nearest axis of the model. The unique nearest axis removes inclination without an arbitrary choice between tied axes. Source: PRD/REQ-020; PRD/REQ-023; section 16, DEL-03-04's row ("values; states").
  - (b): the friction support is loaded along both directions of the plane of the support at once and slides. The effect is friction acting as one resultant in that plane, left out by friction acting along each of the plane's two directions separately. Source: `EarlierVersionAccount.csv`, row P-04b ("Friction acts as one resultant in the plane of the support"); `Deliverables.csv`, DEL-03-04 ("friction acts in the plane of the support as real friction does"); PRD/REQ-023 ("sliding"); section 11. Include an inclined plane. Resolve contact and the two tangential components independently. Also give a physically confined example retaining one-dimensional friction. Establish confinement from the model and reference before examining differences. A load in one direction alone cannot establish confinement.
  - (c): the marked case has loads named as the occasional ones a snubber resists and loads that are not; the position from which a snubber resists movement, found by the first step, differs from its installed position; one snubber is rigid and one has an entered stiffness; and the same model is solved in a case not marked, in which no snubber acts. The effects are three: the snubbers acting at all, left out by the marked case solved with no snubber acting; each snubber resisting from its starting position, left out by its resisting from its installed position; and an entered stiffness, left out by that snubber rigid. Source: PRD/REQ-021; section 16, DEL-03-05's row. Include an inclined snubber with a nonzero reaction at an offset. Give its direction, signed components in both frames, resultant, point and moment about a stated point, with the sign convention. An omitted, reversed or doubled reaction and a wrong moment arm each disturb the balance. DEL-02-04(g) checks that balance.
  - (d): in the other case at least one rest lifts off and one rests; at least one rest left out would bear load in the dependent case were it not left out; and at least one other support that can change state ends the dependent case in a state different from the one it ended the other case in. The effect is leaving the lifted rests out, left out by the dependent case solved with those rests put back as rests. The excluded behaviour is holding every support's state from the other case. Source: PRD/REQ-017 ("Every other support responds to the case's own loads as it otherwise would"); DL-18; section 16, DEL-03-06's row.
  - (e) and (f): each spring support is solved in cases of one model with the same loads, acting as designed, locked and left out, and moves under those loads when acting as designed; where a kind carries a load of its own as designed, that load is not zero. The effects are locking the support and leaving it out, each left out by the support acting as designed. The excluded behaviours are holding the support rigid with its load still acting, and leaving its load on the pipe when it is left out. Source: PRD/REQ-016 ("Locked means held rigid where it was installed, with neither its spring nor its load acting. Left out means it neither restrains nor loads the pipe"). Give two springs of the same kind different settings in the same case. Distinguish their movements and loads from applying either setting to both.
  - (g): a friction support that holds or slides with friction acting is solved in two cases of one model with the same loads, friction acting and friction switched off. The effect is switching friction off, left out by friction acting. Source: PRD/REQ-016. Include two supports in contact and override the case choice for just one, showing that the other follows the case. Distinguish friction disabled while still in contact from loss of contact with friction enabled. Retain the normal reaction for the former.
  - (h): derive signed local force and moment components from the model components. For a directed support, normalize its direction to `e1`. Project the signed up vector (±X, ±Y or ±Z, IF-02) perpendicular to `e1` and normalize the projection to `e2`. When parallel or antiparallel, use the first positive model axis in X, Y, Z order perpendicular to up as the reference instead. Set `e3 = e1 × e2`. This gives a unique right-handed frame from one direction. Without a direction use the recorded load axes to preserve PRD/CON-01. Give the three dot products with the model vector for each directed load. Include up of both signs, parallel and antiparallel supports and a skew witness with every local component distinguishable from its model counterpart and a wrong transpose detectable. A vertical witness may legitimately have the identity frame. Source: PRD/REQ-020, PRD/REQ-046, sections 14 and 16.
  - (i): for each named support in the nonlinear models, include a direction with three nonzero components and a unique nearest axis. Cover the nine PRD/REQ-020 kinds across (a) and (i) beside a gap, a rest that lifts off and a friction support. Give movements, signed reactions and states. Where direction changes restraint, compare separately with the nearest axis and with the support removed. For a fully fixed anchor check the reaction and axes without assuming that rotating its direction changes its restraint. Remove one of the two independent stops in turn and omit each prescribed movement in its own case. Show both inclined stop reactions at the shared node. Check the unmarked snubber's lack of action separately from the effect of its direction when acting under (c). Source: PRD/REQ-010, PRD/REQ-020, PRD/REQ-021, `Deliverables.csv`. Separately supply finite inputs and independently worked representable responses for a direction the earlier version refused to scale (a `skew_restraints` direction-policy range case) and for an inclined model where ordinary formation overflowed or underflowed. The old refusal codes supply no numerical expectation.
  - (j): give the load held rigid along the hanger direction, travel along it with that load applied in each named case, and variation for a stated selection in place. Compare sizing along an inclined direction with sizing along an axis. Independently compare the weight case excluding the rests lifted in the named operating case with the weight case solved on its own. Identify the omitted rests. In each comparison the load changes by the physical-effect measure. Include a finite sizing input and independently derived held load above 2⁵³ in stated units with representable results. For example, scale the forces and stiffnesses of the inclined linear case by the same power of two and check the scaled load and unchanged travel. Source: PRD/REQ-017, PRD/REQ-022, P-24 and section 16.

- **REQ-007** — For each case of each package, the final states of the supports that can change state are given, taken together, as the combination or combinations of states the package admits, every such support in each, and a load the package gives for a combination may be given as a range for it (PRD/REQ-023; PRD/CON-02), every snubber has whether it acted (PRD/REQ-021), a support locked or left out is stated as locked or left out and not as one that carried no load (PRD/REQ-023), and a case solved on another's lifted rests names the other case and the rests left out (PRD/REQ-017). Source: as cited; section 16, the rows of DEL-03-04 to DEL-03-06 ("states"; "acted or not"; "messages").
- **REQ-008** — Every expected value a package gives for a solved result is held by the rule PRD/CON-02 states, in full; none of the rule's numbers is copied here. A package states a criterion of its own only where PRD/CON-02 keeps one: where along a member a stress is greatest, which "a reference that gives that place states"; and a quantity formed without a solve, or the forming of a combination from given results, which keeps the criterion its package states and takes the rule where it states none. The exception PRD/CON-02 makes for a reference that, as carried, asserts no accuracy is for carried references and is not open to a new package. Source: PRD/CON-02; SOW-238; section 3, "reference packages, benchmark models"; DL-50.
- **REQ-009** — Once landed, an expected value changes only on independent grounds, stated in the pull request that changes it; never to make a comparison pass, and never by hand apart from its generator. Source: PRD/CON-02 ("An expected value changes only on independent grounds"); PRD/CON-04 ("Nothing is kept correct by hand"); `AGENTS.md`, "Verification" ("An expected value is never changed to make a comparison pass") and "What the repository keeps" (the pull request records what changed and why).
- **REQ-010** — Every model and input is invented, and none is taken from a published code or standard. No package holds private data, a CAEPIPE result, or anything that evaluates CAEPIPE. Source: PRD/CON-05 ("No protected standards content and no user's private data enter the repository. Nothing that evaluates CAEPIPE is committed"); `docs/PRD.md` §5 ("It does not ship, reproduce or interpret published codes and standards"); `AGENTS.md`, "Boundaries".
- **REQ-011** — This is a change to reference data: its author adds targeted regression checks (VER-001, VER-002), and its independent reviewer runs the decisive comparison itself at the reviewed head (VER-012). Source: `AGENTS.md`, "Verification".
- **REQ-012** — DEL-02-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-01-02`, `DEL-01-05`, `DEL-01-06`, `DEL-02-01`, `DEL-02-02`, `DEL-02-04`, `DEL-02-05`, `DEL-03-03`, `DEL-03-04`, `DEL-03-05`, `DEL-03-06`, `DEL-03-09`, `DEL-03-10`, `DEL-03-13` and `DEL-05-01`; each is cited to its owner in CLM-003. It sets no threshold and changes neither `docs/PRD.md` nor the decomposition (CLM-004). Source: section 15, Allocation; `Deliverables.csv`.

- **REQ-013** — For each actual friction release under section 15 supply independently derived expectations for the affected model, case and quantity before agreement is claimed. Use only the relevant inputs. No release is presumed, no support state is released and uncovered results or changed states go to the owner unmet. Source: PRD/CON-01, PRD/CON-02 and sections 15 and 16.

- **AC-001** — Every subject (a) to (j), every named kind and configuration within (a), (i) and (j) and every spring support within (e) and (f) has at least one package that gives expected values for it. The list is taken from this scope, not from the packages that exist, and a member with no package is reported by name. Verified by VER-003.
- **AC-002** — Nothing a generator imports, calls or reads is product code or output of product code. Verified by VER-002.
- **AC-003** — Each generator computes the quantity of the subject it covers as the PRD clause naming that subject defines it, and reads and imports no product code and no output of product code, as a reader of the generator and of every file it reads finds. Every number an expected value rests on is one of three kinds: a statement of the package's models (geometry, material, section, support, load, setting); a number the generator computes from such statements; or a result (a force, a moment, a displacement, a rotation, a stress or a support's state) held as a number in the generator or in a file it reads, whether written out as an expected value or computed with, for which the repository holds a derivation that yields it from the models. A held result with no such derivation is not passed, nor is any expected value that rests on it. Verified by VER-004.
- **AC-004** — Each generator, run where no product code and no output of product code is present, writes its package's committed values as committed; with one committed value changed by hand for the check, the check fails and names that value. Verified by VER-001.
- **AC-005** — Each subject’s independently verified package lands before the corresponding mechanics in CLM-002. A check on a later live path runs when that path becomes available. Verified by VER-006.
- **AC-006** — Every expected value names its model, case, place, quantity and unit, and every force, moment and support load its axes and the meaning of its sign. Verified by VER-007.
- **AC-007** — Each package holds the models its expected values belong to, its generator and a README. Verified by VER-003.
- **AC-008** — Each package's models and cases meet the conditions REQ-006 gives its subject; for each effect REQ-006 names, the generator's values on the same inputs with the effect left out change at least one compared response by the measure of PRD/CON-02's sentence on a reference showing a physical effect; and for each excluded behaviour, the generator's value with that behaviour differs from the expected value by more than the error PRD/CON-02's rule allows for it. Subject (h) covers the signed axis and fallback cases. Subject (c) supplies a reaction whose direction and moment are distinguishable. The checks of (e) to (g) distinguish individual choices from applying one setting to all supports. Verified by VER-005.
- **AC-009** — For each case of each package, the combination or combinations of final states the package admits, each covering every support that can change state, whether each snubber acted, each support locked or left out as such, and for a case on another's lifted rests the other case and the rests left out, are given; the supports are taken from the package's model, and one with none fails by name. Verified by VER-008.
- **AC-010** — Every expected value is either a solved result, held by PRD/CON-02's rule, or of a kind for which PRD/CON-02 keeps its package's criterion; a value of neither kind, or a place where a stress is greatest with no criterion its package states, fails by name. Verified by VER-009.
- **AC-011** — A pull request that changes a committed expected value states the independent grounds for it and is not made to make a comparison pass. Verified by VER-010.
- **AC-012** — Every input is invented, and the packages pass the scans for protected standards content, private data and anything about CAEPIPE. Verified by VER-011.
- **AC-013** — The pull request's independent reviewer, at the reviewed head, runs VER-001 and VER-002 itself and records the result. Verified by VER-012.
- **AC-014** — The work holds none of the acts CLM-003 gives to other pieces of work and sets no threshold. Verified by VER-013.

- **AC-015** — Each release of a recorded friction result claimed by DEL-03-04 has a matching independent derivation under (b), reproducible by the package checks. A general friction example cannot stand for another case. Verified by VER-014.

## Production and Verification Method — Praxeology

Choices that define the product:

- The packages are kept at `product/reference/` (CLM-001). How they are
  arranged there, and in what language a generator is written, is the work's
  to choose within REQ-002.
- The models are invented, and kept small (AX-001).
- Each package's checks are tests a change to the package bears on, run in the
  change check (PRD/CON-04; section 16, DEL-02-03's row: cheap). Which tests a
  change runs is DEL-01-02's selection.

Verification:

- **VER-001** — Executable check (observes each package's regenerated files beside its committed ones): only the package's generator and the files its README names as read, and no committed expected-value file of the package, are copied to an empty directory outside the repository with no product code and no output of product code present, its generator is run there, every regenerated file must match the committed one, and a committed value changed by hand must fail it, naming the value.
- **VER-002** — Executable check (observes what each generator imports, calls and reads): searches each generator and every file it reads for product code, the earlier version's code, DEL-02-01's recorded results and other output of product code; a generator given a planted import of product code, as a control, must fail it.
- **VER-003** — Executable check (observes the packages' declared subjects and contents against the list of subjects in this scope's ontology and REQ-001): fails naming each subject, kind or configuration of (a), (i) or (j), or spring support of (e) and (f) with no package, and each package without its models, generator or README; a package's declaration removed for the check must fail it.
- **VER-004** — Judgment by an independent reviewer who did not write the package: reads each generator and every file it reads (what it imports, calls and reads), confirms none is product code or output of product code, judges whether it computes the quantity its subject's PRD clause defines (PRD/REQ-016, PRD/REQ-017, PRD/REQ-020, PRD/REQ-021, PRD/REQ-022, PRD/REQ-023, PRD/REQ-046), names any it does not, and for each number held in the generator or in a file it reads that is itself a result, whether written out or computed with, follows the derivation the repository holds for it and confirms it yields the number, naming each such number with no derivation or with one that does not yield it.
- **VER-005** — Executable check of the generator's values for every model and control under REQ-006. Omit each physical effect and substitute each excluded behaviour in turn. Check the respective separations under PRD/CON-02 without running product code. Check signed projections and reconstruction against the independently derived triads for both up signs, parallel, antiparallel and skew directions. Reject a transposed projection on the skew case. Check finite responses for both range controls in (i), a wrong snubber arm, omitted and doubled reaction, swapped spring choices, overriding both friction supports, loss of the normal load with friction off, missing stops or imposed motion, sizing using the wrong supports and a lost or clipped large sizing load. Judgment by the independent reviewer that each control removes or changes the intended effect.
- **VER-006** — Judgment by the pull request's independent reviewer: reads `git log` on `main` at the reviewed head and checks each subject’s package and the corresponding change of mechanics in CLM-002. A missing or later package fails for that subject.
- **VER-007** — Executable check (observes every expected value's identification): fails naming each value without model, case, place, quantity and unit, and each force, moment or support load without axes and sign meaning.
- **VER-008** — Executable check (observes each case of each package against the supports and snubbers its model declares): fails naming each support that can change state that an admitted combination of final states does not cover, each snubber with no acted-or-not, each locked or left-out support given as one that carried no load, and each dependent case not naming its other case and the rests left out.
- **VER-009** — Executable check (observes every expected value's kind against PRD/CON-02's rule and the criteria its package states): fails naming each value that is neither a solved result nor of a kind PRD/CON-02 keeps a criterion for, and each place where a stress is greatest that no stated criterion covers.
- **VER-010** — Judgment by the independent reviewer of any pull request that changes a committed expected value: reads the stated grounds and the comparison history, and confirms the grounds are independent of the product's output.
- **VER-011** — Executable check (DEL-01-05's scans for protected standards content, private data and CAEPIPE evaluation text, run on the change) and judgment by the independent reviewer that every model and input is invented.
- **VER-012** — Executable check run by the pull request's independent reviewer at the reviewed head (VER-001 and VER-002, on every package the change touches, not taken from the author's run), with the result recorded in the review.
- **VER-013** — Judgment by the pull request's independent reviewer: reads the change for any act CLM-003 gives to another piece of work and for any threshold set.

- **VER-014** — Judgment by the independent reviewer, when a release is claimed, matching each named case, requirement and quantity to the inputs and derivation, including the physical confinement decision. Repeat VER-001, VER-002 and VER-004 for any added evidence. A gap remains unmet. DEL-03-04 runs the actual comparison.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is more of the support behaviour of PRD/REQ-016, PRD/REQ-017, PRD/REQ-020, PRD/REQ-021, PRD/REQ-022, PRD/REQ-023 and PRD/REQ-046 held by independent values, from fewer and smaller models. That may never be gained by a value that is not independent of product code, or by a model that cannot tell apart the excluded behaviour REQ-006 names.
- **AX-002** — Less machinery is better: the build's own test runner over bespoke tooling. That may never be gained by leaving a subject (a) to (j) without values, or by letting a check that shows only a generator reproducing itself stand in for VER-002 and VER-004.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-007 | REQ-001, CLM-002 | AC-001 | VER-003 | The population is this scope's list from `Deliverables.csv` and PRD/REQ-016, not the packages present: a subject, a kind of (a) or a spring support of (e) and (f) without a package fails by name. The hydrostatic test case is DEL-02-04's (CLM-003) and not in the list. |
| OUT-001 | OBJ-007 | REQ-002, CLM-001 | AC-002 | VER-002 | A generator that imports, calls or reads product code or its output is found by the search; the planted import shows the search can fail. Reference data produced without product code, the held-status package's included, is not a finding. A number written into a generator or an input file from a solve is not found by a search; VER-004 follows the derivation of every such number. |
| OUT-001 | OBJ-007 | REQ-001, REQ-002 | AC-003 | VER-004 | As section 11 judged the carried packages, independence is judged by examining every generator and what it reads. Reproduction alone shows consistency, not correctness; whether a value is right is shown by its agreement with the rebuilt solver in the pieces that run it. A support load taken from a solve and placed in an input file, from which the generator computes a resultant, reproduces in isolation and holds no reference to product code; it is caught only by following its derivation, so a result held as a number with no derivation in the repository, or with a stated origin that does not yield it, is not passed, nor is any value that rests on it (section 11). Whether a stored value with a derivation counts as "reproduced by its own generator" is undecided ("Not settled"); it is not failed on that ground. |
| OUT-002 | OBJ-007 | REQ-002, REQ-003, REQ-009, REQ-011 | AC-004 | VER-001 | A generator that needs product code or its output fails to run in the empty directory. A generator that copies its package's committed values out fails, because they are not in the copy. A committed value edited by hand, or left after its generator changed, differs from the regenerated file and fails. The check shows the file is the generator's; it does not show the generator right (AC-003). |
| OUT-001 | OBJ-007 | REQ-004, CLM-002 | AC-005 | VER-006 | A package that lands after the mechanics it checks could have been fitted to them, and fails. For subject (h) the mechanics are DEL-03-09's, in phase 3 with this piece, so (h)'s package must be on `main` before DEL-03-09's change of them merges. |
| OUT-001 | OBJ-007 | REQ-005 | AC-006 | VER-007 | A value that cannot be placed, or a support load without axes and sign meaning, cannot be compared with a solve and fails by name. |
| OUT-001 | OBJ-007 | REQ-005 | AC-007 | VER-003 | A package without the models its values belong to, its generator or a README fails by name. What a README holds the sources do not say ("Not settled"). |
| OUT-001 | OBJ-007 | REQ-006 | AC-008 | VER-005 | The controls are the check of REQ-006, not criteria of their own, and are computed from the package, never by running the product. A package whose effect, left out, changes no compared response by the measure of PRD/CON-02's sentence fails by name, as does one whose excluded behaviour would agree with the expected value under PRD/CON-02's rule; a correct package passes with any model that meets both. The rule's numbers are not copied here. For subject (b) a model loaded along one direction only slides the same under both and fails; for (a) the effect left out is the direction along the nearest model axis, so a model whose inclination changes nothing measurable fails, and so does a direction equally near two of the model's axes. For subject (h), the vertical-direction witness exercises the fallback horizontal reference while the inclined witness establishes that each local load component differs from the model-axes component (so choosing `X` as vertical with a `+X` witness does not falsely fail on an identity triad). The skew witness fails the wrong transpose. Per-support choices, snubber direction and moment, both range refusals, the two stops and the sizing controls, including the finite large load, expose substitutions that whole-case comparisons might miss. |
| OUT-001 | OBJ-007 | REQ-007 | AC-009 | VER-008 | The supports and snubbers are taken from each package's model, so a support no admitted combination covers fails by name; a package may admit more than one combination of final states, and give a load as a range for one (PRD/CON-02), and passes so; whether the product gives them is shown by the pieces that consume the package (section 16), not here. |
| OUT-001 | OBJ-007 | REQ-008, CLM-001 | AC-010 | VER-009 | A solved result needs no criterion of the package's own, since PRD/CON-02's rule holds it; a place where a stress is greatest needs one, and a package that leaves it without one fails by name. A package of solved results alone passes with no stated criterion. No threshold is supplied here. |
| OUT-001 | OBJ-007 | REQ-009 | AC-011 | VER-010 | Lasting: it applies to every later pull request that changes a committed value; a change whose only ground is a failing comparison fails. |
| OUT-001 | OBJ-007 | REQ-010 | AC-012 | VER-011 | The scans cover only the patterns they hold; the reviewer reads the inputs for anything not invented. |
| OUT-002 | OBJ-007 | REQ-011 | AC-013 | VER-012 | The decisive comparison is the reviewer's own run at the reviewed head; a review that cites only the author's run fails. |
| OUT-001 | OBJ-007 | REQ-012, CLM-003, CLM-004 | AC-014 | VER-013 | Owners come from section 15 and `Deliverables.csv`; the reviewer names any act or threshold found. |
| OUT-001 | OBJ-007 | REQ-013, CLM-002 | AC-015 | VER-014 | Each actual friction release needs its own evidence. No release or state change follows from a generic example. |
