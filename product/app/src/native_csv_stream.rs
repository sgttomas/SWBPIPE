//! The window receives one page. The native writer streams the selected rows from that same solve.
use super::{SaveAdmission, save_staged};
use crate::SolveBytes;
use serde::Serialize;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use swbpipe_results::reader::{DisplayUnits, Held, Identity, Kinds, Query, TablePage};

#[derive(Serialize)]
struct Placed<'a> {
    outcome: &'static str,
    identity: &'a Identity,
    file_name: &'a str,
    rows: usize,
    byte_count: u64,
    durability: swbpipe_project_store::Durability,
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
        memory: &crate::MemoryGrant,
    ) -> Result<crate::Reply, String> {
        source.with_reader(kinds, |table| self.write(table, admission, choose, memory))
    }

    fn write(
        &self,
        table: &Held,
        admission: &SaveAdmission,
        choose: impl FnOnce() -> crate::services::Choice,
        memory: &crate::MemoryGrant,
    ) -> Result<crate::Reply, String> {
        if table.identity() != &self.identity {
            return Err("The solve no longer matches the table".into());
        }
        save_staged(
            admission,
            choose,
            self.rows,
            |mut file| table.write_csv(&self.query, self.units, &mut file),
            |file_name, byte_count, durability| {
                crate::Reply::file(
                    memory,
                    &Placed {
                        outcome: "saved",
                        identity: &self.identity,
                        file_name,
                        rows: self.rows,
                        byte_count,
                        durability,
                    },
                )
            },
        )
    }
}

#[cfg(test)]
#[path = "native_csv_stream_tests.rs"]
mod tests;
