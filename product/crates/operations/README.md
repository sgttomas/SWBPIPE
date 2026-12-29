# Native model operations

Use `editor::Editor` to change the open [engineering model](../model-records/MODEL.md).
The native caller discovers a catalogue from a `declarations` directory
and supplies the validated model once. A second
open document can provide its own write and validation methods through
`Document`. With only a model open, pass `()` for the second document.

An operation supplies a change identity, a name and its arguments.
For example, this request changes the name of an existing node.

```json
{
  "id": "change-1",
  "operation": "rename_node",
  "arguments": {"target": "node", "values": {"name": "Outlet"}}
}
```

The native caller passes the author and request identity separately.
`check` previews the changes without publishing them. `apply` makes
them directly. Either accepts one operation or a nonempty JSON array.
A batch contains JSON objects, one per operation. Quantities use named
`value` and `unit` members. Each step acts on the previous step's state
and validates its result.
A failure at any step leaves both open documents unchanged. Each receipt
identifies the change, request, author, operation and target and records
the affected entries with their origins. The `entries` map holds the
target's written values and is empty on deletion. The `records` list
holds all model effects. A change to a load's membership, for example,
includes the case's old and new load lists and their attribution.

See [the declarations](declarations/) for the names and examples.
Labels on nodes, lines and supports use stable record identities. An edit
to a note leaves the entered value's origin, author and pending mark intact.
A person can clear the mark by changing the value or confirming it.
Re-entering the same stored value leaves its source intact. Changing the
sign of a zero quantity or its unit changes the entry. The receipt identifies
who made the request. A confirmation identifies the change within that
request. Its caller supplies distinct change identities within the batch.

An expanded edit takes `target` and a single `run` object. It gives one
receipt under its declared name. Its `expansion` holds the retained edit
parameters in `values`, the ordered `selection` and the
resolved `operations`. Each operation carries its own arguments and
receipt, including its target's entries and their sources. The outer
`records` compare each affected record before and after the whole edit.
The history step keeps the name, target and those same parameters.
For a range, both the receipt and history keep the ordered identities
in `values.range`. The kept attribute used to choose them is discarded.
Undo and redo use the recorded operations without selecting again.

## Generating and repeating runs

The [generation example](declarations/generate_run.json) starts at an
existing node. Supply the legs in order. Each leg ends at `geometry.to`
with coordinates and a length unit, or specifies `geometry.length`
as a quantity and `geometry.direction` as a nonzero vector. Each
`parts` entry names a new node and the pipe reaching it. Two entries
divide the leg in half. Each leg keeps the unit of its endpoint or length.

Supply `section`, `material` and `local_y` on the leg. Optional fields
such as `insulation_thickness` go in `properties`. To take values from
one existing pipe, name it in `copy_from`. Explicit inputs take precedence.
Copied values follow the copy rules below. The new pipe has its own
connections and takes no line membership, terminals, supports or loads
from the source. A missing required value stops the entire edit.

A changed section or material clears the calculated section weight just as
a direct edit does. A divided leg carries its component weight and centre
of gravity on the first pipe only. Per-length quantities apply throughout.
Give all three coordinates together when supplying an offset or centre of
gravity. Inherited vectors turn with the chord using the source local Y.
If that cannot determine the roll, give a complete replacement vector or
set a usable local Y on the source first.

The [repeat example](declarations/repeat_pattern.json) places a separate
copy. Supply the selected members in `range` and target the first one.
Every transform and identity map refers to the original pattern. To join
successive copies, supply `"placement":{"mode":"joined","start":"A","end":"B"}`
and omit the start node from each map. The first transformed A must
reach B, and each later A must reach the preceding copy of B.

Preview lists the values omitted at each joint beside the ones retained.
One existing support must cover every acting direction and sense with
at least the same stiffness and no larger gap. A rigid guide can hold
an inclined direction in its plane. Snubbers compare only with snubbers.
A constant-effort load supplies no stiffness. Friction compares by
coefficient times known normal load, or by coefficient when both use
the same reaction source. If the retained support cannot supply that
reaction, the original bearing and friction are copied together.
Uncertain coverage or conflicting case settings keep both supports.

An omitted support takes its imposed movements, choices and sizing out
of the copy. A copied load stays in each case unless one load of the same
kind there covers both its force and its total moment in model axes.
That moment includes the cross product of eccentricity and force.
Fixed weights are distinct from ordinary loads.
The editor derives these decisions and the source of every copied value.
Use the named edit to request them. Only history replays the native
decisions in `resolved`.

## Selecting an existing value

The host can supply a `Sources` value through `Editor::with_sources`.
The editor and its staged copies share immutable inputs. Operations take
selection keys. They cannot open a file, supply a replacement value in
place of a selection or assign their own origin.

- `use_offered_value` reads the actual offer on the named field. The
  proposal identity records the model state, target and field. The offer
  remains available after entry.
- `carry_from_above` uses the element row order supplied by the layout
  provider. A straight pipe or a fitting can read the preceding
  element's entered value in the same column. A temperature, pressure or contents entry on a condition
  assignment requires that same condition on the preceding element.
  The source identifies the original record and column. A missing
  predecessor or an unanswered column cannot supply a value.
