//! The temporary observation build runs this test through the same worker and native session.
#[path = "bend.rs"]
mod bend;
#[path = "reply.rs"]
mod reply;
use super::{solve, support::*};
use std::{
    collections::BTreeMap,
    io::{self, Write},
};
use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};
use swbpipe_results::reader::{
    Basis, CSV_ROWS_PER_CHUNK, Column, Direction, DisplayUnits, Filter, Held, MAX_PAGE_ROWS, Query,
    Sort,
    observed::{self, Read},
};

const PAGE: usize = 4;

fn page(offset: usize) -> Query {
    Query {
        offset,
        limit: PAGE,
        filter: Filter::default(),
        sort: None,
        locate: None,
    }
}

fn allowed(reads: &[Read], requested: &[usize], keys: &[&str]) -> bool {
    let mut rows = Vec::new();
    let mut numbers = Vec::new();
    for event in reads {
        match *event {
            Read::Row(i) => rows.push(i),
            Read::Number(i) => {
                if !keys.contains(&"value") && !requested.contains(&i) {
                    return false;
                }
                numbers.push(i);
            }
            Read::Field(i, key) => {
                if !requested.contains(&i) && !observed::allowed(key, keys) {
                    return false;
                }
            }
            Read::Written => return false,
        }
    }
    rows == requested && requested.iter().all(|i| numbers.contains(i))
}

fn check_page(data: &Held, query: &Query, keys: &[&str]) {
    let answer = data.page(query).unwrap();
    let expected: Vec<_> = answer.rows.iter().map(|p| p.ordinal).collect();
    assert!(!expected.is_empty() && expected.len() <= PAGE && expected.len() < data.len());
    let observations = observed::events();
    assert!(
        allowed(&observations, &expected, keys),
        "{query:?} {observations:?}"
    );
    let mut extra = observations;
    let absent = (0..data.len()).find(|i| !expected.contains(i)).unwrap();
    extra.push(Read::Row(absent));
    assert!(!allowed(&extra, &expected, keys));
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let displayed = data.table(query, units).unwrap();
        assert_eq!(
            displayed
                .rows
                .iter()
                .map(|cell| cell.ordinal)
                .collect::<Vec<_>>(),
            expected
        );
        let reads = observed::events();
        assert!(
            allowed(&reads, &expected, keys),
            "{query:?} {units:?} {reads:?}"
        );
    }
}

fn check_reads(data: &Held, places: &BTreeMap<(String, String, String), Vec<usize>>) {
    let count = data.len();
    assert!(count > PAGE * 3);
    assert!(allowed(&observed::events(), &[], &[]));
    let inventory = data.quantities().unwrap();
    let mut groups = places.clone();
    for entry in inventory {
        let basis = entry.basis.unwrap();
        let key = (basis.ref_type, basis.ref_id, entry.kind.to_owned());
        assert_eq!(groups.remove(&key).unwrap().len(), entry.count);
    }
    assert!(groups.is_empty());
    let mut accesses = observed::events();
    assert!(allowed(&accesses, &[], &["basis", "kind"]));
    accesses.push(Read::Number(0));
    assert!(!allowed(&accesses, &[], &["basis", "kind"]));
    for offset in [0, count / 2, count - PAGE] {
        check_page(data, &page(offset), &[]);
    }
    let mut order = page(1);
    order.sort = Some(Sort {
        column: Column::Value,
        direction: Direction::Descending,
    });
    check_page(data, &order, &["unit", "value"]);
    order.sort = Some(Sort {
        column: Column::Entity,
        direction: Direction::Ascending,
    });
    check_page(data, &order, &["entity"]);
    let mut filter = page(0);
    filter.filter.entities.push("tip".into());
    check_page(data, &filter, &["entity"]);
    let mut search = page(0);
    search.filter.text = " TiP ".into();
    check_page(
        data,
        &search,
        &[
            "id",
            "kind",
            "entity",
            "unit",
            "value",
            "basis",
            "case",
            "component",
            "axes",
            "station",
            "method",
            "sign",
            "sources",
        ],
    );

    for ((ty, name, kind), expected) in places {
        let entries = data.array(&Basis::new(ty, name), kind).unwrap();
        assert_eq!(entries.identity, data.identity());
        assert_eq!(
            entries
                .entries
                .iter()
                .map(|item| item.ordinal)
                .collect::<Vec<_>>(),
            *expected
        );
        assert!(expected.len() < count);
        assert!(allowed(&observed::events(), expected, &[]));
    }
    // Why: Eager conversion violates the read bound even if the extra rows never reach the window.
    let converted: Vec<_> = (0..count)
        .step_by(PAGE)
        .flat_map(|at| data.table(&page(at), DisplayUnits::Stored).unwrap().rows)
        .collect();
    assert_eq!(converted.len(), count);
    let eager = observed::events();
    assert!(!allowed(&eager, &[], &[]));
    data.page(&page(0)).unwrap();
    let mut eager = eager;
    eager.extend(observed::events());
    assert!(!allowed(&eager, &[0, 1, 2, 3], &[]));
}

