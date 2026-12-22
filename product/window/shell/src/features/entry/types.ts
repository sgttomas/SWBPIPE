import type {ComponentType} from "react";
import type {SelectionKey} from "@swbpipe/app";
import type {TableRow} from "@swbpipe/tables";
import type {Session} from "../../session.js";

export type Change = {
  operation: string;
  arguments: Record<string, unknown>;
};

export type EntryProps = {
  revision: number;
  project: TableRow;
  records: readonly TableRow[];
  selected?: SelectionKey;
  offered: Session["offered"];
  read: (name: string, args: Record<string, unknown>) => Promise<unknown>;
};

export type Entry = {
  title: string;
  content: ComponentType<EntryProps>;
};