- When creating an element or its operating values, list the columns
  to carry in `carried` alongside `values`. Each column belongs in just
  one of those lists. The editor takes the original value and unit from
  the row ending at the starting node. An expansion joint supplies its
  row's values and sources. The pipe it replaces cannot supply a second
  set of values or provide the joint's own inputs when it is inserted.
  When no row ends there, the editor looks
  at the other elements meeting there through their start, branch or
  run connection. Multiple candidates must agree
  on each requested column, down to the stored bits and unit. The first
  matching record in model order supplies the source identity. A condition
  assignment reads only the matching condition. The editor checks the
  assembled row before committing, so a new pipe can carry its required
  material and section in the same edit. Omitting `carried` or passing
  an empty list selects no columns. Imports must omit it. An installation
  temperature, typed or carried, must be above absolute zero.
- `apply_library_record` names an open library's session key in
  `provider` and a record identity in `entry`. The native input includes a file name and
  the bytes holding the version and typed records. The source records
  that name and version, the SHA-256 of those exact bytes and the record
  identity. A model retains the applied values when the library closes.
  Changing a section through a selection uses the same invalidation and
  physical checks as an ordinary edit. Supply both planes of a bend
  flexibility or intensification pair together. A stiffness or flexibility
  selection needs its own modifier source. Rigid component weights keep
  the chosen mass or force unit. The [invented library](tests/fixtures/opened-library.json)
  exercises the native input. The library reader and the application
  controls for choosing a file belong to the libraries work.

The person and assistant use the same selections. A value the assistant
puts in carries its pending mark in addition to its source. Re-entering
the same stored value and unit leaves its existing source untouched.

The personal import provider can preview a decoded row through
`check_import_record` and apply it through `import_record`. These methods
take the original file and row identity from the provider and use a
declared creation on a private copy. They are outside the operation
catalogue, perform no file access and refuse an assistant caller.
When an imported action joins a case the updated membership list records
that import. The case and its existing actions retain their own sources. The
[invented row](tests/fixtures/imported-row.json) tests this boundary
without implementing a reader for any external engineering file format.

## Building a run

Create the material, section and two nodes, then connect the nodes with
an explicit local y reference. The editor checks the material, section and layer dimensions and uses
the solver's frame construction on coordinates converted to metres. The
model retains each entered unit. Changes to the sign or unit of a force
use the same entry rules as a coordinate.

Create each record at a zero-based `position` in the current record list.
The position equal to the current length appends the record. Positions
are checked as exact integers from the original text. For example, a
decimal fraction that would round to one still fails.

An empty case can state `"pressure_regions": []` explicitly. Omitting that
field leaves the question unanswered. A point action names its case as
well as its own target. Adding or removing the action updates both
records together. To remove an action, name every case that uses it.
One step then takes it out of all of them, including any list of loads
that snubbers resist, and deletes it. A missed case is named in the
refusal and nothing changes. An intended finding that concerns the
load also prevents the deletion and is named.
Removing a case leaves the actions available as separate records.
Deleting a pipe removes it from its line, preserving the other members in
order, even when that leaves an empty line. A load still attached to the
pipe prevents deletion. Both changes appear in the receipt on success.
A constant-effort support on the straight path requires one explicit
translation, no extra restraints and a positive force. A named variable hanger needs the
acting spring, entered loads, travel or a movement limit and the source.
An unclassified support from a file stays undefined until a restraint
is supplied. It cannot be created as a new restraint in that state.

A station on a straight pipe must be between its endpoints, inclusive.
The editor checks that the kernel accepts the chord in metres. It compares
the station with the end in the station's unit, keeping the original
coordinate differences where the two endpoints share a unit. A curved
member has a different station measure. Saving a station does not enable
the straight solver to solve a member-station load.

Ordinary entries cannot supply imported or section-derived bare weight
or write its selection and conversion directly. Use the weight choice
once the source is available. A manually entered weight has a separate
field.

Each affected model record has a before and an after snapshot in the
receipt, with its position in that state. Creation has no before snapshot.
Deletion has no after snapshot. A deleted record's original attributes
remain in its before snapshot. The project is outside the record list
and has no position. The original record attribution
and the entries' marks are separate. Confirming a field preserves the
creator of the record.

The [cantilever trial](tests/record_authoring.rs) starts with project
choices alone, builds and reopens a complete run, solves it and reverses
one force. It exercises individual edits and an atomic batch for both
authors.

## Undo and redo

The [native session](../../app/README.md) wraps its open editor in
`editor::History`. A successful application receives the next step number,
starting at one. One batch takes one number even when it edits both
documents. Checking a proposed change or refusing a call leaves the
history untouched.

Use `steps` to inspect the original authors, request identities, targets
and current state of the steps. Use `affected` to identify the documents
whose revisions a history call needs. The session checks these revisions
under the same lock as the call to `travel`.

- `Undo` takes back the most recent applied step. `Redo` restores the
  most recent undo, including a group. An independent new edit leaves
  that group available.
- `UndoStep` and `RedoStep` address one step by number. Redoing one
  member of a group removes just that member from the group.
- `UndoRequest` takes the number of any step of an assistant request.
  It undoes all remaining applied steps of that request, including steps
  in the other open document. The session distinguishes repeated request
  names by session and sequence. A person's steps stay separate.

History reconstructs private documents from the opening editor and the
retained typed edits in their original order. It reuses the original
selected library entries and decoded import data. A carried value needs
the same source record and field with the same stored value. An offer
must still supply the same value. Its original proposal identity stays
with it even when unrelated edits change the current model hash. An insertion
follows its nearest surviving predecessor. Independent additions and
removals can share a case or line while retaining the relative order of
the other members. This covers a case's loads and the loads that its
snubbers resist or are offered.

