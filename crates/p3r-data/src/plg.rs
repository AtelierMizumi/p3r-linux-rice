//! `PlgAsset`: named polygon meshes of the game's UI (vertices, indices, packed vertex colours).
use crate::ui_error::UiDataError;

#[derive(Debug, Clone, PartialEq)]
pub struct Polygon {
    pub name: String,
    pub vertices: Vec<[f32; 3]>,
    /// Triangle list into `vertices`.
    pub indices: Vec<u32>,
    /// One packed colour per vertex, as stored (byte order not established: `ui.packed_colour_order`).
    pub colors_packed: Vec<u32>,
    /// `MinX, MinY, MaxX, MaxY` as stored.
    pub bounds: [f32; 4],
}

/// Polygon slots in file order. Slots named `None` are empty placeholders kept so that indices stay stable.
#[derive(Debug, Clone, PartialEq)]
pub struct Plg {
    polygons: Vec<Polygon>,
}

impl Plg {
    pub fn from_json(bytes: &[u8]) -> Result<Plg, UiDataError> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| UiDataError::Json(e.to_string()))?;
        let list = v["exports"]
            .as_array()
            .and_then(|a| a.iter().find(|e| e["Type"] == "PlgAsset"))
            .and_then(|e| e["Properties"]["PlgData"]["PlgDatas"].as_array())
            .ok_or_else(|| UiDataError::Missing("PlgAsset.PlgData.PlgDatas".into()))?;
        let mut polygons = Vec::with_capacity(list.len());
        for (slot, p) in list.iter().enumerate() {
            let name = p["Name"].as_str().ok_or_else(|| UiDataError::Missing(format!("Name of polygon slot {slot}")))?.to_string();
            let f = |x: &serde_json::Value, k: &str| x[k].as_f64().map(|n| n as f32).ok_or_else(|| UiDataError::Missing(format!("{k} in polygon {name}")));
            let vertices = p["Vertices"].as_array().ok_or_else(|| UiDataError::Missing(format!("Vertices in polygon {name}")))?.iter().map(|x| Ok([f(x, "X")?, f(x, "Y")?, f(x, "Z")?])).collect::<Result<Vec<_>, UiDataError>>()?;
            let indices = p["Indices"].as_array().ok_or_else(|| UiDataError::Missing(format!("Indices in polygon {name}")))?.iter().map(|x| x.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| UiDataError::Inconsistent(format!("index in polygon {name} is not a u32")))).collect::<Result<Vec<_>, _>>()?;
            let colors_packed = p["Colors"].as_array().ok_or_else(|| UiDataError::Missing(format!("Colors in polygon {name}")))?.iter().map(|x| x.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| UiDataError::Inconsistent(format!("colour in polygon {name} is not a u32")))).collect::<Result<Vec<_>, _>>()?;
            if colors_packed.len() != vertices.len() {
                return Err(UiDataError::Inconsistent(format!("polygon {name}: {} colours for {} vertices", colors_packed.len(), vertices.len())));
            }
            if indices.len() % 3 != 0 {
                return Err(UiDataError::Inconsistent(format!("polygon {name}: {} indices do not make whole triangles", indices.len())));
            }
            if let Some(bad) = indices.iter().find(|i| **i as usize >= vertices.len()) {
                return Err(UiDataError::Inconsistent(format!("polygon {name}: index {bad} past {} vertices", vertices.len())));
            }
            let bounds = [f(p, "MinX").unwrap_or(0.0), f(p, "MinY").unwrap_or(0.0), f(p, "MaxX").unwrap_or(0.0), f(p, "MaxY").unwrap_or(0.0)];
            polygons.push(Polygon { name, vertices, indices, colors_packed, bounds });
        }
        if polygons.is_empty() {
            return Err(UiDataError::Missing("polygons".into()));
        }
        Ok(Plg { polygons })
    }

    pub fn polygons(&self) -> &[Polygon] {
        &self.polygons
    }

    /// First polygon with this name; placeholder slots (`None`) are not addressable by name.
    pub fn polygon(&self, name: &str) -> Option<&Polygon> {
        if name == "None" {
            return None;
        }
        self.polygons.iter().find(|p| p.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poly(name: &str, verts: usize, idx: &[u32], colors: usize) -> String {
        let v: Vec<String> = (0..verts).map(|i| format!(r#"{{"X":{i}.0,"Y":0.0,"Z":0.0}}"#)).collect();
        let c: Vec<String> = (0..colors).map(|_| "4294967295".into()).collect();
        format!(r#"{{"Vertices":[{}],"Indices":{:?},"Colors":[{}],"Name":"{name}","MinX":0.0,"MinY":0.0,"MaxX":2.0,"MaxY":1.0}}"#, v.join(","), idx, c.join(","))
    }
    fn doc(polys: &[String]) -> Vec<u8> {
        format!(r#"{{"exports":[{{"Type":"PlgAsset","Properties":{{"PlgData":{{"PlgDatas":[{}]}}}}}}]}}"#, polys.join(",")).into_bytes()
    }

    #[test]
    fn parses_named_polygons_and_keeps_placeholder_slots_in_order() {
        let p = Plg::from_json(&doc(&[poly("Skill", 3, &[0, 1, 2], 3), poly("None", 0, &[], 0), poly("Item", 3, &[0, 1, 2], 3)])).unwrap();
        assert_eq!(p.polygons().len(), 3);
        let s = p.polygon("Skill").unwrap();
        assert_eq!((s.vertices.len(), s.indices.clone(), s.colors_packed[0], s.bounds), (3, vec![0, 1, 2], 0xFFFF_FFFF, [0.0, 0.0, 2.0, 1.0]));
        assert!(p.polygon("None").is_none(), "placeholder slots are not addressable by name");
        assert_eq!(p.polygons()[2].name, "Item");
    }
    #[test]
    fn duplicate_names_resolve_to_the_first() {
        let p = Plg::from_json(&doc(&[poly("Status_1", 3, &[0, 1, 2], 3), poly("Status_1", 4, &[0, 1, 2], 4)])).unwrap();
        assert_eq!(p.polygon("Status_1").unwrap().vertices.len(), 3);
    }
    #[test]
    fn an_index_past_the_vertices_is_an_error() {
        let e = Plg::from_json(&doc(&[poly("Bad", 3, &[0, 1, 3], 3)])).unwrap_err();
        assert!(matches!(e, UiDataError::Inconsistent(m) if m.contains("Bad")));
    }
    #[test]
    fn colours_must_match_vertices_and_indices_make_whole_triangles() {
        assert!(Plg::from_json(&doc(&[poly("A", 3, &[0, 1, 2], 2)])).is_err());
        assert!(Plg::from_json(&doc(&[poly("B", 3, &[0, 1], 3)])).is_err());
    }
    #[test]
    fn a_polygon_without_a_name_or_a_document_without_polygons_is_an_error() {
        assert!(Plg::from_json(br#"{"exports":[{"Type":"PlgAsset","Properties":{"PlgData":{"PlgDatas":[{"Vertices":[],"Indices":[],"Colors":[]}]}}}]}"#).is_err());
        assert!(Plg::from_json(br#"{"exports":[]}"#).is_err());
        assert!(Plg::from_json(b"not json").is_err());
    }
}
