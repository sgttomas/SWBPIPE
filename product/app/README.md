# Native session

The desktop and the assistant work on one open model. The native session
owns that model, an independently revised working document, change history, the solve jobs
and the decision to close. The bootstrap page is deliberately small. The
layout, result tables, project file and provider connection have their
own callers.

## Call the session

The application starts with `run_with_host(bindings, host)`. Its callback
receives the same session as the window and a `MemoryGrant`. The host
reserves memory through the grant on the pool that solves use. A
reservation is refused at once when memory is short, and ends when it is
dropped. Only this start gives out a grant. A host binding must correspond
to a declared service and have the declared handler. The default `run()`
starts without an assistant host.

The window imports `connect` and `observeSession` from the app package.
Subscribe before reading the opening view. Give `connect` the invoke
function and give `observeSession` the listener function. Keep the
returned unsubscribe function for teardown. The main webview has
permission to listen and detach. It cannot emit a session event. Report
webviews cannot invoke application commands.

Each command takes a JSON string. The client encodes its original text
as UTF-8. Preserve numeric tokens from the entry control through this
call. Parsing and reprinting a number in JavaScript can lose the
distinction between a fractional token and an integer.

A window can read its opening view with

```ts
const view = await client.commands.read_model(
  '{"id":"read-1","request":"inspection","arguments":{}}'
);
```

Use the model revision in the returned view for the next edit or solve.
For instance, when the model is at revision 2, the input for a sparse
solve is

```json
{"id":"solve-1","request":"inspection","expected":{"model":2},"arguments":{"mode":"sparse_interactive"}}
```

A call carries the request identity and the arguments of one capability.
The session supplies the actor and the source model. A mixed batch
supplies the current revision of each affected document. Validation
and application of the whole batch happen under the same lock. Read
the new view after a revision refusal before deciding what to retry.

The assistant host calls `begin(session, request)` and uses the returned
handle to discover tools and call them. The request in each call must
match. The window can stop the active request with the full key from
the start event, including its sequence. A delayed stop cannot end a
later request with reused names. Completed edits remain in the model.
For an ordinary finish, give the handle's `end` method the reason.

A host that needs to retire a request's endpoint can await
`handle.ended()`. The signal stays bound to that request through edits,
even if the next request reuses its name. Stop, an ordinary finish,
model replacement and application disconnect resolve it. Cancelling
the file chooser leaves the current request active. The signal carries
no model data. The window still receives the normal events and reasons.

## Undo a change or a request

Keep the `step` number returned by an edit or batch. Both callers can
inspect the original author, request, affected documents and applied
state with `read_history`. Read the latest revision of each document
that the move will affect. Supply both revisions for a mixed request.
For example, to undo all remaining edits of the assistant request that
included step 4, call `undo_request` with an input like this.

```json
{"id":"undo-1","request":"review","expected":{"model":5,"pack":2},"arguments":{"step":4}}
```

Use the same argument shape with `undo_change` and `redo_change` for one
step. A plain `undo` or `redo` takes empty arguments. The latest undo can
restore a group in one redo. If a later edit needs a value the move
would remove, the session names the conflict and keeps both documents
and their history intact.

A successful move sends a `history` event and the updated views. Each
affected revision advances once. Restoring the contents of a solved
model leaves the earlier result stale. Moving only the pack leaves the
model revision unchanged.

The host can resume a private in-memory `Checkpoint` with a fresh job
registry and bindings. It retains acknowledged edits, undo and redo
groups, revisions, recorded solves and unsaved-work markers. The checkpoint
copies unsaved pages and opens the saved file independently. If the copy
or its memory reservation fails, `Session::resume` reports the refusal.
This also happens if the saved file has already moved when the checkpoint
is taken. The original session can still read its history and save to a
new file. Moving or replacing the file after the checkpoint leaves that
checkpoint attached to the original file. A resumed session has no
active request, pending close prompt or live solve. This interface
does not write a project file or provide recovery after process loss.

## Save a project and read an earlier solve

The person chooses a file with `save_project` or `open_project`. Each command
takes empty arguments and the expected model revision. Saving the project
includes all project records and leaves unsaved pack edits alone.
`save_model` writes only the model and refuses the open project's file,
including another name for the same file. Unsaved project records still need
a project save. A save during a solve does not wait for it.

