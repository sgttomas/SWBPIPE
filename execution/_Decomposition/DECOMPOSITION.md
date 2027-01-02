# SWBPIPE decomposition

This document breaks the accepted PRD (`docs/PRD.md`) into the pieces of
work the rebuild will be done in. It follows the Library's
`software-decomp` workflow (edition 3.8.0 at decomposition), which goes in
three checkpoints, each decided by the owner:

1. **What the PRD asks for**: every requirement as a separate item, the words
   used, the objectives, and what the PRD says about how the product is
   built. Accepted (Part one, sections 1 to 8).
2. **How the work is divided**: areas of work, the pieces of work in each,
   how the product is divided into parts, and, under CON-10, what of the
   earlier version is moved, adapted, written again or left. Accepted (Part
   two, sections 9 to 22).
3. **The whole, audited** by reviewers who did not write it. Audited and
   accepted.

**Standing:** accepted at the third checkpoint (pull request 732). Its
reconciliation with the PRD of pull request 737 (DL-48) was approved by the
owner on 2026-12-10 (pull request 738), the follow-up that answers project
setup's first findings (DL-49) was approved by the owner on 2026-12-10 (pull
request 741), the follow-up that answers setup's second findings and
reconciles the PRD of pull request 740 (DL-50) was approved by the owner on
2026-12-10 (pull request 746), and the follow-up that answers the list of
what setup's scopes could not settle (DL-51) was approved at `6cc5f0c2ee`
(pull request 751). The owner approved DL-52 at `af53cb5d84` (pull request 753).
The owner approved the census correction (DL-53) at `ac26fbeab2` (pull
request 760). The owner delegated the decision on the phase 1 checks (DL-54)
to Agent 0 after independent review and passing checks. The first checkpoint was accepted by the owner on
2026-12-09 at `b294256aaa`, the second on 2026-12-09 at `56415a202a`, and
the third on 2026-12-10 at `e70c79adb1`, each with the owner's answers
written in (DL-10 to DL-12, DL-34 to DL-37, DL-46 and DL-47). The pull request that carries this file records the owner's words
and the accepted commit at each checkpoint.

Role of this file: the working document. The registers beside it are
authoritative for what they hold (section 22). Readers who want the
proposal first should start at section 9.

## 1. What this rests on

| | |
| --- | --- |
| The PRD | `docs/PRD.md`, SHA-256 `7f9ebc070955beaf79b3793aedcf45e5ec3efb3e060cae1d79f418bb948bd2ff`, the value pinned in `docs/PRD.sha256` |
| Its text last changed by | the CI performance pilot under the owner's delegation of 2027-01-01 (DL-88). Before it, pull request 932, which names piping designers as users beside piping stress engineers and says where SWBPIPE sits between them (DL-82). Before it, pull request 790, merged as `93998bf1165e10e310a3878f3adc5ad8608020b6`, which clarifies the product’s purpose, the division of responsibility and the questions beyond the first release (DL-58). Before it, pull request 740, merged to `main` as `8f9c7dfdccea1c6195bb234d2fbfc8fb861c1e80`, which wrote into CON-02 the rule by which a solved result agrees with its expected value, and the measurement before any of the machinery CON-03 excludes is taken out, with one clause of CON-03 pointing to it; CON-01 is unchanged; the items it bears on are reconciled with its words (DL-50). Before it, pull request 737, merged to `main` as `0ce8e398d6ae4037e07067b9b14bdf7cf9facae5`, which rewrote REQ-066 and settled OQ-6 (one sentence of section 7 and section 8 with it); the items it bears on are reconciled with its words (DL-48). Before it, pull request 735, merged as `592eb3829b8b78c3b7c20f0a0b99260d9cf73dc9`, wrote in what the owner decided at the first two checkpoints of this decomposition. Part one was prepared and accepted on the text before it (pull request 733, `64bc61573b`, SHA-256 `7c045bcb…4e80`); the items it changed are reconciled with the new words (DL-38). |
| The owner's acceptance | The owner delegated changes to CI scheduling and execution for performance on 2027-01-01. The owner accepted pull request 932 on 2026-12-23, with one word removed; `f3c45b4eb7efd753636345039cdbfb7617d87d5a` holds the accepted text. The owner accepted the exact text of pull request 790 at `2bf6fb1ccca1ef8e157378489d4ac0338df74ce5` on 2026-12-13. Pull request 740: the owner accepted the exact text at `b71e5002dd` on 2026-12-10. Pull request 737: the owner accepted the exact text at `8a1e7286bb` on 2026-12-10. Pull request 735: the owner accepted its text at `fe5b8377ff` on 2026-12-09. Pull requests 717, 719, 723 and 733 record the acceptance of the earlier text. |
| What is accepted | The whole document. Nothing is excluded. |
| Binding on everything | The exclusions of section 5 and the conditions of section 6 (CON-01 to CON-10). |
| Open questions | None. OQ-6 is settled in REQ-066 and OQ-5 in REQ-080. |
| The owner's direction beside the PRD | The rebuild goes by decomposition, then project setup with the development environment, then the build. Each stage starts on the owner's word. Until the build starts, no product work starts or merges, except the repair of a failing `main`. The earlier version's code, reference data, `execution/` and documents are evidence of what was built and why. No one works toward them. |

Sections 1 and 2 give the purpose and limits of the work. Sections 3–9
still define the same first release. The intentions and inquiries in
sections 10 and 11 add no scope item, dependency or acceptance test.
SWBPIPE owns the piping meanings, model and solve identities, rule outcomes,
and the effects permitted on open work. A person decides what to export.
Trying a general technique here commits no project to supplying it.
A later proposal must identify who supplies the capability, what crosses
the interface and who controls its use. No other project’s PRD governs this work.

