"""Compare source recovery and kernel hint work in two disposable test trees."""

import argparse
import filecmp
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

EARLIER = "a47e75ffc95ea9b33458f3a2d47c8d9e4ffa95e1"
GATE = "source_negated_rows_equal_the_long_evaluation"
HERE = Path(__file__).parent
CAP = 64_000_000


def require(condition, detail):
    if not condition:
        raise AssertionError(detail)


def replace(source, old, new, count=1):
    require(source.count(old) == count, f"expected {count} occurrence(s) of {old!r}")
    return source.replace(old, new)


def section(text, start, end):
    i = text.index(start)
    return text[i:text.index(end, i) + len(end)]


class Tree:
    def __init__(self, root, moved):
        self.root = root
        self.moved = moved
        self.physics = root / ("product/crates/case-solving" if moved else "core/product_physics")
        self.kernel = root / ("product/crates/solver-kernel" if moved else "core/solver/frame_kernel")
        self.boundary = self.kernel / "src/structural/exact_boundary"
        self.helper = self.boundary / "functionals.rs"
        self.source = self.physics / "src/source_recovery.rs"
        self.gate = self.physics / "src/source_recovery/ra_gating_tests.rs"
        self.meter = self.boundary / "metered_tests.rs"
        self.env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"), CARGO_BUILD_JOBS="3",
                        CARGO_PROFILE_TEST_DEBUG="0", CARGO_INCREMENTAL="1")

    def build(self, unit):
        args = ["cargo", "test", "--no-run", "--lib", "--quiet", "--locked", "--offline", "--message-format=json"]
        run = subprocess.run(args, cwd=unit, env=self.env, stdout=subprocess.PIPE, text=True)
        messages = [json.loads(line) for line in run.stdout.splitlines()]
        for message in messages:
            if message["reason"] == "compiler-message" and message["message"]["level"] == "error":
                print(message["message"]["rendered"])
        run.check_returncode()
        exe, = [m["executable"] for m in messages if m.get("executable")]
        return exe

    def drivers(self):
        adapter = (HERE / "hints_adapter.rs").read_text()
        hook = "let Some(gate) = gate(raw, *mode) else { continue };"
        code = replace(self.gate.read_text(), hook, '''check_adapter(label, raw, *mode);
        let Some(gate) = gate(raw, *mode) else { println!("NO PLAN"); continue };
        println!("GATED");''')
        self.gate.write_text(code + adapter)
        source = self.source.read_text()
        stations = section(source, "const STATIONS:", "];")
        driver = (HERE / "hints_kernel.rs").read_text()
        if self.moved:
            rule = """fn rule(nodal_start: usize) -> HintRule<'static> {
                HintRule::MemberRows { nodal_start, stations: &STATIONS }
            }"""
            probe = "rule(n).hint(i)"
        else:
            original = section(source, "fn hint(&self,", "\n    }")
            rule = "struct Rows { nodal_start: usize }\nimpl Rows {" + original + """}
            fn rule(nodal_start: usize) -> impl Fn(usize) -> Option<u32> {
                move |i| Rows { nodal_start }.hint(i)
            }"""
            probe = "rule(n)(i)"
            driver = driver.replace("then_some(", "then_some(&")
        with self.meter.open("a") as meter:
            meter.write(f"\n{stations}\n{rule}\n{driver}")
        with self.helper.open("a") as helper:
            helper.write("\n#[cfg(test)] mod edges { use super::*;\n" + stations + rule + """
            #[test] fn hint_edges() {
                let at = |i, n| PROBE;
                assert_eq!(at(96, 84), None, "nonmember");
                assert_eq!(at(6, 84), None, "member end");
                assert_eq!(at(12, 12), None, "cutoff");
                assert_eq!(at(12, 13), Some(0));
                let base = u32::MAX as usize / 42 * 42;
                assert_eq!(at(base + 15, usize::MAX), Some(u32::MAX));
                assert_eq!(at(base + 16, usize::MAX), None);
            }}
            """.replace("PROBE", probe))

    def instrument(self):
        ledger = self.boundary.with_suffix(".rs")
        code = replace(ledger.read_text(), "pub mod functionals;", """
        thread_local! {
            static TRACE: std::cell::RefCell<std::io::BufWriter<std::fs::File>> =
                std::cell::RefCell::new(std::io::BufWriter::new(
                    std::fs::File::create(std::env::var("TRACE").unwrap()).unwrap()));
        }
        macro_rules! event {
            ($($t:tt)*) => {{
                use std::io::Write;
                TRACE.with(|f| writeln!(f.borrow_mut(), $($t)*).unwrap());
            }}
        }
        pub mod functionals;""")
        for accepted, marker in [("false", "-"), ("true", "+")]:
            line = "#[cfg(test)]\n        " + ("    " if marker == "-" else "")
            line += f"metered_tests::trace::charge(n, {accepted});"
            code = replace(code, line, 'event!("' + marker + ' {n} {}", self.used);\n' + line)
        ledger.write_text(code)
        text = self.helper.read_text()
        mapper = "|index| rule.hint(index)" if self.moved else "rule"
        call = "rule.hint(i)" if self.moved else "rule(i)"
        text = replace(text, "w.charge(count.saturating_mul(2))?;",
                       'event!("START {} {count}", w.used);\n    w.charge(count.saturating_mul(2))?;')
        text = replace(text, f"Ok((0..count).map({mapper}).collect())", """
            let stored: Vec<_> = (0..count).map(|i| {
                let value = CALL;
                event!("EVAL {i} {value:?}");
                value
            }).inspect(|v| event!("STORE {v:?}")).collect();
            event!("STORED {stored:?}");
            Ok(stored)""".replace("CALL", call))
        for row in ["Negated", "Long { b2_skipped: ra.skipped() }"]:
            line = f"exact_operation_count::row(exact_operation_count::RowPath::{row});"
            text = replace(text, line, line + ' event!("ROW {index} {}", ' + str(row == "Negated").lower() + ');')
        self.helper.write_text(text)


