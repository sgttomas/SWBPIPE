---
name: swbpipe-standing
description: Carry SWBPIPE work under its standing authority and boundaries.
metadata:
  kind: instruction
  surface: standing
---
# SWBPIPE repository instructions

This repository owns SWBPIPE. The owner controls `docs/PRD.md`. Agents do
not amend it. Sections 3–9 define the first release. Sections 10–11 guide
inquiry and confer no authority to build a capability. Check the PRD
revision in the accepted decomposition
(`execution/_Decomposition/DECOMPOSITION.md` §1) before planning new work.
Read `execution/PRODUCT_STRUCTURE.md` before choosing work. It names the
parts, what each publishes and where each deliverable lands. Prefer a check
to a rule. When a test, a lint or the hosted check can enforce an instruction
here, make the check and delete the instruction.

## How the work is organised

The decomposition names the packages and deliverables, listed in
`execution/_Decomposition/Deliverables.csv`. Each deliverable has a
locality, `execution/PKG-nn/DEL-nn-nn/`, holding only its
scope of work (`ScopeOfWork.md`: what the part must achieve, under what
conditions, and what would show it adequate) and its needs and code paths
(`deliverable.yaml`); code, tests, schemas, fixtures and validation references
live in the project's code locations, outside `execution/`. The scope leads: where code and scope disagree, the
difference is work to do or a finding to report.

From a purpose, find the part in that list, open its scope, then check its
declared inputs and consumers with `<query> neighborhood DEL-nn-nn`.
To see whether a predecessor has landed, check `planned` or `built` in
`execution/PRODUCT_STRUCTURE.md` under Locations, then `git log` and the code,
since `observed` and `unknown` describe only what the query found.
Once the branch has a committed change, run `<query> touches origin/main...HEAD`
and inspect changes to `execution/PRODUCT_STRUCTURE.md` directly because
`touches` leaves that file unmapped. Run `<query> check` to validate the
declarations across the project.
`<query>` is `python3 -m tools.deliverables --project .`, run from the
repository root with Python 3 and PyYAML. Read the scope and its needs, then the code. A query that
fails is not an empty answer: read the files and say the check was
unavailable.

Before a pull request merges, whoever did the work reconciles it with each
scope, need and code path that `<query> touches origin/main...HEAD` shows it bears on
(method: `bounded-reconciliation`), making the warranted edits within their
authority in the same pull request; whoever integrates checks that they agree.

A changed commitment or criterion is the owner's unless an explicit delegation
covers it. If a criterion looks wrong, cannot be met or no longer serves its
purpose, say what you found and what you would change; without such a
delegation the correction goes to the owner. Never weaken its check, build
around it or present an unmet criterion as passed. Carry on with what it does
not affect; the other criteria stay in force. Take an assumption you were given that proves false, and its
consequence, to whoever integrates your work.

## How agents are organised

Agent 0 (role `HELP_HUMAN`) holds the whole project with the owner; where the
owner works with one agent and no other holds that perspective, that agent
does, whatever role it entered through. A Type 1 (`WORKING_ITEMS` or
`HELPS_HUMANS`) holds one undertaking in a thread of its own, at Agent 0's
level. A Type 2 (`TASK` or `INTERLOCUTOR`) has one bounded assignment as a
child of the agent that delegated it, reports back to it and starts no agent. Agent 0 and a
Type 1 may start a Type 1 in a new thread or delegate to Type 2 agents. If the
host cannot start a thread, Agent 0 tells the owner and does not run a Type 1
as a child. Models and effort come from the owner's steering for the session,
never from a file.

Read your role text once, before you start, in the selected Library:
`agents/AGENT_<ROLE>.md`. An assignment gives the role to load, what is wanted
and why, what it rests on, what may be read and written, who integrates the
result, how it will be reviewed, which choices are not the assignee's, and how
to reach the assigner. A return links its evidence, including the reviewed
head for a pull request; the assigner checks it against the artifacts and
reads the assignee's session only when a return is missing or disagrees with
them. Whoever owns a result owns its repair. When the owner's steering changes
an undertaking's scope or how it fits with other work, a Type 1 tells Agent 0
and whoever integrates the affected work.

