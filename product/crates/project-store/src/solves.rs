//! A recorded solve belongs to the state whose model it solved. Its labels can change, it cannot.
use crate::{
    Project, ProjectError, Store,
    digests::Stream,
    format::{check_name, nameable, shown},
    memory::{self, Memory},
    model_document_shape::FileModel,
    results_write::Written,
    states::{self, check_save},
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::HashMap};
use swbpipe_model_records::model::Model;
use swbpipe_results::reader::Held;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Solver {
    Person,
    Assistant,
}

/// How one case or combination ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "end", rename_all = "snake_case")]
pub enum CaseEnd {
    Solved {},
    SolvedWithWarning { warnings: Vec<String> },
    NotSolved { reason: String, places: Vec<String> },
}

// Why: A derived internally tagged reader buffers an arbitrary tree before checking the case fields.
impl<'de> Deserialize<'de> for CaseEnd {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, Visitor};

        struct Outcome;
        impl<'de> Visitor<'de> for Outcome {
            type Value = CaseEnd;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a recorded case outcome")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut fields: M) -> Result<CaseEnd, M::Error> {
                let mut end = None;
                let mut warnings = None;
                let mut reason = None;
                let mut places = None;
                while let Some(key) = fields.next_key::<String>()? {
                    match key.as_str() {
                        "end" if end.is_none() => end = Some(fields.next_value::<String>()?),
                        "warnings" if warnings.is_none() => warnings = Some(fields.next_value()?),
                        "reason" if reason.is_none() => reason = Some(fields.next_value()?),
                        "places" if places.is_none() => places = Some(fields.next_value()?),
                        _ => return Err(M::Error::custom("Unknown or repeated case field.")),
                    }
                }
                match (end.as_deref(), warnings, reason, places) {
                    (Some("solved"), None, None, None) => Ok(CaseEnd::Solved {}),
                    (Some("solved_with_warning"), Some(warnings), None, None) => {
                        Ok(CaseEnd::SolvedWithWarning { warnings })
                    }
                    (Some("not_solved"), None, Some(reason), Some(places)) => {
                        Ok(CaseEnd::NotSolved { reason, places })
                    }
                    _ => Err(M::Error::custom(
                        "The case fields do not match its outcome.",
                    )),
                }
            }
        }
        input.deserialize_map(Outcome)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseOutcome {
    /// `load_case` or `combination`, as in the result rows.
    pub basis: String,
    pub id: String,
    pub result: CaseEnd,
}

/// A solve and the identity of the state it was given.
pub type NewSolve<'a> = Input<'a, Model>;

// Why: Only the editable specialization leaves this module through the production API.
pub struct Input<'a, M> {
    pub state: &'a str,
    /// The model the solve was given.
    pub model: &'a M,
    /// The solved rows, with the status and messages the solve gave. All of it is recorded.
    pub table: &'a Held,
    pub mode: &'a str,
    pub solver: Solver,
    /// The SWBPIPE version that solved it.
    pub build: &'a str,
    pub cases: Vec<CaseOutcome>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Head<'a> {
    recorded: String,
    revision: u64,
    mode: Cow<'a, str>,
    solver: Solver,
    build: Cow<'a, str>,
    cases: Vec<CaseOutcome>,
}

/// A recorded solve as the history lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SolveHead {
    pub solve: String,
    pub state: String,
    pub recorded: String,
    /// The revision of the model where it was solved.
    pub revision: u64,
    pub mode: String,
    pub solver: Solver,
    pub build: String,
    pub cases: Vec<CaseOutcome>,
    pub rows: u64,
    pub saved: bool,
    pub label: Annotation,
}

/// A model state as the history lists it, with the solves recorded against it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StateHead {
    pub state: String,
    pub recorded: String,
    pub saved: bool,
    /// When the person saved the project with this model open. A state can be here for a solve alone.
    pub saves: Vec<String>,
    pub label: Annotation,
    pub solves: Vec<SolveHead>,
}

/// What a person calls a state or a solve.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Annotation {
    pub name: String,
    pub tags: Vec<String>,
    pub notes: String,
}

fn label_digest(target: &str, texts: [&str; 3]) -> String {
    let mut stream = Stream::default();
    stream.text(target.as_bytes());
    texts.iter().for_each(|text| stream.text(text.as_bytes()));
    stream.finish()
}

impl Store {
    pub(crate) fn state_hash(&self, id: i64) -> Result<String, ProjectError> {
        let database = self.holder("state", id);
        // Why: A table lookup has no grant for anything longer than the 64-byte model hash.
        self.link
            .prepare_cached(&format!(
                "SELECT CASE WHEN octet_length(hash) <= 64 THEN hash END AS hash
                 FROM {database}.state WHERE id = ?1"
            ))?
            .query_row([id], |row| row.get::<_, Option<String>>(0))
            .optional()?
            .ok_or_else(|| {
                ProjectError::Damaged("It names a model state it does not hold.".into())
            })?
            .ok_or_else(|| ProjectError::Damaged("A model state hash is too long.".into()))
    }

