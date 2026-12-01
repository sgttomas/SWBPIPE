import { describe, expect, it } from "vitest";
import { makeRichIntent } from "../rich-authoring/formSupport";
import { SUPPORT_HANGER_WRITE_REFUSED_TEXT } from "../hanger-selection/hangerSelection";
import { queuesAgainAfterReopen, requeueStoredRecord } from "./storedRecordRequeue";

// The one rule for queueing a stored record again (DEL-07-11 REQ-002, AC-002): the guard's words
// about what a save keeps read the same rule the reopen applies.

const coordinate = {
  operation_id: "op:node-y", operation_kind: "modify", operation_status: "proposed", author_type: "user",
  source: { source_ref: "desktop-editor:1", source_channel: "local_desktop_preview", source_role: "gui_editor" },
  target: { object_type: "Node", ref: "node:A" },
  change: { change_id: "change:node-y", change_kind: "set_field", field_label: "Y", field_path: "position.y", before: "0", after: "0.5", unit: "m" }
};

describe("queueing a stored record again after reopening", () => {
  it("queues an ordinary coordinate change of the person's again", () => {
    expect(queuesAgainAfterReopen(coordinate)).toBe(true);
  });

  it("refuses a record of the person's that writes a value only they enter (a SIF), whose value must be entered again", () => {
    const sif = makeRichIntent({ object_type: "Component", ref: "component:C-1" }, "set_field", "modifiers.sif_user_value.value", "TBD", 1.5, "Bend SIF");
    expect(queuesAgainAfterReopen(sif)).toBe(false);
    expect(requeueStoredRecord(sif, 0)).toEqual({ refused: expect.stringContaining("Enter the value again") });
  });

  it("refuses a record that writes a support's hanger selection, whatever its labels say", () => {
    const hanger = {
      ...coordinate, operation_id: "op:hanger",
      target: { object_type: "Support", ref: "support:A" },
      change: { ...coordinate.change, change_id: "change:hanger", change_kind: "update_support", field_label: "Note", field_path: "configuration", before: "{}", after: JSON.stringify({ id: "support:A", hanger: { family: "variable_spring" } }), unit: "none" }
    };
    expect(requeueStoredRecord(hanger, 0)).toEqual({ refused: SUPPORT_HANGER_WRITE_REFUSED_TEXT });
    expect(queuesAgainAfterReopen(hanger)).toBe(false);
  });
});