No agent approves its own work. Every pull request receives independent
review before merge. Routing selects checks only.
The owner's steering says how many reviewers. A review has up to two rounds,
and its reviewers are kept across them, each a Type 2 agent in its own thread,
continued by message. Each reviewer starts as a fresh agent that did not write
the work, examines the artifacts and what governs them directly and not the
author's account, builds and runs the code where practical, and says what it
read and what it did not. A blocking finding is a
failing check, a reproduction (or trial-by-use miss), or a named written
acceptance criterion or contract requirement that is unmet; anything else is a
note the integrator may drop, and a reproduced defect lands as a check. The
first round examines the work, and is the only round when nothing is repaired
after it. Otherwise the second round goes to every reviewer of the first, each
given the first round's findings, what was done about each, and the repair;
each verifies that every repair made is proper and complete, and re-runs only
what failed, including any landed defect check. Stop at two rounds: the
integrator then decides what is unresolved within its authority, and that
waives no required check or reserved choice. For an instruction or workflow
change that claims
agents will act differently, normal evidence by use is a blind trial alongside
review, commissioned by the author or reviewer: a fresh agent tries it on a
representative case without the author's conclusions. Removing redundant text
needs no trial.

The INTERLOCUTOR is a second opinion for Agent 0 on a consequential decision,
in a session the owner opts in. Agent 0 keeps the same one as its child
through the session, continued by message, brings it a proposal while its
advice can still change it, and carries on with unaffected work while it
answers. It is not consulted on pull requests or in review rounds. Agent 0
keeps the decision: the advice needs no sign-off, changes no reserved choice,
hold or required check, and does not replace independent review.

## The selected Library and methods

Use `sgttomas/chirality-library` edition 3.11.0, tag `library-v3.11.0`,
commit `ba23c9108b9ddb267ea1fc6ea1c12d5e4368740f`. On the shared host use
`~/dev/chirality-library-releases/library-v3.11.0`, extracted from
`chirality-library-3.11.0-source.tar.gz` with its top directory stripped.
Check the archive against SHA-256
`4876de4bad733b43143376970a60d2639d7cff3aeb0829e0b46635455defd367`
and its commit with `gzip -dc "$archive" | git get-tar-commit-id`. Check
the files used against the archive, or use a clean checkout at the named
commit. Report an unavailable edition without substituting another. Select methods
from its `workflows/index.json`. Its own grants and work locations do not
transfer here.

## Verification

