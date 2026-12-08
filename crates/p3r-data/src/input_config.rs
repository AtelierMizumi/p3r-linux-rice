//! Parser for Unreal Engine `DefaultInput.ini` `[/Script/Engine.InputSettings]` action mappings.

use crate::UiDataError;

/// Logical game/menu actions mapped from `DefaultInput.ini` `PM_*` bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Cancel,
    CategoryPrev,
    CategoryNext,
    Options,
    Touch,
    PageUp,
    PageDown,
}

impl GameAction {
    /// Maps a P3R `PM_*` action name to a `GameAction`, if recognized.
    pub fn from_p3r_action(name: &str) -> Option<Self> {
        match name {
            "PM_LU" => Some(Self::Up),
            "PM_LD" => Some(Self::Down),
            "PM_LL" => Some(Self::Left),
            "PM_LR" => Some(Self::Right),
            "PM_RR" => Some(Self::Confirm),
            "PM_RD" => Some(Self::Cancel),
            "PM_L1" => Some(Self::CategoryPrev),
            "PM_R1" => Some(Self::CategoryNext),
            "PM_OPTION" => Some(Self::Options),
            "PM_TOUCH" => Some(Self::Touch),
            "PM_L2" => Some(Self::PageUp),
            "PM_R2" => Some(Self::PageDown),
            _ => None,
        }
    }
}

/// One `+ActionMappings=(...)` row from `DefaultInput.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionMapping {
    pub action_name: String,
    pub key: String,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Parsed `[/Script/Engine.InputSettings]` action mappings from `DefaultInput.ini`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultInputTable {
    pub mappings: Vec<ActionMapping>,
}

impl DefaultInputTable {
    /// Parses `[/Script/Engine.InputSettings]` `+ActionMappings=(...)` entries from `DefaultInput.ini`.
    pub fn parse(bytes: &[u8]) -> Result<Self, UiDataError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| UiDataError::Inconsistent(format!("invalid UTF-8 in DefaultInput.ini: {e}")))?;

        let mut saw_input_settings = false;
        let mut in_input_settings = false;
        let mut mappings = Vec::new();

        for (line_no, raw_line) in text.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                in_input_settings = line == "[/Script/Engine.InputSettings]";
                if in_input_settings {
                    saw_input_settings = true;
                }
                continue;
            }
            if !in_input_settings {
                continue;
            }
            if let Some(rest) = line.strip_prefix("+ActionMappings=") {
                mappings.push(parse_action_mapping(rest, line_no + 1)?);
            }
        }

        if !saw_input_settings {
            return Err(UiDataError::Missing("[/Script/Engine.InputSettings]".into()));
        }
        if mappings.is_empty() {
            return Err(UiDataError::Missing("ActionMappings".into()));
        }
        Ok(Self { mappings })
    }

    /// Returns all parsed mappings matching `action` in file order.
    pub fn mappings_for(&self, action: &str) -> Vec<&ActionMapping> {
        self.mappings
            .iter()
            .filter(|m| m.action_name == action)
            .collect()
    }
}

fn parse_action_mapping(spec: &str, line_no: usize) -> Result<ActionMapping, UiDataError> {
    let inner = spec
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .ok_or_else(|| {
            UiDataError::Inconsistent(format!("line {line_no}: expected '(...)' in ActionMappings"))
        })?;

    let mut action_name: Option<String> = None;
    let mut key: Option<String> = None;
    let mut shift = false;
    let mut ctrl = false;
    let mut alt = false;

    for field in split_fields(inner)? {
        let (name, val) = field.split_once('=').ok_or_else(|| {
            UiDataError::Inconsistent(format!("line {line_no}: missing '=' in field {field:?}"))
        })?;
        let name = name.trim();
        let val = val.trim();
        match name {
            "ActionName" => {
                let unquoted = strip_quotes(val, line_no)?;
                if unquoted.is_empty() {
                    return Err(UiDataError::Inconsistent(format!(
                        "line {line_no}: empty ActionName"
                    )));
                }
                action_name = Some(unquoted.to_string());
            }
            "Key" => {
                let k = val.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(val);
                if k.is_empty() {
                    return Err(UiDataError::Inconsistent(format!("line {line_no}: empty Key")));
                }
                key = Some(k.to_string());
            }
            "bShift" => shift = parse_ue_bool(val, line_no)?,
            "bCtrl" => ctrl = parse_ue_bool(val, line_no)?,
            "bAlt" => alt = parse_ue_bool(val, line_no)?,
            "bCmd" => {
                let _ = parse_ue_bool(val, line_no)?;
            }
            _ => {}
        }
    }

    Ok(ActionMapping {
        action_name: action_name
            .ok_or_else(|| UiDataError::Missing(format!("line {line_no}: ActionName")))?,
        key: key.ok_or_else(|| UiDataError::Missing(format!("line {line_no}: Key")))?,
        shift,
        ctrl,
        alt,
    })
}

