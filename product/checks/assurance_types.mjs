import {createHash} from "node:crypto";
import {readFileSync} from "node:fs";
import {createRequire} from "node:module";
import path from "node:path";

const ts = createRequire(path.resolve("package.json"))("typescript");
if (ts.version !== "5.9.3") throw Error("requires TypeScript 5.9.3");
const flags = ts.TypeFlags;
const nullable = flags.Null | flags.Undefined;
const contains = (type, mask) => (type.isUnion() ? type.types : [type]).some(t => t.flags & mask);

function constant(type) {
  const parts = type.isUnion() ? type.types : [type];
  for (const t of parts) {
    if (t.flags & flags.Number) return "0";
    if (t.flags & flags.Boolean) return "false";
    if (t.flags & flags.String) return '""';
    if (t.flags & flags.BigInt) return "0n";
  }
  if (contains(type, flags.Undefined)) return "undefined";
  if (contains(type, flags.Null)) return "null";
  if (type.isUnion()) {
    for (const t of parts) {
      if (t.isLiteral() && typeof t.value !== "object") return JSON.stringify(t.value);
      if (t.flags & flags.BooleanLiteral) return t.intrinsicName;
    }
  }
  return null;
}

function orKeepsPresentValues(checker, type, fallback) {
  while (ts.isParenthesizedExpression(fallback)) fallback = fallback.expression;
  const parts = type.isUnion() ? type.types : [type];
  const present = parts.filter(t => !(t.flags & nullable));
  const falsy = [checker.getStringLiteralType(""), checker.getNumberLiteralType(0), checker.getFalseType(),
    checker.getBigIntLiteralType({negative: false, base10Value: "0"})];
  return present.length > 0 && present.every(t => {
    if (t.flags & flags.StringLike && ts.isStringLiteralLike(fallback) && fallback.text === "") return true;
    if (t.flags & flags.BooleanLike && fallback.kind === ts.SyntaxKind.FalseKeyword) return true;
    const object = flags.Object | flags.NonPrimitive;
    const candidate = (t.flags & (object | flags.Literal | flags.TemplateLiteral)) ||
      (t.isIntersection() && t.types.every(part => part.flags & object));
    return candidate && !falsy.some(v => checker.isTypeAssignableTo(v, t));
  });
}

