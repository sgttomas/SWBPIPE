//! The codes of a solve's warnings. The message text stays with the solve.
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
    affected_refs: BTreeSet<Box<str>>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Name {
    id: Box<str>,
    load_case: bool,
    combination: bool,
    assigned: bool,
}

type Key = (String, String);

/// The codes of a solve's warnings.
#[derive(Clone, Debug, Default, Eq)]
pub struct Warnings {
    // Why: One name can be shared by many results and many codes. Keep both sets of links separately.
    names: Vec<Name>,
    by_case: Vec<(Key, Vec<usize>)>,
    other_types: BTreeMap<String, BTreeSet<usize>>,
    codes: BTreeMap<String, Vec<usize>>,
    /// Warnings that name none of the cases asked about, nor a result of one.
    pub of_no_case: BTreeSet<String>,
}

impl Warnings {
    fn slot(&self, id: &str) -> Option<usize> {
        self.names.binary_search_by(|name| name.id.as_ref().cmp(id)).ok()
    }

    fn result(&self, kind: &str, id: &str) -> Option<usize> {
        self.by_case
            .binary_search_by(|((ty, name), _)| (ty.as_str(), name.as_str()).cmp(&(kind, id)))
            .ok()
    }

    pub fn of(&self, case: &Basis) -> impl Iterator<Item = &str> + '_ {
        self.for_key(&case.ref_type, &case.ref_id)
    }

    fn for_key(&self, kind: &str, id: &str) -> impl Iterator<Item = &str> + '_ {
        let direct = self.slot(id).filter(|&i| match kind {
            "load_case" => self.names[i].load_case,
            "combination" => self.names[i].combination,
            _ => self.other_types.get(kind).is_some_and(|ids| ids.contains(&i)),
        });
        let links = self
            .result(kind, id)
            .map(|i| self.by_case[i].1.as_slice())
            .unwrap_or_default();
        let codes = (direct.is_some() || !links.is_empty()).then_some(&self.codes);
        codes.into_iter().flatten().filter_map(move |(code, slots)| {
            let named = direct.is_some_and(|i| slots.binary_search(&i).is_ok());
            (named || intersects(slots, links)).then_some(code.as_str())
        })
    }

    fn keys(&self) -> impl Iterator<Item = (&str, &str)> {
        let direct = self.names.iter().flat_map(|name| {
            let id = name.id.as_ref();
            [
                name.load_case.then_some(("load_case", id)),
                name.combination.then_some(("combination", id)),
            ]
            .into_iter()
            .flatten()
        });
        let others = self
            .other_types
            .iter()
            .flat_map(move |(ty, ids)| ids.iter().map(move |&i| (ty.as_str(), self.names[i].id.as_ref())));
        direct.chain(others).chain(
            self.by_case
                .iter()
                .map(|((ty, id), _)| (ty.as_str(), id.as_str())),
        )
    }
}

fn intersects(left: &[usize], right: &[usize]) -> bool {
    let (few, many) = if left.len() < right.len() {
        (left, right)
    } else {
        (right, left)
    };
    few.iter().any(|i| many.binary_search(i).is_ok())
}

// Why: Different references and different diagnostic orders can give the same warnings.
impl PartialEq for Warnings {
    fn eq(&self, other: &Self) -> bool {
        self.of_no_case == other.of_no_case
            && self
                .keys()
                .chain(other.keys())
                .all(|(ty, id)| self.for_key(ty, id).eq(other.for_key(ty, id)))
    }
}

impl Held {
    /// Retain only codes with at least one occurrence unrelated to the supplied cases.
    pub fn warnings_of_no_case(&self, cases: &[Basis]) -> Result<BTreeSet<String>, String> {
        let mut context: Context =
            serde_json::from_str(&self.context()?).map_err(|error| error.to_string())?;
        context.diagnostics.retain(|one| one.severity == "warning");
        let given = context.diagnostics;
        let mut unmatched: BTreeSet<&str> = given
            .iter()
            .flat_map(|one| one.affected_refs.iter().map(Box::as_ref))
            .collect();
        let has_names = !unmatched.is_empty();
        let mut asked = BTreeSet::new();
        for case in cases {
            asked.insert((case.ref_type.as_str(), case.ref_id.as_str()));
            unmatched.remove(case.ref_id.as_str());
        }
        // Why: Once any requested case owns the name, no other links to that name are needed.
        if has_names {
            self.visit_bases(|id, kind, case| {
                if asked.contains(&(kind, case)) {
                    unmatched.remove(id);
                }
            })?;
        }
        Ok(given
            .iter()
            .filter(|one| one.affected_refs.iter().all(|id| unmatched.contains(id.as_ref())))
            .map(|one| one.code.clone())
            .collect())
    }

