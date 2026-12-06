---
name: swbpipe-standing
description: Carry SWBPIPE work under its standing authority and boundaries.
metadata:
  kind: instruction
  surface: standing
---
# SWBPIPE repository instructions

This repository owns SWBPIPE. The product is defined by `docs/PRD.md`, the PRD
the owner accepted; agents do not amend it. Prefer a check to a rule: when an
instruction here can be enforced by a test, a lint or the hosted check, make
the check and delete the instruction.

## How the work is organised

This section applies once a decomposition of `docs/PRD.md` has been accepted.
It names the packages and deliverables. Each deliverable has a locality,
`execution/PKG-nn/DEL-nn-nn/`, holding its scope of work (`ScopeOfWork.md`:
what the part must achieve and what would show it adequate) and its needs and
code paths (`deliverable.yaml`). The scope leads: where code and scope
disagree, the difference is work to do or a finding to report.

Start from a scope, or from a change: `<query> neighborhood DEL-nn-nn`,
`<query> touches main...HEAD`. `<query>` is
`python3 -m tools.deliverables --project .`, run from the repository root with
Python 3 and PyYAML. A query that fails is not an empty answer.

Before a pull request merges, its author runs `<query> touches main...HEAD`,
compares the result with each scope, need and code path it bears on, and
corrects in the same pull request what the work showed to be wrong or missing
(method: `bounded-reconciliation`). Agent 0 checks that they agree before
merging.

A changed commitment or criterion is the owner's unless a recorded delegation
covers it. If a criterion looks wrong or cannot be met, or an assumption you
were given is false, say what you found and what you would change, and carry
on with what it does not affect. Never weaken a check, build around it or
report an unmet criterion as passed.

## How agents are organised

Agent 0 (role `HELP_HUMAN`) holds the whole project with the owner. A Type 1
(`WORKING_ITEMS` or `HELPS_HUMANS`) holds one undertaking in a thread of its
own, at Agent 0's level. A Type 2 (`TASK` or `INTERLOCUTOR`) has one bounded
assignment as a child of the agent that delegated it. If the host cannot start
a thread, tell the owner; do not run a Type 1 as a child. Models and effort
come from the owner's steering for the session, never from a file.

Before you start, read your role text in the selected Library:
`agents/AGENT_<ROLE>.md`. Your assignment names your role. An assignment names
the role to load, what is wanted and why, what may be read and written, who
integrates the result and how it will be reviewed.

No agent approves its own work. Every pull request is reviewed before it
merges by a fresh agent that did not write it. A blocking finding is a failing
check, a reproduction, or a named written criterion that is unmet; anything
else is a note the integrator may drop. One round is normal; a second check
re-runs only what failed; after that the integrator decides, and waives no
required check or reserved choice. A change to instructions that claims agents
will act differently is tried blind on a real case before it merges.

The INTERLOCUTOR is a second opinion for Agent 0 in a session the owner opts
in. It reviews no pull request and decides nothing.

## The selected Library and methods

Edition 3.7.0 of `https://github.com/sgttomas/chirality-library`: tag
`library-v3.7.0`, commit `b2f43faa59c420531867e37a5156da0e99ea39f7`, archive
SHA-256 `c524ed9a08a0bbbdec492feacd5314579495f052fc110b910656e7ccfa4062be`.
Read it from `~/dev/chirality-library-releases/library-v3.7.0` on the shared
development host, or from a checkout of that tag elsewhere. Select methods
from its `workflows/index.json`. Its own grants and work locations do not
transfer here.

## Verification

Before a pull request merges, its author uses the product the way the change
bears on, at the head commit, and records in the pull request what was run and
what it showed. For a change to numerical meaning, reference data,
persistence, permissions or export controls, or a destructive operation, the
reviewer runs the decisive comparison itself at the reviewed head. An expected
value is never changed to make a comparison pass.

## Standing Git grant

In `sgttomas/SWBPIPE`, agents may commit, push and open pull requests within
authorised work, and merge them once the review is done and `harness` is green
on the exact head. The Agent 0 of the session that opened a pull request
merges it, or the current Agent 0 if that session has ended. An agent under
assignment reports its pull request ready, with the reviewed head, and waits.
A pull request under a hold or awaiting a reserved choice does not merge, nor
does one built on it. Branches carry the authoring agent's prefix and merge
with a merge commit. Not granted: force pushes, history rewrites, protection
bypasses, changes to settings or permissions, and releases.

A failing `main` comes first. Before merging, read the open `nightly` issues
and the latest runs of `main`; if either shows a failure, repair or revert it
before anything else merges.

## The owner's

Publishing a release; acceptance and issuance; a change to an issued or
protected baseline; accepting a risk; placing or lifting a hold; licence,
legal and professional sign-off; spending money; credentials; repository
settings and protections; changes to the PRD; and the verdict on the product.
`docs/RELEASE_TARGET_v1.0.md` ("Reserved to the owner") lists further
reservations that still stand. Completed work, checks, reviews and merges
never imply acceptance.

HELP_HUMAN may replace scope, design and acceptance wording once an
independent review has examined the exact old and new text and HELP_HUMAN is
clear in the matter. It may settle a matter of precision or detail that cannot
otherwise be resolved, by a practical resolution within normative engineering
practice, recording the resolution and its reason in the governing scope.
Neither changes a reserved choice or a boundary.

## Boundaries

- No credentials in Git, and no private or proprietary engineering inputs;
  `docs/IP_AND_DATA_BOUNDARY.md` governs.
- Nothing of the private CAEPIPE evaluation enters Git or a pull request, and
  nothing is published about how CAEPIPE performs or how closely the two
  agree (`docs/IP_AND_DATA_BOUNDARY.md` §6.2). No agent moves, prunes or
  deletes anything in the private exchange folder.
- SWBPIPE does not proclaim code compliance.

## What the repository keeps

The work, and the pull request that records it: what changed, why, what was
checked and what remains open. No receipts, run records, status files or
handoff notes; a decision edits the text it governs. Accepted evidence and
frozen snapshots are never rewritten. Agents save no memories. When work is
merged or abandoned, remove your scratch, worktrees and branches, and those of
the agents you delegated, unless an open review, a named consumer or the owner
still needs them; check first for uncommitted work.