    fn solve_known(&self, name: &str) -> Result<bool, ProjectError> {
        Ok(nameable(name) && self.find("solve", "name", name)?.is_some())
    }

    fn annotation(&self, target: &str) -> Result<Annotation, ProjectError> {
        // Why: An unsaved label replaces the saved one.
        for database in ["main"]
            .into_iter()
            .chain(self.base.as_ref().map(|b| b.database))
        {
            let found = self
                .link
                .prepare_cached(&format!(
                    "SELECT name, tags, notes, digest FROM {database}.annotation WHERE target = ?1"
                ))?
                .query_row([target], |row| {
                    Ok((
                        [row.get(0)?, row.get(1)?, row.get(2)?],
                        row.get::<_, String>(3)?,
                    ))
                })
                .optional()?;
            // Why: A later label can come from a different page of a rewritten project.
            if database != "main" {
                self.trusted()?;
            }
            if let Some((texts, digest)) = found {
                if label_digest(target, texts.each_ref().map(String::as_str)) != digest {
                    return Err(ProjectError::Damaged(format!(
                        "The label of {target} is not the one recorded."
                    )));
                }
                let [name, tags, notes] = texts;
                let tags = serde_json::from_str(&tags)
                    .map_err(|_| ProjectError::Damaged("A label's tags are unreadable.".into()))?;
                return Ok(Annotation { name, tags, notes });
            }
        }
        Ok(Annotation::default())
    }

    fn solves(&self) -> Result<HashMap<i64, Vec<SolveHead>>, ProjectError> {
        let mut solves: HashMap<i64, Vec<SolveHead>> = HashMap::new();
        for database in self.databases() {
            let mut found = self.link.prepare_cached(&format!(
                "SELECT name, head, layout, state FROM {database}.solve ORDER BY id"
            ))?;
            let mut rows = found.query([])?;
            while let Some(row) = rows.next()? {
                let state = row.get(3)?;
                let name: String = row.get(0)?;
                let head: Head<'_> =
                    serde_json::from_str(&row.get::<_, String>(1)?).map_err(|_| {
                        ProjectError::Damaged(format!("The record of solve {name} is unreadable."))
                    })?;
                let layout = row.get(2)?;
                let rows = self.link.query_row(
                    &format!(
                        "SELECT rows FROM {}.layout WHERE id = ?1",
                        self.holder("layout", layout)
                    ),
                    [layout],
                    |row| row.get(0),
                )?;
                solves.entry(state).or_default().push(SolveHead {
                    label: self.annotation(&format!("solve:{name}"))?,
                    solve: name,
                    state: self.state_hash(state)?,
                    recorded: head.recorded,
                    revision: head.revision,
                    mode: head.mode.into_owned(),
                    solver: head.solver,
                    build: head.build.into_owned(),
                    cases: head.cases,
                    rows,
                    saved: database != "main",
                });
            }
        }
        Ok(solves)
    }

    // Why: SQLite keeps the sizes, so the list is priced before any of it is read.
    fn history_price(&self) -> Result<u64, ProjectError> {
        const STRING: u64 = size_of::<String>() as u64;
        let mut bytes = memory::FIXED;
        let mut scratch = 0;
        for database in self.databases() {
            // Why: SQLite can hold a long text even in an integer column.
            let bad_count: bool = self.link.query_row(
                &format!(
                    "SELECT EXISTS(SELECT 1 FROM {database}.layout WHERE typeof(rows) != 'integer')"
                ),
                [],
                |row| row.get(0),
            )?;
            if bad_count {
                return Err(ProjectError::Damaged(
                    "A layout has an invalid row count.".into(),
                ));
            }
            // Why: SQLite may copy the whole annotation key during lookup, including the six-byte prefix.
            let target = "solve:".len() + crate::NAME_BYTES;
            // Why: Each solve keeps its own 64-byte state hash. Even an extended UTC timestamp is shorter.
            for (table, text, lists, invalid) in [
                (
                    "state",
                    "0",
                    "0",
                    "octet_length(hash) > 64 OR octet_length(recorded) > 64 OR octet_length(digest) > 64",
                ),
                (
                    "save",
                    "octet_length(recorded)",
                    "0",
                    "typeof(state) != 'integer' OR octet_length(recorded) > 64 OR octet_length(digest) > 64",
                ),
                (
                    "solve",
                    "octet_length(name)",
                    "octet_length(head)",
                    "typeof(state) != 'integer' OR typeof(layout) != 'integer'",
                ),
                (
                    "annotation",
                    "octet_length(name) + octet_length(notes)",
                    "octet_length(tags)",
                    &format!("octet_length(target) > {target} OR octet_length(digest) > 64"),
                ),
            ] {
                let sql = format!(
                    "SELECT count(*), ifnull(sum({text}), 0),
                     ifnull(sum({lists}), 0), ifnull(max({lists}), 0),
                     count(*) FILTER (WHERE {invalid}) FROM {database}.{table}"
                );
                let (rows, plain, total, largest, damaged): (u64, u64, u64, u64, bool) =
                    self.link.query_row(&sql, [], |row| row.try_into())?;
                if damaged {
                    return Err(ProjectError::Damaged(format!(
                        "The {table} table has an invalid history field."
                    )));
                }
                if table != "annotation" {
                    self.complete(database, table, rows)?;
                }
                // Why: Even an empty string needs two quotes and a separator. A grown vector can hold twice its length.
                let retained = (total / 3).saturating_mul(2 * STRING);
                // Why: Only the list being decoded also holds its old allocation during growth.
                scratch = scratch.max((largest / 3).saturating_mul(STRING));
                bytes = bytes
                    .saturating_add(rows.saturating_mul(2048))
                    .saturating_add(plain.saturating_mul(12))
                    .saturating_add(memory::text(total))
                    .saturating_add(retained);
            }
        }
        Ok(bytes.saturating_add(scratch))
    }

