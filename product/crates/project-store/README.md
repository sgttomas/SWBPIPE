# Keeping a project

A project is one SQLite file at the place the person chose. It holds the
model, every model state, the solves recorded against those states with
their results, the runs of rule packs on those solves, and the records of
exports, imports and comparisons. Nothing of the project is kept anywhere else. A model file from
before projects still opens, as a project with no history.

## Open, record and save

`Project::open` checks the kind and version of the file, its tables and
rules, and the model that was open when it was saved. It reads no result.
`Project::new` starts a project with no file.

- `record_state` adds the model under its IF-02 hash. The same model is
  always the same state.
- `record_solved_state` records a completed solve and its model state together.
  It reuses an existing state. If recording fails, neither a new state nor
  a solve enters the history. `record_solve` requires the state to be in the
  history already. Both refuse a name already used, a model that does not
  hash to the named state or a table from another state. The table supplies
  the status and messages.
- `record_run` adds a run of a rule pack on a recorded solve, with every
  evaluation. See [Runs of a rule pack](#runs-of-a-rule-pack).
- `record_entry` adds an export, an import with its numbers or a comparison.
- A record of an export, an import or a run names a file without its folder. A
  name with a folder in it is refused, because a project can be sent to others
  and a folder often names a person. The model's own fields follow the same rule,
  which the model's validator holds.
- `label_state` and `label_solve` set a name, tags and notes. These are
  the only parts of the history that can change.
- The name of a solve or a record has at most 1,024 bytes. A longer one is
  refused before anything is recorded. What a person types goes in the label.
- `history`, `entries`, `entry`, `runs` and `model` read it back.
- `table` finds a recorded solve. `SolveTable::read` lends it to the result
  reader, which answers the same queries as for a table in memory.

The first reading of a solve after opening compares the whole solve with
the digest made when it was recorded, together with the model of its state.
An array finds its rows through indexes, and an index is a second copy that
can be damaged by itself. The check therefore compares them with the rows.
A lookup by name or hash is confirmed against the record itself. Recording a
solve first confirms the whole index of blocks.
The check goes piece by piece and holds no more than it asked for. A solve that
was damaged, altered, or put together from other sound parts is refused by
name and gives no row. Later readings of that solve do not repeat the check.
A save starts afresh, so the first reading of each solve after it checks
again. On a line of 516,901 rows that took about 0.4 s of processor time.
`verify` makes the same comparison on request. A new solve shares names
already in the file only after they have been checked in the same way.

The file counts the saves, states, solves and records it has been given. A
project whose last save is gone is refused, because it could not say which
model was open. It is also refused if the state that was open is gone. If another
last state, or the last solve or record, is gone the project opens, and
`OpenedProject::missing` says so in words for the person. One lost from the middle
is noticed by the list it belongs to. `OpenedProject::solves` gives the file's
declared total even if records are missing. Opening checks that declaration
without scanning the solve index. The metered history read checks the
actual number of records against it.

What has been recorded since the last save is held in memory. It reaches a
file only through `save`. An assistant's work is therefore in the file only
after the person saves.

`save` fills a private temporary file in the chosen folder, syncs it, opens
it again with every check `open` makes, hashes it from disk and then renames
it into place. A failure before the rename leaves the chosen place as it was
and keeps the unsaved work. An incomplete sync of the folder afterwards is
reported as uncertain durability and written to the log.

A process killed during a save leaves the earlier file whole. It can also
leave its temporary file, `.swbpipe-` with 32 hexadecimal digits and `.tmp`,
which is safe to delete.

## Runs of a rule pack

A run identifies the saved or draft pack, the solve, and the library values
it was given. It holds the rules, the cases with their warnings, and every
evaluation with its value, limit, ratio, reasons, readings and entered values.

For a value selected from an opened library, keep the pack's input ID and
the entered number and unit. The saved source names the record, the file
without its folder, the exact version label and the SHA-256 of the file
bytes. Each such input has an `origin` with the same record name, the
selected field, its unmodified source note and, for `spring_stiffness`,
the supplied `dof`. The caller verifies the selection against the opened
library. The store checks that these inputs have distinct IDs and that
readings under those IDs agree in unit and number, including the sign of zero.

The inputs in their supplied order, including their origins, go into
`given`. Equal quantities from different fields can therefore be told
apart. Earlier runs omit `origin` on every input and retain their original
names. Never infer a field from a quantity. Omit absent members entirely.
An earlier reader lists and preserves runs with origins as unreadable entries.

- The name of a run is a digest of all of that. The same run recorded again is the
  one the project has. Another outcome, reason, converted number or warning makes
  another run, and both stay.
- The time and the version of SWBPIPE are recorded and are not part of the name.
  The same run by a later version keeps the version that first gave it.
- `given` is a digest of what a run was given alone. Two runs with the same
  `given` and other names came to other outcomes from the same inputs.

`runs` lists them without reading an evaluation. `run_page` and `run_at` read
evaluations by place, with each result row they read, once, from the solve.
`standings` gives what an order or a count of the evaluations needs. The list
checks each head against its digest. The first reading of a run after opening or
saving compares the whole run with its name. As for a solve, that check is an act
of its own and asks for its own memory. If the page after it is then refused, the
check has read values and the page has read none.

## Memory

An act whose size grows with the project asks for memory through `Memory`
before it loads anything, and gives it back when it ends. A refusal loads
nothing. A reading that wants the solve's messages asks with
`Need::Messages`, because they can be larger than its rows. `Need::Warnings`
reserves space for the context, warning classification and codes for a
single solve. After the initial integrity check, the lookup visits row IDs
and case or combination references without fetching numerical values.
The caller reserves the solved model and its case names separately.
A rule pack evaluation names every group of rows it will read with `Need::Evaluation`, and
gets the messages as well. A reading refuses a group it did not name. One that lists the
quantities asks with `Need::Quantities`, which takes more memory as it finds them. Unsaved work
keeps the memory it added until it is saved. SQLite's page cache has a fixed
size. A check that meets more names than the file's counts led it to expect
asks for more memory, and is refused only when there is none.

SQLite and the allocator keep up to 128 KiB beyond what an act asked for, for
statements and lists of pages. That does not grow with the number of solves,
records or failed saves. An act is priced by the memory that it asks the system
for. The system may answer with a larger block that the program freed before,
and that surplus is not counted.

## Other programs

The save refuses to replace a file that has changed since SWBPIPE last read
or saved it, or that changes, appears or goes while the save runs. It looks
again immediately before the rename. It also refuses a name with another
program's `-journal` or `-wal` file beside it, because SQLite would apply
that file to the new project.

`Project::save_model` checks the chosen destination before writing and
again before replacement. It refuses the open project's file under any
name. To keep just the current model after an outside program has written
over the project, save a model file elsewhere. Opening that model starts
with an empty history.

If another program writes over the open file itself, nothing more is read or
saved from it, wherever the file then moves. The size, the time of the last
change and SQLite's own count of changes show it. Another project's records
would agree with each other, so checking them could not tell. A file that
another program replaces under the same name is a different file, and the
open one stays whole. A file replaced while it is being opened is refused.

The digests and the rules in the file catch SWBPIPE's own mistakes and
accidental damage. They do not protect against a program that sets out to
change the file.

## The format

The [tables and rules](src/format.rs) are the whole format. The SQLite
header carries the application id `SWBP` and the format version.

| Table | Holds |
| --- | --- |
| `state` | A model's canonical text, compressed, under its hash |
| `save` | Each save, with the state that was open and a digest of both. The last one is the open model, and is refused if altered |
| `solve` | A solve's name, state, outcome of each case, status and messages |
| `layout`, `piece` | The blocks that name a solve's rows, in order. Solves whose rows are all named alike share one layout |
| `block`, `slot`, `part`, `shape`, `label` | What each row of a block is called. Blocks are shared by every solve that names those rows alike |
| `result` | The number of each row |
| `span` | The controls of a member field between its ends |
| `entry`, `imported` | A record of exchange or the head of a run, and an import's numbers |
| `evaluation` | One rule of a run on one case at one place, with its numbers |
| `detail` | The places, readings, reasons and entered values of an evaluation, in order |
| `reason`, `entered` | Each different reason and entered value of a run, once |
| `total` | How many saves, states, solves and records the file was given |
| `annotation` | The name, tags and notes of a state or solve |

Rows are cut into blocks where a model record begins, at about one record in
eight and at least every 4,096 rows. The cut depends only on the record, so a
change to the model stores again only the blocks around it.

SQLite copies a whole record when it searches a table that is stored by its key.
A table with long texts therefore has an index of its own, and the index trial
covers it. Labels are the exception. An index that lost one would hide it, so
setting a label asks for the memory of the longest one as well.

The columns that hold results have no declared type and refuse anything but
a floating-point number. SQLite would store −0.0 as 0.0 in a `REAL` column.

A later version may add a kind of entry, or a table, without a new format
version. An earlier SWBPIPE lists an entry it cannot read by its kind and
name, and every save keeps it unchanged. The digest of a run's head covers its
kind, name, state, solve, time and body, in that order. A later version must keep
that rule. An earlier one would otherwise call the run damaged, where it should
pass over it. Raise the format version only when
an earlier SWBPIPE could no longer read or save the file safely. A file with
a higher version is refused with a message that says so.

## Checks

From the repository root:

```sh
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-project-store
```

The tests stop saves at each stage, kill the process during them, fill a
small disk image, and change the file from another program. One damages each
index in the file while leaving every row sound. One opens the
moved file in a process that can read only the system, the test itself and
that file. Another counts from inside SQLite which results are read. One records,
saves and reads back 800 small random solves, always the same ones, to find
a sound solve that is refused or one that holds more than it asked for.