History also keeps the state of both documents after an applied step.
When no step at or after the first one that changes is applied, as in a redo
of the newest, the replay starts from the present state. Otherwise it starts
from the nearest kept state before that step. While the state just before it
is kept, undoing the newest step runs nothing again. Redoing it runs that one
step. Records that a step left alone are shared with the state before it and
counted once.

The records of the kept states stay within an estimated 256 MiB, one
thirty-second of the memory that PRD/REQ-033 allows. The estimate errs on the
high side. The states also hold at most 32 copies of the second document
besides the opening one. That document does not say how large it is, so its
copies are not part of the 256 MiB.
When either limit is passed the oldest states go first. An undo that needs
one of them starts further back or at the opening, takes longer and gives the
same result and the same refusals. The opening state is kept as well, outside
the ceiling, so each open history holds one more copy of its model's records.

For the second document, the editor records which step last wrote each
value before applying a batch. Undo and redo check those dependencies
before replaying each retained step. By default one target identifies
one value. A provider that stores several independent values on one
target implements `Document::history_key`. Use one stable key for the
value and every operation that edits, annotates or confirms it. Use
separate keys for independent values. This prevents a later confirmation
from attaching to an earlier or different value.

A slot may also depend on the replacement that installed its document.
Return the replacement's key from `Document::history_parent` for such
edits. Editing one slot reads that key without writing it. Undo can
therefore retain edits to other slots, but cannot transfer any of them
to a different document that happens to use the same slot names. Each
replacement starts a new chain of slot edits. Give a confirmation of
the replacement itself a separate key with the replacement as its
parent. This lets the person undo the confirmation while keeping
later slot edits. A confirmation of a slot still uses that slot’s key.

Use `Document::validate_change` for conditions that apply to a new edit
or preview, such as refusing resubmission of unchanged text. Each step
in a batch sees the result of the preceding step. Replaying a recorded
edit still calls `write` and `validate` and checks its dependencies.
A valid replacement can have the same text as the state left by undo.

An incompatible dependency refuses the entire move. Resolve the named
step first, then retry. The movement reports its caller separately from
the original changes. Undo and redo preserve the attribution on each
value, including pending marks, confirmations and notes. The
[history tests](tests/history.rs) exercise each installed operation's
example through both writers and both history callers.

## Load inputs

`create_primitive_load` attaches a new action to the named case. Its
`record` selects the action kind. `update_load` and `delete_primitive_load`
use the same names. For compatibility, omitting `record` on these three
calls selects `point_load`, including when `update_load` contains a
`remove` list. An explicit null is invalid. A file can also hold a
`pressure_load`, which stops a solve. Only `delete_primitive_load`
accepts it. Enter pressure with `create_pressure_region` and list the
region in every case that should carry it.

`delete_primitive_load` takes `cases`, the complete list of cases that
use the load. An empty list or no list states that none does. A single
`case` remains valid for a load used by one case. Give one form only. No kind selection supplies
missing engineering values.

- A point or occasional action names one node or one station on a member.
  An eccentricity is a separate three-component offset. A point on a node
  uses model axes. A load at a station can use local axes.
- A distributed force names an element and its axes. For part of the
  element supply both distances from the start, in increasing order.
  Omit both for a whole-element action. Clear both in the same edit to
  return to the full length.
- Imposed movement names a support. Supply signed translations, rotations
  or both in model axes. A thermal action names its elements and holds
  either an absolute temperature or a temperature interval. It can omit
  axes or specify model axes. To switch
  between these, remove the old field in the edit entering the new one.
- A weight action names its elements, the contributing parts and its
  gravity. A seismic action names its elements and uses either signed
  accelerations or signed multiples of a stated gravity in model axes.
  On a draft use `update_load` to supply missing model axes or remove a
  weight direction that conflicts with gravity opposite project up.
- Wind uses a pressure or an existing profile, a shape factor and a
  nonzero direction in model axes. List whole elements or identities
  created by `create_wind_span`. Span fractions must increase within
  zero and one. Adjacent intervals may share an endpoint. Overlap and
  simultaneous whole and partial exposure of one element are refused.
  An explicit empty exposure remains empty. Edit fractions or labels through
  `set_field` and remove unreferenced intervals with `delete_wind_span`.

The editor records inputs. Load generation, profile evaluation and
the solver's admission of a case are separate steps.

## Operating conditions and test values

Create a named condition with `create_condition_set`. An assignment has
its own identity. For example, the following call enters one temperature
on one element under the condition named `hot`.

```json
{
  "id": "run-temperature",
  "operation": "assign_condition_set",
  "arguments": {
    "target": "hot-A",
    "position": 0,
    "values": {
      "condition": "hot",
      "element": "A",
      "temperature": {"value": 150, "unit": "degC"}
    }
  }
}
```

`update_condition_set` edits a condition's name or labels. For an
assignment, give its identity and `"record": "operating_values"` to edit
temperature, pressure, contents name or density. Other elements retain
their own values. Each condition and element can have one assignment.
To remove it, call `assign_condition_set` with only the assignment target.
Release references before deleting a condition.

`set_load_case_condition_use` selects the temperature, pressure and
contents conditions independently. The choices to use added weight
and wind exposure are also independent. Omitted choices stay unchanged.
`clear_load_case_condition_use` clears the named `field`, or the full
group when supplied only the case target. A direct action on the case
stays in place. Case solving resolves how the inputs apply together.

