# SWBPIPE product structure

The parts of the rebuilt product, what each publishes, and where each piece of
work lands. The owner accepted the underlying structure with the decomposition
([`_Decomposition/DECOMPOSITION.md`](_Decomposition/DECOMPOSITION.md), sections
13 to 15), and it is kept current here: a change that adds, splits or moves a
part, or changes what a part publishes, changes this file in the same pull
request. Moving a part to another steward is a change to the accepted
decomposition and goes to the owner.

The sections keep the decomposition's numbers, 13 to 15, so that a reference
such as "section 15" means the same here and there. Any other section number
(11, 16, 18, 19) is the decomposition's. `P-nn` and `X-nn` are rows of
[`_Decomposition/EarlierVersionAccount.csv`](_Decomposition/EarlierVersionAccount.csv).

## 13. The parts of the product

A part of the product (the method calls it a Module) hides one decision that
can change without the rest changing, or carries calls across a boundary
between processes or between what is trusted and what is not. The parts are
not pieces of work: one piece of work may land in several parts. Each part has
one steward, the area of work that answers for what the part promises.

The parts are listed so that each depends only on parts above it. Where a
part is built from the earlier version, the parts it comes from are named
(P-nn in `EarlierVersionAccount.csv`). Each part's location in the new structure is in the table "Locations" below. Every part except the
Chirality Engine was accepted by the owner at the second checkpoint and is
`accepted`. The Locations table records which units have received code. "High consequence" marks a part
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

### Locations

The rebuilt product lives under `product/`, beside the earlier version's code
(PRD, CON-07). Each part is one build unit at one root, except while the departures below
are live: a native part under
`product/crates/`, the application core at `product/app/`, a part of the window
under `product/window/`. A part's tests live with the part. DEL-01-01 makes
a build unit at its location for each part with a location under `product/`
(every part except the external Chirality Engine, MOD-20), empty, with its
declared local dependencies under `product/` (the pinned external dependency on
MOD-20 is declared when DEL-11-01 starts); an empty unit is still planned. A
location is planned until the pull request that first lands code of the part in
its build unit, which marks it built.

| Part | Name | Location | Standing |
| --- | --- | --- | --- |
| MOD-01 | Units | `product/crates/units/` | built |
| MOD-02 | Model records | `product/crates/model-records/` | built |
| MOD-03 | Solver kernel | `product/crates/solver-kernel/` | built |
| MOD-04 | Result records and reader | `product/crates/results/` | built |
| MOD-05 | Loads | `product/crates/loads/` | built |
| MOD-06 | Stress recovery | `product/crates/stress-recovery/` | built |
| MOD-07 | Case solving | `product/crates/case-solving/` | built |
| MOD-08 | Combinations and proposed cases | `product/crates/combinations/` | built |
| MOD-09 | Operations and history | `product/crates/operations/` | built |
| MOD-10 | Model audit | `product/crates/model-audit/` | planned |
| MOD-11 | Libraries | `product/crates/libraries/` | planned |
| MOD-12 | Rules | `product/crates/rules/` | built |
| MOD-13 | Hanger sizing | `product/crates/hanger-sizing/` | planned |
| MOD-14 | Project store | `product/crates/project-store/` | built |
| MOD-15 | CAEPIPE exchange | `product/crates/caepipe-exchange/` | planned |
| MOD-16 | PCF import | `product/crates/pcf-import/` | planned |
| MOD-17 | Report | `product/crates/report/` | planned |
| MOD-18 | Solve process | `product/crates/solve-process/` | built |
| MOD-19 | Application core | `product/app/` | built |
| MOD-20 | Chirality Engine | another project; SWBPIPE holds only the pinned revision (IF-24) | external |
| MOD-21 | Assistant tools | `product/crates/assistant-tools/` | built |
| MOD-22 | Assistant host | `product/crates/assistant-host/` | built |
| MOD-23 | 3D view | `product/window/view3d/` | built |
| MOD-24 | Tables | `product/window/tables/` | built |
| MOD-25 | Window shell | `product/window/shell/` | built |