The owner’s DL-71 replaces the coverage, mutation, review exception and
failing-main provisions in the selected Library’s software activation
and project entry guidance. For local feedback run `python3 -B -m product.checks.local` from the
repository root. See [local checks](product/checks/README.md#local-feedback)
for planning, overlapping work, costs and integration. Use
`product/checks/POLICY.md` to read the
comparison and review reasons. No change is exempt. Keep independent
examination at deliverable activation and completion.

Examine the behaviour and the tests that would detect a wrong result.
Use native coverage where available and identify what it misses.
A coverage gap alone is advisory. An author or reviewer may challenge
a test with a specific fault. No routine mutation run is required.
A failed check, a missing decisive test or an untested acceptance
criterion blocks the pull request that bears on it. A timeout never passes.
Complete every required examination before merging or arming.

For product changes, track median active time separately from waiting,
using the actual numerical selection. Target 20 minutes without that
comparison and 60 with it. Take any attempt over 30 or 75 minutes
respectively to the owner. While the owner considers that report,
one bounded fix for measured duplication or a concrete defect is allowed.
Before a second cost or reliability repair of the same control within
30 days, report the failure it protects against, unique findings,
execution, waiting, maintenance, risk and cheaper options.
The owner decides whether to narrow, move, replace, retire or fund it.
Reassess controls with no demonstrated additional protection at phase
close. Zero catches alone does not retire a safety boundary.

Before a pull request merges, its author uses the product the way the change
bears on, at the head commit, and records in the pull request what was run and
what it showed. For a change to numerical meaning, reference data,
persistence, permissions or export controls, or a destructive operation, the
author adds a targeted regression check and the reviewer runs the decisive
comparison itself at the reviewed head. An expected
value is never changed to make a comparison pass. The review a pull request
already gets examines a change to what a part of the product publishes against
what `execution/PRODUCT_STRUCTURE.md` says that entry must hold; this adds no
reviewer and no gate.

## Standing Git grant

In `sgttomas/SWBPIPE`, agents may commit, push and open pull requests within
authorised work, and merge them once the review is done and `harness` is green
on the exact head. The Agent 0 of the session that opened a pull request
merges it, or the current Agent 0 if that session has ended; an agent that
holds the project alone with the owner merges as Agent 0. Agent 0 may arm
GitHub auto-merge instead: only after the review is done and the last push is
made, against the reviewed head, and it disarms before any further push. An
agent under assignment reports its pull request ready, with the reviewed head,
and waits. A pull request under a hold or awaiting a
reserved choice does not merge, nor does one built on it. Branches carry the
authoring agent's prefix unless the owner says otherwise, and merge with a
merge commit unless the pull request chooses otherwise. Not granted: force
pushes, history rewrites, protection bypasses, changes to settings or
permissions, and releases.

A failing `main` comes first. Before merging or arming, Agent 0 reads
the open `nightly` issues and the latest runs of `main`. Preserve the
outcome of every attempt. A confirmed regression anywhere stops all
merges and arming except its repair or revert. Treat a failed test,
reported violation or unexplained crash the same way while investigating.
Disarm every armed pull request.

If required evidence is missing, immediately block and disarm affected
pull requests and those that depend on them. Block and disarm all when
its reach is uncertain. Agent 0 retries once on the same commit.
If still missing, diagnose the cause and record the exposure on the issue.
Keep exposed work blocked until the missing checks, inputs and comparison
are recovered. An unrelated green run cannot supply them. A reviewed repair
or revert may proceed under the standing grant. An incomplete supplementary
run alone needs an issue and creates no merge block. Judge each check by
its obligation and result regardless of schedule. All release checks remain due.

Follow [the incident procedure](product/checks/README.md#recovering-evidence-on-main)
when a second interruption has limited reach. Agent 0 determines the
impact and records why the exact PR base and head are unaffected on
the incident. The live check verifies the same-commit retry and the
repository owner account used to record the assessment. Use only
existing authority. This neither requires personal sign-off from the
owner nor authorizes a waiver, risk acceptance or release of a hold.

Where a change merged to `main` since a pull request's base touched the same
numerical, storage or permission module, the pull request takes `main`, and
its independent reviewer runs the decisive comparison again on the new head
before it merges. Open pull requests that overlap in this way merge in turn:
the later one stays unarmed until the earlier has landed and that comparison
has been repeated.

## The owner's

The owner alone decides on acceptance, issuance, publication of a release,
changes to an issued or protected baseline, acceptance of a risk, placing or
lifting a hold, spending money, credentials, repository settings and
protections, changes to the PRD and the verdict on the product. The owner
reserves licence, legal and professional sign-off, signing the build and
signing off the content and repository scans. Only the owner may review
the full private benchmark record, check the CAEPIPE licence for benchmark
clauses, waive a release gate or change native-smoke `expected.json`
values. These reservations give no permission to publish benchmark
agreement. Completed work, checks, reviews and merges never imply acceptance.

HELP_HUMAN may edit acceptance-criterion wording that must change only to
describe consequences of decisions the owner has already made, with every
protected fact unchanged. It may also replace scope, design and acceptance
wording as it recommends, without asking first, once an independent review has
examined the exact old and new text and HELP_HUMAN is clear in the matter; the
pull request quotes the old and new text and the review. It may settle a
matter of precision or detail that cannot otherwise be resolved, by a practical resolution within normative engineering
practice, recording the resolution and its reason in the governing scope.
None of these changes a reserved choice or a boundary.

## Boundaries

- No credentials in Git, and no private or proprietary engineering inputs;
  `docs/IP_AND_DATA_BOUNDARY.md` governs. Non-public source material the owner
  designates as a reference may be kept in the private Root repository
  (`sgttomas/chirality`) where its rights and Root's storage rules permit,
  never here.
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
