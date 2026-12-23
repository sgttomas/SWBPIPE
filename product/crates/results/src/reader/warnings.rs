//! The warnings a solve gave, by code. Their text can run to megabytes and is never copied.
use super::{Basis, Filter, Held, Query, MAX_PAGE_ROWS};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Context {
    diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Diagnostic {
    code: String,
    severity: String,
    #[serde(default)]
    affected_refs: Vec<String>,
}

/// The codes of a solve's warnings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Warnings {
    by_case: BTreeMap<(String, String), BTreeSet<String>>,
    /// Warnings that name none of the cases asked about, nor a result of one.
    pub of_no_case: BTreeSet<String>,
}

impl Warnings {
    pub fn of(&self, case: &Basis) -> impl Iterator<Item = &str> + '_ {
        let codes = self.by_case.get(&key(case));
        codes.into_iter().flatten().map(String::as_str)
    }
}

fn key(case: &Basis) -> (String, String) {
    (case.ref_type.clone(), case.ref_id.clone())
}

impl Held {
    /// Read the codes of the warnings the solve gave about these cases and combinations.
    ///
    /// A warning is about a case that it names, or whose result it names. One that names an
    /// id they share is about each of them.
    pub fn warnings(&self, cases: &[Basis]) -> Result<Warnings, String> {
        let context: Context =
            serde_json::from_str(self.frame.context()?).map_err(|error| error.to_string())?;
        let given = context.diagnostics.into_iter();
        let given: Vec<Diagnostic> = given.filter(|one| one.severity == "warning").collect();
        let mut about: BTreeMap<&str, BTreeSet<(String, String)>> = BTreeMap::new();
        for case in cases {
            about.entry(&case.ref_id).or_default().insert(key(case));
        }
        // Why: A case and a result may share an id, so every name is looked for among both.
        let named: BTreeSet<&String> = given.iter().flat_map(|one| &one.affected_refs).collect();
        let results = self.cases_of_results(&named)?;
        let asked: BTreeSet<(String, String)> = cases.iter().map(key).collect();
        for (id, case) in results.iter().filter(|(_, case)| asked.contains(case)) {
            about.entry(id).or_default().insert(case.clone());
        }
        let mut warnings = Warnings::default();
        for one in &given {
            let named = one.affected_refs.iter().filter_map(|name| about.get(name.as_str()));
            let named: BTreeSet<&(String, String)> = named.flatten().collect();
            if named.is_empty() {
                warnings.of_no_case.insert(one.code.clone());
            }
            for case in named {
                let codes = warnings.by_case.entry(case.clone()).or_default();
                codes.insert(one.code.clone());
            }
        }
        Ok(warnings)
    }

    fn cases_of_results(
        &self,
        names: &BTreeSet<&String>,
    ) -> Result<Vec<(String, (String, String))>, String> {
        let mut found = Vec::new();
        let names: Vec<&String> = names.iter().copied().collect();
        for some in names.chunks(MAX_PAGE_ROWS) {
            let mut query = Query {
                filter: Filter {
                    ids: some.iter().map(|name| name.to_string()).collect(),
                    ..Filter::default()
                },
                sort: None,
                offset: 0,
                limit: MAX_PAGE_ROWS,
                locate: None,
            };
            loop {
                let page = self.page(&query)?;
                query.offset += page.rows.len();
                let last = page.rows.is_empty() || query.offset >= page.total;
                for one in page.rows {
                    if let Some(case) = one.row.basis_ref {
                        found.push((one.row.id, key(&case)));
                    }
                }
                if last {
                    break;
                }
            }
        }
        Ok(found)
    }
}