`set_load_case_test_condition` takes an explicit `hydrostatic` answer.
An active test requires the project pressure treatment. Each
`assign_test_values` record names a case and element. Enter test data
directly or use `reuse_temperature`, `reuse_pressure` or `reuse_contents`
to reference an operating assignment on that same element. Reusing
contents covers both its name and its density. Reuse is a reference.
If the source is unanswered it stays unanswered. Neither the assignment
nor the reference implies a complete case. Use `set_field` with
`"record": "test_values"` to switch inputs in one edit. Both operating and test
assignments can change their name, tags and notes without changing
their element or owner.

`clear_load_case_test_condition` clears the case's test choice. The
individual test records stay available until removed explicitly with
`assign_test_values` and only their target. No condition operation
chooses support behaviour, sets pressure regions or fills in missing data.

## Project and weight choices

Set or clear one model setting at a time. A project supplies the signed
up direction, gravity, two audit lengths, pressure treatment, shear model
and moment reference. Each case holds its own pressure-elongation choice.
Enabling pressure elongation requires a stated project pressure treatment.
Turn it off or clear it in each active case before removing the treatment.
Clearing a setting keeps an offer unanswered. A display unit uses an
accepted symbol for its dimension. Changing it leaves all original
coordinates and quantity units in place.

A change to up lists the affected loads in record order. Gravity acts
opposite up. Wind with an elevation profile depends on up. A uniform
pressure and fixed actions in model axes keep their stated directions.
Changing up leaves the geometry and the load records alone.

Select bare weight on the individual element. The imported,
section-derived and manually entered alternatives are separate fields.
The choice requires an existing value and a positive acceleration with a
unit. Its mass or force basis follows the selected value's unit. Each
choice records its own author and preserves the original inputs, units,
source and pending marks. A different source starts a new conversion
basis, even when both sources are masses per length or both are forces
per length. The earlier note or confirmation belongs to the previous
choice. The separately entered gravity keeps its attribution until its
value changes. Repeating the same choice cannot confirm it. The loads
part owns the calculation of the resulting loads.

## Editing and sharing properties

`set_field` names the record kind, the target and the fields to enter.
An optional `remove` list clears specific entered fields. An omitted field
stays as it was. A field cannot be set and removed together. `update_support`
uses the same form to edit notes or define a restraint while retaining
the file's identity, original attributes and labels. When changing support
family, list obsolete inputs under `remove`. Leaving them in place can
prevent a solve or keep another support referenced. The editor checks
that a normal reaction needed by a friction support remains available.

On a node move the editor rechecks the incident straight spans, their
point and occasional actions, distributed load limits and intensification
stations. Either end of an unfinished span can be completed first. As soon
as both positions are known the editor checks the length, even before the
local y direction is chosen. An existing local y must still work on the new span.
Fractional wind limits stay attached at their original fractions.

`assign_section` makes a pipe refer to a shared section. Editing that
section changes all its uses. `detach_section` requires the current
section identity, a new identity and the position for a separate copy.
It preserves the entered quantities, units and their sources. The author
of the operation owns the new record and link. Both changes are visible
in the receipt.

Changing a section's dimensions, its stated area, a material's density
or the pipe's binding can invalidate a section-derived weight. This also
covers sections used at a reducer outlet or on a branch. The editor
removes the stale alternative and, if it was selected, its conversion
basis. The original imported weight and the explicit selection stay on
the element. Removing a selected manual weight or changing it between
mass and force per length also clears the conversion basis. Choose the
weight again to record the new basis. The stated gravity and source
choice stay in place. No other source silently replaces a missing value.

## Lines, combinations and rule-pack references

A line has an ordered list of element identities. The first explicit list
must agree with any elements that already name the line. An update can
change the list and labels together. The narrower rename operation
accepts labels only. An update with no effective change is refused.
Reordering the list
preserves the elements, their inputs and the original line attributes.
Removing an element from the list also clears any explicit link it held
to that line. Deleting a line leaves its elements in place. An element
already in another line must be released before it can join this one.

Create a combination by specifying its method, then add individual terms
in the same batch or in later requests. A term names both its combination
and the operand by identity. Wrap an entered factor in a quantity with
unit `1`. A missing factor stays unanswered. Saving these definitions
does not evaluate them. Deleting a combination removes its terms and
retains their before snapshots. The receipt names the target first.
Restore deleted records in order of their original positions. Incoming references from another
combination or an envelope prevent deletion.

A rule-pack reference holds the given name, identity, version, digest,
redistribution status and optional notice. Recording a reference neither
opens the pack nor establishes that its contents match. Removing it
leaves the pack itself untouched.

## The open rule pack

`write_rule_pack` puts one JSON document in the place of the open pack.
`set_rule_limit` changes the limit in one value slot. Both edit the pack
and never the model, count the pack's own revision, and share undo with the
edits of the model. A text that is no JSON object, or that names a member
twice, is refused. An incomplete pack is kept, and evaluating it says what
it lacks. An assistant edit stays marked until the person changes or
confirms it. To confirm, use the same operation and target with only
`{"confirm": true}` in `values`. This preserves the origin. Undo restores
the mark.

## Fittings and intensification

`insert_component_symbol` takes the element kind in `record`. Place a
bend, tee, branch, reducer, valve, flange, rigid element or expansion
joint between two existing nodes. Supply the geometry and its source.
The editor checks stated length, area, angle, material, section, weight
and layer inputs in their working units. When supplied, a local y
direction or an offset needs all three components.

