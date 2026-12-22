import { execFileSync } from "node:child_process";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import { calibration, failedReport, report, verify } from "./evidence.mjs";
import { rack, root } from "./rack.mjs";

const here=import.meta.dirname;
const json=file=>JSON.parse(readFileSync(file,"utf8"));
function run(program,...args) {
  // Why: The external check has one terminal result. Preserve child diagnostics under their own label.
  const output=execFileSync(program,args,{cwd:root,encoding:"utf8",maxBuffer:16<<20});
  if (output) console.log(output.trimEnd().split("\n").map(line=>"Rack | "+line).join("\n"));
}
const measure=(...args)=>run(process.execPath,join(here,"perf.mjs"),...args);

function fresh(folder) {
  if (!folder) return mkdtempSync(join(tmpdir(),"rack-regression-"));
  const path=resolve(folder);
  if (path===root || path.startsWith(root+sep)) throw Error("Keep observations outside the repository");
  mkdirSync(path,{mode:0o700});
  return path;
}

export async function pullRequest(event,head,read=fetch) {
  const queue=event.merge_group;
  const number=queue ?
    Number(/^refs\/heads\/gh-readonly-queue\/.+\/pr-(\d+)-[a-f0-9]+$/.exec(queue.head_ref)?.[1]) : event.number;
  const subject=queue ? queue.head_sha : event.pull_request?.head?.sha;
  if (!Number.isSafeInteger(number) || number<1 || subject!==head ||
      event.repository?.full_name!=="sgttomas/SWBPIPE") throw Error("Wrong pull request or checkout");
  // Why: A rerun reuses the original event even after the developer has posted the measurements.
  const response=await read("https://api.github.com/repos/sgttomas/SWBPIPE/pulls/"+number,
    {redirect:"error",signal:AbortSignal.timeout(30000)});
  if (!response.ok) throw Error("Cannot read the current rack measurement: HTTP "+response.status);
  const pr=await response.json();
  // Why: The queue measures its temporary merge commit. Its source PR has a different head.
  if (pr.number!==number || (!queue && pr.head?.sha!==head) || typeof pr.body!=="string") {
    throw Error("The pull request has moved or lacks a measurement");
  }
  return pr.body;
}

function collect(head, saved, rackHash, folder) {
  const directory=fresh(folder);
  try {
    const output=join(directory,"measurement");
    const build=join(directory,"build");
    const baseline=join(directory,"baseline.json");
    writeFileSync(baseline,JSON.stringify(calibration(saved)),{flag:"wx"});
    measure("build",build);
    const result=join(output,"result.json");
    try {
      measure("regress",build,output,baseline);
    } catch (error) {
      if (existsSync(result)) {
        const outcome=json(result);
        if (outcome.comparison?.failed?.length) {
          const failed=failedReport(outcome,saved);
          console.error(failed);
          if (folder) writeFileSync(join(directory,"failed.md"),failed+"\n",{flag:"wx"});
        }
      }
      throw error;
    }
    const text=report(json(result),saved);
    verify(text,head,rackHash,saved);
    if (folder) {
      writeFileSync(join(directory,"measurement.md"),text+"\n",{flag:"wx"});
      console.log("Pull request text in",join(directory,"measurement.md"));
    } else {
      console.log("Development measurements",head,saved.samples.length,"complete launches");
    }
  } finally {
    if (!folder) rmSync(directory,{recursive:true,force:true});
  }
}

function observeMerged() {
  const directory=fresh();
  try {
    const build=join(directory,"build");
    measure("build",build);
    measure("rehearse",build,join(directory,"observation"));
    console.log("Hosted observation only. The development-machine comparison is made before merge.");
  } finally {
    rmSync(directory,{recursive:true,force:true});
  }
}

async function check(args) {
  if (args.length && (args.length!==2 || args[0]!=="--record" || !args[1])) {
    throw Error("Expected --record and a new directory, or no arguments");
  }
  const head=execFileSync("git",["rev-parse","HEAD"],{cwd:root,encoding:"utf8"}).trim();
  const current=rack(head);
  const saved=json(join(here,"calibration.json"));
  calibration(saved);
  if (current.sha256!==saved.rack.sha256) throw Error("The rack needs its own unchanged calibration");
  run(process.execPath,join(here,"controls.mjs"));
  run("python3","-B","-m","product.checks.performance.selection_trials");
  if (process.env.GITHUB_ACTIONS!=="true") {
    collect(head,saved,current.sha256,args[1]);
  } else if (["pull_request","merge_group"].includes(process.env.GITHUB_EVENT_NAME)) {
    const pr=await pullRequest(json(process.env.GITHUB_EVENT_PATH),head);
    const result=verify(pr,head,current.sha256,saved);
    console.log("Checked development measurements at",head,result.time.median,"ms",result.memory.median,"bytes");
  } else if (["push","schedule","workflow_dispatch"].includes(process.env.GITHUB_EVENT_NAME)) {
    observeMerged();
  } else {
    throw Error("The selected head has no development measurement");
  }
  console.log(JSON.stringify({passed:3,failed:0,skipped:0}));
}

if (import.meta.main) await check(process.argv.slice(2));