Opening another project or model asks first when it would lose unsaved
model changes, project history changes, imports, export records, recorded
solves or a running solve. The question names the loss. `close_guard::Loss` owns
its words. Keeping the open work leaves a running solve to finish. The
open rule pack stays in either case. A change to the project records, a
model edit or a solve starting or finishing during the choice stops the
replacement. Every refused open leaves the open work unchanged.

The window shows the file name, a cancelled choice and an unconfirmed
folder sync for all four file commands. After opening a project it says
how many solves the file lists and warns if the last records are missing.
**Project**, **History** and the **Results** notice use the history read,
which checks that count before displaying it. Open **History** to inspect
a solve in its original model state. The app keeps no backup of a file it replaces
until DEL-06-02 adds one. An open rule pack is not part of a project.

Each completed solve enters the project with its original model before
the session announces the outcome. This includes a completed worker
that reports incomplete mechanics. A refused recording publishes no
result. Discarding the live preview preserves the project record.

Both callers can use `read_project_history` with empty arguments to see
states, saves and solves. For `read_project_page`, take `solve`, `state` and
`revision` from a recorded solve and supply a `query` as for
`read_result_page`. Use the current model revision in `expected.model`
for both calls. The historical page carries the recorded identity,
the names from the solved model, `current: false` and the open session's
model revision in `project_revision`. Omit `query.units` for the raw page.
Set it to `stored` or `si` for IF-04 table rows with native rounding, sign
and sources. This form also gives `places` by entity ID for the page’s
nodes and supports. Each place gives the solved node ID, raw coordinates
in `metres` and IF-04’s six-significant-digit strings in `shown_metres`.
Both arrays give X, Y and Z in order, with null for an absent coordinate.
It creates no export selection. Opening a file advances that
revision even when the model is unchanged.

History calls `read_project_warnings` when a person inspects one solve,
including a solve with no result rows. Both callers supply `solve`, `state`
and the solved `revision` from history, with the open model revision in
`expected.model`. The reply gives `identity`, `current: false`,
`project_revision` and `warnings_of_no_case`. These are distinct recorded
warning codes that name no case, combination or result of either
in the solved model. An empty list says only that no such warnings
were recorded. Case outcomes stay in `read_project_history`. A failed
warning read can be retried independently of result pages.

## Follow a change or solve

The event stream carries the request start and ending reason, changes
with their author and request, the resulting views, solve progress and
the outcome. Delivery preserves order while allowing a callback to read
the session. Selection details require the revision from the view. The
native geometry uses metres, including coordinates entered in other
units. Missing coordinates stay missing. The `points` array identifies
nodes. The separate `ends` array holds end coordinates so an equipment
end never becomes a selectable node. Each connection gives the record
identity and kind, with every entered node reference under its field
name in the model definition. A bend can refer to a centre and tangent
even while its other connections are still being entered.

Keep the job identifier and revision from a solve. Read progress by job
identifier. To read a result, provide both identifiers. A retained result
still names its original state after an edit. Inspect a record from that
state with the solved-record command. The current flag describes the
relationship to the open model. A completed worker can also return a
diagnosis of incomplete mechanics. Check the mechanics status before
using numerical values.

The live session can retain four completed previews. Once the outcome has
arrived and a preview is no longer needed, either caller can send
`discard_solve_preview` with its solve identifier and original revision.
The session broadcasts `preview_discarded` and drops its reference to
that result and the source snapshot. A native reader already using the
bytes keeps its memory reservation until it finishes. This leaves the
model, the job status and the other previews intact. The command has no
file access.

The capped child consumes the solver's typed rows. The application takes
ownership of its binary frame and keeps the memory reservation until the
last reader finishes. The context symbol carries the project identifier,
status and diagnostic text. The application binds the frame to the job
and to the model state recorded before the worker started. A solve uses the supported straight static
projection. A separate projection supplies mass data for weight planning.
Opening or editing a draft does not establish that it can be solved.

Both clients can call `read_result_page` and `read_result_array`. Each
call takes the solve id and the revision it solved. The page query takes
a zero-based offset and a limit from 1 to 1,000. A filter, a sort and a
publication ordinal to locate are optional. An array takes a basis
(`ref_type` and `ref_id`) and a single kind. Each response includes
`identity` with the solve id, state id and revision, and a separate
`current` flag. The flag can change while the rows and their identity
stay fixed.

