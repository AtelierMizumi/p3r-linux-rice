//! `UimAsset`: animated 2D geometry of the game's UI (rest vertices with UVs and per-frame vertex positions).
use crate::ui_error::UiDataError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UimVertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Uim {
    pub frame_count: u32,
    /// False for `geomFormat` 1 assets (plain shapes such as the Skill crosshair streaks): their vertices carry no
    /// texture coordinates and `u`, `v` are 0.
    pub has_uv: bool,
    /// Rest vertices with texture coordinates.
    pub vertices: Vec<UimVertex>,
    /// Triangle list into `vertices`.
    pub indices: Vec<u32>,
    anim: Vec<[f32; 2]>,
}

impl Uim {
    pub fn from_json(bytes: &[u8]) -> Result<Uim, UiDataError> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| UiDataError::Json(e.to_string()))?;
        let d = v["exports"].as_array().and_then(|a| a.iter().find(|e| e["Type"] == "UimAsset")).map(|e| &e["Properties"]["UimData"]).filter(|d| d.is_object()).ok_or_else(|| UiDataError::Missing("UimAsset.UimData".into()))?;
        let count = |k: &str| d[k].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| UiDataError::Missing(k.into()));
        let (frames, vertex_num) = (count("frameNum")?, count("vertexNum")? as usize);
        if frames == 0 {
            return Err(UiDataError::Inconsistent("frameNum is 0".into()));
        }
        let f = |x: &serde_json::Value, k: &str| x[k].as_f64().map(|n| n as f32).ok_or_else(|| UiDataError::Missing(k.into()));
        let (has_uv, geom) = match (d["p2DGeomVertUV"].as_array(), d["p2DGeomVertex"].as_array()) {
            (Some(g), _) => (true, g),
            (None, Some(g)) => (false, g),
            (None, None) => return Err(UiDataError::Missing("p2DGeomVertUV or p2DGeomVertex".into())),
        };
        let vertices = geom.iter().map(|x| Ok(UimVertex { x: f(x, "x")?, y: f(x, "y")?, u: if has_uv { f(x, "u0")? } else { 0.0 }, v: if has_uv { f(x, "v0")? } else { 0.0 } })).collect::<Result<Vec<_>, UiDataError>>()?;
        if vertices.len() != vertex_num {
            return Err(UiDataError::Inconsistent(format!("vertexNum {vertex_num} but {} vertices", vertices.len())));
        }
        if let Some(b) = vertices.iter().find(|v| !(0.0..=1.0).contains(&v.u) || !(0.0..=1.0).contains(&v.v)) {
            return Err(UiDataError::Inconsistent(format!("texture coordinate ({}, {}) outside 0..1", b.u, b.v)));
        }
        let anim = d["p2DAnimVertex"].as_array().ok_or_else(|| UiDataError::Missing("p2DAnimVertex".into()))?.iter().map(|x| Ok([f(x, "x")?, f(x, "y")?])).collect::<Result<Vec<_>, UiDataError>>()?;
        if anim.len() != vertex_num * frames as usize {
            return Err(UiDataError::Inconsistent(format!("{} animated positions for {vertex_num} vertices x {frames} frames", anim.len())));
        }
        let indices = d["Indices"].as_array().ok_or_else(|| UiDataError::Missing("Indices".into()))?.iter().map(|x| x.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| UiDataError::Inconsistent("index is not a u32".into()))).collect::<Result<Vec<_>, _>>()?;
        if indices.len() % 3 != 0 {
            return Err(UiDataError::Inconsistent(format!("{} indices do not make whole triangles", indices.len())));
        }
        if let Some(bad) = indices.iter().find(|i| **i as usize >= vertices.len()) {
            return Err(UiDataError::Inconsistent(format!("index {bad} past {} vertices", vertices.len())));
        }
        Ok(Uim { frame_count: frames, has_uv, vertices, indices, anim })
    }

    /// Vertex positions of `frame` (0-based). A frame past the end is an error: the caller decides about looping.
    pub fn positions_at(&self, frame: u32) -> Result<Vec<[f32; 2]>, UiDataError> {
        if frame >= self.frame_count {
            return Err(UiDataError::Inconsistent(format!("frame {frame} of {}", self.frame_count)));
        }
        let n = self.vertices.len();
        Ok(self.anim[frame as usize * n..(frame as usize + 1) * n].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(frames: usize, verts: usize, anim: usize, idx: &[u32], uv: f32) -> Vec<u8> {
        let g: Vec<String> = (0..verts).map(|i| format!(r#"{{"x":{i}.0,"y":1.0,"u0":{uv},"v0":0.5}}"#)).collect();
        let a: Vec<String> = (0..anim).map(|i| format!(r#"{{"x":{}.0,"y":0.0}}"#, i)).collect();
        format!(r#"{{"exports":[{{"Type":"UimAsset","Properties":{{"UimData":{{"frameNum":{frames},"vertexNum":{verts},"polygonNum":1,"indexNum":{},"geomFormat":4,"animFormat":1,"p2DGeomVertUV":[{}],"p2DAnimVertex":[{}],"Indices":{:?}}}}}}}]}}"#, idx.len(), g.join(","), a.join(","), idx).into_bytes()
    }

    #[test]
    fn geom_format_1_has_no_uv() {
        let j = br#"{"exports":[{"Type":"UimAsset","Properties":{"UimData":{"frameNum":2,"vertexNum":3,"polygonNum":1,"indexNum":3,"geomFormat":1,"animFormat":1,"p2DGeomVertex":[{"x":1.0,"y":2.0},{"x":3.0,"y":4.0},{"x":5.0,"y":6.0}],"p2DAnimVertex":[{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":0.0,"y":0.0},{"x":1.0,"y":1.0},{"x":1.0,"y":1.0},{"x":1.0,"y":1.0}],"Indices":[0,1,2]}}}]}"#;
        let u = Uim::from_json(j).unwrap();
        assert!(!u.has_uv);
        assert_eq!((u.vertices[1].x, u.vertices[1].y, u.vertices[1].u), (3.0, 4.0, 0.0));
        assert_eq!(u.positions_at(1).unwrap()[2], [1.0, 1.0]);
    }

    #[test]
    fn positions_at_returns_the_vertices_of_that_frame() {
        let u = Uim::from_json(&doc(2, 3, 6, &[0, 1, 2], 0.25)).unwrap();
        assert_eq!((u.frame_count, u.vertices.len(), u.indices.clone()), (2, 3, vec![0, 1, 2]));
        assert_eq!(u.vertices[1], UimVertex { x: 1.0, y: 1.0, u: 0.25, v: 0.5 });
        assert_eq!(u.positions_at(0).unwrap(), vec![[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]);
        assert_eq!(u.positions_at(1).unwrap(), vec![[3.0, 0.0], [4.0, 0.0], [5.0, 0.0]]);
    }
    #[test]
    fn a_frame_past_the_end_is_an_error_not_a_clamp() {
        let u = Uim::from_json(&doc(2, 3, 6, &[0, 1, 2], 0.25)).unwrap();
        assert!(matches!(u.positions_at(2), Err(UiDataError::Inconsistent(_))));
    }
    #[test]
    fn animation_length_must_be_vertices_times_frames() {
        assert!(Uim::from_json(&doc(2, 3, 5, &[0, 1, 2], 0.25)).is_err());
    }
    #[test]
    fn indices_and_uvs_are_checked() {
        assert!(Uim::from_json(&doc(1, 3, 3, &[0, 1, 3], 0.25)).is_err(), "index past the vertices");
        assert!(Uim::from_json(&doc(1, 3, 3, &[0, 1], 0.25)).is_err(), "partial triangle");
        assert!(Uim::from_json(&doc(1, 3, 3, &[0, 1, 2], 1.5)).is_err(), "u outside 0..1");
        assert!(Uim::from_json(&doc(0, 3, 0, &[0, 1, 2], 0.25)).is_err(), "no frames");
    }
}
