//! A run of a rule pack on a recorded solve, kept whole: what it was given and what it gave.
use crate::{
    LibraryInput, Project, ProjectError, Source, Store,
    digests::{Mark, Stream, mark},
    entries::{entry_digest, insert_entry},
    format::{check_file, shown},
    library_input::LibraryBindings,
    memory::{self, Lease, Memory},
    results_write::Names,
    states,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use swbpipe_model_records::model::Quantity;

pub(crate) const KIND: &str = "run";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunRule {
    pub id: String,
    pub name: String,
    /// How the rule tests its value against its limit, if it says.
    pub relation: Option<String>,
}

/// A warning the solve gave about a case, by its code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunWarning {
    pub case: String,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunCase {
    /// `load_case` or `combination`, as in the result rows.
    pub basis: String,
    pub id: String,
    pub name: String,
    pub warnings: Vec<RunWarning>,
}

/// What a run was given and what it says of the pack as a whole. Its evaluations come beside it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub source: Source,
    pub pack_id: String,
    pub pack: String,
    pub language_version: String,
    /// The SWBPIPE version that evaluated the pack.
    pub swbpipe_version: String,
    pub library: Vec<LibraryInput>,
    /// The rules in the order of the pack.
    pub rules: Vec<RunRule>,
    pub cases: Vec<RunCase>,
    pub warnings_of_no_case: Vec<String>,
    pub rules_without_a_case: Vec<String>,
}

/// A record of the model, and the station on it where there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub entity: String,
    pub location: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub exceeds: bool,
    pub value: Option<Quantity>,
    /// The limit in the unit the person wrote.
    pub limit: Option<Quantity>,
    pub value_in_limit_unit: Option<f64>,
    /// How near the value is to its limit, or the code of why that has no number.
    pub ratio: Result<f64, String>,
}

/// Why an evaluation has no outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason {
    pub code: String,
    pub subject: String,
    pub message: String,
}

/// A result the evaluation read, by its row in the solve. The solve holds its number and unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowRead {
    pub input_id: String,
    pub ordinal: u64,
}

/// A value the evaluation read from the model, the pack or a library, as it was entered.
#[derive(Clone, Debug, PartialEq)]
pub struct Entered {
    pub input_id: String,
    pub read: Quantity,
}

/// One rule on one case or combination at one place.
#[derive(Clone, Debug, PartialEq)]
pub struct Evaluation {
    /// Its place among the run's rules.
    pub rule: usize,
    /// Its place among the run's cases, or `None` when the rule has none.
    pub case: Option<usize>,
    pub places: Vec<Place>,
    pub result: Result<Outcome, Vec<Reason>>,
    pub readings: Vec<RowRead>,
    pub entered: Vec<Entered>,
    pub inputs_converted: bool,
}

/// The name of a run in the project, and whether this recording made it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Recorded {
    pub name: String,
    pub new: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
    pub(crate) run: Run,
    pub(crate) given: String,
    pub(crate) within: u64,
    pub(crate) exceeding: u64,
    pub(crate) no_outcome: u64,
    pub(crate) longest: u64,
    pub(crate) reasons: u64,
    pub(crate) entered: u64,
}

impl Body {
    pub(crate) fn count(&self) -> u64 {
        self.within
            .saturating_add(self.exceeding)
            .saturating_add(self.no_outcome)
    }
}

pub(crate) const PLACE: i64 = 1;
pub(crate) const READING: i64 = 2;
pub(crate) const REASON: i64 = 3;
pub(crate) const ENTERED: i64 = 4;

// Why: Texts stand here by their digests, so a check need not hold or repeat them.
#[derive(Default)]
pub(crate) struct Judged {
    pub(crate) rule: i64,
    pub(crate) case: Option<i64>,
    pub(crate) exceeds: Option<i64>,
    pub(crate) numbers: [Option<f64>; 4],
    pub(crate) texts: [Option<Mark>; 3],
    pub(crate) converted: i64,
}

impl Judged {
    pub(crate) fn add_to(&self, stream: &mut Stream) {
        stream.whole(self.rule);
        stream.maybe(self.case);
        stream.maybe(self.exceeds);
        self.numbers.iter().for_each(|one| stream.number(*one));
        self.texts.iter().for_each(|text| stream.mark(*text));
        stream.whole(self.converted);
    }
}

