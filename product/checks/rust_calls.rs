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
        adjustment::{Adjust, DerefAdjustKind, PointerCoercion},
    },
};
use rustc_span::{
    FileName, RemapPathScopeComponents, Span,
    def_id::{DefId, LocalDefId},
    source_map::{FileLoader, RealFileLoader},
};
use std::{
    collections::{HashMap, HashSet},
    env, fs, io,
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex},
};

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

#[derive(Clone, Default)]
struct Reads {
    text: Arc<Mutex<HashMap<PathBuf, usize>>>,
    embedded: Arc<Mutex<HashSet<PathBuf>>>,
}

impl FileLoader for Reads {
    fn file_exists(&self, path: &Path) -> bool {
        RealFileLoader.file_exists(path)
    }

    fn read_file(&self, path: &Path) -> io::Result<String> {
        let text = RealFileLoader.read_file(path)?;
        let mut reads = self.text.lock().unwrap();
        *reads.entry(path.to_owned()).or_default() += 1;
        Ok(text)
    }

    fn read_binary_file(&self, path: &Path) -> io::Result<Arc<[u8]>> {
        let bytes = RealFileLoader.read_binary_file(path)?;
        self.embedded.lock().unwrap().insert(path.canonicalize()?);
        Ok(bytes)
    }

    fn current_directory(&self) -> io::Result<PathBuf> {
        RealFileLoader.current_directory()
    }
}

fn snippet_path(tcx: TyCtxt<'_>, name: &FileName) -> Option<PathBuf> {
    let FileName::Real(name) = name else {
        return None;
    };
    if let Some(path) = name.local_path() {
        return Some(path.to_owned());
    }
    // Why: Rustc reverses a remap only when a single nontrivial prefix matches the diagnostic path.
    let shown = name.path(RemapPathScopeComponents::DIAGNOSTICS);
    let mut matches = tcx
        .sess
        .opts
        .remap_path_prefix
        .iter()
        .filter_map(|(from, to)| {
            if !to
                .components()
                .any(|part| matches!(part, Component::Normal(_)))
            {
                return None;
            }
            Some(from.join(shown.strip_prefix(to).ok()?))
        });
    match (matches.next(), matches.next()) {
        (Some(path), None) => Some(path),
        _ => Some(shown.to_owned()),
    }
}

struct Probe {
    reads: Reads,
    embedded_only: HashSet<PathBuf>,
    unit: PathBuf,
    joint: bool,
    roots: Vec<PathBuf>,
}
impl rustc_driver::Callbacks for Probe {
    fn config(&mut self, config: &mut rustc_interface::interface::Config) {
        if self.joint {
            assert!(config.file_loader.is_none());
            config.file_loader = Some(Box::new(self.reads.clone()));
        }
    }

    fn after_expansion<'tcx>(
        &mut self,
        _: &rustc_interface::interface::Compiler,
        tcx: TyCtxt<'tcx>,
    ) -> rustc_driver::Compilation {
        if self.joint {
            // Why: Resolving unused imports can load a macro snippet even without emitting a diagnostic.
            let mut text = self.reads.text.lock().unwrap();
            for file in tcx.sess.source_map().files().iter() {
                if file.is_imported()
                    && file.external_src.read().get_source().is_some()
                    && let Some(path) = snippet_path(tcx, &file.name)
                    && let Some(count) = text.get_mut(&path)
                {
                    *count = count.checked_sub(1).unwrap();
                }
            }
            self.embedded_only = self.reads.embedded.lock().unwrap().clone();
            for (path, count) in text.iter() {
                if *count > 0 {
                    self.embedded_only.remove(&path.canonicalize().unwrap());
                }
            }
        }
        rustc_driver::Compilation::Continue
    }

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
                    let path = file.name.clone().into_local_path().unwrap();
                    if self.embedded_only.contains(&path.canonicalize().unwrap()) {
                        continue;
                    }
                    report.source(path.to_str().unwrap());
                }
            }
        }
        // Check every body, including dead code and closures. Propagate
        // concrete type arguments before inspecting unused generic bodies.
        let mut roots = tcx.hir_body_owners().collect::<Vec<_>>();
        roots.sort_by_key(|id| ty::GenericArgs::identity_for_item(tcx, *id).has_non_region_param());
        let mut seen = HashSet::new();
        let mut instances = HashSet::new();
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
                // Why: One specialization can need permission checks at many distinct call sites.
                instances.insert(instance);
                assert!(
                    instances.len() <= 100_000,
                    "unbounded concrete instance graph"
                );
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
                    calls.implicit();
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
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Origin {
    site: Span,
    caller: DefId,
    key: Option<DefId>,
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Erased,
    Key,
    Joint,
}

