//! Read a recorded solve from the project through the result reader, a row at a time.
use crate::{
    Project, ProjectError, Store,
    digests::{Mark, Shape, Stream, mark, mark_of_shape, number_of},
    format::shown,
    memory::{self, Lease, Memory},
    results_write::{ROWS_IN_A_BLOCK, record},
};
use rusqlite::{OptionalExtension, Statement, params};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::{Arc, Mutex, PoisonError},
};
use swbpipe_results::reader::{
    Basis, ComponentBody, Counts, Held, Identity, Kinds, MAX_PAGE_ROWS, MemberSpan, Metadata, Row,
    Rows, TextSize, Wanted,
};

const RECENT: usize = 4096;

/// How much of a table one reading may hold at once.
#[derive(Clone, Debug, PartialEq)]
pub enum Need {
    /// At most this many rows, in publication order.
    Rows(usize),
    /// At most this many rows after comparing or ordering every row.
    Search(usize),
    /// Every row of one kind for a case or combination, or those that name neither.
    Group { basis: Option<Basis>, kind: String },
    /// Which kinds the solve has for each case. It asks for more memory as it finds them.
    Quantities,
    /// The solve's messages, with a search for the rows they name.
    Messages,
    /// Classify warning codes by result ID and basis without reading the results.
    Warnings,
    /// The messages, and every row of each of these groups, all at once. A group can be empty.
    Evaluation(Vec<(Option<Basis>, String)>),
}

fn searched(basis: Option<&Basis>, kind: &str) -> usize {
    let case = basis.map_or(0, |basis| basis.ref_id.len().max(basis.ref_type.len()));
    case.max(kind.len())
}

impl Need {
    // Why: SQLite copies the names it looks for. It looks for none longer than the solve has.
    fn names_price(&self, longest: usize) -> u64 {
        let one = |basis: &Option<Basis>, kind: &str| searched(basis.as_ref(), kind);
        let most = match self {
            Self::Group { basis, kind } => Some(one(basis, kind)).filter(|len| *len <= longest),
            Self::Evaluation(groups) => {
                let lengths = groups.iter().map(|(basis, kind)| one(basis, kind));
                lengths.filter(|len| *len <= longest).max()
            }
            _ => None,
        };
        memory::text(most.unwrap_or(0) as u64)
    }

    fn messages(&self) -> bool {
        matches!(self, Self::Messages | Self::Warnings | Self::Evaluation(_))
    }

    fn names(&self, wanted: Option<&Basis>, of: &str) -> bool {
        match self {
            Self::Group { basis, kind } => basis.as_ref() == wanted && kind == of,
            Self::Evaluation(groups) => groups
                .iter()
                .any(|(basis, kind)| basis.as_ref() == wanted && kind == of),
            _ => false,
        }
    }
}

fn scan_labels(size: TextSize, count: u64) -> u64 {
    count
        .saturating_mul(2)
        .min(RECENT as u64)
        .saturating_mul((size.longest as u64).saturating_add(96))
}

fn price(size: TextSize, rows: u64, compared: u64) -> u64 {
    let longest = size.longest as u64;
    let row = memory::text(longest).saturating_add(1024);
    // Why: An order keeps one text and one place for each row it compares.
    let keys = if compared == 0 {
        0
    } else {
        memory::text(size.keys as u64)
    };
    rows.saturating_add(1)
        .saturating_mul(row)
        .saturating_add(keys)
        .saturating_add(compared.saturating_mul(96))
        .saturating_add(scan_labels(size, compared))
        .saturating_add(memory::FIXED)
}

/// A recorded solve, found but not read. Its first reading checks it against its record.
#[derive(Clone, Debug)]
pub struct SolveTable {
    store: Arc<Mutex<Store>>,
    solve: i64,
    layout: i64,
    count: u64,
    size: TextSize,
    name: String,
    state: String,
}

#[derive(Debug)]
struct Lent {
    table: SolveTable,
    need: Need,
    counts: Option<Counts>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    layout: i64,
    first: i64,
    block: i64,
    rows: i64,
}

fn broken(block: i64) -> ProjectError {
    ProjectError::Damaged(format!(
        "Block {block} of its row names is missing or incomplete."
    ))
}

impl Store {
    fn shape(&self, id: i64) -> Result<Shape, ProjectError> {
        let database = self.holder("shape", id);
        Ok(self
            .link
            .prepare_cached(&format!(
                "SELECT kind, unit, basis, component, axes, station, method, sign
                 FROM {database}.shape WHERE id = ?1"
            ))?
            .query_row([id], |row| {
                let mut shape = Shape::default();
                for (i, text) in shape.iter_mut().enumerate() {
                    *text = row.get(i)?;
                }
                Ok(shape)
            })?)
    }

    pub(crate) fn label(&self, id: i64) -> Result<String, ProjectError> {
        let database = self.holder("label", id);
        Ok(self
            .link
            .prepare_cached(&format!("SELECT text FROM {database}.label WHERE id = ?1"))?
            .query_row([id], |row| row.get(0))?)
    }

    fn values(&self, solve: i64) -> Result<Statement<'_>, ProjectError> {
        let database = self.holder("solve", solve);
        Ok(self.link.prepare(&format!(
            "SELECT value FROM {database}.result WHERE solve = ?1 ORDER BY ordinal"
        ))?)
    }

    fn part(&self, block: i64, slot: &Slot, row: &mut Row) -> Result<(), ProjectError> {
        let database = self.holder("block", block);
        let mut found = self.link.prepare_cached(&format!(
            "SELECT number, text, role, scale FROM {database}.part
             WHERE block = ?1 AND place = ?2 ORDER BY number"
        ))?;
        let mut parts = found.query(params![block, slot.place])?;
        let mut seen = 0;
        while let Some(part) = parts.next()? {
            let text = self.label(part.get(1)?)?;
            if part.get::<_, i64>(0)? == 0 {
                row.component_body = Some(ComponentBody {
                    component_ref: text,
                    section_role: self.label(part.get(2)?)?,
                    stiffness_scale: part.get(3)?,
                });
            } else {
                row.source_result_refs.push(text);
            }
            seen += 1;
        }
        if seen != slot.parts {
            return Err(broken(block));
        }
        Ok(())
    }
}

