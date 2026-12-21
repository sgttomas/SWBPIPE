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
copy with the test hook enabled. The 3D view and layout table have separate
mounts and currently show placeholders until their implementations arrive.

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
native change. Use `session.send` for a capability offered to the window.
Pass the original argument text so integer precision survives the call.

When a command takes no arguments, a panel can share its action and
feedback with the Commands menu. Supply a `directCommands` map from the
capability name to an async function of the session. Run the action
through `session.send` and return short inline feedback for the toolbar.
The menu still offers only the native window capabilities. Argument
forms and Solve keep their own handling. Two panels cannot claim the
same command. Running a command leaves the open panel in place.

## Exercise the shell

From an installed product workspace run `node node_modules/typescript/bin/tsc
--build window/shell`, then `npm test --workspace @swbpipe/shell`. From the
project root, the following checks build disposable copies for the desktop
trials and inspect the carried files' history.

```sh
python3 -B -m product.checks.real-window.product_window
python3 -B -m unittest product.checks.shell_extensions product.checks.shell_history
```

The command trial compares calls received on the native side with the list
shown in the window. It sends empty arguments to exercise refusals and
checks a valid node edit with a reduced list. The panel trials add and
remove independent registrations in clean and incremental builds. The
surface trials check distinct selection keys, menu actions and named CSS
properties before the real surfaces are connected.
