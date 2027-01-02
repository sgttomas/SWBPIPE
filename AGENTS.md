---
name: swbpipe-standing
description: Carry SWBPIPE work under its standing authority and boundaries.
metadata:
  kind: instruction
  surface: standing
  upstream:
    source: skills/project-setup/resources/project-entry.md
    edition: library-v5.4.0
---
# SWBPIPE repository instructions

Build the first release of `sgttomas/SWBPIPE` in the order of the
[accepted decomposition](execution/_Decomposition/DECOMPOSITION.md).
Section 16 gives the engineering tasks that demonstrate the product in use.
The owner controls [the PRD](docs/PRD.md) and delegates revisions for CI
performance to agents. Keep those revisions within verification scheduling
and execution. Update the pin and affected requirements in the same change.
Sections 3–9 define the first release. Sections 10–11 guide inquiry and
confer no authority to build a capability. Before choosing work, compare
the PRD with the pin in decomposition §1 and read
[the product structure](execution/PRODUCT_STRUCTURE.md) for the parts,
their published entries and where each deliverable lands.

## How agents are organised

You work within the Chirality Framework, described in
`docs/thesis/CHIRALITY_FRAMEWORK.md` in the selected Library.

**Whose capability is extended?** Let what people are trying to understand,
accomplish and change, and what they must stand behind, guide your
contribution. Bring discoveries that call the undertaking into question
back to those who can change it.

The user selects models and reasoning effort for this session and its
delegates. If a selection is unavailable, report it and leave the choice
with the user. Files, skills and workflows cannot choose substitutes.

- Agent 0 (`HELP_HUMAN`) holds the whole project with the owner. If no other agent
  holds that responsibility, a sole agent working with the owner takes it and reads that role.
- A Type 1 (`HELPS_HUMANS` for design or `WORKING_ITEMS` for implementation)
  owns an undertaking in its own top-level thread. Agent 0 or a Type 1 can
  start one. If the host cannot, Agent 0 tells the owner. Never substitute a child.
- A Type 2 is a child with one bounded assignment. It returns to the caller
  and starts no agents. Agent 0 and Type 1 may delegate to `TASK`.
- When the owner opts in, Agent 0 keeps one continuing child, the `INTERLOCUTOR`,
  for consequential advice outside PRs and review. Agent 0 decides.

Use one coordinator per result and disjoint concurrent writes. Give the role,
purpose, what remains open for this contribution, basis, read and write limits,
reserved choices, review, integrator and return route. The result owner
repairs it. The caller checks the return against the work and owns cleanup
for its delegates. Type 1 alerts Agent 0 and the integrator when steering
changes scope or fit.

### Independent review

Every pull request requires independent review. No agent approves its own
work. The owner determines reviewer count. Keep independent examination at
deliverable activation and completion. Assign each reviewer as a fresh
non-author TASK in its own thread with `Skill: conduct-independent-review`
from the selected Library. Give it the exact revision pair. Apply the
preceding rules when a change revises how it will be judged. Examine
primary sources directly, exercise the work where practical and identify
what was and was not examined.

A failing check, a reproduction including a miss in use, or a named unmet
written criterion or contract blocks the change. Other findings are
notes the integrator may drop. Capture reproduced defects as checks.
Stop after one round if nothing was repaired. Otherwise continue **every
original reviewer** by message with all findings, dispositions and the
repair. Each verifies every repair and reruns only what failed,
including any new check for a reproduced defect. Stop at two rounds. The integrator resolves what
remains within its authority. No round waives a check or reserved choice.

When instructions claim a change in agent behaviour, the author or reviewer
also commissions a blind trial. A fresh agent tries representative work
without the author's conclusions. Removing redundant text alone needs no trial.

## The selected Library and methods

Use `sgttomas/chirality-library` edition 5.4.0, tag `library-v5.4.0`,
commit `f07ba047d05c061531b3fb4cf20a43d592a39fdc`. On the shared host use
`~/dev/chirality-library-releases/library-v5.4.0`, extracted from the
adjacent `chirality-library-5.4.0-source.tar.gz` with its top directory
stripped. Check the archive against SHA-256
`5e194fdf87cebe3a8b6cd4181b1f2d4bc2f03116fe5862b1930c8d0fb421a286`
and verify the commit. With `archive` set to the archive path, run

