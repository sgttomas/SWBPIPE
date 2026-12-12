"""Find changed execution sites and generate edits in original UTF-8 byte coordinates."""
from __future__ import annotations

from collections import defaultdict
from dataclasses import dataclass
from functools import lru_cache
from importlib.metadata import version
from hashlib import sha256
import json
from pathlib import Path
import re

from tree_sitter import Language, Node, Parser
import tree_sitter_javascript
import tree_sitter_rust
import tree_sitter_typescript


PARSERS = {
    ".rs": tree_sitter_rust.language,
    ".ts": tree_sitter_typescript.language_typescript,
    ".tsx": tree_sitter_typescript.language_tsx,
    ".js": tree_sitter_javascript.language,
}
FUNCTIONS = {
    "function_item", "closure_expression", "function_declaration", "function_expression",
    "arrow_function", "method_definition", "generator_function", "generator_function_declaration",
}
STATIC = {
    "attribute_item", "inner_attribute_item", "use_declaration", "type_item", "struct_item",
    "enum_item", "trait_bounds", "function_signature_item", "const_item", "static_item", "extern_crate_declaration",
    "interface_declaration", "type_alias_declaration", "ambient_declaration", "type_annotation",
    "type_arguments", "type_parameters", "type_identifier", "predefined_type", "empty_statement",
    "line_comment", "block_comment", "comment", "hash_bang_line", "shebang",
}
OPERATORS = {
    ">": ">=", "<": "<=", ">=": ">", "<=": "<", "==": "!=", "!=": "==", "===": "!==", "!==": "===",
    "+": "-", "-": "+", "*": "/", "/": "*", "%": "*", "&&": "||", "||": "&&",
    "&": "|", "|": "&", "^": "&", "<<": ">>", ">>": "<<", "+=": "-=", "-=": "+=",
    "*=": "/=", "/=": "*=", "%=": "*=", "&=": "|=", "|=": "&=", "^=": "&=",
    "<<=": ">>=", ">>=": "<<=", "&&=": "||=", "||=": "&&=", "??=": "||=",
    "true": "false", "false": "true", "!": "", "++": "--", "--": "++", "??": "||",
}


@dataclass(frozen=True)
class Mutant:
    start: int
    end: int
    replacement: bytes
    line: int
    column: int
    interruption: bool = False

    def apply(self, source: bytes) -> bytes:
        changed = source[:self.start] + self.replacement + source[self.end:]
        if changed == source:
            raise ValueError("ineffective mutation edit")
        return changed

    def description(self, source):
        if self.interruption:
            return "interrupt"
        old = source[self.start:self.end].decode()
        if old in OPERATORS:
            return f"{old} to {self.replacement.decode() or 'removed'}"
        if self.replacement.startswith(b"{"):
            return "replace function body with constant result"
        if self.replacement in {b"()", b"void 0"}:
            return "omit assignment"
        if self.replacement.startswith(b'"'):
            return "replace string value"
        return f"replace scalar with {self.replacement.decode()}"


@dataclass(frozen=True)
class Probe:
    kind: str
    line: int
    label: str
    key: int


def number_change(text):
    compact = text.replace("_", "")
    match = re.fullmatch(
        r"(0[xX][0-9a-fA-F]+|0[bB][01]+|0[oO][0-7]+|(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)"
        r"([iu](?:8|16|32|64|128|size)|f32|f64|n)?", compact,
    )
    if not match:
        raise ValueError("unsupported numeric literal")
    digits, suffix = match.groups()
    if digits[:2].lower() in {"0x", "0b", "0o"}:
        nonzero = digits[2:].strip("0")
        floating = False
    else:
        mantissa = digits.lower().split("e")[0]
        nonzero = mantissa.replace(".", "").strip("0")
        floating = "." in mantissa or "e" in digits.lower()
    tail = suffix or ""
    if suffix and text.endswith("_" + suffix):
        tail = "_" + tail
    return ("0" if nonzero else "1") + (".0" if floating else "") + tail