    fn visit_bases(&self, mut see: impl FnMut(&str, &str, &str)) -> Result<(), String> {
        match &self.table {
            Table::Frame(frame) => frame.visit_bases(see),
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

impl Held {
    /// Read the codes of the warnings the solve gave about these cases and combinations.
    ///
    /// A warning is about a case that it names, or whose result it names. One that names an
    /// id they share is about each of them.
    ///
    /// For load cases and combinations, the index grows only with the messages and rows.
    /// A caller supplying other types must also allow for the matching type strings and
    /// one entry for each distinct directly named (type, id) pair.
    pub fn warnings(&self, cases: &[Basis]) -> Result<Warnings, String> {
        let mut context: Context =
            serde_json::from_str(&self.context()?).map_err(|error| error.to_string())?;
        context.diagnostics.retain(|one| one.severity == "warning");
        let given = context.diagnostics;
        let mut names = Vec::with_capacity(given.iter().map(|d| d.affected_refs.len()).sum());
        for name in given.iter().flat_map(|one| &one.affected_refs) {
            names.push(Name {
                id: name.clone(),
                ..Name::default()
            });
        }
        names.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        names.dedup_by(|a, b| a.id == b.id);
        names.shrink_to_fit();
        let mut warnings = Warnings {
            names,
            ..Warnings::default()
        };
        if !warnings.names.is_empty() {
            warnings.match_cases(self, cases)?;
        }
        for one in given {
            // Why: A code can occur both with and without a case. Classify each occurrence before merging.
            let names = &warnings.names;
            let mut links = one
                .affected_refs
                .iter()
                .filter_map(|name| {
                    let i = names
                        .binary_search_by(|n| n.id.cmp(name))
                        .expect("indexed reference");
                    names[i].assigned.then_some(i)
                })
                .peekable();
            if links.peek().is_some() {
                warnings.codes.entry(one.code).or_default().extend(links);
            } else {
                warnings.of_no_case.insert(one.code);
            }
        }
        if warnings.other_types.is_empty() && !warnings.names.iter().any(|n| n.load_case || n.combination) {
            warnings.names = Vec::new();
        }
        for links in warnings.codes.values_mut() {
            links.sort_unstable();
            links.dedup();
            links.shrink_to_fit();
        }
        Ok(warnings)
    }
}

impl Warnings {
    fn match_cases(&mut self, held: &Held, cases: &[Basis]) -> Result<(), String> {
        let mut results = BTreeMap::<Key, Vec<usize>>::new();
        let mut note = |slot: usize, basis: Option<&Basis>| {
            if let Some(case) = basis {
                let key = (case.ref_type.clone(), case.ref_id.clone());
                results.entry(key).or_default().push(slot);
            }
        };
        match &held.table {
            Table::Frame(frame) => {
                frame.checked_directory()?;
                for i in 0..frame.count {
                    let id = frame.text(i, Field::Id)?;
                    if let Some(slot) = self.slot(id) {
                        // Why: Preserve the reader's refusal of a malformed named frame row.
                        note(slot, held.checked_row(i)?.0.basis_ref.as_ref());
                    }
                }
            }
            Table::Stored(rows) => rows.visit(
                Wanted {
                    id: true,
                    value: false,
                    sources: false,
                },
                &mut |_, row| {
                    if let Some(slot) = self.slot(&row.id) {
                        held.kinds.get(&row.kind)?.unit(&row.unit)?;
                        note(slot, row.basis_ref.as_ref());
                    }
                    Ok(())
                },
            )?,
        }

        // Why: Index only named results. The caller can supply any number of unrelated cases.
        self.by_case = results.into_iter().collect();
        let mut selected = vec![false; self.by_case.len()];
        for case in cases {
            if let Some(at) = self.result(&case.ref_type, &case.ref_id) {
                if !selected[at] {
                    selected[at] = true;
                    let links = &mut self.by_case[at].1;
                    links.sort_unstable();
                    links.dedup();
                    links.shrink_to_fit();
                    for &i in links.iter() {
                        self.names[i].assigned = true;
                    }
                }
            }
            if let Some(i) = self.slot(&case.ref_id) {
                let name = &mut self.names[i];
                name.assigned = true;
                match case.ref_type.as_str() {
                    "load_case" => name.load_case = true,
                    "combination" => name.combination = true,
                    // Why: Preserve exact membership even for additional types a caller supplies.
                    other => {
                        if let Some(ids) = self.other_types.get_mut(other) {
                            ids.insert(i);
                        } else {
                            self.other_types.insert(other.to_owned(), BTreeSet::from([i]));
                        }
                    }
                }
            }
        }
        let mut selected = selected.into_iter();
        self.by_case.retain(|_| selected.next().unwrap());
        self.by_case.shrink_to_fit();
        Ok(())
    }
}
