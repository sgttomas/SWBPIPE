# Native assistant tools

The native host starts one `LiveHost` with the desktop session and a request.
The session supplies the assistant layer of the installed capability list.
The generated catalogue projects this list and the model schema into the
Engine's `swbpipe` namespace. File choices remain window commands. The
window and tools share a revision, history, solve registry and held results.

The host builds its offer from the live session. The tracked catalogue
is a reproducible example of that offer. The operation check compares
its ordered names and descriptions with the operations and the services
that permit the assistant. It also scans the schemas for duplicate
declarations. The generator separately rebuilds the complete catalogue
in a clean directory and compares every byte.

An ordinary call supplies `id`, `request`, the expected revision and
`arguments`. The dispatcher checks the active request, then passes the
original JSON to the native parser. An edit records the assistant as its
author. Stop and model replacement revoke the native request. The host
awaits that request's end on the existing runtime and closes its Engine
listener, including discovery, without subscribing to model updates.
Reusing the request name starts a new sequence with its own endpoint.

The contained MCP endpoint allows one call at a time and up to 1,024 calls
per request, with 64 KiB argument and response limits and a 128 KiB
catalogue limit. A large answer starts with `swbpipe_page`. Collect its
`text` fragments by sending only `{"next":"…"}` to the same tool until
`next` is null. Parse the joined text once. Starting another ordinary
call discards an unfinished answer. Continuing a reply never repeats
the underlying action. A live preview reply checks that the session still
holds that solve and revision on every continuation. Discarding the preview
invalidates its cursor. Recorded readings from `read_project_page` and
`read_project_warnings` remain readable after preview disposal.
Ending the request or opening another
project revokes both kinds of cursor.
Record reads, result pages, arrays and prepared tables include
`names` keyed by the original record IDs. Each entry gives the kind,
the name (null if unnamed) and the number when present. A solved
reading uses the names at its own revision, even after a rename.
Use `read_solved_record` with that solve and revision for the full record.

## Checks

Run these commands from the repository root with the product toolchain.

```sh
python3 -B -m product.checks.engine_revision
python3 -B -m product.checks.tool_bridge
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-assistant-tools --tests
python3 -B -m unittest product.checks.result_window
```

The scripted host uses the shared client from the real-window checks over
the Engine's loopback endpoint. The compiler runs separately. The host gets
a temporary home and temporary directory, and only Node on its search path.
One run builds and solves a cantilever and checks the signed readings.
Another compares the bytes of the person's saved model and the filtered,
sorted CSV against prepared content. The editor checks compare both
interfaces with the native application and undo each operation. In a
separate history test, the client makes changes in two requests with a
person's edit between changes in the first. It undoes and redoes its
last change, then undoes the second request in one call. Both readers
must show the earlier records, authors and pending marks intact.

Only the isolated trials can supply the personal file choices. The
headless example uses the native smoke feature for those choices. It
calls the same Engine endpoint and native assistant layer as the ordinary
build. Both builds compare the live catalogue to the generated one.
The ordinary application exposes no chooser to the tool host.

The result-window trial also builds `tool_window` with the native smoke
feature. Its client uses the same endpoint on the session serving WebKit.
It validates the request on every call before opening a turn and closes
the endpoint after the last reply. The driver checks each request's start
and end events against its session, request and sequence number.

The unopened-file check places invented files in the working directory.
It sends their names and paths in public text arguments, including nested
edits, and examines both successes and refusals. A supplied string can
reappear as a label. Contents and names the caller did not supply must
stay absent. Finally a person opens the invented model through the native
picker. Its load case must appear in the model, solved snapshot and
unfiltered result rows.

The file check can detect disclosure in answers and changes to its fixture
files. It cannot detect a silent read, observe all machine writes or
certify the machine's network, installed programs or keychain. The library
and rule pack files are inert examples. The current host has no discovery
folder or recent-files list for those kinds. The path exercised here ends
at the Engine bridge. The pinned Engine's contained harness adapters accept
at most 64 tools. The current offer exceeds that limit. Discovery through
the bridge alone cannot establish harness compatibility or provider behaviour.