fn split_fields(inner: &str) -> Result<Vec<&str>, UiDataError> {
    let mut fields = Vec::new();
    let mut in_quotes = false;
    let mut start = 0;
    for (idx, ch) in inner.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(inner[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    if in_quotes {
        return Err(UiDataError::Inconsistent("unterminated quote in ActionMappings".into()));
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        fields.push(tail);
    }
    Ok(fields)
}

fn strip_quotes(val: &str, line_no: usize) -> Result<&str, UiDataError> {
    val.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| {
            UiDataError::Inconsistent(format!("line {line_no}: expected quoted string, got {val:?}"))
        })
}

fn parse_ue_bool(val: &str, line_no: usize) -> Result<bool, UiDataError> {
    if val.eq_ignore_ascii_case("true") {
        Ok(true)
    } else if val.eq_ignore_ascii_case("false") {
        Ok(false)
    } else {
        Err(UiDataError::Inconsistent(format!(
            "line {line_no}: expected True/False, got {val:?}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_INI: &str = concat!(
        "; leading comment\r\n",
        "[/Script/Engine.InputSettings]\r\n",
        "+AxisConfig=(AxisKeyName=\"Gamepad_LeftX\",AxisProperties=(DeadZone=0.250000))\r\n",
        "bAltEnterTogglesFullscreen=True\r\n",
        "+ActionMappings=(ActionName=\"PM_LU\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=W)\r\n",
        "+ActionMappings=(ActionName=\"PM_LD\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=S)\r\n",
        "+ActionMappings=(ActionName=\"PM_LL\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=A)\r\n",
        "+ActionMappings=(ActionName=\"PM_LR\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=D)\r\n",
        "+ActionMappings=(ActionName=\"PM_RR\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=SpaceBar)\r\n",
        "+ActionMappings=(ActionName=\"PM_RR\",bShift=True,bCtrl=False,bAlt=False,bCmd=False,Key=LeftMouseButton)\r\n",
        "+ActionMappings=(ActionName=\"PM_RD\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=L)\r\n",
        "+ActionMappings=(ActionName=\"PM_RL\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=K)\r\n",
        "+ActionMappings=(ActionName=\"PM_RU\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=O)\r\n",
        "+ActionMappings=(ActionName=\"PM_L1\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=Z)\r\n",
        "+ActionMappings=(ActionName=\"PM_R1\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=M)\r\n",
        "+ActionMappings=(ActionName=\"PM_L2\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=X)\r\n",
        "+ActionMappings=(ActionName=\"PM_R2\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=Comma)\r\n",
        "+ActionMappings=(ActionName=\"PM_OPTION\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=E)\r\n",
        "+ActionMappings=(ActionName=\"PM_TOUCH\",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=R)\r\n",
        "+AxisMappings=(AxisName=\"PM_AxisLX\",Scale=1.000000,Key=Gamepad_LeftX)\r\n",
        "[/Script/CustomizedRawInput.CustomizedRawInputSettings]\r\n",
        "+DeviceConfigurations=(VendorID=\"0x054C\")\r\n",
    );

    #[test]
    fn parses_p3r_action_mappings_and_modifiers() {
        let table = DefaultInputTable::parse(SAMPLE_INI.as_bytes()).expect("valid INI");
        assert_eq!(table.mappings.len(), 15);
        assert_eq!(
            table.mappings_for("PM_LU"),
            vec![&ActionMapping {
                action_name: "PM_LU".into(),
                key: "W".into(),
                shift: false,
                ctrl: false,
                alt: false,
            }]
        );
        let rr = table.mappings_for("PM_RR");
        assert_eq!(rr.len(), 2);
        assert_eq!(rr[0].key, "SpaceBar");
        assert!(!rr[0].shift);
        assert_eq!(rr[1].key, "LeftMouseButton");
        assert!(rr[1].shift);
        assert_eq!(table.mappings_for("PM_RD")[0].key, "L");
        assert_eq!(table.mappings_for("PM_RL")[0].key, "K");
        assert_eq!(table.mappings_for("PM_RU")[0].key, "O");
        assert_eq!(table.mappings_for("PM_L1")[0].key, "Z");
        assert_eq!(table.mappings_for("PM_R1")[0].key, "M");
        assert_eq!(table.mappings_for("PM_OPTION")[0].key, "E");
        assert_eq!(table.mappings_for("PM_TOUCH")[0].key, "R");
        assert_eq!(GameAction::from_p3r_action("PM_LU"), Some(GameAction::Up));
        assert_eq!(GameAction::from_p3r_action("PM_RR"), Some(GameAction::Confirm));
        assert_eq!(GameAction::from_p3r_action("PM_RD"), Some(GameAction::Cancel));
        assert_eq!(GameAction::from_p3r_action("PM_L1"), Some(GameAction::CategoryPrev));
        assert_eq!(GameAction::from_p3r_action("PM_R1"), Some(GameAction::CategoryNext));
        assert_eq!(GameAction::from_p3r_action("PM_L2"), Some(GameAction::PageUp));
        assert_eq!(GameAction::from_p3r_action("PM_R2"), Some(GameAction::PageDown));
    }

    #[test]
    fn rejects_missing_section_empty_or_malformed_action_mappings() {
        assert!(DefaultInputTable::parse(b"").is_err());
        assert!(DefaultInputTable::parse(b"+ActionMappings=(ActionName=\"PM_LU\",Key=W)").is_err());
        assert!(DefaultInputTable::parse(b"[/Script/Engine.InputSettings]\n").is_err());
        assert!(DefaultInputTable::parse(
            b"[/Script/Engine.InputSettings]\n+ActionMappings=(ActionName=\"PM_LU\",bShift=Maybe,Key=W)\n"
        )
        .is_err());
        assert!(DefaultInputTable::parse(
            b"[/Script/Engine.InputSettings]\n+ActionMappings=(ActionName=\"PM_LU\")\n"
        )
        .is_err());
        assert!(DefaultInputTable::parse(
            b"[/Script/Engine.InputSettings]\n+ActionMappings=broken\n"
        )
        .is_err());
    }
}