pub(crate) struct Detail {
    pub(crate) part: i64,
    pub(crate) name: Option<Mark>,
    pub(crate) with: Option<Mark>,
    pub(crate) at: i64,
}

impl Detail {
    pub(crate) fn add_to(&self, stream: &mut Stream) {
        stream.whole(self.part);
        stream.mark(self.name);
        stream.mark(self.with);
        stream.whole(self.at);
    }
}

pub(crate) fn reason_mark(code: &str, subject: &str, message: &str) -> Mark {
    let mut stream = Stream::default();
    for text in [code, subject, message] {
        stream.text(text.as_bytes());
    }
    stream.half()
}

pub(crate) fn entered_mark(input: &str, value: f64, unit: &str) -> Mark {
    let mut stream = Stream::default();
    stream.text(input.as_bytes());
    stream.number(Some(value));
    stream.text(unit.as_bytes());
    stream.half()
}

fn json(part: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(part).expect("it was just measured")
}

pub(crate) fn given(run: &Run, state: &str, solve: &str) -> String {
    let mut stream = Stream::default();
    for text in [state, solve, &run.pack_id, &run.pack, &run.language_version] {
        stream.text(text.as_bytes());
    }
    stream.text(&json(&run.source));
    stream.text(&json(&run.library));
    stream.finish()
}

// Why: The version and the time are left out. The same answer from a later version is no other run.
pub(crate) fn named(run: &Run, given: &str) -> Stream {
    let mut stream = Stream::default();
    stream.text(given.as_bytes());
    stream.text(&json(&run.rules));
    stream.text(&json(&run.cases));
    stream.text(&json(&run.warnings_of_no_case));
    stream.text(&json(&run.rules_without_a_case));
    stream
}

const MORE: usize = 4096;
const EACH: u64 = 128;

// Why: Only reading the evaluations shows how many texts differ, so memory is taken as they are found.
struct Found<'a> {
    memory: &'a dyn Memory,
    held: Vec<Box<dyn Lease>>,
    labels: HashSet<Mark>,
    reasons: HashMap<Mark, i64>,
    entered: HashMap<Mark, i64>,
    text: u64,
    longest: u64,
    details: u64,
}

impl Found<'_> {
    fn room(&mut self) -> Result<(), ProjectError> {
        let found = self.labels.len() + self.reasons.len() + self.entered.len();
        if found >= self.held.len() * MORE {
            let bytes = MORE as u64 * EACH;
            self.held
                .push(memory::take(self.memory, "recording a run", bytes)?);
        }
        Ok(())
    }

    fn size(&self) -> (u64, usize) {
        let texts = self.labels.len() + self.reasons.len() + self.entered.len();
        (self.text, texts)
    }

    fn sized(&mut self, bytes: usize) {
        self.text = self.text.saturating_add(bytes as u64);
        self.longest = self.longest.max(bytes as u64);
    }

    fn label(&mut self, text: &str) -> Result<Mark, ProjectError> {
        self.room()?;
        let mark = mark(text);
        if self.labels.insert(mark) {
            self.sized(text.len());
        }
        Ok(mark)
    }

    fn reason(&mut self, reason: &Reason) -> Result<Mark, ProjectError> {
        self.room()?;
        let mark = reason_mark(&reason.code, &reason.subject, &reason.message);
        let next = self.reasons.len() as i64;
        if *self.reasons.entry(mark).or_insert(next) == next {
            self.sized(reason.code.len() + reason.subject.len() + reason.message.len());
        }
        Ok(mark)
    }

    fn entered(&mut self, entered: &Entered) -> Result<Mark, ProjectError> {
        self.room()?;
        let mark = entered_mark(&entered.input_id, entered.read.value, &entered.read.unit);
        let next = self.entered.len() as i64;
        if *self.entered.entry(mark).or_insert(next) == next {
            self.sized(entered.input_id.len() + entered.read.unit.len());
        }
        Ok(mark)
    }
}

fn changed() -> ProjectError {
    refuse("The run changed while it was being recorded.".into())
}

fn refuse(why: String) -> ProjectError {
    ProjectError::Refused(why)
}

