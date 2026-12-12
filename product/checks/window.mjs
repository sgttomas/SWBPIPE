// Read the same projects TypeScript builds, including the app's client.
import path from "node:path";
import ts from "typescript";

const relative = p => path.relative(process.cwd(), p).split(path.sep).join("/");
const graph = {};
for (const root of process.argv.slice(2)) {
  const config = ts.getParsedCommandLineOfConfigFile(path.resolve(root, "tsconfig.json"), {}, {
    ...ts.sys,
    onUnRecoverableConfigFileDiagnostic: error => { throw Error(error.messageText); }
  });
  if (config.errors.length) throw Error(ts.formatDiagnostics(config.errors, {
    getCanonicalFileName: x => x, getCurrentDirectory: process.cwd, getNewLine: () => "\n"
  }));
  graph[root] = (config.projectReferences ?? []).map(ref =>
    relative(path.dirname(ts.resolveProjectReferencePath(ref))));
}
console.log(JSON.stringify(graph));
