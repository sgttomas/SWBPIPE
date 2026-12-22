import type { NativeGeometry } from "@swbpipe/app";
import type { TableRow } from "@swbpipe/tables";
import type { Session, Snapshot } from "../../session.js";

export type Reading = {
  revision: number;
  state: string;
  geometry: NativeGeometry;
  document: {project: TableRow; records: readonly TableRow[]};
};

export async function read(session: Session, view: NonNullable<Snapshot["view"]>) {
  const reply = await session.send("read_model","{}",{model:view.revision}) as Reading;
  if (reply.revision !== view.revision || reply.state !== view.state || reply.geometry.revision !== view.revision) {
    throw Error("The model changed while reading its records.");
  }
  return reply;
}

export type SendEdit = (command: string, argumentsText: string) => Promise<void>;
