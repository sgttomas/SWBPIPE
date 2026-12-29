//! Read a recorded run a part at a time. Its first reading checks the whole run.
use crate::{
    Project, ProjectError, Store,
    digests::Mark,
    format::shown,
    memory::{self, Lease, Memory},
    results_read::Need,
    runs::{
        Body, Detail, ENTERED, Entered, Evaluation, Judged, KIND, Outcome, PLACE, Place, READING,
        REASON, Reason, RowRead, Run, entered_mark, given, named, reason_mark,
    },
};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use swbpipe_model_records::model::Quantity;
use swbpipe_results::reader::Row;

const RECENT: usize = 4096;

/// A recorded run as the project lists it, without its evaluations.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunHead {
    pub name: String,
    pub state: String,
    pub solve: String,
    pub recorded: String,
    pub saved: bool,
    /// What the run was given, as a digest. Two runs with the same one and other names
    /// came to other outcomes from the same inputs.
    pub given: String,
    pub within: u64,
    pub exceeding: u64,
    pub no_outcome: u64,
    pub run: Run,
}

impl RunHead {
    /// How many evaluations the run has.
    pub fn count(&self) -> u64 {
        self.within + self.exceeding + self.no_outcome
    }
}

/// Some evaluations of a run, and each result they read, once, by its place in the solve.
#[derive(Clone, Debug, PartialEq)]
pub struct RunPage {
    pub evaluations: Vec<Evaluation>,
    pub rows: BTreeMap<u64, Row>,
}

/// What an evaluation came to, as much of it as an order or a count needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub rule: usize,
    pub case: Option<usize>,
    /// Whether the limit is exceeded, or `None` without an outcome.
    pub exceeds: Option<bool>,
    pub ratio: Option<f64>,
    /// Whether a reason has the code that was asked for.
    pub coded: bool,
}

pub(crate) fn read_body(kind: &str, body: &str) -> Option<Body> {
    (kind == KIND)
        .then(|| serde_json::from_str(body).ok())
        .flatten()
}

fn unknown(ordinal: u64) -> ProjectError {
    ProjectError::Refused(format!("The run has no evaluation {ordinal}."))
}

fn altered() -> ProjectError {
    ProjectError::Damaged("Its evaluations are not the ones recorded.".into())
}

const JUDGED: &str = "ordinal, rule, load_case, exceeds, value, bound, value_in_bound_unit, ratio,
                      value_unit, bound_unit, no_ratio, inputs_converted";

struct Line {
    ordinal: i64,
    rule: i64,
    case: Option<i64>,
    exceeds: Option<i64>,
    numbers: [Option<f64>; 4],
    texts: [Option<i64>; 3],
    converted: i64,
}

impl Line {
    fn of(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            ordinal: row.get(0)?,
            rule: row.get(1)?,
            case: row.get(2)?,
            exceeds: row.get(3)?,
            numbers: [row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?],
            texts: [row.get(8)?, row.get(9)?, row.get(10)?],
            converted: row.get(11)?,
        })
    }
}

impl Line {
    // Why: A number out of its range could be read as another answer than the one recorded.
    fn fits(&self, run: &Run) -> bool {
        let among = |at: i64, of: usize| usize::try_from(at).is_ok_and(|at| at < of);
        among(self.rule, run.rules.len())
            && self.case.is_none_or(|case| among(case, run.cases.len()))
            && self.exceeds.is_none_or(|exceeds| among(exceeds, 2))
            && among(self.converted, 2)
    }
}

struct Piece {
    ordinal: i64,
    part: i64,
    number: i64,
    name: Option<i64>,
    at: Option<i64>,
}

impl Piece {
    fn of(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            ordinal: row.get(0)?,
            part: row.get(1)?,
            number: row.get(2)?,
            name: row.get(3)?,
            at: row.get(4)?,
        })
    }

    fn name(&self) -> Result<i64, ProjectError> {
        self.name.ok_or_else(altered)
    }

    fn at(&self) -> Result<i64, ProjectError> {
        self.at.ok_or_else(altered)
    }
}

