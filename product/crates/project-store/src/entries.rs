//! Records of exchange and of rule outcomes, each kept as it was made.
//! A later part adds a kind here. An earlier SWBPIPE keeps a kind it does not know.
use crate::{
    Project, ProjectError, Store,
    format::{NAME_BYTES, check_file, check_name, nameable, shown},
    memory::{self, Memory},
    states,
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// A record in the model, with its end where the record alone is not one place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub kind: String,
    pub id: String,
    pub end: Option<String>,
}

/// The direction of each file axis in model axes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Axes {
    pub up: String,
    pub rows: [[f64; 3]; 3],
}

/// Something the file could not carry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loss {
    pub items: Vec<Item>,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub format: String,
    /// The name of the exported file, without its folder.
    pub file: String,
    pub sha256: String,
    pub options: BTreeMap<String, String>,
    pub units: BTreeMap<String, String>,
    pub axes: Axes,
    /// The name in the file, with every record that contributed to it.
    pub items: Vec<(String, Vec<Item>)>,
    pub losses: Vec<Loss>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub format: String,
    /// The name of the imported file, without its folder.
    pub file: String,
    pub sha256: String,
    /// What the reader could not read, by name.
    pub unread: Vec<String>,
}

/// One number the imported file states, kept as a number.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedValue {
    pub value: f64,
    pub unit: String,
    pub quantity: String,
    pub component: String,
    /// The axes the file states for the value, in its own words.
    pub axes: String,
    pub case: String,
    pub item: String,
    pub place: Option<String>,
}

/// How a name in the imported file was matched to the project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "match", rename_all = "snake_case", deny_unknown_fields)]
pub enum Match<T> {
    /// The file or the export's own record settles it.
    Verified {
        with: T,
    },
    /// The person chose it among those the file leaves open.
    Chosen {
        with: T,
        among: Vec<T>,
    },
    Ambiguous {
        among: Vec<T>,
    },
    /// It matched a record that has since changed or gone.
    Stale {
        was: T,
    },
    None {},
}

impl<T: PartialEq> Match<T> {
    fn settled(&self) -> Result<Option<&T>, ProjectError> {
        match self {
            Self::Verified { with } => Ok(Some(with)),
            Self::Chosen { with, among } if among.contains(with) => Ok(Some(with)),
            Self::Chosen { .. } => Err(ProjectError::Refused(
                "A match the person chose must be one of those offered.".into(),
            )),
            Self::Ambiguous { .. } | Self::Stale { .. } | Self::None {} => Ok(None),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding<T> {
    pub name: String,
    pub to: Match<T>,
}

/// What imported results are compared with. The state and solve are the entry's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comparison {
    pub import: String,
    pub state: Match<String>,
    pub solve: Match<String>,
    pub export: Match<String>,
    pub cases: Vec<Binding<String>>,
    pub items: Vec<Binding<Item>>,
    pub units: BTreeMap<String, String>,
    pub axes: Option<Axes>,
}

/// The exact library or rule pack content behind a value or an outcome. A file is named without its folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    Saved {
        name: String,
        file: String,
        version: String,
        content_sha256: String,
    },
    /// An unsaved edit. It names the file it was opened from, if any, with that content's digest.
    Draft {
        name: String,
        version: String,
        content_sha256: String,
        opened_from: Option<(String, String)>,
    },
}

