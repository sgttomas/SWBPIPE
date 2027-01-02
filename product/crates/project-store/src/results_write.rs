//! Record a solve's rows as numbers. Solves share the blocks of rows they name alike.
use crate::{
    ProjectError, Store,
    digests::{LargeShape, Marks, Shape, Stream, mark, number_of},
    memory::{self, Memory},
    results_read::Known,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use swbpipe_results::reader::{
    Basis, Filter, Held, MAX_PAGE_ROWS, Published, Query, Row, TextSize,
};

const RECENT: usize = 4096;
const RECORDS_IN_A_BLOCK: i64 = 8;
pub(crate) const ROWS_IN_A_BLOCK: i64 = 4096;

// Why: Neighbouring rows share all but the last two parts of their names.
pub(crate) fn split(name: &str) -> (&str, &str) {
    name.split_at(name.rmatch_indices(':').nth(1).map_or(0, |(at, _)| at))
}

pub(crate) fn shape_of(row: &Row) -> Shape {
    shape_fields(row).map(|field| field.map(str::to_owned))
}

pub(crate) fn shape_fields(row: &Row) -> [Option<&str>; 8] {
    let m = row.metadata.as_ref();
    [
        Some(row.kind.as_str()),
        Some(row.unit.as_str()),
        row.basis_ref.as_ref().map(|b| b.ref_type.as_str()),
        m.map(|m| m.component.as_str()),
        m.map(|m| m.coordinate_system.as_str()),
        m.map(|m| m.location.as_str()),
        m.map(|m| m.basis.as_str()),
        m.map(|m| m.sign_convention.as_str()),
    ]
}

struct Cut {
    rows: i64,
    digest: String,
}

#[derive(Default)]
struct Cuts {
    record: Option<(String, Option<Basis>)>,
    marks: Marks,
    naming: Stream,
    rows: i64,
    made: Vec<Cut>,
}

impl Cuts {
    fn page(&mut self, rows: &[Published]) {
        // Why: Even the largest shape can be borrowed until this page is released.
        let mut large = None;
        for published in rows {
            self.add(&published.row, &mut large);
        }
    }

    fn add<'a>(&mut self, row: &'a Row, large: &mut LargeShape<'a>) {
        let same = self
            .record
            .as_ref()
            .is_some_and(|(entity, basis)| *entity == row.entity_ref && *basis == row.basis_ref);
        // Why: A cut that depends only on the record stays put when rows elsewhere come or go.
        let cut = !same && number_of(&self.marks.name(&row.entity_ref)) % RECORDS_IN_A_BLOCK == 0;
        if cut || self.rows == ROWS_IN_A_BLOCK {
            self.close();
        }
        if !same {
            self.record = Some((row.entity_ref.clone(), row.basis_ref.clone()));
        }
        self.marks.row(&mut self.naming, row, large);
        self.rows += 1;
    }

    fn close(&mut self) {
        if self.rows > 0 {
            self.made.push(Cut {
                rows: std::mem::take(&mut self.rows),
                digest: std::mem::take(&mut self.naming).finish(),
            });
        }
    }

    fn finish(mut self) -> Vec<Cut> {
        self.close();
        self.made
    }
}

fn pages(
    table: &Held,
    mut see: impl FnMut(Vec<Published>) -> Result<(), ProjectError>,
) -> Result<(), ProjectError> {
    let mut query = Query {
        filter: Filter::default(),
        sort: None,
        offset: 0,
        limit: MAX_PAGE_ROWS,
        locate: None,
    };
    while query.offset < table.len() {
        let page = table.page(&query).map_err(ProjectError::Refused)?;
        query.offset += page.rows.len();
        see(page.rows)?;
    }
    Ok(())
}

pub(crate) struct Names<'a> {
    store: &'a Store,
    recent: HashMap<String, i64>,
    shapes: HashMap<Shape, i64>,
}

impl<'a> Names<'a> {
    pub(crate) fn new(store: &'a Store) -> Self {
        Self {
            store,
            recent: HashMap::new(),
            shapes: HashMap::new(),
        }
    }

