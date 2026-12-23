//! Read a recorded solve from the project through the result reader, a row at a time.
use crate::{
    Project, ProjectError, Store,
    memory::{self, Memory},
    results_write::{Naming, Order, Record, text_bytes},
};
use rusqlite::{OptionalExtension, Statement, params};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};
use swbpipe_results::reader::{
    Basis, ComponentBody, Held, Identity, Kinds, MemberSpan, Metadata, Row, Rows, Wanted,
};

const RECENT: usize = 4096;

/// How much of a table one reading may hold at once.
#[derive(Clone, Debug, PartialEq)]
pub enum Need {
    /// At most this many rows, in publication order.
    Rows(usize),
    /// At most this many rows after comparing or ordering every row.
    Search(usize),
    /// Every row of one kind for a case or combination.
    Group { basis: Basis, kind: String },
}

fn price(longest: u64, rows: u64, compared: u64) -> u64 {
    let row = longest.saturating_mul(3).saturating_add(1024);
    let kept = RECENT as u64 * (longest.min(4096) + 96);
    rows.saturating_mul(row)
        .saturating_add(compared.saturating_mul(longest.min(512) + 96))
        .saturating_add(kept)
        .saturating_add(memory::FIXED)
}

/// A recorded solve, found but not read.
#[derive(Clone, Debug)]
pub struct SolveTable {
    store: Arc<Mutex<Store>>,
    solve: i64,
    layout: i64,
    count: u64,
    longest: u64,
    name: String,
    state: String,
}