impl Found<'_> {
    fn judge(
        &mut self,
        evaluation: &Evaluation,
        run: &Run,
        rows: u64,
        bindings: &LibraryBindings<'_>,
        stream: &mut Stream,
    ) -> Result<(), ProjectError> {
        if evaluation.rule >= run.rules.len()
            || evaluation.case.is_some_and(|case| case >= run.cases.len())
        {
            return Err(refuse(
                "An evaluation names a rule or a case the run does not list.".into(),
            ));
        }
        let mut judged = Judged {
            rule: evaluation.rule as i64,
            case: evaluation.case.map(|case| case as i64),
            converted: evaluation.inputs_converted.into(),
            ..Judged::default()
        };
        match &evaluation.result {
            Ok(outcome) => {
                judged.exceeds = Some(outcome.exceeds.into());
                judged.numbers = numbers(outcome);
                for (at, text) in texts(outcome).into_iter().enumerate() {
                    judged.texts[at] = text.map(|text| self.label(text)).transpose()?;
                }
            }
            Err(reasons) if reasons.is_empty() => {
                return Err(refuse(
                    "An evaluation has neither an outcome nor a reason for having none.".into(),
                ));
            }
            Err(_) => {}
        }
        if evaluation
            .entered
            .iter()
            .any(|e| !bindings.agrees(&e.input_id, e.read.value, &e.read.unit))
        {
            return Err(refuse(
                "An entered value differs from its library input.".into(),
            ));
        }
        let mut entered = evaluation.entered.iter().map(|entered| entered.read.value);
        if judged.numbers.iter().flatten().any(|n| !n.is_finite())
            || entered.any(|n| !n.is_finite())
        {
            return Err(refuse(
                "An evaluation holds a number that is not finite.".into(),
            ));
        }
        judged.add_to(stream);
        for place in &evaluation.places {
            let with = place.location.as_deref();
            Detail {
                part: PLACE,
                name: Some(self.label(&place.entity)?),
                with: with.map(|text| self.label(text)).transpose()?,
                at: 0,
            }
            .add_to(stream);
        }
        for reading in &evaluation.readings {
            if reading.ordinal >= rows {
                return Err(refuse(format!(
                    "An evaluation read result {} of a solve that has {rows}.",
                    reading.ordinal
                )));
            }
            Detail {
                part: READING,
                name: Some(self.label(&reading.input_id)?),
                with: None,
                at: reading.ordinal as i64,
            }
            .add_to(stream);
        }
        let reasons = evaluation.result.as_ref().err().into_iter().flatten();
        for reason in reasons.clone() {
            Detail {
                part: REASON,
                name: None,
                with: Some(self.reason(reason)?),
                at: 0,
            }
            .add_to(stream);
        }
        for entered in &evaluation.entered {
            Detail {
                part: ENTERED,
                name: None,
                with: Some(self.entered(entered)?),
                at: 0,
            }
            .add_to(stream);
        }
        self.details += (evaluation.places.len()
            + evaluation.readings.len()
            + reasons.count()
            + evaluation.entered.len()) as u64;
        stream.whole(0);
        Ok(())
    }
}

fn numbers(outcome: &Outcome) -> [Option<f64>; 4] {
    let number = |quantity: &Option<Quantity>| quantity.as_ref().map(|q| q.value);
    [
        number(&outcome.value),
        number(&outcome.limit),
        outcome.value_in_limit_unit,
        outcome.ratio.as_ref().ok().copied(),
    ]
}

fn texts(outcome: &Outcome) -> [Option<&str>; 3] {
    [
        outcome.value.as_ref().map(|q| q.unit.as_str()),
        outcome.limit.as_ref().map(|q| q.unit.as_str()),
        outcome.ratio.as_ref().err().map(String::as_str),
    ]
}

struct Writer<'a> {
    store: &'a Store,
    names: Names<'a>,
    entry: i64,
    reasons: i64,
    entered: i64,
}

