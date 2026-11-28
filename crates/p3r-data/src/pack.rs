use crate::manifest::{Entry, Manifest, ManifestError};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PackError {
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error("entry '{0}' not found")]
    NotFound(String),
    #[error("hash mismatch for '{0}'")]
    HashMismatch(String),
    #[error("entry '{0}' escapes the pack root")]
    EscapesRoot(String),
    #[error("io: {0}")]
    Io(String),
}

pub struct Pack {
    pub root: PathBuf,
    pub manifest: Manifest,
}

impl Pack {
    pub fn open(dir: &Path) -> Result<Pack, PackError> {
        let text = std::fs::read_to_string(dir.join("manifest.json")).map_err(|e| PackError::Io(e.to_string()))?;
        let manifest = Manifest::from_json(&text)?;
        let root = dir.canonicalize().map_err(|e| PackError::Io(e.to_string()))?;
        Ok(Pack { root, manifest })
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.manifest.entries.iter().find(|e| e.id == id)
    }

    /// Returns the bytes only if the file stays inside the pack root and matches its recorded sha256.
    pub fn read(&self, id: &str) -> Result<Vec<u8>, PackError> {
        let entry = self.entry(id).ok_or_else(|| PackError::NotFound(id.into()))?;
        let path = self.root.join(&entry.id).canonicalize().map_err(|e| PackError::Io(format!("{id}: {e}")))?;
        if !path.starts_with(&self.root) {
            return Err(PackError::EscapesRoot(id.into()));
        }
        let bytes = std::fs::read(&path).map_err(|e| PackError::Io(format!("{id}: {e}")))?;
        let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if !got.eq_ignore_ascii_case(&entry.sha256) {
            return Err(PackError::HashMismatch(id.into()));
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::fs;

    fn hex(b: &[u8]) -> String {
        Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
    }
    fn make(dir: &std::path::Path, id: &str, bytes: &[u8]) {
        let p = dir.join(id);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, bytes).unwrap();
        let m = format!(
            r#"{{"schema":1,"entries":[{{"id":"{id}","class":"asset","source":"s","sha256":"{}","extractedWith":"t"}}]}}"#,
            hex(bytes)
        );
        fs::write(dir.join("manifest.json"), m).unwrap();
    }

    #[test]
    fn reads_file_with_matching_hash() {
        let d = tempfile::tempdir().unwrap();
        make(d.path(), "a/b.bin", b"hello");
        let p = Pack::open(d.path()).unwrap();
        assert_eq!(p.read("a/b.bin").unwrap(), b"hello");
        assert!(p.entry("a/b.bin").is_some());
    }
    #[test]
    fn hash_mismatch_returns_error_not_bytes() {
        let d = tempfile::tempdir().unwrap();
        make(d.path(), "a.bin", b"hello");
        fs::write(d.path().join("a.bin"), b"tampered").unwrap();
        let p = Pack::open(d.path()).unwrap();
        assert_eq!(p.read("a.bin").unwrap_err(), PackError::HashMismatch("a.bin".into()));
    }
    #[test]
    fn symlink_escaping_root_is_rejected() {
        let d = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        fs::write(out.path().join("secret"), b"x").unwrap();
        make(d.path(), "a.bin", b"x");
        fs::remove_file(d.path().join("a.bin")).unwrap();
        std::os::unix::fs::symlink(out.path().join("secret"), d.path().join("a.bin")).unwrap();
        let p = Pack::open(d.path()).unwrap();
        assert_eq!(p.read("a.bin").unwrap_err(), PackError::EscapesRoot("a.bin".into()));
    }
    #[test]
    fn unknown_id_is_not_found() {
        let d = tempfile::tempdir().unwrap();
        make(d.path(), "a.bin", b"x");
        assert_eq!(Pack::open(d.path()).unwrap().read("zzz").unwrap_err(), PackError::NotFound("zzz".into()));
    }
    #[test]
    fn invalid_manifest_refuses_open() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("manifest.json"), r#"{"schema":9,"entries":[]}"#).unwrap();
        assert!(matches!(Pack::open(d.path()), Err(PackError::Manifest(ManifestError::UnknownSchema(9)))));
    }
}