A bend's radius and angle must fit its chord. The editor compares the
included angle using the same tolerance as the earlier bend check.
A station on a bend with a stated angle and radius is measured along
the arc. If an imported draft lacks these inputs the length is still
unknown. Completing the geometry rechecks its existing stations.

Enter both bend flexibility factors with their source. A branch can
have a separate flexibility factor. A rigid body has its own weight,
centre of gravity, end sizes, length and stiffness reference. A scale
or an entered stiffness also needs a modifier source. On a reducer
the eccentric offset, layout offset and centre of gravity are separate
vectors. Use `set_field` for changes. Unsupported nested modifier,
realization and mechanics objects fail the whole request.

`create_intensification` takes an element, a place and the factors in
both planes. Use `start`, `end` or `along` with a distance for the last
of these. The `header` and `branch` places identify different sides of a
branch connection. Each pair has its own identity. Deleting a component
removes its pairs and releases its line membership. The receipt holds
the original records and positions. A remaining reference, for example
an attached point action, blocks the deletion. To delete a straight
pipe that still has factors, remove those factors first.

## Reconnecting a pipe and inserting a corner bend

`reconnect_pipe_run` names the pipe, the end to move, its expected node
and the destination node. The other end stays fixed. A replacement
`local_y` is optional. The editor checks the chord and any entered
orientation and rechecks absolute stations. Supports and actions on a
node stay with the node. Resolve a replacement joint, pressure-region
membership or a terminal at the departing end before moving it.
A terminal can refer to a pipe directly or appear in the pipe's list of
ends. Its node or stated position locates it. An outside pipe can join
a pressure region only at a declared terminal. Same-unit coordinates and
properties compare exactly. When two different units need conversion,
the comparison allows four binary64 machine epsilons times the larger
of the two absolute converted values, separately for each component.
Member actions, end factors, wind fractions and assignments stay on
their pipe. Reconnecting can change their physical positions and the
length under a full-span load. Check the resulting layout before applying.

`insert_bend_at_corner` identifies the incoming and outgoing straight
legs and their shared node. Give two new tangent node identities,
the radius and geometry source, both flexibility factors and their
source. Choose `new` for a new bend or `convert` to retain a single-ended
bend marker at that node. A marker keeps its identity, original file
attributes and a compatible stated angle. A new bend has no imported
attributes.

The editor trims each leg by the radius times the tangent of half the
turn angle. It checks the stored tangent points against the frame
kernel. The two legs keep their own identities and the arc joins their
line between them. The legs must agree on the properties used for the
bend. New values from those legs belong to the actor inserting the bend
and appear in the receipt. A marker retains its own stated properties
and their sources. The editor compares entered quantities in common units.
It preserves a value stated only on the marker. A conflicting answer or
line prevents conversion. Filling a missing material or section clears
any stale section weight and its dependent basis.
Release attachments on the corner or the legs that would
need to be located again before trimming them. The receipt includes
the retired corner, both tangents, both edited legs, the bend and any
changed line.

## Splitting a straight pipe

`split_pipe_run` takes a `target` and a `split` object. Give a
`fraction` strictly between 0 and 1 measured from the start, and two
unused identities in `new_node` and `new_pipe`. The first length keeps
the original pipe identity and number. The new node uses the starting
node's coordinate units. Both lengths meet there and keep the outer
connections. Both are checked against the frame kernel.

An action at the cut remains at the end of the first length. A later
station moves to the second with its distance measured from the new
node, in the original unit. For a station near the far end, the editor
preserves the distance remaining to that end. It allows the same
cross-unit rounding at a cut as at a terminal. An end factor stays
at its original outer end. A distributed load or wind span crossing
the cut covers both lengths in two pieces. Wind fractions refer to
each piece's own pipe. A draft can keep its unanswered force and axes.
New interval boundaries belong to the actor making the cut even when a
new boundary repeats a number formerly entered at a different location.
The editor updates every affected case, resisted-load list and wind
exposure. Whole-member loads, line lists and pressure regions take the
second length immediately after the first. An end can identify its
outer node directly or by position. Resolve ambiguous ends and any
joint replacing the original span before splitting.

Operating and test assignments follow both lengths. Each test on the
second length reuses values only from that length. The per-length
weights continue along both parts. A lumped weight and its centre of
gravity remain on the original record once.

The split preserves existing physical inputs, sources and marks.
The new records, geometry and changed references identify the actor
making the split. The model supplies the second length's original file
attributes from the first, preserving their bytes, order, keys, file
and source associations under fresh identities. The caller cannot
supply any of them. The receipt includes both sides of each change
and the positions of all new records.

## Moving and copying connected runs

The [transform example](declarations/transform_pipe_run.json) rotates two
pipes around a stated pivot. The target must be the first of the distinct
identities in `run.pipes`. A translation takes a `translation` vector.
A rotation takes an `origin`, an `axis` and an `angle`. A mirror takes
an `origin` and a plane `normal`. Each vector names x, y and z. A position
or translation also gives its length unit.

In `in_place` mode, each selected node moves once. Every incident pipe
keeps the connection, including a pipe outside the selection. The editor
checks the stored spans and the stations on those neighbours. A load at
the far end stays there even if the stored length changes by a rounding
step. Supports and nodal actions follow their nodes. An attached terminal
can identify its node directly or give its position. When moving only
straight pipes in place, an end that names an independent node outside
the run stays with that node. When copying, name the extra node in the
map so the new end has its own connection.

