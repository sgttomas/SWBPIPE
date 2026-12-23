import {useEffect, useRef, useState} from "react";
import {commitRow,LayoutRefusal} from "./runSheetBatch.js";
import {changeOffset,planOffset,type Offset} from "./offset.js";
import {assignRowNumber,DEFAULT_NUMBERING,type Key,type RunSheetHost,type RunSheetNumbering,type Sheet} from "./runSheetModel.js";
import {newRow,newSupport} from "./runSheetView.js";
import type {Typed} from "./runSheetLedger.js";

export type Draft = {revision:number; rows:Sheet["document"]["records"]; input:Typed; proposed:Typed} &
  ({placement:boolean; offset?:never} | {placement?:never; offset:Offset});

export async function readSheet(host:RunSheetHost, revision:number) {
  const result=await host.send("read_model","{}",{model:revision}) as Sheet;
  if (result.revision!==revision || result.geometry.revision!==revision) {
    throw Error("The layout and geometry revisions differ.");
  }
  return result;
}

export function useRunSheetStore(host:RunSheetHost, revision:number, select:(key:Key)=>void) {
  const [sheet,setSheet]=useState<Sheet>();
  const [loadError,setLoadError]=useState<unknown>();
  const [problem,setProblem]=useState<string>();
  const [draft,setDraft]=useState<Draft>();
  const [numbering,setNumbering]=useState<RunSheetNumbering>(DEFAULT_NUMBERING);
  const [last,setLast]=useState<number>();
  const [refused,setRefused]=useState(false);
  const [busy,setBusy]=useState(false);
  const pending=useRef(false);
  useEffect(()=>{
    let active=true;
    setLoadError(undefined);
    async function read() {
      try {
        const view=await readSheet(host,revision);
        if (active) setSheet(view);
      } catch (error) {
        if (active) throw error;
      }
    }
    void read().catch(setLoadError);
    return ()=>{ active=false; };
  },[host,revision]);
  const current = sheet?.revision===revision ? sheet : undefined;
  const stale = !!draft && draft.revision!==revision;
  const loadingFailure=loadError===undefined ? undefined : String(loadError);
  const cancel=()=>{setRefused(false);setDraft(undefined);setProblem(undefined);};
  const begin=(placement:boolean,selected?:Key) => {
    if (!current) return;
    setProblem(undefined);
    try {
      const rows=current.document.records;
      if (placement) {
        setDraft({placement,revision,rows,input:{},proposed:newSupport(selected)});
        return;
      }
      const n=assignRowNumber(rows,numbering,last);
      setDraft({placement,revision,rows,input:{},proposed:newRow(current,n,numbering)});
      setLast(n);
    } catch (error) { setProblem(String(error)); }
  };
  const beginOffset = (id:string) => {
    if (!current) return;
    setProblem(undefined);
    try {
      const offset=planOffset(current,id);
      setDraft({revision,rows:current.document.records,input:{},proposed:{},offset});
    } catch (error) { setProblem(String(error)); }
  };
  const commit = async () => {
    if (pending.current) return;
    if (!draft) return;
    if (!current) return;
    if (stale) return;
    setRefused(false);
    pending.current=true;
    setBusy(true);
    setProblem(undefined);
    try {
      const key = draft.offset ? await changeOffset(host,current,draft.offset,draft.input) :
        await commitRow(host,current,{...draft.proposed,...draft.input},draft.placement);
      cancel();
      select(key);
    } catch(error) {
      setRefused(error instanceof LayoutRefusal);
      setProblem(error instanceof LayoutRefusal ? error.message : String(error));
    } finally {
      pending.current=false;
      setBusy(false);
    }
  };
  return {sheet:current,busy,stale,refused:refused && !stale && !!draft,loadingFailure,draft,begin,beginOffset,commit,cancel,setDraft,last,numbering,setNumbering,
    problem:current && stale && !busy ? "The model changed. Cancel this row and begin again." : problem};
}
export type Store = ReturnType<typeof useRunSheetStore>;
