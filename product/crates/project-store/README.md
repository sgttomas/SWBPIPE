# Keeping a project

A project is one SQLite file at the place the person chose. It holds the
model, every model state, the solves recorded against those states with
their results, and the records of exports, imports, comparisons and rule
outcomes. Nothing of the project is kept anywhere else. A model file from
before projects still opens, as a project with no history.

## Open, record and save

`Project::open` checks the kind and version of the file, its tables and
rules, that no numbered record is missing, and the model that was open when
it was saved. It reads no result.
`Project::new` starts a project with no file.

- `record_state` adds the model under its IF-02 hash. The same model is
  always the same state.
- `record_solve` takes a solved table, the model it solved and the state
  it belongs to. It refuses a solve whose model does not hash to that
  state, and a name already used.
- `record_entry` adds an export, an import with its numbers, a comparison
  or a rule outcome.
- `label_state` and `label_solve` set a name, tags and notes. These are
  the only parts of the history that can change.
- `history`, `entries`, `entry` and `model` read it back.
- `table` finds a recorded solve and checks that none of its row names is
  missing. `SolveTable::read` lends it to the result reader, which answers
  the same queries as for a table in memory. A break found while reading is
  refused with the name of the solve, never shown as fewer rows.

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

## Memory

An act whose size grows with the project asks for memory through `Memory`
before it loads anything, and gives it back when it ends. A refusal loads
nothing. A reading that wants the solve's messages asks with
`Need::Messages`, because they can be larger than its rows. Unsaved work
keeps its memory until it is saved. SQLite's page cache has a fixed size.

## Other programs

The save refuses to replace a file that has changed since SWBPIPE last read
or saved it. It also refuses a name with another program's `-journal` or
`-wal` file beside it, because SQLite would apply that file to the new
project. If the open file itself was rewritten, its results are no longer
read, and a save under another name first compares every record with the
digest made when it was recorded.

`Project::verify` makes that comparison for one solve. It finds a name or
number altered in place, and sound parts joined differently, such as two
rows that change names. Reading a page does not: a caller that shows or
exports results asks for the check first. A missing or broken block is
refused either way.

The digests and the rules in the file catch SWBPIPE's own mistakes and
accidental damage. They do not protect against a program that sets out to
change the file.

## The format

The [tables and rules](src/format.rs) are the whole format. The SQLite
header carries the application id `SWBP` and the format version.

| Table | Holds |
| --- | --- |
| `state` | A model's canonical text, compressed, under its hash |
| `save` | Each save, with the state that was open. The last one is the open model |
| `solve` | A solve's name, state, outcome of each case, status and messages |
| `layout`, `piece` | The blocks that name a solve's rows, in order. Solves whose rows are all named alike share one layout |
| `block`, `slot`, `part`, `shape`, `label` | What each row of a block is called. Blocks are shared by every solve that names those rows alike |
| `result` | The number of each row |
| `span` | The controls of a member field between its ends |
| `entry`, `imported` | A record of exchange or a rule outcome, and an import's numbers |
| `annotation` | The name, tags and notes of a state or solve |

Rows are cut into blocks where a model record begins, at about one record in
eight and at least every 4,096 rows. The cut depends only on the record, so a
change to the model stores again only the blocks around it.

The columns that hold results have no declared type and refuse anything but
a floating-point number. SQLite would store −0.0 as 0.0 in a `REAL` column.

A later version may add a kind of entry, or a table, without a new format
version. An earlier SWBPIPE lists an entry it cannot read by its kind and
name, and every save keeps it unchanged. Raise the format version only when
an earlier SWBPIPE could no longer read or save the file safely. A file with
a higher version is refused with a message that says so.

## Checks

From the repository root:

```sh
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-project-store
```

The tests stop saves at each stage, kill the process during them, fill a
small disk image, and change the file from another program. One opens the
moved file in a process that can read only the system, the test itself and
that file. Another counts from inside SQLite which results are read.
