// Resolve the same projects TypeScript builds, including the app's client.
import { globSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import ts from "typescript";

const relative = p => path.relative(process.cwd(), p).split(path.sep).join("/");
const projects = new Map();
const references = {};
const imports = {};
const outputs = new Set();
const emitted = new Map();
const directories = new Set();
for (const root of process.argv.slice(2)) {
  const config = ts.getParsedCommandLineOfConfigFile(path.resolve(root, "tsconfig.json"), {}, {
    ...ts.sys,
    onUnRecoverableConfigFileDiagnostic: error => { throw Error(error.messageText); }
  });
  if (config.errors.length) throw Error(ts.formatDiagnostics(config.errors, {
    getCanonicalFileName: x => x, getCurrentDirectory: process.cwd, getNewLine: () => "\n"
  }));
  projects.set(root, config);
  references[root] = (config.projectReferences ?? []).map(ref =>
    relative(path.dirname(ts.resolveProjectReferencePath(ref))));

  // Workspace exports can name declaration files before any project has built.
  // Let the resolver see precisely the paths the compiler would write.
  for (const source of config.fileNames) {
    for (const output of ts.getOutputFileNames(config, source, !ts.sys.useCaseSensitiveFileNames)) {
      outputs.add(path.resolve(output));
      if (/\.[cm]?js$/.test(output)) emitted.set(source, output);
      let dir = path.dirname(path.resolve(output));
      while (!directories.has(dir) && !ts.sys.directoryExists(dir)) {
        directories.add(dir);
        dir = path.dirname(dir);
      }
    }
  }
}

// npm links the workspace directories. realpath alone cannot follow a link
// when the last components of the path have not been emitted yet.
const parents = new Map();
function physicalDir(dir) {
  if (!parents.has(dir)) {
    const parent = path.dirname(dir);
    parents.set(dir, dir === parent || ts.sys.directoryExists(dir)
      ? ts.sys.realpath(dir)
      : path.join(physicalDir(parent), path.basename(dir)));
  }
  return parents.get(dir);
}
function physical(file) {
  const absolute = path.resolve(file);
  if (ts.sys.fileExists(absolute)) return ts.sys.realpath(absolute);
  return path.join(physicalDir(path.dirname(absolute)), path.basename(absolute));
}

// Node also discovers handwritten JS tests outside tsconfig's include.
function nodeTests(root) {
  return globSync(["**/{test,test-*,*.test,*-test,*_test}.{js,cjs,mjs}", "**/test/**/*.{js,cjs,mjs}"],
    { cwd: root, exclude: ["**/node_modules/**", "**/dist/**"] }).map(p => path.resolve(root, p));
}

function unwrap(node) {
  while (ts.isParenthesizedExpression(node) || ts.isAsExpression(node) || ts.isTypeAssertionExpression(node)) {
    node = node.expression;
  }
  return node;
}

const nodeModule = Symbol("node:module");
const nodeProcess = Symbol("node:process");
const getBuiltin = Symbol("getBuiltinModule");
const factory = Symbol("createRequire");
const urls = Symbol("node:url");
function builtin(name) {
  if (name === "process" || name === "node:process") return nodeProcess;
  if (name === "node:module" || name === "module") return nodeModule;
  if (name === "node:url" || name === "url") return urls;
}

function member(base, name) {
  if (base?.from && name === "call") return { from: base.from, offset: 1 };
  if (base instanceof Map) return base.get(name);
  if (base === nodeProcess) {
    if (name === "getBuiltinModule") return getBuiltin;
    if (name === "default") return nodeProcess;
  }
  if (base === nodeModule) {
    if (name === "createRequire") return factory;
    if (name === "default" || name === "Module") return nodeModule;
  }
  if (base === urls) {
    if (name === "URL") return URL;
    if (name === "pathToFileURL") return pathToFileURL;
    if (name === "fileURLToPath") return fileURLToPath;
    if (name === "default") return urls;
  }
  if (base instanceof URL && name === "href") return base.href;
}

function origin(value) {
  if (value instanceof URL || (typeof value === "string" && value.startsWith("file:"))) {
    try { value = fileURLToPath(value); } catch { return; }
  }
  if (typeof value !== "string" || !path.isAbsolute(value)) return;
  return value.endsWith(path.sep) ? path.join(value, "index.js") : value;
}

// Follow immutable bindings to Node's loader and its resolution base. A local
// function or property named createRequire is not evidence of a module load.
function staticValues(program, resolve) {
  const checker = program.getTypeChecker();
  const cache = new Map();
  function value(node) {
    if (!node) return;
    node = unwrap(node);
    if (!cache.has(node)) {
      cache.set(node, undefined); // cyclic bindings
      cache.set(node, infer(node));
    }
    return cache.get(node);
  }

  // Node's builtins have no declarations in the bare TypeScript project.
  // Recover their re-exports from the same resolved helper files.
  const modules = new Map();
  function loaderExports(name, from, mode) {
    if (typeof name !== "string") return;
    const direct = builtin(name);
    if (direct) return direct;
    const path = resolve(name, from, mode).resolvedModule?.resolvedFileName;
    const source = path && program.getSourceFile(path);
    if (!source) return;
    if (modules.has(source)) return modules.get(source);
    const exports = new Map();
    modules.set(source, exports);
    for (const stmt of source.statements) {
      if (ts.isExportDeclaration(stmt) && !stmt.exportClause && !stmt.isTypeOnly) {
        const base = loaderExports(stmt.moduleSpecifier?.text, path, ts.ModuleKind.ESNext);
        for (const key of ["createRequire", "Module", "getBuiltinModule"]) {
          const item = member(base, key);
          if (item) exports.set(key, item);
        }
      }
      if (!ts.isExpressionStatement(stmt) || !ts.isBinaryExpression(stmt.expression) ||
          stmt.expression.operatorToken.kind !== ts.SyntaxKind.EqualsToken) continue;
      const { left, right } = stmt.expression;
      if (!ts.isPropertyAccessExpression(left)) continue;
      const base = left.expression;
      if (ts.isIdentifier(base) && base.text === "module" && left.name.text === "exports") {
        const item = value(right);
        if (item) modules.set(source, item);
      } else if ((ts.isIdentifier(base) && base.text === "exports") ||
                 (ts.isPropertyAccessExpression(base) && ts.isIdentifier(base.expression) &&
                  base.expression.text === "module" && base.name.text === "exports")) {
        exports.set(left.name.text, value(right));
      }
    }
    return modules.get(source);
  }

  function importedParameter(param) {
    const handler = param.parent;
    const call = handler.parent;
    if (handler.parameters[0] !== param || !ts.isCallExpression(call) || call.arguments[0] !== handler ||
        !ts.isPropertyAccessExpression(call.expression) || call.expression.name.text !== "then") return;
    const promise = unwrap(call.expression.expression);
    if (ts.isCallExpression(promise) && promise.expression.kind === ts.SyntaxKind.ImportKeyword)
      return value(promise);
  }

  function binding(symbol) {
    // Follow one alias at a time so a re-export from node:module retains its
    // origin even without loading declarations for external packages.
    const visited = new Set();
    while (symbol && !visited.has(symbol)) {
      visited.add(symbol);
      const decl = symbol.declarations?.[0];
      if (!decl) return;
      if (ts.isParameter(decl)) return importedParameter(decl);
      if (ts.isBindingElement(decl) && ts.isObjectBindingPattern(decl.parent)) {
        const variable = decl.parent.parent;
        if (ts.isParameter(variable))
          return member(importedParameter(variable), (decl.propertyName ?? decl.name).text);
        if (ts.isVariableDeclaration(variable) && (variable.parent.flags & ts.NodeFlags.Const))
          return member(value(variable.initializer), (decl.propertyName ?? decl.name).text);
      }
      if (ts.isVariableDeclaration(decl) && (decl.parent.flags & ts.NodeFlags.Const))
        return value(decl.initializer);
      if (!(symbol.flags & ts.SymbolFlags.Alias)) return;
      const clause = ts.findAncestor(decl, n => ts.isImportDeclaration(n) || ts.isExportDeclaration(n));
      if (clause) {
        const mod = loaderExports(clause.moduleSpecifier?.text, decl.getSourceFile().fileName, ts.ModuleKind.ESNext);
        const named = ts.isImportSpecifier(decl) || ts.isExportSpecifier(decl);
        const item = named ? member(mod, (decl.propertyName ?? decl.name).text) : mod;
        if (item && (!(item instanceof Map) || item.size)) return item;
      }
      symbol = checker.getImmediateAliasedSymbol(symbol);
    }
  }

  function infer(node) {
    if (ts.isStringLiteralLike(node)) return node.text;
    const source = node.getSourceFile().fileName;
    const runtime = emitted.get(source) ?? source;
    if (ts.isIdentifier(node)) {
      const symbol = checker.getSymbolAtLocation(node);
      const decl = symbol?.declarations?.[0];
      if (!decl || ts.isSourceFile(decl) || decl.getSourceFile().isDeclarationFile ||
          (ts.getCombinedModifierFlags(decl) & ts.ModifierFlags.Ambient)) {
        if (node.text === "module") return new Map([["require", { from: source }]]);
        if (node.text === "process") return nodeProcess;
        if (node.text === "require") return { from: source };
        if (node.text === "__filename") return runtime;
        if (node.text === "URL") return URL;
        return;
      }
      return binding(symbol);
    }
    if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
      const key = ts.isPropertyAccessExpression(node) ? node.name.text : value(node.argumentExpression);
      const base = unwrap(node.expression);
      if (ts.isMetaProperty(base) && base.keywordToken === ts.SyntaxKind.ImportKeyword) {
        if (key === "url") return pathToFileURL(runtime).href;
        if (key === "filename") return runtime;
      }
      return member(value(base), key) ?? binding(checker.getSymbolAtLocation(node));
    }
    if (ts.isNewExpression(node) && value(node.expression) === URL && node.arguments) {
      const [target, base] = node.arguments.map(value);
      if (typeof target === "string" && (typeof base === "string" || base instanceof URL))
        return URL.parse(target, base);
    }
    if (ts.isAwaitExpression(node)) return value(node.expression);
    if (ts.isCallExpression(node)) {
      const callee = value(node.expression);
      const arg = value(node.arguments[callee?.offset ?? 0]);
      if (callee === factory) return { from: origin(arg) ?? runtime };
      if (callee === pathToFileURL && typeof arg === "string") return pathToFileURL(arg);
      if (callee === fileURLToPath) return origin(arg);
      if (callee === getBuiltin) return builtin(arg);
      if (callee?.from) return loaderExports(arg, callee.from, ts.ModuleKind.CommonJS);
      if (node.expression.kind === ts.SyntaxKind.ImportKeyword) return loaderExports(arg, source, ts.ModuleKind.ESNext);
    }
  }
  return value;
}