struct Calls<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: ty::Instance<'tcx>,
    report: &'a mut Report,
    queue: &'a mut Vec<(ty::Instance<'tcx>, Option<Origin>)>,
    origin: Option<Origin>,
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
    // A bare pointer passed into an opaque callee has no type arguments
    // to follow. Only trust a concrete coercion, including an immutable
    // binding whose initializer we also visit.
    fn before_coercion(&self, expr: &'tcx Expr<'tcx>) -> Option<ty::Ty<'tcx>> {
        use rustc_hir::{BindingMode, Node, PatKind};
        let tcx = self.tcx;
        let mut arg = expr;
        if let Some(id) = binding(expr) {
            let (_, Node::LetStmt(stmt)) = tcx.hir_parent_iter(id).next()? else {
                return None;
            };
            if !matches!(
                stmt.pat.kind,
                PatKind::Binding(BindingMode::NONE, _, _, None)
            ) {
                return None;
            }
            arg = stmt.init?;
        }
        if let ExprKind::Cast(inner, _) = arg.kind {
            arg = inner;
        }
        Some(tcx.typeck(self.owner()).expr_ty(arg))
    }
    fn origin_for(&self, span: Span, key: Option<DefId>) -> Origin {
        Origin {
            site: self.origin.map(|o| o.site).unwrap_or(span),
            caller: self.caller(),
            key,
        }
    }
    fn caller(&self) -> DefId {
        self.origin
            .map(|o| o.caller)
            .unwrap_or(self.instance.def_id())
    }
    fn enforced(&self) -> bool {
        self.joint_def(self.caller())
    }
    fn unknown(&mut self, span: Span) {
        if self.enforced() || self.origin.is_some() {
            let (file, pos) = source(self.tcx, self.origin.map(|o| o.site).unwrap_or(span));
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
        let mut walk = ty.walk();
        while let Some(arg) = walk.next() {
            let Some(t) = arg.as_type() else { continue };
            let relevant = |id| {
                if self.enforced() {
                    self.application(id)
                } else {
                    self.joint_def(id)
                }
            };
            if match *t.kind() {
                ty::FnPtr(..) | ty::Dynamic(..) => self.enforced(),
                ty::Adt(d, _) => {
                    relevant(d.did())
                        || (d.did().is_local()
                            && !t.has_non_region_param()
                            && !t.has_escaping_bound_vars()
                            && t.needs_drop(self.tcx, ty::TypingEnv::fully_monomorphized())
                            && self.contains_target(t, Target::Joint))
                }
                ty::FnDef(id, _) => relevant(id),
                ty::Closure(id, a) => {
                    // Why: A closure capturing only a raw pointer can still drop its parent's T.
                    walk.skip_current_subtree();
                    relevant(id)
                        || self.carries(a.as_closure().tupled_upvars_ty())
                        || a.as_closure()
                            .parent_args()
                            .iter()
                            .filter_map(|a| a.as_type())
                            .any(|t| self.carries(t))
                }
                _ => false,
            } {
                return true;
            }
        }
        false
    }
    fn application(&self, id: DefId) -> bool {
        id.is_local()
            || !self.tcx.used_crate_source(id.krate).paths().any(|p| {
                p.canonicalize()
                    .is_ok_and(|path| path.starts_with(env::var_os("CALL_SYSROOT").unwrap()))
            })
    }

    fn implicit(&mut self) {
        let tcx = self.tcx;
        let body = tcx.instance_mir(self.instance.def);
        for block in body.basic_blocks.iter() {
            let term = block.terminator();
            if let TerminatorKind::Drop { place, .. } = &term.kind {
                let span = self.origin.map(|o| o.site).unwrap_or(term.source_info.span);
                let raw = place.ty(body, tcx).ty;
                // A generic body can drop a fully concrete local even
                // before any consumer has instantiated the function.
                if self.instance.args.has_non_region_param() && raw.has_non_region_param() {
                    continue;
                }
                let Ok(ty) = self
                    .instance
                    .try_instantiate_mir_and_normalize_erasing_regions(
                        tcx,
                        ty::TypingEnv::fully_monomorphized(),
                        ty::EarlyBinder::bind(raw),
                    )
                else {
                    self.unknown(span);
                    continue;
                };
                if self.carries(ty) {
                    let drop = ty::Instance::resolve_drop_glue(tcx, ty);
                    if !matches!(drop.def, ty::InstanceKind::DropGlue(_, None)) {
                        self.queue.push((drop, Some(self.origin_for(span, None))));
                    }
                }
            }
            if self.origin.is_some() {
                for stmt in &block.statements {
                    if let StatementKind::Assign(assign) = &stmt.kind
                        && let Rvalue::Cast(kind, operand, target) = &assign.1
                    {
                        let span = stmt.source_info.span;
                        let from = operand.ty(body, tcx);
                        if let ty::FnDef(id, args) = *from.kind() {
                            self.call(span, id, args);
                        } else if matches!(
                            kind,
                            rustc_middle::mir::CastKind::PointerCoercion(
                                PointerCoercion::Unsize,
                                _
                            )
                        ) {
                            self.erased(span, from, *target);
                        }
                    }
                }
            }
        }
    }

    fn argument_type(&self, raw: ty::Ty<'tcx>) -> Option<ty::Ty<'tcx>> {
        self.instance
            .try_instantiate_mir_and_normalize_erasing_regions(
                self.tcx,
                ty::TypingEnv::fully_monomorphized(),
                ty::EarlyBinder::bind(raw),
            )
            .ok()
    }

    fn concrete_array(&self, expr: &'tcx Expr<'tcx>) -> bool {
        let ExprKind::AddrOf(_, _, array) = expr.kind else {
            return false;
        };
        let ExprKind::Array(items) = array.kind else {
            return false;
        };
        let types = self.tcx.typeck(self.owner());
        // Why: The visitor must see a fresh conversion for every element before the slice is passed on.
        !items.is_empty()
            && items.iter().all(|item| {
                let Some(from) = self.argument_type(types.expr_ty(item)) else {
                    return false;
                };
                !from.has_non_region_param()
                    && !self.contains_erased_target(from)
                    && types
                        .expr_adjustments(item)
                        .iter()
                        .any(|adj| matches!(adj.kind, Adjust::Pointer(PointerCoercion::Unsize)))
            })
    }

    // Why: The visitor checks a named key even in a freshly constructed wrapper.
    fn concrete_key_argument(&self, mut expr: &'tcx Expr<'tcx>) -> bool {
        while let ExprKind::AddrOf(_, _, inner) = expr.kind {
            expr = inner;
        }
        if let ExprKind::Call(ctor, [field]) = expr.kind
            && let ty::FnDef(def, _) = *self.tcx.typeck(self.owner()).expr_ty(ctor).kind()
            && matches!(self.tcx.def_kind(def), rustc_hir::def::DefKind::Ctor(..))
        {
            expr = field;
        }
        self.key_definition(expr)
            .and_then(|key| self.key_target(key))
            .is_some()
    }

    // Why: A non-generic struct can hide a callback in one of its fields.
    fn contains_erased_target(&self, root: ty::Ty<'tcx>) -> bool {
        self.contains_target(root, Target::Erased)
    }

    fn contains_target(&self, root: ty::Ty<'tcx>, target: Target) -> bool {
        let mut pending_types = vec![root];
        let mut seen = HashSet::new();
        let mut inspected = 0;
        while let Some(item) = pending_types.pop() {
            if !seen.insert(item) {
                continue;
            }
            let mut walk = item.walk();
            while let Some(arg) = walk.next() {
                // Why: A recursively growing type can repeat subtrees exponentially.
                inspected += 1;
                if inspected > 16384 {
                    return true;
                }
                let Some(t) = arg.as_type() else { continue };
                if t != item && !seen.insert(t) {
                    walk.skip_current_subtree();
                    continue;
                }
                match *t.kind() {
                    ty::Adt(def, _) if def.is_phantom_data() => walk.skip_current_subtree(),
                    ty::Adt(def, _) if target == Target::Joint && self.joint_def(def.did()) => {
                        return true;
                    }
                    ty::Adt(def, _)
                        if (target == Target::Erased
                            && Some(def.did()) == self.tcx.lang_items().format_arguments())
                            || (target != Target::Joint
                                && self
                                    .tcx
                                    .is_diagnostic_item(rustc_span::sym::LocalKey, def.did())) =>
                    {
                        return true;
                    }
                    ty::Alias(..) | ty::FnPtr(..) | ty::Dynamic(..) if target == Target::Erased => {
                        return true;
                    }
                    ty::Alias(a)
                        if target == Target::Key && matches!(a.kind, ty::Opaque { .. }) =>
                    {
                        // Why: An opaque iterator can expose keys through Item without storing any.
                        for bound in self
                            .tcx
                            .explicit_item_bounds(a.kind.def_id())
                            .iter_instantiated_copied(self.tcx, a.args)
                        {
                            let (clause, _) = bound.skip_norm_wip();
                            if let ty::ClauseKind::Projection(projection) = self
                                .tcx
                                .instantiate_bound_regions_with_erased(clause.kind())
                                && let Some(value) = projection.term.as_type()
                            {
                                pending_types.push(value);
                            }
                        }
                        if let Some(hidden) = self.argument_type(t) {
                            pending_types.push(hidden);
                        }
                    }
                    ty::Closure(_, args) => {
                        walk.skip_current_subtree();
                        pending_types.push(args.as_closure().tupled_upvars_ty());
                    }
                    ty::Adt(def, args) if self.application(def.did()) => {
                        for field in def.all_fields() {
                            let Ok(field_ty) = self.tcx.try_normalize_erasing_regions(
                                ty::TypingEnv::fully_monomorphized(),
                                field.ty(self.tcx, args),
                            ) else {
                                return true;
                            };
                            pending_types.push(field_ty);
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }

    // Why: A derived method can dispatch on a concrete field despite a generic hasher.
    fn derived_field(&self, def: DefId, args: ty::GenericArgsRef<'tcx>) -> bool {
        self.tcx
            .impl_of_assoc(self.instance.def_id())
            .is_some_and(|i| self.tcx.is_builtin_derived(i))
            && self.tcx.trait_of_assoc(def).is_some()
            && !args.type_at(0).has_non_region_param()
    }

    fn check_arguments(
        &mut self,
        def: DefId,
        args: ty::GenericArgsRef<'tcx>,
        inputs: impl Iterator<Item = &'tcx Expr<'tcx>>,
    ) -> bool {
        if def.is_local() || !self.enforced() {
            return false;
        }
        let supplier = self.application(def);
        if !supplier && args.types().next().is_some() {
            return false;
        }
        let types = self.tcx.typeck(self.owner());
        for input in inputs {
            let raw = types.expr_ty(input);
            // Why: For a dependent input, dispatch requires a concrete witness at this same call site.
            if self.instance.args.has_non_region_param()
                && args.has_non_region_param()
                && raw.has_non_region_param()
                && !self.derived_field(def, args)
            {
                continue;
            }
            let Some(ty) = self.argument_type(raw) else {
                self.unknown(input.span);
                continue;
            };
            if ty.is_fn_ptr() {
                if !self
                    .before_coercion(input)
                    .and_then(|t| self.argument_type(t))
                    .is_some_and(|t| matches!(t.kind(), ty::FnDef(..) | ty::Closure(..)))
                {
                    self.unknown(input.span);
                }
            } else if supplier && !self.concrete_array(input) {
                let deref = types
                    .expr_adjustments(input)
                    .iter()
                    .any(|a| matches!(a.kind, Adjust::Deref(DerefAdjustKind::Overloaded(_))));
                // Why: The visitor can place a direct conversion at an immutable initializer.
                let known = ty.peel_refs().is_trait()
                    && self
                        .before_coercion(input)
                        .and_then(|t| self.argument_type(t))
                        .is_some_and(|t| !self.contains_erased_target(t));
                if (deref
                    && self
                        .argument_type(types.expr_ty_adjusted(input))
                        .is_none_or(|t| self.contains_erased_target(t)))
                    || (!known
                        && self.contains_erased_target(ty)
                        && !self.concrete_key_argument(input))
                {
                    self.unknown(input.span);
                }
            }
        }
        supplier
    }

    // Account for a callback at the last point before the concrete
    // target is erased behind a trait object in a generic adapter.
    fn erased(&mut self, span: Span, from: ty::Ty<'tcx>, to: ty::Ty<'tcx>) {
        let tcx = self.tcx;
        let Ok((from, to)) = self
            .instance
            .try_instantiate_mir_and_normalize_erasing_regions(
                tcx,
                ty::TypingEnv::fully_monomorphized(),
                ty::EarlyBinder::bind((from, to)),
            )
        else {
            return self.unknown(span);
        };
        if !self.carries(from) || !to.walk().filter_map(|a| a.as_type()).any(|t| t.is_trait()) {
            return;
        }
        let (Some(target), Some(object)) = (from.builtin_deref(true), to.builtin_deref(true))
        else {
            return self.unknown(span);
        };
        if let ty::FnDef(id, a) | ty::Closure(id, a) = *target.kind() {
            return self.call(span, id, a);
        }
        if target.has_non_region_param() || object.has_non_region_param() {
            return self.unknown(span);
        }
        let ty::Dynamic(bounds, ..) = object.kind() else {
            return self.unknown(span);
        };
        if target.is_trait() || target.is_fn_ptr() {
            return self.unknown(span);
        }
        // Trait-object coercion publishes these concrete implementations
        // for dispatch. Include supertraits and the compiler's drop glue.
        if let Some(principal) = bounds.principal() {
            let trait_ref =
                tcx.instantiate_bound_regions_with_erased(principal.with_self_ty(tcx, target));
            for entry in tcx.vtable_entries(trait_ref) {
                if let ty::VtblEntry::Method(method) = entry {
                    self.call(span, method.def_id(), method.args);
                }
            }
        }
        if target.needs_drop(tcx, ty::TypingEnv::fully_monomorphized()) {
            self.queue.push((
                ty::Instance::resolve_drop_glue(tcx, target),
                Some(self.origin_for(span, None)),
            ));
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
        self.implicit();
        let body = tcx.instance_mir(self.instance.def);
        let (owner, at) = source(tcx, tcx.def_span(def));
        let mut sites = vec![];
        for block in body.basic_blocks.iter() {
            let term = block.terminator();
            let span = term.source_info.span;
            match &term.kind {
                TerminatorKind::Call { func, args, .. }
                | TerminatorKind::TailCall { func, args, .. } => {
                    let (file, pos) = source(tcx, span);
                    sites.push(format!("{file}:{pos}"));
                    if let ty::FnDef(d, a) = *func.ty(body, tcx).kind() {
                        // Why: A consumer can erase a concrete value just before a supplier call.
                        let direct = if self.enforced()
                            && !d.is_local()
                            && self.application(d)
                            && args.len() == 1
                            && let Some(place) = args[0].node.place()
                            && let Some(local) = place.as_local()
                            && let Some(stmt) = block.statements.last()
                            && let StatementKind::Assign(assign) = &stmt.kind
                            && assign.0.as_local() == Some(local)
                            && let Rvalue::Cast(
                                rustc_middle::mir::CastKind::PointerCoercion(
                                    PointerCoercion::Unsize,
                                    _,
                                ),
                                operand,
                                target,
                            ) = &assign.1
                            && let Some(from) = self.argument_type(operand.ty(body, tcx))
                            && !self.contains_erased_target(from)
                        {
                            self.erased(span, operand.ty(body, tcx), *target);
                            true
                        } else {
                            false
                        };
                        let key = self.origin.and_then(|o| o.key).filter(|_| {
                            self.local_key_method(def)
                                && self.local_key_method(d)
                                && args
                                    .first()
                                    .and_then(|arg| arg.node.place())
                                    .and_then(|p| p.as_local())
                                    .is_some_and(|l| l.as_usize() == 1)
                        });
                        let key = key.or_else(|| {
                            if self.local_key_method(d) && self.application(def) {
                                self.promoted_key(body, &args.first()?.node)
                            } else {
                                None
                            }
                        });
                        self.dispatch(span, d, a, direct, key, None);
                    } else if let Some(target) = self.constant_function(func, span) {
                        self.call(span, target.def_id(), target.args)
                    } else if let Some(key) = self.origin.and_then(|o| o.key)
                        && self.local_key_method(def)
                        && let Some((id, args)) = self.key_accessor(key, block, func)
                    {
                        self.call(span, id, args)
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
    fn local_key_method(&self, def: DefId) -> bool {
        use rustc_hir::def::DefKind;
        if !matches!(self.tcx.def_kind(def), DefKind::AssocFn)
            || !self.tcx.associated_item(def).is_method()
        {
            return false;
        }
        self.tcx
            .get_diagnostic_item(rustc_span::sym::LocalKey)
            .is_some_and(|key| self.tcx.inherent_impls(key).contains(&self.tcx.parent(def)))
    }
    fn key_accessor(
        &self,
        key: DefId,
        block: &rustc_middle::mir::BasicBlockData<'tcx>,
        func: &rustc_middle::mir::Operand<'tcx>,
    ) -> Option<(DefId, ty::GenericArgsRef<'tcx>)> {
        use rustc_middle::mir::{Operand, ProjectionElem};
        // Why: LocalKey::set prepares the initial value between loading the accessor and calling it.
        let callee = func.place()?.as_local()?;
        let mut statements = block.statements.iter().rev();
        let src = loop {
            match &statements.next()?.kind {
                StatementKind::StorageLive(other) if *other != callee => continue,
                StatementKind::Assign(assign) if assign.0.as_local()? != callee => continue,
                StatementKind::Assign(assign) => {
                    let Rvalue::Use(Operand::Copy(src), ..) = &assign.1 else {
                        return None;
                    };
                    break src;
                }
                _ => return None,
            }
        };
        let [ProjectionElem::Deref, ProjectionElem::Field(index, _)] = src.projection[..] else {
            return None;
        };
        if src.local.as_usize() != 1 || index.as_usize() != 0 {
            return None;
        }
        self.key_target(key)
    }
    fn key_target(&self, key: DefId) -> Option<(DefId, ty::GenericArgsRef<'tcx>)> {
        use rustc_middle::mir::{
            ConstValue,
            interpret::{GlobalAlloc, Scalar},
        };
        let ConstValue::Scalar(Scalar::Ptr(ptr, _)) = self.tcx.const_eval_poly(key).ok()? else {
            return None;
        };
        let GlobalAlloc::Function { instance } = self.tcx.global_alloc(ptr.provenance.alloc_id())
        else {
            return None;
        };
        if let ty::InstanceKind::ClosureOnceShim { .. } = instance.def
            && let ty::Closure(id, args) = *instance.args.type_at(0).kind()
            && self.tcx.is_descendant_of(id, key)
        {
            Some((id, args))
        } else {
            None
        }
    }
    fn local_key(&self, def: DefId, receiver: &Expr<'tcx>) -> Option<DefId> {
        if !self.local_key_method(def) {
            return None;
        }
        self.key_definition(receiver)
    }
    fn key_definition(&self, mut receiver: &Expr<'tcx>) -> Option<DefId> {
        while let ExprKind::AddrOf(_, _, inner) = receiver.kind {
            receiver = inner;
        }
        let ExprKind::Path(path) = receiver.kind else {
            return None;
        };
        let rustc_hir::def::Res::Def(rustc_hir::def::DefKind::Const { .. }, key) = self
            .tcx
            .typeck(self.owner())
            .qpath_res(&path, receiver.hir_id)
        else {
            return None;
        };
        self.declared_key(key)
    }
    fn declared_key(&self, key: DefId) -> Option<DefId> {
        let origin = self
            .tcx
            .def_span(key)
            .ctxt()
            .outer_expn_data()
            .macro_def_id?;
        ((self.enforced() || key.is_local() || self.joint_def(key))
            && !self.application(origin)
            && self.tcx.crate_name(origin.krate).as_str() == "std")
            .then_some(key)
    }
    // Why: Only the promoted borrow identifies the key in a downstream body without local HIR.
    fn promoted_key(
        &self,
        body: &rustc_middle::mir::Body<'tcx>,
        receiver: &rustc_middle::mir::Operand<'tcx>,
    ) -> Option<DefId> {
        use rustc_middle::mir::{
            Const, Local, Location, RETURN_PLACE,
            visit::{NonMutatingUseContext, PlaceContext, Visitor},
        };
        struct Writes {
            local: Local,
            stores: Vec<Location>,
        }
        impl<'tcx> Visitor<'tcx> for Writes {
            fn visit_local(&mut self, local: Local, context: PlaceContext, loc: Location) {
                if local == self.local
                    && (context.is_mutating_use()
                        || matches!(
                            context,
                            PlaceContext::NonMutatingUse(NonMutatingUseContext::RawBorrow)
                        ))
                {
                    self.stores.push(loc);
                }
            }
        }
        // Why: Evaluating later arguments can cross blocks after rustc loads the receiver.
        let local = receiver.place()?.as_local()?;
        if local.as_usize() <= body.arg_count {
            return None;
        }
        let mut writes = Writes {
            local,
            stores: vec![],
        };
        writes.visit_body(body);
        let [site] = writes.stores[..] else {
            return None;
        };
        let stmt = body.basic_blocks[site.block]
            .statements
            .get(site.statement_index)?;
        let StatementKind::Assign(load) = &stmt.kind else {
            return None;
        };
        if load.0.as_local()? != local {
            return None;
        }
        let Rvalue::Use(value, ..) = &load.1 else {
            return None;
        };
        let Const::Unevaluated(reference, _) = value.constant()?.const_ else {
            return None;
        };
        if reference.def != self.instance.def_id() {
            return None;
        }
        let body = &self.tcx.promoted_mir(reference.def)[reference.promoted?];
        if body.basic_blocks.len() != 1 {
            return None;
        }
        let only = &body.basic_blocks[rustc_middle::mir::START_BLOCK];
        let [init, borrow] = &only.statements[..] else {
            return None;
        };
        let StatementKind::Assign(place) = &borrow.kind else {
            return None;
        };
        let Rvalue::Ref(_, _, target) = &place.1 else {
            return None;
        };
        let StatementKind::Assign(assign) = &init.kind else {
            return None;
        };
        if place.0.as_local()? != RETURN_PLACE || target.as_local()? != assign.0.as_local()? {
            return None;
        }
        let Rvalue::Use(value, ..) = &assign.1 else {
            return None;
        };
        let Const::Unevaluated(key, _) = value.constant()?.const_ else {
            return None;
        };
        if key.promoted.is_some()
            || !matches!(
                self.tcx.def_kind(key.def),
                rustc_hir::def::DefKind::Const { .. }
            )
        {
            return None;
        }
        self.declared_key(key.def)
    }
    // Why: A library can produce a key from an erased value without naming its accessor.
    fn key_input(&self, expr: &'tcx Expr<'tcx>) -> bool {
        let types = self.tcx.typeck(self.owner());
        let key = self.tcx.get_diagnostic_item(rustc_span::sym::LocalKey);
        let has_key = |input: &'tcx Expr<'tcx>| {
            let mut types = types.expr_ty(input).walk().filter_map(|arg| arg.as_type());
            types.any(|t| matches!(t.kind(), ty::Adt(adt, _) if Some(adt.did()) == key))
        };
        match expr.kind {
            ExprKind::MethodCall(_, receiver, inputs, _) => {
                has_key(receiver) || inputs.iter().any(|input| self.concrete_key_argument(input))
            }
            ExprKind::Call(_, [first, rest @ ..]) => {
                has_key(first) || rest.iter().any(|input| self.concrete_key_argument(input))
            }
            _ => false,
        }
    }
    fn check_key_value(
        &mut self,
        expr: &'tcx Expr<'tcx>,
        value: ty::Ty<'tcx>,
        producer: Option<DefId>,
    ) {
        if !matches!(
            value.peel_refs().kind(),
            ty::Adt(..)
                | ty::Tuple(..)
                | ty::Array(..)
                | ty::Slice(..)
                | ty::FnPtr(..)
                | ty::RawPtr(..)
                | ty::Alias(..)
                | ty::Dynamic(..)
        ) {
            return;
        }
        if !self.probe.joint {
            let types = self.tcx.typeck(self.owner());
            // Why: A consumer can import a key inside a joint static or returned struct.
            let imported = producer.or_else(|| match expr.kind {
                ExprKind::Path(path) => types.qpath_res(&path, expr.hir_id).opt_def_id(),
                ExprKind::Field(base, _) => types
                    .expr_ty_adjusted(base)
                    .peel_refs()
                    .ty_adt_def()
                    .map(|adt| adt.did()),
                _ => None,
            });
            if !imported.is_some_and(|def| !def.is_local() && self.joint_def(def))
                || !self.contains_target(value, Target::Key)
            {
                return;
            }
        } else {
            let key = self.tcx.get_diagnostic_item(rustc_span::sym::LocalKey);
            let mut types = value.walk().filter_map(|arg| arg.as_type());
            if !types.any(|t| match t.kind() {
                ty::Adt(adt, _) => Some(adt.did()) == key,
                ty::Alias(a) if matches!(a.kind, ty::Opaque { .. }) => {
                    self.contains_target(t, Target::Key)
                }
                _ => false,
            }) {
                return;
            }
        }
        if let Some(def) = producer {
            if matches!(self.tcx.def_kind(def), rustc_hir::def::DefKind::Ctor(..)) {
                return;
            }
            if !self.application(def) {
                let owner = self.instance.def_id();
                if self.key_input(expr)
                    || (matches!(
                        self.tcx.def_kind(owner),
                        rustc_hir::def::DefKind::Const { .. }
                    ) && self
                        .declared_key(owner)
                        .and_then(|key| self.key_target(key))
                        .is_some())
                {
                    return;
                }
            }
        }
        // Why: An empty variant such as None has no value carrying the accessor.
        if producer.is_none()
            && let ExprKind::Path(path) = expr.kind
            && matches!(
                self.tcx.typeck(self.owner()).qpath_res(&path, expr.hir_id),
                rustc_hir::def::Res::Def(rustc_hir::def::DefKind::Ctor(..), _)
            )
        {
            return;
        }
        // Why: Passing or returning a key exposes its accessor without a direct method call.
        if let Some(key) = self.key_definition(expr)
            && let Some((id, args)) = self.key_target(key)
        {
            return self.call(expr.span, id, args);
        }
        let (file, pos) = source(self.tcx, expr.span);
        self.report.add(&["unknown", &file, &pos]);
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
        self.dispatch(span, def, args, false, None, None)
    }

    fn dispatch(
        &mut self,
        span: Span,
        def: DefId,
        args: ty::GenericArgsRef<'tcx>,
        inspected: bool,
        key: Option<DefId>,
        result: Option<(&'tcx Expr<'tcx>, ty::Ty<'tcx>)>,
    ) {
        let tcx = self.tcx;
        let span = self.origin.map(|o| o.site).unwrap_or(span);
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
        if args.has_non_region_param() && !(symbolic && self.derived_field(def, args)) {
            if let Some((expr, value)) = result {
                self.check_key_value(expr, value, Some(def));
            }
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
                ty::Adt(..) => (def, args),
                _ => return self.unknown(span),
            }
        } else {
            (def, args)
        };
        let Ok(Some(instance)) = ty::Instance::try_resolve(tcx, env, def, args) else {
            return self.unknown(span);
        };
        if let ty::InstanceKind::DropGlue(_, ty) = instance.def {
            if ty.is_some_and(|t| self.carries(t)) {
                self.queue
                    .push((instance, Some(self.origin_for(span, None))));
            }
            return;
        }
        let (ty::InstanceKind::Item(target)
        | ty::InstanceKind::Intrinsic(target)
        | ty::InstanceKind::CloneShim(target, _)) = instance.def
        else {
            return self.unknown(span);
        };
        if let Some((expr, value)) = result {
            // Why: A library blanket impl can forward through the product's conversion trait.
            let producer = if tcx.trait_of_assoc(def).is_some()
                && let ty::Adt(adt, _) = args.type_at(0).peel_refs().kind()
                && !self.application(target)
            {
                adt.did()
            } else {
                target
            };
            self.check_key_value(expr, value, Some(producer));
        }
        if tcx.is_foreign_item(target) {
            return self.unknown(span);
        }
        // Why: A product key is a call target even when the callback and value are standard types.
        if self.enforced()
            && key.is_none()
            && self.local_key_method(target)
            && self.application(self.instance.def_id())
        {
            return self.unknown(span);
        }
        // Why: Operators, destructors and downstream MIR can reach a supplier without a direct HIR call.
        if !inspected
            && self.enforced()
            && self.application(target)
            && !self.joint_def(target)
            && matches!(
                tcx.def_kind(target),
                rustc_hir::def::DefKind::Fn | rustc_hir::def::DefKind::AssocFn
            )
        {
            let Ok(sig) = tcx.try_instantiate_and_normalize_erasing_regions(
                instance.args,
                env,
                tcx.fn_sig(target),
            ) else {
                return self.unknown(span);
            };
            if sig
                .skip_binder()
                .inputs()
                .iter()
                .any(|&t| self.contains_erased_target(t))
            {
                return self.unknown(span);
            }
        }
        if let ty::InstanceKind::CloneShim(..) = instance.def {
            // Why: A copy-only clone has no nested calls, so record the shim itself as a witness too.
            self.queue
                .push((instance, Some(self.origin_for(span, None))));
        } else if instance.args.has_non_region_param() {
            // A derived call on a concrete product field has a known
            // implementation. A library wrapper around a product field
            // still needs its concrete instantiation to check forwarding.
            if !self.application(target) && instance.args.types().any(|t| self.carries(t)) {
                self.report.add(&["needs", &file, &pos]);
                return;
            }
        } else if let Some(local) = target.as_local() {
            if tcx.hir_maybe_body_owned_by(local).is_some() {
                self.queue.push((instance, None))
            }
        } else if !self.joint_def(target)
            && matches!(instance.def, ty::InstanceKind::Item(_))
            && !matches!(tcx.def_kind(target), rustc_hir::def::DefKind::Ctor(..))
            && (key.is_some() || instance.args.types().any(|t| self.carries(t)))
        {
            self.queue
                .push((instance, Some(self.origin_for(span, key))));
        } else if instance.args.types().next().is_some() && self.selected_def(target) {
            self.queue.push((instance, None));
        }
        // A consumer may call one of the two parts and not the other.
        // For a generic body instantiated by yet another crate, report
        // the artifact that owns that body, not the final build target.
        let (kind, provider) = if self.enforced() {
            ("call", target)
        } else if self.joint_def(target) {
            ("incoming", self.caller())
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
                self.dispatch(
                    expr.span,
                    deref.method_call(self.tcx),
                    self.tcx.mk_args(&[ty.into()]),
                    false,
                    None,
                    Some((expr, adj.target)),
                );
            }
            if let Adjust::Pointer(coercion) = adj.kind {
                match (coercion, *ty.kind()) {
                    (PointerCoercion::Unsize, _) => {
                        let from = if ty.peel_refs().is_trait() {
                            self.before_coercion(expr).unwrap_or(ty)
                        } else {
                            ty
                        };
                        if !matches!((from.peel_refs().kind(), adj.target.peel_refs().kind()),
                            (ty::Array(a, _), ty::Slice(b)) if a == b && self.concrete_array(expr))
                        {
                            self.erased(expr.span, from, adj.target);
                        }
                    }
                    (PointerCoercion::ReifyFnPointer(_), ty::FnDef(id, args))
                    | (PointerCoercion::ClosureFnPointer(_), ty::Closure(id, args)) => {
                        self.call(expr.span, id, args)
                    }
                    _ => {}
                }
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
                    let args = results.node_args(expr.hir_id);
                    let inspected = match expr.kind {
                        ExprKind::MethodCall(_, receiver, inputs, _) => {
                            self.check_arguments(def, args, std::iter::once(receiver).chain(inputs))
                        }
                        _ => false,
                    };
                    let key = match expr.kind {
                        ExprKind::MethodCall(_, receiver, ..) => self.local_key(def, receiver),
                        _ => None,
                    };
                    self.dispatch(
                        expr.span,
                        def,
                        args,
                        inspected,
                        key,
                        Some((expr, results.expr_ty(expr))),
                    );
                } else if let ExprKind::Call(f, inputs) = expr.kind {
                    if let ty::FnDef(def, args) = *results.expr_ty_adjusted(f).kind() {
                        let inspected = self.check_arguments(def, args, inputs.iter());
                        let key = inputs.first().and_then(|receiver| {
                            let ExprKind::AddrOf(_, _, path) = receiver.kind else {
                                return None;
                            };
                            self.local_key(def, path)
                        });
                        self.dispatch(
                            expr.span,
                            def,
                            args,
                            inspected,
                            key,
                            Some((expr, results.expr_ty(expr))),
                        )
                    } else {
                        self.unknown(expr.span)
                    }
                } else if matches!(expr.kind, ExprKind::MethodCall(..)) {
                    self.unknown(expr.span)
                }
            }
            // A joint function imported as a value is still a dependency
            // of the consumer. Also follow concrete generic forwarders.
            ExprKind::Path(..) | ExprKind::Field(..) => {
                if !self.probe.joint
                    && let ty::FnDef(def, args) = *results.expr_ty(expr).kind()
                    && !def.is_local()
                    && (self.joint_def(def)
                        || (args.types().next().is_some() && self.selected_def(def)))
                {
                    self.call(expr.span, def, args)
                } else {
                    self.check_key_value(expr, results.expr_ty(expr), None);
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
                reads: Reads::default(),
                embedded_only: HashSet::new(),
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
