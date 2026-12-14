# Which changes require independent review?

Independent review is the default. Only an ordinary code change that meets
all the conditions below may omit the separate review of its diff. No
report approves a change or authorizes a merge.

## When the exception applies

1. In the `safety` job, `product.checks.policy` reports an
   `ordinary_candidate` with no triggers.
   The whole change adds or edits regular, non-executable TypeScript source
   (`.ts` or `.tsx`) under `src/` in **one** window module. On both sides it
   must be built, low consequence and publish no interface. Under the
   current structure only the 3D view and tables can qualify once built.
   New standalone `.test.ts` or `.test.tsx` files alongside the
   implementation may accompany it, including names with several dots.
   TSX needs a built part that already compiles it. A failed build blocks
   the change. Existing checks, declared check inputs, fixtures, generated files,
   entry points, configuration, moves, deletions and mode changes stay
   under review. So do skips and suppressions, even with a reason. A diff
   hunk that removes more lines than it adds cannot qualify.
   A companion test must call its locally imported functions directly.
   Passing a function as a value, converting it to text or inspecting its
   source requires review. The check accepts static local imports and
   Node’s test and assertion modules. It also routes file reads,
   `toString` and `import.meta` to review. The integrator still checks what
   the assertions establish.
2. In the hosted [`assurance` job](../../.github/workflows/governance-harness.yml),
   find `product.checks.assurance` in **Check changed code and tests**.
   It must report the **same** module, implementation paths and new tests in
   `ordinary_review_gate` for the same base and head. In both reports
   `target` must equal `base` and still be the target branch tip at integration.
   Each changed implementation file needs coverage probes and an ordinary
   mutation. The affected suites must pass, cover
   the changed executable lines and branches, and detect every mutation.
   The static report keeps `review_required: true` because it runs no
   product tests. A missing or null result, disagreement or stale evidence
   requires independent review. A failed check blocks the change.
3. Agent 0 checks the author's trial at the head and reads the changed
   lines and the tests that cover them. Confirm that the tests check
   observable results. Matching source text can detect a mutation without
   checking the result. Check what each removed line protected, even in a
   replacement of equal length. Loss of behaviour or a check, effects on
   callers through re-exports, selection keys or window hooks, and any
   required reviewer judgment or doubt require independent examination.
   Changes to numerical meaning, persistence, permissions, export controls
   or destructive operations always require it. Record the basis for using
   the exception on the pull request. No agent approves its own work.
   A pull request written by Agent 0 goes to independent review.

Keep independent examination at both ends of a deliverable, even when
these checks pass. Before other work relies on its checks, an independent
reader asks whether they could pass with a criterion unmet and whether
they test what the owner intended. At completion a reader compares the
exercised product with the scope and declared needs. Record each verdict
on the activating or closing pull request using the standing review rules.

Use this exception only under the owner-approved gate and consequence
flags after the permanent adverse trials pass. Changes to the gate itself
require review. All standing merge conditions still apply, including
`harness` on the exact head, main health, holds and serialization.

## Run the report

Use a complete checkout at the candidate commit, with Python 3.13, PyYAML
and the pinned source parsers. From the repository root in a virtual environment run

```sh
python3 -m pip install pyyaml==6.0.3
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
python3 -B -m product.checks.policy --event pull_request --base origin/main --head HEAD
```

The JSON report gives the two resolved commits, the number of tracked files at
the head, counts by owner, `review_required` and the numbered reasons for each
affected path. A nonzero exit means the report is unavailable. Fetch missing
history and correct missing or ambiguous ownership before relying on it.
Run the hygiene command separately for source violations.

For a pull request or merge group the comparison starts at the unique merge
base. If the head lacks the supplied target commit, both reports withhold
the exception. Checks still cover the whole branch from its merge base.
For a push use the revision before the entire push. A local comparison
also needs an explicit base. A schedule or dispatch without a base uses the
head's first parent. The reader uses committed objects. Staged, unstaged and
untracked edits do not enter the comparison. Review routing sees a move at
both paths and considers every destination line, including moved suppressions.

Only hygiene enforcement, coverage and mutation use a narrower line comparison
for proven historical relocations. The original must come from `core/` or
`apps/` at `a47e75ffc9` and keep its bytes and mode until a unique move into
`product/` in the same language. The check follows Git history across every
parent and reports the old and new paths. Subsequent edits still count.
Copies, ambiguous moves and ordinary new files receive the full line checks.
This does not change the numerical comparisons or review of moved code.

### Moving into a planned workspace unit

The destination must be absent at the base unless it is the original
placeholder from `17a512f77c` at the same planned module root. The only
eligible placeholders are the empty `src/lib.rs` and `index.ts` containing
exactly `export {};` followed by LF. Each must retain mode 100644.

1. Remove the displaced placeholders in a commit containing only those removals.
2. If the move also displaces a manifest, remove it in a separate commit.
3. Use `git mv` to move the original files without editing them or changing modes.
   Confirm that `git log --follow` reaches the old paths.
4. Make permitted adaptations in subsequent commits. Check the complete branch
   against its base before submitting it.

Combining a manifest removal with a placeholder removal can preserve Git
history, but leaves the raw changed lines subject to all source checks.
Replacing an entry in the move commit also loses the evidence of a prior
removal. Keep the removal and move commits together in the pull request.

## Ownership

The check reads [the product structure](../../execution/PRODUCT_STRUCTURE.md)
at both revisions. Section 13 supplies the module roots and outside locations
under `product/`. The same build-order logic assigns active separate units.
Every unit maps to a single part. Kernel and loads have separate roots.
The self-weight plan belongs to loads while in its own unit under D-5.
The workspace check verifies
those roots against the actual build and the locked dependency graph.

[The outside inventory](outside.json) names the remaining repository files
and directories, including the workspace's own metadata. A trailing slash
denotes a directory. The most specific outside location owns its contents.
A module cannot overlap another module or an outside location. For the change
introducing this inventory the same outside list classifies the older tree.
A new top-level path requires an explicit location. The report counts each
file once even when several deliverables use it.

## How to read the triggers

| Number | Reason |
| --- | --- |
| 1 | An existing check, fixture, expected value, declared input or configuration changed, or source analysis found a new suppression or skip. This includes justified suppressions. Test paths trigger review except for the new companion tests described above. |
| 2 | The structure, a published interface, dependency record or a departure changed. Changes anywhere in a publishing module are included while its interface has no narrower file mapping. |
| 3 | A scope changed, including its acceptance or verification text. The check includes the whole scope file. |
| 4 | The path belongs to a high-consequence module. |
| 5 | Governing prose, a workflow or a deliverable definition changed. |

Every changed path is checked against both revisions. An added file can
match an old reader declaration or a part whose consequence flag changed.
A deleted file can match a new declaration. Where a path did not exist,
the router uses the applicable root from that revision. The tracked file
count still includes only the files present at the head.

The earlier source trees are evidence for the rebuild, so their changes
receive class 1 review. The same applies to test helpers, benchmark and
fixture directories, and common data and configuration formats inside
product modules. Inline tests are checked in every source language
recognized by the hygiene check, including when a file is removed.
For TypeScript the parser distinguishes test calls and imports from ordinary
text, domain values, display identifiers and literal regular expressions.
An ambiguous call such as `object.test()` still goes to review.
Reconciling only `needs` or `code_paths` in an existing deliverable declaration
does not trigger 3 or 5. Check directories, inline test markers, dependency
files and documentation are included conservatively. Reviewers judge the
meaning of a change and whether evidence still holds.