impl Store {
    fn slots(&self, block: i64) -> Result<rusqlite::CachedStatement<'_>, ProjectError> {
        Ok(self.link.prepare_cached(&format!(
            "SELECT {} FROM {}.slot WHERE block = ?1 ORDER BY place",
            Slot::COLUMNS,
            self.holder("block", block)
        ))?)
    }

    fn block_rows(&self, block: i64) -> Result<i64, ProjectError> {
        self.link
            .prepare_cached(&format!(
                "SELECT rows FROM {}.block WHERE id = ?1",
                self.holder("block", block)
            ))?
            .query_row([block], |row| row.get(0))
            .optional()?
            .ok_or_else(|| broken(block))
    }

    fn pieces(
        &self,
        layout: i64,
        rows: i64,
        mut see: impl FnMut(Piece) -> Result<(), ProjectError>,
    ) -> Result<(), ProjectError> {
        let mut found = self.link.prepare_cached(&format!(
            "SELECT first, block FROM {}.piece WHERE layout = ?1 ORDER BY first",
            self.holder("layout", layout)
        ))?;
        let mut found = found.query([layout])?;
        let mut next = 0;
        while let Some(piece) = found.next()? {
            let (first, block) = (piece.get(0)?, piece.get(1)?);
            let piece = Piece {
                layout,
                first,
                block,
                rows: self.block_rows(block)?,
            };
            if first != next {
                return Err(ProjectError::Damaged(format!(
                    "The names of its rows from {next} are missing."
                )));
            }
            // Why: A block holds a row at least, and never one the solve does not have.
            if !(1..=ROWS_IN_A_BLOCK.min(rows - next)).contains(&piece.rows) {
                return Err(broken(block));
            }
            see(piece)?;
            next += piece.rows;
        }
        if next != rows {
            return Err(ProjectError::Damaged(format!(
                "It has the names of {next} of its {rows} rows."
            )));
        }
        Ok(())
    }

    fn piece(&self, layout: i64, ordinal: i64) -> Result<Piece, ProjectError> {
        let holds = |piece: &Piece| {
            piece.layout == layout && (0..piece.rows).contains(&(ordinal - piece.first))
        };
        // Why: Rows read one after another mostly lie in one block.
        if let Some(piece) = self.near.get().filter(holds) {
            return Ok(piece);
        }
        let missing =
            || ProjectError::Damaged(format!("The name of its row {ordinal} is missing."));
        let (first, block) = self
            .link
            .prepare_cached(&format!(
                "SELECT first, block FROM {}.piece WHERE layout = ?1 AND first <= ?2
                 ORDER BY first DESC LIMIT 1",
                self.holder("layout", layout)
            ))?
            .query_row(params![layout, ordinal], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?
            .ok_or_else(missing)?;
        let piece = Piece {
            layout,
            first,
            block,
            rows: self.block_rows(block)?,
        };
        if !holds(&piece) {
            return Err(missing());
        }
        self.near.set(Some(piece));
        Ok(piece)
    }

    fn scan(
        &self,
        solve: i64,
        (layout, rows): (i64, i64),
        wanted: Wanted,
        see: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), ProjectError> {
        let mut values = wanted.value.then(|| self.values(solve)).transpose()?;
        let mut values = values
            .as_mut()
            .map(|statement| statement.query([solve]))
            .transpose()?;
        let mut labels: HashMap<i64, String> = HashMap::new();
        let mut row = blank();
        let mut worn = None;
        self.pieces(layout, rows, |piece| {
            let mut slots = self.slots(piece.block)?;
            let mut slots = slots.query([piece.block])?;
            let mut place = 0;
            while let Some(slot) = slots.next()? {
                let slot = Slot::of(slot)?;
                if slot.place != place || place == piece.rows {
                    return Err(broken(piece.block));
                }
                for id in [Some(slot.entity), slot.basis].into_iter().flatten() {
                    if !labels.contains_key(&id) {
                        if labels.len() >= RECENT {
                            labels.clear();
                        }
                        labels.insert(id, self.label(id)?);
                    }
                }
                let label = |id: i64| match labels.get(&id) {
                    Some(text) => Ok(text.clone()),
                    None => self.label(id),
                };
                if worn != Some((slot.shape, slot.basis)) {
                    let basis = slot.basis.map(label).transpose()?;
                    shaped(&mut row, &self.shape(slot.shape)?, basis.as_deref())?;
                    worn = Some((slot.shape, slot.basis));
                }
                row.entity_ref = label(slot.entity)?;
                if wanted.id {
                    row.id = self.label(slot.head)? + &self.label(slot.tail)?;
                }
                if let Some(values) = &mut values {
                    let value = values
                        .next()?
                        .ok_or_else(|| ProjectError::Damaged("A result has no value.".into()))?;
                    row.value = value.get(0)?;
                }
                if wanted.sources {
                    row.source_result_refs.clear();
                    row.component_body = None;
                    if slot.parts > 0 {
                        self.part(piece.block, &slot, &mut row)?;
                    }
                }
                see((piece.first + place) as usize, &row).map_err(ProjectError::Refused)?;
                place += 1;
            }
            if place != piece.rows {
                return Err(broken(piece.block));
            }
            // Why: A search can span the whole solve before it returns even an empty page.
            self.trusted()
        })
    }
}

#[derive(Default)]
struct Slot {
    place: i64,
    head: i64,
    tail: i64,
    entity: i64,
    basis: Option<i64>,
    shape: i64,
    parts: i64,
}

impl Slot {
    const COLUMNS: &str = "place, head, tail, entity, basis, shape, parts";

    fn of(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            place: row.get(0)?,
            head: row.get(1)?,
            tail: row.get(2)?,
            entity: row.get(3)?,
            basis: row.get(4)?,
            shape: row.get(5)?,
            parts: row.get(6)?,
        })
    }
}

fn blank() -> Row {
    Row {
        id: String::new(),
        kind: String::new(),
        value: None,
        unit: String::new(),
        entity_ref: String::new(),
        basis_ref: None,
        source_result_refs: Vec::new(),
        metadata: None,
        component_body: None,
    }
}

