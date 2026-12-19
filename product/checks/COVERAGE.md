# Coverage for independent review

Use the compiler and runtime to find behaviour worth examining. Compare
the report with the actual change and the tests selected for it. Coverage
alone neither accepts nor rejects a change. If the report is unavailable,
say which evidence is missing and examine the behaviour directly. Keep the
reports outside Git. Never carry a previous report forward to a new head.

## Prepare the comparison

Start at the repository root. Use the target branch and exact reviewed
head. For a push, use its before commit instead of a merge base. These
examples use the units library and a shell session test. Substitute the
package, features and compiled test paths relevant to the change.

```sh
set -eu
base=$(git merge-base origin/main HEAD)
head=$(git rev-parse HEAD)
out=$(mktemp -d)
git clone --quiet --local --no-checkout . "$out/source"
cd "$out/source"
git checkout --quiet --detach "$head"
printf 'Comparison %s to %s in %s\n' "$base" "$head" "$out"
git diff --no-renames --unified=0 "$base" "$head" -- product
cd product
```

## Rust

Use the workspace toolchain with its matching LLVM tools and an available
`cargo-llvm-cov`. Check the test summary before reading the report. Use a
fresh target directory so an earlier run cannot supply counts.

```sh
rustc --version
cargo llvm-cov --version
CARGO_TARGET_DIR="$out/target" cargo llvm-cov --locked \
    --package open_pipe_stress_units --lib --text --output-path "$out/units.txt"
```

Read the annotated source in `units.txt`. A zero beside an executable
line with a count differs from the absence of a count. Optimisation,
macros, generics, conditional compilation and the chosen feature set can
hide or combine regions. A line count cannot establish both outcomes
of a condition. Report branch coverage only when the tool measured it.

## Window

From the same `product` directory, build the locked workspace and exercise
the emitted JavaScript with the supported Node runtime.

```sh
node --version
npm ci --ignore-scripts --no-audit --no-fund
node node_modules/typescript/bin/tsc --build --force window/shell
(
    cd window/shell
    node --enable-source-maps --experimental-test-coverage --test \
        --test-reporter=spec dist/src/session.test.js > "$out/session.txt"
)
git status --porcelain
```

Check which test files ran, including failures or skips. Read the V8
line, branch and function observations in `session.txt`. Without source
maps these are JavaScript locations. Compare the generated code with
the TypeScript change and identify any unmapped location. Unloaded files
can disappear from the report. They have no measurement.

## Use the results

Compare the changed files and lines with the reported locations. Identify
the commands, revisions, tool versions, relevant gaps and limits in the
review. Treat missing tools, a failed measurement, an empty test run,
a mismatched revision or a report outside the fresh directory as unavailable.
A failed required test still blocks. Keep the normal workspace, installed
application and independent numerical comparisons intact.

Look for an assertion that would distinguish a plausible wrong answer.
For example, a call on the boundary of an allowed range can execute a
comparison and still miss rejection at equality. In a disposable copy
try changing just that boundary. If the test still passes, check the
returned value and the state left behind. Restore the source and rerun
the test. A compile failure or timeout does not demonstrate detection.
Targeted experiments are optional. A reproduced defect needs a regression
test, and an unmet criterion blocks the change even at full coverage.