- DEL-03-01 populates the solver kernel and loads in their own roots.
  Only loads (MOD-05) uses both the load records and the kernel's diagnostic
  types. It maps load findings into those types. No kernel dependency on
  loads is allowed, including in tests. D-8 closed before first use.
- Until DEL-03-07 removes departure D-5, the self-weight plan is a build
  unit of its own in the loads part (MOD-05) at
  `product/crates/self-weight-plan/`. DEL-03-07 brings the plan into the
  loads part’s unit.
- The window's types and the tool schemas are generated from the model records
  (IF-02). The generator is kept with the model records. Each generated file
  is kept in the part that uses it, in a folder named `generated/`, so that no
  part reads another part's files against the order. They are never written by
  hand.
- The application core's unit also publishes, at its root, a TypeScript client
  of IF-22 and IF-29 generated from the one capability list. A part of the
  window declares its dependency on the application core (MOD-19) by depending
  on that client.

Outside the product, and belonging to no part:

| Location | What it holds |
| --- | --- |
| `product/reference/` | The reference packages and benchmark models, the earlier version's recorded results, the new expected values and the committed rack (the pieces of work of PKG-02), and the list of misses the owner has let stand (DEL-02-01, section 15). |
| `product/reference/translator/` | The translator that turns each captured request into a model in the rebuilt format (DEL-02-01). A piece of work that changes the form of the model's records updates it. |
| `product/runner/` | The command-line runner, the tool that runs the reference packages and the comparison with the earlier version's recorded results (DEL-03-01 moves it with the solver; account row P-19a). |
| `product/checks/` | The checks of the working environment (the pieces of work of PKG-01). |
| `product/checks/real-window/` | The real-window test runner and its scripted client (DEL-01-04). Each capability's step files are under `steps/` there, in a folder named for the piece of work that adds the capability and writes them (`steps/DEL-nn-nn/`), so that a change to a step file is traced to its piece. |
| `product/checks/performance/` | The performance runner (account row P-56) and the measurement tools DEL-10-07 commits, which DEL-12-05 uses. |
| `product/checks/interface-criteria/` | The interface criteria DEL-12-04 fixes before either scoring; the scorings themselves stay in the pull request. |
| `product/docs/user-guide/` | The user guide (DEL-12-02). |
| `product/docs/theory/` | The notes on the theory (DEL-12-03). |

For tracked locations outside these tables, DEL-01-10 supplies the explicit
inventory in `product/checks/outside.json`. It covers the workspace files,
earlier code and evidence, CI, tools, governance and other non-product
locations. The most specific outside location applies. No outside entry
may cover a product part. Use the live departures below when assigning
sources. Each tracked path must have exactly one owner.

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

The build reads the permission in each row. `reverse` replaces the opposite
edge, `add` permits the edge from the whole unit, `separate` permits it
only from the additional unit. A dash grants no dependency. The old
`joint` entry is retained as a closed record only. It cannot be activated.
The pair of ID and removing piece identifies a row. A planned row has no
effect. The piece placing the code replaces `planned` with its live record,
a JSON object with a nonempty `paths` array of exact repository-relative
file names. For a separate unit also give its root in `unit`. The optional
`shared` object maps each shared file in `paths` to a nonempty list of names.
Use `item:PreviewModel` for a Rust definition or `diagnostic:CODE` for a
direct warning or information site. Give the complete set for the departure
in that file. Review covers the whole file, including any renaming or change
of how a diagnostic is emitted. A live whole-file path cannot be narrowed
to named items, including on a rename. On removal, replace the live record
with `closed` and take out all its remaining whole files and shared items
in the same change.

