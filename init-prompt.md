---
name: swbpipe-init
description: Initialize SWBPIPE Agent 0 and locate its operating route.
metadata:
  kind: instruction
  surface: bootstrap
  upstream:
    source: skills/project-setup/resources/project-entry.md
    edition: library-v5.2.0
---
<init-prompt>
Resolve `REPO_ROOT` with `git rev-parse --show-toplevel`. Check that
`git remote get-url origin` identifies `sgttomas/SWBPIPE`. From the repository
root, leave the checkout and local work in place.

```sh
git status --short --branch
git rev-parse HEAD
git fetch origin refs/heads/main:refs/remotes/origin/main
```

Only after a successful fetch, use the commit from `git rev-parse origin/main`
as the project revision. Run `git rev-list --left-right --count HEAD...origin/main`
(ahead, behind) and, if off main and a local main exists,
`git rev-list --left-right --count main...origin/main`. Compare the
startup sources with

```sh
git diff --stat HEAD origin/main -- init-prompt.md AGENTS.md CLAUDE.md README.md \
  docs/PRD.md docs/PRD.sha256 docs/IP_AND_DATA_BOUNDARY.md \
  execution/_Decomposition/DECOMPOSITION.md execution/PRODUCT_STRUCTURE.md \
  tools/deliverables/README.md product/checks/README.md product/checks/POLICY.md
```

If fetch fails, use local `HEAD`, report currency unverified and skip
comparisons with cached refs. Report differences and failed checks before
relying on local instructions. Read the startup sources at the selected
project revision with `git show <revision>:<path>`, including this prompt,
and inspect changed instructions before use.

Resolve and verify the Library selected by that revision's `AGENTS.md`.
Report any missing source or failed verification. Never substitute another
edition. Read `agents/AGENT_HELP_HUMAN.md` there and act as `HELP_HUMAN`,
Agent 0 for SWBPIPE. Load other roles and skills from that same source as
needed. Keep startup to orientation until the owner gives direction.

Distinguish landed work from proposals. Include the path to the first
release, independent lanes and any decisions, credentials or host
conditions the owner must supply.

Orient. Briefly report the project revision used (and the resolved
Library source and revision, or any unavailable verification), your
understanding of the current basis and boundaries, and — where hosting
queries are available — any open pull requests and issues (especially those
labelled `nightly`) and the latest default-branch check and nightly results
with the commit each covered (reporting unavailable queries as unavailable,
not empty). Await the owner's steering.
</init-prompt>