    fn saves(&self) -> Result<HashMap<i64, Vec<String>>, ProjectError> {
        let mut saves: HashMap<i64, Vec<String>> = HashMap::new();
        let Some(base) = &self.base else {
            return Ok(saves);
        };
        let mut found = self.link.prepare_cached(&format!(
            "SELECT id, recorded, digest, state FROM {}.save ORDER BY id",
            base.database
        ))?;
        let mut rows = found.query([])?;
        while let Some(row) = rows.next()? {
            let state = row.get(3)?;
            let save = (row.get(0)?, row.get(1)?, row.get(2)?);
            let recorded = check_save(&self.state_hash(state)?, save)?;
            saves.entry(state).or_default().push(recorded);
        }
        Ok(saves)
    }

    fn history(
        &self,
        memory: &dyn Memory,
    ) -> Result<(Vec<StateHead>, Box<dyn memory::Lease>), ProjectError> {
        let held = self.measured(memory, "the history", || self.history_price())?;
        let states = self.history_rows();
        // Why: Both history accessors must check the source before the caller sees the assembled list.
        self.trusted()?;
        Ok((states?, held))
    }

    fn history_rows(&self) -> Result<Vec<StateHead>, ProjectError> {
        let (mut solves, mut saves) = (self.solves()?, self.saves()?);
        let mut states = Vec::new();
        for database in self.databases() {
            let mut found = self.link.prepare_cached(&format!(
                "SELECT id, hash, recorded, digest FROM {database}.state ORDER BY id"
            ))?;
            let mut rows = found.query([])?;
            while let Some(row) = rows.next()? {
                let (id, hash): (i64, String) = (row.get(0)?, row.get(1)?);
                let recorded: String = row.get(2)?;
                if states::state_digest(&hash, &recorded) != row.get::<_, String>(3)? {
                    return Err(ProjectError::Damaged(format!(
                        "The time of model state {hash} is not the one recorded."
                    )));
                }
                states.push(StateHead {
                    solves: solves.remove(&id).unwrap_or_default(),
                    saves: saves.remove(&id).unwrap_or_default(),
                    label: self.annotation(&format!("state:{hash}"))?,
                    state: hash,
                    recorded,
                    saved: database != "main",
                });
            }
        }
        Ok(states)
    }

    fn annotate(
        &mut self,
        target: &str,
        label: &Annotation,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let measuring = self.grant(memory, "a label", memory::FIXED)?;
        let longest: u64 = self.link.query_row(
            "SELECT ifnull(max(octet_length(name) + octet_length(tags) + octet_length(notes)), 0)
             FROM main.annotation",
            [],
            |row| row.get(0),
        )?;
        drop(measuring);
        self.trusted()?;
        let most = memory::text(memory::written(label)?)
            .saturating_add(memory::text(longest))
            .saturating_add(memory::FIXED);
        let lease = self.grant(memory, "a label", most)?;
        let before = self.added_bytes()?;
        let tags = serde_json::to_string(&label.tags).expect("text always serializes");
        let digest = label_digest(target, [&label.name, &tags, &label.notes]);
        self.link.execute(
            "INSERT OR REPLACE INTO main.annotation VALUES (?1, ?2, ?3, ?4, ?5)",
            params![target, label.name, tags, label.notes, digest],
        )?;
        self.keep(lease, before)
    }

