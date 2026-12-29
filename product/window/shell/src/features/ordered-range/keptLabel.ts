// Why: An option collapses runs of spaces. Quote literal backslashes before escaping invisible text.
function quoted(value:string) {
  return JSON.stringify(value).replace(/ +|[\p{White_Space}\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}]/gu,run=>{
    if (run===" " && value!==" ") return run;
    return run.split("").map(unit=>"\\u"+unit.charCodeAt(0).toString(16).padStart(4,"0")).join("");
  });
}

export function keptKey(name:string) {
  return /^[A-Za-z0-9_.-]+$/.test(name) ? name : quoted(name);
}

export function keptLabel(name:string,text:string,quoteKey=false) {
  return (quoteKey ? quoted(name) : keptKey(name))+" = "+quoted(text);
}
