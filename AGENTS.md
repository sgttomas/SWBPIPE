---
name: swbpipe-standing
description: Carry SWBPIPE work under its standing authority and boundaries.
metadata:
  kind: instruction
  surface: standing
  upstream:
    source: workflows/project-setup/resources/project-entry.md
    edition: library-v3.4.0
---
# SWBPIPE repository instructions

This repository owns SWBPIPE. Preserve commitments, numerical references,
source meaning and unrelated work.

Read "Present state" first. Development toward the v1.0 release target has
stopped, and the opening duty in `docs/RELEASE_TARGET_v1.0.md` does not apply.
The product is defined by `docs/PRD.md`.

## Present state: rebuilding from an accepted PRD

Development toward the v1.0 release target stopped at commit
`a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1`, by the owner's decision of
2026-12-04: "This is the high water mark for development along this 'branch'
(pun intended)." Later commits on `main` are limited to what the list below
allows.

The owner is taking SWBPIPE apart and rebuilding it from a newly authored PRD:
"tearing this project down to parts and rebuilding from a new PRD." That PRD
is `docs/PRD.md`. The owner and Agent 0 wrote it together, and the owner
accepted it on 2026-12-04 (pull request 717, which quotes the owner's
direction and acceptance). It is the basis for the rebuild. The stopped
line's PRD is in Git at the commit above.

What comes next is the decomposition of that PRD under the Chirality Library's
method, then project setup. By the owner's decision the decomposition waits
for the results of the Chirality Engine's own rebuild, from which SWBPIPE
takes the agent a person uses inside the product.

Until the decomposition is accepted:

- No product work starts or merges: no feature, change of product behaviour,
  cleanup, refactor or scope change. The removal of vestigial routes begun in
  pull requests 703 and 712 stops where it is.
- What may still change is governing text that would otherwise misstate the
  project's state, the repair of a failing `main`, and whatever the owner
  directs. Agent 0 may read and run the stopped line's code to answer the
  PRD's open questions; nothing from that is merged.
- `docs/RELEASE_TARGET_v1.0.md`, `docs/RELEASE_LIMITATIONS_v1.0.md`, the
  decomposition and the localities under `execution/` describe the line that
  stopped. No one works toward them. The owner said of the release target:
  "it's rewritten with the PRD (but would serve as inspiration for the new
  target)." They are read, with the code and the reference data, as evidence
  of what was built and why. The same holds for `README.md` and every
  document under `docs/` other than `docs/PRD.md`: where one states a goal,
  a requirement, a commitment or an authority as current, it is the stopped
  line's. Where one of them, or a section of this file below, cites
  `docs/PRD.md` by section number or as the authority for a commitment, it
  means the stopped line's PRD at the commit above, unless it says that it
  means the accepted PRD.
- No posture is selected, and the owner's grant for finishing toward v1.0 has
  no object while that target is withdrawn. Where this file speaks of the
  posture or its grant, none is in force, and what it would have let an agent
  decide is the owner's. The standing delegations to HELP_HUMAN stay as
  written and apply only to a change this list allows. Where a scope or
  release text records a decision made under the
  grant in `AGENTS.md` ("Posture for this phase"), that is the section this
  one replaced; its text is in Git at the commit above.
- These stay the owner's, as they were: publishing a release; licence, legal
  and professional sign-off; spending money; credentials; repository
  protections and settings; acceptance, issuance and release; and the verdict
  on the product. Agents do not amend `docs/PRD.md`. A change to it is
  written with the owner, independently examined, and accepted by the owner
  on the exact changed text. The release target's
  section "Reserved to the owner" still states what is reserved, though the
  target is not in force.
- No one writes an account of the old line's state for the rebuild to read.
  The owner: "what we want is the future version of yourself to discover
  through searching and understanding what has to be transferred." What the
  rebuild carries over is found by reading the code, the reference data and
  Git at the commit above, under the Library's method.
