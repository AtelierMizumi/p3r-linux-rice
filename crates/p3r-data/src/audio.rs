//! UI audio cue index and RIFF/WAVE header validation.

use crate::UiDataError;

/// UI sound cues mapped to the 8 extracted P3R system cues in the asset pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiCue {
    Cursor,
    Confirm,
    Cancel,
    CampOpen,
    CampClose,
    Page,
    Error,
    ConfigSwitch,
}

impl UiCue {
    /// All 8 UI cues required in the asset pack.
    pub const ALL: [UiCue; 8] = [
        UiCue::Cursor,
        UiCue::Confirm,
        UiCue::Cancel,
        UiCue::CampOpen,
        UiCue::CampClose,
        UiCue::Page,
        UiCue::Error,
        UiCue::ConfigSwitch,
    ];

    /// Zero-based index matching `UiCue::ALL`.
    pub const fn index(self) -> usize {
        match self {
            UiCue::Cursor => 0,
            UiCue::Confirm => 1,
            UiCue::Cancel => 2,
            UiCue::CampOpen => 3,
            UiCue::CampClose => 4,
            UiCue::Page => 5,
            UiCue::Error => 6,
            UiCue::ConfigSwitch => 7,
        }
    }

    /// Pack entry ID for this cue's WAV file.
    pub fn pack_id(&self) -> &'static str {
        match self {
            UiCue::Cursor => "audio/cues/0000_Sys_Cursor.wav",
            UiCue::Confirm => "audio/cues/0001_ok_1.wav",
            UiCue::Cancel => "audio/cues/0002_cancel.wav",
            UiCue::CampOpen => "audio/cues/0003_camp_open.wav",
            UiCue::CampClose => "audio/cues/0004_camp_close.wav",
            UiCue::Page => "audio/cues/0005_page.wav",
            UiCue::Error => "audio/cues/0008_error.wav",
            UiCue::ConfigSwitch => "audio/cues/0028_Sys_Configue_Switch.wav",
        }
    }
}

/// Validates that `bytes` starts with a minimal 44-byte RIFF/WAVE header.
pub fn validate_wav_header(bytes: &[u8]) -> Result<(), UiDataError> {
    if bytes.len() < 44 {
        return Err(UiDataError::Inconsistent(format!(
            "WAV header too short ({} bytes < 44)",
            bytes.len()
        )));
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(UiDataError::Inconsistent(
            "expected RIFF/WAVE header in WAV bytes".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn minimal_wav() -> Vec<u8> {
        let mut buf = vec![0u8; 44];
        buf[0..4].copy_from_slice(b"RIFF");
        buf[4..8].copy_from_slice(&36u32.to_le_bytes());
        buf[8..12].copy_from_slice(b"WAVE");
        buf[12..16].copy_from_slice(b"fmt ");
        buf[16..20].copy_from_slice(&16u32.to_le_bytes());
        buf[36..40].copy_from_slice(b"data");
        buf
    }

    #[test]
    fn all_8_cues_have_unique_pack_ids_and_valid_riff_checker() {
        assert_eq!(UiCue::ALL.len(), 8);
        let ids: HashSet<&str> = UiCue::ALL.iter().map(UiCue::pack_id).collect();
        assert_eq!(ids.len(), 8);
        for (expected_idx, cue) in UiCue::ALL.iter().enumerate() {
            assert_eq!(cue.index(), expected_idx);
        }
        assert_eq!(UiCue::Cursor.pack_id(), "audio/cues/0000_Sys_Cursor.wav");
        assert_eq!(UiCue::Confirm.pack_id(), "audio/cues/0001_ok_1.wav");
        assert_eq!(UiCue::Cancel.pack_id(), "audio/cues/0002_cancel.wav");
        assert_eq!(UiCue::CampOpen.pack_id(), "audio/cues/0003_camp_open.wav");
        assert_eq!(UiCue::CampClose.pack_id(), "audio/cues/0004_camp_close.wav");
        assert_eq!(UiCue::Page.pack_id(), "audio/cues/0005_page.wav");
        assert_eq!(UiCue::Error.pack_id(), "audio/cues/0008_error.wav");
        assert_eq!(
            UiCue::ConfigSwitch.pack_id(),
            "audio/cues/0028_Sys_Configue_Switch.wav"
        );

        assert!(validate_wav_header(&minimal_wav()).is_ok());
        assert!(validate_wav_header(&[]).is_err());
        assert!(validate_wav_header(&[0u8; 43]).is_err());

        let mut bad_riff = minimal_wav();
        bad_riff[0..4].copy_from_slice(b"OggS");
        assert!(validate_wav_header(&bad_riff).is_err());

        let mut bad_wave = minimal_wav();
        bad_wave[8..12].copy_from_slice(b"AVI ");
        assert!(validate_wav_header(&bad_wave).is_err());
    }
}
