---
schema: chirality-deliverable-sow/v1
deliverable_id: DEL-07-03
package_id: PKG-07
decomposition_basis: execution/_Decomposition/DECOMPOSITION.md
project_scope_refs: [SOW-002, SOW-012, SOW-168, SOW-169]
package_objective_refs: [OBJ-006, OBJ-011]
---

# The report

## Purpose and Objective Traceability

The person produces a report of the model, the cases, the results and the
rule outcomes, as a PDF to print or send, and chooses what goes in it: a
listing of the input with where each value came from, the cases and
combinations, the results, the hanger schedule, the warnings and the rule
outcomes. The report identifies the SWBPIPE version, the model and the solve
it reports, so that a reviewer can tie it to one exact result, and states
that it is not a statement of code compliance (`docs/PRD.md` §4.9,
PRD/REQ-082; §3, "produce a report"). SWBPIPE does not certify, approve or
establish compliance with any code, and it never says that it does
(`docs/PRD.md` §2).

This piece of work serves two objectives (decomposition §4). OBJ-006, the
report: the person produces a PDF they can issue, stating the model, the
cases, the results, the hanger schedule, the warnings and the rule outcomes,
tied to one exact solve. This piece carries OBJ-006's check (decomposition
§16). OBJ-011: the engineer stays responsible and informed; a rule outcome is
the person's; nothing claims code compliance. It lies in the area of work
PKG-07, results and the report, and is in phase 4, capability
(`Deliverables.csv`; decomposition §10). `Deliverables.csv` describes it: "The
person produces a PDF report, choosing its content (input listing with
sources, cases and combinations, results, hanger schedule, warnings, rule
outcomes); it identifies the version, model and solve and says it is not a
statement of code compliance; nothing in it claims compliance."

| Scope item | What it asks | This piece contributes | Objective |
|---|---|---|---|
| SOW-168 | The person can produce a report as a PDF to print or send, and choose what goes in it: a listing of the input with where each value came from, the cases and combinations, the results, the hanger schedule, the warnings and the rule outcomes. | The report's content in its six parts, each chosen or not; the PDF writer; the report panel in the window; the capabilities on the one capability list | OBJ-006 |
| SOW-169 | The report identifies the SWBPIPE version, the model and the solve it reports, so that a reviewer can tie it to one exact result, and states that it is not a statement of code compliance. | The identification and the statement, in every report whatever parts are chosen | OBJ-006, OBJ-011 |
| SOW-012 | Each entered value can carry a note of where it came from, and the report shows it. | The input listing shows each value's note. The note on the model's records is DEL-05-01's, which shares this item | OBJ-006 |
| SOW-002 | SWBPIPE does not certify, approve or establish compliance with any code, and it never says that it does. | Nothing in the report claims compliance; rule outcomes read within or exceeding. DEL-08-01 shares this item for the rules; the repository scan for compliance wording is DEL-01-05's | OBJ-011 |

## Deliverable Definition — Ontology

