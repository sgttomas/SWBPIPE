"""DEL-01-03 VER-006. Compile disposable sources, never the solver."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

from product.checks import calls, departures, order, structure


class Calls(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Compile the checker once. Each trial builds fresh Cargo targets.
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        env = dict(os.environ, RUSTUP_TOOLCHAIN="1.97.1", CARGO_NET_OFFLINE="true")
        env.pop("RUSTC_BOOTSTRAP", None)
        wrapper = calls._compile(Path(tmp.name).resolve(), env)
        patch = mock.patch.object(calls, "_compile", return_value=wrapper)
        patch.start()
        cls.addClassCleanup(patch.stop)

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.unit = self.root / "joint"
        self.kernel = self.unit / "src/diagnostics.rs"
        self.other = self.unit / "src/other.rs"
        self.loads = self.unit / "src/loads.rs"
        self.lib = self.unit / "src/lib.rs"
        self.parts = {}
        self.restricted = ("MOD-03", "MOD-05")
        self.permissions = {"MOD-03": {"MOD-01"}, "MOD-05": {"MOD-01", "MOD-02", "MOD-03"},
                            "MOD-04": {"MOD-03"}, "MOD-10": {"MOD-05"}}
        self.paths = {self.kernel}
        for name, part in [("joint", "MOD-03"), ("units", "MOD-01"),
                           ("model", "MOD-02"), ("client", "MOD-04")]:
            package = self.root / name
            self.parts[package] = part
            (package / "src").mkdir(parents=True)
            (package / "src/lib.rs").write_text("")
            (package / "Cargo.toml").write_text(
                f'[package]\nname="sample-{name}"\nversion="1.0.0"\nedition="2024"\n')
        (self.root / "Cargo.toml").write_text(
            '[workspace]\nresolver="3"\nmembers=["joint","units","model","client"]\n')
        with (self.unit / "Cargo.toml").open("a") as manifest:
            manifest.write('''[dependencies]
record = { package="sample-model", path="../model" }
sample-units = { path="../units" }
''')
        (self.root / "units/src/lib.rs").write_text('pub fn apply(x: usize)->usize{x}')
        (self.root / "model/src/lib.rs").write_text('''
pub fn apply(x:usize)->usize{x}
pub fn adjust(_:usize)->Result<(),u16>{Ok(())}
pub struct Item;
pub trait Act {fn act(&self);}
impl Act for Item {fn act(&self){}}
impl Item {pub fn apply(&self) {}}
impl std::ops::Add for Item {type Output=Item;fn add(self,_:Item)->Item{self}}
''')
        self.lib.write_text('''
const _: () = assert!(option_env!("RUSTC_BOOTSTRAP").is_none());
#[path="diagnostics.rs"] pub mod kernel;
pub mod loads;
pub mod other;
pub use loads::go as indirect;
#[macro_export] macro_rules! through {() => {$crate::loads::go()}}
''')
        self.kernel.write_text("pub fn enter() {}")
        self.other.write_text("")
        self.loads.write_text("pub fn go() {}")
        self.owns = {f: "MOD-05" if f == self.loads else "MOD-03"
                     for f in self.unit.rglob("*.rs")}
        self.lock()

    def lock(self):
        subprocess.run(["cargo", "generate-lockfile", "--offline", "--quiet"],
                       cwd=self.root, check=True, env=dict(os.environ, RUSTUP_TOOLCHAIN="1.97.1"))

    def check(self, failure=None):
        def run():
            calls.check(self.root, self.unit, self.parts, self.owns,
                        self.permissions, self.paths, self.restricted)
        if failure:
            with self.assertRaisesRegex(ValueError, failure):
                run()
        else:
            run()

    def test_section_13_binds_the_source_permissions(self):
        root = self.root / "fixture"
        product = root / "product"
        relative = "product/crates/solver-kernel"
        joint = root / relative
        for name in ("solver-kernel", "loads", "model-records", "units"):
            unit = product / "crates" / name
            (unit / "src").mkdir(parents=True)
            (unit / "src/lib.rs").touch()
            (unit / "Cargo.toml").write_text(
                f'[package]\nname="{name}"\nversion="0.0.0"\nedition="2024"\n')
        (product / "Cargo.toml").write_text('[workspace]\nresolver="3"\nmembers=["crates/*"]\n')
        with (joint / "Cargo.toml").open("a") as stream:
            stream.write('[dependencies]\nmodel-records = {path="../model-records"}\n')
        (product / "crates/model-records/src/lib.rs").write_text("pub fn apply() {}")
        kernel = joint / "src/lib.rs"
        kernel.write_text("mod loads; pub fn run() { loads::go(); }")
        (joint / "src/loads.rs").write_text("pub fn go() { model_records::apply(); }")
        data = {"paths": [relative + "/src/lib.rs"], "unit": relative, "owners": relative + "/owners.json"}
        owners = {relative + "/src/lib.rs": "MOD-03", relative + "/src/loads.rs": "MOD-05"}
        (root / data["owners"]).write_text(json.dumps(owners))
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=product, check=True)
        text = structure.source(Path(__file__).resolve().parents[2])
        row = next(line for line in text.splitlines() if line.startswith("| D-8 "))
        text = text.replace(row, row.rsplit("|", 2)[0] + "| " + json.dumps(data) + " |")
        parts, _ = structure.parse(text)
        joint_row = departures.parse(text)["D-8", "DEL-03-09"]
        from dataclasses import replace
        parts["MOD-03"] = replace(parts["MOD-03"], planned=False)
        parts["MOD-05"] = replace(parts["MOD-05"], planned=True)

        def check():
            order.check_joint(root, joint_row, parts, [joint_row])

        check()
        kernel.write_text("mod loads; pub fn run() { model_records::apply(); }")
        if "MOD-02" in parts["MOD-03"].dependencies:
            check()
        else:
            with self.assertRaisesRegex(ValueError, "MOD-03 -> MOD-02"):
                check()
        kernel.write_text("mod loads; pub fn run() { loads::go(); }")
        owners[relative + "/src/loads.rs"] = "MOD-04"
        (root / data["owners"]).write_text(json.dumps(owners))
        with self.assertRaisesRegex(ValueError, "recorded pair"):
            check()

    def test_permissions(self):
        self.check()
        snippet = "pub fn run(){ record::apply(1); }"
        self.kernel.write_text(snippet)
        self.check("MOD-03 -> MOD-02")
        self.kernel.write_text("pub fn enter(){sample_units::apply(1);}")
        self.loads.write_text(snippet+"pub fn go(){crate::kernel::enter()}")
        self.check()
        self.permissions["MOD-05"].remove("MOD-03")
        self.check("MOD-05 -> MOD-03")
        self.loads.write_text("pub fn go(){}")
        self.check()

    def test_paths_and_macros(self):
        for call in ("crate::indirect()", "crate::through!()"):
            with self.subTest(call=call):
                body = f"pub fn enter(){{{call}}}"
                self.kernel.write_text(body)
                self.check()
                self.kernel.write_text("")
                self.other.write_text(body)
                self.check("other.rs.*MOD-03 -> MOD-05")
                self.other.write_text("")
                self.kernel.write_text(body)
                self.check()
        self.paths.clear()
        self.check("MOD-03 -> MOD-05")

    def test_restricted_direction_is_supplied(self):
        self.restricted = ("MOD-05", "MOD-03")
        self.loads.write_text("pub fn go(){crate::kernel::enter()}")
        self.paths = {self.loads}
        self.check()
        self.paths.clear()
        self.check("MOD-05 -> MOD-03")

    def test_assignments_and_observation(self):
        self.owns.pop(self.other)
        self.check("incomplete source")
        self.owns[self.other] = "MOD-03"
        self.parts[self.unit] = "MOD-05"
        self.check()
        orphan = self.unit / "src/orphan.rs"
        orphan.write_text("")
        self.owns[orphan] = "MOD-05"
        self.check("source not analyzed")

    def joint_client(self):
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as manifest:
            manifest.write('[dependencies]\njoint_alias={package="sample-joint",path="../joint"}\n')
        self.lock()
        return client

    def test_thread_local_access_depends_on_key_and_callback(self):
        self.loads.write_text("""
use std::cell::Cell;
pub fn go(){}
thread_local!{
    pub static COUNT: Cell<usize> = const { Cell::new(0) };
    pub static HEIGHT: Cell<usize> = Cell::new(1);
}
""")
        for body in ("crate::loads::COUNT.with(|c| c.set(2));",
                     "let _ = crate::loads::HEIGHT.try_with(std::cell::Cell::get);"):
            with self.subTest(body=body):
                self.kernel.write_text(f"pub fn run(){{{body}}}")
                self.check()
                self.other.write_text(f"pub fn run(){{{body}}}")
                self.check("other.rs.*MOD-03 -> MOD-05")
                self.other.write_text("")
        self.kernel.write_text("pub fn run(){crate::loads::COUNT.with(|x| record::apply(x.get()));}")
        self.check("MOD-03 -> MOD-02")
        self.kernel.write_text("thread_local!{static VALUE:usize=record::apply(1);} pub fn run(){VALUE.with(|x|*x);}")
        self.check("MOD-03 -> MOD-02")

    def test_thread_local_unknown_receiver(self):
        for call in ("with(|c| c.set(1))", "try_with(std::cell::Cell::get)",
                     "with(std::cell::Cell::get)", "get()", "set(1)", "take()", "replace(1)"):
            with self.subTest(call=call):
                self.kernel.write_text("pub fn access(k:&'static std::thread::LocalKey<std::cell::Cell<usize>>)"
                                       f"{{let _=k.{call};}}")
                self.check("cannot resolve")

    def test_thread_local_refcell(self):
        prefix = "use std::{cell::RefCell, thread::LocalKey}; "
        for body in ("set(vec![1])", "take()", "replace(vec![2])"):
            with self.subTest(body=body):
                self.kernel.write_text(prefix + "pub fn opaque(k:&'static LocalKey<RefCell<Vec<usize>>>)"
                                       f"{{let _=k.{body};}}")
                self.check("cannot resolve")
                for init in ("RefCell::new(vec![])", "const { RefCell::new(Vec::new()) }"):
                    self.kernel.write_text(prefix + "thread_local!{static K:RefCell<Vec<usize>>="
                                           + init + ";}" + f"pub fn run(){{let _=K.{body};}}")
                    self.check()

    def test_thread_local_methods_and_aliases(self):
        self.loads.write_text("""