def rust_test(node):
    previous = node.prev_named_sibling
    while previous is not None and previous.type in {"attribute_item", "line_comment", "block_comment"}:
        if previous.type == "attribute_item" and re.fullmatch(rb"#\[(test|cfg\(test\))\]", b"".join(previous.text.split())):
            return True
        previous = previous.prev_named_sibling
    return False


@lru_cache(maxsize=1)
def check_versions():
    for name, pin in (("tree-sitter", "0.25.2"), ("tree-sitter-rust", "0.24.2"),
                      ("tree-sitter-typescript", "0.23.2"), ("tree-sitter-javascript", "0.25.0")):
        if version(name) != pin:
            raise ValueError(f"requires {name} {pin}")


def parser(path):
    check_versions()
    suffix = Path(path).suffix
    kind = {".mts": ".ts", ".cts": ".ts", ".cjs": ".js", ".mjs": ".js", ".jsx": ".js"}.get(suffix, suffix)
    return Parser(Language(PARSERS[kind]()))


def line(node):
    return node.start_point.row + 1


class Source:
    def __init__(self, path: str, data: bytes, added: frozenset[int], folder: Path, *, head: str):
        self.path = path
        self.data = data
        self.added = added
        self.rust = path.endswith(".rs")
        self.folder = folder
        self.identity = sha256(head.encode() + b"\0" + path.encode() + b"\0" + data).hexdigest()
        self.probes: list[Probe] = []
        self.mutants: list[Mutant] = []
        self.edits = defaultdict(list)
        self.lines = set()
        self.sites = set()
        self.fallback = {}
        self.decisions = set()
        data.decode("utf-8")
        root = parser(path).parse(data).root_node
        if root.has_error or b"\0" in data:
            raise ValueError(f"{path}: cannot parse changed source")
        self.visit(root, None)
        if not self.mutants:
            alternatives = [m for m in self.fallback.values() if not m.interruption]
            self.mutants.extend(alternatives or self.fallback.values())

    def marker(self, key):
        return f"{self.identity}-{key}"

    def hit(self, kind, row, label):
        key = len(self.probes)
        self.probes.append(Probe(kind, row, label, key))
        name = json.dumps(str(self.folder / str(key)), ensure_ascii=False)
        marker = self.marker(key)
        if self.rust:
            return ('{static HIT: ::std::sync::Once = ::std::sync::Once::new();'
                    f'HIT.call_once(|| ::std::fs::write({name}, b"{marker}").unwrap());}}')
        return f'globalThis.process.getBuiltinModule("node:fs").writeFileSync({name},"{marker}")'

    def insert(self, at, text, group=1, boundary=0):
        rank = len(self.edits[at])
        key = group, -boundary, -rank if group == 0 else rank
        self.edits[at].append((key, text.encode("utf-8")))

    def surround(self, node, prefix, suffix):
        self.insert(node.start_byte, prefix, 2, node.end_byte)
        self.insert(node.end_byte, suffix, 0, node.start_byte)

    def instrument(self):
        output = bytearray()
        previous = 0
        for pos, edits in sorted(self.edits.items()):
            output.extend(self.data[previous:pos])
            for _, text in sorted(edits, key=lambda pair: pair[0]):
                output.extend(text)
            previous = pos
        output.extend(self.data[previous:])
        return bytes(output)

    def changed(self, node: Node):
        return self.added.intersection(range(line(node), node.end_point.row + 2))

    def enter(self, node, code):
        if node.type in {"block", "statement_block"}:
            after = node.start_byte + 1
            for child in node.named_children:
                if child.type not in {"inner_attribute_item", "line_comment", "block_comment", "comment"}:
                    break
                if child.type == "inner_attribute_item":
                    after = child.end_byte
            self.insert(after, code + ";")
        elif self.rust or node.type.endswith("_statement"):
            self.surround(node, "{" + code + ";", "}")
        else:
            self.surround(node, "(" + code + ",", ")")

    def decision(self, node, row, label):
        key = (node.start_byte, node.end_byte)
        if key in self.decisions:
            return
        self.decisions.add(key)
        yes = self.hit("branch", row, label + " true")
        no = self.hit("branch", row, label + " false")
        if self.rust:
            if node.type in {"let_condition", "let_chain"}:
                raise ValueError(f"{self.path}:{row}: unsupported chained pattern decision")
            self.surround(node, "::core::convert::identity({let outcome: bool = ",
                          f"; if outcome {{ {yes} }} else {{ {no} }} outcome }})")
        else:
            test = "v != null" if label in {"??", "?."} else "v"
            self.surround(node, f"(((v)=>{{if({test}) {yes}; else {no}; return v;}})(", "))")

    def branches(self, node):
        kind = node.type
        field = node.child_by_field_name
        condition = field("condition")
        row = line(node)
        if kind == "try_expression" and self.changed(node):
            failure = self.hit("branch", row, "propagate")
            success = self.hit("branch", row, "continue")
            prefix = "::core::convert::identity({ struct Residual; impl Drop for Residual { fn drop(&mut self) {"
            prefix += failure + "}} let __assurance_guard = Residual; let result = "
            self.surround(node, prefix, "; ::core::mem::forget(__assurance_guard); " + success + " result })")
        if kind == "let_declaration" and field("alternative") and (
            row in self.added or self.changed(field("pattern")) or self.changed(field("value"))
        ):
            self.enter(field("alternative"), self.hit("branch", row, "let else"))
            self.insert(node.end_byte, self.hit("branch", row, "let matched") + ";")
        if not self.rust and (field("optional_chain") or any(c.type in {"?.", "optional_chain"} for c in node.children)):
            base = field("object") or field("function")
            if not base or (kind == "call_expression" and base.type in {"member_expression", "subscript_expression"}):
                raise ValueError(f"{self.path}:{row}: unsupported optional receiver")
            self.decision(base, row, "?.")
        if kind == "catch_clause" and row in self.added:
            self.enter(field("body"), self.hit("branch", row, "catch"))
        if kind == "augmented_assignment_expression" and field("operator").text in {b"&&=", b"||=", b"??="}:
            raise ValueError(f"{self.path}:{row}: unsupported short-circuit assignment")
        if kind in {"optional_parameter", "required_parameter", "assignment_pattern", "object_assignment_pattern"}:
            value = field("value") or field("right")
            if value and self.changed(value):
                raise ValueError(f"{self.path}:{row}: unsupported default argument decision")
        if kind in {"if_expression", "while_expression", "if_statement", "while_statement",
                    "do_statement", "for_statement", "ternary_expression", "match_pattern"} and condition and (
                condition.type != "empty_statement"):
            if line(node) in self.added or self.changed(condition):
                if kind == "if_expression" and condition.type == "let_condition":
                    self.enter(field("consequence"), self.hit("branch", line(node), "if let matched"))
                    failure = self.hit("branch", line(node), "if let unmatched")
                    if alt := field("alternative"):
                        self.enter(alt.named_children[-1], failure)
                    else:
                        self.insert(node.end_byte, " else {" + failure + "}")
                else:
                    self.decision(condition, line(node), kind)
        if kind == "binary_expression" and (op := field("operator")) and op.text in {b"&&", b"||", b"??"}:
            if line(op) in self.added or self.changed(field("left")) or self.changed(field("right")):
                self.decision(field("left"), line(op), op.text.decode())
        if kind == "match_expression":
            for arm in field("body").named_children:
                if arm.type == "match_arm" and (line(node) in self.added or self.changed(field("value"))
                                                or self.changed(arm.child_by_field_name("pattern"))):
                    self.enter(arm.child_by_field_name("value"), self.hit("branch", line(arm), "match arm"))
        if kind == "switch_statement":
            self.switch(node)
        if kind in {"for_expression", "for_in_statement"}:
            iterable = field("value") or field("right")
            if row in self.added or self.changed(iterable):
                self.enter(field("body"), self.hit("branch", row, "loop body"))
                done = self.hit("branch", row, "iterator exhausted")
                if self.rust:
                    self.surround(iterable, "::core::iter::IntoIterator::into_iter(",
                                  ").chain(::core::iter::from_fn(|| {" + done + " None}))")
                elif field("operator").text == b"of" and not any(c.type == "await" for c in node.children):
                    self.surround(iterable, "(function*(xs){yield* xs;" + done + ";})(", ")")
                else:
                    raise ValueError(f"{self.path}:{row}: unsupported iterator decision")

    def switch(self, node):
        body = node.child_by_field_name("body")
        arms = [a for a in body.named_children if a.type in {"switch_case", "switch_default"}]
        changed = line(node) in self.added or self.changed(node.child_by_field_name("value"))
        if not (changed or any(line(a) in self.added for a in arms)):
            return
        for index, arm in enumerate(arms):
            if index and not any(c.type in {"return_statement", "throw_statement", "break_statement",
                                             "continue_statement"} for c in arms[index - 1].named_children):
                raise ValueError(f"{self.path}:{line(arm)}: unsupported switch fallthrough")
            if changed or line(arm) in self.added:
                colon = next(c for c in arm.children if c.type == ":")
                self.insert(colon.end_byte, self.hit("branch", line(arm), "switch arm") + ";")
        if changed and not any(arm.type == "switch_default" for arm in arms):
            if arms:
                self.insert(body.end_byte - 1, ";break;")
            self.insert(body.end_byte - 1, "default:" + self.hit("branch", line(node), "unmatched") + ";")

    def token(self, node, site):
        if site is None or node.type in {"{", "}", ";", ",", "(", ")", "[", "]", "else"}:
            return
        rows = self.changed(node)
        row = min(rows)
        self.lines.update(rows)
        mode, target = site
        key = (mode, target.id)
        if key not in self.sites:
            code = self.hit("line", row, mode)
            self.sites.add(key)
            self.fallback_site(target, mode, node)
            if mode == "statement":
                self.insert(target.start_byte, code + ";")
            else:
                self.enter(target, code)
        self.mutate(node)

    def fallback_site(self, target, mode, node):
        start, end = target.start_byte, target.end_byte
        parent = target.parent
        if mode == "function" and parent.type in FUNCTIONS:
            return_type = parent.child_by_field_name("return_type")
            annotation = return_type.text.lstrip(b": ") if return_type else b""
            if annotation in {b"bool", b"boolean"}:
                value = b"false"
            elif re.fullmatch(rb"([iu](8|16|32|64|128|size)|number)", annotation):
                value = b"0"
            else:
                value = None
            if value and line(parent) in self.added and line(target) in self.added:
                if target.type in {"block", "statement_block"}:
                    value = b"{" + value + b"}" if self.rust else b"{ return " + value + b"; }"
                self.fallback[start] = Mutant(start, end, value, line(target), target.start_point.column + 1)
                return
        if mode == "statement" or target.type in {"block", "statement_block"}:
            at = start + int(target.type in {"block", "statement_block"})
            replacement = b'panic!("interrupted");' if self.rust else b'throw new Error("interrupted");'
            self.fallback[at] = Mutant(at, at, replacement, line(node), node.start_point.column + 1, True)
        else:
            replacement = b'panic!("interrupted")' if self.rust else b'(()=>{throw new Error("interrupted")})()'
            self.fallback[start] = Mutant(start, end, replacement, line(node), node.start_point.column + 1, True)

    def mutate(self, node):
        parent = node.parent.type
        op = node.text.decode()
        if parent in {"binary_expression", "unary_expression", "augmented_assignment_expression",
                      "update_expression", "compound_assignment_expr", "boolean_literal"} or node.type in {"true", "false"}:
            replacement = OPERATORS.get(op)
            if parent == "unary_expression" and op in {"+", "-", "*", "&"}:
                replacement = "" if op in {"+", "-"} else None
            if replacement is not None:
                self.mutants.append(Mutant(node.start_byte, node.end_byte, replacement.encode(), line(node),
                                           node.start_point.column + 1))
                return
        if parent == "assignment_expression" and op == "=":
            target = node.parent
            if target.parent.type in {"expression_statement", "block"}:
                replacement = b"()" if self.rust else b"void 0"
                self.mutants.append(Mutant(target.start_byte, target.end_byte, replacement,
                                           line(node), node.start_point.column + 1))
        if node.type in {"integer_literal", "float_literal", "number"}:
            try:
                replacement = number_change(op)
            except ValueError as exc:
                raise ValueError(f"{self.path}:{line(node)}: {exc}") from exc
            self.mutants.append(Mutant(node.start_byte, node.end_byte, replacement.encode(), line(node),
                                       node.start_point.column + 1))

    def visit(self, node, site):
        if not self.changed(node):
            return
        kind = node.type
        field = node.child_by_field_name
        if kind in STATIC:
            return
        if self.rust and rust_test(node):
            return
        if kind == "source_file" and any(
            n.type == "inner_attribute_item" and b"".join(n.text.split()) == b"#![cfg(test)]"
            for n in node.named_children
        ):
            return
        if kind == "import_statement" and any(c.type == "type" for c in node.children):
            return
        if kind == "export_statement":
            decl = field("declaration")
            if (decl and decl.type in STATIC) or node.text.strip() in {b"export {};", b"export {}"}:
                return
            if decl and decl.type in FUNCTIONS:
                self.visit(decl, site)
                return
        if kind == "macro_definition" or (kind == "macro_invocation" and site is None and node.parent.type != "block"):
            raise ValueError(f"{self.path}:{line(node)}: unsupported unexpanded macro")
        if kind in {"decorator", "with_statement", "internal_module", "enum_declaration"}:
            raise ValueError(f"{self.path}:{line(node)}: unsupported executable {kind}")
        if kind in FUNCTIONS and field("body"):
            site = ("function", field("body"))
        elif kind in {"public_field_definition", "field_definition", "required_parameter",
                      "optional_parameter", "assignment_pattern"} and field("value"):
            site = ("initializer", field("value"))
        elif node.parent is not None:
            parent = node.parent
            if self.rust and parent.type == "block" and not kind.endswith("_item") and node.is_named:
                site = ("statement", node)
            if not self.rust and node.is_named:
                if parent.type in {"statement_block", "program", "switch_case", "switch_default"} and (
                    kind.endswith("_statement") or kind in {"lexical_declaration", "variable_declaration",
                                                            "class_declaration"}):
                    site = ("statement", node)
                if parent.type in {"else_clause", "if_statement", "for_statement", "for_in_statement",
                                   "while_statement", "do_statement"} and kind.endswith("_statement"):
                    site = ("body", node)
            if parent.type in {"match_arm", "ternary_expression"} and node in (
                parent.child_by_field_name("value"), parent.child_by_field_name("consequence"),
                parent.child_by_field_name("alternative")
            ):
                site = ("arm", node)
        if kind in {"string", "string_literal"} and site and node.parent.type in {
            "return_expression", "return_statement", "let_declaration", "variable_declarator",
            "binary_expression", "arguments", "block", "ternary_expression", "arrow_function",
        } and line(node) in self.added and node.text[:1] in {b'"', b"'"}:
            replacement = b'""' if len(node.text) > 2 else b'"x"'
            self.mutants.append(Mutant(node.start_byte, node.end_byte, replacement,
                                       line(node), node.start_point.column + 1))
        if not node.child_count:
            self.token(node, site)
            return
        self.branches(node)
        for child in node.children:
            self.visit(child, site)
