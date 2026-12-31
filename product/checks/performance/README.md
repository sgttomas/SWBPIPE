# Rack measurement instrument

Run the offline controls from a clean repository root on macOS with the
[check prerequisites](../README.md), full Git history and the macOS SDK.

```sh
node product/checks/performance/controls.mjs
```

This exercises the assembled window driver against an invented session,
the memory sampler against small processes and the Swift capture analysis
against synthetic images. It checks the Git moves from the earlier desktop
runner and scans the committed inputs. It opens no application window and
takes no screen images. There is no calibration or merge check here.

## Reading a diagnostic

The entry point is `perf.mjs`. Its `build DIRECTORY` command exports the
committed product into a new private directory outside the checkout.
It uses the ordinary window assembler, the native test hook and an isolated
Cargo target. Set `CARGO_BUILD_JOBS` to limit build parallelism.

A live run uses `MODE BUILD OUTPUT` with that build and a new output directory
outside the checkout. Each run starts a fresh private installation and
checks the committed rack, revision, uncached session and separate worker.
The recording in project history must match the fresh solve and all three
load cases. The runner checks this after timing.

* `rehearse-hidden` stops at submission. A hidden window can suspend paint.
* `rehearse` waits for a visible table and the current drawing with a
  selected rack case and matching quantity heading, then two paint callbacks.
* `exercise` adds a turn and compares the published inventory, table pages
  and drawing sources for the three cases. It does not capture images.
* `probe` requires a 16 GB M3 MacBook Air, an unobscured window and existing
  screen recording access. It checks rotation from window crops separately
  from the intervals between actual drawing submissions. A compositor
  repeat extends an interval. An unchanged redraw starts a new one.

The display clock ends at the first verified table and coloured drawing.
The later audit cannot establish when every applicable result first became
readable. This product already contains phase 4 work. These diagnostics
supply neither the earlier chronological probe nor release qualification.

Keep outputs outside Git. Compare the simultaneous physical footprint
samples both with and without the identified system services. Polling can
miss short processes and exit peaks. A sampled excess establishes a miss.
The sum of observed lifetime maxima alone cannot establish the limit was met.
