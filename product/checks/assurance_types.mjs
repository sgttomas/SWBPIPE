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
      if (t.flags & flags.BooleanLiteral) return "false";
    }
  }
  return null;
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
  const info = {digest: createHash("sha256").update(bytes).digest("hex"), returns: {}, edits: {}};
  function replace(site, node, replacement, label) {
    info.edits[start(site)] = [start(node), end(node), replacement, label];
  }
  function visit(node) {
    if (ts.isFunctionLike(node) && node.body) {
      const signature = checker.getSignatureFromDeclaration(node);
      if (!signature) throw Error("missing callable signature");
      info.returns[start(node.body)] = constant(checker.getReturnTypeOfSignature(signature));
    }
    if (ts.isStringLiteral(node)) {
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
      if (op === "=" && ts.isPropertyAccessExpression(left) && left.expression.kind === ts.SyntaxKind.ThisKeyword) {
        const alternate = constant(leftType);
        if (alternate !== null && alternate !== value(right)) {
          replace(node, right, alternate, "replace assigned value");
        }
      }
      if ((op === "+=" || op === "-=") && ts.isForStatement(node.parent) && node.parent.incrementor === node) {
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
      if (["&&", "||"].includes(op) && contains(rightType, flags.BooleanLike)) {
        if (contains(leftType, nullable) || ts.isBinaryExpression(left) || ts.isCallExpression(left)) {
          replace(token, right, "!(" + value(right) + ")", "negate guarded boolean");
        }
      }
    }
    if (ts.isPostfixUnaryExpression(node) || ts.isPrefixUnaryExpression(node)) {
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
