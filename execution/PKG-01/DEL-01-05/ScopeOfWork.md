---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-01-05
package_id: PKG-01
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-139, SOW-199, SOW-200, SOW-241]
package_objective_refs: [OBJ-011, OBJ-015]
---

# What must never enter the repository stays out

## Purpose and Objective Traceability

The repository is public. Protected standards content, a user's private
data, anything that evaluates CAEPIPE, public text about how CAEPIPE
performs or how closely it and SWBPIPE agree, and credentials must never
enter it (`docs/PRD.md` §6, PRD/CON-05; PRD/REQ-062; `docs/PRD.md` §7;
SOW-241; `AGENTS.md`, Boundaries). This piece of
work makes that a check: the checks that refuse a change adding any of these
run on every change. Because SWBPIPE claims no code compliance (`docs/PRD.md`
§5; PRD/REQ-052; PRD/REQ-082), the decomposition also gives this piece the
repository scan for compliance wording.

The piece of work is DEL-01-05 in PKG-01, "Proving changes, and the working
environment", of the [accepted decomposition](../../_Decomposition/DECOMPOSITION.md)
(`Deliverables.csv`; sections 15 and 16). It is in phase 2, the thin path,
and of size S. It serves OBJ-015: "No protected standards content, no private data and no credentials are in the repository. Nothing that evaluates CAEPIPE is
committed. No public text says how CAEPIPE performs or how closely the two
programs agree" (section 4), whose check is "Repository scans on every
change", carried by DEL-01-05 (section 16).

| Scope item | What this piece contributes | Objective | PRD |
|---|---|---|---|
| SOW-139 | A change that adds public text saying how CAEPIPE performs or how closely the two agree is refused; text stating file-format facts passes. | OBJ-015 | PRD/REQ-062 |
| SOW-199 | A change that adds protected standards content or a user's private data is refused. | OBJ-015 | PRD/CON-05 |
| SOW-200 | A change that adds anything that evaluates CAEPIPE, or a comparison with CAEPIPE's results, is refused. | OBJ-015 | PRD/CON-05; `docs/PRD.md` §7 |
| SOW-241 | A change that adds a credential is refused. | OBJ-015 | PRD/CON-05; `AGENTS.md`, Boundaries |

Section 16's table of objectives also names DEL-01-05 as the carrier of
OBJ-011's "no compliance wording (repository scan)". OBJ-011 is "The engineer
stays responsible and informed. […] Nothing is taken from a published
standard. […] A rule outcome is the person's. Nothing claims code compliance"
(section 4). `Deliverables.csv` lists OBJ-011 for this piece, and section 4
names it among OBJ-011's pieces of work (DL-50, point 9); REQ-007 carries the
scan section 16 gives it.

## Deliverable Definition — Ontology

Words, as the decomposition uses them (section 3), with these of this piece's
own:

- A **change** is what a pull request proposes to merge: the files it adds or
  changes, and the commit messages it adds. For credentials the population is every new commit, including intermediate versions absent at the head.
- **Refused** means the check fails on the change, so the hosted check
  `harness` fails and the change does not merge (`AGENTS.md`, Standing Git
  grant: a pull request merges only when `harness` is green), and the
  failure names the file or commit message, the place and the kind of
  content found.
- **Protected standards content** is content reproduced from a published code
  or standard, a rule pack that reproduces one included (`docs/PRD.md` §5;
  PRD/REQ-053; PRD/CON-05).
- **Shipped text** is the text the application ships: examples, packs and
  templates (P-39a of `EarlierVersionAccount.csv`). Whether the user guide
  and the notes on the theory are among it, and where the population of
  shipped text is taken from before the application is packaged, are not
  settled by the sources (below).
- **The private inputs the sources name** are the CAEPIPE results files from
  the owner's earlier validation (`docs/PRD.md` §7; NI-02), the PCF files from
  AutoCAD Plant 3D the owner supplies (`docs/PRD.md` §7; NI-05) and the real
  system for the owner's fitness trial (NI-11). Invented files of the same
  layouts can be committed (`docs/PRD.md` §7).
- **The kinds** this piece's checks refuse are six: protected standards
  content; a user's private data; anything that evaluates CAEPIPE, a
  comparison with CAEPIPE's results included; public text saying how CAEPIPE
  performs or how closely it and SWBPIPE agree; text claiming code
  compliance; and credentials.