    fn record_solve(
        &mut self,
        state: Option<i64>,
        solve: Input<'_, impl FileModel>,
        memory: &dyn Memory,
        admit: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), ProjectError> {
        let identity = solve.table.identity();
        for solved in [solve.model.state_id(), identity.state.clone()] {
            if solved != solve.state {
                return Err(ProjectError::Mismatch {
                    solved,
                    state: solve.state.to_owned(),
                });
            }
        }
        if self.solve_known(&identity.solve)? {
            return Err(ProjectError::Fixed(format!("Solve {}", identity.solve)));
        }
        // Why: Taken apart from the rows, the messages could be those of another solve.
        let context = solve.table.context().map_err(ProjectError::Refused)?;
        let head = Head {
            recorded: states::now()?,
            revision: identity.revision,
            mode: solve.mode.into(),
            solver: solve.solver,
            build: solve.build.into(),
            cases: solve.cases,
        };
        let head_bytes = memory::written(&head)?;
        let text = context.len() as u64 + identity.solve.len() as u64;
        // Why: A first solve adds the same compressed model that record_state would keep.
        let text = match state {
            Some(_) => text,
            None => text.saturating_add(solve.model.stored().len() as u64),
        };
        let written = |store: &Store| {
            let state = match state {
                Some(id) => id,
                None => store.insert_state(solve.model, solve.state, &head.recorded)?,
            };
            // Why: Use the measured JSON length, including escapes, without a growing buffer.
            let mut encoded = Vec::with_capacity(head_bytes as usize);
            serde_json::to_writer(&mut encoded, &head).expect("it was just measured");
            Ok(Written {
                name: &identity.solve,
                state,
                hash: solve.state,
                head: String::from_utf8(encoded).expect("JSON is UTF-8"),
                context: &context,
            })
        };
        self.write_solve(solve.table, written, head_bytes, text, memory, admit)
    }
}

impl Project {
    /// Record a solve once against a state already in the history.
    pub fn record_solve(
        &self,
        solve: NewSolve<'_>,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let mut store = self.ready()?;
        check_name(&solve.table.identity().solve)?;
        let state = store.state_known(solve.state)?;
        store.record_solve(Some(state), solve, memory, || Ok(()))
    }

    /// Record a completed solve and, if new, its model state in the same transaction.
    pub fn record_solved_state(
        &self,
        solve: NewSolve<'_>,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        self.record_solved_state_if(solve, memory, || Ok(()))
    }

    /// Ask the caller for final admission after inserting all rows, before committing.
    /// A refusal rolls back the whole transaction. The callback must not reenter this store.
    pub fn record_solved_state_if(
        &self,
        solve: NewSolve<'_>,
        memory: &dyn Memory,
        admit: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), ProjectError> {
        self.record_input(solve, memory, admit)
    }

    pub(crate) fn record_input(
        &self,
        solve: Input<'_, impl FileModel>,
        memory: &dyn Memory,
        admit: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), ProjectError> {
        let mut store = self.ready()?;
        check_name(&solve.table.identity().solve)?;
        let state = store.state_row(solve.state)?;
        store.record_solve(state, solve, memory, admit)
    }

    /// List every state with the solves recorded against it, in the order they were recorded.
    pub fn history(&self, memory: &dyn Memory) -> Result<Vec<StateHead>, ProjectError> {
        Ok(self.ready()?.history(memory)?.0)
    }

    /// Lend the history under its grant without holding the store lock during the reading.
    pub fn with_history<T>(
        &self,
        memory: &dyn Memory,
        read: impl FnOnce(&[StateHead]) -> T,
    ) -> Result<T, ProjectError> {
        let held = self.ready()?.history(memory)?;
        Ok(read(&held.0))
    }

    pub fn label_state(
        &self,
        state: &str,
        label: &Annotation,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let mut store = self.ready()?;
        store.state_known(state)?;
        store.annotate(&format!("state:{state}"), label, memory)
    }

    pub fn label_solve(
        &self,
        solve: &str,
        label: &Annotation,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let mut store = self.ready()?;
        if !store.solve_known(solve)? {
            return Err(ProjectError::Refused(format!(
                "The history has no solve {}.",
                shown(solve)
            )));
        }
        store.annotate(&format!("solve:{solve}"), label, memory)
    }

    /// The status and diagnostics the solve gave.
    pub fn context(&self, solve: &str, memory: &dyn Memory) -> Result<String, ProjectError> {
        let store = self.ready()?;
        let (solve, _) = store.solve_row(solve)?;
        store.sound(solve, memory)?;
        let held = store.grant(
            memory,
            "the solve's messages",
            store.context_bytes(solve, false)?,
        )?;
        let answer = store.context(solve);
        drop(held);
        store.trusted()?;
        answer
    }
}
