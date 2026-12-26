//! Validate the editable state before any consumer receives it. Missing
//! engineering data stays missing until someone supplies it.
use super::{DocumentDiagnostic, Validator};
use crate::model::definition::{Domain, Form, Offer, MODEL};
use crate::model::{Attribution, Author, Datum, Draft, Field, Model, Origin, Record};
use open_pipe_stress_units::{unit_by_symbol, Dimension};
use std::collections::{BTreeMap, BTreeSet};

type Findings = Vec<DocumentDiagnostic>;

fn failure(code: &'static str, message: String) -> Findings {
    let mut checker = Validator { found: Vec::new() };
    checker.block(code, "", message, Vec::new());
    checker.found
}

pub(crate) fn malformed(message: String) -> Findings {
    failure("MODEL-TEXT", message)
}

pub(crate) fn invalid_document(text: &str, message: String) -> Findings {
    let mut found = failure("MODEL-SHAPE", message);
    if let Ok(raw) = serde_json::from_str::<serde_json::Value>(text) {
        if raw.get("records").is_none() {
            // Why: An old input can explain a refusal but cannot qualify as a product model.
            found.extend(super::validate_historical_slots(&raw));
        }
    }
    found
}

pub(crate) fn validate_records(data: &Draft) -> Result<(), Findings> {
    outcome(issues(data))
}

fn outcome(found: Findings) -> Result<(), Findings> {
    if found.is_empty() {
        Ok(())
    } else {
        Err(found)
    }
}

fn nonblank(text: &str) -> bool {
    !text.trim().is_empty()
}

/// Whether a text names a file and says nothing of its folder, which can name a person.
pub fn is_file_name(text: &str) -> bool {
    !text.contains(['/', '\\']) && !["", ".", ".."].contains(&text.trim_matches(is_blank))
}

// Why: Languages differ on two characters. The rule here and the pattern in the schema share this list.
pub(crate) const BLANK: [(char, char); 11] = [
    ('\t', '\r'),
    (' ', ' '),
    ('\u{85}', '\u{85}'),
    ('\u{a0}', '\u{a0}'),
    ('\u{1680}', '\u{1680}'),
    ('\u{2000}', '\u{200a}'),
    ('\u{2028}', '\u{2029}'),
    ('\u{202f}', '\u{202f}'),
    ('\u{205f}', '\u{205f}'),
    ('\u{3000}', '\u{3000}'),
    ('\u{feff}', '\u{feff}'),
];

fn is_blank(one: char) -> bool {
    BLANK.iter().any(|(from, to)| (*from..=*to).contains(&one))
}

// Why: The message must say what to correct, and a source has other parts that can be wrong.
fn misnamed(file: &str) -> &'static str {
    match is_file_name(file) {
        true => "",
        false => ". Its file must be a name without a folder",
    }
}

fn source_misnamed(source: &Attribution) -> &'static str {
    match &source.origin {
        Origin::Imported { file, .. } | Origin::Library { file, .. } => misnamed(file),
        _ => "",
    }
}

fn unique(values: &[String]) -> bool {
    let mut used = BTreeSet::<&String>::new();
    values
        .iter()
        .all(|item| nonblank(item) && used.insert(item))
}

fn sourced(source: &Attribution) -> bool {
    let identified = match &source.origin {
        Origin::Entered {} => source.author == Author::Person,
        Origin::EnteredByAssistant {} => source.author == Author::Assistant,
        Origin::Carried { record, field } => nonblank(record) && nonblank(field),
        Origin::Imported { file, record } => {
            source.author == Author::Person && is_file_name(file) && nonblank(record)
        }
        Origin::Proposed { proposal } => nonblank(proposal),
        Origin::Library {
            file,
            version,
            content_sha256,
            record,
        } => {
            is_file_name(file)
                && nonblank(version)
                && nonblank(record)
                && super::is_sha256_hex(content_sha256)
        }
    };
    let decision = match (source.author, source.pending, &source.confirmation) {
        (Author::Person, false, None) | (Author::Assistant, true, None) => true,
        (Author::Assistant, false, Some(confirmation)) => {
            confirmation.by == Author::Person && nonblank(&confirmation.change)
        }
        _ => false,
    };
    identified && decision && source.note.as_deref().is_none_or(nonblank)
}

