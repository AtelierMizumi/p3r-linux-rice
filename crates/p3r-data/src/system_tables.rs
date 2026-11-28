//! System & Config DataTables (`DT_CampParamSystem`), `SystemSlot` row mapping, and verified
//! `L10N/en/SPR_UI_Camp` Root sprite indices.
use crate::spr::{Spr, Sprite};
use crate::ui_error::UiDataError;
use crate::ui_tables::{int, num, rows, AnimType};

/// The 7 slots on the Camp SYSTEM menu in top-to-bottom table order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemSlot {
    Tutorial,
    Config,
    Dictionary,
    DataLoad,
    DataSave,
    Rollback,
    BackToTitle,
}

impl SystemSlot {
    pub const ALL: [SystemSlot; 7] = [
        Self::Tutorial,
        Self::Config,
        Self::Dictionary,
        Self::DataLoad,
        Self::DataSave,
        Self::Rollback,
        Self::BackToTitle,
    ];

    pub fn on_row(self) -> &'static str {
        match self {
            Self::Tutorial => "SYSTEM_ITEM_ON_TUTORIAL",
            Self::Config => "SYSTEM_ITEM_ON_CONFIG",
            Self::Dictionary => "SYSTEM_ITEM_ON_DICTIONARY",
            Self::DataLoad => "SYSTEM_ITEM_ON_DATALOAD",
            Self::DataSave => "SYSTEM_ITEM_ON_DATASAVE",
            Self::Rollback => "SYSTEM_ITEM_ON_ROLLBACK",
            Self::BackToTitle => "SYSTEM_ITEM_ON_BACKTOTITLE",
        }
    }

    pub fn off_row(self) -> &'static str {
        match self {
            Self::Tutorial => "SYSTEM_ITEM_OFF_TUTORIAL",
            Self::Config => "SYSTEM_ITEM_OFF_CONFIG",
            Self::Dictionary => "SYSTEM_ITEM_OFF_DICTIONARY",
            Self::DataLoad => "SYSTEM_ITEM_OFF_DATALOAD",
            Self::DataSave => "SYSTEM_ITEM_OFF_DATASAVE",
            Self::Rollback => "SYSTEM_ITEM_OFF_ROLLBACK",
            Self::BackToTitle => "SYSTEM_ITEM_OFF_BACKTOTITLE",
        }
    }

    pub fn help_row(self) -> &'static str {
        match self {
            Self::Tutorial => "SYSTEM_HELP_TUTORIAL",
            Self::Config => "SYSTEM_HELP_CONFIG",
            Self::Dictionary => "SYSTEM_HELP_DICTIONARY",
            Self::DataLoad => "SYSTEM_HELP_DATALOAD",
            Self::DataSave => "SYSTEM_HELP_DATASAVE",
            Self::Rollback => "SYSTEM_HELP_ROLLBACK",
            Self::BackToTitle => "SYSTEM_HELP_BACKTOTITLE",
        }
    }

    pub fn cursor_prefix(self) -> &'static str {
        match self {
            Self::Tutorial => "SYSTEM_TUTORIAL",
            Self::Config => "SYSTEM_CONFIG",
            Self::Dictionary => "SYSTEM_DICTIONARY",
            Self::DataLoad => "SYSTEM_DATALOAD",
            Self::DataSave => "SYSTEM_DATASAVE",
            Self::Rollback => "SYSTEM_ROLLBACK",
            Self::BackToTitle => "SYSTEM_BACKTOTITLE",
        }
    }

    fn param_key(self) -> &'static str {
        match self {
            Self::Tutorial => "Tutorial",
            Self::Config => "Config",
            Self::Dictionary => "Dictionary",
            Self::DataLoad => "DataLoad",
            Self::DataSave => "DataSave",
            Self::Rollback => "RollBack",
            Self::BackToTitle => "ReturnToTitle",
        }
    }
}

/// Verified `L10N/en/SPR_UI_Camp` sprite indices on `T_UI_Camp_12_texture` for the 4 Root labels
/// (`STATS`, `SOCIAL LINK`, `SYSTEM`, `CALENDAR`).
pub const ROOT_SPRITE_INDICES: [(&str, usize); 4] = [
    ("STATS", 1041),
    ("SOCIAL LINK", 1043),
    ("SYSTEM", 1044),
    ("CALENDAR", 1045),
];