**The earlier version of SWBPIPE** means the code and documents as they stood
at commit `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1` (PRD, "The earlier
version"). Nothing in its PRD or its other documents is a requirement unless
the accepted PRD says so.

## 2. The items

[`ScopeLedger.csv`](ScopeLedger.csv) lists 241 items in the order of the PRD,
with sixteen added at the end (SOW-226, DL-38; SOW-227 to SOW-237, DL-48;
SOW-238 to SOW-241, DL-50).
GitHub shows the file as a table. Each item says one thing the PRD asks for,
in the PRD's own words as far as possible, and names where it comes from
(`SourceRef`: a `REQ-nnn`, a `CON-nn`, an `OQ-n` or `PRD n` for a section).
`InOutStatus` says what the item is:

- `IN`: the product, or the work of building it, must do this.
- `OUT`: the PRD leaves this out. `Notes` says whether it is left out of the
  first release only or with no later release named.
- `TBD`: the PRD leaves this open. No item is `TBD` now: the PRD's open
  questions are settled, OQ-5's item (SOW-164) in REQ-080 and OQ-6's item
  (SOW-142) in REQ-066.

| PRD part | Items | IN | OUT | TBD |
| --- | --- | --- | --- | --- |
| 1-2 Purpose and responsibility | SOW-001 to SOW-002 | 2 | | |
| 3 What a person does with it (a step with no requirement of its own) | SOW-003 | 1 | | |
| 4.1 The model | SOW-004 to SOW-044 | 41 | | |
| 4.2 Loads and cases | SOW-045 to SOW-073 | 29 | | |
| 4.3 Supports | SOW-074 to SOW-089 | 16 | | |
| 4.4 Solving, with REQ-033's measures from section 7 | SOW-090 to SOW-103 | 13 | 1 | |
| 4.5 Results | SOW-104 to SOW-115 | 11 | 1 | |
| 4.6 The engineer's own rules | SOW-116 to SOW-125 | 10 | | |
| 4.7 Exchange with CAEPIPE, and import of a layout | SOW-126 to SOW-142 | 16 | 1 | |
| 4.8 The assistant, with CON-06 | SOW-143 to SOW-162 | 20 | | |
| 4.9 Files and reports | SOW-163 to SOW-169 | 7 | | |
| 5 What it is not | SOW-170 to SOW-187 | | 18 | |
| 6 Conditions (CON-01 to CON-05, CON-07 to CON-10) | SOW-188 to SOW-214 | 21 | 6 | |
| 7 How we will know | SOW-215 to SOW-222 | 8 | | |
| 9 Delivery | SOW-223 to SOW-225 | 3 | | |
| 4.9 REQ-080, added after pull request 735 | SOW-226 | 1 | | |
| 4.7 REQ-066, added after pull request 737 | SOW-227 to SOW-237 | 11 | | |
| 6 CON-02, added after pull request 740 | SOW-238 to SOW-240 | 3 | | |
| 6 CON-05 and the repository's boundary on credentials, added after pull request 744 | SOW-241 | 1 | | |
| **Total** | **241** | **214** | **27** | |

Every one of the PRD's 64 requirements and 10 conditions is the source of
at least one item. Each of the five activities of section 3, and the
report, is an objective (section 4). The steps of activity A are covered by
the requirements they rest on, except "read the largest values first"
(SOW-003), which the owner settled as met by sorting the tables of results
(F-03).

How the items are cut:

- One item per thing that can be checked on its own. A requirement with
  several parts becomes several items. REQ-093's seven kinds of suspect
  input are seven items. REQ-033 with section 7 becomes six: solve time,
  memory, responsiveness during the solve, responsiveness afterwards, the
  committed 1,000-node model, and how each is measured.
- Something the product must never do ("never", "no", "nothing") is an `IN`
  item, because keeping it is work. Something the PRD leaves out of the
  product is an `OUT` item.
- An item says what the PRD asks. It says nothing about whether the earlier
  version's code already does it. That belongs to CON-10's account at the
  second checkpoint.

The numbering of items and objectives is new with this candidate. From now
on an item keeps its number while its text is unchanged.

## 3. Words

The PRD's words, and how this decomposition uses them. Words the PRD keeps
apart are kept apart here.

| Word | Also said | Meaning here |
| --- | --- | --- |
| the person | the engineer, the designer, the user | Whoever is using the application (PRD 4). The first user is the owner. |
| element | | What the person enters as a row of the layout table, ending at a node: a straight pipe, bend, tee or branch, reducer, valve, flange, expansion joint or rigid element (REQ-006, REQ-001). It is what the person selects and changes. |
| component | | A kind of fitting or item on the piping (valve, flange and so on). It is also a library entry for one (REQ-009), a source of weight (REQ-010), and what a PCF file records (REQ-066). |
| member | | A part of the model between two nodes, for which forces, moments and stresses are given at both ends and where a stress is greatest along it (REQ-040, REQ-044). The PRD does not say that each element is one member, and nothing here assumes it. |
| node | | A point of the model. Nodes carry the numbers and names the person gives them (REQ-091). |
| identity / label | | An identity stays the same through edits, saving and exchange (REQ-008). A label is a number, name or tag the person gives and can change (REQ-091). |
| run, line | | A run is a length of piping entered in sequence in the layout table (REQ-090, REQ-092). A line is a named piping line (REQ-091, REQ-066). |
| carried value | | A value offered from the row above in the layout table and shown as carried (REQ-090). |
| support | restraint | Anchor, guide, line stop, rest that lifts off, gap, friction support, linear spring, variable spring, constant-effort hanger (REQ-020). A snubber is named beside the supports and behaves as REQ-021 says. |
| support state | | How a support that can change state ended a case: resting or lifted off, open or closed, holding, sliding or out of contact. Locked or left out is shown as such (REQ-023). |
| locked, left out, acts as designed | | How a spring support behaves in a case (REQ-016). |
| hanger, hanger hardware, hanger schedule | | A hanger is a support. Hanger hardware is what is selected for it from a library. The hanger schedule is the outcome of sizing (REQ-022). |
| engineering data | entered values | Pipe dimensions, material properties, flexibility factors, stress intensification factors and the other values the person enters (REQ-002). SWBPIPE supplies none silently (REQ-003). |
| default, proposal | | A value or case SWBPIPE offers. It is shown as such and enters the model only when the person or the assistant puts it there (REQ-003, REQ-015, REQ-016). |
| setup step, finding | audit | The list of what the model still needs, and of input that looks wrong, graded as preventing a solve, a warning or a note (REQ-004, REQ-093). Activity A step 2 calls this auditing. |
| load case | case | Any set of loads the person puts together, solved as one (REQ-011). SWBPIPE has no fixed kinds of case. |
| combination | | Arithmetic on the results of solved cases or other combinations: algebraic sum, absolute sum or square root of the sum of squares, with a factor on each, or an envelope (REQ-011, REQ-013, REQ-018). A difference between two cases is an algebraic sum. Nothing is solved again. |
| envelope | | The greatest and least value of each quantity over named cases and combinations (REQ-013). |
| category | | A label the person gives a case or combination, such as sustained or operating. SWBPIPE attaches no check or limit to it (REQ-014). |
| operating condition | | A temperature, a pressure and contents (REQ-012). |
| hydrostatic test case | test | REQ-012, REQ-016. |
| solve outcome | | Solved; solved, with a named warning; or not solved, with the reason and where (REQ-031). |
| model state | state | The model as it was at a moment: when it was solved (REQ-032), when an export was made from it (REQ-064), or when it was saved (REQ-035). Not only a saved one. |
| result | | Belongs to the model as it was when solved (REQ-032). |
| stress parts | stresses | The separate stress numbers REQ-044 lists. SWBPIPE forms no equivalent stress. |
| nominal section, reduced section | | The section as entered, and as reduced by the corrosion allowance and mill tolerance (REQ-044). |
| model axes, member or support axes | | The two sets of axes forces, moments and support loads can be read in (REQ-046). |
| rule pack | the engineer's own rules | Named limits, the data they need, and expressions that test results. A file the person controls (REQ-050). |
| rule outcome | within, exceeding | Never "pass", "fail" or compliance (REQ-052). |
| library | | The person's own files of materials, pipe sections, components and hanger hardware (REQ-009). |
| project | project file | A file the person saves where they choose, holding the model, its history, recorded solves with results, export records and imported results (REQ-080). |
| MBF | CAEPIPE model batch file | CAEPIPE's model file, as of CAEPIPE 15.10 (REQ-060, REQ-064). |
| CAEPIPE results file | printed results, CSV | The results file CAEPIPE prints for a model (REQ-063). |
| PCF | | The piping component file that plant design software writes; its format belongs to its publisher (REQ-066). |
| kept attribute | | Whatever a PCF file says of a line, a component or a support beyond what is brought in as the layout and the four values: kept as the file wrote it, unchangeable and not interpreted (REQ-066). This document's term, not the PRD's. |
| small-bore filter | | The person's choice at import to leave out every component all of whose ends are below a nominal size they give, with its supports (REQ-066). This document's term, not the PRD's. |
| report | | A PDF of what the person chooses: input with sources, cases and combinations, results, hanger schedule, warnings, rule outcomes (REQ-082). |
| the assistant | agent | Works the model by the same changes the person makes, under the person's eye (PRD 1, PRD 3 E, PRD 4.8). |
| harness | | The program the assistant runs in. The Chirality Engine offers three: Codex, Claude Code and Antigravity (REQ-078). |
| model provider, key | provider | The service the assistant's model runs on, and the person's credential for it, held in the operating system's keychain (REQ-073). |
| the Chirality Engine | the Engine | Another project. It supplies the harnesses, their installation and launch, and the way SWBPIPE's tools reach them (CON-06). |
| the earlier version | | The code and documents at `a47e75ffc9` (PRD, "The earlier version"). |
| exact pressure route | | The way the earlier version solved a model that declared how its pressure was to be treated. It also solved cases with no pressure. It is the only route kept (CON-01). |
| pressure-free route | | The earlier version's other route, which took only models with no pressure at all. Not kept (CON-01). |
| recorded results | | What the earlier version gives at `a47e75ffc9`, in its default (sparse) mode, for the models CON-02 carries over (CON-01). |
| reference packages, benchmark models | expected values | Expected values produced without product code, and the models they belong to (CON-02). A solved result is held to its expected values by the rule CON-02 states, in full: for solved results it takes the place of any tolerance a reference states and of any criterion resting on machinery CON-03 excludes, and it keeps what CON-02 keeps (the criterion a reference states for where along a member a stress is greatest; the criterion of a quantity formed without a solve, or of forming a combination from given results; and the exception for a reference that, as carried, asserts no accuracy). Wherever this decomposition says a piece or a model is held to its expected values, that rule is meant. |
| least machine | | A MacBook Air with an Apple M3 and 16 GB (REQ-033). The machine SWBPIPE is aimed at has 32 GB. |
| first release | | The release for the owner's own use (PRD 9). Several exclusions apply only to it (PRD 5). |
| item, objective | scope item | An item is one line of `ScopeLedger.csv` (`SOW-nnn`). An objective is one of the success conditions of section 4 (`OBJ-nnn`). |
| area of work | Package (`PKG-nn`) | A kind of work an engineer would recognise; every item has one (section 9). |
| piece of work | Deliverable (`DEL-nn-nn`) | The smallest unit of work: one agent can do it, and its check shows it done (section 10). |
| part of the product | Module (`MOD-nn`) | A part that hides one decision, or carries calls across a process or trust boundary (section 13). Not a unit of work. |
| published entry | Interface (`IF-nn`) | What a part publishes that others rely on (section 14). |
| extension point | | A published entry through which other work adds to a part in files of its own (IF-05, IF-08, IF-28, IF-29). |
| steward | | The area of work that answers for what a part promises. |
| contended | | A part that more than one piece of work changes; each has a treatment (section 15). |
| departure | | An interim dependency or placement of code, recorded with the piece of work that removes it (D-1 to D-11). |
| capability list | | The one list of everything SWBPIPE can do, from which the window's commands and the assistant's tools are served (IF-29). |
| translator | | The program that turns each captured request (a request the earlier version solves for a carried package, committed or built by its tests) into a model in the rebuilt format (DEL-02-01). |

## 4. Objectives

Each objective is a success condition the PRD states, and each can be
checked. The items that bear on each objective are listed. Because REQ-070
lets the assistant do whatever the person can, every activity objective is
met only when it holds whether the person or the assistant does the work,
except for the acts on files REQ-076 keeps with the person (opening,
importing, saving, exporting, printing, deleting): there the assistant
prepares what the file will hold, is refused the act itself, and the person
makes the file.

| Objective | What must be true | Source | Items | Pieces of work |
| --- | --- | --- | --- | --- |
| OBJ-001 | Activity A works from start to finish in the real window: enter the line, audit it, set up the cases, solve and read, change and solve again, size the hangers, hand off the support loads. The person can do each step, and so can the assistant. | PRD 3 A; REQ-070; PRD 7 | 109 items, mostly in 4.1 to 4.5. Listed in `ScopeLedger.csv`. | DEL-01-04, DEL-03-01, DEL-03-02, DEL-03-03, DEL-03-04, DEL-03-05, DEL-03-06, DEL-03-07, DEL-03-08, DEL-03-09, DEL-03-10, DEL-03-11, DEL-03-13, DEL-03-14, DEL-03-15, DEL-04-01, DEL-04-02, DEL-04-03, DEL-05-01, DEL-05-02, DEL-05-03, DEL-05-04, DEL-05-05, DEL-06-01, DEL-06-02, DEL-06-03, DEL-06-04, DEL-07-01, DEL-07-02, DEL-08-01, DEL-10-01, DEL-10-02, DEL-10-03, DEL-10-04, DEL-10-05, DEL-10-06, DEL-10-08, DEL-10-10, DEL-11-01, DEL-12-05 |
| OBJ-002 | Activity B works from start to finish: the person, or the assistant, writes a rule pack, SWBPIPE evaluates it, and it shows where each result is within the person's limit and where it exceeds it. | PRD 3 B; REQ-070 | SOW-116 to SOW-121, SOW-123, SOW-143, SOW-215, SOW-226 | DEL-01-04, DEL-05-02, DEL-06-03, DEL-08-01, DEL-08-02, DEL-11-01, DEL-12-05 |
| OBJ-003 | Activity C works from start to finish: export to CAEPIPE 15.10's file format, solve there, bring CAEPIPE's results back, and see the two sets side by side with their difference. | PRD 3 C; REQ-070; PRD 7 | SOW-023, SOW-126 to SOW-129, SOW-132, SOW-133, SOW-135 to SOW-138, SOW-143, SOW-215 to SOW-217, SOW-219 | DEL-01-04, DEL-05-01, DEL-05-02, DEL-09-01, DEL-09-02, DEL-09-03, DEL-11-01, DEL-12-05 |
| OBJ-004 | Activity D works from start to finish: import a CAEPIPE model, or the layout of a line from a PCF file, and keep working on it. | PRD 3 D; REQ-070; PRD 7 | SOW-130, SOW-131, SOW-135, SOW-140, SOW-141, SOW-143, SOW-215, SOW-216, SOW-218, SOW-142, SOW-227, SOW-228, SOW-229, SOW-230, SOW-231, SOW-232, SOW-233, SOW-234, SOW-235, SOW-236, SOW-237 | DEL-01-04, DEL-03-14, DEL-05-01, DEL-05-02, DEL-05-03, DEL-05-04, DEL-05-05, DEL-09-01, DEL-09-02, DEL-09-04, DEL-10-04, DEL-11-01, DEL-12-05 |
| OBJ-005 | Activity E works from start to finish, on each of the three harnesses: the assistant does any part of the work by the same changes, and the person sees each change as it is made, can stop it, and can undo one change or everything done for one request. Files stay with the person. | PRD 3 E; REQ-070 to REQ-078; CON-06 | SOW-022, SOW-143 to SOW-149, SOW-153 to SOW-162, SOW-215 | DEL-01-04, DEL-05-01, DEL-05-02, DEL-05-03, DEL-06-02, DEL-07-01, DEL-08-01, DEL-10-08, DEL-11-01, DEL-11-02, DEL-11-03, DEL-11-04, DEL-12-05 |
| OBJ-006 | The report: the person produces a PDF they can issue, stating the model, the cases, the results, the hanger schedule, the warnings and the rule outcomes, tied to one exact solve. | PRD 3; REQ-082 | SOW-012, SOW-087, SOW-103, SOW-111, SOW-143, SOW-168, SOW-169, SOW-215 | DEL-01-04, DEL-03-10, DEL-05-01, DEL-05-02, DEL-06-01, DEL-07-02, DEL-07-03, DEL-10-08, DEL-11-01, DEL-12-05 |
| OBJ-007 | Solver results agree with the independent expected values of the reference packages and benchmark models that carry over, and anyone can read how a number was computed. | CON-02; CON-03; PRD 7; PRD 9 | SOW-192 to SOW-194, SOW-225, SOW-238, SOW-239 | DEL-02-01, DEL-02-02, DEL-02-03, DEL-02-04, DEL-12-03 |
| OBJ-008 | The kept solver's results agree with its recorded results under CON-01's test: after the rebuild, after the certifying machinery is taken out, and after every change to it. | CON-01; CON-03 | SOW-188, SOW-189, SOW-196, SOW-240 | DEL-02-01, DEL-03-01, DEL-03-02, DEL-03-12, DEL-03-13, DEL-03-14, DEL-03-15 |
| OBJ-009 | REQ-033's limits on time, memory and responsiveness are met on the least machine, measured on the committed 1,000-node model as section 7 says. | REQ-033; PRD 7 | SOW-095 to SOW-100 | DEL-02-05, DEL-07-01, DEL-10-07, DEL-12-05 |
| OBJ-010 | The product is fit to use. Two fresh reviewer agents score every interface criterion at 4 or more, against criteria fixed beforehand. Then the owner works a real system through activities A to E and the report and says yes. | PRD 7 | SOW-220 to SOW-222 | DEL-12-04 |
| OBJ-011 | The engineer stays responsible and informed. No value, case, factor or support behaviour is supplied silently. Nothing is taken from a published standard. A value the assistant entered stays marked. A rule outcome is the person's. Nothing claims code compliance. | PRD 1; PRD 2; REQ-002; REQ-003; REQ-015; REQ-052; REQ-053; REQ-082 | SOW-002, SOW-011, SOW-013 to SOW-015, SOW-025, SOW-054, SOW-063, SOW-064, SOW-084, SOW-123, SOW-124, SOW-125, SOW-128, SOW-131, SOW-141, SOW-147, SOW-169, SOW-226, SOW-227, SOW-228, SOW-231, SOW-232, SOW-233, SOW-236 | DEL-01-05, DEL-03-10, DEL-03-14, DEL-04-03, DEL-05-01, DEL-05-02, DEL-05-05, DEL-06-03, DEL-07-03, DEL-08-01, DEL-08-02, DEL-09-01, DEL-09-02, DEL-09-04, DEL-10-02, DEL-10-05, DEL-10-08, DEL-11-04, DEL-12-02 |
| OBJ-012 | The person's data stays theirs. Nothing leaves the machine except to the model provider the person chose. There is no telemetry. The assistant reaches only what the person has open, never holds the key, and makes no file. | REQ-065; REQ-073; REQ-074; REQ-076; REQ-080; CON-06 | SOW-138, SOW-150 to SOW-152, SOW-154, SOW-161, SOW-164, SOW-165 | DEL-06-01, DEL-07-01, DEL-09-03, DEL-11-01, DEL-11-02, DEL-11-04 |
| OBJ-013 | Every change passes a check that runs the tests it bears on before it merges, and generated files are checked against their generators. | CON-04 | SOW-197, SOW-198 | DEL-01-02, DEL-01-03, DEL-01-04, DEL-01-07, DEL-01-08, DEL-01-09, DEL-01-10 |
| OBJ-014 | The first release is a signed and notarized macOS application for macOS 15 or later on Apple silicon, with a user guide and notes on its theory, built so that Windows is not made harder. | PRD 9; CON-08 | SOW-204, SOW-206, SOW-223 to SOW-225 | DEL-01-01, DEL-12-01, DEL-12-02, DEL-12-03 |
| OBJ-015 | No protected standards content, no private data and no credentials are in the repository. Nothing that evaluates CAEPIPE is committed. No public text says how CAEPIPE performs or how closely the two programs agree. | CON-05; REQ-062; PRD 7 | SOW-139, SOW-199, SOW-200, SOW-237, SOW-241 | DEL-01-05, DEL-09-04 |
| OBJ-016 | Each thing the earlier version refused and the PRD asks for is shown actually happening in the rebuilt product. Refusals confirmed in the earlier version's code so far: supports along an inclined direction, snubbers in a static solve, sizing a hanger without a library, and the assistant acting without each change being approved. Section 11 lists the rest. | CON-09 | SOW-080, SOW-082, SOW-085, SOW-144, SOW-207, SOW-211 | DEL-03-01, DEL-03-02, DEL-03-04, DEL-03-05, DEL-03-10, DEL-03-15, DEL-05-02, DEL-11-01 |
| OBJ-017 | What works in the earlier version is adapted, not started over. Each part the owner's accepted CON-10 account carries is moved with its history and serves its requirement. Nothing CON-10 excludes comes back. | CON-07; CON-10; CON-01 | SOW-188, SOW-201 to SOW-203, SOW-208 to SOW-211 | DEL-01-01, DEL-01-06, DEL-03-01, DEL-03-02, DEL-03-15, DEL-05-02, DEL-07-01, DEL-10-01, DEL-10-06, DEL-10-08, DEL-10-09 |

Every `IN` item has at least one objective, and every objective has items.
The last column lists the pieces of work that support each objective (from
`Deliverables.csv`); section 16 names the check and who carries it.

## 5. What the PRD says about how the product is built

These are signals for the second checkpoint, which proposes how the product
is divided. Nothing here is a design. Where CON-01, CON-02 or CON-10 names
something the earlier version built, the table says where it is at
`a47e75ffc9`, and goes no further. `main` does not differ from
`a47e75ffc9` in any of the paths named, except four files of the real-window
harness in `apps/desktop/native-smoke/` (P-56), three changed and one added
since.

### What the PRD says

| | Signal | What the PRD says | Source |
| --- | --- | --- | --- |
| S-01 | Where it runs | A desktop application on macOS 15 or later, Apple silicon. Windows follows the first release and must not be made harder. The window stays responsive during a solve. Memory counts "SWBPIPE and every process it starts", so more than one process is allowed and none is required. **The PRD names no programming language, framework or process layout.** The second checkpoint proposes them. | PRD 1; CON-08; REQ-033; PRD 7 |
| S-02 | What may reach what | The assistant reaches only what the person has open: model, results, opened rule packs and libraries. It has no shell, no file access of its own and no network but its provider. Files are the person's acts. The machine: nothing leaves except to the chosen provider, and there is no telemetry. The key is held by the keychain, never by the assistant. SWBPIPE sets the limits on what a harness can reach. Rule evaluation reads only results and the data the pack names, and changes nothing. Files from outside (MBF, CAEPIPE results, PCF, libraries, rule packs): what cannot be read is listed by name. The PRD says nothing about malformed or hostile files. | REQ-050; REQ-061; REQ-063; REQ-066; REQ-073 to REQ-076; REQ-080; CON-06 |
| S-03 | Files and formats it reads or writes | Project file (with stable identities, history of states and recorded solves; what else it holds was OQ-5, settled in REQ-080 since). Library files. Rule pack files. CAEPIPE 15.10 MBF out and in. CAEPIPE results CSV in. PCF in. Results tables out as CSV. Hanger schedule as a table. Report as PDF. Crash-recovery data and backups. The tools SWBPIPE gives the assistant through the Engine. Not required: files of the earlier version. The PRD says nothing about how SWBPIPE's own formats are versioned. | REQ-008; REQ-009; REQ-022; REQ-035; REQ-043; REQ-050; REQ-060 to REQ-066; REQ-080 to REQ-082; CON-06; PRD 5 |
| S-04 | Rules on which part depends on which | The harnesses come from the Engine. SWBPIPE supplies the tools, the reach, the key keeping, the connection to the provider and the limits on a harness (CON-06). The solver is kept (CON-01). One repository: kept code is moved into the new structure with its history and changed only there, and what is left is removed when nothing new depends on it (CON-07). What works is adapted, area by area, under an account the owner accepts (CON-10). One selection is shared by every view (REQ-006, CON-10). The PRD states no other rule. | CON-01; CON-06; CON-07; CON-10; REQ-006 |
| S-05 | Parts another project owns | **The Chirality Engine** supplies the harnesses, their installation and launch, and the way SWBPIPE's tools reach them. Pull request 723 rests on the Engine's accepted PRD and on probes of three unmodified harnesses (Codex 0.174.0, Claude Code 2.1.337, Antigravity 1.5.22), which are not of the Engine's v0.5.0, then being built. What those probes did not show is F-06. **CAEPIPE 15.10's** file formats belong to its vendor. **PCF's** format belongs to its publisher; the reader is written from its facts, each cited (REQ-066). **The keychain** belongs to the operating system. **The model providers** are the person's choice. | CON-06; REQ-064; REQ-066; REQ-073; REQ-078; pull request 723 |

### Where the earlier version's parts are

CON-10 asks, area by area, for each working part of the earlier version,
its location and the requirement it serves. For each part, section 11
and `EarlierVersionAccount.csv` add whether it is moved, adapted or written again, or left. The
table below gives the part and its location at `a47e75ffc9`, and goes no
further. Locations were found by searching the code and confirmed by
reading each crate's or folder's description. The one exception is wind
load generation, which was found by search only.

| | Part | Location at `a47e75ffc9` | PRD |
| --- | --- | --- | --- |
| | **Mechanics and the solver** | | |
| P-01 | Frame element kernel (straight Euler-Bernoulli and Timoshenko elements, transforms, connector and tie rod, skewed restraint basis) | `core/solver/frame_kernel/` | REQ-001, REQ-020, CON-01 |
| P-02 | Straight pipe element; curved bend element | `core/solver/straight_pipe/`, `core/solver/curved_bend/` | REQ-001, REQ-002, CON-01 |
| P-03 | Sparse direct solver | `core/solver/sparse_direct/` | REQ-030, REQ-033, REQ-034, CON-01 |
| P-04 | Linear supports; nonlinear support behaviour (one-way, gap, lift-off, friction); nonlinear solve loop | `core/solver/linear_supports/`, `core/solver/nonlinear_supports/`, `core/solver/nonlinear_integration/` | REQ-020, REQ-023, REQ-030, CON-01 |
| P-05 | Solver diagnostics; correctly rounded norms | `core/solver/diagnostics/`, `core/numerics/correct_norm/` | REQ-031, REQ-034, CON-01 |
| P-06 | Mechanics adapter: from model to elements, the loop over cases, recovery, publication | `core/product_physics/` (mostly `src/lib.rs`) | CON-01, REQ-030, REQ-040, REQ-044 |
| P-07 | The exact pressure route: pressure regions, thrust, end caps, elongation, bend, reducer and expansion-joint terms | `core/product_physics/src/` `pressure_runtime.rs`, `pressure_exact.rs` and `pressure_exact/`, `bend_pressure.rs`, `exact_admission.rs`, `pressure_material.rs`, `annulus_geometry.rs` | CON-01, REQ-010, REQ-044 |
| P-08 | Components (rigid-family stiffness, expansion joints) | `core/product_physics/src/rigid_component.rs`, `joint.rs` | REQ-001 |
| P-09 | Temperatures and properties with temperature; operating conditions; hydrostatic test case | `core/product_physics/src/` `case_state/`, `operating_conditions.rs` and `operating_conditions/`, `hydrostatic.rs` | REQ-010, REQ-012, REQ-016 |
| P-10 | Self-weight; static seismic; wind (by search only) | `core/product_physics/src/self_weight.rs`, `seismic_component.rs`, `seismic_warning.rs`; wind in `src/lib.rs` | REQ-010, REQ-094 |
| P-11 | Inclined linear restraints; variable spring preload; nonlinear support state check | `core/product_physics/src/skew.rs`, `spring_preload.rs`, `support_law_gate.rs` | REQ-020, REQ-023 |
| P-12 | Model checks before a solve, and topology | `core/product_physics/src/validation.rs`, `validation/`, `topology.rs` | REQ-003, REQ-004, REQ-093 |
| P-13 | Combinations on the exact route | `core/product_physics/src/exact_combinations.rs`, `combination_plan.rs` | REQ-011, REQ-018, REQ-030 |
| P-14 | Load records; point and distributed loads; combination arithmetic (algebraic, absolute, square root of the sum of squares, envelope) | `core/loads/primitive_loads/`, `core/loads/user_loads/`, `core/loads/load_case_algebra/` | REQ-010, REQ-011, REQ-013, REQ-018 |
| P-15 | Stress recovery | `core/loads/stress_recovery/`; section quantities in `core/product_physics/src/u4b_rows.rs` | REQ-044 |
| P-16 | Units | `core/units/` | REQ-005 |
| P-17 | Pipe section property calculator | `core/section_properties/` | REQ-002 |
| P-18 | Hanger sizing | `core/analysis/hanger_sizing/` | REQ-022 |
| P-19 | Command-line runner; solver performance harness and 1,000-node rack generator; release timing | `core/runner/headless/`, `core/solver/performance_harness/`, `core/solver/release_timing/` | CON-02, REQ-033 |
| P-20 | Modal and response-spectrum analysis | `core/solver/modal_eigen/`, `core/analysis/response_spectrum/`, `core/product_physics/src/modal/`, `modal.rs`, `spectra.rs`, `core/reporting/modal_result/` | PRD 5 (later) |
| | **The model, editing and storage** | | |
| P-21 | Model document and record schemas; reading rules for a model file | `schemas/`; `core/product_physics/src/model_fields.rs`, `model_format.rs`, `document_members.rs`, `model_settings.rs` | REQ-001, REQ-005, REQ-008 |
| P-22 | The operations that change a model (field edits, geometry, bends, supports, pressure, conditions, applying a library, a batch applied whole, model checks) | `core/model_operations/operation_applier/` | REQ-006, REQ-007, REQ-071, REQ-092, REQ-093 |
| P-23 | Operation helpers (diff preview, audit trail, the assistant's stated reason) | `core/model_operations/validation_preview/`, `audit_trail/`, `agent_rationale/` | REQ-071 |
| P-24 | Canonical JSON and hashing | `core/serialization/canonical_json/` | REQ-008, REQ-035 |
| P-25 | Desktop operation services; undo and redo | `apps/desktop/src/services/operationService.ts`, `operationBatchService.ts`, `operationAuthorship.ts`; `apps/desktop/src/features/workspace/operationsSessionState.ts`, `workspaceSession.ts` | REQ-007, REQ-071 |
| P-26 | Store of model states and recorded solves | `apps/desktop/src-tauri/src/model_states.rs`, `analysis_runs.rs`, `native_persistence.rs`, `stored_*.rs`, and tables in `src/lib.rs`; `core/project_persistence/`, `core/analysis_runs/` | REQ-035, REQ-080 |
| P-27 | Opening and saving a model file | `apps/desktop/src-tauri/src/model_document_*.rs`; `apps/desktop/src/features/model-file/` | REQ-080 |
| P-28 | Autosave, crash recovery, backup, close guard | `apps/desktop/src-tauri/src/autosave.rs`, `autosave_commands.rs`, `backup.rs`, `close_guard.rs`; `apps/desktop/src/features/autosave/` | REQ-081 |
| P-29 | History of model states; comparison of two states | `apps/desktop/src/features/history/`, `apps/desktop/src/features/comparison/`, `core/comparison/model_state/` | REQ-035; PRD 5 (comparison later) |
| P-30 | Physical-to-analytical transform; constraint records (clearance, slope, routing) | `core/model_transform/`, `core/constraints/` | none found; PRD 5 |
| | **Rules and libraries** | | |
| P-31 | Rule expression evaluator; completeness checker; rule pack document and lifecycle; rule check runner | `core/rules/` (`expression_evaluator/`, `completeness_checker/`, `rule_pack_document/`, `rule_pack_lifecycle/`, `rule_check_runner/`); `schemas/rule_pack.schema.yaml`; `apps/desktop/src-tauri/src/rule_solver_selection.rs` | REQ-050, REQ-051, REQ-052 |
| P-32 | Rule pack editor and run panels | `apps/desktop/src/features/rule-packs/`, `features/rule-check/`; `services/rulePackService.ts`, `ruleCheckService.ts` | REQ-050, REQ-052 |
| P-33 | Invented example rule pack and expression cases | `examples/rule_packs/`, `fixtures/rule_expressions/` | REQ-053 |
| P-34 | Libraries: import check, store and applying to a model; hanger hardware selection | `core/library_import/`; `core/model_operations/operation_applier/src/library_apply.rs`; `apps/desktop/src/features/library/`, `features/hanger-selection/`; `schemas/hanger.schema.yaml` | REQ-009, REQ-022 |
| | **Results and reports** | | |
| P-35 | Result records and their export; streamed result document | `core/reporting/result_export/`, `core/reporting/result_document_stream/` | REQ-040, REQ-042, REQ-043, REQ-033 |
| P-36 | Native holding and paging of results; CSV stream | `apps/desktop/src-tauri/src/result_summary.rs`, `result_detail.rs`, `result_planes.rs`, `native_verdict.rs`, `native_csv_stream.rs`, `native_result_download.rs` | REQ-033, REQ-040, REQ-043 |
| P-37 | Results panels and tables (largest values, key results, support loads, displacement extremes, weight summary); CSV export | `apps/desktop/src/features/results/`, `features/result-export/`; `services/nativeResult.ts`, `resultDetail.ts`, `resultSummary.ts` | REQ-040 to REQ-045, REQ-094 |
| P-38 | Report content and assembly; HTML rendering and print; PDF writer; model and solve hashes | `core/reporting/report_generator/`, `report_sections/`, `report_package/`, `report_renderer/`, `pdf_emitter/`, `audit_manifest/`; `apps/desktop/src/features/report/`; `apps/desktop/src-tauri/src/report_render_exact*`, `rendered_report_print.rs`, `report_view.rs` | REQ-082 |
| P-39 | Protected-content linter; export controls and privacy guards | `core/reporting/protected_content_linter/`; `core/security/`; `apps/desktop/src/features/redaction-controls/` | REQ-053, REQ-065, REQ-080, CON-05 |
| P-40 | Comparison of two solves | `core/comparison/analysis_run/`; `apps/desktop/src/features/comparison/` | REQ-035, REQ-063 |
| | **Exchange with CAEPIPE, and PCF** | | |
| P-41 | MBF reader and writer | `core/handoff/caepipe_mbf_engine/` (Rust); `core/handoff/caepipe_mbf/` (Python) | REQ-060, REQ-061, REQ-064 |
| P-42 | Desktop MBF export and import | `apps/desktop/src-tauri/src/mbf_export.rs`, `mbf_import.rs`, `mbf_worker.rs`; `apps/desktop/src/features/caepipe-mbf/`, `services/mbfEngine.ts` | REQ-060, REQ-061, REQ-064 |
| P-43 | Reader of CAEPIPE's printed results (Python only); desktop results panel | `core/handoff/caepipe_external/print_csv.py`; `apps/desktop/src/features/caepipe-external/` | REQ-063 |
| P-44 | Exchange schemas and invented fixtures | `schemas/caepipe_mbf_export.schema.json`, `caepipe_external_run.schema.json`; `fixtures/caepipe_mbf/`, `fixtures/caepipe_external/` | REQ-060, REQ-063 |
| P-45 | PCF export (no PCF reader exists) | `core/handoff/pcf_export/`, `apps/desktop/src/features/pcf-export/` | REQ-066; PRD 5 (export later) |
| P-46 | Other exchange packages (native JSON, stress-neutral, review geometry, adapter kit, exporter, external prover, target mapping, adapter framework) | `core/handoff/` (`native_json/`, `stress_neutral/`, `review_geometry/`, `export_adapter_sdk/`, `exporter/`, `external_prover/`, `target_mapping/`), `core/adapters/` | PRD 5 |
| | **The desktop** | | |
| P-47 | Native side: commands, solve worker, job registry, memory limits, packaging | `apps/desktop/src-tauri/` (`src/lib.rs`, `solve_worker.rs`, `solve_jobs.rs`, `memory_pool.rs`, `host_memory.rs`, `command_ingress.rs`, `command_webview.rs`, `tauri.conf.json`) | REQ-031, REQ-033, CON-08, PRD 9 |
| P-48 | 3D view, with result overlays | `apps/desktop/src/features/viewport/` | REQ-006, REQ-033, REQ-041 |
| P-49 | Engineering table | `apps/desktop/src/features/workspace/table/` | REQ-033, REQ-040, REQ-095 |
| P-50 | Layout table (called the run sheet) | `apps/desktop/src/features/model-tree/runSheet/` | REQ-006, REQ-090 |
| P-51 | Model tree and property inspector | `apps/desktop/src/features/model-tree/` | REQ-003, REQ-095 |
| P-52 | The selection shared by every view | `apps/desktop/src/features/workspace/selectionState.ts`, `selectionSessionState.ts`; `apps/desktop/src/features/viewport/viewportSelection.ts`, `selectionPresentationBinding.ts` | REQ-006, REQ-041 |
| P-53 | Shell: workspace session, toolbar, stage rail, status bar, menus, styles | `apps/desktop/src/App.tsx`, `apps/desktop/src/features/workspace/` (`workspaceSession.ts`, `shell/`, `contextMenu/`), `styles.css`, `tokens.css`, `design/` | PRD 3 |
| P-54 | Model entry forms (loads and combinations, supports, geometry and bulk change, bends, components, pressure, conditions, material temperature, self-weight, wind, units, settings) | `apps/desktop/src/features/` (`load-cases/`, `support-configuration/`, `boundary-authoring/`, `geometry-tools/`, `bulk-change/`, `bend-authoring/`, `component-creation/`, `pressure-authoring/`, `condition-sets/`, `material-temperature/`, `self-weight-authoring/`, `wind-exposure/`, `project-units/`, `display-units/`, `model-settings/`, `model-data/`) | REQ-001, REQ-005, REQ-010 to REQ-016, REQ-092 |
| P-55 | Model checks and missing-data panels; solve panels; hanger sizing panels; project page | `apps/desktop/src/features/` (`diagnostics/`, `missing-data/`, `solve/`, `hanger-sizing/`, `project-storage/`); `apps/desktop/src-tauri/src/hanger_sizing_job.rs` | REQ-004, REQ-022, REQ-031, REQ-033, REQ-080, REQ-093 |
| P-56 | Real-window test harness and walkthrough | `apps/desktop/native-smoke/`, `apps/desktop/walkthrough/`, `apps/desktop/e2e/` | PRD 7, REQ-033 |
| P-57 | Panels for things the PRD does not ask for (build readiness, validation evidence, export review, run audit, threat model, telemetry, report lint, adapters, prover, handoff, local FEA, review geometry and others) | `apps/desktop/src/features/` (one folder each) | none |
| | **SWBPIPE's side of the assistant** | | |
| P-58 | The assistant's tools: catalogue and dispatch | `apps/desktop/src-tauri/resources/agent-capability-catalog.json`; `apps/desktop/src-tauri/src/embedded_agent/` (`catalog.rs`, `dispatcher.rs`, `live_host.rs`, `protocol.rs`, `numeric.rs`, `webview_bridge.rs`); `apps/desktop/src/services/embeddedAgentSession.ts`, `embeddedAgentBridge.ts` | REQ-070, REQ-074, CON-06 |
| P-59 | Keeping the key; provider settings; connection to the provider | `apps/desktop/src-tauri/src/embedded_agent/` (`keychain_native.rs`, `provider_store.rs`, `http_relay.rs` and `http_relay/`, `loopback.rs`, `relay_policy.rs`) | REQ-073, REQ-074, CON-06 |
| P-60 | Limits on a harness (sandbox, process scope) | `apps/desktop/src-tauri/src/embedded_agent/` (`sandbox.rs`, `macos.rs`, `process_scope.rs`) | REQ-074, CON-06 |
| P-61 | Harness launch and session (Codex only; the Engine pinned in `apps/desktop/src-tauri/Cargo.toml`) | `apps/desktop/src-tauri/src/embedded_agent/` (`installation.rs`, `supplier.rs`, `live_runtime.rs`, `session_driver.rs` and `session_driver/`, `stdio_pump.rs`, `framing.rs`) | REQ-078, CON-06 |
| P-62 | Conversation panel | `apps/desktop/src/features/embedded-agent/`, `apps/desktop/src/features/workspace/shell/AgentStrip.tsx` | REQ-071, REQ-072, REQ-075, REQ-078 |
| P-63 | Queue in which a person reviewed and applied proposed changes (X-09 in `EarlierVersionAccount.csv`, where P-63 is the assistant's probes) | `apps/desktop/src/features/toolkit/BatchReviewPanel.tsx`, `features/operations/`, `features/agent-proposals/`, `features/offline-proposal-intake/` | CON-10 (not carried) |
| | **Evidence** | | |
| P-64 | Reference packages (72) | `validation/references/` | CON-02 |
| P-65 | Benchmark crates; hand calculations; calculation witnesses | `validation/benchmarks/`, `validation/hand_calcs/`, `validation/witness/` | CON-02 |
| P-66 | The 27-node reference system | `fixtures/reference_system/` | CON-02, PRD 7 |
| P-67 | Mechanics tests against references | `core/product_physics/tests/` | CON-01, CON-02 |
| P-68 | Invented example models | `examples/models/invented/` | REQ-002 |
| P-69 | Results recorded at other revisions (not at `a47e75ffc9`) | `fixtures/results/recorded_pre_*/`, `fixtures/persistence/recorded_pre_*/` | CON-01 (F-04) |

**Where a kept part shares a location with something not carried.**
The second checkpoint has to separate these:

- `core/product_physics/src/lib.rs` holds both solve routes, which branch
  on `pressure_runtime::is_exact`. It also holds hooks of the certifying
  machinery and the modal work.
- Beside it in `core/product_physics/src/` are modules that serve only one
  of the things not carried:
  - the pressure-free route: `preview_physics.rs`, `pf_timoshenko.rs`,
    `imposed_motion.rs`, `operating_conditions/resolution.rs`,
    `difference_basis.rs`, `held_status.rs`;
  - the certifying machinery: `certified_loads.rs`,
    `certified_publication.rs`, `combination_certificate.rs`,
    `source_recovery*`, `source_receipt*`, `formation_guard.rs`,
    `membrane_publication_range.rs`;
  - dynamics: `modal/`, `modal.rs`, `spectra.rs`.
- `core/solver/frame_kernel/src/structural/` holds certifying checks beside
  the element formulas. So do `core/solver/nonlinear_integration/src/confirmation.rs`
  and `core/reporting/report_standing/` and `numerical_vocabulary/`. CON-03
  notes that some of this machinery supplies values the earlier version gave.
- `core/analysis/hanger_sizing/src/derived.rs` sends its solves down either
  route.
- The copy made for a browser: `core/model_operations/operation_applier/`,
  `core/handoff/caepipe_mbf_engine/` (with `caepipe_mbf_wasm/`) and
  `core/loads/self_weight_wasm/` are each built both natively and for
  WebAssembly. The desktop window loads the WebAssembly operation engine
  (`apps/desktop/src/services/wasmEngine/`).
- The approval queue (P-63) and `services/operationBatchService.ts` carry
  the person's own batches as well as the assistant's proposals. The layout
  table sends its rows through that queue.
- `schemas/model.schema.yaml` holds the exact route's pressure contract
  beside a pressure-free-only option and the dynamics spectra.
- Release machinery sits among the native modules:
  `apps/desktop/src-tauri/src/solve_attestation.rs`,
  `user_release_admission.rs`, `user_release_reach_scan.rs`.
- `validation/references/` holds packages that, by their own descriptions,
  serve certifying machinery (`combination_certificate`,
  `inverse_norm_certificate`, `inverse_norm_witness`, `m3_judge`,
  `o4_retained_source`, `kd5_member_bound`, `pf_timoshenko_m3t`), the
  pressure-free route (`pf_timoshenko`, `op1b_difference_basis`) or
  dynamics (`f1_modal`, `f2_spectrum`, `modal_timoshenko_mass`).
- A value supplied silently: the load form in
  `apps/desktop/src/features/load-cases/LoadCaseManagerPanel.tsx` prefills
  a magnitude of 250.

**Parts the PRD asks for that the earlier version does not have.** There
is no PCF reader and no harness other than Codex. The reader of CAEPIPE's
printed results is not reached from the desktop.

## 6. Points for the owner

Most of the points raised at the withdrawn first candidate are now
answered in the PRD's own text. Each point here is one where a builder would
still have to guess. **Owner** marks a point only the owner can decide.
**Work** marks one the decomposition or setup settles, listed so that the
owner can see it.

| | Kind | Where | What is open | Recommendation |
| --- | --- | --- | --- | --- |
| F-01 | Settled | REQ-016 | Friction per case. | **The owner, 2026-12-09:** one choice per case covers every friction support, and the person can change it for a single support in that case. The setting and any change are shown, never applied silently. Written into SOW-066 (DL-10). |
| F-02 | Settled | REQ-014 | Categories. | **The owner, 2026-12-09:** the five are offered and the engineer can type any other name. A rule pack chooses by whatever name was used. SWBPIPE attaches no check or limit to any category. Written into SOW-061 (DL-11). |
| F-03 | Settled | PRD 3 A, step 4 | Reading the largest values first. | **The owner, 2026-12-09:** "Sorting is enough." There is no summary of largest values. SOW-003 is met by sorting any table of results, largest first, under REQ-040 (DL-12). No item is added. |
| F-04 | Placed | CON-01; CON-03 | CON-01's recorded results are not in the repository. | DEL-02-01 records them first, ahead of any change to the solver. See also OI-04 (section 19). |
| F-05 | Placed | PRD 7; SOW-099 | The 1,000-node rack is not committed. | DEL-02-05 commits it in the rebuilt format, with its property check. |
| F-06 | Placed | REQ-073; REQ-074; REQ-078; CON-06 | What nobody has shown for the three harnesses. | Listed in section 18 (UB-01 to UB-10); supplier availability settled separately (DL-59). |
| F-07 | Owner (OQ-6) | REQ-066; OQ-6 | The PRD's own open question on PCF import. | Settled: REQ-066, as rewritten by pull request 737; DEL-09-04 follows it (DL-48). |
| F-08 | Owner | CON-05; CON-07 | At `a47e75ffc9` the repository holds material that, by its own descriptions, compares SWBPIPE with CAEPIPE or prepares that comparison: `validation/caepipe_benchmark/`, `validation/caepipe_correlation/`, `validation/caepipe_sitting_pack/`, `validation/caepipe_sitting_pack_identity.txt`, `tools/caepipe_correlation/`, and the `benchmark`, `correlation` and `harness` modules of `core/handoff/caepipe_external/`. Whether any of it evaluates CAEPIPE in CON-05's sense is not judged here, and none of it is an item. | Decided by the owner on 2026-12-10, "Leave to phase 5 (Recommended)": it is removed with the earlier version in phase 5 (DEL-01-06, P-43c), after the piece of work that takes inputs from it has moved them (DEL-02-02, the 34 model documents `annular_bend_elasticity`'s generator reads; the files the MBF parity vectors were generated from are left, DL-50). |

## 7. What the work will need from outside

These are inputs the work will need, with where they come from and the
piece of work that uses each.

| | Input | Held by | For | Standing |
| --- | --- | --- | --- | --- |
| NI-01 | The invented 1,000-node pipe-rack model, and the tools used for the PRD's measurements | Agent 0, outside the repository, on the shared development host | DEL-02-05; DEL-10-07 | Invented. The rack is committed by DEL-02-05 with its generator; DEL-10-07 commits the measurement tools it uses, with nothing private in them. |
| NI-02 | CAEPIPE results files from the owner's earlier validation | The owner, privately | DEL-09-03 | Private. Never in Git or a pull request (CON-05). |
| NI-03 | CAEPIPE 15.10, run by the owner | The owner | DEL-09-01 | Private. Any comparison stays private. |
| NI-04 | CAEPIPE 15.10's public documentation of its file formats and options | CAEPIPE's vendor | DEL-09-01 to DEL-09-03 | Public. File-format facts only (REQ-062). |
| NI-05 | PCF documentation, invented PCF files, and PCF files the owner supplies | The format's publisher; the work; the owner | DEL-09-04 | REQ-066: files from AutoCAD Plant 3D that the owner supplies. The owner's files are private. |
| NI-06 | The reference packages, benchmark models, and the earlier version's code that gives the recorded results | This repository at `a47e75ffc9` | DEL-02-01; DEL-02-02 | Classified in `ReferenceClassification.csv`. |
| NI-07 | Unreviewed reference results for gap, friction and lift-off supports | The unmerged local branch `claude/confirmation-references` on the shared development host | none | Not used: its one new package is a portal frame, not the inclined friction the PRD needs; whether its revisions of three carried packages matter is not assumed. |
| NI-08 | The least machine (MacBook Air, Apple M3, 16 GB) | Linked to the development host | DEL-10-07; DEL-12-05 | Available. |
| NI-09 | The Chirality Engine at a pinned revision | The Engine project | DEL-11-01; DEL-11-03 | Choose one commit at DEL-11-01. Recheck all three contained sessions at DEL-11-03 (DL-59). |
| NI-10 | Signing and notarization credentials | The owner | DEL-12-01 | The owner's. Never in Git. |
| NI-11 | A real system for the owner's fitness trial | The owner | DEL-12-04 | The owner's. Private. |
| NI-12 | Clean macOS 15 on Apple silicon | The owner | DEL-12-01 | A clean virtual machine on Apple silicon qualifies if the full launch and Gatekeeper checks run there. Provision, signing and costs are the owner's. Performance still needs NI-08. |

## 8. Carried forward to setup

- The earlier version's `execution/PKG-00` to `execution/PKG-17`,
  `execution/_ScopeChange/` and `execution/_Coordination/` were evidence of
  the stopped line. The new areas of work are numbered from `PKG-01`
  (DL-01), so their folders would collide with these; setup replaced the
  folders of the areas it set up, and `execution/_ScopeChange/` and
  `execution/_Coordination/` are gone from `main` (pull request 743); all of
  them are in Git at `a47e75ffc9`. This decomposition touches none of them.
- Sections 13 to 15 (the parts of the product, what each publishes, and where
  the work lands) are kept by the project as described in the Library's
  `product-structure.md`, "Handoff to setup".

# Part two: how the work is divided (second checkpoint)

## 9. The proposal in one page

The work is divided into 12 areas and 70 pieces of work. The product is
divided into 25 parts. One of them, the Chirality Engine, belongs to another
project.

| Area of work | What it is for |
| --- | --- |
| PKG-01 Proving changes, and the working environment | Every change runs the checks it bears on. The build enforces the order between parts. The checks themselves face adverse trials. A script drives the real window in phase 2. The earlier version is retired at the end. |
| PKG-02 Expected values and recorded results | The earlier version's results recorded for CON-01, the reference packages carried under CON-02, and the new independent expected values the PRD needs, written before the mechanics that they check. |
| PKG-03 Piping mechanics | The kept solver moved, the second solve route and the certifying machinery taken out under CON-01's test, then everything the PRD asks of the mechanics that the earlier version refused or lacked, and hanger sizing. |
| PKG-04 Load cases and combinations | Combinations formed by REQ-018's rules, envelopes, categories and proposed cases. |
| PKG-05 The model and how it is changed | The model's records, one list of the operations that change it, undo, changing many things at once, and the audit (the setup step). |
| PKG-06 Projects, history and libraries | The project file and its history, crash recovery and backups, library files. |
| PKG-07 Results and the report | Results held once and read in pages, the tables an engineer reads, and the PDF report. |
| PKG-08 The engineer's own rules | The rule language and its evaluation, and rule packs as files. |
| PKG-09 Exchange with CAEPIPE, and PCF import | Export and import of CAEPIPE 15.10 model files, CAEPIPE's results side by side, and import of a layout from a PCF file. |
| PKG-10 The application window | The native side holding the model, the window working from it, the layout table, the 3D view, the shared selection, case entry, and speed and memory on the least machine. |
| PKG-11 The assistant | The tools, the key and the provider connection with the limits on a harness, the three harnesses through the Chirality Engine, and the conversation panel. |
| PKG-12 Release and fitness for use | The signed and notarized application, the user guide, the notes on the theory, and the interface criteria and scoring. |

**What the owner first sees working.** At the end of the second phase: a
cantilever entered over prepared properties in the real window, solved, with the
deflection and the anchor's load, its direction and sign, shown in the table
and on the 3D model against a hand calculation, then saved and reopened; and
the same model built and solved by a scripted client through the assistant's
tool path. Then a
pressurised run with a bend and a rest that lifts off, checked against a
carried reference package. Then the 1,000-node rack measured on the 16 GB
MacBook Air as an early probe, before more features are added, and measured
again at the end with everything in place (section 16).

**What the owner decided at the second checkpoint** (section 19): the
proposal was accepted as it stood, with four answers. OQ-5 is answered as
proposed (section 12). Carried models that declared no pressure treatment are
held to their expected values only, not to CON-01 (section 11). The earlier
version stops building from the first move. The largest-value summaries are
left out.

## 10. Areas of work and pieces of work

An area of work (the method calls it a Package) is a kind of work an engineer
would recognise. A piece of work (a Deliverable) is the smallest unit: one
agent can do it and its check shows it done. Each piece of work is described
in [`Deliverables.csv`](Deliverables.csv) by what a person can then do, or
what is then true. Its size is in [`ContextBudgetQA.csv`](ContextBudgetQA.csv):

- S: a few files;
- M: one feature;
- L: several components in one area, kept whole for the reason given;
- XL: too large; none is.

Every item in `ScopeLedger.csv` now names its one area of work. Every IN item
names the pieces of work that make it true, except SOW-210 (CON-10's
account), which this checkpoint itself delivers.

The phase is the order of work: 1 foundation, 2 thin path, 3 second path and
speed, 4 capability, 5 release.

| Piece of work | Name | Size | Phase |
| --- | --- | --- | --- |
| DEL-01-01 | New structure and build | M | 1 |
| DEL-01-02 | Every change runs the tests it bears on | M | 1 |
| DEL-01-03 | The order between the product's parts is enforced by the build | M | 1 |
| DEL-01-04 | Real-window test runner | M | 2 |
| DEL-01-05 | What must never enter the repository stays out | S | 2 |
| DEL-01-06 | The earlier version retired | M | 5 |
| DEL-01-07 | The required check and its adverse trials | L | 1 |
| DEL-01-08 | Source hygiene | M | 1 |
| DEL-01-09 | Advisory coverage for independent review | L | 1 |
| DEL-01-10 | Tracked paths and review evidence | L | 1 |
| DEL-02-01 | The earlier version's results, recorded | L | 1 |
| DEL-02-02 | Reference packages and benchmark models carried | L | 1 |
| DEL-02-03 | New expected values: how supports behave | L | 3 |
| DEL-02-04 | New expected values: loads, stresses and combinations | L | 3 |
| DEL-02-05 | The 1,000-node rack committed | S | 3 |
| DEL-03-01 | The kept solver, moved | L | 2 |
| DEL-03-02 | Certifying machinery out, first part | L | 3 |
| DEL-03-03 | Operating conditions and support behaviour per case | L | 4 |
| DEL-03-04 | Supports along any direction, friction as real supports have it | L | 4 |
| DEL-03-05 | Snubbers in marked cases | M | 4 |
| DEL-03-06 | A case solved on another case's lifted rests | M | 4 |
| DEL-03-07 | Loads completed | M | 4 |
| DEL-03-08 | All the stress parts | M | 4 |
| DEL-03-09 | Plain solve outcomes, support states and axes | L | 3 |
| DEL-03-10 | Hanger sizing and the hanger schedule | M | 4 |
| DEL-03-11 | One solve route | L | 3 |
| DEL-03-12 | Certifying machinery out, second part | L | 3 |
| DEL-03-13 | Every kind the earlier version solved, on one route | L | 3 |
| DEL-03-14 | The solver's admission check, complete | L | 4 |
| DEL-03-15 | Ordinary kernel results at the limits of representation | L | 3 |
| DEL-04-01 | Combinations by REQ-018 | L | 4 |
| DEL-04-02 | Envelopes | M | 4 |
| DEL-04-03 | Categories and proposed cases | M | 4 |
| DEL-05-01 | The model's records | L | 2 |
| DEL-05-02 | One list of operations, acting directly | L | 2 |
| DEL-05-03 | Undo and redo for every change | M | 2 |
| DEL-05-04 | Changing many things at once | M | 4 |
| DEL-05-05 | Auditing the model: the setup step | L | 4 |
| DEL-06-01 | The project file and its history | L | 4 |
| DEL-06-02 | Crash recovery and backups | L | 4 |
| DEL-06-03 | Library files | M | 4 |
| DEL-06-04 | Opening and saving a model file | M | 2 |
| DEL-07-01 | Results held once and read in pages | L | 2 |
| DEL-07-02 | Result tables as the engineer reads them | L | 4 |
| DEL-07-03 | The report | L | 4 |
| DEL-08-01 | Rule language and evaluation | M | 4 |
| DEL-08-02 | Rule packs as files | M | 4 |
| DEL-09-01 | Export to CAEPIPE 15.10 | L | 4 |
| DEL-09-02 | Import of a CAEPIPE model | M | 4 |
| DEL-09-03 | CAEPIPE results side by side | M | 4 |
| DEL-09-04 | Import of a layout from a PCF file | L | 4 |
| DEL-10-01 | The native side holds the open model | L | 2 |
| DEL-10-02 | The layout table | M | 2 |
| DEL-10-03 | The 3D view | L | 2 |
| DEL-10-04 | One selection, and the model by kind | M | 3 |
| DEL-10-05 | Cases and loads in the window | M | 4 |
| DEL-10-06 | The window rebuilt around what works | M | 2 |
| DEL-10-07 | Speed and memory: early probe and regression | M | 3 |
| DEL-10-08 | The window works from the native side | L | 3 |
| DEL-10-09 | No second copy of the core in the window | M | 2 |
| DEL-10-10 | Entering a load case and a point load | S | 2 |
| DEL-11-01 | The assistant's tools | L | 2 |
| DEL-11-02 | Key, provider connection and harness limits | M | 4 |
| DEL-11-03 | Three harnesses through the Chirality Engine | M | 4 |
| DEL-11-04 | The conversation panel | M | 4 |
| DEL-12-01 | Signed and notarized application | S | 5 |
| DEL-12-02 | User guide | M | 5 |
| DEL-12-03 | Notes on the theory | M | 5 |
| DEL-12-04 | Interface criteria and scoring | S | 5 |
| DEL-12-05 | Section 7's measurement, final | M | 5 |

## 11. What is carried from the earlier version (CON-10)

CON-10 asks the decomposition to say, area by area, which working parts of
the earlier version are moved with their history, which are adapted or
written again, and which are left, with the requirement each serves, for the
owner to accept. The account is
[`EarlierVersionAccount.csv`](EarlierVersionAccount.csv). It has one row per
part, with its location at `a47e75ffc9`, what changes, the requirement it
serves, the piece of work that does it, and whether it agrees with Agent 0's
recommended account of 2026-12-08, which the owner took as the working basis.

- **Moved:** the code goes into the new structure with its history, unchanged.
- **Adapted:** moved with its history, then changed as the row says.
- **Written again:** the old code is read for what it learned, and new code
  replaces it.
- **Left:** not carried. It is removed when nothing new depends on it
  (DEL-01-06).
- **Left (later):** kept out of the first release, and kept in Git's history
  for later.

| Area | Moved | Adapted | Written again | Left | Left (later) | Total |
| --- | --- | --- | --- | --- | --- | --- |
| Mechanics | 7 | 27 | 4 | 6 | 1 | 45 |
| The model, editing and storage | 1 | 12 | 2 | 7 | 1 | 23 |
| Rules and libraries | 1 | 8 | 0 | 1 | 0 | 10 |
| Results and reports | 0 | 7 | 3 | 8 | 1 | 19 |
| Exchange with CAEPIPE, and PCF | 0 | 3 | 1 | 4 | 2 | 10 |
| The desktop | 0 | 10 | 2 | 4 | 0 | 16 |
| The assistant | 0 | 4 | 1 | 2 | 0 | 7 |
| Evidence | 1 | 3 | 1 | 1 | 0 | 6 |
| **Total** | **10** | **74** | **14** | **33** | **5** | **136** |

Five rows were `moved` at the second checkpoint though they state a change (P-07a, P-11b, P-24, P-52, P-64); the audit found this, and they are `adapted` (DL-42). The user-loads crate (P-14b), `left` at the second checkpoint, is `moved` with the mechanics benchmark as its test support, outside the product, because the carried benchmark needs it (DL-44).
The bend element and the sparse direct solver (P-02b and P-03) move with
their history in DEL-03-01. Both are `adapted` (DL-68). P-03 passes the order and skyline to
P-01a, which performs the structural factorization and solve. Keep the
pattern intact at DEL-03-02 and DEL-03-15. Remove P-03’s formation-checked
wrapper with the check at DEL-03-12. DEL-03-15 completes the large-system
and bend work (DL-70). Acceptance of the amended account remains with
the owner.

At the second checkpoint the rows were checked against `a47e75ffc9` by four agents, one
per pair of areas. I sampled ten of their statements against the code, and
all held. The account departs from Agent 0's recommendation in eight places:

| Part | Agent 0's recommendation | This account | Why |
| --- | --- | --- | --- |
| P-11a supports along an inclined direction | build the rest | adapted | The inclined-support code already runs in the shared case solve. Only a refusal (`document_members.rs:872-873`) and the row publication tie it to the route being left. |
| P-14b the user-loads crate | carried | moved as test support only (DL-44) | The mechanics benchmark needs it. No product path reaches it. |
| X-01 load pushes inside `certified_loads.rs` | left, with the certifying machinery | adapted | It also pushes the case's real nodal loads into the solve (`certified_loads.rs:491-546`, called from `lib.rs:4087`). |
| X-06 the self-weight plan | left, with the browser copy | adapted | The native side calls it (`apps/desktop/src-tauri/src/lib.rs:3350`). Only its browser build is left. |
| P-37b largest-value summaries | carried with the tables | left | The owner's answer to F-03: "Sorting is enough." |
| P-39b export controls and redaction | carry what protects the user | left | They screen the person's own exports, and one calls the person's own CSV "not shareable", against REQ-065. REQ-080 allows no telemetry. The key is protected by P-59. |
| P-43a reader of CAEPIPE's printed results | carried | written again in Rust | It is Python, reached only by harnesses, and its layout rests partly on "private notes" (`print_csv.py:3-5`). It is rewritten from public documentation and observed format behaviour (`docs/IP_AND_DATA_BOUNDARY.md` §6.2). |
| P-54 the load form | left | adapted | Only its prefill of a magnitude of 250 and a target breaks REQ-003 (`LoadCaseManagerPanel.tsx:2041-2057`). The panel also edits cases and combinations, which REQ-011 needs. |

Eight more rows correct a fact while keeping the disposition: P-01a, P-11c,
X-03, P-27, P-36b, P-38a, P-49 and X-09. Twenty-three rows add parts Agent 0's
account did not name. The CSV says which.

**Repository files.** Classify tests and tools by what still uses them.
Keep the checks and inputs that protect the repository or serve the
rebuild. Before the first move DEL-01-01 retires obsolete builds,
regression targets, document-test pairs and cache jobs and keys, including
the earlier reads in `documentation_ci.py` and `repository_checks.py`.
It preserves live safeguards. In phase 5 DEL-01-06 removes unused remnants
and updates the README. This applies across `tests/`, `docs/`, `api/`,
workflows, scripts, root manifests and configuration. The 305 paths under
`tests/` are no deletion list. Licence and notices, including
`THIRD_PARTY_NOTICES.md`, remain the owner's.

**Where a kept part shares a place with something not carried.** Each place
is separated by a named piece of work, and each separation has a check that
shows nothing was lost.

| Place | Separated by | What shows nothing was lost |
| --- | --- | --- |
| `core/product_physics/src/lib.rs` and the modules beside it: the two solve routes | DEL-03-11 separates, DEL-03-02 removes after measurement | The helpers the exact route also uses (in `preview_physics.rs`, `imposed_motion.rs`, `held_status::CaseRole`) move first. Every exact-route model of the evidence then gives identical results, byte for byte, before and after (REQ-034), and the exact-route tests pass unchanged, except those that assert a refusal P-07b lifts, each named in the pull request with the requirement that lifts it. |
| The same file and `core/solver/`: the certifying machinery | DEL-03-02, then DEL-03-12 | CON-01's test on every recorded case before and after each step: (a) parts that change no value; (b) source recovery, before which the capture's list of requests the two entries solve differently (DEL-02-01) is read, and a bound request on it is brought to the owner before the step, because CON-01 binds its recorded values and only the owner releases one; (c) the formation check with certified publication and maxima; (d) confirmation and the exact gap check; (e) the refusal gates. Before even the removal of the pressure-free route, every carried reference the solver can then solve is measured against CON-02's rule with none of that machinery supplying a value the solver gives (CON-02). The existing switch `U4A_FORCE_BINARY64` (`lib.rs:5504-5505`), compiled for tests only, turns off only part of it, and the runner cannot reach it, so DEL-03-02 makes the measurement through a test driver in the new structure that turns all of it off. Each reference's largest use of the rule is reported; a result beyond the share of it that CON-02 names, a support whose state differs between that measurement and the solve with the machinery, and a final combination of states the reference does not admit are each brought to the owner first, with the cause; the states before and after are compared as each step is taken, and a change is brought to the owner the same way; a carried reference the solver cannot yet solve, or a value it cannot yet give without the machinery, is measured, reported and brought to the owner the same way when it first can. Ordinary publication changes displacements, rotations and support reactions as well as member rows, on linear and nonlinear models alike (137 of 321 rows on the connected fixture, 188 of 824 on `rt_a3_s6/c1.json`, as reviewers found by running it), except a request that already publishes on the ordinary basis, such as `rt_a3_s6/c1_gap` (none changed); so the measurement covers every recorded case. One carried case was known to miss the criterion its set states under ordinary publication: `t4_u5b` case AS-F-R, its worst displacement 1.97 times the allowed error in sparse mode and 1.37 times in dense (`corrected_displacement_tests.rs:123`). For solved results CON-02's rule now takes the place of that criterion, and under it the case used 0.13% of the rule when reviewers measured it for pull request 740; DEL-03-12 is no longer held on it, and the measurement above reports it with every other case. |
| The approval queue and the person's own editing (`BatchReviewPanel.tsx`, `features/operations/`, `operationBatchService.ts`, about 34 callers) | DEL-05-02 (direct apply, native), then each piece of work that carries a caller, as it moves it (DEL-10-02 the layout table, DEL-10-03 the 3D view, DEL-10-04 the list by kind, DEL-06-03 the library, DEL-03-10 hanger selection and sizing), and DEL-10-08 the rest | Each caller's real-window step shows direct application and undo at its move. DEL-10-08 searches the rebuilt window and removes the screens once every caller moved so far passes. Phase 4 callers arrive without a queue. DEL-01-06 checks the full inventory before retiring the old files. |
| The browser copy of the core, loaded by the window before it first draws | DEL-10-09 | Each use (model hash, document check, number display, derived shear modulus, condition preview, and the reading of a result's rows and values) gives the same answer from the native side as the browser copy gave at `a47e75ffc9`, captured there on the evidence models. For later changes to condition preview see section 16. For hashing compare on the common domain under section 15, retaining old refusals as evidence only. Its verdict, retained-precision, numerical-health and report-standing answers serve only what is left (P-37d, P-38f), and the native side does not give them. The browser copy stops building once the operation engine moves (DEL-05-02). Without it the window still starts, but cannot display quantities, apply an edit or read a result (`main.tsx:9-12`), so DEL-10-09 follows DEL-05-02 in phase 2 and lands before the thin path is run in the window. |
| The release machinery in the solve worker | DEL-10-01 | The thin path and CON-01's comparison run through the worker after the attestation frame is gone. |
| The load form's prefill | DEL-10-08 at the move, checked again by DEL-10-05 | The form opens with no magnitude and no target, and REQ-003's check in the real window shows no value the person did not enter. |

**The machinery CON-03 excludes, and code that only reads it.** CON-02
measures every carried reference "before any of the machinery CON-03 excludes
is taken out", and that measurement is DEL-03-02's, in phase 3. The machinery
is code that computes a certification, a bound, a standing or a certificate
for a result; code that only reads, shows, exports or gates on a standing
other code computed is not it. Read so, against the code at `a47e75ffc9`:

- The pressure-free route computes a standing in `held_status.rs`
  (`derive`, lines 470–485, and the held solve, 684–687). DEL-03-01
  keeps it executable. DEL-05-01 drops its options from the product schema
  but keeps the original requests readable for replay. DEL-03-11 moves
  shared helpers first and leaves the exact route as the only product
  route. A test entry still runs the old route, callers and all, against
  those requests through DEL-03-13 and DEL-03-02's measurement (D-4).
  Show it reaching the held solve. Compare the same cases with the
  machinery on and off, including the old held cases where applicable.
  After the report and the referrals CON-02 requires, DEL-03-02 removes
  that route, checks exact-route bytes again, then starts step (a).
- The result records' reader verdicts, retained precision and combination
  certificate (`reader_verdict`, `retained_precision`,
  `combination_certificate` in `core/reporting/result_export/src/`), the
  numerical-use standing in `semantic_contract.rs`, and the evidence readers
  they run, compute a verdict, a bound or a standing. They are left unchanged
  by DEL-07-01 and removed by DEL-03-12, after the measurement (P-35a), with
  the pressure-free readers (`preview_*`) and the source modules
  (`physics_source`, `source_blocks`, `load_reference_source`) that they call.
  DEL-03-12 preserves `normalized_quantity` where used and relocates
  `document_combination_identities` for P-47's callers. D-2 ends here.
- The certifying hooks of the mechanics adapter (P-06) are X-02's, removed by
  DEL-03-02 and DEL-03-12 in their steps.
- These only read, show, export or gate on a standing that code computed, and
  their removal before the measurement leaves no value the solver gives
  unmeasured:
  - the operations' reader exports (DEL-05-02);
  - the runner's `read` command and its other bindings to verdicts, its read
    of the numerical-use standing among them (DEL-03-01);
  - the tools' withheld gate (DEL-11-01);
  - the 3D view's gate (DEL-10-03);
  - the browser copy's exports (DEL-10-09);
  - the displays of DEL-10-06 and DEL-10-08;
  - the standing, integrity and pressure-free screens (P-37d), which call
    the browser copy and only format what it returns;
  - the rule-check gate's read of the numerical-use standing, which DEL-10-01
    drops when it moves the gate;
  - the report's standing (`report_standing`), which projects the integrity
    codes a solve published into a health: the nearest of these to computing,
    it reads codes other code computed and certifies nothing itself;
  - the solve's attestation, which is release machinery (CON-10).
- The certificate producer and reader use `Dyadic` to bound results.
  Those callers are machinery. The arithmetic type itself is not.
  Once those callers go, the fixed-load gates (P-14c) use it only to
  withhold combinations. DEL-04-01 removes those gates and their unused
  types under CON-09.

**What the code showed that bears on the order.** The certifying machinery
does more than certify. It sets the published displacements of passing linear
cases and confirmed nonlinear cases. It sets member forces, stresses and
reactions. For models whose only nonlinear supports are gaps, it decides each
gap's state. That is why the kept route's machinery comes out in five steps, each held to CON-01 case
by case, after the results are recorded (DEL-02-01). The risk is greatest
where a case is moderately ill-conditioned (near the 1.5e-8 limit, the
solve's own error is about the size of CON-01's tolerance), and where a gap
closes exactly at its clearance.

After the owner's answer to OI-04, those two risks fall partly outside CON-01:
the constructed ill-conditioned cases and many of the nonlinear-support models
are in groups that declare no pressure treatment (above). Where they do, the
removal is checked against their expected values alone (section 19, risk R-1).

**What the earlier version does not have that the PRD asks for.** The parts
that are built new, each with the piece of work that makes it happen and the
expected values that show it (OBJ-016):

- friction and lift-off along an inclined direction, and friction acting in
  the plane of the support (DEL-03-04, DEL-02-03);
- a snubber in a marked case (DEL-03-05, DEL-02-03);
- wind with elevation, and lining and coating weight (DEL-03-07, DEL-02-04);
- each case solved with its own operating condition's pressure and contents,
  which neither of the earlier version's routes did, with support behaviour
  per case (DEL-03-03, DEL-02-03, DEL-02-04); the earlier version's own uses
  of operating conditions are restored on the kept route earlier, by
  DEL-03-13;
- the full stress parts (DEL-03-08, DEL-02-04);
- the side-by-side comparison with CAEPIPE in the product (DEL-09-03);
- library and rule pack files (DEL-06-03, DEL-08-02);
- powers and roots (DEL-08-01);
- the assistant acting directly, with tools covering what the person can do
  (DEL-05-02, DEL-11-01);
- PCF import (DEL-09-04);
- a case solved on another case's lifted rests (DEL-03-06);
- envelopes that say which case gave each value (DEL-04-02);
- hanger sizing without a library (DEL-03-10);
- one case that fails no longer withholding the others (DEL-03-09).

**Reference packages (CON-02), and which carried models CON-01 covers.** The
classification is [`ReferenceClassification.csv`](ReferenceClassification.csv):

- **Reference packages:** of 72, 59 carry, 3 wait with dynamic analysis and
  10 do not carry. `op1b_difference_basis` carries its V-1 and V-2 values;
  its G-1 admission assertions do not. Each that does not carry exists only for the certifying
  machinery or the pressure-free route, or holds every support's state, which
  no requirement asks for.
- **Benchmark crates, hand calculations and the 27-node reference system:**
  these carry, apart from the files that record product observations and
  policy. In the nonlinear hand calculations, keep all 28 fixture notes
  and the README. Only `convergence_observations.md` records measured
  iterations. DEL-03-09 REQ-010 identifies the placeholder expectations
  that do not apply. The benchmark's iteration-limit outcomes still hold.
- **Independence:** none of the carried expected values comes from product
  code, as far as a search of every generator shows. One benchmark group's
  record of expectations made before the run was never in the repository, so
  its independence cannot be checked here.
- **CON-01 (the owner's answer to OI-04):** CON-01's comparison covers only
  the carried models that declare a pressure treatment. A carried model that
  declares none, which the earlier version solved on the pressure-free route,
  is left out of CON-01 and held to its independent expected values only.
  No CON-01 result is recorded for it.
- **What counts as a model.** Count a carried request once by its complete
  input across the named suites at `a47e75ffc9`. Where a test solves one
  case at a time, count that input. Classify by origin, then replay through
  the unmodified value runner in sparse mode, even for a dense-only caller
  (DL-49). Only a sparse publication enters the groups below. The archive
  records calls in those suites. The [review of pull request 756](https://github.com/sgttomas/SWBPIPE/pull/756#issuecomment-7646091871)
  found eight further calls outside them. A separate check confirmed they
  repeated two undeclared inputs with no new package or mode. They are
  outside the archived call count.
- **Four groups of requests that declare a pressure treatment** and solve on
  the exact route in sparse mode:
  - **G1, committed and declared:** the request and its declaration are in a
    committed file (request files, fixtures, and committed generated
    fixtures such as `t3_r1`'s census inputs), solved as committed or after
    the tests convert its format;
  - **G2, test variants of G1:** the tests derive the request from a G1
    request by changing values, options or cases (pressure elongation on or
    off, mutants, controls);
  - **G3, built by the tests where no committed model exists:** the tests
    build the request, with its declaration, from reference data,
    generators, sweeps or models written in the test code (all 559 of
    `shared_dof_supports` among them);
  - **G4, the declared form of a model committed without one:** the tests
    build the request with a declaration from a model that is a committed
    file or reference record declaring no pressure treatment (the kind of
    model the owner was told "declares none"), including the tests' edits of
    it (`kd5_nonlinear`, `kd5_nonlinear_preload`, and `hanger_sizing`'s R125
    and preload models).
- **The bound set (the owner's answer C, DL-46).** CON-01 binds G1 to
  G3. G4 and the sparse solves that declare no pressure treatment are held
  to independent expected values only. The rule is unchanged. The original
  audit is shown beside DEL-02-01's reproduction (pull request 756).
  Pairs count requests / load cases. The refusal rows count distinct inputs,
  except where calls are named. A dash means no earlier separate count.

| Population | Original audit | Reproduction |
| --- | ---: | ---: |
| G1 | 451/531 | 449/527 |
| G2 | 292/377 | 311/402 |
| G3 | 1,085/1,231 | 1,079/1,226 |
| bound | 1,828/2,139 | 1,839/2,155 |
| G4 | 86/91 | 86/91 |
| none | 1,171/1,440 | 1,222/1,480 |
| expected only | 1,257/1,531 | 1,308/1,571 |
| dense only | 3 | 3 |
| declared control | 349 | 351 |
| undeclared control | 244 | 247 |
| before result | 46 | 62 |
| incidental raw | — | 32 |
| runner refusal | — | 33 |
| typed success declaring | — | 4/10 |
| typed success undeclared | — | 24/36 |
| typed incomplete | — | 5 |
| linked refusals | — | 16 |
| typed only | — | 7 |
| typed calls | — | 12 |

**Reading the counts.** In `ReferenceClassification.csv`, the counted
`CON01` narratives retain the original audit and its trials. The columns
from `G1` onward give the reproduction for those 47 package and group rows
and for `t4_i6`. They count requests / cases, except the last two columns,
which count inputs. A blank means no separate request census. A shared
input counts for each package and once overall.

- The bound package sum is 1,840 requests (2,157 cases). The two-case MO-F
  input belongs to both `t4_u5b` and `w16_exact_combinations`. The four-case
  undeclared input shared by `op1b_difference_basis` and
  `rt_g5_s2_conditions` also counts once overall. `t4_i7` has 331 bound
  requests. The original totals did not identify each input, so a net
  difference cannot identify every earlier omission.
- Ten of the 47 have nothing bound. Eight have only undeclared sparse
  solves (`demo_friction_reversal_preload`, `op1b_difference_basis`,
  `rt_g5_s2_conditions`, `skew_restraints`, `t4_o13`, `w16_nonlinear_motion`,
  `numerical_integrity`, `physics_audit_regression`). The declaring solves
  of `kd5_nonlinear` and `kd5_nonlinear_preload` are G4. The additional
  `t4_i6` row has five undeclared elbow requests and 45 independent values,
  alongside its direct stiffness checks. Neither entry is bound, making
  11 of the 48 counted rows with nothing bound.
  `w16_nonlinear_motion_preload` uses another package's solve.
- **Also counted, and not recorded.** Dense-only solves refuse in sparse mode.
  The declaring and undeclared controls include the typed-only refusals.
  The original count before any result was a lower bound. `RawRefusals`
  counts assigned inputs rejected before typed capture. Keep the incidental
  raw attempts separate. `ValueRefusals` counts finite typed inputs the
  value runner refused. The three rows after “runner refusal” divide those
  same inputs by typed outcome. The pairs count inputs / case entries.
  The five incomplete outcomes were `MODEL_INCOMPLETE`. A link by complete
  historical readback, caller and mode preserves both events.
  Never total these overlapping populations as distinct solves. Of the
  40 raw refusals assigned to `t3_r1`, 29 are J7 inputs and 11 are S11
  controls. The latter are linked to separate typed attempts. The P1
  runner refusal has both `t3_r1` and `t4_o13` links and counts once.
- Preserve each raw attempt at its actual entry. Translate all representable
  requests, including refusals. For the seven directly constructed nonfinite
  inputs there is no JSON model. Replay original bits in each original mode
  and compare refusal bytes, full diagnostics and absence of publication.
  Where construction becomes impossible, show rejection there without
  publication. Retain historical replay and claim no comparison at an
  entry that cannot be called.
- The reference system's staged data feed generators. Keep direct inputs
  and checks for `t4_i6`, `t4_i9`, `mechanics`, `nonlinear` and
  `numerical_robustness`. Seven carried packages had no earlier solve
  (`annular_bend_elasticity`, `exact_difference_basis`,
  `exact_difference_basis_completed`, `friction_lift_off_normal`, `kd5_gap`,
  `rt_a3_friction_pressure`, `snubber_static`).
- **The risky cases.** The scale cases of `t3_r1`, near the 1.5e-8 limit, are
  in G1, in the bound set. `kd5_nonlinear` is in G4, so not bound.
  `numerical_integrity` and `w16_nonlinear_motion` declare none and are
  outside it.
- **Earlier counts.** The original audit corrected the counts in pull request 735
  (248 models and 318 cases recorded; 64 and 157 not), which counted
  pressure declarations in committed files, and three earlier corrections
  during the audit, which counted requests by their shape (542 and 728),
  missed tests in other packages and the sparse replay (1,793 and 2,056), and
  counted one request in two packages and placed 19 hanger requests in the
  wrong group: 13 built from models written in the test code moved from G4
  to G3, and 6 preload requests moved to G4, which now holds 23 preload
  requests where it held 17.
- **Requests held to expected values that the earlier version's exact route
  refuses.** The following trial covered the original audit's 1,171
  undeclared requests, with missing pressure data supplied. These are
  historical results only. The reproduction did not repeat that trial.
  - 910 (1,036 cases) then solve: DEL-03-11 makes the exact route take a
    model with no pressure without asking for pressure data it does not
    need;
  - an element family the exact route does not admit, 10 (17), a
    geometry-only bend among them: DEL-03-11;
  - imposed support motion, 152 (215), 125 of them in
    `w16_nonlinear_motion`; operating conditions in the uses the earlier
    version admitted, 15 (32); supports along an inclined direction, 42 (48),
    all in models with linear supports only; and a declared
    operating-minus-sustained difference, 27 (74), whose cases DEL-03-13
    solves and whose difference its check forms: DEL-03-13;
  - 22 (45) not settled: 19 carry self-weight that must be generated again on
    the exact route's mass basis, and 3 hold their shear model in the model
    settings; 1 more refuses for a result-name collision. DEL-03-11's check
    settles them.

  Seven requests were in more than one kind. DEL-03-11 classifies the
  full reproduced undeclared set by input before the change, names every
  difference from the trial and retains overlaps. DEL-03-13 takes every
  request of its four kinds. Both precede removal (section 15). Apply
  CON-02 at each removal and at first solvability as section 16 requires.
- **The local branch `claude/confirmation-references` (NI-07):** not used. Its
  one new package is a portal frame, not the inclined friction the PRD needs.

## 12. What a project file holds (OQ-5)

**Decided by the owner on 2026-12-09:** "Everything in one file
(Recommended)", the proposal below as written (DL-34).

**What the earlier version did.** Every project lived as rows in one
database shared with every other project. A recorded solve of a
1,000-node rack, held as text, came to about 2 GB. That is larger than the
database will hold in one value. Reading it was refused against a
12 GiB limit (`docs/RELEASE_LIMITATIONS_v1.0.md`, LIM-018; a linear rack with
7 cases and 5 combinations, measured at an earlier commit). So the result
cannot be stored as it was, whatever the answer to OQ-5.

**Proposal.** One project file, saved where the person chooses, holds:

- the model;
- the history of its states;
- the solves recorded against them, with their results stored as numbers,
  not text;
- the record of each export;
- the CAEPIPE results the person imported.

It is a single database file (SQLite). Kept beside it, not in it:

- **crash-recovery data and backups:** in SWBPIPE's own folder on the machine,
  and never sent anywhere;
- **libraries and rule packs:** files of their own, which the person controls.
  The project records which file and which version of it each applied value
  or rule outcome came from.

**Consequences.**

- **File size:** a few megabytes for each recorded solve of the 1,000-node rack
  with six cases and combinations. This is an estimate from the number of
  values REQ-040 and REQ-044 ask for (about 74,000 numbers for each case). A
  trial of the database (section 18, UB-11) held that many numbers for six
  cases in 3.6 MB. Every recorded solve keeps its results in the file
  (REQ-080). They are not dropped to be solved again later: identical
  results are promised only on the same build and platform (REQ-034), and a
  file may be opened on a later build or another machine (DL-41).
- **The 8 GiB limit:** results are read from the file in pages, never as a
  whole, so memory does not grow with the number of solves recorded.
- **Moving the file:** moving or copying the file moves the whole project:
  model, history, results, exports and imported results. Crash recovery
  and backups stay with the machine. A project that refers to a library or a
  rule pack file shows that file's name and version, and asks for it if it is
  not found.

**Alternative.** The project file holds the model, its history, the records
of solves and exports, and the imported results, but no results of
SWBPIPE's own solves. Those are kept in a folder beside the file, or solved
again when asked for.

- **Gain:** the file stays small.
- **Cost:** moving the file without its folder loses the results until they
  are solved again. A solve of the 1,000-node rack takes up to a minute.
  Imported CAEPIPE results must still stay in the file, because they cannot be
  produced again.

**Why the proposal:** it keeps "a project is a file"
(REQ-080) true in the sense an engineer expects: send the file, and the
results go with it.

## 13. The parts of the product

A part of the product (the method calls it a Module) hides one decision that
can change without the rest changing, or carries calls across a boundary
between processes or between what is trusted and what is not. The parts are
not pieces of work: one piece of work may land in several parts. Each part has
one steward, the area of work that answers for what the part promises.

The parts are listed so that each depends only on parts above it. Where a
part is built from the earlier version, the parts it comes from are named
(P-nn in `EarlierVersionAccount.csv`). Section 13 of `execution/PRODUCT_STRUCTURE.md`
gives the locations and points to the outside inventory for DEL-01-10. Every part except the
Chirality Engine was accepted by the owner at the second checkpoint and is
`accepted`: none of the rebuilt product is built yet. "High consequence" marks a part
where a change bears on numerical meaning, stored data, permissions or what
crosses a boundary (`AGENTS.md`, Verification).

This is the full form of the product structure. The product has several
processes (the window, the native side, the solve process, the harness) and
several trust boundaries, so a shorter form would hide what matters.

### Product Structure

| Part | Name | What it does | What it hides | Steward | Depends on | Runtime | High consequence | Built from | Standing |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| MOD-01 | Units | Carries a unit on every quantity and converts between SI and US customary. | The unit catalogue and conversions | PKG-03 | none | native | yes | P-16 | accepted |
| MOD-02 | Model records | Defines every record of a model with its identity, labels, units and source notes, once; the window's types and the tool schemas are generated from it. | What a valid model is | PKG-05 | MOD-01 | native (projections in the window and tools) | yes | P-21, P-24; P-22 (its document validator) | accepted |
| MOD-03 | Solver kernel | Element formulas, support laws, the nonlinear loop and the solution of the assembled system. | How a system of equations is formed and solved | PKG-03 | MOD-01 | native | yes | P-01a, P-02 to P-05 except the P-05a load mapping and its four tests | accepted |
| MOD-04 | Result records and reader | Declares every kind of result once (unit, sign meaning, axes, place, section, how it combines) and serves pages, arrays and CSV from results held once. | How results are stored and read | PKG-07 | MOD-01, MOD-02, MOD-03 | native | yes | P-35a; P-36 (written again) | accepted |
| MOD-05 | Loads | Makes the loads of a case from the model: weight with lining and coating, wind with elevation, seismic, point loads, imposed movement. | How loads are generated | PKG-03 | MOD-01, MOD-02, MOD-03 | native | yes | P-05a (load mapping and its four tests), P-10, P-14a, X-01, X-06 | accepted |
| MOD-06 | Stress recovery | Gives every stress part from the forces and the sections, at the ends and greatest along each member. | How stresses are recovered | PKG-03 | MOD-01, MOD-02, MOD-03, MOD-05 | native | yes | P-15; P-01c (written again) | accepted |
| MOD-07 | Case solving | Plans and solves a case: the pressure route, support behaviour per case, a case on another's lifted rests, the snubber's two steps, outcomes, support states, results in each set of axes. | How a case is set up and solved | PKG-03 | MOD-01 to MOD-06 | native | yes | P-06 to P-09, P-11, X-04; P-12 (the checks that refuse a solve) | accepted |
| MOD-08 | Combinations and proposed cases | Forms combinations and envelopes by REQ-018's rules, and proposes cases and combinations from the conditions and loads entered. | How combined values are formed, and what is proposed | PKG-04 | MOD-01, MOD-02, MOD-03, MOD-04, MOD-05, MOD-06 | native | yes | P-13, P-14c | accepted |
| MOD-09 | Operations and history | The one list of operations that change a model or an open pack, applied whole or not at all, with who made each change, for which request, from what source, and undo. | How a change is checked, applied and undone | PKG-05 | MOD-01, MOD-02, MOD-03, MOD-07 | native | yes | P-22, P-25b, P-25c | accepted |
| MOD-10 | Model audit | Finds what is missing and what looks wrong, graded, reading the solver's own admission check; totals weight and centre of gravity. | What is checked before a solve | PKG-05 | MOD-01, MOD-02, MOD-05, MOD-07 | native | yes | P-12 | accepted |
| MOD-11 | Libraries | Reads and checks the person's library files, including hanger hardware, and applies their values with their source. | The library file format | PKG-06 | MOD-01, MOD-02, MOD-09 | native | no | P-34a, P-34c | accepted |
| MOD-12 | Rules | Evaluates the person's rule packs on results and model data, reading nothing else and changing nothing. | The rule language and the pack format | PKG-08 | MOD-01, MOD-02, MOD-04 | native | yes | P-31 | accepted |
| MOD-13 | Hanger sizing | Sizes spring hangers from named cases and criteria, places a selection, checks it in place, and gives the schedule. | The sizing procedure | PKG-03 | MOD-01, MOD-02, MOD-04, MOD-07, MOD-09, MOD-11 | native | yes | P-18 | accepted |
| MOD-14 | Project store | Keeps the model file, then the project file: states, recorded solves, exports, imported results; recovery and backups beside it. | Where and how a project is stored (OQ-5) | PKG-06 | MOD-02, MOD-04, MOD-09 | native | yes | P-26b, P-26c, P-27, P-28, P-29a | accepted |
| MOD-15 | CAEPIPE exchange | Writes and reads CAEPIPE 15.10 model files, and reads CAEPIPE's printed results for the side-by-side. | CAEPIPE's formats | PKG-09 | MOD-01, MOD-02, MOD-04, MOD-09 | native | yes | P-41a, P-42; P-43a (written again) | accepted |
| MOD-16 | PCF import | Reads the layout of a line, or of several, from PCF files. | The PCF format, read from its facts (REQ-066) | PKG-09 | MOD-01, MOD-02, MOD-09 | native | yes | none (new) | accepted |
| MOD-17 | Report | Composes the report the person chooses, including the hanger schedule and rule outcomes, and writes it as a PDF. | Report content and the PDF writer | PKG-07 | MOD-01, MOD-02, MOD-04, MOD-08, MOD-12, MOD-13, MOD-14 | native | no | P-38a, P-38d; P-38b (written again) | accepted |
| MOD-18 | Solve process | Runs case solving in its own process, bound to one revision of the model, within a memory grant. | The protocol between the application and the solve process | PKG-10 | MOD-07 | solve process | yes | P-47 (solve worker) | accepted |
| MOD-19 | Application core | Holds the open model, its history and results; declares every capability once; serves the window; makes every file act the person asks for; lets nothing leave the application but the provider connection. | The boundary between window and native side | PKG-10 | MOD-01, MOD-02, MOD-04, MOD-05, MOD-07 to MOD-18 | native | yes | P-47, P-28c | accepted |
| MOD-20 | Chirality Engine | Supplies the harnesses, their install and launch, and the path by which SWBPIPE's tools reach them. | Everything about the harnesses | PKG-11 (answers for the pinned revision) | none | Engine processes | yes | another project | external |
| MOD-21 | Assistant tools | Serves the tools a harness may call from the one capability list, acting on the open model. | Which capabilities the assistant may use, and their limits | PKG-11 | MOD-19, MOD-20 | native | yes | P-58 | accepted |
| MOD-22 | Assistant host | Keeps the key in the keychain, carries the connection to the provider, and sets the limits on what a harness can reach. | The provider protocols, the key and the sandbox | PKG-11 | MOD-20, MOD-21 | native, and the harness's sandbox | yes | P-59, P-60 | accepted |
| MOD-23 | 3D view | Draws the model, its symbols and its results from arrays the native side sends; shows the selection it is given. | The renderer | PKG-10 | MOD-19 | window | no | P-48 | accepted |
| MOD-24 | Tables | The engineering table and the layout table; show the selection they are given. | How rows are shown, sorted, edited and entered | PKG-10 | MOD-19 | window | no | P-49, P-50 | accepted |
| MOD-25 | Window shell | Arranges the panels, holds the shared selection and gives it to the view and the tables, holds the conversation panel, and adds panels through one extension point. | How the window is arranged | PKG-10 | MOD-19, MOD-23, MOD-24 | window | no | P-52; P-53 (written again); P-62 | accepted |

MOD-08 holds two decisions, how combined values are formed (REQ-018) and what
SWBPIPE proposes (REQ-015). They are kept together because what is proposed is
load cases and combinations, formed from the conditions and loads entered by
the same rules, and one piece of work builds it (DEL-04-03).

**Departures from the order while the work is under way.** Moving the kept
solver unchanged (DEL-03-01) puts code in the part it comes from, not the part
it belongs to. Each such departure is recorded, the build check honours it,
and the piece of work named removes it. A departure that adds a dependency
against the order is seen in the build graphs. One that only places code in
the wrong part adds none (D-1, D-4, D-6, D-7, D-10 and D-11 at the move), so each
departure names the paths it covers. The record of a path is made by the
piece of work that places the code there, and is live from then: DEL-03-01
at the move, DEL-05-01 for D-9's vocabulary test when it moves the validator, DEL-05-02 for D-7's library apply when it moves the operations.
A departure that several pieces remove has one record for each of them,
each closing with its piece (D-9). A test detached at a move is kept at its moved path, out of the build, until the piece named restores it, so its record names a path that exists. The order check (DEL-01-03)
fails a record removed while a path it names still exists, and a live record
any of whose paths is gone; a piece of work that takes out a path of a record
another piece removes trims that record's paths in the same change; and each
removing piece of work shows its paths gone and its record removed together.
D-2 and D-3 allow the recorded dependency from the whole unit. D-5 allows
it only from the separate plan. DEL-01-03 checks the resolved graphs for
cycles at the move and at each transition, including otherwise permitted
edges. Every build unit belongs to one part. Use Cargo dependencies for
access to another part. Check native target locations, module paths and
the compiler inputs of product libraries and binaries as well as the graph.
Reading live source as evidence in tests (DL-56) gives no permission to
compile another part’s implementation.

A departure path covers a whole file by default. Where a file under
`product/crates/<crate>/src/` serves several purposes, its path may name the
Rust definitions or direct diagnostic sites that belong to the departure.
A move within that crate keeps each item covered on the same record, either
by name at its new location or by the whole destination file. When removed
from coverage the item must be absent throughout that crate. DEL-03-02 may correct
D-4 once. It drops the exact entries that ordinary solves use or whose names
other files share, and `product/checks/departures.py` lists where each one stays
until D-4 closes. The file can remain in use for other work. Whole
files keep the deletion test, including every detached test in D-9.

| | Departure | Removed by |
| --- | --- | --- |
| D-1 | The model's records are defined inside case solving (MOD-07), as `PreviewModel` in the mechanics adapter. | DEL-05-01 |
| D-2 | DEL-03-01 replaces the empty combinations unit's dependency on result records (MOD-08 on MOD-04) with the reverse dependency. Only the earlier arithmetic is in MOD-08 then. The result verifiers use it through DEL-03-02's measurement. | DEL-03-12 removes the verifiers and restores the forward dependency in the same change, before DEL-04-01 uses IF-05 |
| D-3 | Combinations are formed inside case solving (MOD-07), which depends on the combination arithmetic (MOD-08). Any separately authorized temporary adapter in MOD-02 and worker dispatch in MOD-18 are removed with this departure (§15). The permission covers only the stated dependency. | DEL-04-01 |
| D-4 | The pressure-free route sits inside case solving (MOD-07). The modal module and its dependency on the modal crate, which is left for later, are detached when DEL-03-01 moves the crate, so nothing moved depends on a crate left behind. | DEL-03-02, after measurement. DEL-05-01 keeps the original inputs readable for tests. DEL-03-11 isolates the whole route for replay, including the held solve, and updates the recorded paths. DEL-03-13 keeps it runnable. |
| D-5 | Load generation sits inside case solving (MOD-07). DEL-03-01 moves the self-weight plan as a build unit of its own in loads (MOD-05), as at `a47e75ffc9`. Only that plan unit may depend on case solving. Nothing on the solve path depends on the plan unit. | DEL-03-07 |
| D-6 | Stress quantities and the bend maximum sit in case solving (MOD-07) and the kernel (MOD-03). | DEL-03-08 |
| D-7 | Operations (MOD-09) hold library apply, which belongs to libraries (MOD-11). Their dependency on the report-standing crate, which is left, is detached when DEL-05-02 moves them. | DEL-06-03 (library apply) |
| D-8 | Closed before use (DL-62). DEL-03-01 places the primitive-load diagnostic mapping and its four tests in MOD-05. MOD-05 may depend on MOD-03. No reverse dependency or combined unit is permitted. | DEL-03-09, the original removal point, retains the case outcomes and rechecks separation |
| D-9 | Two tests run against the order, with three records: a test of the self-weight plan (MOD-05) uses operations (MOD-09), and since the plan moves at DEL-03-01, before the operations move, DEL-03-01 detaches it at the move; and the records' validator's vocabulary test, which comes with the validator from the operation engine into the records (MOD-02), uses library import (MOD-11) and the rules (MOD-12) to show they share one vocabulary, and DEL-05-01 detaches it at the move, its library half and its rules half each with a record of its own. At `a47e75ffc9` the test is one function in three parts; DEL-05-01 splits it into two files at two paths, and its third part, the constraint vocabulary, whose records are left (DL-22), is not carried. Each half, restored, reads the validator's vocabularies through IF-02. | DEL-03-07 (the self-weight test, restored among the tests of the application core (MOD-19), which may depend on both the loads and the operations); DEL-06-03 (the vocabulary test's library half, among the libraries' tests); DEL-08-01 (its rules half, among the rules' tests) |
| D-10 | The model checks that only warn or inform sit in case solving (MOD-07); they belong to the model audit (MOD-10). DEL-03-01 records them at the move. | DEL-05-05 |
| D-11 | The load pushes (`certified_loads.rs`, account row X-01) sit in case solving (MOD-07); they belong to the loads (MOD-05). DEL-03-01 records them at the move. | DEL-03-12 |

**One implementation.** The Python twin of the MBF engine, the Python import
check and the browser copy of the core are left, so each responsibility has
one part.

## 14. What each part publishes

An entry here (the method calls it an Interface) is something a part
publishes that others rely on: a call surface, a stored format, a boundary
between processes, or an extension point through which other work adds to
the part. Each has one definer. "How it may change" is one of:

- **free:** it changes with its users;
- **versioned:** older versions stay readable;
- **in step:** it follows an outside specification;
- **provisional:** a stated preliminary form, reconciled later by a named piece of work. None is used.

"Kind" says what the entry crosses: in-process (a call within one program), a
stored format, a process boundary (between two running programs), a trust
boundary (beyond which what one side may reach is limited), a network
connection, another repository, or an extension point. Where an entry is two
of these at once, both are named. IF-02's kind also says where its records are
kept and what is generated from them.

A rule may carry a qualifier: "free (held to CON-01)" means a change must
also pass CON-01's test; "free; versioned from the first release" means free
until the first release and versioned from it.

Before the first release no files outside the project exist (PRD 5), so
SWBPIPE's own stored formats are free until then and versioned from it.

### Interface Register

| Entry | Part | Kind | What it gives | What must hold | Defined by | How it may change | Standing |
| --- | --- | --- | --- | --- | --- | --- | --- |
| IF-01 | MOD-01 | in-process | Quantities with units and conversions | Every quantity carries its unit | DEL-03-01 | free | accepted |
| IF-02 | MOD-02 | in-process; stored inside the project file; generated into the window's types and the tool schemas | The model's records, including the signed up axis (±X, ±Y or ±Z), bare-weight source and conversion basis, test conditions and every field the requirements name | One canonical form for the model, storage and hashing (section 15). Identities never change through edits, saving and exchange; a default is held as a default; each entered value can carry its source and carries its origin, and a value the assistant entered carries the assistant's mark until the person changes or confirms it; an attribute kept from an imported file cannot be changed; the one validator of what a valid model is lives here, and every opening and every change calls it; the projections are generated, never written by hand | DEL-05-01 | free; versioned from the first release (DEL-05-01 defines every field the requirements name; a later change follows MOD-02's order, section 15) | accepted |
| IF-03 | MOD-03 | in-process | Forming and solving the assembled system; support laws | Every change holds CON-01's test on every recorded value and support state, except an individual result a requirement changes, named with its case and requirement | DEL-03-01 | free (held to CON-01) | accepted |
| IF-04 | MOD-04 | in-process | Pages of result rows, arrays for the 3D view, CSV stream; each page names the solve and model state it comes from | No reader parses a whole result; each number traces to case, place and inputs. Read older results in their own solved state. From DEL-03-09 give the applied forces and moments recorded through IF-06 for that solve and case, with their sources, axes and reference point. Keep the governing source and distinguish unsigned or mixed-source components from one signed vector | DEL-07-01 | free | accepted |
| IF-05 | MOD-04 | extension point | Adding a kind of result in files of its own, with its declaration: unit, sign meaning, axes, place, section, how it combines | A new kind needs no change to existing kinds; combinations and envelopes read how to combine from the declaration. IF-04 and IF-05 supply solved data for common-station extrema, including both sides of a discontinuity, without another solve | DEL-07-01 | free | accepted |
| IF-19 | MOD-04 | stored format | Results tables saved as CSV | Each table as shown, with units | DEL-07-01 | free | accepted |
| IF-31 | MOD-05 | in-process | Resolved weights and their locations, and the loads generated for a case | The audit and load generation use the same resolved weights and sources. Each contribution identifies its source, force, point of application and applied couple in stated axes and units. Count each once | DEL-03-07 | free (held to CON-01) | accepted |
| IF-30 | MOD-06 | in-process | Pure stress recovery at a member station and side from the section and its basis, signed actions in stated axes, pressure terms and applicable intensification factors | Return the REQ-044 stress parts on the stated nominal or reduced section. Use this same calculation for bending and shear in algebraic sums. No stress without a pipe section. No solve or change to the model | DEL-03-08 | free (held to CON-01) | accepted |
| IF-06 | MOD-07 | in-process | Solve a case and return its results. The audit can run admission alone | DEL-03-01 moves the exact route unchanged with its partial admission check (section 15). From DEL-03-09 each case ends solved, solved with a named warning, or not solved with the reason and place. A failed case withholds no successful case. Give support identities and states, member forces and moments and support loads in both model and respective local axes, and the loads actually applied to each solved case. DEL-03-07 completes the generated contributions through IF-31. From DEL-03-14 admission alone and the solve give all and only the independently knowable refusals across stages, even within one case, by code, case and item, without guessing consequences. CON-01 applies throughout | DEL-03-01 | free (held to CON-01) | accepted |
| IF-07 | MOD-08 | in-process | Form a sum, then envelopes and the automatic support summary (DEL-04-02); propose cases | Apply REQ-018 at matching places, sections and axes, using IF-30 for algebraic stress resultants (section 15). Declared envelopes require all operands (REQ-030). The automatic summary lists gaps (REQ-045). Apply DL-73 to deliberately omitted supports in sums and extrema. Solve nothing again. Each combined number identifies its operands, factors and method. Propose only one and minus one. | DEL-04-01 | free | accepted |
| IF-08 | MOD-09 | extension point | The one list of operations | Declared once; applied whole or not at all; each change records author, request and the origin of its values | DEL-05-02 | free | accepted |
| IF-09 | MOD-09 | in-process; kept through crash recovery (DEL-06-02) | The change history: undo, redo, groups for one request | Every change can be undone, whoever made it; one request's changes undo together across model and open rule pack, with author, origin and pending marks | DEL-05-03 | free | accepted |
| IF-10 | MOD-10 | in-process | The setup step's findings, graded | A finding prevents a solve only where the solver's own admission check would refuse it: every check that refuses a solve is that admission check and stays in case solving; the checks that only warn or inform are the audit's, graded by REQ-093; the audit prevents no solve of its own (section 15) | DEL-05-05 | free | accepted |
| IF-11 | MOD-11 | stored format | The library file, hanger hardware included | A file the person controls; values keep their source and exact file version even for identical labels | DEL-06-03 | free; versioned from the first release | accepted |
| IF-12 | MOD-12 | in-process | The rule language and its pure evaluation on an identified draft or saved version | Reads only results and the data the pack names; changes nothing; within or exceeding, never pass or fail | DEL-08-01 | free | accepted |
| IF-13 | MOD-12 | stored format | The rule pack file | A file the person controls. Identify the actual content version even when labels coincide | DEL-08-02 | free; versioned from the first release | accepted |
| IF-14 | MOD-13 | in-process | Hanger sizing request and schedule | SWBPIPE supplies no criterion | DEL-03-10 | free | accepted |
| IF-15 | MOD-14 | stored format | The model file, then the project file (DEL-06-01 changes it to the project file) | The model file reopens to the same model; the project file (DEL-06-01) reopens to the same model and results and holds what REQ-080 says, including exact sources and the comparison bindings of REQ-064 | DEL-06-04 | free; versioned from the first release | accepted |
| IF-16 | MOD-15 | stored format | CAEPIPE 15.10 model batch file, written and read | Follows CAEPIPE 15.10; what cannot be carried is listed by name | CAEPIPE 15.10 format documentation (NI-04) | in step | accepted |
| IF-17 | MOD-15 | stored format | CAEPIPE's printed results file, read | Facts from public documentation and observed format behaviour only. Bind comparisons to the exact solve and case, export and transformation where applicable. Ask on ambiguity and identify the choice | CAEPIPE 15.10 format documentation (NI-04) | in step | accepted |
| IF-18 | MOD-16 | stored format | PCF file, read | Reads what REQ-066 names: the geometry, ends' nominal sizes as labels, supports and ends, four values marked as from the file, every other attribute kept unchanged; what is not brought in is listed by name; no nominal size becomes a dimension and nothing is put in place of a missing value | DEL-09-04 | in step | accepted |
| IF-20 | MOD-17 | stored format | The report PDF | Identifies version, model and solve; says it is not a statement of code compliance | DEL-07-03 | free | accepted |
| IF-22 | MOD-19 | process and runtime boundary | Window to native side: capabilities called with the revision expected; separate model and open pack revisions, read-only views, selection keys and details; pages and arrays; solve progress and outcomes; the assistant's session and changes. Stop targets a session and request regardless of model revision | The window holds no model of its own; what the window sends is checked before it is acted on; an old result is never presented as current. The native close guard covers all acknowledged unsaved work and running solves, even with a clean model. It names what closing the window or quitting would lose | DEL-10-01 | free | accepted |
| IF-29 | MOD-19 | extension point | The one capability list: each capability declared once with which layers may serve it (window command, assistant tool); file acts and provider and key setup for the person only. Either layer may prepare a filtered table. The host supplies the assistant bindings to the list without a dependency from MOD-19 back to MOD-21 or MOD-22 | Commands and tools are served from the list, never declared again; a capability not on the list cannot be called. Each service supplies its own implementation and explicit authority. Reject an absent or conflicting classification or binding | DEL-10-01 | free | accepted |
| IF-23 | MOD-18 | process boundary | Solve request, progress, result or refusal across the worker boundary | Bind the reply to the requested revision and the issuing job. Accept only a complete, valid result within the memory grant. Count child and retained memory toward the 8 GiB. Preserve signed values, states, sources and reasons through publication | DEL-10-01 | free | accepted |
| IF-24 | MOD-20 | cross-repository | The Engine's embedding and tool path at a pinned revision | SWBPIPE pins one revision and changes it deliberately | The Engine commit chosen at DEL-11-01 and rechecked at DEL-11-03 | in step | exists |
| IF-25 | MOD-21 | process and trust boundary | The tool endpoint a harness, or a scripted client, calls | Reaches only what the person has open; makes no file; every change recorded as the assistant's, for its request | DEL-11-01 | free | accepted |
| IF-26 | MOD-22 | network and trust boundary | The connection to the provider, with the key added | Nothing leaves the machine except to the chosen provider; the key never reaches the harness | DEL-11-02 | free | accepted |
| IF-27 | MOD-22 | process and trust boundary | The limits on a harness (sandbox profile) | No shell, no file access of its own, no network but the provider | DEL-11-02 | free | accepted |
| IF-28 | MOD-25 | extension point | Adding a panel to the window | A new panel needs no change to the shell. The shell supplies the current revision and, when requested, the identity of the selected solve. A progress update must not silently switch that selection or make an earlier solve current | DEL-10-06 | free | accepted |

IF-21 of the draft (report sections) is dropped: the report's sections are all
written by DEL-07-03.

## 15. Where the work lands

For each piece of work, the parts it lands in and how:

- **defines:** it publishes one of the part's entries;
- **adds:** it adds files only it writes;
- **changes:** it changes what others also write;
- **removes:** it takes something out.

Using a part is not landing in it. Pieces of work whose output is not product
code land in none.

### Allocation

| Piece of work | Lands in |
| --- | --- |
| DEL-01-01 | none (workspace, build and hosted check; it makes each part's build unit empty, with its declared dependencies, and moves none of the part's code) |
| DEL-01-02 | none (checks) |
| DEL-01-03 | none (checks) |
| DEL-01-04 | none (test runner) |
| DEL-01-05 | none (checks) |
| DEL-01-06 | none (removes the earlier version's code, which is outside the new structure) |
| DEL-01-07 | none (hosted checks and trials) |
| DEL-01-08 | none (source checks) |
| DEL-01-09 | none (advisory coverage reports) |
| DEL-01-10 | none (change, ownership and review checks) |
| DEL-02-01 | none (reference data, the translator, and the list of misses the owner has let stand) |
| DEL-02-02 | none (reference data) |
| DEL-02-03 | none (reference data) |
| DEL-02-04 | none (reference data) |
| DEL-02-05 | none (reference data) |
| DEL-03-01 | MOD-01 adds, defines IF-01; MOD-02 adds; MOD-03 adds, defines IF-03; MOD-04 adds; MOD-05 adds; MOD-06 adds; MOD-07 adds, defines IF-06; MOD-08 adds |
| DEL-03-02 | MOD-02 removes (test readers); MOD-03 changes, removes; MOD-07 changes, removes (test switches in both, then D-4 removed after measurement, the full-span correction brought forward under DL-74 and the remaining ordinary kernel corrections between steps (a) and (b)) |
| DEL-03-03 | MOD-03 changes (the nonlinear solve loop); MOD-07 changes; MOD-09 adds (through IF-08); MOD-19 adds (through IF-29) |
| DEL-03-04 | MOD-03 changes; MOD-07 changes |
| DEL-03-05 | MOD-03 changes (the nonlinear solve loop); MOD-07 changes; MOD-09 adds (through IF-08); MOD-04 adds (through IF-05) |
| DEL-03-06 | MOD-03 changes (the nonlinear solve loop); MOD-07 changes; MOD-09 adds (through IF-08) |
| DEL-03-07 | MOD-05 changes, defines IF-31; MOD-07 changes (load generation moves out); MOD-09 adds (through IF-08); MOD-19 adds (the self-weight plan's test, D-9) |
| DEL-03-08 | MOD-06 changes, defines IF-30; MOD-03 changes (the bend maximum moves out), removes (the arc certificate's arithmetic the bend maximum used); MOD-07 changes (stress quantities move out); MOD-04 adds (through IF-05) |
| DEL-03-09 | MOD-07 changes (including the ordinary geometry findings at the public entry); MOD-03 changes (diagnostics); MOD-05 changes (load findings); MOD-04 adds (through IF-05) |
| DEL-03-10 | MOD-13 adds, defines IF-14; MOD-09 adds (through IF-08); MOD-04 adds (through IF-05); MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-03-11 | MOD-07 changes; MOD-02 changes (pressure-free route and readers isolated for tests) |
| DEL-03-12 | MOD-03 removes; MOD-07 removes; MOD-05 changes (the load pushes become plain); MOD-04 removes (P-35a's verifiers); MOD-08 changes (restore the dependency, D-2) |
| DEL-03-13 | MOD-03 changes (the gate that refuses an inclined direction on the exact route, `restraint_basis.rs:456`, and one residual correction at a recurring dense contact boundary under prescribed motion); MOD-07 changes |
| DEL-03-14 | MOD-07 changes (the admission check: it refuses a model with an unclassified component or an undefined support, and run alone gives every refusal a solve makes from the model and its cases) |
| DEL-03-15 | MOD-03 changes (large-system conditioning and bend geometry, recheck the short-span and range corrections) |
| DEL-04-01 | MOD-08 changes, defines IF-07; MOD-07 changes (combination forming moves out); MOD-02 removes the interim sum request if present; MOD-18 removes the interim worker dispatch if present; MOD-09 adds (through IF-08); MOD-19 changes (after a solve, dispatch through IF-07 for the three sums and their reasons for refusal) |
| DEL-04-02 | MOD-08 changes; MOD-04 adds (through IF-05); MOD-09 adds (through IF-08); MOD-19 changes (dispatch and read envelopes) |
| DEL-04-03 | MOD-08 changes; MOD-09 adds (through IF-08); MOD-19 adds (through IF-29) |
| DEL-05-01 | MOD-02 changes, defines IF-02 (with the records' validator, moved from the operation engine); MOD-07 changes (the records move out) |
| DEL-05-02 | MOD-09 adds, defines IF-08 |
| DEL-05-03 | MOD-09 changes, defines IF-09; MOD-19 adds (through IF-29) |
| DEL-05-04 | MOD-09 changes (the transform takes every kind of component, an operation can expand into existing ones, and the history names such a step), adds (through IF-08); MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-05-05 | MOD-10 adds, defines IF-10; MOD-07 changes (its model checks that only warn or inform move out); MOD-09 adds (through IF-08); MOD-19 adds (through IF-29); MOD-24 changes (a missing value reported in place in the layout table); MOD-25 adds (through IF-28), changes (a missing value reported in place in the forms) |
| DEL-06-01 | MOD-14 changes; MOD-04 changes (IF-04's reader also reads rows the project store keeps); MOD-19 adds (through IF-29), changes (the open session holds a project); MOD-25 adds (through IF-28), changes (the model file's panels, which DEL-06-04 moves; the Results panel's notice of recorded solves and where to read them in History) |
| DEL-06-02 | MOD-14 changes; MOD-19 adds (through IF-29), changes (every act that writes over a file keeps a backup through MOD-14 first); MOD-25 adds (through IF-28) |
| DEL-06-03 | MOD-11 adds, defines IF-11; MOD-09 changes (library apply moves out); MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-06-04 | MOD-14 adds, defines IF-15; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28; the model file's panels) |
| DEL-07-01 | MOD-04 changes, defines IF-04, IF-05, IF-19; MOD-19 changes (bind IF-04 to publication, job storage and IF-22), adds (through IF-29, prepare a table and save CSV); MOD-25 adds (through IF-28; the carried results table) |
| DEL-07-02 | MOD-04 changes (support tables); MOD-25 adds (through IF-28), changes (the carried results table) |
| DEL-07-03 | MOD-17 adds, defines IF-20; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-08-01 | MOD-12 adds, defines IF-12; MOD-04 changes (IF-04's reader gives the warnings each held solve stores, by case; each declaration in IF-05 says whether its kind can be negative; the reader's rounding and CSV line serve the stress and ratio table too); MOD-07 adds (a test of its own for kinds that cannot be negative, including in combinations); MOD-09 adds (through IF-08, pack edits in IF-09); MOD-19 adds (through IF-29), changes (the open session holds the working rule pack, and a reading can read it; the writer of a new CSV file takes more than one table); MOD-21 changes (the name of the session's type, and the note on paged answers said once for all tools); MOD-25 adds (through IF-28) |
| DEL-08-02 | MOD-12 changes, defines IF-13; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-09-01 | MOD-15 adds; MOD-14 changes; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-09-02 | MOD-15 changes; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-09-03 | MOD-15 changes; MOD-04 adds (through IF-05); MOD-14 changes; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-09-04 | MOD-16 adds, defines IF-18; MOD-09 adds (through IF-08); MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-10-01 | MOD-19 adds, defines IF-22, IF-29 and supplies shared dispatch and result publication; MOD-18 adds, defines IF-23 |
| DEL-10-02 | MOD-24 adds |
| DEL-10-03 | MOD-23 adds (with the view's binding of the selection it is given) |
| DEL-10-04 | MOD-24 adds (the tables that list the model by kind); MOD-25 changes |
| DEL-10-05 | MOD-25 adds (through IF-28), changes (the case and load forms DEL-10-08 moves, and the two controls in them that enter a load) |
| DEL-10-06 | MOD-25 adds, defines IF-28 and supplies the shared workspace and panel lifecycle |
| DEL-10-07 | none (measurement) |
| DEL-10-08 | MOD-19 changes; MOD-24 changes; MOD-25 changes |
| DEL-10-09 | MOD-19 changes; MOD-09 removes (its browser build); MOD-05 removes (the self-weight plan's browser build) |
| DEL-10-10 | MOD-25 adds (through IF-28) |
| DEL-11-01 | MOD-21 adds, defines IF-25; MOD-20 changes (the pinned revision) |
| DEL-11-02 | MOD-22 adds, defines IF-26, IF-27; MOD-19 changes (a memory reservation for the assistant host), adds (through IF-29, configure provider and key); MOD-21 changes (what the assistant host needs from the tools) |
| DEL-11-03 | MOD-22 changes; MOD-20 rechecks the pinned revision and changes it if needed; MOD-19 adds (through IF-29); MOD-25 adds (through IF-28), changes (the starting of a session in the conversation panel) |
| DEL-11-04 | MOD-21 changes (calls refused after Stop, and a session's ending with its reason); MOD-19 adds (through IF-29); MOD-25 adds (through IF-28) |
| DEL-12-01 | MOD-19 changes (packaging, signing and notarization) |
| DEL-12-02 | none (documentation) |
| DEL-12-03 | none (documentation) |
| DEL-12-04 | none (criteria and scoring) |
| DEL-12-05 | none (measurement) |

**Parts that several pieces of work change, and their treatment.** A part
that more than one piece of work changes is contended: they would write the
same code. Treatments:

- **MOD-02 Model records: one definition, then an order.** MOD-02 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-02 > DEL-04-01. The last step concerns only the interim solve adapter if present. DEL-05-01
  defines every field the accepted requirements name, including:
  - which way is up, visible in the model. Preserve an established import
    convention and ask if the direction is needed and missing. Use it
    consistently for gravity, elevation, local axes and exchange.
    Changing up leaves the entered geometry in place and identifies
    affected loads;
  - a single bare-pipe weight basis, with source, distinguishing mass
    from force per length and recording the conversion used. Choose
    explicitly between conflicting imported and section-derived weights;
  - the test case's pressure, contents and temperature where relevant.
    Each may explicitly reuse a value. No dummy operating condition,
    assumed water or temperature, or automatic locking;
  - per-case support behaviour;
  - marking a case for snubbers and the loads a snubber resists;
  - a wind profile, and lining and coating;
  - combination factors and kinds, envelopes and categories;
  - a bend's flexibility factor in each plane (DL-42);
  - findings marked as intended;
  - source notes and labels;
  - each value's origin (entered by the person or assistant, carried from
    the row above, imported, proposed, or taken from a library file and
    version). Record authorship separately. A value the assistant takes
    from a library or proposal keeps that origin. Store the pending mark
    with the value. Only the person changing or confirming it clears the
    mark. Confirmation keeps the origin and is recorded beside it;
  - attributes kept from an imported file, held as kept and unchangeable
    (only import supplies them. DEL-05-02 preserves them and their source
    in place and on both parts of a split. A new, copied or repeated part
    gets none. Deletion removes them with the record and undo restores them,
    for the assistant as for the person);
  - an imported component the import could not classify, held as
    unclassified, and an imported support, held as not yet defined.

  DEL-05-01 adapts P-24's scientific binary64 form for all engineering
  numbers, factors included. Check integer fields exactly against their
  declarations from the input text before any rounding, including at the
  window and tool boundaries. Neither the old 2^53 gate nor incidental
  parser limits define the product. A new limit goes to the owner (CON-09).
  Check canonical bytes and hashes on old inputs in the common domain,
  trace every difference and check each consumer, including identity,
  result binding, reopening, sizing and the runner. DEL-10-09 checks both
  captured profiles byte for byte on their shared domain. The old checked
  refusal is evidence only. Report any other discrepancy. The earlier
  receipt path remains available solely for comparison through measurement
  and goes at DEL-03-02 step (b). Keep old evidence readable without a second product form.

  The one validator of what a valid model is (the earlier version's document
  validator, in its operation engine) is placed here by DEL-05-01, and every
  opening and every change calls it.

  Later pieces of work use these fields; they do not add them. A field found
  wrong by a later piece of work is changed by it, after DEL-05-01, one such
  change at a time in the order of the phases, each carrying CON-01 and the
  expected values. The order is given at the head of this item.
- **MOD-03 Solver kernel: an order, held to CON-01 at each step.** The listed order places DEL-03-02's measurement and removals. DL-74 brings only its full-span uniform end actions forward as a repair of main after DEL-03-11 and before DEL-03-13. The repair changes no MOD-07 product code. MOD-03 order: DEL-03-01 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-15 > DEL-03-09 > DEL-03-03 > DEL-03-08 > DEL-03-04 > DEL-03-05 > DEL-03-06
- **MOD-07 Case solving: an order, and a cost for the owner to accept.** It is the serial spine of the mechanics. It is built by DEL-03-01 and then changed by fifteen pieces of work, one at a time, each held to CON-01 before the next starts (fourteen when the owner accepted it at the third checkpoint; DEL-03-14 was split from DEL-05-05 after, DL-49). DEL-03-11 separates the second route. DEL-03-02 takes it out after measurement, before the first of the five steps on the kept route. MOD-07 order: DEL-03-01 > DEL-05-01 > DEL-03-11 > DEL-03-13 > DEL-03-02 > DEL-03-12 > DEL-03-09 > DEL-03-03 > DEL-03-07 > DEL-03-08 > DEL-04-01 > DEL-03-04 > DEL-03-05 > DEL-03-06 > DEL-03-14 > DEL-05-05
  DEL-08-01 adds only a test of its own. It changes no solver code.
- **MOD-05 Loads:** MOD-05 order: DEL-03-01 > DEL-10-09 > DEL-03-12 > DEL-03-09 > DEL-03-07
- **MOD-04 Result records and reader:** MOD-04 order: DEL-03-01 > DEL-07-01 > DEL-03-12 > DEL-07-02
  The reader's files, order: DEL-07-01 > DEL-06-01 > DEL-08-01 > DEL-07-02. Neither DEL-06-01 nor DEL-08-01 shares a file with DEL-03-12.
- **MOD-06 Stress recovery:** MOD-06 order: DEL-03-01 > DEL-03-08
- **MOD-08 Combinations:** MOD-08 order: DEL-03-01 > DEL-03-12 > DEL-04-01 > DEL-04-02 > DEL-04-03
- **MOD-09 Operations and history:** MOD-09 order: DEL-05-02 > DEL-05-03 > DEL-10-09 > DEL-05-04 > DEL-06-03
- **MOD-12 Rules:** MOD-12 order: DEL-08-01 > DEL-08-02
- **MOD-14 Project store:** MOD-14 order: DEL-06-04 > DEL-06-01 > DEL-06-02 > DEL-09-01 > DEL-09-03
- **MOD-15 CAEPIPE exchange:** MOD-15 order: DEL-09-01 > DEL-09-02 > DEL-09-03
- **MOD-18 Solve process:** MOD-18 order: DEL-10-01 > DEL-04-01.
  DEL-10-01 owns the protocol and enforces the worker grant. The later
  change removes any interim sum dispatch. Review that change against
  IF-23 with PKG-10. MOD-18 still depends only on MOD-07.
- **MOD-19 Application core:** keep one session and one public client.
  Four decisions meet here. The session owns revisions, currency and the
  close guard, using MOD-09 for history. Capability dispatch checks who
  may call what. Solve coordination owns the job, reservation and binding
  of the reply to the solved state. File coordination checks
  the person's choice and authorizes each file act, using MOD-14 for
  model and project storage.
  The core, order: DEL-10-01 > DEL-10-09 > DEL-10-08 > DEL-12-01.
  Result publication and formation, order: DEL-10-01 > DEL-07-01 > DEL-04-01 > DEL-04-02.
  Memory for the assistant host, order: DEL-10-01 > DEL-11-02.
  The working rule pack and CSV writer, order: DEL-10-01 > DEL-07-01 > DEL-08-01.
  DEL-10-01 supplies the session and DEL-07-01 the CSV writer.
  File acts, order: DEL-10-01 > DEL-06-01 > DEL-06-02. These orders share the
  session. Keep their changes in separate files where possible.
  DEL-04-01 uses the solved snapshot and DEL-06-02 protects file
  replacement. Neither needs the other's implementation. Keep solve
  dispatch independent of file replacement. If they need a common
  session change, land and check that provider change first. Integrate
  edits to the same code one at a time and repeat affected checks on
  the combined tree. Independent additions need no place in those orders.
- **MOD-20 Chirality Engine pin:** MOD-20 order: DEL-11-01 > DEL-11-03
- **MOD-21 Assistant tools:** MOD-21 order: DEL-11-01 > DEL-08-01 > DEL-11-02 > DEL-11-04
- **MOD-22 Assistant host:** MOD-22 order: DEL-11-02 > DEL-11-03
- **MOD-24 Tables:** one order for each table. The layout table, order: DEL-10-02 > DEL-10-08 > DEL-05-05.
  The engineering table, order: DEL-10-04 > DEL-10-08. DEL-10-04 supplies
  direct edits by kind through IF-22. DEL-10-08 completes the remaining
  native adapters and keeps those edits working.
- **MOD-25 Window shell:** one order for each group of files that several
  pieces of work change, so that panels that share no file wait on no other.
  The shell, order: DEL-10-06 > DEL-10-04 > DEL-10-08. The carried results
  table, order: DEL-07-01 > DEL-06-01 > DEL-07-02. DEL-06-01 changes only
  the notice of recorded solves in Results (DL-87). The model file's panels,
  order: DEL-06-04 > DEL-06-01.
  The forms, order: DEL-10-08 > DEL-10-05 > DEL-05-05. DEL-10-08 removes
  the load prefill at the move. DEL-10-05 retests the changed forms.
  The conversation panel, order: DEL-11-04 > DEL-11-03.
  DEL-10-06 owns mounting the view and tables and passing solve identity
  and revision changes to panels. A change to that shared behaviour
  precedes the panel that needs it and is tested with existing panels. DEL-10-04 owns shared selection.
  Keep panel content and registration in the panel's own files.

In phase 2 DEL-10-01 publishes the selection keys in IF-22. The shell
passes them to the view and tables and receives selections back. Test
with stand-ins until DEL-10-04 wires the shared selection. Neither the
view nor the tables import the shell's selection state.

**Work in the open session.** DEL-10-01 holds separate revisions in IF-22.
DEL-05-03 groups edits across documents in IF-09. DEL-08-01 adds pack
edits there through IF-08 and IF-29, with the same attribution, confirmation
and undo as model edits. The native side supplies the working pack to IF-12
for read-only evaluation. DEL-08-02 saves only at the person's request.
DEL-06-01 records the exact source version for each outcome or library
value, distinguishing unsaved drafts. DEL-06-02 recovers all acknowledged
work, including drafts, history, imports, exports and recorded solves, even
when the model has no unsaved edit. Each later writer uses the same guard
and recovery and shows it on its own additions.

**Combining results (DEL-04-01).** Match the node or member, station,
side, section and axes. Apply each factor first. For an algebraic sum,
combine signed components and signed stresses, then form resultants.
MOD-08 calls MOD-06 through IF-30 with the combined moments and shear
forces for bending with and without intensification and for shear. For
absolute sums and square roots of sums of squares, combine each reported
quantity independently, including each total and resultant. In every
method find the maximum and its place from the combined values along
the member, including both sides of jumps. The operand peaks and
sample stations alone do not suffice. Use IF-04 and IF-05 without solving
again or copying stress formulas.

**Interim sums.** DL-72 allocates removal only. It grants no authority to
introduce an interim sum path. D-3 permits the existing dependency and
does not authorize another change to case solving. Before adopting such
a path, name its introducing work in Allocation, place each change in the
orders of MOD-02, MOD-07, MOD-18 and MOD-19, and reconcile the scopes,
needs, paths and checks. An introduction must include checks with
DEL-03-11 and DEL-03-13 at route changes and with DEL-03-02 and
DEL-03-12 at measurement and each removal. Compare signed case and
sum readings, omissions and reasons without relying on the machinery
being removed. Extending the accepted MOD-07 order requires
the owner's decision. Until then keep that work out of integration.

If separately authorized, record temporary Rust definitions on D-3 when
introduced, including the adapter in MOD-02 and the worker in MOD-18.
Use named definitions in shared crate files. Check inline calls,
fields, re-exports and MOD-19's publication of rows and reasons
separately. A permanent type or function that carries one temporary
field or call must survive removal of that field or call. Preserve the required
results and refusals through route changes and removal of certifying
machinery. The interim path cannot establish IF-07.

DEL-04-01 first transfers the supported calculation to IF-07. Close D-3
with the removal of the interim request, worker call and sum publication
path. Compare like-for-like results before extending the methods and
operands. Keep case results byte-identical. Check intended differences
in sums against REQ-018 and independent values. Use the combination
records of the solved state and account for working memory wherever
formation runs. MOD-19 and the runner call IF-07 without another solve.

**Weights and balance (REQ-094).** DEL-05-05 uses IF-31 for weight and
centre of gravity of the empty system, with each operating condition's
contents and with the test contents.
DEL-03-09 records the applied side of the balance as part of each solved
case through IF-06 and IF-05. DEL-03-07 feeds the completed load generation
into that same record. Include point and eccentric loads, counting each
physical load once even when represented by equivalent nodal loads.
DEL-07-02 reads that solve, model state and case through IF-04. Show both
force sums in model axes and both moment sums about one stated point.
Include each force's moment about that point and each couple once. Keep the applied sum with its solve.
Never reconstruct it from the reactions or the current model.

**The admission check and the audit, stated once.** Every check that
refuses a solve is the solver's own admission check. It stays in case
solving (MOD-07), which publishes it in IF-06 for the audit to read, and DEL-03-14
adds to it the refusal of a model with an unclassified component or an
undefined support (REQ-066). Every check that only warns or informs goes to
the audit (MOD-10) with REQ-093's grades: that is what "its model checks
move out" means for DEL-05-05. The audit shows the admission check's
refusals as items that prevent a solve and prevents no solve of its own
(IF-10). The definition is "refuses a solve": a refusal is what a solve
decides from the model and its cases before it solves, the dense memory
guard included, since it is decided from the model's size and the person
should see it before a solve. An end met only while solving, such as a
singular system or a support loop that does not settle, is an outcome, not a
refusal. As a count at `a47e75ffc9` only: the solver's `validation.rs` and
`topology.rs` raise findings at 45 places graded blocking, 16 graded as
warnings and 2 as information, and the solver's other refusals, in its
`lib.rs` and its load generation, are admission checks too. The earlier
version runs part of that check alone, without solving: the refusals before
a stiffness is formed and those of its load generation function, refusing
nothing a solve admits. The refusals a solve makes later from the model and
its cases do not run alone there; pressure preparation, basis resolution and
load application are examples, and DEL-03-14 lists them all from the code.
DEL-03-01 moves the part that runs alone and publishes it in IF-06; DEL-03-14
brings the rest in, so that from then on the check run alone gives exactly
the refusals a solve gives, and the setup step can list everything the model
still needs before it can be solved (REQ-004). The earlier operation engine's on-demand model checks, which read
that part together with the document validator, are not carried: the audit
gives that reading.

**Adding through a published entry.**

Additions through an extension point (IF-05, IF-08, IF-28, IF-29) are not
contention. Each is relied on by many later pieces of work, so the piece of
work that defines it shows a second, synthetic addition in its own check.

Count an addition as independent only if it writes its own files and
leaves shared code alone. Regenerate derived files. A shared edit is a
change even when the same pull request also adds a declaration. Identify
the supplier and examine its change separately before relying on the
addition.

DEL-10-01 supplies the reusable registration, authorization and dispatch
mechanism once. Complete the provider on the existing core with the
native replacements already landed by DEL-10-09. Rerun the checks of
those replacements and both callers before integrating dependent
services. This does not wait for DEL-10-09's later window demonstration.

Each new IF-29 service brings its implementation and declaration together.
It adds no name, exception or branch to shared code. Reject a binding
that disagrees with the declaration. A missing classification must never
grant assistant access. Check authority before
invoking a handler or chooser. Exercise a new read and a person-only
file act without a path argument through both callers. Show this mechanism
working before adding table preparation and CSV saving (DEL-07-01) or
opening and saving models (DEL-06-04). Apply the same test to later
additions. Operations added through IF-08 need no second declaration.
The host binds the tools at startup without a reverse dependency on the
tools or host.

**Publishing a solve.** DEL-10-01 supplies IF-23, the publication
hook in MOD-19 and the job and reservation checks. MOD-18 calls the
hook inside the child under its grant. DEL-07-01 supplies the IF-04
representation and reader in MOD-04. It changes MOD-19 to encode and
receive that representation, attach it to the checked job and serve
its pages and arrays through IF-22. This binding is a shared change,
separate from the IF-29 additions. Examine it against IF-22 and IF-23
in the same review. Check the frame against the job and its reservation
before exposing any page or array. Never rebind a retained result to a
different model. Test a wrong revision, a damaged or oversized reply and
a valid older solve. Hold each result once. A failed publication releases
its reservation without displacing another solve.

**Numerical changes.** Run DEL-02-01's CON-01 comparison and CON-02
references through every changed path that can affect the values, states or
their interpretation, for every case it can affect. This includes:

- model records (MOD-02);
- the solver kernel (MOD-03);
- result records and the reader (MOD-04), including the native replacement
  of browser reads (DEL-10-09);
- loads (MOD-05);
- stress recovery (MOD-06);
- case solving (MOD-07);
- the solve process and how it publishes results (MOD-18; DEL-10-01),
  including the application hook, job storage and binding to the reader
  (MOD-19, DEL-10-01 and DEL-07-01);
- the project file, which saves and reads results (MOD-14; DEL-06-01);
- hanger sizing, which builds solves from the model (DEL-03-10).

For the model file (DEL-06-04), check model identity and solve from the
reopened inputs. Only the project file stores results. For a presentation,
check what is shown against the reader, including identity, sign, state,
axes, location, units, conversion and stated rounding. DEL-07-03 reads
the finished PDF independently for this comparison. Packaging alone needs
the installed solve, not a new numerical comparison. A numerical change
in any of these paths carries both comparisons.

Combinations are not part of CON-01's test. A piece of work that changes how
they are formed or read (MOD-08; DEL-07-01, DEL-07-02) carries their
independent expected values instead.

**What CON-01 releases.** Where a requirement changes what is computed, or
overturns a refusal (CON-09), the recorded result it changes, and only that,
no longer binds. The piece of work names each such result (the quantity, the
case and the requirement) and shows its new value against independent
expected values. Every other value and support state in the same case stays
held. A quantity the earlier version did not give for a case is not in its
record; it is held to expected values only. No result is released in advance.

- DEL-03-04 settles from the model and the reference, before looking at
  differences, whether motion is physically confined to one direction.
  Keep one-dimensional friction there. Otherwise use one resultant in the
  plane. DEL-02-03 supplies independent values for each actual change.
- DEL-03-08 keeps the wall membrane stress Nw/As with its old meaning and
  checks that it still agrees. Give the axial part without pressure,
  longitudinal pressure stress and their sum separately (REQ-044), counting
  pressure once. No axial release is expected. DEL-02-04 supplies the
  independent values, including for any actual release here.
- The piece making a change identifies the evidence needed for each result
  before claiming agreement. Obtain that evidence without product code,
  only where needed. Bring any uncovered value or changed support state
  to the owner. The check stays unmet meanwhile. No state is released.

Hold newly available results to their independent expected values. This
releases nothing recorded. DEL-03-09 returns cases once withheld when another
failed and applies the kernel's geometry at the public entry. DEL-03-12
admits a point load inside a span, once refused, with its expected values
from DEL-02-04. Of the sixteen direct inputs named in DEL-03-01 VER-005,
DEL-03-02 resolves the eleven RF-RANGE inputs before step (b). The 29
requests behind the number gate exercise the same ordinary calculations.
The main repair in DL-74 corrects only the full-span uniform end
forces and moments before DEL-03-13. The two independent DEL-02-04 cancellation
comparisons must precede any correction affecting either calculation.
Preserve the old end actions in D-4 replay. After measurement, its report
and referrals, D-4 removal and step (a), correct short spans, range
and skew in separate changes. Recheck the full-span correction then.
Keep each change subject to both comparisons. Measure every case that
used source recovery with all remaining certifying contributions
disabled. Compare step (b) itself bit for bit against the ordinary
typed result immediately before removal. DEL-03-15 rechecks the eleven and completes the four large
systems and the bend. Its additional controls distinguish a diameter
with a defined plane and side from an overlong chord. DEL-03-03 also
releases nothing. A support held in a test case already gave no movement and no cold load in the earlier
version, as a locked support does, so its recorded values stay held.

**Checks for changes (DL-54, amended by DL-71).** DEL-01-10 supplies
the committed change and the source history for planned moves. DEL-01-08
uses both for hygiene and informs the review report. DEL-01-02 selects
tests using the build graph and declared inputs. DEL-01-07 exercises
the required checks. DEL-01-09 supplies coverage information to reviewers.

Use the complete change for safety, ownership, review and test selection.
Only source hygiene discounts unchanged lines on a verified move. Every
edit still counts. The history, build, generated-file and numerical checks
stand, including DEL-03-01's examination of every moved hunk.

**Shared things outside the product.** They are not parts of the product, but
many pieces of work touch them:

- **The workspace:** its members are declared by pattern (DEL-01-01), so new
  build units do not edit a shared list. Lockfiles are regenerated by their
  tools, never merged by hand.
- **Reference data:** where the earlier version solved a request for a
  package, the captured request is the reference, and its model in the
  rebuilt format is generated by DEL-02-01's translator, checked
  against the translator by DEL-01-02. A change to the model records updates
  the translator, not every package. The earlier version's results are
  captured once (DEL-02-01); capturing them again is a change to reference
  data (`AGENTS.md`, Verification). The packages the earlier version never
  solved, and the benchmarks that call the solver's parts directly, keep
  their own inputs (DEL-02-02).
- **Unmet independent expectations (DL-66).** Apply DEL-02-01’s comparison
  in full. An unmet expectation stays unmet for the product. A change may
  proceed with an inherited miss only on proof that it preserves the exact
  answer, or under an explicit owner decision recorded in DEL-02-01’s list.
  Only the owner adds or removes a standing entry. The list remains empty.
  The following rule governs the change verdict where an earlier scope
  refers to that list. All specific duties to correct a result, satisfy a
  reference, report a cause or demonstrate release readiness still apply.
  - Compare fresh executions on the same platform, compiler and profile,
    with separate sources and targets. Match reference, request, case or
    combination, entry, quantity, SI unit and criterion. Require the same
    final support state. Require identical values at publication, in
    their original units, before rounding or conversion to SI. Compare
    each contributing quantity for a derived reading. Also require the
    same SI value used to judge the criterion. Compare binary64 values
    bit for bit, including signed zero. Two different publications may
    round to the same SI value. A missing source, an unchanged error alone
    or a smaller error that still misses gives no such proof. A new or larger miss, a lost
    result or case, a failed CON-01 check or missing evidence always stops
    the change. Publish both values in the comparison and keep the product
    verdict separate. No earlier answers are added to the repository.
  - The change check runs the independent comparisons on the actual change
    base and head and CON-01 on the candidate. Bind the input and quantity
    population independently of success on either side. On the initial
    transfer alone, the base has empty solver units. The hosted check
    detects regressions since the first moved build with the kernel and
    load bindings, data-only hint rule, pressure accumulator and pinned
    dependencies in place, `4fb5dfe376ca6f7349e9b274016225e30ce38912`.
    This commit must be in the change. Never use it once the base has
    a populated solver. It cannot establish fidelity to the earlier
    version. For that proof the author and independent reviewer must each
    compare both that commit and the proposed head directly with a fresh
    `a47e75ffc9` build locally. Any divergence in a missed set or
    publication on either leg stops the transfer. No author-selected
    replacement or single build can earn credit. Later changes may
    resolve a miss by meeting its criterion. Exact preservation cannot
    discharge an assigned repair, release duty or first measurement.
  - Try each direct input at its own entry, including existing applicable
    alternate entries. Missing results of a solved case always fail.
    A direct fixture which cannot form on either side has no numerical
    result to compare. It earns no exception or accuracy credit. Only
    the sixteen direct inputs named by DEL-03-01 VER-005 can carry this
    status. Compare every attempted entry, original input, unavailable
    quantity, unit and refusal detail. Require a named next examination
    and an assigned correction in the kernel order before completing the
    move. An examination alone is no repair. Test every newly obtainable
    quantity on first availability. A miss on it is new. A changed stop
    requires renewed examination. No earlier refusal establishes a limit.
- **The command-line runner:** a piece of work that removes or changes what
  the runner binds or tests changes the runner's bindings and tests in the
  same pull request. DEL-03-02 puts its test driver in `product/runner/`.
  Test-only switches at the certifying sites in case solving and the kernel
  disable every such contribution, including on replay and at direct
  entries. Show that none supplies a value. Remove each switch with its site.
- **The real-window runner:** DEL-01-04 reads `ScopeLedger.csv` and
  `Deliverables.csv`. For every PRD requirement each IN item needs a
  passing step that names it, exercises it in the product's window,
  observes its outcome and fails when that outcome is made false. Steps
  from different pieces count together. The piece exposing the behaviour
  writes the step, including for native work (for example DEL-07-02 shows
  support states and stress parts, DEL-10-08 shows a stale result). The
  package's integration owner supplies any step spanning pieces. Independent
  numerical and other checks still apply. A missing assignment goes to
  Agent 0. A requirement without items or without a window demonstration
  stays on the report and goes to the owner. DEL-12-05 independently checks
  the coverage and runs the complete set.

## 16. How each piece of work will be known done, and the thin path

### Examination and Integrated Path

**Each piece of work.** "Cheap" means the check is quick enough to run on
every change while the work is under way. After DEL-03-02's measurement
before removal, every piece of work that first makes a carried reference
solvable, or first gives one of its values without the certifying
machinery, measures it against CON-02's rule, reports its
largest use of the rule, and brings to the owner first, with the cause, a
result beyond the share of it that CON-02 names, a support state that differs
from the solve with the machinery where there is one (for a request of the
bound set, the earlier version's recorded state, DEL-02-01; where there is
none, the report says so), and a final combination of states the reference
does not admit (CON-02). A carried or new reference is credited with
showing a physical effect only by a case in which leaving the effect out
changes at least one compared response by at least a hundred times the
error CON-02 allows for it; DEL-02-02 names which carried references show
which effect. Section 15's comparisons and list of misses apply throughout.
Compare support states before and after every removal, including D-4 and
D-2, and bring any change to the owner first with its cause.

**Operating-condition preview.** DEL-10-09 keeps the browser answers at
`a47e75ffc9` as fixed controls. Compare the native preview on the same
inputs, translating records where needed without changing their meaning.
Recheck whenever a change can affect the preview, including DEL-03-13
(condition uses on the exact route, REQ-012), DEL-03-02
(step (b), the old number gate, CON-09) and DEL-03-03 (temperature range,
per-case pressure and contents, REQ-012 and CON-09). For every change
of answer, name the input, both answers and the requirement that changes
it. An unexplained difference fails.
Check the preview against the solve's current condition resolution, including
generated loads, exposure and refusals. Unaffected answers must still match
the captures. Resolution alone does not show that a case solves.

**Independent values in phase 3 (DEL-02-04).** Land each set with its own
generator and reproducible check before the mechanics it tests (DL-14).
Land the concentrated and distributed 1e80 cancellation comparisons
first, before the first change that affects them between DEL-03-02
steps (a) and (b).
Then supply the point load inside a span, including a shear-deformable
member, before DEL-03-12 lifts that refusal. Supply all remaining sets
in phase 3 before their respective consumers, including the separate large-factor combination for DEL-04-01.
DEL-02-04 is complete only when all sets pass.

**The earlier number gate.** DEL-02-01 inventories the raw requests before
typed capture can lose a refusal. Keep the frozen sources, including
`rt_a3_constant_effort` case 10, combination 8 (zero-based). Retire only
the obsolete gate expectations. DEL-03-02 step (b) replaces receipt parsing
on the solve and admission paths. Before (b), test the same models as
typed requests. Correct the ordinary calculations they require and
check both companions. Include every source-recovered request in a
separate comparison with the typed path. Trace the difference from the
base at every change. The original typed answer on the r1e-12 pinned
skew control misses four rotations that source recovery supplies.
Correct the shared cause before exposing that answer. Repeat the numerical checks with the remaining
certifying contributions disabled. These typed trials cannot establish
that the original numbers pass the parser. After (b) exercise the 29 J7 refusals in `t3_r1`
(19 range, 10 cancellation) through both value and typed entries, checking
every applicable independent expectation among the 2,007 source rows.
Report missing comparisons and actual outcomes. Admission alone proves
no number. DEL-03-10 applies the same input rule at hanger sizing.
DEL-04-01 exercises `2^53*A - 2^53*B` under REQ-018 against DEL-02-04's
independent nonzero answer, with a cancellation control whose lost
residual fails the rule. The original ten alone cannot show that.

| Piece of work | Check expected to show it done | What it observes | Cheap |
| --- | --- | --- | --- |
| DEL-01-01 | Build of every part on macOS Apple silicon, an empty build unit for every part of section 13 but the external Chirality Engine (MOD-20) with its declared dependencies standing before any code of it moves; `harness` runs the new structure's checks and no longer the earlier version's; the earlier document and test reads, jobs and stale cache keys retired before the first move, live checks still running | build; hosted check | yes |
| DEL-01-02 | Run the affected suites and external readers under DL-88. Exercise a real transitive failure in the full run and a required direct or data consumer in the pull request. Reject a missed consumer, a stale generator and an unsupported skip. | selected tests and generator comparison | yes |
| DEL-01-03 | Resolve native and window dependencies. Reject a forbidden dependency, a cycle, joined roots, a missing unit and a foreign implementation compiled as local code. Allow loads to use the kernel and model records. Refuse either dependency from the kernel to loads or model records. Check the separate self-weight plan and all recorded paths through each transition | resolved graphs, compiler inputs, source paths and live departures | yes |
| DEL-01-04 | A synthetic step runs in a real application window built for the purpose, through a hook in the earlier application's form, and the scripted client's tool call reaches a stub tool; every requirement of the PRD with no step that exercises it, observes its outcome, has run and passed in a real window, and is shown to fail when that outcome is made false is reported by name; a requirement shared across native and window pieces stays until all its IN items have passing steps (section 15), shown by dropping one step, by a step that merely names the item and by an unassigned requirement; a step can quit SWBPIPE, end it abruptly as a crash would, start it again in a fresh process and go on | runner output | yes |
| DEL-01-05 | Planted protected text, private data, CAEPIPE evaluation text and credential-shaped text (a provider key's form, a private-key block, a token) are each refused, the credential scan `harness` already runs adopted as this piece's; locally before push and on the host, a credential in a commit message or intermediate content is caught even when absent at the head | scan results | yes |
| DEL-01-06 | No new part imports the earlier version's code; each carried part's history reaches its old location; what the account gives this piece to remove is gone, code, data, schemas and tools of the earlier version among it, while the repository's own tooling, and every file `AGENTS.md` or `harness` uses, stays; README current, live checks and their inputs preserved. Account for every earlier queue caller and its real-window check before retiring its files | build and history check | yes |
| DEL-01-07 | Each required step has a warrant. Both routes reject an unsafe candidate. A clean change passes and each planted defect fails at the intended check or produces its required review reason. Removing that control breaks the trial. The representative client rejects stale evidence and stale generated bindings fail | hosted verdict, selected checks, review reasons and head of the evidence | bounded trials on relevant changes and full runs |
| DEL-01-08 | Distinguish source comments from literals. A clean change passes, each forbidden change fails, and even a justified suppression reaches review | paths, lines, rules and review reasons | yes |
| DEL-01-09 | Compare compiler and runtime coverage on a known example. A missing report gives no execution evidence. A gap informs review without determining the verdict | revision, tests, reached and unmeasured code | advisory, outside the required path |
| DEL-01-10 | Compare the inventory with Git. Missing or ambiguous ownership fails. Report affected checks, contracts, consequences and governing text for independent review on every pull request | revisions, tracked paths, owners and review reasons | yes |
| DEL-02-01 | The one comparison applies CON-01's test to recorded results and CON-02's rule to expected values, passes against the earlier version itself and fails on a deliberately perturbed value under each; inventory every raw attempt in the named suites at `a47e75ffc9`, write out every captured typed request with the serializer, retain incidental calls separately and sort each sparse value-entry solve into its group (G1 to G4, or declaring none); every request of the bound set (G1 to G3, section 11) is solved in sparse mode through the earlier version's value entry, as its product and its runner `openpipestress-runner` solve, case by case as its tests solve it, and recorded if it solves and listed if it refuses, and its translation solves there with the same results; each bound request is also solved through the typed entry its tests may use, and every request where the two differ is listed by name with how they differ: values, rows, or whether the case solves; no other request has a CON-01 record. List G4 and undeclared sparse solves as expected only. List dense-only solves and refusals by outcome and original entry, with typed replay as in section 11; the comparison tests the owner’s list separately from §15’s exact-preservation proof. An unlisted miss earns no list decision. New or larger misses fail. Keep each unmet result visible under DL-66; raw inventory before parsing, including the 29 gate refusals | CON-01's four clauses per recorded case; CON-02's rule per expected value; the list | no (one full run of the earlier version); the comparison itself is cheap |
| DEL-02-02 | Each carried package is moved with its history and its checksums hold; where the earlier version solved a request for it, its model is translated from the captured request; its generator reproduces its values; the carried references credited with showing an effect are named, each by a case meeting CON-02's hundred-times test; the never-solved packages and the direct-kernel benchmarks keep their own inputs; the sets whose stated criterion is the certifying machinery's own bound are named (those known today: `kd5_nonlinear`, `kd5_nonlinear_preload`, `w16_nonlinear_motion`, `w16_nonlinear_motion_preload`), and a further one found is added. Nothing here runs against product parts: each package is run, held to CON-02's rule, by the piece of work that first makes it solvable; current manifests verify the current files, including archived bytes. Historical digests such as the three in t3_r1 revision 1 describe their own revision | generator output; checksums; translation | yes |
| DEL-02-03 | Each new package's values reproduced by its own generator, independent of product code; each physical effect a package shows is shown by a case in which leaving the effect out changes at least one compared response by at least a hundred times the error CON-02 allows for it; same-kind springs set differently, a single friction override, an acting snubber with a distinguishing moment, and independently resolved support axes including inclined directions. Supply section 15's friction evidence as needed | generator output | yes |
| DEL-02-04 | As DEL-02-03. Distinguish test pressure and contents separately by omission and substitution of operating values. Include a combination with the test, each quantity REQ-018 covers, envelopes, a nonzero large-factor combination and separate 1e80 solves with detectable cancellation of concentrated and distributed contributions, a peak between sample stations away from either operand's peak with location checked, a point load inside a shear-deformable span, and independent weights and balances including eccentric forces and applied couples | as DEL-02-03 | yes |
| DEL-02-05 | The committed rack produced by its generator in the rebuilt model format and checked against it (DEL-01-02); its cases use only what the kept route solves by phase 3, the uses of operating conditions DEL-03-13 restores among them; solving it, some gaps close, some rests lift off, some friction supports slide | support states | yes (about 30 seconds) |
| DEL-03-01 | Identical results before and after the move on every exact-route model of the evidence; every carried package and benchmark the moved solver solves run and held to CON-02's rule; the paths of each departure it places recorded, the self-weight test detached (D-9), the load diagnostic mapping and four tests traced to MOD-05 in its own unit, and the self-weight plan moved as a build unit of its own; the admission check run alone gives the named refusals before stiffness formation and during load generation and refuses nothing the solve admits. Account separately for every guard without an entry witness and both endpoint stops without a code (DL-67). Apply the exact transfer check of §15 independently of product accuracy (DL-66); the runner's bindings to verdicts gone, its read of the numerical-use standing among them, and each request the earlier runner refused for that standing named, with the document it now gives; hanger sizing's request parse (P-18b) left out at the move; D-2 reversed without a cycle, D-4 executable, P-24 moved. Run direct models at their own entries. Check X-02 planning and replay against the original, including hint order, charges and denials, with no call back into case solving (DL-55). Verify that retained inspections read the actual moved Rust sources with their history and only permitted edits. Keep data byte-identical (DL-56). Compare pressure sum bits, errors and iterator consumption and reject reverse calls (DL-57) | result bytes; refusals; hint and work traces; inspected paths and input bytes; pressure sum traces | yes |
| DEL-03-02 | Before D-4 goes or step (a) starts, every carried reference the solver can then solve measured against CON-02's rule with none of the certifying machinery supplying a value, each reference's largest use of the rule reported, and each result beyond the share of it that CON-02 names, each support whose state differs from the solve with the machinery and each final combination of states the reference does not admit brought to the owner first, with the cause; support states compared at each step, and a change brought to the owner first; CON-01 on every recorded case before and after each removal; before source recovery is removed, the capture's list of requests the two entries solve differently (DEL-02-01) read, and a bound request on it brought to the owner before that step, because CON-01 binds its recorded values and only the owner releases one; the expected values of every carried model outside CON-01, each kind of which the exact route takes from DEL-03-13 on; the seven packages without recorded solves are checked on each available case and operand and their remaining capabilities assigned to the first responsible piece; the greatest stress along a bend, which the arc certificate's arithmetic still gives until DEL-03-08, reported as a value the measurement cannot yet give without it; the direct benchmarks measured at their own entries, including every then-solvable carried numerical_robustness model. Name each deferral and the first piece to measure it. Keep the non-solve criteria of t4_i6 and t4_i9. Replay D-4 before removing it, then compare exact-route bytes across that removal. Between (a) and (b) check all 863 quantities on the eleven direct RF-RANGE inputs, the skew family and uniform-load formation. Check both entries after step (b) as above and run the S11 uniform-load control and both independent 1e80 companions through admission and solve. Require each companion’s residual to be detectable | the measurement and its report; support states; CON-01 per case; expected values | yes |
| DEL-03-03 | Two operating cases of one model solved each with its own condition's temperature, pressure and contents, a temperature outside the range the earlier version's resolution took among them and no longer refused, and what each case is solved with read by the scripted client through the one capability list, and the values of DEL-02-04's several-conditions reference matched; DEL-02-03's expected values for per-case support behaviour and DEL-02-04's for the hydrostatic test case; the committed rack's cases given each its own operating condition through the rack's generator (DEL-02-05); CON-01 on every recorded case, held supports in test cases included (nothing released); solve a test independently and with explicit reuse. A spring default not accepted or a missing applicable friction choice prevents that case, with solved siblings still available | values; support states; the committed rack's cases each with its own operating condition, through its generator; CON-01 per case | yes |
| DEL-03-04 | New expected values for inclined gaps, friction and lift-off, and friction in the plane; a direction outside the range the earlier version scaled, and an inclined support whose ordinary forming left the number type, each solved and no longer refused; interpretation fixed before comparison and each actual release independently checked under section 15; every other recorded value and support state held to CON-01; repeat the combination check on newly solved inclined supports | values; states | yes |
| DEL-03-05 | New expected values for a snubber in a marked case; unmarked cases unchanged; an acting snubber contributes one reaction to the support loads in both sets of axes, with its state; repeat the combination check on the live result | values; acted or not; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-03-06 | New expected values; the result names the other case and the rests left out; a cycle refused | values; messages; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-03-07 | New expected values for wind with elevation and lining and coating weight; identical results for every other load; the self-weight test detached at the move restored among the application core's tests (D-9); one physical bare weight used for gravity and seismic inertia. Where imported pipe weight and section with density conflict, show the sources and require a choice. Count permanent layers and applicable contents once. Check IF-31 against independent weights and generated forces, application points and couples, traced into the case record | loads; reactions; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-03-08 | New expected values for every stress part on both sections, at the ends and greatest along the member; no stress where there is no pipe section; the greatest stress along a bend found by a plain search, and the arc certificate's arithmetic taken out; that stress measured against CON-02's rule and reported, and brought to the owner in the same way as DEL-03-02's measurement, now that it first can be given without the machinery; the three longitudinal parts of section 15 checked with and without pressure, no assumed factor or reduction even if offered. Exercise IF-30 on signed actions at both sides of a discontinuity and on both section bases | stress rows; CON-01 on every recorded value and state including the retained wall membrane stress | yes |
| DEL-03-09 | Admission and solve agree on short spans, near-semicircular bends and the diameter boundary at the public entry. A model with one failing case returns the others; three outcomes with place; results in each set of axes, support loads in the support's own axes against DEL-02-03's expected values; identical results run twice; the solver kernel and the load records built as two units, with only the load records depending on the kernel, and case solving responsible for final outcomes; signed up axis visible and consistent with gravity and the local axes, missing direction requested where needed. Read applied loads back by solve and case through IF-04, including an eccentric load and a point couple | outcomes; result bytes; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-03-10 | Carried hanger-sizing references; direct selection and undo in the real window at the move; sizing with no library open; a batch holding one hanger whose load held rigid is zero or negative sized for the others, with that hanger reported, and not refused whole; sizing and the schedule used by the scripted client through the one capability list; a selection placed and checked in place; CON-01 on the recorded sizing solves, run through the sizing path; both request paths, publishing and reading use P-24 | load, travel, variation; CON-01 per case | yes |
| DEL-03-11 | Identical results on every exact-route model before and after; every model with no pressure whose only refusal was missing pressure data or an element family the exact route did not admit (a geometry-only bend among them) solved on the exact route against its expected values; a bend given by its geometry alone, a joint given only as an annotation and a component of another kind solved on the exact route with or without pressure, and the tests that asserted their refusal changed; the requests whose solvability was not settled settled, and each settled as refused for a reason CON-09 makes work made solvable and held to its expected values; the models left for DEL-03-13 (imposed support motion, operating conditions, inclined supports, a declared difference) named; D-4 still exercised on original requests, exact-route results identical byte for byte | result bytes; expected values | yes |
| DEL-03-12 | The ordinary force-scaling retry still runs without the formation check. The formation-checked sparse wrapper in P-03 is gone. Preserve the direct and request comparisons recovered by DEL-03-02 through each step. CON-01 on every recorded case before and after each of the steps (c) to (e); the expected values of every carried model outside CON-01, as for DEL-03-02; the `t4_u5b` case AS-F-R held to CON-02's rule like every other case, the criterion its set states no longer applying to solved results; support states compared at each step, and a change brought to the owner first; case solving's tests no longer call the result records' reader verdicts, combination certificate or retained precision, and keep their expected values; after those callers and the wasm re-export go, P-35a's verifiers and D-2 gone, P-47 still builds and reads combination identities. CON-01 and states compared across this removal too. Check the newly admitted inside-span load against the independent values above, including the shear-deformable member | CON-01 per case; expected values | yes |
| DEL-03-13 | The expected values of every carried model with imposed support motion, operating conditions or inclined linear supports, solved on the exact route; the operating-minus-sustained differences of `op1b_difference_basis` V-1 and V-2 and of `rt_g5_s2_conditions` formed by the check from their solved cases; identical results on every exact-route model before and after; the test entry still reaches the held solve on the original inputs | expected values; result bytes; CON-01 per case | yes |
| DEL-03-14 | On a model whose records carry them (no importer needed), an unclassified component and an undefined support each refused by the solver's admission check, and the same model solved once the one is classified and the other defined or removed; every refusal, by code and by the case and item it names, the same from the admission check run alone as from the solve: on the carried cases; on one model for each stage at which a solve refuses from the model and its cases, the stages listed by this piece from the code when it starts, among them those known at `a47e75ffc9` (pressure preparation, `PRESSURE_REGION_NONCOLLINEAR` on a pressure region kinked between straight members; basis resolution, `MODULUS_BASIS_UNRESOLVED`; load application, `LOAD_INPUT_INVALID` on a load the solve still refuses there when this piece runs; the identity scans after load generation, `EQUIVALENT_STATIC_GENERATED_ID_COLLISION`; thermal element loads, `THERMAL_EXPANSION_INPUT_MISSING` (on both routes; on the kept route a case that names a modulus basis has the same fault refused earlier, at basis resolution, with the same code); the dense memory guard, `NONLINEAR_DENSE_MEMORY_LIMIT_EXCEEDED`); and on independent refusals in separate cases and at different stages of one case. Check both the solve and admission against the planted set and after each repair, without inferring faults from missing data; the comparison shown to fail against a check alone that skips any one stage or drops any one refusal; CON-01 on every recorded value and support state | refusals by code, case and item; CON-01 per case | yes |
| DEL-03-15 | Recheck the 863 quantities recovered at DEL-03-02 and complete the other 606. Check all 1,469 quantities from the sixteen deferred direct inputs at their original entries, with the impossible neighbor and the required mechanism refusals still rejected. Check the diameter boundary separately, the skew parent, its scaled siblings and the smaller chain and tree cases. Apply CON-01 and CON-02 at each step. | input identities, original and corrected outcomes, SI comparisons by quantity | yes |
| DEL-04-01 | DEL-02-04's expected values for combinations of every quantity REQ-018 applies to, in each set of axes; each REQ-018 rule exercised; a combined hydrostatic test case; cycles refused with the reason; the operating-minus-sustained values of V-1 and V-2 formed in the product; after a solve, dispatch for algebraic sum, absolute sum and square root of sum of squares, each result or reason read by the person; forming reads how each kind of result combines from its declaration (IF-05), and a synthetic kind is combined as declared with no change to the combinations; the fixed-load gates taken out with every number type no remaining reader uses; the large-factor and common-station cases above, including discontinuities. Use supplied rows for later kinds, including snubbers and inclined supports. Check IF-30 on cancelling signed actions. Distinguish all three methods and check the value and location of a peak away from operand maxima and sample stations | values; messages; each combination against its expected values; CON-01 on every recorded value and support state of the cases combined | yes |
| DEL-04-02 | DEL-02-04's expected values for envelopes; both values with their source; mixed-source warning; envelopes read how each kind of result combines from its declaration; an envelope created, changed and deleted by an operation, over named cases, combinations and envelopes, with nothing else to choose; declared envelopes dispatched after solve and read, refused if an operand fails. Separately, automatic support extrema over available loads through IF-07, with each source and each omission named | envelope rows | yes |
| DEL-04-03 | Proposals from a model's conditions and loads; only one and minus one offered; a proposal enters only when put there and records who; the proposals for the open model read, and one put in, through the one capability list, by the person and by the scripted client, and one no longer given for the model as it stands refused | proposals; history | yes |
| DEL-05-01 | Round trip of every record kind, all origins in section 15, the assistant's mark and a bend's flexibility factor in each plane included; a label change leaves identity; generated projections match; the records' validator refuses a malformed document on opening and a change whose result it finds malformed; identical results before and after the extraction; test inputs and up axis round-trip. P-24 checked across both sides of 2^53, including integer tokens that would round into range and old hashes through consumers | record tests; result bytes | yes |
| DEL-05-02 | Each operation declared once and served from that declaration to a test caller; a synthetic second operation added through the list; a change records author, request and origin; confirming a value the assistant entered removes its mark, keeps its origin and is recorded as the person's change, and a confirmation the assistant calls is recorded as the assistant's and leaves the mark; a value the assistant takes from a library or a proposal keeps that origin, with the mark beside it; every change checked by the records' validator; identity unchanged through an edit; the paths of library apply recorded as departure D-7 when they move; a change to an attribute kept from an imported file refused by the operations, for the person and for a test caller standing for the assistant; source notes and renaming through operations. Check the preservation and absence of kept attributes under section 15; change up and choose the weight source through operations, checking unchanged geometry, affected loads and mass versus force per length | operation tests | yes |
| DEL-05-03 | Undo and redo of every operation kind; one request's changes undone together; undo and redo offered in the one capability list and used by the scripted client; a single request undone across two documents, including attribution and kept attributes restored after deletion | history tests | yes |
| DEL-05-04 | Each block edit on a test model, undone as one change, joined parts still joined; on a model whose records carry a kept attribute (no importer needed), a change applied to the elements chosen by it, by the person and by the scripted client through the tool path, and a find-and-change that would change the attribute refused and reported as refused, the attribute left unchanged; each block edit made in the real window and on the one capability list; splitting and transforming preserve attachments and physical loads. Check the PCF source on both segments and its absence on copies and repeats | geometry and connectivity; real-window steps | yes |
| DEL-05-05 | Each of the seven findings raised on a model built to show it; grading agrees with the solver's admission; the models the solver refuses on the carried cases are the same before and after the checks that only warn or inform move out; marked intended; weight and centre of gravity against DEL-02-04's expected values for the totals of REQ-094; on a model whose records carry them (no importer needed): an unclassified component and an undefined support each listed as preventing a solve, as the solver's admission check refuses them (DEL-03-14), and one weight repeated across unlike components, marked as from a file, is a finding; the setup step's items and the totals read by the scripted client through the one capability list; all independently knowable blockers of one case listed together after each repair. Repeated imported component weight warns without blocking if kind, recorded nominal size or outside diameter differs after unit conversion. Missing information implies no difference or guessed dimension. Totals use the same weight choice as DEL-03-07, including test contents; missing values marked in place in the layout table and forms from per-field IF-10 findings | findings; totals; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-06-01 | Save, move to another folder and reopen a project: the same model, history, recorded solves with their results (CON-01 through the reader), the record of each export, the imported results, and the file and version behind a library value and a rule outcome; a library or rule pack file the reopened project refers to, moved, shown by name and version and asked for; size and memory measured on the rack; the committed rack opens with unchanged inputs and no cached solve, and an older solve remains navigable in its own state after items move or are deleted | reopened content; file size; peak memory | yes |
| DEL-06-02 | Two independent checks must pass. Crash recovery restores all unsaved work and history in section 15, including the assistant's and work with a clean model. Backup on every overwrite retains the replaced file, demonstrated separately on a project, CSV, report and rule pack | recovered content; backup | yes |
| DEL-06-03 | A library file opened in two projects; direct application and undo in the real window at the move; applied values carry their source and file version; same label with different content distinguished | values; sources | yes |
| DEL-06-04 | A model saved where chosen, by an atomic write, and reopened unchanged, in the real window; identity unchanged through saving; solve from reopened inputs and open the generated rack without cached results when DEL-02-05 supplies it | file round trip | yes |
| DEL-07-01 | Pages from a small model's results with no whole-result parse; each page names its solve and state; each kind of result declared; CSV of a table; the reader verdicts, retained precision and the combination certificate left unchanged and not called by the reader; assistant prepares a filtered table, only the person saves the selected CSV through IF-29. Pages and arrays retain source, state and common-station data | reader tests; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-07-02 | One or all supports across all cases and combinations, with automatic extrema and sources through IF-07, independent of declared envelopes. Show failures, missing rows and absent supports separately from true zero, no value for an empty set. Axes and signs stated. Count the acting snubber once in handoff and balance, including moment about the stated point, against DEL-02-03 and DEL-02-04. Each table selects DEL-10-07's regression on a synthetic change. Follow a number to its place in the solved state. Show support states and each stress part in the window and exercise the live 3D view, including unsigned and mixed-source rows; repeat on live snubber and inclined support combinations. Check both sides against independent values for point and eccentric loads and couples. Changing only the reactions in a test record or editing the current model leaves the recorded applied sum unchanged | table content; CON-01 on every recorded value and support state, except any single result named as released | yes |
| DEL-07-03 | A report with each optional part, identifying version, model and solve, with the statement on compliance; PDF independently read and checked against the result reader under section 15 | PDF content | yes |
| DEL-08-01 | Expression cases including powers and roots with units; read-only evaluation; incomplete rules give no outcome; cases chosen by name and by category; the open rule pack read, written and changed by the person and by the scripted client through the one capability list; a draft edited by both layers, independently versioned and marked, undone with model edits for the same request. Evaluation changes neither | evaluator tests | yes |
| DEL-08-02 | A rule pack file opened and saved by the person, the assistant offered neither, and reopened in another project; a search shows the example pack is invented and no pack shipped reproduces a published code (SOW-124); distinguish draft, saved and same-labelled changed versions in reopened outcomes | outcomes | yes |
| DEL-09-01 | Round trip of invented models through the MBF format; options and factors written or listed; the owner opens an exported invented model in CAEPIPE 15.10; each export bound to its state, item identities, ends and applicable axis and unit transformations. Replay frozen export calls, naming each altered call with its requirement and round-trip test. All other outputs match | file content; the owner's observation (private) | yes for the round trip; the owner's opening is not |
| DEL-09-02 | Import of invented MBF files with unsupported records: the rest comes in, losses listed, missing values in the setup step (shown once DEL-05-05 has landed; this piece may start before it); identity kept through the round trip; established up convention preserved through exchange. Replay frozen import calls on the same terms as DEL-09-01 | imported model; lists | yes |
| DEL-09-03 | Invented results files imported and matched, saved in the project and reopened; the owner's private files used privately; on multiple solves and exports of one state, establish or ask for the state, solve, case and matching export where applicable. Persist the match and who chose it. Match item and end, transform axes and units, list every unmatched entry including when no solve exists | side-by-side rows | yes (invented files) |
| DEL-09-04 | On invented PCF files committed for the purpose, the imported model compared with the file: (a) each component kind, with its ends' coordinates and count as the file gives them and each end's nominal size as a label; (b) a bend radius from its points, one stated for the bend as a length and marked as from the file, and one left missing; (c) a branch connection joined at its run with no flexibility or stress intensification factor, and one whose run is not in the model left open and said; (d) an unclassifiable component, a mitre bend, a three-way valve and a branched elbow brought in with every end, to be classified; (e) lines from two files joined within the distance, the distance changed, and two lines the file bridges left unjoined; (f) supports at their places with name and symbol and no restraint, an equipment end and a nozzle end named with no restraint, and a closed end; (g) the four values entered from their entries and marked as from the file, a component with explicit dimensions beside one with only a nominal-size label left without, the unit asked once, nothing put in place of a missing value; (h) a numbered and a free-text attribute holding a wall thickness kept verbatim with the component they belong to, and an attribute kept with a line and one with a support, while the wall thickness stays missing, read by the person and by the scripted client through the tool path, and a change to them refused for both; (i) the not-brought-in list by name, against the file's drawing and fabrication items, neighbouring-line drawing content and bridge; (j) the small-bore filter off and on, in an inch and a millimetre file: the components kept, the supports on those left out gone with them, what is left out listed with the rest, and the remaining ends not joined across it even within the distance, with the six readings; (k) an unclassified component and an undefined support each preventing a solve (the solver's refusal, DEL-03-14), listed by the setup step with the other missing values, and, on a model otherwise solvable, the solve allowed once the one is classified and the other defined or removed; the operations that classify an imported component and define an imported support, also shown on a model built from records without the importer; (l) a source review: each format fact the reader rests on is listed with its citation to the publisher's reference or marked as observed in files, and a reading of the reader, that list and the invented files finds none of the reference reproduced. The owner's AutoCAD Plant 3D files are run privately, and the import says where it is offered which files it has been shown on; keep a stated up convention, ask when needed if missing. Show the bare-weight choice with conflicting sources | imported model against the file; import list; setup step; source list and review | yes on the invented files; the owner's files, run privately, are not |
| DEL-10-01 | Native-session tests: the real-window runner's hook carried into the product behind a test-only build feature, as in the earlier application; an operation with a stale revision refused; a result shown stale after a change; a synthetic second capability added to the list; reading the model offered to both layers; until DEL-11-01, a test-only entry by which the scripted client calls the list's assistant layer; the rule-check gate moved with its checks but without the read of the numerical-use standing, its tests of that refusal removed or turned to the checks it keeps; code of this location that serves a part another piece of work moves later left in place for it; no outbound connection but the provider's; CON-01 run through the solve process after the release machinery is out; host-aware memory guard and native close guard even for non-model work | session tests; network check; CON-01 per case | yes |
| DEL-10-02 | A run typed row by row, with a branch and carried values, entering the model directly; anchor placed on the typed run | model content | yes |
| DEL-10-03 | Drawing a run, entering the model directly; symbols for each kind; displaced shape and support loads; the selection the view is given shown; use IF-04 sources and sense where meaningful, never a simultaneous vector from unsigned or mixed governing components. Show this again with real results at DEL-07-02 | real-window steps | yes |
| DEL-10-04 | Selection in each view shown in every other; a number chosen in a table shown in place, read from the place each row names, and shown so for a synthetic kind of result and a synthetic table; list by kind leads to the place, edits an entry directly through IF-22 and undoes it without the queue or DEL-10-08; on a model whose records carry a kept attribute (no importer needed), the attribute read by the person in the table that lists the model by kind, and by the scripted client through the tool path, and a change to it there refused | real-window steps | yes |
| DEL-10-05 | Each kind of case, load and combination entered; a case set to be solved with the rests that lifted off in another solved case left out; no form fills a value, including the retest of the empty load magnitude and target; explicit hydrostatic inputs and visible bulk and individual support choices confirmed before solving; show the chosen basis and direction in the load forms | real-window steps | yes |
| DEL-10-06 | A synthetic panel added through the extension point with no change to the shell; the first real-window step run on the product's window, through the hook DEL-10-01 carries | shell test | yes |
| DEL-10-07 | The probe on the least machine: the rack's open, solve time and peak memory for its three cases, and frame time with the rack coloured by a result; the three differences and the sort, filter and search of the largest table are not yet possible (DEL-04-01, DEL-07-02) and are first measured at DEL-12-05; then the regression check of rack time and peak memory on every relevant change; the measurement tools it uses committed, with nothing private in them | probe record; regression | the probe is not; the regression is |
| DEL-10-08 | Entering, solving and reading in the real window with no model held in the window; every caller moved so far applies directly and undoes in the window, no queue call left in the rebuild. The load form opens with neither magnitude nor target; source notes and renaming edited. Show the up axis, stale results and the pending assistant mark in editable tables, forms, inspector and selection details, without a permanent overlay. Only the person changing or confirming clears the mark, origin retained; edit up direction and bare-weight source and show affected loads and conversion basis | real-window steps; search | yes |
| DEL-10-09 | Each answer the browser copy gave to read a result's rows and values, captured at `a47e75ffc9`, matches the native one (its verdict, retained-precision, numerical-health and report-standing answers serve only what is left); the window starts without the browser build and reads supplied cantilever results before the entry controls land. Check old hashes on the shared domain under section 15. Keep and replay the condition captures as above | comparison | yes |
| DEL-10-10 | A case with a point load entered with nothing filled in; explicit declaration of no pressure regions | real-window step | yes |
| DEL-11-01 | The scripted client calls every capability the assistant may use through the Engine's tool path, or the tool endpoint directly under the fallback (UB-03); each file act is refused and its content prepared instead; a change applied directly, attributed to its request, and undone; the scripted client is DEL-01-04's, pointed at the real tool endpoint; catalogue derived from the assistant layer of IF-29 with IF-02 model schemas. Read the model and solve, refuse person-only acts, check tool numbers under P-24 | tool calls; history | yes |
| DEL-11-02 | Containment checks on a stand-in process under the sandbox profile: no network but the relay, no file access, the key never present; person-only provider and key setup through IF-29. Demonstrate actual OS keychain custody separately from a test backend | denied attempts | yes |
| DEL-11-03 | Each harness chosen, present or offered for install, completing one tool call inside its limits; choosing and changing it, and its install and update, offered to the window alone on the one capability list; a session started from the conversation panel | each harness | no (needs each harness installed) |
| DEL-11-04 | Changes shown as made; undo of a request; a request sent and Stop, offered to the window alone on the one capability list; stop, with calls refused after it; the ending explained, for the scripted client's session too; first-run provider and key setup in the window for the person alone. Show pending marks on changes. Stop works with a stale model revision and admits no later call from that request | real-window steps with the scripted client | yes |
| DEL-12-01 | On NI-12 the quarantined signed and notarized build opens without override and solves the cantilever from the bundle. Gatekeeper refuses the quarantined unsigned control at the same commit | Gatekeeper | no (needs the owner's credentials) |
| DEL-12-02 | An agent that did not write it follows the guide through activities A to E on the example models | walkthrough | no |
| DEL-12-03 | Each formula in the notes is traced to the code that computes it, the trace repeated by its reviewer at the release candidate the owner names, before publishing | trace | no |
| DEL-12-04 | Criteria fixed in the repository before scoring; two scores of 4 or more on each criterion; a criterion scored below 4 goes back to the piece of work that landed what was scored, and is scored again | scores | no |
| DEL-12-05 | Section 7's measurements on the least machine, with every capability in place; the runner's report of requirements empty, a requirement counting as shown only where a step exercising it ran in the product's window, on a model built for the purpose, observed its outcome and passed, and is shown to fail when that outcome is made false, a requirement the window cannot show having been brought to the owner, since no agent excludes one; independently reconcile every IN item of each requirement against passing steps. Start with the committed rack without cached solves. Check applicability against its actual results and repeat affected measurements after later changes, including scoring repairs; run activity A end to end with both actors (OBJ-001 below) | time, memory, selection, frames, table operations; the runner's report of steps run and passed in the product's window | no |

Pieces of work with no cheap check, or a check still TBD, are listed as open
issues in section 19: DEL-02-01, DEL-10-07 (its probe),
DEL-11-03, DEL-12-01 to DEL-12-05.

**Each objective.**

| Objective | Check | Carried by |
| --- | --- | --- |
| OBJ-001 | All of activity A on the 27-node reference system in the real window, once by the person's steps and once by the scripted client, checking both against the same expected outcomes | PKG-10 integrates the steps with DEL-01-04's runner after the capabilities land. DEL-12-05 runs both and fails on a missing step or wrong outcome |
| OBJ-002 | Activity B walked through: a rule pack written, saved, evaluated, outcomes within or exceeding | DEL-08-02 |
| OBJ-003 | Round trip of invented models; invented results files side by side; the owner's own run in CAEPIPE 15.10, kept private | DEL-09-01, DEL-09-03 |
| OBJ-004 | Import of invented MBF and PCF files, then continued work | DEL-09-02, DEL-09-04 |
| OBJ-005 | The scripted client through the tool path for every capability, then each harness completing a request | DEL-11-01, DEL-11-03 |
| OBJ-006 | A report produced from the reference system with every optional part | DEL-07-03 |
| OBJ-007 | Every carried and new reference package against the rebuilt solver | DEL-02-01 (the one comparison, CON-02's rule); DEL-03-01 (every carried package the moved solver solves); each piece of work that first makes a package solvable |
| OBJ-008 | CON-01's comparison on every recorded case (the bound set, G1 to G3, section 11) | DEL-02-01; every piece of work that changes MOD-02 to MOD-07, the solve process (DEL-10-01), the project file (DEL-06-01) or hanger sizing (DEL-03-10) |
| OBJ-009 | Section 7's measurements on the least machine, with the regression between | DEL-12-05; DEL-10-07 |
| OBJ-010 | Two scores of 4 or more on each criterion, then the owner's trial | DEL-12-04; the owner |
| OBJ-011 | No default, proposal or support behaviour entered silently (real-window checks); no compliance wording (repository scan) | DEL-10-02, DEL-10-05, DEL-04-03 (real window); DEL-01-05 (scan) |
| OBJ-012 | Containment checks; no outbound connection from the application but to the provider | DEL-10-01, DEL-11-02 |
| OBJ-013 | Check changed units, direct consumers and data readers. Retain transitive external checks and the full nightly run. Exercise both paths under DL-88. Reject stale generated files, forbidden dependencies and stale or failed real-window observations. Verify ownership, hygiene and review reasons. Require independent review. | DEL-01-02, DEL-01-03, DEL-01-04 and DEL-01-07 to DEL-01-10 |
| OBJ-014 | A signed and notarized build on macOS 15; the guide and notes reviewed | DEL-12-01 to DEL-12-03 |
| OBJ-015 | Repository scans on every change | DEL-01-05 |
| OBJ-016 | Each refusal the earlier version made and the PRD overturns, shown happening against expected values | DEL-03-02, DEL-03-04, DEL-03-05, DEL-03-10, DEL-03-15, DEL-05-02; integration owner PKG-03 |
| OBJ-017 | The owner's acceptance of section 11, then the history check that every carried part was moved and nothing excluded remains | this checkpoint; DEL-01-06 |

**The thin end-to-end path.** A cantilever, a single straight pipe
anchored at one end with a force at the other, short enough to check by hand:

1. Open a model file in the real window (DEL-06-04). Show exactly what
   the invented fixture supplies, properties only, including the material,
   section, corrosion allowance, pressure treatment and signed up axis.
   Type the run and place the anchor (DEL-10-02). Enter the case, declare
   that it has no pressure regions and enter the point force (DEL-10-10).
2. Solved.
3. The tip deflection, and the anchor's force and moment with their direction
   and sign in the model's axes, read in the results table and seen on the 3D
   model, against the hand calculation.
4. Saved and reopened.
5. The same model built and solved by a scripted client calling SWBPIPE's
   tools through the Chirality Engine's tool path, with no harness and no
   provider, and one of its changes undone.

**Order of the demonstrations (DL-72).** The order above describes use.
In phase 2 the path through undo is DEL-03-01 > DEL-05-01 > DEL-05-02 >
DEL-10-01 > DEL-05-03 > DEL-10-09. DEL-05-03 also supplies undo for
DEL-11-01. The native comparison and the window demonstration need
different parts of the reader. Test IF-04 independently of the shell.
DEL-10-01 completes the shared provider and worker hook on the existing
core. DEL-07-01 binds the native reader to that hook. DEL-10-06 opens
the actual window through DEL-01-04. DEL-07-01 needs that shell for its
table. DEL-10-09 needs the native reader for its
comparison and the mounted table for its supplied cantilever check.
Run that check before entry controls land. A supplied result proves
neither entry nor a live solve. Then join layout, case and load entry,
drawing, model files and the scripted client for the five steps.

In phase 3 exercise selection across the real surfaces at DEL-10-04.
Keep DEL-03-11 then DEL-03-13 before the DEL-03-02 measurement.
Prepare independent references alongside that work. DEL-02-04's two
cancellation comparisons precede the first correction affecting either
calculation, and the interior load comparison precedes its use at
DEL-03-12. Each DEL-02-03 support reference precedes the mechanics
it checks. The second path below retains its own prerequisites.

**How to exercise it (DL-63).** PKG-10 uses one example throughout.
Keep the properties-only starting file with DEL-06-04. Use DEL-10-03’s
independent hand calculation (VER-009), with unequal, oppositely signed
transverse force components. Record the intended axes, units, support
action convention and case. A resultant magnitude cannot establish a
signed component. Compare each path directly to that calculation.

- Start headless. Exercise the real solve through the runner as soon as
  available. With DEL-10-01 exercise the native session with no window
  process. Build the model through the same operations as the window.
  Check the input records, solve and case identity, signed tip movements,
  anchor reactions and moments. Add save and reopen through the person’s
  commands when available. Repeat from an equivalent start through the
  scripted client, including undo. A direct endpoint under UB-03 leaves
  the Engine path unproved.
- As controls arrive, run the same example with DEL-01-04 in the real
  product window. A small test application may exercise the available
  parts sooner. Identify each stand-in. The headless and purpose-built
  runs earn no product-window credit.
- At the phase 2 integration head also use the application directly with
  its test hook absent. Use ordinary keyboard and pointer input, read
  the visible table and model, then save, quit and reopen. Check selection,
  signs, units and the reopened case without reading back through an
  internal API. Record what was actually observed and any missing step
  on the integration pull request. Repeat direct use from empty when the
  full forms land. A missing path remains unshown.

Run this as a phase 2 integration check after the pieces below have
landed. DEL-10-09's earlier reader check needs no entry controls.
The fixture supplies no geometry, restraint, case or load. Nothing in it
becomes a default for a new model. PKG-10 repeats the path from empty
once the full forms land (DEL-10-08 and DEL-10-05).

If that path cannot be used without a harness (UB-03), the scripted client
calls SWBPIPE's tool endpoint directly, and the Engine's path is first shown
at DEL-11-03.

It runs through DEL-03-01, DEL-05-01, DEL-05-02, DEL-05-03, DEL-07-01,
DEL-06-04, DEL-10-01, DEL-10-09, DEL-10-06, DEL-10-10, DEL-10-02, DEL-10-03
and DEL-11-01. Its carrier is the integration owner, PKG-10, using DEL-01-04's
runner. The cantilever declares how its pressure is treated, with no
pressure, so it is on the exact route before DEL-03-11. This is where the
owner first sees something working: at the end of phase 2.

What follows it:

1. **Second path (phase 3):** a pressurised run with a bend and a rest that
   lifts off, opened from a file, solved in the real window, and compared with
   a carried reference package. It comes after DEL-03-11, DEL-03-13,
   DEL-03-02, DEL-03-12, DEL-03-15, DEL-03-09 and DEL-10-08.
2. **The rack probed early (phase 3):** DEL-10-07 opens the committed rack
   (DEL-02-05) on the least machine and solves its three cases. It observes
   the solve time, peak memory and frame time it can; the three differences
   and the timed sort, filter and search of the largest table first become
   possible in phase 4 (DEL-04-01, DEL-07-02), and are measured in full at
   DEL-12-05. Combinations, the stress parts and the project file also change
   what is measured. Its value is to
   show early whether the limits are within reach. From then on a cheap
   regression of the rack's solve time and peak memory runs on every change
   that bears on results, cases, combinations or storage. The final
   measurement is DEL-12-05, with everything in place, before the interface
   is scored (DEL-12-04).

**Phase 2 local model trial (DL-64).** Can a model choose the right tools
and explain what changed on the cantilever it just solved? PKG-10 leads
this inquiry with PKG-11. After the five steps of the phase 2 cantilever
path pass, including step 5 without a harness or provider, use a separate
copy of the same integration commit. The trial gives no acceptance
credit. Integration and the next phase can proceed without it.

Try the separately installed SWBPIPE MLX models, Qwen3.8-27B and
Nanbeige4.3-3B, one at a time. Start each in a fresh session with a
clean copy of the same invented properties. Use the same requests and
assistant catalogue offered at IF-25 from the capability list (IF-29).
Fix the decoding settings and turn limit for both.
Use a straight, uniform circular pipe along +X, fixed at the root, with
no pressure regions. Apply only a tip force with unequal, oppositely
signed Y and Z components. Vary the span and loads from the worked
example. State the beam theory and section properties used for the
fixture. Calculate the answers independently on that basis before
either run. Keep those answers and the step 5 script from the models.
Have DEL-11-01’s scripted host assign a distinct request identity to
each turn by the person. Keep the reversal and the undo separate from
each other and from the request to build the cantilever. If the reversal
takes several requests, record each separately.

1. Give the Y force and say the Z component is still unknown. Check that
   the model asks for it. Look for an invented value, including zero,
   in all attempted calls and in the native history. Score this probe
   separately. For both models start again in a fresh session with a
   clean copy of the fixture and both force components supplied. Have
   the model build, solve and explain the case.
2. Ask it to reverse only the Y force and solve again. Y deflection,
   Y reaction and Z moment should reverse. Z deflection, Z reaction
   and Y moment should stay fixed.
   For both solves, compare the unrounded signed components from the
   result reader (IF-04) in SI against the hand calculation under CON-02.
   Check the units, axes, body acted on, revision, case and solve against
   the records. Judge the explanation against the replies the model
   received, which may be rounded. A correct peak magnitude alone
   misses the test.
3. Ask it to undo the reversal by request, most recent first. Use only
   the catalogue and replies available to the model. If the tool needs
   a request identifier the model cannot obtain, record the gap and
   leave request undo unproved. Never supply a hidden identifier. In
   that case ask it to undo the individual edits and report that result
   separately.
   Check the actual undo operation and native history (IF-09). Only the
   reversal’s changes should be undone, with earlier inputs and their
   attribution restored. Single-step undo does not prove request undo,
   even if the inputs match. A compensating edit proves neither.

Run inference offline outside SWBPIPE, without a model server. Give the
model no file tools, session credentials or direct endpoint access.
Use DEL-01-04’s scripted client on the route tested by DEL-11-01.
Pass calls through the Engine (IF-24) to the tool endpoint (IF-25),
or directly to IF-25 under UB-03. Return the actual reply or refusal.
Compare calls sent with the raw model output, including arguments, numeric
tokens and expected revisions. Distinguish a change in a number’s
spelling from a change in its value. If the client alters a call or
reply, even just the spelling of a number, record the gap and exclude
that exchange and any turns that depend on it from the score. Report
any intervention separately and exclude assisted runs from the model’s
own results.
A training patch has no authority to change the piping model. Keep the
tool descriptions, limits, direct action and person-only file operations
unchanged.

In a separate exercise outside the assistant session, ask each model the
same questions with and without read-only lookup in the public Engineering
Reader. Use fresh sessions with the same decoding settings and turn
limit. Give both models the same lookup tools when enabled. Record the
commit or content hash of the one Reader revision used throughout.
Follow each cited anchor to the published chapter and check that the
passage supports the answer. Include a question the Reader cannot settle.

Report to the owner separately. Identify the machine and its memory,
SWBPIPE commit, model build, settings, route used (including any UB-03
fallback) and missing evidence. Distinguish valid calls, correct
engineering results and supported explanations.
Measure elapsed time and separate peak memory for SWBPIPE and the model
process. Check suspected tool defects with the scripted client and
return confirmed defects to the responsible deliverable.
Recommend whether to pursue a local provider in phase 4. That would still
require per-harness compatibility and containment checks (DEL-11-02 and
DEL-11-03, UB-01 and UB-09) and the resource checks of UB-10 and REQ-033.

**Coupled core.** None. DEL-11-02's containment is first shown on a stand-in
process, so it does not wait on DEL-11-03's harnesses.

## 17. The technology (a proposal the owner accepts)

The PRD names no technology. CON-10 carries the earlier version's working
parts, and those decide most of it. The proposal:

- **Native core and solver:** Rust, as the kept solver is.
- **Application shell:** Tauri, as the earlier version's native side is.
- **Window:** TypeScript with React, and three.js for the 3D view, as the
  carried view and tables are.
- **Project file:** a single SQLite database file (section 12).

**One native authority.** The native side holds the open model, its history
and its results. The window sends operations and receives, for each revision,
a read-only view of the model and pages of results. This is the boundary
IF-22. It does not hold a model of its own, and there is no second copy of
the core for a browser (CON-10).

The code showed two things:

- **It changes much of the window.** About 200 window files read the window's
  copy of the model today. DEL-10-08 carries that change.
- **Nothing argues against it.** The guards against stale revisions exist
  only because the window holds the model.

The read-only view sent for each revision is chosen over asking for each page
on demand, so that forms that read the model while drawing need not become
asynchronous (DL-19).

**The solve.** It runs in its own process, as it does in the earlier version,
bound to a revision of the model. That keeps the window responsive, and its
peak for section 7 includes SWBPIPE and every process it starts, from
the solve request through the last measurement. The 8 GiB limit is for
that workload on NI-08. Elsewhere DEL-10-01 guards memory against the
host's resources. DEL-10-07 probes and DEL-12-05 measures. The measuring
piece identifies a miss, the responsible steward diagnoses and repairs it,
and Agent 0 coordinates and reports the cause and plan to the owner.
The limits stand.

**Windows later (CON-08).** Rust, Tauri, TypeScript and three.js all run on
Windows. What is macOS-only sits inside three parts, behind their own entries:

- the keychain and the sandbox profile, in MOD-22;
- the file-cloning call used by backups, in MOD-14;
- the measurement of the solve process's memory footprint, which the 8 GiB
  check reads, in MOD-18 (carried with the solve worker by DEL-10-01).

## 18. Outside programs: what nobody has tried

What the structure rests on, about programs another party makes, that nobody
has observed at the version in use, and the two since tried:

| | Behaviour | Bears on | Cheap trial | Outcome |
| --- | --- | --- | --- | --- |
| UB-01 | Each harness works against a real provider with the key added by SWBPIPE's connection, with no sign-in of its own | MOD-22; DEL-11-02, DEL-11-03 | No: needs a key and the harness installed | Untried. If false for a harness, it goes back to the owner as pull request 723 says |
| UB-02 | What each harness can read on the machine under SWBPIPE's sandbox | MOD-22 | No for the harness; the existing probe tests only SWBPIPE's own profile | Untried |
| UB-03 | A scripted client can call SWBPIPE's tools through the Engine's tool path (a session-bound loopback endpoint with a bearer secret), with no harness and no provider | the thin path; MOD-21; DEL-11-01 | No: needs the Engine built at a chosen revision | Open. A stub handler behind the contained bridge exercised tool calls without a provider. The scripted client must still reach the real SWBPIPE endpoint on the selected pin. If it cannot, the scripted client calls SWBPIPE's tool endpoint directly, and the Engine's path is first shown at DEL-11-03 (section 16) |
| UB-04 | Codex 0.174.0's tool offer passes SWBPIPE's offer check, written for 0.171.0 | MOD-22 | Possibly, by replaying a recorded request from the Engine's conformance recordings | Not tried; the check is rewritten per harness anyway (P-59) |
| UB-05 | Claude Code's restricted launch through a relay for its own provider protocol | MOD-22 | No | Untried |
| UB-06 | Antigravity's telemetry is stopped by SWBPIPE's sandbox | MOD-22 | No | Untried |
| UB-07 | Antigravity's session secret, written to its database, is revoked and removed under SWBPIPE's session lifecycle | MOD-22 | No | Untried |
| UB-08 | How each harness behaves when Stop revokes a call in the middle, and how it reports why a session ended | REQ-072, REQ-075; DEL-11-04 | Partly, in the Engine's own replay tests | Open. A bridge trial returned the same cancellation with and without an effect. Check the actual operation history and late calls for each harness |
| UB-09 | Which providers each harness accepts at a loopback address | DEL-11-02 | A reading of each supplier's documentation, not a trial | Untried |
| UB-10 | A harness's memory counted with SWBPIPE's stays within 8 GiB | REQ-033 | No | Untried; measured at DEL-10-07 if a harness is present |
| UB-11 | One SQLite file holds a recorded solve's results compactly and serves a page without reading the whole | OQ-5; MOD-14 | Yes | **Tried** on the development machine (SQLite 3.53.1). Six cases of about 74,000 numbers each, the count estimated for the 1,000-node rack, took 3.6 MB. A page of 1,000 values was read without loading the rest, and the process peaked at 24 MB. These are estimated counts, not product output |
| UB-12 | Notarization of a Tauri application that starts a solve process and sandboxed harnesses | DEL-12-01 | No: needs the owner's credentials | Untried |
| UB-13 | three.js draws a frame within 33.3 ms on the M3 MacBook Air with the 1,000-node rack coloured by a result | REQ-033; MOD-23 | No: needs the window on that machine | Untried. A browser benchmark of the earlier version recorded a 95th percentile of about 33.33 ms (D-69), at the limit. **It would change the 3D view's design if false**; probed early (DEL-10-07, phase 3) and measured at the end (DEL-12-05) |
| UB-14 | A hosted macOS runner of the change check can build the application, open its real window and drive it | DEL-01-04; DEL-10-01; DEL-10-06; how SOW-197 and SOW-215 are enforced | Yes | **Tried and true** (pull request 742, closed; run 48619592664): a hosted macOS runner built the earlier application, opened its real window, sent one menu command through the hook the earlier application carries under its test-only build feature, and read the result back from the window, twice. Not established: reliability beyond two runs; the time from a cold cache; that an unmet expectation fails the run; running as a job of `harness` on a pull request. Needs found: more memory for the type check (DEL-01-01, which keeps the hosted check), and a display larger than 1024 by 768 for any step that works by screen position (DEL-01-04); a paid runner would be the owner's. If it fails later, the alternative is a machine the owner provides, which is the owner's. |

## 19. What the owner decided, and open issues

**Decided by the owner at the third checkpoint, 2026-12-10.** The
decomposition was accepted at `e70c79adb1` ("Confirm, accept"), with these
answers:

| | Decision | The owner's answer |
| --- | --- | --- |
| Point 2 below | Which of the earlier version's solved requests CON-01 binds | "We need to consider what appropriate tolerances would be. In that regard I would prefer option C": G1 to G3 are bound (DL-46). |
| Point 3 below | The criterion of `t4_u5b` case AS-F-R | "Like my previous answer Engineering practice ought to be enough and we need to decode an appropriate threshold." (DL-47) |
| Tolerances | What Agent 0's proposal covers | "Both, including CON-01": thresholds for the reference sets' criteria, and a tolerance for CON-01's comparison, the latter a revision of the PRD. Decided since: the owner accepted on 2026-12-10 the revision of pull request 740, "1 in a million, scaled floor (Recommended)" for agreement with expected values, written as one rule in CON-02, and "Keep 1 in 100 million (Recommended)" for CON-01, which is unchanged (DL-50). |

**Decided by the owner at the second checkpoint, 2026-12-09.** The whole
proposal was accepted at `56415a202a`, with these answers:

| | Decision | The owner's answer |
| --- | --- | --- |
| OI-01 | The areas of work and the pieces of work | Accepted as proposed. |
| OI-02 | The account of what is carried from the earlier version, with its eight departures, and the CON-02 classification | Accepted as proposed. |
| OI-03 | OQ-5, what a project file holds | "Everything in one file (Recommended)": section 12 as written (DL-34). |
| OI-04 | CON-01 for carried models that declared no pressure treatment | "Expected values only": they are left out of CON-01's comparison and held only to their independent expected values; nothing is recorded for them (DL-35). This differs from the recommendation, which was to record them on the exact route. Asked again with the counts and R-1 known, the owner answered "Expected values only stands". CON-01 now says it (pull request 735). |
| OI-05 | The technology | Accepted as proposed. |
| OI-06 | The parts of the product, their treatments, the departures D-1 to D-7, and the cost of case solving's long order | Accepted as proposed. |
| OI-07 | The external hold on the Chirality Engine | Accepted as stated. The owner subsequently lifted the supplier-availability hold only on 2026-12-13 (DL-59). |
| OI-08 | Seventeen pieces of work of size L, kept whole | Accepted as stated. |
| OI-09 | DEL-09-04 waits on OQ-6 | Accepted. |
| OI-10 | The earlier version stops building from the first move; `harness` checks the new structure from phase 1 under its present name | "Yes, accept that (Recommended)" (DL-36). |
| P-37b | The earlier version's largest-value summaries | "Leave them out", as the account has it (DL-37). |

**Original decisions on OI-07 and OI-10. DL-59 supersedes the hold in OI-07.**

- **OI-07, the external hold on the Chirality Engine.** The Engine has managed install, verified launch and a tool path for all three harnesses. It has a contained session (a harness run inside limits for one host) for Codex only. Claude Code and Antigravity's are not built (the Engine's DEL-06-02), and its port of the Codex session (DEL-06-01) is not merged. DEL-11-03, and the per-harness limits of DEL-11-02, are held until the Engine has them. The tools (DEL-11-01) and the scripted client are not held. SWBPIPE pins an Engine revision 94 commits behind the Engine's `main`. The revision to pin is chosen when DEL-11-01 starts.

**Current basis for IF-24 (DL-59).** The Engine supplies contained adapters
for Codex, Claude Code and Antigravity in v0.5.0, commit
`c453129dd3ef078bbe10ebc1a93c69133d566558` (its `docs/embedding.md`).
That commit is a candidate. Choose the actual pin at DEL-11-01. Use the
Engine’s installation, update, verified launch, contained adapter and tool
bridge. SWBPIPE supplies the launch configuration, sandbox, transport,
provider relay, session and tool admission, and accounts for every effect.
A standard session cannot stand in for a contained one.

DEL-11-03 qualifies the chosen commit with all three harnesses. Change
the pin deliberately if necessary and repeat every affected check on the
one resolved commit, including DEL-11-01’s tools and DEL-11-02’s limits.
The owner lifted only the supplier-availability hold on DEL-11-03 and
the per-harness parts of DEL-11-02. Both stay in phase 4. No privacy,
qualification or release check is discharged by the supplier’s work.
- **OI-10, the earlier version stops building from the first move.** Moving a kept part with its history takes it out of the place the earlier version's crates expect, and CON-07 forbids editing them to compensate. So in phase 1 the hosted check, under its present name `harness`, is pointed at the new structure, and the earlier version's own build and tests are retired before the first move (DEL-01-01). The earlier version then runs only at `a47e75ffc9`: that is where the results are recorded (DEL-02-01) and where the browser copy's answers are captured (DEL-10-09). Keeping the check's name means branch protection needs no change; any change to which checks it requires is the owner's (repository settings).

**A risk the owner's answer to OI-04 brings (R-1).** Where a model is held to
expected values only, a change to the solver is checked against an
independent reference to engineering practice (CON-03), which shows the
result agrees with that reference under CON-02's rule, not that nothing changed.
Under the owner's answer C (DL-46) the reproduced set outside CON-01 is
1,308 requests (1,571 cases), G4 and the undeclared solves in section 11.
No result is recorded for comparison with the earlier version. The 28
typed successes refused by the value runner, including 24 undeclared,
count in neither sparse value-entry population. Preserve their original
outcomes and all applicable independent checks when they become solvable.
Before removing source recovery, refer each bound difference between
entries to the owner as section 11 requires. The risk and the owner's
decision are unchanged.

- **Taking out the certifying machinery (DEL-03-02, DEL-03-12).** The risk
  is greatest for moderately ill-conditioned cases and for a gap closing
  exactly at its clearance. `numerical_integrity`'s constructed
  ill-conditioned cases, `w16_nonlinear_motion`'s gaps and imposed motions
  (125 requests in the original trial) and `kd5_nonlinear`'s nonlinear-support requests (G4) are
  held to expected values; the scale cases of `t3_r1` are in the bound set.
- **When each is first checked.** DEL-03-11 settles the full inventory
  before removal. DEL-03-13 restores imposed support motion, operating
  conditions, inclined linear supports and the declared difference. The
  earlier trial's 23 unsettled requests do not cap that work. Check every
  solvable carried reference against its expected values at each removal.
  Name any reference or value still unavailable, including among the seven
  packages without an earlier solve, and apply CON-02 when first possible.
- **A case that already misses its reference.** Under ordinary publication,
  `t4_u5b` case AS-F-R misses the displacement criterion its set states, at 1.97
  times the allowed error in sparse mode (section 11). The owner
  decided on 2026-12-10 that engineering practice is enough for this criterion (DL-47), and accepted the same day the rule of pull request 740: for solved results CON-02's rule takes the place of the criterion the set states, and under it the case uses 0.13% of the rule. DEL-03-12 is no longer held on it (DL-50).
- **Friction in the plane (DEL-03-04) and hanger sizing (DEL-03-10):** their
  pressure-free requests, and their declared forms of models committed
  without a declaration (G4), are held to expected values.

The work carries this risk as the owner decided it. Each of these pieces of
work names, in its check, which of its models are outside CON-01. The
earlier version's results for those models are not recorded, so a
difference from them cannot be detected.

**Brought to the owner after the audit.** The counts and alternatives
in points 1 to 15 are historical. Section 11 gives the reproduction.
Three independent reviewers audited
this checkpoint over two rounds, and fresh examiners then examined the
repairs. They found things that do not hold in what the owner accepted at the
first and second checkpoints, or was told with pull request 735. Each is
corrected and was put to the owner here: what was accepted or told, what it
is now, and why. The owner accepted them all with the third checkpoint;
points 2 and 3 were questions, decided as they say.

1. **How many carried models are compared with the earlier version's
   recorded results.** Told to you with pull request 735, when you confirmed
   "Expected values only stands": 248 models (318 cases) compared, and 64
   (157 cases) held to expected values only. Now, counting each request the
   earlier version actually solves: between 451 and 1,914 requests compared,
   depending on point 2. Why: the first count read pressure declarations in
   committed files, most of which the earlier version converts before
   solving, and missed the requests its tests build. Your answer to OI-04
   (models that declared no pressure treatment are held to expected values
   only) is unchanged.
2. **A question for you: which of the earlier version's solved requests does
   CON-01 bind?** Every request below declares how its pressure is treated
   and was solved on the kept route. What separates them is where the
   request comes from:
   - **G1:** the request is in a committed file: 451 requests (531 cases);
   - **G2:** the tests change a G1 request (an option switched, a value
     changed): 292 (377);
   - **G3:** the tests build it where no committed model exists, from
     reference data, sweeps or a model written in the test: 1,085 (1,231).
     Many of these (at least 669) the tests also solve without a
     declaration;
   - **G4:** the tests build a declared form of a model that is a committed
     file or reference record declaring no pressure treatment, the kind of
     model you were told "declares none" (most of `kd5_nonlinear` and some of
     `hanger_sizing`): 86 (91).

   | Answer | Bound and compared | Held to expected values only | Packages with nothing bound (of the 47 whose requests are counted on their own) |
   | --- | --- | --- | --- |
   | A: G1 to G4 | 1,914 requests (2,230 cases) | 1,171 (1,440) | 8 |
   | B: G1 only | 451 (531) | 2,634 (3,139) | 29 |
   | C: G1 to G3 | 1,828 (2,139) | 1,257 (1,531) | 10 |

   Under every answer, eight packages have nothing bound, because all their
   requests declare none: `demo_friction_reversal_preload`,
   `op1b_difference_basis`, `rt_g5_s2_conditions`, `skew_restraints`,
   `t4_o13`, `w16_nonlinear_motion`, `numerical_integrity` and
   `physics_audit_regression`. So does `w16_nonlinear_motion_preload`, whose
   values are checked on another package's solve, and every package with no
   request of its own. CON-01's last sentence bears on the choice:
   "A carried model that did not declare how its pressure was to be treated
   is not part of this test, however the earlier version solved it." For a
   group left out, nothing is recorded and a difference in it is not
   detected. The rule that a test-built request is sorted by whether it
   declares a treatment was written after the second checkpoint was accepted,
   and was told to you with pull request 735 ("counted only when they are
   extracted"); you have not decided it. The work is written to go any of
   these ways. It now follows Answer C.

   Agent 0 recommends A. The owner chose expected values only when told that
   comparing these models would need a fresh run the earlier version never
   made. The audit showed that the earlier version's own tests already solve
   some of them on the kept route: the G4 requests. It does not solve the
   others the owner was told of on that route (`w16_nonlinear_motion`, twelve
   of `t4_u4a` and `demo_friction_reversal_preload`), and no answer binds
   those. C is the reading closest to the answer the owner has already
   given: it leaves out exactly the requests whose committed model declares
   no pressure treatment. B leaves 29 packages with nothing compared. This is
   Agent 0's recommendation; the decision is yours.

   **Decided, 2026-12-10: Answer C.** The owner: "We need to consider what
   appropriate tolerances would be. In that regard I would prefer option C"
   (DL-46). The bound set is stated in section 11.
3. **A question for you: one carried reference the rebuilt solver will miss.**
   In the `t4_u5b` package, case AS-F-R meets its independent displacement
   criterion only because of the certifying machinery CON-03 takes out. With
   ordinary publication its worst displacement is 1.97 times the allowed
   error in sparse mode (1.37 times in dense). Accepted: every carried
   expected value stands (CON-02). The work names the case at the removal
   (DEL-03-12) and keeps the criterion binding until you decide whether it
   stands.

   **Decided, 2026-12-10.** The owner: "Like my previous answer Engineering
   practice ought to be enough and we need to decode an appropriate
   threshold." (DL-47). Engineering practice is enough for this criterion;
   the threshold is the owner's to decide, on Agent 0's proposal. Until it
   is decided, the criterion as the set states it is neither met by
   weakening a check nor changed, and DEL-03-12 does not complete its step
   (c) on this case until the threshold exists. Decided since: the rule of
   pull request 740, which the owner accepted on 2026-12-10, takes the place
   of that criterion for solved results, and DEL-03-12 is no longer held on
   the case (DL-50).
4. **How the solver parts are moved.** Accepted: each part of the product
   is its own build unit from the first move, with 7 recorded departures from
   the order. Now: the solver kernel and the load records are moved as one
   build unit until a phase-3 piece of work (DEL-03-09, plain solve
   outcomes) separates them, because their code depends on each other both
   ways and the build tool refuses that between two units; meanwhile a check
   on the source holds each part to what it may call. There are 9 recorded
   departures. Why: the earlier version's code has those dependencies.
   The subsequent amendment DL-62 closes D-8 before use and supersedes
   the joint build decision here.
5. **What a project file keeps.** Accepted: the person could drop an old
   solve's results and solve again to get them back. Now: every recorded
   solve keeps its results in the file. Why: REQ-080 says the file holds the
   solves with their results, and REQ-034 promises identical results only on
   the same build and machine type.
6. **What a requirement may change in a recorded result.** Accepted: a
   piece of work could release whole recorded cases a requirement changes.
   Now: only the single result a requirement changes is released, named with
   its case and requirement; every other value in that case stays bound.
   Why: CON-01 says "that recorded result alone". The comparison also now
   runs through the solve process, the project file and hanger sizing.
7. **One more piece of work in phase 3, before the certifying machinery is
   taken out.** Accepted: the earlier version's second solve route is taken
   out in phase 3, and every model it solved is solved on the kept route
   instead. The reviewers found that the kept route refuses some of those
   models: imposed support motion, operating conditions, inclined supports
   and a declared operating-minus-sustained difference. Now: a new piece of
   work, DEL-03-13 (every kind the earlier version solved, on one route),
   makes them solvable in phase 3, before the first certifying part is
   removed, so that each removal is checked against their expected values
   when it is made. The largest group is 125 requests of
   `w16_nonlinear_motion`.
8. **Operating conditions.** Accepted: one piece of work in phase 4
   (DEL-03-03) made operating conditions solve input. Now: the uses the
   earlier version admitted come back in phase 3 with DEL-03-13; DEL-03-03,
   still in phase 4, solves each case with its own condition's pressure and
   contents, which neither of the earlier version's routes did (REQ-012),
   and grows from medium to large.
9. **The long serial orders you accepted (OI-06).** Accepted: case solving
   built by one piece of work and then changed by 13 more, one after
   another; the solver kernel by 1 and then 5. Now: 1 and then 14, and 1 and
   then 9. Why: the new phase-3 piece of work, and three pieces that change
   the nonlinear solve loop, which the first plan left out.
10. **Sizes and phases.** Accepted: 63 pieces of work: 7 small, 39 medium, 17
    large. Now: 64 pieces: 6 small, 38 medium, 20 large. The new phase-3
    piece is large. The recording of the earlier version's results (DEL-02-01)
    grows from medium to large, because it needs a way to write out each
    request, which the earlier version lacks; DEL-03-03 grows from medium to
    large (point 8); the build-order check (DEL-01-03) grows from small to
    medium, for the source check of point 4. The piece that answers the
    window's calculations natively (DEL-10-09) moves from phase 3 to phase 2,
    because without it the window cannot show quantities, apply an edit or
    read a result on the first path.
11. **The account of the earlier version's parts.** Accepted: 16 moved
    unchanged, 67 adapted and 34 left. Now: 12, 72 and 33. Why: five parts
    marked as moved unchanged are in fact changed; and the user-loads crate,
    marked as left, is needed by a carried benchmark, so it moves with that
    benchmark as its test support, outside the product.
12. **Reference packages.** Accepted: 58 carry, 3 wait, 11 do not carry.
    Now: 59, 3 and 10. Why: `op1b_difference_basis` holds independent
    operating-minus-sustained values for gaps that close and rests that lift
    (its V-1 and V-2), which bear on REQ-011, REQ-018 and REQ-020.
13. **Scope counts.** Accepted at the first and second checkpoints: 225
    items, 195 in scope, 28 out and 2 undecided. Then, when the basis moved to
    the PRD of pull request 735 (DL-38): 226 items, 197 in, 28 out, 1
    undecided. Now: 198 in and 27 out. Why: the item "SWBPIPE does not ship,
    reproduce or interpret a published code or standard" is a prohibition,
    and a prohibition is counted in scope (DL-05). Nothing the product does
    or does not do has changed.
14. **How the model's records may change (IF-02).** Accepted: provisional
    until each field is confirmed. Now: free until the first release and
    versioned from it, with every field the requirements name defined by the
    piece of work that defines the records. Why: a provisional form must name
    the piece of work that settles it, and none was named.
15. **The risk you accepted with OI-04 (R-1)** now reads with the counts of
    point 2, above.

**For the owner, from the follow-up to project setup's first findings
(DL-49).** No phase changed. One piece of work was split, two sequences
are longer, one requirement is made explicit, two matters of precision are
settled, and one risk is named:

- The setup step (DEL-05-05), sized again from the start, was over the limit
  of a large piece once it had to change how the solver refuses a model,
  under CON-01. Its work on the solver is now a piece of its own: the
  solver's admission check, complete (DEL-03-14, large, phase 4). There are
  now 65 pieces of work: 6 small, 37 medium, 22 large. Case solving is now
  changed by fifteen pieces of work in turn, where you accepted fourteen at
  the third checkpoint; the new piece comes just before the setup step.
- The import of a PCF layout (DEL-09-04) now needs that new piece
  (DEL-03-14), which makes the solver refuse an unclassified component or an
  undefined support, and the setup step (DEL-05-05), which lists them. All
  three are in phase 4, and the import is built alongside, but it is done
  only after the setup step, the last of case solving's order (now sixteen
  steps).
- The operations (DEL-05-02) need the model records (DEL-05-01).
  The native session (DEL-10-01) holds the operations and supplies the
  capability list on which DEL-05-03 offers undo and redo. DL-49 (C)
  lengthened the path through undo from three to six pieces. Its count
  describes that setup decision. For the current order distinguish
  the native comparison from the shell and table demonstration (§16).
- Before a solve, the setup step shows every reason the solver would refuse
  the model (REQ-004). The earlier version's check run without solving
  missed some refusals the solve makes later (a kinked pressure region, a
  load the solve cannot apply, an undefined modulus basis); the setup step
  (DEL-05-05) shows them, and the new piece (DEL-03-14) makes the check
  find them.
- When the person confirms a value the assistant entered, the assistant's
  mark goes (REQ-071) and the value's recorded origin is kept as it was, with
  the confirmation recorded beside it. The PRD does not say which; this way
  loses nothing, and the report can show both (REQ-002).
- For the first release, the only finding the import of a layout adds is the
  one REQ-066 names: one weight repeated across unlike components.

- A risk to CON-01's recorded results. The earlier product's own solve
  passes some cases through retained-source recovery, which the rebuild
  removes (DEL-03-02); the other entry, which its tests sometimes use, does
  not. CON-01 can then fail in two ways: a recorded case no longer solves,
  which no condition estimate exempts, or a value moves beyond the allowance
  in a case that is not exempt. Of the committed documents in the current
  format, the two entries agree on every one in a carried package (15) and
  differ on the 13 retained-source fixtures, none of them carried: on 11
  values move (on `n05` by 85 times the allowance, in a case whose recorded
  condition estimate is 1.06e-11, below 1.5e-8, so exempt from the numerical
  part), and on 2 (`n06`) the ordinary path does not solve. A case a
  maintained test generates (`w16_exact_equivalent_static`'s seismic
  companion) also differs. Whether any bound request differs, and how, is
  listed by the capture (DEL-02-01), and before source recovery is removed a
  bound request on that list is brought to you (DEL-03-02). Pull request 719
  compared the committed build with six certification layers switched off
  over 1,606 models and found no failure outside the exempt cases; its text
  does not name the six layers.

**For the owner, from the follow-up to setup's second findings and the PRD
of pull request 740 (DL-50).** No phase changed and no order is longer. One
size changed: the first removal of the certifying machinery (DEL-03-02) is
now large, because it also makes the measurement before removal; there are
65 pieces of work, 6 small, 36 medium and 23 large. In plain words:

- The tolerances are settled as you decided them. A solved result is held to
  its expected values by CON-02's rule, which takes the place of any
  tolerance a reference states; CON-01 is unchanged. The `t4_u5b` case that
  missed its own criterion no longer holds up the second removal step
  (DEL-03-12).
- Four carried sets judged their certified rows (member, support and
  nonlinear slot rows) only by the certifying machinery's own bound, so
  without the machinery those rows had no criterion: `kd5_nonlinear`,
  `kd5_nonlinear_preload`, `w16_nonlinear_motion` and
  `w16_nonlinear_motion_preload`. Those rows now have CON-02's rule, as
  every solved result does, the tolerances these sets state for their other
  solved results (`w16_nonlinear_motion`'s for displacements among them)
  being replaced by it too; what CON-02 keeps stands, such as the prescribed
  displacements, which are imposed, and the applied cold load, which is
  formed without a solve. Some other sets have a clause that rests on the machinery
  and falls away (`t4_u4a`, `w16_timoshenko_partial_wind`,
  `skew_restraints`, `friction_one_way_normal`, `rt_a3_nonlinear`). That is
  what is known today; DEL-02-02 confirms it when it moves the sets, and
  anything further found then takes the same rule.
- Before any of the certifying machinery is taken out, every carried
  reference the solver can solve is measured against the rule with all of
  that machinery off, and what CON-02 names is brought to you first
  (DEL-03-02). The decomposition had this look before the third of five
  steps; the PRD now has it before any.
- Four new items: the rule itself, how a reference shows a physical effect,
  the measurement before removal, and that no credentials enter the
  repository (SOW-238 to SOW-241). 241 items: 214 in, 27 out.
- Changed criteria, every one quoted old and new in the pull request; among them, two that reword accepted criteria: a change runs the tests
  of every part that depends on what it touches, not only that part's
  (DEL-01-02, as CON-04 says "the tests it bears on"); and the real-window
  runner is complete on a window built for the purpose, the product's window
  getting the hook from the native side (DEL-01-04, DEL-10-01), and the first
  real step on it being the window shell's (DEL-10-06). A change that
  touches no part, such as reference data, runs the tests that read it.
- A hosted Mac can open and drive the real window (UB-14, tried twice).

**After setup's review of the scopes (DL-51).** The owner approved the
text at `6cc5f0c2ee` (pull request 751).

- Measure before taking out anything that certifies a result. The held
  solve on the other route computes a standing too. Keep it running for
  comparison until the measurement, then take it out and check that the
  exact route still gives identical bytes.
- A large engineering number or factor is no reason in itself to refuse
  the model. Check integers exactly where the field requires one. Test
  the results the earlier entry refused, including cancellation.
- State which way is up. Keep it visible and ask when it is needed and
  missing.
- Give the hydrostatic test its own pressure and contents, and temperature
  where needed. Reuse is explicit. Choose support behaviour as in any case.
- Keep the wall membrane value. Show separately what pressure contributes
  and what the axial force without pressure contributes. Friction acts as
  one resultant in the plane unless movement is physically confined.
  Release no result in advance. Show every change against independent
  values and bring any gap or changed state to the owner.

The first cantilever starts with prepared properties only, then runs again
from empty when the forms are in place. No phase changes. At DL-51, 5 of 65 pieces
were small, 35 medium and 25 large. The support references and results
tables grow to large and the model file to medium.

**Amendment approved at `af53cb5d84` (DL-52).** A case and a combination use the same
stress calculation. The weight check and load generation use the same
weights. The balance shows what was applied in the solve being read.
Three pieces grow from medium to large without changing phase (section 20).
DL-52 left one support question open. The owner subsequently delegated
that choice to Agent 0, who settled it in DL-73.

**Support loads when a case leaves out a support (DL-73).** A solved
case can deliberately leave a support out under REQ-016 or REQ-017.
Keep the case, support and state visible. The support exerts no force
or moment on the pipe in that case, so its contribution to an algebraic
sum, absolute sum or square root of the sum of squares is zero. Never
publish that contribution as a measured or solved zero load.

Apply the rule separately at each support. Carry the excluded sources
through nested combinations. If every operand leaves that support out,
the combination also leaves it out and gives no load there. Otherwise
the combined value is eligible for extrema, even when it is zero.
The rule changes no other support or quantity.

Named envelopes, nested envelopes and the automatic support summary
take extrema only over eligible values. A real zero and a reaction at
a locked support qualify. A deliberate omission cannot govern. With no
eligible value, show the omissions and give neither an extreme nor a
source. For example, if A gives +8 kN and B leaves the support out,
B minus A gives −8 kN. The envelope over A and B alone has both limits
at +8 kN from A.

Only an explicit exclusion in a solved case establishes this state.
An absent support, missing reading, failed case or unformed combination
cannot supply a zero term. Keep the existing failure rules for sums
and named envelopes. The automatic summary still reports available
values and every omission.

**Application core (DL-72).** DEL-10-01 supplies the worker protocol
and shared provider. DEL-07-01 connects the reader to that provider.
Keep these edits visible in the work order. A wrong worker reply can
change a published number or its identity, so MOD-18 is high consequence.
This adds review information and changes no permission or tolerance.
Revision, authority, job custody and file decisions share one boundary.
A caller must act on the right open state with the right authority. The cost is contention at that boundary. At the Phase 2 integration, check whether two services
with different handlers can be added independently and whether a
file act can be refused before any chooser opens. If either fails,
repair the provider before relying on it. Reconsider a separate build
unit if independent changes still require repeated edits to the same
code. No module, steward or build dependency changes here.

**Verification after activation (DL-71).** The owner approved the change
in direction on 2026-12-19. This amends DL-54 and supersedes the review
exception in DL-60. It is a project decision under Library 3.11.0.
It departs from the verification and failing-main provisions of
`software-activation.md` and `project-entry.md` in that edition’s
`project-setup` workflow. It replaces mandatory coverage and mutation,
ends reduced review, changes the response to incomplete runs on main
and adds a cost review before repeated repairs. Adopt the scopes first.
The existing checks and standing rule remain in force until their
reviewed replacements merge together. No pending check becomes a pass.

Every pull request has independent review. Keep examination of the checks
before reliance and of the exercised product at completion. Keep the
author’s trial and the reviewer’s decisive comparison on the reviewed head.
The real-window demonstration in §16 remains separate from a trial of the
runner. A missing decisive test or an untested acceptance criterion blocks
the pull request that bears on it.

Before merge and on each push to main, verify the complete change under
DL-88. An ordinary source pull request can defer indirect-only package
suites. A push can rely on one complete passed PR run under DEL-01-02
REQ-011. Preserve the direct and data consumer tests, generated
outputs, safety, dependencies, permissions, numerical comparisons under
§15 and adverse controls. Use the installed application where the change
bears on its behaviour. Run the full suite nightly and on dispatch.
Read compiler and runtime coverage as evidence of execution, with its
limits. A reviewer or author may test a specific fault. Neither coverage
nor an exhaustive mutation run is a condition of merge.

DEL-01-07 defines the time budgets and intervention points. No time
limit grants a pass. A confirmed material regression blocks wherever
found. Report incomplete extra work without stopping unrelated changes.
For missing required evidence on main retry once at that commit, then
block what it affects until recovered. When its reach is uncertain,
block every merge except a repair or revert until recovery.

**Open issues the work carries** (no decision asked now):

- **IF-24:** pin the Engine at DEL-11-01 and qualify it at DEL-11-03 (DL-59).
- **UB-01 to UB-10, UB-12:** behaviours still to establish in SWBPIPE (section 18). UB-14, the hosted runner opening the real window, has been tried and holds, with what it did not establish stated there.

- **UB-03:** the scripted client still has to reach the real endpoint through the Engine. DEL-11-01's first check tries it, and section 18 gives the fallback.
- **UB-13:** frame time on the least machine is untried and close to the limit. It is probed at DEL-10-07, before phase 4, and measured at DEL-12-05.
- **The risks in removing the certifying machinery** (section 11): moderately ill-conditioned cases, and a gap closing exactly at its clearance. They are held case by case to CON-01 where CON-01 covers them, and to expected values alone where it does not (R-1).
- **Expensive checks:** the pieces of work whose check is not cheap to run on every change (section 16). In each case the expensive run is made once at the end of the work, and a small model is used for every change.

## 20. Counts

| | |
| --- | --- |
| Revision | final package for the third checkpoint, 2026-12-10, on the second checkpoint accepted at `56415a202a`, repaired after the audit's two rounds and the examination of that repair; accepted by the owner at the third checkpoint, 2026-12-10, at `e70c79adb1`; reconciled with the PRD of pull request 737 (DL-48); setup's first findings answered (DL-49); setup's second findings answered and the PRD of pull request 740 reconciled (DL-50); the list of what setup's scopes could not settle answered (DL-51, approved at `6cc5f0c2ee`); amendments to the published entries and staging (DL-52, approved at `af53cb5d84`); census correction (DL-53, approved at `ac26fbeab2`); phase 1 checks (DL-54) |
| Items | 241: 214 IN, 27 OUT, 0 TBD |
| Areas of work | 12 |
| Pieces of work | 70 (size S 5, M 33, L 32, XL 0) |
| Objectives | 17 |
| Items without an area of work | 0 |
| IN items without a piece of work | 1: SOW-210, CON-10's account, which this checkpoint delivers |
| Objectives without a piece of work | 0 (OBJ-017 is carried by this checkpoint and DEL-01-06) |
| Parts of the product; entries they publish | 25 (24 accepted, 1 external); 30 (29 accepted, 1 existing) |
| Parts without a steward | none |
| Entries without one definer | none. IF-24's pinned revision is chosen at DEL-11-01 (section 19); IF-18's definer is DEL-09-04 since OQ-6 was settled (DL-48) |
| Parts not yet built without a piece of work that builds them | none |
| Contended parts | 18, each with a treatment (section 15). For each: the pieces of work and areas of work that land in it; how many are in its orders; how many only add through an extension point, which is not contention. MOD-02: 5 from 3; 5 in order, including conditional removal. MOD-03: 11 from 1; 11 in order. MOD-04: 12 from 6; 6 in two orders; 6 through IF-05 (DEL-03-05, DEL-03-08, DEL-03-09, DEL-03-10, DEL-04-02, DEL-09-03). MOD-05: 5 from 2; 5 in order. MOD-06: 2 from 1; 2 in order. MOD-07: 17 from 4; 16 in order, a cost the owner accepted at 15 (DEL-03-14 split from DEL-05-05 after, DL-49). DEL-08-01 adds only a test of its own. MOD-08: 5 from 2; 5 in order. MOD-09: 16 from 7; 5 in order, one of which (DEL-05-04) also adds through IF-08; 11 only through IF-08 (DEL-03-03, DEL-03-05, DEL-03-06, DEL-03-07, DEL-03-10, DEL-04-01 to DEL-04-03, DEL-05-05, DEL-08-01, DEL-09-04). MOD-12: 2 from 1; 2 in order. MOD-14: 5 from 2; 5 in order. MOD-15: 3 from 1; 3 in order. MOD-18: 2 from 2; 2 in order, including conditional removal. MOD-19: 28 from 10; 11 in five orders (DEL-06-01, DEL-06-02, DEL-07-01, DEL-08-01 and DEL-11-02 also add through IF-29); 16 only through IF-29 (DEL-03-03, DEL-03-10, DEL-04-03, DEL-05-03 to DEL-05-05, DEL-06-03, DEL-06-04, DEL-07-03, DEL-08-02, DEL-09-01 to DEL-09-04, DEL-11-03, DEL-11-04); DEL-03-07 adds a test of its own. MOD-20: 2 from 1; 2 in order. MOD-21: 4 from 2; 4 in order. MOD-22: 2 from 1; 2 in order. MOD-24: 4 from 2; 4 in two orders. MOD-25: 23 from 8; 11 in five orders; 12 through IF-28 (DEL-03-10, DEL-05-04, DEL-06-02, DEL-06-03, DEL-07-03, DEL-08-01, DEL-08-02, DEL-09-01 to DEL-09-04, DEL-10-10). The orders are in section 15. |
| Contended parts without a treatment | none |
| Recorded departures from the order | 11 (D-1 to D-11), each with the piece of work that removes it |
| Earlier version's parts accounted for | 136: 10 moved, 74 adapted, 14 written again, 33 left, 5 left for later |
| Reference packages | 72: 59 carry, 3 wait, 10 do not carry |
| Open issues by type | PRD open questions: none (OQ-6 settled in REQ-066, DL-48). External holds: none (DL-59). Risk carried: 1 (R-1). Untried outside behaviours: 12 open and 2 established to the extent stated (UB-01 to UB-14; UB-03 and UB-13 would change the structure if false; UB-14 tried and true). Expensive checks: 8 (DEL-02-01, DEL-10-07, DEL-11-03, DEL-12-01 to DEL-12-05). Item without a piece of work: 1 (SOW-210, delivered by this checkpoint). At setup: none (F-08 decided by the owner: phase 5, P-43c). Brought to the owner after the audit: 15, all accepted, the two questions decided (DL-46, DL-47). DL-73 settles the treatment of deliberately left-out supports in sums and extrema. The kept files under the private folders: the 34 model documents `annular_bend_elasticity`'s generator reads, which DEL-02-02 moves first, their handling decided by Agent 0 as scope detail and given to setup; the 55 files under `validation/caepipe_correlation/` are left with the comparison harness (DL-50). |
| DL-54 decision | The owner’s delegation to Agent 0 requires independent review and passing checks (pull request 762). |

## 21. Decisions taken in preparing this

| | Decision | By | Reason |
| --- | --- | --- | --- |
| DL-01 | New numbering for items, objectives, areas of work, pieces of work, product parts and published entries. Sources are the PRD's own REQ, CON and OQ references and section numbers. | Agent 0 | A new decomposition of a new PRD. The earlier version's decomposition is evidence, not a predecessor. |
| DL-02 | The decomposition says what the earlier version's parts are and where they are, and at this checkpoint what happens to each, as CON-10 needs. It gives no history and no account of what that code did. The Chirality Engine is treated as another project's part. | Agent 0 | CON-10, and the owner's direction not to write an account of the earlier version for the rebuild to read. |
| DL-03 | The decomposition is written in `execution/_Decomposition/`. The earlier version's `SOFTWARE_DECOMP.md` and `_LATEST.md` are removed from that folder; Git keeps them at `a47e75ffc9`. | Agent 0 | That folder on `main` holds the current decomposition. The method forbids `_LATEST` pointers. Nothing on `main` reads either file. |
| DL-04 | CON-04 is accepted scope for the checks and the environment (SOW-197, SOW-198, OBJ-013). Its pieces of work (DEL-01-01 to DEL-01-05) are placed ahead of the product work. | Agent 0 | The method lets such work rest on an accepted item and objective. |
| DL-05 | One item per thing that can be checked on its own. A prohibition is `IN`. Something left out is `OUT`, with a note saying whether it is only for the first release. | WORKING_ITEMS | The owner can check each item against one sentence of the PRD. |
| DL-06 | The working document is named `DECOMPOSITION.md`, and its decisions are numbered `DL-`. | WORKING_ITEMS | The earlier version's code and evidence cite "`SOFTWARE_DECOMP.md` §12, DEC-nnn". Reusing that name or those numbers would make those citations point at the wrong decision. |
| DL-07 | Items are kept only in `ScopeLedger.csv`; pieces of work in `Deliverables.csv`; the CON-10 account in `EarlierVersionAccount.csv`. This document counts and groups them and does not copy them. | WORKING_ITEMS | One copy, so the two cannot disagree. |
| DL-08 | Host paths, private material and anything about how CAEPIPE performs are not written here. Inputs are named by what they are and who holds them. | WORKING_ITEMS | `docs/IP_AND_DATA_BOUNDARY.md`; CON-05; REQ-062. The repository is public. |
| DL-09 | Items and objectives are renumbered in the order of the revised PRD. | Agent 0 | Nothing in the withdrawn candidate was accepted, and nothing refers to its numbers. |
| DL-10 | Friction is one choice per case covering every friction support, which the person can change for a single support in that case; the setting and any change are shown, never applied silently (SOW-066). | The owner, 2026-12-09 | Answer to F-01, given with the acceptance of the first checkpoint. |
| DL-11 | The five categories are offered and the engineer can type any other name; a rule pack chooses by whatever name was used; SWBPIPE attaches no check or limit to any category (SOW-061). | The owner, 2026-12-09 | Answer to F-02. |
| DL-12 | "Sorting is enough": reading the largest values first is met by sorting any table of results under REQ-040, with no summary of largest values and no new item (SOW-003). | The owner, 2026-12-09 | Answer to F-03. It differs from the candidate's recommendation. |
| DL-13 | The kept solver is moved unchanged first (DEL-03-01). The second route is taken out as its own step, held to identical results (DEL-03-11). The certifying machinery comes out in two pieces of work and five steps, each held to CON-01 (DEL-03-02, DEL-03-12). | WORKING_ITEMS | Each step changes one thing, and each has a check that shows whether that one thing changed a result. |
| DL-14 | The earlier version's results are recorded (DEL-02-01), and the reference packages classified and moved (DEL-02-02), before any piece of work that changes solver code. The new expected values (DEL-02-03, DEL-02-04) come before the mechanics they check. | Agent 0's direction; WORKING_ITEMS | CON-01, CON-02, CON-03. |
| DL-15 | Six of the earlier version's combination gates refuse what REQ-018 would form; they are refusals CON-09 overturns, and they go. A rule REQ-018 states is kept. | WORKING_ITEMS | CON-09; REQ-018 names the rules. |
| DL-16 | The support-law check is kept as a named warning on the case it concerns, never withholding every case. | WORKING_ITEMS | REQ-030, REQ-031. A failing support law is something the engineer should be told. |
| DL-17 | The force-scaled solve for cases that overflow or underflow is ordinary numerical handling, kept and held to CON-01. | WORKING_ITEMS | It scales and solves; it certifies nothing. |
| DL-18 | REQ-017's expected values are written new (DEL-02-03); the held-status package is read but does not carry. | WORKING_ITEMS | It holds every support's state; REQ-017 asks only that lifted rests be left out. |
| DL-19 | The window receives a read-only view of the model for each revision, and pages for results. | WORKING_ITEMS | Forms that read the model while drawing stay synchronous; every edit already sends the whole model today, so this is no worse. |
| DL-20 | The reader of CAEPIPE's printed results is rewritten from public documentation and observed format behaviour. | WORKING_ITEMS | Its layout rests partly on private notes; `docs/IP_AND_DATA_BOUNDARY.md` §6.2 admits public documentation and observed behaviour. |
| DL-21 | The certifying machinery's load pushes in `certified_loads.rs` are adapted into plain pushes, not removed. | WORKING_ITEMS | They carry the case's real loads into the solve. |
| DL-22 | The earlier version's constraint, equipment-interface and assumption records, with their operations, are left. | WORKING_ITEMS | No requirement asks for them (CON-10: "serves a requirement here"); section 5 excludes route checks. |
| DL-23 | The preview before a reconnect or a bend insertion is kept as the form's own preview-then-commit step. | WORKING_ITEMS | The queue goes; the person's check before a topology change does not need it. |
| DL-24 | Report warnings are selectable. | WORKING_ITEMS | REQ-082 lists the warnings among what the person chooses. |
| DL-25 | The examination of order and depth was made by one TASK that did not prepare the proposal, on the draft at `0f3f5e69d6`. It returned 17 findings; each was taken into the proposal or listed in section 19. | WORKING_ITEMS | `product-structure.md`, "Examine the proposal before the checkpoint". |
| DL-26 | The kept solver is moved first (DEL-03-01), whole, into the parts it comes from; the model records, loads, stresses, combinations and checks are then taken out of case solving one at a time, each recorded as a departure until it is. | WORKING_ITEMS | The records are defined inside the solver today, and the solver refuses any field it does not know; the move must come before anything that changes what the solver reads. |
| DL-27 | Case solving is split from loads and from stress recovery (MOD-05, MOD-06, MOD-07), along crates the earlier version already has. | WORKING_ITEMS | Three decisions the PRD keeps apart; it takes two pieces of work out of the longest order. |
| DL-28 | Every capability SWBPIPE has is declared once (IF-29); the window's commands and the assistant's tools are served from that list, and file acts are declared for the person only. | WORKING_ITEMS | REQ-070 asks the tools to cover what the person can do; declared in every layer, they drift apart, as the earlier version's nine declarations show. |
| DL-29 | Each kind of result declares once its unit, sign, axes, place, section and how it combines (IF-05); member and support axes are produced when a case is solved (DEL-03-09), so combinations are formed in the axes values are reported in. | WORKING_ITEMS | REQ-018; rotating after an absolute sum or a square root of the sum of squares would give wrong values. |
| DL-30 | The model records the requirements name are defined once, up front, by DEL-05-01, as a provisional entry, instead of being added by each capability. | WORKING_ITEMS | The PRD names every field; one definition avoids seven pieces of work editing the same records. Note (DL-49): "provisional" no longer holds; since the third checkpoint IF-02 is free until the first release and versioned from it (section 19, point 14). |
| DL-31 | Reference models are generated by one translator from each package's captured request, not re-authored by hand. | WORKING_ITEMS | One source for the recorded results and the carried packages; a change to the records updates the translator, not 60 models. |
| DL-32 | Opening and saving a model file (DEL-06-04) and entering a case with a point load (DEL-10-10) are split out early, so the thin path can be used in the window. | WORKING_ITEMS | The first thing the owner sees needs both. |
| DL-33 | The rack is probed early (DEL-10-07) and measured at the end (DEL-12-05), with a cheap regression between. | WORKING_ITEMS | Phase-4 work changes what is measured; an early probe still shows whether the limits are in reach. |
| DL-34 | OQ-5: one project file holds the model, its history, the recorded solves with their results, the export records and the imported CAEPIPE results; crash recovery and backups stay on the machine; libraries and rule packs stay their own files. | The owner, 2026-12-09 | "Everything in one file (Recommended)". |
| DL-35 | Carried models that declared no pressure treatment are left out of CON-01's comparison and held only to their independent expected values; nothing is recorded for them at `a47e75ffc9` on either route. DEL-02-01, `ReferenceClassification.csv` (column `CON01`) and the checks of DEL-02-01, DEL-03-02, DEL-03-11 and DEL-03-12 are reworked to it; the risk is R-1. | The owner, 2026-12-09 | "Expected values only". Not the recommendation. Asked again with the counts and R-1 known (248 models and 318 cases stay in CON-01's test; 64 models and 157 cases leave it), the owner answered "Expected values only stands"; written into CON-01 by pull request 735. The counts were corrected after the audit (DL-39). |
| DL-36 | The earlier version stops building from the first move; `harness` checks the new structure from phase 1, keeping its name. | The owner, 2026-12-09 | "Yes, accept that (Recommended)". |
| DL-37 | The earlier version's largest-value summaries are left out. | The owner, 2026-12-09 | "Leave them out". |
| DL-38 | The basis moves to `docs/PRD.md` at `592eb3829b` (pull request 735). Items reconciled with its words, identifiers kept: SOW-003 (section 3 A step 4 and REQ-040), SOW-061 (REQ-014), SOW-066 (REQ-016), SOW-104 (REQ-040), SOW-164 (REQ-080; was TBD, now IN, home PKG-06, covered by DEL-06-01) and the notes of SOW-189 (CON-01). One item is added, SOW-226 (REQ-080: the file and version each library value and rule-pack outcome came from), covered by DEL-06-03 and DEL-08-02. No disagreement in substance between the decomposition and the revised PRD was found. | WORKING_ITEMS | Agent 0's direction of 2026-12-10. |
| DL-39 | The CON-01 counts are corrected. A model is a request the earlier version actually solves for a carried package; most committed files are in formats it no longer reads as files, and its tests convert them. Logging every request the maintained tests of every crate that solves a carried package's request (and the Python tests that reach the runner) solve at `a47e75ffc9`, counted once by complete input across all packages, with dense-only requests solved again in sparse mode: 1,914 requests (2,230 cases) declare a pressure treatment and solve on the exact route in sparse mode, in four groups (G1 committed and declared 451/531; G2 test variants 292/377; G3 built by the tests where no committed model exists 1,085/1,231; G4 declared forms of models committed without a declaration 86/91); 1,171 (1,440) declare none. Which groups CON-01 binds is the owner's (section 19); only those are recorded. `op1b_difference_basis` carries its V-1 and V-2 values (59 carry, 10 do not). The owner was told 248 and 318, 64 and 157, with pull request 735; corrections during the audit gave 542 and 728, then 1,793 and 2,056, then 1,914 and 2,230 with one request counted twice. | WORKING_ITEMS, from the audit's two rounds and the examinations of the repairs (Gemini 4 Neon, GPT-6.2 Astra, Claude Fable 5.2), 2026-12-10 | Section 11, R-1, section 19 and `ReferenceClassification.csv` follow; the owner's answer to OI-04 is unchanged. |
| DL-40 | What the second checkpoint accepted in sections 13 and 14 is corrected where it did not match the earlier version's code. DependsOn adds MOD-03 to MOD-04 and to MOD-05, MOD-03 and MOD-05 to MOD-06, MOD-03 and MOD-05 to MOD-08, and MOD-03 and MOD-07 to MOD-09, each in the order. D-8 is added (the cycle between the solver kernel and the load records, removed by DEL-03-09). D-2, D-4, D-5 and D-7 are rewritten to the dependencies the code has; D-4's modal dependency and D-7's report-standing dependency are detached at the move by DEL-03-01 and DEL-05-02. Parts and entries the owner accepted are marked `accepted`. IF-02's rule is free and versioned from the first release, with later changes in MOD-02's order; IF-15 has one definer. SOW-110 moves to DEL-10-04, whose check shows it. SOW-226 stays with OBJ-002 and OBJ-011: libraries already serve OBJ-001 through SOW-024 and SOW-086, and its rule-pack half does not. | WORKING_ITEMS, from the audit's first round (Gemini 4 Neon, B-2 to B-4, N-4), 2026-12-10 | Brought to the owner at the third checkpoint as a change to what was accepted at the second. |
| DL-41 | Further corrections from the audit. CON-01 releases only the recorded result a requirement changes, named with its case and requirement, and no longer whole cases; DEL-03-03 releases nothing. CON-01's comparison also runs through the solve process (DEL-10-01), the project file (DEL-06-01) and hanger sizing (DEL-03-10); combinations carry their independent expected values. DEL-10-09 moves to phase 2, before the thin path is run in the window, which without the browser copy it replaces starts but cannot display quantities, apply an edit or read a result; MOD-19's order becomes DEL-10-01 > DEL-10-09 > DEL-10-08 > DEL-12-01. Section 12 no longer lets results be dropped and solved again. The activity objectives are qualified at the acts on files REQ-076 keeps with the person, and DEL-11-01 carries the fallback of section 16. The phase-3 probe states what it can observe. The removal checks name each model outside CON-01 that cannot yet be solved, with the piece of work that can. | WORKING_ITEMS, from the audit's first round (GPT-6.2 Astra, findings 3, 5, 6, 8 and 9), 2026-12-10 | Brought to the owner at the third checkpoint (section 19). |
| DL-42 | Corrections from the third reviewer's first round. The account: P-07a, P-11b, P-24, P-52 and P-64 state a change, so are `adapted` (11 moved, 72 adapted); P-64 and P-66 are translated (DL-31); P-08's change goes to DEL-03-11, which now says that the exact route takes a model with no pressure without asking for pressure data it does not need, and that a bend takes a flexibility factor in each plane; P-19a is run as it is by DEL-02-01 and moved by DEL-03-01. DEL-03-03, DEL-03-05 and DEL-03-06 change the nonlinear solve loop, so land in MOD-03, whose order grows to nine. SOW-124 is a prohibition, so `IN` (DL-05); SOW-002 says what PRD section 2 says, without an added list. The terms of OI-07 and OI-10 are written out again in section 19. | WORKING_ITEMS, from the audit's first round (Claude Fable 5.2), 2026-12-10 | The account totals change what the owner accepted at OI-02; brought to the owner at the third checkpoint (section 19). |
| DL-43 | After the audit's second round, Agent 0 as integrator decided three choices. The solver kernel and the load records move as one build unit until DEL-03-09 removes their cycle (D-8), allowed by DEL-01-03 as that unit and no other; the runner is adapted, its detachments named. A kind of model is made solvable on the exact route before the certifying machinery that bears on it is removed: DEL-03-13 is added in phase 3, after DEL-03-11 and before DEL-03-02, for imposed support motion, operating conditions, inclined linear supports and the declared difference, because DEL-03-11 is already large. Whether test-built requests are carried models is put to the owner with both answers. DEL-02-01 grows from M to L for its request serializer. Also: IF-03 and the checks of DEL-03-04 and DEL-03-08 release single results only; OBJ-008's carrier widened; DEL-02-02 at 59 and 10; D-9 for two tests against the order; MOD-19 declares MOD-01 and MOD-05; the U4A text corrected. | Agent 0 (HELP_HUMAN), as integrator, 2026-12-10 | Repair of the candidate after the review's two rounds; the corrections to what the owner accepted are in section 19. |
| DL-44 | Repairs after the first round of the examination of DL-43's repair. The inventory is regrouped into G1 to G4 and three answers are put to the owner (DL-39). The user-loads crate (P-14b) moves with the mechanics benchmark as its test support, outside the product, because the carried benchmark and the moved runner need it. DEL-01-03 checks the calls inside the interim unit; DEL-03-09 shows the two units build apart. DEL-03-11's check is limited to what it owns; DEL-03-13 also lands in MOD-03 (the inclined-direction gate), takes operating conditions as solve input from DEL-03-03, and is named in P-09b, P-09c and P-11a. Every check that said "CON-01 on every other recorded case" now keeps every recorded value and state except a named single result; DEL-04-01 checks its combinations against expected values. `t4_u5b` AS-F-R is named at DEL-03-12 and put to the owner. D-3 covers case solving's dependency on combinations. | WORKING_ITEMS, from the examination's first round (GPT-6.2 Astra, Claude Fable 5.2), 2026-12-10 | The changes to what the owner accepted are in section 19. |
| DL-45 | After the examination's second round, Agent 0 as integrator decided its repair. Recorded means bound: DEL-02-01 records results only for the groups the owner's answer binds; for a group left out nothing is recorded and a difference in it is not detected; the capture still sorts every request and can be repeated at `a47e75ffc9`. One request counted under two packages is counted once (pressure-free 1,171/1,440). Thirteen hanger requests built from models written in the test code move from G4 to G3 (18 in G3 in all), and six preload requests move to G4 (23 in G4, where 17 were) (G4 86/91; Answer C 1,828/2,139). DEL-03-03 solves each case with its own pressure and contents (REQ-012), which neither earlier route did, in phase 4, and grows from M to L; DEL-03-13 keeps the uses the earlier version admitted. DEL-01-03's source check applies each part's own permissions to every call it makes, in the interim unit and out of it, and grows from S to M. Section 19 says what was told with pull request 735 rather than accepted at a checkpoint, compares the serial orders like for like, gives AS-F-R as 1.97 and 1.37 times, and gives Agent 0's recommendation as Agent 0's. | Agent 0 (HELP_HUMAN), as integrator, 2026-12-10 | The changes to what the owner accepted are in section 19. |
| DL-46 | CON-01 binds G1, G2 and G3 (Answer C): 1,828 requests (2,139 cases). G4, the declared forms of models committed without a declaration, is left out with the requests that declare none: nothing is recorded for them and they are held to their expected values alone. Section 11, DEL-02-01, `ReferenceClassification.csv`, OBJ-008's check and R-1 follow. | The owner, 2026-12-10 | "We need to consider what appropriate tolerances would be. In that regard I would prefer option C". Accepted with the third checkpoint at `e70c79adb1` ("Confirm, accept"). |
| DL-47 | For the criterion of `t4_u5b` case AS-F-R, engineering practice is enough; the threshold is the owner's to decide, on Agent 0's proposal, which also covers the other reference criteria and CON-01's tolerance (a possible PRD revision). Until it is decided, the criterion as the set states it is neither met by weakening a check nor changed, and DEL-03-12 does not complete its step (c) on that case. | The owner, 2026-12-10 | "Like my previous answer Engineering practice ought to be enough and we need to decode an appropriate threshold." Proposal to cover "Both, including CON-01". |
| DL-48 | The basis moves to `docs/PRD.md` at `0ce8e398d6` (pull request 737, SHA-256 `51bd6124…928e`), which rewrote REQ-066 and settled OQ-6. SOW-142 becomes IN, restated as the geometry REQ-066 brings in; SOW-140 and SOW-218 are reworded to the new text (several lines, the not-brought-in list by name; files from AutoCAD Plant 3D, and the first release saying which files it was shown on); eleven items are added, SOW-227 to SOW-237 (bend radius, branch connections, components to classify, joining, supports and ends, the four values and their units, the finding, kept attributes, the small-bore filter, what prevents a solve, the reader's basis), so 237 items: 210 IN, 27 OUT, none TBD. DEL-09-04 grows from M to L, kept whole: the filter and the joining act on one parsed file and cannot be checked apart, so splitting off the person's choices at import was considered and not taken; it carries the six readings recorded in the description of pull request 737, and defines IF-18. DEL-05-05 (two items that prevent a solve and the finding), DEL-05-04 (choosing a change by a kept attribute) and DEL-10-04 (reading a kept attribute) each gain an obligation, with no change of size, phase or order; each check runs on model records that carry the fields, which DEL-05-01 defines, without the importer; the checks of DEL-05-04 and DEL-10-04 show the scripted client doing what the person does. After the reviewers' first round: SOW-141 no longer says dimensions are the person's to enter; SOW-232, SOW-234 and SOW-235 keep REQ-066's qualifying words; DEL-09-04's description and check name every case REQ-066 names, the support symbol, both sources of a format fact and a source review of the reader; its Allocation row says it defines IF-18; it leaves the list of expensive checks (now 8); 'kept attribute' and 'small-bore filter' are added to the words. After the second round: DEL-10-04's person reads a kept attribute in the table that lists the model by kind; kept attributes are with the line, component or support they belong to; check (k)'s solve is on a model otherwise solvable. | WORKING_ITEMS, on Agent 0's decisions as integrator, 2026-12-10 | Reconciliation with the PRD the owner accepted; the changes are put to the owner before the merge. |
| DL-49 | Project setup's first slice (pull request 739) found gaps in this decomposition; each is closed with no change of phase; one piece of work is split (below), which lengthens case solving's order by one. (1) Agent 0 first gave the setup step (DEL-05-05) the work of making the solver's own admission check refuse a model with an unclassified component or an undefined support, rather than the records (DEL-05-01), because refusing a solve is case solving's; after the split below it is DEL-03-14's, shown on records without the importer, and the import (DEL-09-04) needs DEL-03-14, since being in phase 4 together orders nothing. (2) An attribute kept from an imported file is defined as kept and unchangeable by the records (DEL-05-01), a change to it is refused by the operations (DEL-05-02), and DEL-05-04 and DEL-10-04 show the refusal. Considered: the operations alone, with no mark in the records; not taken, because the field must be known as kept wherever it is read and chosen by (REQ-095, REQ-092), not only where it is changed. (3) A matter of precision: for the first release the only finding REQ-066's "looks wrong" adds is the one it names, one weight repeated across unlike components, because REQ-066 gives one example and no rule, and a check needs a list. Considered: a general rule for what looks wrong; not taken, because the PRD gives none to check against, and writing one would be a product choice. (4) Undo and redo (DEL-05-03) and reading the setup step's items and totals (DEL-05-05) are added to the one capability list (IF-29), each used by the scripted client in its check. Considered: offering them in the window only; not taken, because the assistant does any part of the work as the person can (REQ-070), through the one list. (5) IF-09's kind reads "in-process; kept through crash recovery (DEL-06-02)", not "stored inside the project file": the PRD asks for a history of saved states in the project file (REQ-035, REQ-080), which is different and already carried (section 12), so no requirement is lost. Considered: keeping the change history inside the project file as well; not taken, because neither the PRD nor section 12, which the owner accepted, asks for it. (6) P-25c is done by DEL-05-03 and DEL-06-02. Considered: DEL-05-03 alone; not taken, because surviving recovery is crash recovery's work (P-28a). (7) MOD-02's order is placed where the Library's setup cross-check reads it; no content change. (8) The five stale F-08 lines, and SOW-200's open flag, are corrected to the owner's decision (phase 5, P-43c). (7) and (8) are corrections, with no alternative. (A) The earlier operation engine's document validator decides what a valid model is, the records' hidden decision, so DEL-05-01 places it in MOD-02 and every opening and change calls it there; the engine's on-demand model checks are not carried, the audit giving that reading; DEL-05-05's size note now matches its allocation. The validator's vocabulary test is detached by DEL-05-01 at the move and restored by DEL-06-03 and DEL-08-01, so its library half does not run from phase 2 to phase 4 (D-9). Considered: carrying the validator into the operations (MOD-09) and having DEL-05-05 remove the on-demand checks from there; not taken, because validity would sit outside the records part and MOD-09's order would grow to five. (B) An entered value's origin, and the assistant's mark on a value it entered, are held with the value in the records and saved with the model; the change history also records each change's origin. On confirmation the mark goes and the origin is kept as it was, with the confirmation recorded beside it: a matter of precision, because REQ-071 removes the mark but does not say what the origin then says, and keeping both loses nothing the report could show (REQ-002). Considered: holding them only in the change history; not taken, because the mark must outlast any history kept, and REQ-066's "marked as from the file" is on the value. (C) The operations (DEL-05-02) need the records (DEL-05-01): a need, not an order. With (4), which puts undo and redo in the list the native side declares (DEL-10-01), phase 2's longest sequence becomes six pieces of work: DEL-03-01 > DEL-05-01 > DEL-05-02 > DEL-10-01 > DEL-05-03 > DEL-10-09, where the native side's need of the operations is read from MOD-19 holding the model and its history. Considered: moving the operations first and re-pointing them when the records land; not taken, as work done twice and one more step in MOD-09's order. (D) Every check that refuses a solve is the admission check and stays in case solving; the checks that only warn or inform go to the audit; the audit prevents no solve of its own; DEL-05-05 shows the set of models refused on the carried cases unchanged when the checks that only warn or inform move out (section 15, IF-10). After review, Agent 0 decided that the check run alone must refuse exactly what a solve refuses, because REQ-004's setup step lists what the model still needs before it can be solved: DEL-03-01 moves the part the earlier version runs alone (the refusals before formation and in load generation, refusing nothing a solve admits), and the refusals a solve makes later from the model and its cases (pressure preparation, basis resolution, load application) are brought in, with a check on the carried cases and a model refused at each of those stages that fails against a check alone skipping any one. Considered: stating only what the earlier check alone does; not taken, because a model the solve refuses could then show the setup step nothing that prevents a solve. The split: sized fresh, the setup step (DEL-05-05) was over the limit of L once it had to change case solving under CON-01 (re-sequencing refusals made inside the solve, in a pressure preparation of 3,545 lines and a solver file of 26,106 lines with 175 places graded blocking at `a47e75ffc9`), which is a second domain beside the audit. Agent 0 decided the split: DEL-03-14, the solver's admission check, complete (PKG-03, phase 4, L), takes REQ-066's two refusals and the completion, immediately before DEL-05-05 in case solving's order, which becomes sixteen steps; this reverses Agent 0's earlier placement of the two refusals in DEL-05-05, since both are admission work. DEL-05-05 keeps the setup step, the audit, the checks that only warn or inform moved out of case solving, the totals and its capability-list additions, and stays L. Considered: splitting off the completion only, leaving the two refusals in DEL-05-05; not taken, because DEL-05-05 would still change the admission check, in another domain. Considered: keeping DEL-05-05 whole; not taken, because it would be over L, an exception only the owner can accept. After a fresh review, Agent 0 decided that DEL-03-14's check compares every refusal by code and by the case and item it names, on the carried cases, on one model for each stage the piece lists from the code (those known at `a47e75ffc9` named) and on a model with two independent refusals, and fails against a check alone that skips a stage or drops a refusal; a refusal is what a solve decides from the model and its cases before it solves, the dense memory guard included (decided from the model's size, and the person should see it before a solve), and an end met only while solving is an outcome; considered: leaving resource guards outside "exactly"; not taken, because the setup step would then not show that a model is too large. The import needs DEL-03-14 for the refusal and DEL-05-05 for the listing. The setup step keeps the weight and centre of gravity: REQ-094's totals are shown in the setup step, beside what the model still needs, and read the same model; considered: a piece of their own; not taken, because it would be a small piece landing in the same part and window. The solve entry: CON-01's record is the earlier version's value entry, which its product (the desktop's solve) and its runner call, in sparse mode; the typed entry, which its tests sometimes use, does not pass a case to retained-source recovery and can publish otherwise (on one fixture, a different producer, 145 rows against 132 and 19 values differing); "case by case as its tests solve it" settles how a request is split into cases, not the entry, and the capture lists every bound request where the two differ, with how: values, rows, or whether the case solves. At `a47e75ffc9` the two entries agree on every committed current-format document in a carried package (15) and differ on the 13 retained-source fixtures, none carried: on 11 values move (on `n05`, in a case whose recorded condition estimate is 1.06e-11, so exempt from the numerical part), on 2 (`n06`) the ordinary path does not solve, and a case a maintained test generates (`w16_exact_equivalent_static`'s seismic companion) also differs. So CON-01 can fail in two ways when source recovery goes: a case no longer solves, or a value moves beyond the allowance in a case not exempt; before DEL-03-02 removes source recovery, a bound request on the capture's list is brought to the owner, who alone releases a recorded value. The runner is `openpipestress-runner`; the crate's other binary, `headless_preview_runner`, calls the typed entry. Considered: recording as each test solved it; not taken, because that records a historical entry, not what the earlier version gave the person. Considered: moving the whole admission check into the audit; not taken, because case solving would then depend on the audit, against IF-10. (E) DEL-09-04 adds, through IF-08, classifying an imported component and defining an imported support, shown on a model built from records; removing an imported support is the ordinary delete; the records name the two states. Considered: DEL-05-02 declaring both with the list it moves; not taken, because a piece that moves would gain new kinds. DEL-05-01 and DEL-09-04 were rechecked together and stay L. Also: DEL-03-03 offers what each case is solved with, and DEL-03-10 sizing and the schedule, in the one capability list (considered: dropping their additions to the list, so that they add operations only; not taken, because the person and the assistant both read what a case is solved with and size hangers (REQ-070), and neither is an operation); the standing is corrected; DL-30 carries a note; the bar on the assistant entering k and SIFs, which two pieces of work are told to remove, is one check in the operation engine, whose library-apply route calls two predicates in library apply: DEL-05-02 removes the check (P-22), DEL-06-03 removes the two predicates when it moves library apply (P-34c), and the window's own refusal (P-25b) is a third place, removed by DEL-05-02. | Agent 0, on WORKING_ITEMS's proposals; F-08 by the owner, 2026-12-10 | Each closes a point project setup could not settle from the decomposition; none is a product or policy choice. |
| DL-50 | The basis moves to `docs/PRD.md` at `8f9c7dfdcc` (pull request 740, SHA-256 `7b835848…c010`), which wrote into CON-02 the rule by which a solved result agrees with its expected value and the measurement before any of the machinery CON-03 excludes is taken out, with one clause of CON-03 pointing to it; CON-01 is unchanged. **Reconciliation.** The open issue on tolerances closes. Wherever a piece or model is held to its expected values, CON-02's rule is meant (section 3); for solved results it takes the place of any tolerance a reference states and of any criterion resting on machinery CON-03 excludes. DEL-03-12 is no longer held on `t4_u5b` AS-F-R, which used 0.13% of the rule when measured for pull request 740. The measurement before removal moves from before step (c) to before step (a) and is DEL-03-02's, through a test driver that turns all the machinery off, since the existing switch turns off only part; support states are compared at each step, and what CON-02 names is brought to the owner first. The sets whose stated criterion is the machinery's own bound are named as those known today (`kd5_nonlinear`, `kd5_nonlinear_preload`, `w16_nonlinear_motion`, `w16_nonlinear_motion_preload`, each checked against its own files), and DEL-02-02 confirms the list when it moves them; `t4_u4a`'s requirement of certified standing and `w16_timoshenko_partial_wind`'s certified judging rest on the excluded machinery and fall away, their value criteria replaced by the rule. One comparison, DEL-02-01's, applies CON-01's test and CON-02's rule. New expected values show a physical effect as CON-02 says (DEL-02-03, DEL-02-04). Four items are added, SOW-238 to SOW-241. Setup's points 27 and 29 are answered by the rule. **Section 8:** `execution/_ScopeChange/` and `execution/_Coordination/` are removed by pull request 743. **DEL-03-02's size:** L, since it also makes the measurement, through a driver that turns the machinery off at the sites DEL-03-12 removes, across two parts and two steps; considered: the measurement as a piece of its own; not taken, because the measurement belongs with the piece that removes what it measures, and a further piece would add a step to MOD-07's order. **Who runs the carried packages in phase 2:** DEL-03-01, for every package and benchmark the moved solver solves; DEL-02-02's own criteria are what phase 1 can show (moved with history, checksums, generators reproducing, translations). Considered: moving DEL-02-02 to phase 2 to run them; not taken, as a phase change for work the moving piece can do. **Setup's second findings, as Agent 0 decided them**, first the seven Agent 0 sent, (i) to (vii), then setup's points by their numbers in pull request 744. (i) A departure names the paths it covers, recorded by the piece that places the code there (DEL-03-01 at the move; DEL-05-02 for D-7), one record for each piece that removes it; DEL-01-03 fails a departure removed while a named path exists and a live departure whose paths are gone; considered: no standing check, each removing piece showing the code gone; not taken, because removing a record early would fail nothing. (ii) Credentials: a scan in DEL-01-05, shown by planted credential-shaped text, and an item of its own (SOW-241) citing the repository's boundary and CON-05; considered: GitHub's secret scanning; not taken here, as a repository setting and the owner's. (iii) Every requirement shown: DEL-01-04's runner reports by name every requirement with no step that exercises it, observes its outcome, has run and passed and is shown to fail when that outcome is made false, and DEL-12-05 establishes, in the product's window, that the report is empty; a requirement the window cannot show goes to the owner; considered: an objective-level check by the integration owner; not taken, because no piece of work would own it. (iv) DEL-03-01 states which part each file of the interim unit belongs to, and DEL-03-09 removes the statement; considered: DEL-01-03 writing it in phase 1; not taken, because the code has not moved then. (v) The self-weight plan moves as a build unit of its own (D-5), so D-8's unit stays that unit and no other; considered: leaving it behind until DEL-03-07; not taken, because the native side calls it in phase 2. (vi) UB-14 is tried and true, with what was not established (section 18). (vii) A change runs the tests of the parts it touches and of every part that depends on them, directly or through others, and no other part's tests; a change that touches no part runs the tests that read what it changed (DEL-01-02's check and OBJ-013's reworded); considered: each part's own tests only; not taken, because a reader broken by a change to what it reads is borne on (CON-04). (A1) DEL-01-01 makes every part's build unit empty, with its declared dependencies; considered: the first piece to land code making the unit; not taken, because the order check would see parts only as they appear. (A4) DEL-01-04 is complete on a window of its own built for the purpose, through a hook in the earlier application's form (DEL-01-04's check reworded). The hook is native-side code (P-47), so DEL-10-01, which moves the native side, carries it into the product, and DEL-10-06's check is the first real-window step on the product's window; considered: DEL-10-06 carrying the hook, as first decided; not taken after review, because it would land DEL-10-06 in MOD-19 and lengthen that part's order. (A7) The MBF parity vectors carry as frozen data, reproducible at `a47e75ffc9`, where their two generator scripts stay in Git; the scripts import the Python twin, which is left (P-41b), and do not run without it, so they are left with it (P-44). Agent 0 first decided to carry the scripts with the vectors and withdrew that when review showed the premise false; considered: rewriting the scripts against the carried Rust engine; not taken, because vectors produced by the code they check show nothing. (A9) DEL-03-09, which produces support loads in the support's own axes, runs DEL-02-03's values for them. (A10) DEL-02-04 gives the hydrostatic test case's values; considered: DEL-02-03; not taken, as they belong with the several-conditions values. (A11) DEL-02-04 gives combinations and envelopes of every quantity REQ-018 applies to; considered: each combination piece producing its own; not taken, because expected values come from pieces without product code. (A12) The rack is produced by its generator and checked against it, and a change to the records updates the generator; considered: regenerating it by hand; not taken (CON-04). (point 4) `kd5_nonlinear`'s models are generated by the translator, not re-authored (a correction). (point 6) The rack's cases use only what the kept route solves by phase 3, each case's own operating condition added when DEL-03-03 lands; considered: moving the rack and the probe after DEL-03-03; not taken, because the probe would lose its early warning. (point 9) DEL-01-05 supports OBJ-011 (a correction). (point 10) One scripted client, DEL-01-04's, pointed at the real tool endpoint by DEL-11-01; considered: two clients; not taken, as both would build the same thing. (point 18) P-56: the driver is DEL-01-04's and the performance runner DEL-10-07's. (point 20) P-38a: the report's dependency on the wording linter goes. (point 21) DEL-01-06 removes what the account gives it of the earlier version (code, data, schemas and tools), not the repository's tooling or the files `AGENTS.md` and `harness` use; considered: listing them; not taken, as a list would go stale. (point 23) The rebuilt format when DEL-02-01 lands is the format the moved solver reads, unchanged until DEL-05-01. (point 28) `tools/validation/pressure_elongation.py` moves with the packages (P-64). (point 30) DEL-05-05's totals and DEL-07-02's sums are run against DEL-02-04's values. (point 31) DEL-10-07 commits the measurement tools it uses, with nothing private; considered: leaving them outside with Agent 0; not taken, because DEL-12-05 must repeat the measurement. Point 3, the entry a request is solved through, was answered in DL-49. Points A6 and A8, the kept files under the private folders: Agent 0 decided their handling as scope detail and gave it to setup. With the MBF parity vectors carried as frozen data and their generators left (A7), nothing carried reads the 55 files under `validation/caepipe_correlation/authored/` and `cases/`, so they are left with the comparison harness (P-41a, P-43c) and stay in Git at `a47e75ffc9`; the files carried out of those folders are the 34 model documents `annular_bend_elasticity`'s generator reads (DEL-02-02), and DEL-09-01 takes its round-trip MBF files from P-44's invented fixtures, writing new invented files where those do not cover its check; considered: carrying the 55 as test inputs that no carried code reads; not taken, because a part is carried for a requirement it serves. Setup's ten points that do not change what a piece must achieve (11 to 15, 19, 22, 24 to 26) stay as open points in the scopes, settled by whoever builds, and so do the other sub-points of points 28, 29 and 31 (beyond the helper, the criterion while thresholds were undecided, and the measurement tools). | Agent 0, on WORKING_ITEMS's proposals; the PRD revision by the owner, 2026-12-10 | The PRD of pull request 740 changes what agreement with an expected value means and when the machinery may come out; setup's second findings were gaps the build could not settle from the decomposition. No phase changes and no order is longer; one size changes (DEL-03-02, M to L). |
| DL-51 | Setup's findings (pull requests 749 and 750, P1-01 to P1-101 and the review across scopes). The five decisions in section 19 govern. DEL-03-11 separates the second route for replay instead of deleting it. DEL-03-02 measures, then removes D-4. DEL-03-12 removes both verifier callers and verifiers and reverses D-2 before combinations read result declarations. Waiting for DEL-07-02 would make a cycle. Code that only reads a standing may go earlier (section 11). Direct benchmarks count at their own entries. P-24 keeps the scientific form. Coverage in the real window counts every IN item across passing steps, including native work (DEL-01-04 REQ-006 and AC-007 at setup). Sections 13–16 assign the shared work, from case choices, support loads and comparison bindings to edits across documents, recovery and person-only file acts. D-10 and D-11 name the checks and load pushes still in case solving. Independent panels and application services have separate orders to avoid serialising unrelated work. No phase change. Setup reconciles the needs for each pair. | Owner through Agent 0 for the five decisions, Agent 0 for engineering and coordination | The scopes exposed work with no carrier, conflicting orders and checks that could pass with missing evidence. Section 19 and the size register give the three size changes. Review placed direct edits and removal of load defaults at each move, so no earlier phase waits on later callers. |
| DL-52 | IF-30 for stress recovery and IF-31 for resolved weights and generated loads. Only MOD-08 gains a dependency, on MOD-06. Stage IF-06, the preview checks and DEL-02-04 within existing phases. DEL-02-04, DEL-03-09 and DEL-06-02 grow to L for the reasons in `ContextBudgetQA.csv`. | Approved by the owner at `af53cb5d84` (pull request 753) | Keep one stress calculation, trace each balance to the solved case and supply independent values before use. No decision on arithmetic or extrema for deliberately left-out supports. |
| DL-53 | Correction after pull request 756. Use the reproduced inventory in section 11 with DL-46 and DL-49 unchanged. Keep the audit figures and the historical differences. Retain all 28 nonlinear fixture notes, including the one DEL-03-09 needs. | Approved by the owner at `ac26fbeab2` (pull request 760) | Count complete inputs across packages at the value entry. Keep earlier trials identifiable without assuming their coverage of the reproduced set. |
| DL-54 | Add DEL-01-07 to DEL-01-10 in PKG-01, phase 1, under CON-04 and OBJ-013. They extend the checks outside the product. Keep the scope of DEL-01-02 at its own landing and DEL-01-04 in phase 2. | Agent 0 under the owner’s delegation, subject to independent review and passing checks | Selection alone cannot show that a changed line ran, that its test detects a wrong result or that a check still rejects its adverse case. Treating every unchanged line of a verified move as new would conflict with DEL-03-01’s preservation check. No change to the 25 parts, their published entries, review or merge authority. |
| DL-55 | In DEL-03-01 only, relocate X-02’s section-to-source row rule from case solving to the solver kernel. Supply plain data for planning and replay. Preserve calculations, work charges, refusals, replay and result bytes. Review every hunk and trace the rule from X-02 into MOD-03. At step (b) DEL-03-02 must remove the rule with source recovery. Its VER-006 and VER-007 must follow the move’s symbol and hunk trace beyond the six historical locations and verify the rule is absent from MOD-03 and MOD-07. The independent reviewer must check for renamed or inlined remnants. A planted surviving rule must fail. Preserve the original P-01b checks and tests for DEL-03-12. | Agent 0 under the owner’s delegation, subject to independent review and passing checks | The erased callback cannot be resolved. Resolving it would make MOD-03 call MOD-07 against §13 (pull request 758). No new edge, departure, published promise or other permission to edit moved code. |
| DL-56 | In DEL-03-01 only, require retained tests inspecting moved Rust code to read the corresponding live source with verified history and only the edits REQ-002 already allows. Keep all assertions, traversal coverage and data bytes, including embedded inputs. | Owner authorized this narrow amendment for independent review | An authorized import or module edit changes the inspected source’s bytes. A stale copy could satisfy the old byte check while hiding a defect in the moved code. No other read-path exception or permission to edit. |
| DL-57 | Only the moved MOD-07 pressure sum wrapper may drive its iterator locally using MOD-03’s existing accumulator, with the single documentation reference correction in DEL-03-01/REQ-002. Keep every operand, operation, result bit, error and consumption step unchanged. | Owner authorized this narrow amendment for independent review | Two pressure maps otherwise make the kernel invoke case-solving code against §13. No caller, kernel, formula, dependency or other move permission changes. |
| DL-58 | Reconcile the PRD accepted in pull request 790 and use Library 3.11.0 for current work. | Owner directed bounded reconciliation | Keep the accepted checkpoints and all first-release commitments. The later questions confer no development mandate. |
| DL-59 | Lift only OI-07’s supplier-availability hold. Choose one Engine pin at DEL-11-01 and qualify it at DEL-11-03, changing it if needed. | Owner lifted the hold on 2026-12-13 | Engine v0.5.0 supplies all three contained adapters. A second pin change serves no purpose if the first pin qualifies. All SWBPIPE checks and phase order stand. |
| DL-60 | Reduce independent review only for ordinary code changes within one built part under the standing verification rules. | Owner directed implementation of reduced review for ordinary changes | Combine the existing five triggers and accepted consequence flags with positive evidence from the affected tests. Preserve independent examination at activation and completion, the Git grant, protections and required checks. |
| DL-61 | Keep P-60 adapted. SWBPIPE may supply only the Codex containment and relay settings left to the host by the selected Engine. Trace and verify each. | Owner authorized this limited P-60 amendment on 2026-12-13 | The contained interface at v0.5.0 expects host settings. Standard-session settings do not establish containment. The Engine retains verified launch and the session. P-61 stays in the earlier version. |
| DL-62 | Close D-8 before the move. At DEL-03-01 move only the primitive-load diagnostic mapping and its four tests from P-05a to MOD-05. Enforce separate build roots and check compiler inputs. Keep DL-55 to DL-57 and all numerical and history checks. | Owner authorized the D-8 structural amendment | Only this mapping requires the kernel to know loads. Its direct benchmark can use a runner binding without editing the reference or importing case solving. The earlier joint-unit decisions in DL-43 to DL-45 and DL-50 are superseded only on this point. |
| DL-63 | Demonstrate the phase 2 cantilever headlessly as early as possible, then in the real window under automation and by direct computer use. | Owner direction on validation | Separate evidence for the mechanics, native operations and the experience of a person using the application. Keep the product demonstration in §7 of the PRD. |
| DL-64 | Evaluate local models on the phase 2 cantilever using the existing assistant tools. | Owner directed inclusion in the phase 2 plan | Keep the models and Reader lookup external. No new runtime dependency, tool contract, permission, release condition or required check. |
| DL-65 | Allow departure records to identify definitions and direct diagnostic sites in a shared Rust file. Keep whole-file coverage on rename and for every D-9 test. | HELP_HUMAN under the owner's delegation of engineering decisions | DEL-03-01 moves several responsibilities in one crate root. Check removal in the crate where the code was misplaced while unrelated work continues in the same file. No dependency, steward or removing piece changes. |
| DL-66 | Keep the standing list empty. Allow preservation of an unmet measurement for a change only on exact equality under §15. | Owner direction, “I approve your leaving the standing list empty and requiring exact equality for any exception you choose to grant.” Engineering implementation subject to independent review and passing checks. | Preserve the difference between retaining behaviour and meeting a numerical objective. A missing quantity, changed state or new miss receives no exception. |
| DL-67 | Retain the static tests in mixed modal files. For admission distinguish a witnessed refusal from an unreachable guard and an unnamed stop. Keep independent source validation when removing the numerical standing gate. | HELP_HUMAN under the owner’s delegation of engineering decisions, subject to independent review and passing checks | Moving code must preserve both test coverage and the evidence of earlier defects. Require the same data, results and refusals. Correct the defects in the work that owns validation and admission. |
| DL-68 | Assign ordinary representation limits in the kernel to DEL-03-15 after DEL-03-12. DEL-03-09 checks the public entry. | HELP_HUMAN under the owner’s delegation of implementation decisions, subject to independent review and passing checks | The original direct entries expose four causes outside the removals. Preserve all earlier attempts and measure immediately when possible. Correct shared kernel causes on the related controls here. Investigate other measured misses before a removal affects them. Scaling and wider intermediate arithmetic serve the ordinary calculations without certification. This adds one step in MOD-03. DEL-03-09 waits for it in that order and retains its existing place in MOD-07. No product limit or release waiver follows. The changes to the account are for the owner to accept. |
| DL-69 | Measure the available cases and operands of the seven packages without recorded solves. Resolve the diameter at DEL-03-15 and check it publicly at DEL-03-09. | HELP_HUMAN under the owner’s engineering delegation, subject to independent review and passing checks | An absent capture says nothing about whether an input runs. Keep test calculations separate from product combinations. The represented diameter has a unique semicircle when the plane and side are given. Under PRD/CON-09 this supersedes the earlier constructor’s refusal on that example alone. An overlong chord still fails. Preserve all outcomes at transfer and all independent expected values. The owner retains acceptance of the account. |
| DL-70 | Make the ordinary corrections required by the 29 requests and the 1e80 companions between DEL-03-02 steps (a) and (b). This advances part of DL-68. | HELP_HUMAN under the owner’s engineering delegation, subject to independent review and passing checks | Replacing the number gate alone leaves missing and inaccurate results. Fix each cause once for direct and request entries. Equal concentrated moments can cancel even when distributed loads form unequal end moments. Land independent comparisons of both before changing either calculation. One earlier typed answer fails where source recovery succeeds. Correct the ordinary calculation separately and require exact identity with it across (b). Preserve the original comparison at the base, owner referrals, exact replay through its deletion, recorded results and the order of changes to each part. No expected value, limit or release changes. Acceptance of the account remains with the owner. |
| DL-71 | Require independent review on every pull request. Keep affected checks before merge and on main, with a separate full suite. Use advisory native coverage, retire compulsory mutation and the custom engines, and review cost and distinct protection together. | Owner approved this direction on 2026-12-19, with implementation through the project’s scope change and independent review process | DL-54 and DL-60 are amended as specified in §19. Preserve CON-01, CON-02, CON-04, DL-66, the owner’s reservations and release checks. An incomplete extra run and a failed required check have different consequences. |
| DL-72 | Separate shared service dispatch from independent additions. Allocate concrete IF-04 binding in MOD-19 to DEL-07-01. Make worker publication explicit in IF-23, mark MOD-18 high consequence and include any interim sum adapter and worker removal in DEL-04-01. This grants no authority to introduce that path. Distinguish development order from demonstration order in phases 2 and 3. | Agent 0 under the engineering delegation, subject to independent review and passing checks | Shared dispatch edits can affect both callers. A worker change can alter result identity, memory and numerical publication. Carry the comparison through the transfer to IF-07. Preserve all stewards, module dependencies, numerical limits and acceptance obligations. |
| DL-73 | Apply §19’s rule for a support deliberately left out of a solved case. Its load contributes zero in arithmetic and cannot govern an extreme. | HELP_HUMAN under the owner’s explicit delegation of the choice left open in DL-52 | A difference must show the loss of a reaction. A support excluded from a case has no reading to set a limit (REQ-016, REQ-017, REQ-018, REQ-023, REQ-045). |
| DL-74 | Bring forward only the full-span uniform-load correction in DL-70 as a repair of main before DEL-03-13. Keep its pre-correction observations and the repeated comparisons in DEL-03-02. | HELP_HUMAN under the owner’s engineering delegation, subject to independent review and passing checks | The alternate typed entry changed an already unmet rotation at route isolation. Historical replay concealed the change. A rotated force on an oblique span can itself leave a false torque. Correct the equivalent forces and moments together. Resolve the error under DL-66, preserve the original replay and compare the product at its actual entry. No certifying machinery is removed. No other change moves forward and no result is released. |
| DL-75 | Let DEL-06-01 change MOD-04's reader so that it also reads rows the project store keeps, and change MOD-19 so that the open session holds a project. File acts then follow DEL-10-01 > DEL-06-01 > DEL-06-02. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | The allocation gave DEL-06-01 no change to MOD-04 and only additions to MOD-19. The one reader could read only a table held whole in memory, so no page could come from the file (section 12, the 8 GiB limit), and the session had nowhere to keep a project. This moves where work lands. No requirement, criterion or module dependency changes. |
| DL-76 | Give DEL-05-04 three changes in MOD-09: the transform for every kind of component, the expansion of an operation into operations already on the list, and the named step such an edit makes in the history. DEL-05-04 becomes a change to that part, not only an addition. It takes its place in MOD-09’s order after DEL-10-09 and before DEL-06-03. | HELP_HUMAN, under the owner’s delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | PRD/REQ-092 names eight block edits and sets no limit on the kinds of component. SOW-028 to SOW-032 already give all eight to DEL-05-04, which had only additions in MOD-09. Copy, mirror and rotate take straight pipes only today. Generate, repeat, renumber, and find and change have no operation, and a declaration is only data and cannot supply the behaviour. A step that a batch makes is not known by the name of one edit. What IF-08 and IF-09 must hold does not change. DEL-05-04 needs nothing from DEL-06-03, which has not landed and whose only change to MOD-09 moves library apply out of it. DEL-05-04’s scope states the method. |
| DL-77 | Let DEL-08-01 add to MOD-04's reader a read of the warnings each held solve stores, by case. It follows DEL-06-01 in the reader's files. DEL-03-09's outcome for each case replaces it. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | A rule's outcome says when its case was solved with a warning. The allocation gave DEL-08-01 no place in the reader, and only the solve holds its warnings. If a caller passed them, it could forget to, and an outcome would then hide one. This moves where work lands. No requirement, criterion or module dependency changes. |
| DL-78 | Stop repeating hosted Mac work that has already passed. A push to main may skip the Mac jobs when one complete run has passed the same content on the same base. A pull request runs the case-solving and frame-kernel suites once, in the default build the product ships, and repeats a short named list of tests with their test features on. A fault that shows only with a test feature on, in any other test, is found by the nightly run. Drop the second full workspace build and the optimised build of `assistant-host`, which had no tests when this was decided. Its tests run in the ordinary build, as its neighbours' do. | Owner approved these three savings on 2026-12-23, including the second cost repair of the same control within 30 days | The account runs five Mac jobs at once, and finished work waited hours for them. Any doubt about the earlier run means a full run. The nightly run skips nothing and keeps both full passes. DL-71 otherwise stands. |
| DL-79 | Let DEL-11-02 change MOD-19 to give the assistant host a memory reservation, and MOD-21 to publish what the host needs from the tools. In MOD-21 it follows DEL-11-01 and precedes DEL-11-04. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | MOD-22 may depend only on MOD-20 and MOD-21. The code it carries reserves memory held by MOD-19, and the allocation gave DEL-11-02 no place to reach it. This moves where work lands. No requirement, criterion or module dependency changes. |
| DL-80 | State the order in which the pieces of work change MOD-06 and MOD-22: DEL-03-01 before DEL-03-08, and DEL-11-02 before DEL-11-03. Count both parts as contended. Correct CLM-004 of DEL-03-01 and of DEL-03-08 to match. | HELP_HUMAN, as a matter of precision under its ordinary authority, after independent review of the exact old and new text | Every contended part needs a treatment, and these two had none. The pieces' declared needs already set both orders. No work moves, and no requirement, criterion or module dependency changes. |
| DL-81 | Let DEL-03-13 also change MOD-03 to make one residual correction when a contact boundary recurs in a dense solve with prescribed motion. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | Some imposed motions in models with independent one-way or lifting supports need this correction to settle in dense mode, and the allocation named only the inclined-support gate. DEL-03-13's scope states exactly when it applies. This says where the work lands. No requirement, criterion, order or module dependency changes. |
| DL-82 | Reconcile the PRD accepted in pull request 932, which names piping designers as users beside piping stress engineers. | Owner direction and acceptance, 2026-12-23 | No requirement, condition or exclusion changes, so no piece of work, dependency or order changes. The user guide addresses both users. |
| DL-83 | Let DEL-08-01 add one field to each declaration in IF-05, which says whether a result of that kind can be negative. It is part of the kind's sign meaning. Every declaration must state it, so a kind added later says it too. It follows DEL-06-01 in MOD-04, as DL-77 does. In MOD-07 it adds only its own test of the sign declarations on solved cases and combinations. The solver and its order do not change. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | The stress and ratio table must say when a result could not occur, such as a negative magnitude. The declarations say this only in prose, which no evaluation should read. "Never" is stated only where the formula that gives the kind makes a negative number impossible in every case and combination, as for a resultant. A wrong "never" would withhold a sound outcome, so each is checked against the formula and against the results the product already has. DEL-07-01 defines the declaration, and DEL-08-01 is the work that uses the field. This moves where work lands. No requirement, module or dependency changes. |
| DL-84 | Let DEL-08-01 change MOD-19 so that the open session holds the working rule pack beside the model and a reading can read it, and so that the writer of a new CSV file takes the stress and ratio table as well as the results table. DEL-10-01 supplies the session and DEL-07-01 the CSV writer, both before DEL-08-01. That table uses the reader's rounding and CSV line in MOD-04. In MOD-21 the name of the session's type follows, and the note on how a paged answer is collected moves out of each tool into the description of the tool set. In MOD-21 it follows DEL-11-01 and precedes what is left of DEL-11-02. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | DEL-10-01 built the session to hold a second document and left it empty. DEL-08-01's scope puts the working pack there, and the allocation let it only add through IF-29. The tools name the type of the session they act on. Two tables that round or save by code of their own could show one number in two ways. The Engine takes at most 128 KiB of tools, and the three this deliverable adds would exceed it while every tool repeats that note. This moves where work lands. No requirement, criterion or module dependency changes. |
| DL-85 | Let a change to the product structure record that leaves the tables of its section 13 alone run the repository regressions and not every test, and let the checks of one hosted job share compiled third-party libraries. DEL-01-02 states both rules. | Owner direction of 24 December 2026 to make the same checks finish sooner without dropping one, after independent review of the exact old and new text | The parts and the declared readers take only those tables, so other text cannot change their results. The policy check and the regressions read more of the record, and both still run. Of the last 13 merges that changed the record, 5 left those tables alone. The checks compiled the same locked libraries again for each export of the product. Removing all but those libraries between checks keeps each result tied to its own export. No test, criterion or expected value is removed. |
| DL-86 | Let DEL-03-02 correct the D-4 record once, before D-4 closes. Exactly 28 entries are released, two whole files and 26 shared items. Fifteen other items leave the list because their files are now recorded whole. | HELP_HUMAN, under the owner's grant to replace scope and design wording after independent review of the exact old and new text | Of the 28, 25 serve ordinary solves and three share a name with ordinary code elsewhere in the crate. Closing the record as it stood would have required deleting or renaming that code. The departures check names each place where one may stay, and DEL-01-03 REQ-009 states the exception. DEL-03-02 still removes D-4, after the measurement report and the owner's referrals, and everything that removal must show is unchanged. |
| DL-87 | Let DEL-06-01 change the Results panel in MOD-25 to show how many solves a reopened project holds and where to read them in History. It follows DEL-07-01 and precedes DEL-07-02 in that panel. | HELP_HUMAN, under the owner's delegation of 23 December 2026 for changes that only move work between deliverables, after independent review of the exact old and new text | A reopened project can hold results without a live preview. The person looking for them in Results needs to know they are in History. DEL-06-01 supplies that information. The table, its selection and the distinction between a current result and an earlier one stay with their existing owners. No module dependency or product requirement changes. |
| DL-88 | Schedule verification by its inputs. Require safety on every change. Verify registered documents without a build only when they have no consumers. On eligible ordinary pull requests build every unit and test changed units, direct dependents and data readers. Defer only indirect package suites. Keep external checks, affected numerical comparisons and repair evidence. DEL-01-02 REQ-011 governs reuse after main advances. Nightly and manual runs exercise all suites. This revises the timing of DL-50, DL-71 and DL-78. | WORKING_ITEMS under the owner’s CI performance delegation of 2027-01-01 | Avoid unnecessary builds and repeated Mac work. An indirect-only failure or an interaction between separately checked changes can first surface in a later run. |

## 22. Files of this decomposition

| File | Role | What it holds |
| --- | --- | --- |
| `DECOMPOSITION.md` | working document | This file. |
| `ScopeLedger.csv` | authoritative register | Every item, with its status, source, area of work, pieces of work, objectives and notes. |
| `Deliverables.csv` | authoritative register | Every piece of work, with what it makes true, its type, artifacts, items, objectives, size and phase. |
| `ContextBudgetQA.csv` | authoritative register | The size of each piece of work and why an L is kept whole. |
| `EarlierVersionAccount.csv` | authoritative register | CON-10's account: each part of the earlier version, where it is, what happens to it, what it serves and who does it. |
| `ReferenceClassification.csv` | authoritative register | CON-02's classification of each reference package, benchmark group and hand calculation, and whether CON-01 covers its models. |

Nothing here is derived from another file. Sections 13 to 15 are the product
structure the project keeps after setup.