Words, as the PRD and the decomposition use them (decomposition §3; each
word's source is beside it):

- The **report** is a PDF of what the person chooses: input with sources,
  cases and combinations, results, hanger schedule, warnings, rule outcomes
  (decomposition §3; PRD/REQ-082).
- The **six parts** are the six things PRD/REQ-082 lets the person choose: the
  input listing, the cases and combinations, the results, the hanger
  schedule, the warnings and the rule outcomes. "Report warnings are
  selectable" (DL-24). The **identification** (version, model, solve) and the
  **statement** that the report is not a statement of code compliance are not
  among them: PRD/REQ-082 asks them of the report without condition.
- A **source note** is the note of where an entered value came from that the
  value can carry (PRD/REQ-002; IF-02, "each entered value can carry its
  source").
- The **solve** a report reports is a solve recorded against a state of the
  model (PRD/REQ-035; PRD/REQ-080). A **result** belongs to the model as it was
  when solved (PRD/REQ-032).
- A **rule outcome** reads as within or exceeding the person's limit, labelled
  as the outcome of the person's rule pack by its name, never as pass or fail
  or as compliance with a code (PRD/REQ-052).
- The **hanger schedule** is the outcome of sizing; it names the cases used,
  and the person can put it in a report (PRD/REQ-022; SOW-087).
- A **file act** is opening, importing, saving, exporting, printing or
  deleting a file; it stays with the person. The assistant can prepare what a
  file will hold; the person makes the file (PRD/REQ-076).

- **OUT-001** — The report's content and composition: the six parts, the identification and the statement, composed for the solve the report identifies, in MOD-17, report, at the planned code location `product/crates/report/` (`execution/PRODUCT_STRUCTURE.md`, Locations). Adapted from P-38a and P-38d of `EarlierVersionAccount.csv`. Serves SOW-002, SOW-012, SOW-168 and SOW-169.
- **OUT-002** — The PDF writer, written again, by which the report is written as a PDF: the published entry IF-20, the report PDF, in MOD-17. From P-38b. Serves SOW-168 and SOW-169.
- **OUT-003** — The report's capabilities, added to the one capability list through IF-29 in MOD-19, application core, at `product/app/`: choosing the parts and composing a report, served to the window and to the assistant; writing the report's PDF, declared for the person only. Serves SOW-168.
- **OUT-004** — The report panel, added to the window through IF-28 in MOD-25, window shell, at `product/window/shell/`, where the person chooses the parts and makes the PDF. Adapted from the window part of P-38a; P-38c is read for it. Serves SOW-168.
- **OUT-005** — The tests: the checks of the PDF's content, the dependency and history checks, and the step file for the report under `product/checks/real-window/steps/`, run by DEL-01-04's runner with its scripted client. Serves SOW-002, SOW-012, SOW-168 and SOW-169.

Where it lands, and what it rests on:

- **CLM-001** — Where the work lands (section 15, Allocation, kept current in `execution/PRODUCT_STRUCTURE.md`): "MOD-17 adds, defines IF-20; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28)". MOD-17, report, "Composes the report the person chooses, including the hanger schedule and rule outcomes, and writes it as a PDF"; it hides "Report content and the PDF writer"; its steward is PKG-07; it depends on MOD-01, MOD-02, MOD-04, MOD-08, MOD-12, MOD-13 and MOD-14; it runs native; section 13 does not mark it high consequence; it is built from "P-38a, P-38d; P-38b (written again)". This piece defines one published entry (section 14): IF-20, the report PDF, a stored format, which must hold "Identifies version, model and solve; says it is not a statement of code compliance", and may change "free". IF-21 of the draft, report sections, is dropped: "the report's sections are all written by DEL-07-03" (section 14). It removes no departure (section 13). It rests on:
  - IF-01, quantities with units, defined by DEL-03-01 (phase 2), which must hold "Every quantity carries its unit";
  - IF-02, the model's records, with each entered value's source, and the one canonical form (P-24 in MOD-02), defined by DEL-05-01 (phase 2);
  - IF-04, IF-05 and IF-19, the result reader, the declaration of each kind of result ("unit, sign meaning, axes, place, section, how it combines") and the results tables as CSV, defined by DEL-07-01 (phase 2);
  - IF-07, forming a combination or envelope, defined by DEL-04-01 (phase 4), which must hold that "every combined number says what it combined, with what factors and how";
  - IF-12, the rule language and its evaluation, defined by DEL-08-01 (phase 4), which must hold "within or exceeding, never pass or fail";
  - IF-14, the hanger sizing request and schedule, defined by DEL-03-10 (phase 4);
  - the results other pieces of phase 4 give through the result reader, which every result says (PRD/REQ-013, PRD/REQ-017, PRD/REQ-021, PRD/REQ-023): whether each snubber acted (DEL-03-05), a support locked or left out in a case (DEL-03-03), the other case and the rests left out for a case solved on another's lifted rests (DEL-03-06), the stress parts (DEL-03-08), and which case or combination gave each envelope value (DEL-04-02);
  - IF-15, the model file and then the project file, with its recorded solves and model states (DEL-06-04, phase 2; DEL-06-01, phase 4);
  - IF-28, adding a panel to the window, defined by DEL-10-06 (phase 2), and IF-29, the one capability list, defined by DEL-10-01 (phase 2), among whose capabilities `Deliverables.csv` names "composing a report", and in which "file acts are declared for the person only";
  - the real-window runner of DEL-01-04 (phase 2), to which "each capability adds its own step file" (section 15).

  When the work may start: no order of section 15 names this piece. DEL-07-03 is the only piece that lands in MOD-17, and its additions to MOD-19 and MOD-25 go through extension points, which "are not contention" (section 15). The sources place it in phase 4 (section 10) and say no more of when it may start. Several entries it rests on are defined by other pieces of phase 4 (IF-07, IF-12, IF-14, and IF-15 as the project file); a criterion of this scope on a part that rests on one of them cannot be examined until that entry exists at the head, and is not passed meanwhile. What waits on it: DEL-01-06's history check, which reads P-38a and P-38d (DEL-01-06's need on this piece); the owner's trial of the product through activities A to E and the report (OBJ-010, section 16); the user guide, which takes an engineer through the report (`Deliverables.csv`, DEL-12-02).
- **CLM-002** — What the earlier version holds that this piece carries or reads (section 11; `EarlierVersionAccount.csv`, the rows whose `DoneBy` is DEL-07-03):
  - P-38a, report content and composition, at `core/reporting/report_generator/`, `core/reporting/report_sections/`, `core/reporting/report_renderer/` and `apps/desktop/src/features/report/`, adapted (moved with its history, then changed as the row says). What changes: "Adds the hanger schedule, a source column per value and a support-state table; warnings become selectable; within or exceeding replaces 'failed'; standing and release wording goes." At `a47e75ffc9` the renderer labels a rule outcome `USER_RULE_FAILED`, "User-rule failed" (`core/reporting/report_renderer/src/lib.rs:664`).
  - P-38b, the PDF writer, at `core/reporting/pdf_emitter/`, written again (the old code is read for what it learned, and new code replaces it). What changes: "One route with proper tables and type".
  - P-38c, the HTML render and print route, at `apps/desktop/src-tauri/src/` (`report_render_exact*`, `report_view.rs`, `rendered_report_print.rs`, `rendered_report_routes.rs`) and `RenderedReportPanel`, left: "Read for the isolated report window when the one route is written." It is not carried; a part left is removed when nothing new depends on it (DEL-01-06; section 11).
  - P-38d, model and solve hashes for the report, at `core/reporting/audit_manifest/`, adapted. What changes: "Uses the project's one canonical form." At `a47e75ffc9` this crate builds its own canonical JSON (`CanonicalJson::canonical_bytes`, `core/reporting/audit_manifest/src/lib.rs:38`) and hashes it with its own SHA-256 (`hash_canonical_json`, `lib.rs:297-302`; `sha256`, `lib.rs:671`), apart from the canonical JSON crate `core/serialization/canonical_json/` (P-24), which the decomposition places in MOD-02.

  At `a47e75ffc9` the report renderer and the PDF writer each use the protected-content linter (`core/reporting/report_renderer/src/lib.rs:35`; `core/reporting/pdf_emitter/src/lib.rs:39`), and the renderer uses the numerical vocabulary (`core/reporting/report_renderer/src/standing.rs:14`). Neither is carried into the product: the linter becomes a repository check that "no part of the product reaches" (P-39a; `DEL-01-05/REQ-008`), and the report standing and numerical vocabulary are left (P-38f, serving PRD/CON-03).
- **CLM-003** — This piece carries no comparison under PRD/CON-01, the kept solver's results against its recorded results. Section 15's list of the parts and paths that carry it does not name MOD-17 or this piece; section 16's row for this piece names none; and OBJ-008's carriers do not name it (section 16). Section 15's sentence also speaks of "a path a recorded result passes through on its way to the person", and the report is such a path in those words; this scope follows the list that sentence introduces. The numbers the report prints are those the result reader (IF-04) gives, whose pieces carry PRD/CON-01's comparison (DEL-07-01, DEL-07-02; section 16). This piece changes nothing a requirement asks to be computed differently, so it releases no recorded result. It uses the 27-node reference system as the model of OBJ-006's check, not as expected values. It sets no tolerance: until the owner decides the tolerances on Agent 0's proposal, every reference criterion stays as its reference set states it and PRD/CON-01's test stays as `docs/PRD.md` has it (section 19).
- **CLM-004** — What neighbouring pieces own, which a builder might take for this piece's:
  - `DEL-07-01`: the result records and the reader (IF-04), the declaration of each kind of result (IF-05), results tables as CSV (IF-19), and the support-state, support-behaviour and friction-normal tags "written again with the result records" (P-38f).
  - `DEL-07-02`: the result tables as the engineer reads them in the window.
  - `DEL-03-10`: hanger sizing and the hanger schedule (IF-14), and saving the schedule as a table (SOW-087).
  - `DEL-08-01`: rule evaluation (IF-12), an outcome only when every value is present, as within or exceeding, under the pack's name.
  - `DEL-08-02`: rule pack files, and the file and version behind each outcome.
  - `DEL-05-01`: the model's records, the source note on each entered value, and the one canonical form and hashing (P-24).
  - `DEL-05-02`: the operations, and the origin each change records for its values.
  - `DEL-04-01` and `DEL-04-02`: forming combinations and envelopes, each saying what it combined.
  - `DEL-03-03`, `DEL-03-05`, `DEL-03-06` and `DEL-03-08`: support behaviour per case, snubbers in marked cases, a case solved on another case's lifted rests, and all the stress parts, each with what its results say.
  - `DEL-03-09`: the three solve outcomes, a named warning among them.
  - `DEL-05-05`: the setup step and its graded findings.
  - `DEL-06-01`: the project file, its model states and recorded solves; `DEL-06-04`: the model file before it.
  - `DEL-10-01`: the one capability list itself (IF-29), with file acts declared for the person only, and never presenting an old result as current.
  - `DEL-10-06`: the window shell and its extension point (IF-28).
  - `DEL-11-01`: the assistant's tools, served from the capability list, refusing each file act and preparing its content instead.
  - `DEL-01-04`: the real-window runner and its scripted client.
  - `DEL-01-05`: the repository scans, the one for compliance wording among them, and the protected-content linter moved into `product/checks/`.
  - `DEL-01-03`: the build's enforcement of the order between the parts.
  - `DEL-01-06`: removing what is left of the earlier version (P-38c, P-38e, P-38g), and the history check over every carried part.
  - `DEL-02-02`: carrying the 27-node reference system.
  - `DEL-12-02`: the user guide; `DEL-12-04`: the interface criteria and their scoring.

  Sources: `Deliverables.csv`; decomposition §13 to §16; `EarlierVersionAccount.csv`.

Not allocated by the decomposition:

- **TBD-001** — No piece of work is given the act of keeping a backup when SWBPIPE writes the report's PDF over an existing file (PRD/REQ-081, "keeps a backup when it overwrites a file"; SOW-167). The decomposition disagrees with itself here, as `DEL-06-02/TBD-001` states: `ScopeLedger.csv` gives SOW-167 to DEL-06-02 alone, while section 15 gives DEL-06-02 no landing in MOD-17. It is settled when the decomposition, and section 15 of `execution/PRODUCT_STRUCTURE.md`, give the act to a piece of work; a pull request then reconciles this scope and removes this entry. The owner decides, through Agent 0. No requirement, criterion or check of this scope includes it meanwhile.

Not settled by the sources, and stated here as such:

- Which warnings the warnings part holds. PRD/REQ-082 says "the warnings". PRD/REQ-031 gives a solve "a named warning"; PRD/REQ-093 grades setup-step items as warnings; PRD/REQ-013 has an envelope say where a load's components come from different cases. Section 13 gives MOD-17 no dependency on MOD-10, model audit. REQ-008 and AC-009 hold the named warnings of the solve, which every reading includes.
- Whether "where each value came from" reaches beyond the source note: to the library file and version a value came from (PRD/REQ-080), a value marked as from a file (PRD/REQ-066), a value entered by the assistant and not yet confirmed (PRD/REQ-071). REQ-004 and AC-005 hold the source note, which every reading includes.
- Whether "the SWBPIPE version" is the release's number or the exact build; identical results are promised only on the same build and platform (PRD/REQ-034). AC-002 holds the build's own declaration of whichever the report gives.
- To how many digits the report prints a number. The sources give no criterion of agreement between a printed number and the value it prints; AC-007 compares them under the rounding the report states.
- Whether the person can choose more finely than the six parts, such as which cases or which kinds of result; the assistant can "choose what a report or a table of results shows" (PRD/REQ-070). The checks choose all of each part.
- Whether a report can be made with no solve, or from a solve after the model has changed. AC-003 holds whichever.
- Whether SWBPIPE itself sends the report to a printer, or the person prints the PDF. If it does, printing is a file act for the person only (PRD/REQ-076).
- Whether imported CAEPIPE results, which the person "may save, report or discuss" (PRD/REQ-065), can go in the report. They are not among PRD/REQ-082's six parts.
- In which axes the report gives forces, moments and support loads (PRD/REQ-046: both can be read). AC-007 requires the axes stated with each number.
- How the report names nodes, members and supports: by their labels (PRD/REQ-091), by their identities (PRD/REQ-008), or both.

## Completion and Reliance Basis — Epistemology

- **REQ-001** — The person can produce a report as a PDF to print or send and choose what goes in it from six parts: a listing of the input with where each value came from, the cases and combinations, the results, the hanger schedule, the warnings and the rule outcomes. Each part is in the report when chosen and absent when not. Source: SOW-168; PRD/REQ-082; DL-24; `Deliverables.csv`, DEL-07-03; P-38a ("warnings become selectable").
- **REQ-002** — Every report, whatever parts are chosen, identifies the SWBPIPE version, the model and the solve it reports, so that a reviewer can tie it to one exact result. The model it identifies is the state of the model the solve was recorded against, identified by the project's one canonical form; the solve is the recorded solve. Source: SOW-169; PRD/REQ-082; PRD/REQ-035; PRD/REQ-032; IF-20; P-38d ("Uses the project's one canonical form").
- **REQ-003** — Every report states that it is not a statement of code compliance, and nothing in it claims compliance: no text SWBPIPE writes into it says that SWBPIPE, its results, the report or a rule outcome certifies, approves or establishes compliance with a code. It holds no standing and no release wording. Source: SOW-169; SOW-002; PRD/REQ-082; `docs/PRD.md` §2; IF-20; `Deliverables.csv` ("nothing in it claims compliance"); P-38a ("standing and release wording goes"); PRD/CON-10 (the certifying and release machinery is not carried).
- **REQ-004** — The input listing lists the model's input, and shows with each entered value the note of where it came from that the value carries. Source: SOW-012; SOW-168; PRD/REQ-002; PRD/REQ-082; P-38a ("a source column per value").
- **REQ-005** — The cases and combinations part gives each load case with its name, its category and its loads, and each combination with what it combines, the factor on each, how it is formed (an algebraic sum, an absolute sum, a square root of the sum of squares, or an envelope) and its category. Source: SOW-168; PRD/REQ-011 ("Every number that comes from a combination says what it combined, with what factors and how"); PRD/REQ-013; PRD/REQ-014; IF-07.
- **REQ-006** — The results part gives the results of the solve the report identifies: for each case and combination, the displacements and rotations, the forces and moments in the members, the stress parts and the loads on the supports, and the state in which each support that can change state ended, a support locked or left out in a case shown as such and not as one that carried no load. It gives too what the PRD makes part of every result: for each snubber and case, whether it acted; for a case solved with the rests that lifted off in another case left out, the other case and the rests left out; and for each value of an envelope, which case or combination gave it, saying so where the components of one load come from different ones. Each number is the value the result reader gives for that solve, case or combination, quantity and place, shown with its unit, and with the sign meaning, axes, place and section the reader declares for its kind. Source: SOW-168; PRD/REQ-082; PRD/REQ-040; PRD/REQ-044 ("says which"); PRD/REQ-023 ("A support locked or left out in that case (REQ-016, REQ-017) is shown as such, and not as one that carried no load"); PRD/REQ-021 ("Every result says, for each snubber and case, whether it acted"); PRD/REQ-017 ("The result names the other case and the rests left out"); PRD/REQ-013 ("each saying which one gave it"); PRD/REQ-005; PRD/REQ-046 ("What a signed number means is stated where it is read"); IF-01; IF-04; IF-05; P-38a ("a support-state table").
- **REQ-007** — The hanger schedule part gives the hanger schedule hanger sizing gives for the model, naming the cases used. Source: SOW-168; PRD/REQ-022; SOW-087; IF-14; P-38a ("Adds the hanger schedule").
- **REQ-008** — The warnings part gives the warnings of the solve the report identifies, among them each named warning a case of that solve ended with. Which further warnings it holds is undecided (ontology). Source: SOW-168; PRD/REQ-082; PRD/REQ-031; DL-24.
- **REQ-009** — The rule outcomes part gives the outcomes the evaluation of the person's rule pack reported on the solve the report identifies, each reading within or exceeding the person's limit and labelled as the outcome of that rule pack by its name, never as pass or fail or as compliance with a code; a rule that reported no outcome is shown with none. Source: SOW-168; SOW-002; PRD/REQ-052; PRD/REQ-051; IF-12; P-38a ("within or exceeding replaces 'failed'").
- **REQ-010** — A report never presents results as belonging to a state of the model they were not solved from. Where the model has changed since the solve, a report of that solve identifies, and lists the input of, the state the solve was recorded against, or is not made; it never pairs the changed model with that solve's results. Source: SOW-169 ("so that a reviewer can tie it to one exact result"); PRD/REQ-032; PRD/REQ-082.
- **REQ-011** — The assistant can choose what a report shows and have it composed, as the person can; making the PDF file is the person's act, which the assistant is refused, and the person makes the file. Choosing and composing a report, and writing it, are declared once on the one capability list, the writing for the person only. Source: PRD/REQ-070 ("choose what a report or a table of results shows"); PRD/REQ-076; section 4 (an activity objective holds whether the person or the assistant does the work, except the acts on files); OBJ-006's items (SOW-143); section 15 ("MOD-19 adds (through IF-29)"); IF-29; `Deliverables.csv`, DEL-10-01 ("composing a report").
- **REQ-012** — The person produces a report in the real window, through a report panel added through IF-28: they choose the parts there and make the PDF. Source: section 15 ("MOD-25 adds (through IF-28)"); `docs/PRD.md` §7 ("Each requirement is shown by using the product, in the real application window"); section 15 ("each capability adds its own step file"); P-38c ("Read for the isolated report window").
- **REQ-013** — The report is written as a PDF by one route, which every way of producing a report uses, with proper tables and type, and the file is a PDF that a reader other than SWBPIPE opens and reads. Source: P-38b ("One route with proper tables and type"); PRD/REQ-082 ("as a PDF to print or send"); IF-20; MOD-17 ("writes it as a PDF").
- **REQ-014** — A report produced from the 27-node reference system with every part chosen holds each part, with the identification and the statement. Source: section 16 (OBJ-006, "A report produced from the reference system with every optional part", carried by DEL-07-03; DEL-07-03's row, "A report with each optional part, identifying version, model and solve, with the statement on compliance", observing "PDF content").
- **REQ-015** — P-38a and P-38d are moved into the new structure with their history and changed only there. What in P-38a's locations serves the release, the report's standing or the certifying machinery is not carried. P-38b is written again, and P-38c is read and not carried. Source: PRD/CON-07 ("What is kept is moved into the new structure, keeping its history, and is changed only there"); PRD/CON-10; section 11 ("Adapted: moved with its history, then changed as the row says"; "Written again"; "Left"); `EarlierVersionAccount.csv`, P-38a to P-38d; DEL-01-06's need on this piece.
- **REQ-016** — MOD-17 depends on no part of the product but MOD-01, MOD-02, MOD-04, MOD-08, MOD-12, MOD-13 and MOD-14; not on the protected-content linter; not on the report standing or the numerical vocabulary; and on none of the earlier version's code. The sources set no limit on libraries from outside the repository. It identifies the model by MOD-02's one canonical form and its hashing, and keeps no canonical form or hashing of the model of its own. Source: section 13 (MOD-17's "Depends on"); P-38d; P-38f; P-39a; `DEL-01-05/REQ-008` ("no part of the product reaches it"); section 16, DEL-01-06's row ("No new part imports the earlier version's code"); PRD/CON-07; CLM-002.
- **REQ-017** — DEL-07-03 shall perform no act owned by another deliverable, and shall perform no act owned by another package: the acts named in CLM-004 belong to `DEL-07-01`, `DEL-07-02`, `DEL-03-10`, `DEL-08-01`, `DEL-08-02`, `DEL-05-01`, `DEL-05-02`, `DEL-04-01`, `DEL-04-02`, `DEL-03-03`, `DEL-03-05`, `DEL-03-06`, `DEL-03-08`, `DEL-03-09`, `DEL-05-05`, `DEL-06-01`, `DEL-06-04`, `DEL-10-01`, `DEL-10-06`, `DEL-11-01`, `DEL-01-04`, `DEL-01-05`, `DEL-01-03`, `DEL-01-06`, `DEL-02-02`, `DEL-12-02` and `DEL-12-04`; each is cited to its owner in CLM-004. Source: decomposition section 15, Allocation; `Deliverables.csv`; `EarlierVersionAccount.csv`.

- **AC-001** — On a test model built so that each of the six parts has content (an entered value with a source note, a case and a combination, a solve whose results include a support that changes state, a sized hanger, a case ending with a named warning, and a rule pack with a rule within its limit and one exceeding it), reports made with each part chosen alone, with all six, and with all six but each one in turn each hold exactly the parts chosen, and every one of them holds the identification and the statement. Verified by VER-001.
- **AC-002** — For a model solved in one state, changed, and solved twice in the new state, each report's version identification equals the build's own declaration of it, read from the build and not from the application or the report, and a second build differing from the first only in that declaration gives a report whose version differs with it; its model identification equals, for the state the solve was recorded against, the identification computed by MOD-02's canonical form and the one the project holds; its solve identification equals the project's record of that solve; the reports of the two states differ in model identification, and the reports of the two solves of one state differ in solve identification. Verified by VER-002.
- **AC-003** — With the model changed after a solve, a report of that solve either is not made, saying why, or identifies, and lists the input of, the state the solve was recorded against; in no case does it identify the changed model or list its input beside that solve's results. Verified by VER-003.
- **AC-004** — Every report the checks make holds the statement that it is not a statement of code compliance, and no text SWBPIPE writes into a report says that SWBPIPE, its results, the report or a rule outcome certifies, approves or establishes compliance with a code, reads as pass or fail, or states a standing or a release. Verified by VER-004 and VER-005.
- **AC-005** — Every entered value of a test model holding every record kind the model's records define, with every entered-value field filled and a source note on some values, appears in the input listing, and each value with a note shows that note; no value shows a note it does not carry. Verified by VER-006.
- **AC-006** — The cases and combinations part gives each case of the test model with its name, category and loads, and each combination, an envelope and a difference of two cases among them, with what it combines, the factor on each, how it is formed and its category, as the model defines them. Verified by VER-007.
- **AC-007** — For a solve of a test model with at least two cases, a combination, an envelope over cases that give one load's components from different cases, a support that changes state between two cases, a spring locked in one case and left out in another, a snubber that acts in a case marked for snubbers and does not in an unmarked one, and a case solved with the rests that lifted off in another case left out, the results part holds, for each case and combination, every value of each kind PRD/REQ-040 and PRD/REQ-044 name, the end state of every support that can change state with the locked and left-out spring shown as such, whether each snubber acted, the other case and the rests left out, and for each envelope value the case or combination that gave it with the mixed components said; each number equals the value the result reader gives for that solve, case or combination, quantity and place, under the rounding the report states; and each carries the unit, sign meaning, axes, place and section the reader declares for its kind. Verified by VER-008.
- **AC-008** — On a model with two hangers sized from different named cases, the hanger schedule part equals the schedule hanger sizing gives for that model, each hanger with the cases used. Verified by VER-009.
- **AC-009** — For a solve in which one case ends with a named warning and another ends solved without one, the warnings part gives that named warning with its case and gives none for the other. Verified by VER-010.
- **AC-010** — For a rule pack with a rule within its limit, a rule exceeding it and a rule missing a value it needs, evaluated on the solve the report identifies, the rule outcomes part shows within or exceeding as the result value and the limit determine, under the pack's name, and no outcome for the incomplete rule. Verified by VER-011.
- **AC-011** — The scripted client, through the assistant's tool path, chooses some of the parts and not others and has the report composed; what is composed holds exactly the parts it chose; its call to write the PDF is refused; the person then writes the file, which holds the parts the client chose, with the identification and the statement. Verified by VER-012 and VER-021.
- **AC-012** — In the real window the person opens the report panel, chooses parts and makes the PDF; the file written holds exactly the parts chosen, with the identification and the statement. Verified by VER-013.
- **AC-013** — Every report the checks make is a PDF that a reader independent of SWBPIPE's writer opens and whose text it extracts; the product holds one PDF writer, which the window's command and the assistant's tool both reach; and its tables and type are proper. Verified by VER-014 and VER-015.
- **AC-014** — A report made from the 27-node reference system, with a hanger sized and a rule pack evaluated on its solve and every part chosen, holds each part with what the product gives for that model, the identification and the statement. Verified by VER-016.
- **AC-015** — Every location P-38a and P-38d have at `a47e75ffc9` is reached by the history of a file in the new structure, and no file at those locations is changed in place. Verified by VER-017.
- **AC-016** — Nothing from P-38a's locations that serves the release, the report's standing or the certifying machinery is in the new structure, and nothing from P-38c is. Verified by VER-018.
- **AC-017** — MOD-17's build unit depends on no part of the product but those REQ-016 names, not on the protected-content linter, not on the report standing or the numerical vocabulary, and on no other code of the earlier version, and its code holds no canonical serialisation or hashing of the model of its own. Verified by VER-019.
- **AC-018** — The work contains none of the acts REQ-017 excludes. Verified by VER-020.

## Production and Verification Method — Praxeology

Choices that define the product:

- The report's content, the identification and the PDF writer are in MOD-17
  alone, at `product/crates/report/`; the capabilities are added through
  IF-29 and the panel through IF-28, each in files of their own (section 15;
  `execution/PRODUCT_STRUCTURE.md`, Locations).
- Every check reads the report as a person or a reviewer would: the PDF file,
  through a PDF reader that is not SWBPIPE's writer, never the report's
  in-memory composition.
- An expected value in these checks comes from the test model's own
  definition, the project's records, MOD-02's canonical form, or the output of
  the part that owns the content (the result reader, hanger sizing, the
  rules), never from the report's own composition. Rule outcomes are computed
  by the check from the result value and the invented limit. Every name, note
  and limit in the fixtures is invented and holds no compliance wording, so
  that a compliance word found is SWBPIPE's. An expected value is never
  changed to make a check pass (`AGENTS.md`, Verification).
- MOD-17 is not high consequence (section 13). Declaring writing the report
  as a file act for the person only bears on what the assistant may do
  (PRD/REQ-076), a permission (`AGENTS.md`, Verification): VER-012 is the
  targeted regression check the author adds, and the reviewer runs it at the
  reviewed head (VER-021).

- **VER-001** — Executable check (observes the text extracted from each PDF): makes AC-001's reports from the test model, extracts each one's text with a PDF reader independent of SWBPIPE's writer, and fails naming each report that holds a part not chosen, lacks a part chosen, or lacks the identification or the statement; each part is recognised by content the check takes from the model, not by a heading alone.
- **VER-002** — Executable check (observes the identification in each PDF against the project and the build): makes AC-002's three reports and compares each printed version with the build's own declaration of it (a release number, an exact build or both, whichever the report gives), read by the check from the build and not from the application or the report, makes a second build differing only in that declaration and fails if its report's version does not change with it, and compares each model identification with the hash the test computes by MOD-02's canonical form of the solved state and with the project's record of that state, and each solve identification with the project's record of the solve, and fails if the two states' or the two solves' identifications coincide.
- **VER-003** — Executable check (observes the PDF, or the refusal, after the model changed): solves a model, changes a value in it, asks for a report of that solve, and fails if a report is made that identifies the changed model or lists the changed value beside that solve's results.
- **VER-004** — Executable check (observes the text of every report the checks make): finds the statement that the report is not a statement of code compliance in each, and searches each for words of compliance, certification or approval, for pass and fail, and for the standing and release words of the earlier report, failing naming each place found outside that statement.
- **VER-005** — Judgment by the reviewer of the pull request: reads every fixed text MOD-17 and the report panel can put in a report, and one PDF of AC-001, and confirms that none claims compliance, reads as pass or fail, or states a standing or a release.
- **VER-006** — Executable check (observes the input listing against the model's records): takes every entered value of the test model from its records, not from the report, and fails naming each one the listing lacks, each note not shown beside its value, and each note shown beside a value that carries none.
- **VER-007** — Executable check (observes the cases and combinations part against the model's definition): compares each case's name, category and loads, and each combination's members, factors, kind and category, with the test model's definition, and fails naming each case or combination missing or differing.
- **VER-008** — Executable check (observes the results part against the result reader): takes from the reader every value of each kind PRD/REQ-040 and PRD/REQ-044 name, every support state with each locked or left-out support, whether each snubber acted in each case, the other case and rests left out, and the source of each envelope value with its mixed-components notice, for each case and combination of AC-007's solve, fails naming each one the report lacks, prints differently under the rounding it states, or shows a locked or left-out support as one that carried no load, and compares each number's unit, sign meaning, axes, place and section with the reader's declaration for its kind.
- **VER-009** — Executable check (observes the hanger schedule part against hanger sizing): compares the schedule in the report, hanger by hanger with the cases used, with the schedule hanger sizing gives for the model.
- **VER-010** — Executable check (observes the warnings part): compares the warnings shown, with their cases, with the solve's outcomes as the result reader gives them, and fails on a named warning missing or shown against the case that has none.
- **VER-011** — Executable check (observes the rule outcomes part): compares each outcome shown, with its label, against within or exceeding as computed by the check from the result value and the limit, and against the pack's name, and fails on an outcome shown for the incomplete rule.
- **VER-012** — Executable check, a real-window step by DEL-01-04's runner with its scripted client (observes the composed report, the refused call and the file the person writes): the client chooses a set of parts that is neither all nor none, the step compares what was composed with that set, confirms the client's call to write the file is refused, then writes the file as the person and compares its parts with the client's choice.
- **VER-013** — Executable check, a real-window step by DEL-01-04's runner (observes the PDF the person writes from the report panel): chooses a set of parts in the panel that is neither all nor none, makes the PDF, and compares the parts in the written file with the parts chosen, with the identification and the statement present.
- **VER-014** — Executable check (observes each PDF and the product's code): opens every report the checks make with a PDF reader independent of SWBPIPE's writer and extracts its text, and searches the product for every writer of PDF output, failing on more than one or on a way of producing a report that does not reach it.
- **VER-015** — Judgment by the reviewer of the pull request: reads a PDF of AC-001 with all six parts and AC-014's PDF, printed and on screen, and judges whether its tables and type are proper, as the account's "One route with proper tables and type" asks, saying what was read.
- **VER-016** — Executable check (observes the PDF of the reference system against what the product gives for it): makes AC-014's report from the reference system as carried, with a hanger sized from its invented hanger catalogue and an invented rule pack evaluated, and compares each part with what the result reader, hanger sizing and the rules give for that model and solve, as VER-006 to VER-011 do, stating any part the model gives nothing for.
- **VER-017** — Executable check (observes `git log --follow` of the files in the new structure): fails, naming the location, for any location of P-38a or P-38d at `a47e75ffc9` that no file's history reaches, and for any file at those locations changed in place; it is shown to fail on a branch where a carried file is replaced by a copy with no history.
- **VER-018** — Judgment by the reviewer of the pull request: reads what came into the new structure from P-38a's locations, and confirms that nothing in it serves the release, the report's standing or the certifying machinery, and that nothing came from P-38c.
- **VER-019** — Executable check (observes MOD-17's declared dependencies and its code): lists the dependencies of MOD-17's build unit and fails, naming it, on any part of the product not named in REQ-016, on the protected-content linter wherever it lies, on the report standing or the numerical vocabulary, and on any path of this repository outside `product/`, which is the earlier version's code; a library from outside the repository passes; and searches MOD-17's code for a canonical serialisation or a hashing of the model of its own.
- **VER-020** — Judgment by the reviewer of the pull request: reads the diff against REQ-017 and CLM-004, and confirms that no act CLM-004 gives a neighbour is in it.
- **VER-021** — Executable check, run by the independent reviewer at the reviewed head (observes VER-012's refused call and the file written): the reviewer runs this decisive check and reports any difference.

## Governing Values and Decisions — Axiology

- **AX-001** — Better is a report a reviewer can tie to one exact result: every number in it is the reader's, and its identification names one model state and one solve. That may never be gained, or traded for a shorter or plainer report, by dropping the identification or the statement on compliance, or by printing a number other than the one the reader gives.
- **AX-002** — Better is less: one route to the PDF, one canonical form shared with the model's records, the report's content in one part, and the earlier report's standing, release wording, HTML print route and hashing of its own deleted rather than carried. That may never be gained by losing a part the person chose or the record of where a value came from.

## Output and Evaluation Matrix

| Output | Objective refs | Requirement/claim refs | Acceptance refs | Verification refs | Evidence expectation |
|---|---|---|---|---|---|
| OUT-001 | OBJ-006 | REQ-001, CLM-001 | AC-001 | VER-001 | A part shown whatever is chosen fails the reports where it is not chosen; a part dropped fails the report that chooses it alone. A part recognised by heading only could pass empty, so the check looks for the model's own content in it. The hanger, warning and rule content rest on IF-14, IF-12 and the solve outcomes; until each exists at the head the part resting on it cannot be examined and is not passed. |
| OUT-001 | OBJ-006, OBJ-011 | REQ-002, CLM-002 | AC-002 | VER-002 | An identification that names the current model, a fixed or latest solve, or a hash of its own fails on the second state or the second solve; the expected hash is computed by the check through MOD-02, not read from the report. A fixed string, or a version written into the report's code and not stamped from the build, fails on the second build, which earlier passed when the application said the same string of itself. Whether the version is a release number or an exact build is undecided (ontology); the check compares whatever the report gives with the build's own declaration of that, so either reading passes. |
| OUT-001 | OBJ-006 | REQ-010 | AC-003 | VER-003 | A report pairing the changed model with the earlier results fails; a refusal and a report of the solved state both pass, as the sources leave it open. |
| OUT-001 | OBJ-011 | REQ-003, REQ-009 | AC-004 | VER-004, VER-005 | The fixtures carry no compliance wording, so a word found is SWBPIPE's. A search can miss a claim made in other words; the reviewer's reading covers that. The repository scan of shipped text is DEL-01-05's. |
| OUT-001 | OBJ-006 | REQ-004 | AC-005 | VER-006 | The population is the model's records, every record kind filled, not what the listing happens to show, so a kind left out fails by name. Under the wider reading of where a value came from (ontology), more is shown and the check still passes. |
| OUT-001 | OBJ-006 | REQ-005 | AC-006 | VER-007 | Compared with the model's definition: a combination shown without its factors or kind, or an envelope left out, fails. |
| OUT-001 | OBJ-006 | REQ-006 | AC-007 | VER-008 | The population is the reader's values for the solve, so a kind or a support state left out fails by name, and a value from the wrong case, place or unit fails. The reader's own correctness is DEL-07-01's and DEL-07-02's checks, held to PRD/CON-01. The number of digits is undecided; the check compares under the rounding the report states. The fixture's snubber that acts beside one that does not, its locked and its left-out spring, and its envelope with mixed components tell apart a report that omits these from one that gives them, so a results part holding only values and support states now fails. Each rests on a piece of phase 4: a stress part on DEL-03-08, a snubber's acting on DEL-03-05, locked and left-out springs on DEL-03-03, a case on another's lifted rests on DEL-03-06, envelope sources on DEL-04-02; until each exists at the head, what rests on it cannot be examined and is not passed meanwhile. |
| OUT-001 | OBJ-006 | REQ-007 | AC-008 | VER-009 | Two hangers from different cases tell a schedule copied from one hanger or naming the wrong cases apart. Waits on IF-14 (DEL-03-10). |
| OUT-001 | OBJ-006 | REQ-008 | AC-009 | VER-010 | A warning shown against every case, or none, fails. Which warnings beyond the named ones the part holds is undecided (ontology); a report holding more passes. |
| OUT-001 | OBJ-006, OBJ-011 | REQ-009 | AC-010 | VER-011 | Outcomes are computed by the check, so a report copying a wrong label fails; pass or fail wording fails; an outcome for the incomplete rule fails. Waits on IF-12 (DEL-08-01). |
| OUT-003 | OBJ-006 | REQ-011 | AC-011 | VER-012, VER-021 | The client's choice is neither all nor none, so a composition ignoring the choice fails; a client able to write the file fails; a file not holding the client's choice fails. |
| OUT-004 | OBJ-006 | REQ-012 | AC-012 | VER-013 | Observed in the written file, not in the panel, against a choice that is neither all nor none. |
| OUT-002 | OBJ-006 | REQ-013 | AC-013 | VER-014, VER-015 | A file only SWBPIPE can read, or a second route to PDF, fails VER-014. Whether tables and type are proper is the reviewer's judgment against the account's words; the interface criteria of DEL-12-04 come later. |
| OUT-005 | OBJ-006 | REQ-014 | AC-014 | VER-016 | OBJ-006's check on the carried reference system. A part the reference system gives nothing for is stated, not passed as shown; AC-001's model gives every part content. |
| OUT-001 | OBJ-006 | REQ-015, CLM-002 | AC-015 | VER-017 | The locations are the account's, so a part written afresh, or a copy with no history, fails by location; an edit in place at the old location fails. A folder reached by one file passes, so a part moved in part and rewritten in part is for the reviewer to read. |
| OUT-001 | OBJ-011 | REQ-015, CLM-002 | AC-016 | VER-018 | Release and standing code carried under another name is found by reading, not by a search for old names. |
| OUT-001 | OBJ-006 | REQ-016, CLM-002 | AC-017 | VER-019 | A dependency on the linter (which lies under `product/`, so a test of paths alone would miss it), the report standing, the numerical vocabulary or any earlier crate fails by name. A library from outside the repository, such as a PDF or font library, is no longer refused: the sources set no limit on one. A canonical form or model hashing of its own is found by search and read by the reviewer. DEL-01-03's build check enforces the order for every part. |
| OUT-005 | OBJ-006 | REQ-017, CLM-004 | AC-018 | VER-020 | An act that belongs to a neighbour is found by reading the diff against CLM-004. |
