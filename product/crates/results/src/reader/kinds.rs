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

/// Whether a result of the kind can be below zero, as part of what its sign means.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Negative {
    Possible,
    /// The formula that gives it makes a negative number impossible in every case and
    /// combination. A number a person entered is never so, whatever its text says.
    Never,
}

/// The meaning of a supplied field between the two ends of a member.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationSign {
    /// The j-side acts on the i-side. A node-on-member action at i has the opposite sign.
    JSideAction,
    /// A signed section quantity such as tensile stress uses the same convention at both ends.
    SectionValue,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub dimension: String,
    pub family: String,
}

impl Unit {
    pub(super) fn physical(&self) -> Option<Dimension> {
        Some(match self.dimension.as_str() {
            "length" => Dimension::Length,
            "rotation" => Dimension::Rotation,
            "force" => Dimension::Force,
            "moment" => Dimension::Moment,
            "stress" => Dimension::Stress,
            "linear_stiffness" => Dimension::LinearStiffness,
            "rotational_stiffness" => Dimension::RotationalStiffness,
            _ => return None,
        })
    }

    fn check(&self, symbol: &str) -> bool {
        match self.dimension.as_str() {
            "work" => symbol == "N*m",
            "dimensionless" => [
                "unitless",
                "count",
                "state_code",
                "mode_code",
                "record",
                "boolean",
                "1",
            ]
            .contains(&symbol),
            _ => self
                .physical()
                .is_some_and(|dimension| unit_by_symbol(symbol, dimension).is_ok()),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub kind: String,
    pub label: String,
    pub units: BTreeMap<String, Unit>,
    pub sign: String,
    pub negative: Negative,
    pub axes: String,
    pub place: Place,
    pub section: Section,
    pub combine: Combination,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub station_sign: Option<StationSign>,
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
        if self.negative == Negative::Never && self.combine == Combination::SignedComponent {
            return Err(format!("A signed component can be negative: {}", self.kind));
        }
        self.unit(&self.example.unit)?;
        if self.station_sign.is_some()
            && (self.place != Place::Member
                || self.combine != Combination::SignedComponent
                || !["member", "model"].contains(&self.axes.as_str()))
        {
            return Err(format!("Invalid station convention for {}", self.kind));
        }
        for (symbol, rule) in &self.units {
            if !rule.check(symbol) || rule.family.trim().is_empty() {
                return Err(format!("Invalid result unit {symbol} for {}", self.kind));
            }
            if rule.dimension == "stress" && self.section == Section::NotApplicable {
                return Err(format!("Missing stress section for {}", self.kind));
            }
            match (self.station_sign, rule.physical()) {
                (None, _)
                | (Some(_), Some(Dimension::Force | Dimension::Moment))
                | (Some(StationSign::SectionValue), Some(Dimension::Stress)) => {}
                _ => return Err(format!("Invalid station unit {symbol} for {}", self.kind)),
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct Kinds(BTreeMap<String, Declaration>);

fn read_error(error: std::io::Error) -> String {
    error.to_string()
}

impl Kinds {
    pub fn discover(folder: &Path) -> Result<Self, String> {
        let entries = std::fs::read_dir(folder).map_err(read_error)?;
        Self::from_files(entries.map(|item| item.map(|entry| entry.path())))
    }

    fn from_files(
        entries: impl IntoIterator<Item = std::io::Result<std::path::PathBuf>>,
    ) -> Result<Self, String> {
        let mut files = Vec::new();
        for entry in entries {
            let path = entry.map_err(read_error)?;
            if path.file_name() == Some(std::ffi::OsStr::new(".DS_Store")) {
                continue;
            }
            if !path.symlink_metadata().map_err(read_error)?.is_file()
                || path.extension().and_then(|s| s.to_str()) != Some("json")
            {
                return Err(format!("Unexpected result declaration {}", path.display()));
            }
            files.push(std::fs::read_to_string(path).map_err(read_error)?);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io;
    use std::path::PathBuf;

    #[test]
    fn discovery_reports_read_failures_and_never_silently_drops_a_kind() {
        let root = std::env::temp_dir().join(format!("swbpipe-kinds-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        struct Clean(PathBuf);
        impl Drop for Clean {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
        let _cleanup = Clean(root.clone());
        let path = root.join("value.json");
        assert!(Kinds::discover(&path).is_err());
        let broken = io::Error::other("directory unavailable");
        assert_eq!(
            Kinds::from_files([Err(broken)]).unwrap_err(),
            "directory unavailable"
        );
        assert!(Kinds::from_files([Ok(path.clone())]).is_err());
        fs::write(&path, [255u8]).unwrap();
        assert!(Kinds::discover(&root).is_err());
        let original =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("kinds/global_nodal_displacement_x.json");
        fs::copy(&original, &path).unwrap();
        fs::write(root.join(".DS_Store"), "").unwrap();
        assert_eq!(Kinds::discover(&root).unwrap().declarations().len(), 1);
        fs::write(root.join("stray.txt"), "junk").unwrap();
        assert!(Kinds::discover(&root)
            .unwrap_err()
            .starts_with("Unexpected result declaration "));
        fs::remove_file(root.join("stray.txt")).unwrap();
        fs::create_dir(root.join("folder.json")).unwrap();
        assert!(Kinds::discover(&root)
            .unwrap_err()
            .starts_with("Unexpected result declaration "));
        for (field, text) in [("unit", "bad"), ("family", " ")] {
            let mut data: serde_json::Value =
                serde_json::from_slice(&fs::read(&original).unwrap()).unwrap();
            if field == "unit" {
                data["example"]["unit"] = text.into();
            } else {
                data["units"]["mm"]["family"] = text.into();
            }
            assert!(Kinds::from_resources([data.to_string()]).is_err());
        }
    }
}
