# Which changes require independent review?

Every pull request requires independent review. The policy report explains
which obligations the diff touches. It cannot approve a change or authorize
a merge. A successful command means that classification succeeded, including
when it found reasons for review.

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
base. For a push use the revision before the entire push. A local comparison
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
In a joint unit the live assignment names every Rust source's module. Other
files in that unit stay with the recorded root. The workspace check verifies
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
| 1 | A check, fixture, expected value, declared input or configuration changed, or source analysis found a new suppression or skip. This includes justified suppressions. |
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
Reconciling only `needs` or `code_paths` in an existing deliverable declaration
does not trigger 3 or 5. Check directories, inline test markers, dependency
files and documentation are included conservatively. Reviewers judge the
meaning of a change and whether evidence still holds.
