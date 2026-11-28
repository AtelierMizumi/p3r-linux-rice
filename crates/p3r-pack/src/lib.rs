//! Builds an asset pack (files + provenance manifest) from an extract directory and a recipe.
use p3r_data::{Class, Manifest};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    #[error("missing inputs: {0:?}")]
    MissingInputs(Vec<String>),
    #[error("unsafe path in recipe: {0}")]
    UnsafePath(String),
    #[error("output dir already exists: {0}")]
    OutExists(PathBuf),
    #[error("recipe: {0}")]
    Recipe(String),
    #[error("shader '{0}' rejected: {1}")]
    BadShader(String, String),
    #[error("io: {0}")]
    Io(String),
}

#[derive(serde::Deserialize)]
struct RecipeEntry {
    id: String,
    from: String,
    class: Class,
    source: String,
}
#[derive(serde::Deserialize)]
struct Recipe {
    schema: u32,
    entries: Vec<RecipeEntry>,
}

fn io<E: std::fmt::Display>(e: E) -> BuildError {
    BuildError::Io(e.to_string())
}

fn lexically_safe(from: &str) -> bool {
    !from.is_empty() && !from.starts_with('/') && from.split('/').all(|c| c != ".." && !c.is_empty())
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Builds the pack in a sibling staging dir and renames it into place only on full success.
pub fn build_pack(extract_dir: &Path, recipe: &Path, out_dir: &Path, tool: &str) -> Result<Manifest, BuildError> {
    if out_dir.exists() {
        return Err(BuildError::OutExists(out_dir.to_path_buf()));
    }
    let text = std::fs::read_to_string(recipe).map_err(io)?;
    let r: Recipe = serde_json::from_str(&text).map_err(|e| BuildError::Recipe(e.to_string()))?;
    if r.schema != 1 {
        return Err(BuildError::Recipe(format!("unknown recipe schema {}", r.schema)));
    }
    let root = extract_dir.canonicalize().map_err(io)?;

    let mut missing = Vec::new();
    let mut sources: Vec<(&RecipeEntry, PathBuf)> = Vec::new();
    for e in &r.entries {
        if !lexically_safe(&e.from) {
            return Err(BuildError::UnsafePath(e.from.clone()));
        }
        let joined = root.join(&e.from);
        match joined.canonicalize() {
            Err(_) => missing.push(e.id.clone()),
            Ok(real) if !real.starts_with(&root) => return Err(BuildError::UnsafePath(e.from.clone())),
            Ok(real) => sources.push((e, real)),
        }
    }
    if !missing.is_empty() {
        missing.sort();
        return Err(BuildError::MissingInputs(missing));
    }

    let mut entries = Vec::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (e, real) in &sources {
        let bytes = std::fs::read(real).map_err(io)?;
        entries.push(p3r_data::Entry {
            id: e.id.clone(),
            class: e.class,
            source: e.source.clone(),
            sha256: sha256_hex(&bytes),
            extracted_with: tool.to_string(),
        });
        if e.id.ends_with(".spv") {
            p3r_data::reflect(&bytes).map_err(|er| BuildError::BadShader(e.id.clone(), er.to_string()))?;
        }
        files.push((e.id.clone(), bytes));
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let manifest = Manifest { schema: p3r_data::SCHEMA, entries };
    manifest.validate().map_err(|e| BuildError::Recipe(e.to_string()))?;

    let name = out_dir.file_name().ok_or_else(|| BuildError::Io("out dir has no name".into()))?;
    let staging = out_dir.with_file_name(format!(".{}.staging-{}", name.to_string_lossy(), std::process::id()));
    let mut created = false;
    let result = (|| -> Result<(), BuildError> {
        if let Some(parent) = staging.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        // create_dir fails on an existing dir, so another run's staging area is never reused or removed.
        std::fs::create_dir(&staging).map_err(io)?;
        created = true;
        for (id, bytes) in &files {
            let p = staging.join(id);
            std::fs::create_dir_all(p.parent().unwrap()).map_err(io)?;
            std::fs::write(&p, bytes).map_err(io)?;
            if id.ends_with(".spv") {
                validate_with_spirv_val(&p, id)?;
            }
        }
        let json = serde_json::to_string_pretty(&manifest).map_err(io)?;
        std::fs::write(staging.join("manifest.json"), json).map_err(io)?;
        std::fs::rename(&staging, out_dir).map_err(io)
    })();
    if result.is_err() && created {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result.map(|_| manifest)
}

/// Runs the Khronos validator when it is installed; a missing binary is not an error, a rejection is.
fn validate_with_spirv_val(path: &Path, id: &str) -> Result<(), BuildError> {
    match std::process::Command::new("spirv-val").arg(path).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(BuildError::BadShader(id.to_string(), String::from_utf8_lossy(&o.stderr).trim().to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io(e)),
    }
}
