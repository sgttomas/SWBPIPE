# SWBPIPE decomposition

**Package role:** working surface of the decomposition of `docs/PRD.md`,
under the Library's `software-decomp` workflow (edition 3.8.0, see
`AGENTS.md`).

**Standing:** this is a group-1 candidate. It is not accepted. It holds the basis, the
Scope Items, the Vocabulary Map, the Objectives and the structure signals.
Packages, Deliverables and the product structure are added at group 2. The
pull request that carries this file records each checkpoint: the owner's
words and the accepted commit.

## 1. Basis

| Field | Value |
| --- | --- |
| Accepted intent | `docs/PRD.md` |
| Content hash | SHA-256 `06dc807c80f1a8c02fb30911d9435816b8afb05bcbf9e8c19d35698e57c62bda`, the value pinned in `docs/PRD.sha256` |
| Last changed by | commit `bfcd61611a85ffecc19f97970426b3e7b838b6f7`, the head of pull request 723, merged as `4b11ed300bdc6eb17cce2fc33f8e614129765011` |
| Acceptance records | Pull request 717, the whole document, 2026-12-04: "I accept it whole." (on `187a41e032`) and "Accepted." (on `acec78b253`). Pull request 719, the revision of REQ-033, CON-01 and sections 7 and 8, 2026-12-05: "I accept the PRD change." (on `aa7742be2a`). Pull request 723, the addition of REQ-078 and the revision of section 8, 2026-12-06: "This is accepted." (on `bfcd61611a`). |
| Accepted portions | The whole document: sections 1 to 9, REQ-001 to REQ-082, CON-01 to CON-09. Nothing is excluded and no portion is unaccepted. |
| Shared constraints | The conditions of section 6 (CON-01 to CON-09) and the exclusions of section 5 |
| Open questions | None. Section 8 records OQ-1, OQ-2 and OQ-4 as settled. |
| Owner's direction beside the PRD | The rebuild goes by decomposition, then project setup with the development environment, then the build. Each stage starts on the owner's word. Until the build starts, no product work starts or merges, except the repair of a failing `main`. The code, the reference data, `execution/`, `README.md` and the other documents under `docs/` belong to the line of development that stopped at `a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`. They are evidence of what was built and why, and no one works toward them. The decomposition stage was started on 2026-12-06. |

"The stopped line" means that line of development. Nothing in its PRD, its
release target, its limitations register or its decomposition is scope unless
the accepted PRD says so (PRD, "What this replaces"; CON-09).

## 2. Scope Items

The Scope Items are in [`ScopeLedger.csv`](ScopeLedger.csv), the
authoritative register. It has 149 items, numbered in the PRD's order. Each
item says one thing the PRD asks for, in the PRD's own words where possible,
and gives its source (`SourceRef`: a `REQ-nnn`, a `CON-nn`, or `PRD n` for a
section).

- `IN`: the product or the work must do it.
- `OUT`: the PRD excludes it. Its `Notes` say whether the PRD excludes it
  outright or only from the first release.
- `TBD`: the PRD leaves it unsettled. It needs a decision before it can be
  built.

| PRD part | Items | IN | OUT | TBD |
| --- | --- | --- | --- | --- |
| 1-2 Purpose and responsibility | SOW-001 to SOW-002 | 2 | 0 | 0 |
| 4.1 The model | SOW-003 to SOW-022 | 20 | 0 | 0 |
| 4.2 Loads and cases | SOW-023 to SOW-034 | 12 | 0 | 0 |
| 4.3 Supports | SOW-035 to SOW-044 | 10 | 0 | 0 |
| 4.4 Solving (with REQ-033 and its section 7 measures) | SOW-045 to SOW-057 | 12 | 1 | 0 |
| 4.5 Results | SOW-058 to SOW-064 | 6 | 1 | 0 |
| 4.6 The engineer's own rules | SOW-065 to SOW-072 | 7 | 1 | 0 |
| 4.7 Exchange with CAEPIPE | SOW-073 to SOW-083 | 10 | 1 | 0 |
| 4.8 The assistant (with CON-06) | SOW-084 to SOW-102 | 18 | 0 | 1 |
| 4.9 Files and reports | SOW-103 to SOW-108 | 6 | 0 | 0 |
| 5 What it is not | SOW-109 to SOW-123 | 0 | 15 | 0 |
| 6 Conditions (CON-01 to CON-05, CON-07 to CON-09) | SOW-124 to SOW-140 | 15 | 2 | 0 |
| 7 How we will know | SOW-141 to SOW-146 | 6 | 0 | 0 |
| 9 Delivery | SOW-147 to SOW-149 | 3 | 0 | 0 |
| **Total** | **149** | **127** | **21** | **1** |

