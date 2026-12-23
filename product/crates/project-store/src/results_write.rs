//! Record a solve's rows as numbers. Solves share the blocks of rows they name alike.
use crate::{
    ProjectError, Store,
    memory::{self, Memory},
};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use swbpipe_results::reader::{Basis, Filter, Held, MAX_PAGE_ROWS, Published, Query, Row};

const RECENT: usize = 4096;
const RECORDS_IN_A_BLOCK: i64 = 8;
const ROWS_IN_A_BLOCK: i64 = 4096;

// Why: Neighbouring rows share all but the last two parts of their names.
pub(crate) fn split(name: &str) -> (&str, &str) {
    name.split_at(name.rmatch_indices(':').nth(1).map_or(0, |(at, _)| at))
}

pub(crate) fn fingerprint(text: &str) -> i64 {
    let digest = Sha256::digest(text.as_bytes());
    i64::from_be_bytes(digest[..8].try_into().unwrap())
}

fn absorb(digest: &mut Sha256, text: Option<&str>) {
    match text {
        None => digest.update([0]),
        Some(text) => {
            digest.update([1]);
            digest.update((text.len() as u64).to_le_bytes());
            digest.update(text.as_bytes());
        }
    }
}

fn absorb_number(digest: &mut Sha256, value: Option<f64>) {
    match value {
        None => digest.update([0]),
        Some(value) => {
            digest.update([1]);
            digest.update(value.to_bits().to_le_bytes());
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Naming(Sha256);

impl Naming {
    pub(crate) fn add(&mut self, row: &Row) {
        let digest = &mut self.0;
        for text in [&row.id, &row.kind, &row.unit, &row.entity_ref] {
            absorb(digest, Some(text));
        }
        let basis = row.basis_ref.as_ref();
        absorb(digest, basis.map(|b| b.ref_type.as_str()));
        absorb(digest, basis.map(|b| b.ref_id.as_str()));
        match &row.metadata {
            None => digest.update([0]),
            Some(m) => {
                digest.update([1]);
                for text in [
                    &m.component,
                    &m.coordinate_system,
                    &m.location,
                    &m.basis,
                    &m.sign_convention,
                ] {
                    absorb(digest, Some(text));
                }
            }
        }
        digest.update((row.source_result_refs.len() as u64).to_le_bytes());
        for source in &row.source_result_refs {
            absorb(digest, Some(source));
        }
        let body = row.component_body.as_ref();
        absorb(digest, body.map(|b| b.component_ref.as_str()));
        absorb(digest, body.map(|b| b.section_role.as_str()));
        absorb_number(digest, body.map(|b| b.stiffness_scale));
    }

    pub(crate) fn finish(self) -> String {
        format!("{:x}", self.0.finalize())
    }
}

#[derive(Default)]
pub(crate) struct Order(Sha256);

impl Order {
    pub(crate) fn add(&mut self, rows: i64, digest: &str) {
        self.0.update(rows.to_le_bytes());
        absorb(&mut self.0, Some(digest));
    }

    pub(crate) fn finish(self) -> String {
        format!("{:x}", self.0.finalize())
    }
}

struct Cut {
    rows: i64,
    digest: String,
}

#[derive(Default)]
struct Cuts {
    record: Option<(String, Option<Basis>)>,
    naming: Naming,
    rows: i64,
    made: Vec<Cut>,
}

impl Cuts {
    fn add(&mut self, row: &Row) {
        let same = self
            .record
            .as_ref()
            .is_some_and(|(entity, basis)| *entity == row.entity_ref && *basis == row.basis_ref);
        // Why: A cut that depends only on the record stays put when rows elsewhere come or go.
        let cut = !same && fingerprint(&row.entity_ref) % RECORDS_IN_A_BLOCK == 0;
        if cut || self.rows == ROWS_IN_A_BLOCK {
            self.close();
        }
        if !same {
            self.record = Some((row.entity_ref.clone(), row.basis_ref.clone()));
        }
        self.naming.add(row);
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

pub(crate) struct Record(Sha256);

impl Record {
    pub(crate) fn new(name: &str, state: &str, layout: &str, head: &str, context: &str) -> Self {
        let mut digest = Sha256::new();
        for text in [name, state, layout, head, context] {
            absorb(&mut digest, Some(text));
        }
        Self(digest)
    }

    pub(crate) fn value(&mut self, value: Option<f64>) {
        absorb_number(&mut self.0, value);
    }

    pub(crate) fn span(&mut self, ordinal: i64, span: [f64; 4]) {
        self.0.update(ordinal.to_le_bytes());
        for value in span {
            absorb_number(&mut self.0, Some(value));
        }
    }

    pub(crate) fn finish(self) -> String {
        format!("{:x}", self.0.finalize())
    }
}

fn pages(
    table: &Held,
    mut see: impl FnMut(Published) -> Result<(), ProjectError>,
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
        for row in page.rows {
            see(row)?;
        }
    }
    Ok(())
}

pub(crate) fn text_bytes(row: &Row) -> usize {
    let metadata = row.metadata.as_ref().map_or(0, |m| {
        m.component.len()
            + m.coordinate_system.len()
            + m.location.len()
            + m.basis.len()
            + m.sign_convention.len()
    });
    let basis = row
        .basis_ref
        .as_ref()
        .map_or(0, |b| b.ref_type.len() + b.ref_id.len());
    let body = row
        .component_body
        .as_ref()
        .map_or(0, |b| b.component_ref.len() + b.section_role.len());
    let sources: usize = row.source_result_refs.iter().map(|s| s.len() + 24).sum();
    row.id.len()
        + row.kind.len()
        + row.unit.len()
        + row.entity_ref.len()
        + metadata
        + basis
        + body
        + sources
}

struct Names<'a> {
    store: &'a Store,
    recent: HashMap<String, i64>,
    shapes: HashMap<[Option<String>; 8], i64>,
}

impl<'a> Names<'a> {
    fn new(store: &'a Store) -> Self {
        Self {
            store,
            recent: HashMap::new(),
            shapes: HashMap::new(),
        }
    }

    fn label(&mut self, text: &str) -> Result<i64, ProjectError> {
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
        let hash = fingerprint(text);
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
        let m = row.metadata.as_ref();
        let key = [
            Some(row.kind.clone()),
            Some(row.unit.clone()),
            row.basis_ref.as_ref().map(|b| b.ref_type.clone()),
            m.map(|m| m.component.clone()),
            m.map(|m| m.coordinate_system.clone()),
            m.map(|m| m.location.clone()),
            m.map(|m| m.basis.clone()),
            m.map(|m| m.sign_convention.clone()),
        ];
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

    fn find_shape(&self, key: &[Option<String>; 8]) -> Result<i64, ProjectError> {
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
    layout: i64,
    cuts: std::vec::IntoIter<Cut>,
    first: i64,
    rows: i64,
    place: i64,
    fresh: Option<i64>,
}

impl<'a> Blocks<'a> {
    fn new(store: &'a Store, layout: i64, cuts: Vec<Cut>) -> Self {
        Self {
            names: Names::new(store),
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
            Some(block) => block,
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

pub(crate) struct Written {
    pub(crate) name: String,
    pub(crate) state: i64,
    pub(crate) hash: String,
    pub(crate) head: String,
    pub(crate) context: String,
}

fn insert(store: &Store, table: &Held, solve: &Written) -> Result<(), ProjectError> {
    let link = &store.link;
    let mut cuts = Cuts::default();
    let mut longest = 0;
    pages(table, |published| {
        cuts.add(&published.row);
        longest = longest.max(text_bytes(&published.row));
        Ok(())
    })?;
    let cuts = cuts.finish();
    let mut order = Order::default();
    for cut in &cuts {
        order.add(cut.rows, &cut.digest);
    }
    let naming = order.finish();
    let layout = store.row_of("layout", &naming)?;
    let fresh = layout.is_none();
    let layout = match layout {
        Some(id) => id,
        None => {
            let id = store.next("layout")?;
            link.execute(
                "INSERT INTO main.layout VALUES (?1, ?2, ?3, ?4)",
                params![id, naming, table.len() as i64, longest as i64],
            )?;
            id
        }
    };
    let id = store.next("solve")?;
    let mut record = Record::new(
        &solve.name,
        &solve.hash,
        &naming,
        &solve.head,
        &solve.context,
    );
    let mut blocks = fresh.then(|| Blocks::new(store, layout, cuts));
    let mut value = link.prepare_cached("INSERT INTO main.result VALUES (?1, ?2, ?3)")?;
    pages(table, |published| {
        let ordinal = published.ordinal as i64;
        value.execute(params![id, ordinal, published.row.value])?;
        record.value(published.row.value);
        if let Some(blocks) = &mut blocks {
            blocks.add(&published.row)?;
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
            solve.context.len() as i64,
            memory::pack(solve.context.as_bytes())
        ],
    )?;
    Ok(())
}

fn insert_spans(
    link: &Connection,
    table: &Held,
    solve: i64,
    record: &mut Record,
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
            record.span(ordinal as i64, [span.end_m, first, middle, last]);
        }
    }
    Ok(())
}

impl Store {
    pub(crate) fn row_of(&self, table: &str, digest: &str) -> Result<Option<i64>, ProjectError> {
        for database in self.databases() {
            let found = self
                .link
                .prepare_cached(&format!(
                    "SELECT id FROM {database}.{table} WHERE digest = ?1"
                ))?
                .query_row([digest], |row| row.get(0))
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    pub(crate) fn write_solve(
        &mut self,
        table: &Held,
        solve: &Written,
        memory: &dyn Memory,
    ) -> Result<(), ProjectError> {
        let rows = table.len() as u64;
        let before = self.added_bytes()?;
        // Why: Names not seen before are at most the text the solved table already holds.
        let most = (table.bytes() as u64)
            .saturating_mul(2)
            .saturating_add(rows.saturating_mul(128))
            .saturating_add(memory::text(solve.context.len() as u64))
            .saturating_add(memory::FIXED);
        let mut lease = memory::take(memory, "recording the solve", most)?;
        let act = self.link.unchecked_transaction()?;
        insert(self, table, solve)?;
        act.commit()?;
        self.link.flush_prepared_statement_cache();
        lease.shrink_to(self.added_bytes()?.saturating_sub(before));
        self.keep(lease);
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
