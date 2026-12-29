import type { Session } from "../../session.js";
import { checked, type Library, type Row } from "./LibraryReading.js";

export type Copy = {
  instance: string;
  content_sha256: string;
  records: number;
  unreadable: number;
};

export function requireReply(valid: unknown): asserts valid {
  if (!valid) throw Error("Incomplete library response. Refresh the open copies.");
}

export function instanceId(value: unknown): value is string {
  return typeof value === "string" && /^[a-f0-9]{32}$/.test(value);
}

export function reader(session: Session, revision: number, current: ()=>boolean) {
  async function query(args: object) {
    const reply = await session.send("read_open_library",JSON.stringify({query:args}),{model:revision});
    if (!current()) throw Error("The library selection changed.");
    return reply;
  }

  async function discover() {
    const copies = new Map<string,Copy>();
    let after: string | undefined;
    do {
      const item = await query({after}) as (Copy & {next:string|null}) | null;
      // Why: The last copy can be released after the previous page advertised a successor.
      if (item === null) break;
      requireReply(item && instanceId(item.instance) && !copies.has(item.instance)
        && typeof item.content_sha256==="string" && /^[a-f0-9]{64}$/.test(item.content_sha256)
        && Number.isSafeInteger(item.records) && item.records>0
        && Number.isSafeInteger(item.unreadable) && item.unreadable>=0
        && (item.next===null || item.next===item.instance));
      copies.set(item.instance,item);
      after = item.next ?? undefined;
    } while (after);
    return copies;
  }

  async function pages(instance: string, record?: string) {
    let offset = 0;
    const parts: string[] = [];
    for (;;) {
      const page = await query({instance,record,offset}) as {instance:string; offset:number; text:string; next:number|null};
      requireReply(page && page.instance===instance && page.offset===offset && typeof page.text==="string" && page.text.length);
      parts.push(page.text);
      if (page.next===null) return JSON.parse(parts.join(""));
      // Why: Native offsets count UTF-8 bytes. WebKit string lengths count UTF-16 code units.
      offset += new TextEncoder().encode(page.text).length;
      requireReply(page.next===offset);
    }
  }

  // Why: Commands can release a copy between discovery and delivery of the last page.
  async function confirm(instance: string) {
    const live = await query({instance,offset:0}) as {instance:string; offset:number};
    requireReply(live && live.instance===instance && live.offset===0);
  }

  async function contents(copy: Copy) {
    const raw = await pages(copy.instance);
    const file = checked(raw);
    requireReply(raw.instance===copy.instance && file.content_sha256===copy.content_sha256 &&
      file.records.length===copy.records && file.unreadable.length===copy.unreadable);
    await confirm(copy.instance);
    return file;
  }

  async function read(instance: string, file: Library, record: string): Promise<Row> {
    const row = await pages(instance,record);
    checked({...file,records:[row]});
    requireReply(row.name===record);
    await confirm(instance);
    return row;
  }

  return { discover, contents, read };
}
