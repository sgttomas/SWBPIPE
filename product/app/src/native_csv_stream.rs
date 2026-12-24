//! The window receives one page. The native writer streams the selected rows from that same solve.
use crate::SolveBytes;
use super::native_result_download::{
    HostIo, OwnedWrite, SaveAdmission, SaveError, SaveIo, cleanup, failure, open_new,
};
use serde::Serialize;
use serde_json::Value;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use swbpipe_results::reader::{DisplayUnits, Held, Identity, Kinds, Query, TablePage};

pub(crate) const MAX_CHUNK_BYTES: usize = 4 << 20;

struct Stream {
    file: Box<dyn OwnedWrite>,
    bytes: u64,
}

impl Write for Stream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let n = self
            .file
            .write(&buffer[..buffer.len().min(MAX_CHUNK_BYTES)])?;
        self.bytes = self
            .bytes
            .checked_add(n as u64)
            .ok_or(io::ErrorKind::FileTooLarge)?;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[derive(Debug, Serialize)]
pub(super) struct SaveReceipt<'a> {
    pub outcome: &'static str,
    pub identity: &'a Identity,
    pub file_name: String,
    pub rows: usize,
    pub byte_count: u64,
}

#[derive(Serialize)]
struct Shown<'a> {
    current: bool,
    names: crate::names::Names<'a>,
    selection: Option<u64>,
    #[serde(flatten)]
    page: TablePage<'a>,
}

pub(crate) struct Plan {
    identity: Identity,
    query: Query,
    units: DisplayUnits,
    rows: usize,
}

#[derive(Default)]
pub(crate) struct Preview {
    number: u64,
    latest: Option<Arc<Plan>>,
}

impl Preview {
    pub(crate) fn prepare(
        &mut self,
        data: &Held,
        source: &swbpipe_model_records::model::Model,
        current: bool,
        person: bool,
        args: &Value,
    ) -> Result<Value, String> {
        let query = serde_json::from_value(args["query"].clone()).map_err(|e| e.to_string())?;
        let units = serde_json::from_value(args["units"].clone()).map_err(|e| e.to_string())?;
        let page = data.table(&query, units)?;
        let names = crate::names::Names::table(source, data, &page)?;
        let selection = if person {
            self.number = self
                .number
                .checked_add(1)
                .ok_or("Table identity exhausted")?;
            self.latest = Some(Arc::new(Plan {
                identity: data.identity().clone(),
                query,
                units,
                rows: page.total,
            }));
            Some(self.number)
        } else {
            None
        };
        Ok(crate::wire::value(Shown {
            current,
            names,
            selection,
            page,
        }))
    }

    pub(crate) fn selected(&self, args: &Value) -> Result<Arc<Plan>, String> {
        let plan = self.latest.as_ref().ok_or("Open a table before saving")?;
        if args["selection"].as_u64() != Some(self.number)
            || args["solve"].as_str() != Some(plan.identity.solve.as_str())
            || args["revision"].as_u64() != Some(plan.identity.revision)
        {
            return Err("The displayed table changed. Refresh the selection.".into());
        }
        Ok(plan.clone())
    }
}

impl Plan {
    pub(crate) fn solve(&self) -> (&str, u64) {
        (&self.identity.solve, self.identity.revision)
    }

    pub(crate) fn save(
        &self,
        source: &SolveBytes,
        kinds: Arc<Kinds>,
        admission: &SaveAdmission,
        choose: impl FnOnce() -> Result<Option<PathBuf>, String>,
    ) -> Result<Value, String> {
        let _permit = admission
            .admit()
            .map_err(|_| "A result save is already in progress")?;
        source.with_reader(kinds, |table| {
            if table.identity() != &self.identity {
                return Err("The solve no longer matches the table".into());
            }
            let Some(path) = choose()? else {
                return Ok(Value::Null);
            };
            let receipt = self.write(table, &path, &HostIo).map_err(refusal)?;
            Ok(crate::wire::value(receipt))
        })
    }

    fn write(
        &self,
        table: &Held,
        path: &Path,
        io: &impl SaveIo,
    ) -> Result<SaveReceipt<'_>, SaveError> {
        let fill = |stream: &mut Stream| table.write_csv(&self.query, self.units, stream);
        let (file_name, byte_count) = write_new(path, io, self.rows, fill)?;
        Ok(SaveReceipt {
            outcome: "saved",
            identity: &self.identity,
            file_name,
            rows: self.rows,
            byte_count,
        })
    }
}

fn refusal(e: SaveError) -> String {
    if e.code == "FILE_EXISTS" {
        "Choose a new file name. The existing file is unchanged.".to_string()
    } else {
        format!("{} {} (cleanup {})", e.message, e.code, e.cleanup)
    }
}

/// Save one new file of this many rows where the person chooses, or leave none behind.
/// It gives the file's name and size, or nothing where the person cancels.
pub(crate) fn save_new(
    admission: &SaveAdmission,
    choose: impl FnOnce() -> Result<Option<PathBuf>, String>,
    rows: usize,
    fill: impl FnOnce(&mut dyn Write) -> Result<usize, String>,
) -> Result<Option<(String, u64)>, String> {
    let _permit = admission
        .admit()
        .map_err(|_| "A result save is already in progress")?;
    let Some(path) = choose()? else {
        return Ok(None);
    };
    write_new(&path, &HostIo, rows, |stream| fill(stream))
        .map(Some)
        .map_err(refusal)
}

fn write_new(
    path: &Path,
    io: &impl SaveIo,
    expected: usize,
    fill: impl FnOnce(&mut Stream) -> Result<usize, String>,
) -> Result<(String, u64), SaveError> {
    let file = open_new(path, io)?;
    let owned = file.identity().ok();
    let mut stream = Stream { file, bytes: 0 };
    let result = fill(&mut stream)
        .map_err(|_| failure("WRITE_FAILED", "stream"))
        .and_then(|rows| {
            if rows != expected {
                return Err(failure("ROW_COUNT_MISMATCH", "stream"));
            }
            stream
                .flush()
                .map_err(|_| failure("FLUSH_FAILED", "flush"))?;
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            Ok((name, stream.bytes))
        });
    // Why: Keep the file open through the identity check so its inode cannot be reused.
    result.map_err(|mut error| {
        cleanup(&mut error, path, owned, io);
        error
    })
}

#[cfg(test)]
#[path = "native_csv_stream_tests.rs"]
mod tests;