use std::cell::{Cell, RefCell};
pub fn go() {}
thread_local! {
    pub static COUNT: Cell<usize> = const { Cell::new(0) };
    pub static ITEMS: RefCell<Vec<usize>> = RefCell::new(vec![]);
}
""")
        for body in (
            "let _ = COUNT.get();",
            "COUNT.set(0);",
            "let _ = COUNT.take();",
            "let _ = COUNT.replace(42);",
            "ITEMS.with_borrow_mut(|v| v.push(1));",
            "let _ = ITEMS.with_borrow(Vec::len);",
            "let _ = (&COUNT).with(std::cell::Cell::get);",
            "let _ = std::thread::LocalKey::try_with(&COUNT, std::cell::Cell::get);",
            "let access = std::thread::LocalKey::with; access(&COUNT, std::cell::Cell::get);",
        ):
            with self.subTest(body=body):
                code = "use crate::loads::{COUNT, ITEMS}; pub fn run() {" + body + "}"
                self.kernel.write_text(code)
                self.other.write_text("")
                self.check()
                self.other.write_text(code)
                self.check("other.rs.*MOD-03 -> MOD-05")

    def test_thread_local_references_cross_part_boundaries(self):
        self.loads.write_text("""
pub fn go() {}
thread_local! {
    pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub static ITEMS: std::cell::RefCell<Vec<usize>> = std::cell::RefCell::new(Vec::new());
    pub static LAZY: std::cell::Cell<usize> = std::cell::Cell::new(record::apply(1));
}
""")
        (self.root / "units/src/lib.rs").write_text("""