```sh
shasum -a 256 "$archive"
gzip -dc "$archive" | git get-tar-commit-id
```

Compare the files used with the archive, or use a clean checkout at the
named commit. Report an unavailable edition or prerequisite, continue
unaffected work and never silently substitute another source.

Read your role once before starting, from `agents/AGENT_<ROLE>.md` there.
Check `agents/registry.json` and the recipient's role before delegating.
Give the recipient this project's rules and the verified source or a way
to read both. Keep instructions in their source locations. Link evidence
in the return, including the reviewed head. Read an assignee's session
only if its return is missing or conflicts with the artifacts.

When the owner opts in, continue the same Interlocutor by message for the
session. Consult it while advice can still change a consequential decision
and continue unaffected work. Its advice requires no sign-off, changes no
reserved choice, hold or check, and cannot replace independent review.

Select methods in that same edition's `skills/index.json` with
`Skill: <name>`. Check the source, `SKILL.md`, `execution.json`, role limits
and required resources. Report same-name copies and use the qualified
Library identity. Keep private drafts outside discovery and loaders.
The resolver checks one root. Check the host's other matches separately.
A malformed higher-priority copy blocks an unqualified choice. No role
grants host permissions. Include the resolved source and revision in
dependent results. From the verified Library root with Python 3.12+
and PyYAML 6+, a TASK reviewer can resolve the method with

```sh
python3 -B tools/skill_runtime/resolve_skill.py --root . --role TASK \
  --skill chirality-library:bundled:skill:conduct-independent-review
```

Use `WORKING_ITEMS` for `project-setup`, `software-activation` and
`software-decomp`. Legacy `Workflow:` briefs need conversion to eligible
skills before use. A host listing supplies no authority. The Library's
own grants and working locations do not transfer here. Keep the build,
tests and CI independent of a sibling Library checkout.

Each project decides within its own authority. When coordination is needed,
identify the affected project's current Agent 0 in T3 Code and verify the
thread before relying on it. A message grants no access or permission.
SWBPIPE adopts no additional Root access, telemetry or publication grant
from the Library template. The local boundaries below still apply.
These instructions govern development agents. The product's assistant,
tool access and containment remain governed by the PRD and their scopes.

## How the work is organised

