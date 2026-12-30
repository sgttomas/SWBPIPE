// Why: Option text collapses whitespace. Escape invisible separators and literal lookalikes only for display.
export function formatIdentity(id: string, reserved: readonly string[]) {
  if (!reserved.includes(id) &&
      !/["\\]|^ | $|  |[^\S ]|[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}]/u.test(id)) return id;
  return JSON.stringify(id).replace(/[\p{Z}\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}]/gu, char =>
    char.split("").map(unit => "\\u" + unit.charCodeAt(0).toString(16).padStart(4,"0")).join(""));
}

export function identityLabel(id: string) {
  return formatIdentity(id, ["Choose…","Choose a wind load…","None","Empty list","Not entered"]);
}

export function listIdentityLabel(id: string, sentinel?: string) {
  const label = identityLabel(id);
  return label === id && (id.includes(", ") || id === sentinel) ? JSON.stringify(id) : label;
}

// Why: IF-02 rejects outer Unicode White_Space. JavaScript trim also strips legal U+FEFF identities.
export function identityValue(id: FormDataEntryValue | null) {
  if (typeof id !== "string" || !id || /^\p{White_Space}|\p{White_Space}$/u.test(id)) {
    throw Error("Choose an identity in every row without leading or trailing whitespace.");
  }
  return id;
}

export function recordLabel(id: string, prompt: string) {
  return id === prompt ? JSON.stringify(id) : identityLabel(id);
}

export function RecordOptions({ids, prompt = "Choose…"}: {ids: readonly string[]; prompt?: string}) {
  return <>
    <option value="">{prompt}</option>
    {ids.map(id => <option key={id} value={id}>{recordLabel(id,prompt)}</option>)}
  </>;
}
