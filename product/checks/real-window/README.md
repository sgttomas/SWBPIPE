# Real-window runner

The runner drives a real application window step by step on macOS. It
uses a hook the window carries only under a test-only build feature. A
scripted client calls tools the way a harness would, with no harness and
no provider. The runner's own check uses a small window built for the
purpose (`window/`) and a stub tool. The native application carries
the same hook in its test build.

## Phase 2 cantilever

[The integrated path](../../../execution/_Decomposition/DECOMPOSITION.md#16-how-each-piece-of-work-will-be-known-done-and-the-thin-path)
uses one example with two unequal, oppositely signed transverse components.
The properties file supplies no geometry, restraint, case or force. Keep
the independent calculation separate from the model and the program.
DEL-10-03 can include it as metadata in the step document. Discovery
requires a nonempty step list in every file under a step folder. It does
not check the calculation. Compare the actual observations explicitly.

The current purpose-built counter and stub exercise the runner only.
DEL-01-04 supplies new driver actions and observations before product
steps use them. DEL-10-01 supplies the product hook and DEL-11-01 connects
the same scripted client to the actual session. Running without the stub
is a failure control. It does not connect the product endpoint.

1. Exercise the solve and then the native session headlessly as each
   becomes available. Check the model records, solve identity and signed
   components against the calculation. Repeat through the real tool
   endpoint and check undo. Identify every interim entry or stub.
2. Drive the product window with the runner and check its observations.
   A purpose-built window proves only what it actually exercises. Neither
   that window nor a headless run clears product coverage.
3. On the same integration commit, use the application directly without
   the hook. Enter the geometry, anchor, case and force with the keyboard
   and pointer. Check the selected case, visible table, units and drawn
   directions, then save, quit and reopen. Record the observed result
   and any missing step on the integration pull request.

## Run it

```sh
node product/checks/real-window/check.mjs
node product/checks/real-window/run.mjs [--steps DIR] [--app PATH] [--results FILE] [--without-stub]
python3 -B -m product.checks.real-window.product_window [--results FILE]
node product/checks/real-window/report.mjs --results FILE [--window product|purpose-built] [--coverage FILE]
```

`check.mjs` is the reader declared in `swbpipe-checks.json`. The change
check runs it on Apple silicon whenever its inputs change. It runs the
unit tests and builds the window with its hook. It then runs the steps
for that window, followed by these controls:

- A step built to fail must fail the run, and only that step.
- A second step file in a folder of its own must run without any other
  change to the runner.
- A scripted call with no stub served must fail.
- A window built without the hook must fail every launch.
- Substituting the purpose-built executable for the product must fail.

## Product steps

Give a product step file the top-level field `"window": "product"`.
The reader runs those files separately. The shell's
`steps/DEL-10-06/opening.json` runs first. With no product files the
runner exercises only its own window. Running the product command
directly without the shell and its steps fails.

The product command exports the checked commit, installs the locked
workspace and builds the shell into the staged application's bootstrap
folder. Cargo builds the application with its test hook in an empty
target directory. The runner checks the digest of the private copy,
the installed hook, the title and the native list. It never uses
`--app` or the tool stub for these steps. The independent result reader
compares the invocation, executable, launches and every reported reading
with the committed steps. It checks each scripted edit and each solve
again, including their authorship, revision, displayed progress and
the separate worker process. For each solve the driver also reads the
rendered panel text, CSS-generated captions, accessible labels and tooltips around the progress
list. Both checks require the job and outcome there and reject the
earlier numerical standing labels. The reader rejects repeated launch
process IDs.
Use a new file outside the checkout for
`--results` to keep the observations for the coverage report.

The `"supplied": "cantilever"` trial opens a fixed model and supplies
nine native result rows through the test hook. It checks that no worker
ran, then reads the job above the table and each selected component,
its sign convention and its value in stored and SI units. The independent
reader checks the revision, model state and case against the native
pages. It reads the span, section, modulus and two transverse forces
from the opening model and calculates the signed displacements and
reactions. Changing both the force and the model hash cannot preserve
credit for the original readings. For each unit choice compare the
drawn row, column keys, headings and rounding rule with the native page
and the calculation. Only the 18 value readings contribute to REQ-040.

For product steps, `judgedLaunch` requires the **page** to match
`minWidth` and `minHeight` from `product/app/tauri.conf.json` (1280 by
800). The hook adds 32 points for the macOS title bar on those launches.
The hidden start-up checks keep the product's opening size. No check
reads a visible window at the default 1440 by 920 frame.

After verifying the steps, `product_window.py` runs the same build once
at the configured minimum **frame** ([issue 944](https://github.com/sgttomas/SWBPIPE/issues/944)).
This launch keeps the product's minimum unchanged. It checks the native
frame in logical points and reports the measured page size. It opens
Panels → Model entry, scrolls the panel when needed and checks that
Set shear model fits, passes hit testing and takes focus. It then checks
Pressure case in Pressure and elasticity and Set angle unit in Project
units the same way. It checks that
clipping the button defeats the hit test and that changing the frame
height on a copy of the report fails the size check. It contributes no
coverage steps. It does not exercise a manual resize.

GitHub's screen is smaller than this window, so its right and lower parts
lie off the screen there. The driver looks for a target inside the
window and does not know where the screen ends. A pass there says that
the window shows the target, not that the screen does.

Before each product step, the driver waits for the native hook to log
the step identifier. The log marks the start of an attempt. Only checked
observations count toward coverage. For a field read back at its own
label or an instant scroll, the driver gives the page an event-loop turn
through a message channel. It locates the drawn value again and checks
that its centre is exposed. A scroll also requires the original element.
For clicks, tool calls, dependent readings and polling, the hook supplies
the driver's 25 ms waits on a background thread because WebKit can delay
timers while the window is covered. Every action still waits for the
window to clear its busy state within the same time limits.

A product file can give an opening `setup` array of model changes. The
window applies them as a single fixture before its first step. No setup
action earns coverage. A product step can make a `call` through the
scripted client and then `read` the window. Every product tool call
requires `call.via` set to `engine`. These launches use the compiled
`tool_window` example. It starts the application through `run_with_host`
and installs the scripted client on that window's native session.
Each request opens a contained Engine endpoint, passes the connection
to the Node client over standard input, and closes it before returning.
The window receives no connection details. Each product step sends one
tool call and the client follows reply pages when present. The separate
startup and history trials in `product.checks.result_window` also send
several calls in one turn. They check that a mixed request fails before
the first edit and that undo by request moves both edits together.
In the solve argument,
`@last` refers to the most recent completed solve in this launch.

For these steps a separate `toolCheck` stays in the parent. Its
`effect` is `change`, `history`, `read`, `solve` or `refused`. Its `fields`
map dotted paths, including array indices, to expected scalar values
in the reply or refusal. The runner checks the native request events,
the identity of the returned model and an independent window reading.
Reads and refusals must preserve the model and its revision. A failed
connection or an unrecognised refusal fails the step.

For an Engine solve include the same `solve` labels as for the person's
Solve button. The driver starts observing before the tool call. The
queued job and its revision must agree with the progress, worker outcome,
status and displayed job. The start receipt cannot reuse the preceding
job. When a tool reads `@last` beside a displayed `Shown value`, the job
printed above the table must also match, even if two solves have the
same model revision.

A product `click` can supply one file choice. A step with
`"choose": {"fixture": "inputs.json"}` opens a copy of that named file
from `product/app/tests/fixtures/`. Use `{"save": "Study 2.json"}` to
choose a fresh destination and `{"reopen": "Study 2.json"}` to select
that saved file later in the same scenario, including after restart.
For a `Save CSV` click use `{"csv": "Tip SI.csv"}` and read `CSV save`.
Only that click may choose a CSV file. A CSV cannot be opened as a model.
Use `{"cancel": true}` to close the file panel without choosing. Use
`{"keep": true}` to answer the question about lost work with Keep working.
Each name starts with a letter or digit and ends in `.json`, `.csv` or
`.swbpipe`.
Use ASCII letters, digits, spaces, hyphens and underscores in the stem.

The runner checks each choice path inside the scenario's private Downloads
folder before its launch. It requires the exact name on disk, including
capitalization, and rejects stale queue entries, unconsumed answers, links,
empty files and missing output. The independent reader checks the fixture
name and bytes, refuses the empty digest and compares each reopen with
the recorded save.

Opening a file can ask a question first. Give the step `asks` with the
exact question, or `null` when nothing may be asked. `keep` requires it.
Without `asks` the question is recorded and not compared. macOS draws the
real question outside the application, so these steps answer it through
the test hook and never press its buttons.

To act while a solve runs, give a plain `Solve` click `"starts": true`.
A later step in the same launch can wait for that solve with
`"ended": "<start step ID>"`. Its own result must then be complete,
available and current. A solve that is discarded has no such step.

`"quit": "menu"` presses the Quit item in the real application menu.
`"key"` delivers Command-Q to the window. `"dock"` and `"logout"` send the
application the quit event that the Dock and a log out send. The step gives
the question in `asks` and answers Keep working. `native_launch.mjs` tests
each route with nothing to lose and with Discard for an unsaved edit.
It also saves a long cantilever, starts a solve and discards it while its
worker is running. Each route and window close must name that loss alone,
exit cleanly, leave no worker and preserve the bytes of the saved project.

A plain CSV save requires the complete selection on the displayed page.
The driver reads the columns and cells before the click. After exit the
parent reads the file. The independent reader checks the file digest,
solve, model state, revision, headers and every cell against the display.
It checks the solve shown in the table and picker
against the last solve in this launch. To export a different preview,
select it and add `"csvFrom": "solve-reference"` to the save step,
using the ID of the earlier solve step in the same launch. The model
state comes from the start of that solve, even after a later edit.
For a longer selection start at row 1 and put `"csvPage": true` on
each consecutive `Next` click. Save immediately on the last page.
The driver reads the departing page before each turn and the last page
before saving. A walk covers 2 to 32 pages with eight rows per full
page. A new launch, edit, choice, filter, sort or other intervening step
cannot continue a walk. Start again after a change.

Give the save step both `csvView` and `csvRows`. The following view
expects a descending numeric sort and no row filters.

```json
{"text": "", "family": "reaction", "filters": {}, "units": "stored", "sort": ["value", "descending"]}
```

Use the exact search input and family value, the active filter labels
(`Entity filter`, `Case filter`, `Frame filter`, `Quantity filter`) and
their raw values, and `stored` or `si`. A sort names the displayed column
key (`si_unit` for the SI unit column) and `ascending` or `descending`.
Use `null` for publication order. The driver opens Source and identity
to read State and restores its previous position.

Supply `csvRows` as the complete ordered list of twelve-cell string rows
from an independent calculation or the original solve before the reader.
For another order of the same selection, use an object with `from` naming
the literal save step and `order` listing each zero-based reference row
index exactly once. Both saves must belong to the same solve and launch
and keep the same filters, search and units. The expected view and cells
stay in the parent. The reader compares every page with that view and
solve, checks consecutive ranges and compares the cells with both the
complete file and the independent rows. The reference must distinguish
the particular fault the scenario claims to detect.

The separate presentation check compares a filtered, sorted selection
across several pages. The scripted client prepares its page through the
Engine and its attempt to save is refused before the native file command.

The parent hashes selected files after the launch. A save and reopen
in one launch therefore attest the same final bytes. The visible reading
must show the effect of opening the file. Use a restart to compare its
bytes across launches.

A step that clicks Solve can supply a `solve` object. Its `job` and
`revision` name labelled values, `progress` names a list, and
`outcome` gives the label prefix followed by the job identifier. The
runner locates the unique visible outcome for that job. It reads the job
identifier, revision, progress, outcome and the step's labelled value
within the same article, even when earlier previews remain visible.
It compares these readings with the native events, the revision
before the click and the job status. It also changes each type of
evidence in a copy and requires the comparison to fail. The application
keeps its result data. The report records identifiers and status.

The last line is the result, for example
`{"passed":97,"failed":0,"skipped":0}`. The check needs Rust, Node 24 and
a graphical macOS session. The window's first build fetches its locked
crates. Set `REAL_WINDOW_TARGET` to reuse a Cargo target folder.

## Step files

An optional `inspections` object maps names to additional product steps.
The piece's registered window check runs these through `inspectProduct`
when its disposable build needs an extra observation or a controlled
second caller. Each inspection has a fresh launch and the usual checks
of identity, process, observed values and false outcomes. Its steps
cannot use a file picker, call a tool, restart or claim requirements or
scope items. The ordinary coverage report uses only `steps`.

Each piece of work writes its steps in its own folder, `steps/DEL-nn-nn/`.
The runner finds every `*.json` file there. No list names them. A file
holds a `steps` list:

```json
{
  "steps": [
    {"id": "adds-one", "requirements": ["REQ-001"], "items": ["SOW-001"],
     "click": "Add one", "read": "Count", "expect": "1"},
    {"restart": "kill"},
    {"id": "keeps-count", "requirements": [], "items": [], "read": "Count", "expect": "1"},
    {"id": "calls", "requirements": [], "items": [],
     "call": {"tool": "echo", "arguments": {"text": "inert"}}, "expect": {"content": []}}
  ]
}
```

- `click` names one drawn button, menu item or tab. The driver scrolls
  the control into view and checks that its centre is reachable.
- `"enter": {"label": "Member", "text": "C-17"}` replaces the text in
  the named field. `"select": {"label": "Direction", "text": "West"}`
  chooses one option by its displayed name. Each dispatches input and
  change events and leaves the field. These are webview actions. The
  keyboard and pointer trial without the hook is separate.
- A window step makes at most one action. `read` names a label. The
  driver waits for the page to clear `aria-busy="true"` and reads the
  labelled value in place. A text, number or search input, text area
  or single choice can supply a reading. A button, radio or checkbox
  cannot. A referenced label must be drawn. The driver excludes nested
  controls when reading a wrapping label. Ambiguity, an off-screen or
  covered centre and an output with no drawn box fail.
- To reach a value further down a form, give the step
  `"scroll": "Last value", "read": "Last value"`. Scrolling is the only
  action in that step. The driver locates the labelled value again after
  scrolling and settling. It must be the same element with its centre
  exposed. A plain reading still checks the value in place.
- `"read": {"list": "controls"}` compares the drawn buttons, menu items
  and tabs in document order with an array such as
  `"expect": [["button","Add one"],["tab","Details"]]`. Use `regions`
  for regions, dialogs, tab panels and complementary areas, including
  nested ones. Use `unclassified` for other children of the body and main
  elements. The latter looks through unlabelled layout divs so a mount
  node cannot collapse several panels into one name.
  The driver reads roles, HTML elements and names from the page,
  independently of panel registration. It keeps duplicate entries.
  These lists describe the rendered layout, including scrollable content
  and disabled controls. A click separately checks reachability.
- In the product window, `{"list": "model records"}` reads the displayed
  browser entries as sorted kind and ID pairs, preserving duplicates.
  `{"list": "model selection"}` reads the selected layout row, browser
  record, drawing label and case links in that order. Each must have an
  exposed centre. An absent or extra selection changes the list. The
  shell's live navigation trial also compares submitted keys and pixels
  against an unmarked frame at the same camera.
- In the Model browser, `{"list": "inspector editor"}` reads the open
  editor's inputs followed by its buttons, each by element and label.
  An input must have focus. The driver checks each control at nine points
  before any action can scroll it into view.
- In a product step, `{"list": "results messages"}` reads all displayed
  lines in the body of the Results panel, skipping blank lines. This
  catches a stale notice or an error after opening a project without solves.
- In a product step, `"read": {"list": "result row"}` expects two nonempty
  strings in order, the component and sign convention of the first body
  row in **Solved results**. The whole row must fit below the sticky
  header and above the scrollbar. The driver checks each line in both
  cells against the panel and window edges and tests for covers. It may
  scroll the grid horizontally to read each cell, then restores its position.
- In a product step, `{"list": "layout rows"}` reads the first eight
  cells of every displayed layout row in order, from the element ID to
  the signed offsets in metres. `{"list": "drawing nodes"}` reads the
  revision and node positions in model coordinates from the last frame
  submitted by the renderer. The disposable export observes the model
  instances at the frame callback. The render count comes from the main
  pass before the orientation gizmo is drawn. The drawing lists exclude
  singular transforms, including hidden instances and pipes with zero
  radius. The observer also excludes instances with an invisible material,
  no colour output, zero opacity or an empty draw range.
  The node list adds the drawing origin back to the translations
  and orders the nodes by ID. The displaced overlay
  contributes no nodes. The offset trial reads both lists before the
  next action.
- For a short, straight run with distinct nodes, `{"list": "drawing spans"}`
  reads the pipe IDs and the two node IDs at the ends of each submitted
  cylinder. It matches each end to a single drawn node within one micrometre
  to allow for Float32 transforms. The canvas must fill its work area
  after the row editor closes. The first eight cells of each entered row
  must fit inside the scroll area, clear of the scrollbars and sticky
  heading. The runner checks nine points in each cell and each work area.
  It samples where other elements overlap the work areas, including covers
  that let clicks through, and projects both ends of every pipe through
  the submitted camera. The view's selectable labels can coincide with
  an end. The revision caption must leave the ends exposed.
  The shell trial checks global node coordinates separately. These samples
  can miss a cover between points or a pipe too thin to see.
- The product runner reads four more lists from that same submitted frame.
  `drawing symbols` identifies each pipe and each fitting or support symbol.
  `drawing shape` compares each displaced node with its original position.
  `drawing reactions` reads the direction of each shaft and each head,
  keeping both heads of a moment. The two direction lists use signs in
  model X, Y, Z order. `drawing peak` lists the places painted with the
  active theme’s top scale colour. The separate drawing checks compare
  magnitudes, source rows and images. These lists alone cannot establish
  that a person can distinguish two symbols or see an arrowhead.
- `expect` is the text the step expects to see. `{"process": "launched"}`
  expects the identity of the launch's own process.
- `requirements` and `items` name what the step demonstrates. An item
  may be `{"item": "SOW-nnn", "part": "<clause>"}`, one clause of an item
  that spans steps.
- `{"restart": "quit"}` ends the launch in an orderly way.
  `{"restart": "kill"}` makes the runner kill it with SIGKILL once its
  report is written. Either way a new process continues the scenario in
  the same throwaway home, and each launch must read the window before it
  ends.
- `call` makes one tool call through the scripted client.

Each launch gets a new nonce and the checked head. The parent retains
the expectations and sends only actions and readings. It accepts
only a report carrying both. The launch must end as planned, and no
process of its private copy may remain. Each passing step is judged a
second time against a falsified expectation, and that judgement must
fail. Never change an expected value to make a step pass.

## Coverage report

`report.mjs` names every stable requirement of the product definition
that still lacks evidence. For each it gives the IN items of
`ScopeLedger.csv` not yet assigned and demonstrated. The registers are
read by `registers.py`, the one reader allowed to read them.

A step only names what it demonstrates. What would show an item is
declared separately, in `coverage.json`. That file is reviewed with the
behaviour it covers and is never written by a step file:

```json
{
  "items": {
    "SOW-069": {"observe": ["<label shown in the window>"]},
    "SOW-106": {"parts": {"<clause>": ["<label>"], "<another clause>": ["<label>"]}}
  }
}
```

An item earns credit for a requirement only when all of these hold:

- A passing step from a registered piece names both the item and the
  requirement.
- Every declared label is observed in that window, matches, and fails
  when falsified.
- For an item with parts, every part is shown by a step that names that
  part.

An item with no declaration, or with a declaration in any other form,
earns nothing. Such items are listed under `coverageProblems`, as is a
declaration of an item that no requirement links. The report rejects
results from another revision. Results from the window built for the
purpose never count toward the product report. The declarations start
empty.

Whether a declared label is the outcome that matters for its item is a
judgement. It is made in the review of the piece that adds the step and
its declaration, and again by the independent check of the final
product.

## Helpers kept for the performance runner

`launch-env.mjs`, `launch-outcome.mjs` and `marks-check.mjs` keep every
function the earlier performance runner uses, unchanged from the earlier
version. The performance runner still sits in its old folder, and its
imports of these three files no longer resolve there. When the
performance runner moves, its imports point here.
