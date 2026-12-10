# SWBPIPE decomposition

This document breaks the accepted PRD (`docs/PRD.md`) into the pieces of
work the rebuild will be done in. It follows the Library's
`software-decomp` workflow (edition 3.8.0, see `AGENTS.md`), which goes in
three checkpoints, each decided by the owner:

1. **What the PRD asks for**: every requirement as a separate item, the words
   used, the objectives, and what the PRD says about how the product is
   built. This is what this candidate holds.
2. **How the work is divided**: areas of work, the pieces of work in each,
   how the product is divided into parts, and, under CON-10, what of the
   earlier version is moved, adapted, written again or left.
3. **The whole, audited** by reviewers who did not write it.

**Standing:** the first checkpoint was accepted by the owner on 2026-12-09
at `b294256aaa`; the owner's answers to F-01 to F-03 are written in. The
second checkpoint is in preparation and is not accepted. The pull
request that carries this file records the owner's words and the accepted
commit at each checkpoint.

Role of this file: the working document. `ScopeLedger.csv` beside it holds
the items and is the authoritative list of them (section 11).

## 1. What this rests on

| | |
| --- | --- |
| The PRD | `docs/PRD.md`, SHA-256 `7c045bcbde67db8a5a3d955aad205291ba2879bbbbae5917f48d420012484e80`, the value pinned in `docs/PRD.sha256` |
| Its text last changed by | commit `35b549ed2b744d2cb0762347d5fb5760caf8cdbf`, the examined head of pull request 733. The pin was updated in `368ce7ebb7`, which changes only `docs/PRD.sha256`. Merged to `main` as `64bc61573b9f01b530bd42541647d6e2b2aaef58`. |
| The owner's acceptance | Pull request 733: "accept." (2026-12-09, on `35b549ed2b`). Pull requests 717, 719 and 723 record the acceptance of the earlier text. |
| What is accepted | The whole document. Nothing is excluded. |
| Binding on everything | The exclusions of section 5 and the conditions of section 6 (CON-01 to CON-10). |
| Open questions | OQ-5, what a project file holds: the owner decides it with the design of storage at the second checkpoint. OQ-6, how much the import of a layout from a PCF file covers: the owner decides it before that import is designed. |
| The owner's direction beside the PRD | The rebuild goes by decomposition, then project setup with the development environment, then the build. Each stage starts on the owner's word. Until the build starts, no product work starts or merges, except the repair of a failing `main`. The earlier version's code, reference data, `execution/` and documents are evidence of what was built and why. No one works toward them. |

