//! Invented solves. Every number is distinct so a misplaced one is noticed.
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
use swbpipe_model_records::model::{Datum, Draft, Model};
use swbpipe_project_store::{
    CaseEnd, CaseOutcome, Lease, Memory, Need, NewSolve, Project, SolveTable, Solver,
};
use swbpipe_results::reader::{
    Basis, Builder, ComponentBody, Filter, Frame, Held, Identity, Kinds, MemberSpan, Metadata,
    Query, Row,
};

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        let mut random = [0; 16];
        getrandom::fill(&mut random).unwrap();
        let name = format!("Project trial Δ-{:x}", u128::from_ne_bytes(random));
        let path = fs::canonicalize(std::env::temp_dir()).unwrap().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Lend up to a limit and remember the most lent at once.
#[derive(Clone, Debug)]
pub struct Pool(Arc<Amounts>);

#[derive(Debug)]
struct Amounts {
    limit: u64,
    now: AtomicU64,
    most: AtomicU64,
}

#[derive(Debug)]
struct Lent {
    pool: Pool,
    bytes: u64,
}

impl Pool {
    pub fn of(limit: u64) -> Self {
        Self(Arc::new(Amounts {
            limit,
            now: AtomicU64::new(0),
            most: AtomicU64::new(0),
        }))
    }

    pub fn most(&self) -> u64 {
        self.0.most.load(Ordering::SeqCst)
    }

    pub fn now(&self) -> u64 {
        self.0.now.load(Ordering::SeqCst)
    }
}

impl Memory for Pool {
    fn reserve(&self, _: &str, bytes: u64) -> Result<Box<dyn Lease>, String> {
        let total = self.now().saturating_add(bytes);
        if total > self.0.limit {
            return Err(format!("The trial lends {} bytes.", self.0.limit));
        }
        self.0.now.store(total, Ordering::SeqCst);
        self.0.most.fetch_max(total, Ordering::SeqCst);
        Ok(Box::new(Lent {
            pool: self.clone(),
            bytes,
        }))
    }
}

impl Lease for Lent {
    fn shrink_to(&mut self, bytes: u64) {
        assert!(bytes <= self.bytes, "a lease only gives memory back");
        self.pool
            .0
            .now
            .fetch_sub(self.bytes - bytes, Ordering::SeqCst);
        self.bytes = bytes;
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        self.pool.0.now.fetch_sub(self.bytes, Ordering::SeqCst);
    }
}

pub fn free() -> Pool {
    Pool::of(u64::MAX)
}

/// Continue a saved history at a distinct name and leave its source intact.
pub fn save_next(project: &Project, old: &Path, name: &str, model: &Model) -> PathBuf {
    use sha2::{Digest, Sha256};
    let before = fs::read(old).unwrap();
    let next = old.with_file_name(name);
    assert!(!next.try_exists().unwrap());
    let saved = project.save(&next, model, &free()).unwrap();
    assert!(!saved.replaced);
    assert_eq!(saved.file.state, model.state_id());
    let bytes = fs::read(&next).unwrap();
    assert_eq!(saved.file.bytes, bytes.len() as u64);
    assert_eq!(
        saved.file.sha256,
        Some(format!("{:x}", Sha256::digest(bytes)))
    );
    assert!(fs::read(old).unwrap() == before);
    next
}

pub fn kinds() -> Arc<Kinds> {
    static KINDS: OnceLock<Arc<Kinds>> = OnceLock::new();
    Arc::clone(KINDS.get_or_init(|| {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../results/kinds");
        Arc::new(Kinds::discover(&folder).unwrap())
    }))
}

/// Rows of every declared kind in two cases and a combination, with awkward names and numbers.
pub fn rows(seed: f64) -> Vec<Row> {
    let mut rows = Vec::new();
    let sets = [
        ("load_case", "SUS:1"),
        ("load_case", "Δ hot"),
        ("combination", "SUS:1"),
    ];
    for (s, (ty, set)) in sets.into_iter().enumerate() {
        for (k, kind) in kinds().declarations().enumerate() {
            let mut row = kind.example.clone();
            let n = (s * 1000 + k) as f64;
            row.id = format!("result:{ty}:{set}:{}:{k}", kind.kind);
            row.entity_ref = format!("node:{}", k % 7);
            row.value = Some((n + 1.0) * seed + 1.0 / 3.0);
            row.basis_ref = Some(Basis::new(ty, set));
            rows.push(row);
        }
    }
    let awkward = [
        0.0,
        -0.0,
        5e-324,
        -f64::MAX,
        9007199254740993.0,
        0.1 + 0.2,
        -5.0,
        3.0,
    ];
    for (i, value) in awkward.into_iter().enumerate() {
        rows[i].value = Some(value);
    }
    rows[8].value = None;
    rows[9].basis_ref = None;
    rows[10].metadata = Some(Metadata {
        component: String::new(),
        coordinate_system: "global".into(),
        location: "end_i".into(),
        basis: "stated; section_basis=none".into(),
        sign_convention: "positive along +X".into(),
    });
    rows[11].source_result_refs = vec!["one".into(), "one".into(), "a:b:c".into(), String::new()];
    rows[12].component_body = Some(ComponentBody {
        component_ref: "component:elbow".into(),
        stiffness_scale: 1.0 / 7.0,
        section_role: "reference_pipe_section".into(),
    });
    rows[12].source_result_refs = vec!["base".into()];
    rows[16].component_body = Some(ComponentBody {
        component_ref: "component:valve".into(),
        stiffness_scale: -0.0,
        section_role: "reference_pipe_section".into(),
    });
    rows[13].id = "no colon".into();
    rows[14].id = rows[15].id.clone();
    rows
}

pub fn member_length() -> f64 {
    3.0
}

