//! Provenance manifest. Every entry has class `asset` or `measured`; nothing else is allowed.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    Asset,
    Measured,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub class: Class,
    pub source: String,
    pub sha256: String,
    pub extracted_with: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ManifestError {
    #[error("unknown manifest schema {0}")]
    UnknownSchema(u32),
    #[error("entry '{0}' has no class")]
    MissingClass(String),
    #[error("duplicate entry id '{0}'")]
    DuplicateId(String),
    #[error("unsafe entry id '{0}'")]
    UnsafeId(String),
    #[error("malformed manifest: {0}")]
    Malformed(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawEntry {
    id: String,
    class: Option<Class>,
    source: String,
    sha256: String,
    extracted_with: String,
}
#[derive(Deserialize)]
struct RawManifest {
    schema: u32,
    entries: Vec<RawEntry>,
}

/// An id is safe if it is non-empty, relative, and has no `..` or empty component.
pub fn id_is_safe(id: &str) -> bool {
    !id.is_empty()
        && id != "manifest.json"
        && !id.starts_with('/')
        && !id.contains('\\')
        && id.split('/').all(|c| !c.is_empty() && c != ".." && c != ".")
}

impl Manifest {
    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.schema != SCHEMA {
            return Err(ManifestError::UnknownSchema(self.schema));
        }
        let mut seen = HashSet::new();
        for e in &self.entries {
            if !id_is_safe(&e.id) {
                return Err(ManifestError::UnsafeId(e.id.clone()));
            }
            if !seen.insert(e.id.as_str()) {
                return Err(ManifestError::DuplicateId(e.id.clone()));
            }
        }
        Ok(())
    }

    pub fn from_json(s: &str) -> Result<Manifest, ManifestError> {
        let raw: RawManifest =
            serde_json::from_str(s).map_err(|e| ManifestError::Malformed(e.to_string()))?;
        if raw.schema != SCHEMA {
            return Err(ManifestError::UnknownSchema(raw.schema));
        }
        let mut entries = Vec::new();
        for r in raw.entries {
            let class = r.class.ok_or_else(|| ManifestError::MissingClass(r.id.clone()))?;
            entries.push(Entry { id: r.id, class, source: r.source, sha256: r.sha256, extracted_with: r.extracted_with });
        }
        let m = Manifest { schema: raw.schema, entries };
        m.validate()?;
        Ok(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, class: &str) -> String {
        format!(r#"{{"id":"{id}","class":"{class}","source":"s","sha256":"00","extractedWith":"t"}}"#)
    }
    fn mani(schema: u32, entries: &[String]) -> String {
        format!(r#"{{"schema":{schema},"entries":[{}]}}"#, entries.join(","))
    }

    #[test]
    fn rejects_entry_without_class() {
        let e = r#"{"id":"a","source":"s","sha256":"00","extractedWith":"t"}"#.to_string();
        assert_eq!(
            Manifest::from_json(&mani(1, &[e])).unwrap_err(),
            ManifestError::MissingClass("a".into())
        );
    }
    #[test]
    fn rejects_duplicate_ids() {
        let m = mani(1, &[entry("a", "asset"), entry("a", "measured")]);
        assert_eq!(Manifest::from_json(&m).unwrap_err(), ManifestError::DuplicateId("a".into()));
    }
    #[test]
    fn rejects_unsafe_ids() {
        for bad in ["../x", "/abs", "a/../b", ""] {
            let m = mani(1, &[entry(bad, "asset")]);
            assert_eq!(Manifest::from_json(&m).unwrap_err(), ManifestError::UnsafeId(bad.into()), "{bad}");
        }
    }
    #[test]
    fn rejects_dot_component_and_reserved_manifest_id() {
        for bad in ["./a.bin", "a/./b", "manifest.json"] {
            let m = mani(1, &[entry(bad, "asset")]);
            assert_eq!(Manifest::from_json(&m).unwrap_err(), ManifestError::UnsafeId(bad.into()), "{bad}");
        }
    }
    #[test]
    fn rejects_schema_2() {
        assert_eq!(Manifest::from_json(&mani(2, &[])).unwrap_err(), ManifestError::UnknownSchema(2));
    }
    #[test]
    fn accepts_valid_manifest() {
        let m = Manifest::from_json(&mani(1, &[entry("a/b.png", "asset"), entry("m1", "measured")])).unwrap();
        assert_eq!(m.entries.len(), 2);
        assert_eq!(m.entries[1].class, Class::Measured);
    }
}