**The earlier version of SWBPIPE** means the code and documents as they stood
at commit `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1` (PRD, "The earlier
version"). Nothing in its PRD or its other documents is a requirement unless
the accepted PRD says so.

## 2. The items

[`ScopeLedger.csv`](ScopeLedger.csv) lists 225 items in the order of the PRD.
GitHub shows the file as a table. Each item says one thing the PRD asks for,
in the PRD's own words as far as possible, and names where it comes from
(`SourceRef`: a `REQ-nnn`, a `CON-nn`, an `OQ-n` or `PRD n` for a section).
`InOutStatus` says what the item is:

- `IN`: the product, or the work of building it, must do this.
- `OUT`: the PRD leaves this out. `Notes` says whether it is left out of the
  first release only or with no later release named.
- `TBD`: the PRD leaves this open. The two `TBD` items are the PRD's own open
  questions, OQ-5 and OQ-6.

| PRD part | Items | IN | OUT | TBD |
| --- | --- | --- | --- | --- |
| 1-2 Purpose and responsibility | SOW-001 to SOW-002 | 2 | | |
| 3 What a person does with it (a step with no requirement of its own) | SOW-003 | 1 | | |
| 4.1 The model | SOW-004 to SOW-044 | 41 | | |
| 4.2 Loads and cases | SOW-045 to SOW-073 | 29 | | |
| 4.3 Supports | SOW-074 to SOW-089 | 16 | | |
| 4.4 Solving, with REQ-033's measures from section 7 | SOW-090 to SOW-103 | 13 | 1 | |
| 4.5 Results | SOW-104 to SOW-115 | 11 | 1 | |
| 4.6 The engineer's own rules | SOW-116 to SOW-125 | 9 | 1 | |
| 4.7 Exchange with CAEPIPE, and import of a layout | SOW-126 to SOW-142 | 15 | 1 | 1 |
| 4.8 The assistant, with CON-06 | SOW-143 to SOW-162 | 20 | | |
| 4.9 Files and reports | SOW-163 to SOW-169 | 6 | | 1 |
| 5 What it is not | SOW-170 to SOW-187 | | 18 | |
| 6 Conditions (CON-01 to CON-05, CON-07 to CON-10) | SOW-188 to SOW-214 | 21 | 6 | |
| 7 How we will know | SOW-215 to SOW-222 | 8 | | |
| 9 Delivery | SOW-223 to SOW-225 | 3 | | |
| **Total** | **225** | **195** | **28** | **2** |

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
| the person | the engineer, the user | Whoever is using the application (PRD 4). The first user is the owner. |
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
| project | project file | A file the person saves where they choose (REQ-080). What it holds is OQ-5. |
| MBF | CAEPIPE model batch file | CAEPIPE's model file, as of CAEPIPE 15.10 (REQ-060, REQ-064). |
| CAEPIPE results file | printed results, CSV | The results file CAEPIPE prints for a model (REQ-063). |
| PCF | | The piping component file that plant design software writes; its format belongs to its publisher (REQ-066, OQ-6). |
| report | | A PDF of what the person chooses: input with sources, cases and combinations, results, hanger schedule, warnings, rule outcomes (REQ-082). |
| the assistant | agent | Works the model by the same changes the person makes, under the person's eye (PRD 1, PRD 3 E, PRD 4.8). |
| harness | | The program the assistant runs in. The Chirality Engine offers three: Codex, Claude Code and Antigravity (REQ-078). |
| model provider, key | provider | The service the assistant's model runs on, and the person's credential for it, held in the operating system's keychain (REQ-073). |
| the Chirality Engine | the Engine | Another project. It supplies the harnesses, their installation and launch, and the way SWBPIPE's tools reach them (CON-06). |
| the earlier version | | The code and documents at `a47e75ffc9` (PRD, "The earlier version"). |
| exact pressure route | | The way the earlier version solved a model that declared how its pressure was to be treated. It also solved cases with no pressure. It is the only route kept (CON-01). |
| pressure-free route | | The earlier version's other route, which took only models with no pressure at all. Not kept (CON-01). |
| recorded results | | What the earlier version gives at `a47e75ffc9`, in its default (sparse) mode, for the models CON-02 carries over (CON-01). |
| reference packages, benchmark models | expected values | Expected values produced without product code, and the models they belong to (CON-02). |
| least machine | | A MacBook Air with an Apple M3 and 16 GB (REQ-033). The machine SWBPIPE is aimed at has 32 GB. |
| first release | | The release for the owner's own use (PRD 9). Several exclusions apply only to it (PRD 5). |
| item, objective | scope item | An item is one line of `ScopeLedger.csv` (`SOW-nnn`). An objective is one of the success conditions of section 4 (`OBJ-nnn`). |

## 4. Objectives

Each objective is a success condition the PRD states, and each can be
checked. The items that bear on each objective are listed. Because REQ-070
lets the assistant do whatever the person can, every activity objective is
met only when it holds whether the person or the assistant does the work.

| Objective | What must be true | Source | Items |
| --- | --- | --- | --- |
| OBJ-001 | Activity A works from start to finish in the real window: enter the line, audit it, set up the cases, solve and read, change and solve again, size the hangers, hand off the support loads. The person can do each step, and so can the assistant. | PRD 3 A; REQ-070; PRD 7 | 108 items, mostly in 4.1 to 4.5. Listed in `ScopeLedger.csv`. |
| OBJ-002 | Activity B works from start to finish: the person, or the assistant, writes a rule pack, SWBPIPE evaluates it, and it shows where each result is within the person's limit and where it exceeds it. | PRD 3 B; REQ-070 | SOW-116 to SOW-121, SOW-123, SOW-143, SOW-215 |
| OBJ-003 | Activity C works from start to finish: export to CAEPIPE 15.10's file format, solve there, bring CAEPIPE's results back, and see the two sets side by side with their difference. | PRD 3 C; REQ-070; PRD 7 | SOW-023, SOW-126 to SOW-129, SOW-132, SOW-133, SOW-135 to SOW-138, SOW-143, SOW-215 to SOW-217, SOW-219 |
| OBJ-004 | Activity D works from start to finish: import a CAEPIPE model, or the layout of a line from a PCF file, and keep working on it. | PRD 3 D; REQ-070; PRD 7 | SOW-130, SOW-131, SOW-135, SOW-140, SOW-141, SOW-143, SOW-215, SOW-216, SOW-218 |
| OBJ-005 | Activity E works from start to finish, on each of the three harnesses: the assistant does any part of the work by the same changes, and the person sees each change as it is made, can stop it, and can undo one change or everything done for one request. Files stay with the person. | PRD 3 E; REQ-070 to REQ-078; CON-06 | SOW-022, SOW-143 to SOW-149, SOW-153 to SOW-162, SOW-215 |
| OBJ-006 | The report: the person produces a PDF they can issue, stating the model, the cases, the results, the hanger schedule, the warnings and the rule outcomes, tied to one exact solve. | PRD 3; REQ-082 | SOW-012, SOW-087, SOW-103, SOW-111, SOW-143, SOW-168, SOW-169, SOW-215 |
| OBJ-007 | Solver results agree with the independent expected values of the reference packages and benchmark models that carry over, and anyone can read how a number was computed. | CON-02; CON-03; PRD 7; PRD 9 | SOW-192 to SOW-194, SOW-225 |
| OBJ-008 | The kept solver's results agree with its recorded results under CON-01's test: after the rebuild, after the certifying machinery is taken out, and after every change to it. | CON-01; CON-03 | SOW-188, SOW-189, SOW-196 |
| OBJ-009 | REQ-033's limits on time, memory and responsiveness are met on the least machine, measured on the committed 1,000-node model as section 7 says. | REQ-033; PRD 7 | SOW-095 to SOW-100 |
| OBJ-010 | The product is fit to use. Two fresh reviewer agents score every interface criterion at 4 or more, against criteria fixed beforehand. Then the owner works a real system through activities A to E and the report and says yes. | PRD 7 | SOW-220 to SOW-222 |
| OBJ-011 | The engineer stays responsible and informed. No value, case, factor or support behaviour is supplied silently. Nothing is taken from a published standard. A value the assistant entered stays marked. A rule outcome is the person's. Nothing claims code compliance. | PRD 1; PRD 2; REQ-002; REQ-003; REQ-015; REQ-052; REQ-053; REQ-082 | SOW-002, SOW-011, SOW-013 to SOW-015, SOW-025, SOW-054, SOW-063, SOW-064, SOW-084, SOW-123, SOW-125, SOW-128, SOW-131, SOW-141, SOW-147, SOW-169 |
| OBJ-012 | The person's data stays theirs. Nothing leaves the machine except to the model provider the person chose. There is no telemetry. The assistant reaches only what the person has open, never holds the key, and makes no file. | REQ-065; REQ-073; REQ-074; REQ-076; REQ-080; CON-06 | SOW-138, SOW-150 to SOW-152, SOW-154, SOW-161, SOW-165 |
| OBJ-013 | Every change passes a check that runs the tests it bears on before it merges, and generated files are checked against their generators. | CON-04 | SOW-197, SOW-198 |
| OBJ-014 | The first release is a signed and notarized macOS application for macOS 15 or later on Apple silicon, with a user guide and notes on its theory, built so that Windows is not made harder. | PRD 9; CON-08 | SOW-204, SOW-206, SOW-223 to SOW-225 |
| OBJ-015 | No protected standards content and no private data are in the repository. Nothing that evaluates CAEPIPE is committed. No public text says how CAEPIPE performs or how closely the two programs agree. | CON-05; REQ-062; PRD 7 | SOW-139, SOW-199, SOW-200 |
| OBJ-016 | Each thing the earlier version refused and the PRD asks for is shown actually happening in the rebuilt product. Refusals confirmed in the earlier version's code so far: supports along an inclined direction, snubbers in a static solve, sizing a hanger without a library, and the assistant acting without each change being approved. The second checkpoint lists the rest. | CON-09 | SOW-080, SOW-082, SOW-085, SOW-144, SOW-207, SOW-211 |
| OBJ-017 | What works in the earlier version is adapted, not started over. Each part the owner's accepted CON-10 account carries is moved with its history and serves its requirement. Nothing CON-10 excludes comes back. | CON-07; CON-10; CON-01 | SOW-188, SOW-201 to SOW-203, SOW-208 to SOW-211 |

Every `IN` item has at least one objective, and every objective has items.
No objective is yet tied to a piece of work; that comes at the second
checkpoint.

## 5. What the PRD says about how the product is built

These are signals for the second checkpoint, which proposes how the product
is divided. Nothing here is a design. Where CON-01, CON-02 or CON-10 names
something the earlier version built, the table says where it is at
`a47e75ffc9`, and goes no further. `main` does not differ from
`a47e75ffc9` in any of the paths named.

### What the PRD says

| | Signal | What the PRD says | Source |
| --- | --- | --- | --- |
| S-01 | Where it runs | A desktop application on macOS 15 or later, Apple silicon. Windows follows the first release and must not be made harder. The window stays responsive during a solve. Memory counts "SWBPIPE and every process it starts", so more than one process is allowed and none is required. **The PRD names no programming language, framework or process layout.** The second checkpoint proposes them. | PRD 1; CON-08; REQ-033; PRD 7 |
| S-02 | What may reach what | The assistant reaches only what the person has open: model, results, opened rule packs and libraries. It has no shell, no file access of its own and no network but its provider. Files are the person's acts. The machine: nothing leaves except to the chosen provider, and there is no telemetry. The key is held by the keychain, never by the assistant. SWBPIPE sets the limits on what a harness can reach. Rule evaluation reads only results and the data the pack names, and changes nothing. Files from outside (MBF, CAEPIPE results, PCF, libraries, rule packs): what cannot be read is listed by name. The PRD says nothing about malformed or hostile files. | REQ-050; REQ-061; REQ-063; REQ-066; REQ-073 to REQ-076; REQ-080; CON-06 |
| S-03 | Files and formats it reads or writes | Project file (with stable identities, history of states and recorded solves; what else is OQ-5). Library files. Rule pack files. CAEPIPE 15.10 MBF out and in. CAEPIPE results CSV in. PCF in. Results tables out as CSV. Hanger schedule as a table. Report as PDF. Crash-recovery data and backups. The tools SWBPIPE gives the assistant through the Engine. Not required: files of the earlier version. The PRD says nothing about how SWBPIPE's own formats are versioned. | REQ-008; REQ-009; REQ-022; REQ-035; REQ-043; REQ-050; REQ-060 to REQ-066; REQ-080 to REQ-082; CON-06; PRD 5 |
| S-04 | Rules on which part depends on which | The harnesses come from the Engine. SWBPIPE supplies the tools, the reach, the key keeping, the connection to the provider and the limits on a harness (CON-06). The solver is kept (CON-01). One repository: kept code is moved into the new structure with its history and changed only there, and what is left is removed when nothing new depends on it (CON-07). What works is adapted, area by area, under an account the owner accepts (CON-10). One selection is shared by every view (REQ-006, CON-10). The PRD states no other rule. | CON-01; CON-06; CON-07; CON-10; REQ-006 |
| S-05 | Parts another project owns | **The Chirality Engine** supplies the harnesses, their installation and launch, and the way SWBPIPE's tools reach them. Pull request 723 rests on the Engine's accepted PRD and on probes of three unmodified harnesses (Codex 0.174.0, Claude Code 2.1.337, Antigravity 1.5.22), which are not of the Engine's v0.5.0, then being built. What those probes did not show is F-06. **CAEPIPE 15.10's** file formats belong to its vendor. **PCF's** format belongs to its publisher (OQ-6). **The keychain** belongs to the operating system. **The model providers** are the person's choice. | CON-06; REQ-064; REQ-066; REQ-073; REQ-078; pull request 723 |

### Where the earlier version's parts are

CON-10 asks, area by area, for each working part of the earlier version,
its location and the requirement it serves. For each part, the second
checkpoint adds whether it is moved, adapted or written again, or left. The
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
| P-63 | Queue in which a person reviewed and applied proposed changes | `apps/desktop/src/features/toolkit/BatchReviewPanel.tsx`, `features/operations/`, `features/agent-proposals/`, `features/offline-proposal-intake/` | CON-10 (not carried) |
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
| F-04 | Work | CON-01; CON-03 | CON-01's recorded results are "those the earlier version gives" at `a47e75ffc9`. They are not in the repository. CON-03 has the certifying machinery taken out under CON-01's test, so the comparison needs them first. | Record them once, from the earlier version's code at `a47e75ffc9` in sparse mode, for the models CON-02 carries, and keep them as reference data. The second checkpoint places this work ahead of any change to the solver. |
| F-05 | Work | PRD 7; SOW-099 | The 1,000-node model of section 7 is "committed to the repository". It is not yet. It exists outside the repository, in the earlier version's model format (NI-01). | Commit it in the rebuilt project's own format, with a check that under its loads some gaps still close, some rests lift off and some friction supports slide. |
| F-06 | Work | REQ-073; REQ-074; REQ-078; CON-06 | Pull request 723 recorded what nobody had shown for the three harnesses: working against a real provider with the key in the keychain and no supplier sign-in; what a harness can read under SWBPIPE's limits; any of it in a built product; Antigravity's telemetry stopped only by the sandbox; Antigravity writing a session secret to disk; Codex showing the model built-in tools beside SWBPIPE's. | The second checkpoint lists each as an untried behaviour of an outside program at the version in use, and tries the cheap ones. If a harness cannot meet a rule, that goes back to the owner, as pull request 723 says. |
| F-07 | Owner (OQ-6) | REQ-066; OQ-6 | The PRD's own open question: which PCF components and entries the first release reads, from which programs' files, and on what documentation. | As the PRD says: Agent 0 examines the documentation and existing readers and proposes an answer, and the owner decides it before the import is designed. |
| F-08 | Owner | CON-05; CON-07 | At `a47e75ffc9` the repository holds material that, by its own descriptions, compares SWBPIPE with CAEPIPE or prepares that comparison: `validation/caepipe_benchmark/`, `validation/caepipe_correlation/`, `validation/caepipe_sitting_pack/`, `validation/caepipe_sitting_pack_identity.txt`, `tools/caepipe_correlation/`, and the `benchmark`, `correlation` and `harness` modules of `core/handoff/caepipe_external/`. Whether any of it evaluates CAEPIPE in CON-05's sense is not judged here, and none of it is an item. | Setup decides under CON-07 when they are removed. If the owner wants them out sooner, that is the owner's decision. |

## 7. What the work will need from outside

These are inputs the work will need, with where they come from. The piece
of work that uses each is named at the second checkpoint.

| | Input | Held by | For | Standing |
| --- | --- | --- | --- | --- |
| NI-01 | The invented 1,000-node pipe-rack model, and the tools used for the PRD's measurements | Agent 0, outside the repository, on the shared development host | SOW-099; OBJ-009 | Invented. Not yet committed (F-05). |
| NI-02 | CAEPIPE results files from the owner's earlier validation | The owner, privately | SOW-219 | Private. Never in Git or a pull request (CON-05). |
| NI-03 | CAEPIPE 15.10, run by the owner | The owner | SOW-217 | Private. Any comparison stays private. |
| NI-04 | CAEPIPE 15.10's public documentation of its file formats and options | CAEPIPE's vendor | SOW-128, SOW-136 | Public. File-format facts only (REQ-062). |
| NI-05 | PCF documentation, invented PCF files, and PCF files the owner supplies | The format's publisher; the work; the owner | SOW-140, SOW-142, SOW-218 | OQ-6. The owner's files are private. |
| NI-06 | The reference packages, benchmark models, and the earlier version's code that gives the recorded results | This repository at `a47e75ffc9` | SOW-189, SOW-192 | Kept under CON-01 and CON-02. Which ones carry is set out at the second checkpoint. An agent's classification of every package is held by Agent 0 outside the repository; it is a starting point, not a decision. |
| NI-07 | Unreviewed reference results for gap, friction and lift-off supports | The unmerged local branch `claude/confirmation-references` on the shared development host | SOW-076, SOW-077, SOW-192 | Unknown: unreviewed and not on `main`. Whether any of it carries is not assumed. |
| NI-08 | The least machine (MacBook Air, Apple M3, 16 GB) | Linked to the development host | SOW-095 to SOW-098 | Available. |
| NI-09 | The Chirality Engine at the release the first release is built against | The Engine project | SOW-157 to SOW-162 | Which release is set at the second checkpoint. |
| NI-10 | Signing and notarization credentials | The owner | SOW-223 | The owner's. Never in Git. |
| NI-11 | A real system for the owner's fitness trial | The owner | SOW-222 | The owner's. Private. |

## 8. Carried forward

To the second checkpoint:

- The areas of work, the pieces of work in each, the parts the product is
  divided into, and where each piece of work lands.
- CON-10's account, area by area, with the part, its location, whether it
  is moved, adapted or written again, or left, and the requirement it
  serves. This is for the owner to accept.
- How each location of section 5 that mixes a kept part with something
  not carried is separated.
- Which reference packages and benchmark models carry (CON-02), and the
  standing of NI-07.
- The design of storage, with a proposed answer to OQ-5.
- The checks and the environment that CON-04 asks for (DL-04).
- F-04, F-05 and F-06.
- The programming language, framework and process layout the PRD does not
  name (S-01).

To setup:

- The earlier version's `execution/PKG-00` to `execution/PKG-17`,
  `execution/_ScopeChange/` and `execution/_Coordination/` stay where they
  are. New areas of work are numbered from `PKG-01` (DL-01), so their
  folders would collide with these. Setup decides how the new folders are
  made. This decomposition touches none of them.
- F-08.

## 9. Counts

| | |
| --- | --- |
| Revision | first-checkpoint candidate, on the PRD of pull request 733, 2026-12-09 |
| Items | 225: 195 IN, 28 OUT, 2 TBD |
| Objectives | 17 |
| Areas of work, pieces of work | 0, 0 (second checkpoint) |
| Items without an area of work | 225 (each gets one at the second checkpoint) |
| IN items without a piece of work | 195 (second checkpoint) |
| Objectives without a piece of work | all 17 (second checkpoint); every objective has items |
| Size of each piece of work, parts of the product, published interfaces | none yet (second checkpoint) |
| Points open | Owner: F-07 (OQ-6), F-08. Work: F-04, F-05, F-06. And OQ-5 (SOW-164). F-01 to F-03 were settled by the owner on 2026-12-09. |
| Items marked as open (`OpenIssue` `TRUE`) | 11 |

## 10. Decisions taken in preparing this

| | Decision | By | Reason |
| --- | --- | --- | --- |
| DL-01 | New numbering for items, objectives, areas of work, pieces of work, product parts and interfaces. Sources are the PRD's own REQ, CON and OQ references and section numbers. | Agent 0 | A new decomposition of a new PRD. The earlier version's decomposition is evidence, not a predecessor. |
| DL-02 | The decomposition says what the earlier version's parts are and where they are, as CON-10 needs. It gives no history and no account of what that code did. The Chirality Engine is treated as another project's part. | Agent 0 | CON-10, and the owner's direction not to write an account of the earlier version for the rebuild to read. |
| DL-03 | The decomposition is written in `execution/_Decomposition/`. The earlier version's `SOFTWARE_DECOMP.md` and `_LATEST.md` are removed from that folder; Git keeps them at `a47e75ffc9`. | Agent 0 | That folder on `main` holds the current decomposition. The method forbids `_LATEST` pointers. Nothing on `main` reads either file. |
| DL-04 | CON-04 is accepted scope for the checks and the environment (SOW-197, SOW-198, OBJ-013). The pieces of work for them are proposed at the second checkpoint. | Agent 0 | The method lets such work rest on an accepted item and objective. |
| DL-05 | One item per thing that can be checked on its own. A prohibition is `IN`. Something left out is `OUT`, with a note saying whether it is only for the first release. | WORKING_ITEMS | The owner can check each item against one sentence of the PRD. |
| DL-06 | The working document is named `DECOMPOSITION.md`, and its decisions are numbered `DL-`. | WORKING_ITEMS | The earlier version's code and evidence cite "`SOFTWARE_DECOMP.md` §12, DEC-nnn". Reusing that name or those numbers would make those citations point at the wrong decision. |
| DL-07 | Items are kept only in `ScopeLedger.csv`. This document counts and groups them and does not copy them. | WORKING_ITEMS | One copy, so the two cannot disagree. |
| DL-08 | Host paths, private material and anything about how CAEPIPE performs are not written here. Inputs are named by what they are and who holds them. | WORKING_ITEMS | `docs/IP_AND_DATA_BOUNDARY.md`; CON-05; REQ-062. The repository is public. |
| DL-09 | Items and objectives are renumbered in the order of the revised PRD. | Agent 0 | Nothing in the withdrawn candidate was accepted, and nothing refers to its numbers. |
| DL-10 | Friction is one choice per case covering every friction support, which the person can change for a single support in that case; the setting and any change are shown, never applied silently (SOW-066). | The owner, 2026-12-09 | Answer to F-01, given with the acceptance of the first checkpoint. |
| DL-11 | The five categories are offered and the engineer can type any other name; a rule pack chooses by whatever name was used; SWBPIPE attaches no check or limit to any category (SOW-061). | The owner, 2026-12-09 | Answer to F-02. |
| DL-12 | "Sorting is enough": reading the largest values first is met by sorting any table of results under REQ-040, with no summary of largest values and no new item (SOW-003). | The owner, 2026-12-09 | Answer to F-03. It differs from the candidate's recommendation. |

## 11. Files of this decomposition

| File | Role | What it holds |
| --- | --- | --- |
| `DECOMPOSITION.md` | working document | This file. |
| `ScopeLedger.csv` | authoritative register | Every item with its status, source, objectives and notes. The columns for the area of work and the piece of work are filled at the second checkpoint. |

`Deliverables.csv` and `ContextBudgetQA.csv`, the registers of the pieces of
work and of their size, are added at the second checkpoint. Nothing here is
derived from another file.