for (const [root, config] of projects) {
  const edges = new Set();
  const tests = nodeTests(root);
  const options = { ...config.options, allowJs: true, noLib: true, types: config.options.types ?? [] };
  const host = ts.createCompilerHost(options, true);
  host.fileExists = file => ts.sys.fileExists(file) || outputs.has(physical(file));
  host.directoryExists = dir => ts.sys.directoryExists(dir) || directories.has(physicalDir(path.resolve(dir)));
  host.realpath = physical;

  // Stop at the first unit boundary. A supplier's own imports are its edges.
  function owner(file) {
    const name = relative(physical(file));
    return [...projects.keys()].find(unit => name.startsWith(unit + "/"));
  }
  const cache = ts.createModuleResolutionCache(process.cwd(), host.getCanonicalFileName, options);
  function resolve(name, file, mode) {
    const result = ts.resolveModuleName(name, file, options, host, cache, undefined, mode);
    const unit = result.resolvedModule && owner(result.resolvedModule.resolvedFileName);
    if (!unit || unit === root) return result;
    edges.add(unit);
    return {};
  }
  host.resolveModuleNameLiterals = (names, file, _, opts, source) => names.map(name => {
    // Defer JS require() until we can distinguish shadowed names. Even a
    // local helper reached only by a shadowed call must stay out of the graph.
    if (ts.isCallExpression(name.parent) && ts.isIdentifier(name.parent.expression)) return {};
    return resolve(name.text, file, ts.getModeForUsageLocation(source, name, opts));
  });

  // This also sees triple-slash references and explicit tsconfig inputs.
  const read = host.getSourceFile;
  host.getSourceFile = (file, ...args) => {
    const unit = owner(file);
    if (unit === root) return read(file, ...args);
    if (unit && host.fileExists(file)) edges.add(unit);
  };

  // TypeScript does not follow all loader calls. Feed reachable helpers back
  // to the compiler, including JS outside the tsconfig and Node test globs.
  const pending = new Set([...config.fileNames, ...tests]);
  // A newly reached CommonJS helper can also supply the loader to its
  // caller. Rebind the entry points until the reachable set stops growing.
  let previous = 0;
  while (pending.size > previous) {
    previous = pending.size;
    const program = ts.createProgram([...pending], options, host);
    const value = staticValues(program, resolve);
    function visit(node) {
      if (ts.isCallExpression(node) && node.arguments.length) {
        const dynamic = node.expression.kind === ts.SyntaxKind.ImportKeyword;
        const loader = dynamic ? { from: node.getSourceFile().fileName } : value(node.expression);
        const from = loader?.from;
        const name = from && value(node.arguments[loader.offset ?? 0]);
        if (typeof name === "string") {
          const mode = dynamic ? ts.ModuleKind.ESNext : ts.ModuleKind.CommonJS;
          const resolved = resolve(name, from, mode).resolvedModule?.resolvedFileName;
          if (resolved && owner(resolved) === root && ts.sys.fileExists(resolved) && !program.getSourceFile(resolved))
            pending.add(resolved);
        }
      }
      ts.forEachChild(node, visit);
    }
    for (const source of program.getSourceFiles()) {
      visit(source);
    }
  }
  imports[root] = [...edges].sort();
}
console.log(JSON.stringify({ references, imports }));
