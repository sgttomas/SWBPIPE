//! The warnings a solve gave, by code. Their text can run to megabytes and is never copied.
use super::{frame::Field, Basis, Held, Table, Wanted};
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
        self.classify(cases, true)
    }

    /// Only retain whether a name belongs to any of the supplied cases. A shared
    /// row ID need not expand into a list of every case for each warning.
    pub fn warnings_of_no_case(&self, cases: &[Basis]) -> Result<BTreeSet<String>, String> {
        Ok(self.classify(cases, false)?.of_no_case)
    }

    fn classify(&self, cases: &[Basis], include_cases: bool) -> Result<Warnings, String> {
        let mut context: Context =
            serde_json::from_str(&self.context()?).map_err(|error| error.to_string())?;
        context.diagnostics.retain(|one| one.severity == "warning");
        let given = context.diagnostics;
        let mut about: BTreeMap<&str, BTreeSet<usize>> = given
            .iter()
            .flat_map(|one| one.affected_refs.iter())
            .map(|name| (name.as_str(), BTreeSet::new()))
            .collect();
        let mut asked = BTreeMap::new();
        for (index, case) in cases.iter().enumerate() {
            asked.insert((case.ref_type.as_str(), case.ref_id.as_str()), index);
            if let Some(owners) = about.get_mut(case.ref_id.as_str()) {
                owners.insert(index);
            }
        }
        // Why: The same id can name both a case and results from other cases.
        if !about.is_empty() {
            self.visit_bases(|id, kind, case| {
                let Some(owners) = about.get_mut(id) else {
                    return;
                };
                if !include_cases && !owners.is_empty() {
                    return;
                }
                if let Some(index) = asked.get(&(kind, case)) {
                    owners.insert(*index);
                }
            })?;
        }
        let mut warnings = Warnings::default();
        for one in &given {
            let mut assigned = false;
            for name in &one.affected_refs {
                for &index in &about[name.as_str()] {
                    assigned = true;
                    if include_cases {
                        warnings
                            .by_case
                            .entry(key(&cases[index]))
                            .or_default()
                            .insert(one.code.clone());
                    }
                }
            }
            if !assigned {
                warnings.of_no_case.insert(one.code.clone());
            }
        }
        Ok(warnings)
    }

    fn visit_bases(&self, mut see: impl FnMut(&str, &str, &str)) -> Result<(), String> {
        match &self.table {
            Table::Frame(frame) => {
                for i in 0..frame.count {
                    if let Some(kind) = frame.optional_text(i, Field::BasisType)? {
                        see(frame.text(i, Field::Id)?, kind, frame.text(i, Field::Set)?);
                    }
                }
                Ok(())
            }
            Table::Stored(rows) => rows.visit(
                Wanted {
                    id: true,
                    value: false,
                    sources: false,
                },
                &mut |_, row| {
                    if let Some(basis) = &row.basis_ref {
                        see(&row.id, &basis.ref_type, &basis.ref_id);
                    }
                    Ok(())
                },
            ),
        }
    }
}
