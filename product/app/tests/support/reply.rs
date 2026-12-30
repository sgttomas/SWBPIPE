//! A scripted worker returning a supplied frame over the ordinary worker protocol.
use serde_json::json;
use std::process::Command;
use swbpipe_solve_process::WorkerLauncher;

pub(super) struct Reply;
impl WorkerLauncher for Reply {
    fn command(&self) -> std::io::Result<Command> {
        let mut cmd = Command::new("/usr/bin/python3");
        cmd.env_clear().args([
            "-I",
            "-S",
            "-c",
            r#"
import struct,sys,os
source=sys.stdin.buffer
request=struct.unpack('<4s6Q',source.read(52))
revision=request[-1]
payload=source.read(request[-2])
if 'CHECK_INPUT' in os.environ:
    assert payload == os.environ['CHECK_INPUT'].encode()
    assert revision == 17
os.write(1,struct.pack('<4s3Q',b'RDY!',0,0,revision))
assert struct.unpack('<4s3Q',source.read(28))==(b'STRT',0,0,revision)
frame=struct.pack('<8sIIQI4s',b'SWBROW02',0,8,32,2,b'{}')
action=sys.argv[1] if len(sys.argv)>1 else 'empty'
if action!='empty':
    import json
    frame=bytes(json.loads(sys.argv[2]))
if action=='refuse':
    reason=b'publication refused'
    os.write(1,struct.pack('<4s3Q',b'FAIL',len(reason),0,0)+reason)
    sys.exit(0)
if action=='damaged': frame=frame[:-1]
if action=='corrupt':
    assert frame.count(b'{}')==1
    frame=frame.replace(b'{}',b'\xff}')
size=request[2]+1 if action=='oversize' else len(frame)
if action=='truncated': frame=frame[:-1]
if action=='revision': revision+=1
if action=='trailing': frame+=b'!'
os.write(1,struct.pack('<4s3Q',b'RSLT',size,0,revision)+frame)
"#,
        ]);
        Ok(cmd)
    }
}

pub(super) struct Answer(pub(super) Vec<u8>);

impl WorkerLauncher for Answer {
    fn command(&self) -> std::io::Result<Command> {
        let mut command = Reply.command()?;
        command.arg("valid").arg(json!(self.0).to_string());
        Ok(command)
    }
}