type Named<'a> = BTreeMap<&'a str, &'a Record>;

impl Domain {
    pub fn accepts_unit(&self, symbol: &str) -> bool {
        self.of.iter().any(|name| {
            Dimension::from_schema_value(name).is_ok_and(|d| unit_by_symbol(symbol, d).is_ok())
        })
    }

    /// Check a literal in an operation example before a document is open.
    /// Opening or changing the document also resolves every reference by kind.
    pub fn accepts_literal(&self, data: &Datum) -> bool {
        self.accepts_with(data, |id| nonblank(id) && id.trim() == id)
    }

    fn accepts(&self, data: &Datum, known: &Named<'_>) -> bool {
        self.accepts_with(data, |id| {
            known.get(id.as_str()).is_some_and(|record| {
                self.of
                    .iter()
                    .any(|kind| kind == "*" || kind == &record.kind)
            })
        })
    }

    fn accepts_with(&self, data: &Datum, reference: impl Fn(&String) -> bool) -> bool {
        match (self.form, data) {
            (Form::Text, Datum::Text(text)) => nonblank(text),
            (Form::FileName, Datum::Text(text)) => is_file_name(text),
            (Form::Unit, Datum::Text(symbol)) => self.accepts_unit(symbol),
            (Form::Digest, Datum::Text(text)) => super::is_sha256_hex(text),
            (Form::RuleStatus, Datum::Text(status)) => {
                super::RULE_PACK_REDISTRIBUTION_STATUSES.contains(&status.as_str())
            }
            (Form::Texts, Datum::List(items)) => unique(items),
            (Form::Flag, Datum::Flag(_)) => true,
            (Form::Quantity, Datum::Quantity(q)) => {
                q.value.is_finite() && self.accepts_unit(&q.unit)
            }
            (Form::Choice, Datum::Text(choice)) => self.of.contains(choice),
            (Form::Set, Datum::List(items)) => {
                unique(items) && items.iter().all(|v| self.of.contains(v))
            }
            (Form::Reference, Datum::Text(id)) => reference(id),
            (Form::References, Datum::List(ids)) => unique(ids) && ids.iter().all(reference),
            _ => false,
        }
    }

    fn offers(&self, data: &Datum, known: &Named<'_>) -> bool {
        if !self.accepts(data, known) {
            return false;
        }
        match (self.offer, data) {
            (Some(Offer::NextNumber | Offer::AuditLength), _) => true,
            (Some(Offer::ProposedCategory), Datum::Text(name)) => {
                ["sustained", "operating", "expansion", "occasional", "test"]
                    .contains(&name.as_str())
            }
            (Some(Offer::ProposedFactor), Datum::Quantity(q)) => q.value.abs() == 1.0,
            (Some(Offer::AsDesigned), Datum::Text(name)) => name == "as_designed",
            (Some(Offer::OccasionalLoads), Datum::List(ids)) => ids.iter().all(|id| {
                let load = known[id.as_str()];
                ["seismic_load", "occasional_load"].contains(&load.kind.as_str())
                    || load.entered("occasional") == Some(&Datum::Flag(true))
            }),
            _ => false,
        }
    }
}