Result pages, arrays and prepared table pages include a `names` map
keyed by the original record ids on that page or array. Each entry
gives the record kind, its entered name (`null` when unnamed) and its
number if entered. A solver component also identifies its editable `member`
when the two ids differ. The names come from the model identified by the
solve, even if a record has since been renamed or removed.
`read_record` and `read_solved_record` include names for the record
and the records it references. A load also identifies every case that
uses it. Full model views already include the records and case membership
in `document`. The names do not alter the stored result or CSV cells.

The close guard records outstanding work by kind and version. A save
acknowledgement clears only the matching version. A running solve counts
as well. Closing the window or quitting asks one question that names what
would be lost. With nothing to lose the application closes.

macOS asks an application before it ends it for the Quit menu item, its
key, the Dock, a log out, a restart or a shut down. The window library
does not answer, and macOS takes that for consent. `quit_request` answers
for every one of these. Startup fails if a later library answers first,
because the question about unsaved work would then be bypassed.

- Keep working leaves everything as it was, a running solve included.
- A second request while the question is open cannot add work to the
  answer. If Quit arrives during a window close, Keep working cancels
  both. Discard asks about quitting if there is still work to lose.
- If the work changes while the question is open, Discard asks again with
  the present loss.
- A quit during a save, or while a finished solve is being recorded, waits
  for that write and then asks about what is still unsaved.
- If the session cannot say what would be lost, the application asks and
  does not close by itself.
- A quit while the question about opening a file is on the screen asks its
  own question. Each answer stands alone.
- While a file panel is open macOS passes no quit on and nothing closes.
  After the panel closes a quit asks as usual.

Apple's archived guide says that a log out, restart or shut down waits 45
seconds for an application and is then cancelled, which leaves the work
open. That limit has not been tried here. A forced quit, a kill or a loss
of power gives no chance to ask.

## Add and check a capability

The view takes a `NativeModelView` for the open revision. To inspect a
previous solve, `read_solved_view` returns that solve's original snapshot,
identity and currency. Its `quantities` list gives the kinds present, their
row counts, declared units and interpretation by basis. A null basis denotes
a model input. Request that array with `{"model":true}` in the basis field.
`read_view_array` reads the requested basis and kind
from the same binary frame as the table. The source row and ordinal stay
intact. The native reader supplies the SI value and both table labels.
Missing values have no label. Neither read changes the table selected for
export. The declared combination rule describes the kind. It does not
establish that a particular combination has simultaneous signed components.

Model operations come from the [editor declarations](../crates/operations/declarations/).
The application build watches that folder and the
[result kinds](../crates/results/kinds/). It packages the original JSON
texts by file name in separate assets in its own Cargo output directory.
The executable embeds both assets for the editor and reader. The installation
check compares every packaged text with its source and checks the
compiler's input list on clean and incremental builds.

Other services each have a file under [services](services/). Declare
their permitted layers, handler and argument types there. File acts
and provider or key setup belong to the person. Generate the client
fragments into an empty directory with `product.checks.native_client`
and install the changed fragments under [generated/client](generated/client/).
The installed tests compare the generated bytes, both dispatch surfaces
and the compiled client across additions and removals.

For a compiled session service, pair `services/<name>.json` with
`src/services/<name>.rs`. Use a Rust module name as the common stem.
See the [condition preview](src/services/preview_conditions.rs). Cargo
watches the directory, `automod` loads its modules and `inventory` collects
their registrations. The catalogue checks each binding against its
declaration at startup. An extra, missing or conflicting binding fails
before either client can make a call.

Use `session_read` with `Implementation::Read` for both callers or
`choose_save` with `Implementation::ChooseSave` for the window alone.
Declare top-level integers in the service JSON. For nested integers
use the registration’s paths relative to a declared container argument.
Both are checked before conversion to engineering values. The supplied
result lookup checks the job, revision and model state against this
session. For a projection of the solved model, pass the same identity
and a function to `Context::source`. It borrows the matching original
model together with the held result. The function runs under the
session lock and must finish before making another command.
A service can keep typed state in the open session. Reopening starts with fresh service state.
Prepare a save using validated arguments and a pinned snapshot. The
session lock is released before the returned function asks the person
for a destination. Only the native window supplies the chooser.

For a personal file inspection such as [Open library](src/services/open_library.rs),
pair `choose_open` with `Implementation::ChooseOpen`. The window supplies
empty arguments and the current model revision. The native picker passes
the chosen path to the reader, which uses the command's capped memory grant.
The session checks the revision and close state before and after the read.
Cancellation returns `null`. Inspection leaves the model and history intact.

### Using a library in the open project

