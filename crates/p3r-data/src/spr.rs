//! `SprAsset`: the sprite atlas of the game's UI (UV rectangles and corner colours over a texture array).
use crate::ui_error::UiDataError;

#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    pub width: f32,
    pub height: f32,
    /// `U0, V0, U1, V1`.
    pub uv: [f32; 4],
    /// Name of the texture (`T_UI_Camp_00_texture`), `None` for a sprite the file gives no texture.
    pub texture: Option<String>,
    /// The four corner colours as stored (`RGBA`, `RGBA[1]`, `RGBA[2]`, `RGBA[3]`); byte order not established.
    pub corner_rgba: [u32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spr {
    sprites: Vec<Sprite>,
    pub textures: Vec<String>,
}

fn short_name(object_name: &str) -> String {
    // `Texture2D'T_UI_Camp_00_texture'` -> `T_UI_Camp_00_texture`
    object_name.split('\'').nth(1).unwrap_or(object_name).to_string()
}

impl Spr {
    pub fn from_json(bytes: &[u8]) -> Result<Spr, UiDataError> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| UiDataError::Json(e.to_string()))?;
        let p = v["exports"].as_array().and_then(|a| a.iter().find(|e| e["Type"] == "SprAsset")).map(|e| &e["Properties"]).ok_or_else(|| UiDataError::Missing("SprAsset".into()))?;
        let textures: Vec<String> = p["mTexArray"].as_array().ok_or_else(|| UiDataError::Missing("mTexArray".into()))?.iter().map(|t| t["ObjectName"].as_str().map(short_name).ok_or_else(|| UiDataError::Missing("ObjectName in mTexArray".into()))).collect::<Result<_, _>>()?;
        let list = p["SprDatas"].as_array().and_then(|a| a.first()).and_then(|e| e["Value"]["SprDatas"].as_array()).ok_or_else(|| UiDataError::Missing("SprDatas[0].Value.SprDatas".into()))?;
        let mut sprites = Vec::with_capacity(list.len());
        for (i, s) in list.iter().enumerate() {
            let f = |k: &str| s[k].as_f64().map(|n| n as f32).ok_or_else(|| UiDataError::Missing(format!("{k} in sprite {i}")));
            let c = |k: &str| s[k].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| UiDataError::Missing(format!("{k} in sprite {i}")));
            let uv = [f("U0")?, f("V0")?, f("U1")?, f("V1")?];
            if uv.iter().any(|x| !(0.0..=1.0).contains(x)) || uv[0] > uv[2] || uv[1] > uv[3] {
                return Err(UiDataError::Inconsistent(format!("sprite {i}: UV rectangle {uv:?} outside 0..1 or reversed")));
            }
            let texture = s["Texture"]["ObjectName"].as_str().map(short_name);
            if let Some(t) = &texture {
                if !textures.contains(t) {
                    return Err(UiDataError::Inconsistent(format!("sprite {i}: texture {t} is not in mTexArray")));
                }
            }
            sprites.push(Sprite { width: f("Width")?, height: f("Height")?, uv, texture, corner_rgba: [c("RGBA")?, c("RGBA[1]")?, c("RGBA[2]")?, c("RGBA[3]")?] });
        }
        Ok(Spr { sprites, textures })
    }

    pub fn len(&self) -> usize {
        self.sprites.len()
    }
    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }
    pub fn sprite(&self, i: usize) -> Option<&Sprite> {
        self.sprites.get(i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sprite(tex: Option<&str>, uv: [f32; 4]) -> String {
        let t = tex.map(|n| format!(r#""Texture":{{"ObjectName":"Texture2D'{n}'"}},"#)).unwrap_or_default();
        format!(r#"{{"Width":32.0,"Height":40.0,"U0":{},"V0":{},"U1":{},"V1":{},{t}"RGBA":4294967295,"RGBA[1]":4294967295,"RGBA[2]":4278190335,"RGBA[3]":4294967295}}"#, uv[0], uv[1], uv[2], uv[3])
    }
    fn doc(sprites: &[String], textures: usize) -> Vec<u8> {
        let tx: Vec<String> = (0..textures).map(|i| format!(r#"{{"ObjectName":"Texture2D'T_{i}'"}}"#)).collect();
        format!(r#"{{"exports":[{{"Type":"SprAsset","Properties":{{"mTexArray":[{}],"SprDatas":[{{"Key":"0","Value":{{"SprDatas":[{}]}}}}]}}}}]}}"#, tx.join(","), sprites.join(",")).into_bytes()
    }

    #[test]
    fn sprites_expose_size_uv_texture_and_corner_colours() {
        let s = Spr::from_json(&doc(&[sprite(Some("T_0"), [0.0, 0.25, 0.5, 0.75]), sprite(None, [0.0, 0.0, 1.0, 1.0])], 1)).unwrap();
        assert_eq!(s.len(), 2);
        let a = s.sprite(0).unwrap();
        assert_eq!((a.width, a.height, a.uv, a.texture.as_deref(), a.corner_rgba), (32.0, 40.0, [0.0, 0.25, 0.5, 0.75], Some("T_0"), [0xFFFF_FFFF, 0xFFFF_FFFF, 0xFF00_00FF, 0xFFFF_FFFF]));
        assert_eq!(s.sprite(1).unwrap().texture, None);
        assert!(s.sprite(2).is_none());
    }
    #[test]
    fn uv_outside_the_unit_square_or_reversed_is_an_error() {
        assert!(Spr::from_json(&doc(&[sprite(Some("T_0"), [0.0, 0.0, 1.5, 1.0])], 1)).is_err());
        assert!(Spr::from_json(&doc(&[sprite(Some("T_0"), [0.6, 0.0, 0.5, 1.0])], 1)).is_err());
    }
    #[test]
    fn a_texture_outside_the_texture_array_is_an_error() {
        assert!(Spr::from_json(&doc(&[sprite(Some("T_9"), [0.0, 0.0, 1.0, 1.0])], 1)).is_err());
    }
    #[test]
    fn missing_pieces_are_errors() {
        assert!(Spr::from_json(br#"{"exports":[{"Type":"SprAsset","Properties":{"mTexArray":[]}}]}"#).is_err());
        assert!(Spr::from_json(br#"{"exports":[]}"#).is_err());
    }
}
