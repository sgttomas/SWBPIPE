# SCA-016 — Snubbers in static load cases

Status: **DECIDED** by the owner on 2026-12-03, and recorded in place by Agent 0
(HELP_HUMAN). Nothing of it is built at this record.

## Authority

**The owner's decision** (2026-12-03). Asked about a snubber in static seismic cases:

> "Snubber in static seismic would indeed behave rigidly (that's a conservative approximation) so why not include it if that's how it's typically modelled?"

Asked whether both steps below are in v1.0 and whether the PRD's snubber passages may
be amended for them: "Yes."

**Agent 0's decisions** (2026-12-03), under the grant in `AGENTS.md` ("Posture for
this phase"):
- **D-1, no inference.** The engine does not decide from a case's loads that a snubber
  acts in it. Each load case carries the person's own mark. The desktop may offer the
  mark in the form in which the person adds a seismic load; it takes effect only by
  the person's own Apply, and adding a load never sets it.
- **D-2, where it holds.** In a marked case a snubber holds the motion it restrains at
  the position the piping has in that same case without the case's occasional loads.
  Seismic input, wind and loads of the occasional category are occasional by the kind
  the person chose. A boundary motion is neither by kind: in a marked case each one
  carries the person's own statement of whether it is occasional, with no default.
  This is Agent 0's design decision and is not PRD text.
- **D-3, two steps.** First a snubber is left out of every static case and each result
  says so, as DEL-04-10 REQ-005 already states. Then the mark is built. Both are
  designed together.

## The amendment

| Surface | Before | After |
|---|---|---|
| `docs/PRD.md` §7 item 15 | Snubbers only as dynamic-only restraints in response-spectrum analysis | Adds restraints that act only in the static load cases the person marks |
| `docs/PRD.md` §12.4 | No snubber requirement | Adds the static requirement for v1.0 |
| `docs/PRD.md` §7 item 15 and §12.9 | "dynamic-only restraints" | "in the dynamic basis", since the amended requirement calls for a snubber to act in marked static cases |
| `docs/PRD.md` header and §2 | Amendments through 2026-11-20 | Adds 2026-12-03 and names SCA-016 |
| `docs/RELEASE_TARGET_v1.0.md` Direction | Snubbers follow after v1.0 with response spectrum | "Seismic" and "Engineering features" state the static part as v1.0's |
| `docs/RELEASE_LIMITATIONS_v1.0.md` LIM-036 | Declared acceptable | Declared not acceptable |
| `execution/_ScopeChange/_LATEST.md` | Selects SCA-015 | Selects SCA-016 |

## What enters scope, and what does not

**In scope for v1.0:** a snubber in a static solve. It restrains nothing in a case the
person has not marked, and the result says so for each snubber and case. In a marked
case it holds as D-2 states.

**Not in this amendment:**
- the snubber's part in the modal basis and in response-spectrum analysis, which
  stays SCA-014's and follows after v1.0;
- any rule that makes a case seismic or occasional without the person's input;
- a snubber as the source of a friction normal.

**Left to the design that builds it:** which deliverable owns the static law and the
decomposition revision that places it, including amending DEC-069 in place; the stored form of the mark; how the
classification in D-2 is stored and shown to the person; how a marked case with
nonlinear supports is solved; the revision of DEL-04-10 REQ-005, REQ-007 and AC-003
and of DEL-04-07 CLM-001, which state today that every static solve leaves a snubber
out; an independent reference for marked cases, beside the frozen reference
`validation/references/snubber_static`, which is kept as it is: its comparisons stay
the evidence for a case that is not marked, its disclosure wording belongs to the
first step, and the change that builds the mark verifies the per-case statement for
a marked and an unmarked case; and whether the reference system's snubber enters its
fixture and exit criterion 1.

**Unchanged:** every other scope item, Deliverable mapping, dependency meaning and
lifecycle state. No lifecycle, release-readiness, professional, certification or
code-compliance claim follows.

## Method

As with SCA-012 to SCA-015, the `scope-change` workflow's grouped checkpoints are not
used. The change is one decided scope statement and its governed text, edited in place
under the repository's current record rule (AGENTS.md: a record needs a concrete
consumer; decisions edit the text they govern). `_ScopeChange/_LATEST.md` now selects
this amendment.

Standard claim fence applies (claims taxonomy per DEC-081).
