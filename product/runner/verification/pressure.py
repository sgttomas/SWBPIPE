"""Compare pressure sums from a clean earlier clone and an isolated moved tree."""

import argparse
from collections import Counter
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

EARLIER = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
HERE = Path(__file__).parent
SITES = (1203, 1204, 1303, 1315, 1515, 1591, 1617)
WRAPPER = "crate::pressure_sum::exact_sum"
KERNEL = "open_pipe_stress_frame_kernel::exact_sum::exact_rounded_sum"
NEW = "let mut accumulator = exact_sum::ExactAccumulator::new();"
LOOP = "for value in values {"
ADD = "accumulator.add(value).map_err(map_error)?;"
ROUND = "accumulator.round().map_err(map_error)"
BODY = """    fn map_error(error: exact_sum::SumError) -> SumError {
        match error {
            exact_sum::SumError::NonFinite => SumError::NonFinite,
            exact_sum::SumError::AccumulatorOverflow => SumError::AccumulatorOverflow,
            exact_sum::SumError::NonRepresentable => SumError::NonRepresentable,
        }
    }
    let mut accumulator = exact_sum::ExactAccumulator::new();
    for value in values {
        accumulator.add(value).map_err(map_error)?;
    }
    accumulator.round().map_err(map_error)
"""
EVENTS = """
thread_local! {
    static TRACE: std::cell::RefCell<Vec<(&'static str, u64)>> = const { std::cell::RefCell::new(Vec::new()) };
}
pub fn event(op: &'static str, bits: u64) {
    TRACE.with(|t| t.borrow_mut().push((op, bits)));
}
pub fn events() -> Vec<(&'static str, u64)> {
    TRACE.with(|t| std::mem::take(&mut *t.borrow_mut()))
}
"""


def once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected one occurrence of {old!r}")
    return text.replace(old, new)


def check_sites(original, candidate):
    lines = original.splitlines()
    actual = candidate.splitlines()
    if tuple(n for n, line in enumerate(lines, 1) if WRAPPER in line) != SITES:
        raise ValueError("unexpected original pressure callers")
    for n in SITES:
        if actual[n - 1] != lines[n - 1]:
            raise ValueError(f"pressure_runtime.rs:{n} must use the local pressure wrapper")
    extra = "\nuse open_pipe_stress_frame_kernel::open_pipe_stress_correct_norm;\n"
    if candidate.removesuffix(extra) != original:
        raise ValueError("unexpected pressure_runtime.rs change")


def check_sources(old, new):
    for root in (old, new):
        uses = {
            path.relative_to(root).as_posix(): count
            for path in root.rglob("*.rs")
            if (count := path.read_bytes().count(b"pressure_sum"))
        }
        if uses != {"lib.rs": 1, "pressure_runtime.rs": len(SITES), "case_state/thermal.rs": 1}:
            raise ValueError(f"unexpected pressure wrapper references under {root}: {uses}")
    original = (old / "pressure_sum.rs").read_text()
    start = original.index("    exact_sum::exact_rounded_sum(values)")
    end = original.index("}\n#[cfg(test)]", start)
    expected = once(original[:start], "`exact_sum::exact_rounded_sum`", "`exact_sum::ExactAccumulator`")
    if (new / "pressure_sum.rs").read_text() != expected + BODY + original[end:]:
        raise ValueError("pressure_sum.rs must use the local accumulator loop")
    thermal = Path("case_state/thermal.rs")
    if (new / thermal).read_bytes() != (old / thermal).read_bytes():
        raise ValueError("thermal pressure sum changed")
    check_sites((old / "pressure_runtime.rs").read_text(), (new / "pressure_runtime.rs").read_text())


def instrument(kernel, wrapper, inject=False):
    add = 'event("add", value.to_bits());'
    if inject:
        add += "if value == 2.0 { return Err(SumError::AccumulatorOverflow); }"
    for signature, code in (
        ("pub fn new() -> Self {", 'event("new", 0);'),
        ("pub fn add(&mut self, value: f64) -> Result<(), SumError> {", add),
        ("pub fn round(&self) -> Result<f64, SumError> {", 'event("round", 0);'),
    ):
        kernel = once(kernel, signature, signature + code)
    wrapper = once(wrapper, "pub(crate) fn exact_sum(", "fn observed_sum(")
    return kernel + EVENTS, wrapper + (HERE / "pressure_trace.rs").read_text()