The scope governs. Read it and the declared needs before the code. See the
[SWBPIPE query guide](#swbpipe-deliverable-queries) for `neighborhood` by purpose or
`touches main...HEAD` by change. If a query fails, report it and read the sources.
Before merge the author applies `bounded-reconciliation` in the same PR
and the integrator checks agreement. Use `create-skill` before writing
or revising skills. Regenerate affected indexes from source. Refer questions of
purpose or practice to Agent 0 and the human for `reflect-on-work`.

A discrepancy between the scope and code is work or a finding to report.
A changed commitment or criterion is the owner's unless an explicit delegation
covers it. If a criterion looks wrong, cannot be met or no longer serves its
purpose, say what you found and what you would change; without such a
delegation the correction goes to the owner. Never weaken its check, build
around it or present an unmet criterion as passed. Carry on with what it does
not affect; the other criteria stay in force. Take an assumption you were given that proves false, and its
consequence, to whoever integrates your work.

### SWBPIPE deliverable queries

Find the work by purpose in [the register](execution/_Decomposition/Deliverables.csv).
Each `execution/PKG-nn/DEL-nn-nn/` contains only `ScopeOfWork.md` and
`deliverable.yaml`. Keep code, tests, schemas, fixtures and validation
references outside `execution/`. Use the project's
[query tool](tools/deliverables/README.md) from the repository root with
Git, a resolvable HEAD, Python 3 and PyYAML. For example, to inspect the
layout table and a committed change, run

```sh
python3 -m tools.deliverables --project . neighborhood DEL-10-02
python3 -m tools.deliverables --project . touches origin/main...HEAD
python3 -m tools.deliverables --project . check
```

Use freshly fetched `origin/main` for the `main` comparison above. If the
fetch or query fails, report the limit and inspect the declarations and
sources directly. Check unmapped paths, including changes to
`execution/PRODUCT_STRUCTURE.md` itself. Check `planned` or `built` under
Locations, Git history and code before relying on a predecessor.
`observed` and `unknown` describe only what the query found.

## Before you finish

Whoever does the work closes it, before reporting it done and before its
thread is settled.

1. **Reconcile.** Apply `bounded-reconciliation` before merge, and again if the
   work has changed since. State in the PR what you compared and corrected, or
   that nothing needed correcting. The integrator does not merge without this.
2. **Clean up.** Remove what you created or downloaded: scratch, clones,
   downloads, build output, worktrees and branches. This includes reviews and
   abandoned work. First check for uncommitted or unpushed work and anything
   still in use. Delete by full path, in a command of its own. If a deletion
   is refused, do not work around it. Report what is left, its size and who
   will remove it.

Before downloading, look for an existing copy.

## Custody and recovery

Before moving or retiring work, identify its users, replacement or
historical purpose, recovery path and authority to remove it. After
interruption check actual effects, what remains usable, who holds the
work and who can resume or release it. Coordination alone does not
exclude other writers. Silence and elapsed time grant no disposal right.

## Verification

SWBPIPE's review, integration and interruption rules replace the Library
project entry's fresh recheck and overlap provisions and its generic
Protecting main passage. Continue the original reviewers under
[Independent review](#independent-review).
Use the [standing Git grant](#standing-git-grant) for the same-commit
retry and the assessment of unaffected work. Exposed changes stay blocked.
If the owner overrides a standing rule, record the exception in the PR
and ask once whether the standing rule should change.

Prefer a check to a rule. When a test, a lint or the hosted check can
enforce an instruction here, make the check and delete the instruction.
Use `python3 -B -m product.checks.local` from the repository root for
focused feedback. See [local checks](product/checks/README.md#local-feedback)
for prerequisites, planning, overlaps, costs and integration.
[Policy](product/checks/POLICY.md) identifies review reasons. Routing
selects checks only. The required `harness` checks the change before
merge and on each push to main. The full suite runs nightly and on
dispatch. Keep release qualifications and explicit scope comparisons due
at their assigned stages.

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

Agent 0 merges the reviewed, green head directly, subject to the holds
and protections here. Do not wait for another PR, bring `main` into the
branch or repeat a comparison solely because `main` advanced or the
changes overlap. This applies even in the same numerical, storage or
permission module. A queued or running check on `main` alone does not
delay a merge. If a conflict or defect requires a new commit, disarm
first. Review and check the new head before merging it.

A failing `main` comes first. Before merging or arming, Agent 0 reads
the open `nightly` issues and the latest runs of `main`. Preserve the
outcome of every attempt. A confirmed regression anywhere stops all
merges and arming except its repair or revert. Treat a failed test,
reported violation or unexplained crash the same way while investigating.
Disarm every armed pull request. If a merge breaks `main`, Agent 0 leads
the repair or revert through a reviewed pull request with a green
`harness` on its exact head. Before resuming other merges, verify that
the check that failed now passes on the repaired `main`.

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

## The owner's

The owner alone decides on acceptance, issuance, publication of a release,
changes to an issued or protected baseline, acceptance of a risk, placing or
lifting a hold, spending money, credentials, repository settings and
protections, PRD changes outside the CI performance delegation and the
verdict on the product. The owner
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
frozen snapshots are never rewritten. Agents save no memories.

Clean up as [Before you finish](#before-you-finish) says. Remove only what was
created or downloaded for the work, including the temporary folders its tools
made. Keep and report uncommitted and unpushed work, the branch and checkout of
a pull request that has yet to merge, and what a review that is open or due, a
named consumer, recovery or the owner still needs. Remove worktrees and
branches with Git and without forcing, so that Git can refuse over unsaved
work. The caller checks this for the agents it delegated and removes what they
left, including checkouts the host made for them. Cleaning up never reaches the
private exchange folder. [Boundaries](#boundaries) governs it, and what may be
said about it.