Every `REQ-nnn` and `CON-nn` in the PRD is the source of at least one item.
Section 3's five activities and the report become the Objectives below.
Section 8 asks for nothing.

How the items were cut (DL-05):

- Each item is one obligation that can be checked on its own. A
  requirement with several parts becomes several items. REQ-033 with
  section 7 becomes six: solve time, memory, responsiveness during the
  solve, responsiveness afterwards, the committed 1,000-node model, and how
  each is measured.
- A prohibition the product must keep ("never", "no", "nothing") is an `IN`
  item, because something must be done to keep it. A feature the PRD leaves
  out is an `OUT` item.
- An item says what the PRD asks. It does not say whether code that already
  exists meets it.

## 3. Vocabulary Map

| CanonicalTerm | Synonyms | Notes |
| --- | --- | --- |
| the person | the engineer, the user | The PRD's "the person" is whoever is using the application (PRD 4). The first user is the owner. |
| model | piping system, the model | Nodes joined by members, with supports, loads and cases (REQ-001). |
| node | | A point of the model. |
| member | element, component | A straight pipe, bend, tee or branch, reducer, valve, flange, expansion joint or rigid element between nodes. "Member" is the PRD's word for results (REQ-040, REQ-044). "Component" also names a library entry and a weight load (REQ-009, REQ-010). |
| support | restraint | Anchor, guide, line stop, rest that lifts off, gap, friction, linear spring, variable spring, constant-effort hanger (REQ-020). A snubber is listed beside supports (REQ-001, REQ-021). |
| hanger | spring hanger, hanger hardware | A support, and also the hardware that is sized for it and selected from a library (REQ-022, REQ-009). |
| engineering data | entered values | Pipe dimensions, material properties, flexibility factors, stress intensification factors and the other values the person enters (REQ-002). SWBPIPE supplies none silently (REQ-003). |
| default | | A value SWBPIPE offers, shown as a default where the value is entered. It enters the model only when the person or the assistant puts it there (REQ-003). |
| setup step | setup | The list of what the model still needs before it can be solved. It can be bypassed (REQ-004). |
| load case | case | A set of loads applied together and solved as one (REQ-011). |
| combination | | Results of solved cases combined by algebraic sum, absolute sum or square root of the sum of squares, each quantity on its own (REQ-011). A combination is never a load case. Section 7's "differences" are combinations. |
| operating condition | operating case | A temperature, a pressure and contents (REQ-012). |
| hydrostatic test case | hydrotest | REQ-012. |
| solve outcome | status | Solved; solved, with a named warning; or not solved, with the reason and where (REQ-031). |
| result | | Belongs to the model as it was when solved (REQ-032). |
| stress parts | stresses | The separate stress numbers REQ-044 lists. SWBPIPE forms no equivalent stress. |
| nominal section, reduced section | | The section as entered, and the section reduced by the corrosion allowance and mill tolerance the person entered (REQ-044). |
| rule pack | criteria, the engineer's own rules | The person's named limits, the data they need, and expressions that test results (REQ-050). |
| rule outcome | within, exceeding | Never "pass", "fail" or compliance (REQ-052). |
| library | | The person's own files of materials, pipe sections, components and hanger hardware (REQ-009). |
| project | project file | A file the person saves where they choose (REQ-080). |
| model state | saved state | A saved state of the model in the history that REQ-035 keeps. Exports and comparisons refer to one (REQ-064). |
| MBF | CAEPIPE model batch file | The model file format of CAEPIPE, exported and imported (REQ-060, REQ-061). |
| CAEPIPE results file | printed results, CSV | The results file CAEPIPE prints for a model (REQ-063). |
| report | | A PDF of the model, the cases, the results and the rule outcomes (REQ-082). |
| the assistant | agent | Works the model as the person can, under the person's eye (PRD 1, PRD 4.8). |
| harness | | The program the assistant runs in. The Chirality Engine offers three: Codex, Claude Code and Antigravity (REQ-078). |
| model provider | provider | The service the assistant's model runs on, chosen and configured by the person among those the chosen harness supports (REQ-073, REQ-078). |
| key | | The person's credential for the model provider. The operating system's keychain holds it (REQ-073). |
| the Chirality Engine | the Engine | Another project. It supplies the assistant's harness; SWBPIPE supplies the tools and decides what the assistant may reach (CON-06). |
| the stopped line | | SWBPIPE's earlier line of development, which stopped at `a47e75ffc9` (PRD, "What this replaces"). |
| exact pressure route | | CON-01's term. In the stopped line's code it is the route a model takes when it declares a pressure contract (`pressure_runtime::is_exact` in `core/product_physics`). The other route is the pressure-free route. See OI-07. |
| recorded results | | The results the stopped line gives at `a47e75ffc9`, in its default (sparse) solver mode, for the models CON-02 carries over (CON-01). |
| reference packages, expected values | references | Expected values produced without product code (CON-02). |
| benchmark models | | CON-02, PRD 7. |
| least machine | | A MacBook Air with an Apple M3 and 16 GB (REQ-033). The machine SWBPIPE is aimed at has 32 GB. |
| first release | | The release for the owner's own use (PRD 9). Several exclusions apply only to it (PRD 5). |
| Scope Item, Objective, Package, Deliverable | | The method's words. A Scope Item is one line of `ScopeLedger.csv`. An Objective is a success condition below. Packages (areas of work) and Deliverables (units of work) are proposed at group 2. |