impl Writer<'_> {
    fn detail(
        &self,
        ordinal: i64,
        part: i64,
        number: usize,
        name: Option<i64>,
        at: Option<i64>,
    ) -> Result<(), ProjectError> {
        self.store
            .link
            .prepare_cached("INSERT INTO main.detail VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
            .execute(params![self.entry, ordinal, part, number as i64, name, at])?;
        Ok(())
    }

    fn add(
        &mut self,
        ordinal: i64,
        evaluation: &Evaluation,
        found: &Found<'_>,
    ) -> Result<(), ProjectError> {
        let (entry, link) = (self.entry, &self.store.link);
        let outcome = evaluation.result.as_ref().ok();
        let [value, limit, in_limit, ratio] = outcome.map_or([None; 4], numbers);
        let mut labels = [None; 3];
        for (at, text) in outcome.map_or([None; 3], texts).into_iter().enumerate() {
            labels[at] = text.map(|text| self.names.label(text)).transpose()?;
        }
        link.prepare_cached(
            "INSERT INTO main.evaluation
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        )?
        .execute(params![
            entry,
            ordinal,
            evaluation.rule as i64,
            evaluation.case.map(|case| case as i64),
            outcome.map(|outcome| outcome.exceeds),
            value,
            labels[0],
            limit,
            labels[1],
            in_limit,
            ratio,
            labels[2],
            evaluation.inputs_converted
        ])?;
        for (number, place) in evaluation.places.iter().enumerate() {
            let name = self.names.label(&place.entity)?;
            let location = place.location.as_deref();
            let location = location.map(|text| self.names.label(text)).transpose()?;
            self.detail(ordinal, PLACE, number, Some(name), location)?;
        }
        for (number, reading) in evaluation.readings.iter().enumerate() {
            let name = self.names.label(&reading.input_id)?;
            let at = Some(reading.ordinal as i64);
            self.detail(ordinal, READING, number, Some(name), at)?;
        }
        let reasons = evaluation.result.as_ref().err().into_iter().flatten();
        for (number, reason) in reasons.enumerate() {
            let Reason {
                code,
                subject,
                message,
            } = reason;
            let at = found.reasons[&reason_mark(code, subject, message)];
            if at == self.reasons {
                link.prepare_cached("INSERT INTO main.reason VALUES (?1, ?2, ?3, ?4, ?5)")?
                    .execute(params![entry, at, code, subject, message])?;
                self.reasons += 1;
            }
            self.detail(ordinal, REASON, number, None, Some(at))?;
        }
        for (number, entered) in evaluation.entered.iter().enumerate() {
            let Quantity { value, unit } = &entered.read;
            let at = found.entered[&entered_mark(&entered.input_id, *value, unit)];
            if at == self.entered {
                link.prepare_cached("INSERT INTO main.entered VALUES (?1, ?2, ?3, ?4, ?5)")?
                    .execute(params![entry, at, entered.input_id, value, unit])?;
                self.entered += 1;
            }
            self.detail(ordinal, ENTERED, number, None, Some(at))?;
        }
        Ok(())
    }
}

impl Project {
    /// Record a run of a rule pack on a recorded solve, with every evaluation in order.
    ///
    /// They are asked for twice, once to name the run and once to write it, and must be the same
    /// each time. The same run again is the one the project already has.
    pub fn record_run<I: Iterator<Item = Evaluation>>(
        &self,
        run: &Run,
        evaluations: impl Fn() -> I,
        state: &str,
        solve: &str,
        memory: &dyn Memory,
    ) -> Result<Recorded, ProjectError> {
        self.record_run_if(run, evaluations, state, solve, memory, || Ok(()))
    }

