import { useEffect, useMemo, useState } from "react";
import type { Session } from "../../session.js";
import type { Source } from "../result-export/csvTable.js";
import { sameSource } from "../result-export/csvProvenance.js";

type Props = {session:Session; revision:number; run:Source};
type Reply = {identity:Source; project_revision:number; current:boolean; warnings_of_no_case:string[]};

async function read({session, revision, run}:Props) {
  const {solve,state,revision:solved} = run;
  const args = JSON.stringify({solve,state,revision:solved});
  const reply = await session.send("read_project_warnings", args, {model:revision}) as Reply;
  if (reply?.current !== false || reply.project_revision !== revision
      || typeof reply.identity?.state !== "string" || !sameSource(reply.identity, run)) {
    throw Error("The warning list does not match the selected solve and open revision.");
  }
  const codes = reply.warnings_of_no_case;
  if (!Array.isArray(codes) || codes.some(code => typeof code !== "string" || !code.trim())
      || new Set(codes).size !== codes.length) {
    throw Error("The recorded warning list is incomplete or repeated.");
  }
  return codes;
}

function description(code:string) {
  switch (code) {
    case "CURVED_BEND_TANGENT_DISCONTINUITY": return "A bend does not meet the adjoining pipe in line.";
    case "BEND_GEOMETRY_ONLY_SOLVED_AS_CHORD": return "The solver treated a bend as a straight span between its ends.";
    case "BEND_GEOMETRY_INPUT_MISSING": return "The bend geometry or its source is incomplete.";
    case "BEND_USER_MODIFIER_INPUT_MISSING": return "The inputs for bend stress factors are incomplete.";
    case "BRANCH_USER_MODIFIER_INPUT_MISSING": return "The inputs for branch stress factors are incomplete.";
    case "BEND_USER_MODIFIER_INPUT_INVALID": return "Check the bend stress and flexibility factors.";
    case "BRANCH_USER_MODIFIER_INPUT_INVALID": return "Check the branch stress and flexibility factors.";
    case "LOAD_CATEGORY_PREVIEW_MAPPED": return "The solver used an equivalent static load category.";
    case "RULE_CHECK_INPUTS_MISSING": return "The solve did not have the inputs for a rule check.";
    case "HIGH_DISPLACEMENT_REVIEW": return "Review the large displacement.";
    default: return code.charAt(0) + code.slice(1).toLowerCase().replaceAll("_", " ");
  }
}

export function RecordedWarnings({session, revision, run}:Props) {
  const [attempt, retry] = useState(0);
  const request = useMemo(() => ({session, revision, run, attempt}), [session, revision, run, attempt]);
  const [reply, setReply] = useState<{request:typeof request; codes?:string[]; error?:string}>();
  const offered = session.offered.has("read_project_warnings");
  useEffect(() => {
    if (!offered) return;
    let obsolete = false;
    read(request).then(
      codes => { if (!obsolete) setReply({request,codes}); },
      reason => { if (!obsolete) setReply({request,error:String(reason)}); });
    return () => { obsolete = true; };
  }, [request,offered]);
  if (!offered) return <p role="alert">The warning list for this solve is unavailable.</p>;
  const active = reply?.request === request ? reply : undefined;
  if (!active) return <p aria-busy="true">Reading warnings for this solve…</p>;
  if (!active.codes) return <div>
    <p role="alert" className="issue">Cannot read warnings for this solve. {active.error}</p>
    <button type="button" onClick={() => retry(n => n + 1)}>Retry warnings</button>
  </div>;
  if (!active.codes.length) return <small>No warnings were recorded outside the cases and combinations.</small>;
  return <section>
    <strong>Warnings that name no case or combination</strong>
    <ul className="history-cases">{active.codes.map(code =>
      <li key={code}>{description(code)} <code>{code}</code></li>)}</ul>
  </section>;
}