impl Source {
    fn file(&self) -> Option<&str> {
        match self {
            Self::Saved { file, .. } => Some(file),
            Self::Draft { opened_from, .. } => opened_from.as_ref().map(|(file, _)| file.as_str()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Within,
    Exceeding,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub value: f64,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub source: Source,
    pub rule: String,
    pub case: Option<String>,
    pub item: Option<Item>,
    pub reading: Reading,
    pub limit: Reading,
    pub verdict: Verdict,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    Export(Export),
    Import(Import),
    Comparison(Comparison),
    Outcome(Outcome),
}

impl Entry {
    const KINDS: [&'static str; 4] = ["export", "import", "comparison", "outcome"];

    fn kind(&self) -> &'static str {
        match self {
            Self::Export(_) => "export",
            Self::Import(_) => "import",
            Self::Comparison(_) => "comparison",
            Self::Outcome(_) => "outcome",
        }
    }

    fn files(&self) -> impl Iterator<Item = &str> {
        let (own, source) = match self {
            Self::Export(Export { file, .. }) | Self::Import(Import { file, .. }) => {
                (Some(file.as_str()), None)
            }
            Self::Outcome(outcome) => (None, outcome.source.file()),
            Self::Comparison(_) => (None, None),
        };
        own.into_iter().chain(source)
    }

    fn read(kind: &str, body: &str) -> Option<Self> {
        match kind {
            "export" => serde_json::from_str(body).ok().map(Self::Export),
            "import" => serde_json::from_str(body).ok().map(Self::Import),
            "comparison" => serde_json::from_str(body).ok().map(Self::Comparison),
            "outcome" => serde_json::from_str(body).ok().map(Self::Outcome),
            _ => None,
        }
    }
}

/// An entry as the project lists it. One this version cannot read is still listed and kept.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EntryHead {
    pub name: String,
    pub kind: String,
    pub state: Option<String>,
    pub solve: Option<String>,
    pub recorded: String,
    pub readable: bool,
    pub saved: bool,
}

fn digest(parts: [Option<&str>; 6], values: &[ImportedValue]) -> String {
    let mut digest = Sha256::new();
    let mut add = |text: Option<&str>| {
        digest.update([u8::from(text.is_some())]);
        let text = text.unwrap_or_default();
        digest.update((text.len() as u64).to_le_bytes());
        digest.update(text);
    };
    parts.into_iter().for_each(&mut add);
    for value in values {
        add(Some(&format!("{:016x}", value.value.to_bits())));
        for text in [
            &value.unit,
            &value.quantity,
            &value.component,
            &value.axes,
            &value.case,
            &value.item,
        ] {
            add(Some(text));
        }
        add(value.place.as_deref());
    }
    format!("{:x}", digest.finalize())
}

const IMPORTED: &str = "value, unit, quantity, component, axes, load_case, item, place";

impl Store {
    fn entry_row(&self, name: &str) -> Result<Option<(&'static str, i64, String)>, ProjectError> {
        if !nameable(name) {
            return Ok(None);
        }
        let Some((database, id)) = self.find("entry", "name", name)? else {
            return Ok(None);
        };
        let kind = self
            .link
            .prepare_cached(&format!("SELECT kind FROM {database}.entry WHERE id = ?1"))?
            .query_row([id], |row| row.get(0))?;
        Ok(Some((database, id, kind)))
    }

    pub(crate) fn solve_row(&self, name: &str) -> Result<(i64, i64), ProjectError> {
        if nameable(name)
            && let Some((database, id)) = self.find("solve", "name", name)?
        {
            let state = self
                .link
                .prepare_cached(&format!("SELECT state FROM {database}.solve WHERE id = ?1"))?
                .query_row([id], |row| row.get(0))?;
            return Ok((id, state));
        }
        Err(ProjectError::Refused(format!(
            "The history has no solve {}.",
            shown(name)
        )))
    }

    pub(crate) fn solve_name(&self, id: i64) -> Result<String, ProjectError> {
        let database = self.holder("solve", id);
        Ok(self.link.query_row(
            &format!("SELECT name FROM {database}.solve WHERE id = ?1"),
            [id],
            |row| row.get(0),
        )?)
    }

    fn imported(&self, database: &str, entry: i64) -> Result<Vec<ImportedValue>, ProjectError> {
        Ok(self
            .link
            .prepare_cached(&format!(
                "SELECT {IMPORTED} FROM {database}.imported WHERE entry = ?1 ORDER BY ordinal"
            ))?
            .query_map([entry], |row| {
                Ok(ImportedValue {
                    value: row.get(0)?,
                    unit: row.get(1)?,
                    quantity: row.get(2)?,
                    component: row.get(3)?,
                    axes: row.get(4)?,
                    case: row.get(5)?,
                    item: row.get(6)?,
                    place: row.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    fn entry_price(&self, database: &str, id: i64) -> Result<u64, ProjectError> {
        let body: u64 = self.link.query_row(
            &format!(
                "SELECT octet_length(body) + octet_length(name) FROM {database}.entry WHERE id = ?1"
            ),
            [id],
            |row| row.get(0),
        )?;
        let (rows, text): (u64, u64) = self.link.query_row(
            &format!(
                "SELECT count(*), ifnull(sum(octet_length(unit) + octet_length(quantity)
                   + octet_length(component) + octet_length(axes) + octet_length(load_case) + octet_length(item)
                   + ifnull(octet_length(place), 0)), 0)
                 FROM {database}.imported WHERE entry = ?1"
            ),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(memory::FIXED
            .saturating_add(body.saturating_mul(24))
            .saturating_add(rows.saturating_mul(512))
            .saturating_add(memory::text(text)))
    }

    fn entries_price(&self) -> Result<u64, ProjectError> {
        let mut bytes = memory::FIXED;
        for database in self.databases() {
            let (rows, largest, names): (u64, u64, u64) = self.link.query_row(
                &format!(
                    "SELECT count(*), ifnull(max(octet_length(body)), 0),
                     ifnull(sum(octet_length(name) + octet_length(kind)), 0) FROM {database}.entry"
                ),
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?;
            self.complete(database, "entry", rows)?;
            bytes = bytes
                .saturating_add(rows.saturating_mul(2048 + NAME_BYTES as u64))
                .saturating_add(largest.saturating_mul(24))
                .saturating_add(memory::text(names));
        }
        Ok(bytes)
    }

    fn check_references(
        &self,
        entry: &Entry,
        state: Option<&str>,
        solve: Option<&str>,
    ) -> Result<(), ProjectError> {
        let refuse = |why: &str| Err(ProjectError::Refused(why.into()));
        let comparison = match entry {
            Entry::Export(_) if state.is_none() => {
                return refuse("An export names the model state it was made from.");
            }
            Entry::Comparison(comparison) => comparison,
            _ => return Ok(()),
        };
        // Why: The entry's own state and solve are what lists show, so they cannot say otherwise.
        if comparison.state.settled()?.map(String::as_str) != state
            || comparison.solve.settled()?.map(String::as_str) != solve
        {
            return refuse("The comparison names another state or solve than its record does.");
        }
        let known = |name: &str, kind: &str| match self.entry_row(name)? {
            Some((_, _, found)) if found == kind => Ok(()),
            _ => Err(ProjectError::Refused(format!(
                "The project has no {kind} {}.",
                shown(name)
            ))),
        };
        known(&comparison.import, "import")?;
        comparison
            .cases
            .iter()
            .try_for_each(|case| case.to.settled().map(drop))?;
        comparison
            .items
            .iter()
            .try_for_each(|item| item.to.settled().map(drop))?;
        match comparison.export.settled()? {
            Some(export) => known(export, "export"),
            None => Ok(()),
        }
    }
}

impl Project {
    /// Record an entry once. It can name a state, or a solve and so that solve's state.
    pub fn record_entry(
        &self,
        name: &str,
        entry: &Entry,
        state: Option<&str>,
        solve: Option<&str>,
        values: &[ImportedValue],
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let mut store = self.ready()?;
        if name.trim().is_empty() || (!values.is_empty() && entry.kind() != "import") {
            return Err(ProjectError::Refused(
                "An entry needs a name, and only an import has values.".into(),
            ));
        }
        if values.iter().any(|value| !value.value.is_finite()) {
            return Err(ProjectError::Refused(
                "An imported value must be a finite number.".into(),
            ));
        }
        check_name(name)?;
        entry.files().try_for_each(check_file)?;
        let written = memory::written(entry)?;
        let text: usize = values
            .iter()
            .map(|v| {
                v.unit.len()
                    + v.quantity.len()
                    + v.component.len()
                    + v.axes.len()
                    + v.item.len()
                    + v.case.len()
                    + v.place.as_ref().map_or(0, String::len)
                    + 160
            })
            .sum();
        let lease = memory::take(
            memory,
            "recording an entry",
            written
                .saturating_mul(24)
                .saturating_add(memory::text(text as u64))
                .saturating_add(memory::FIXED),
        )?;
        if store.entry_row(name)?.is_some() {
            return Err(ProjectError::Fixed(name.to_owned()));
        }
        store.check_references(entry, state, solve)?;
        let state_id = state.map(|hash| store.state_known(hash)).transpose()?;
        let solve_id = match solve {
            None => None,
            Some(solve) => {
                let (id, solved) = store.solve_row(solve)?;
                if state_id != Some(solved) {
                    return Err(ProjectError::Refused(format!(
                        "Solve {solve} did not solve the state the entry names."
                    )));
                }
                Some(id)
            }
        };
        let body = serde_json::to_string(entry).expect("it was just measured");
        // Why: JSON has no form for a number that is not finite. It would be kept as nothing.
        if Entry::read(entry.kind(), &body).as_ref() != Some(entry) {
            return Err(ProjectError::Refused(
                "The record holds a number that is not finite.".into(),
            ));
        }
        let recorded = states::now()?;
        let id = store.next("entry")?;
        let digest = digest(
            [
                Some(entry.kind()),
                Some(name),
                state,
                solve,
                Some(&recorded),
                Some(&body),
            ],
            values,
        );
        let before = store.added_bytes()?;
        let act = store.link.unchecked_transaction()?;
        store.link.execute(
            "INSERT INTO main.entry VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                entry.kind(),
                name,
                state_id,
                solve_id,
                recorded,
                digest,
                body
            ],
        )?;
        for (ordinal, value) in values.iter().enumerate() {
            store
                .link
                .prepare_cached(
                    "INSERT INTO main.imported VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                )?
                .execute(params![
                    id,
                    ordinal as i64,
                    value.value,
                    value.unit,
                    value.quantity,
                    value.component,
                    value.axes,
                    value.case,
                    value.item,
                    value.place
                ])?;
        }
        act.commit()?;
        store.keep(lease, before)
    }

    /// List exports, imports, comparisons and outcomes in the order they were recorded.
    pub fn entries(&self, memory: &dyn Memory) -> Result<Vec<EntryHead>, ProjectError> {
        let store = self.ready()?;
        let _held = memory::measured(memory, "the exchange records", || store.entries_price())?;
        let mut heads = Vec::new();
        for database in store.databases() {
            let mut found = store.link.prepare(&format!(
                "SELECT name, kind, state, solve, recorded, body FROM {database}.entry ORDER BY id"
            ))?;
            let mut rows = found.query([])?;
            while let Some(row) = rows.next()? {
                let kind: String = row.get(1)?;
                let body = row.get_ref(5)?.as_str().unwrap_or_default();
                heads.push(EntryHead {
                    name: row.get(0)?,
                    readable: Entry::read(&kind, body).is_some(),
                    kind,
                    state: row
                        .get::<_, Option<i64>>(2)?
                        .map(|id| store.state_hash(id))
                        .transpose()?,
                    solve: row
                        .get::<_, Option<i64>>(3)?
                        .map(|id| store.solve_name(id))
                        .transpose()?,
                    recorded: row.get(4)?,
                    saved: database != "main",
                });
            }
        }
        Ok(heads)
    }

    /// Read one entry, with the numbers of an import, and check it against its record.
    pub fn entry(
        &self,
        name: &str,
        memory: &dyn Memory,
    ) -> Result<(Entry, Vec<ImportedValue>), ProjectError> {
        let store = self.ready()?;
        let (database, id, kind) = store.entry_row(name)?.ok_or_else(|| {
            ProjectError::Refused(format!("The project has no record {}.", shown(name)))
        })?;
        let unread = || {
            ProjectError::Refused(format!(
                "This version of SWBPIPE cannot read {name} ({kind}). It stays in the project."
            ))
        };
        // Why: Only the version that made a kind knows what its digest covers.
        if !Entry::KINDS.contains(&kind.as_str()) {
            return Err(unread());
        }
        let _held = memory::measured(memory, "an exchange record", || {
            store.entry_price(database, id)
        })?;
        let body = store.check_entry(database, id)?;
        let entry = Entry::read(&kind, &body).ok_or_else(unread)?;
        Ok((entry, store.imported(database, id)?))
    }
}

impl Store {
    fn check_entry(&self, database: &str, id: i64) -> Result<String, ProjectError> {
        type Kept = (
            String,
            String,
            Option<i64>,
            Option<i64>,
            String,
            String,
            String,
        );
        let (kind, name, state, solve, recorded, kept, body): Kept = self.link.query_row(
            &format!(
                "SELECT kind, name, state, solve, recorded, digest, body
                 FROM {database}.entry WHERE id = ?1"
            ),
            [id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            },
        )?;
        let state = state.map(|id| self.state_hash(id)).transpose()?;
        let solve = solve.map(|id| self.solve_name(id)).transpose()?;
        let parts = [
            Some(kind.as_str()),
            Some(&name),
            state.as_deref(),
            solve.as_deref(),
            Some(&recorded),
            Some(&body),
        ];
        if digest(parts, &self.imported(database, id)?) != kept {
            return Err(ProjectError::Damaged(format!(
                "The record {name} is not the one recorded."
            )));
        }
        Ok(body)
    }
}
