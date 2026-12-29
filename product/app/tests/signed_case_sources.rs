//! A signed combination is a model input. Its terms belong to the revision that was solved.
pub mod support;
use std::time::Duration;
use support::*;

const REACTION: &str = "support_reaction_component_v2";

fn study() -> Value {
    let mut build = construction();
    let mut load = step(
        "create_primitive_load",
        "return-force",
        json!({"node":"tip","axes":"model","force_y":q(-750.,"N")}),
    );
    load["arguments"]["case"] = json!("return");
    build["arguments"]["changes"]
        .as_array_mut()
        .unwrap()
        .extend([
            step(
                "create_load_case",
                "return",
                json!({"category":"Return","loads":[],"pressure_regions":[]}),
            ),
            load,
            step(
                "create_combination",
                "difference",
                json!({"method":"algebraic"}),
            ),
            step(
                "create_combination_term",
                "first",
                json!({"combination":"difference","operand":"case","factor":q(1.,"1")}),
            ),
            step(
                "create_combination_term",
                "second",
                json!({"combination":"difference","operand":"return","factor":q(-1.,"1")}),
            ),
        ]);
    build
}

fn solve(s: &Session<'_, ()>, who: Option<&Assistant<'_, ()>>, rev: u64) -> String {
    let events = s.subscribe();
    let started = command(
        s,
        who,
        "solve",
        &request(json!({"mode":"sparse_interactive"}), rev),
    )
    .unwrap();
    let id = started["job_id"].as_str().unwrap();
    loop {
        let event = wait_for_job(s, id, &events, Duration::from_secs(30));
        if event["event"] == "outcome" {
            assert_eq!(event["revision"], rev);
            assert_eq!(event["report"]["job_id"], id);
            assert_eq!(event["report"]["state"], "completed", "{event}");
            return id.to_owned();
        }
        assert_eq!(event["event"], "progress");
    }
}

fn check_terms(model: &Model, creator: Author, editor: Author, second: f64) {
    let source = |author: Author| match author {
        Author::Person => json!({"author":"person","origin":{"kind":"entered"},"pending":false}),
        Author::Assistant => {
            json!({"author":"assistant","origin":{"kind":"entered_by_assistant"},"pending":true})
        }
    };
    assert_eq!(
        model.get("difference").unwrap().text("method"),
        Some("algebraic")
    );
    for (id, case, factor, author) in [
        ("first", "case", 1., creator),
        ("second", "return", second, editor),
    ] {
        let term = model.get(id).unwrap();
        assert_eq!(term.text("combination"), Some("difference"));
        assert_eq!(
            json!(term.fields["operand"].entered),
            json!({"value":case,"source":source(creator)})
        );
        assert_eq!(
            json!(term.fields["factor"].entered),
            json!({"value":q(factor,"1"),"source":source(author)})
        );
    }
}