List the pipes and components together in `run.pipes`, for a move or a
copy. A branch carries its branch and run nodes. A cap can name just
its closed end. Directions, offsets (including a reducer's eccentric
offset), centres of gravity and attachments turn with their members.
Give all three components of an offset before turning it. A bend carries
its end, centre and tangent nodes and keeps its radius and angle.

The editor refuses these in-place moves:

- A move that would put a kink of more than 0.001 rad between the bend and a
  pipe left out, where the two were in line before. This is the limit that
  `insert_bend_at_corner` uses. A roll about that pipe's own axis keeps them in
  line and goes through. If they already met at an angle, the move goes through
  even where it makes the angle larger, and the receipt does not mention it.
- A move of a component with an end or terminal that would stay behind.
  A terminal can locate a member without connections. A terminal on a
  placed member does not give its node to every member of the region.
- A move of part of a pressure region, if a terminal is given only by its
  position, no other member of the region ends there and the move would leave it.

An end can name its node or element. The element can list the end, and a
cap can name it as its closed end. For a position alone, the editor
looks on the owning element first. If none of its nodes has a complete
position, the editor looks on the members of the end’s pressure regions.
A terminal at one node does not permit a join at another node in the
same place. Name the node if the position leaves a choice between
nodes that would move apart.
Coincident nodes can move together even in different units.

If an end has only some coordinates, the editor refuses to move a node
that could carry it. Naming the node alone leaves the position incomplete.
`set_field` cannot edit an end’s coordinates. For an end referenced only
by a pressure region, use `create_end` with the intended node, element
and kind. Replace the old end in the region’s ordered `terminals` list.
Check the replacement before using `delete_end` on the unreferenced end.

On a run transform or a direct node move, a matching position follows the
node in the end’s own units. The editor converts the moved node’s coordinates
once, with the same comparison as for reconnecting. Restating an axis in
another unit leaves the matching end coordinate and its source intact.
If the change of unit alone would create or break a match, the editor
refuses the change.
If an earlier edit separated the positions, their values alone cannot
show which node the end used to follow.
Check those ends and identify their nodes before moving the line again.
If you shift both adjacent pipes and leave the bend out, its centre and
an end at that centre can stay behind. A position at an unused node
beside the bend also does not establish an attachment to a pipe end.

The solver refuses a bend of 180° or more. At some angles the editor also
refuses to turn a bend of exactly 180°, because its chord rounds longer than its
diameter.

An in-place rotation or mirror is refused where a selected pipe or
component meets a component left out,
whatever that component holds. Its direction and the loads on it would otherwise
stay as they were without a word. A component meets the selection if it names
one of its nodes, directly, through one of its ends or through a pipe that it
replaces. It also meets the selection if they share an end, or if an end of one
is at the position of a node of the other. The turn is refused as well if it
would move any other node or end of a component left out, such as an end that a
pressure region lists. A terminal of a region belongs to a component in it
unless another member of the region ends there. The message names each component.
A shift or a copy is not refused for this reason. Lines elsewhere in the
model still turn. A selected expansion joint carries the pipe it replaces.
An unselected joint turns with that span only if the two name just two
nodes and no end, and neither is in a pressure region.

For `copy` mode, add `identities` to `run`. Map every selected pipe or
component and every distinct node it carries to a fresh identity. Include
centre and tangent nodes, the nodes of a joint's span and any extra node
named by an owned end. The editor gives the attachments and an implicitly
included span their own unused identities. References inside the copy
point to the copies. Include the whole of each pressure region you copy.
A reference to an owner outside the copy cannot be detached.

To join one end, give its source node and an existing target in `join`.
Map that source to the same target in `identities`. Only one selected member
may own the source, counting an expansion joint and its span as one.
For example, if valve V goes from A at (0, 0, 0) m to B at (2, 0, 0) m,
these arguments put its copy between B and a new node C at (4, 0, 0) m.

```json
{
  "target": "V",
  "run": {
    "mode": "copy",
    "pipes": ["V"],
    "transform": {"kind": "translate", "translation": {"x": 2, "y": 0, "z": 0, "unit": "m"}},
    "identities": {"V": "V2", "A": "B", "B": "C"},
    "join": {"source": "A", "target": "B"}
  }
}
```

B keeps its position, identity, loads and supports. The copy brings the
attachments from A. Without `join`, matching positions never join nodes.
Use the computed coordinates, without display rounding. In one unit a
translation or mirror must reach the target exactly. For example, adding
0.2 m to 0.1 m gives 0.30000000000000004 m in binary64. For a rotation
or unit conversion the permitted error is 64 times binary64 machine
epsilon times the greater distance from the model origin of the source
and its transformed position. For a rotation include the pivot's distance
in that maximum too. This test only checks the named target.

Copies carry no original file attributes, imported frame links, numbers
or confirmations. Unchanged values keep their notes and any library or
accepted proposal origin. Pending values stay pending under the assistant's
name. Otherwise the copier enters the value. Changed values and changed
references take the copier's attribution without the original note.
A load case lists its copies in request order. A batch can place several
copies, each with its own map.

Two turns in the [connected component tests](tests/beside_components.rs)
still require a correction after selecting the omitted components. Both
follow the [operation rules](../../../execution/PKG-05/DEL-05-02/ScopeOfWork.md).

- **A centre node that another pipe carries off.** Turning the spoke and
  elbow would put a kink at T2. The rule refuses a kink between a selected
  bend and an omitted pipe that previously met in line. Select the
  adjoining pipe too.
