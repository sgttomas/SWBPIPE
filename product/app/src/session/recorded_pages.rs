//! Exercise the window's page and array commands on earlier publications.
//! Only this test translates the returned rows to the earlier vocabulary.
#![cfg(test)]
use super::{Bindings, Capabilities, Checkpoint, Held, Open, Session, SolveJobRegistry};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, Write};
use swbpipe_results::reader::{Builder, MAX_PAGE_ROWS, Row};
use swbpipe_results::semantic_contract as vocabulary;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    context: Value,
    values: Vec<(usize, String)>,
    unbound: Option<Value>,
}

fn template(mut raw: Value) -> Row {
    let row: Row = serde_json::from_value(raw.clone()).unwrap();
    let mut restored = json!(&row);
    assert_eq!(
        restored.as_object_mut().unwrap().remove("value"),
        Some(Value::Null)
    );
    // Why: JavaScript writes whole binary64 scales without a decimal point.
    if row.component_body.is_some() {
        let scale = |value: &mut Value| {
            value["component_body"]["stiffness_scale"]
                .take()
                .as_f64()
                .unwrap()
                .to_bits()
        };
        assert_eq!(scale(&mut restored), scale(&mut raw));
    }
    assert_eq!(restored, raw);
    row
}

fn method(binding: &Value) -> Option<&'static Value> {
    use vocabulary::*;
    let (digest, table) = match binding["id"].as_str()? {
        PRESSURE_ID => (PRESSURE_TABLE_SHA256, pressure_rows_contract()),
        PRESSURE_SOURCE_ID => (PRESSURE_SOURCE_TABLE_SHA256, pressure_source_contract()),
        PREVIEW_PHYSICS_ID => (PREVIEW_PHYSICS_SHA256, preview_physics_contract()),
        PREVIEW_PHYSICS_TIMOSHENKO_ID => (
            PREVIEW_PHYSICS_TIMOSHENKO_SHA256,
            preview_physics_timoshenko_contract(),
        ),
        _ => return None,
    };
    assert_eq!(
        binding,
        &json!({"id":table["semantic_contract_id"],"sha256":digest})
    );
    Some(table)
}

#[derive(Default)]
struct Readings {
    by_class: HashMap<Vec<u8>, usize>,
    by_place: HashMap<(String, usize), usize>,
}

impl Readings {
    fn observe(
        &mut self,
        table: &'static Value,
        slot: usize,
        row: &Value,
        added: &mut Vec<Value>,
    ) -> usize {
        let id = table["semantic_contract_id"].as_str().unwrap();
        *self
            .by_place
            .entry((id.to_owned(), slot))
            .or_insert_with(|| {
                let key = serde_json::to_vec(&(id, &row["kind"], &row["unit"], &row["metadata"]))
                    .unwrap();
                let index = self.by_class.len();
                *self.by_class.entry(key).or_insert_with(|| {
                    let signature = vocabulary::signature_in(table, row).unwrap();
                    added.push(json!({"ok":true,"signature":signature,
                    "complete_metadata":vocabulary::complete_metadata(row),
                    "canonical_metadata":vocabulary::canonical_metadata_in(table, row)}));
                    index
                })
            })
    }
}

fn retired(source: &Value) -> Option<Value> {
    let reason = vocabulary::for_source_metadata(source).err()?;
    // Why: The earlier browser exposed one row refusal for this retired producer-less format.
    (reason == vocabulary::MECHANICS_RESULT_VERSION_RETIRED).then(|| {
        json!({"native_error":reason,
            "refusal":{"ok":false,"error":{"code":"SOURCE_SEMANTIC_CONTRACT_UNSUPPORTED","detail":null}}})
    })
}

#[test]
fn only_the_native_refusal_for_the_retired_format_has_the_earlier_row_meaning() {
    let old = json!({"schema_version":vocabulary::RETIRED_MECHANICS_RESULT_VERSION});
    let refusal = retired(&old).unwrap();
    assert_eq!(
        refusal["native_error"],
        vocabulary::MECHANICS_RESULT_VERSION_RETIRED
    );
    assert_eq!(refusal["refusal"]["ok"], false);
    for version in [
        Value::Null,
        json!("unknown"),
        json!(vocabulary::MECHANICS_RESULT_VERSION),
    ] {
        assert!(retired(&json!({"schema_version":version})).is_none());
    }
}

fn arrays(
    session: &Session<'_, ()>,
    identity: &Value,
    templates: &[Row],
    values: &[(usize, String)],
) -> Vec<Value> {
    // Why: A page can be correct even when a case or quantity points at the wrong rows in the index.
    let mut groups = BTreeSet::new();
    for (slot, _) in values {
        let row = &templates[*slot];
        if let Some(basis) = &row.basis_ref {
            groups.insert((&basis.ref_type, &basis.ref_id, &row.kind));
        }
    }
    let revision = identity["revision"].as_u64().unwrap();
    let mut arrays = Vec::with_capacity(groups.len());
    for (ty, id, kind) in groups {
        let read = |requested: u64| {
            let packet = json!({"id":"array","request":"comparison","expected":{"model":revision},
                "arguments":{"solve":identity["solve"],"revision":requested,
                    "basis":{"ref_type":ty,"ref_id":id},"kind":kind}});
            session.window("read_result_array", &packet.to_string())
        };
        if arrays.is_empty() {
            assert_eq!(
                read(revision + 1).unwrap_err(),
                "Solve and revision disagree"
            );
        }
        let mut answer = read(revision).unwrap();
        assert_eq!(answer.as_object().unwrap().len(), 3);
        assert_eq!(&answer["identity"], identity);
        assert_eq!(answer["current"], true);
        let mut rows = Vec::new();
        for item in answer["entries"].as_array_mut().unwrap() {
            assert_eq!(item.as_object().unwrap().len(), 2);
            let ordinal = item["ordinal"].as_u64().unwrap() as usize;
            let mut row: Row = serde_json::from_value(item["row"].take()).unwrap();
            let bits = row.value.take().unwrap().to_bits();
            assert_eq!(row, templates[values[ordinal].0]);
            rows.push((ordinal, format!("{bits:016x}")));
        }
        arrays.push(json!([ty, id, kind, rows]));
    }
    arrays
}

