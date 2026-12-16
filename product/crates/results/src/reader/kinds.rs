use super::Row;
use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
use open_pipe_stress_units::{unit_by_symbol, Dimension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Node,
    Member,
    Support,
    Case,
    Connector,
    Schedule,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    NotApplicable,
    Nominal,
    Reduced,
    PublishedBasis,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combination {
    SignedComponent,
    Magnitude,
    RecoverAtStation,
    State,
    Separate,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub dimension: String,
    pub family: String,
}

impl Unit {
    fn check(&self, symbol: &str) -> bool {
        let dimension = match self.dimension.as_str() {
            "length" => Dimension::Length,
            "rotation" => Dimension::Rotation,
            "force" => Dimension::Force,
            "moment" => Dimension::Moment,
            "stress" => Dimension::Stress,
            "work" => return symbol == "N*m",
            "linear_stiffness" => Dimension::LinearStiffness,
            "rotational_stiffness" => Dimension::RotationalStiffness,
            "dimensionless" => {
                return [
                    "unitless",
                    "count",
                    "state_code",
                    "mode_code",
                    "record",
                    "boolean",
                    "1",
                ]
                .contains(&symbol);
            }
            _ => return false,
        };
        unit_by_symbol(symbol, dimension).is_ok()
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub kind: String,
    pub label: String,
    pub units: BTreeMap<String, Unit>,
    pub sign: String,
    pub axes: String,
    pub place: Place,
    pub section: Section,
    pub combine: Combination,
    pub example: Row,
}

impl Declaration {
    pub fn unit(&self, symbol: &str) -> Result<&Unit, String> {
        self.units
            .get(symbol)
            .ok_or_else(|| format!("Undeclared unit {symbol} for {}", self.kind))
    }

    fn check(&self) -> Result<(), String> {
        if [&self.kind, &self.label, &self.sign, &self.axes]
            .iter()
            .any(|s| s.trim().is_empty())
            || self.example.kind != self.kind
        {
            return Err(format!("Incomplete result declaration for {}", self.kind));
        }
        self.unit(&self.example.unit)?;
        for (symbol, rule) in &self.units {
            if !rule.check(symbol) || rule.family.trim().is_empty() {
                return Err(format!("Invalid result unit {symbol} for {}", self.kind));
            }
            if rule.dimension == "stress" && self.section == Section::NotApplicable {
                return Err(format!("Missing stress section for {}", self.kind));
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Kinds(BTreeMap<String, Declaration>);

impl Kinds {
    pub fn discover(folder: &Path) -> Result<Self, String> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.file_name() == Some(std::ffi::OsStr::new(".DS_Store")) {
                continue;
            }
            if !path
                .symlink_metadata()
                .map_err(|e| e.to_string())?
                .is_file()
                || path.extension().and_then(|s| s.to_str()) != Some("json")
            {
                return Err(format!("Unexpected result declaration {}", path.display()));
            }
            files.push(std::fs::read_to_string(path).map_err(|e| e.to_string())?);
        }
        Self::from_resources(files)
    }

    pub fn from_resources(files: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut kinds = BTreeMap::new();
        for file in files {
            let spec: Declaration =
                serde_json::from_str(Canonical::parse(&file)?.text()).map_err(|e| e.to_string())?;
            spec.check()?;
            let name = spec.kind.clone();
            if kinds.insert(name.clone(), spec).is_some() {
                return Err(format!("Duplicate result kind {name}"));
            }
        }
        if kinds.is_empty() {
            return Err("No result declarations".into());
        }
        Ok(Self(kinds))
    }

    pub fn declarations(&self) -> impl ExactSizeIterator<Item = &Declaration> {
        self.0.values()
    }

    pub fn get(&self, kind: &str) -> Result<&Declaration, String> {
        self.0
            .get(kind)
            .ok_or_else(|| format!("Undeclared result kind {kind}"))
    }
}