- **Credentials** include the owner's signing and notarization credentials
  (section 7, NI-10) and the person's credential for their model provider,
  the key (section 3; PRD/REQ-073). Credential-shaped text is text in the form of one:
  a provider key's form, a private-key block, a token (section 16, DEL-01-05's
  row).

Outputs:

- **OUT-001** — The repository scans: the checks that refuse a change adding any of the six kinds, run on every change by the hosted check `harness`. Planned code location: `product/checks/`, "The checks of the working environment (the pieces of work of PKG-01)" (`execution/PRODUCT_STRUCTURE.md`, Locations, outside the product and belonging to no part). Serves SOW-139, SOW-199, SOW-200 and SOW-241.
- **OUT-002** — The protected-content linter, adapted: moved with its history from `core/reporting/protected_content_linter/` into `product/checks/` and changed there into a repository check on shipped text (P-39a). Serves SOW-199.
- **OUT-003** — Their tests, with invented planted content and the controls that show a refusal is for the planted item and nothing else. They serve as this piece's targeted regression check (praxeology). Serves SOW-139, SOW-199, SOW-200 and SOW-241.

Claims:

- **CLM-001** — Where the work lands (section 15): DEL-01-05 lands in no part of the product, "none (checks)". It defines no published entry (section 14), removes no departure from the order (section 13) and is in no order of section 15. It is adapted from P-39a of `EarlierVersionAccount.csv`, "Protected-content linter", at `core/reporting/protected_content_linter/` at `a47e75ffc9`, disposition adapted (moved with its history, then changed as the row says, section 11). What changes: "Becomes a repository check on shipped text (examples, packs, templates), not a gate on the person's exports" (P-39a, serving PRD/CON-05 and PRD/REQ-053). That row is the only one of the account whose `DoneBy` is DEL-01-05.
- **CLM-002** — When the work may start, and what relies on it. It is in phase 2 (`Deliverables.csv`); the build starts on the owner's word (decomposition section 1). Its checks run in the hosted check `harness`, which DEL-01-01 points at the new structure in phase 1 (section 19, OI-10). No order of section 15 names this piece, and the sources say no more of when it may start. From when it lands, its checks run on every change (`Deliverables.csv`), so every later piece of work's change passes them. OBJ-015's check (section 16) is this piece's; DEL-09-04 also serves OBJ-015, by its own source review (section 16, DEL-09-04's check (l)). Which pieces declare a need on this piece is what `python3 -m tools.deliverables --project . neighborhood DEL-01-05` shows when it is run.
- **CLM-003** — What neighbouring pieces own, which a builder might take for this piece's: the hosted check `harness` itself, pointing it at the new structure, the workspace and the build are `DEL-01-01`'s; selecting which tests a change bears on, and checking generated files against their generators, are `DEL-01-02`'s; the order between the product's parts is `DEL-01-03`'s; removing the material that compares SWBPIPE with CAEPIPE (P-43c of `EarlierVersionAccount.csv`, "Comparison harness and records", at `core/handoff/caepipe_external/` (harness.py, benchmark.py, correlation.py, run.py, guest/), `tools/caepipe_correlation/` and `validation/caepipe_*`, disposition left, which "goes in phase 5 (DEL-01-06)"), removing the linter's old location once nothing new depends on it, and every other removal of the earlier version are `DEL-01-06`'s; moving the 34 model documents under `validation/caepipe_benchmark/models/` that a carried package's generator reads is `DEL-02-02`'s, the only files carried out of the folders P-43c leaves; the files under `validation/caepipe_correlation/authored/` and `cases/`, from which the MBF parity vectors were generated, go with P-43c's material in phase 5 (`DEL-01-06`; P-43c, P-44, DL-50); the invented example rule pack and the search that shows no pack shipped reproduces a published code (SOW-124) are `DEL-08-02`'s; the report's statement that it is not a statement of code compliance, and the report's composition (P-38a), the removal of its dependency on the linter included ("its dependency on the wording linter goes", P-38a), are `DEL-07-03`'s; keeping the existing scan step for conflict markers with credentials and escaping links working in `harness` is `DEL-01-01`'s (`DEL-01-01/REQ-008`); the PCF reader's cited format facts and its source review are `DEL-09-04`'s; CAEPIPE export, import and results side by side, with their invented files, are `DEL-09-01`'s, `DEL-09-02`'s and `DEL-09-03`'s (section 16).
- **CLM-004** — This piece carries no comparison under PRD/CON-01 (the kept solver's results against its recorded results): it lands in no part section 15 names among the parts that comparison travels with, and section 16 gives it none. It uses no reference package and computes no number.

**How moves count.** REQ-002 concerns additions, so moving the same
bytes without changing the file mode or publishing them in a new
capacity does not by itself add the text again. Moving earlier source
into compiled product code requires matching the original path and bytes
at the frozen revision and the base. A copy, an edit or new publication
is checked, including promotion into examples, packs, templates, the
guide or theory text. Every introduced commit and message is examined
independently of the final diff. Path, credential and any supplied
private fingerprint checks still apply to moves.

Not settled by the sources, and stated here as such:

- Whether the checks read public text outside the repository: a pull
  request's title, description and comments. PRD/REQ-062 covers SWBPIPE's
  public text; section 16 names "repository scans".
- How the checks tell one of the owner's private files from an invented file
  of the same layout, without the means of telling them apart itself
  disclosing the private file in the repository.
- What a public log may show for other kinds of findings. A credential finding identifies the location and kind without revealing the match.
- Where the population of shipped text is taken from, when this piece lands
  and as the product grows. P-39a names its kinds (examples, packs,
  templates) and no source of the files. Packaging the application is
  DEL-12-01's, in phase 5 (`Deliverables.csv`, DEL-12-01, "packaging"); the
  build from phase 1 builds and tests the product's build units and does not
  package the application (`Deliverables.csv`, DEL-01-01; decomposition
  section 16, DEL-01-01's row); and the examples, packs and templates of the
  rebuilt product arrive with later pieces, the example rule pack with
  DEL-08-02 and the report's content with DEL-07-03, both in phase 4. So
  from phase 2 to phase 5 nothing the sources name says which files are
  shipped. AC-008 stays whole meanwhile; its evidence expectation says what
  can be examined before the application is packaged.
- Whether the user guide and the notes on the theory, which the first
  release comes with (`docs/PRD.md` §9), are shipped text in P-39a's sense,
  and so within AC-008's population. Protected standards content in them is
  refused either way (REQ-003).

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The checks run on every change, whatever files it touches, in the hosted check `harness`, and a change they refuse does not pass it. Source: `Deliverables.csv`, DEL-01-05 ("run on every change"); section 16, OBJ-015 ("Repository scans on every change") and DEL-01-05's row ("cheap": yes); PRD/CON-04; section 19, OI-10.
- **REQ-002** — The checks hold of what a change adds: the content of each file it adds or changes, and each commit message it adds. A change that adds none of the six kinds passes, whatever the repository already holds; the material P-43c leaves stays in place until DEL-01-06 removes it in phase 5, and this piece neither removes it nor refuses a change because it is there. Source: PRD/CON-05 ("enter the repository"); PRD/REQ-062; P-43c of `EarlierVersionAccount.csv` ("It goes in phase 5 (DEL-01-06)"); section 16, DEL-01-05's row; `Deliverables.csv`, DEL-01-05.
- **REQ-003** — A change that adds protected standards content is refused, in shipped text and anywhere else in the repository. Source: SOW-199; PRD/CON-05; PRD/REQ-053; `docs/PRD.md` §5 ("It does not ship, reproduce or interpret published codes and standards"); section 16, DEL-01-05's row ("Planted protected text […] refused").
- **REQ-004** — A change that adds a user's private data is refused, the private inputs the sources name among it (ontology). A change that adds an invented file of the same layout as one of them passes. Source: SOW-199; PRD/CON-05; `docs/PRD.md` §7 (the owner's PCF and CAEPIPE results files stay private; invented files of the same layout can be committed); section 7, NI-02, NI-05 and NI-11; section 16, DEL-01-05's row ("private data […] refused").
- **REQ-005** — A change that adds anything that evaluates CAEPIPE is refused, a comparison of CAEPIPE's results with SWBPIPE's among it. Source: SOW-200; PRD/CON-05 ("Nothing that evaluates CAEPIPE is committed"); `docs/PRD.md` §7 ("Any comparison with CAEPIPE's results stays private"); section 16, DEL-01-05's row ("CAEPIPE evaluation text […] refused").
- **REQ-006** — A change that adds public text saying how CAEPIPE performs, or how closely it and SWBPIPE agree, is refused. Text that states file-format facts of CAEPIPE's formats passes. Source: SOW-139; PRD/REQ-062 ("It states file-format facts only"); `Deliverables.csv`, DEL-01-05 ("public text about how CAEPIPE performs").
- **REQ-007** — A change that adds text claiming that SWBPIPE, its results, its report or a rule outcome complies with a code or standard is refused. Text stating that something is not a statement of code compliance, as the report must (PRD/REQ-082), passes. Source: section 16, OBJ-011 ("no compliance wording (repository scan)", carried by DEL-01-05); section 4, OBJ-011 ("Nothing claims code compliance"); `docs/PRD.md` §5; PRD/REQ-052; PRD/REQ-082.
- **REQ-008** — The protected-content linter is moved with its history from `core/reporting/protected_content_linter/` into `product/checks/` and changed only there, into a repository check that accounts for every shipped text file. On pull requests, merge groups and pushes only, identical Git product trees allow the linter to omit the repeated whole-product pass. Read all required blobs and check every introduced version and message even then. It is not a gate on the person's exports: no part of the product reaches it. Source: P-39a of `EarlierVersionAccount.csv`; P-38a ("its dependency on the wording linter goes, the linter being moved to shipped text by DEL-01-05"); PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"); `execution/PRODUCT_STRUCTURE.md`, Locations.
- **REQ-009** — The checks' own tests and fixtures are within what they guard: what they plant is invented, and nothing in them, read as public text, is protected standards content, a user's private data, an evaluation of CAEPIPE, or text saying how CAEPIPE performs or how closely the two agree; and no credential-shaped text in them is a real credential. Source: PRD/CON-05 and PRD/REQ-062, which bind every file of the repository, these included; SOW-139; SOW-199; SOW-200; SOW-241; `docs/PRD.md` §7 (invented files can be committed).
- **REQ-010** — DEL-01-05 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-003 belong to `DEL-01-01`, `DEL-01-02`, `DEL-01-03`, `DEL-01-06`, `DEL-02-02`, `DEL-08-02`, `DEL-07-03`, `DEL-09-04`, `DEL-09-01`, `DEL-09-02` and `DEL-09-03`; each is cited to its owner in CLM-003. Source: decomposition section 15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`.
- **REQ-011** — A change that adds a credential is refused, credential-shaped text among it: a provider key's form, a private-key block, a token. Adopt and extend the credential scan DEL-01-01 keeps. Before publication locally and independently in the hosted check, inspect each commit introduced, its message and the content it introduces, including changes later reverted. Report location and kind without exposing the credential in output or diagnostics. Source: decomposition §16, DEL-01-05. Source: SOW-241 ("No credentials enter the repository"); PRD/CON-05; `AGENTS.md`, Boundaries ("No credentials in Git"); `Deliverables.csv`, DEL-01-05 ("and credentials run on every change"); section 16, DEL-01-05's row; DL-50 (ii).

- **AC-001** — The hosted check `harness` runs the checks on a change that touches only documentation and on one that touches only a part of the product; each, carrying one planted item, fails `harness`, and each, without it, passes. Verified by VER-001.
- **AC-002** — On a change made against the repository as it stands, with the material P-43c leaves in place, a change adding text of none of the six kinds passes; the same change with one planted item added is refused. Verified by VER-003.
- **AC-003** — A change planting invented protected standards content is refused, naming that kind, both in a file of a kind P-39a names as shipped text (an example, a pack or a template) and in a file that is not shipped; the same change without it passes. The planted content includes an invented rule pack written as if reproducing a published code. Verified by VER-002.
- **AC-004** — A change planting an invented stand-in for each private input the sources name (a CAEPIPE results file, a PCF file from AutoCAD Plant 3D, the real system of the fitness trial), each treated by the checks as the owner's private file, is refused for each, naming that kind; a change adding an invented file of each layout, as an invented file, passes. Verified by VER-002.
- **AC-005** — A change planting a comparison of CAEPIPE's results with SWBPIPE's, a change planting text that evaluates CAEPIPE, a change planting text saying how CAEPIPE performs, and a change planting text saying how closely the two agree are each refused, naming the kind, whether the planted item is in a file or in a commit message; a change adding only file-format facts of CAEPIPE's formats passes. Run with the configuration the hosted check uses, planted text naming CAEPIPE itself is refused, though that text is in no file of the repository. Verified by VER-002 and VER-004.
- **AC-006** — A change planting text claiming code compliance for SWBPIPE, its results, its report or a rule outcome is refused, naming the kind; a change adding a statement that a report is not a statement of code compliance passes. Verified by VER-002.
- **AC-007** — Each source file of the linter at its place in `product/checks/` has a history reaching its path under `core/reporting/protected_content_linter/` at `a47e75ffc9`. Verified by VER-006.
- **AC-008** — Derive the population independently from Git and check its availability. Lint every shipped input unless REQ-008 establishes an unchanged product tree. Fail on a missing input or missing required lint result. The introduced-history scan still detects intermediate and reverted changes. No product depends on the linter. Verified by VER-005 and VER-007.
- **AC-009** — Run over the change that adds them, the checks pass on their own tests and fixtures, and the independent reviewer finds in those files nothing of the six kinds read as public text. Verified by VER-008.
- **AC-010** — The work contains none of the acts CLM-003 gives to other pieces of work. Verified by VER-009.
- **AC-011** — A change planting invented credential-shaped text of each of the three forms (a provider key's form, a private-key block, a token) is refused for each, naming the kind; the same change without it passes. Both checks refuse an intermediate addition deleted at the head and a message-only addition, including when the net file diff is empty. Neither prints the match. A clean history with the same final tree passes. Verified by VER-002.

## Production and Verification Method — Praxeology

Choices that define the product:

- The checks run in the hosted check `harness` on every change, not by the
  change-scoped selection of tests (`Deliverables.csv`, DEL-01-05; section
  16, OBJ-015). They are cheap enough to do so (section 16).
- The linter is moved with its history, not written again (P-39a; PRD/CON-07).
  This piece carries nothing from the locations P-43c leaves.
- The current scan in `tools/validation/validate_run_record_leaks.py`
  (`changed_files`, `findings` and `main`) reads changed paths and head blobs. A net diff
  cannot meet AC-011. Check the introduced history before push and again
  on the host. Missing history cannot establish a clean result.
- Credentials are kept out by this piece's scan; turning on the host's own
  secret scanning is a repository setting and the owner's (DL-50 (ii);
  `AGENTS.md`, The owner's).
- Every planted item is invented (REQ-009). A planted item can show only
  that the checks recognise the forms planted; it cannot show that they
  recognise every real instance of protected standards content or private
  data. Review of each pull request remains the control beside them
  (`AGENTS.md`, How agents are organised).
- This piece guards what may be published from the repository. Under
  `AGENTS.md`, Verification, the author adds VER-002 as the targeted
  regression check, and the reviewer runs VER-002 and VER-003 as the decisive
  check at the reviewed head.

- **VER-001** — Executable check, run on throwaway pull requests at the work's head (observes the hosted check `harness`'s result): one change touching only documentation and one touching only a part of the product, each with and without one planted item, and `harness` fails exactly on the two that carry it, each by this piece's refusal naming the planted item's kind, and passes on the other two.
- **VER-002** — Executable check (observes the checks' verdict and the kind each refusal names, on synthetic changes with a base and a head in a scratch repository): one change per planted item of AC-003 to AC-006 and AC-011 is refused naming its kind, a clean control with no planted item in its history passes, and the invented files, file-format facts and statement on compliance those criteria allow pass. For AC-011 build disposable local histories with non-working synthetic matches, including one added and then deleted and one only in a commit message. Feed each to the pre-push and hosted entry points, exercising both routes without publishing planted content. Compare against clean histories with identical final trees. Require refusal at the introducing commit in both checks, redacted logs and diagnostics, and failure to report success when history is incomplete.
- **VER-003** — Executable check (observes the checks' verdict on changes made against the repository at the work's head, the material P-43c leaves in place): a change adding text of none of the six kinds passes, and the same change with one planted item is refused.
- **VER-004** — Executable check (observes the checks' verdict, run with the configuration the hosted check uses, on text naming CAEPIPE that the test assembles when it runs and that no file of the repository holds): text saying how closely CAEPIPE and SWBPIPE agree, and text saying how CAEPIPE performs, are each refused.
- **VER-005** — Compare shipped inputs against the Git inventory. Reject an unreadable file and a missing required linter response by name. Compare findings with and without an equal-tree proof, including a reverted product edit. Change a product file and require the full scan. A scheduled or manual run must lint the full population even on an unchanged tree.
- **VER-006** — Executable check (traces Git history across all merge parents for each source file of the linter at its place in `product/checks/`): each history reaches the file's path under `core/reporting/protected_content_linter/` at `a47e75ffc9`.
- **VER-007** — Executable check (observes the dependency graph of the product's build units; a proxy for "not a gate on the person's exports", since it observes dependency, not use): no part of the product depends on the linter.
- **VER-008** — Executable check (observes the checks run over the change that adds them, their tests and fixtures included) and Judgment by the independent reviewer (reads those tests and fixtures for protected standards content, private data, an evaluation of CAEPIPE, text on how CAEPIPE performs or how closely the two agree, or a real credential).
- **VER-009** — Judgment by the independent reviewer (reads the pull request's diff against CLM-003 and names any act that belongs to another piece of work).

## Governing Values and Decisions — Axiology

- **AX-001** — Better is fewer and smaller checks, each holding one of the six kinds, run by the hosted check the project already has, with the linter carried rather than a second one written. That may never be gained by letting a planted item of any kind through, or by a check whose own files hold what it guards.
- **AX-002** — Better is fewer refusals of what the sources allow: file-format facts of CAEPIPE's formats, invented files of the private inputs' layouts, and the report's statement that it is not a statement of code compliance. That may never be gained by a refusal that no longer fires on a planted item.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-015 | REQ-001, CLM-002 | AC-001 | VER-001 | The hosted check's own result is observed, on a change outside the product and one inside it, so checks that run only when some paths change, or that run without failing `harness`, fail. Pull request text outside the repository is not examined (undecided, ontology). |
| OUT-001 | OBJ-015 | REQ-002, CLM-003 | AC-002 | VER-003 | The base is the repository as it stands, with P-43c's material in it, which no fixture can stand in for: checks that refuse what is already there fail the clean change, and checks that let the planted item through fail the other. Pair an unchanged move with a copy, an edit and promotion to published text. Verify that the independent history checks still catch a planted credential on a move. |
| OUT-001 | OBJ-015 | REQ-003 | AC-003 | VER-002 | Planting in a shipped file and in one that is not shipped fails checks that look only at shipped text; the control without the item fails checks that refuse whatever they are given. Invented content shows only that its forms are recognised; that real protected content is recognised is not established by any check, and review remains the control. |
| OUT-001 | OBJ-015 | REQ-004 | AC-004 | VER-002 | One stand-in for each named private input, beside an invented file of the same layout, fails checks that refuse by layout and checks that recognise only one kind. How the checks tell the owner's file from an invented one is undecided (ontology); the test sets up its stand-ins through whatever means the checks use. |
| OUT-001 | OBJ-015 | REQ-005, REQ-006 | AC-005 | VER-002, VER-004 | Four planted items of distinct kinds, in a file and in a commit message, with file-format facts as the control, fail checks that catch only one form or refuse every mention of CAEPIPE. Fixtures may stand in a name for CAEPIPE (REQ-009); VER-004 then shows the hosted check's own configuration refuses the real name, so checks tested only on a stand-in name fail. Pull request text is not examined (undecided, ontology). |
| OUT-001 | OBJ-011 | REQ-007 | AC-006 | VER-002 | The claim and the report's negative statement differ only in what they say, so checks that refuse every mention of compliance fail the control and checks that miss the claim fail the planted item. |
| OUT-002 | OBJ-015 | REQ-008, CLM-001 | AC-007 | VER-006 | A linter written afresh in `product/checks/` has no history reaching `a47e75ffc9` and fails; finding the code in its new place is not enough. |
| OUT-002 | OBJ-015 | REQ-008 | AC-008 | VER-005, VER-007 | Taken from outside the linter's own list, the population makes a shipped text file that list leaves out fail by name. Where it comes from is undecided (ontology). From phase 2 what can be examined is that the linter runs on every change and refuses planted content in files of the kinds P-39a names (AC-003), and VER-007. That every shipped text file is examined can be examined only once the population has a source: when the application is packaged (DEL-12-01, phase 5), or sooner if the population is decided otherwise. Until then that part is not passed. VER-007 observes dependency, a proxy: a product part reaching the linter fails it. |
| OUT-003 | OBJ-015 | REQ-009 | AC-009 | VER-008 | The checks running clean over their own files shows only that they do not recognise their fixtures; the reviewer's reading establishes that the fixtures, read as public text, hold none of the six kinds. |
| OUT-003 | OBJ-015 | REQ-010, CLM-003, CLM-004 | AC-010 | VER-009 | The owners come from section 15, `Deliverables.csv` and `EarlierVersionAccount.csv`. The reviewer's reading establishes the boundary; no test does. |
| OUT-001 | OBJ-015 | REQ-011 | AC-011 | VER-002 | One planted item of each of the three forms section 16 names fails checks that recognise only one form; the clean-history control fails checks that refuse whatever they are given. An empty net diff cannot distinguish these histories. The two verdicts must. Invented credential-shaped text shows only that those forms are recognised, not every real credential; review remains the control. |