fn observe(
    list: &Capabilities,
    templates: &[Row],
    readings: &mut Readings,
    revision: u64,
    input: Input,
) -> Value {
    let header = &input.context;
    let Some(table) = method(&header["binding"]) else {
        assert!(header["binding"].is_null());
        let source = input.unbound.as_ref().unwrap();
        assert_eq!(source["model_ref"], header["model"]);
        assert_eq!(source["run_id"], header["run"]);
        assert_eq!(source["status"]["mechanics"], header["status"]);
        let mut refusal =
            retired(source).expect("The native reader must refuse the original header");
        refusal["count"] = json!(input.values.len());
        refusal["context"] = input.context;
        return refusal;
    };
    assert!(input.unbound.is_none());
    // Why: The bound embedded witness has a source digest but no separate request.
    let state = header
        .get("request")
        .unwrap_or(&header["source"])
        .as_str()
        .unwrap()
        .to_owned();
    let mut builder =
        Builder::with_context(input.values.len(), usize::MAX, header.to_string()).unwrap();
    for (slot, bits) in &input.values {
        let mut row = templates[*slot].clone();
        row.value = Some(f64::from_bits(u64::from_str_radix(bits, 16).unwrap()));
        builder.push(row).unwrap();
    }
    let jobs = SolveJobRegistry::native().unwrap();
    let report = jobs
        .supply_table(revision, state.clone(), builder.finish().unwrap())
        .unwrap();
    assert_eq!(report.resource.worker_pid, None);
    let job = report.job_id.clone();
    let mut open = Open::new(Held::Archived(state.clone()), revision);
    open.solved.insert(job.clone(), revision);
    let snapshot = open.document.snapshot();
    let session: Session<'_, ()> =
        Session::resume(Checkpoint { list, state: open }, jobs, Bindings::new()).unwrap();
    session
        .0
        .events
        .lock()
        .unwrap()
        .sources
        .insert(job.clone(), snapshot);
    session.0.jobs.notify_supplied(report);
    let held = session.solved(&job, revision).unwrap();
    let context: Value = serde_json::from_str(held.context()).unwrap();
    let wrong = json!({"id":"page","request":"comparison","expected":{"model":revision},
        "arguments":{"solve":job,"revision":revision + 1,"query":{"offset":0,"limit":1}}});
    assert!(
        session
            .window("read_result_page", &wrong.to_string())
            .is_err()
    );
    let identity = json!({"solve":job,"state":state,"revision":revision});
    let mut entries = Vec::with_capacity(input.values.len());
    let mut definitions = Vec::new();
    loop {
        let offset = entries.len();
        let packet = json!({"id":"page","request":"comparison","expected":{"model":revision},
            "arguments":{"solve":job,"revision":revision,"query":{"offset":offset,"limit":MAX_PAGE_ROWS}}});
        let mut page = session
            .window("read_result_page", &packet.to_string())
            .unwrap();
        assert_eq!(page.as_object().unwrap().len(), 6);
        assert_eq!(page["identity"], identity);
        assert_eq!(page["current"], true);
        assert_eq!(page["offset"], offset);
        assert_eq!(page["total"], input.values.len());
        assert_eq!(page["located"], Value::Null);
        let rows = page["rows"].as_array_mut().unwrap();
        assert_eq!(rows.len(), (input.values.len() - offset).min(MAX_PAGE_ROWS));
        for published in rows {
            let ordinal = entries.len();
            assert_eq!(published.as_object().unwrap().len(), 2);
            assert_eq!(published["ordinal"], ordinal);
            let slot = input.values[ordinal].0;
            let semantics = readings.observe(table, slot, &published["row"], &mut definitions);
            let mut row: Row = serde_json::from_value(published["row"].take()).unwrap();
            let value = row.value.take().unwrap().to_bits();
            assert_eq!(row, templates[slot]);
            entries.push((slot, format!("{value:016x}"), semantics));
        }
        if entries.len() == input.values.len() {
            break;
        }
    }
    let arrays = arrays(&session, &identity, templates, &input.values);
    json!({"identity":identity,"context":context,"entries":entries,"definitions":definitions,"arrays":arrays})
}

#[test]
fn earlier_publications_through_window_pages() {
    if std::env::var_os("SWBPIPE_COMPARE_PAGES").is_none() {
        return;
    }
    let list = Capabilities::installed().unwrap();
    let mut output = std::io::stdout().lock();
    writeln!(output, "\nSWBPIPE-PAGES").unwrap();
    output.flush().unwrap();
    let mut input = std::io::stdin().lock().lines();
    let count = input.next().unwrap().unwrap().parse::<usize>().unwrap();
    let mut templates = Vec::with_capacity(count);
    for slot in 0..count {
        let (key, raw): (usize, Value) =
            serde_json::from_str(&input.next().unwrap().unwrap()).unwrap();
        assert_eq!(key, slot);
        templates.push(template(raw));
    }
    let mut classes = Readings::default();
    let mut revision = 0;
    for line in input {
        revision += 1;
        let batch = serde_json::from_str(&line.unwrap()).unwrap();
        let response = observe(&list, &templates, &mut classes, revision, batch);
        writeln!(output, "{response}").unwrap();
        output.flush().unwrap();
    }
    assert!(revision > 0);
}
