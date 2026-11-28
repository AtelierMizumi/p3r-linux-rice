use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MaterialError {
    #[error("json: {0}")]
    Json(String),
    #[error("missing field '{0}'")]
    Missing(&'static str),
    #[error("parameter '{0}' is not a number")]
    NotNumber(String),
    #[error("material instance json has no MaterialInstanceConstant export")]
    NoExport,
}

/// One material instance: parent, resolved scalar/colour parameters and texture parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialInstance {
    pub name: String,
    pub parent: String,
    pub scalars: BTreeMap<String, f32>,
    pub colors: BTreeMap<String, [f32; 4]>,
    /// parameter name -> texture object name (e.g. "ColorTex" -> "T_PC0051_C002_00_Col")
    pub textures: BTreeMap<String, String>,
    /// BasePropertyOverrides.ShadingModel, when present.
    pub shading_model: Option<String>,
}

impl MaterialInstance {
    /// `shadermap` is the per-material `shadermap.json` (resolved scalars/colours, parent);
    /// `instance` is the `MI_*.json` export (texture parameter values, shading model).
    pub fn from_json(shadermap: &[u8], instance: &[u8]) -> Result<Self, MaterialError> {
        use serde_json::Value;
        let sm: Value = serde_json::from_slice(shadermap).map_err(|e| MaterialError::Json(e.to_string()))?;
        let inst: Value = serde_json::from_slice(instance).map_err(|e| MaterialError::Json(e.to_string()))?;
        let name = sm.get("name").and_then(Value::as_str).ok_or(MaterialError::Missing("name"))?.to_string();
        let parent_path = sm.get("parentMaterialPath").and_then(Value::as_str).ok_or(MaterialError::Missing("parentMaterialPath"))?;
        let parent = parent_path.rsplit('/').next().unwrap_or(parent_path).split('.').next().unwrap_or("").to_string();
        let params = sm.get("parameters").ok_or(MaterialError::Missing("parameters"))?;
        let mut scalars = BTreeMap::new();
        for (k, v) in params.get("scalars").and_then(Value::as_object).ok_or(MaterialError::Missing("parameters.scalars"))? {
            scalars.insert(k.clone(), v.as_f64().ok_or_else(|| MaterialError::NotNumber(k.clone()))? as f32);
        }
        let mut colors = BTreeMap::new();
        for (k, v) in params.get("colors").and_then(Value::as_object).ok_or(MaterialError::Missing("parameters.colors"))? {
            let mut c = [0f32; 4];
            for (i, ch) in ["R", "G", "B", "A"].iter().enumerate() {
                c[i] = v.get(*ch).and_then(Value::as_f64).ok_or_else(|| MaterialError::NotNumber(format!("{k}.{ch}")))? as f32;
            }
            colors.insert(k.clone(), c);
        }
        let export = inst
            .get("exports")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|e| e.get("Type").and_then(Value::as_str) == Some("MaterialInstanceConstant")))
            .ok_or(MaterialError::NoExport)?;
        let props = export.get("Properties").ok_or(MaterialError::Missing("Properties"))?;
        let mut textures = BTreeMap::new();
        if let Some(list) = props.get("TextureParameterValues").and_then(Value::as_array) {
            for t in list {
                let pname = t.pointer("/ParameterInfo/Name").and_then(Value::as_str).ok_or(MaterialError::Missing("ParameterInfo.Name"))?;
                let obj = t.pointer("/ParameterValue/ObjectName").and_then(Value::as_str).ok_or(MaterialError::Missing("ParameterValue.ObjectName"))?;
                // "Texture2D'T_Name'" -> "T_Name"
                let tex = obj.split('\'').nth(1).ok_or(MaterialError::Missing("ObjectName quotes"))?;
                textures.insert(pname.to_string(), tex.to_string());
            }
        }
        let shading_model = props.pointer("/BasePropertyOverrides/ShadingModel").and_then(Value::as_str).map(str::to_string);
        Ok(MaterialInstance { name, parent, scalars, colors, textures, shading_model })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHADERMAP: &str = r#"{"name":"MI_X","parentMaterialPath":"/Game/Common/MB_CH_CaBaOp.MB_CH_CaBaOp",
      "parameters":{"scalars":{"ToonThreshold_TS":-0.2,"Toon2Softness_TS":0.1},
      "colors":{"ShadowColor":{"R":0.5,"G":0.25,"B":1.0,"A":0.0,"Hex":"9BF6FF"}}}}"#;
    const INSTANCE: &str = r#"{"exports":[{"Type":"MaterialInstanceConstant","Name":"MI_X","Properties":{
      "TextureParameterValues":[{"ParameterInfo":{"Name":"ColorTex"},"ParameterValue":{"ObjectName":"Texture2D'T_Col'"}}],
      "BasePropertyOverrides":{"ShadingModel":"MSM_Unlit"}}}]}"#;

    #[test]
    fn parses_scalars_colors_textures() {
        let m = MaterialInstance::from_json(SHADERMAP.as_bytes(), INSTANCE.as_bytes()).unwrap();
        assert_eq!(m.name, "MI_X");
        assert_eq!(m.parent, "MB_CH_CaBaOp");
        assert_eq!(m.scalars["ToonThreshold_TS"], -0.2);
        assert_eq!(m.colors["ShadowColor"], [0.5, 0.25, 1.0, 0.0]);
        assert_eq!(m.textures["ColorTex"], "T_Col");
        assert_eq!(m.shading_model.as_deref(), Some("MSM_Unlit"));
    }

    #[test]
    fn rejects_missing_parent() {
        let s = SHADERMAP.replace("parentMaterialPath", "other");
        assert_eq!(MaterialInstance::from_json(s.as_bytes(), INSTANCE.as_bytes()), Err(MaterialError::Missing("parentMaterialPath")));
    }

    #[test]
    fn rejects_non_numeric_scalar() {
        let s = SHADERMAP.replace("-0.2", "\"x\"");
        assert!(matches!(MaterialInstance::from_json(s.as_bytes(), INSTANCE.as_bytes()), Err(MaterialError::NotNumber(n)) if n == "ToonThreshold_TS"));
    }

    #[test]
    fn rejects_instance_without_export() {
        assert_eq!(MaterialInstance::from_json(SHADERMAP.as_bytes(), br#"{"exports":[]}"#), Err(MaterialError::NoExport));
    }
}

#[cfg(test)]
mod real_assets {
    use super::*;
    use crate::{testutil::real_pack, Texture};

    const BASE: &str = "Xrd777/Characters/Player/PC0051/Models/";

    #[test]
    fn real_makoto_body_material_and_texture() {
        let Some(pack) = real_pack() else { return };
        let n = "MI_PC0051_C002_00_CaBaOp";
        let m = MaterialInstance::from_json(&pack.read(&format!("{BASE}{n}/shadermap.json")).unwrap(), &pack.read(&format!("{BASE}{n}.json")).unwrap()).unwrap();
        assert_eq!(m.parent, "MB_CH_CaBaOp");
        assert_eq!(m.scalars["ToonThreshold_TS"], -0.2);
        assert_eq!(m.shading_model.as_deref(), Some("MSM_Unlit"));
        let tex = &m.textures["ColorTex"];
        assert_eq!(tex, "T_PC0051_C002_00_Col");
        let t = Texture::from_png_and_meta(&pack.read(&format!("{BASE}{tex}.png")).unwrap(), &pack.read(&format!("{BASE}{tex}.tex.json")).unwrap()).unwrap();
        assert_eq!((t.width, t.height, t.srgb), (1024, 1024, true));
    }

    #[test]
    fn every_packed_makoto_material_parses() {
        let Some(pack) = real_pack() else { return };
        let mut n = 0;
        for e in pack.manifest.entries.iter().filter(|e| e.id.starts_with(BASE) && e.id.ends_with("/shadermap.json")) {
            let name = e.id[BASE.len()..].trim_end_matches("/shadermap.json");
            MaterialInstance::from_json(&pack.read(&e.id).unwrap(), &pack.read(&format!("{BASE}{name}.json")).unwrap()).unwrap_or_else(|er| panic!("{name}: {er}"));
            n += 1;
        }
        assert_eq!(n, 13);
    }
}
