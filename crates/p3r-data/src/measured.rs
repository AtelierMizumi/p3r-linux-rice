use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    pub id: String,
    pub value: serde_json::Value,
    pub source_frames: String,
    pub method: String,
    pub tool_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MeasuredError {
    #[error("io: {0}")]
    Io(String),
    #[error("malformed measurement file: {0}")]
    Malformed(String),
    #[error("measurement '{0}' lacks sourceFrames, method or toolVersion")]
    Unlabelled(String),
}

pub struct Measured {
    pub items: Vec<Measurement>,
}

impl Measured {
    pub fn load_dir(d: &Path) -> Result<Measured, MeasuredError> {
        let mut files: Vec<_> = std::fs::read_dir(d)
            .map_err(|e| MeasuredError::Io(e.to_string()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        let mut items = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).map_err(|e| MeasuredError::Io(e.to_string()))?;
            let v: Vec<serde_json::Value> = serde_json::from_str(&text)
                .map_err(|e| MeasuredError::Malformed(format!("{}: {e}", f.display())))?;
            for x in v {
                let id = x.get("id").and_then(|s| s.as_str()).ok_or_else(|| MeasuredError::Malformed("entry lacks id".into()))?.to_string();
                let label = |k: &str| x.get(k).and_then(|s| s.as_str()).filter(|s| !s.is_empty()).map(str::to_string);
                let (Some(source_frames), Some(method), Some(tool_version)) =
                    (label("sourceFrames"), label("method"), label("toolVersion"))
                else {
                    return Err(MeasuredError::Unlabelled(id));
                };
                let value = x.get("value").cloned().ok_or_else(|| MeasuredError::Malformed(format!("{id}: no value")))?;
                items.push(Measurement { id, value, source_frames, method, tool_version });
            }
        }
        Ok(Measured { items })
    }
    pub fn get(&self, id: &str) -> Option<&Measurement> {
        self.items.iter().find(|m| m.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(json: &str) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("m.json"), json).unwrap();
        d
    }
    #[test]
    fn unlabelled_measurement_is_rejected() {
        let d = dir_with(r#"[{"id":"splash.frames","value":28,"method":"count"}]"#);
        assert_eq!(Measured::load_dir(d.path()).err(), Some(MeasuredError::Unlabelled("splash.frames".into())));
    }
    #[test]
    fn labelled_measurement_roundtrips() {
        let d = dir_with(
            r#"[{"id":"splash.frames","value":28,"sourceFrames":"f0001-f0028","method":"count","toolVersion":"ffmpeg 7"}]"#,
        );
        let m = Measured::load_dir(d.path()).unwrap();
        let x = m.get("splash.frames").unwrap();
        assert_eq!(x.value, serde_json::json!(28));
        assert_eq!(x.source_frames, "f0001-f0028");
    }
    #[test]
    fn empty_dir_is_ok() {
        assert!(Measured::load_dir(tempfile::tempdir().unwrap().path()).unwrap().items.is_empty());
    }

    #[test]
    fn committed_reference_frames_are_labelled() {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/measured");
        let m = Measured::load_dir(&d).unwrap();
        let found: Vec<_> = ["reference.item_screen.frames", "reference.skill_screen.frames"]
            .iter()
            .filter_map(|id| m.get(id))
            .collect();
        assert!(!found.is_empty(), "neither the Item nor the Skill reference frames are recorded");
        for x in found {
            assert!(!x.source_frames.is_empty() && !x.method.is_empty() && !x.tool_version.is_empty());
        }
    }

    #[test]
    fn reference_frame_values_are_consistent() {
        let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/measured");
        let m = Measured::load_dir(&d).unwrap();
        let item = &m.get("reference.item_screen.frames").expect("item entry").value;
        let n = |k: &str| item[k].as_u64().unwrap_or_else(|| panic!("item value lacks integer '{k}'"));
        let (first, last) = (n("first"), n("last"));
        assert!(first <= last);
        // One named frame: the footage has no pixel-steady range (Makoto animates continuously).
        let r = n("referenceFrame");
        assert!(first <= r && r <= last);
        assert!(n("consumableTabLast") <= last && n("consumableTabFirst") >= first);
        assert!(r >= n("consumableTabFirst") && r <= n("consumableTabLast"));
        assert!(item.get("steadyLast").is_none(), "steady ranges were shown to be wrong");
        let skill = &m.get("reference.skill_screen.frames").expect("skill entry").value;
        assert!(skill["first"].as_u64().unwrap() <= skill["last"].as_u64().unwrap());
    }
}