def run(exe, test, trace, mode="normal", cap=CAP):
    env = dict(os.environ, SCENARIO=mode, CAP=str(cap), TRACE=str(trace))
    run = subprocess.run([exe, "--nocapture", test], capture_output=True, text=True, env=env)
    require(run.returncode == 0 and "1 passed" in run.stdout, (test, mode, cap, run.stderr[-1500:]))
    return run.stdout.split("test result:")[0]


RULE = """fn hint_rule(&self) -> exact::functionals::HintRule<'_> {
        exact::functionals::HintRule::MemberRows {
            nodal_start: self.nodal_start,
            stations: &STATIONS,
        }
    }"""
DATA = """#[derive(Clone, Copy)]
pub enum HintRule<'h> {
    MemberRows { nodal_start: usize, stations: &'h [f64; 5] },
    #[cfg(test)]
    Explicit(&'h [Option<u32>]),
}"""
CALLBACK = "&|index| source.hint(index)"
CALL = "source.hint_rule()"


def boundary(earlier, moved):
    old, new = earlier.helper.read_text(), moved.helper.read_text()
    adapter, current = earlier.source.read_text(), moved.source.read_text()
    for entry, caller in (("new_with_hints", "pub(super) fn solve("), ("replay_against", "pub fn replay_against(")):
        start = f"pub fn {entry}("
        signature = section(old, start, " {")
        require(section(new, start, " {") == signature, f"{entry} signature")
        expected = replace(section(adapter, caller, "\n}"), CALLBACK, CALL)
        require(section(current, caller, "\n}") == expected, f"{entry} site")
    require(RULE in current and current.count(CALL) == 2, "current source rule")
    require(section(current, "const STATIONS:", "];") == section(adapter, "const STATIONS:", "];"), "stations")
    require(DATA in new, "explicit hints must be test-only")
    body = section(adapter, "const MEMBER_ROWS: usize", "\n    }").removesuffix("\n    }")
    body = body.replace("const MEMBER_ROWS: usize", "let member_rows").replace("MEMBER_ROWS", "member_rows")
    body = body.replace("self.nodal_start", "nodal_start").replace("STATIONS", "stations")
    body = replace(body, " || row < 12", "")
    body = replace(body, "(row - 12)", "row.checked_sub(12)?")
    rule = DATA + """
impl HintRule<'_> {
    fn hint(self, index: usize) -> Option<u32> {
        match self {
            Self::MemberRows { nodal_start, stations } => {
                BODY
            }
            #[cfg(test)]
            Self::Explicit(hints) => hints[index],
        }
    }
}""".replace("BODY", body.replace("\n", "\n        "))
    expected = replace(old, "pub type HintRule<'h> = &'h dyn Fn(usize) -> Option<u32>;", rule)
    expected = replace(expected, "mod shortcut_tests;", "mod shortcut_tests;\n#[cfg(test)]\nmod hint_rows;")
    require(replace(expected, ".map(rule)", ".map(|index| rule.hint(index))") == new, "kernel hint plumbing")
    shortcut = "functionals/shortcut_tests.rs"
    for before, after, was, now, count in [
        (earlier.gate, moved.gate, CALLBACK, CALL, 2),
        (earlier.boundary / shortcut, moved.boundary / shortcut, "&|i| hints[i]", "HintRule::Explicit(hints)", 1),
        (earlier.meter, moved.meter, """let rule = |i: usize| hints[i];
    let rule: Option<HintRule<'_>> = (!hints.is_empty()).then_some(&rule);""",
         "let rule = (!hints.is_empty()).then_some(HintRule::Explicit(hints));", 1),
    ]:
        require(replace(before.read_text(), was, now, count) == after.read_text(), after)


