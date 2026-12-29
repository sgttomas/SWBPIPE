import {useId, useState} from "react";
import {sourceText, type TableRow} from "@swbpipe/tables";

const elements = new Set(["pipe","bend","tee","branch","reducer","valve","flange","expansion_joint",
  "rigid","olet","instrument","cap","unclassified"]);

export function elementIds(records: readonly TableRow[]) {
  return records.filter(row => elements.has(row.kind)).map(row => row.id);
}

// Why: Option text collapses whitespace. Escape invisible separators and literal lookalikes only for display.
export function identityLabel(id: string) {
  if (!["Choose…","Choose a wind load…","None","Empty list","Not entered"].includes(id) &&
      !/["\\]|^ | $|  |[^\S ]|[\p{Cc}\p{Default_Ignorable_Code_Point}]/u.test(id)) return id;
  return JSON.stringify(id).replace(/[\p{Z}\p{Cc}\p{Default_Ignorable_Code_Point}]/gu, char =>
    char.split("").map(unit => "\\u" + unit.charCodeAt(0).toString(16).padStart(4,"0")).join(""));
}

// Why: IF-02 rejects outer Unicode White_Space. JavaScript trim also strips legal U+FEFF identities.
export function identityValue(id: FormDataEntryValue | null) {
  if (typeof id !== "string" || !id || /^\p{White_Space}|\p{White_Space}$/u.test(id)) {
    throw Error("Choose an identity in every row without leading or trailing whitespace.");
  }
  return id;
}

export function orderedTargets(data: FormData, field: string) {
  const ids = data.getAll(field).map(identityValue);
  if (!ids.length) throw Error("Choose at least one identity.");
  if (new Set(ids).size !== ids.length) throw Error("Choose each identity only once.");
  return ids;
}

export function OrderedTargets({field, label, noun, options, selected, optional, allowTyping}: {
  field: string; label: string; noun: string; options: string[]; selected?: string; optional?: boolean; allowTyping?: boolean;
}) {
  const [ids,setIds] = useState([""]);
  const [typing,setTyping] = useState(false);
  const count = useId();
  const chosen = ids.filter(Boolean);
  return <div>
    <span id={count}>Selected {noun}s</span>{" "}<output aria-labelledby={count}>{chosen.length}</output>
    {ids.map((id,index) => {
      const title = index ? label + " " + (index+1) : label;
      const control = {
        name:field, "aria-label":title, value:id, required:!optional || ids.length > 1,
        onChange:(event: React.ChangeEvent<HTMLSelectElement | HTMLTextAreaElement>) =>
          setIds(ids.map((value,i) => i === index ? event.currentTarget.value : value))
      };
      return <div key={index} className="entry-field">
        <label>{title}
          {typing ? <textarea rows={1} {...control}/> : <select {...control}>
            <option value="">Choose…</option>
            {options.filter(item => item === id || !chosen.includes(item)).map(item =>
              <option key={item} value={item}>{identityLabel(item)}</option>)}
          </select>}
          {typing && id && <small>Member ID · {identityLabel(id)}</small>}
        </label>
        {(id || ids.length > 1) && <button type="button"
          onClick={() => setIds(ids.length === 1 ? [""] : ids.filter((_,i) => i !== index))}>
          Remove {noun} {index+1}
        </button>}
      </div>;
    })}
    {allowTyping && ids.length === 1 && !ids[0] &&
      <button type="button" onClick={() => setTyping(!typing)}>{typing ? "Choose from members" : "Enter member ID"}</button>}
    {chosen.length === ids.length && (typing || chosen.length < options.length) &&
      <button type="button" onClick={() => setIds([...ids,""])}>Add {noun}</button>}
    {selected && ids.slice(0,-1).every(Boolean) && options.includes(selected) && !chosen.includes(selected) &&
      <button type="button" onClick={() => setIds([...chosen,selected])}>Add selected pipe {identityLabel(selected)}</button>}
  </div>;
}

export function StoredTargets({row, field}: {row: TableRow; field: "elements" | "spans"}) {
  const key = useId();
  const cell = row.fields[field];
  const entry = cell?.entered;
  const ids: string[] = Array.isArray(entry?.value) ? entry.value : [];
  const noun = field === "elements" ? "Element" : "Span";
  const prefix = identityLabel(row.id) + " · " + noun;
  return <dl className="entry-values">
    <div><dt id={key}>{prefix} count</dt><dd><output aria-labelledby={key}>{ids.length}</output></dd></div>
    {ids.length === 0 && <div><dt id={key+"-empty"}>{prefix}s</dt>
      <dd><output aria-labelledby={key+"-empty"}>{entry ? "Empty list" : "Not entered"}</output></dd>
    </div>}
    {ids.map((id,index) => <div key={index}>
      <dt id={key+index}>{prefix}{ids.length === 1 ? "s" : " " + (index+1)}</dt>
      <dd><output aria-labelledby={key+index}>{identityLabel(id)}</output></dd>
    </div>)}
    {entry && <div><dt id={key+"-source"}>{prefix}s source</dt>
      <dd><output aria-labelledby={key+"-source"}>{entry.source.pending && <strong>Pending · </strong>}{sourceText(entry.source)}</output></dd>
    </div>}
    {Array.isArray(cell?.offered) && <div><dt>Offered · {noun}s</dt>
      <dd><ol>{cell.offered.map((id,index) => <li key={index}>{identityLabel(id)}</li>)}</ol></dd>
    </div>}
  </dl>;
}