def run_cases(directory, kernel, wrapper, *, inject=False, reject=None):
    (directory / "exact_sum.rs").write_text(kernel)
    (directory / "pressure_sum.rs").write_text(wrapper)
    args = ["--cfg", "inject"] if inject else []
    build = subprocess.run(["rustc", "--edition=2021", "pressure_cases.rs", "-o", "cases", *args],
                           cwd=directory, text=True, capture_output=True)
    if build.returncode:
        raise AssertionError(build.stderr)
    result = subprocess.run([directory / "cases"], cwd=directory, text=True, capture_output=True)
    if reject:
        if result.returncode != 101 or f"assertion `left == right` failed: pressure {reject}" not in result.stderr:
            raise AssertionError(f"expected pressure {reject} rejection\n{result.stderr}")
    elif result.returncode:
        raise AssertionError(result.stderr)
    return result.stdout.splitlines(), result.stderr.splitlines()


def controls(wrapper):
    yield "eager collection", once(wrapper, NEW, "let values: Vec<_> = values.into_iter().collect();" + NEW)
    manual = once(wrapper, LOOP, "let mut it = values.into_iter(); while let Some(value) = it.next() {")
    yield "extra poll after exhaustion", once(manual, ROUND, "let _ = it.next(); drop(it);" + ROUND)
    manual = once(manual, ROUND, "drop(it);" + ROUND)
    failure = "if let Err(e) = accumulator.add(value) { ACTION return Err(map_error(e)); }"
    yield "extra poll after failure", once(manual, ADD, failure.replace("ACTION", "let _ = it.next();"))
    yield "round after failure", once(wrapper, ADD, failure.replace("ACTION", "let _ = accumulator.round();"))
    yield "early rounding", once(wrapper, LOOP, "let _ = accumulator.round();" + LOOP)
    yield "repeated rounding", once(wrapper, ROUND, "let _ = accumulator.round();" + ROUND)
    yield "changed order", once(wrapper, LOOP, """
        let mut it = values.into_iter();
        if let Some(first) = it.next() {
            if let Some(second) = it.next() {
                accumulator.add(second).map_err(map_error)?;
            }
            accumulator.add(first).map_err(map_error)?;
        } else {
            drop(it);
            return accumulator.round().map_err(map_error);
        }
        for value in it {""")


def cases(kernel, wrapper, moved):
    with TemporaryDirectory() as temp:
        directory = Path(temp)
        shutil.copy(HERE / "pressure_cases.rs", directory)
        plain, _ = run_cases(directory, kernel, wrapper)
        recorded, trace = run_cases(directory, *instrument(kernel, wrapper, inject=True), inject=True)
        if plain != recorded[:-1] or len(trace) != len(recorded):
            raise AssertionError("plain and traced results differ")
        if moved:
            for label, changed in controls(wrapper):
                run_cases(directory, *instrument(kernel, changed), reject="order")
                print("Rejected", label, flush=True)
            for src, dst in (("NonFinite", "AccumulatorOverflow"), ("AccumulatorOverflow", "NonFinite"),
                             ("NonRepresentable", "NonFinite")):
                changed = once(wrapper, f"=> SumError::{src},", f"=> SumError::{dst},")
                if src == "AccumulatorOverflow":
                    run_cases(directory, *instrument(kernel, changed, inject=True), inject=True, reject="result")
                else:
                    run_cases(directory, kernel, changed, reject="result")
                print("Rejected changed mapping of", src, flush=True)
        return plain, trace


def solve(root, crate):
    cmd = ["cargo", "test", "--quiet", "--locked", "-j2", "--test", "pressure_elongation_on_path",
           "--test", "load_reference_state_runtime", "--", "--exact", "--nocapture", "--test-threads=1",
           "expansion_joint_with_tie_rod_is_bit_identical_when_included", "thermal_datum_ratio_secant_table_fixed_and_free"]
    env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"), CARGO_PROFILE_TEST_DEBUG="0")
    run = subprocess.run(cmd, cwd=crate, env=env, text=True, capture_output=True)
    if run.returncode or run.stdout.count("test result: ok. 1 passed") != 2:
        raise AssertionError(run.stdout + run.stderr)
    return [line for line in run.stderr.splitlines() if line.startswith("PRESSURE ")]


