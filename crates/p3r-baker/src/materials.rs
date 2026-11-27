use crate::p3rbin::{MaterialData, MaterialKind};
use serde::Deserialize;
use std::path::Path;
use thiserror::Error;

const CM_PER_METER: f32 = 100.0;

#[derive(Debug, Error)]
pub enum MaterialParseError {
    #[error("I/O error reading material JSON: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Deserialize)]
struct UePackageJson {
    #[serde(default)]
    exports: Vec<UeExport>,
}

#[derive(Debug, Deserialize)]
struct UeExport {
    #[serde(rename = "Properties", default)]
    properties: UeProperties,
}

#[derive(Debug, Default, Deserialize)]
struct UeProperties {
    #[serde(rename = "ScalarParameterValues", default)]
    scalar_parameter_values: Vec<UeScalarParam>,
    #[serde(rename = "VectorParameterValues", default)]
    vector_parameter_values: Vec<UeVectorParam>,
    #[serde(rename = "TextureParameterValues", default)]
    texture_parameter_values: Vec<UeTextureParam>,
}

#[derive(Debug, Deserialize)]
struct UeParamInfo {
    #[serde(rename = "Name")]
    name: String,
}

#[derive(Debug, Deserialize)]
struct UeScalarParam {
    #[serde(rename = "ParameterInfo")]
    info: UeParamInfo,
    #[serde(rename = "ParameterValue")]
    value: f32,
}

#[derive(Debug, Deserialize)]
struct UeRgba {
    #[serde(rename = "R")]
    r: f32,
    #[serde(rename = "G")]
    g: f32,
    #[serde(rename = "B")]
    b: f32,
}

#[derive(Debug, Deserialize)]
struct UeVectorParam {
    #[serde(rename = "ParameterInfo")]
    info: UeParamInfo,
    #[serde(rename = "ParameterValue")]
    value: UeRgba,
}

#[derive(Debug, Deserialize)]
struct UeObjectRef {
    #[serde(rename = "ObjectPath", default)]
    object_path: String,
}

#[derive(Debug, Deserialize)]
struct UeTextureParam {
    #[serde(rename = "ParameterInfo")]
    info: UeParamInfo,
    #[serde(rename = "ParameterValue")]
    value: Option<UeObjectRef>,
}

pub fn classify_material_kind(mat_name: &str) -> Option<MaterialKind> {
    if mat_name == "MI_CH_Hide" || mat_name == "MI_CH_00_MsTr" {
        return None;
    }
    if mat_name.contains("OlOpCamp") || mat_name.contains("OlMk") {
        Some(MaterialKind::OlOpCamp)
    } else if mat_name.contains("CaEyOp") || mat_name.contains("EyBaMk") {
        Some(MaterialKind::CaEyOp)
    } else if mat_name.contains("CaRtOp") {
        Some(MaterialKind::CaRtOp)
    } else if mat_name.contains("CaFiOp") {
        Some(MaterialKind::CaFiOp)
    } else if mat_name.contains("CaBaOp") {
        Some(MaterialKind::CaBaOp)
    } else {
        Some(MaterialKind::CaBaOp)
    }
}

fn object_path_to_tex_stem(object_path: &str) -> Option<String> {
    let tail = object_path.rsplit('/').next()?;
    let stem = tail.split('.').next()?.trim();
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

pub fn parse_material_json(
    mat_name: &str,
    json_path: Option<&Path>,
) -> Result<Option<MaterialData>, MaterialParseError> {
    let Some(kind) = classify_material_kind(mat_name) else {
        return Ok(None);
    };

    let mut light_color = [1.0f32, 1.0, 1.0];
    let mut shadow_color = [1.0f32, 1.0, 1.0];
    let mut fill_color = [1.0f32, 1.0, 1.0];
    let mut line_color = [0.4683f32, 0.5507, 0.6562];
    let mut toon_threshold = -0.2f32;
    let mut shadow_desaturation = 0.5f32;
    let mut paint_intensity = 0.25f32;
    let mut line_width_near = 0.05f32 / CM_PER_METER;
    let mut line_width_far = 0.65f32 / CM_PER_METER;
    let mut color_tex_name = String::new();

    if let Some(path) = json_path {
        if path.exists() {
            let text = std::fs::read_to_string(path)?;
            let parsed: UePackageJson = serde_json::from_str(&text)?;
            if let Some(exp) = parsed.exports.first() {
                for vec in &exp.properties.vector_parameter_values {
                    let rgb = [vec.value.r, vec.value.g, vec.value.b];
                    match vec.info.name.as_str() {
                        "LightColor" => light_color = rgb,
                        "ShadowColor" => shadow_color = rgb,
                        "FillColor" => {
                            fill_color = rgb;
                            if kind == MaterialKind::OlOpCamp {
                                line_color = rgb;
                            }
                        }
                        _ => {}
                    }
                }
                for scal in &exp.properties.scalar_parameter_values {
                    match scal.info.name.as_str() {
                        "ToonThreshold_TS" => toon_threshold = scal.value,
                        "ShadowColorDesaturation" => shadow_desaturation = scal.value,
                        "PaintIntensity_TS" => paint_intensity = scal.value,
                        "LineWidthNear" => line_width_near = scal.value / CM_PER_METER,
                        "LineWidthFar" => line_width_far = scal.value / CM_PER_METER,
                        _ => {}
                    }
                }
                for tex in &exp.properties.texture_parameter_values {
                    if tex.info.name == "ColorTex" {
                        if let Some(obj_ref) = &tex.value {
                            if let Some(stem) = object_path_to_tex_stem(&obj_ref.object_path) {
                                if stem == "T_CH_Black_00_Col" {
                                    fill_color = [0.0, 0.0, 0.0];
                                } else if stem == "T_CH_White_00_Col" {
                                    fill_color = [1.0, 1.0, 1.0];
                                } else {
                                    color_tex_name = format!("{stem}.ktx2");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(Some(MaterialData {
        name: mat_name.to_string(),
        kind,
        color_tex_name,
        light_color,
        shadow_color,
        fill_color,
        line_color,
        toon_threshold,
        shadow_desaturation,
        paint_intensity,
        line_width_near,
        line_width_far,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_pc0051_adr0008_slots() {
        assert_eq!(
            classify_material_kind("MI_PC0051_C002_00_CaRtOp"),
            Some(MaterialKind::CaRtOp)
        );
        assert_eq!(
            classify_material_kind("MI_PC0051_C002_00_CaBaOp"),
            Some(MaterialKind::CaBaOp)
        );
        assert_eq!(
            classify_material_kind("MI_PC0051_C002_02_CaFiOp"),
            Some(MaterialKind::CaFiOp)
        );
        assert_eq!(
            classify_material_kind("MI_PC0051_C002_01_CaFiOpTxRs"),
            Some(MaterialKind::CaFiOp)
        );
        assert_eq!(
            classify_material_kind("MI_PC0051_F000_00_CaEyOp"),
            Some(MaterialKind::CaEyOp)
        );
        assert_eq!(
            classify_material_kind("MI_PC0051_OlOpCamp"),
            Some(MaterialKind::OlOpCamp)
        );
        assert_eq!(classify_material_kind("MI_CH_Hide"), None);
        assert_eq!(classify_material_kind("MI_CH_00_MsTr"), None);
    }
}