fn shaped(row: &mut Row, shape: &Shape, basis: Option<&str>) -> Result<(), ProjectError> {
    let text = |i: usize| shape[i].clone().unwrap_or_default();
    row.kind = text(0);
    row.unit = text(1);
    row.basis_ref = match (&shape[2], basis) {
        (None, None) => None,
        (Some(kind), Some(id)) => Some(Basis::new(kind.clone(), id)),
        _ => return Err(ProjectError::Damaged("A result names half a case.".into())),
    };
    row.metadata = shape[3].is_some().then(|| Metadata {
        component: text(3),
        coordinate_system: text(4),
        location: text(5),
        basis: text(6),
        sign_convention: text(7),
    });
    Ok(())
}

struct DrawingGroup<'a> {
    kind: &'a str,
    basis: Option<&'a Basis>,
    hash: Option<i64>,
}

impl DrawingGroup<'_> {
    // Why: A new block can reuse a shape or case name from the saved database.
    fn visit(
        &self,
        store: &Store,
        piece: Piece,
        field: &str,
        mut see: impl FnMut(usize) -> Result<(), ProjectError>,
    ) -> Result<(), ProjectError> {
        let blocks = store.holder("block", piece.block);
        for shapes in store.databases() {
            for labels in store.databases() {
                let (from, label, filter) = if self.basis.is_some() {
                    (
                        format!("{labels}.label l CROSS JOIN "),
                        "l.id",
                        "AND l.hash=?4 AND l.text=?5",
                    )
                } else {
                    (String::new(), "NULL", "")
                };
                let mut statement = store.link.prepare_cached(&format!(
                    "SELECT {field} FROM {from}{blocks}.slot s CROSS JOIN {shapes}.shape k
                     WHERE s.block=?1 AND s.basis IS {label} AND k.id=s.shape
                     AND k.kind=?2 AND k.basis IS ?3 {filter}"
                ))?;
                let mut rows = match self.basis {
                    Some(b) => statement.query(params![
                        piece.block,
                        self.kind,
                        b.ref_type,
                        self.hash,
                        b.ref_id
                    ])?,
                    None => {
                        statement.query(params![piece.block, self.kind, rusqlite::types::Null])?
                    }
                };
                while let Some(entry) = rows.next()? {
                    see(entry.get(0)?)?;
                }
                if self.basis.is_none() {
                    break;
                }
            }
        }
        Ok(())
    }
}