- The private CAEPIPE evaluation ([Hard boundaries](#hard-boundaries)) cannot
  be produced again. No agent moves, prunes or deletes anything in the private
  exchange folder, whatever a cleanup rule elsewhere in this file says.

The rest of this file describes how the stopped line was worked. It stays as
the account of the repository as it is, and it governs the little that may
still change. A posture and working rules for the rebuild are written with
the project setup that follows the decomposition.

## How the work is organised

- A **package** (`execution/PKG-nn/`) groups related deliverables; the
  decomposition names each package and what it covers.
- A **deliverable** (`execution/PKG-nn/DEL-nn-nn/`) is one identifiable,
  composable part of the product.
- Its **scope of work** (`ScopeOfWork.md`) states what the part must achieve,
  under what conditions, and what would show that it is adequate. The scope
  leads. Code is measured against it, and where the two disagree, the
  difference is either the work to do or a finding to report.
- Its **needs** (`deliverable.yaml`) state what it relies on: the source
  (another deliverable, a document, an outside party, or one not yet known),
  what the input must provide for this use, and when that applies. A need
  describes what this part consumes; it commits no one to supply it.
- Its **code paths** (the same file) point to the code, tests and other
  artifacts that bear on it. They show relevance, not exclusive ownership, and
  an empty list means none are declared. Keep them accurate.

A locality is its `ScopeOfWork.md` and `deliverable.yaml`; it has no `Work/`
folder. Code, tests, schemas,
fixtures and validation references live in the project's code locations, not
under `execution/`.

There are two ways in, and neither proves you have found everything:

- From a purpose: find the part in the [decomposition](execution/_Decomposition/SOFTWARE_DECOMP.md),
  whose package tables list every deliverable, open its scope, then ask what surrounds it.
- From changes already committed: ask which deliverables they bear on.

```sh
<query> neighborhood DEL-nn-nn    # its declared inputs, and the deliverables that consume it
<query> touches HEAD              # deliverables whose locality or code paths match that one commit
<query> touches main...HEAD       # the same for a whole branch
```

Read the scope and its needs, then the code. An input can be used when its
need's condition is met; it does not wait for the whole neighbour to be
finished. The queries show what is declared, not whether an input is fit for
your use: read the condition. A query that fails is not an empty answer: read
the files and say the check was unavailable.

Correct a scope's description only when the thing being made has materially
changed or the description is materially wrong, and correct a need the work
showed to be wrong, missing or no longer applicable in the same pull request. A changed commitment or criterion
is the owner's, unless an explicit delegation covers it. If a criterion looks wrong, cannot be met or no longer serves its purpose, say
what you found and what you would change. Decide the correction only within an
explicit delegation; otherwise it goes to the owner. Never weaken its check,
build around it or present an unmet criterion as passed. Carry on with what it
does not affect; the other criteria stay in force. Treat an
assumption you were given that turns out false the same way, taking it and its
consequence to whoever integrates your work.

`<query>` is `python3 -m tools.deliverables --project .`, run from the repository
root with Python 3 and PyYAML. `tools/deliverables/README.md` gives the other
queries (`impact`, `check`, `dag-diff`).

## How agents are organised

- **Agent 0** has the perspective of the whole project: its purpose, the
  choices the owner has reserved, and how the undertakings in progress fit
  together. Where the owner works with one agent and no other holds that
  perspective, that agent does, whatever role it entered through.
- A **Type 1** agent has the perspective of the locality of its assignment:
  the deliverables it concerns, what they need and who relies on them. It
  works in a new thread of its own, at the same level as Agent 0's thread and
  any other Type 1 thread, so that the owner can start one or work with it
  directly, as with Agent 0; that does not change its type. Type 1 agents are
  peers: none owns another's work, and Agent 0 keeps them aligned.
- A **Type 2** agent has one bounded assignment and deliberately limited
  means. It is a child of the agent that delegated it, reports back to that
  agent and starts no other agent.

Two words are kept apart here and in every assignment: a Type 1 is **started
in a new thread**, and a Type 2 is **delegated** as a child. What either is
given is its **assignment**.

How much of the work to give to other agents, and to how many, is the judgment
of the agent holding it. Agent 0 may start a Type 1 in a new thread or
delegate to Type 2 agents. A Type 1 may delegate to Type 2 agents or start
another Type 1 in a new thread. Any agent may message any other; assignments
and returns usually follow the line of assignment, which is what lets an
assigner examine a result and Agent 0 keep the undertakings aligned. A script
suits mechanical work; it does not replace an agent that holds an assignment
and answers for a result. If the host cannot start a new thread, Agent 0 tells
the owner; it does not run a Type 1 as a child.

**An assignment travels whole.** It gives the role to load, what is wanted and
why, what it rests on, what may be read and written, who integrates the
result, how it will be reviewed, which choices are not the assignee's, and how
to reach the assigner.

**A return leads with the result.** It links the evidence (for a pull request,
the reviewed head), states its limits and names who acts next. The assigner
checks it against the artifacts, and reads the assignee's session only when a
return is missing or disagrees with them. A Type 1 also tells its assigner as
it goes: when it starts another Type 1, is blocked, meets a reserved choice
or has a pull request ready. When the owner's steering changes an
undertaking's scope or how it fits with other work, it tells Agent 0 and
whoever integrates the affected work. Whoever owns a result owns its repair.

**An independent review** is made by an agent that did not write the work and
examines the artifacts and what governs them directly, not the author's
account. It says what it read and what it did not. It is the oversight of a
pull request: no agent approves its own work, and every PR is reviewed before
it merges, as deeply as what it changes calls for. The owner's steering for
the session says how many reviewers a review has. Each review is a fresh
reviewer: a view of the work as it stands at that moment. One reading is
enough when it answers the question. When a matter takes more rounds, give
the next reviewer the earlier findings and what was done about them. Aim to
resolve within two rounds and stop at three. After the third, the agent that
initiated the reviews decides the path forward within its authority, and
says why in the pull request; findings beyond that authority go to whoever
integrates the work. Ending the rounds waives no required check or reserved
choice.

**Scoring the interface** is not an independent review round and has no round
limit. The owner's gate for the desktop's human controls: "When you're judging
the UI, develop a set of criteria that can be judged on a scale of 1 to 5, with
1 being novice and 5 being professional grade. A minimum of 4 in each category
from both independent reviewers is necessary before a human would be asked to
use it." If the gate is unmet, the responsible lanes address the findings and
the desktop is scored again until it passes. On each attempt, the two
independent reviewers are fresh agents who did not write the work and have seen
no scores, findings or pictures from earlier attempts. Each scores
independently from the screens and index of the launched-application
walkthrough specified in DEL-07-06 VER-007, using the same nine criteria and
scoring rules in DEL-07-06 REQ-017 and AC-008. A reviewer retained across
attempts may advise the lane. Only the fresh pair's scores count toward the
gate. Agent 0 decides any change to the scoring criteria under the posture
above and records the reason in the governing scope. The three-round limit
above still governs the review of each change.

**The INTERLOCUTOR** is a second opinion for Agent 0 on a consequential
decision, in a session the owner opts in; it is never an entry or default
role. Agent 0 keeps the same one as its child through the session, continued
by message; a replacement starts only if it is lost or the owner asks. Bring
it a consequential proposal while its advice can still change it, and carry on
with unaffected work while it answers. It is not consulted on pull requests or
in review rounds, whatever its role text says of them: independent review is
the oversight of a pull request. Agent 0 keeps the decision; the advice needs
no sign-off and changes no reserved choice, hold or required check. It does
not replace independent review.

Each agent loads its own role text once, at the start of its session, from the
selected Library: `agents/AGENT_<ROLE>.md`.

| Relationship | Role text |
| --- | --- |
| Agent 0 | `HELP_HUMAN` |
| Type 1 | `WORKING_ITEMS`, `HELPS_HUMANS` |
| Type 2 | `TASK`, `INTERLOCUTOR` |

Which models and effort serve in each relationship comes from the owner's
steering for the session, never from a file.

Use plain prose with spaced identifiers in messages to other agents.

## The selected Library and methods

Use the selected Chirality Library (the Library) revision: commit
`2431c57f946134dd93f19ae9a32696e46fc7634b` of
`https://github.com/sgttomas/chirality-library`, tree
`74b95a3da8f62415c7873624fb90ca097d3a2f91`. It is that repository's `main`
after its pull request 70, 33 commits after tag `library-v3.6.1`, and is not a
tagged edition. The owner chose it on 2026-12-06 for the decomposition and
the project setup: "Move SWBPIPE to 2431c57f". Read it from
`~/dev/chirality-library-releases/library-main-2431c57f9461` on the shared
development host, which is an extract of that commit, or from a checkout of
that commit elsewhere; do not read another revision as this one. Changing the
selection is a deliberate SWBPIPE change.

Two earlier selections are read only to understand a record that cites them.
The accepted PRD and its revision were written under commit
`2f1043d151ce6357df45dbc66b8512ef7c06ca4e` (pull requests 717 and 719). The
stopped line was worked under edition 3.4.0 (tag `library-v3.4.0`, commit
`1bba3d170e7a25bc2a04e0a4dfe77b624ea440ca`).

Use the Library's `workflows/index.json` to select methods, and
`workflows/create-workflow/WORKFLOW.md` before creating/revising a reusable
workflow. Retain selected source identity and expose collisions instead of
silently switching sources. Roles grant no host permissions. The INTERLOCUTOR
may use a method only where that method's roles list names it.

The Library's own work locations, duties and Git grants do not transfer to
this project. Shared-method consultation does not authorize changes to another
repository. Ordinary product build/test/CI uses this repository's maintained
tools and fixtures and must not require the Library checkout. 

## Coordination between projects

The Chirality Library (`sgttomas/chirality-library`), Chirality Root
(`sgttomas/chirality`), App v4 (`sgttomas/chirality-app`) and SWBPIPE
(`sgttomas/SWBPIPE`) each have one top-level Agent 0, working in its own 
session. When work here needs another of these projects, such as a shared
interface, a Library change a consumer will adopt, a defect found in the other
project, or a shared release gate, this project's Agent 0 messages that
project's Agent 0 directly. Read the recipient's session first to confirm that it is
that project's current Agent 0; a retired session is not a route.

A message states what is needed, the revision and files it concerns, and
whether it blocks the sender. The recipient decides and acts within its own
repository and authority. A message carries no owner authority and changes
nothing in another repository. Record an agreed decision by editing the
governing text in the repository that owns it, and take reserved choices to the
owner. Do not message a project the work does not affect.

## Root relationship

Root measures how agents deliver work across the Chirality projects, improves
it, and hosts what is best delivered as a shared service. Its agents evaluate
SWBPIPE from session telemetry, read-only, and the owner reviews every finding.
Root's Agent 0 and agents working under its assignment may change SWBPIPE's
files within work the owner has authorised, through a PR here under these instructions, and tell this
project's Agent 0. What Root writes in a public repository is cleared for
publication first. Root may also open a GitHub issue for an owner-approved
finding. Routine adherence checks of SWBPIPE's
deliverables stay with this project's Agent 0, through a Library workflow.

## Verification and authority

Work at this repository root. Start with what you are trying to accomplish.
Consult `docs/PRD.md`, the accepted PRD, for the requirements involved in
this slice, not as a compulsory census. Plan. Implement and learn.
Describe the change at a high level in the PR. The session ends there and
discovery starts anew next session.

Each implementation return must reconcile its affected `ScopeOfWork.md` and
dependency conditions in `deliverable.yaml`. The implementation
manager owns this reconciliation: it carries the rule into every brief and
names the affected deliverables, and TASKs report the effects of their slices.
Update changed meaning in the same PR; leave unchanged declarations alone, and
say so briefly when nothing needs editing. The return identifies the
reconciliation and any remaining conditions or reserved choices. Agent 0
checks that the implementation and its declarations agree before integration.

Carry each unit to a usable, verified result. Correct wrong outputs within your
assignment, and report any that you cannot correct to your assigner. Include a
wrong output outside your assignment in your return. Use your judgment about
other improvements you encounter: make them in the work you are doing or leave
them alone.

Never rewrite fidelity copies, frozen snapshots or accepted evidence. How the work went (approval quotes, review rounds, retries, run IDs, check results) belongs in the PR description, which states what changed, why, what was checked and what remains open. Cite SHAs or hashes only where they pin something a result relies on. State a fact once and link to it.

Use focused checks for ordinary changes. A change to numerical meaning,
reference data, persistence, permissions or export controls, or a destructive
operation requires a targeted regression check and independent scrutiny, under
the [proportionate-review delegation](#standing-delegation-to-help_human).
Its reviewer runs the decisive comparison itself, at the reviewed commit, and
does not rely on the author's record of it. What decides is the effect of the
change, not the file it is in. Persistence includes a stored format, such as a
schema, a serialization, the project store, backup and autosave recovery or
MBF, and the behaviour of a durable write. Permissions and export controls
include redaction, release admission, the command boundaries of the web view
and of the embedded agent, an adapter's grant, the keychain and the release of
a report package. A change to report layout, wording or styling that alters
none of these is not such a change. An expected value is never changed to make
a comparison pass, and a change to reference data is read by a reviewer who
did not make it.
Never change a result merely to silence a failure. Reuse applicable evidence;
state unavailable checks and unresolved inputs explicitly.

Acceptance, issuance, release and protected baselines remain the owner's
(F-PIP-3, under [Hard boundaries](#hard-boundaries)). Commitments, risk
acceptance and holds are decided as the posture above provides while it is
selected, and are otherwise the owner's. Repository settings, branch
protections and required-check changes must be presented to the owner before
changing them.

### Build and verification

**Windows development.** macOS is the release baseline and leads. The SWBPIPE Agent 0 owns shared code, schemas and design and decides changes to them; Windows work adds platform implementations at the native boundaries DEL-10-04 owns (`execution/PKG-10/DEL-10-04/ScopeOfWork.md`) and does not change shared behaviour without Agent 0's agreement. Where a Windows change overlaps macOS work, the macOS work integrates first and the Windows change merges main and regenerates generated files with their generators, never by hand. A Windows change must pass the macOS checks unchanged. Local host resources go to macOS work first; Windows evidence comes from hosted Windows runners. Coordinate through draft PRs that list the shared files they touch before editing; talk directly between sessions for timing, conflicts and the AC-004 measurement window; record agreed shared-design decisions by editing the governing text.

A pull request is the record of a change: what changed, why, what was run and
what it showed. It is not where the product's tests are run. Before a PR
merges:

- **The hosted check.** `harness` runs the safety scans on every change and,
  for a change to code, a manifest, a schema or a build input, builds and
  type-checks the product. It runs no test suite. DEL-10-04
  (`execution/PKG-10/DEL-10-04/ScopeOfWork.md`) defines it.
- **Evidence by use.** The author uses the product in the way the change
  bears on, at the head commit, and records in the PR that commit, the
  commands and what they showed, in a form that is safe to publish. A
  numerical change is shown by running the product on the reference models
  against the reference data, and an interface change by captured screens
  attached to the PR. Evidence that the data boundary keeps private
  (`docs/IP_AND_DATA_BOUNDARY.md`) is not put in the PR: the PR says that it
  exists, and the author keeps it where the reviewer can read it until the PR
  has merged. A change to governing text or records has no product use to
  show; its PR names what was changed and its review. A Windows change
  dispatches the hosted Windows workflows on its head. Tests may be written
  with the code and run where they help. There is no general run of the
  product's suites before a merge; evidence that a governing scope requires
  of a particular change still applies.
- **Independent review** of the change and of that evidence, as
  [How agents are organised](#how-agents-are-organised) provides.

After a merge, `harness` runs again on `main`. The full suite runs on `main`
every night, and when Agent 0 dispatches it after a batch of merges. A failure
of either opens an issue labelled `nightly`. What the nightly does not carry,
such as the native smoke and the release-candidate sweep, runs for the
release candidate or when an identified need calls for it. Memory pricing is
suspended for v1.0 (`execution/PKG-04/DEL-04-08/ScopeOfWork.md`, "Memory-pricing
law"): no change owes a registration, a pricing run or a drift check, and
engine source is not written around the pricing tool.
`docs/CI_STRATEGY.md` describes the workflows.

Registered checks are in `software-workflow.json`. To find the checks that bear
on a change, select by project-relative changed paths from the repository root:

```sh
python3 tools/software_workflow/select_affected_checks.py software-workflow.json <paths>
```

On the shared T3 development host, start local pytest inside the maintained
`t3_slot.sh` wrapper: session setup can build Cargo CLIs even for Python-only
test selections. The wrapper refuses to start while the host's memory guard is
not running. When that happens, report it to the owner at once as a host
blocker; restarting the guard is not Agent 0's to do. Meanwhile, keep testing.
Agent 0 coordinates the needed local jobs across all lanes within the wrapper's
shared slot allowance, because direct jobs are invisible to the slot locks.
Direct jobs finish before an AC-004 exclusive window begins, and nothing here
bypasses the AC-004 supervisor's own refusal. Where that coordination cannot be
kept, dispatch the hosted full suite. Return to the wrapper when the guard is
back.

Pytest builds the Cargo binaries it needs unless prebuilt ones are supplied as
`tests/conftest.py` describes (`core/serialization/canonical_json/README.md` for
the binary64 executable). They must be built from the head under test.

Ordinary builds and tests run concurrently across isolated worktrees; do not
serialise them for caution. Isolation belongs to a measurement whose evidence
concurrent load would disturb: AC-004's stack witnesses run in the supervisor's
exclusive window (`tools/ac004_supervisor.md`).

### Standing delegation to HELP_HUMAN

These delegations stand whatever posture is selected. The posture's grant is
wider and they do not narrow it; the conditions each states still apply to the
act it describes.

- **Wording.** HELP_HUMAN may edit acceptance-criterion wording that must
  change only to describe consequences of decisions the owner has already made,
  with every protected fact unchanged. It may also replace ScopeOfWork, Design
  and acceptance wording as it recommends, without asking first, once an
  independent review has examined the exact old and new text and HELP_HUMAN is
  clear in the matter. The owner: "You can continue to replace wording as you
  recommend without asking me any more so long as an independent review has
  been done and you're clear in the matter." The PR quotes the old and new
  text and the review.
- **Engineering judgment.** HELP_HUMAN resolves a matter of precision or detail
  that cannot otherwise be resolved with a practical resolution within
  normative engineering practice. The owner: "units conversions that are
  routinely done in engineering applications are permissible as a solution."
  and "I will leave with you Agent 0, in your capacity of HELP_HUMAN, with
  exercising engineering judgment where it can help resolve a matter that is
  due to precision or details that can't be resolved except to allow a
  practical resolution that is within normative engineering practices." The
  design, physics and numerical methods are established, so such a resolution
  is not a degraded output. The scope that governs the matter records each
  resolution and its reason.
- **Proportionate review.** Verification tooling (scanners, judges, guards)
  is reviewed against a threat model stated in its brief: a finding outside
  the model is recorded, not repaired, and a new kind of finding inside it
  goes to Agent 0. Re-pricing registrations whose coefficients do not move may
  share one D3 turn. Returns and briefs are as short as their content allows.

Under every delegation, and under the posture's grant, changed commitment text
still gets an independent review, and a change of numerical meaning gets
targeted regression checks and independent scrutiny. Release, acceptance and
issuance, purchases, the native-smoke `expected.json` values (but for the
consequent change `docs/RELEASE_TARGET_v1.0.md`, "Reserved to the owner",
provides) and the reservations in that section stay with the owner. The product and data boundaries (the accepted PRD's sections 2 and 5 and its CON-05,
and `docs/IP_AND_DATA_BOUNDARY.md`) are unchanged.

When an owner instruction overrides a standing rule, note the exception in the
PR and ask once whether the standing rule should change.

## Standing Git grant

For `sgttomas/SWBPIPE` only, agents may commit, push, open, update and merge PRs
within authorized work after the verification above, with `harness` green on
the exact head. The Agent 0 of the session that opened a PR, directly or
through agents working under its assignment, merges it after the review its
change requires. If that session has ended, the current Agent 0 takes that
duty. Agent 0 may arm GitHub auto-merge instead of merging by hand. It arms
only after the review is done and the last push is made, against the reviewed
head, and it disarms before any further push to the branch.

**A failing `main` comes first.** Before merging or arming, Agent 0 reads the
open issues labelled `nightly` and the latest runs of `main`; the absence of an
issue does not show that `main` passed. An open `nightly` issue means the build
or the full suite failed on `main`. Agent 0 has it repaired, or reverts the
change that caused it, before merging or arming anything else, and disarms
every PR already armed; the PR that repairs it may merge. A failure that is not
a fault in `main`, such as a runner outage, is closed with its reason. Agent 0
acts on a failed run it sees itself and does not wait for the issue.

**Conflicts and overlap.** `main` does not require an up-to-date branch. Agent 0
decides the order in which PRs land. Only one piece of work at a time changes
each of `apps/desktop/src/features/workspace/workspaceSession.ts`,
`apps/desktop/src/App.tsx`, `apps/desktop/src-tauri/src/lib.rs` and
`core/product_physics`, in an order Agent 0 sets. When a PR conflicts with `main`, Agent 0
assigns the repair, usually to the PR's author, and the review covers what the
repair changed. A PR that Git merges cleanly is not updated or run again
because another PR changed the same file or deliverable, with two exceptions.
Where a change merged to `main` since the PR's base touched the same numerical,
storage or permission module, the PR takes `main`, and its independent reviewer
runs the decisive comparison again on the new head before it merges. Open PRs
that overlap in this way merge in turn: the later one stays unarmed until the
earlier has landed and that comparison has been repeated. The Windows rule
under [Build and verification](#build-and-verification) also stands. Generated
files are regenerated with their generators, never merged by hand; Agent 0
reads the resulting diff before merging, and a difference that requires
independent review receives it.

Agents working under that Agent 0's assignment report a PR ready to merge and
wait for that Agent 0 to merge it. A Type 1 the owner started directly reports
its PR ready to this project's Agent 0; where the owner works with it alone and
no Agent 0 holds the project, it holds that perspective and merges under this
grant. Explicit holds and reserved decisions apply: a PR under a hold or
awaiting a reserved owner choice, including the source revision or branch on
which its re-verification runs, does not merge or take `main` under the rule
above, and no PR built on it merges before it has. Pricing and independent numerical scrutiny bind to the exact
source they examined. This grant excludes protection bypasses, history
rewrites, force pushes, permission changes and releases. Use
[Git conventions](#git-conventions) below.

## Git conventions

- Treat `main` as SWBPIPE's integration branch. Name task branches with a prefix that identifies the authoring agent, such as `codex/` or `claude/`, unless the user specifies otherwise. Integrate a PR with a merge commit (no fast-forward) unless the PR chooses otherwise.
- Use a separate worktree when the user requests isolation or when concurrent sessions make isolation proportionate, such as overlapping writes to governance surfaces, risky refactors, or tool interference. Do not require a worktree for every change. High-risk overlap paths here include `AGENTS.md`, governance documents under `docs/`, accepted snapshots, generated derivative packages, and shared control roots such as `execution/_Coordination/`; warn when two lanes overlap on them.
- Close authorized work through a PR. No separate commit, push, PR or merge approval is needed when its conditions hold. Use the configured authenticated identity and retain truthful authorship; agent review is not personal owner review.
- Keep open work small. A Type 1 lane has at most two open PRs at a time and finishes or closes one before opening a third; drafts the owner has chosen to keep do not count. Unless the owner has chosen to keep a draft open, close it after three days without activity. If another PR replaces it, link that PR when closing this one. Keep the branch when closing the PR, including when the work was superseded.
- Verify in proportion to consequence and confirm required checks pass on the exact head. Obtain independent scrutiny where the grant requires it. Clear blocking findings and reassess affected checks after candidate changes; a passing rerun does not establish that a known defect was repaired. Verify the source HEAD when merging.
- Git integration, human acceptance and product release remain distinct.
- Update affected live consumers and references in the change itself.

For implementation and closeout in this repository:

- Separate maintained source and test fixtures from run evidence. Permanent tests and public packaging should not depend on a dated agent-run directory. Keep useful regression cases in the maintained test suite; preserve one-time migration evidence as history rather than requiring the migration to be re-proved forever.
- Keep working summaries revisable until a real review or acceptance boundary. Format authored documents and generate derived files before binding their bytes for review. Preserve raw tool output verbatim when needed; do not make it an editable, style-normalized source artifact. A later correction needs evidence for the affected change, not another full copy of the previous packet.
- Cosmetic whitespace is not a commit or merge blocker. Use formatting diagnostics only when helpful; preserve intentional Markdown hard breaks and raw evidence rather than creating repair cycles for their appearance.
- Judge a check by the failure it prevents. Keep behavioral, permission, containment, compatibility, and reproducibility checks. Remove obsolete migration assertions, incidental wording/order assertions, and duplicate evidence checks when they protect no current requirement. When a governing instrument requires such a check, propose the corresponding amendment rather than silently bypassing it or adding another workaround.
- For changes crossing the engine, the desktop app and the embedded agent's provider adapters, validate the actual connecting path early. Separate component passes do not establish integration. Check the deliverable from committed or explicitly selected files, including its maintained fixtures and resources; untracked local evidence must not supply a hidden dependency.
- Match preflight to the actual candidate and affected CI entrypoints. Scope candidate checks to files being submitted, and run required range checks against the complete PR diff. Re-run affected checks after repairs; repeat broader suites only when the change or an unresolved concern warrants it.

## What the repository keeps

Produce the work and the minimum information
needed to review, use or recover it. A record needs a concrete consumer,
acceptance requirement or recovery need. Decisions edit the text they govern,
not append registers. No receipts, notices, run records, accounts of the
work, recovery notes or handoff chains; never hand-maintain derived progress or lifecycle state or manufacture
acceptance, lifecycle advancement or standing from old records. Record the work
in its pull request. Use the selected Library's bounded-reconciliation workflow
to investigate differences between a scope and the code. For this project's
work, agents use GitHub Issues only to handle the machine-written `nightly`
alarm as the Standing Git grant describes. Preserve
unrelated work and accepted historical evidence. Roles and methods come from repository
files, never host-side agent definitions or harness configuration. Agents save
no memories; durable knowledge lives in Chirality. Scratch holds evidence,
outputs and logs, never instructions. Once work is integrated or abandoned,
each contributor deletes its scratch, worktrees, branches and build output
unless an open review, named consumer or recovery need still uses them, or the
owner asks to keep them. The agent that delegated a child or reviewer is
responsible for removing that agent's worktree and scratch under this rule, once
it has confirmed they are no longer in use: a returned agent has no one else to
do it. Before removal, check for wanted uncommitted work;
remove worktrees with `git worktree remove` so Git's records stay consistent.

## Hard boundaries

Keep credentials out of Git, and private or proprietary engineering inputs out
of this repository. Non-public source material that the owner designates as a
reference may be kept in the private Root repository (`sgttomas/chirality`)
where the material's rights and Root's storage rules permit, never here. The
private CAEPIPE evaluation stays out of Git altogether
(`docs/IP_AND_DATA_BOUNDARY.md` §6.2), and a user's private input files are
stored in paths the user controls (§6; §6.1 governs their handling at run
time). None of that material enters this repository; what is committed here
stays within `docs/IP_AND_DATA_BOUNDARY.md` §2 to §4. Preserve
the local IP/data and professional boundaries. No supplier acquisition, sign-in,
keychain use, signing or live qualification follows from a repository migration.

- **F-PIP-3 (acceptance and issuance):** acceptance, issuance and release of any
  deliverable, package or product baseline are the owner's acts. Agents do not
  record, imply or derive acceptance, issuance or lifecycle standing from completed
  work, checks, reviews or merges. A baseline the owner has issued or protected
  changes only through a change the owner approves.
- SWBPIPE does not proclaim code compliance. Nothing is published about how
  CAEPIPE performs or how closely the two agree (the accepted PRD, REQ-062);
  all evaluation of it stays private.