#[derive(Default)]
struct Output {
    lines: usize,
    last: u8,
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Why: This fixture has no embedded line breaks, so CRLF marks each completed write.
        let n = bytes.len().min(13);
        for &byte in &bytes[..n] {
            if (self.last, byte) == (b'\r', b'\n') {
                self.lines += 1;
                if self.lines > 4 {
                    observed::written();
                }
            }
            self.last = byte;
        }
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Delayed {
    first: usize,
    output: Output,
    pending: Vec<u8>,
}

impl Write for Delayed {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.first == 1 && self.output.lines < 5 {
            self.output.write_all(bytes)?;
        } else {
            self.pending.extend_from_slice(bytes);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.output.write_all(&self.pending)?;
        self.pending.clear();
        Ok(())
    }
}

fn bounded(events: impl IntoIterator<Item = Read>, expected: usize) -> bool {
    let (mut read, mut written) = (0, 0);
    for event in events {
        match event {
            Read::Row(_) => read += 1,
            Read::Written => written += 1,
            _ => continue,
        }
        if written > read || read - written > CSV_ROWS_PER_CHUNK {
            return false;
        }
    }
    read == expected && written == expected
}

fn stream(data: &Held, query: &Query, expected: usize) {
    assert!(expected > 2 * PAGE && expected > 2 * CSV_ROWS_PER_CHUNK);
    for units in [DisplayUnits::Stored, DisplayUnits::Si] {
        let mut output = Output::default();
        assert_eq!(data.write_csv(query, units, &mut output).unwrap(), expected);
        assert_eq!(output.lines, expected + 4);
        let events = observed::events();
        assert!(bounded(events.iter().copied(), expected));
        // Why: An early first row alone cannot establish a bounded stream.
        for first in [0, 1] {
            let mut delayed = Delayed {
                first,
                output: Output::default(),
                pending: Vec::new(),
            };
            assert_eq!(
                data.write_csv(query, units, &mut delayed).unwrap(),
                expected
            );
            assert_eq!(delayed.output.lines, first * 5);
            delayed.flush().unwrap();
            assert_eq!(delayed.output.lines, expected + 4);
            assert!(!bounded(observed::events(), expected));
        }
    }
}

// Why: Recording decodes each row to fingerprint names, then to write it. At most a page waits to be handed on.
fn recorded(events: &[Read], count: usize) -> Result<(), String> {
    let (mut rows, mut numbers, mut held, mut handed) = (0, 0, 0, 0);
    let mut fields: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for event in events {
        match *event {
            Read::Row(i) if rows < 2 * count && i == rows % count => {
                rows += 1;
                held += 1;
            }
            Read::Row(i) => return Err(format!("row {i} read as number {rows}")),
            Read::Number(i) if numbers < rows && i == numbers % count => numbers += 1,
            Read::Number(i) => return Err(format!("number {i} read apart from its row")),
            Read::Written if held > 0 => {
                held -= 1;
                handed += 1;
            }
            Read::Written => return Err("handed on before it was read".into()),
            Read::Field(i, key) => *fields.entry((i, key)).or_default() += 1,
        }
        if held > MAX_PAGE_ROWS {
            return Err(format!("{held} rows not yet handed on"));
        }
        if rows == count && held == 0 && handed != count {
            return Err("incomplete first pass".into());
        }
        if rows > count && handed < count {
            return Err("passes overlap".into());
        }
    }
    if (rows, numbers, handed) != (2 * count, 2 * count, 2 * count) {
        return Err(format!(
            "{rows} rows, {numbers} numbers, {handed} handed on for {count}"
        ));
    }
    // Why: Names are measured before the grant and decoded in each pass. Warnings also search every row id, field 0.
    let most = |key| if key == 0 { 4 } else { 3 };
    if let Some(((i, key), n)) = fields.into_iter().find(|((_, key), n)| *n > most(*key)) {
        return Err(format!("field {key} of row {i} read {n} times"));
    }
    Ok(())
}

fn check_recording(events: Vec<Read>, count: usize) {
    assert!(
        count > 2 * MAX_PAGE_ROWS,
        "too few rows to show a bounded pass"
    );
    recorded(&events, count).unwrap();
    let decoded = |r: &Read| matches!(r, Read::Row(_) | Read::Number(_) | Read::Written);
    let pass: Vec<_> = events.iter().copied().filter(decoded).collect();
    let mut third = events.clone();
    third.extend(&pass[..pass.len() / 2]);
    let mut early = vec![Read::Row(0)];
    early.extend(&events);
    let mut lone = events.clone();
    lone.push(Read::Number(count / 2));
    let mut whole: Vec<_> = pass
        .iter()
        .copied()
        .filter(|r| !matches!(r, Read::Written))
        .collect();
    whole.extend(vec![Read::Written; 2 * count]);
    let once: Vec<_> = pass[..pass.len() / 2].to_vec();
    let again: Vec<_> = events
        .iter()
        .copied()
        .chain(events.iter().copied().filter(|r| !decoded(r)))
        .collect();
    for wrong in [third, early, lone, whole, once, again, Vec::new()] {
        assert!(recorded(&wrong, count).is_err());
    }
}

fn check_mixed_recording(catalog: &Capabilities) {
    let session = start(catalog, bend::elbow(catalog, false));
    let (revision, model) = session.current();
    let original = solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
    let count = original.results.len();
    let inputs = original
        .results
        .iter()
        .filter(|row| row.basis_ref.is_none());
    assert_eq!(
        inputs.map(|row| row.kind.as_str()).collect::<Vec<_>>(),
        ["curved_bend_macro_element_review"; 2]
    );
    assert!(original.results.iter().any(|row| row.basis_ref.is_some()));
    observed::begin(original.results.iter().map(|row| row.value.to_bits()));
    drop(original);
    let id = solve(&session, revision);
    session.solved(&id, revision).unwrap().check_storage();
    check_recording(observed::events(), count);
    observed::end();
}

fn check_named_warnings(catalog: &Capabilities) {
    use swbpipe_results::reader::Builder;
    let seed = start(catalog, properties());
    command(&seed, None, "apply_changes", &construction()).unwrap();
    let mut model = seed.current().1.records().clone();
    let method = json!({"entered":{"value":"algebraic","source":model.project.source}});
    let sum = json!({"kind":"combination","id":"sum","source":model.project.source,"fields":{"method":method}});
    model.records.push(serde_json::from_value(sum).unwrap());
    let issue = |code: &str, name: &str| json!({"severity":"warning","code":code,"message":"Invented","affected_refs":[name]});
    let context = json!({"model_ref":"cantilever","status":{"mechanics":"MECHANICS_SOLVED",
        "rule_check":"RULE_INPUTS_INCOMPLETE","professional_acceptance":"NOT_PROVIDED"},
        "diagnostics":[issue("SHARED","shared"),issue("LAST","last"),issue("MODEL","input"),
                       issue("DIRECT","case"),issue("ALSO","shared")]});
    let count = 3 * MAX_PAGE_ROWS;
    let mut frame = Builder::with_context(count, usize::MAX, context.to_string()).unwrap();
    let kinds =
        swbpipe_results::reader::Kinds::discover(&root().join("../crates/results/kinds")).unwrap();
    let example = &kinds.get("global_nodal_displacement_y").unwrap().example;
    for i in 0..count {
        let mut row = example.clone();
        row.value = Some(i as f64);
        row.entity_ref = "tip".into();
        row.id = if i == 0 {
            "input"
        } else if i + 1 == count {
            "last"
        } else {
            "shared"
        }
        .into();
        row.basis_ref = match i {
            0 => None,
            i if i % 2 == 0 => Some(Basis::new("load_case", "case")),
            _ => Some(Basis::new("combination", "sum")),
        };
        frame.push(row).unwrap();
    }
    let worker = reply::Answer(frame.finish().unwrap());
    let session = Session::open(
        catalog,
        Model::from_records(model).unwrap(),
        (),
        Default::default(),
        jobs().process(Arc::new(worker)),
        Bindings::new(),
    )
    .unwrap();
    observed::begin((0..count).map(|i| (i as f64).to_bits()));
    let id = solve(&session, 1);
    session.solved(&id, 1).unwrap().check_storage();
    check_recording(observed::events(), count);
    observed::end();

    let read = |name, args| command(&session, None, name, &request(args, 1)).unwrap();
    let history = read("read_project_history", json!({}));
    let saved = &history["states"][0]["solves"][0];
    assert_eq!(saved["solve"], id);
    let cases = saved["cases"].as_array().unwrap();
    for (kind, name, codes) in [
        ("load_case", "case", ["ALSO", "DIRECT", "SHARED"]),
        ("combination", "sum", ["ALSO", "LAST", "SHARED"]),
    ] {
        let case = cases
            .iter()
            .find(|row| row["basis"] == kind && row["id"] == name)
            .unwrap();
        assert_eq!(case["result"]["warnings"], json!(codes));
    }
    let target = json!({"solve":id,"state":session.current().1.state_id(),"revision":1});
    assert_eq!(
        read("read_project_warnings", target)["warnings_of_no_case"],
        json!(["MODEL"])
    );
}

#[test]
fn one_worker_frame_supplies_limited_reads_and_a_bounded_stream() {
    let catalog = catalogue();
    let session = start(&catalog, properties());
    command(&session, None, "apply_changes", &construction()).unwrap();
    let (revision, model) = session.current();
    let original = solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
    let count = original.results.len();
    let mut places = BTreeMap::new();
    let mut global = 0;
    for (i, row) in original.results.iter().enumerate() {
        if let Some(reference) = &row.basis_ref {
            let key = (
                reference.ref_type.clone(),
                reference.ref_id.clone(),
                row.kind.clone(),
            );
            places.entry(key).or_insert_with(Vec::new).push(i);
        }
        if row.entity_ref == "root" || row.entity_ref == "tip" {
            global += 1;
        }
    }
    assert!(!places.is_empty());
    observed::begin(original.results.iter().map(|row| row.value.to_bits()));
    drop(original);
    let id = solve(&session, revision);
    let result = session.solved(&id, revision).unwrap();
    result.check_storage();
    check_recording(observed::events(), count);
    let recorded = observed::samples();
    let kinds =
        swbpipe_results::reader::Kinds::discover(&root().join("../crates/results/kinds")).unwrap();
    result
        .with_reader(Arc::new(kinds), |data| {
            assert_eq!(data.len(), count);
            assert_eq!(data.identity().solve, id);
            assert_eq!(data.identity().revision, revision);
            assert_eq!(data.identity().state, model.state_id());
            check_reads(data, &places);
            let mut selected = page(0);
            selected.filter.entities = vec!["root".into(), "tip".into()];
            assert!(count > global);
            stream(data, &selected, global);
            stream(data, &page(0), count);
            Ok(())
        })
        .unwrap();
    result.check_storage();
    assert!(observed::samples() - recorded > count);
    observed::end();
    check_mixed_recording(&catalog);
    check_named_warnings(&catalog);
    println!(
        "Observed one worker frame, {count} rows, {} arrays and streams of {global} and {count} rows",
        places.len()
    );
}