def reject(check, reason):
    try:
        check()
    except AssertionError as error:
        require(reason in str(error), (reason, error))
    else:
        raise AssertionError(f"missed {reason}")


def check_sites(earlier, moved):
    boundary(earlier, moved)
    helper, source = moved.helper.read_text(), moved.source.read_text()
    original = section(earlier.source.read_text(), "fn hint(&self,", "\n    }")
    for entry, argument, site in [
        ("new_with_hints", "rule: HintRule<'_>", ", source.hint_rule(),"),
        ("replay_against", "expected_hints: Option<HintRule<'_>>", "Some(source.hint_rule())")
    ]:
        signature = section(helper, f"pub fn {entry}(", " {")
        for kind in ("&dyn", "impl"):
            mutated = replace(signature, argument, argument.replace("HintRule<'_>", kind + " Fn(usize) -> Option<u32>"))
            code = replace(helper, signature, mutated)
            if entry == "new_with_hints":
                body = section(helper, "budget.run(AttemptStage::Plan,", "\n    }")
                body = body.replace("match rule {", "match Some(rule) {").replace("build_hints(rule, ", "reverse(rule, ")
                code = replace(code, "Self::plan(context, descriptors, Some(rule), budget)\n    }", body)
            count = "descriptors" if entry == "new_with_hints" else "expected_descriptors"
            call = ("reverse" if entry == "new_with_hints" else "build_hints") + f"(rule, {count}.len(), w)?"
            code = replace(code, call, """{
                w.charge(COUNT.len().saturating_mul(2))?;
                (0..COUNT.len()).map(rule).collect()
            }""".replace("COUNT", count))
            moved.helper.write_text(code)
            bound = CALLBACK if kind == "&dyn" else CALLBACK[1:]
            moved.source.write_text(replace(source, site, site.replace(CALL, bound)).replace(RULE, RULE + original))
            subprocess.run(["cargo", "check", "--lib", "--quiet", "--locked", "--offline"],
                           cwd=moved.physics, env=moved.env, check=True, stderr=subprocess.PIPE, text=True)
            reject(lambda: boundary(earlier, moved), entry + " signature")
            moved.helper.write_text(helper)
            reject(lambda: boundary(earlier, moved), entry + " site")
        moved.source.write_text(replace(source, site, site.replace(CALL, "HintRule::Explicit(&hints)")))
        reject(lambda: boundary(earlier, moved), entry + " site")
        moved.source.write_text(source)
    moved.helper.write_text(helper.replace("#[cfg(test)]", ""))
    reject(lambda: boundary(earlier, moved), "explicit hints")
    moved.helper.write_text(helper)
    boundary(earlier, moved)


