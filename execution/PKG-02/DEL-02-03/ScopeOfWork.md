---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-02-03
package_id: PKG-02
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-194]
package_objective_refs: [OBJ-007]
---

# New expected values: how supports behave

## Purpose and Objective Traceability

The rebuilt solver is shown right, for the support behaviours the earlier
version lacked or refused, against expected values produced without product
code (`docs/PRD.md` §6, PRD/CON-02 and PRD/CON-03: "Agreement with independent
references and worked calculations is the standard"). This piece of work
writes those expected values, new, before the mechanics they check exist, so
that they cannot have been taken from the mechanics' own output.

The piece of work is DEL-02-03 in PKG-02, "Expected values and recorded
results", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 10, 11, 15 and 16). It is in phase 3, second
path, and of size M. Its description in `Deliverables.csv`: "Independent
expected values, produced without product code, exist for gaps, friction and
lift-off along inclined directions, friction in the plane of the support, a
snubber in a marked case, a case solved on another case's lifted rests,
springs locked or left out and friction switched off in a case, and support
loads in the support's own axes." Its anticipated artifacts: "reference
packages with generators and READMEs".

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-194 | "Solver results are shown against independent references and worked calculations (the reference packages and the benchmark models); that is the standard of numerical demonstration." This piece supplies the independent references for how supports behave. DEL-02-02 (the carried packages) and DEL-02-04 (new values for loads, stresses and combinations) share the item. | OBJ-007 | PRD/CON-03; `docs/PRD.md` §7 |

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
- A **criterion of agreement** is the rule, stated by a reference package, by
  which a solved value agrees with its expected value.
- The **subjects** are the eight things the description names, lettered here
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
  - (h) support loads in the support's own axes.

  A **spring support**, for (e) and (f), is each kind PRD/REQ-016
  names: a linear spring, a variable spring and a constant-effort hanger
  (PRD/REQ-016; section 3, "locked, left out, acts as designed").

Outputs:

- **OUT-001** — The reference packages for subjects (a) to (h): invented models, their independent expected values, each package's generator and README. Planned code location: `product/reference/`, which holds "the new expected values" among the pieces of work of PKG-02 (`execution/PRODUCT_STRUCTURE.md` §13, Locations). Serves SOW-194.
- **OUT-002** — Each package's own checks: the generator, run again apart from the product, writes the committed values; every subject has a package; every value is identified and covered by a criterion of agreement. They are tests a change to a package bears on. Serves SOW-194.

Claims:

- **CLM-001** — Where the work lands. DEL-02-03 lands in no part of the product: "none (reference data)" (section 15, Allocation). It defines no published entry (section 14), removes no departure (section 13), and no section 15 order names it. No row of `EarlierVersionAccount.csv` names it, so it moves nothing of the earlier version. No row of `ReferenceClassification.csv` names it; that register says the earlier version's `validation/references/op_mf_held_status/` "does not carry" and is "Read when" the expected values of PRD/REQ-017 "are written"; DL-18 says those values "are written new (DEL-02-03); the held-status package is read but does not carry", because it "holds every support's state" where PRD/REQ-017 "asks only that lifted rests be left out"; and that the carried `validation/references/snubber_static/` is "For cases not marked for snubbers only". It changes no path a recorded result passes through, so it carries no comparison under PRD/CON-01 (section 15, "CON-01 travels with consequence"). Two values the owner has decided on are not yet numbers: the thresholds for the reference sets' criteria, and the tolerance for PRD/CON-01's comparison. Both are to be set to engineering practice, on a proposal Agent 0 owes the owner, and the owner decides. Until then every reference criterion stays as its reference set states it, and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19, "Tolerances"; DL-47). This scope copies no threshold and states no rule for one.
- **CLM-002** — When this piece may start, and what relies on it. It is in phase 3 (section 10) and starts when the build starts, on the owner's word (section 1). "The new expected values (DEL-02-03, DEL-02-04) come before the mechanics they check" (DL-14). The sources name the mechanics each subject checks: (a) and (b), DEL-03-04 (section 11; section 16, DEL-03-04's row); (c), DEL-03-05 (section 11; section 16, DEL-03-05's row); (d), DEL-03-06 (DL-18; section 16, DEL-03-06's row); (e), (f) and (g), DEL-03-03 (section 11, "support behaviour per case (DEL-03-03, DEL-02-03, DEL-02-04)"; section 16, DEL-03-03's row, "new expected values for per-case support behaviour"); (h), none by name (TBD-001). DEL-03-03 to DEL-03-06 are in phase 4. Once a package lands, every piece of work that changes model records (MOD-02), the solver kernel (MOD-03), result records (MOD-04), loads (MOD-05), stress recovery (MOD-06), case solving (MOD-07), the solve process, the project file or hanger sizing carries PRD/CON-01's comparison "together with the carried and new expected values" (section 15). DEL-05-05, last in MOD-07's order, declares a need on these values and runs them with PRD/CON-01's comparison through case solving as it leaves it (`execution/PKG-05/DEL-05-05/deliverable.yaml`). The sources order this piece against no other; they say no more.
- **CLM-003** — What neighbouring pieces of work own, which a builder might take for this piece's. The mechanics the values check are `DEL-03-03`'s (support behaviour per case), `DEL-03-04`'s (inclined gaps, friction and lift-off; friction in the plane), `DEL-03-05`'s (the snubber's two-step solve) and `DEL-03-06`'s (a case on another case's lifted rests); producing support loads in the support's own axes, and the support states with locked and left out among them, is `DEL-03-09`'s (`Deliverables.csv`). Running a package against the rebuilt solver is the piece's that first makes it solvable, and every later piece's that section 15 has carry PRD/CON-01's comparison (section 16, OBJ-007; section 15). Linear supports along an inclined direction on the exact route are `DEL-03-13`'s, held to carried values (`Deliverables.csv`). The carried reference packages, the gap, friction, lift-off, inclined-restraint, hydrostatic-test and unmarked-snubber packages among them, with their package runner, are `DEL-02-02`'s. New expected values for wind with elevation, lining and coating weight, several operating conditions in one model, the stress parts, combinations and envelopes, and the totals of PRD/REQ-094 are `DEL-02-04`'s. The captured requests, the translator, the recorded results and PRD/CON-01's comparison are `DEL-02-01`'s. The committed 1,000-node rack is `DEL-02-05`'s. The model's record fields, per-case support behaviour and the snubber marking among them, are `DEL-05-01`'s (section 15, MOD-02). The generator comparison and the selection of the tests a change bears on are `DEL-01-02`'s; the scans for what must never enter the repository are `DEL-01-05`'s; removing the earlier version's code is `DEL-01-06`'s. The thresholds of reference criteria are the owner's (section 19, "Tolerances").
- **CLM-004** — What is the owner's here: every threshold and tolerance (CLM-001); a change to `docs/PRD.md` or to the decomposition; acceptance (`AGENTS.md`, "The owner's").

Open conditions, each an act the accepted decomposition gives to no piece of work:

- **TBD-001** — Running the expected values of subject (h), support loads in the support's own axes, against the rebuilt solver, and so which mechanics they come before (DL-14). `Deliverables.csv` gives producing support loads in the support's own axes to DEL-03-09 (phase 3); section 16's row for DEL-03-09 names no expected values for it, and section 16's OBJ-007 row gives each package to "each piece of work that first makes a package solvable", which does not say which piece that is for a quantity rather than a model. The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: REQ-004 and AC-005 for subject (h). Until it is settled AC-005 cannot be examined for (h) and is not passed for it.
- **TBD-002** — New expected values for the hydrostatic test case. Section 16's row for DEL-03-03 asks for "new expected values for per-case support behaviour and the hydrostatic test case"; neither this piece's description nor DEL-02-04's names the hydrostatic test case, and section 11 names both pieces for "each case solved with its own operating condition's pressure and contents ... with support behaviour per case". The accepted decomposition does not yet give this act to a piece of work. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give it to one; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. What waits on it here: whether OUT-001 and REQ-001 include values for the hydrostatic test case. This scope's values for subjects (e) and (f) hold in a case of any kind and are not presented as the hydrostatic test case's values.

Not settled by the sources, and stated here as such:

- Whether these values cover a single support set differently from its case
  (PRD/REQ-016: friction "which the person can change for any
  individual friction support in that case"; and each spring support's own
  setting). The description names "springs locked or left out and friction
  switched off in a case"; sections 11 and 16 say "support behaviour per case".
  This scope requires the settings the description names, and neither requires
  nor forbids values for a single support set differently.
- How a package gives its models to the piece that runs it: as models in the
  rebuilt format (the record fields are DEL-05-01's, defined in phase 2), or as
  inputs from which that piece's test builds them; and whether the new packages
  run through DEL-02-02's package runner. Either way the expected values meet
  REQ-002.
- How a support's own axes are fixed for each kind of support. PRD/REQ-046 asks for support loads "in the axes of ... the support" and that the
  meaning of each sign be stated; it does not say how those axes are set, for a
  support along a chosen direction or for an anchor. Each package states the
  axes it uses (REQ-005); whether they are the axes DEL-03-09 produces is
  settled only when that piece states them.
- What threshold a new package states in its criterion of agreement while the
  owner's decision on thresholds (CLM-001) is pending. Each package states a
  criterion (REQ-008); the sources give no threshold for it.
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
  it the files the generator reads (VER-001); nothing more is asked of it.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — Independent expected values exist for each of the subjects (a) to (h): in (a), for each of the gap, the friction support and the rest that lifts off; in (e) and (f), for each spring support. Source: `Deliverables.csv`, DEL-02-03; SOW-194; PRD/REQ-016, PRD/REQ-020, PRD/REQ-021, PRD/REQ-017, PRD/REQ-046; decomposition sections 11 and 16.
- **REQ-002** — Each expected value is produced without product code, by its package's own generator. The generator reads, imports and runs no product code and no output of product code (ontology). Reference data produced without product code may be read: no source bars it, and DL-18 has the held-status package read when the values of subject (d) are written. The values of subject (d) are written new: none is carried from the held-status package, which does not carry (DL-18). Source: PRD/CON-02 ("whose expected values were produced without product code"); section 3 ("Expected values produced without product code"); section 11, "Independence" ("none of the carried expected values comes from product code, as far as a search of every generator shows"); section 16, DEL-02-03's row ("reproduced by its own generator, independent of product code"); DL-18.
- **REQ-003** — Each package's generator, run again apart from the product, writes the package's committed expected values as committed. Source: section 16, DEL-02-03's row ("Each new package's values reproduced by its own generator"); PRD/CON-04 ("Generated files are checked against their generators").
- **REQ-004** — Each package lands on `main` before the piece of work whose mechanics it checks (CLM-002). Source: DL-14; sections 11 and 16.
- **REQ-005** — Each package holds the models its expected values belong to, its generator and a README. Each expected value names its model, case, place, quantity and unit, so that it can be compared with the rebuilt solver's value; a force, a moment or a support load names its axes and what its sign means: which body the load acts on, and which axis. Source: section 3 ("Expected values produced without product code, and the models they belong to"); `Deliverables.csv` ("reference packages with generators and READMEs"); section 16, OBJ-007 ("against the rebuilt solver"); PRD/REQ-046.
- **REQ-006** — Each subject's models and cases are such that the behaviour the requirement excludes gives a different expected value:
  - (a): each support acts along a direction with components along at least two of the model's axes, and for each kind there are cases ending in each state PRD/REQ-023 names for it: a gap open and closed; a rest resting and lifted off; a friction support holding, sliding and out of contact. Source: PRD/REQ-020; PRD/REQ-023; section 16, DEL-03-04's row ("values; states").
  - (b): the friction support is loaded along both directions of the plane of the support at once and slides, so that friction acting as one resultant in that plane gives values different from friction acting along each of the plane's two directions separately. Source: `EarlierVersionAccount.csv`, row P-04b ("Friction acts as one resultant in the plane of the support"); `Deliverables.csv`, DEL-03-04 ("friction acts in the plane of the support as real friction does"); PRD/REQ-023 ("sliding"); section 11.
  - (c): the marked case has loads named as the occasional ones a snubber resists and loads that are not; the position from which a snubber resists movement, found by the first step, differs from its installed position; one snubber is rigid and one has an entered stiffness; and the same model is solved in a case not marked, in which no snubber acts. Source: PRD/REQ-021; section 16, DEL-03-05's row.
  - (d): in the other case at least one rest lifts off and one rests; at least one rest left out would bear load in the dependent case were it not left out; and at least one other support that can change state ends the dependent case in a state different from the one it ended the other case in, so that holding every support's state from the other case gives different values. Source: PRD/REQ-017 ("Every other support responds to the case's own loads as it otherwise would"); DL-18; section 16, DEL-03-06's row.
  - (e) and (f): each spring support is solved in cases with the same loads, acting as designed, locked and left out, and moves under those loads when acting as designed; where a kind carries a load of its own as designed, that load is not zero, so that holding the support rigid with its load still acting, or leaving its load on the pipe when it is left out, gives different values. Source: PRD/REQ-016 ("Locked means held rigid where it was installed, with neither its spring nor its load acting. Left out means it neither restrains nor loads the pipe").
  - (g): a friction support that holds or slides with friction acting is solved in two cases with the same loads, friction acting and friction switched off. Source: PRD/REQ-016.
  - (h): the supports' own axes are not the model's, so that each component given in the support's axes differs from the same component in the model's axes. Source: PRD/REQ-046; PRD/REQ-020.
- **REQ-007** — For each case of each package, every support that can change state has its expected end state (PRD/REQ-023), every snubber has whether it acted (PRD/REQ-021), a support locked or left out is stated as locked or left out and not as one that carried no load (PRD/REQ-023), and a case solved on another's lifted rests names the other case and the rests left out (PRD/REQ-017). Source: as cited; section 16, the rows of DEL-03-04 to DEL-03-06 ("states"; "acted or not"; "messages").
- **REQ-008** — Each package states its own criterion of agreement for each kind of value it gives. This scope sets no threshold and no rule for one; the thresholds are the owner's (CLM-001). Source: decomposition section 19, "Tolerances"; DL-47.
- **REQ-009** — Once landed, an expected value changes only on independent grounds, stated in the pull request that changes it; never to make a comparison pass, and never by hand apart from its generator. Source: PRD/CON-02 ("An expected value changes only on independent grounds"); PRD/CON-04 ("Nothing is kept correct by hand"); `AGENTS.md`, "Verification" ("An expected value is never changed to make a comparison pass") and "What the repository keeps" (the pull request records what changed and why).
- **REQ-010** — Every model and input is invented, and none is taken from a published code or standard. No package holds private data, a CAEPIPE result, or anything that evaluates CAEPIPE. Source: PRD/CON-05 ("No protected standards content and no user's private data enter the repository. Nothing that evaluates CAEPIPE is committed"); `docs/PRD.md` §5 ("It does not ship, reproduce or interpret published codes and standards"); `AGENTS.md`, "Boundaries".
- **REQ-011** — This is a change to reference data: its author adds targeted regression checks (VER-001, VER-002), and its independent reviewer runs the decisive comparison itself at the reviewed head (VER-012). Source: `AGENTS.md`, "Verification".
- **REQ-012** — DEL-02-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-01-02`, `DEL-01-05`, `DEL-01-06`, `DEL-02-01`, `DEL-02-02`, `DEL-02-04`, `DEL-02-05`, `DEL-03-03`, `DEL-03-04`, `DEL-03-05`, `DEL-03-06`, `DEL-03-09`, `DEL-03-13` and `DEL-05-01`; each is cited to its owner in CLM-003. It sets no threshold and changes neither `docs/PRD.md` nor the decomposition (CLM-004). Source: section 15, Allocation; `Deliverables.csv`.

- **AC-001** — Every subject (a) to (h), every kind within (a) and every spring support within (e) and (f) has at least one package that gives expected values for it. The list is taken from this scope, not from the packages that exist, and a member with no package is reported by name. Verified by VER-003.
- **AC-002** — Nothing a generator imports, calls or reads is product code or output of product code. Verified by VER-002.
- **AC-003** — Each generator computes the quantity of the subject it covers as the PRD clause naming that subject defines it, and reads and imports no product code and no output of product code, as a reader of the generator and of every file it reads finds. Every number an expected value rests on is one of three kinds: a statement of the package's models (geometry, material, section, support, load, setting); a number the generator computes from such statements; or a result (a force, a moment, a displacement, a rotation, a stress or a support's state) held as a number in the generator or in a file it reads, whether written out as an expected value or computed with, for which the repository holds a derivation that yields it from the models. A held result with no such derivation is not passed, nor is any expected value that rests on it. Verified by VER-004.
- **AC-004** — Each generator, run where no product code and no output of product code is present, writes its package's committed values as committed; with one committed value changed by hand for the check, the check fails and names that value. Verified by VER-001.
- **AC-005** — At the reviewed head of the pull request that lands a package, the pieces of work whose mechanics it checks (CLM-002) have not merged their change of those mechanics. For subject (h) this cannot be examined until TBD-001 is settled. Verified by VER-006.
- **AC-006** — Every expected value names its model, case, place, quantity and unit, and every force, moment and support load its axes and the meaning of its sign. Verified by VER-007.
- **AC-007** — Each package holds the models its expected values belong to, its generator and a README. Verified by VER-003.
- **AC-008** — Each package's models and cases meet the condition REQ-006 gives its subject. Where that condition names a behaviour the subject excludes, the check is a control: on the same inputs, with that behaviour, the generator's value differs from the expected value by more than the criterion of agreement the package states for it. Verified by VER-005.
- **AC-009** — For each case of each package, the end state of every support that can change state, whether each snubber acted, each support locked or left out as such, and for a case on another's lifted rests the other case and the rests left out, are given; the supports are taken from the package's model, and one with none fails by name. Verified by VER-008.
- **AC-010** — Every expected value is covered by a criterion of agreement its package states; a value with none fails by name. Verified by VER-009.
- **AC-011** — A pull request that changes a committed expected value states the independent grounds for it and is not made to make a comparison pass. Verified by VER-010.
- **AC-012** — Every input is invented, and the packages pass the scans for protected standards content, private data and anything about CAEPIPE. Verified by VER-011.
- **AC-013** — The pull request's independent reviewer, at the reviewed head, runs VER-001 and VER-002 itself and records the result. Verified by VER-012.
- **AC-014** — The work holds none of the acts CLM-003 gives to other pieces of work and sets no threshold. Verified by VER-013.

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
- **VER-003** — Executable check (observes the packages' declared subjects and contents against the list of subjects in this scope's ontology and REQ-001): fails naming each subject, kind of (a) or spring support of (e) and (f) with no package, and each package without its models, generator or README; a package's declaration removed for the check must fail it.
- **VER-004** — Judgment by an independent reviewer who did not write the package: reads each generator and every file it reads (what it imports, calls and reads), confirms none is product code or output of product code, judges whether it computes the quantity its subject's PRD clause defines (PRD/REQ-016, PRD/REQ-017, PRD/REQ-020, PRD/REQ-021, PRD/REQ-023, PRD/REQ-046), names any it does not, and for each number held in the generator or in a file it reads that is itself a result, whether written out or computed with, follows the derivation the repository holds for it and confirms it yields the number, naming each such number with no derivation or with one that does not yield it.
- **VER-005** — Executable check (observes each package's models and cases against the condition REQ-006 gives its subject, and, where that condition names an excluded behaviour, the expected value against the generator's value on the same inputs with that behaviour, as a control), with judgment by the independent reviewer that each control computed is the behaviour REQ-006 names.
- **VER-006** — Judgment by the pull request's independent reviewer: reads `git log` on `main` at the reviewed head and confirms that the change of mechanics of each piece CLM-002 names for the package's subjects has not merged.
- **VER-007** — Executable check (observes every expected value's identification): fails naming each value without model, case, place, quantity and unit, and each force, moment or support load without axes and sign meaning.
- **VER-008** — Executable check (observes each case of each package against the supports and snubbers its model declares): fails naming each support that can change state with no end state, each snubber with no acted-or-not, each locked or left-out support given as one that carried no load, and each dependent case not naming its other case and the rests left out.
- **VER-009** — Executable check (observes every expected value against the criteria of agreement its package states): fails naming each value no stated criterion covers.
- **VER-010** — Judgment by the independent reviewer of any pull request that changes a committed expected value: reads the stated grounds and the comparison history, and confirms the grounds are independent of the product's output.
- **VER-011** — Executable check (DEL-01-05's scans for protected standards content, private data and CAEPIPE evaluation text, run on the change) and judgment by the independent reviewer that every model and input is invented.
- **VER-012** — Executable check run by the pull request's independent reviewer at the reviewed head (VER-001 and VER-002, on every package the change touches, not taken from the author's run), with the result recorded in the review.
- **VER-013** — Judgment by the pull request's independent reviewer: reads the change for any act CLM-003 gives to another piece of work and for any threshold set.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is more of the support behaviour of PRD/REQ-016, PRD/REQ-017, PRD/REQ-020, PRD/REQ-021, PRD/REQ-023 and PRD/REQ-046 held by independent values, from fewer and smaller models. That may never be gained by a value that is not independent of product code, or by a model that cannot tell apart the excluded behaviour REQ-006 names.
- **AX-002** — Less machinery is better: the build's own test runner over bespoke tooling. That may never be gained by leaving a subject (a) to (h) without values, or by letting a check that shows only a generator reproducing itself stand in for VER-002 and VER-004.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-007 | REQ-001, CLM-002, TBD-002 | AC-001 | VER-003 | The population is this scope's list from `Deliverables.csv` and PRD/REQ-016, not the packages present: a subject, a kind of (a) or a spring support of (e) and (f) without a package fails by name. Whether the hydrostatic test case belongs to the list waits on TBD-002. |
| OUT-001 | OBJ-007 | REQ-002, CLM-001 | AC-002 | VER-002 | A generator that imports, calls or reads product code or its output is found by the search; the planted import shows the search can fail. Reference data produced without product code, the held-status package's included, is not a finding. A number written into a generator or an input file from a solve is not found by a search; VER-004 follows the derivation of every such number. |
| OUT-001 | OBJ-007 | REQ-001, REQ-002 | AC-003 | VER-004 | As section 11 judged the carried packages, independence is judged by examining every generator and what it reads. Reproduction alone shows consistency, not correctness; whether a value is right is shown by its agreement with the rebuilt solver in the pieces that run it. A support load taken from a solve and placed in an input file, from which the generator computes a resultant, reproduces in isolation and holds no reference to product code; it is caught only by following its derivation, so a result held as a number with no derivation in the repository, or with a stated origin that does not yield it, is not passed, nor is any value that rests on it (section 11). Whether a stored value with a derivation counts as "reproduced by its own generator" is undecided ("Not settled"); it is not failed on that ground. |
| OUT-002 | OBJ-007 | REQ-002, REQ-003, REQ-009, REQ-011 | AC-004 | VER-001 | A generator that needs product code or its output fails to run in the empty directory. A generator that copies its package's committed values out fails, because they are not in the copy. A committed value edited by hand, or left after its generator changed, differs from the regenerated file and fails. The check shows the file is the generator's; it does not show the generator right (AC-003). |
| OUT-001 | OBJ-007 | REQ-004, CLM-002, TBD-001 | AC-005 | VER-006 | A package that lands after the mechanics it checks could have been fitted to them, and fails. For subject (h) the mechanics are not named until TBD-001 is settled; AC-005 cannot be examined for (h) meanwhile and is not passed for it. |
| OUT-001 | OBJ-007 | REQ-005 | AC-006 | VER-007 | A value that cannot be placed, or a support load without axes and sign meaning, cannot be compared with a solve and fails by name. |
| OUT-001 | OBJ-007 | REQ-005 | AC-007 | VER-003 | A package without the models its values belong to, its generator or a README fails by name. What a README holds the sources do not say ("Not settled"). |
| OUT-001 | OBJ-007 | REQ-006 | AC-008 | VER-005 | The controls are the check of REQ-006, not criteria of their own: an implementation with an excluded behaviour REQ-006 names would meet the expected value only if the two agree within the package's own criterion, and the check fails when they do. The reviewer confirms each control is the behaviour REQ-006 names. For subject (b) the control is friction acting along each of the plane's two directions separately; a model loaded along one direction only slides the same under both and fails the condition. |
| OUT-001 | OBJ-007 | REQ-007 | AC-009 | VER-008 | The supports and snubbers are taken from each package's model, so a support without its state fails by name; whether the product gives them is shown by the pieces that consume the package (section 16), not here. |
| OUT-001 | OBJ-007 | REQ-008, CLM-001 | AC-010 | VER-009 | A value no criterion covers fails by name. Which threshold a criterion states is undecided while the owner's decision is pending (CLM-001); this check does not judge it, and no threshold is supplied here. |
| OUT-001 | OBJ-007 | REQ-009 | AC-011 | VER-010 | Lasting: it applies to every later pull request that changes a committed value; a change whose only ground is a failing comparison fails. |
| OUT-001 | OBJ-007 | REQ-010 | AC-012 | VER-011 | The scans cover only the patterns they hold; the reviewer reads the inputs for anything not invented. |
| OUT-002 | OBJ-007 | REQ-011 | AC-013 | VER-012 | The decisive comparison is the reviewer's own run at the reviewed head; a review that cites only the author's run fails. |
| OUT-001 | OBJ-007 | REQ-012, CLM-003, CLM-004 | AC-014 | VER-013 | Owners come from section 15 and `Deliverables.csv`; the reviewer names any act or threshold found. |
