# Rack measurements on macOS

## Before a change merges

When the check plan selects `rack-performance`, use the calibrated
development Mac. Keep its screen available for the launches. With
the change committed and the working tree clean, choose a new folder
outside the checkout and run from the repository root.

```sh
node product/checks/performance/regression.mjs --record "$folder"
```

The command checks the instrument and the actual selection, builds the
committed sources and launches a fresh installation five times. Include
the complete `measurement.md` from that folder in the pull request.
Keep each attempt's observations for review. Include any `failed.md`
with the history of the failed attempt. Host CPU use covers each launch,
including unrelated processes. It helps explain competition for the
development machine. Every launch counts regardless of load.
A failed time or memory comparison blocks that commit. A later pass
cannot erase a failure at the same commit. Investigate, make the
warranted correction, retain the failure in the pull request and
measure the new commit. A new commit always needs its own measurement.
Local integration prints the folder holding the same evidence. Use
that result if it covers the proposed head. The build is disposable.

The hosted pull request check reads the current pull request, checks
the exact head, rack and development machine, and recomputes the two
medians and limits from the samples. It rejects missing or duplicate
records for the head. An edit to the pull request text alone does not
start a hosted job. If the required result was missing, rerun the failed
job once the record is available. On main and nightly, the hosted Mac
also opens and solves the rack in the installed application. Its
observation cannot establish performance on the development machine.
For a merge group, put the measurement for the temporary merge commit
in the pull request named by the queue ref. Measurements of the
individual branch do not cover the merged inputs.

The inputs to the regression are in [calibration.json](calibration.json).
They come from the unchanged build identified there. Keep the same
inputs across changes. Never replace them to make a failing comparison
pass. A different rack or machine requires a separate calibration and
review before its measurements can be compared.

## Exercising the instrument

Use the repository's check prerequisites, full Git history, the macOS SDK and a
coordinated window slot. Run from the repository root. Use new directories
outside the checkout for each build and each set of observations. The commands
write evidence there for the pull request. Keep these directories out of Git.

```sh
runner=product/checks/performance/perf.mjs
node product/checks/performance/controls.mjs
node "$runner" build "$build"
node "$runner" rehearse "$build" "$trial"
node "$runner" exercise "$build" "$audit"
node "$runner" calibrate "$build" "$baseline"
node "$runner" regress "$build" "$candidate" "$baseline/result.json"
```

The controls use a stand-in, no screen and no saved product observations. They
also check the runner's sources, history and repository scans. The stand-in
selection exercises each file separately and challenges missing and duplicate
registrations. To check the actual committed `rack-performance` registration,
run `python3 -B -m product.checks.performance.selection_trials`. This fails if
the registration is absent. It derives the parts from the product structure,
the panel files from the shell and the rack inputs from its generator.

The build uses the committed product and a private release target with the native test hook.
Only the disposable shell copy observes submissions at the renderer's existing
completion callback. A rehearsal is a single development launch for diagnosing
the path. The exercise also drives the turn and full results audit without
capturing images. Both accept edits to the driver and confer no measurement
credit.

Calibration and regression each open a new private installation per run. Use
the agreed development machine and the same calibration across changes. The
baseline is five no-change runs. Keep its measured samples and thresholds with
the regression and include them in the pull request. The check compares the
candidate medians against the baseline medians plus each baseline range.
The zero-range increments are one millisecond (the elapsed time rounded up
to whole milliseconds) and one byte (the physical footprint counter).
Report the separate service-inclusive peak too. A refusal, missing worker,
failed case, wrong model or incomplete observation is a failed run.

To check existing screen recording access from the same macOS account and
launch context as the trial, run the following command.

```sh
node product/checks/performance/capture.mjs --preflight
```

This compiles the capture helper in temporary storage, runs its
`--preflight` mode and removes the build. The helper only calls
`CGPreflightScreenCaptureAccess`. It requests no permission, enumerates no
windows and captures no images. Read the boolean `screenCaptureAccess` in
the JSON output. A successful query can return `false`. An existing build of
the same helper can be queried directly with `capture-window --preflight`.
The probe checks access again in its own process.

Only at the agreed phase-3 trial on the 16 GB M3 MacBook Air, with window
recording access already granted, run the following command.

```sh
node "$runner" probe "$build" "$probe"
```

The operator keeps the window visible, unobscured and unchanged. The probe
times the Solve click through the first painted results table and result
colour key for the fresh job. It checks the other cases and quantities after
the timed work. Each run compares the solved quantity inventory to the
applicable kinds and exclusions for all three cases. The full audit checks
every published ordinal in stored and SI projections against the drawing
arrays. The unit symbols, dimensions and families must match each declaration.
The drawing must show the dimension of each reading. Where a quantity mixes
dimensions, the driver selects each dimension before its unit and component.
It also checks each axis, section and station separately,
including aggregate choices where available. The case witnesses record the
displayed source, value and state. Model inputs with no case use the native
page filtered by the unstated basis, and keep the bend member location.
A missing control or a mismatched drawing fails the audit. The render sequence,
time, pointer trajectory and camera matrix accompany each redraw. The
window-server crops verify rotation separately. Retain the images with their
timestamps, including any failed turn.

For each launch, keep the window report, concurrent process samples, launch
outcome and measurement summary. Keep the top-level result with them. The
sampler uses macOS physical footprint counters and distinguishes OS services
from descendants. A sampled excess establishes a miss. Polling can miss a
short life or an exit peak, so an observed sum alone cannot establish an
upper bound. Report an inconclusive outcome and any miss to the integrator.