fn member() -> (Row, [MemberSpan; 2]) {
    let kinds = kinds();
    let mut row = kinds
        .get("element_local_axial_force")
        .unwrap()
        .example
        .clone();
    row.id = "member field".into();
    row.entity_ref = "pipe".into();
    row.basis_ref = Some(Basis::new("load_case", "SUS:1"));
    row.value = Some(-7.25);
    row.metadata = Some(Metadata {
        component: "axial".into(),
        coordinate_system: "element_local".into(),
        location: "end_j".into(),
        basis: "recovered".into(),
        sign_convention: "node on element".into(),
    });
    let spans = [
        MemberSpan {
            end_m: 1.1,
            controls: [1.5, -0.0, 0.1],
        },
        MemberSpan {
            end_m: 3.0,
            controls: [9.75, 1.0 / 3.0, -7.25],
        },
    ];
    (row, spans)
}

pub fn table(name: &str, state: &str, rows: &[Row], field: bool) -> Held {
    telling(CONTEXT, name, state, rows, field)
}

/// A solved table with these messages.
pub fn telling(context: &str, name: &str, state: &str, rows: &[Row], field: bool) -> Held {
    let (last, spans) = member();
    let count = rows.len() + usize::from(field);
    let mut builder = Builder::with_context(count, usize::MAX, context.into()).unwrap();
    for row in rows {
        builder.push(row.clone()).unwrap();
    }
    if field {
        builder.push(last).unwrap();
    }
    let identity = Identity {
        solve: name.into(),
        state: state.into(),
        revision: 3,
    };
    let frame = Frame::open(builder.finish().unwrap()).unwrap();
    let mut held = Held::new(identity, frame, kinds()).unwrap();
    if field {
        held.retain_member_basis(rows.len(), 3.0, Box::new(spans))
            .unwrap();
    }
    held
}

pub const CONTEXT: &str =
    r#"{"model_ref":"trial","status":{"mechanics":"MECHANICS_SOLVED"},"diagnostics":["Δ"]}"#;

pub fn cases() -> Vec<CaseOutcome> {
    let end = |basis: &str, id: &str, result| CaseOutcome {
        basis: basis.into(),
        id: id.into(),
        result,
    };
    vec![
        end("load_case", "SUS:1", CaseEnd::Solved {}),
        end(
            "load_case",
            "Δ hot",
            CaseEnd::SolvedWithWarning {
                warnings: vec!["HIGH_DISPLACEMENT_REVIEW".into()],
            },
        ),
        end(
            "load_case",
            "wind",
            CaseEnd::NotSolved {
                reason: "The line can move freely along X.".into(),
                places: vec!["node:4".into()],
            },
        ),
        end(
            "combination",
            "SUS:1",
            CaseEnd::NotSolved {
                reason: "It needs the case wind.".into(),
                places: vec!["wind".into()],
            },
        ),
    ]
}

pub fn record(project: &Project, model: &Model, name: &str, rows: &[Row]) {
    let state = project.record_state(model, &free()).unwrap();
    let table = table(name, &state, rows, true);
    let solve = NewSolve {
        state: &state,
        model,
        table: &table,
        mode: "sparse_interactive",
        solver: Solver::Person,
        build: "0.0.0",
        cases: cases(),
    };
    project.record_solve(solve, &free()).unwrap();
}

/// The same model with one number changed.
pub fn changed(model: &Model, x: f64) -> Model {
    let mut draft: Draft = model.records().clone();
    let node = draft
        .records
        .iter_mut()
        .find(|r| r.kind == "node")
        .expect("a node to move");
    let entry = node.fields.get_mut("x").unwrap().entered.as_mut().unwrap();
    let Datum::Quantity(quantity) = &mut entry.value else {
        panic!("expected a coordinate");
    };
    quantity.value = x;
    Model::from_records(draft).unwrap()
}

/// Every declared kind for each of these cases, and for no case.
pub fn groups(cases: &[(&str, &str)]) -> Need {
    let cases = cases.iter().map(|(ty, id)| Some(Basis::new(*ty, *id)));
    let cases: Vec<_> = cases.chain([None]).collect();
    let kinds = kinds();
    let of = |kind: &str| {
        let kind = kind.to_owned();
        cases.iter().map(move |case| (case.clone(), kind.clone()))
    };
    Need::Evaluation(kinds.declarations().flat_map(|one| of(&one.kind)).collect())
}

/// Every row of a recorded solve, read a page at a time.
pub fn every_row(table: &SolveTable) -> Vec<Row> {
    let mut all = Vec::new();
    while all.len() < table.len() {
        let query = Query {
            filter: Filter::default(),
            sort: None,
            offset: all.len(),
            limit: 1000,
            locate: None,
        };
        let rows = table.read(kinds(), 0, Need::Rows(1000), &free(), |held| {
            let page = held.page(&query)?;
            Ok(page.rows.into_iter().map(|p| p.row).collect::<Vec<_>>())
        });
        all.extend(rows.unwrap());
    }
    all
}

/// Change a saved file as SWBPIPE never would. Its rules go back as they were.
pub fn damage(path: &Path, act: &str) {
    let file = Connection::open(path).unwrap();
    file.pragma_update(None, "foreign_keys", false).unwrap();
    let rules: Vec<(String, String)> = file
        .prepare("SELECT name, sql FROM sqlite_schema WHERE type = 'trigger'")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for (name, _) in &rules {
        file.execute_batch(&format!("DROP TRIGGER {name}")).unwrap();
    }
    let before = file.total_changes();
    file.execute_batch(act).unwrap();
    assert!(file.total_changes() > before, "{act}");
    for (_, sql) in &rules {
        file.execute_batch(sql).unwrap();
    }
}