fn issues(data: &Draft) -> Findings {
    let mut check = Validator { found: Vec::new() };
    if data.schema_version != MODEL.version {
        check.block(
            "MODEL-VERSION",
            "schema_version",
            format!("Expected model version {}", MODEL.version),
            Vec::new(),
        );
    }
    let mut known = Named::new();
    let mut ids = BTreeSet::new();
    let records = std::iter::once(&data.project).chain(&data.records);
    for record in records.clone() {
        known.insert(record.id.as_str(), record);
        for id in std::iter::once(&record.id).chain(record.kept.iter().map(|a| &a.id)) {
            if !nonblank(id) || id.trim() != id || !ids.insert(id) {
                check.problem(
                    record,
                    "id",
                    "MODEL-IDENTITY",
                    format!("Blank, padded or repeated identity {id}"),
                );
            }
        }
    }
    let mut lines = BTreeMap::new();
    for line in records.clone().filter(|row| row.kind == "line") {
        for id in line.list("elements").unwrap_or_default() {
            if let Some(other) = lines.insert(id.as_str(), line.id.as_str()) {
                check.problem(
                    line,
                    "elements",
                    "MODEL-LINE",
                    format!("{id} already belongs to {other}"),
                );
            }
        }
    }
    let mut assignments = BTreeSet::new();
    let mut factors = BTreeMap::<&str, &Record>::new();
    for record in records {
        if std::ptr::eq(record, &data.project) != (record.kind == "project") {
            check.problem(
                record,
                "kind",
                "MODEL-PROJECT",
                "A single project record is required".into(),
            );
        }
        check.record(record, &known);
        if record.kind == "intensification" {
            if let (Some(member), Some(place)) = (record.text("element"), record.text("place")) {
                if place == "whole_bend" && known.get(member).is_some_and(|r| r.kind != "bend") {
                    check.problem(
                        record,
                        "element",
                        "MODEL-INTENSIFICATION",
                        format!("A whole-bend pair requires a bend, found {member}"),
                    );
                }
                if let Some(other) = factors.insert(member, record) {
                    if place == "whole_bend" || other.text("place") == Some("whole_bend") {
                        check.problem(record, "place", "MODEL-INTENSIFICATION",
                            format!("A whole-bend pair cannot overlap another pair on {member} (see {})", other.id));
                    }
                }
            }
            if record.text("place") == Some("whole_bend") && record.entered("distance").is_some() {
                check.problem(
                    record,
                    "distance",
                    "MODEL-INTENSIFICATION",
                    "A whole-bend pair covers both ends and the entire arc, without a distance"
                        .into(),
                );
            }
        }
        if let Some(line) = record.text("line") {
            let disagrees = match lines.get(record.id.as_str()) {
                Some(owner) => *owner != line,
                None => known
                    .get(line)
                    .is_some_and(|row| row.list("elements").is_some()),
            };
            if disagrees {
                check.problem(
                    record,
                    "line",
                    "MODEL-LINE",
                    format!("Conflicts with the membership of {line}"),
                );
            }
        }
        let pair = match record.kind.as_str() {
            "material_point" => Some(("basis", "material")),
            "operating_values" => Some(("condition", "element")),
            "test_values" => Some(("case", "element")),
            "support_choice" => Some(("case", "support")),
            _ => None,
        };
        if let Some((a, b)) = pair {
            if let (Some(left), Some(right)) = (record.text(a), record.text(b)) {
                if !assignments.insert((&record.kind, left, right)) {
                    check.problem(
                        record,
                        b,
                        "MODEL-ASSIGNMENT",
                        format!("Repeated assignment for {left} and {right}"),
                    );
                }
            }
        }
    }
    check.found
}

impl Validator {
    fn problem(&mut self, record: &Record, field: &str, code: &'static str, reason: String) {
        let path = format!("{}[{}].{field}", record.kind, record.id);
        self.block(
            code,
            &path,
            format!("{path} {reason}"),
            vec![record.id.clone()],
        );
    }