def confinement(tree):
    source = tree.helper.read_text()
    tree.helper.write_text(source + "\nfn access() { let _ = HintRule::Explicit(&[]); }\n")
    outcome = subprocess.run(["cargo", "check", "--lib", "--locked", "--offline"],
                             cwd=tree.kernel, env=tree.env, text=True, capture_output=True)
    tree.helper.write_text(source)
    require(outcome.returncode and re.search(r"error\[E0599\].*Explicit.*HintRule", outcome.stderr),
            "production access to explicit hints was not refused as expected")


def candidates():
    for start in (0, 42):
        yield from ["None"] * 12
        for _ in range(5):
            for component in range(6):
                yield f"Some({start + component})"
    yield from ["None"] * 18


def check_trace(lines, mode, denied=False):
    starts = [i for i, line in enumerate(lines) if line.startswith("START ")]
    attempts = 0 if mode == "none" else 1 if mode in ("source", "order", "Plan") else 2
    require(len(starts) == attempts, f"{mode} hint attempts")
    limits = []
    for entry, i in enumerate(starts):
        _, spent, count = lines[i].split()
        spent, count = int(spent), int(count)
        require(spent > 0 and count == (0 if mode == "empty" else 102), "descriptor count")
        limits.append(spent + 2 * count)
        if denied and i == starts[-1]:
            require(lines[i+1] == f"- {count * 2} {spent}", "rejected charge")
            require(not any(s.startswith(("EVAL", "STORE")) for s in lines[i+1:]), "work on denial")
            continue
        require(lines[i+1] == f"+ {count * 2} {limits[-1]}", "charge before evaluation")
        values = list(candidates())[:count]
        if mode == "current" and entry == 1:
            values[83] = "None"
        if mode == "absent":
            values = ["None"] * count
        for j, value in enumerate(values):
            require(lines[i+2+2*j:i+4+2*j] == [f"EVAL {j} {value}", f"STORE {value}"], f"{entry} candidate {j}")
        require(lines[i+2+2*count] == f"STORED [{', '.join(values)}]", "stored order")
    return limits


def compare_kernel(trees, mode="normal", cap=CAP):
    observations = []
    for tree in trees:
        trace = tree.root / "events"
        plain = run(tree.root / "plain", "hint_probe", trace, mode, cap)
        traced = run(tree.traced, "hint_probe", trace, mode, cap)
        require(plain == traced, f"{mode} instrumentation changed results")
        observations.append((plain, trace.read_text().splitlines()))
    require(observations[0] == observations[1], f"{mode} limit {cap} changed results or work")
    return observations[0]


def kernel_cases(trees):
    output, events = compare_kernel(trees)
    require("Ok(())" in output, "positive case")
    limits = check_trace(events, "normal")
    for mode in ("none", "empty", "absent", "mismatch", "current", "source", "order"):
        out, lines = compare_kernel(trees, mode)
        reason = {"source": "source", "order": "plan"}.get(mode)
        if reason:
            require("END Replay" in out and f"functional expected {reason} binding" in out, mode)
        else:
            require("Ok(())" in out, mode)
        check_trace(lines, mode)
    for stage, limit in zip(("Plan", "Replay"), limits):
        for denied in (False, True):
            out, lines = compare_kernel(trees, cap=limit - denied)
            attempts = check_trace(lines, stage, denied)
            require(attempts[-1] == limit and "Err(Budget)" in out, stage)
            if denied:
                require(f"END {stage}" in out and "rejected: 204" in out, "denial stage")
    print(f"102 descriptors, plan/replay caps {limits}, denials, bindings, fallback and current replay passed")


