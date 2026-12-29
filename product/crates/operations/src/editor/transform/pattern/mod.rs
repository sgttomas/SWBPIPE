//! Repeat the original selection against the occupants of each successive shared node.
mod directions;
use super::{
    attachments, targets, terminals, write_fields, Author, Datum, Ids, Model, Motion, Names,
    Record, Run, Values,
};
use crate::editor::Selection;
use std::collections::BTreeMap;

#[derive(Clone, Debug, serde::Serialize)]
pub(super) struct Pattern {
    members: Ids,
    omissions: Omissions,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
struct Omissions {
    excluded: Ids,
    normal: Names,
    withheld: BTreeMap<String, Ids>,
    observations: Vec<Selection>,
}

impl Pattern {
    pub(super) fn capture(
        run: &Run,
        opening: &Model,
        model: &Model,
        author: Author,
        shown: &mut Vec<Selection>,
    ) -> Result<Self, String> {
        let motion = run.check(&run.pipes[0])?;
        let mut members = run.selection(model)?;
        motion.check_join(model)?;
        attachments(model, &mut members);
        terminals::select(model, &mut members, true, &motion, author)?;
        // Why: A previous copy can have populated an original end with new actions and supports.
        members.retain(|id| opening.get(id).is_some());
        let grouped = opening
            .records()
            .records
            .iter()
            .filter(|row| !targets(row, &members).0.is_empty())
            .map(|row| row.id.clone())
            .collect::<Ids>();
        members.extend(grouped);
        let omissions = Omissions::at_join(model, &motion, &members)?;
        shown.extend(omissions.observations.iter().cloned());
        Ok(Self { members, omissions })
    }

    pub(super) fn includes(&self, id: &str) -> bool {
        self.members.contains(id)
    }

    pub(super) fn select(
        &self,
        model: &Model,
        motion: &Motion,
        selected: &mut Ids,
    ) -> Result<(), String> {
        // Why: Removing an earlier edit must not silently change a support or case the preview relied on.
        let current = Omissions::at_join(model, motion, &self.members)?;
        if !crate::editor::history::identical(&current, &self.omissions) {
            return Err("The repeat depends on the supports or loads at the join".into());
        }
        selected.retain(|id| self.includes(id) && !self.omissions.excluded.contains(id));
        Ok(())
    }

    pub(super) fn redirect(&self, row: &Record, changes: &mut Values) {
        if let Some(keep) = row
            .text("normal_support")
            .and_then(|id| self.omissions.normal.get(id))
        {
            changes.insert("normal_support".into(), Datum::Text(keep.clone()));
        }
    }
    pub(super) fn withheld(&self, case: &str) -> Option<&Ids> {
        self.omissions.withheld.get(case)
    }
}

impl Omissions {
    fn show(&mut self, row: &Record, keep: &Record, case: Option<&str>) {
        let describe = |r: &Record| {
            let mut v: Values = r
                .fields
                .iter()
                .filter_map(|(k, f)| Some((k.clone(), f.entered.as_ref()?.value.clone())))
                .collect();
            if let Some(id) = case {
                v.insert("case".into(), Datum::Text(id.into()));
            }
            v
        };
        self.observations.push(Selection::Omitted {
            record: row.id.clone(),
            retained: keep.id.clone(),
            omitted_values: describe(row),
            retained_values: describe(keep),
        });
    }

    fn at_join(model: &Model, motion: &Motion, members: &Ids) -> Result<Self, String> {
        let mut plan = Self::default();
        let Some(join) = motion.join else {
            return Ok(plan);
        };
        let rows = &model.records().records;
        let there: Vec<_> = rows
            .iter()
            .filter(|r| r.text("node") == Some(&join.target))
            .collect();
        let moved = |row: &Record| -> Result<Record, String> {
            let mut r = row.clone();
            let changes = motion.values(model, row)?;
            // Only the entered quantities and references are displayed. The copy writes the actual source.
            write_fields(&mut r, &changes, row.source.author);
            Ok(r)
        };
        for row in rows
            .iter()
            .filter(|r| members.contains(&r.id) && r.text("node") == Some(&join.source))
        {
            if !matches!(
                row.kind.as_str(),
                "support" | "point_load" | "occasional_load"
            ) {
                continue;
            }
            let mut copy = moved(row)?;
            write_fields(
                &mut copy,
                &Values::from([("node".into(), Datum::Text(join.target.clone()))]),
                row.source.author,
            );
            if row.kind == "support" {
                for keep in &there {
                    if keep.kind != "support" || !directions::covers(keep, &copy)? {
                        continue;
                    }
                    plan.normal.insert(row.id.clone(), keep.id.clone());
                    plan.excluded.insert(row.id.clone());
                    plan.show(&copy, keep, None);
                    for dep in rows.iter().filter(|r| {
                        r.text("support") == Some(&row.id)
                            && matches!(
                                r.kind.as_str(),
                                "support_choice" | "imposed_motion" | "hanger_sizing"
                            )
                    }) {
                        plan.excluded.insert(dep.id.clone());
                        plan.show(&moved(dep)?, keep, None);
                    }
                    break;
                }
                continue;
            }
            let mut skipped = false;
            let mut used = false;
            for case in rows.iter().filter(|r| r.kind == "case") {
                let loads = case.list("loads").unwrap_or_default();
                if !loads.contains(&row.id) {
                    continue;
                }
                let mut held = false;
                for keep in &there {
                    if loads.contains(&keep.id) && directions::same_action(keep, &copy)? {
                        plan.withheld
                            .entry(case.id.clone())
                            .or_default()
                            .insert(row.id.clone());
                        plan.show(&copy, keep, Some(&case.id));
                        held = true;
                        break;
                    }
                }
                skipped |= held;
                used |= !held;
            }
            if skipped && !used {
                plan.excluded.insert(row.id.clone());
            }
        }
        Ok(plan)
    }
}