/// Returns a Root label sprite by verified `L10N/en/SPR_UI_Camp` sprite index.
pub fn root_label_sprite(spr: &Spr, index: usize) -> Option<&Sprite> {
    spr.sprite(index)
}

/// The SYSTEM screen's parameter row (`DT_CampParamSystem`). Frame counts are game frames.
#[derive(Debug, Clone, PartialEq)]
pub struct CampParamSystem {
    pub in_menu_dist: f32,
    pub ao_ita_anim: AnimType,
    pub ao_ita_frame: u32,
    pub ao_ita_wait: u32,
    pub title_anim: AnimType,
    pub title_frame: u32,
    pub title_wait: u32,
    pub cursor_on_text_scale: [[f32; 2]; 7],
    pub cursor_on_cursor_scale: [[f32; 2]; 7],
    pub cursor_on_cursor_angle: [f32; 7],
}

impl CampParamSystem {
    pub fn from_json(bytes: &[u8]) -> Result<CampParamSystem, UiDataError> {
        let all = rows(bytes)?;
        if all.len() > 1 {
            return Err(UiDataError::Inconsistent(format!(
                "DT_CampParamSystem has {} rows, expected 1",
                all.len()
            )));
        }
        let r = all
            .get("NewRow")
            .ok_or_else(|| UiDataError::Missing("row NewRow".into()))?;
        let text = |k: &str| {
            r[k].as_str()
                .map(AnimType::parse)
                .ok_or_else(|| UiDataError::Missing(format!("{k} in row NewRow")))
        };
        let xy = |k: &str| Ok::<_, UiDataError>([num(&r[k], "X", k)?, num(&r[k], "Y", k)?]);

        let mut cursor_on_text_scale = [[0.0f32; 2]; 7];
        let mut cursor_on_cursor_scale = [[0.0f32; 2]; 7];
        let mut cursor_on_cursor_angle = [0.0f32; 7];
        for (i, slot) in SystemSlot::ALL.iter().enumerate() {
            let key = slot.param_key();
            cursor_on_text_scale[i] = xy(&format!("Edit_CursorOn_{key}_Text_Scale"))?;
            cursor_on_cursor_scale[i] = xy(&format!("Edit_CursorOn_{key}_Cursor_Scale"))?;
            cursor_on_cursor_angle[i] =
                num(r, &format!("Edit_CursorOn_{key}_Cursor_Angle"), "NewRow")?;
        }

        Ok(CampParamSystem {
            in_menu_dist: num(r, "SystemTopInMenuDist", "NewRow")?,
            ao_ita_anim: text("SystemTopInAoItaAnimType")?,
            ao_ita_frame: int(r, "SystemTopInAoItaFrame")?,
            ao_ita_wait: int(r, "SystemTopInAoItaWait")?,
            title_anim: text("SystemTopInTitleAnimType")?,
            title_frame: int(r, "SystemTopInTitleFrame")?,
            title_wait: int(r, "SystemTopInTitleWait")?,
            cursor_on_text_scale,
            cursor_on_cursor_scale,
            cursor_on_cursor_angle,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &str) -> Vec<u8> {
        format!(r#"{{"exports":[{{"Type":"DataTable","Rows":{rows}}}]}}"#).into_bytes()
    }

    const REAL_ROW: &str = r#"{
      "SystemTopInMenuDist": -50.0,
      "SystemTopInTopMenuFrame1": 1200,
      "SystemTopInTopMenuFrame2": 800,
      "SystemTopInTopMenuRotFrame": 400,
      "SystemTopInAoItaAnimType": "EOneAnimType::CurveUp2",
      "SystemTopInAoItaFrame": 12,
      "SystemTopInAoItaWait": 0,
      "SystemTopInTitleAnimType": "EOneAnimType::CurveUp2",
      "SystemTopInTitleFrame": 12,
      "SystemTopInTitleWait": 0,
      "Edit_CursorOn_Tutorial_Text_Scale": {"X": 0.95, "Y": 0.92},
      "Edit_CursorOn_Tutorial_Cursor_Scale": {"X": 1.5, "Y": 1.3},
      "Edit_CursorOn_Config_Text_Scale": {"X": 0.9, "Y": 0.9},
      "Edit_CursorOn_Config_Cursor_Scale": {"X": 1.5, "Y": 1.3},
      "Edit_CursorOn_Dictionary_Text_Scale": {"X": 0.9, "Y": 0.9},
      "Edit_CursorOn_Dictionary_Cursor_Scale": {"X": 1.4, "Y": 1.1},
      "Edit_CursorOn_DataLoad_Text_Scale": {"X": 0.95, "Y": 0.95},
      "Edit_CursorOn_DataLoad_Cursor_Scale": {"X": 1.3, "Y": 1.0},
      "Edit_CursorOn_DataSave_Text_Scale": {"X": 0.95, "Y": 0.95},
      "Edit_CursorOn_DataSave_Cursor_Scale": {"X": 1.2, "Y": 1.1},
      "Edit_CursorOn_RollBack_Text_Scale": {"X": 0.9, "Y": 0.9},
      "Edit_CursorOn_RollBack_Cursor_Scale": {"X": 1.3, "Y": 1.3},
      "Edit_CursorOn_ReturnToTitle_Text_Scale": {"X": 0.75, "Y": 0.75},
      "Edit_CursorOn_ReturnToTitle_Cursor_Scale": {"X": 1.3, "Y": 1.0},
      "Edit_CursorOn_Tutorial_Cursor_Angle": 12.5,
      "Edit_CursorOn_Config_Cursor_Angle": 12.0,
      "Edit_CursorOn_Dictionary_Cursor_Angle": 5.0,
      "Edit_CursorOn_DataLoad_Cursor_Angle": 8.0,
      "Edit_CursorOn_DataSave_Cursor_Angle": 10.0,
      "Edit_CursorOn_RollBack_Cursor_Angle": 8.0,
      "Edit_CursorOn_ReturnToTitle_Cursor_Angle": 11.0
    }"#;

    #[test]
    fn camp_param_system_parses_real_row() {
        let doc = table(&format!(r#"{{"NewRow":{REAL_ROW}}}"#));
        let p = CampParamSystem::from_json(&doc).unwrap();
        assert_eq!(p.in_menu_dist, -50.0);
        assert_eq!(p.ao_ita_anim, AnimType::CurveUp2);
        assert_eq!((p.ao_ita_frame, p.ao_ita_wait), (12, 0));
        assert_eq!(p.title_anim, AnimType::CurveUp2);
        assert_eq!((p.title_frame, p.title_wait), (12, 0));
        assert_eq!(p.cursor_on_text_scale[0], [0.95, 0.92]);
        assert_eq!(p.cursor_on_text_scale[6], [0.75, 0.75]);
        assert_eq!(p.cursor_on_cursor_scale[1], [1.5, 1.3]);
        assert_eq!(
            p.cursor_on_cursor_angle,
            [12.5, 12.0, 5.0, 8.0, 10.0, 8.0, 11.0]
        );
    }

    #[test]
    fn missing_field_is_error() {
        let bad = REAL_ROW.replace("\"SystemTopInTitleFrame\": 12,", "");
        assert!(matches!(
            CampParamSystem::from_json(&table(&format!(r#"{{"NewRow":{bad}}}"#))),
            Err(UiDataError::Missing(_))
        ));
        let two = table(&format!(r#"{{"NewRow":{REAL_ROW},"Other":{REAL_ROW}}}"#));
        assert!(matches!(
            CampParamSystem::from_json(&two),
            Err(UiDataError::Inconsistent(_))
        ));
        assert!(matches!(
            CampParamSystem::from_json(&table(r#"{"WrongRow":{}}"#)),
            Err(UiDataError::Missing(_))
        ));
        assert!(CampParamSystem::from_json(b"{}").is_err());
    }

    #[test]
    fn unknown_anim_kept() {
        let custom = REAL_ROW.replace("EOneAnimType::CurveUp2", "EOneAnimType::FutureCurve");
        let p = CampParamSystem::from_json(&table(&format!(r#"{{"NewRow":{custom}}}"#))).unwrap();
        assert_eq!(p.ao_ita_anim, AnimType::Other("FutureCurve".into()));
        assert_eq!(p.title_anim, AnimType::Other("FutureCurve".into()));
    }
}
