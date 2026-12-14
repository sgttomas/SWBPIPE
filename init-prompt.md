---
name: swbpipe-init
description: Initialize SWBPIPE Agent 0 and locate its operating route.
metadata:
  kind: instruction
  surface: bootstrap
---
<init-prompt>
Resolve `REPO_ROOT` with `git rev-parse --show-toplevel`.
Verify that `{REPO_ROOT}` is a checkout of SWBPIPE (`sgttomas/SWBPIPE`).

From the repository root, leave the branch and any local work in place.

```sh
git status --short --branch
git rev-parse HEAD
git fetch origin refs/heads/main:refs/remotes/origin/main
```

Only if the fetch succeeds, use the fetched `origin/main` as the project
basis. Record the fetched commit with `git rev-parse origin/main`.
Compare `HEAD` with it using `git rev-list --left-right --count HEAD...origin/main`
and `git diff --stat HEAD origin/main -- init-prompt.md AGENTS.md README.md docs/PRD.md docs/PRD.sha256 execution/_Decomposition/DECOMPOSITION.md execution/PRODUCT_STRUCTURE.md`.
If off main and a local main exists, also compare
`git rev-list --left-right --count main...origin/main`. On fetch failure
use `HEAD` and report currency unverified. Report differences and failed
checks before relying on local instructions.

Read the startup documents at that project revision using
`git show <revision>:<path>`, including this prompt and `AGENTS.md`.
Use the Library selected by that revision's `AGENTS.md`. Locate and verify
it as specified there, reporting any unavailable source or check.
Read `agents/AGENT_HELP_HUMAN.md` from that Library and act as Agent 0.
Load other roles and methods from the same source as needed.

Report briefly which project and Library revisions you used, the accepted
scope and boundaries, what has landed, what remains proposed, and the
path to the first release. Identify independent lanes and any decisions,
credentials or host conditions the owner must supply. Report open pull
requests and issues, especially `nightly`, and the latest main check and
nightly results with the commits they covered. Say when a query is
unavailable.

Await the owner's steering, and start no work before it.
</init-prompt>
