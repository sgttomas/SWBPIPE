// rustc 1.97.1. This workspace wrapper observes D-8's type-checked source
// and any concrete uses of its generic bodies in consuming targets.
#![feature(rustc_private)]
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_lexer;
extern crate rustc_middle;
extern crate rustc_span;

use rustc_hir::{
    Expr, ExprKind,
    intravisit::{self, Visitor},
};
use rustc_middle::{
    mir::{Rvalue, StatementKind, TerminatorKind},
    ty::{
        self, TyCtxt, TypeVisitableExt,
        adjustment::{Adjust, DerefAdjustKind},
    },
};
use rustc_span::{
    Span,
    def_id::{DefId, LocalDefId},
};
use std::{collections::HashSet, env, fs, path::PathBuf};

#[derive(Default)]
struct Report(String);
impl Report {
    fn add(&mut self, fields: &[&str]) {
        assert!(fields.iter().all(|s| !s.contains(['\t', '\n', '\r'])));
        self.0.push_str(&fields.join("\t"));
        self.0.push('\n');
    }

    // Inspect source before cfg removes anything. Reject conditions for
    // which the normal, test and feature builds don't establish coverage.
    fn source(&mut self, file: &str) {
        use rustc_lexer::{FrontmatterAllowed, TokenKind, tokenize};
        self.add(&["file", file]);
        let src = fs::read_to_string(file).unwrap();
        let mut offset = 0;
        let tokens = tokenize(&src, FrontmatterAllowed::No)
            .filter_map(|t| {
                let start = offset;
                offset += t.len as usize;
                (!matches!(
                    t.kind,
                    TokenKind::Whitespace
                        | TokenKind::LineComment { .. }
                        | TokenKind::BlockComment { .. }
                ))
                .then_some(&src[start..offset])
            })
            .collect::<Vec<_>>();
        for (i, t) in tokens.iter().enumerate() {
            if *t != "[" || !matches!(tokens.get(i.wrapping_sub(1)), Some(&"#" | &"!")) {
                continue;
            }
            let attr = &tokens[i + 1..];
            if matches!(
                attr.first().map(|s| s.trim_start_matches("r#")),
                Some("cfg" | "cfg_attr")
            ) {
                let text = attr
                    .iter()
                    .take_while(|t| **t != "]")
                    .copied()
                    .collect::<String>();
                self.add(&["cfg", file, &text]);
            }
        }
    }
}
fn source(tcx: TyCtxt<'_>, span: Span) -> (String, String) {
    let span = span.source_callsite();
    if span.is_dummy() {
        return Default::default();
    }
    let pos = tcx.sess.source_map().lookup_char_pos(span.lo());
    let path = pos.file.name.clone().into_local_path().unwrap_or_default();
    (
        path.to_str().unwrap().to_owned(),
        format!("{}:{}", pos.line, pos.col.0 + 1),
    )
}

// A closure bound by a plain let can have a closed set of call sites.
// Only accept direct uses. Passing the closure on, storing it, or failing
// to see a concrete argument at even one use leaves dispatch unresolved.
fn binding(expr: &Expr<'_>) -> Option<rustc_hir::HirId> {
    if let ExprKind::Path(rustc_hir::QPath::Resolved(_, path)) = expr.kind
        && let rustc_hir::def::Res::Local(id) = path.res
    {
        return Some(id);
    }
    None
}

struct Uses<'tcx> {
    tcx: TyCtxt<'tcx>,
    local: rustc_hir::HirId,
    index: usize,
    args: Vec<Option<ty::Ty<'tcx>>>,
}
impl<'tcx> Visitor<'tcx> for Uses<'tcx> {
    fn visit_expr(&mut self, expr: &'tcx Expr<'tcx>) {
        if binding(expr) == Some(self.local) {
            let arg = if let Some((_, rustc_hir::Node::Expr(parent))) =
                self.tcx.hir_parent_iter(expr.hir_id).next()
                && let ExprKind::Call(f, args) = parent.kind
                && f.hir_id == expr.hir_id
                && let Some(arg) = args.get(self.index)
            {
                Some(
                    self.tcx
                        .typeck(expr.hir_id.owner.def_id)
                        .expr_ty(arg)
                        .peel_refs(),
                )
            } else {
                None
            };
            self.args.push(arg);
        }
        intravisit::walk_expr(self, expr);
    }
}