function inspect(source, checker, bytes) {
  const offsets = [0];
  let size = 0;
  for (const char of source.text) {
    size += Buffer.byteLength(char);
    if (char.length === 2) offsets.push(null);
    offsets.push(size);
  }
  const bom = bytes.length - size;
  if (![0, 3].includes(bom) || bytes.subarray(bom).toString() !== source.text) {
    throw Error("compiler source differs from the input");
  }
  const offset = pos => bom + offsets[pos];
  const start = node => offset(node.getStart(source));
  const end = node => offset(node.end);
  const value = node => node.getText(source);
  const info = {digest: createHash("sha256").update(bytes).digest("hex"), returns: {}, edits: {}, logical: {}, alternatives: {}, initializers: {}, controls: {}, imports: []};
  function importSubstitute(result) {
    if (result.flags & flags.Void) return "void 0";
    const fixed = flags.Literal | flags.Null | flags.Undefined;
    if (result.flags & fixed || contains(result, flags.EnumLike)) return null;
    if (checker.isArrayType(result)) return "[]";
    if (result.flags & flags.Object) {
      if (result.target?.isClassOrInterface() || result.getConstructSignatures().length ||
          checker.getIndexInfosOfType(result).length) return null;
      let variable = false;
      for (const field of checker.getPropertiesOfType(result)) {
        // Why: A mapped symbol key can have no declaration and its internal name is not a string key.
        if (field.escapedName !== ts.escapeLeadingUnderscores(field.name) || field.name === "__proto__") return null;
        const type = checker.getTypeOfSymbolAtLocation(field, source);
        if (contains(type, flags.EnumLike)) return null;
        if (field.flags & ts.SymbolFlags.Optional || !(type.flags & fixed)) variable = true;
        for (const member of field.declarations ?? []) {
          if (ts.getCombinedModifierFlags(member) & (ts.ModifierFlags.Private | ts.ModifierFlags.Protected)) return null;
          if (member.name && (ts.isPrivateIdentifier(member.name) || ts.isComputedPropertyName(member.name))) return null;
        }
      }
      if (!variable) return null;
    }
    return freshValue(result);
  }
  function importedTypes(item, name, alias) {
    const binding = checker.getSymbolAtLocation(item.name);
    if (!binding || !(binding.flags & ts.SymbolFlags.Alias)) return null;
    const provider = checker.getAliasedSymbol(binding);
    const generic = symbol => symbol.declarations?.some(decl => decl.typeParameters?.length);
    if (generic(provider)) return null;
    let written = provider.flags & ts.SymbolFlags.Type ? "type " + name + "=" + alias + ";" : "";
    if (provider.flags & ts.SymbolFlags.Namespace) {
      const members = [];
      for (const symbol of checker.getExportsOfModule(provider)) {
        if (!(symbol.flags & ts.SymbolFlags.Type) || symbol.flags & (ts.SymbolFlags.Value | ts.SymbolFlags.Namespace) ||
            generic(symbol) || !ts.isIdentifierText(symbol.name, ts.ScriptTarget.ES2022)) return null;
        members.push("export type " + symbol.name + "=" + alias + "." + symbol.name + ";");
      }
      written += "declare namespace " + name + "{" + members.join("") + "}";
    }
    return written;
  }
  function importTrial(node, item) {
    const type = checker.getTypeAtLocation(item.name);
    const signatures = type.getCallSignatures();
    if (signatures.length !== 1 || type.getConstructSignatures().length || type.getProperties().length ||
        checker.getIndexInfosOfType(type).length) return null;
    const [signature] = signatures;
    if (signature.typeParameters?.length || signature.thisParameter || checker.getTypePredicateOfSignature(signature)) return null;
    const substitute = importSubstitute(checker.getReturnTypeOfSignature(signature));
    const name = value(item.name);
    let alias = "__swbpipeImported" + start(item.name);
    while (source.text.includes(alias)) alias += "_";
    // Why: A function can also introduce a type name and names qualified by its namespace.
    const typed = /\.[cm]?tsx?$/.test(source.fileName);
    const types = typed ? importedTypes(item, name, alias) : "";
    if (types === null) return null;
    const renamed = item.propertyName ? alias : name + " as " + alias;
    const suffix = bytes.subarray(end(item.name), end(node)).toString("utf8");
    // Why: Imported functions can be called during module initialization before their declaration in the file.
    const params = typed ? ": Parameters<typeof " + alias + ">" : "";
    const output = typed ? ": ReturnType<typeof " + alias + ">" : "";
    const declaration = renamed + suffix + (suffix.endsWith(";") ? "" : ";") + types +
      "function " + name + "(..._args" + params + ")" + output + "{";
    const forwarded = declaration + "return " + alias + "(..._args);}";
    const body = substitute === null ? 'throw new Error("interrupted");' : "return " + substitute + ";";
    return [forwarded, declaration + body + "}", substitute === null];
  }
  function importedFunctions(node) {
    const clause = node.importClause;
    if (!clause || clause.isTypeOnly) return;
    const record = (item, name, trial) => {
      info.imports.push([start(node), start(item), start(name), end(item), start(node.moduleSpecifier), end(node), trial]);
    };
    if (clause.name) record(clause.name, clause.name, null);
    const refs = clause.namedBindings;
    if (refs && ts.isNamedImports(refs)) {
      for (const item of refs.elements) {
        if (!item.isTypeOnly) record(item, item.name, importTrial(node, item));
      }
    }
  }
  function replace(site, node, replacement, label) {
    info.edits[start(site)] = [start(node), end(node), replacement, label];
  }
  function freshValue(type) {
    const simple = constant(type);
    if (simple !== null) return simple;
    if (type.flags & flags.BooleanLiteral) return type.intrinsicName;
    if (type.isStringLiteral() || type.isNumberLiteral()) return JSON.stringify(type.value);
    if (checker.isArrayType(type)) return "[]";
    if (!type.isClassOrInterface() && type.flags & flags.Object && !type.getCallSignatures().length) {
      const props = checker.getPropertiesOfType(type);
      const fields = [];
      for (const prop of props) {
        if (prop.flags & ts.SymbolFlags.Optional) continue;
        const property = checker.getTypeOfSymbolAtLocation(prop, source);
        const field = property.flags & flags.BooleanLiteral ? property.intrinsicName : constant(property);
        if (field === null) return null;
        fields.push(JSON.stringify(prop.name) + ":" + field);
      }
      if (fields.length) return "({" + fields.join(",") + "})";
    }
    return null;
  }
  function recordTag(node) {
    const field = node.parent;
    if (!ts.isPropertyAssignment(field) || !ts.isIdentifier(field.name) ||
        !ts.isObjectLiteralExpression(field.parent)) return;
    const record = field.parent;
    const context = checker.getContextualType(record);
    if (!context?.isUnion() || context.types.length !== 2) return;
    const tags = context.types.map(member => {
      const prop = checker.getPropertyOfType(member, field.name.text);
      if (!prop || prop.flags & ts.SymbolFlags.Optional) return null;
      const type = checker.getTypeOfSymbolAtLocation(prop, field);
      return type.flags & flags.BooleanLiteral ? type.intrinsicName : null;
    });
    if (!tags.includes("true") || !tags.includes("false")) return;
    const other = freshValue(context.types[1 - tags.indexOf(value(node))]);
    if (other !== null) replace(node, record, other, "swap tagged record");
  }
  function discriminant(node, token, left, right, op) {
    const primitive = ts.isTypeOfExpression(left);
    if (!["===", "!=="].includes(op) || !ts.isStringLiteral(right) ||
        !(primitive || (ts.isPropertyAccessExpression(left) && ts.isIdentifier(left.name) && !left.questionDotToken)) ||
        !ts.isIdentifier(left.expression)) return;
    const id = left.expression;
    const type = checker.getTypeAtLocation(id);
    if (!type.isUnion() || type.types.length !== 2) return;
    const tags = [];
    for (const member of type.types) {
      if (primitive) {
        if (member.flags & flags.String) tags.push("string");
        else if (member.flags & flags.Number) tags.push("number");
        else return;
        continue;
      }
      const prop = checker.getPropertyOfType(member, left.name.text);
      if (!prop || prop.flags & ts.SymbolFlags.Optional) return;
      const tag = checker.getTypeOfSymbolAtLocation(prop, id);
      if (!tag.isStringLiteral()) return;
      tags.push(tag.value);
    }
    if (!tags.includes(right.text) || tags[0] === tags[1]) return;
    const symbol = checker.getSymbolAtLocation(id);
    let narrowed = false;
    function inspectUse(expr) {
      if (narrowed || expr.end <= node.end) return;
      if (ts.isIdentifier(expr) && expr.text === id.text && checker.getSymbolAtLocation(expr) === symbol &&
          type.types.includes(checker.getTypeAtLocation(expr))) narrowed = true;
      ts.forEachChild(expr, inspectUse);
    }
    if (!symbol || !/\.[cm]?tsx?$/.test(source.fileName)) return;
    const owner = node.parent;
    if (ts.isIfStatement(owner) && owner.expression === node) {
      inspectUse(owner.thenStatement);
      if (owner.elseStatement) inspectUse(owner.elseStatement);
      if (ts.isReturnStatement(owner.thenStatement) && ts.isBlock(owner.parent)) {
        const following = owner.parent.statements[owner.parent.statements.indexOf(owner) + 1];
        if (following && ts.isReturnStatement(following)) inspectUse(following);
      }
    } else if (ts.isConditionalExpression(owner) && owner.condition === node) {
      inspectUse(owner.whenTrue);
      inspectUse(owner.whenFalse);
    }
    if (!narrowed) return;
    const arg = id.text === "__subject" ? "__subject2" : "__subject";
    const other = tags.find(tag => tag !== right.text);
    const original = op === "===" ? right.text : other;
    const narrowedType = primitive ? original :
      "(typeof " + value(id) + " & {" + value(left.name) + ":" + JSON.stringify(original) + "})";
    const classifier = primitive ? "typeof " + arg : arg + "." + value(left.name);
    function predicate(comparison, tag) {
      return "((" + arg + ": typeof " + value(id) + "): " + arg + " is " + narrowedType +
        " => " + classifier + comparison + JSON.stringify(tag) + ")(" + value(id) + ")";
    }
    const control = [start(node), end(node), predicate(op, right.text)];
    info.controls[start(token)] = control;
    info.controls[start(right)] = control;
    replace(token, node, predicate(op === "===" ? "!==" : "===", right.text), "invert discriminant operator");
    replace(right, node, predicate(op, other), "replace discriminant literal");
  }
  function loopStep(node) {
    if (ts.isForStatement(node.parent) && node.parent.incrementor === node) return true;
    if (!ts.isIdentifier(node.left)) return false;
    const counter = checker.getSymbolAtLocation(node.left);
    if (!counter) return false;
    function readsCounter(expr) {
      if (ts.isIdentifier(expr)) return checker.getSymbolAtLocation(expr) === counter;
      return ts.forEachChild(expr, readsCounter);
    }
    for (let scope = node.parent; scope && !ts.isFunctionLike(scope); scope = scope.parent) {
      if (ts.isWhileStatement(scope) || ts.isDoStatement(scope)) return readsCounter(scope.expression);
    }
    return false;
  }
  function visit(node) {
    if (ts.isImportDeclaration(node)) importedFunctions(node);
    if (node.kind === ts.SyntaxKind.TrueKeyword || node.kind === ts.SyntaxKind.FalseKeyword) recordTag(node);
    if (ts.isFunctionLike(node) && node.body) {
      const signature = checker.getSignatureFromDeclaration(node);
      if (!signature) throw Error("missing callable signature");
      const result = checker.getReturnTypeOfSignature(signature);
      const replacement = constant(result);
      info.returns[start(node.body)] = replacement;
      if (result.isUnion()) {
        const values = result.types.map(freshValue);
        const other = values.find(v => v !== null && v !== replacement);
        if (other) info.alternatives[start(node.body)] = other;
      }
    }
    if (ts.isExportAssignment(node) || (ts.isVariableDeclaration(node) && node.initializer &&
        ts.isVariableDeclarationList(node.parent) && ts.isVariableStatement(node.parent.parent) &&
        ts.isSourceFile(node.parent.parent.parent))) {
      const expr = ts.isExportAssignment(node) ? node.expression : node.initializer;
      const type = checker.getTypeAtLocation(expr);
      if (ts.isNewExpression(expr) && ts.isIdentifier(expr.expression) &&
          ["Set", "Map"].includes(expr.expression.text) && !expr.arguments?.length &&
          type.symbol?.name === expr.expression.text) {
        const args = checker.getTypeArguments(type);
        const map = expr.expression.text === "Map";
        const members = args.map(freshValue);
        if (members.length === (map ? 2 : 1) && !members.includes(null)) {
          const item = map ? "[" + members.join(",") + "]" : members[0];
          const changed = value(expr).replace(/\(\s*\)$/, "") + "([" + item + "])";
          info.initializers[start(expr)] = [end(expr), changed, map ? "seed empty map" : "seed empty set"];
        }
      } else if (ts.isCallExpression(expr) || ts.isPropertyAccessExpression(expr)) {
        const alternate = constant(type);
        if (alternate !== null) info.initializers[start(expr)] = [end(expr), alternate, "replace module value"];
      }
    }
    if (ts.isStringLiteral(node) && !info.controls[start(node)]) {
      const context = checker.getContextualType(node);
      if (context?.isUnion()) {
        const other = context.types.find(t => t.isStringLiteral() && t.value !== node.text);
        if (other) replace(node, node, JSON.stringify(other.value), "use alternate contextual string");
      }
    }
    if (ts.isBinaryExpression(node)) {
      const {left, right, operatorToken: token} = node;
      const op = value(token);
      const leftType = checker.getTypeAtLocation(left);
      const rightType = checker.getTypeAtLocation(right);
      if (op === "??") {
        if (orKeepsPresentValues(checker, leftType, right)) {
          // Why: The generic parameter carries the surrounding type back to callbacks and literal choices.
          const read = /\.[cm]?tsx?$/.test(source.fileName)
            ? "(<T,>(_value:T|null|undefined):T|undefined=>void 0)(" + value(left) + ")"
            : "[(" + value(left) + "), void 0][1]";
          replace(token, node, "(" + read + " ?? (" + value(right) + "))", "always use fallback");
        } else {
          // Why: A surrounding nullish expression cannot mix with an unparenthesised logical OR.
          replace(token, node, "((" + value(left) + ") || (" + value(right) + "))", "?? to ||");
        }
      }
      if (op === "=" && ts.isPropertyAccessExpression(left) && left.expression.kind === ts.SyntaxKind.ThisKeyword) {
        const alternate = freshValue(leftType);
        if (alternate !== null && alternate !== value(right)) {
          replace(node, right, alternate, "replace assigned value");
        }
      }
      if ((op === "+=" || op === "-=") && loopStep(node)) {
        replace(token, right, "(" + value(right) + ") * 2", "double loop step");
        if (ts.isNumericLiteral(right)) replace(right, right, "(" + value(right) + ") * 3", "triple loop step");
      }
      if ((op === "+" || op === "+=") && contains(checker.getTypeAtLocation(node), flags.StringLike)) {
        replace(token, right, "(" + value(right) + ' + "!")', "extend string concatenation");
      }
      if (["===", "!==", "==", "!="].includes(op)) {
        if (contains(leftType, nullable) || contains(rightType, nullable)) {
          const force = op.startsWith("!") ? " && Boolean(false)" : " || Boolean(true)";
          replace(token, node, "((" + value(node) + ")" + force + ")", "alter null guard");
        }
        for (const [literal, other] of [[left, rightType], [right, leftType]]) {
          if (!ts.isStringLiteral(literal) || !other.isUnion()) continue;
          const alternate = other.types.find(t => t.isStringLiteral() && t.value !== literal.text);
          if (alternate) replace(literal, literal, JSON.stringify(alternate.value), "swap literal union member");
        }
      }
      discriminant(node, token, left, right, op);
      if (["&&", "||"].includes(op)) {
        const truth = contains(rightType, flags.BooleanLike | flags.Any | flags.Unknown) &&
          !(rightType.flags & flags.BooleanLiteral);
        info.logical[start(token)] = truth;
        if (!truth && op === "||") {
          replace(token, node, "(void (" + value(left) + "), " + value(right) + ")", "always use fallback");
        } else if (!truth && op === "&&" && contains(leftType, nullable)) {
          const empty = contains(leftType, flags.Undefined) ? "void 0" : "null";
          replace(token, node, "(void (" + value(left) + "), " + empty + ")", "bypass guarded value");
        }
      }
      if (["&&", "||"].includes(op) && contains(rightType, flags.BooleanLike)) {
        if (contains(leftType, nullable) || ts.isBinaryExpression(left) || ts.isCallExpression(left)) {
          replace(token, right, "!(" + value(right) + ")", "negate guarded boolean");
        }
      }
    }
    if (ts.isPostfixUnaryExpression(node) || ts.isPrefixUnaryExpression(node)) {
      if (node.operator === ts.SyntaxKind.ExclamationToken && contains(checker.getTypeAtLocation(node.operand), nullable)) {
        replace(node, node, "(" + value(node) + " || Boolean(true))", "force missing value");
      }
      if (node.operator === ts.SyntaxKind.PlusPlusToken || node.operator === ts.SyntaxKind.MinusMinusToken) {
        const at = ts.isPostfixUnaryExpression(node) ? end(node) - 2 : start(node);
        const op = node.operator === ts.SyntaxKind.PlusPlusToken ? "+=" : "-=";
        info.edits[at] = [start(node), end(node), "(" + value(node.operand) + " " + op + " 2)", "double update step"];
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
  return info;
}

const data = JSON.parse(readFileSync(process.argv[2], "utf8"));
const output = {};
for (const [unit, files] of Object.entries(data)) {
  const config = ts.getParsedCommandLineOfConfigFile(path.resolve(unit, "tsconfig.json"), {}, {
    ...ts.sys,
    onUnRecoverableConfigFileDiagnostic() { throw Error("unavailable TypeScript configuration"); }
  });
  if (!config || config.errors.length) throw Error("invalid TypeScript configuration");
  const names = new Set(config.fileNames);
  for (const file of files) {
    if (/\.[cm]?jsx?$/.test(file)) names.add(path.resolve(file));
  }
  const program = ts.createProgram({
    rootNames: [...names],
    options: {...config.options, allowJs: true},
    projectReferences: config.projectReferences
  });
  const checker = program.getTypeChecker();
  for (const file of files) {
    const source = program.getSourceFile(path.resolve(file));
    if (!source) throw Error("changed file missing from TypeScript program: " + file);
    output[file] = inspect(source, checker, readFileSync(file));
  }
}
console.log(JSON.stringify(output));
