// Why: Compare the observed medians independently of the summary in the pull request.
import { isDeepStrictEqual } from "node:util";
import { distribution, regression } from "./measure.mjs";

const hex = (text, size) => typeof text === "string" && text.length === size && /^[0-9a-f]+$/.test(text);
const fields = ["model", "identifier", "chip", "os", "osBuild"];
const runner = "product/checks/performance/perf.mjs";

function validate(run) {
  if (!run || !hex(run.head,40) || !hex(run.rack?.sha256,64) || !hex(run.sha256,64) ||
      run.instrument !== runner || run.failure || !Number.isSafeInteger(run.machine?.bytes) ||
      run.machine.bytes <= 0 || fields.some(field => typeof run.machine[field] !== "string" || !run.machine[field])) {
    throw Error("Missing measurement identity or failed launch");
  }
  if (!isDeepStrictEqual(run.distribution,distribution(run.samples))) {
    throw Error("Recomputed limits disagree with the recorded samples");
  }
}

function readings(run) {
  return run.samples.map(({elapsedMs,peakBytes,peakWithServicesBytes,hostBusyPercent}) => {
    if (!Number.isSafeInteger(peakWithServicesBytes) || peakWithServicesBytes < peakBytes) {
      throw Error("Missing or inconsistent service-inclusive footprint");
    }
    const reading={elapsedMs,peakBytes,peakWithServicesBytes};
    if (hostBusyPercent!==undefined) {
      if (hostBusyPercent!==null && (!Number.isInteger(hostBusyPercent) || hostBusyPercent<0 || hostBusyPercent>100)) {
        throw Error("Invalid host usage");
      }
      reading.hostBusyPercent=hostBusyPercent;
    }
    return reading;
  });
}

export function compact(run) {
  validate(run);
  const {head,machine,sha256,instrument,mode}=run;
  const samples=readings(run);
  const {time,memory}=distribution(samples);
  return {mode,head,sha256,instrument,machine,rack:{sha256:run.rack.sha256},samples,time,memory};
}

export function calibration(saved) {
  const reference={...saved,distribution:distribution(saved.samples)};
  if (saved.mode!=="calibrate" || !isDeepStrictEqual(saved,compact(reference))) {
    throw Error("Use the measured calibration and its unedited limits");
  }
  return reference;
}

export function submission(run, saved) {
  const before=calibration(saved);
  const candidate=compact(run);
  if (run.mode!=="regress" || run.rack.sha256 !== before.rack.sha256 ||
      !isDeepStrictEqual(run.machine,before.machine) || run.samples.length!==before.samples.length) {
    throw Error("Candidate needs the calibrated machine, rack and number of launches");
  }
  const result=regression(before.samples,candidate.samples);
  if (result.failed.length) throw Error("Rack regression in "+result.failed.join(", "));
  return {...candidate,calibration:before.head};
}

export function report(run, saved) {
  const entry=submission(run,saved);
  return [
    "### Development rack measurement",
    "",
    "The median from the solve request to both displays was "+entry.time.median+" ms (limit "+saved.time.limit+
      " ms). Median sampled peak memory was "+entry.memory.median+" bytes (limit "+saved.memory.limit+" bytes).",
    "",
    "```swbpipe-rack", JSON.stringify(entry), "```",
  ].join("\n");
}

const failedTitle=head=>"### Failed development measurement at `"+head+"`";

export function failedReport(run, saved) {
  const samples=readings(run);
  const {current,failed}=regression(saved.samples,samples);
  if (!failed.length || !run.failure) throw Error("Expected a failed comparison");
  return [
    failedTitle(run.head),
    "",
    "The measured median was "+current.time.median+" ms (limit "+saved.time.limit+" ms) and "+
      current.memory.median+" bytes (limit "+saved.memory.limit+" bytes).",
    "",
    "| Launch | Elapsed time (ms) | Peak bytes | Host CPU use |",
    "| --- | ---: | ---: | ---: |",
    ...samples.map((s,i)=>"| "+(i+1)+" | "+s.elapsedMs+" | "+s.peakBytes+" | "+
      (s.hostBusyPercent==null ? "unavailable" : s.hostBusyPercent+"%")+" |"),
  ].join("\n");
}

export function verify(body, head, rackHash, saved) {
  if (body.split(/\r?\n/).some(line=>line.trim()===failedTitle(head))) {
    throw Error("The rack comparison failed on this head");
  }
  const matches=[];
  for (const [,line] of body.matchAll(/^```swbpipe-rack\r?\n([^\r\n]+)\r?\n```\r?$/gm)) {
    const entry=JSON.parse(line);
    if (entry.head!==head) continue;
    // Why: One canonical line also rules out duplicate keys and rounded integer tokens.
    if (line!==JSON.stringify(entry)) throw Error("Changed measurement record");
    const original=submission({...entry,distribution:distribution(entry.samples)},saved);
    if (original.rack.sha256!==rackHash || !isDeepStrictEqual(original,entry)) {
      throw Error("Mismatched rack, calibration or measurements");
    }
    matches.push(original);
  }
  if (matches.length!==1) throw Error("Expected one development rack measurement for "+head);
  return matches[0];
}
