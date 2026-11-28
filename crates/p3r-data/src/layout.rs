use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    Vector { slot: u32, name: String },
    Scalar { slot: u32, component: u8, name: String, computed: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniformLayout {
    pub source: String,
    pub vec4_count: u32,
    pub slots: Vec<Slot>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    #[error("io: {0}")]
    Io(String),
    #[error("malformed layout: {0}")]
    Malformed(String),
    #[error("cannot parse slot text '{0}'")]
    UnknownSlotText(String),
}

fn parse_key(k: &str) -> Result<(u32, Option<u8>), LayoutError> {
    let bad = || LayoutError::UnknownSlotText(k.to_string());
    let rest = k.strip_prefix('[').ok_or_else(bad)?;
    let (num, tail) = rest.split_once(']').ok_or_else(bad)?;
    let slot: u32 = num.parse().map_err(|_| bad())?;
    let comp = match tail {
        "" => None,
        ".x" => Some(0),
        ".y" => Some(1),
        ".z" => Some(2),
        ".w" => Some(3),
        _ => return Err(bad()),
    };
    Ok((slot, comp))
}

fn load(p: &Path) -> Result<UniformLayout, LayoutError> {
    let text = std::fs::read_to_string(p).map_err(|e| LayoutError::Io(e.to_string()))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| LayoutError::Malformed(e.to_string()))?;
    let src = v.get("source").ok_or_else(|| LayoutError::Malformed("no source".into()))?;
    let vec4_count = src
        .get("vec4Count")
        .and_then(|n| n.as_u64())
        .ok_or_else(|| LayoutError::Malformed("no source.vec4Count".into()))? as u32;
    let source = src
        .get("material")
        .or_else(|| src.get("mpcAsset"))
        .and_then(|s| s.as_str())
        .ok_or_else(|| LayoutError::Malformed("source has neither material nor mpcAsset".into()))?
        .to_string();
    let mut slots = Vec::new();
    for (key, is_vec) in [("vectors", true), ("scalars", false)] {
        let map = v
            .get(key)
            .and_then(|m| m.as_object())
            .ok_or_else(|| LayoutError::Malformed(format!("missing object '{key}'")))?;
        for (k, val) in map {
            let text = val.as_str().ok_or_else(|| LayoutError::Malformed(format!("{k}: not a string")))?;
            let (slot, comp) = parse_key(k)?;
            if slot >= vec4_count {
                return Err(LayoutError::Malformed(format!("{k}: slot beyond vec4Count {vec4_count}")));
            }
            if is_vec {
                if comp.is_some() {
                    return Err(LayoutError::UnknownSlotText(k.clone()));
                }
                slots.push(Slot::Vector { slot, name: text.to_string() });
            } else {
                let component = comp.ok_or_else(|| LayoutError::UnknownSlotText(k.clone()))?;
                match text.strip_prefix("computed:") {
                    Some(expr) => {
                        let e = expr.trim().to_string();
                        slots.push(Slot::Scalar { slot, component, name: e.clone(), computed: Some(e) });
                    }
                    None => slots.push(Slot::Scalar { slot, component, name: text.to_string(), computed: None }),
                }
            }
        }
    }
    slots.sort_by_key(|s| match s {
        Slot::Vector { slot, .. } => (*slot, 0),
        Slot::Scalar { slot, component, .. } => (*slot, *component),
    });
    Ok(UniformLayout { source, vec4_count, slots })
}

impl UniformLayout {
    pub fn load_material(p: &Path) -> Result<UniformLayout, LayoutError> { load(p) }
    pub fn load_collection(p: &Path) -> Result<UniformLayout, LayoutError> { load(p) }

    /// Name of what lives at `slot` (and `component` for scalar slots).
    pub fn name_at(&self, slot: u32, component: Option<u8>) -> Option<&str> {
        self.slots.iter().find_map(|s| match s {
            Slot::Vector { slot: sl, name } if *sl == slot => Some(name.as_str()),
            Slot::Scalar { slot: sl, component: c, name, .. } if *sl == slot && Some(*c) == component => Some(name.as_str()),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn f(n: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/uniform-layouts").join(n)
    }

    #[test]
    fn camp_material_values() {
        let l = UniformLayout::load_material(&f("MM_CH_Camp_OpMk_Astrea.material.json")).unwrap();
        assert_eq!(l.vec4_count, 13);
        assert_eq!(l.name_at(0, None), Some("SelectionColor"));
        assert_eq!(l.name_at(9, Some(2)), Some("DownwardVectorOffset_SpN * 0.5"));
        assert_eq!(l.name_at(8, Some(1)), Some("isFace"));
    }
    #[test]
    fn outline_near_far_order_trap() {
        let l = UniformLayout::load_material(&f("MB_CH_OlOpCamp_Astrea.material.json")).unwrap();
        assert_eq!(l.vec4_count, 8);
        assert_eq!(l.name_at(7, Some(1)), Some("LineWidthFar"));
        assert_eq!(l.name_at(7, Some(2)), Some("LineWidthNear"));
    }
    #[test]
    fn collection_values() {
        let l = UniformLayout::load_collection(&f("MPC_CampCharaLookAdjust.json")).unwrap();
        assert_eq!(l.vec4_count, 11);
        assert_eq!(l.name_at(0, Some(0)), Some("02_SpherePosX"));
        assert_eq!(l.name_at(3, None), Some("04_RTShadowColor"));
    }
    #[test]
    fn bad_slot_text_is_rejected() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.json");
        std::fs::write(&p, r#"{"source":{"material":"m","vec4Count":1},"vectors":{"[x]":"a"},"scalars":{}}"#).unwrap();
        assert_eq!(UniformLayout::load_material(&p).unwrap_err(), LayoutError::UnknownSlotText("[x]".into()));
    }

    fn tmp(json: &str) -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.json");
        std::fs::write(&p, json).unwrap();
        (d, p)
    }
    #[test]
    fn missing_or_misspelled_maps_are_errors() {
        let (_d, p) = tmp(r#"{"source":{"material":"m","vec4Count":1},"vector":{"[0]":"a"}}"#);
        assert!(matches!(UniformLayout::load_material(&p), Err(LayoutError::Malformed(_))));
    }
    #[test]
    fn missing_source_name_is_an_error() {
        let (_d, p) = tmp(r#"{"source":{"vec4Count":1},"vectors":{"[0]":"a"},"scalars":{}}"#);
        assert!(matches!(UniformLayout::load_material(&p), Err(LayoutError::Malformed(_))));
    }
    #[test]
    fn vector_key_with_component_is_an_error() {
        let (_d, p) = tmp(r#"{"source":{"material":"m","vec4Count":4},"vectors":{"[3].x":"a"},"scalars":{}}"#);
        assert_eq!(UniformLayout::load_material(&p).unwrap_err(), LayoutError::UnknownSlotText("[3].x".into()));
    }
    #[test]
    fn slot_beyond_vec4_count_is_an_error() {
        let (_d, p) = tmp(r#"{"source":{"material":"m","vec4Count":2},"vectors":{"[2]":"a"},"scalars":{}}"#);
        assert!(matches!(UniformLayout::load_material(&p), Err(LayoutError::Malformed(_))));
    }
}