struct Probe {
    unit: PathBuf,
    joint: bool,
    roots: Vec<PathBuf>,
}
impl rustc_driver::Callbacks for Probe {
    fn after_analysis<'tcx>(
        &mut self,
        _: &rustc_interface::interface::Compiler,
        tcx: TyCtxt<'tcx>,
    ) -> rustc_driver::Compilation {
        let mut report = Report::default();
        report.add(&[
            "unit",
            tcx.sess.io.input.opt_path().unwrap().to_str().unwrap(),
            if tcx.sess.opts.test { "test" } else { "normal" },
        ]);
        if self.joint {
            for file in tcx.sess.source_map().files().iter() {
                if !file.is_imported() && file.is_real_file() {
                    report.source(
                        file.name
                            .clone()
                            .into_local_path()
                            .unwrap()
                            .to_str()
                            .unwrap(),
                    );
                }
            }
        }
        // Check every body, including dead code and closures. Propagate
        // concrete type arguments before inspecting unused generic bodies.
        let mut roots = tcx.hir_body_owners().collect::<Vec<_>>();
        roots.sort_by_key(|id| ty::GenericArgs::identity_for_item(tcx, *id).has_non_region_param());
        let mut seen = HashSet::new();
        let mut placed = HashSet::new();
        let mut queue = Vec::new();
        for root in roots {
            if placed.contains(&root) {
                continue;
            }
            queue.push((
                ty::Instance::new_raw(
                    root.to_def_id(),
                    ty::GenericArgs::identity_for_item(tcx, root),
                ),
                None,
            ));
            while let Some((instance, origin)) = queue.pop() {
                if !seen.insert((instance, origin)) {
                    continue;
                }
                assert!(seen.len() <= 100_000, "unbounded concrete instance graph");
                let mut calls = Calls {
                    tcx,
                    instance,
                    origin,
                    report: &mut report,
                    queue: &mut queue,
                    probe: self,
                };
                if origin.is_some() {
                    calls.external();
                } else if let Some(owner) = instance.def_id().as_local() {
                    if self.joint && !instance.args.has_non_region_param() {
                        calls.implicit();
                    }
                    placed.insert(owner);
                    calls.visit_body(tcx.hir_body_owned_by(owner));
                } else {
                    calls.external();
                }
            }
        }
        let out = PathBuf::from(env::var_os("CALL_REPORTS").unwrap())
            .join(std::process::id().to_string());
        report.add(&["complete"]);
        fs::write(out, report.0).unwrap();
        rustc_driver::Compilation::Continue
    }
}
struct Calls<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: ty::Instance<'tcx>,
    report: &'a mut Report,
    queue: &'a mut Vec<(ty::Instance<'tcx>, Option<Span>)>,
    origin: Option<Span>,
    probe: &'a Probe,
}
impl<'tcx> Calls<'_, 'tcx> {
    fn local_targets(&self, f: &Expr<'tcx>) -> Option<Vec<ty::Ty<'tcx>>> {
        use rustc_hir::{BindingMode, Node, PatKind};
        let tcx = self.tcx;
        let Node::Expr(expr) = tcx.hir_node_by_def_id(self.owner()) else {
            return None;
        };
        let ExprKind::Closure(closure) = expr.kind else {
            return None;
        };
        let id = binding(f)?;
        let index = tcx.hir_body(closure.body).params.iter().position(|param|
            matches!(param.pat.kind, PatKind::Binding(BindingMode::NONE, key, _, None) if key == id))?;
        let (_, Node::LetStmt(stmt)) = tcx.hir_parent_iter(expr.hir_id).next()? else {
            return None;
        };
        let PatKind::Binding(BindingMode::NONE, local, _, None) = stmt.pat.kind else {
            return None;
        };
        if stmt.init?.hir_id != expr.hir_id {
            return None;
        }
        let mut uses = Uses {
            tcx,
            local,
            index,
            args: Vec::new(),
        };
        for owner in tcx.hir_body_owners() {
            if owner != expr.hir_id.owner.def_id
                && tcx.typeck_root_def_id(owner.to_def_id())
                    != tcx.typeck_root_def_id(self.instance.def_id())
            {
                continue;
            }
            uses.visit_body(tcx.hir_body_owned_by(owner));
        }
        if uses.args.is_empty() {
            return None;
        }
        uses.args.into_iter().collect()
    }
    fn enforced(&self) -> bool {
        self.origin.is_some() || self.joint_def(self.instance.def_id())
    }
    fn unknown(&mut self, span: Span) {
        if self.enforced() {
            let (file, pos) = source(self.tcx, self.origin.unwrap_or(span));
            self.report.add(&["unknown", &file, &pos]);
        }
    }
    fn owner(&self) -> LocalDefId {
        self.instance.def_id().expect_local()
    }
    fn specialize(&self, args: ty::GenericArgsRef<'tcx>) -> Option<ty::GenericArgsRef<'tcx>> {
        self.instance
            .try_instantiate_mir_and_normalize_erasing_regions(
                self.tcx,
                ty::TypingEnv::fully_monomorphized(),
                ty::EarlyBinder::bind(args),
            )
            .ok()
    }

    // Only chase library machinery specialized for a product type or
    // callable. Storing a type does not, by itself, call any of its methods.
    fn carries(&self, ty: ty::Ty<'tcx>) -> bool {
        ty.walk()
            .filter_map(|a| a.as_type())
            .any(|t| match *t.kind() {
                ty::FnPtr(..) | ty::Dynamic(..) => true,
                ty::Adt(d, _) => self.application(d.did()),
                ty::FnDef(id, _) | ty::Closure(id, _) => self.application(id),
                _ => false,
            })
    }
    fn application(&self, id: DefId) -> bool {
        id.is_local()
            || !self
                .tcx
                .used_crate_source(id.krate)
                .paths()
                .any(|p| p.starts_with(env::var_os("CALL_SYSROOT").unwrap()))
    }

    fn implicit(&mut self) {
        let tcx = self.tcx;
        let body = tcx.instance_mir(self.instance.def);
        for block in body.basic_blocks.iter() {
            let term = block.terminator();
            if let TerminatorKind::Drop { place, .. } = &term.kind {
                let span = self.origin.unwrap_or(term.source_info.span);
                let Ok(ty) = self
                    .instance
                    .try_instantiate_mir_and_normalize_erasing_regions(
                        tcx,
                        ty::TypingEnv::fully_monomorphized(),
                        ty::EarlyBinder::bind(place.ty(body, tcx).ty),
                    )
                else {
                    self.unknown(span);
                    continue;
                };
                if self.carries(ty) {
                    let drop = ty::Instance::resolve_drop_glue(tcx, ty);
                    if !matches!(drop.def, ty::InstanceKind::DropGlue(_, None)) {
                        self.queue.push((drop, Some(span)));
                    }
                }
            }
            if self.origin.is_some() {
                for stmt in &block.statements {
                    if let StatementKind::Assign(assign) = &stmt.kind
                        && let Rvalue::Cast(_, operand, _) = &assign.1
                        && let ty::FnDef(id, args) = *operand.ty(body, tcx).kind()
                    {
                        self.call(stmt.source_info.span, id, args);
                    }
                }
            }
        }
    }

    // HIR is local to a crate. Cargo build also preserves generic MIR in
    // dependency metadata. Follow generic forwarding through consumers
    // and library code. Attribute library callbacks to their original site.
    fn external(&mut self) {
        let tcx = self.tcx;
        let def = self.instance.def_id();
        if matches!(self.instance.def, ty::InstanceKind::Item(_)) && !tcx.is_mir_available(def) {
            return self.unknown(tcx.def_span(def));
        }
        if self.enforced() {
            self.implicit();
        }
        let body = tcx.instance_mir(self.instance.def);
        let (owner, at) = source(tcx, tcx.def_span(def));
        let mut sites = vec![];
        for block in body.basic_blocks.iter() {
            let term = block.terminator();
            let span = term.source_info.span;
            match &term.kind {
                TerminatorKind::Call { func, .. } | TerminatorKind::TailCall { func, .. } => {
                    let (file, pos) = source(tcx, span);
                    sites.push(format!("{file}:{pos}"));
                    if let ty::FnDef(d, a) = *func.ty(body, tcx).kind() {
                        self.call(span, d, a)
                    } else if let Some(target) = self.constant_function(func, span) {
                        self.call(span, target.def_id(), target.args)
                    } else {
                        self.unknown(span)
                    }
                }
                TerminatorKind::InlineAsm { .. } => self.unknown(span),
                _ => {}
            }
        }
        if !self.enforced() || self.origin.is_some() {
            return;
        }
        let mut row = vec!["instance", &owner, &at];
        row.extend(sites.iter().map(String::as_str));
        self.report.add(&row);
    }
    // A library specialization (e.g. Vec's in-place collect) can select
    // its implementation via a const function pointer. Ask rustc which
    // function it selected for these concrete type arguments.
    fn constant_function(
        &self,
        func: &rustc_middle::mir::Operand<'tcx>,
        span: Span,
    ) -> Option<ty::Instance<'tcx>> {
        use rustc_middle::mir::interpret::{GlobalAlloc, Scalar};
        let env = ty::TypingEnv::fully_monomorphized();
        let c = self
            .instance
            .try_instantiate_mir_and_normalize_erasing_regions(
                self.tcx,
                env,
                ty::EarlyBinder::bind(func.constant()?.const_),
            )
            .ok()?;
        let Scalar::Ptr(ptr, _) = c.eval(self.tcx, env, span).ok()?.try_to_scalar()? else {
            return None;
        };
        let GlobalAlloc::Function { instance } = self.tcx.global_alloc(ptr.provenance.alloc_id())
        else {
            return None;
        };
        matches!(instance.def, ty::InstanceKind::Item(_)).then_some(instance)
    }
    fn joint_def(&self, id: DefId) -> bool {
        if id.is_local() {
            return self.probe.joint;
        }
        let (dest, _) = source(self.tcx, self.tcx.def_span(id));
        fs::canonicalize(dest).is_ok_and(|p| p.starts_with(&self.probe.unit))
    }
    fn selected_def(&self, id: DefId) -> bool {
        let (dest, _) = source(self.tcx, self.tcx.def_span(id));
        fs::canonicalize(dest)
            .is_ok_and(|p| self.probe.roots.iter().any(|root| p.starts_with(root)))
    }
    fn call(&mut self, span: Span, def: DefId, args: ty::GenericArgsRef<'tcx>) {
        let tcx = self.tcx;
        let span = self.origin.unwrap_or(span);
        let (file, pos) = source(tcx, span);
        // A concrete instantiation from a different target must still
        // account for every type-dependent source call in its body.
        if self.origin.is_none()
            && self.probe.joint
            && self.instance.def_id().is_local()
            && args.has_non_region_param()
        {
            let (owner, at) = source(tcx, tcx.def_span(self.owner()));
            self.report.add(&["generic", &owner, &at, &file, &pos]);
        }
        let symbolic = self.instance.args.has_non_region_param();
        let (env, args) = if symbolic {
            (ty::TypingEnv::post_analysis(tcx, self.owner()), args)
        } else {
            let Some(args) = self.specialize(args) else {
                return self.unknown(span);
            };
            (ty::TypingEnv::fully_monomorphized(), args)
        };
        if args.has_non_region_param() {
            // An uninstantiated site still needs a concrete witness, e.g.
            // in the test build or an integration target.
            if self.enforced() || self.joint_def(def) {
                self.report.add(&["needs", &file, &pos])
            }
            return;
        }
        // Calling &F must follow F itself. Rust also implements Fn for
        // references and Box, which would otherwise hide the actual callee.
        let (def, args) = if tcx
            .trait_of_assoc(def)
            .and_then(|id| tcx.fn_trait_kind_from_def_id(id))
            .is_some()
        {
            let mut f = args.type_at(0).peel_refs();
            while let Some(inner) = f.boxed_ty() {
                f = inner.peel_refs()
            }
            match *f.kind() {
                ty::FnDef(id, a) | ty::Closure(id, a) => (id, a),
                _ => return self.unknown(span),
            }
        } else {
            (def, args)
        };
        let Ok(Some(instance)) = ty::Instance::try_resolve(tcx, env, def, args) else {
            return self.unknown(span);
        };
        if let ty::InstanceKind::DropGlue(_, ty) = instance.def {
            if ty.is_some_and(|t| self.carries(t)) && self.enforced() {
                self.queue.push((instance, Some(span)));
            }
            return;
        }
        let (ty::InstanceKind::Item(target) | ty::InstanceKind::Intrinsic(target)) = instance.def
        else {
            return self.unknown(span);
        };
        if tcx.is_foreign_item(target) {
            return self.unknown(span);
        }
        if let Some(local) = target.as_local() {
            if tcx.hir_maybe_body_owned_by(local).is_some() {
                self.queue.push((instance, None))
            }
        } else if self.enforced()
            && !self.joint_def(target)
            && matches!(instance.def, ty::InstanceKind::Item(_))
            && !matches!(tcx.def_kind(target), rustc_hir::def::DefKind::Ctor(..))
            && instance.args.types().any(|t| self.carries(t))
        {
            self.queue.push((instance, Some(span)));
        } else if instance.args.types().next().is_some() && self.selected_def(target) {
            self.queue.push((instance, None));
        }
        // A consumer may call one of the two parts and not the other.
        // For a generic body instantiated by yet another crate, report
        // the artifact that owns that body, not the final build target.
        let (kind, provider) = if self.enforced() {
            ("call", target)
        } else if self.joint_def(target) {
            ("incoming", self.instance.def_id())
        } else {
            return;
        };
        let artifact = if provider.is_local() {
            String::new()
        } else {
            let src = tcx.used_crate_source(provider.krate);
            let path = src
                .rmeta
                .as_ref()
                .or_else(|| src.paths().next())
                .expect("missing compiler artifact")
                .canonicalize()
                .unwrap();
            // Synthetic test main has no source file.
            if file.is_empty()
                && tcx.sess.opts.test
                && path.starts_with(env::var_os("CALL_SYSROOT").unwrap())
                && tcx.crate_name(target.krate).as_str() == "test"
                && tcx.item_name(target).as_str() == "test_main_static"
            {
                return;
            }
            path.into_os_string().into_string().unwrap()
        };
        let (dest, _) = source(tcx, tcx.def_span(target));
        self.report.add(&[kind, &file, &pos, &artifact, &dest]);
    }
}
impl<'tcx> Visitor<'tcx> for Calls<'_, 'tcx> {
    fn visit_expr(&mut self, expr: &'tcx Expr<'tcx>) {
        let results = self.tcx.typeck(self.owner());
        let mut ty = results.expr_ty(expr);
        for adj in results.expr_adjustments(expr) {
            if let Adjust::Deref(DerefAdjustKind::Overloaded(deref)) = adj.kind {
                self.call(
                    expr.span,
                    deref.method_call(self.tcx),
                    self.tcx.mk_args(&[ty.into()]),
                );
            }
            ty = adj.target;
        }
        match expr.kind {
            ExprKind::Call(..)
            | ExprKind::MethodCall(..)
            | ExprKind::Unary(..)
            | ExprKind::Binary(..)
            | ExprKind::AssignOp(..)
            | ExprKind::Index(..) => {
                if let ExprKind::Call(f, _) = expr.kind
                    && matches!(results.expr_ty(f).peel_refs().kind(), ty::Dynamic(..))
                    && let Some(targets) = self.local_targets(f)
                {
                    for target in targets {
                        match *target.kind() {
                            ty::FnDef(id, a) | ty::Closure(id, a) => self.call(expr.span, id, a),
                            _ => self.unknown(expr.span),
                        }
                    }
                } else if let Some(def) = results.type_dependent_def_id(expr.hir_id) {
                    self.call(expr.span, def, results.node_args(expr.hir_id));
                } else if let ExprKind::Call(f, _) = expr.kind {
                    if let ty::FnDef(def, args) = *results.expr_ty_adjusted(f).kind() {
                        self.call(expr.span, def, args)
                    } else {
                        self.unknown(expr.span)
                    }
                } else if matches!(expr.kind, ExprKind::MethodCall(..)) {
                    self.unknown(expr.span)
                }
            }
            // A joint function imported as a value is still a dependency
            // of the consumer. Also follow concrete generic forwarders.
            ExprKind::Path(..) if !self.probe.joint => {
                if let ty::FnDef(def, args) = *results.expr_ty(expr).kind()
                    && !def.is_local()
                    && (self.joint_def(def)
                        || (args.types().next().is_some() && self.selected_def(def)))
                {
                    self.call(expr.span, def, args)
                }
            }
            ExprKind::Closure(..) => {
                if !self.instance.args.has_non_region_param()
                    && let ty::Closure(id, a) = *results.expr_ty(expr).kind()
                {
                    if let Some(args) = self.specialize(a) {
                        self.queue.push((ty::Instance::new_raw(id, args), None))
                    } else {
                        self.unknown(expr.span)
                    }
                }
            }
            ExprKind::InlineAsm(..) => self.unknown(expr.span),
            _ => {}
        }
        intravisit::walk_expr(self, expr);
    }
}
fn main() {
    assert!(env::var_os("RUSTC_BOOTSTRAP").is_none());
    let args = env::args().skip(1).collect::<Vec<_>>();
    if let Some(root) = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from)
        && args.iter().any(|s| s == "--crate-name")
        && env::split_paths(&env::var_os("CALL_TARGETS").unwrap()).any(|p| p == root)
    {
        let unit = PathBuf::from(env::var_os("CALL_UNIT").unwrap());
        rustc_driver::run_compiler(
            &args,
            &mut Probe {
                roots: env::split_paths(&env::var_os("CALL_TARGETS").unwrap()).collect(),
                joint: root == unit,
                unit,
            },
        );
    } else {
        std::process::exit(
            std::process::Command::new(&args[0])
                .args(&args[1..])
                .status()
                .unwrap()
                .code()
                .unwrap_or(1),
        );
    }
}
