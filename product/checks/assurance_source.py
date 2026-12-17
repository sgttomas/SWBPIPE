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

from tree_sitter import Node

from .assurance_rust import COMMENTS, attributes, rust_test
from .hygiene import parse_source


FUNCTIONS = {
    "function_item", "closure_expression", "function_declaration", "function_expression",
    "arrow_function", "method_definition", "generator_function", "generator_function_declaration",
}
STATIC = {
    "attribute_item", "inner_attribute_item", "use_declaration", "type_item", "struct_item",
    "enum_item", "array_type", "reference_type", "function_type", "tuple_type", "generic_type",
    "enum_variant", "trait_bounds", "function_signature_item", "const_item", "static_item", "extern_crate_declaration",
    "interface_declaration", "type_alias_declaration", "ambient_declaration", "type_annotation",
    "type_arguments", "type_parameters", "type_identifier", "predefined_type", "empty_statement",
    "line_comment", "block_comment", "comment", "hash_bang_line", "shebang",
}
OPERATORS = {
    ">": ">=", "<": "<=", ">=": ">", "<=": "<", "==": "!=", "!=": "==", "===": "!==", "!==": "===",
    "+": "-", "-": "+", "*": "/", "/": "*", "%": "*", "&&": "||", "||": "&&",
    "&": "|", "|": "&", "^": "&", "<<": ">>", ">>": "<<", "+=": "-=", "-=": "+=",
    "*=": "/=", "/=": "*=", "%=": "*=", "&=": "|=", "|=": "&=", "^=": "&=",
    "<<=": ">>=", ">>=": "<<=",
    "**": "*", "**=": "*=", ">>>": ">>", ">>>=": ">>=", "~": "",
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
    label: str = ""

    def apply(self, source: bytes) -> bytes:
        changed = source[:self.start] + self.replacement + source[self.end:]
        if changed == source:
            raise ValueError("ineffective mutation edit")
        return changed

    def description(self, source):
        if self.label:
            return self.label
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


@lru_cache(maxsize=1)
def check_versions():
    for name, pin in (("tree-sitter", "0.25.2"), ("tree-sitter-rust", "0.24.2"),
                      ("tree-sitter-typescript", "0.23.2"), ("tree-sitter-javascript", "0.25.0")):
        if version(name) != pin:
            raise ValueError(f"requires {name} {pin}")


EXPRESSION_MACROS = {
    b"vec", b"format", b"format_args", b"print", b"println", b"eprint", b"eprintln", b"panic",
    b"assert", b"assert_eq", b"assert_ne", b"debug_assert", b"debug_assert_eq", b"debug_assert_ne",
    b"write", b"writeln", b"dbg", b"unreachable",
}
DEFAULT_VALUE_TYPE = rb"(?:[ui](?:8|16|32|64|128|size)|bool|f32|f64|String)"
HANDLER = rb"[A-Za-z_]\w*(?:::[A-Za-z_]\w*)*"
HANDLERS = re.compile(rb"\[\s*" + HANDLER + rb"(?:\s*,\s*" + HANDLER + rb")*\s*,?\s*\]")
CONST_CELL = re.compile(
    rb"\s*static\s+[A-Za-z_]\w*\s*:\s*Cell\s*<\s*(?:bool|[iu]64)\s*>\s*=\s*"
    rb"const\s*\{\s*Cell::new\(\s*(?:true|false|[0-9]+)\s*\)\s*\}\s*"
)


def static_cells(node):
    if node.child_by_field_name("macro").text != b"::std::thread_local":
        return False
    body = node.named_children[-1].text
    if not body.startswith(b"{") or not body.endswith(b"}"):
        return False
    fields = body[1:-1].strip().split(b";")
    return len(fields) > 1 and not fields[-1] and all(CONST_CELL.fullmatch(f) for f in fields[:-1])


def desktop_invocation(name, body):
    if name == b"::tauri::generate_context":
        return bool(re.fullmatch(rb"\(\s*\)", body))
    return name == b"::tauri::generate_handler" and bool(HANDLERS.fullmatch(body))


def configuration(parts):
    """Project a Rust attribute onto just the conditions under which a statement exists."""
    name = parts[0].text.removeprefix(b"r#")
    if name not in {b"cfg", b"cfg_attr"}:
        return b""
    if len(parts) != 2 or parts[1].type != "token_tree":
        raise ValueError("unsupported configuration attribute")
    if name == b"cfg":
        return b"cfg" + parts[1].text
    # Why: Nested predicates, reason strings and attributes have their own commas.
    groups = [[]]
    for token in parts[1].children[1:-1]:
        if token.type == ",":
            groups.append([])
        elif token.type not in COMMENTS:
            groups[-1].append(token)
    if not groups[0] or not all(groups[:-1]):
        raise ValueError("unsupported conditional attributes")
    gates = [gate for group in groups[1:] if group and (gate := configuration(group))]
    if not gates:
        return b""
    predicate = b" ".join(t.text for t in groups[0])
    return b"cfg_attr(" + b", ".join([predicate, *gates]) + b")"


def expression_tree(path, data, added):
    check_versions()
    try:
        tree = parse_source(path, data)
        if not path.endswith(".rs"):
            return tree.root_node, set()
        buffer = bytearray(data)
        templates = set()
        while True:
            pending = [tree.root_node]
            rewritten = False
            while pending:
                node = pending.pop()
                if not added.intersection(range(line(node), node.end_point.row + 2)) or rust_test(node):
                    continue
                if node.type != "macro_invocation":
                    pending.extend(node.named_children)
                    continue
                qualified = node.child_by_field_name("macro").text
                name = qualified.split(b"::")[-1]
                group = node.named_children[-1]
                if group.type != "token_tree":
                    raise ValueError("unrecognized macro body")
                if name not in EXPRESSION_MACROS and not desktop_invocation(qualified, group.text):
                    continue
                bang = next(c for c in node.children if c.type == "!")
                buffer[bang.start_byte] = ord(" ")
                buffer[group.start_byte] = ord("(")
                buffer[group.end_byte - 1] = ord(")")
                for child in group.children:
                    if name == b"vec" and child.type == ";":
                        buffer[child.start_byte] = ord(",")
                    if name not in {b"vec", b"dbg"} and child.type in {"string_literal", "raw_string_literal"}:
                        templates.add(child.start_byte)
                        break
                rewritten = True
            if not rewritten:
                return tree.root_node, templates
            tree = parse_source(path, bytes(buffer))
    except ValueError as error:
        raise ValueError(f"{path}: cannot parse changed source ({error})") from error


def line(node):
    return node.start_point.row + 1


def interrupt_expression(original):
    # Why: Replacing the whole expression with a throw would infer never at its callers.
    return b'([true][0]?(()=>{throw new Error("interrupted")})():(' + original + b'))'


class Source:
    def __init__(self, path: str, data: bytes, added: frozenset[int], folder: Path, *, head: str):
        self.path = path
        self.data = data
        self.added = added
        self.rust = path.endswith(".rs")
        self.folder = folder
        self.identity = sha256(head.encode() + b"\0" + path.encode() + b"\0" + data).hexdigest()
        self.initialize(None)

    def initialize(self, facts):
        self.controls = []
        self.logical = facts
        self.probes: list[Probe] = []
        self.mutants: list[Mutant] = []
        self.edits = defaultdict(list)
        self.lines = set()
        self.sites = set()
        self.decisions = set()
        self.chains = set()
        self.chain_scopes = defaultdict(list)
        self.defaults = {}
        self.mask = {}
        self.context = []
        self.callables = {}
        self.return_sites = defaultdict(list)
        self.fallback = {}
        self.ordinary = set()
        self.changed_imports = set()
        self.data.decode("utf-8")
        root, self.templates = expression_tree(self.path, self.data, self.added)
        self.visit(root, None)
        self.declare_chains()
        self.finish()

    def refine(self, info):
        if info.get("digest") != sha256(self.data).hexdigest():
            raise ValueError(f"{self.path}: missing or stale compiler facts")
        self.initialize(info.get("logical", {}))
        self.mutants = self.mutants[:self.syntax_count]
        edits = info["edits"]
        controls = set()
        for i, mutant in enumerate(self.mutants):
            key = str(mutant.start)
            if key in info.get("controls", {}):
                start, end, control = info["controls"][key]
                if (start, end) not in controls:
                    self.controls.append(Mutant(start, end, control.encode(), mutant.line, mutant.column))
                    controls.add((start, end))
            if key in edits:
                start, end, replacement, label = edits[key]
                if not 0 <= start <= end <= len(self.data):
                    raise ValueError(f"{self.path}: invalid typed mutation span")
                self.mutants[i] = Mutant(start, end, replacement.encode(), mutant.line, mutant.column, label=label)
        for offset, (end, expression, label) in info.get("initializers", {}).items():
            start = int(offset)
            if not 0 <= start < end <= len(self.data):
                raise ValueError(f"{self.path}: invalid initializer span")
            row = self.data.count(b"\n", 0, start) + 1
            if row in self.lines and not any(start <= m.start < end for m in self.mutants):
                self.mutants.append(Mutant(start, end, expression.encode(), row,
                                           start - self.data.rfind(b"\n", 0, start), label=label))
        self.alternatives = info.get("alternatives", {})
        self.finish(info["returns"])
        if self.changed_imports and len(self.changed_imports) == len(self.sites) and not self.mutants:
            self.import_trials(info.get("imports", []))

    def import_trials(self, bindings):
        """A changed provider can affect each callable binding even with no changed function bodies."""
        def row(pos):
            return self.data.count(b"\n", 0, pos) + 1

        providers = set()
        controls = []
        trials = []
        for declaration, specifier, name, last, module, end, trial in bindings:
            if not 0 <= declaration <= specifier <= name < last <= module < end <= len(self.data):
                raise ValueError(f"{self.path}: invalid import span")
            if self.lines.isdisjoint(range(row(specifier), row(last - 1) + 1)) and row(module) not in self.lines:
                continue
            if trial is None:
                return
            forwarded, replacement, interruption = trial
            providers.add(declaration)
            column = name - self.data.rfind(b"\n", 0, name)
            controls.append(Mutant(name, end, forwarded.encode(), row(name), column, label="import"))
            trials.append(Mutant(name, end, replacement.encode(), row(name), column, interruption,
                                 "interrupt imported function" if interruption else "replace imported function"))
        if providers == self.changed_imports:
            self.controls.extend(controls)
            self.mutants.extend(trials)

    def finish(self, inferred=None):
        self.syntax_count = len(self.mutants)
        for owner, interruption in self.fallback.items():
            if owner in self.ordinary:
                continue
            replacement = None
            if owner is not None:
                body = self.callables[owner]
                result = body.parent.child_by_field_name("return_type")
                annotation = result.text.lstrip(b": ") if result else b""
                if inferred is not None:
                    if str(owner) not in inferred:
                        raise ValueError(f"{self.path}:{line(body)}: missing return type evidence")
                    value = inferred[str(owner)]
                    replacement = value.encode() if value is not None else None
                elif annotation in {b"f32", b"f64"}:
                    replacement = b"0.0"
                elif annotation in {b"bool", b"boolean"}:
                    replacement = b"false"
                elif re.fullmatch(rb"([iu](8|16|32|64|128|size)|number)", annotation):
                    replacement = b"0"
                elif annotation.startswith(b"Option<"):
                    replacement = b"None"
                elif re.fullmatch(rb"Vec<" + DEFAULT_VALUE_TYPE + rb">", annotation):
                    replacement = b"values.push(::core::default::Default::default());"
                elif re.match(rb"Result<" + DEFAULT_VALUE_TYPE + rb",", annotation):
                    replacement = b"Ok(::core::default::Default::default())"
                elif annotation in {b"String", b"&str", b"string"}:
                    replacement = b'String::new()' if annotation == b"String" else b'""'
            if replacement is None or not self.return_sites[owner]:
                self.mutants.append(interruption)
                continue
            for expr in self.return_sites[owner]:
                original = self.data[expr.start_byte:expr.end_byte]
                value = replacement
                if self.rust and annotation.startswith(b"Vec<"):
                    value = (b"{ let mut values: " + annotation + b" = " + original +
                             b"; " + replacement + b" values }")
                if original == value:
                    if value == b"None" and re.fullmatch(rb"Option<" + DEFAULT_VALUE_TYPE + rb">", annotation):
                        value = b"Some(::core::default::Default::default())"
                    elif value == b"String::new()":
                        value = b'String::from("changed")'
                    elif inferred is not None:
                        value = self.alternatives.get(str(owner), "").encode()
                    else:
                        value = None
                if not value or value == original:
                    changed = b'panic!("interrupted")' if self.rust else interrupt_expression(original)
                    self.mutants.append(Mutant(expr.start_byte, expr.end_byte, changed,
                                               line(expr), expr.start_point.column + 1, True))
                else:
                    self.mutants.append(Mutant(expr.start_byte, expr.end_byte, value,
                                               line(expr), expr.start_point.column + 1, label="replace returned value"))

    def marker(self, key):
        return f"{self.identity}-{key}"

    def hit(self, kind, row, label, *, count=False):
        key = len(self.probes)
        self.probes.append(Probe(kind, row, label, key))
        name = json.dumps(str(self.folder / str(key)), ensure_ascii=False)
        marker = self.marker(key)
        if self.rust:
            return ('{static HIT: ::std::sync::Once = ::std::sync::Once::new();'
                    f'HIT.call_once(|| ::std::fs::write({name}, b"{marker}").unwrap());}}')
        record = f'globalThis.process.getBuiltinModule("node:fs").appendFileSync({name},"{marker}")'
        if count:
            return record
        return f'(globalThis[Symbol.for({name})] ??= ({record},true))'

    def insert(self, at, text, group=1, boundary=0):
        rank = len(self.edits[at])
        key = group, -boundary, -rank if group == 0 else rank
        self.edits[at].append((key, text.encode("utf-8")))

    def surround(self, node, prefix, suffix):
        self.insert(node.start_byte, prefix, 2, node.end_byte)
        self.insert(node.end_byte, suffix, 0, node.start_byte)

    def instrument(self):
        body = bytearray(self.data)
        for start, end in self.mask.items():
            body[start:end] = b" " * (end - start)
        output = bytearray()
        previous = 0
        for pos, edits in sorted(self.edits.items()):
            output.extend(body[previous:pos])
            for _, text in sorted(edits, key=lambda pair: pair[0]):
                output.extend(text)
            previous = pos
        output.extend(body[previous:])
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

    def optional(self, node):
        if node.id in self.chains:
            return
        links = []
        part = node
        while part.type in {"call_expression", "member_expression", "subscript_expression"}:
            field = part.child_by_field_name
            base = field("object") or field("function")
            if not base:
                break
            if field("optional_chain") or any(c.type == "?." for c in part.children):
                self.chains.add(part.id)
                if part.type == "call_expression" and base.type in {"member_expression", "subscript_expression"}:
                    receiver = base.child_by_field_name("object")
                    key = base.child_by_field_name("property")
                    if not key or receiver.type == "super" or key.type != "property_identifier":
                        raise ValueError(f"{self.path}:{line(part)}: unsupported optional receiver")
                    links.append((receiver, part, base))
                    self.chains.add(base.id)
                    part = receiver
                    continue
                links.append((base, part, None))
            part = base
        if not links:
            raise ValueError(f"{self.path}:{line(node)}: unmeasured optional chain")
        flag = f"__chain{node.start_byte}"
        while flag.encode() in self.data:
            flag += "_"
        scope = node
        while scope.parent and scope.type not in {"statement_block", "program"}:
            if scope.parent.type == "arrow_function" and scope == scope.parent.child_by_field_name("body"):
                break
            scope = scope.parent
        self.chain_scopes[scope].append(flag)
        for index, (receiver, part, method) in enumerate(reversed(links)):
            guard = f"if({flag})return undefined;" if index else f"{flag}=false;"
            prefix = "((r)=>{" + guard
            if method is None or method.child_by_field_name("optional_chain"):
                no = self.hit("branch", line(part), "receiver absent" if method else "?. false")
                yes = self.hit("branch", line(part), "receiver available" if method else "?. true")
                prefix += f"if(r==null){{{flag}=true;{no};return undefined;}}{yes};"
            if method:
                key = method.child_by_field_name("property")
                name = self.data[key.start_byte:key.end_byte].decode()
                self.mask[receiver.end_byte] = method.end_byte
                no = self.hit("branch", line(part), "method absent")
                yes = self.hit("branch", line(part), "method available")
                prefix += f"const f=r.{name};if(f==null){{{flag}=true;{no};return undefined;}}{yes};"
                prefix += "return (...a)=>Reflect.apply(f,r,a);"
            else:
                prefix += "return r;"
            self.surround(receiver, prefix + "})(", ")")

    def declare_chains(self):
        for scope, flags in self.chain_scopes.items():
            statement = "let " + ",".join(flags) + ";"
            if scope.type == "program":
                start = scope.named_children[0]
                self.insert(start.start_byte, statement)
            elif scope.type == "statement_block":
                self.insert(scope.start_byte + 1, statement)
            else:
                self.insert(scope.start_byte, "{" + statement + "return ", 2, scope.end_byte + 1)
                self.insert(scope.end_byte, ";}", 0, scope.start_byte - 1)

    def branches(self, node):
        kind = node.type
        field = node.child_by_field_name
        condition = field("condition")
        row = line(node)
        if kind == "try_expression":
            operand = node.named_children[0]
            question = node.children[-1]
            label = f"? column {question.start_point.column + 1}"
            failure = self.hit("branch", line(question), label + " propagate")
            success = self.hit("branch", line(question), label + " continue")
            prefix = (
                "({trait Outcome { fn continues(&self)->bool; }"
                "impl<T> Outcome for ::core::option::Option<T> { fn continues(&self)->bool{self.is_some()} }"
                "impl<T,E> Outcome for ::core::result::Result<T,E> { fn continues(&self)->bool{self.is_ok()} }"
                "fn pass<T:Outcome>(v:T)->T{ if v.continues(){" + success + "}else{" + failure + "}v }pass})("
            )
            self.surround(operand, prefix, ")")
        if kind == "let_declaration" and field("alternative") and (
            row in self.added or self.changed(field("pattern")) or self.changed(field("value"))
        ):
            self.enter(field("alternative"), self.hit("branch", row, "let else"))
            _, guards = self.statement_start(node)
            self.insert(node.end_byte, guards.decode() + self.hit("branch", row, "let matched") + ";")
        if kind in {"member_expression", "subscript_expression", "call_expression"} and (
            field("optional_chain") or any(c.type == "?." for c in node.children)
        ):
            self.optional(node)
        if kind == "try_statement" and (handler := field("handler")) and (
                row in self.added or line(handler) in self.added):
            total = len(self.probes)
            self.enter(field("body"), self.hit("branch", row, "try completed", count=True))
            self.defaults[total] = len(self.probes)
            self.enter(handler.child_by_field_name("body"),
                       self.hit("branch", line(handler), "catch", count=True))
        if kind == "augmented_assignment_expression" and field("operator").text in {b"&&=", b"||=", b"??="}:
            raise ValueError(f"{self.path}:{row}: unsupported short-circuit assignment")
        if kind in {"optional_parameter", "required_parameter", "assignment_pattern", "object_assignment_pattern"}:
            value = field("value") or field("right")
            if value and self.changed(value):
                params = node.parent
                while params.type in {"object_pattern", "array_pattern", "pair_pattern", "required_parameter",
                                      "optional_parameter"}:
                    params = params.parent
                body = None
                if params.type == "formal_parameters":
                    body = params.parent.child_by_field_name("body")
                elif params.type == "variable_declarator":
                    body = params.child_by_field_name("value")
                if not body:
                    raise ValueError(f"{self.path}:{row}: unsupported destructuring default")
                supplied = len(self.probes)
                self.enter(body, self.hit("branch", row, "argument supplied", count=True))
                self.defaults[supplied] = len(self.probes)
                self.enter(value, self.hit("branch", row, "argument default", count=True))
        if kind in {"if_expression", "while_expression", "if_statement", "while_statement",
                    "do_statement", "for_statement", "ternary_expression", "match_pattern"} and condition and (
                condition.type != "empty_statement"):
            if line(node) in self.added or self.changed(condition):
                if kind == "while_expression" and condition.type == "let_condition":
                    word = next(c for c in node.children if c.type == "while")
                    self.mask[word.start_byte] = word.end_byte
                    self.insert(word.start_byte, "loop { if ", 2)
                    self.enter(field("body"), self.hit("branch", row, "while let matched"))
                    failure = self.hit("branch", row, "while let unmatched")
                    self.insert(node.end_byte, " else {" + failure + " break;}}")
                elif kind == "if_expression" and condition.type == "let_condition":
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
                if op.text != b"??":
                    if self.logical is None or self.rust:
                        boolean = True
                    else:
                        boolean = self.logical.get(str(op.start_byte))
                        if not isinstance(boolean, bool):
                            raise ValueError(f"{self.path}:{line(op)}: missing logical type")
                    if boolean:
                        self.decision(field("right"), line(op), op.text.decode() + " right")
                    else:
                        self.enter(field("right"), self.hit("branch", line(op), "right entered"))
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
        selected = node.child_by_field_name("value")
        arms = [a for a in body.named_children if a.type in {"switch_case", "switch_default"}]
        changed = line(node) in self.added or self.changed(selected)
        if not (changed or any(line(a) in self.added for a in arms)):
            return
        name = f"__switch{node.start_byte}"
        while name.encode() in self.data:
            name += "_"
        self.surround(node, f"{{let {name}, {name}Hit=false;", "}")
        self.surround(selected, "(" + name + "=", ")")
        has_default = False
        for arm in arms:
            label = arm.child_by_field_name("value")
            if label:
                taken = ""
                if changed or line(arm) in self.added or self.changed(label):
                    taken = self.hit("branch", line(arm), "switch arm") + ";"
                self.surround(label, f"((v)=>{{if(v==={name}){{{name}Hit=true;{taken}}}return v;}})(", ")")
            else:
                has_default = True
                if changed or line(arm) in self.added:
                    colon = next(c for c in arm.children if c.type == ":")
                    taken = self.hit("branch", line(arm), "default")
                    self.insert(colon.end_byte, f"if(!{name}Hit) {taken};")
        if changed and not has_default:
            taken = self.hit("branch", line(node), "unmatched")
            self.insert(body.end_byte - 1, (";break;" if arms else "") + "default:" + taken + ";")

    def statement_start(self, target):
        start = target.start_byte
        guards = []
        if self.rust:
            for item in attributes(target):
                attr = next(n for n in item.named_children if n.type == "attribute")
                gate = configuration([c for c in attr.children if c.type not in COMMENTS])
                if gate:
                    guards.append(b"#[" + gate + b"]")
                start = item.start_byte
        # Why: An inserted statement would take the original's attributes and unguard its body.
        return start, b"".join(reversed(guards))

    def token(self, node, site):
        if site is None or node.type in {"{", "}", ";", ",", "(", ")", "[", "]", "else"}:
            return
        rows = self.changed(node)
        row = min(rows)
        self.lines.update(rows)
        mode, target = site
        if target.type == "import_statement":
            self.changed_imports.add(target.start_byte)
        key = (mode, target.id)
        if key not in self.sites:
            code = self.hit("line", row, mode)
            self.sites.add(key)
            self.fallback_site(target, mode, node)
            if mode == "statement":
                start, prefix = self.statement_start(target)
                self.insert(start, prefix.decode() + code + ";")
            else:
                self.enter(target, code)
        self.mutate(node)

    def fallback_site(self, target, mode, node):
        owner = self.context[-1] if self.context else None
        if owner in self.fallback:
            return
        if not self.rust and owner is None:
            return
        start, end = target.start_byte, target.end_byte
        if not self.rust and mode == "body" and target.type.endswith("_statement"):
            # Why: A single loop or conditional body can include a return or a terminating semicolon.
            replacement = b'{if([true][0]){throw new Error("interrupted");}' + self.data[start:end] + b"}"
        elif mode == "statement" or target.type in {"block", "statement_block"}:
            start += int(target.type in {"block", "statement_block"})
            end = start
            # Why: A statically unreachable body loses narrowing in TypeScript and suppresses Rust diagnostics.
            replacement = (b'if ::core::hint::black_box(true){panic!("interrupted");}'
                           if self.rust else b'if([true][0]){throw new Error("interrupted");}')
            if mode == "statement" and start == target.start_byte:
                start, prefix = self.statement_start(target)
                end = start
                replacement = prefix + replacement
        else:
            if self.rust:
                replacement = (b'{if ::core::hint::black_box(true){panic!("interrupted");} '
                               + self.data[start:end] + b"}")
            else:
                replacement = interrupt_expression(self.data[start:end])
        self.fallback[owner] = Mutant(start, end, replacement, line(node), node.start_point.column + 1, True)

    def counter_step(self, node):
        expr = node.parent
        if expr.type != "compound_assignment_expr":
            return False
        counter = expr.child_by_field_name("left")
        increment = expr.child_by_field_name("right")
        op = expr.child_by_field_name("operator")
        if (node not in (op, increment) or op.text not in {b"+=", b"-="} or
                counter.type != "identifier" or increment.type != "integer_literal"):
            return False
        scope = expr.parent
        while scope and scope.type not in FUNCTIONS | {"while_expression"}:
            scope = scope.parent
        if not scope or scope.type != "while_expression":
            return False
        condition = scope.child_by_field_name("condition")
        if not re.search(rb"\b" + re.escape(counter.text) + rb"\b", condition.text):
            return False
        step, label = (b" * 2", "double loop step") if node == op else (b" * 3", "triple loop step")
        self.mutants.append(Mutant(increment.start_byte, increment.end_byte, increment.text + step,
                                   line(node), node.start_point.column + 1, label=label))
        return True

    def mutate(self, node):
        if self.rust and self.counter_step(node):
            return
        parent = node.parent.type
        if parent == "field_expression" and node.parent.child_by_field_name("field") == node:
            return
        op = self.data[node.start_byte:node.end_byte].decode()
        if parent in {"binary_expression", "unary_expression", "augmented_assignment_expression",
                      "update_expression", "compound_assignment_expr", "boolean_literal"} or node.type in {"true", "false"}:
            replacement = OPERATORS.get(op)
            if self.rust and op == "*":
                right = node.parent.child_by_field_name("right")
                if right and right.type in {"integer_literal", "float_literal"} and number_change(right.text.decode()).startswith("1"):
                    replacement = "+"
            if self.rust and op in {"+", "+="} and self.context:
                owner = self.callables[self.context[-1]]
                annotation = owner.parent.child_by_field_name("return_type")
                params = owner.parent.child_by_field_name("parameters")
                left = node.parent.child_by_field_name("left")
                string_parameter = params and left and any(
                    p.type == "parameter" and p.child_by_field_name("pattern") and
                    p.child_by_field_name("pattern").text == left.text and
                    p.child_by_field_name("type").text == b"String" for p in params.named_children
                )
                if string_parameter and op == "+=":
                    expr = node.parent
                    updated = b"{" + self.data[expr.start_byte:expr.end_byte] + b'; ' + left.text + b'.push(\'!\');}'
                    self.mutants.append(Mutant(expr.start_byte, expr.end_byte, updated, line(node),
                                               node.start_point.column + 1, label="extend string append"))
                    return
                if string_parameter or (annotation and annotation.text == b"String" and node.parent.parent == owner):
                    expr = node.parent
                    updated = b"(" + self.data[expr.start_byte:expr.end_byte] + b') + "!"'
                    self.mutants.append(Mutant(expr.start_byte, expr.end_byte, updated, line(node),
                                               node.start_point.column + 1, label="extend string concatenation"))
                    return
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
                expr = node.parent
                while expr.type in {"parenthesized_expression", "unary_expression"}:
                    expr = expr.parent
                if (expr.type in {"binary_expression", "compound_assignment_expr"} and
                        expr.child_by_field_name("operator").text in {b"/", b"%", b"/=", b"%="} and
                        node.start_byte >= expr.child_by_field_name("right").start_byte):
                    replacement = re.sub(r"^0", "2" if op.startswith("1") else "1", replacement)
            except ValueError as exc:
                raise ValueError(f"{self.path}:{line(node)}: {exc}") from exc
            self.mutants.append(Mutant(node.start_byte, node.end_byte, replacement.encode(), line(node),
                                       node.start_point.column + 1))

    def visit(self, node, site):
        before = len(self.mutants)
        function = node.type in FUNCTIONS and node.child_by_field_name("body")
        if function:
            self.context.append(function.start_byte)
            self.callables[function.start_byte] = function
            tail = function
            if function.type in {"block", "statement_block"}:
                tail = next((c for c in reversed(function.named_children) if c.type not in STATIC), None)
                if tail and tail.type == "expression_statement":
                    tail = None if tail.text.endswith(b";") else tail.named_children[0]
                if not self.rust or not tail or tail.type in {"return_expression", "let_declaration"}:
                    tail = None
            if tail and self.changed(tail):
                self.return_sites[function.start_byte].append(tail)
        self.collect(node, site)
        if not node.child_count and len(self.mutants) > before:
            self.ordinary.add(self.context[-1] if self.context else None)
        if function:
            self.context.pop()

    def collect(self, node, site):
        if not self.changed(node):
            return
        kind = node.type
        field = node.child_by_field_name
        if kind in STATIC:
            return
        if self.rust and node.parent and node.parent.type == "array_expression" and (
            node == node.parent.child_by_field_name("length")
        ):
            return
        if kind in {"return_expression", "return_statement"} and self.context:
            if value := next((c for c in node.named_children if c.type not in STATIC), None):
                if self.changed(value):
                    self.return_sites[self.context[-1]].append(value)
        if self.rust and rust_test(node):
            return
        if kind == "export_statement" and any(c.type == "export_clause" for c in node.children):
            return
        if kind in {"import_statement", "export_statement"} and any(c.type == "type" for c in node.children):
            return
        if kind in {"public_field_definition", "field_definition"} and not field("value"):
            return
        if kind == "literal_type" or kind.endswith("_type"):
            return
        if node.parent and node.parent.type in {"as_expression", "satisfies_expression"} and (
            node != node.parent.named_children[0]
        ):
            return
        if kind == "match_pattern":
            self.branches(node)
            if guard := field("condition"):
                self.visit(guard, site)
            return
        if kind == "export_statement":
            decl = field("declaration")
            if (decl and decl.type in STATIC) or node.text.strip() in {b"export {};", b"export {}"}:
                return
            if decl and decl.type in FUNCTIONS:
                self.visit(decl, site)
                return
        if kind == "call_expression" and not self.rust and field("function").text == b"Object.freeze":
            args = field("arguments").named_children
            if len(args) == 1 and line(node) in self.added:
                arg, = args
                self.mutants.append(Mutant(node.start_byte, node.end_byte,
                                           b"(" + self.data[arg.start_byte:arg.end_byte] + b")",
                                           line(node), node.start_point.column + 1, label="omit object freeze"))
                self.ordinary.add(self.context[-1] if self.context else None)
        if kind == "macro_invocation" and static_cells(node):
            return
        if kind in {"macro_definition", "macro_invocation"}:
            raise ValueError(f"{self.path}:{line(node)}: unsupported unexpanded macro")
        if kind in {"decorator", "with_statement", "internal_module", "enum_declaration"}:
            raise ValueError(f"{self.path}:{line(node)}: unsupported executable {kind}")
        if kind in FUNCTIONS and field("body"):
            site = ("function", field("body"))
            for part in node.named_children:
                if part.type == "function_modifiers":
                    for token in part.children:
                        if token.type == "const":
                            self.mask[token.start_byte] = token.end_byte
        elif kind in {"public_field_definition", "field_definition", "required_parameter",
                      "optional_parameter", "assignment_pattern"} and field("value"):
            site = ("initializer", field("value"))
        elif node.parent is not None:
            parent = node.parent
            if (self.rust and parent.type == "block" and not kind.endswith("_item")
                    and node.is_named and kind != "label"):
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
        if kind in {"string", "string_literal"} and site and node.start_byte not in self.templates and node.parent.type in {
            "return_expression", "return_statement", "let_declaration", "variable_declarator",
            "binary_expression", "arguments", "block", "ternary_expression", "arrow_function", "array",
        } and line(node) in self.added and node.text[:1] in {b'"', b"'"}:
            replacement = b'""' if len(node.text) > 2 else b'"x"'
            self.ordinary.add(self.context[-1] if self.context else None)
            self.mutants.append(Mutant(node.start_byte, node.end_byte, replacement,
                                       line(node), node.start_point.column + 1))
        if not node.child_count:
            self.token(node, site)
            return
        self.branches(node)
        for child in node.children:
            self.visit(child, site)