- **A weight in local axes.** The weight `push` on `part` has no local Y
  with which to express its fixed force after the turn. The rule requires
  a known direction before and after turning an explicit weight. Give
  the local Y or enter the force in model axes.

Ordinary model-axis forces, eccentricities, distributed loads and imposed movements
turn with the run. Moments and rotations are axial vectors. A mirror
reverses their sign relative to ordinary reflected vectors. Local actions
follow their member frame, with the third direction reversed on reflection
to keep the frame right-handed. The same convention applies to connector
frames, local offsets, prestress and coupled work coefficients. A changed
frame or rod shared with an unmoved joint becomes a separate input.

An explicit weight force keeps its direction in model axes. Its application
point and eccentricity move with the run. Changing up lists the affected
weights and leaves their entered components alone. For a local weight,
the editor uses the pipe's local y reference to express the fixed force
in the new frame. This includes a pipe outside the selection when moving
a shared node in place turns it. That pipe keeps its entered local y and
its other local actions keep their local components.

Without a local y reference, the editor accepts a turn that gives the same
components for every possible reference. An axial force can stay on the
same line or reverse with it. A force across the pipe can also turn about
the pipe or reflect in a plane normal to it. For other turns, supply
the local y reference or enter the force in model axes.

A separate weight couple gives the part of its original offset across
gravity. The gravity axis comes from the force entered on the same action.
Otherwise it comes from the explicit weight forces in the same load case
that are attached to a node or pipe with stored coordinates. Every one of
them needs a known direction in model axes, and they must share one axis
perpendicular to the couple. A local weight needs a valid local y reference
on its pipe unless it acts along the pipe. The current up can differ from
the one in use at entry and has no effect. A couple and all these weights
on one pipe can also share its local axes without local y, for a turn about
the pipe or a reflection normal to it. A weight attached to nothing, or to
a pipe missing an end or a coordinate, is left out and blocks nothing.

The transform must keep the gravity axis on its original line, because the
offset along gravity is unknown. When the weights do not settle the axis,
the editor accepts only a transform with the same answer for every possible
axis. For example, a half turn about the couple reverses it. The refusal
names the couple and a weight that needs completing. Complete that weight,
or enter the force at a known offset in place of the couple.

The requested motion and the differences between coordinates decide whether
an edit is accepted. The position of the model does not change the decision
unless the coordinates cannot hold the requested motion. Without local y,
the editor refuses an edit when rounding would turn the stored pipe by more
than 1e-6 rad from the requested direction. Enter local y or keep the pipe
nearer the origin. With local y, the new components use the stored
coordinates. An edit that leaves a pipe's stored ends unchanged leaves its
weights unchanged.

### Weights when any other edit turns a pipe

Moving a node, reconnecting a pipe, changing a component's ends and
changing local y can all turn the axes of a pipe. Each explicit weight on
that pipe keeps its force fixed in model axes. The editor rewrites its local
components in the same change, under the same author, and the receipt lists
the weight. Ordinary local loads keep their components and turn with the
pipe.

An eccentricity and the arm behind a weight couple belong to the pipe. When
the chord turns, they turn with it. The axes before and after that turn both
use the local y the pipe had. This applies to entries in local and model axes
alike, and to pipes outside the selection of a connected transform. A couple
follows the gravity rule above, so an edit that tilts its arm is refused. A new
local y only names the axes again. It moves neither end, and an entry in model axes stays as it is. That
holds on a bend too, although its arc then bows another way. The receipt
names each explicit weight with an offset or couple there under
`affected_loads`, as it does for a change to up.

An edit is refused when it needs a direction nobody has given. Enter local y
before turning a pipe that carries a local weight, or an offset or couple in
model axes. Local y cannot be removed while a weight uses it across the pipe.
The first valid local y gives earlier local components their direction, so
it leaves them as entered. When a reconnection needs a new local y because
the old one would lie along the pipe, a force can take both at once. For an
offset or a couple, change local y in an earlier edit.

Undo and redo work these corrections out again. A weight that relies on the
pipe's axes also ties two steps together. One enters, changes or deletes the
weight. The other sets the pipe's local y or ends, or moves a node it then ends
on. A note or a confirmation ties nothing. Such steps go back
and forward only in the order they were made. An undo or redo by itself that
would change that order is refused, and so is a whole request. The message
names the weight, the pipe and the steps to undo or redo first. When the
bounded search cannot give a complete order, it names a pair and says which
way to go. Undo obstructing steps from the newest back, then redo missing
earlier steps in order. Only the directions needed are shown. Undo from the
newest step is never refused for this reason.

A change of units alone leaves the position unchanged when all three
coordinates give exactly the same metres as the solver sees. History keeps
the units, author and origin as entered. No joining tolerance applies.

If a wind or seismic action needs a new direction on only part of its
exposure, the case keeps the original action on the other part and gains
one for the moved part. Partitioning removes exhausted lists and keeps
any explicit empty answer. The editor preserves unchanged values, sources,
notes and pending marks on both parts and on a frame or rod separated
from a shared input. Gravity stays opposite project up. An explicitly
entered added-weight axis follows the member.

A named axis or restraint plane must remain expressible in the records.
Reversing every axis of a one-way restraint reverses its sense. A mix
of signs needs more than one sense and is refused. The editor also
refuses an oblique named axis and a reversal of a positive constant
effort or spring preload without an explicit direction. A given
direction turns with the support. The connector checks run even when
the pivot leaves its endpoints fixed. A terminal located by position follows
its node even when the pressure region lies outside the selected run.