def controls(tree):
    good = tree.helper.read_text()
    charge = "w.charge(count.saturating_mul(2))?;"
    late = replace(good, charge, "").replace('event!("STORED', charge + ' event!("STORED')
    reuse = replace(good, "let hints = match rule {", """
        if let Some(HintRule::MemberRows { nodal_start, .. }) = rule { SAVED.set(nodal_start); }
        let hints = match rule {""")
    reuse += "\nthread_local! {static SAVED: std::cell::Cell<usize> = std::cell::Cell::new(0);}\n"
    reuse = replace(reuse, "let expected_hints = match expected_hints {", """
        let expected_hints = match expected_hints.map(|r| match r {
            HintRule::MemberRows { stations, .. } => HintRule::MemberRows { stations, nodal_start: SAVED.get() },
            other => other,
        }) {""")
    for reason, code in [
        ("nonmember", replace(good, "if index >= nodal_start {\n                    return None;\n                }", "")),
        ("member end", replace(good, "row.checked_sub(12)?", "row")),
        ("cutoff", replace(good, "index >= nodal_start", "index > nodal_start")),
        ("0 candidate 17", replace(good, "row.checked_sub(12)? % 6", "row.checked_sub(12)? % 5")),
        ("charge before evaluation", replace(good, charge, "")),
        ("charge before evaluation", late),
        ("1 candidate 83", reuse),
    ]:
        tree.helper.write_text(code)
        exe = tree.build(tree.kernel)
        trace = tree.root / "mutant"
        if reason in ("nonmember", "member end", "cutoff"):
            reject(lambda: run(exe, "hint_edges", trace), reason)
        else:
            mode = "current" if code == reuse else "normal"
            run(exe, "hint_probe", trace, mode)
            reject(lambda: check_trace(trace.read_text().splitlines(), mode), reason)
    print("Detected omitted and off-by-one guards, wrong component, dropped and delayed charges, reused plan data")


def adapter(tree):
    tree.drivers()
    shutil.copy(tree.build(tree.kernel), tree.root / "plain")
    run(tree.root / "plain", "hint_edges", tree.root / "unused")
    plain = run(tree.build(tree.physics), GATE, tree.root / "unused")
    tree.instrument()
    tree.traced = tree.build(tree.kernel)
    events = tree.root / "adapter"
    traced = run(tree.build(tree.physics), GATE, events)
    require(plain == traced, "adapter results changed with instrumentation")
    pairs = plain.split("PAIR ")[1:]
    identities = {pair.partition("\n")[0] for pair in pairs}
    require(len(identities) == len(pairs) == 352 and plain.count("GATED") == 86, "gate population")
    for pair in pairs:
        require(("GATED" in pair and "REPLAY Ok(())" in pair) or
                ("NO PLAN" in pair and ("INPUT " in pair or "DECLINE " in pair)), pair[:100])
    require(events.read_bytes().count(b"START ") == 3 * 86, "plan, replay and gate builds")
    return plain


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--earlier", type=Path, required=True)
    parser.add_argument("--moved", type=Path, required=True)
    args = parser.parse_args()
    git = ["git", "-C", args.earlier]
    require(subprocess.check_output(git + ["rev-parse", "HEAD"], text=True).strip() == EARLIER, EARLIER)
    require(not subprocess.check_output(git + ["status", "--porcelain"]), "use a clean earlier clone")
    for path in ("core", "validation/benchmarks"):
        require(not os.path.lexists(args.moved / path), f"isolate moved tree without {path}")
    with tempfile.TemporaryDirectory() as temp:
        ignore = shutil.ignore_patterns(".git", "node_modules", "target", "__pycache__", ".venv")
        earlier = Tree(shutil.copytree(args.earlier, Path(temp) / "earlier", ignore=ignore), False)
        moved = Tree(shutil.copytree(args.moved, Path(temp) / "moved", ignore=ignore), True)
        check_sites(earlier, moved)
        confinement(moved)
        print("Plan and replay data boundaries and test-only inputs checked", flush=True)
        require(adapter(earlier) == adapter(moved), "request, mode, outcome, paths or ledger changed")
        require(filecmp.cmp(earlier.root / "adapter", moved.root / "adapter", shallow=False), "adapter work changed")
        print("352 pairs, 86 plans and replays, 266 declines, identical results and ordered work", flush=True)
        kernel_cases((earlier, moved))
        controls(moved)


if __name__ == "__main__":
    main()