pub fn apply_fn<K, F: Fn(K) -> usize>(key: K, read: F) -> usize { read(key) }
type Key = std::thread::LocalKey<std::cell::Cell<usize>>;
pub fn read(key: &'static Key) -> usize { key.get() }
pub trait ReadKey { fn read(&'static self) -> usize; }
impl ReadKey for Key { fn read(&'static self) -> usize { self.get() } }
pub struct KeyHolder(pub &'static Key);
impl std::fmt::Debug for KeyHolder {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { self.0.get().fmt(f) }
}
pub fn show(k: &KeyHolder) -> String { format!("{k:?}") }
pub fn run_dyn(k: &'static Key, f: &dyn Fn(&'static Key) -> usize) -> usize { f(k) }
""")
        for body in (
            "pub fn run() -> Option<usize> { Some(&COUNT).map(LocalKey::get) }",
            "pub fn run() -> Option<usize> { Some(&LAZY).map(LocalKey::get) }",
            "pub fn run() -> usize { [&COUNT].into_iter().map(LocalKey::get).sum() }",
            "pub fn run() -> [usize; 1] { [&COUNT].map(LocalKey::get) }",
            "pub fn run() -> Result<usize, ()> { Ok(&COUNT).map(LocalKey::get) }",
            "pub fn run() { Some(&crate::loads::ITEMS).map(LocalKey::<std::cell::RefCell<Vec<usize>>>::take); }",
            "pub fn run() -> usize { use sample_units::ReadKey; COUNT.read() }",
            "pub fn run() -> String { sample_units::show(&sample_units::KeyHolder(&COUNT)) }",
            "pub fn run() -> usize { sample_units::run_dyn(&COUNT, &LocalKey::get) }",
            "pub fn run() -> usize { sample_units::apply_fn(&COUNT, LocalKey::get) }",
            "pub fn run() -> usize { sample_units::read(&COUNT) }",
            "pub fn run() -> &'static LocalKey<std::cell::Cell<usize>> { &COUNT }",
        ):
            with self.subTest(body=body):
                source = "use crate::loads::{COUNT, LAZY}; use std::thread::LocalKey; " + body
                self.other.write_text(source)
                self.check("other.rs.*MOD-03 -> MOD-05")
                self.other.write_text("")
                self.kernel.write_text(source)
                self.check()
                self.kernel.write_text("")

    def test_thread_local_opaque_supplier_wrapper(self):
        (self.root / "units/src/lib.rs").write_text("""
pub struct Holder(pub &'static std::thread::LocalKey<std::cell::Cell<usize>>);
pub fn read(h: Holder) -> usize { h.0.get() }
""")
        self.loads.write_text("""
pub fn go() {}
thread_local! { pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
""")
        self.kernel.write_text("pub fn key() -> sample_units::Holder { sample_units::Holder(&crate::loads::COUNT) }")
        for body in ("pub fn run(h: sample_units::Holder) { sample_units::read(h); }",
                     "pub fn run() { sample_units::read(crate::kernel::key()); }"):
            with self.subTest(body=body):
                self.other.write_text(body)
                self.check("cannot resolve.*other.rs")

    def test_thread_local_unplaced_method_value(self):
        for call in ("Some(key).map(LocalKey::get);",
                     "let read = LocalKey::get; Some(key).map(read);",
                     "sample_units::apply_fn(key, LocalKey::get);"):
            with self.subTest(call=call):
                (self.root / "units/src/lib.rs").write_text(
                    "pub fn apply_fn<K,F:Fn(K)->usize>(k:K,f:F)->usize{f(k)}")
                self.kernel.write_text("use std::thread::LocalKey; "
                                       "pub fn read(key:&'static LocalKey<std::cell::Cell<usize>>){"
                                       + call + "}")
                self.check("cannot resolve")

    def test_thread_local_unplaced_container_and_result(self):
        self.loads.write_text("""
pub fn go() {}
thread_local! { pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
""")
        prefix = "use std::{cell::Cell, thread::LocalKey}; type K = &'static LocalKey<Cell<usize>>; "
        self.kernel.write_text(prefix + "pub fn key() -> K { &crate::loads::COUNT }")
        for body in (
            "pub fn read(keys: Option<K>) { keys.map(LocalKey::get); }",
            "pub fn read(keys: (K,)) { Some(keys.0).map(LocalKey::get); }",
            "pub fn read() { Some(crate::kernel::key()).map(LocalKey::get); }",
        ):
            with self.subTest(body=body):
                self.other.write_text(prefix + body)
                self.check("cannot resolve.*other.rs")
        self.other.write_text("")
        client = self.joint_client()
        for body in ("joint_alias::kernel::key().get();", "Some(joint_alias::kernel::key()).map(LocalKey::get);"):
            with self.subTest(body=body):
                (client / "src/lib.rs").write_text(prefix + "pub fn read() {" + body + "}")
                self.check("cannot resolve.*client/src/lib.rs")

    def test_thread_local_supplier_keys(self):
        for supplier in ("units", "model"):
            (self.root / supplier / "src/lib.rs").write_text(
                "thread_local! { pub static VALUE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }")
        with (self.root / "units/src/lib.rs").open("a") as units:
            units.write("pub fn read(k:&'static std::thread::LocalKey<std::cell::Cell<u32>>) -> u32 { k.get() }")
        for function in ("VALUE.get()", "sample_units::read(&VALUE)", "VALUE.with(std::cell::Cell::get)",
                         "Some(&VALUE).map(std::thread::LocalKey::get)"):
            for supplier, error in (("sample_units", None), ("record", "MOD-03 -> MOD-02")):
                with self.subTest(supplier=supplier, function=function):
                    self.kernel.write_text(f"use {supplier}::VALUE; pub fn run() {{ let _ = {function}; }}")
                    self.check(error)

    def test_thread_local_destructors(self):
        guard = """
pub struct Guard;
impl Drop for Guard { fn drop(&mut self) {} }
"""
        (self.root / "model/src/lib.rs").write_text(guard)
        self.loads.write_text("pub fn go() {}" + guard)
        client = self.joint_client()
        for caller, kind, error in (
            (self.kernel, "crate::loads::Guard", None),
            (self.kernel, "record::Guard", "MOD-03 -> MOD-02"),
            (self.other, "crate::loads::Guard", "MOD-03 -> MOD-05"),
            (client / "src/lib.rs", "joint_alias::loads::Guard", "MOD-04 -> MOD-05"),
        ):
            for init in (f"const {{ {kind} }}", kind):
                with self.subTest(caller=caller, init=init):
                    caller.write_text(f"thread_local! {{ static G: {kind} = {init}; }} "
                                      "pub fn enter() { G.with(|_| {}); }")
                    self.check(error)
                caller.write_text("")

    def test_thread_local_consumer_wrapped_destructor(self):
        self.loads.write_text("""
pub fn go() {}
pub struct Guard;
impl Drop for Guard { fn drop(&mut self) {} }
""")
        client = self.joint_client()
        for body in ("thread_local! { static K: Wrap = const { Wrap(Guard) }; } pub fn f() { K.with(|_| {}); }",
                     "thread_local! { static K: Wrap = Wrap(Guard); } pub fn f() { K.with(|_| {}); }",
                     "pub fn f() { let _x = Wrap(Guard); }"):
            with self.subTest(body=body):
                (client / "src/lib.rs").write_text("use joint_alias::loads::Guard; struct Wrap(Guard);" + body)
                self.parts[client] = "MOD-04"
                self.check("client/src/lib.rs.*MOD-04 -> MOD-05")
                self.parts[client] = "MOD-10"
                self.check()

    def test_consumer_callback_with_bound_lifetime(self):
        client = self.joint_client()
        (client / "src/lib.rs").write_text("""
#[derive(Clone, Copy)]
pub enum Wrapped<'a> { One(&'a str), Two(&'a str) }
pub fn pass(f: for<'a> fn(Wrapped<'a>)) { let _ = std::iter::once(f).count(); }
""")
        self.check()

    def test_thread_local_generic_across_crates(self):
        client = self.joint_client()
        self.loads.write_text("""
pub fn go() {}
thread_local! { pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
""")
        test = self.unit / "tests/integ.rs"
        test.parent.mkdir()
        self.owns[test] = "MOD-03"
        test.write_text("")
        for body in ("OWN.get()", "OWN.set(1)", "OWN.replace(2)", "OWN.take()", "OWN.with(|c| c.get())",
                     "crate::loads::COUNT.with(|c| c.get())"):
            with self.subTest(body=body):
                self.kernel.write_text("""
thread_local! { static OWN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
pub fn generic<T>(x: T) -> T { let _ = BODY; x }
""".replace("BODY", body))
                (client / "src/lib.rs").write_text("pub fn run() { joint_alias::kernel::generic(42usize); }")
                test.write_text("#[test] fn check() { sample_joint::kernel::generic(2usize); }")
                self.check()

        self.kernel.write_text("""
thread_local! { static OWN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
pub fn generic<T>(x: T) -> (T, usize) { (x, OWN.get()) }
""")
        self.check()
        self.kernel.write_text("")
        (client / "src/lib.rs").write_text("")
        self.other.write_text("pub fn generic<T>(x:T) -> T { crate::loads::COUNT.get(); x }")
        test.write_text("#[test] fn check() { sample_joint::other::generic(2usize); }")
        self.check("other.rs.*MOD-03 -> MOD-05")
        self.other.write_text("pub fn generic<T>(x:T, k:&'static std::thread::LocalKey<std::cell::Cell<usize>>)"
                              " -> T { k.get(); x }")
        test.write_text("#[test] fn check() { sample_joint::other::generic(2usize, &sample_joint::loads::COUNT); }")
        self.paths.add(test)
        self.check("cannot resolve.*other.rs")

    def test_thread_local_generic_arguments(self):
        client = self.joint_client()
        test = self.unit / "tests/integ.rs"
        test.parent.mkdir()
        self.owns[test] = "MOD-03"
        (client / "src/lib.rs").write_text("pub fn run() { joint_alias::kernel::generic(2usize, 3); }")
        test.write_text("#[test] fn check() { sample_joint::kernel::generic(2usize, 3); }")
        for body in ("OWN.set(v ^ 1)", "OWN.set(v + 1)", "OWN.replace(v.wrapping_add(1))",
                     "OWN.set(sample_units::apply(v))", "OWN.set(x.into())", "ITEMS.set(vec![1])",
                     "OWN.with(|c| c.get() + v)", "ITEMS.with_borrow_mut(|b| b.push(v))"):
            with self.subTest(body=body):
                self.kernel.write_text("""
use std::cell::{Cell, RefCell};
thread_local! {
    static OWN: Cell<usize> = const { Cell::new(0) };
    static ITEMS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}
pub fn generic<T: Into<usize>>(x: T, v: usize) { let _ = BODY; }
""".replace("BODY", body))
                self.check()

    def test_thread_local_empty_option(self):
        self.kernel.write_text("""
type Key = &'static std::thread::LocalKey<std::cell::Cell<usize>>;
pub fn empty() -> Option<Key> { None }
""")
        self.check()

    def test_thread_local_erased_key_origins(self):
        (self.root / "model/src/lib.rs").write_text("""
fn apply(value: usize) -> usize { value }
thread_local! { pub static MODEL_KEY: std::cell::Cell<usize> = std::cell::Cell::new(apply(1)); }
""")
        prefix = "use std::{any::Any, cell::Cell, thread::LocalKey}; type Key = LocalKey<Cell<usize>>; "
        keys = "thread_local! { pub static COUNT: std::cell::Cell<usize> = std::cell::Cell::new(1); } "
        for reader, caller, name, source in (
            (self.kernel, self.loads, "kernel", "&record::MODEL_KEY"),
            (self.other, self.kernel, "other", "&crate::loads::COUNT"),
        ):
            for signature, body, arg in (
                ("<T: Into<&'static Key>>(k: T)", "Some(k.into()).map(LocalKey::get)", source),
                ("(a: &dyn Any)", "a.downcast_ref::<&'static Key>().copied().map(LocalKey::get)", "&" + source),
                ("(p: *const Key)", "Some(unsafe { &*p }).map(LocalKey::get)", source),
                ("(p: *const Key)", "unsafe { p.as_ref() }.map(LocalKey::get)", source),
            ):
                with self.subTest(reader=reader, body=body):
                    self.loads.write_text(keys + "pub fn go() {}")
                    reader.write_text(prefix + f"pub fn read{signature} -> Option<usize> {{ {body} }}")
                    caller.write_text(f"pub fn go() {{ crate::{name}::read({arg}); }}")
                    self.check("cannot resolve.*" + reader.name)
                    reader.write_text("")
                    caller.write_text("")

        self.loads.write_text(keys + "pub fn go() {}")
        self.kernel.write_text(prefix + "pub fn key_ptr() -> *const Key { &crate::loads::COUNT }")
        client = self.joint_client()
        (client / "src/lib.rs").write_text(
            "pub fn run() -> usize { unsafe { (*joint_alias::kernel::key_ptr()).get() } }")
        self.check("cannot resolve.*client/src/lib.rs")

    def test_thread_local_indirect_producers(self):
        client = self.joint_client()
        self.loads.write_text("""
use std::{cell::Cell, thread::LocalKey, ops::Deref};
pub fn go() {}
thread_local! { pub static LAZY: Cell<usize> = Cell::new(record::apply(99)); }
pub const PTR: *const LocalKey<Cell<usize>> = &LAZY;
pub static DYN: &'static (dyn Deref<Target = &'static LocalKey<Cell<usize>>> + Sync) = &&&LAZY;
""")
        self.kernel.write_text("""
use crate::loads::LAZY;
use std::{cell::Cell, thread::LocalKey, ops::{Deref, Index}};
type Key = LocalKey<Cell<usize>>;
pub struct Holder(pub &'static Key);
impl Default for Holder { fn default() -> Self { Self(&LAZY) } }
pub struct Token;
impl Deref for Token { type Target = Key; fn deref(&self) -> &Key { &LAZY } }
impl From<Token> for &'static Key { fn from(_: Token) -> Self { &LAZY } }
impl AsRef<Key> for Token { fn as_ref(&self) -> &Key { &LAZY } }
impl Index<usize> for Token { type Output = Key; fn index(&self, _: usize) -> &Key { &LAZY } }
impl IntoIterator for Token {
    type Item = &'static Key;
    type IntoIter = std::iter::Once<Self::Item>;
    fn into_iter(self) -> Self::IntoIter { std::iter::once(&LAZY) }
}
pub fn opaque_ref() -> impl Deref<Target = &'static Key> { &&LAZY }
pub fn opaque_iter() -> impl Iterator<Item = &'static Key> { std::iter::once(&LAZY) }
struct Hidden(bool);
impl Iterator for Hidden {
    type Item = &'static Key;
    fn next(&mut self) -> Option<Self::Item> {
        let first = !self.0;
        self.0 = true;
        first.then_some(&LAZY)
    }
}
pub fn hidden() -> impl Iterator<Item = &'static Key> { Hidden(false) }
pub fn factory() -> fn() -> &'static Key { || &LAZY }
""")
        prefix = "use std::thread::LocalKey; use SOURCE::{kernel::*, loads}; pub fn run() -> usize { "
        for target, source, error, bodies in (
            (client / "src/lib.rs", "joint_alias", "client/src/lib.rs", (
                "(**loads::DYN).get()", "let Holder(k) = Default::default(); k.get()",
                "Token.get()", "Token.with(|c| c.get())", "<&'static LocalKey<_>>::from(Token).get()",
                "Token.as_ref().get()", "Token[0].get()", "(*opaque_ref()).get()",
                "unsafe { (*loads::PTR).get() }",
            )),
            (self.other, "crate", "other.rs", (
                "Some(&*Token).map(LocalKey::get).unwrap()",
                "Some(<&'static LocalKey<_>>::from(Token)).map(LocalKey::get).unwrap()",
                "Some(Token.as_ref()).map(LocalKey::get).unwrap()",
                "Some(&Token[0]).map(LocalKey::get).unwrap()",
                "Some(*opaque_ref()).map(LocalKey::get).unwrap()",
                "Some(unsafe { &*loads::PTR }).map(LocalKey::get).unwrap()",
            )),
        ):
            for body in (*bodies, "Token.into_iter().map(LocalKey::get).sum()",
                         "opaque_iter().map(LocalKey::get).sum()", "hidden().map(LocalKey::get).sum()",
                         "Some(factory()()).map(LocalKey::get).unwrap()",
                         "Some(Into::<&'static LocalKey<_>>::into(Token)).map(LocalKey::get).unwrap()"):
                with self.subTest(target=target, body=body):
                    target.write_text(prefix.replace("SOURCE", source) + body + " }")
                    self.check("cannot resolve.*" + error)
            target.write_text("")

    def test_thread_local_imported_aliases(self):
        client = self.joint_client()
        decl = """
pub fn go() {}
use std::{cell::Cell, thread::LocalKey};
thread_local! { pub static COUNT: Cell<usize> = Cell::new(0); }
"""
        for alias in ("pub const ALIAS: LocalKey<Cell<usize>> = COUNT;",
                      "pub const ALIAS: &LocalKey<Cell<usize>> = &COUNT;",
                      "pub static ALIAS: &LocalKey<Cell<usize>> = &COUNT;"):
            with self.subTest(alias=alias):
                self.loads.write_text(decl + alias)
                (client / "src/lib.rs").write_text("pub fn run() { joint_alias::loads::ALIAS.get(); }")
                self.check("MOD-04 -> MOD-05|cannot resolve")
                self.loads.write_text(decl)
                self.kernel.write_text("use std::{cell::Cell, thread::LocalKey}; use crate::loads::COUNT;" + alias)
                (client / "src/lib.rs").write_text("pub fn run() { joint_alias::kernel::ALIAS.get(); }")
                self.check("cannot resolve.*client/src/lib.rs")
                self.kernel.write_text("")

        self.kernel.write_text("""
pub struct Holder(pub &'static std::thread::LocalKey<std::cell::Cell<usize>>);
pub static ALIAS: Holder = Holder(&crate::loads::COUNT);
pub fn get() -> Holder { Holder(&crate::loads::COUNT) }
""")
        for expr in ("get().0.get()", "ALIAS.0.get()", "Some(get().0).map(std::thread::LocalKey::get)",
                     "{ let Holder(k) = get(); k.get() }"):
            with self.subTest(expr=expr):
                (client / "src/lib.rs").write_text("pub fn run() { use joint_alias::kernel::*; let _ = "
                                                   + expr + "; }")
                self.check("cannot resolve.*client/src/lib.rs")

    def test_thread_local_consumer_permissions(self):
        client = self.joint_client()
        self.loads.write_text("""
pub fn go() {}
thread_local! { pub static COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
""")
        for body in ("COUNT.with(|v| v.get());", "let _ = COUNT.try_with(std::cell::Cell::get);",
                     "COUNT.set(1);", "let key = &COUNT; let _ = key.get();"):
            with self.subTest(body=body):
                (client / "src/lib.rs").write_text("use joint_alias::loads::COUNT; pub fn run() {" + body + "}")
                self.parts[client] = "MOD-04"
                self.check("MOD-04 -> MOD-05")
                self.parts[client] = "MOD-10"
                self.check()

    def test_resolution(self):
        for expr in ("use record::apply as hidden; hidden(1)",
                     "let f=record::apply; f(1)",
                     "record::Item.apply()",
                     "use record::Act;record::Item.act()",
                     "<record::Item as record::Act>::act(&record::Item)",
                     "record::Item + record::Item",
                     "if false {record::apply(1);}",
                     "let _ = ||record::apply(1)"):
            with self.subTest(expr=expr):
                self.kernel.write_text(f"pub fn enter(){{{expr};}}")
                self.check("MOD-03 -> MOD-02")

    def test_callbacks_in_foreign_generics(self):
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("pub fn relay<F:Fn(usize)->usize>(f:F)->usize{f(1)}")
        for template in ("Some(1usize).map({})", "[1usize].into_iter().map({}).count()",
                         "sample_units::relay({})"):
            with self.subTest(template=template):
                def set_callback(callback):
                    self.kernel.write_text("pub fn run(){let _=" + template.format(callback) + ";}")
                set_callback("record::apply")
                self.check("MOD-03 -> MOD-02")
                set_callback("sample_units::apply")
                self.check()
        self.kernel.write_text("pub fn run(f:fn(usize)->usize){let _=Some(1usize).map(f);}")
        self.check("cannot resolve")

    def test_vec_collection_and_clone(self):
        for callback, failure in (("record::apply", "MOD-03 -> MOD-02"), ("sample_units::apply", None)):
            self.kernel.write_text("pub fn enter()->Vec<usize>{vec![1usize].into_iter().map("
                                   + callback + ").collect()}")
            self.check(failure)
        self.loads.write_text("pub fn go(){} #[derive(Clone)] pub struct Load;")
        body = "pub fn run(v: Vec<crate::loads::Load>){let _=v.clone();}"
        self.kernel.write_text(body)
        self.check()
        self.other.write_text(body)
        self.check("other.rs.*MOD-03 -> MOD-05")

    def test_many_origins_share_one_specialization(self):
        self.loads.write_text("pub fn go(){} #[derive(Clone)] pub struct Load(pub String);")
        collect = "let _:Vec<_>=v.iter().cloned().collect();"
        self.kernel.write_text("".join(
            f"pub fn run{i}(v:Vec<crate::loads::Load>){{{collect * 50}}}" for i in range(60)
        ))
        self.check()
        self.other.write_text(f"pub fn run(v:Vec<crate::loads::Load>){{{collect}}}")
        self.check("other.rs.*MOD-03 -> MOD-05")

    def test_consumer_generated_clones(self):
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint", path="../joint"}\n')
        self.lock()
        self.loads.write_text("pub fn go(){} #[derive(Clone)] pub struct Load(pub String);")
        for expr in ("(String::new(), x)", "move || { let _=&x; }"):
            with self.subTest(expr=expr):
                (client / "src/lib.rs").write_text(
                    f"pub fn run(x:joint_alias::loads::Load){{let v={expr}; let _=v.clone();}}")
                self.parts[client] = "MOD-04"
                self.check("MOD-04 -> MOD-05")
                self.parts[client] = "MOD-10"
                self.check()

    def test_copy_only_clone_has_a_witness(self):
        body = "pub fn dup<T:Clone>(v:&T)->T{v.clone()}"
        self.kernel.write_text(body)
        self.check("unresolved generic calls")
        self.kernel.write_text(body + "#[test] fn copy(){assert_eq!(dup(&(1,2)), (1,2));}")
        self.check()

    def test_cloning_tuple_and_closure_visits_the_captured_fields(self):
        self.loads.write_text("pub fn go(){} #[derive(Clone)] pub struct Load(pub String);")
        for value in ("(String::new(), x)", "move || size(&x)"):
            with self.subTest(value=value):
                body = f"""
use crate::loads::Load;
fn size(x: &Load) -> usize {{ x.0.len() }}
pub fn run(x: Load) {{
    let v = {value};
    let _ = v.clone();
}}
"""
                self.kernel.write_text(body)
                self.check()
                self.other.write_text(body)
                self.check("other.rs.*MOD-03 -> MOD-05")
                self.other.write_text("")

    def test_slice_of_erased_debug_fields(self):
        self.loads.write_text("pub fn go(){} #[derive(Debug)] pub struct Load;")
        body = "#[derive(Debug)] pub struct Row(pub crate::loads::Load, pub u8, pub u8, pub u8, pub u8, pub u8);"
        self.kernel.write_text(body)
        self.check()
        self.other.write_text(body)
        self.check("other.rs.*MOD-03 -> MOD-05")

    def test_array_elements_need_concrete_targets(self):
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("""
pub type F = dyn Fn(usize)->usize;
pub fn all(a:&[&F])->usize {a[0](1)}
pub fn by_box(a:Box<[&F]>)->usize {all(&a)}
pub fn by_mut(a:&mut [&F])->usize {all(a)}
pub fn display(a:&[&dyn std::fmt::Display])->String {format!("{}",a[0])}
pub fn debug(a:&[&dyn std::fmt::Debug])->String {format!("{:?}",a[0])}
pub fn generic<T>(_:T, a:[&F;1])->usize {all(&a)}
pub struct Runner;
impl Runner {pub fn run(&self,a:&[&F])->usize{all(a)}}
""")
        self.loads.write_text("pub fn go(){crate::kernel::run(&record::apply);}")
        intro = "use sample_units::*; struct Tag; pub fn run(f:&F){"
        for expression in ("let a=[f]; all(&a)", "all(&[f;1])", "let a=[f]; Runner.run(&a)",
                           "let mut a=[f]; by_mut(&mut a)", "let a=[f]; let b:Box<[&F]>=Box::new(a); by_box(b)",
                           "let a=[f]; generic(Tag,a)", "let a=[&apply as &F,f]; all(&a)"):
            with self.subTest(expression=expression):
                self.kernel.write_text(intro + expression + ";}")
                self.check("cannot resolve")
        self.loads.write_text("pub fn go(){}")
        for arg, expression in (("&[&F;1]", "all(f)"), ("&dyn std::fmt::Display", "{let a=[f];display(&a)}"),
                                ("&dyn std::fmt::Debug", "{let a=[f];debug(&a)}")):
            with self.subTest(arg=arg):
                self.kernel.write_text(f"use sample_units::*;pub fn run(f:{arg}){{let _={expression};}}")
                self.check("cannot resolve")
        for provider, failure in (("sample_units", None), ("record", "MOD-03 -> MOD-02")):
            self.kernel.write_text(f"pub fn run(){{sample_units::all(&[&{provider}::apply]);}}")
            self.check(failure)

    def test_opaque_callback_containers(self):
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("""
pub type F = dyn Fn(usize)->usize;
pub fn slice(a:&[&F])->usize {a[0](1)}
pub fn array(a:[&F;1])->usize {a[0](1)}
pub fn optional(a:Option<&F>)->usize {a.unwrap()(1)}
pub fn pointers(a:&[fn(usize)->usize])->usize {a[0](1)}
pub struct Runner;
impl Runner {pub fn run(&self,a:&[&F])->usize{slice(a)}}
""")
        for arg, call in (("&[&F]", "slice(f)"), ("[&F;1]", "array(f)"), ("Option<&F>", "optional(f)"),
                          ("fn(usize)->usize", "pointers(&[f])"), ("&[&F]", "Runner.run(f)")):
            with self.subTest(call=call):
                self.kernel.write_text(f"use sample_units::*;pub fn run(f:{arg}){{let _={call};}}")
                self.check("cannot resolve")

    def test_forwarding_through_supplier_generic_and_receiver(self):
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("""
pub type F = dyn Fn(usize)->usize;
pub fn slice(a:&[&F])->usize {a[0](1)}
pub fn generic<T>(_:T, a:[&F;1])->usize {slice(&a)}
pub fn relay<T>(_:T, a:&[&F])->usize {slice(a)}
pub fn relay2(f:&&F)->usize {f(1)}
pub trait Invoke { fn run(&self)->usize; }
impl Invoke for [&F] { fn run(&self)->usize {slice(self)} }
pub struct Wrap(pub Vec<&'static F>);
impl std::ops::Deref for Wrap {
    type Target=[&'static F];
    fn deref(&self)->&Self::Target {&self.0}
}
pub struct G<'a>(pub &'a F);
impl std::fmt::Debug for G<'_> {
    fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result {
        write!(f,"{}", self.0(1))
    }
}
pub fn show(x:&dyn std::fmt::Debug)->String { format!("{x:?}") }
pub fn group(x:&[&dyn std::fmt::Debug])->String { show(x[0]) }
#[derive(Debug)] pub struct Tree<T>(pub T,pub Vec<Tree<T>>);
pub fn render<T:std::fmt::Debug>(v:&Tree<T>)->String { show(v) }
""")
        for arg, call in (
            ("[&F;1]", "generic(1u8,f)"),
            ("&[&F]", "relay(1u8,f)"),
            ("&&F", "relay2(f)"),
            ("&[&F]", "f.run()"),
            ("Wrap", "slice(&f)"),
            ("G<'_>", "show(&f)"),
            ("G<'_>", "group(&[&f])"),
            ("Tree<G<'_>>", "render(&f)"),
        ):
            with self.subTest(call=call):
                self.kernel.write_text(f"use sample_units::*;pub fn run(f:{arg}){{let _={call};}}")
                self.check("cannot resolve")
        self.kernel.write_text("use sample_units::*;pub fn run(f:Tree<u32>){let _=render(&f);}")
        self.check()
        for provider, failure in (("sample_units", None), ("record", "MOD-03 -> MOD-02")):
            self.kernel.write_text(f"pub fn run(){{sample_units::relay(1u8,&[&{provider}::apply]);}}")
            self.check(failure)

    def supplier_callbacks(self):
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("""
use std::fmt::{self, Debug};
use std::ops::{Deref, Neg, Index};
pub type F = dyn Fn(usize)->usize;
pub fn consume(a:&[&F])->usize {a[0](1)}
pub trait Invoke { fn run(&self)->usize; }
impl Invoke for [&F] { fn run(&self)->usize {consume(self)} }
pub struct Empty;
impl Deref for Empty {
    type Target=[&'static F];
    fn deref(&self)->&Self::Target {&[]}
}
pub struct G<'a>{pub f:&'a F}
impl Debug for G<'_> {
    fn fmt(&self,f:&mut fmt::Formatter)->fmt::Result {write!(f,"{}",(self.f)(1))}
}
impl fmt::Display for G<'_> {
    fn fmt(&self,f:&mut fmt::Formatter)->fmt::Result {Debug::fmt(self,f)}
}
impl From<G<'_>> for usize { fn from(g:G)->usize {(g.f)(1)} }
impl Iterator for G<'_> {
    type Item=usize;
    fn next(&mut self)->Option<usize>{Some((self.f)(1))}
}
impl Neg for G<'_> {type Output=usize;fn neg(self)->usize {(self.f)(1)}}
impl PartialEq for G<'_> {fn eq(&self,_:&Self)->bool {(self.f)(1)==1}}
impl Index<usize> for G<'_> {
    type Output=usize;
    fn index(&self,i:usize)->&usize {(self.f)(i);&1}
}
pub struct Acc;
impl From<&F> for Acc {fn from(f:&F)->Self {f(1);Acc}}
pub struct Pointer<'a>{pub f:&'a F}
impl Deref for Pointer<'_> {type Target=usize;fn deref(&self)->&usize {(self.f)(1); &1}}
pub struct Guard<'a>{pub f:&'a F}
impl Drop for Guard<'_>{fn drop(&mut self){(self.f)(1);}}
pub fn show(x:&dyn Debug)->String {format!("{x:?}")}
pub fn group(x:&[&dyn Debug])->String {show(x[0])}
pub fn text(x:fmt::Arguments)->String {x.to_string()}
#[derive(Debug)] pub struct Tree<T>{pub head:T,pub children:Vec<Tree<T>>}
pub fn render<T:Debug>(x:&Tree<T>)->String {show(x)}
pub trait Carrier { type Item; }
pub struct Holder<C:Carrier>(pub C::Item);
pub fn inspect<C:Carrier>(_:&Holder<C>){}
pub struct Tagged<T>(pub usize,pub std::marker::PhantomData<fn()->T>);
pub fn read_tagged<T>(t:&Tagged<T>)->usize {t.0}
pub fn take<T>(_:&T){}
""")

    def test_concrete_projection_and_marker(self):
        self.supplier_callbacks()
        for source in (
            "struct Plain;impl Carrier for Plain {type Item=u32;} "
            "fn hop<C:Carrier>(x:&Holder<C>){inspect(x)} fn run(x:&Holder<Plain>){hop(x)}",
            "pub fn run(x:&Tagged<u32>){read_tagged(x);}",
            "struct Marker<T>(u32,std::marker::PhantomData<fn()->T>);"
            "pub fn run(){take(&Marker::<u32>(0,std::marker::PhantomData));}",
        ):
            with self.subTest(source=source):
                self.kernel.write_text("use sample_units::*;"+source)
                self.check()
        self.kernel.write_text("""
#[derive(Debug)] pub struct Local<I:Iterator>(pub I::Item);
fn hop<I:Iterator+std::fmt::Debug>(x:&Local<I>) where I::Item:std::fmt::Debug {sample_units::show(x);}
pub fn run(x:&Local<std::vec::IntoIter<u32>>){hop(x)}
""")
        self.check()
        self.kernel.write_text("""
struct Real(std::marker::PhantomData<fn()>,fn());
fn run(x:&Real){sample_units::take(x)}
""")
        self.check("cannot resolve")

    def test_supplier_indirect_dispatch(self):
        self.supplier_callbacks()
        for arg, use in (
            ("f:Empty", "consume(&f)"), ("f:Empty", "f.run()"),
            ("f:&[&F]", "Some(f).map(consume)"), ("f:&[&F]", "Some(f).map(Invoke::run)"),
            ("f:&F", "Acc::from(f)"), ("f:&F", "let _:Acc=f.into()"),
            ("f:std::fmt::Arguments", "text(f)"),
            ("f:&[&F]", "fn hop<A,R>(a:A,g:impl Fn(A)->R)->R{g(a)} hop(f,consume)"),
            ("mut g:G", "g.next()"), ("g:G", "usize::from(g)"), ("g:G", "g.to_string()"),
            ("g:G", 'format!("{g:?}")'), ("g:G", "-g"), ("g:G", "g==g"),
            ("g:G", "g[0]"), ("g:Pointer", "*g"), ("g:Pointer", "let _: &usize=&g"),
            ("g:Pointer", "g.checked_add(1)"), ("_g:Guard", ""),
        ):
            with self.subTest(use=use):
                self.kernel.write_text(f"use sample_units::*;pub fn run({arg}){{{use};}}")
                self.check("cannot resolve")

    def test_specialized_and_opaque_supplier_types(self):
        self.supplier_callbacks()
        self.loads.write_text("""
use sample_units::*;
pub fn go(){}
pub fn make()->impl std::fmt::Debug { G{f:&record::apply} }
pub fn item()->G<'static> { G{f:&record::apply} }
""")
        for body in (
            "let g=crate::loads::make();show(&g)",
            "let g=crate::loads::make();group(&[&g])",
            "trait Factory {type Out:Debug; fn get()->Self::Out;} "
            "struct Source; impl Factory for Source {type Out=G<'static>;"
            "fn get()->Self::Out{crate::loads::item()}}"
            "fn use_item<T:Factory>(){show(&T::get());} use_item::<Source>()",
            "let g=crate::loads::make();let d:&dyn Debug=&g;show(d)",
            "fn hop<T:Debug>(x:&T){show(x);} hop(&g)",
            "fn hop<T:Debug>(x:&Tree<T>){render(x);} hop(&Tree{head:g,children:vec![]})",
            "fn hop<T:Invoke+?Sized>(x:&T){x.run();} hop(list.as_slice())",
            "fn hop<T:std::ops::Deref>(x:&T) where T::Target:Invoke{x.run();} hop(&list)",
        ):
            with self.subTest(body=body):
                self.kernel.write_text("use sample_units::*;use std::fmt::Debug;pub fn run(g:G,list:Vec<&F>){"+body+";}")
                self.check("cannot resolve")

    def test_consumer_supplies_hidden_callback(self):
        self.supplier_callbacks()
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint",path="../joint"}\n'
                       'sample-model={path="../model"}\nsample-units={path="../units"}\n')
        self.lock()
        for body, good, bad in (
            ("pub fn hop<T:Debug>(x:&T){show(x);}", "&1u32", "&g"),
            ("pub fn hop<T:Debug>(x:&Tree<T>){render(x);}", "&Tree{head:1u32,children:vec![]}",
             "&Tree{head:g,children:vec![]}"),
            ("pub fn hop<T:Invoke+?Sized>(x:&T){x.run();} impl Invoke for Plain {fn run(&self)->usize{0}}",
             "&Plain", "[&sample_model::apply as &F].as_slice()"),
        ):
            with self.subTest(body=body):
                self.kernel.write_text("use sample_units::*;use std::fmt::Debug;pub struct Plain;"+body+
                                       "pub fn witness(){hop("+good+");}")
                prefix = "use sample_units::*;use joint_alias::kernel::*;pub fn run(){"
                test = client / "src/lib.rs"
                test.write_text(prefix+"hop("+good+");}")
                self.check()
                test.write_text(prefix+"let g=G{f:&sample_model::apply};hop("+bad+");}")
                self.check("cannot resolve")

    def test_projection_witness_in_another_target(self):
        self.supplier_callbacks()
        with (self.root / "units/src/lib.rs").open("a") as stream:
            stream.write("""
pub trait Measure { fn size(&self)->usize; }
impl Measure for u8 { fn size(&self)->usize { *self as usize } }
impl Measure for G<'_> { fn size(&self)->usize { (self.f)(1) } }
""")
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint",path="../joint"}\n'
                       'sample-model={path="../model"}\nsample-units={path="../units"}\n')
        self.lock()
        consumer = client / "src/lib.rs"
        for bound, call in (("", "take(&x)"), ("where I::Item:Measure", "x.size()")):
            with self.subTest(call=call):
                generic = ("use sample_units::*;pub fn hop<I:Iterator>(mut it:I) "+bound+
                           "{if let Some(x)=it.next(){"+call+";}}")
                witness = "hop(vec![1u8].into_iter());"
                self.kernel.write_text(generic+"#[test] fn witness(){"+witness+"}")
                consumer.write_text("")
                self.check()
                self.kernel.write_text(generic)
                self.check("unresolved generic calls")
                consumer.write_text("use joint_alias::kernel::hop;pub fn run(){"+witness+"}")
                self.check()
                consumer.write_text("use joint_alias::kernel::hop;pub fn run(){"+witness+
                                    "hop(vec![sample_units::G{f:&sample_model::apply}].into_iter());}")
                self.check("cannot resolve")

    def test_associated_field_witness_in_another_target(self):
        self.supplier_callbacks()
        generic = """
use sample_units::*;
pub struct Container<I:Iterator>{pub item:Option<I::Item>}
pub fn hop<I:Iterator>(x:&Container<I>) {take(x)}
"""
        good = "hop(&Container::<std::vec::IntoIter<u8>>{item:None});"
        self.kernel.write_text(generic+"#[test] fn witness(){"+good+"}")
        self.check()
        self.kernel.write_text(generic)
        self.check("unresolved generic calls")
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint",path="../joint"}\n'
                       'sample-units={path="../units"}\n')
        self.lock()
        code = client / "src/lib.rs"
        prefix = "use joint_alias::kernel::*;pub fn run(){"
        code.write_text(prefix+good+"}")
        self.check()
        code.write_text(prefix+good+"hop(&Container::<std::vec::IntoIter<sample_units::G>>{item:None});}")
        self.check("cannot resolve")

    def test_indirect_call_origin(self):
        self.loads.write_text("pub fn go(){} pub fn answer(x:usize)->usize{x}")
        body = "pub fn run()->Option<usize>{Some(1usize).map(crate::loads::answer)}"
        self.kernel.write_text(body)
        self.check()
        self.other.write_text(body)
        self.check("other.rs.*MOD-03 -> MOD-05")

    def test_implicit_trait_calls(self):
        with (self.root / "model/src/lib.rs").open("a") as model:
            model.write("""
pub struct Guard;
impl Drop for Guard { fn drop(&mut self){let _=apply(0);} }
impl Default for Item {fn default()->Self {Self}}
impl Clone for Item {fn clone(&self)->Self {Self}}
impl std::fmt::Display for Item {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {f.write_str("item")}
}
""")
        for body in ("let _g=record::Guard;", "let _=Option::<record::Item>::None.unwrap_or_default();",
                     "let _=Some(record::Item).clone();", 'let _=format!("{}",record::Item);'):
            with self.subTest(body=body):
                self.kernel.write_text("pub fn run(){"+body+"}")
                self.check("MOD-03 -> MOD-02")
        self.loads.write_text("""
pub fn go(){
    let _g=record::Guard;
    let _=Option::<record::Item>::None.unwrap_or_default();
    let _=Some(record::Item).clone();
    let _=format!("{}", record::Item);
}
""")
        self.kernel.write_text("""
pub fn run(){
    struct Inert<T>(T);
    let _=std::mem::size_of::<record::Item>();
    let _=Inert(record::Item);
    let _=std::convert::identity(record::Item);
    let _=std::convert::identity(record::apply);
    let _=Some(record::Item).is_some();
    let _=Some(1usize).clone();
    let _=format!("{}",1usize);
}
""")
        self.check()

    def test_local_erased_callback(self):
        body = """
pub fn run<T>(input: T) {
    let mut sum = 0;
    let mut charge = |x:usize| sum+=x;
    let formation = |i:usize, charge:&mut dyn FnMut(usize)| charge(i);
    let nested = || formation(1, &mut charge);
    invoke(nested);
    formation(2, &mut charge);
}
fn invoke(f: impl FnOnce()){f()}
#[test] fn local(){run(1);}
"""
        self.kernel.write_text(body)
        self.check()
        for name in ("units", "model"):
            with (self.root / name / "src/lib.rs").open("a") as stream:
                stream.write("pub fn cost(_:usize){}")
        for arg, error in (("record::cost", "MOD-03 -> MOD-02"),
                           ("sample_units::cost", None)):
            self.kernel.write_text(body.replace("2, &mut charge", "2, &mut "+arg))
            self.check(error)
        escaped = body.replace("formation(2", "let invoke_again=formation; invoke_again(2")
        self.kernel.write_text(escaped.replace("2, &mut charge", "2, &mut record::cost"))
        self.check("MOD-03 -> MOD-02")
        self.kernel.write_text(escaped)
        self.check("cannot resolve")

    def test_optional_callback_through_map(self):
        client = self.root / "client"
        self.parts[client] = "MOD-07"
        self.permissions["MOD-07"] = {"MOD-03"}
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint", path="../joint"}\n')
        self.lock()
        body = client / "src/lib.rs"
        body.write_text("""
fn hint(i: usize)->Option<u32>{Some(i as u32)}
pub fn run(){
    joint_alias::kernel::plan(&|i| hint(i));
    joint_alias::kernel::replay(Some(&|i| hint(i)));
}
""")
        self.kernel.write_text("""
type Rule<'a> = &'a dyn Fn(usize)->Option<u32>;
pub fn plan(rule:Rule<'_>){replay(Some(rule))}
pub fn replay(opt:Option<Rule<'_>>){
    if let Some(rule)=opt {let _:Vec<_>=(0..3).map(rule).collect();}
}
""")
        self.check("cannot resolve")
        # Giving the compiler a concrete target does not grant a reverse
        # call into the consumer. A kernel-local callback is allowed.
        self.kernel.write_text("""
pub fn plan<F:Fn(usize)->Option<u32>>(rule:&F){replay(Some(rule))}
pub fn replay<F:Fn(usize)->Option<u32>>(opt:Option<&F>){
    if let Some(rule)=opt {let _:Vec<_>=(0..3).map(rule).collect();}
}
#[test] fn local(){plan(&|i|Some(i as u32));}
""")
        self.check("MOD-03 -> MOD-07")
        body.write_text("")
        self.check()

    def test_product_hash_collections_and_derives(self):
        # An unused derive calls the field's concrete Hash implementation
        # with a generic hasher. Its receiver is still known.
        for name in ("model", "units"):
            with (self.root / name / "src/lib.rs").open("a") as file:
                file.write("#[derive(Hash,Eq,PartialEq)] pub struct Key(pub usize);")
        self.kernel.write_text("""
use std::collections::{HashMap, HashSet};
pub struct Local;
#[derive(Hash)] pub struct Unused(pub usize);
#[derive(Hash,Eq,PartialEq)] pub struct K(pub usize);
pub fn reactions(x:&Local)->HashMap<&str,&Local>{
    let mut m=HashMap::new(); m.insert("a",x); m
}
pub fn make()->HashMap<usize,Local>{HashMap::with_capacity(4)}
pub fn run(){let mut s=HashSet::new(); s.insert(K(1));}
""")
        self.check()
        for body in ("#[derive(Hash)] pub struct Derived(SUPPLIER::Key);",
                     "pub fn use_key(x:SUPPLIER::Key){let mut s=std::collections::HashSet::new();s.insert(x);}"):
            for supplier, error in (("record", "MOD-03 -> MOD-02"), ("sample_units", None)):
                self.kernel.write_text(body.replace("SUPPLIER", supplier))
                self.check(error)

    def test_implicit_drop_in_uninstantiated_generic(self):
        with (self.root / "model/src/lib.rs").open("a") as file:
            file.write("pub struct Guard; impl Drop for Guard {fn drop(&mut self){}}")
        body = "pub fn unused<T>(){let _g=record::Guard;}"
        self.kernel.write_text(body)
        self.check("MOD-03 -> MOD-02")
        self.kernel.write_text("")
        self.loads.write_text("pub fn go(){}"+body)
        self.check()

    def test_erasure_by_supplier_and_standard_library(self):
        for name in ("model", "units"):
            with (self.root / name / "src/lib.rs").open("a") as file:
                file.write("pub fn zero()->usize{apply(1)}")
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("""
pub fn call_erased<F:Fn(usize)->usize>(f:F)->usize{invoke_dyn(&f)}
fn invoke_dyn(d:&dyn Fn(usize)->usize)->usize{d(1)}
""")
        for call in ("std::thread::spawn(SUPPLIER::zero)", "sample_units::call_erased(SUPPLIER::apply)"):
            for supplier, error in (("record", "MOD-03 -> MOD-02"), ("sample_units", None)):
                self.kernel.write_text("pub fn run(){let _="+call.replace("SUPPLIER", supplier)+";}")
                self.check(error)
        self.kernel.write_text("pub fn run(f:fn(usize)->usize){sample_units::call_erased(f);}")
        self.check("cannot resolve")

    def test_implicit_consumer_uses(self):
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint", path="../joint"}\n'
                       'sample-units={path="../units"}\n')
        self.lock()
        with (self.root / "units/src/lib.rs").open("a") as file:
            file.write("pub fn clone_it<T:Clone>(x:&T)->T{x.clone()}")
        self.loads.write_text("""
pub fn go(){}
#[derive(Clone, Default)] pub struct Load;
impl std::fmt::Display for Load {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {f.write_str("load")}
}
""")
        source = client / "src/lib.rs"
        for expr in ("Option::<Load>::None.unwrap_or_default()", "v.clone()",
                     'format!("{}", load)', "sample_units::clone_it(load)", "Load"):
            # Add Drop last so its presence cannot mask another missing call.
            if expr == "Load":
                with self.loads.open("a") as file:
                    file.write("impl Drop for Load {fn drop(&mut self){}}")
            source.write_text("use joint_alias::loads::Load; pub fn run(load:&Load,v:&Vec<Load>){let _="
                              + expr + ";}")
            self.parts[client] = "MOD-04"
            self.check("MOD-04 -> MOD-05")
            self.parts[client] = "MOD-10"
            self.check()

    def test_pointer_and_trait_coercions(self):
        for name in ("model", "units"):
            with (self.root / name / "src/lib.rs").open("a") as stream:
                if name == "units":
                    stream.write("pub struct Item;")
                stream.write("""
pub fn work() {}
pub fn make()->usize { apply(1) }
impl std::fmt::Display for Item {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {f.write_str("item")}
}
impl std::fmt::Debug for Item {
    fn fmt(&self, f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {f.write_str("item")}
}
""")
        with (self.root / "units/src/lib.rs").open("a") as stream:
            stream.write("""
pub fn relay_ptr(f:fn(usize)->usize)->usize { f(1) }
pub fn relay_dyn(d:&dyn Fn(usize)->usize)->usize { d(1) }
pub fn show(d:&dyn std::fmt::Display)->String { format!("{}",d) }
pub fn relay_handoff<F:Fn(usize)->usize>(f:F)->usize { relay_dyn(&f) }
""")
        for call in (
            "static O:std::sync::Once=std::sync::Once::new(); O.call_once(P::work);",
            "let _=std::sync::OnceLock::new().get_or_init(P::make);",
            "let x=std::sync::LazyLock::new(P::make);let _=*x;",
            "sample_units::relay_ptr(P::apply);",
            "let f:fn(usize)->usize=P::apply; sample_units::relay_ptr(f);",
            "sample_units::relay_dyn(&P::apply);",
            "let cb:&dyn Fn(usize)->usize=&P::apply; sample_units::relay_dyn(cb);",
            "sample_units::relay_dyn(&P::apply as &dyn Fn(usize)->usize);",
            "sample_units::show(&P::Item);",
            "sample_units::relay_handoff(P::apply);",
            '#[derive(Debug)] struct H(P::Item); let h=H(P::Item); let _=format!("{h:?}");',
        ):
            for provider, error in (("record", "MOD-03 -> MOD-02"), ("sample_units", None)):
                with self.subTest(call=call, provider=provider):
                    self.kernel.write_text("pub fn run(){"+call.replace("P::", provider+"::")+"}")
                    self.check(error)

        for body in ("pub fn run(f:fn(usize)->usize){sample_units::relay_ptr(f);}",
                     "pub fn run(f:&dyn Fn(usize)->usize){sample_units::relay_dyn(f);}"):
            self.kernel.write_text(body)
            self.check("cannot resolve")
        self.loads.write_text("pub fn go(){} pub fn answer(x:usize)->usize{x}")
        for call in ("static O:std::sync::Once=std::sync::Once::new(); O.call_once(crate::loads::go);",
                     "sample_units::relay_dyn(&crate::loads::answer);"):
            body = "pub fn run(){"+call+"}"
            self.kernel.write_text(body)
            self.check()
            self.other.write_text(body)
            self.check("other.rs.*MOD-03 -> MOD-05")
            self.other.write_text("")

    def test_unplaced_calls(self):
        for code in ("pub fn call(f:fn()){f()}",
                     "pub fn call(f:&dyn Fn()){f()}",
                     "pub fn call(f:&dyn record::Act){f.act()}",
                     'unsafe extern "C" {fn f();} pub fn call(){unsafe{f()}}'):
            self.loads.write_text("pub fn go(){}"+code)
            self.check("cannot resolve")
        self.kernel.write_text("pub fn run<F:Fn()>(f:F){f()}")
        self.loads.write_text("pub fn go(){}")
        self.check("unresolved generic")

    def test_test_only_generic_and_callback_variants(self):
        prefix = '''
trait Matrix {
    fn entries(&self)->impl Iterator<Item=usize> + '_;
    fn each<F:Fn(usize)->usize>(&self,f:&F){
        for i in self.entries() { f(i); }
    }
}
impl Matrix for [usize] {
    fn entries(&self)->impl Iterator<Item=usize> + '_ { self.iter().copied() }
}
pub fn evaluate<F:Fn(usize)->usize>(f:&F){Matrix::each(&[1usize][..], f)}
#[test] fn exercise(){evaluate(&|x|x);}
'''
        self.kernel.write_text(prefix)
        self.check()
        self.kernel.write_text(prefix+"pub fn bad(){evaluate(&record::apply)}")
        self.check("MOD-03 -> MOD-02")
        self.kernel.write_text('''
pub fn run<E: From<u8>>(mut f:impl FnMut(usize)->Result<(),E>)->Result<(),E>{
    f(1)?;
    Err(1u8.into())
}
pub fn exercise(){let mut n=0;let _=run(|x|{n+=x;Ok::<(),u16>(())});}
''')
        self.check()
        with self.kernel.open("a") as file:
            file.write("pub fn bad(){let _=run(record::adjust);}")
        self.check("MOD-03 -> MOD-02")

    def test_consumer_targets_either_part_of_the_joint_unit(self):
        client = self.root / "client"
        with (client / "Cargo.toml").open("a") as file:
            file.write('[dependencies]\njoint_alias={package="sample-joint", path="../joint"}\n')
        self.lock()
        body = client / "src/lib.rs"
        body.write_text("pub fn call(){joint_alias::kernel::enter()}")
        self.check()
        self.parts[client] = "MOD-10"
        self.check("MOD-10 -> MOD-03")
        body.write_text("pub fn call(){joint_alias::indirect()}")
        self.check()
        self.parts[client] = "MOD-04"
        self.parts[self.unit] = "MOD-05"
        self.check("MOD-04 -> MOD-05")
        body.write_text("pub fn call(){Some(()).map(|_|joint_alias::indirect());}")
        self.check("MOD-04 -> MOD-05")
        body.write_text("pub fn call(){Some(joint_alias::indirect).unwrap()();}")
        self.check("MOD-04 -> MOD-05")
        body.write_text("pub fn call(){Some(1).map(joint_alias::loads::answer);}")
        self.loads.write_text("pub fn go(){} pub fn answer(x:usize)->usize{x}")
        self.check("MOD-04 -> MOD-05")
        self.parts[client] = "MOD-10"
        self.check()
        del self.parts[client]  # An external test driver has no part.
        self.check()

    def test_consumer_instantiations(self):
        self.kernel.write_text('''
pub fn relay<F:Fn(usize)->usize>(f:&F){invoke(f)}
fn invoke<F:Fn(usize)->usize>(f:&F){f(1);}
#[test] fn exercise(){relay(&|x|x);}
''')
        with (self.root / "client/Cargo.toml").open("a") as file:
            file.write('''[dependencies]
joint_alias={package="sample-joint", path="../joint"}
sample-model={path="../model"}
sample-units={path="../units"}
''')
        self.lock()
        client = self.root / "client/src/lib.rs"
        client.write_text('''
pub fn unrelated(f:fn()){f()}
pub fn ok(){joint_alias::kernel::relay(&sample_units::apply);}
''')
        self.check()
        with client.open("a") as file:
            file.write("pub fn bad(){joint_alias::kernel::relay(&sample_model::apply);}")
        self.check("diagnostics.rs.*MOD-03 -> MOD-02")
        client.write_text("pub fn bad(f:fn(usize)->usize){joint_alias::kernel::relay(&f);}")
        self.check("cannot resolve")
        # The closure is executable code owned by the consumer.
        client.write_text("pub fn bad(){joint_alias::kernel::relay(&|x|x+1);}")
        self.check("MOD-03 -> MOD-04")

    def test_generic_sites_not_covered_by_another_instantiation(self):
        self.kernel.write_text("""
pub fn relay<F:Fn(usize)->usize>(f:&F){if false {f(1);}}
#[test] fn local(){relay(&|x|x);}
""")
        self.check()
        test = self.unit / "tests" / "integration.rs"
        test.parent.mkdir()
        test.write_text("#[test] fn run(){sample_joint::kernel::relay(&record::apply);}")
        self.owns[test] = "MOD-03"
        self.check("unobserved downstream call|MOD-03 -> MOD-02")
        self.kernel.write_text("pub fn relay<F:Fn(usize)->usize>(f:&F){f(1);}")
        self.check("MOD-03 -> MOD-02")
        test.write_text("#[test] fn run(){sample_joint::kernel::relay(&sample_units::apply);}")
        self.check()

    def test_callback_invocation_path(self):
        self.loads.write_text("pub fn go(){} pub fn answer(x:usize)->usize{x}")
        self.kernel.write_text("pub fn relay<F:Fn(usize)->usize>(f:&F){f(1);}")
        self.other.write_text("pub fn run(){crate::kernel::relay(&crate::loads::answer);}")
        self.check()
        self.paths = {self.other}
        self.check("diagnostics.rs.*MOD-03 -> MOD-05")

    def test_transitive_consumer_instantiation(self):
        self.kernel.write_text("""
pub fn relay<F: Fn(usize)->usize>(f:&F){f(1);}
#[test] fn exercise(){relay(&|x|x);}
""")
        with (self.root / "client/Cargo.toml").open("a") as file:
            file.write("""[dependencies]
joint_alias={package="sample-joint", path="../joint"}
sample-model={path="../model"}
sample-units={path="../units"}
""")
        self.lock()
        client = self.root / "client/src/lib.rs"
        client.write_text("""
pub fn forward<F:Fn(usize)->usize>(f:&F){joint_alias::kernel::relay(f)}
""")
        test = self.root / "client/tests/external.rs"
        test.parent.mkdir()
        test.write_text("#[test] fn run(){sample_client::forward(&sample_units::apply);}")
        self.check()
        test.write_text("#[test] fn run(){sample_client::forward(&sample_model::apply);}")
        self.check("MOD-03 -> MOD-02")

    def test_dependencies_by_package_identity(self):
        packages = [
            dict(name=name, manifest_path=str(self.root / name / "Cargo.toml"), source=src)
            for name, src in (("local", None), ("git", "git+https://example.invalid"),
                              ("published", "registry+https://example.invalid"),
                              ("chirality-engine-example", "registry+https://example.invalid"))
        ]
        providers = calls._providers({}, packages)
        self.assertNotIn(self.root / "local", providers)
        self.assertNotIn(self.root / "git", providers)
        self.assertIsNone(providers[self.root / "published"])
        self.assertEqual("MOD-20", providers[self.root / "chirality-engine-example"])
        # A renamed dependency on an invented package still reaches MOD-20.
        for folder in (self.unit, self.root / "model"):
            manifest = folder / "Cargo.toml"
            manifest.write_text(manifest.read_text().replace("sample-model", "chirality-engine-example"))
        self.lock()
        self.kernel.write_text("pub fn use_alias(){record::apply(1);}")
        self.check("MOD-03 -> MOD-20")

    def test_embedded_data_has_no_source_calls(self):
        (self.root / "model/src/table.rs").write_text('#[cfg(future)] fn sample() { record::apply(0); }')
        (self.root / "fixture.bin").write_bytes(b"\xff\x00")
        (self.root / "values.json").write_text('{"value": 42}')
        self.kernel.write_text("""
pub const TEXT: &str = include_str!("../../model/src/table.rs");
pub const DATA: &[u8] = include_bytes!("../../fixture.bin");
pub const MODEL: &str = include_str!("../../values.json");
""")
        self.check()
        self.kernel.write_text(self.kernel.read_text() + "pub fn actual() { record::apply(0); }")
        self.check("MOD-03 -> MOD-02")

    def test_embedded_rust_in_an_integration_test(self):
        tests = self.unit / "tests"
        tests.mkdir()
        reader = tests / "reader.rs"
        self.owns[reader] = "MOD-03"
        table = self.root / "model/src/table.rs"
        table.write_text("pub fn example() {}")
        reader.write_text('const TEXT: &str = include_str!("../../model/src/table.rs");')
        self.check()
        reader.write_text(reader.read_text() + '\n#[path="../../model/src/./table.rs"] mod live;')
        self.check("unassigned source")

    def check_embedded_warning(self, reader, embed, body, lint):
        supplier = self.root / "units/src/lib.rs"
        supplier.write_text('#[deprecated] pub fn old() {}\n'
                            '#[macro_export] macro_rules! m { () => { ' + body + ' }; }')
        reader.write_text('sample_units::m!();\n' + embed)
        snippets = []
        run = calls._run

        def capture(args, cwd, env):
            output = run(args, cwd, env)
            if "CALL_REPORTS" in env:
                for row in map(json.loads, output.splitlines()):
                    if row["reason"] != "compiler-message":
                        continue
                    message = row["message"]
                    if (message.get("code") or {}).get("code") == lint:
                        for span in message["spans"]:
                            if expansion := span.get("expansion"):
                                site = expansion["def_site_span"]
                                if (self.root / site["file_name"]).resolve() == supplier:
                                    snippets.extend(line["text"] for line in site["text"])
            return output

        with mock.patch.object(calls, "_run", capture):
            self.check()
        self.assertTrue(any(body in line for line in snippets), snippets)
        reader.write_text(reader.read_text() + '\n#[path="../../units/src/lib.rs"] mod live;')
        self.check("unassigned source")

    def test_embedded_text_with_warning(self):
        self.check_embedded_warning(self.kernel, 'const _: &str = include_str!("../../units/src/lib.rs");',
                                    "pub fn f() { return; let _ = 1; }", "unreachable_code")

    def test_embedded_bytes_with_warning_in_integration_test(self):
        reader = self.unit / "tests/reader.rs"
        reader.parent.mkdir()
        self.owns[reader] = "MOD-03"
        self.check_embedded_warning(reader, 'const _: &[u8] = include_bytes!("../../units/src/lib.rs");',
                                    "pub fn f() { return; let _ = 1; }", "unreachable_code")

    def test_embedded_text_with_deprecation_warning(self):
        self.check_embedded_warning(self.kernel, 'const _: &str = include_str!("../../units/src/lib.rs");',
                                    "pub fn f() { $crate::old(); }", "deprecated")

    def check_embedded_import(self, reader, embed):
        supplier = self.root / "units/src/lib.rs"
        source = 'pub fn g() -> usize { sample_units::m!(42usize) }\n' + embed
        for expression in ("$x.help()", "$x"):
            with self.subTest(expression=expression):
                supplier.write_text("""
pub trait Helper { fn help(&self) -> usize; }
impl Helper for usize { fn help(&self) -> usize { *self } }
#[macro_export] macro_rules! m { ($x:expr) => {{ use $crate::Helper; EXPR }}; }
""".replace("EXPR", expression))
                reader.write_text(source)
                self.check()
                reader.write_text(source + '\n#[path="../../units/src/lib.rs"] mod live;')
                self.check("unassigned source")

    def test_embedded_import_resolution(self):
        self.check_embedded_import(self.kernel, 'const _: &str = include_str!("../../units/src/lib.rs");')

    def test_embedded_import_with_remapped_supplier(self):
        with mock.patch.dict(os.environ, {"CARGO_ENCODED_RUSTFLAGS": "--remap-path-prefix=units=/virtual/units"}):
            self.check_embedded_import(self.kernel, '#[doc = include_str!("../../units/src/lib.rs")] pub struct Data;')

    def test_embedded_import_resolution_in_integration_test(self):
        reader = self.unit / "tests/reader.rs"
        reader.parent.mkdir()
        self.owns[reader] = "MOD-03"
        self.check_embedded_import(reader, 'const _: &[u8] = include_bytes!("../../units/src/lib.rs");')

    def test_embedded_formatting_macros(self):
        supplier = self.root / "units/src/lib.rs"
        test = self.unit / "tests/reader.rs"
        test.parent.mkdir()
        self.owns[test] = "MOD-03"
        test.write_text("")
        for reader, embed, body in (
            (self.kernel, 'const _: &str = include_str!("../../units/src/lib.rs");',
             'pub fn f() -> String { format!("x{}", 1) }'),
            (self.kernel, 'const _: &str = include_str!("../../units/src/lib.rs");',
             'pub fn f() { println!("x"); }'),
            (test, 'const _: &[u8] = include_bytes!("../../units/src/lib.rs");',
             'pub fn f(x: bool) { assert!(x, "bad"); }'),
        ):
            with self.subTest(body=body):
                supplier.write_text('#[macro_export] macro_rules! m { () => { ' + body + ' }; }')
                source = 'sample_units::m!();\n' + embed
                reader.write_text(source)
                self.check()
                reader.write_text(source + '\n#[path="../../units/src/lib.rs"] mod live;')
                self.check("unassigned source")
            reader.write_text("")

    def test_embedding_does_not_authorize_source(self):
        (self.root / "input.txt").write_text("pub fn unused() {}")
        for embed in ('const _: &str = include_str!("../../input.txt");',
                      'const _: &[u8] = include_bytes!("../../input.txt");'):
            for code in ('include!("../../input.txt");', '#[path="../../input.txt"] mod extra;'):
                for forms in ((embed, code), (code, embed)):
                    with self.subTest(forms=forms):
                        self.kernel.write_text("\n".join(forms))
                        self.check("unassigned source")

    def test_embedding_does_not_satisfy_source_coverage(self):
        extra = self.unit / "src/idle.rs"
        self.owns[extra] = "MOD-03"
        extra.write_text("pub fn f() {}")
        self.kernel.write_text('const _: &str = include_str!("idle.rs");')
        self.check("source not analyzed")
        self.kernel.write_text(self.kernel.read_text() + '\n#[path="idle.rs"] mod idle;')
        self.check()
        extra.write_text("#[cfg(future)] pub fn hidden() {}")
        self.check("unsupported conditional")
        extra.write_text("pub fn f() { record::apply(1); }")
        self.check("MOD-03 -> MOD-02")

    def test_cfg_coverage(self):
        with (self.unit / "Cargo.toml").open("a") as file:
            file.write('[features]\nexact-operation-count=[]\n')
        self.lock()
        for cond in ('test', 'not(test)', 'any(test,feature="exact-operation-count")',
                     'not(any(test,feature="exact-operation-count"))'):
            self.kernel.write_text(f'#[cfg({cond})] pub fn run(){{record::apply(0);}}')
            self.check("MOD-03 -> MOD-02")
        self.kernel.write_text('#[cfg(any(test,feature="exact-operation-count"))] pub fn on(){}')
        self.check()
        self.kernel.write_text('#[cfg(target_os="none")] pub fn off(){record::apply(1);}')
        self.check("unsupported conditional")
        self.kernel.write_text('#![cfg_attr(rustfmt,rustfmt::skip)]\n// #[cfg(unseen)]\n')
        self.check()

    def test_missing_analysis_and_no_bootstrap(self):
        with mock.patch.dict(os.environ, {"RUSTC_BOOTSTRAP": "rust_calls"}):
            self.check()
        with mock.patch.object(calls, "_compile", return_value="/usr/bin/env"):
            self.check("missing or unexpected analysis")
        with mock.patch.object(calls, "_compile", return_value=self.root / "absent"):
            self.check("cargo failed")
        self.lib.write_text("#![feature(never_type)]\n"+self.lib.read_text())
        self.check("E0554")


if __name__ == "__main__":
    unittest.main()
