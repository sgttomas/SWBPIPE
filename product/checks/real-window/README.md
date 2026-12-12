# Real-window runner

The runner drives a real application window step by step on macOS. It
uses a hook the window carries only under a test-only build feature. A
scripted client calls tools the way a harness would, with no harness and
no provider. The runner's own check uses a small window built for the
purpose (`window/`) and a stub tool. The product's window gets the same
hook when the native side carries it into the product.

## Run it

```sh
node product/checks/real-window/check.mjs
node product/checks/real-window/run.mjs [--steps DIR] [--app PATH] [--results FILE] [--without-stub]
node product/checks/real-window/report.mjs --results FILE [--window product|purpose-built] [--clauses FILE]
```

`check.mjs` is the reader declared in `swbpipe-checks.json`. The change
check runs it on Apple silicon whenever its inputs change. It runs the
unit tests and builds the window with its hook. It then runs every step
file in the real window, followed by these controls:

- A step built to fail must fail the run, and only that step.
- A second step file in a folder of its own must run without any other
  change to the runner.
- A scripted call with no stub served must fail.
- A window built without the hook must fail every launch.

The last line is the result, for example
`{"passed":72,"failed":0,"skipped":0}`. The check needs Rust, Node 24 and
a graphical macOS session. The window's first build fetches its locked
crates. Set `REAL_WINDOW_TARGET` to reuse a Cargo target folder.

## Step files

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

- `click` names a button, and the driver clicks it in the window.
- `read` names a label. The driver reads the value labelled by it.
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

Each launch gets a new nonce and the checked head. The parent accepts
only a report carrying both. The launch must end as planned, and no
process of its private copy may remain. Each passing step is judged a
second time against a falsified expectation, and that judgement must
fail. Never change an expected value to make a step pass.

## Coverage report

`report.mjs` names every stable requirement of the product definition
that still lacks evidence. For each it gives the IN items of
`ScopeLedger.csv` not yet assigned and demonstrated. Results from the
window built for the purpose never count toward the product report.