All three commands require `expected.model`. The person calls
`open_library_for_use` with empty arguments. Each successful choice returns
the inspection plus a new opaque `instance`, even for identical bytes. A
choice with no readable records reports the named issues and a null
instance. Cancellation returns `null`. None of these choices replaces an
earlier open. The separate `open_library` inspection grants no access.

The person and the assistant can call `read_open_library` with one `query`
object. Use `{}` to start listing open instances. Each summary gives
`instance`, `content_sha256`, the counts `records` and `unreadable`, and
`next`. Use `{"after": next}` to continue. An empty list returns `null`.

For contents, start with `{"instance": id, "offset": 0}`. To read one
record, also supply either its exact `record` name or its zero-based
`ordinal` among readable records in that snapshot. Join the returned
`text` fragments before parsing the JSON. Keep the same selector and use
each `next` byte offset as `offset`. In both lists and contents, a null
`next` ends the reading. Each page checks the open instance again.

The person calls `release_library` with `{"instance": id}` to release one
snapshot. Opening another model or project releases them all. Stopping
an assistant request ends its access while the person's libraries stay open.

### Document choices

A document service uses `Implementation::Document`. Pair
`replace_document` with `DocumentFile::Replace`. Pair `persist_document`
with `DocumentFile::Persist` for a model or `DocumentFile::SaveProject`
for a project. Both declarations take empty arguments and serve
only the window. Supply the dialog
settings and a function that reads a snapshot or writes one. The
session supplies the chosen path, checks the requested revision and
returns the revision with the receipt. The window never supplies a
file path. A document choice and a table export cannot overlap.

When opening a replacement, the session asks about unsaved model
and project work and running solves before choosing a source. It waits for a valid
replacement before ending the active request, retiring old jobs and clearing
history and service state. The working pack keeps its own revision
and unsaved edits. A model save writes a snapshot outside the session
lock. A later edit stays unsaved even when the earlier write succeeds.
A project save takes a model snapshot and serializes the write with
recording completed solves. The session and close guard stay available
during the write. A later edit or solve remains unsaved. Project reads
wait off the window thread and check the project, revision and active
request again before returning.

From the repository root, with the workspace toolchain installed, run

```sh
cargo fetch --locked --manifest-path product/Cargo.toml
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-app
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-app --all-features --all-targets
python3 -B -m unittest product.checks.native_history product.checks.native_examples
python3 -B -m unittest product.checks.result_window
```

The default executable excludes the window driver. The app's startup
test drives the person's commands in isolated WebKit windows. It checks
that a tool call fails when the desktop has no assistant host.

The result-window check builds the assistant tools' `tool_window`
example with the same test feature. Its scripted client sends calls
through the Engine endpoint on the window's own session. It checks
edits, file refusals, grouped undo, a solve and reads of the prior
result after another edit. No provider or provider key is needed.

To see which changes have a successful solve immediately
before the edit, run the result-currency test with `-- --nocapture`.
It reports missing solver mappings and incomplete mechanics separately.

## Observe files and connections on macOS

Use a clean checkout and run the observers one at a time with Xcode
Instruments available. Each builds a disposable copy of the checked
commit. The commands run the desktop as an ordinary user.

```sh
python3 -B -m product.checks.native_files
python3 -B -m product.checks.native_network
```

File Activity has one recording lock. The file check observes the
native clients, then repeats the service calls with the observer
attached before each child becomes the worker. The operating system's
writable open calls must agree with its path records. The outside-open
control creates an empty file in a separate test directory.

Both checks give the recorder a private temporary folder. On macOS,
Instruments can still write a raw recording in the user's temporary
folder. The check identifies a new recording when its own recorder
opens it, waits for the file to close and removes only that same file.
On interruption, allow Instruments to finish saving. A forced kill
cannot run cleanup. If the check cannot establish ownership or the
file is still open, it reports the path and leaves the file in place.

The network check assembles the product window for all four disposable
builds. It requires the window to display revision 1 on opening and
revision 4 after the edit, solve and subsequent change. The unmodified build
must make no outside connection. The two native controls open a TCP
connection to example.com on port 443 before receiving model data.
The web control permits that origin only in the disposable configuration
and sends a HEAD request with credentials and referrer omitted. The
check attributes the system's socket samples and resolver requests
to the test processes, including WebKit. It requires access to
process-filtered packet metadata for the continuous check. Two short
loopback connections test the observer at the start and end. The
`--samples` option diagnoses process attribution and name lookups
without establishing continuous coverage.
