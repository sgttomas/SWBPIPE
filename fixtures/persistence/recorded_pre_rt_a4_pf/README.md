# Runs recorded before RT-A4 (historical read fixtures)

DEL-05-02 Design `absolute-sum-srss-combinations.md` §10.4. RT-A4 restated the preview-physics
combination policy and limitation 6, so the preview-physics tables' digests moved; a
preview-physics statement carries its table's limitation array, which the readers require to
equal the table's. These are the records the scoped historical read keeps readable. They are
history: `tools/serialization/semantic_contract_tables.py repin` never edits this directory or
`fixtures/results/recorded_pre_rt_a4/` (the table variants they bind).

| Directory | Files | Origin |
|---|---|---|
| `preview_physics_2/` | `preview_physics_connected_sparse.json`, `transient_run_input.json`, `recorded_run_witness.json`, `transient_run_input_rule_packs.json`, `recorded_run_witness_rule_packs.json`, `s2_unresolved_rule_pack_run.json` | Main at 6c3cb46d3, verbatim (`git show 6c3cb46d3:fixtures/results/preview_physics_connected_sparse.json` and `git show 6c3cb46d3:fixtures/persistence/<name>.json`). The desktop's own records of a preview-physics-2 run, binding 1ccc9561… |
| | `invented_demo_result_preview_physics_1_sparse.json` | Main at 6c3cb46d3, verbatim (`git show 6c3cb46d3:fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json`). The invented demo's preview-physics-2 result with two nonlinear supports (solved on the model committed beside it); today's support-state reader refuses it, so the desktop states that its confirmation record could not be read (release exit criterion 18) |
| | `invented_demo_model.json` | Main at 6c3cb46d3, verbatim (`git show 6c3cb46d3:fixtures/product_preview/invented_demo_model.json`): the model the stored demo result above was solved on. Main's generation record at that revision (`fixtures/product_preview/demo_fixture_generation.json`) names these bytes as its input (`input_model.sha256` 2fd18681…) and the stored result as its sparse output (`outputs[0].sha256` 4de2fede…). The result itself records no model hash, only `model_ref` (the model's `project.id`). `resultQualifications.test.tsx` asserts both digests and that reference. The demo model in `fixtures/product_preview/` has since changed (DEL-04-11 REQ-014), so a reader of the stored result reads it with this copy |
| `preview_physics_timoshenko_1/` | `preview_physics_timoshenko_straight_sparse.json` | Main at 6c3cb46d3, verbatim (`fixtures/results/`) |
| | `preview_physics_timoshenko_straight_sparse.analysis_run.json` | Built by main's record builder (below); binds a7b83c37… |
| `preview_physics_retained_1/` | `retained_precision_milestone_successor_sparse_interactive.json` | Main at 6c3cb46d3, verbatim (`fixtures/results/`; `{id, invocation, source}`) |
| | `retained_precision_milestone_successor_sparse_interactive.analysis_run.json` | Built by main's record builder from its `source`; binds b001070e… |
| `physics_retained_1/main/` | `retained_precision_exact_successor_sparse_interactive.json` | Main at 6c3cb46d3, verbatim (`fixtures/results/`) |
| | `retained_precision_exact_successor_sparse_interactive.analysis_run.json` | Built by main's record builder from its `source`; binds cf29fd5f… |
| `physics_retained_1/pr101/` | `retained_precision_exact_successor_sparse_interactive.json` | RT-A3's final constant-effort candidate (#101) at 01e05a486, verbatim |
| | `retained_precision_exact_successor_sparse_interactive.analysis_run.json` | Built by that revision's record builder from its `source`; binds 045f6f0d… |
| `physics_retained_1/main_bbf384dec/` | `retained_precision_exact_successor_sparse_interactive.json` | Main at bbf384dec (RT-A4, #98), verbatim (`fixtures/results/`). RT-A3 increment 4 restates pressure-2's limitations, so this exact successor table (040ef9a6…) becomes history |
| | `retained_precision_exact_successor_sparse_interactive.analysis_run.json` | Built by that revision's record builder from its `source`, with its own `openpipestress-runner`; binds 040ef9a6… |
| `physics_retained_1/main_252bef969/` | `retained_precision_exact_successor_sparse_interactive.json` | Main at 252bef969 (#108), verbatim (`fixtures/results/`). RT-A3 §4 (the combination certificate) restates pressure-2's combination standing and limitation, so this exact successor table (85c2678a…) becomes history |
| | `retained_precision_exact_successor_sparse_interactive.analysis_run.json` | Built by that revision's record builder from its `source`, with its own `openpipestress-runner`; binds 85c2678a… |

**Gap.** Main holds no committed record of a preview-physics-timoshenko-1,
preview-physics-retained-1 or physics-retained-1 run; its only recorded runs are the
preview-physics-2 records above. For those three identities the records here were built from
main's (or #101's) verbatim statement by that revision's own product record builder, run in a
temporary checkout of that revision with its own `openpipestress-runner`:

```
python3 -I -c "import sys; sys.path.insert(0, '<checkout>'); ..."   # from <checkout>
  build_analysis_run(source, input_manifest_ref={"object_type": "InputManifest",
                     "ref": "input-manifest:recorded-pre-rt-a4"}, input_manifest_hash="1" * 64)
  validate_analysis_run_v0_3(record, source, expected_basis_refs=record["analysis_run"]["load_basis_refs"])
  json.dumps(record, ensure_ascii=False, indent=1) + "\n"
```

They are transient records (`created_at` null), as main's builder writes before Record Run.