struct Seen<'a> {
    store: &'a Store,
    longest: usize,
    labels: HashMap<i64, Mark>,
    reasons: Vec<Mark>,
    entered: Vec<Mark>,
}

impl Seen<'_> {
    fn label(&mut self, id: i64) -> Result<Mark, ProjectError> {
        if let Some(mark) = self.labels.get(&id) {
            return Ok(*mark);
        }
        if self.labels.len() >= RECENT {
            self.labels.clear();
        }
        let mark = self.store.label_mark(id, self.longest)?;
        self.labels.insert(id, mark);
        Ok(mark)
    }

    fn detail(&mut self, piece: &Piece) -> Result<Detail, ProjectError> {
        let listed = |marks: &[Mark], at: i64| {
            let mark = usize::try_from(at).ok().and_then(|at| marks.get(at));
            mark.copied().ok_or_else(altered)
        };
        let (mut name, mut with, mut at) = (None, None, 0);
        match piece.part {
            PLACE => {
                name = Some(self.label(piece.name()?)?);
                with = piece.at.map(|id| self.label(id)).transpose()?;
            }
            READING => {
                name = Some(self.label(piece.name()?)?);
                at = piece.at()?;
            }
            REASON => with = Some(listed(&self.reasons, piece.at()?)?),
            ENTERED => with = Some(listed(&self.entered, piece.at()?)?),
            _ => return Err(altered()),
        }
        if matches!(piece.part, REASON | ENTERED) && piece.name.is_some() {
            return Err(altered());
        }
        Ok(Detail {
            part: piece.part,
            name,
            with,
            at,
        })
    }
}

impl Store {
    fn of_run(&self, id: i64, error: ProjectError) -> ProjectError {
        match (error, self.entry_name(id)) {
            (ProjectError::Damaged(reason), Ok(name)) if !reason.contains(&name) => {
                ProjectError::Damaged(format!("Run {name}: {reason}"))
            }
            (error, _) => error,
        }
    }

    fn run_row(&self, name: &str) -> Result<(&'static str, i64), ProjectError> {
        match self.entry_row(name)? {
            Some((database, id, kind)) if kind == KIND => Ok((database, id)),
            _ => Err(ProjectError::Refused(format!(
                "The project has no run {}.",
                shown(name)
            ))),
        }
    }

    pub(crate) fn sound_run(&self, id: i64, memory: &dyn Memory) -> Result<(), ProjectError> {
        if !self.checked_runs.borrow().contains(&id) {
            self.compare_run(id, memory)
                .map_err(|error| self.of_run(id, error))?;
            self.checked_runs.borrow_mut().insert(id);
        }
        Ok(())
    }

