# Opening a library file

`Library::open` reads the chosen path once. `Library::read` accepts a leaf
filename and the bytes already read by the native host. Neither entry takes
a project or edits a model. Each returns a snapshot that stays the same if
the file is changed or removed. Reopen it to read a new version.

A file is a UTF-8 JSON object. The record name is its ID within the file.
A file can mix all four kinds. This example uses invented quantities.

```json
{
  "version": "trial-7",
  "records": {
    "Finch": {
      "kind": "section",
      "values": {
        "outside_diameter": {"value": 138.5, "unit": "mm", "source": "Invented sketch D"},
        "wall_thickness": {"value": 0.25, "unit": "in", "source": "Invented gauge E"}
      }
    },
    "Plover": {
      "kind": "hanger",
      "family": "variable_spring_hanger",
      "values": {
        "spring_stiffness": {"value": 7100, "unit": "N/m", "dof": "UY", "source": "Invented rate M"},
        "variation_limit": {"value": 0.1875, "unit": "1", "source": "Invented limit N"}
      }
    }
  }
}
```

Supply a nonblank version label and one or more uniquely named records.
Names have no surrounding whitespace. A record supplies one or more
quantities. Each needs its own finite number, compatible unit and nonblank
source note. The reader preserves the entered units and notes. It neither
converts quantities nor supplies missing fields.

The file name and decoded version must be free of NUL characters so
that the project can identify the source. A NUL in a record name
excludes only that record. The diagnostic keeps the original name.
Source notes may contain NUL. In JSON, `"\u0000"` decodes to one NUL
and `"\\u0000"` decodes to six literal characters.

- For `material` and `section`, use quantity fields of the corresponding
  [model record](../model-records/schemas/records.json).
- For `component`, give the model record type in `family` and use its
  quantity fields. Supported families are bend, branch, tee, valve, flange,
  reducer, rigid, expansion_joint, intensification, olet, instrument and cap.
- For `hanger`, the [embedded schema](hanger.schema.yaml) lists the families
  and the unit dimension of each hardware field. The allowed variation in
  load is a nonnegative fraction with unit `1`. Other hardware quantities
  are positive. Give both working load limits in the same unit, with the
  minimum below the maximum, or leave both out.
  A `spring_stiffness` quantity must include its supplied `dof` (`UX`, `UY`
  or `UZ`). Its source covers the rate and axis together. No other quantity
  accepts a `dof`. This describes the hardware and leaves placement open.
  A record without the spring rate and axis, working range or travel can
  still supply a stated criterion for inspection. The reader makes no
  selection and supplies none of the missing data.

A file error names the file. A record error appears in `unreadable()` under
the record name and excludes the entire record from `records()`. Other
readable records remain available. Duplicate record names make the file
ambiguous and fail the open. A successful read checks the data supplied.
It does not establish that the data suffice for application or sizing.

For a readable record, `origin(name)` gives the model's library origin.
This holds the leaf filename, version label, lowercase SHA-256 of the
original file bytes including whitespace, and record ID. The folder plays
no part in it. The source note on each quantity stays separate.