## 4. Objectives

Each Objective is a success condition that the PRD states, and each can be
checked. The Scope Items that bear on each one are listed. Deliverables
are mapped at group 2, so every Objective is unmapped to Deliverables for
now.

| ObjectiveID | Statement | Source | Scope Items |
| --- | --- | --- | --- |
| OBJ-001 | Activity A works from start to finish in the real application window: the person builds a system, enters the engineering data, passes through the setup step, solves, and reads the results in tables and on the 3D model. | PRD 3 A; PRD 7 | SOW-001, SOW-003 to SOW-010, SOW-014 to SOW-048, SOW-056 to SOW-060, SOW-062 to SOW-064, SOW-069, SOW-103, SOW-105, SOW-106, SOW-141 |
| OBJ-002 | Activity B works from start to finish: the person writes a rule pack, SWBPIPE evaluates it, and it shows where each result is within the person's limit and where it exceeds it. | PRD 3 B; PRD 7 | SOW-065 to SOW-068, SOW-070, SOW-141 |
| OBJ-003 | Activity C works from start to finish: the person exports to CAEPIPE's file format, solves there, brings CAEPIPE's results back and sees the two sets side by side with their difference. | PRD 3 C; PRD 7 | SOW-021, SOW-073, SOW-074, SOW-076, SOW-077, SOW-079 to SOW-082, SOW-141 to SOW-143 |
| OBJ-004 | Activity D works from start to finish: the person imports a CAEPIPE model and continues working on it. | PRD 3 D; PRD 7 | SOW-075, SOW-079, SOW-141, SOW-142 |
| OBJ-005 | Activity E works from start to finish, on each of the three harnesses: the assistant reads, builds or changes the model, solves it and explains results, and the person can see and undo every change it made. | PRD 3 E; REQ-078; PRD 7 | SOW-020, SOW-084 to SOW-090, SOW-094 to SOW-101, SOW-141 |
| OBJ-006 | The person produces a report that states the model, the cases, the results and the outcome of their rules, in a form they can issue, tied to one exact solve. | PRD 3; REQ-082 | SOW-011, SOW-057, SOW-063, SOW-107, SOW-108, SOW-141 |
| OBJ-007 | Solver results agree with the independent expected values of the reference packages and the benchmark models that carry over, and anyone can read how a number was computed. | CON-02; CON-03; PRD 7; PRD 1 | SOW-126 to SOW-128, SOW-149 |
| OBJ-008 | The kept solver's results agree with its recorded results under CON-01's agreement test, after the rebuild and after every change to it. | CON-01 | SOW-124, SOW-125, SOW-135 |
| OBJ-009 | REQ-033's limits on time, memory and responsiveness are met on the least machine, measured on the committed 1,000-node model as section 7 defines. | REQ-033; PRD 7 | SOW-049 to SOW-054 |
| OBJ-010 | The product is fit to use. Two independent reviewers each score every criterion of the interface at 4 or more, against criteria written down before either scores. The owner then works a real system through activities A to E and the report, and gives the verdict. | PRD 7 | SOW-144 to SOW-146 |
| OBJ-011 | The engineer stays responsible and informed. No value is supplied silently. No value is taken from a published standard. A value the assistant entered stays marked. A rule outcome is the person's. Nothing claims code compliance. | PRD 1; PRD 2; REQ-002; REQ-003; REQ-052; REQ-053; REQ-082 | SOW-002, SOW-010, SOW-012 to SOW-014, SOW-070, SOW-072, SOW-088, SOW-108 |
| OBJ-012 | The person's data stays theirs. Nothing leaves the machine except to the model provider the person chose. There is no telemetry. The assistant reaches only what the person has open and never holds the key. | REQ-065; REQ-073; REQ-074; REQ-076; REQ-080; CON-06 | SOW-082, SOW-091 to SOW-093, SOW-095, SOW-101, SOW-104 |
| OBJ-013 | Every change passes a check that runs the tests it bears on before it merges, and generated files are checked against their generators. | CON-04 | SOW-130, SOW-131 |
| OBJ-014 | The first release is a signed macOS application for macOS 15 or later on Apple silicon, with a user guide and notes on its theory, built so that Windows is not made harder. | PRD 9; CON-08 | SOW-137, SOW-139, SOW-147 to SOW-149 |
| OBJ-015 | No protected standards content and no private data are in the repository. Nothing that evaluates CAEPIPE is committed. No public text says how CAEPIPE performs or how closely the two programs agree. | CON-05; REQ-062; PRD 7 | SOW-083, SOW-132, SOW-133 |