    fn record(&mut self, record: &Record, known: &Named<'_>) {
        let Some(kind) = MODEL.records.get(&record.kind) else {
            self.problem(record, "kind", "MODEL-KIND", "Unrecognized record".into());
            return;
        };
        if !sourced(&record.source) {
            self.problem(
                record,
                "source",
                "MODEL-SOURCE",
                format!("Invalid record attribution{}", source_misnamed(&record.source)),
            );
        }
        for a in &record.kept {
            if !kind.kept
                || !is_file_name(&a.file)
                || !nonblank(&a.source_record)
                || !nonblank(&a.key)
                || a.bytes.is_empty()
            {
                self.problem(
                    record,
                    "kept",
                    "MODEL-KEPT",
                    format!("Invalid original attribute {}{}", a.id, misnamed(&a.file)),
                );
            }
        }
        for (key, field) in &record.fields {
            let Some(name) = kind.fields.get(key) else {
                self.problem(record, key, "MODEL-FIELD", "Undeclared field".into());
                continue;
            };
            self.field(record, key, field, &MODEL.types[name], known);
        }
        self.weight_basis(record);
        match record.kind.as_str() {
            "expansion_joint" => {
                if record.text("hardware") == Some("untied")
                    && record.list("rods").is_some_and(|ids| !ids.is_empty())
                {
                    self.problem(
                        record,
                        "rods",
                        "MODEL-RODS",
                        "An untied joint cannot specify tie rods".into(),
                    );
                }
            }
            "olet" => {
                if record.entered("open_connection") == Some(&Datum::Flag(false))
                    && record.list("ends").unwrap_or_default().iter().any(|id| {
                        known.get(id.as_str()).and_then(|end| end.text("kind"))
                            == Some("branch_open")
                    })
                {
                    self.problem(
                        record,
                        "open_connection",
                        "MODEL-CONNECTION",
                        "A branch end is marked open".into(),
                    );
                }
            }
            "point_load" | "occasional_load" => {
                if record.entered("node").is_some()
                    && (record.entered("element").is_some() || record.entered("distance").is_some())
                {
                    self.problem(record, "node", "MODEL-LOAD-LOCATION",
                        "A point action has one location, either a node or a station along an element".into());
                }
            }
            "support" => self.hanger(record),
            "case" => {
                self.snubbers(record);
                if record.entered("modulus_basis").is_some()
                    && record.entered("modulus_basis_temperature").is_some()
                {
                    self.problem(
                        record,
                        "modulus_basis_temperature",
                        "MODEL-MODULUS",
                        "Choose a named basis or an interpolation temperature".into(),
                    );
                }
            }
            "wind_load" => {
                if record.entered("profile").is_some()
                    && record.entered("uniform_pressure").is_some()
                {
                    self.problem(
                        record,
                        "uniform_pressure",
                        "MODEL-WIND",
                        "Choose a wind profile or a uniform pressure".into(),
                    );
                }
            }
            "test_values" => self.reuse(record, known),
            _ => {}
        }
    }

    fn weight_basis(&mut self, record: &Record) {
        let field = match record.text("bare_basis") {
            Some("imported") => "imported_weight",
            Some("from_section") => "section_weight",
            Some("entered") => "entered_weight",
            _ => return,
        };
        let other = match record.text("conversion_basis") {
            Some("mass_per_length") => Dimension::ForcePerLength,
            Some("force_per_length") => Dimension::MassPerLength,
            _ => return,
        };
        if let Some(q) = record.quantity(field) {
            if unit_by_symbol(&q.unit, other).is_ok() {
                self.problem(
                    record,
                    "conversion_basis",
                    "MODEL-WEIGHT",
                    format!("Conflicts with {field} in {}", q.unit),
                );
            }
        }
    }

    fn field(
        &mut self,
        record: &Record,
        key: &str,
        field: &Field,
        domain: &Domain,
        known: &Named<'_>,
    ) {
        if let Some(entry) = &field.entered {
            if !domain.accepts(&entry.value, known) {
                let reason = match (record.kind.as_str(), key, &entry.value) {
                    ("case", "loads", Datum::List(ids)) if unique(ids) => {
                        "contains an unknown load ID. When creating a case, set loads to [] \
                         and attach new loads afterwards. When checking a model document, \
                         use IDs of loads in that document."
                            .into()
                    }
                    _ => format!("Expected {:?} {:?}", domain.form, domain.of),
                };
                self.problem(record, key, "MODEL-VALUE", reason);
            }
            if !sourced(&entry.source) {
                self.problem(
                    record,
                    key,
                    "MODEL-SOURCE",
                    format!(
                        "Invalid entered-value attribution{}",
                        source_misnamed(&entry.source)
                    ),
                );
            }
        } else if field.offered.is_none() {
            self.problem(
                record,
                key,
                "MODEL-EMPTY",
                "Omit an unanswered field".into(),
            );
        }
        if let Some(offer) = &field.offered {
            if !domain.offers(offer, known) {
                self.problem(record, key, "MODEL-OFFER", "Invalid offered value".into());
            }
        }
    }

