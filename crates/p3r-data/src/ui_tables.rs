//! DataTables of the Camp UI: layout rows, triangular cursors and the Root opening parameters.
use crate::ui_error::UiDataError;

pub(crate) fn rows(bytes: &[u8]) -> Result<serde_json::Map<String, serde_json::Value>, UiDataError> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| UiDataError::Json(e.to_string()))?;
    v["exports"].as_array().and_then(|a| a.iter().find(|e| e["Type"] == "DataTable")).and_then(|e| e["Rows"].as_object()).cloned().ok_or_else(|| UiDataError::Missing("DataTable.Rows".into()))
}
pub(crate) fn num(row: &serde_json::Value, key: &str, name: &str) -> Result<f32, UiDataError> {
    row[key].as_f64().map(|n| n as f32).ok_or_else(|| UiDataError::Missing(format!("{key} in row {name}")))
}
pub(crate) fn int(row: &serde_json::Value, key: &str) -> Result<u32, UiDataError> {
    row[key].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| UiDataError::Missing(key.into()))
}

/// Offset of an element from its screen's anchor, in game canvas pixels (1920x1080), with rotation and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRow {
    pub x: f32,
    pub y: f32,
    pub angle: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiLayout {
    rows: std::collections::BTreeMap<String, LayoutRow>,
}
impl UiLayout {
    pub fn from_json(bytes: &[u8]) -> Result<UiLayout, UiDataError> {
        let mut out = std::collections::BTreeMap::new();
        for (name, r) in rows(bytes)? {
            out.insert(name.clone(), LayoutRow { x: num(&r, "X", &name)?, y: num(&r, "Y", &name)?, angle: num(&r, "Angle", &name)?, scale: num(&r, "Scale", &name)? });
        }
        Ok(UiLayout { rows: out })
    }
    pub fn row(&self, name: &str) -> Option<LayoutRow> {
        self.rows.get(name).copied()
    }
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// Corner offsets of a selection wedge: `[[x0, y0], [x1, y1], [x2, y2]]`.
#[derive(Debug, Clone, PartialEq)]
pub struct TriangularCursor {
    rows: std::collections::BTreeMap<String, [[f32; 2]; 3]>,
}
impl TriangularCursor {
    pub fn from_json(bytes: &[u8]) -> Result<TriangularCursor, UiDataError> {
        let mut out = std::collections::BTreeMap::new();
        for (name, r) in rows(bytes)? {
            let c = |i: usize| Ok::<[f32; 2], UiDataError>([num(&r, &format!("X{i}"), &name)?, num(&r, &format!("Y{i}"), &name)?]);
            out.insert(name.clone(), [c(0)?, c(1)?, c(2)?]);
        }
        Ok(TriangularCursor { rows: out })
    }
    pub fn row(&self, name: &str) -> Option<[[f32; 2]; 3]> {
        self.rows.get(name).copied()
    }
}

/// Opening parameters of the Root screen (`DT_CampParamTop`). Frames are game frames; the curve behind each
/// `*AnimType` is native code and not read here.
#[derive(Debug, Clone, PartialEq)]
pub struct CampParamTop {
    pub in_dist: f32,
    pub in_menu_dist: f32,
    pub title_frame: u32,
    pub title_wait: u32,
    pub menu_frame: u32,
    pub menu_wait: u32,
    pub menu_interval: u32,
    pub white_cursor_frame: u32,
    pub white_cursor_wait: u32,
    pub red_cursor_frame: u32,
    pub red_cursor_wait: u32,
}
impl CampParamTop {
    pub fn from_json(bytes: &[u8]) -> Result<CampParamTop, UiDataError> {
        let all = rows(bytes)?;
        let r = all.get("NewRow").ok_or_else(|| UiDataError::Missing("row NewRow".into()))?;
        Ok(CampParamTop {
            in_dist: num(r, "TopInDist", "NewRow")?,
            in_menu_dist: num(r, "TopInMenuDist", "NewRow")?,
            title_frame: int(r, "TopInTitleFrame")?,
            title_wait: int(r, "TopInTitleWait")?,
            menu_frame: int(r, "TopInMenuFrame")?,
            menu_wait: int(r, "TopInMenuWait")?,
            menu_interval: int(r, "TopInMenuInterval")?,
            white_cursor_frame: int(r, "TopInWhiteCursorFrame")?,
            white_cursor_wait: int(r, "TopInWhiteCursorWait")?,
            red_cursor_frame: int(r, "TopInRedCursorFrame")?,
            red_cursor_wait: int(r, "TopInRedCursorWait")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &str) -> Vec<u8> {
        format!(r#"{{"exports":[{{"Type":"DataTable","Properties":{{"RowStruct":{{}}}},"Rows":{rows}}}]}}"#).into_bytes()
    }

    #[test]
    fn layout_rows_are_looked_up_by_name() {
        let t = UiLayout::from_json(&table(r#"{"TOP_ITEM_SKILL":{"X":0.0,"Y":0.0,"Angle":-28.0,"Scale":0.65},"TOP_ITEM_ITEM":{"X":42.0,"Y":55.0,"Angle":-15.0,"Scale":0.6}}"#)).unwrap();
        assert_eq!(t.row("TOP_ITEM_ITEM"), Some(LayoutRow { x: 42.0, y: 55.0, angle: -15.0, scale: 0.6 }));
        assert_eq!(t.row("NOPE"), None);
        assert_eq!(t.len(), 2);
    }
    #[test]
    fn a_layout_row_without_x_is_an_error() {
        assert!(UiLayout::from_json(&table(r#"{"A":{"Y":0.0,"Angle":0.0,"Scale":1.0}}"#)).is_err());
    }
    #[test]
    fn cursor_rows_have_three_corners() {
        let t = TriangularCursor::from_json(&table(r#"{"TOP_SKILL_W":{"X0":204.0,"Y0":-135.0,"X1":173.0,"Y1":-12.0,"X2":-109.0,"Y2":69.0}}"#)).unwrap();
        assert_eq!(t.row("TOP_SKILL_W"), Some([[204.0, -135.0], [173.0, -12.0], [-109.0, 69.0]]));
        assert!(TriangularCursor::from_json(&table(r#"{"A":{"X0":1.0,"Y0":1.0,"X1":1.0,"Y1":1.0,"X2":1.0}}"#)).is_err());
    }
    #[test]
    fn camp_param_top_reads_the_opening_frames_and_waits() {
        let p = CampParamTop::from_json(&table(r#"{"NewRow":{"TopInTitleFrame":10,"TopInTitleWait":8,"TopInMenuFrame":24,"TopInMenuWait":0,"TopInMenuInterval":2,"TopInWhiteCursorFrame":10,"TopInWhiteCursorWait":20,"TopInRedCursorFrame":10,"TopInRedCursorWait":28,"TopInDist":-1150.0,"TopInMenuDist":-50.0}}"#)).unwrap();
        assert_eq!((p.title_frame, p.title_wait, p.menu_frame, p.menu_wait, p.menu_interval), (10, 8, 24, 0, 2));
        assert_eq!((p.white_cursor_frame, p.white_cursor_wait, p.red_cursor_frame, p.red_cursor_wait), (10, 20, 10, 28));
        assert_eq!((p.in_dist, p.in_menu_dist), (-1150.0, -50.0));
        assert!(CampParamTop::from_json(&table(r#"{"NewRow":{"TopInTitleFrame":10}}"#)).is_err());
    }
}

/// Name of an `EOneAnimType` value as stored. The curve each name computes is not in the assets
/// (`ui.anim_curves`), so names are kept, never turned into maths here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnimType {
    CurveUp1,
    CurveUp2,
    CurveUp3,
    EaseInOut,
    Other(String),
}

impl AnimType {
    pub(crate) fn parse(s: &str) -> AnimType {
        match s.strip_prefix("EOneAnimType::").unwrap_or(s) {
            "CurveUp1" => AnimType::CurveUp1,
            "CurveUp2" => AnimType::CurveUp2,
            "CurveUp3" => AnimType::CurveUp3,
            "EaseInOut" => AnimType::EaseInOut,
            other => AnimType::Other(other.to_string()),
        }
    }
}

/// The Skill screen's parameter row (`DT_CampParamSkill`). Frame counts are game frames; positions are canvas pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct CampParamSkill {
    pub in_dist: f32,
    pub list_anim: AnimType,
    pub list_frame: u32,
    pub list_wait: u32,
    pub gun_rot_anim: AnimType,
    pub gun_in_frame: u32,
    pub gun_in_wait: u32,
    /// Frames of the crosshair's step to the next selection (name-based reading, `skill.rotation_timing`).
    pub gun_next_frame: u32,
    pub gun_pos: [f32; 2],
    pub gun_offset: f32,
}

impl CampParamSkill {
    pub fn from_json(bytes: &[u8]) -> Result<CampParamSkill, UiDataError> {
        let rows = rows(bytes)?;
        let (name, r) = rows.iter().next().ok_or_else(|| UiDataError::Missing("a row in DT_CampParamSkill".into()))?;
        if rows.len() != 1 {
            return Err(UiDataError::Inconsistent(format!("DT_CampParamSkill has {} rows, expected 1", rows.len())));
        }
        let text = |k: &str| r[k].as_str().map(AnimType::parse).ok_or_else(|| UiDataError::Missing(format!("{k} in row {name}")));
        let xy = |k: &str| Ok::<_, UiDataError>([num(&r[k], "X", k)?, num(&r[k], "Y", k)?]);
        Ok(CampParamSkill {
            in_dist: num(r, "SkillInDist", name)?,
            list_anim: text("SkillListAnimType")?,
            list_frame: int(r, "SkillListFrame")?,
            list_wait: int(r, "SkillListWait")?,
            gun_rot_anim: text("GunRefRotAnimType")?,
            gun_in_frame: int(r, "GunRefInFrame")?,
            gun_in_wait: int(r, "GunRefInWait")?,
            gun_next_frame: int(r, "GunRefNextFrame")?,
            gun_pos: xy("GunRefPos")?,
            gun_offset: num(r, "GunRefOffset", name)?,
        })
    }
}

#[cfg(test)]
mod skill_tests {
    use super::*;

    fn table(row: &str) -> Vec<u8> {
        format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{"NewRow":{row}}}}}]}}"#).into_bytes()
    }
    const ROW: &str = r#"{"SkillInDist":-100.0,"SkillListAnimType":"EOneAnimType::CurveUp1","SkillListFrame":10,"SkillListWait":0,"GunRefRotAnimType":"EOneAnimType::EaseInOut","GunRefInFrame":8,"GunRefInWait":8,"GunRefNextFrame":5,"GunRefPos":{"X":120.0,"Y":15.0},"GunRefOffset":150.0}"#;

    #[test]
    fn param_row_parses() {
        let p = CampParamSkill::from_json(&table(ROW)).unwrap();
        assert_eq!((p.gun_pos, p.gun_offset, p.gun_next_frame, p.in_dist), ([120.0, 15.0], 150.0, 5, -100.0));
        assert_eq!((p.list_anim, p.gun_rot_anim), (AnimType::CurveUp1, AnimType::EaseInOut));
    }

    #[test]
    fn unknown_anim_names_are_kept_not_guessed() {
        let row = ROW.replace("EaseInOut", "SomethingNew");
        assert_eq!(CampParamSkill::from_json(&table(&row)).unwrap().gun_rot_anim, AnimType::Other("SomethingNew".into()));
    }

    #[test]
    fn missing_field_and_extra_rows_are_errors() {
        let row = ROW.replace("\"GunRefNextFrame\":5,", "");
        assert!(matches!(CampParamSkill::from_json(&table(&row)), Err(UiDataError::Missing(_))));
        let two = format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{{"A":{ROW},"B":{ROW}}}}}]}}"#);
        assert!(matches!(CampParamSkill::from_json(two.as_bytes()), Err(UiDataError::Inconsistent(_))));
        assert!(CampParamSkill::from_json(b"{}").is_err());
    }
}

/// Per-screen character look-adjust parameters parsed from `DT_CampCharaLookAdjust`.
#[derive(Debug, Clone, PartialEq)]
pub struct CampCharaLookAdjustEntry {
    pub light_position: [f32; 3],
    pub gradation_color_a: [f32; 4],
    pub gradation_color_b: [f32; 4],
    pub gradation_off: f32,
    pub rim_light_color: [f32; 4],
    pub rt_shadow_color: [f32; 4],
}

/// All screen entries from `DT_CampCharaLookAdjust`.
#[derive(Debug, Clone, PartialEq)]
pub struct CampCharaLookAdjust {
    entries: std::collections::BTreeMap<String, CampCharaLookAdjustEntry>,
}

fn vec3_xyz(v: &serde_json::Value, key: &str) -> Result<[f32; 3], UiDataError> {
    let obj = &v[key];
    Ok([num(obj, "X", key)?, num(obj, "Y", key)?, num(obj, "Z", key)?])
}

fn rgba_color(v: &serde_json::Value, key: &str) -> Result<[f32; 4], UiDataError> {
    let obj = &v[key];
    Ok([num(obj, "R", key)?, num(obj, "G", key)?, num(obj, "B", key)?, num(obj, "A", key)?])
}

impl CampCharaLookAdjust {
    pub fn from_json(bytes: &[u8]) -> Result<Self, UiDataError> {
        let all = rows(bytes)?;
        let r = all.get("NewRow").ok_or_else(|| UiDataError::Missing("row NewRow".into()))?;
        let mut entries = std::collections::BTreeMap::new();
        for suffix in ["Top", "Skill", "Item", "Equip", "Status", "Quest", "System", "Config"] {
            entries.insert(
                suffix.to_string(),
                CampCharaLookAdjustEntry {
                    light_position: vec3_xyz(r, &format!("LightPosition{suffix}"))?,
                    gradation_color_a: rgba_color(r, &format!("GradationColorA{suffix}"))?,
                    gradation_color_b: rgba_color(r, &format!("GradationColorB{suffix}"))?,
                    gradation_off: num(r, &format!("GradationOFF{suffix}"), "NewRow")?,
                    rim_light_color: rgba_color(r, &format!("RimLightColor{suffix}"))?,
                    rt_shadow_color: rgba_color(r, &format!("RTShadowColor{suffix}"))?,
                },
            );
        }
        Ok(Self { entries })
    }

    pub fn for_screen(&self, key: &str) -> Option<&CampCharaLookAdjustEntry> {
        self.entries.get(key)
    }
}

/// One row of `DT_CampCameraTable`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CampCameraRow {
    pub camera_pos: [f32; 3],
    pub camera_rot: [f32; 3],
    pub chara_pos: [f32; 3],
    pub chara_rot: [f32; 3],
}

fn rot_pyr(v: &serde_json::Value, key: &str) -> Result<[f32; 3], UiDataError> {
    let obj = &v[key];
    Ok([num(obj, "Pitch", key)?, num(obj, "Yaw", key)?, num(obj, "Roll", key)?])
}

/// Per-screen camera and character offsets (`DT_CampCameraTable`).
#[derive(Debug, Clone, PartialEq)]
pub struct CampCameraTable {
    rows: std::collections::BTreeMap<String, CampCameraRow>,
}

impl CampCameraTable {
    pub fn from_json(bytes: &[u8]) -> Result<Self, UiDataError> {
        let mut out = std::collections::BTreeMap::new();
        for (name, r) in rows(bytes)? {
            out.insert(
                name,
                CampCameraRow {
                    camera_pos: vec3_xyz(&r, "CameraPos")?,
                    camera_rot: rot_pyr(&r, "CameraRot")?,
                    chara_pos: vec3_xyz(&r, "CharaPos")?,
                    chara_rot: rot_pyr(&r, "CharaRot")?,
                },
            );
        }
        Ok(Self { rows: out })
    }

    pub fn row(&self, key: &str) -> Option<&CampCameraRow> {
        self.rows.get(key)
    }
}