def calls(source, case_path, kernel_path, original_runtime, moved):
    with TemporaryDirectory() as temp:
        root = Path(temp)
        paths = ["product/crates", "product/app", "product/runner"] if moved else ["core"]
        for path in [*paths, "fixtures", "schemas"]:
            shutil.copytree(source / path, root / path, ignore=shutil.ignore_patterns("target", "node_modules"))
        if moved:
            for name in ("Cargo.toml", "Cargo.lock"):
                shutil.copy(source / "product" / name, root / "product" / name)
        crate = root / case_path
        runtime = crate / "src/pressure_runtime.rs"
        if moved:
            candidate = runtime.read_text()
            for n in (1515, 1617):
                site = original_runtime.splitlines()[n - 1]
                changed = once(candidate, site, site.replace(WRAPPER, KERNEL))
                runtime.write_text(changed)
                solve(root, crate)
                try:
                    check_sites(original_runtime, runtime.read_text())
                except ValueError as error:
                    if f"pressure_runtime.rs:{n} " not in str(error):
                        raise
                    print("Rejected kernel iteration at", n, "with passing solver tests", flush=True)
                else:
                    raise AssertionError(f"kernel iteration accepted at {n}")
            runtime.write_text(candidate)
        solve(root, crate)
        kernel = root / kernel_path
        wrapper = crate / "src/pressure_sum.rs"
        k, w = instrument(kernel.read_text(), wrapper.read_text())
        kernel.write_text(k)
        wrapper.write_text(w)
        trace = solve(root, crate)
        counts = Counter(row.split()[1] for row in trace)
        required = {f"pressure_runtime.rs:{n}" for n in SITES} | {"thermal.rs:157"}
        with_operands = {row.split()[1] for row in trace if '("poll",' in row}
        if set(counts) != required or with_operands != required:
            raise AssertionError(f"pressure callers {counts}, missing operands at {required - with_operands}")
        if not any("thermal.rs:157 chain=true" in row for row in trace):
            raise AssertionError("missing thermal chain")
        print("Moved" if moved else "Earlier", dict(counts), flush=True)
        return trace


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--wrapper-only", action="store_true", help="exercise this build, including overflow")
    parser.add_argument("--earlier", type=Path)
    parser.add_argument("--moved", type=Path)
    args = parser.parse_args()
    if args.wrapper_only:
        if args.earlier or args.moved:
            parser.error("use --wrapper-only without historical inputs")
        crates = HERE.parents[1] / "crates"
        kernel = (crates / "solver-kernel/src/exact_sum.rs").read_text()
        wrapper = (crates / "case-solving/src/pressure_sum.rs").read_text()
        cases(kernel, wrapper, False)
        return
    if not args.earlier or not args.moved:
        parser.error("the comparison needs --earlier and --moved")
    old, new = args.earlier.resolve(), args.moved.resolve()
    if subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=old, text=True).strip() != EARLIER:
        raise ValueError(f"earlier clone must be at {EARLIER}")
    subprocess.run(["git", "diff", "--quiet", "HEAD", "--", "core", "fixtures", "schemas"], cwd=old, check=True)
    if (new / "core").exists() or (new / "validation/benchmarks").exists():
        raise ValueError("moved tree must exclude core and validation/benchmarks")
    before = Path("core/product_physics")
    after = Path("product/crates/case-solving")
    old_kernel = Path("core/solver/frame_kernel/src/exact_sum.rs")
    new_kernel = Path("product/crates/solver-kernel/src/exact_sum.rs")
    if (old / old_kernel).read_bytes() != (new / new_kernel).read_bytes():
        raise ValueError("kernel accumulator changed")
    check_sources(old / before / "src", new / after / "src")
    runtime = (old / before / "src/pressure_runtime.rs").read_text()
    original = cases((old / old_kernel).read_text(), (old / before / "src/pressure_sum.rs").read_text(), False)
    candidate = cases((new / new_kernel).read_text(), (new / after / "src/pressure_sum.rs").read_text(), True)
    if original != candidate:
        raise AssertionError("pressure results or traces differ")
    print(f"Matched {len(original[0])} plain cases and {len(original[1])} traces including overflow", flush=True)
    earlier = calls(old, before, old_kernel, runtime, False)
    moved = calls(new, after, new_kernel, runtime, True)
    for i, (left, right) in enumerate(zip(earlier, moved, strict=True), 1):
        if left != right:
            raise AssertionError(f"pressure call {i} differs\n{left}\n{right}")
    print(f"Matched all {len(earlier)} solver pressure calls")


if __name__ == "__main__":
    main()