    fn hanger(&mut self, record: &Record) {
        // Why: Only recognised choices can contradict one another.
        let choice = |key: &str| {
            record
                .text(key)
                .filter(|value| MODEL.types[key].of.iter().any(|item| item == *value))
        };
        let Some(family) = choice("family") else {
            return;
        };
        let variable = |token: &str| ["spring_hanger", "variable_spring_hanger"].contains(&token);
        if let Some(kind) = choice("hanger_type") {
            if family != kind && !(variable(kind) && variable(family)) {
                self.problem(
                    record,
                    "hanger_type",
                    "MODEL-HANGER",
                    format!("Conflicts with family {family}"),
                );
            }
        }
        for key in record.fields.keys() {
            let compatible = match key.as_str() {
                "node" | "family" | "name" | "number" | "notes" | "tags" | "source_name"
                | "source_symbol" | "source_frame" | "source_reference" | "hanger_type" => continue,
                "restraints" if record.list(key).is_some_and(<[String]>::is_empty) => continue,
                _ if family == "undefined" => {
                    self.problem(
                        record,
                        key,
                        "MODEL-UNDEFINED",
                        "An undefined support cannot supply a restraint property".into(),
                    );
                    continue;
                }
                "installed_load" | "cold_load" | "hot_load" => variable(family),
                "constant_load" => family == "constant_effort_support",
                "snubber_response" | "snubber_stiffness" => family == "snubber",
                _ => true,
            };
            if !compatible {
                self.problem(
                    record,
                    key,
                    "MODEL-SUPPORT",
                    format!("Conflicts with family {family}"),
                );
            }
        }
    }

    fn snubbers(&mut self, record: &Record) {
        if let Some(field) = record.fields.get("resisted_loads") {
            let loads = record.list("loads").unwrap_or_default();
            for data in [record.entered("resisted_loads"), field.offered.as_ref()] {
                if let Some(Datum::List(resisted)) = data {
                    if !resisted.iter().all(|id| loads.contains(id)) {
                        self.problem(
                            record,
                            "resisted_loads",
                            "MODEL-SNUBBER",
                            "Every resisted load must belong to this case".into(),
                        );
                    }
                }
            }
        }
    }

    fn reuse(&mut self, record: &Record, known: &Named<'_>) {
        for (member, link) in [
            ("temperature", "reuse_temperature"),
            ("pressure", "reuse_pressure"),
            ("contents_density", "reuse_contents"),
        ] {
            if let Some(source) = record.text(link) {
                if record.entered(member).is_some()
                    || (link == "reuse_contents" && record.entered("contents_name").is_some())
                    || known
                        .get(source)
                        .is_some_and(|run| run.text("element") != record.text("element"))
                {
                    self.problem(
                        record,
                        link,
                        "MODEL-REUSE",
                        format!("Choose {member} here or reuse it from this run"),
                    );
                }
            }
        }
    }
}

pub(crate) fn preserved(previous: &Model, next: &Model) -> Result<(), Findings> {
    let mut check = Validator { found: Vec::new() };
    if previous.records().project.id != next.records().project.id {
        check.problem(
            &next.records().project,
            "id",
            "MODEL-IDENTITY",
            "Project identity changed".into(),
        );
    }
    for record in &next.records().records {
        let original = previous
            .get(&record.id)
            .map(|old| old.kept.as_slice())
            .unwrap_or_default();
        if record.kept != original {
            check.problem(
                record,
                "kept",
                "MODEL-KEPT",
                "Original attributes are read-only".into(),
            );
        }
    }
    outcome(check.found)
}
