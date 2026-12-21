import {createInterface} from "node:readline";
import {callTool} from "../../../../checks/real-window/client.mjs";

const lines = createInterface({input:process.stdin,crlfDelay:Infinity});
let connection;
for await (const line of lines) {
  if (!connection) {
    connection=JSON.parse(line);
    continue;
  }
  try {
    const command=JSON.parse(line);
    if (command.list) {
      const result=await callTool({...connection,list:true});
      console.log(JSON.stringify({ok:result.tools}));
      continue;
    }
    const name=command.name;
    const args=JSON.parse(command.raw,(_key,value,context)=>
      typeof value==="number" ? JSON.rawJSON(context.source) : value);
    const invoke=async payload=>{
      const reply=await callTool({...connection,name,args:payload});
      if (reply.content?.length!==1 || reply.content[0].type!=="text") throw Error("Expected one text reply");
      const text=reply.content[0].text;
      if (reply.isError) throw Object.assign(Error(text), {refused:true});
      return text;
    };
    const first=await invoke(args);
    let page=JSON.parse(first)?.swbpipe_page;
    if (!page || command.first) {
      console.log(JSON.stringify({ok:first,pages:1}));
      continue;
    }
    const parts=[];
    for (;;) {
      if (typeof page.text!=="string" || !page.text.length) throw Error("Missing page content");
      parts.push(page.text);
      if (page.next===null) break;
      if (typeof page.next!=="string" || !page.next.length) throw Error("Missing cursor");
      page=JSON.parse(await invoke({next:page.next})).swbpipe_page;
    }
    console.log(JSON.stringify({ok:parts.join(""),pages:parts.length}));
  } catch (error) {
    console.log(JSON.stringify({error:String(error.message),refused:error.refused===true}));
  }
}
