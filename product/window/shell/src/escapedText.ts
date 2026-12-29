/** Quote the text and make controls that JSON leaves invisible explicit. */
export function escapedText(value: string) {
  return "(escaped) " + JSON.stringify(value).replace(/[\p{Default_Ignorable_Code_Point}\p{Cc}]/gu,
    c => c.split("").map(unit => "\\u" + unit.charCodeAt(0).toString(16).toUpperCase().padStart(4,"0")).join(""));
}