    // Why: Each different reason and entered value is read once, however many evaluations share it.
    fn marks(
        &self,
        (table, number, texts): (&str, &str, &[&str]),
        entry: i64,
        (count, longest): (u64, u64),
        mark: impl Fn(&rusqlite::Row<'_>) -> Result<Mark, ProjectError>,
    ) -> Result<Vec<Mark>, ProjectError> {
        let database = self.holder("entry", entry);
        let sizes: Vec<_> = texts
            .iter()
            .map(|text| format!("octet_length({text})"))
            .collect();
        let small = format!("{} <= ?2", sizes.join(" + "));
        let read: String = texts
            .iter()
            .map(|text| format!(", CASE WHEN {small} THEN {text} END"))
            .collect();
        // Why: A text that damage made longer is refused without being read.
        let mut found = self.link.prepare_cached(&format!(
            "SELECT number, {small}, {number}{read} FROM {database}.{table}
             WHERE entry = ?1 ORDER BY number"
        ))?;
        let mut rows = found.query(params![entry, longest])?;
        let mut marks = Vec::new();
        while let Some(row) = rows.next()? {
            let next = marks.len() as i64;
            if row.get::<_, i64>(0)? != next
                || marks.len() as u64 >= count
                || !row.get::<_, bool>(1)?
            {
                return Err(altered());
            }
            marks.push(mark(row)?);
        }
        match marks.len() as u64 == count {
            true => Ok(marks),
            false => Err(altered()),
        }
    }

    fn compare_run(&self, id: i64, memory: &dyn Memory) -> Result<(), ProjectError> {
        let database = self.holder("entry", id);
        let _own = memory::measured(memory, "checking a run", || self.entry_price(database, id))?;
        let text = self.check_entry(database, id)?;
        let body = read_body(KIND, &text).ok_or_else(|| {
            ProjectError::Refused(
                "This version of SWBPIPE cannot read the run. It stays in the project.".into(),
            )
        })?;
        let bindings = body.run.library_bindings().map_err(ProjectError::Damaged)?;
        let known = body.reasons.saturating_add(body.entered);
        let most = memory::text(known.saturating_mul(size_of::<Mark>() as u64))
            .saturating_add(memory::text(body.longest))
            .saturating_add(RECENT as u64 * 128)
            .saturating_add(memory::FIXED);
        let _held = memory::take(memory, "checking a run", most)?;
        let (state, solve) = self.run_of(id)?;
        let made = given(
            &body.run,
            &self.state_hash(state)?,
            &self.solve_name(solve)?,
        );
        if made != body.given {
            return Err(altered());
        }
        let mut seen = Seen {
            store: self,
            longest: body.longest as usize,
            labels: HashMap::new(),
            reasons: self.marks(
                ("reason", "NULL", &["code", "subject", "message"]),
                id,
                (body.reasons, body.longest),
                |row| {
                    let text = |at| Ok::<_, rusqlite::Error>(row.get_ref(at)?.as_str()?);
                    Ok(reason_mark(text(3)?, text(4)?, text(5)?))
                },
            )?,
            entered: self.marks(
                ("entered", "value", &["input", "unit"]),
                id,
                (body.entered, body.longest),
                |row| {
                    let text = |at| Ok::<_, rusqlite::Error>(row.get_ref(at)?.as_str()?);
                    let (input, value, unit) = (text(3)?, row.get(2)?, text(4)?);
                    if !bindings.agrees(input, value, unit) {
                        return Err(altered());
                    }
                    Ok(entered_mark(input, value, unit))
                },
            )?,
        };
        let mut stream = named(&body.run, &body.given);
        let mut lines = self.link.prepare(&format!(
            "SELECT {JUDGED} FROM {database}.evaluation WHERE entry = ?1 ORDER BY ordinal"
        ))?;
        let mut lines = lines.query([id])?;
        let mut pieces = self.link.prepare(&format!(
            "SELECT ordinal, part, number, name, at FROM {database}.detail
             WHERE entry = ?1 ORDER BY ordinal, part, number"
        ))?;
        let mut pieces = pieces.query([id])?;
        let mut piece = pieces.next()?.map(Piece::of).transpose()?;
        let mut next = 0;
        while let Some(line) = lines.next()? {
            let line = Line::of(line)?;
            if line.ordinal != next || !line.fits(&body.run) {
                return Err(altered());
            }
            next += 1;
            let mut judged = Judged {
                rule: line.rule,
                case: line.case,
                exceeds: line.exceeds,
                numbers: line.numbers,
                converted: line.converted,
                ..Judged::default()
            };
            for (at, text) in line.texts.into_iter().enumerate() {
                judged.texts[at] = text.map(|id| seen.label(id)).transpose()?;
            }
            judged.add_to(&mut stream);
            let mut last = (0, -1);
            while let Some(one) = piece.take_if(|one| one.ordinal == line.ordinal) {
                let expected = if one.part == last.0 { last.1 + 1 } else { 0 };
                if one.number != expected {
                    return Err(altered());
                }
                last = (one.part, one.number);
                seen.detail(&one)?.add_to(&mut stream);
                piece = pieces.next()?.map(Piece::of).transpose()?;
            }
            stream.whole(0);
        }
        if piece.is_some()
            || next as u64 != body.count()
            || stream.finish() != self.entry_name(id)?
        {
            return Err(altered());
        }
        Ok(())
    }

    fn run_of(&self, id: i64) -> Result<(i64, i64), ProjectError> {
        let database = self.holder("entry", id);
        Ok(self.link.query_row(
            &format!("SELECT state, solve FROM {database}.entry WHERE id = ?1"),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?)
    }

    fn line(&self, entry: i64, ordinal: u64) -> Result<Line, ProjectError> {
        let database = self.holder("entry", entry);
        self.link
            .prepare_cached(&format!(
                "SELECT {JUDGED} FROM {database}.evaluation WHERE entry = ?1 AND ordinal = ?2"
            ))?
            .query_row(params![entry, ordinal], Line::of)
            .optional()?
            .ok_or_else(|| unknown(ordinal))
    }

    fn details(
        &self,
        entry: i64,
        ordinal: u64,
        mut see: impl FnMut(Piece) -> Result<(), ProjectError>,
    ) -> Result<(), ProjectError> {
        let database = self.holder("entry", entry);
        let mut found = self.link.prepare_cached(&format!(
            "SELECT ordinal, part, number, name, at FROM {database}.detail
             WHERE entry = ?1 AND ordinal = ?2 ORDER BY part, number"
        ))?;
        let mut rows = found.query(params![entry, ordinal])?;
        while let Some(row) = rows.next()? {
            see(Piece::of(row)?)?;
        }
        Ok(())
    }

    fn reason(&self, entry: i64, number: i64) -> Result<Reason, ProjectError> {
        let database = self.holder("entry", entry);
        Ok(self
            .link
            .prepare_cached(&format!(
                "SELECT code, subject, message FROM {database}.reason
                 WHERE entry = ?1 AND number = ?2"
            ))?
            .query_row([entry, number], |row| {
                Ok(Reason {
                    code: row.get(0)?,
                    subject: row.get(1)?,
                    message: row.get(2)?,
                })
            })?)
    }

    fn entered(&self, entry: i64, number: i64) -> Result<Entered, ProjectError> {
        let database = self.holder("entry", entry);
        Ok(self
            .link
            .prepare_cached(&format!(
                "SELECT input, value, unit FROM {database}.entered
                 WHERE entry = ?1 AND number = ?2"
            ))?
            .query_row([entry, number], |row| {
                Ok(Entered {
                    input_id: row.get(0)?,
                    read: Quantity {
                        value: row.get(1)?,
                        unit: row.get(2)?,
                    },
                })
            })?)
    }

    // Why: SQLite keeps the length of a text beside it, so no text is read to price a page.
    fn evaluations_price(
        &self,
        entry: i64,
        ordinals: impl Iterator<Item = u64>,
    ) -> Result<(u64, usize), ProjectError> {
        let database = self.holder("entry", entry);
        let label = |id: i64| -> Result<u64, ProjectError> {
            let database = self.holder("label", id);
            Ok(self
                .link
                .prepare_cached(&format!(
                    "SELECT octet_length(text) FROM {database}.label WHERE id = ?1"
                ))?
                .query_row([id], |row| row.get(0))?)
        };
        let listed = |table: &str, sizes: &str, number: i64| -> Result<u64, ProjectError> {
            Ok(self
                .link
                .prepare_cached(&format!(
                    "SELECT {sizes} FROM {database}.{table} WHERE entry = ?1 AND number = ?2"
                ))?
                .query_row([entry, number], |row| row.get(0))?)
        };
        let (mut bytes, mut readings) = (memory::FIXED, 0);
        for ordinal in ordinals {
            // Why: A page that is refused must not have read a value.
            let texts: [Option<i64>; 3] = self
                .link
                .prepare_cached(&format!(
                    "SELECT value_unit, bound_unit, no_ratio FROM {database}.evaluation
                     WHERE entry = ?1 AND ordinal = ?2"
                ))?
                .query_row(params![entry, ordinal], |row| {
                    Ok([row.get(0)?, row.get(1)?, row.get(2)?])
                })
                .optional()?
                .ok_or_else(|| unknown(ordinal))?;
            bytes = bytes.saturating_add(1024);
            for id in texts.into_iter().flatten() {
                bytes = bytes.saturating_add(memory::text(label(id)?));
            }
            self.details(entry, ordinal, |piece| {
                let text = match piece.part {
                    PLACE => label(piece.name()?)? + piece.at.map(label).transpose()?.unwrap_or(0),
                    READING => {
                        readings += 1;
                        label(piece.name()?)?
                    }
                    REASON => {
                        let sizes =
                            "octet_length(code) + octet_length(subject) + octet_length(message)";
                        listed("reason", sizes, piece.at()?)?
                    }
                    _ => {
                        let sizes = "octet_length(input) + octet_length(unit)";
                        listed("entered", sizes, piece.at()?)?
                    }
                };
                bytes = bytes.saturating_add(memory::text(text)).saturating_add(256);
                Ok(())
            })?;
        }
        Ok((bytes, readings))
    }

    fn evaluation(&self, entry: i64, ordinal: u64) -> Result<Evaluation, ProjectError> {
        let line = self.line(entry, ordinal)?;
        let mut evaluation = Evaluation {
            rule: line.rule as usize,
            case: line.case.map(|case| case as usize),
            places: Vec::new(),
            result: Err(Vec::new()),
            readings: Vec::new(),
            entered: Vec::new(),
            inputs_converted: line.converted != 0,
        };
        if let Some(exceeds) = line.exceeds {
            let [value, limit, in_limit, ratio] = line.numbers;
            let text = |at: usize| line.texts[at].map(|id| self.label(id)).transpose();
            let quantity = |value: Option<f64>, unit: Option<String>| {
                Some(Quantity {
                    value: value?,
                    unit: unit?,
                })
            };
            evaluation.result = Ok(Outcome {
                exceeds: exceeds != 0,
                value: quantity(value, text(0)?),
                limit: quantity(limit, text(1)?),
                value_in_limit_unit: in_limit,
                ratio: match ratio {
                    Some(ratio) => Ok(ratio),
                    None => Err(text(2)?.ok_or_else(altered)?),
                },
            });
        }
        self.details(entry, ordinal, |piece| {
            match piece.part {
                PLACE => evaluation.places.push(Place {
                    entity: self.label(piece.name()?)?,
                    location: piece.at.map(|id| self.label(id)).transpose()?,
                }),
                READING => evaluation.readings.push(RowRead {
                    input_id: self.label(piece.name()?)?,
                    ordinal: piece.at()? as u64,
                }),
                REASON => match &mut evaluation.result {
                    Err(reasons) => reasons.push(self.reason(entry, piece.at()?)?),
                    Ok(_) => return Err(altered()),
                },
                _ => evaluation.entered.push(self.entered(entry, piece.at()?)?),
            }
            Ok(())
        })?;
        Ok(evaluation)
    }

    fn head(&self, database: &str, id: i64) -> Result<Option<RunHead>, ProjectError> {
        // Why: A head that damage made unreadable must not pass for one of a later version.
        let text = self.check_entry(database, id)?;
        let Some(body) = read_body(KIND, &text) else {
            return Ok(None);
        };
        let (name, recorded) = self
            .link
            .prepare_cached(&format!(
                "SELECT name, recorded FROM {database}.entry WHERE id = ?1"
            ))?
            .query_row([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let (state, solve) = self.run_of(id)?;
        let state = self.state_hash(state)?;
        let solve = self.solve_name(solve)?;
        if given(&body.run, &state, &solve) != body.given {
            return Err(ProjectError::Damaged(format!(
                "Run {name}: Its inputs are not the ones recorded."
            )));
        }
        body.run
            .library_bindings()
            .map_err(|why| self.of_run(id, ProjectError::Damaged(why)))?;
        Ok(Some(RunHead {
            name,
            state,
            solve,
            recorded,
            saved: database != "main",
            given: body.given,
            within: body.within,
            exceeding: body.exceeding,
            no_outcome: body.no_outcome,
            run: body.run,
        }))
    }

    fn runs_price(&self) -> Result<u64, ProjectError> {
        let mut bytes = memory::FIXED;
        for database in self.databases() {
            let (all, rows, text): (u64, u64, u64) = self.link.query_row(
                &format!(
                    "SELECT count(*), count(*) FILTER (WHERE kind = ?1),
                     ifnull(sum(octet_length(body)) FILTER (WHERE kind = ?1), 0)
                     FROM {database}.entry"
                ),
                [KIND],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            self.complete(database, "entry", all)?;
            bytes = bytes
                .saturating_add(rows.saturating_mul(4096))
                .saturating_add(text.saturating_mul(24));
        }
        Ok(bytes)
    }
}

impl Project {
    /// List the runs in the order they were recorded, without reading an evaluation.
    ///
    /// `entries` also names a run that only a later version of SWBPIPE can read.
    pub fn runs(&self, memory: &dyn Memory) -> Result<Vec<RunHead>, ProjectError> {
        let store = self.ready()?;
        let _held = memory::measured(memory, "the runs of rule packs", || store.runs_price())?;
        let mut heads = Vec::new();
        for database in store.databases() {
            let mut found = store.link.prepare_cached(&format!(
                "SELECT id FROM {database}.entry WHERE kind = ?1 ORDER BY id"
            ))?;
            for id in found.query_map([KIND], |row| row.get(0))? {
                heads.extend(store.head(database, id?)?);
            }
        }
        Ok(heads)
    }

    /// Read what a run was given and how many evaluations came to what.
    pub fn run(&self, name: &str, memory: &dyn Memory) -> Result<RunHead, ProjectError> {
        self.with_run(name, memory, |head| head)
    }

    /// Hold the checked head's memory while reading the evaluations that refer to it.
    pub fn with_run<T>(
        &self,
        name: &str,
        memory: &dyn Memory,
        read: impl FnOnce(RunHead) -> T,
    ) -> Result<T, ProjectError> {
        let store = self.ready()?;
        let (database, id) = store.run_row(name)?;
        store.sound_run(id, memory)?;
        let _held = memory::measured(memory, "a run", || store.entry_price(database, id))?;
        let head = store.head(database, id)?.ok_or_else(altered)?;
        drop(store);
        Ok(read(head))
    }

    /// Read evaluations in the order of the run. A page past its end is shorter or empty.
    pub fn run_page(
        &self,
        name: &str,
        first: u64,
        count: u64,
        memory: &dyn Memory,
    ) -> Result<RunPage, ProjectError> {
        self.with_run_page(name, first, count, memory, |page| page)
    }

    /// Hold the page's grant while the caller consumes its evaluations and result rows.
    pub fn with_run_page<T>(
        &self,
        name: &str,
        first: u64,
        count: u64,
        memory: &dyn Memory,
        read: impl FnOnce(RunPage) -> T,
    ) -> Result<T, ProjectError> {
        let leased = self.read_run(name, memory, |all| {
            first.min(all)..first.saturating_add(count).min(all)
        })?;
        Ok(read(leased.0))
    }

    /// Read these evaluations in the order asked for.
    pub fn run_at(
        &self,
        name: &str,
        ordinals: &[u64],
        memory: &dyn Memory,
    ) -> Result<RunPage, ProjectError> {
        Ok(self.read_run(name, memory, |_| ordinals.iter().copied())?.0)
    }

    fn read_run<I: Iterator<Item = u64> + Clone>(
        &self,
        name: &str,
        memory: &dyn Memory,
        ordinals: impl FnOnce(u64) -> I,
    ) -> Result<(RunPage, Box<dyn Lease>), ProjectError> {
        let (id, ordinals, solve, bytes, readings) = {
            let store = self.ready()?;
            let (_, id) = store.run_row(name)?;
            store.sound_run(id, memory)?;
            let ordinals = ordinals(store.evaluations(id)?);
            let (_, solve) = store.run_of(id)?;
            let _measuring = memory::take(memory, "evaluations of a run", memory::FIXED)?;
            let (bytes, readings) = store.evaluations_price(id, ordinals.clone())?;
            (id, ordinals, store.solve_name(solve)?, bytes, readings)
        };
        // Why: Evaluations that read no result need nothing of the solve.
        let table = match readings {
            0 => None,
            _ => Some(self.table(&solve)?),
        };
        let store = self.ready()?;
        let mut most = bytes;
        if let Some(table) = &table {
            table.sound_in(&store, memory)?;
            most = most.saturating_add(table.price(&Need::Rows(readings))?);
        }
        let held = memory::take(memory, "evaluations of a run", most)?;
        let evaluations: Result<Vec<_>, _> = ordinals.map(|at| store.evaluation(id, at)).collect();
        let evaluations = evaluations.map_err(|error| store.of_run(id, error))?;
        let read = evaluations.iter().flat_map(|one| &one.readings);
        let read = read.map(|reading| reading.ordinal).collect();
        let rows = match &table {
            Some(table) => table.rows_in(&store, &read)?,
            None => BTreeMap::new(),
        };
        Ok((RunPage { evaluations, rows }, held))
    }

    /// What each evaluation came to, in the order of the run, and whether a reason has this code.
    pub fn standings(
        &self,
        name: &str,
        code: &str,
        memory: &dyn Memory,
    ) -> Result<Vec<Standing>, ProjectError> {
        let store = self.ready()?;
        let (database, id) = store.run_row(name)?;
        store.sound_run(id, memory)?;
        let count = store.evaluations(id)?;
        let longest: u64 = store.link.query_row(
            &format!(
                "SELECT ifnull(max(octet_length(code)), 0) FROM {database}.reason WHERE entry = ?1"
            ),
            [id],
            |row| row.get(0),
        )?;
        let most = count
            .saturating_mul(size_of::<Standing>() as u64)
            .saturating_add(memory::text(longest).saturating_mul(2))
            .saturating_add(memory::FIXED);
        // Why: SQLite copies what it looks for, and the run holds no longer code.
        let code = (code.len() as u64 <= longest).then_some(code);
        let _held = memory::take(memory, "the outcomes of a run", most)?;
        let mut standings = Vec::with_capacity(count as usize);
        let mut found = store.link.prepare_cached(&format!(
            "SELECT rule, load_case, exceeds, ratio, e.exceeds IS NULL AND EXISTS (
               SELECT 1 FROM {database}.detail d
               JOIN {database}.reason r ON r.entry = d.entry AND r.number = d.at
               WHERE d.entry = e.entry AND d.ordinal = e.ordinal AND d.part = {REASON}
               AND r.code = ?2)
             FROM {database}.evaluation e WHERE entry = ?1 ORDER BY ordinal"
        ))?;
        let mut rows = found.query(params![id, code])?;
        while let Some(row) = rows.next()? {
            standings.push(Standing {
                rule: row.get(0)?,
                case: row.get(1)?,
                exceeds: row.get(2)?,
                ratio: row.get(3)?,
                coded: row.get(4)?,
            });
        }
        Ok(standings)
    }
}

impl Store {
    fn evaluations(&self, entry: i64) -> Result<u64, ProjectError> {
        let database = self.holder("entry", entry);
        // Why: A sound run numbers its evaluations from 0 without a gap.
        Ok(self.link.query_row(
            &format!(
                "SELECT ifnull(max(ordinal) + 1, 0) FROM {database}.evaluation WHERE entry = ?1"
            ),
            [entry],
            |row| row.get(0),
        )?)
    }
}