Scope Items with no Objective: SOW-134, SOW-136 and SOW-140 (conditions on
how the work is done, CON-07 and CON-09), and the 21 `OUT` items and one
`TBD` item.

## 5. Structure signals

These signals are what the accepted PRD says about the product's
structure. They propose no design. Where the PRD keeps something of the
stopped line, its location at `a47e75ffc9` is given, as far as the
decomposition needs it. `main` does not differ from `a47e75ffc9` in any of
the paths named here.

| ID | Signal | What the PRD says | Source |
| --- | --- | --- | --- |
| S-01 | Runtime and processes | A desktop application on macOS 15 or later, Apple silicon. Windows follows the first release and must not be made harder. The window stays responsive throughout a solve. Memory is counted for "SWBPIPE and every process it starts", so the PRD admits more than one process and requires none. **The PRD names no technology stack and no process layout.** Group 2 proposes them. | PRD 1; CON-08; REQ-033; PRD 7 |
| S-02 | Trust boundaries | (a) The assistant reaches only what the person has open: the model, its results, opened rule packs and libraries. It has no shell, no file access of its own and no network but its provider. Acts on files stay with the person, and SWBPIPE decides what the assistant may reach. (b) The machine: nothing leaves it except to the chosen model provider, and there is no telemetry. (c) The key: the operating system's keychain holds it, never the assistant. (d) Rule evaluation reads only results and the data the pack names, and changes nothing. (e) Files from outside (MBF, CAEPIPE results CSV, libraries, rule packs): what cannot be read is listed by name. The PRD is silent on malformed or hostile files. | REQ-050; REQ-061; REQ-063; REQ-073; REQ-074; REQ-076; REQ-080; CON-06 |
| S-03 | Public contracts and stored formats | The project file, with identities that stay the same through edits, saving and exchange, and with the history of saved states and recorded solves. The person's library files. Saved rule packs. The CAEPIPE MBF, exported and imported. The CAEPIPE results CSV, imported. Results tables saved as CSV. The report as PDF. The crash-recovery store and backups. The tools the assistant uses on a model, which SWBPIPE supplies to the Engine. Not required: opening files written by the stopped line. The PRD is silent on how these formats are versioned, and on what the project file holds beside the model (OI-15). | REQ-008; REQ-009; REQ-035; REQ-043; REQ-050; REQ-060 to REQ-065; REQ-080 to REQ-082; CON-06; PRD 5 |
| S-04 | Constraints on dependence | The harness comes from the Engine, and SWBPIPE supplies the tools and the reach (CON-06). The solver is kept (CON-01). One repository: kept code is moved into the new structure with its history and changed only there. The stopped line's code is not edited where it stands, and what is left is removed when nothing new depends on it (CON-07). The PRD states no other rule on which part may depend on which. | CON-01; CON-06; CON-07 |
| S-05 | Kept: the frame solver on its exact pressure route | At `a47e75ffc9` the solve enters at `run_linear_static_preview_value_with_mode` in `core/product_physics/src/lib.rs`. The exact route is chosen there by `pressure_runtime::is_exact` (`core/product_physics/src/pressure_runtime.rs`), which holds when the model declares a pressure contract. Its default mode is the sparse one. `core/product_physics` draws on crates under `core/solver/` (frame kernel, straight pipe, curved bend, linear and nonlinear supports, nonlinear integration, sparse direct solver, diagnostics, modal eigen), under `core/loads/` (primitive loads, load-case algebra, stress recovery), and on `core/numerics/correct_norm`, `core/units`, `core/serialization/canonical_json` and `core/reporting/result_export`. The same crate also holds code the PRD does not keep. By its module descriptions, that includes the pressure-free route (`pf_timoshenko.rs`), modal and response-spectrum work (`modal.rs`, `modal/`, `spectra.rs`), and checking layers such as `combination_certificate.rs` and `formation_guard.rs`, of the kind pull request 719 switched off for its agreement measurement. So the kept solver is not one folder. Which code is the kept solver is a group-2 question (OI-07). | CON-01; CON-03; pull request 719 |
| S-06 | Kept: reference packages and benchmark models | At `a47e75ffc9`: `validation/references/` (72 entries), `validation/benchmarks/` (`mechanics`, `nonlinear`, `numerical_integrity`, `numerical_robustness`, `physics_audit_regression`, `stress`, and policy files) and `validation/hand_calcs/` (`mechanics`, `nonlinear`, `stress`). Some names point to dynamic analysis (`f1_modal`, `f2_spectrum`), some to the pressure-free route (`pf_timoshenko`) and some to certification (`combination_certificate`, `inverse_norm_certificate`), but a name alone does not decide whether a package carries (OI-08). CON-01's recorded results are not in the repository (OI-18). | CON-01; CON-02 |
| S-07 | Parts another project owns | **The Chirality Engine** (CON-06, REQ-078). Pull request 723 rests on the Engine's accepted PRD, which names the three harnesses, and on probes of the three unmodified harnesses (Codex 0.174.0, Claude Code 2.1.337, Antigravity 1.5.22). Those probes are of those versions, not of the Engine's v0.5.0, which pull request 723 says is still being built. The behaviours nobody has verified are listed in OI-10, for group 2. The stopped line's own pin of an older embedded Engine is evidence only. **CAEPIPE**: its MBF and results-file formats belong to its vendor, and the PRD names no version (OI-04). **The operating system's keychain** holds the key. **The model providers** the person chooses. | CON-06; REQ-060 to REQ-064; REQ-073; REQ-078; pull request 723 |
| S-08 | Present parts | The product is being rebuilt in the repository that holds the stopped line (CON-07). Of the stopped line's code, the PRD keeps only S-05 and S-06. No account of the stopped line's structure is supplied or used (DL-02). Whether other parts may be kept is OI-12. | CON-07; CON-09 |