    pub(crate) fn label(&mut self, text: &str) -> Result<i64, ProjectError> {
        if let Some(id) = self.recent.get(text) {
            return Ok(*id);
        }
        let id = self.find_label(text)?;
        if self.recent.len() >= RECENT {
            self.recent.clear();
        }
        self.recent.insert(text.to_owned(), id);
        Ok(id)
    }

    fn find_label(&self, text: &str) -> Result<i64, ProjectError> {
        let hash = number_of(&mark(text));
        for database in self.store.databases() {
            let found = self
                .store
                .link
                .prepare_cached(&format!(
                    "SELECT id FROM {database}.label WHERE hash = ?1 AND text = ?2"
                ))?
                .query_row(params![hash, text], |row| row.get(0))
                .optional()?;
            if let Some(id) = found {
                return Ok(id);
            }
        }
        let id = self.store.next("label")?;
        self.store
            .link
            .prepare_cached("INSERT INTO main.label VALUES (?1, ?2, ?3)")?
            .execute(params![id, hash, text])?;
        Ok(id)
    }

    fn shape(&mut self, row: &Row) -> Result<i64, ProjectError> {
        let key = shape_of(row);
        if let Some(id) = self.shapes.get(&key) {
            return Ok(*id);
        }
        let id = self.find_shape(&key)?;
        if self.shapes.len() >= RECENT {
            self.shapes.clear();
        }
        self.shapes.insert(key, id);
        Ok(id)
    }

    fn find_shape(&self, key: &Shape) -> Result<i64, ProjectError> {
        for database in self.store.databases() {
            let found = self
                .store
                .link
                .prepare_cached(&format!(
                    "SELECT id FROM {database}.shape WHERE kind IS ?1 AND unit IS ?2 AND basis IS ?3
                     AND component IS ?4 AND axes IS ?5 AND station IS ?6 AND method IS ?7
                     AND sign IS ?8"
                ))?
                .query_row(rusqlite::params_from_iter(key), |row| row.get(0))
                .optional()?;
            if let Some(id) = found {
                return Ok(id);
            }
        }
        let id = self.store.next("shape")?;
        let values: [&dyn rusqlite::ToSql; 9] = [
            &id, &key[0], &key[1], &key[2], &key[3], &key[4], &key[5], &key[6], &key[7],
        ];
        self.store
            .link
            .prepare_cached("INSERT INTO main.shape VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")?
            .execute(values)?;
        Ok(id)
    }

    fn slot(&mut self, block: i64, place: i64, row: &Row) -> Result<(), ProjectError> {
        let (head, tail) = split(&row.id);
        let head = self.label(head)?;
        let tail = self.label(tail)?;
        let entity = self.label(&row.entity_ref)?;
        let basis = row
            .basis_ref
            .as_ref()
            .map(|b| self.label(&b.ref_id))
            .transpose()?;
        let shape = self.shape(row)?;
        // Why: Place 0 holds the component body, if any. The sources follow in their order.
        let mut parts = 0;
        if let Some(body) = &row.component_body {
            let text = self.label(&body.component_ref)?;
            let role = self.label(&body.section_role)?;
            self.part(params![block, place, 0, text, role, body.stiffness_scale])?;
            parts += 1;
        }
        for (i, source) in row.source_result_refs.iter().enumerate() {
            let text = self.label(source)?;
            self.part(params![
                block,
                place,
                i as i64 + 1,
                text,
                None::<i64>,
                None::<f64>
            ])?;
            parts += 1;
        }
        self.store
            .link
            .prepare_cached("INSERT INTO main.slot VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?
            .execute(params![
                block, place, head, tail, entity, basis, shape, parts
            ])?;
        Ok(())
    }

    fn part(&self, values: &[&dyn rusqlite::ToSql]) -> Result<(), ProjectError> {
        self.store
            .link
            .prepare_cached("INSERT INTO main.part VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
            .execute(values)?;
        Ok(())
    }
}

struct Blocks<'a> {
    names: Names<'a>,
    known: Known<'a>,
    layout: i64,
    cuts: std::vec::IntoIter<Cut>,
    first: i64,
    rows: i64,
    place: i64,
    fresh: Option<i64>,
}

impl<'a> Blocks<'a> {
    fn new(store: &'a Store, known: Known<'a>, layout: i64, cuts: Vec<Cut>) -> Self {
        Self {
            names: Names::new(store),
            known,
            layout,
            cuts: cuts.into_iter(),
            first: 0,
            rows: 0,
            place: 0,
            fresh: None,
        }
    }

