//! Camp scene-capture settings read from the game's `BP_Camp_Scene_Capture` and its render target.

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum CaptureError {
    #[error("json: {0}")]
    Json(String),
    #[error("missing {0}")]
    Missing(&'static str),
    #[error("field of view {0} is outside (0, 180)")]
    BadFov(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaptureSettings {
    /// `FOVAngle` of the SceneCaptureComponent2D (horizontal, degrees).
    pub fov_deg: f32,
    pub width: u32,
    pub height: u32,
    pub target_srgb: bool,
    pub capture_source: String,
    pub clear_color: [f32; 4],
}

impl CaptureSettings {
    pub fn from_json(blueprint: &[u8], render_target: &[u8]) -> Result<Self, CaptureError> {
        let bp: serde_json::Value = serde_json::from_slice(blueprint).map_err(|e| CaptureError::Json(e.to_string()))?;
        let rt: serde_json::Value = serde_json::from_slice(render_target).map_err(|e| CaptureError::Json(e.to_string()))?;
        let comp = bp["exports"].as_array().and_then(|a| a.iter().find(|e| e["Type"] == "SceneCaptureComponent2D")).ok_or(CaptureError::Missing("SceneCaptureComponent2D"))?;
        let p = &comp["Properties"];
        let fov = p["FOVAngle"].as_f64().ok_or(CaptureError::Missing("FOVAngle"))?;
        if !(fov > 0.0 && fov < 180.0) {
            return Err(CaptureError::BadFov(fov));
        }
        let src = p["CaptureSource"].as_str().ok_or(CaptureError::Missing("CaptureSource"))?.to_string();
        let rtp = rt["exports"].as_array().and_then(|a| a.iter().find(|e| e["Type"] == "TextureRenderTarget2D")).map(|e| &e["Properties"]).ok_or(CaptureError::Missing("TextureRenderTarget2D"))?;
        let dim = |k: &'static str| rtp[k].as_u64().filter(|v| *v > 0).map(|v| v as u32).ok_or(CaptureError::Missing(k));
        let c = &rtp["ClearColor"];
        let ch = |k: &'static str| c[k].as_f64().map(|v| v as f32).ok_or(CaptureError::Missing("ClearColor"));
        Ok(CaptureSettings {
            fov_deg: fov as f32,
            width: dim("SizeX")?,
            height: dim("SizeY")?,
            target_srgb: rtp["SRGB"].as_bool().ok_or(CaptureError::Missing("SRGB"))?,
            capture_source: src,
            clear_color: [ch("R")?, ch("G")?, ch("B")?, ch("A")?],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BP: &str = r#"{"exports":[{"Type":"Function"},{"Type":"SceneCaptureComponent2D","Properties":{"FOVAngle":37.35,"CaptureSource":"SCS_FinalToneCurveHDR"}}]}"#;
    const RT: &str = r#"{"exports":[{"Type":"TextureRenderTarget2D","Properties":{"SizeX":1920,"SizeY":1080,"SRGB":false,"ClearColor":{"R":0.0,"G":0.0,"B":0.0,"A":0.0}}}]}"#;

    #[test]
    fn parses_fov_size_and_flags() {
        let c = CaptureSettings::from_json(BP.as_bytes(), RT.as_bytes()).unwrap();
        assert_eq!((c.fov_deg, c.width, c.height, c.target_srgb), (37.35, 1920, 1080, false));
        assert_eq!(c.capture_source, "SCS_FinalToneCurveHDR");
    }

    #[test]
    fn rejects_missing_component_and_bad_fov() {
        assert_eq!(CaptureSettings::from_json(br#"{"exports":[]}"#, RT.as_bytes()), Err(CaptureError::Missing("SceneCaptureComponent2D")));
        let bad = BP.replace("37.35", "0");
        assert_eq!(CaptureSettings::from_json(bad.as_bytes(), RT.as_bytes()), Err(CaptureError::BadFov(0.0)));
        let zero = RT.replace("1920", "0");
        assert_eq!(CaptureSettings::from_json(BP.as_bytes(), zero.as_bytes()), Err(CaptureError::Missing("SizeX")));
    }

    #[test]
    fn real_camp_capture_is_perspective_37_35_at_1080p() {
        let Some(pack) = crate::testutil::real_pack() else { return };
        let c = CaptureSettings::from_json(&pack.read("Xrd777/UI/Camp/BP_Camp_Scene_Capture.json").unwrap(), &pack.read("Xrd777/UI/Camp/Textures/RT_UI_CampSceneCapture2D.json").unwrap()).unwrap();
        assert_eq!((c.fov_deg, c.width, c.height), (37.35, 1920, 1080));
    }
}
