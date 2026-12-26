import { useEffect, useState } from "react";
import type { Session } from "../../session.js";

type Source = Readonly<{ author: string; pending: boolean; confirmation?: { by: string } }>;
type WorkingPack = Readonly<{
  content?: { value_slots?: readonly { slot_id: string; supplied_value?: { value: number; unit_ref: string } }[] };
  text?: Source;
  limits: Record<string, Source>;
}>;
type Draft = Readonly<{ revision: number; document: WorkingPack }>;

// Why: An edit can need attention even before the first solve or while a draft is incomplete.
export function PackChanges({ session, revision }: { session: Session; revision?: number }) {
  const [draft, setDraft] = useState<Draft>();
  const [failure, setFailure] = useState("");
  const [saving, setSaving] = useState(false);
  useEffect(() => {
    let obsolete = false;
    setFailure("");
    if (session.offered.has("read_pack")) {
      session.send("read_pack", "{}").then(value => {
        if (!obsolete) setDraft(value as Draft);
      }, reason => { if (!obsolete) setFailure(String(reason)); });
    }
    return () => { obsolete = true; };
  }, [session, revision]);
  const pack = draft?.revision === revision ? draft?.document : undefined;
  const confirm = async (name: string, target: string) => {
    setSaving(true);
    try {
      await session.send(name, JSON.stringify({ target, values: { confirm: true } }), { pack: revision });
    } catch (error) {
      setFailure(String(error));
    } finally {
      setSaving(false);
    }
  };
  const mark = (source: Source | undefined, title: string, field: string, target: string) => {
    if (source?.author !== "assistant") return null;
    const commands = [...session.offered].filter(([, entry]) => {
      const edit = entry.operation as { action?: string; fields?: string[] } | undefined;
      return edit?.action === "other" && edit.fields?.includes(field) && edit.fields.includes("confirm");
    });
    return <div key={field + target} className="ratio-controls">
      <span>{title} · Entered by assistant · {source.pending ? "Pending" : "Confirmed by you"}</span>
      {source.pending && commands.length === 1 && <button type="button" disabled={saving}
        onClick={() => confirm(commands[0][0], target)}>Confirm {title}</button>}
    </div>;
  };
  return <>
    {failure && <p role="alert">{failure}</p>}
    {pack?.content && <>
      <details><summary>Working pack · revision {revision}</summary><pre>{JSON.stringify(pack.content, null, 2)}</pre></details>
      {mark(pack.text, "pack text", "text", "rule_pack")}
      {Object.entries(pack.limits).map(([slot, source]) => {
        const slots = pack.content?.value_slots;
        const amount = Array.isArray(slots) && slots.find(item => item?.slot_id === slot)?.supplied_value;
        return mark(source, "limit " + slot + (amount ? " · " + amount.value + " " + amount.unit_ref : ""), "limit", slot);
      })}
    </>}
  </>;
}