    /// Like [Self::record_run], with final admission before committing a new run
    /// or returning a verified duplicate. Refusal leaves the project unchanged.
    /// The callback runs under the store lock and must not reenter the store.
    /// Hold the caller's guard through the return. Mark unsaved work only on
    /// success with `Recorded::new` set.
    pub fn record_run_if<I: Iterator<Item = Evaluation>>(
        &self,
        run: &Run,
        evaluations: impl Fn() -> I,
        state: &str,
        solve: &str,
        memory: &dyn Memory,
        admit: impl FnOnce() -> Result<(), String>,
    ) -> Result<Recorded, ProjectError> {
        let mut store = self.ready()?;
        let sources = run.library.iter().map(|input| &input.source);
        let mut files = [&run.source].into_iter().chain(sources);
        files.try_for_each(|source| source.file().map_or(Ok(()), check_file))?;
        if run.library.iter().any(|one| !one.value.value.is_finite()) {
            return Err(refuse("A library value is not a finite number.".into()));
        }
        let written = memory::written(run)?;
        let own = written.saturating_mul(24).saturating_add(memory::FIXED);
        let _own = memory::take(memory, "recording a run", own)?;
        let bindings = run.library_bindings().map_err(refuse)?;
        let (solve_id, state_id) = store.solve_row(solve)?;
        if store.state_known(state)? != state_id {
            return Err(refuse(format!(
                "Solve {} did not solve the state the run names.",
                shown(solve)
            )));
        }
        let rows = store.solve_rows(solve_id)?;
        let mut body = Body {
            run: run.clone(),
            given: given(run, state, solve),
            within: 0,
            exceeding: 0,
            no_outcome: 0,
            longest: 0,
            reasons: 0,
            entered: 0,
        };
        let mut stream = named(run, &body.given);
        let mut found = Found {
            memory,
            held: Vec::new(),
            labels: HashSet::new(),
            reasons: HashMap::new(),
            entered: HashMap::new(),
            text: 0,
            longest: 0,
            details: 0,
        };
        for evaluation in evaluations() {
            found.judge(&evaluation, run, rows, &bindings, &mut stream)?;
            match &evaluation.result {
                Ok(outcome) if outcome.exceeds => body.exceeding += 1,
                Ok(_) => body.within += 1,
                Err(_) => body.no_outcome += 1,
            }
        }
        let name = stream.finish();
        if let Some((_, id, kind)) = store.entry_row(&name)? {
            if kind != KIND {
                return Err(ProjectError::Fixed(name));
            }
            // Why: A run damaged in the file must not pass for the one just made.
            store.sound_run(id, memory)?;
            store.trusted()?;
            admit().map_err(ProjectError::Refused)?;
            return Ok(Recorded { name, new: false });
        }
        body.longest = found.longest;
        body.reasons = found.reasons.len() as u64;
        body.entered = found.entered.len() as u64;
        let known = (found.labels.len() + found.reasons.len() + found.entered.len()) as u64;
        let most = body
            .count()
            .saturating_mul(192)
            .saturating_add(found.details.saturating_mul(48))
            .saturating_add(known.saturating_mul(256))
            .saturating_add(memory::text(found.text).saturating_mul(2))
            .saturating_add(written.saturating_mul(4))
            .saturating_add(memory::FIXED);
        let lease = memory::take(memory, "recording a run", most)?;
        let recorded = states::now()?;
        let text = serde_json::to_string(&body).expect("it was just measured");
        let parts = [KIND, &name, state, solve, &recorded, &text].map(Some);
        let digest = entry_digest(parts, &[]);
        let before = store.added_bytes()?;
        let written = (|| -> Result<_, ProjectError> {
            let act = store.link.unchecked_transaction()?;
            let entry = insert_entry(&store, parts, (Some(state_id), Some(solve_id)), &digest)?;
            let mut writer = Writer {
                store: &store,
                names: Names::new(&store),
                entry,
                reasons: 0,
                entered: 0,
            };
            let mut stream = named(run, &body.given);
            let (known, details) = (found.size(), found.details);
            for (ordinal, evaluation) in evaluations().enumerate() {
                found.judge(&evaluation, run, rows, &bindings, &mut stream)?;
                // Why: Memory was asked for what the first reading gave, so nothing more is written.
                if found.size() != known
                    || found.details > 2 * details
                    || ordinal as u64 >= body.count()
                {
                    return Err(changed());
                }
                writer.add(ordinal as i64, &evaluation, &found)?;
            }
            // Why: The evaluations are read twice. Others the second time would lie under this name.
            if stream.finish() != name {
                return Err(changed());
            }
            // Why: A failed measurement must still roll back the run and all its details.
            let added = store.added_bytes()?.saturating_sub(before);
            store.trusted()?;
            admit().map_err(ProjectError::Refused)?;
            act.commit()?;
            Ok(added)
        })();
        // Why: A statement keeps the text it was last given.
        store.link.flush_prepared_statement_cache();
        store.retain(lease, written?);
        Ok(Recorded { name, new: true })
    }
}