type Shape = [Option<String>; 8];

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

    fn label(&self, id: i64) -> Result<String, ProjectError> {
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

    // Why: A query by index would show a lost row as a shorter answer.
    fn whole(&self, layout: i64, rows: i64) -> Result<(), ProjectError> {
        self.pieces(layout, rows, |piece| {
            let (held, last): (i64, Option<i64>) = self
                .link
                .prepare_cached(&format!(
                    "SELECT count(*), max(place) FROM {}.slot WHERE block = ?1",
                    self.holder("block", piece.block)
                ))?
                .query_row([piece.block], |row| Ok((row.get(0)?, row.get(1)?)))?;
            if held != piece.rows || last != Some(piece.rows - 1) {
                return Err(broken(piece.block));
            }
            Ok(())
        })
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
        let mut worn = (0, None);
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
                if worn != (slot.shape, slot.basis) {
                    let basis = slot.basis.map(label).transpose()?;
                    shaped(&mut row, &self.shape(slot.shape)?, basis.as_deref())?;
                    worn = (slot.shape, slot.basis);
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
            Ok(())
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

impl SolveTable {
    fn with<T>(
        &self,
        read: impl FnOnce(&Store) -> Result<T, ProjectError>,
    ) -> Result<T, ProjectError> {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        store.trusted()?;
        read(&store).map_err(|error| error.of_solve(&self.name))
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The memory one reading takes, known before any of its rows is read.
    pub fn price(&self, need: &Need) -> Result<u64, ProjectError> {
        let (rows, compared) = match need {
            Need::Rows(rows) => (*rows as u64, 0),
            Need::Search(rows) => (*rows as u64, self.count),
            Need::Group { basis, kind } => (self.group_size(basis, kind)?, 0),
        };
        Ok(price(self.longest, rows.min(self.count), compared))
    }

    /// Take the memory, then lend the reader this solve's rows.
    pub fn read<T>(
        &self,
        kinds: Arc<Kinds>,
        revision: u64,
        need: Need,
        memory: &dyn Memory,
        read: impl FnOnce(&mut Held) -> Result<T, String>,
    ) -> Result<T, ProjectError> {
        let _held = memory::take(memory, "reading results", self.price(&need)?)?;
        let identity = Identity {
            solve: self.name.clone(),
            state: self.state.clone(),
            revision,
        };
        let mut table =
            Held::stored(identity, Arc::new(self.clone()), kinds).map_err(ProjectError::Refused)?;
        read(&mut table).map_err(ProjectError::Refused)
    }

    /// The member field recorded with a row, in the order of its stations.
    pub fn spans(&self, ordinal: usize) -> Result<Box<[MemberSpan]>, ProjectError> {
        self.with(|store| store.spans(self.solve, ordinal as i64))
    }

    fn read_row(&self, ordinal: usize) -> Result<Row, ProjectError> {
        self.with(|store| {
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
        })
    }

    fn group_size(&self, basis: &Basis, kind: &str) -> Result<u64, ProjectError> {
        let mut size = 0;
        self.group_query("count(*)", Some(basis), kind, |row| {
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

impl Rows for SolveTable {
    fn count(&self) -> usize {
        self.len()
    }

    fn context(&self) -> Result<String, String> {
        self.with(|store| store.context(self.solve))
            .map_err(|error| error.to_string())
    }

    fn row(&self, ordinal: usize) -> Result<Row, String> {
        self.read_row(ordinal).map_err(|error| error.to_string())
    }

    fn visit(
        &self,
        wanted: Wanted,
        see: &mut dyn FnMut(usize, &Row) -> Result<(), String>,
    ) -> Result<(), String> {
        let layout = (self.layout, self.count as i64);
        self.with(|store| store.scan(self.solve, layout, wanted, see))
            .map_err(|error| error.to_string())
    }

    fn group(&self, basis: Option<&Basis>, kind: &str) -> Result<Vec<usize>, String> {
        self.ordinals(basis, kind)
            .map_err(|error| error.to_string())
    }
}

impl Store {
    fn label_ids(&self, text: &str) -> Result<Vec<i64>, ProjectError> {
        let hash = crate::results_write::fingerprint(text);
        let mut ids = Vec::new();
        for database in self.databases() {
            let mut found = self.link.prepare_cached(&format!(
                "SELECT id FROM {database}.label WHERE hash = ?1 AND text = ?2"
            ))?;
            for id in found.query_map(params![hash, text], |row| row.get(0))? {
                ids.push(id?);
            }
        }
        Ok(ids)
    }

    fn spans(&self, solve: i64, ordinal: i64) -> Result<Box<[MemberSpan]>, ProjectError> {
        let database = self.holder("solve", solve);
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
    /// Find a recorded solve by its name, and check that no row's name is missing.
    pub fn table(&self, name: &str) -> Result<SolveTable, ProjectError> {
        let store = self.lock();
        for database in store.databases() {
            let found = store
                .link
                .prepare_cached(&format!(
                    "SELECT id, layout, state FROM {database}.solve WHERE name = ?1"
                ))?
                .query_row([name], |row| {
                    Ok((row.get(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?))
                })
                .optional()?;
            let Some((solve, layout, state)) = found else {
                continue;
            };
            let (count, longest): (u64, u64) = store.link.query_row(
                &format!(
                    "SELECT rows, longest FROM {}.layout WHERE id = ?1",
                    store.holder("layout", layout)
                ),
                [layout],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            let state = store.state_hash(state)?;
            store
                .whole(layout, count as i64)
                .map_err(|error| error.of_solve(name))?;
            return Ok(SolveTable {
                store: Arc::clone(&self.store),
                solve,
                layout,
                count,
                longest,
                name: name.to_owned(),
                state,
            });
        }
        Err(ProjectError::Refused(format!(
            "The history has no solve {name}."
        )))
    }

    /// Read every row of a solve again and compare it with the record made when it was solved.
    pub fn verify(&self, name: &str, memory: &dyn Memory) -> Result<(), ProjectError> {
        let table = self.table(name)?;
        self.lock().verify_solve(table.solve, memory)
    }
}

impl Store {
    pub(crate) fn verify_solve(&self, id: i64, memory: &dyn Memory) -> Result<(), ProjectError> {
        let database = self.holder("solve", id);
        let missing = || ProjectError::Damaged("A recorded solve is missing.".into());
        let (name, state, layout, digest, head): (String, i64, i64, String, String) = self
            .link
            .query_row(
                &format!(
                    "SELECT name, state, layout, digest, head FROM {database}.solve WHERE id = ?1"
                ),
                [id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()?
            .ok_or_else(missing)?;
        let (named, count, longest): (String, u64, u64) = self
            .link
            .query_row(
                &format!(
                    "SELECT digest, rows, longest FROM {}.layout WHERE id = ?1",
                    self.holder("layout", layout)
                ),
                [layout],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .ok_or_else(missing)?;
        let _held = memory::take(memory, "checking a solve", price(longest, 1, 0))?;
        let mut record = {
            let _held = memory::take(memory, "the solve's messages", self.context_bytes(id)?)?;
            let context = self.context(id)?;
            Record::new(&name, &self.state_hash(state)?, &named, &head, &context)
        };
        let mut naming = Naming::default();
        let mut order = Order::default();
        let mut whole = true;
        let mut left = 0;
        let mut found = 0;
        let everything = Wanted {
            id: true,
            value: true,
            sources: true,
        };
        self.scan(
            id,
            (layout, count as i64),
            everything,
            &mut |ordinal, row| {
                let piece = self
                    .piece(layout, ordinal as i64)
                    .map_err(|error| error.to_string())?;
                if left == 0 {
                    left = piece.rows;
                }
                left -= 1;
                found = found.max(text_bytes(row) as u64);
                naming.add(row);
                record.value(row.value);
                if left == 0 {
                    let digest = std::mem::take(&mut naming).finish();
                    order.add(piece.rows, &digest);
                    whole &= self
                        .row_of("block", &digest)
                        .is_ok_and(|b| b == Some(piece.block));
                }
                Ok(())
            },
        )?;
        let mut spans = self.link.prepare(&format!(
            "SELECT ordinal, end_m, first, middle, last FROM {database}.span
             WHERE solve = ?1 ORDER BY ordinal, place"
        ))?;
        let mut spans = spans.query([id])?;
        while let Some(span) = spans.next()? {
            record.span(
                span.get(0)?,
                [span.get(1)?, span.get(2)?, span.get(3)?, span.get(4)?],
            );
        }
        if !whole || found != longest || order.finish() != named || record.finish() != digest {
            return Err(ProjectError::Damaged(format!(
                "The results of solve {name} are not the ones recorded."
            )));
        }
        Ok(())
    }
}

impl SolveTable {
    pub(crate) fn solve_id(&self) -> i64 {
        self.solve
    }
}

impl Store {
    pub(crate) fn context_bytes(&self, solve: i64) -> Result<u64, ProjectError> {
        let database = self.holder("solve", solve);
        let (bytes, packed): (u64, u64) = self.link.query_row(
            &format!("SELECT bytes, octet_length(context) FROM {database}.solve WHERE id = ?1"),
            [solve],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(memory::text(bytes)
            .saturating_add(memory::text(packed))
            .saturating_add(memory::FIXED))
    }
}