| ID | Departure | Removed by | Permission | Record |
| --- | --- | --- | --- | --- |
| D-1 | Case solving reads the model records from MOD-02. Its case preparation keeps derived state separate from the supplied records. | DEL-05-01 | - | closed |
| D-2 | DEL-03-01 replaces the empty combinations unit's dependency on result records (MOD-08 on MOD-04) with the reverse dependency. Only the earlier arithmetic is in MOD-08 then. The result verifiers use it through DEL-03-02's measurement. | DEL-03-12 removes the verifiers and restores the forward dependency in the same change, before DEL-04-01 uses IF-05 | reverse MOD-04 > MOD-08 | {"paths":["product/crates/results/src/combination_certificate.rs","product/crates/results/src/combination_graph.rs","product/crates/results/src/exact_combination_evidence.rs","product/crates/results/src/preview_combination_gates.rs"]} |
| D-3 | Combinations are formed inside case solving (MOD-07), which depends on the combination arithmetic (MOD-08). Any separately authorized temporary adapter in MOD-02 and worker dispatch in MOD-18 are removed with this departure (§15). The permission covers only the stated dependency. | DEL-04-01 | add MOD-07 > MOD-08 | {"paths":["product/crates/case-solving/src/lib.rs","product/crates/case-solving/src/combination_plan.rs","product/crates/case-solving/src/exact_combinations.rs","product/crates/case-solving/src/combination_certificate.rs","product/crates/case-solving/src/preview_physics.rs","product/crates/case-solving/src/validation.rs","product/crates/case-solving/src/document_members.rs","product/crates/case-solving/src/combination_messages.rs","product/crates/case-solving/src/combination_notices.rs"],"shared":{"product/crates/case-solving/src/lib.rs":["item:CombinationExpression","item:ABSOLUTE_SUM_SIGN","item:SRSS_SIGN","item:MECHANICS_SIGN","item:SOLVED_STATE_PLUS_INCREMENTS_SIGN","item:OperandRows","item:derived_magnitude_metadata","item:append_combined_vector_magnitude","item:combination_source_identity_matches","item:algebra_dimension","item:combination_diag","item:qualified_combination_result_id","item:append_combination_modulus_basis_records"],"product/crates/case-solving/src/preview_physics.rs":["item:SUBTRACTION_SIGN","item:gate_reason","item:gate_message","item:combination_row","item:along_combination_row","item:combined_kind","item:nested_source_identity_matches","item:append_combination_results","item:combination_derivation","item:reported_state","item:same_state","item:append_operand_standing","item:operand_states_diagnostic","item:state_operand_standing"],"product/crates/case-solving/src/document_members.rs":["item:interim_reasons","item:withhold_interim_combinations"],"product/crates/case-solving/src/validation.rs":["item:validate_combinations","item:combination_shape_diag","item:expect_known_combination_load_case","item:validate_mechanics_combination","item:validate_subtraction_combination","item:validate_range_envelope_combination"]}} |
| D-4 | Case solving (MOD-07) keeps the pressure-free route, including the held solve and standing, for test replay only. The runner builds a separate replay driver. The held step, one shear factor and the old full-span force projection and end moments sit in MOD-03 for replay alone. Some combination and stress helpers of D-3 and D-6 also have no other caller, so both rows name them. The condition plan, the imposed motion and the rest of the shear setting serve ordinary solves. They are not part of this departure. The modal module and its dependency stay detached. | DEL-03-02, after measurement. DEL-05-01 keeps the original inputs readable for tests. DEL-03-11 isolates the whole route for replay, including the held solve, and updates the recorded paths. DEL-03-13 keeps it runnable. The removal takes out the `swbpipe_replay` setting, the tests that need it and the same items in D-3 and D-6. It keeps the partial-span polynomials, the joint disclosure, the explicit dry shear choice and every P-35a reader. | - | {"paths":["product/crates/case-solving/src/lib.rs","product/crates/case-solving/src/preview_physics.rs","product/crates/case-solving/src/pf_timoshenko.rs","product/crates/case-solving/src/difference_basis.rs","product/crates/case-solving/src/held_status.rs","product/crates/case-solving/src/model_format.rs","product/crates/model-records/src/records/model_settings.rs","product/crates/case-solving/src/validation.rs","product/crates/case-solving/src/case_role.rs","product/crates/case-solving/src/integrity_message.rs","product/runner/verification/route_bindings.py","product/runner/verification/route_replay.py","product/runner/verification/test_route_replay.py","product/runner/verification/replay_tests.py","product/runner/verification/programs.py","product/runner/verification/test_programs.py","product/crates/solver-kernel/src/straight_pipe/lib.rs","product/crates/case-solving/src/held_status_tests.rs","product/crates/case-solving/src/silent_drop_unit_tests.rs","product/crates/case-solving/src/u4b_rows.rs","product/crates/case-solving/src/validation/model_checks.rs","product/crates/solver-kernel/src/nonlinear_integration/held_tests.rs","product/crates/solver-kernel/src/nonlinear_integration/lib.rs","product/crates/solver-kernel/src/shear.rs","product/crates/solver-kernel/tests/shear_moduli_factor.rs","product/crates/solver-kernel/tests/shear_moduli_vectors.py","product/crates/solver-kernel/tests/shear_moduli_vectors.txt","product/runner/verification/held.py","product/crates/case-solving/src/spring_preload.rs"],"shared":{"product/crates/case-solving/src/lib.rs":["item:pf_timoshenko","item:held_status","item:difference_basis","item:replaying","item:preview_physics","item:ComponentStressModifier","item:OperandRows","item:append_combined_vector_magnitude","item:append_component_stress_multiplier_result","item:append_component_stress_multiplier_results","item:bend_stress_modifier","item:branch_stress_modifier_for_pipe","item:combination_diag","item:combination_source_identity_matches","item:component_stress_modifier_for_pipe","item:endpoint_stress_source_refs","item:qualified_combination_result_id"],"product/crates/case-solving/src/model_format.rs":["item:is_pressure_free"],"product/crates/model-records/src/records/model_settings.rs":["item:shear_model"],"product/crates/case-solving/src/validation.rs":["item:replay_bend_chord_message","item:state_applied_branch_factors"],"product/crates/case-solving/src/integrity_message.rs":["item:historical"],"product/crates/solver-kernel/src/straight_pipe/lib.rs":["item:REPLAY_FULL_SPAN_ACTIONS"],"product/crates/case-solving/src/u4b_rows.rs":["item:preview_poisson_ratio"],"product/crates/case-solving/src/validation/model_checks.rs":["item:as_blocked_envelope_publishes"],"product/crates/solver-kernel/src/nonlinear_integration/lib.rs":["item:HeldConfirmation","item:HeldStatusSolve","item:IterationExit","item:solve_held_status_iteration"],"product/crates/solver-kernel/src/shear.rs":["item:annulus_energy_shear_factor_of_moduli"],"product/crates/case-solving/src/spring_preload.rs":["item:COLD_LOAD_FACT"]}} |
| D-5 | Load generation sits inside case solving (MOD-07). DEL-03-01 moves the self-weight plan as a build unit of its own in loads (MOD-05), as at `a47e75ffc9`. Only that plan unit may depend on case solving. Nothing on the solve path depends on the plan unit. | DEL-03-07 | separate MOD-05 > MOD-07 | {"paths":["product/crates/case-solving/src/lib.rs","product/crates/case-solving/src/self_weight.rs","product/crates/case-solving/src/seismic_component.rs","product/crates/case-solving/src/seismic_warning.rs","product/crates/self-weight-plan/Cargo.toml","product/crates/self-weight-plan/src/lib.rs"],"unit":"product/crates/self-weight-plan","shared":{"product/crates/case-solving/src/lib.rs":["item:build_load_case_primitive_loads","item:SYNTHESIZED_PREFIXES","item:SYNTHESIZED_KINDS","item:compute_pipe_mass_per_length","item:generation_mass_per_length","item:is_generated_equivalent_static_load","item:exact_equivalent_static_record","item:equivalent_static_diag_id","item:SeismicGeneration","item:append_seismic_generated_loads","item:append_equivalent_static_generated_loads","item:refuse_generated_id_collisions","item:refuse_load_state_generated_collisions","item:refuse_document_generated_collisions","item:is_generated_in_effective_case","item:wind_span_replaced"]}} |
| D-6 | Stress quantities and the bend maximum sit in case solving (MOD-07) and the kernel (MOD-03). For earlier unmarked sections with a positive mill deduction and no allowance, MOD-07 separately identifies the historical mill-only stress rows (DEL-03-11 REQ-004). Preserve that distinction at recovery transfer to MOD-06. Such rows give no corrosion-reduced result under IF-30. | DEL-03-08 | - | {"paths":["product/crates/case-solving/src/lib.rs","product/crates/case-solving/src/u4b_rows.rs","product/crates/solver-kernel/src/structural/arc_maximum.rs","product/crates/case-solving/src/preview_physics.rs","product/crates/case-solving/src/component_associations.rs"],"shared":{"product/crates/case-solving/src/lib.rs":["item:same_stress_section","item:exact_basis_section","item:exact_straight_summary_extrema","item:straight_summary_extrema","item:recover_section_stress","item:open_formula_summary_mpa","item:append_component_stress_multiplier_results","item:ComponentStressModifier","item:component_stress_modifier_for_pipe","item:bend_stress_modifier","item:branch_stress_modifier_for_pipe","item:append_component_stress_multiplier_result","item:endpoint_stress_source_refs","item:append_endpoint_stress_results","item:append_station_stress_results","item:append_endpoint_stress_result","item:append_station_stress_result"],"product/crates/case-solving/src/preview_physics.rs":["item:ARC_STRESS_KINDS","item:from_arc_maximum","item:maximum_row","item:extrema_evidence","item:intensification_model_diagnostics","item:endpoint_bending_refs"],"product/crates/case-solving/src/component_associations.rs":["item:user_sif"]}} |
| D-7 | Operations (MOD-09) hold library apply, which belongs to libraries (MOD-11). Their dependency on the report-standing crate, which is left, is detached when DEL-05-02 moves them. | DEL-06-03 (library apply) | - | {"paths":["product/crates/operations/src/library_apply.rs","product/crates/operations/tests/library_apply.rs","product/crates/operations/declarations/apply_library_record.json","product/crates/operations/tests/fixtures/opened-library.json","product/crates/operations/tests/support/opened_records.rs","product/crates/operations/src/lib.rs"],"shared":{"product/crates/operations/src/lib.rs":["item:library_apply"]}} |
| D-8 | Closed before use (DL-62). DEL-03-01 places the primitive-load diagnostic mapping and its four tests in MOD-05. MOD-05 may depend on MOD-03. No reverse dependency or combined unit is permitted. | DEL-03-09, the original removal point, retains the case outcomes and rechecks separation | joint MOD-03 > MOD-05 | closed |
| D-9 | The self-weight plan's test (MOD-05) uses operations (MOD-09). DEL-03-01 detaches it at the move, before the operations move. | DEL-03-07 restores it among the application core's tests (MOD-19 may depend on both loads and operations). | - | {"paths":["product/crates/self-weight-plan/tests/applied_self_weight.rs"]} |
| D-9 | The validator's vocabulary test comes from the operation engine to the records (MOD-02). At `a47e75ffc9` it is one function in three parts. DEL-05-01 splits it into two files at two paths and detaches both. The constraint vocabulary is left with its records (DL-22). This half uses library import (MOD-11) to test the shared vocabulary. | DEL-06-03 restores the library half among the libraries' tests, reading the validator's vocabularies through IF-02. | - | {"paths":["product/crates/model-records/tests/vocabularies/library.rs"]} |
| D-9 | The other detached half of the validator's vocabulary test (MOD-02) uses the rules (MOD-12) to test the same vocabulary. | DEL-08-01 restores this half among the rules' tests, reading the validator's vocabularies through IF-02. | - | closed |
| D-10 | The model checks that only warn or inform sit in case solving (MOD-07); they belong to the model audit (MOD-10). DEL-03-01 records them at the move. | DEL-05-05 | - | {"paths":["product/crates/case-solving/src/validation.rs","product/crates/case-solving/src/topology.rs","product/crates/case-solving/src/bend_warnings.rs"],"shared":{"product/crates/case-solving/src/validation.rs":["diagnostic:LOAD_CASE_APPLIES_NO_ACTION","diagnostic:SPRING_HANGER_USER_DATA_REVIEWED","diagnostic:CONSTANT_EFFORT_USER_DATA_REVIEWED","diagnostic:COMPONENT_NODE_UNKNOWN","diagnostic:COMPONENT_MECHANICS_INTERFACE_UNSUPPORTED","diagnostic:BEND_GEOMETRY_INPUT_MISSING","diagnostic:BEND_GEOMETRY_ONLY_SOLVED_AS_CHORD","diagnostic:BEND_USER_MODIFIER_INPUT_MISSING","diagnostic:BEND_USER_MODIFIER_INPUT_INVALID","diagnostic:BRANCH_GEOMETRY_INPUT_MISSING","diagnostic:BRANCH_MAPPING_INPUT_INVALID","diagnostic:BRANCH_TOPOLOGY_INVALID","diagnostic:BRANCH_USER_MODIFIER_INPUT_MISSING","diagnostic:BRANCH_USER_MODIFIER_INPUT_INVALID","diagnostic:RIGID_COMPONENT_GEOMETRY_INPUT_MISSING"]}} |
| D-11 | The load pushes (`certified_loads.rs`, account row X-01) sit in case solving (MOD-07); they belong to the loads (MOD-05). DEL-03-01 records them at the move. | DEL-03-12 | - | {"paths":["product/crates/case-solving/src/certified_loads.rs"]} |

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
| IF-02 | MOD-02 | in-process; stored inside the project file; generated into the window's types and the tool schemas | The model's records, including the signed up axis (±X, ±Y or ±Z), bare-weight source and conversion basis, identification of already quantified weight on a point or distributed action, test conditions and every field the requirements name | One canonical form for the model, storage and hashing (section 15). Identities never change through edits, saving and exchange; a default is held as a default; every pressure field says what it is measured from (gauge, as its record states, or neither for a pressure on a surface); each entered value can carry its source and carries its origin, and a value the assistant entered carries the assistant's mark until the person changes or confirms it; an attribute kept from an imported file cannot be changed; the one validator of what a valid model is lives here, and every opening and every change calls it; the projections are generated, never written by hand | DEL-05-01 | free; versioned from the first release (DEL-05-01 defines every field the requirements name; a later change follows MOD-02's order, section 15) | accepted |
| IF-03 | MOD-03 | in-process | Forming and solving the assembled system; support laws | Every change holds CON-01's test on every recorded value and support state, except an individual result a requirement changes, named with its case and requirement | DEL-03-01 | free (held to CON-01) | accepted |
| IF-04 | MOD-04 | in-process | Pages of result rows, quantities present by case, combination or model, arrays for the 3D view with original row positions and native display values, CSV stream; each page names the solve and model state it comes from. The rows are a table held in memory or ones another part keeps, such as the project file, under the same queries. The codes of the warnings a solve gave, by the case each is about, and those about no case. The original entity and case or combination ids are available by publication ordinal before spreadsheet quoting | No reader parses a whole result; each number traces to case, place and inputs. Read older results in their own solved state. From DEL-03-09 give the applied forces and moments recorded through IF-06 for that solve and case, with their sources, axes and reference point. Keep the governing source and distinguish unsigned or mixed-source components from one signed vector | DEL-07-01 | free | accepted |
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
| IF-22 | MOD-19 | process and runtime boundary | Window to native side: capabilities called with the revision expected; separate model and open pack revisions, read-only views, selection keys and details; pages and arrays; solve progress and outcomes; the assistant's session and changes. Stop targets a session and request regardless of model revision. A host can await the end of that request without receiving model events. After a model file opens, view notifications identify the revision at which it opened, even when its contents are unchanged. Record details include names for the record, its references and the cases using a load. Result pages, arrays and prepared tables take names from the solved model | The window holds no model of its own; what the window sends is checked before it is acted on; an old result is never presented as current. The native close guard covers all acknowledged unsaved work and running solves, even with a clean model. It names what closing the window or quitting would lose | DEL-10-01 | free | accepted |
| IF-29 | MOD-19 | extension point | The one capability list: each capability declared once with which layers may serve it (window command, assistant tool); file acts and provider and key setup for the person only. Either layer may prepare a filtered table. The host supplies the assistant bindings to the list without a dependency from MOD-19 back to MOD-21 or MOD-22 | Commands and tools are served from the list, never declared again; a capability not on the list cannot be called. Each service supplies its own implementation and explicit authority. Reject an absent or conflicting classification or binding | DEL-10-01 | free | accepted |
| IF-23 | MOD-18 | process boundary | Solve request, progress, result or refusal across the worker boundary | Bind the reply to the requested revision and the issuing job. Accept only a complete, valid result within the memory grant. Count child and retained memory toward the 8 GiB. Preserve signed values, states, sources and reasons through publication | DEL-10-01 | free | accepted |
| IF-24 | MOD-20 | cross-repository | The Engine's embedding and tool path at a pinned revision | SWBPIPE pins one revision and changes it deliberately | The Engine commit chosen at DEL-11-01 and rechecked at DEL-11-03 | in step | exists |
| IF-25 | MOD-21 | process and trust boundary | The tool endpoint a harness, or a scripted client, calls | Reaches only what the person has open; makes no file; every change recorded as the assistant's, for its request | DEL-11-01 | free | accepted |
| IF-26 | MOD-22 | network and trust boundary | The connection to the provider, with the key added | Nothing leaves the machine except to the chosen provider; the key never reaches the harness | DEL-11-02 | free | accepted |
| IF-27 | MOD-22 | process and trust boundary | The limits on a harness (sandbox profile) | No shell, no file access of its own, no network but the provider | DEL-11-02 | free | accepted |
| IF-28 | MOD-25 | extension point | Adding a panel, sharing a selection and reporting the outcome of a menu command | A new panel needs no change to the shell. The shell supplies the current revision and, when requested, the identity of the selected solve. A progress update must not silently switch that selection or make an earlier solve current. A panel may inspect or return an IF-22 record key, offer inspection of the selection or request a reading at its own solved state and place. Earlier readings leave the open model's selection intact. One panel may report the native reply for a menu command that takes no arguments. The shell sends the selected command once through IF-29 and keeps feedback with its session. Solve and argument forms stay with the shell | DEL-10-06 | free | accepted |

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
| DEL-03-13 | MOD-03 changes (inclined linear restraint admission and one residual correction at a recurring dense contact boundary under prescribed motion). MOD-07 changes (case input, admission and solve). |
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
| DEL-10-02 | MOD-24 adds the layout table, including location and selection of its rows and attached records |
| DEL-10-03 | MOD-23 adds the view, including the selection binding, framing, highlights and labels on the live or solved geometry |
| DEL-10-04 | MOD-24 adds the table by kind. MOD-25 holds one selection and connects the panels through IF-28 to the layout and MOD-23 bindings |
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
  - the optional weight designation on explicit point and distributed
    actions. The model supplies the magnitude. DEL-05-02 carries the
    designation through direct edits. The solver projection must never
    add the same weight again as a generated load.
  - the test case's pressure, contents and temperature where relevant.
    Each may explicitly reuse a value. No dummy operating condition,
    assumed water or temperature, or automatic locking;
  - per-case support behaviour;
  - marking a case for snubbers and the loads a snubber resists;
  - a wind profile, and lining and coating;
  - combination factors and kinds, envelopes and categories;
  - a bend's flexibility factor in each plane (DL-42). Distinguish a
    pair of intensification factors for the whole bend, including both
    ends, from one at a named place. Never extend a local pair;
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

DEL-10-01 publishes the selection keys in IF-22. DEL-10-06 supplies the
optional panel bindings in IF-28. DEL-10-04 connects the shell's selection
to the layout table, drawing and panels. DEL-10-10 identifies the loads
listed under each case independently of which fields it can edit.
DEL-07-01 supplies the chosen row's identity, place and displayed value
in its own solve. The layout and drawing still support isolated checks
with stand-ins. Neither imports the shell's selection state.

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
