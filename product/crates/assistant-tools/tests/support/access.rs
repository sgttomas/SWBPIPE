//! Run only the requests supplied by the checker. It owns the unopened files and their contents.
use super::{Client, LiveHost, Path, build, packet, prepared, properties, solve};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    operations: bool,
    solved: bool,
    calls: Vec<(String, Value)>,
}

pub async fn unopened() {
    let input: Batch = serde_json::from_reader(std::io::stdin().lock()).unwrap();
    let session = if input.operations {
        prepared::prepared()
    } else {
        properties()
    };
    let host = LiveHost::start(session.clone(), "file-boundary", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let solved = input.solved.then(|| {
        build(&mut client, &session);
        solve(&session, &mut client).0
    });
    let mut replies = vec![];
    let control = |client: &mut Client| {
        let (rev, model) = session.current();
        let answer = client.call("read_model", packet("control", rev, json!({})));
        assert_eq!(answer["revision"], rev);
        assert_eq!(answer["state"], model.state_id());
        answer
    };
    let before = control(&mut client);
    for (name, mut request) in input.calls {
        let (rev, original) = session.current();
        if let Some(args) = request.get_mut("arguments") {
            if args.get("revision").is_some() {
                args["revision"] = json!(rev);
            }
            if args["solve"] == "current-solve" {
                args["solve"] = json!(solved.as_ref().unwrap());
            }
            request["expected"] = json!({"model":rev});
        }
        let reply = client.raw(&name, &request.to_string());
        assert!(
            reply["ok"].is_string() || reply["refused"] == true,
            "{name}: {reply}"
        );
        replies.push(reply);
        // Why: A label edit can succeed with the supplied name and change the specimen for the next call.
        let current = session.current().0;
        if input.operations && current != rev {
            client.call("undo", packet("restore", current, json!({})));
            assert_eq!(session.current().1.stored(), original.stored(), "{name}");
        }
    }
    let after = control(&mut client);
    assert_eq!(host.last_refusal(), None);
    host.close("Finished file arguments").await.unwrap();
    println!(
        "{}",
        json!({"before":before,"after":after,"replies":replies})
    );
}

pub async fn opened(path: &Path) {
    let session = super::opened(path);
    let host = LiveHost::start(session.clone(), "opened", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let revision = session.current().0;
    let model = client.call("read_model", packet("opened", revision, json!({})));
    let (job, _) = solve(&session, &mut client);
    let args = json!({"solve":job,"revision":revision});
    let view = client.call("read_solved_view", packet("solved", revision, args));
    // Why: An unfiltered reading cannot take the case name from its input.
    let results = client.call(
        "read_result_page",
        packet(
            "values",
            revision,
            json!({"solve":job,"revision":revision,"query":{"offset":0,"limit":128}}),
        ),
    );
    assert_eq!(host.last_refusal(), None);
    host.close("Finished open control").await.unwrap();
    println!(
        "{}",
        json!({"model":model,"solve":job,"view":view,"results":results})
    );
}