## Expansion joints

Create the straight span and the frames the joint uses. A frame or tie
rod is a separate record created with `create_joint_input`. A joint names
its span, two end frames and its own frame. Only one joint can replace a
span. Its end nodes must match the span in either order.

Enter the installed temperature, calibration, reference state, offsets,
reference motions and every work coefficient described in the
[model format](../model-records/MODEL.md). The rotation scale is one
radian. State the pressure model and hardware explicitly. An effective
area needs its basis and source. Explicit rods require a nonempty list
of rod identities. An untied joint omits the list.

The editor checks the individual fields of a standalone frame or rod.
When a joint uses them, the frame kernel checks the assembled axes,
coupled stiffness matrix, reference load and rods together. Even a
prestressed joint must have a representable reference load. A change
to a linked frame, rod or endpoint rechecks the assembly. An imported
component with a single endpoint has no chord to check. An unassigned
joint with both ends has a chord but no replacement span to assemble.
The check constructs the element without solving a load case.
Use `delete_joint_input` to remove an unused frame or rod.

## Adding an operation

A declaration carries one unique operation name, its description,
an effect and an example the test caller can exercise. Install its JSON
file beside the existing declarations. Discovery ignores Finder's
`.DS_Store` metadata. A malformed JSON declaration blocks the catalogue.
Discovery checks the example against the declared fields and their model
domains. The open document supplies the actual reference targets and
checks the relationships between records. The caller cannot supply a
replacement document, set an origin, write a kept attribute, or choose
an asset path. A second document validates its own entries on a private
copy. A provider must keep copies independent and do no file I/O in a
write or validation method.

A creation or deletion declaration can give one fixed record kind or
a nonempty list of distinct kinds. For a list, each call and the example
must name its choice in `record`. For a fixed kind, omit it. A provider
extending an existing call can instead declare a `default` and distinct
`alternatives`. A multi-record field edit can name a `default_record`
from its declared kinds for the same purpose.

For an edit that expands into existing model operations, pair an
`expand` declaration with a Rust module of the same stem in
`src/editor/expansion/`. The module submits a `Binding` with `module_path!()`,
the declaration bytes read as text with `include_str!` and a deterministic
resolver. Declare the allowed top-level keys of `run` in `fields`. Use
`ExpansionInput::decode` with the operation's own types for nested
objects and lists. The resolver reads the staged model and returns the
ordered selection and calls, with distinct change identities throughout
the batch. Name the non-selector run fields in `Expansion::retain`.
For a range, accept an ordered identity list or a selector such as
`{"kept":{"name":"TAG","text":"07 "}}` in `run.range`. Return one
`Selection::Record` per chosen identity in order. The editor checks the
identities and replaces the selection inputs with this list.
Calls to another expansion or to the rule pack are refused.

After adding or removing a pair, regenerate the compiler input from the
repository root with
`python3 -B product/crates/operations/expansion_stamp.py product/crates/operations/generated/expansion`.
It contains only a digest of the paired paths. The compiler discovers the
modules directly. The catalogue checks that the installed declarations
match the compiled bindings.

The example check builds a native test executable in a disposable copy
of the workspace. It adds and removes two sample declarations in both
orders, using clean and incremental Cargo builds. The executable discovers
the files at run time. It runs against a separate copy of the resources
with the source declarations unavailable. The check also exercises a
stale file, a repeated name and a missing example. It does not install
or exercise the desktop application.

## Historical comparison

All editing goes through the held editor. The earlier 0.9.0 operation
entry points, approval fields, author restrictions and blanket refusals
for supported run edits are gone. A caller cannot include a document in
an edit. The desktop obtains number text and shear modulus from this
native library through the application session. The window, history
and assistant tools use the same operation declarations.

## Where the checks live

- Model records own validation. An engineering document enters through
  [Model](../model-records/MODEL.md). Historical slot validation remains
  available for the earlier document reader.
- Result reading and on-demand model checks have no entry in this crate.
- The library provider, its two original classification predicates and
  its tests stay under [D-7](../../../execution/PRODUCT_STRUCTURE.md)
  until the libraries work takes them over.
- The transfer check obtains the 55 historical kinds directly from the
  five admission sites in Git. The native catalogue must include all 46
  retained kinds and omit the nine belonging to excluded records.
  Every product change selects the search for additional declarations.
  The search recognizes calls by their fields and examines both quoted
  names and bare identifiers. In a product-window step file a scripted
  edit can name an operation in the tool field of a call with its request,
  expected model revision, arguments and window observation. The search
  still examines the rest of the step, including the arguments. Ambiguous
  objects with repeated keys receive no such treatment.
  The earlier test matrices and load plans
  have been read as callers. That finding applies only to the original
  names in the exact files at their reviewed paths. A change to a file
  or a new name brings the relevant references back into the search.
- The [example check](../../checks/operation_examples.py) also builds the
  earlier editor and its original contract tests in a disposable export.
  Its comparison uses the existing fixtures and expected results. The
  native suites check the declared operations separately. They cover
  direct entry by both authors, stored values, preview, refusals and
  restoration from receipts. Historical output comparisons belong to
  the exported editor at the parent of the changeover.

From the repository root, run the native tests and check the history,
exclusions, library paths and resolved build graph with the project
Python environment and a full Git history.

```sh
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-operations
cargo test --locked --manifest-path product/Cargo.toml -p swbpipe-operations --all-features --all-targets
python3 -B -m unittest product.checks.operation_transfer product.checks.operation_examples
```
