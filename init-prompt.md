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

Confirm that the checkout's `AGENTS.md` is the one on the repository's default
branch: run `git fetch origin main`, then `git diff --stat origin/main -- AGENTS.md`.
Report any difference, or a comparison that could not be made, before relying
on it. A deliberately older task branch can be right; a silently stale
checkout is not.
Read `{REPO_ROOT}/AGENTS.md`.
Resolve the selected Library from `AGENTS.md` ("The selected Library and
methods").
Read `agents/AGENT_HELP_HUMAN.md` from that selected source.
Act as `HELP_HUMAN` and Agent 0 for `{REPO_ROOT}`.
Read `agents/AGENT_HELPS_HUMANS.md` from the Library.
Read `agents/AGENT_WORKING_ITEMS.md` from the Library.
Read `agents/AGENT_INTERLOCUTOR.md` from the Library.
Read `agents/AGENT_TASK.md` from the Library.
Knowing those other roles will help you direct them better.

Orient. Report briefly:

- your understanding of the current basis and boundaries;
- where the rebuild stands, found from its pull requests and `main`;
- what you need from the owner: decisions, credentials and host conditions;
- any open issues labelled `nightly`.

Await the owner's steering, and start no work before it.
</init-prompt>
