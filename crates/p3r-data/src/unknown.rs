use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unknown {
    pub id: String,
    pub question: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UnknownError {
    #[error("io: {0}")]
    Io(String),
    #[error("malformed unknown registry: {0}")]
    Malformed(String),
    #[error("value '{id}' is still unknown: {question}")]
    StillUnknown { id: String, question: String },
}

pub struct Unknowns {
    pub items: Vec<Unknown>,
}

impl Unknowns {
    pub fn load(p: &Path) -> Result<Unknowns, UnknownError> {
        let text = std::fs::read_to_string(p).map_err(|e| UnknownError::Io(e.to_string()))?;
        let v: Vec<serde_json::Value> =
            serde_json::from_str(&text).map_err(|e| UnknownError::Malformed(e.to_string()))?;
        let mut items = Vec::new();
        for x in v {
            let field = |k: &str| {
                x.get(k)
                    .and_then(|s| s.as_str())
                    .map(str::to_string)
                    .ok_or_else(|| UnknownError::Malformed(format!("entry lacks '{k}'")))
            };
            items.push(Unknown { id: field("id")?, question: field("question")? });
        }
        Ok(Unknowns { items })
    }
    pub fn require_known(&self, id: &str) -> Result<(), UnknownError> {
        match self.items.iter().find(|u| u.id == id) {
            Some(u) => Err(UnknownError::StillUnknown { id: u.id.clone(), question: u.question.clone() }),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reg(json: &str) -> Unknowns {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("u.json");
        std::fs::write(&p, json).unwrap();
        Unknowns::load(&p).unwrap()
    }
    #[test]
    fn listed_unknown_errors_with_question() {
        let u = reg(r#"[{"id":"a.b","question":"which tree?"}]"#);
        assert_eq!(
            u.require_known("a.b").unwrap_err(),
            UnknownError::StillUnknown { id: "a.b".into(), question: "which tree?".into() }
        );
    }
    #[test]
    fn unlisted_id_is_ok() {
        assert!(reg("[]").require_known("x").is_ok());
    }
    #[test]
    fn committed_registry_has_the_eight_spec_items() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/unknown.json");
        let u = Unknowns::load(&p).unwrap();
        for id in [
            "camp.makoto.material_tree",
            "camp.mat.slot11y_12x_opcodes",
            "outline.near_far",
            "outline.collection_b1adecac",
            "view_primitive.layout",
            "preshader.other_materials",
            "deployed.item_equip_config_stats_capture",
            "cpp.timings_camera",
        ] {
            assert!(u.require_known(id).is_err(), "{id} should be registered as unknown");
        }
    }

    #[test]
    fn m1b_unknowns_are_registered() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/unknown.json");
        let u = Unknowns::load(&p).unwrap();
        for id in ["camera.projection", "camera.item_clip_time", "silhouette.footage_segmentation"] {
            assert!(u.require_known(id).is_err(), "{id} should be registered as unknown");
        }
    }
}
