import { useId } from "react";

export function Reading({label, text}: {label:string; text:string}) {
  const id = useId();
  return <div className="history-reading"><span id={id}>{label}</span><output aria-labelledby={id}>{text}</output></div>;
}