## 6. Findings for the owner and open issues

Each finding gives its place in the PRD and a recommendation. **Owner** marks
a product or policy matter that only the owner can decide. **Engineering**
marks a matter the decomposition settles at group 2 or that setup settles,
listed so that the owner can see it.

| ID | Kind | Where | Finding | Recommendation |
| --- | --- | --- | --- | --- |
| OI-01 | Owner | REQ-011; PRD 7 | Section 7 solves "the three differences" between operating and sustained cases. A difference needs a sign on each case. REQ-011 names the three methods but does not say whether a case in a combination carries a factor (a sign, or a scale such as 1.5). | Each case in a combination carries a factor the person enters, under any of the three methods, and SWBPIPE supplies no factor silently. At least +1 and -1 must be possible. |
| OI-02 | Owner | REQ-034 | "The same results" does not say whether results must be identical or within a tolerance, or whether it holds only on the same machine or on any machine. | Identical results, digit for digit, for the same model solved with the same build on the same platform (macOS on Apple silicon). Nothing is promised between platforms. |
| OI-03 | Owner | REQ-001; REQ-040; REQ-044 | REQ-044 asks for stress parts "at both ends of every member" on the nominal and reduced section. Rigid elements and expansion joints have no pipe section of their own. For valves and flanges, the PRD does not say whether they are modelled as rigid or as pipe with an entered section. | Forces and moments are given for every member. Stress parts are given for every member that has a pipe section the person entered. For a member without one, SWBPIPE says in place that it computes no stress there, and why. How a valve or flange is represented is the person's choice, entered where the member is made. |
| OI-04 | Owner | REQ-060; REQ-061; REQ-063; REQ-064 | The PRD names no CAEPIPE version for the MBF or the results file. A format belongs to a version. | The owner names the CAEPIPE version the exchange follows (presumably the one the owner's licence runs). The decomposition records it as the format SWBPIPE stays in step with. |
| OI-05 | Owner | REQ-078; CON-06; SOW-102 | The PRD is silent on how a harness comes to be on the person's machine, and on whether SWBPIPE, the Engine or the person installs it. Pull request 723 left this to the decomposition under CON-06. It is a product matter, so it is `TBD`, not decided here. | SWBPIPE installs no harness. It detects which of the three is present, shows that and the providers each supports where the person chooses, and says in words what is missing. Anything more is the Engine's under CON-06. |
| OI-06 | Engineering | PRD 7; SOW-053 | Section 7 says the 1,000-node model is committed to the repository. It is not yet committed. It exists outside the repository in the stopped line's model format (needed input NI-01). | The model is committed in the rebuilt product's own project format, with a check that it still has section 7's properties under its loads: some gaps close, some rests lift off, some friction supports slide. Group 2 places this work. |
| OI-07 | Owner | CON-01; CON-03 | CON-01 keeps "the frame solver ... on its exact pressure route", retained or lightly refactored. At `a47e75ffc9` that solver shares code with the pressure-free route, with modal and response-spectrum work, and with checking layers of a kind CON-03 says are not built (S-05). Pull request 719 measured CON-01's agreement with six such layers switched off and found no failure outside the exempt cases. | Read CON-01 and CON-03 together. The rebuilt product has one solve route, the exact pressure route, and a model without pressure is solved on it. Removing the pressure-free route and the certification layers counts as light refactoring, provided CON-01's test holds. The modal work waits with dynamic analysis (PRD 5). |
| OI-08 | Engineering | CON-02 | Which reference packages and benchmark models "bear on a requirement here" is not yet worked out (S-06). The unmerged local branch `claude/confirmation-references` holds unreviewed reference results for gap, friction and lift-off supports. One package (`kd5_coupled_friction`) is absent from `a47e75ffc9`, and three revise packages that are present (`kd5_gap`, `friction_lift_off_normal`, `rt_a3_friction_pressure`). | Classifying each package against CON-02's rule becomes work that group 2 places. The branch is a needed input of unknown standing (NI-05). Whether any of it carries is not assumed. |
| OI-09 | Owner | REQ-022 | The PRD does not say which cases govern hanger sizing (for example, which operating case gives the hot load) or by what criteria a spring is chosen (allowed load variation, travel margin). | The person names the cases and enters the criteria, or they come from the hanger hardware in the person's library. SWBPIPE supplies none silently (REQ-003). |
| OI-10 | Engineering | REQ-073; REQ-074; REQ-078; pull request 723 | Pull request 723 records harness behaviours that nobody has verified. (1) Whether each harness works against a real provider, with the key kept in the keychain and added by the host's relay and no supplier sign-in. (2) What each harness can read on the machine under the sandbox. (3) Any of it in a built product. (4) Antigravity's telemetry attempts are stopped only by the sandbox. (5) Antigravity writes the tool plane's bearer secret to disk in its scratch folder. (6) Codex shows the model four built-in tools beside the host's, and Antigravity reaches the host's tools only through its built-in `call_mcp_tool`. | Group 2 lists each as an assumption about an outside tool at the version in use, tries the cheap ones, and treats any left untried that would change the structure as an open issue. If a harness cannot meet a rule, that goes back to the owner as pull request 723 says. |
| OI-11 | Owner | CON-05; CON-07 | At `a47e75ffc9` the repository holds folders named for comparison with CAEPIPE: `validation/caepipe_benchmark`, `validation/caepipe_correlation`, `validation/caepipe_sitting_pack` and `validation/caepipe_sitting_pack_identity.txt`. Whether any of it evaluates CAEPIPE in CON-05's sense is not judged here. None of it is carried as scope. | Carried to setup, which decides under CON-07 when these are removed. If the owner wants them out sooner, that is the owner's decision. |
| OI-12 | Engineering | CON-07 | CON-07 says "what is kept is moved". The PRD keeps only the solver (CON-01) and the expected values and benchmark models (CON-02). It does not say whether other parts of the stopped line may be kept. | Nothing else is kept by default. Group 2 may propose keeping a further part, naming it and its location at `a47e75ffc9`, and the owner accepts or refuses that proposal at group 2. |
| OI-13 | Owner | REQ-021; REQ-020 | REQ-021 says a snubber restrains nothing unless the case is marked. It does not say what a snubber restrains in a marked case: whether it acts as rigid or with a stiffness, and along which direction. Snubbers are not among REQ-020's kinds, which act along a chosen direction. | In a case marked for snubbers, a snubber acts as a rigid restraint along a direction the person chooses, or with a stiffness the person enters. It restrains nothing in any other case. |
| OI-14 | Owner | REQ-012; REQ-020 | The PRD does not say what spring supports (variable springs, constant-effort hangers) do in a hydrostatic test case. In practice they are often locked. | For each hydrostatic test case, the person states whether springs are locked at their installed position or act as springs. No choice is applied silently. |
| OI-15 | Owner | REQ-080; REQ-035; REQ-064; REQ-065; REQ-081 | "A project is a file", and imported results "stay in the project". The PRD does not say whether the history of saved states, the recorded solves and their results, and the records of exports live in that one file. It does not say where crash-recovery data and backups are kept. | One project file holds the model, its history of saved states, the recorded solves with their results, the records of exports and the imported results. Crash-recovery data and backups are separate files on the person's machine, never sent anywhere. |
| OI-16 | Owner | PRD 9 | "A signed macOS application" does not say whether it is also notarized, which macOS expects for an application opened without warnings. | Signed and notarized, with the owner's credentials. Signing, notarizing and publishing remain the owner's acts. |
| OI-17 | Owner | PRD 7 | The PRD does not say who the two independent reviewers who score the interface are (people or agents), or who writes the criteria. | The owner names the reviewers. The criteria are written by someone who does not build the interface, and are fixed in the repository before either reviewer scores. |
| OI-18 | Engineering | CON-01 | CON-01's recorded results are "those the stopped line gives at" `a47e75ffc9`. They are not in the repository. Pull request 719's measurement outputs were not committed. | Producing them, once, from the stopped line's code at `a47e75ffc9` in sparse mode for the models CON-02 carries, and keeping them as reference data, becomes work that group 2 places. It must come before any change to the solver. |

## 7. Needed inputs

These are inputs the work will need, with their source. Consumers are named
when Deliverables exist (group 2). Setup authors the needs from them.

| ID | Input | Source | Use | Standing |
| --- | --- | --- | --- | --- |
| NI-01 | The invented 1,000-node pipe-rack model and the tools used for the PRD's measurements | A scratch folder on the shared development host, outside the repository. It is read only. The model is in the stopped line's model format. | SOW-053; OBJ-009 | Invented data. Not yet committed (OI-06). |
| NI-02 | CAEPIPE results files from the owner's earlier validation | The owner's private exchange folder | SOW-143 | Private. Never enters Git or a pull request (CON-05). |
| NI-03 | A CAEPIPE installation the owner runs | The owner | SOW-073, SOW-142 | Private. Any comparison stays private. |
| NI-04 | The reference packages, benchmark models and the stopped line's code that gives the recorded results | This repository at `a47e75ffc9` (S-05, S-06) | SOW-125, SOW-126 | Accepted as evidence under CON-01 and CON-02. Which ones carry is OI-08. |
| NI-05 | Unreviewed reference results for gap, friction and lift-off supports | The unmerged local branch `claude/confirmation-references` on the shared development host | SOW-037, SOW-038, SOW-126 | Unknown. Unreviewed and not on `main`. |
| NI-06 | The least machine: a MacBook Air, Apple M3, 16 GB | Linked to the development host | SOW-049 to SOW-052 | Available. |
| NI-07 | The Chirality Engine at the release REQ-078 rests on (v0.5.0) | The Engine project | SOW-098 to SOW-102 | Being built (pull request 723). |
| NI-08 | Signing and notarization credentials | The owner | SOW-147 | Owner's. Never in Git. |
| NI-09 | A real system for the owner's fitness trial | The owner | SOW-146 | Owner's. Private. |

## 8. Matters carried forward

To group 2:

- Packages and Deliverables, every Scope Item's Package home, the product
  structure (Modules, Interfaces, Allocation), and the Examination and
  Integrated Path section.
- The enabling-foundation Deliverables for CON-04 (DL-04).
- OI-06, OI-07, OI-08, OI-10, OI-12 and OI-18, and whichever owner
  findings the owner settles.
- The stack and process layout the PRD does not name (S-01).

To setup:

- The stopped line's `execution/PKG-00` to `execution/PKG-17` folders and
  `execution/_ScopeChange/` and `execution/_Coordination/` remain where they
  are. New Packages will be numbered from `PKG-01` (DL-01), so their
  localities collide with the stopped line's folder names. Setup decides how
  the new localities are formed. This decomposition touches none of those
  folders.
- OI-11.
- The repository's instructions refer to the old decomposition's role
  (`AGENTS.md`, "How the work is organised"). Nothing in this package
  changes them.

## 9. Coverage and telemetry

| Field | Value |
| --- | --- |
| Revision | group-1 candidate, 2026-12-06 |
| ScopeItemCount | 149 (IN 127, OUT 21, TBD 1) |
| ObjectiveCount | 15 |
| PackageCount, DeliverableCount | 0, 0 (group 2) |
| UnassignedScopeItems | 149 (Package homes are given at group 2) |
| ScopeItemsWithoutDeliverableMapping | 127 IN items (group 2) |
| UnmappedObjectives | OBJ-001 to OBJ-015 to Deliverables (group 2). Every Objective has at least one Scope Item. |
| ContextEnvelopeCounts | none yet |
| ModuleCount, InterfaceCount | none yet (group 2) |
| Open issues by kind | Owner: OI-01, OI-02, OI-03, OI-04, OI-05, OI-07, OI-09, OI-11, OI-13, OI-14, OI-15, OI-16, OI-17 (13). Engineering: OI-06, OI-08, OI-10, OI-12, OI-18 (5). |
| Scope Items flagged as open issues | 27, marked `OpenIssue` `TRUE` in `ScopeLedger.csv` |

## 10. Decision log

| ID | Decision | By | Reason |
| --- | --- | --- | --- |
| DL-01 | Fresh identifiers: SOW, OBJ, PKG, DEL, MOD and IF numbering starts at 1. The PRD's REQ and CON references and section numbers are the sources. | Agent 0 | A new decomposition of a new PRD. The stopped line's decomposition is evidence, not a predecessor whose IDs carry. |
| DL-02 | No account of the stopped line's structure is written or used. Structure signals come from the PRD, with the locations of what the PRD keeps, found by search at `a47e75ffc9`. The Engine is treated as another project's part. | Agent 0 | The owner's direction: no account of the stopped line for the rebuild to read. |
| DL-03 | The package is written in `execution/_Decomposition/`, and the stopped line's `SOFTWARE_DECOMP.md` and `_LATEST.md` are removed from it. Git keeps them at `a47e75ffc9`. | Agent 0 | `DECOMP_ROOT` on `main` holds the current decomposition. The method forbids `_LATEST*` pointers. Nothing on `main` reads either file's contents. |
| DL-04 | CON-04 is accepted scope for verification and environment (SOW-130, SOW-131, OBJ-013). The foundation Deliverables are proposed at group 2. | Agent 0 | The contract lets enabling-foundation work trace to an accepted Scope Item and Objective. |
| DL-05 | One Scope Item per obligation that can be checked on its own. A prohibition is `IN`. A feature the PRD leaves out is `OUT`, with a note saying whether it is excluded outright or from the first release. | WORKING_ITEMS | Coverage can then be checked item by item, and the owner can check each item against one sentence of the PRD. |
| DL-06 | The main document is named `DECOMPOSITION.md`, and this log uses `DL-` numbers. | WORKING_ITEMS | Stopped-line code and evidence cite "`SOFTWARE_DECOMP.md` §12, DEC-nnn". A new file under that name, or new `DEC-` numbers, would make those citations point at the wrong decision. |
| DL-07 | Scope Items are kept only in `ScopeLedger.csv`. This document summarises them and does not copy them. | WORKING_ITEMS | One authoritative copy, so the two cannot disagree. |
| DL-08 | Host paths, private material and anything about how CAEPIPE performs are not written here. Needed inputs are named by what they are and who holds them. | WORKING_ITEMS | `docs/IP_AND_DATA_BOUNDARY.md`; CON-05; REQ-062. The repository is public. |

## 11. Companion inventory

| File | Package role | Description |
| --- | --- | --- |
| `DECOMPOSITION.md` | working surface | This document: basis, vocabulary, Objectives, structure signals, findings, decisions. Group 2 adds Packages, Deliverables, the product structure, and examination. |
| `ScopeLedger.csv` | authoritative companion register | Every Scope Item with its status, source and Objectives. Package and Deliverable columns are filled at group 2. |

`Deliverables.csv` and `ContextBudgetQA.csv` are added at group 2. No other
output exists. Nothing here is derived from another surface.
