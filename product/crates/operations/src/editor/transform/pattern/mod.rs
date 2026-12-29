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
            // Why: Preview compares quantities in the new axes before the copy assigns their sources.
            write_fields(&mut r, &changes, row.source.author);
            Ok(r)
        };
        let mut incoming = Vec::new();
        for row in rows.iter().filter(|r| {
            members.contains(&r.id)
                && r.text("node") == Some(&join.source)
                && matches!(
                    r.kind.as_str(),
                    "support" | "point_load" | "occasional_load"
                )
        }) {
            let mut copy = moved(row)?;
            write_fields(
                &mut copy,
                &Values::from([("node".into(), Datum::Text(join.target.clone()))]),
                row.source.author,
            );
            incoming.push(copy);
        }
        // Why: Friction can precede its bearing in storage. Resolve all bearings first.
        let mut redirects = Names::new();
        for copy in incoming
            .iter()
            .filter(|r| r.kind == "support" && r.text("family") != Some("friction"))
        {
            for keep in &there {
                if keep.kind != "support" || !directions::covers(model, keep, copy) {
                    continue;
                }
                let usable = incoming
                    .iter()
                    .filter(|r| r.text("normal_support") == Some(&copy.id))
                    .all(|shoe| {
                        let mut trial = shoe.clone();
                        write_fields(
                            &mut trial,
                            &Values::from([(
                                "normal_support".into(),
                                Datum::Text(keep.id.clone()),
                            )]),
                            shoe.source.author,
                        );
                        directions::bearing(model, &trial, keep)
                    });
                if usable {
                    redirects.insert(copy.id.clone(), keep.id.clone());
                    break;
                }
            }
        }
        for mut copy in incoming {
            let row = model.get(&copy.id).unwrap();
            if row.kind == "support" {
                let replacement = if row.text("family") == Some("friction") {
                    if let Some(id) = row.text("normal_support").and_then(|id| redirects.get(id)) {
                        write_fields(
                            &mut copy,
                            &Values::from([("normal_support".into(), Datum::Text(id.clone()))]),
                            row.source.author,
                        );
                    }
                    there.iter().copied().find(|keep| {
                        keep.kind == "support" && directions::covers(model, keep, &copy)
                    })
                } else {
                    redirects.get(&row.id).and_then(|id| model.get(id))
                };
                if let Some(keep) = replacement {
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
                    if loads.contains(&keep.id) && directions::same_action(keep, &copy) {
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
        plan.normal = redirects;
        Ok(plan)
    }
}
