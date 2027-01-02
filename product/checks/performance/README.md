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
takes no screen images. The ordinary reader `p56-controls` runs these
controls when the change selector reaches their declared inputs. Those
include the committed rack, result declarations, window configuration,
assembly sources and shared launch helpers. The normal dependency rules
also apply to their suppliers. A change confined to an unrelated window
journey does not select this reader.

The command checks every instrument test file, all eight memory scenarios,
the five synthetic image series and the history of the committed inputs.
Only after all succeed does it print a final JSON verdict. The pass count
covers the Node tests. The other controls must succeed for that count to
be reported. The rack solve and memory regression remains unregistered.
These checks run no product build, live measurement or calibration.

## Reading a diagnostic

The entry point is `perf.mjs`. Its `build DIRECTORY` command exports the
committed product into a new private directory outside the checkout.
It uses the ordinary window assembler, the native test hook and an isolated
Cargo target. Set `CARGO_BUILD_JOBS` to limit build parallelism.

A live run uses `MODE BUILD OUTPUT` with that build and a new output directory
outside the checkout. Each run starts a fresh private installation and
checks the committed rack, revision, uncached session and separate worker.
The recording in project history must match the fresh solve and all three
load cases. A case recorded as solved with warnings must list each warning
by name. The runner checks this after timing.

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
readable. The phase 4 project history work (DEL-06-01) is already present
at `d1e29163ee7dba385bca18512d7a4274694edca4`. A run here cannot meet
DEL-10-07 AC-006, which requires a pre-phase-4 build. The M3 MacBook
Air measurement remains outstanding. Offline controls supply no release
qualification.

Keep outputs outside Git. Compare the simultaneous physical footprint
samples both with and without the identified system services. Polling can
miss short processes and exit peaks. A sampled excess establishes a miss.
The sum of observed lifetime maxima alone cannot establish the limit was met.