    fn add(&mut self, row: &Row) -> Result<(), ProjectError> {
        if self.place == self.rows {
            self.open()?;
        }
        if let Some(block) = self.fresh {
            self.names.slot(block, self.place, row)?;
        }
        self.place += 1;
        Ok(())
    }

    fn open(&mut self) -> Result<(), ProjectError> {
        let store = self.names.store;
        let Cut { rows, digest } = self.cuts.next().expect("the same rows are cut and written");
        self.first += self.rows;
        self.rows = rows;
        self.place = 0;
        let known = store.row_of("block", &digest)?;
        let block = match known {
            Some(block) => {
                self.known.block(block, rows, &digest)?;
                block
            }
            None => {
                let block = store.next("block")?;
                store
                    .link
                    .prepare_cached("INSERT INTO main.block VALUES (?1, ?2, ?3)")?
                    .execute(params![block, digest, rows])?;
                block
            }
        };
        self.fresh = known.is_none().then_some(block);
        store
            .link
            .prepare_cached("INSERT INTO main.piece VALUES (?1, ?2, ?3)")?
            .execute(params![self.layout, self.first, block])?;
        Ok(())
    }
}

pub(crate) struct Written<'a> {
    pub(crate) name: &'a str,
    pub(crate) state: i64,
    pub(crate) hash: &'a str,
    pub(crate) head: String,
    pub(crate) context: &'a str,
}

fn insert(
    store: &Store,
    table: &Held,
    size: TextSize,
    solve: &Written<'_>,
    memory: &dyn Memory,
) -> Result<(), ProjectError> {
    let link = &store.link;
    let mut cuts = Cuts::default();
    pages(table, |rows| {
        cuts.page(&rows);
        Ok(())
    })?;
    let cuts = cuts.finish();
    let mut order = Stream::default();
    for cut in &cuts {
        order.whole(cut.rows);
        order.text(cut.digest.as_bytes());
    }
    order.whole(size.longest as i64);
    order.whole(size.keys as i64);
    order.whole(size.links as i64);
    let naming = order.finish();
    let known = store.known(table.len() as u64, size, memory)?;
    let layout = store.row_of("layout", &naming)?;
    if let Some(layout) = layout {
        // Why: Names damaged in the file must not become the names of a new solve.
        known.layout(layout)?;
    }
    let fresh = layout.is_none();
    if fresh {
        store.check_blocks()?;
    }
    let layout = match layout {
        Some(id) => id,
        None => {
            let id = store.next("layout")?;
            link.execute(
                "INSERT INTO main.layout VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    id,
                    naming,
                    table.len() as i64,
                    size.longest as i64,
                    size.keys as i64,
                    size.links as i64
                ],
            )?;
            id
        }
    };
    let id = store.next("solve")?;
    let context = memory::pack(solve.context.as_bytes());
    let bytes = solve.context.len() as i64;
    let mut record = record(
        solve.name,
        solve.hash,
        &naming,
        &solve.head,
        bytes,
        &context,
    );
    let mut blocks = fresh.then(|| Blocks::new(store, known, layout, cuts));
    let mut value = link.prepare_cached("INSERT INTO main.result VALUES (?1, ?2, ?3)")?;
    pages(table, |rows| {
        for published in rows {
            let ordinal = published.ordinal as i64;
            value.execute(params![id, ordinal, published.row.value])?;
            record.number(published.row.value);
            if let Some(blocks) = &mut blocks {
                blocks.add(&published.row)?;
            }
        }
        Ok(())
    })?;
    insert_spans(link, table, id, &mut record)?;
    link.execute(
        "INSERT INTO main.solve VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            solve.name,
            solve.state,
            layout,
            record.finish(),
            solve.head,
            bytes,
            context
        ],
    )?;
    Ok(())
}