impl SolveTable {
    fn lock(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with<T>(
        &self,
        read: impl FnOnce(&Store) -> Result<T, ProjectError>,
    ) -> Result<T, ProjectError> {
        let store = self.lock();
        store.trusted()?;
        // Why: Even one row can draw its names and value from different file pages.
        let answer = read(&store);
        store.trusted()?;
        answer.map_err(|error| error.of_solve(&self.name))
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Use the revision that produced this solve, even in a new session.
    pub fn recorded_identity(&self, memory: &dyn Memory) -> Result<Identity, ProjectError> {
        #[derive(serde::Deserialize)]
        struct Recorded {
            revision: u64,
        }
        self.with(|store| {
            let database = store.holder("solve", self.solve);
            let from = format!("FROM {database}.solve WHERE id = ?1");
            let bytes: u64 = store.link.query_row(
                &format!("SELECT octet_length(head) {from}"),
                [self.solve],
                |row| row.get(0),
            )?;
            let _held = store.grant(
                memory,
                "the solve's identity",
                memory::text(bytes).saturating_add(memory::FIXED),
            )?;
            let head: String =
                store
                    .link
                    .query_row(&format!("SELECT head {from}"), [self.solve], |row| {
                        row.get(0)
                    })?;
            let recorded: Recorded = serde_json::from_str(&head)
                .map_err(|_| ProjectError::Damaged("The solve has no readable revision.".into()))?;
            Ok(Identity {
                solve: self.name.clone(),
                state: self.state.clone(),
                revision: recorded.revision,
            })
        })
    }

    /// The memory one reading takes, known before any of its rows is read.
    pub fn price(&self, need: &Need) -> Result<u64, ProjectError> {
        let (rows, compared) = match need {
            Need::Rows(rows) => (*rows as u64, 0),
            Need::Search(rows) => (*rows as u64, self.count),
            Need::Group { basis, kind } => (self.group_size(basis.as_ref(), kind)?, 0),
            Need::Quantities => (0, 0),
            // Why: The warning scan holds one slot and recent names, without sorting or keeping an array.
            Need::Warnings => {
                let messages = self.with(|store| store.context_bytes(self.solve, true))?;
                return Ok(price(self.size, 0, 0)
                    .saturating_add(scan_labels(self.size, self.count))
                    .saturating_add(messages));
            }
            Need::Messages => (MAX_PAGE_ROWS as u64, self.count),
            Need::Evaluation(groups) => {
                // Why: The search for the rows the messages name holds a page beside the groups.
                let mut rows = MAX_PAGE_ROWS as u64;
                for (basis, kind) in groups {
                    rows = rows.saturating_add(self.group_size(basis.as_ref(), kind)?);
                }
                (rows, self.count)
            }
        };
        let messages = match need.messages() {
            // Why: Classification allows 96 bytes per distinct name, with at least four context bytes per name.
            true => self.with(|store| store.message_bytes(self.solve, 96 / 4))?,
            false => 0,
        };
        Ok(price(self.size, rows.min(self.count), compared)
            .saturating_add(messages)
            .saturating_add(need.names_price(self.size.longest)))
    }

    /// Check the solve if this is its first reading. Then take the memory and lend its rows.
    pub fn read<T>(
        &self,
        kinds: Arc<Kinds>,
        revision: u64,
        need: Need,
        memory: &dyn Memory,
        read: impl FnOnce(&mut Held) -> Result<T, String>,
    ) -> Result<T, ProjectError> {
        self.read_checked(kinds, revision, need, memory, |table| {
            read(table).map_err(ProjectError::Refused)
        })
    }

    fn read_checked<T>(
        &self,
        kinds: Arc<Kinds>,
        revision: u64,
        need: Need,
        memory: &dyn Memory,
        read: impl FnOnce(&mut Held) -> Result<T, ProjectError>,
    ) -> Result<T, ProjectError> {
        // Why: The reader and the return of its grants can run caller code, even on error.
        let answer = self.lend(kinds, revision, need, memory, read);
        self.lock().trusted()?;
        answer
    }

    fn lend<T>(
        &self,
        kinds: Arc<Kinds>,
        revision: u64,
        need: Need,
        memory: &dyn Memory,
        read: impl FnOnce(&mut Held) -> Result<T, ProjectError>,
    ) -> Result<T, ProjectError> {
        self.with(|store| store.sound(self.solve, memory))?;
        let names = need.names_price(self.size.longest);
        let _held = memory::measured_beside(
            memory,
            "reading results",
            names,
            || self.lock().trusted(),
            || self.price(&need),
        )?;
        let identity = Identity {
            solve: self.name.clone(),
            state: self.state.clone(),
            revision,
        };
        let count = || {
            let layout = (self.layout, self.count as i64);
            self.with(|store| store.counts(layout, self.size.longest, memory))
        };
        let counted = (need == Need::Quantities).then(count).transpose()?;
        // Why: What the count took is given back only when the reading ends.
        let (counts, _counting) = counted.unzip();
        let lent = Lent {
            table: self.clone(),
            need,
            counts,
        };
        let mut table =
            Held::stored(identity, Arc::new(lent), kinds).map_err(ProjectError::Refused)?;
        read(&mut table)
    }

    /// Lend the recorded model alongside its results, sharing the same SQLite page caches.
    pub fn read_with_model<T>(
        &self,
        kinds: Arc<Kinds>,
        revision: u64,
        need: Need,
        memory: &dyn Memory,
        read: impl FnOnce(&mut Held, &swbpipe_model_records::model::Model) -> Result<T, String>,
    ) -> Result<T, ProjectError> {
        self.read_checked(kinds, revision, need, memory, |table| {
            let source = self.with(|store| store.model_for_reading(&self.state, memory))?;
            read(table, &source.0).map_err(ProjectError::Refused)
        })
    }

    /// The member field recorded with a row, in the order of its stations.
    pub fn spans(
        &self,
        ordinal: usize,
        memory: &dyn Memory,
    ) -> Result<Box<[MemberSpan]>, ProjectError> {
        self.with(|store| {
            store.sound(self.solve, memory)?;
            store.spans(self.solve, ordinal as i64, memory)
        })
    }

    pub(crate) fn sound_in(&self, store: &Store, memory: &dyn Memory) -> Result<(), ProjectError> {
        store
            .sound(self.solve, memory)
            .map_err(|error| error.of_solve(&self.name))
    }

    pub(crate) fn rows_in(
        &self,
        store: &Store,
        ordinals: &BTreeSet<u64>,
    ) -> Result<BTreeMap<u64, Row>, ProjectError> {
        let read = |at: &u64| Ok((*at, self.row_in(store, *at as usize)?));
        let rows: Result<_, ProjectError> = ordinals.iter().map(read).collect();
        rows.map_err(|error| error.of_solve(&self.name))
    }

    fn read_row(&self, ordinal: usize) -> Result<Row, ProjectError> {
        self.with(|store| self.row_in(store, ordinal))
    }

    /// Check the chosen row against the verified layout, without fetching its result value.
    pub fn check_row_id(
        &self,
        ordinal: usize,
        id: &str,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        self.with(|store| {
            store.sound(self.solve, memory)?;
            let _lease = memory::take(
                memory,
                "the selected result ID",
                self.price(&Need::Rows(1))?,
            )?;
            let (_, slot) = self.slot_in(store, ordinal)?;
            let head = store.label(slot.head)?;
            if id.strip_prefix(&head) != Some(store.label(slot.tail)?.as_str()) {
                return Err(ProjectError::Refused(
                    "The result ID and ordinal do not match the recorded solve.".into(),
                ));
            }
            Ok(())
        })
    }

    fn slot_in(&self, store: &Store, ordinal: usize) -> Result<(i64, Slot), ProjectError> {
        if ordinal >= self.len() {
            let unknown = format!("Unknown result ordinal {ordinal}");
            return Err(ProjectError::Refused(unknown));
        }
        let ordinal = ordinal as i64;
        let Piece { first, block, .. } = store.piece(self.layout, ordinal)?;
        let slot = store
            .link
            .prepare_cached(&format!(
                "SELECT {} FROM {}.slot WHERE block = ?1 AND place = ?2",
                Slot::COLUMNS,
                store.holder("block", block)
            ))?
            .query_row(params![block, ordinal - first], Slot::of)
            .optional()?
            .ok_or_else(|| broken(block))?;
        Ok((block, slot))
    }

    fn row_in(&self, store: &Store, ordinal: usize) -> Result<Row, ProjectError> {
        let (block, slot) = self.slot_in(store, ordinal)?;
        let ordinal = ordinal as i64;
        let mut row = blank();
        row.id = store.label(slot.head)? + &store.label(slot.tail)?;
        row.entity_ref = store.label(slot.entity)?;
        let basis = slot.basis.map(|id| store.label(id)).transpose()?;
        shaped(&mut row, &store.shape(slot.shape)?, basis.as_deref())?;
        if slot.parts > 0 {
            store.part(block, &slot, &mut row)?;
        }
        let database = store.holder("solve", self.solve);
        row.value = store
            .link
            .prepare_cached(&format!(
                "SELECT value FROM {database}.result WHERE solve = ?1 AND ordinal = ?2"
            ))?
            .query_row(params![self.solve, ordinal], |row| row.get(0))
            .optional()?
            .ok_or_else(|| ProjectError::Damaged("A result has no value.".into()))?;
        Ok(row)
    }

    /// Read only one interval of the group, counting the rest from the verified layout.
    pub fn read_group_page<T>(
        &self,
        kinds: Arc<Kinds>,
        revision: u64,
        basis: Option<&Basis>,
        kind: &str,
        (offset, limit): (usize, usize),
        memory: &dyn Memory,
        read: impl FnOnce(
            usize,
            swbpipe_results::reader::ViewArray<'_>,
            &swbpipe_model_records::model::Model,
        ) -> Result<T, String>,
    ) -> Result<T, ProjectError> {
        if !(1..=MAX_PAGE_ROWS).contains(&limit)
            || offset >= self.len()
            || searched(basis, kind) > self.size.longest
        {
            return Err(ProjectError::Refused(
                "Invalid drawing group or page range.".into(),
            ));
        }
        self.read_checked(kinds, revision, Need::Rows(limit), memory, |held| {
            let bytes = memory::text(searched(basis, kind) as u64)
                .saturating_add(64 * 1024 + (limit as u64) * 16);
            let _lease = memory::take(memory, "the drawing group index", bytes)?;
            let group = DrawingGroup {
                kind,
                basis,
                hash: basis.map(|b| number_of(&mark(&b.ref_id))),
            };
            let mut ordinals = Vec::with_capacity(limit);
            let mut total = 0;
            self.with(|store| {
                store.pieces(self.layout, self.count as i64, |piece| {
                    let start = total;
                    group.visit(store, piece, "count(*)", |count| {
                        total += count;
                        Ok(())
                    })?;
                    if total > offset && start < offset + limit && total > start {
                        // Why: A block can refer to equal names in different databases, in any order.
                        let mut places = [false; ROWS_IN_A_BLOCK as usize];
                        group.visit(store, piece, "s.place", |at| {
                            if at >= piece.rows as usize || places[at] {
                                return Err(broken(piece.block));
                            }
                            places[at] = true;
                            Ok(())
                        })?;
                        let mut pos = start;
                        for (at, _) in places.iter().enumerate().filter(|(_, present)| **present) {
                            if (offset..offset + limit).contains(&pos) {
                                ordinals.push(piece.first as usize + at);
                            }
                            pos += 1;
                        }
                        if pos != total {
                            return Err(broken(piece.block));
                        }
                    }
                    Ok(())
                })
            })?;
            if offset >= total || ordinals.len() != limit.min(total - offset) {
                return Err(ProjectError::Refused(
                    "The drawing group page is missing or incomplete.".into(),
                ));
            }
            let array = held
                .view_slice(basis, kind, &ordinals)
                .map_err(ProjectError::Refused)?;
            let source = self.with(|store| store.model_for_reading(&self.state, memory))?;
            read(total, array, &source.0).map_err(ProjectError::Refused)
        })
    }

    fn group_size(&self, basis: Option<&Basis>, kind: &str) -> Result<u64, ProjectError> {
        let mut size = 0;
        self.group_query("count(*)", basis, kind, |row| {
            size += row.get::<_, u64>(0)?;
            Ok(())
        })?;
        Ok(size)
    }

    fn ordinals(&self, basis: Option<&Basis>, kind: &str) -> Result<Vec<usize>, ProjectError> {
        let mut found = Vec::new();
        self.group_query("p.first + s.place", basis, kind, |row| {
            found.push(row.get::<_, u64>(0)? as usize);
            Ok(())
        })?;
        found.sort_unstable();
        Ok(found)
    }

    fn group_query(
        &self,
        column: &str,
        basis: Option<&Basis>,
        kind: &str,
        mut see: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<()>,
    ) -> Result<(), ProjectError> {
        // Why: No row of the solve has a longer text.
        if searched(basis, kind) > self.size.longest {
            return Ok(());
        }
        self.with(|store| {
            let database = store.holder("layout", self.layout);
            let labels = match basis {
                None => vec![None],
                Some(basis) => {
                    let ids = store.label_ids(&basis.ref_id)?;
                    ids.into_iter().map(Some).collect()
                }
            };
            let places = store
                .databases()
                .flat_map(|shapes| store.databases().map(move |blocks| (shapes, blocks)));
            let places: Vec<_> = places.collect();
            for label in labels {
                for (shapes, blocks) in &places {
                    let mut statement = store.link.prepare_cached(&format!(
                        "SELECT {column} FROM {shapes}.shape k CROSS JOIN {database}.piece p
                         ON p.layout = ?1 CROSS JOIN {blocks}.slot s
                         ON s.block = p.block AND s.basis IS ?2 AND s.shape = k.id
                         WHERE k.kind = ?3 AND k.basis IS ?4"
                    ))?;
                    let ty = basis.map(|b| b.ref_type.as_str());
                    let mut rows = statement.query(params![self.layout, label, kind, ty])?;
                    while let Some(row) = rows.next()? {
                        see(row)?;
                    }
                }
            }
            Ok(())
        })
    }
}

impl Rows for Lent {
    fn count(&self) -> usize {
        self.table.len()
    }

    fn context(&self) -> Result<String, String> {
        // Why: They can be larger than every row a page asks memory for.
        if !self.need.messages() {
            return Err("This reading did not ask for the solve's messages.".into());
        }
        let table = &self.table;
        table
            .with(|store| store.context(table.solve))
            .map_err(|error| error.to_string())
    }

    fn row(&self, ordinal: usize) -> Result<Row, String> {
        self.table
            .read_row(ordinal)
            .map_err(|error| error.to_string())
    }

    fn visit(
        &self,
        wanted: Wanted,
        see: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), String> {
        let table = &self.table;
        let layout = (table.layout, table.count as i64);
        table
            .with(|store| store.scan(table.solve, layout, wanted, see))
            .map_err(|error| error.to_string())
    }

    fn group(&self, basis: Option<&Basis>, kind: &str) -> Result<Vec<usize>, String> {
        // Why: Memory was asked for only the groups the reading named.
        if !self.need.names(basis, kind) {
            let kind = shown(kind);
            return Err(format!("This reading did not ask for {kind} of this case."));
        }
        self.table
            .ordinals(basis, kind)
            .map_err(|error| error.to_string())
    }

    fn counts(&self) -> Result<&Counts, String> {
        let counts = self.counts.as_ref();
        counts.ok_or_else(|| "This reading did not ask for the solve's quantities.".into())
    }
}

impl Store {
    // Why: Only counting shows how many there are, so memory is taken as they are found.
    fn counts(
        &self,
        (layout, rows): (i64, i64),
        longest: usize,
        memory: &dyn Memory,
    ) -> Result<(Counts, Vec<Box<dyn Lease>>), ProjectError> {
        let take = |bytes| self.grant(memory, "the quantities of a solve", bytes);
        let mut held = Vec::new();
        let mut found: HashMap<(Option<i64>, i64), usize> = HashMap::new();
        self.pieces(layout, rows, |piece| {
            // Why: The index on these columns answers without reading a row.
            let mut groups = self.link.prepare_cached(&format!(
                "SELECT basis, shape, count(*) FROM {}.slot WHERE block = ?1 GROUP BY basis, shape",
                self.holder("block", piece.block)
            ))?;
            let mut groups = groups.query([piece.block])?;
            while let Some(group) = groups.next()? {
                if found.len() >= held.len() * MORE_NAMES {
                    held.push(take(MORE_NAMES as u64 * GROUP)?);
                }
                *found.entry((group.get(0)?, group.get(1)?)).or_default() +=
                    group.get::<_, usize>(2)?;
            }
            Ok(())
        })?;
        // Why: A case's name is held for each kind it has, here and in the reader's answer.
        let each = memory::text(longest as u64).saturating_mul(2) + 1024;
        held.push(take(each.saturating_mul(found.len() as u64 + 1))?);
        let mut counts = Counts::new();
        let mut row = blank();
        for ((basis, shape), count) in found {
            let basis = basis.map(|id| self.label(id)).transpose()?;
            shaped(&mut row, &self.shape(shape)?, basis.as_deref())?;
            let basis = row.basis_ref.take().map(|b| (b.ref_type, b.ref_id));
            *counts.entry((basis, row.kind.clone())).or_default() += count;
        }
        Ok((counts, held))
    }

    fn label_ids(&self, text: &str) -> Result<Vec<i64>, ProjectError> {
        let hash = number_of(&mark(text));
        let mut ids = Vec::new();
        for database in self.databases() {
            let mut found = self.link.prepare_cached(&format!(
                "SELECT id FROM {database}.label WHERE hash = ?1 AND text = ?2"
            ))?;
            for id in found.query_map(params![hash, text], |row| row.get(0))? {
                let id = id?;
                // Why: A row listed twice would give each of its case's results twice.
                if ids.contains(&id) {
                    return Err(ProjectError::Damaged(
                        "Its index of names lists one of them twice.".into(),
                    ));
                }
                ids.push(id);
            }
        }
        Ok(ids)
    }

    fn spans(
        &self,
        solve: i64,
        ordinal: i64,
        memory: &dyn Memory,
    ) -> Result<Box<[MemberSpan]>, ProjectError> {
        let database = self.holder("solve", solve);
        let count: u64 = self.link.query_row(
            &format!("SELECT count(*) FROM {database}.span WHERE solve = ?1 AND ordinal = ?2"),
            params![solve, ordinal],
            |row| row.get(0),
        )?;
        let size = size_of::<MemberSpan>() as u64;
        let most = memory::text(count.saturating_mul(size)).saturating_add(memory::FIXED);
        let _held = self.grant(memory, "a member's field", most)?;
        Ok(self
            .link
            .prepare_cached(&format!(
                "SELECT end_m, first, middle, last FROM {database}.span
                 WHERE solve = ?1 AND ordinal = ?2 ORDER BY place"
            ))?
            .query_map(params![solve, ordinal], |row| {
                Ok(MemberSpan {
                    end_m: row.get(0)?,
                    controls: [row.get(1)?, row.get(2)?, row.get(3)?],
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn context(&self, solve: i64) -> Result<String, ProjectError> {
        let database = self.holder("solve", solve);
        let (bytes, packed): (u64, Vec<u8>) = self
            .link
            .prepare_cached(&format!(
                "SELECT bytes, context FROM {database}.solve WHERE id = ?1"
            ))?
            .query_row([solve], |row| Ok((row.get(0)?, row.get(1)?)))?;
        memory::unpack(&packed, bytes)
    }
}

impl Project {
    /// Find a recorded solve by its name.
    pub fn table(&self, name: &str) -> Result<SolveTable, ProjectError> {
        let store = self.ready()?;
        let (solve, state) = store.solve_row(name)?;
        let database = store.holder("solve", solve);
        let layout = store.link.query_row(
            &format!("SELECT layout FROM {database}.solve WHERE id = ?1"),
            [solve],
            |row| row.get(0),
        )?;
        let kept = store.layout(layout).map_err(|error| error.of_solve(name))?;
        let table = SolveTable {
            store: Arc::clone(&self.store),
            solve,
            layout,
            count: kept.rows as u64,
            size: kept.size,
            name: name.to_owned(),
            state: store
                .state_hash(state)
                .map_err(|error| error.of_solve(name))?,
        };
        store.trusted()?;
        Ok(table)
    }

    /// Compare a whole solve with the record made when it was solved.
    ///
    /// Its first reading does this by itself. It reads the solve piece by piece.
    pub fn verify(&self, name: &str, memory: &dyn Memory) -> Result<(), ProjectError> {
        let store = self.ready()?;
        let (solve, _) = store.solve_row(name)?;
        store.verify_solve(solve, memory)
    }
}

pub(crate) struct Layout {
    digest: String,
    rows: i64,
    size: TextSize,
}

// Why: One name's number and mark, and a map that holds its old table while it grows.
const NAME: u64 = 96;
const MORE_NAMES: usize = 4096;
// Why: One case and kind with its count, in a map that also holds its old table while it grows.
const GROUP: u64 = 128;

pub(crate) struct Known<'a> {
    store: &'a Store,
    longest: usize,
    memory: &'a dyn Memory,
    most: Cell<usize>,
    more: RefCell<Vec<Box<dyn Lease>>>,
    labels: RefCell<HashMap<i64, Mark>>,
    shapes: RefCell<HashMap<i64, Mark>>,
    cases: RefCell<HashSet<i64>>,
    blocks: i64,
}

impl Known<'_> {
    fn label(&self, id: i64) -> Result<Mark, ProjectError> {
        if let Some(mark) = self.labels.borrow().get(&id) {
            return Ok(*mark);
        }
        // Why: The first price rests on counts in the file, which can be too low.
        if self.labels.borrow().len() >= self.most.get() {
            let bytes = MORE_NAMES as u64 * NAME;
            let more = self.store.grant(self.memory, "checking a solve", bytes)?;
            self.more.borrow_mut().push(more);
            self.most.set(self.most.get() + MORE_NAMES);
        }
        let mark = self.store.label_mark(id, self.longest)?;
        self.labels.borrow_mut().insert(id, mark);
        Ok(mark)
    }

    fn shape(&self, id: i64) -> Result<Mark, ProjectError> {
        if let Some(mark) = self.shapes.borrow().get(&id) {
            return Ok(*mark);
        }
        let mark = mark_of_shape(&self.store.shape(id)?);
        self.shapes.borrow_mut().insert(id, mark);
        Ok(mark)
    }

    fn digest(&self, block: i64, rows: i64) -> Result<String, ProjectError> {
        let store = self.store;
        let mut stream = Stream::default();
        let mut slots = store.slots(block)?;
        let mut slots = slots.query([block])?;
        let mut place = 0;
        let mut listed = Vec::new();
        while let Some(slot) = slots.next()? {
            let slot = Slot::of(slot)?;
            if slot.place != place || place == rows {
                return Err(broken(block));
            }
            place += 1;
            listed.push((slot.basis, slot.shape, slot.place));
            stream.row(
                [
                    self.label(slot.head)?,
                    self.label(slot.tail)?,
                    self.label(slot.entity)?,
                ],
                slot.basis.map(|id| self.case(id)).transpose()?,
                self.shape(slot.shape)?,
                slot.parts,
            );
            let mut parts = 0;
            if slot.parts > 0 {
                let mut found = store.link.prepare_cached(&format!(
                    "SELECT number, text, role, scale FROM {}.part
                     WHERE block = ?1 AND place = ?2 ORDER BY number",
                    store.holder("block", block)
                ))?;
                let mut found = found.query(params![block, slot.place])?;
                while let Some(part) = found.next()? {
                    let role: Option<i64> = part.get(2)?;
                    let role = role.map(|id| self.label(id)).transpose()?;
                    stream.part(part.get(0)?, self.label(part.get(1)?)?, role, part.get(3)?);
                    parts += 1;
                }
            }
            if parts != slot.parts {
                return Err(broken(block));
            }
        }
        if place != rows {
            return Err(broken(block));
        }
        self.indexed(block, listed)?;
        Ok(stream.finish())
    }

    // Why: Arrays find their rows through this index. Rows it lost would be left out unseen.
    fn indexed(
        &self,
        block: i64,
        mut listed: Vec<(Option<i64>, i64, i64)>,
    ) -> Result<(), ProjectError> {
        listed.sort_unstable();
        let mut listed = listed.into_iter();
        let mut index = self.store.link.prepare_cached(&format!(
            "SELECT basis, shape, place FROM {}.slot INDEXED BY slot_basis
             WHERE block = ?1 ORDER BY basis, shape, place",
            self.store.holder("block", block)
        ))?;
        let mut index = index.query([block])?;
        while let Some(row) = index.next()? {
            if listed.next() != Some((row.get(0)?, row.get(1)?, row.get(2)?)) {
                return Err(broken(block));
            }
        }
        match listed.next() {
            None => Ok(()),
            Some(_) => Err(broken(block)),
        }
    }

    // Why: Arrays look a case up by its name, through another index.
    fn case(&self, id: i64) -> Result<Mark, ProjectError> {
        let mark = self.label(id)?;
        if self.cases.borrow_mut().insert(id) {
            let found = self.store.label_ids(&self.store.label(id)?)?;
            if !found.contains(&id) {
                return Err(ProjectError::Damaged(
                    "One of its cases cannot be found by its name.".into(),
                ));
            }
        }
        Ok(mark)
    }

    pub(crate) fn block(&self, id: i64, rows: i64, digest: &str) -> Result<(), ProjectError> {
        // Why: A block this solve has just added holds exactly the rows it was given.
        if id > self.blocks {
            return Ok(());
        }
        if self.store.block_rows(id)? == rows && self.digest(id, rows)? == digest {
            return Ok(());
        }
        Err(broken(id))
    }

    pub(crate) fn layout(&self, id: i64) -> Result<Layout, ProjectError> {
        let kept = self.store.layout(id)?;
        let mut order = Stream::default();
        self.store.pieces(id, kept.rows, |piece| {
            let digest = self.digest(piece.block, piece.rows)?;
            if self.store.row_of("block", &digest)? != Some(piece.block) {
                return Err(broken(piece.block));
            }
            order.whole(piece.rows);
            order.text(digest.as_bytes());
            Ok(())
        })?;
        order.whole(kept.size.longest as i64);
        order.whole(kept.size.keys as i64);
        order.whole(kept.size.links as i64);
        if order.finish() != kept.digest {
            return Err(ProjectError::Damaged(
                "Its rows are not named as they were recorded.".into(),
            ));
        }
        Ok(kept)
    }
}

impl Store {
    pub(crate) fn solve_rows(&self, solve: i64) -> Result<u64, ProjectError> {
        let database = self.holder("solve", solve);
        let layout = self.link.query_row(
            &format!("SELECT layout FROM {database}.solve WHERE id = ?1"),
            [solve],
            |row| row.get(0),
        )?;
        Ok(self.layout(layout)?.rows as u64)
    }

    fn layout(&self, id: i64) -> Result<Layout, ProjectError> {
        Ok(self.link.query_row(
            &format!(
                "SELECT digest, rows, longest, keys, links FROM {}.layout WHERE id = ?1",
                self.holder("layout", id)
            ),
            [id],
            |row| {
                Ok(Layout {
                    digest: row.get(0)?,
                    rows: row.get(1)?,
                    size: TextSize {
                        longest: row.get(2)?,
                        keys: row.get(3)?,
                        links: row.get(4)?,
                    },
                })
            },
        )?)
    }

    // Why: A check meets only the names of its own solve, however many the history has.
    fn names(&self, rows: u64, size: TextSize) -> Result<u64, ProjectError> {
        Ok(rows
            .saturating_mul(4)
            .saturating_add((size.links as u64).saturating_mul(2))
            .min(self.next("label")? as u64))
    }

    pub(crate) fn known_price(&self, rows: u64, size: TextSize) -> Result<u64, ProjectError> {
        let names = self.names(rows, size)?;
        let shapes = rows.min(self.next("shape")? as u64);
        Ok(names
            .saturating_add(shapes)
            .saturating_mul(NAME)
            .saturating_add(memory::text(size.longest as u64))
            .saturating_add(memory::FIXED))
    }

    pub(crate) fn known<'a>(
        &'a self,
        rows: u64,
        size: TextSize,
        memory: &'a dyn Memory,
    ) -> Result<Known<'a>, ProjectError> {
        Ok(Known {
            store: self,
            longest: size.longest,
            memory,
            most: Cell::new(self.names(rows, size)? as usize),
            more: RefCell::default(),
            labels: RefCell::default(),
            shapes: RefCell::default(),
            cases: RefCell::default(),
            blocks: self.next("block")? - 1,
        })
    }

    pub(crate) fn label_mark(&self, id: i64, longest: usize) -> Result<Mark, ProjectError> {
        let damaged = || ProjectError::Damaged("One of its names is missing or altered.".into());
        let mut found = self.link.prepare_cached(&format!(
            "SELECT hash, CASE WHEN octet_length(text) <= ?2 THEN text END
             FROM {}.label WHERE id = ?1",
            self.holder("label", id)
        ))?;
        let mut found = found.query(params![id, longest as i64])?;
        let label = found.next()?.ok_or_else(damaged)?;
        let text = label.get_ref(1)?.as_str().map_err(|_| damaged())?;
        let mark = mark(text);
        // Why: A label under a wrong number could not be found by its text.
        if label.get::<_, i64>(0)? != number_of(&mark) {
            return Err(damaged());
        }
        Ok(mark)
    }

    pub(crate) fn sound(&self, solve: i64, memory: &dyn Memory) -> Result<(), ProjectError> {
        if !self.checked.borrow().contains(&solve) {
            self.verify_solve(solve, memory)?;
            self.checked.borrow_mut().insert(solve);
        }
        Ok(())
    }

    fn verify_solve(&self, id: i64, memory: &dyn Memory) -> Result<(), ProjectError> {
        let database = self.holder("solve", id);
        let (text, state, layout): (u64, i64, i64) = self.link.query_row(
            &format!(
                "SELECT octet_length(name) + octet_length(head) + octet_length(context), state,
                 layout FROM {database}.solve WHERE id = ?1"
            ),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let priced = || {
            let kept = self.layout(layout)?;
            Ok(self
                .known_price(kept.rows as u64, kept.size)?
                .saturating_add(memory::text(text))
                .saturating_add(self.model_text_price(state, memory)?))
        };
        let of_solve = |error: ProjectError| match self.solve_name(id) {
            Ok(name) => error.of_solve(&name),
            Err(_) => error,
        };
        let bytes = priced();
        self.trusted()?;
        let held = self.grant(memory, "checking a solve", bytes.map_err(of_solve)?)?;
        let name = self.solve_name(id)?;
        let checked = self.compare(id, &name, memory);
        drop(held);
        self.trusted()?;
        checked.map_err(|error| error.of_solve(&name))
    }

    fn compare(&self, id: i64, name: &str, memory: &dyn Memory) -> Result<(), ProjectError> {
        let database = self.holder("solve", id);
        let altered = || ProjectError::Damaged("Its results are not the ones recorded.".into());
        let (state, layout, digest, head): (i64, i64, String, String) = self.link.query_row(
            &format!("SELECT state, layout, digest, head FROM {database}.solve WHERE id = ?1"),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?;
        let state = self.check_model_text(state)?;
        let stated = self.layout(layout)?;
        let kept = self
            .known(stated.rows as u64, stated.size, memory)?
            .layout(layout);
        // Why: The layout may have returned extra grants for names.
        self.trusted()?;
        let kept = kept?;
        let mut record = self.link.query_row(
            &format!("SELECT bytes, context FROM {database}.solve WHERE id = ?1"),
            [id],
            |row| {
                let packed = row.get_ref(1)?.as_blob()?;
                Ok(record(
                    name,
                    &state,
                    &kept.digest,
                    &head,
                    row.get(0)?,
                    packed,
                ))
            },
        )?;
        drop(head);
        let mut values = self.link.prepare(&format!(
            "SELECT ordinal, value FROM {database}.result WHERE solve = ?1 ORDER BY ordinal"
        ))?;
        let mut values = values.query([id])?;
        let mut next = 0;
        while let Some(value) = values.next()? {
            if value.get::<_, i64>(0)? != next {
                return Err(altered());
            }
            next += 1;
            record.number(value.get(1)?);
        }
        let mut spans = self.link.prepare(&format!(
            "SELECT ordinal, place, end_m, first, middle, last FROM {database}.span
             WHERE solve = ?1 ORDER BY ordinal, place"
        ))?;
        let mut spans = spans.query([id])?;
        while let Some(span) = spans.next()? {
            for column in 0..2 {
                record.whole(span.get(column)?);
            }
            for column in 2..6 {
                record.number(Some(span.get(column)?));
            }
        }
        if next != kept.rows || record.finish() != digest {
            return Err(altered());
        }
        Ok(())
    }

    pub(crate) fn context_bytes(&self, solve: i64, warnings: bool) -> Result<u64, ProjectError> {
        self.message_bytes(solve, if warnings { 64 } else { 0 })
    }

    fn message_bytes(&self, solve: i64, per_byte: u64) -> Result<u64, ProjectError> {
        let database = self.holder("solve", solve);
        let (bytes, packed): (u64, u64) = self.link.query_row(
            &format!("SELECT bytes, octet_length(context) FROM {database}.solve WHERE id = ?1"),
            [solve],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let classification = bytes.saturating_mul(per_byte);
        Ok(memory::text(bytes)
            .saturating_add(classification)
            .saturating_add(memory::text(packed))
            .saturating_add(memory::FIXED))
    }
}
