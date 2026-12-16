# Checking changed source

From the repository root, use Python 3.13 and the pinned parser wheels.
Install them once in the environment that runs the checks.

```sh
python3 -m pip install --require-hashes -r product/checks/hygiene-requirements.txt
python3 -B -m product.checks.hygiene --event pull_request --base origin/main --head HEAD
python3 -B -m pytest -q product/checks/test_hygiene*.py
```

The tests also need the repository's pytest and PyYAML dependencies.
Neither analysis nor tests fetch dependencies. The checked-out commit must
be the requested head. The shared change reader resolves the comparison
base, including the merge base for a pull request. Use `--event local`
with an explicit base to compare the two commits directly.

The command writes one JSON object. A completed analysis reports the
resolved revisions, count of source files examined, findings and review
facts. Each diagnostic gives a path, one-based line and rule. Exit 0 means
no hygiene violations, 1 means findings, and 2 means analysis was
unavailable. Review facts remain visible on a clean change.

## Scope

The checker reads the whole source blob for context. It checks changed
lines in Python and stubs, Rust, JavaScript and TypeScript, including JSX,
TSX and the common and ECMAScript module suffixes. This includes tests,
tools, executable reference scripts and the check itself. String literals
in tests can hold negative examples. No fixture directory is exempt.
The review policy uses `SOURCE_SUFFIXES` from the same parser map. A Git
symlink stores a target path. The checker never follows it or parses the
path as source. Repository safety checks still apply to the link.

For Rust and JavaScript or TypeScript, use `parse_source(path, data)`
with the original bytes. If the pinned grammar reports errors, the
parser retries recognized syntax such as type imports and Rust function
pointer arguments on a temporary copy. Byte positions and line breaks
are preserved. Read original text from `data[start_byte:end_byte]`.
Residual parse errors make the analysis unavailable.

The Rust grammar can also group a range endpoint with an enclosing
operator without reporting a syntax error. The shared reader reparses
these bounds with an unambiguous unary prefix in the parser input. It
restores the original byte positions and text before reporting sites.
The temporary prefix is absent from the source sent to the compiler,
including coverage and mutation builds.

Ordinary additions and moves are checked in full. The shared lineage
check identifies exact historical moves and supplies only changed lines
relative to their verified source. The report includes the baseline,
move count, paths and changed-line counts even for a move with no edits.
Removing a reason from a multiline Rust suppression changes the directive.
The review policy still examines the raw change.

## Rust documentation tests

The command classifies examples statically from the committed workspace,
library manifest, module declarations and Rust syntax. Neither source
hygiene nor review policy invokes Cargo, rustdoc, a build script or
candidate code. Cargo's independent build and test checks still apply.
A passing `compile_fail` test only establishes that compilation failed.
To verify the reason, run its positive twin with Cargo, then temporarily
compile the negative example as an ordinary test in a disposable copy
and check the compiler diagnostic against the intended error.

The check accepts closed triple-backtick blocks with no label, `rust`,
`compile_fail` or `rust,compile_fail`. It requires a reachable, unconditional
public item with contiguous outer line documentation in a workspace
library that supports doctests. This includes public methods on a
public type declared in the same module.
Changing the manifest or module wiring rechecks prior examples. A valid
dependency alone does not disable a test. Build scripts and ambiguous
module paths prevent the checker from establishing eligibility. Hidden,
ignored, non-running, malformed and unproven examples retain the
commented-code check. Markers, workflow narration, comments, test skips
and suppressions are checked independently. The review report collects
these directives without invoking rustdoc.

## Diagnostics

| Rule | What to check |
| --- | --- |
| `marker` | Remove bare TODO, FIXME, HACK, XXX, WORKAROUND and DEPRECATED tokens, including Rust's placeholder macro. No issue or hold spelling is exempt. |
| `dead-code` | Remove commented statements. The check uses language syntax and also looks inside documented explanations. |
| `graffiti` | Keep pull request numbers, deliverable and scope identifiers, review rounds and session history out of source comments. |
| `comment` | Prefer names and types. Keep only required annotations, public documentation and brief local constraints. |
| `suppression` | A blanket disable, missing rule or missing reason fails. Even a justified suppression goes to independent review. |
| `skip` | Explicit test skips and ignores are reported for independent review. |

Use one line beginning with `Why:` for a non-obvious constraint, such as
`// Why: The OS may finish a read before the frame is complete.`
The limit is 120 characters after the comment delimiter. Use `SAFETY:`
for Rust safety obligations. Empty labels and generic commentary do not
qualify. A structured `Warrant:` in check or build code identifies what a
step enforces. The workflow warrant check handles YAML steps.

Use nonempty API documentation on public declarations. The checker
uses explicit exports for JavaScript and TypeScript and checks member
visibility. Keep file directives such as `@ts-check` before code.
Disabling coverage with Node directives or Rust attributes fails the
check and also appears in the review facts.

An exception must identify its rule and explain the constraint in prose.
Examples of the accepted syntax follow.

```text
import plugin  # noqa: F401 - Registers the loader hooks.
value = f()  # type: ignore[call-overload]  # The binding accepts descriptors.
#[expect(clippy::unused_self, reason = "Trait fixes the signature")]
// eslint-disable-next-line no-console -- The CLI prints its result here.
// @ts-expect-error TS2345: Exercise the invalid argument boundary.
```

The checker requires at least two words of explanation. Examples are
syntax illustrations. A reviewer must still verify that the annotation
is needed and the reason is accurate. No report grants merge authority.
