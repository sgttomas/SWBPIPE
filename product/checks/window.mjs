// Resolve the same projects TypeScript builds, including the app's client.
import { globSync } from "node:fs";
import path from "node:path";
import ts from "typescript";

const relative = p => path.relative(process.cwd(), p).split(path.sep).join("/");
const projects = new Map();
const references = {};
const imports = {};
const outputs = new Set();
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

function moduleArgument(program, node) {
  const arg = unwrap(node);
  if (!ts.isIdentifier(arg)) return arg;
  const binding = program.getTypeChecker().getSymbolAtLocation(arg)?.valueDeclaration;
  if (binding && ts.isVariableDeclaration(binding) && (binding.parent.flags & ts.NodeFlags.Const)
      && binding.initializer) return unwrap(binding.initializer);
  return arg;
}

function isRequire(program, callee) {
  if (!ts.isIdentifier(callee)) return false;
  const checker = program.getTypeChecker();
  const binding = checker.getSymbolAtLocation(callee)?.declarations?.[0];
  if (!binding || binding.getSourceFile().isDeclarationFile ||
      (ts.getCombinedModifierFlags(binding) & ts.ModifierFlags.Ambient)) return callee.text === "require";
  const init = binding.initializer;
  if (!init || !ts.isCallExpression(init) || !ts.isIdentifier(init.expression)) return false;
  const spec = checker.getSymbolAtLocation(init.expression)?.declarations?.[0];
  return spec && ts.isImportSpecifier(spec) && (spec.propertyName ?? spec.name).text === "createRequire" &&
    ["node:module", "module"].includes(spec.parent.parent.parent.moduleSpecifier.text);
}

for (const [root, config] of projects) {
  const edges = new Set();
  const tests = nodeTests(root);
  const options = { ...config.options, noLib: true, types: config.options.types ?? [] };
  if (tests.length) options.allowJs = true;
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
  function resolve(name, file, mode, defer = false) {
    const result = ts.resolveModuleName(name, file, options, host, cache, undefined, mode);
    const unit = result.resolvedModule && owner(result.resolvedModule.resolvedFileName);
    if (!unit || unit === root) return result;
    if (!defer) edges.add(unit);
    return {};
  }
  host.resolveModuleNameLiterals = (names, file, _, opts, source) => names.map(name => {
    // For JS, defer require() edges until we can distinguish shadowed names.
    const defer = ts.isCallExpression(name.parent) && ts.isIdentifier(name.parent.expression);
    return resolve(name.text, file, ts.getModeForUsageLocation(source, name, opts), defer);
  });

  // This also sees triple-slash references and explicit tsconfig inputs.
  const read = host.getSourceFile;
  host.getSourceFile = (file, ...args) => {
    const unit = owner(file);
    if (unit === root) return read(file, ...args);
    if (unit && host.fileExists(file)) edges.add(unit);
  };
  const program = ts.createProgram([...config.fileNames, ...tests], options, host);

  // The compiler skips require() in TS files and wrapped import() literals.
  for (const source of program.getSourceFiles()) {
    function visit(node) {
      if (ts.isCallExpression(node) && node.arguments.length) {
        const name = moduleArgument(program, node.arguments[0]);
        const callee = unwrap(node.expression);
        const dynamic = callee.kind === ts.SyntaxKind.ImportKeyword;
        if (ts.isStringLiteralLike(name) && (dynamic || isRequire(program, callee))) {
          const mode = dynamic ? ts.ModuleKind.ESNext : ts.ModuleKind.CommonJS;
          resolve(name.text, source.fileName, mode);
        }
      }
      ts.forEachChild(node, visit);
    }
    visit(source);
  }
  imports[root] = [...edges].sort();
}
console.log(JSON.stringify({ references, imports }));
