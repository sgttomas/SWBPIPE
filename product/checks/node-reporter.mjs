// Node can count a file exiting early with status zero as one passed test.
// Check the file summaries against the whole run. A skipped suite also
// needs its own check, since it need not add to the skipped test count.
export default async function* report(events) {
  let tests = 0;
  let total;
  let valid = true;
  const files = [];
  for await (const { type, data } of events) {
    if (type === "test:fail" || (type === "test:pass" && (data.skip || data.todo))) {
      console.error(data.name, data.details.error ?? "skipped or pending");
      valid = false;
    }
    if (type !== "test:summary") continue;
    const counts = data.counts;
    if (!data.success || counts.passed !== counts.tests || counts.failed !== 0 ||
        counts.skipped !== 0 || counts.todo !== 0 || counts.cancelled !== 0 ||
        total !== undefined) valid = false;
    if (data.file === undefined) total = counts.tests;
    else {
      tests += counts.tests;
      files.push([data.file, counts.tests]);
    }
  }
  if (valid && total === tests) {
    if (new URL(import.meta.url).searchParams.has("files")) yield JSON.stringify(files) + "\n";
    yield `SWBPIPE node ${total}\n`;
  } else yield "Missing or unsuccessful Node test result\n";
}
