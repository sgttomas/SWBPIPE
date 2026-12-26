use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::OnceLock;
use swbpipe_app::{Capabilities, Desktop, Session, SolveJobRegistry, blank};
use swbpipe_assistant_tools::LiveHost;

pub trait OperationNames {
    fn operation(&self, name: &str) -> &str;
}

impl OperationNames for BTreeMap<String, Value> {
    fn operation(&self, name: &str) -> &str {
        let (key, entry) = self.get_key_value(name).expect("installed operation");
        assert_eq!(entry["name"], name);
        assert!(entry["operation"].is_object(), "{name}");
        assert_eq!(entry["layers"], json!(["window", "assistant"]));
        key
    }
}

pub fn desktop() -> Desktop {
    static LIST: OnceLock<Capabilities> = OnceLock::new();
    let list = LIST.get_or_init(|| Capabilities::installed().unwrap());
    Session::open(
        list,
        blank(),
        swbpipe_app::WorkingPack::default(),
        Default::default(),
        SolveJobRegistry::native().unwrap(),
        Default::default(),
    )
    .unwrap()
}

pub fn packet(id: &str, model: u64, args: Value) -> Value {
    json!({"id":id,"request":"trial","expected":{"model":model},"arguments":args})
}

pub struct Client {
    task: Child,
    output: BufReader<ChildStdout>,
    pub examples: BTreeMap<String, Value>,
}

impl Client {
    pub fn connect(tools: &LiveHost) -> Self {
        Self::with_node(tools, "node")
    }

    pub fn with_node(tools: &LiveHost, executable: &str) -> Self {
        let mut task = Command::new(executable)
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/support/test-client.mjs"
            ))
            .env_clear()
            .envs(
                ["PATH", "HOME", "CFFIXED_USER_HOME", "TMPDIR"]
                    .into_iter()
                    .filter_map(|key| std::env::var_os(key).map(|value| (key, value))),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(task.stdout.take().unwrap());
        let mut client = Self {
            task,
            output,
            examples: BTreeMap::new(),
        };
        let endpoint = tools.endpoint();
        let [server] = endpoint.servers() else {
            panic!("Expected one SWBPIPE namespace")
        };
        assert_eq!(server.name(), "swbpipe");
        client.write(json!({"url":server.url(),"secret":endpoint.authorization().strip_prefix("Bearer ").unwrap()}));
        client
    }
    fn write(&mut self, input: Value) {
        writeln!(self.task.stdin.as_mut().unwrap(), "{input}").unwrap();
    }
    pub fn send(&mut self, input: Value) -> Value {
        self.write(input);
        let mut reply = String::new();
        assert_ne!(self.output.read_line(&mut reply).unwrap(), 0);
        serde_json::from_str(&reply).unwrap()
    }
    pub fn raw(&mut self, name: &str, raw: &str) -> Value {
        self.send(json!({"name":name,"raw":raw}))
    }
    pub fn call(&mut self, name: &str, request: Value) -> Value {
        let reply = self.raw(name, &request.to_string());
        assert!(reply.get("error").is_none(), "{name}: {}", reply["error"]);
        let answer = serde_json::from_str(reply["ok"].as_str().unwrap()).unwrap();
        self.examples
            .entry(name.into())
            .or_insert_with(|| request["arguments"].clone());
        answer
    }
    pub fn refused(&mut self, name: &str, input: Value) {
        let reply = self.raw(name, &input.to_string());
        assert!(
            reply["error"].is_string() && reply.get("ok").is_none(),
            "{name}"
        );
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.task.stdin.take();
        self.task.wait().unwrap();
    }
}

/// The list the host publishes must equal what a client discovers, descriptions and inputs included.
pub fn assert_published(host: &LiveHost, discovered: &Value) {
    assert_eq!(numeric_values(&host.catalogue()["tools"]), numeric_values(discovered));
}

// Why: Stored quantities spell integral binary64 values without a decimal point.
pub fn numeric_values(value: &Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(a) => a.iter().map(numeric_values).collect(),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (k.clone(), numeric_values(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}