// Why: The two solves have the same primitive loads. Only the saved terms distinguish their inputs.
fn inspect(s: &Session<'_, ()>, host: &Assistant<'_, ()>, job: &str, rev: u64, model: &Model) {
    let now = s.current().0;
    let identity = json!({"solve":job,"revision":rev,"state":model.state_id()});
    for who in [None, Some(host)] {
        let read = |name: &str, mut args: Value| {
            args["solve"] = json!(job);
            args["revision"] = json!(rev);
            let response = command(s, who, name, &request(args, now)).unwrap();
            assert_eq!(response["current"], now == rev, "{name} {response}");
            response
        };
        let snapshot = read("read_solved_view", json!({}));
        assert_eq!(snapshot["solve"], job);
        assert_eq!(snapshot["revision"], rev);
        assert_eq!(snapshot["state"], model.state_id());
        assert_eq!(snapshot["document"], json!(model.records()));
        for id in ["difference", "first", "second"] {
            let detail = read("read_solved_record", json!({"record":id}));
            assert_eq!(detail["solve"], job);
            assert_eq!(detail["revision"], rev);
            assert_eq!(detail["state"], model.state_id());
            assert_eq!(detail["record"], json!(model.get(id).unwrap()));
        }
        for (case, fy) in [("case", -1000.), ("return", 750.)] {
            let basis = json!({"ref_type":"load_case","ref_id":case});
            let query = json!({"kind":REACTION,"basis":basis});
            let raw = read("read_result_array", query.clone());
            let view = read("read_view_array", query);
            assert_eq!(raw["identity"], identity);
            assert_eq!(view["identity"], identity);
            let mut matches = view["entries"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .filter(|(_, entry)| {
                    entry["row"]["metadata"]["component"] == "Fy"
                        && entry["row"]["entity_ref"] == "anchor"
                });
            let (i, entry) = matches
                .next()
                .unwrap_or_else(|| panic!("Missing anchor Fy for {case}"));
            assert!(matches.next().is_none(), "Duplicate anchor Fy for {case}");
            assert_eq!(entry["row"], raw["entries"][i]["row"]);
            assert_eq!(entry["ordinal"], raw["entries"][i]["ordinal"]);
            let row = &entry["row"];
            assert_eq!(row["basis_ref"], basis);
            assert_eq!(row["kind"], REACTION);
            assert_eq!(row["metadata"]["coordinate_system"], "global");
            assert!(
                row["metadata"]["sign_convention"]
                    .as_str()
                    .unwrap()
                    .contains("support-on-pipe")
            );
            assert_eq!(row["unit"], "N");
            assert_eq!(entry["si_unit"], "N");
            assert_eq!(entry["si_value"], row["value"]);
            assert!(
                (entry["si_value"].as_f64().unwrap() - fy).abs() < 1e-6,
                "{entry}"
            );
        }
    }
}

#[test]
fn a_factor_edit_and_undo_preserve_both_solves_and_their_sources() {
    let list = catalogue();
    for (author, corrector) in [
        (Author::Person, Author::Assistant),
        (Author::Assistant, Author::Person),
    ] {
        let s = start(&list, properties());
        let host = s.begin("study", "R").unwrap();
        let creator = (author == Author::Assistant).then_some(&host);
        let editor = (corrector == Author::Assistant).then_some(&host);
        command(&s, creator, "apply_changes", &study()).unwrap();
        let before = s.current().1;
        check_terms(&before, author, author, -1.);
        let original = solve(&s, creator, 2);
        inspect(&s, &host, &original, 2, &before);
        let edit = json!({"target":"second","record":"term","values":{"factor":q(1.,"1")}});
        let invalid = json!({"changes":[
            {"id":"sign","operation":"set_field","arguments":edit},
            {"id":"unit","operation":"set_field","arguments":{
                "target":"first","record":"term","values":{"factor":q(2.,"N")}
            }}
        ]});
        let history = || command(&s, editor, "read_history", &request(json!({}), 2)).unwrap();
        let prior = history();
        let reason = command(&s, editor, "apply_changes", &request(invalid, 2)).unwrap_err();
        assert!(
            reason.contains("term[first].factor") && reason.contains("dimensionless"),
            "{reason}"
        );
        assert_eq!(history(), prior);
        assert_eq!(s.current().1.stored(), before.stored());
        let receipt = command(&s, editor, "set_field", &request(edit, 2)).unwrap();
        assert_eq!(receipt["changes"][0]["author"], json!(corrector));
        assert_eq!(receipt["changes"][0]["request"], "R");
        let after = s.current().1;
        check_terms(&after, author, corrector, 1.);
        assert_ne!(before.state_id(), after.state_id());
        let revised = solve(&s, editor, 3);
        assert_ne!(original, revised);
        inspect(&s, &host, &revised, 3, &after);
        inspect(&s, &host, &original, 2, &before);
        for (action, rev, expected) in [("undo", 3, &before), ("redo", 4, &after)] {
            let movement = command(&s, editor, action, &request(json!({}), rev)).unwrap();
            assert_eq!(movement["model"], rev + 1);
            assert_eq!(movement["movement"]["changes"], receipt["changes"]);
            assert_eq!(s.current().1.stored(), expected.stored());
            inspect(&s, &host, &original, 2, &before);
            inspect(&s, &host, &revised, 3, &after);
        }
    }
}
