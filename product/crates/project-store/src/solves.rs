//! A recorded solve belongs to the state whose model it solved. Its labels can change, it cannot.
use crate::{
    Project, ProjectError, Store,
    format::{check_name, nameable, shown},
    memory::{self, Memory},
    results_write::Written,
    states::{self, check_save},
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use swbpipe_model_records::model::Model;
use swbpipe_results::reader::Held;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Solver {
    Person,
    Assistant,
}

/// How one case or combination ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "end", rename_all = "snake_case", deny_unknown_fields)]
pub enum CaseEnd {
    Solved {},
    SolvedWithWarning { warnings: Vec<String> },
    NotSolved { reason: String, places: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseOutcome {
    /// `load_case` or `combination`, as in the result rows.
    pub basis: String,
    pub id: String,
    pub result: CaseEnd,
}

/// A solve to record against a state already in the history.
pub struct NewSolve<'a> {
    pub state: &'a str,
    /// The model the solve was given.
    pub model: &'a Model,
    pub table: &'a Held,
    /// The solve's status and diagnostics, as the solve gave them.
    pub context: &'a str,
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

impl Store {
    pub(crate) fn state_hash(&self, id: i64) -> Result<String, ProjectError> {
        let database = self.holder("state", id);
        self.link
            .prepare_cached(&format!("SELECT hash FROM {database}.state WHERE id = ?1"))?
            .query_row([id], |row| row.get(0))
            .optional()?
            .ok_or_else(|| ProjectError::Damaged("It names a model state it does not hold.".into()))
    }

    fn solve_known(&self, name: &str) -> Result<bool, ProjectError> {
        for database in self.databases().filter(|_| nameable(name)) {
            if self
                .link
                .prepare_cached(&format!("SELECT 1 FROM {database}.solve WHERE name = ?1"))?
                .exists([name])?
            {
                return Ok(true);
            }
        }
        Ok(false)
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
                    "SELECT name, tags, notes FROM {database}.annotation WHERE target = ?1"
                ))?
                .query_row([target], |row| {
                    Ok((row.get(0)?, row.get::<_, String>(1)?, row.get(2)?))
                })
                .optional()?;
            if let Some((name, tags, notes)) = found {
                let tags = serde_json::from_str(&tags)
                    .map_err(|_| ProjectError::Damaged("A label's tags are unreadable.".into()))?;
                return Ok(Annotation { name, tags, notes });
            }
        }
        Ok(Annotation::default())
    }

    fn solves_of(&self, state: i64, hash: &str) -> Result<Vec<SolveHead>, ProjectError> {
        let mut solves = Vec::new();
        for database in self.databases() {
            let mut found = self.link.prepare_cached(&format!(
                "SELECT name, head, layout FROM {database}.solve WHERE state = ?1 ORDER BY id"
            ))?;
            let mut rows = found.query([state])?;
            while let Some(row) = rows.next()? {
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
                solves.push(SolveHead {
                    label: self.annotation(&format!("solve:{name}"))?,
                    solve: name,
                    state: hash.to_owned(),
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
        let mut bytes = memory::FIXED;
        for database in self.databases() {
            for (table, columns) in [
                ("state", "0"),
                ("save", "octet_length(recorded)"),
                ("solve", "octet_length(head) + octet_length(name)"),
                (
                    "annotation",
                    "octet_length(name) + octet_length(tags) + octet_length(notes)",
                ),
            ] {
                let (rows, text): (u64, u64) = self.link.query_row(
                    &format!("SELECT count(*), ifnull(sum({columns}), 0) FROM {database}.{table}"),
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?;
                if table != "annotation" {
                    self.complete(database, table, rows)?;
                }
                bytes = bytes
                    .saturating_add(rows.saturating_mul(2048))
                    .saturating_add(text.saturating_mul(12));
            }
        }
        Ok(bytes)
    }

    fn saves_of(&self, state: i64, hash: &str) -> Result<Vec<String>, ProjectError> {
        let Some(base) = &self.base else {
            return Ok(Vec::new());
        };
        self.link
            .prepare_cached(&format!(
                "SELECT id, recorded, digest FROM {}.save WHERE state = ?1 ORDER BY id",
                base.database
            ))?
            .query_map([state], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .map(|save| check_save(hash, save?))
            .collect()
    }

    fn history(&self, memory: &dyn Memory) -> Result<Vec<StateHead>, ProjectError> {
        let _held = memory::measured(memory, "the history", || self.history_price())?;
        let mut states = Vec::new();
        for database in self.databases() {
            let mut found = self.link.prepare_cached(&format!(
                "SELECT id, hash, recorded FROM {database}.state ORDER BY id"
            ))?;
            let mut rows = found.query([])?;
            while let Some(row) = rows.next()? {
                let hash: String = row.get(1)?;
                states.push(StateHead {
                    solves: self.solves_of(row.get(0)?, &hash)?,
                    saves: self.saves_of(row.get(0)?, &hash)?,
                    label: self.annotation(&format!("state:{hash}"))?,
                    state: hash,
                    recorded: row.get(2)?,
                    saved: database != "main",
                });
            }
        }
        // Why: A save of a state the file does not hold would otherwise be left out unseen.
        let saves: usize = states.iter().map(|state| state.saves.len()).sum();
        if saves as i64 != self.last("save") {
            return Err(ProjectError::Damaged(
                "One of its saves names a model state it does not hold.".into(),
            ));
        }
        Ok(states)
    }

    fn annotate(
        &mut self,
        target: &str,
        label: &Annotation,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let most = memory::text(memory::written(label)?).saturating_add(memory::FIXED);
        let lease = memory::take(memory, "a label", most)?;
        let before = self.added_bytes()?;
        self.link.execute(
            "INSERT OR REPLACE INTO main.annotation VALUES (?1, ?2, ?3, ?4)",
            params![
                target,
                label.name,
                serde_json::to_string(&label.tags).expect("text always serializes"),
                label.notes
            ],
        )?;
        self.keep(lease, before)
    }
}

impl Project {
    /// Record a solve once, against the state whose model it solved.
    pub fn record_solve(
        &self,
        solve: NewSolve<'_>,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let mut store = self.ready()?;
        check_name(&solve.table.identity().solve)?;
        let state = store.state_known(solve.state)?;
        let identity = solve.table.identity();
        for solved in [solve.model.state_id(), identity.state.clone()] {
            if solved != solve.state {
                return Err(ProjectError::Mismatch {
                    solved,
                    state: solve.state.to_owned(),
                });
            }
        }
        if store.solve_known(&identity.solve)? {
            return Err(ProjectError::Fixed(format!("Solve {}", identity.solve)));
        }
        let head = Head {
            recorded: states::now()?,
            revision: identity.revision,
            mode: solve.mode.into(),
            solver: solve.solver,
            build: solve.build.into(),
            cases: solve.cases,
        };
        let text = memory::written(&head)? + solve.context.len() as u64;
        let text = text + identity.solve.len() as u64;
        let written = || {
            Ok(Written {
                name: &identity.solve,
                state,
                hash: solve.state,
                head: serde_json::to_string(&head).expect("it was just measured"),
                context: solve.context,
            })
        };
        store.write_solve(solve.table, written, text, memory)
    }

    /// List every state with the solves recorded against it, in the order they were recorded.
    pub fn history(&self, memory: &dyn Memory) -> Result<Vec<StateHead>, ProjectError> {
        self.ready()?.history(memory)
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
        let _held = memory::take(memory, "the solve's messages", store.context_bytes(solve)?)?;
        store.context(solve)
    }
}
