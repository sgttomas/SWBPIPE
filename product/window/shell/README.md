# Desktop window

The native session owns the model. The window subscribes to its events,
requests the opening projections and replaces them as newer revisions
arrive. The geometry and the working pack have independent revisions.
A command form keeps the revisions it opened on. The native session can
therefore refuse a stale edit even if the display has already moved on.

## Build a development window

On macOS with the repository's Rust and Node toolchains, run the following
from the project root. The command assembles the committed shell in a
fresh directory, builds the desktop executable with the default features
and prints its path. The checkout's bootstrap stays unchanged. A direct
Cargo build in the checkout embeds the bootstrap alone.

```sh
set -euo pipefail
stage=$(mktemp -d)
git archive HEAD product fixtures schemas validation/references validation/evidence docs/THIRD_PARTY_NOTICES.md | tar -x -C "$stage"
(
  cd "$stage/product"
  npm ci --ignore-scripts --no-audit --no-fund
  node node_modules/typescript/bin/tsc --build window/shell
  node window/shell/scripts/window.mjs app/bootstrap
  cargo build --locked -p swbpipe-app --config profile.dev.debug=false
)
printf '%s\n' "$stage/product/target/debug/swbpipe-app"
```

This is a development executable. The real-window check builds its own
copy with the test hook enabled. The 3D view and the layout table follow
the same native model revision. Each keeps its own selection.

Right-click a layout row, or focus the row and press **Shift+F10**.
You can select the element or inspect its details. On a straight pipe,
**Change offset** opens the existing offset editor. Check which nodes
would move before applying the change. Opening the menu and cancelling
the editor leave the model alone.

## Try the cantilever

1. Open **Panels**, then **Model file**. Open a copy of
   `product/app/tests/fixtures/cantilever-properties.json`. It contains
   only the project choices, material and section. Check for +Z up,
   exact pressure v3, Euler–Bernoulli, a 200 GPa modulus, a 200 mm
   outside diameter, a 10 mm wall and zero corrosion allowance.
   Close the panel.
2. In the layout table choose **Add row**. Start node `a` at (0, 0, 0) m
   and use an offset of (2000, 0, 0) mm to node `b`. Choose **Straight
   pipe**, enter `0 1 0` for local Y and name the element `span`.
   Keep the offered end number 10. Select `material` and `section`,
   then **Enter row**.
3. Choose **Add support**. At node `a` place an **Anchor** named `fixed`
   with restraints `UX UY UZ RX RY RZ`. Choose **Place support**.
4. In **Cases and loads** define `tip-load` with category
   `Invented static check`, **Start empty** and **No pressure regions**.
   Choose **Point load**. Add force `pull` to that case at `b` in the
   model axes. Enter `+1` kN on Y and `-400` N on Z. Leave X blank
   and choose **Add point load**.
5. Close the panel and choose **Solve**. In **Solve activity**, choose
   **View results** for that job. Check the global components for
   `tip-load`. The tip movements are about
   +0.493647 mm on Y and −0.197459 mm on Z. The anchor acts on the
   pipe with −1000 N on Y, +400 N on Z, −800 N·m about Y and −2000 N·m
   about Z. Close the panel and choose **Show results on model** to
   inspect the directions and signs.
6. Choose **Return to model**, then **Save model as…** in **Model file**.
   Use a new file. Quit, reopen that file and solve again to compare
   the same case and components.

The hand calculation and the full sequence of window observations are in
`product/checks/real-window/steps/DEL-10-03/cantilever.json`.

## Try a rule pack

1. Solve the cantilever above. In **Panels** choose **Stress and ratio
   table**. It says that no rule pack is open and shows no ratio.
2. In **Commands** choose **Write rule pack** and enter the arguments of
   the step `write-pack` in
   `product/checks/real-window/steps/DEL-08-01/stress-ratio.json`. Its rules
   and limits are invented.
3. Read the table. The worst row comes first. A row whose value was converted
   to the unit of its limit says so. Choose a row for its inputs.
4. **Save CSV** writes every row of the chosen kind, in the same words.
   Change a limit with **Set rule limit**, and undo it, to see the table follow.
5. Expand **Working pack** to inspect the draft. Changes the assistant made
   are marked **Pending**. Confirm the text or a changed limit individually.
   Undoing a confirmation restores its mark.

## Add a panel

Create a directory under `src/features` with a `panel.json` and the component
it names. The directory and entry stem can use letters, digits, underscores
and hyphens. Use a unique id, a visible title and a short example of use.

```json
{
  "id": "inspection",
  "title": "Inspection",
  "example": "Open Inspection to read the current model revision.",
  "entry": "Inspect.tsx"
}
```

In `Inspect.tsx`, export the registration with a component that reads
the supplied snapshot.

```tsx
import registration from "./panel.json" with { type: "json" };
import type { Panel } from "../../panels.js";

export default {
  ...registration,
  content: ({ snapshot }) => <p>Revision {snapshot.view?.revision}</p>,
} satisfies Panel;
```

For styles specific to the panel, add `panel.css` beside its registration.
Scope the selectors to the panel and use the shared design tokens.
The bundle discovers entries and their styles on every build. The Panels menu offers each
registration. A panel may also supply `reveal(before, after)` to open on a
native change. An update to a running job leaves another open panel
in place. If the person changes a field, even the start of a new job
leaves that panel open for the current model revision. The status bar
names the panel that received the update. The person can still switch
or close panels at any time.

Use `session.send` for a capability offered to the window.
Pass the original argument text so integer precision survives the call.

A panel can share feedback with the Commands menu for a native command
that takes no arguments. In `directCommands`, map the capability name to
a function that receives the session's snapshot reader. It can check
whether the panel is busy and return `complete(reply)` and `fail(reason)`.
The shell sends the selected command once and passes the actual reply to
`complete`. Return a short message and optional detail for the toolbar.
Use `update` for notes and warnings that depend on the latest revision.
An optional abort signal retires the notice when another action replaces it.
The shell reports a refusal and calls `fail` to clear the panel's pending
state. Only native window capabilities appear. Argument forms and Solve
keep their own handling. Two panels cannot claim the same command.

To open a panel from a completed preview, supply `solveAction(session)`.
Return a button label when the session offers the required command and
`undefined` otherwise. The panel receives the job ID as `initialSolve`.
Use that ID to distinguish two solves of the same revision. An ordinary
menu opening starts with the newest available preview. A later completion
adds a choice to the list while the displayed table keeps its job, search,
units and selected row.

Solve activity, the results table and the drawing share each preview's
`previewName`. The window numbers available previews in completion order.
Discarding a preview leaves the others' numbers unchanged. A new window
session starts at Solve 1. Commands and exports keep the native job ID.

## Exercise the shell

From an installed product workspace run `node node_modules/typescript/bin/tsc
--build window/shell`, then `npm test --workspace @swbpipe/shell`. From the
project root, the following checks build disposable copies for the desktop
trials and match each form action to its undo and redo in the window steps.

```sh
python3 -B -m product.checks.real-window.product_window
python3 -B -m unittest product.checks.shell_extensions product.window.shell.test.entry_actions
```

The command trial compares calls received on the native side with the list
shown in the window. It sends empty arguments to exercise refusals and
checks a valid node edit with a reduced list. The panel trials add and
remove independent registrations in clean and incremental builds. The
surface trials first supply two test components, then use the installed
table and 3D view with distinct selection keys. They check the returned
keys, actions supplied by the shell and rendered colours when the named
CSS properties change. The row-entry trial checks both ends of every
drawn span after each of the first three rows.
