"""Desktop bootstrap assets, static storage and executable registration calls."""
from pathlib import Path
from struct import pack
import subprocess
from zlib import compress, crc32

import pytest

from product.checks import assurance
from product.checks.test_assurance import source


PAGE = b'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>App</title></head>
<body><main><h1>App</h1><p>Ready.</p></main></body></html>'''


def classify(path, data, mode="100644"):
    return assurance.product_source("product/app/" + path, {"app"}, set(), data=data, mode=mode)


def test_inert_markup_is_checked_on_the_committed_bytes():
    assert classify("bootstrap/index.html", PAGE) is None
    for text in (b'<script>run()</script>', b'<scrIPt type="module" src="m.js"></script>',
                 b'<body onload=run()>', b'<a href="javascript:run()">', b'<img src="//other">',
                 b'<iframe srcdoc="x">', b'<svg onload="run()"/>', b'<meta http-equiv="refresh">',
                 b'<body hidden><script>', b'<<script>', b'<!--', b'\0', b'<', b'\xff'):
        with pytest.raises(ValueError, match="app/bootstrap/index.html"):
            classify("bootstrap/index.html", PAGE.replace(b"Ready.", text))
    for mode in ("100755", "120000", "160000"):
        with pytest.raises(ValueError):
            classify("bootstrap/index.html", PAGE, mode)
    with pytest.raises(ValueError):
        classify("bootstrap/index.html", None)


def chunk(kind, data):
    return pack(">I", len(data)) + kind + data + pack(">I", crc32(kind + data))


def icon(kind, data):
    return pack(">4sI", kind, len(data) + 8) + data


def test_an_icon_must_be_a_bounded_container_of_pngs():
    png = (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', pack(">II5B", 1, 1, 8, 6, 0, 0, 0))
           + chunk(b'IDAT', compress(bytes(5))) + chunk(b'IEND', b''))
    item = icon(b'ic07', png)
    valid = icon(b'icns', item + icon(b'ic08', png))
    assert classify("icons/app.icns", valid) is None
    for content in (b'', b'run();', valid[:-1], valid + b'x', icon(b'icns', b'junk'),
                    icon(b'icns', item + b'x'), icon(b'icns', icon(b'code', png)),
                    icon(b'icns', item + b'ic08' + bytes(4)), icon(b'icns', item[:-1]),
                    *(icon(b'icns', icon(b'ic07', body)) for body in (
                        b'no PNG', png[:8], png[:8] + png[33:], png[:-12], png + b'run();',
                        png[:-1] + b'x', png[:8] + b'\xff' * 4 + png[12:],
                        png[:33] + png[-12:], png[:33] + chunk(b'\xff\xff\xff\xff', b'') + png[33:]))):
        with pytest.raises(ValueError):
            classify("icons/app.icns", content)


def test_startup_is_instrumented_at_its_original_source_locations(tmp_path):
    program = """fn launch() -> usize {
    let context = ::tauri::generate_context!();
    let handlers = ::tauri::generate_handler![
        hook::ready,
        hook::finished,
    ];
    context + handlers()
}
"""
    unit = source(tmp_path, "entry.rs", program)
    assert {2, 3, 4, 5, 7} <= unit.lines
    assert any(m.line == 7 and m.replacement == b'-' for m in unit.mutants)
    unit.folder.mkdir()
    support = b"""
extern crate self as tauri;
#[macro_export] macro_rules! generate_context { () => { 10 } }
#[macro_export] macro_rules! generate_handler {
    ($a:path, $b:path,) => { || $a() + $b() }
}
mod hook { pub fn ready()->usize{ 3 } pub fn finished()->usize{ 8 } }
fn main(){ assert_eq!(launch(), 21); }
"""
    exe = tmp_path / "startup"
    subprocess.run(["rustc", "--edition=2024", "-", "-o", exe],
                   input=unit.instrument() + support, check=True)
    subprocess.run([exe], check=True)
    assert not assurance.coverage(unit)


def test_only_constant_thread_cells_are_static(tmp_path):
    code = """::std::thread_local! {
    static ACTIVE: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<u64> = const { Cell::new(0) };
}
fn get() -> u64 { COUNT.with(Cell::get) + 1 }"""
    unit = source(tmp_path, "count.rs", code)
    assert unit.lines == {5}
    assert {m.line for m in unit.mutants} == {5}


@pytest.mark.parametrize("invocation", [
    'tauri::generate_context!()', 'other::generate_handler![hook::read]',
    '::tauri::generate_context!("a.json")', '::tauri::generate_context!(side_effect())',
    '::tauri::generate_handler![]', '::tauri::generate_handler![f, g()]',
    '::tauri::generate_handler![if cond { read } else { save }]',
    '::tauri::generate_handler![read, register!()]',
    '::std::thread_local! { static X: Cell<i64> = Cell::new(call()); }',
    '::std::thread_local! { static X: Cell<i64> = const { Cell::new(1 + 1) }; }',
    '::std::thread_local! { static X: Cell<i64> = const { Cell::new(1) }; hide!(); }',
])
def test_unmeasured_macro_arguments_still_stop_the_run(tmp_path, invocation):
    with pytest.raises(ValueError, match="unsupported unexpanded macro"):
        source(tmp_path, "entry.rs", "fn init(){ let _ = " + invocation + "; }")


def compile_and_run(tmp_path, code, *options):
    executable = tmp_path / "gated"
    subprocess.run(["rustc", "--edition=2024", *options, "-", "-o", executable], input=code, check=True)
    return subprocess.run([executable], capture_output=True)


def test_compiled_out_statements_keep_their_gates_and_receive_no_hits(tmp_path):
    program = """fn main() {
    #[cfg(not(live))]
    let value = 7;
    #[cfg(live)]
    // There is no function to call in the default build.
    #[cfg_attr(live, cfg(second))]
    let value = supplied();
    assert_eq!(value, 7);
}
#[cfg(all(live, second))]
fn supplied() -> i32 { 7 }"""
    unit = source(tmp_path, "entry.rs", program)
    unit.folder.mkdir()
    assert compile_and_run(tmp_path, unit.instrument()).returncode == 0
    omitted = assurance.coverage(unit)
    covered = {program.splitlines()[p.line - 1].strip() for p in unit.probes
               if (unit.folder / str(p.key)).exists()}
    assert omitted and "let value = supplied();" not in covered
    assert "let value = 7;" in covered
    assert compile_and_run(tmp_path, unit.instrument(), "--cfg", "live", "--cfg", "second").returncode == 0
    assert not assurance.coverage(unit)


def test_a_conditional_interruption_cannot_trigger_in_the_other_build(tmp_path):
    program = """#[cfg(live)]
fn supplied() {}
fn main() {
    #[cfg(live)]
    supplied();
}"""
    unit = source(tmp_path, "entry.rs", program, [5])
    [fault] = unit.mutants
    assert fault.interruption
    altered = fault.apply(unit.data)
    assert compile_and_run(tmp_path, altered).returncode == 0
    on = compile_and_run(tmp_path, altered, "--cfg", "live")
    assert on.returncode and b"interrupted" in on.stderr


def test_disabled_let_else_does_not_supply_the_missing_successful_match(tmp_path):
    program = """fn main() {
    #[cfg(live)]
    let Some(_value) = supplied() else { return; };
}
#[cfg(live)]
fn supplied() -> Option<u8> { None }"""
    unit = source(tmp_path, "entry.rs", program, [3])
    unit.folder.mkdir()
    assert compile_and_run(tmp_path, unit.instrument()).returncode == 0
    assert list(unit.folder.iterdir()) == []
    assert compile_and_run(tmp_path, unit.instrument(), "--cfg", "live").returncode == 0
    assert assurance.coverage(unit) == [assurance.Issue("branch", "entry.rs:3 let matched")]


@pytest.mark.parametrize("guard,disabled", [
    ("#[r#cfg(second)]", []),
    ("#[cfg(live)] #[r#cfg_attr(live, cfg(second))]", ["--cfg", "live"]),
    ("#[cfg_attr(live, r#cfg_attr(any(test,live), r#cfg(second),),)]", ["--cfg", "live"]),
])
def test_raw_and_nested_configuration_gate_both_kinds_of_probe(tmp_path, guard, disabled):
    program = f"""fn supplied() {{}}
fn main() {{
    {guard}
    supplied();
}}"""
    unit = source(tmp_path, "entry.rs", program, [4])
    unit.folder.mkdir()
    [fault] = unit.mutants
    assert fault.interruption
    assert compile_and_run(tmp_path, unit.instrument(), *disabled).returncode == 0
    assert list(unit.folder.iterdir()) == []
    assert compile_and_run(tmp_path, fault.apply(unit.data), *disabled).returncode == 0
    enabled = ["--cfg", "live", "--cfg", "second"]
    assert compile_and_run(tmp_path, unit.instrument(), *enabled).returncode == 0
    assert not assurance.coverage(unit)
    assert b"interrupted" in compile_and_run(tmp_path, fault.apply(unit.data), *enabled).stderr


def test_configuration_copies_no_lint_expectations_to_extra_statements(tmp_path):
    program = """#![deny(unfulfilled_lint_expectations)]
fn supplied() -> i32 { 7 }
fn main() {
    #[cfg_attr(live, expect(unused_variables, reason = "fixture"))]
    let a = supplied();
    #[cfg_attr(live, cfg(second), expect(unused_variables))]
    let b = supplied();
    #[cfg_attr(live, cfg_attr(all(), cfg(second), expect(unused_variables)))]
    let c = supplied();
}"""
    unit = source(tmp_path, "entry.rs", program, [5, 7, 9])
    unit.folder.mkdir()
    enabled = ["--cfg", "live", "--cfg", "second"]
    assert compile_and_run(tmp_path, unit.data, *enabled).returncode == 0
    assert compile_and_run(tmp_path, unit.instrument(), *enabled).returncode == 0
    assert not assurance.coverage(unit)
    [fault] = unit.mutants
    assert fault.interruption
    assert b"interrupted" in compile_and_run(tmp_path, fault.apply(unit.data), *enabled).stderr


def test_a_block_label_is_not_a_statement_in_front_of_the_block(tmp_path):
    program = """#[cfg(live)]
fn supplied() {}
fn main() {
    #[cfg(live)]
    'blk: {
        supplied();
        break 'blk;
    }
}"""
    unit = source(tmp_path, "entry.rs", program, [5, 6, 7])
    unit.folder.mkdir()
    [fault] = unit.mutants
    assert fault.interruption
    assert compile_and_run(tmp_path, unit.instrument()).returncode == 0
    assert list(unit.folder.iterdir()) == []
    assert compile_and_run(tmp_path, fault.apply(unit.data)).returncode == 0
    assert compile_and_run(tmp_path, unit.instrument(), "--cfg", "live").returncode == 0
    assert not assurance.coverage(unit)
    assert b"interrupted" in compile_and_run(tmp_path, fault.apply(unit.data), "--cfg", "live").stderr


def test_real_cargo_default_build_cannot_stand_in_for_the_enabled_code(tmp_path):
    from product.checks.test_assurance_trials import commit, seed

    seed(Path(__file__).resolve().parents[2], tmp_path)
    unit = tmp_path / "product/crates/units"
    with (unit / "Cargo.toml").open("a") as file:
        file.write("\n[features]\ndesktop = []\n")
    file = unit / "src/lib.rs"
    before = """#![deny(unfulfilled_lint_expectations)]
fn supplied() -> Option<u8> { None }
pub fn entry() {
}
pub fn called_in_default() {
}
#[test]
fn example() {
    entry();
    #[cfg(not(feature = "desktop"))]
    called_in_default();
}
"""
    file.write_text(before)
    base = commit(tmp_path)
    file.write_text(before.replace("fn entry() {", """fn entry() {
    #[cfg_attr(feature = "desktop", expect(unused_variables, reason = "fixture"))]
    let sample = supplied();
    #[cfg(feature = "desktop")]
    let Some(_item) = supplied() else { return; };""").replace(
        "fn called_in_default() {", """fn called_in_default() {
    #[r#cfg(feature = "desktop")]
    'only: { supplied(); break 'only; }"""))
    report, issues = assurance.assess(tmp_path, "local", base, commit(tmp_path))
    assert report["interruptions"] == 2 and report["interrupted"] == 1
    assert any(i.kind == "branch" and "let matched" in i.site for i in issues)
    assert not any(i.kind == "branch" and "let else" in i.site for i in issues)
    assert any(i.kind == "line" and ":11 " in i.site for i in issues)
    assert any(i.kind == "interruption-survivor" and ":11:" in i.site for i in issues)