// Why: The messages are hashed as they are kept, so a check need not unpack them.
pub(crate) fn record(
    name: &str,
    state: &str,
    layout: &str,
    head: &str,
    bytes: i64,
    context: &[u8],
) -> Stream {
    let mut stream = Stream::default();
    for text in [name, state, layout, head] {
        stream.text(text.as_bytes());
    }
    stream.whole(bytes);
    stream.text(context);
    stream
}

fn insert_spans(
    link: &Connection,
    table: &Held,
    solve: i64,
    record: &mut Stream,
) -> Result<(), ProjectError> {
    let mut statement =
        link.prepare_cached("INSERT INTO main.span VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
    for ordinal in table.member_ordinals() {
        let basis = table.member_basis(ordinal).map_err(ProjectError::Refused)?;
        for (place, span) in basis.spans().iter().enumerate() {
            let [first, middle, last] = span.controls;
            statement.execute(params![
                solve,
                ordinal as i64,
                place as i64,
                span.end_m,
                first,
                middle,
                last
            ])?;
            record.whole(ordinal as i64);
            record.whole(place as i64);
            for value in [span.end_m, first, middle, last] {
                record.number(Some(value));
            }
        }
    }
    Ok(())
}

impl Store {
    pub(crate) fn row_of(&self, table: &str, digest: &str) -> Result<Option<i64>, ProjectError> {
        Ok(self.find(table, "digest", digest)?.map(|(_, id)| id))
    }

    pub(crate) fn write_solve<'a>(
        &mut self,
        table: &Held,
        solve: impl FnOnce(&Self) -> Result<Written<'a>, ProjectError>,
        head_bytes: u64,
        text: u64,
        memory: &dyn Memory,
        admit: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), ProjectError> {
        let rows = table.len() as u64;
        let size = table.text_size().map_err(ProjectError::Refused)?;
        let page = rows.min(MAX_PAGE_ROWS as u64);
        let (before, pages) = self.workspace_bytes(head_bytes)?;
        // Why: The JSON, bound parameter and encoded record coexist while SQLite fills the new pages.
        let head = head_bytes.saturating_mul(3).saturating_add(pages);
        // Why: Cuts releases its shapes before verification uses the fixed allowance in its price.
        const _: () = assert!(crate::digests::SHAPE_BYTES <= memory::FIXED);
        let working = self.known_price(rows, size)?;
        debug_assert!(working >= crate::digests::SHAPE_BYTES);
        // Why: Names not seen before, and each cache of names, hold at most the solved table's text.
        let most = (table.bytes() as u64)
            .saturating_mul(4)
            .saturating_add(rows.saturating_mul(128))
            .saturating_add((size.links as u64).saturating_mul(96))
            .saturating_add(page.saturating_mul(memory::text(size.longest as u64) + 1024))
            .saturating_add(working)
            .saturating_add(head)
            .saturating_add(memory::text(text))
            .saturating_add(memory::FIXED);
        let lease = self.grant(memory, "recording the solve", most)?;
        let written = (|| -> Result<_, ProjectError> {
            let act = self.link.unchecked_transaction()?;
            let solve = solve(self)?;
            insert(self, table, size, &solve, memory)?;
            // Why: A failed measurement must still roll back both the state and its solve.
            let added = self.added_bytes()?.saturating_sub(before);
            self.trusted()?;
            let decision = admit();
            self.trusted()?;
            decision.map_err(ProjectError::Refused)?;
            act.commit()?;
            Ok(added)
        })();
        // Why: A statement keeps the text it was last given.
        self.link.flush_prepared_statement_cache();
        self.retain(lease, written?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_name_joins_to_itself() {
        for (name, parts) in [
            ("", ("", "")),
            ("plain", ("", "plain")),
            ("a:b", ("", "a:b")),
            ("a:b:c", ("a", ":b:c")),
            ("result:Δ::x", ("result:Δ", "::x")),
        ] {
            assert_eq!(split(name), parts);
            assert_eq!([parts.0, parts.1].concat(), name);
        }
    }
}
