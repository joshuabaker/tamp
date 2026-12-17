//! Settings. Each window has its own copy; the last one changed is saved
//! and used for the next launch.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    Smallest,
    Balanced,
    VisuallyLossless,
    Archival,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputMode {
    NextToOriginal,
    ReplaceOriginal,
    /// Wherever `output_pattern` says.
    Custom,
}

/// The Custom save location's default: the same as "Next to the original".
pub const DEFAULT_PATTERN: &str = "{path}/{filename}.tamp.{ext}";
/// The default before 0.1.1. Settings saved with it move to the new default.
const OLD_DEFAULT_PATTERN: &str = "{path}/{filename}.hevc.{ext}";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderHandling {
    Ask,
    IncludeSubfolders,
    ThisFolderOnly,
}

/// The x265 preset. Not a user setting: Tamp always uses slow. Because the
/// quality search hits the same VMAF target whatever the preset, slower
/// presets don't make videos look better, only take longer; measured on a
/// real iPhone clip, veryslow took about 6× as long as slow for files no
/// smaller at the same VMAF (December 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncoderSpeed {
    Slow,
}

impl EncoderSpeed {
    pub fn preset(self) -> &'static str {
        match self {
            EncoderSpeed::Slow => "slow",
        }
    }
}

pub const CUSTOM_VMAF_MIN: u8 = 70;
pub const CUSTOM_VMAF_MAX: u8 = 99;
/// The "Skip small savings" choices, in percent. 0 means never skip.
pub const SKIP_CHOICES: [u8; 5] = [5, 10, 20, 30, 0];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub quality: Quality,
    /// VMAF target when `quality` is Custom, 70–99.
    pub custom_vmaf: u8,
    /// Skip a video when the predicted saving is below this percentage.
    /// 0 never skips (a file that isn't smaller is still skipped).
    pub skip_below: u8,
    pub save_to: OutputMode,
    /// Where Custom saves: `{path}` (the original's folder), `{filename}` (its
    /// name without the extension) and `{ext}` (its extension).
    pub output_pattern: String,
    pub subfolders: FolderHandling,
    /// Start compressing as soon as videos are added (no Compress button).
    pub start_automatically: bool,
    pub keep_awake: bool,
    pub notify: bool,
    /// Look for new versions at launch and once a day.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            quality: Quality::VisuallyLossless,
            custom_vmaf: 95,
            skip_below: 10,
            save_to: OutputMode::NextToOriginal,
            output_pattern: DEFAULT_PATTERN.to_string(),
            subfolders: FolderHandling::Ask,
            start_automatically: true,
            keep_awake: true,
            check_updates: true,
            // On only once macOS allows notifications: see
            // `Settings::defaults(notifications_allowed)`.
            notify: false,
        }
    }
}

impl Settings {
    /// The defaults, with "Notify when done" on only if notifications are
    /// already allowed. Used on first launch and by Reset to Defaults.
    pub fn defaults(notifications_allowed: bool) -> Self {
        Settings {
            notify: notifications_allowed,
            ..Settings::default()
        }
    }

    pub fn clamped(mut self) -> Self {
        self.custom_vmaf = self.custom_vmaf.clamp(CUSTOM_VMAF_MIN, CUSTOM_VMAF_MAX);
        if self.output_pattern.trim().is_empty() || self.output_pattern == OLD_DEFAULT_PATTERN {
            self.output_pattern = DEFAULT_PATTERN.to_string();
        }
        if !SKIP_CHOICES.contains(&self.skip_below) {
            self.skip_below = Settings::default().skip_below;
        }
        self
    }

    /// The VMAF score the quality search aims for.
    pub fn target_vmaf(&self) -> u8 {
        match self.quality {
            Quality::Smallest => 85,
            Quality::Balanced => 91,
            Quality::VisuallyLossless => 95,
            Quality::Archival => 98,
            Quality::Custom => self.custom_vmaf,
        }
    }

    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default()
            .clamped()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).expect("settings serialise");
        std::fs::write(path, text)
    }

    /// What the pipeline needs, fixed when a video starts.
    pub fn resolve(&self) -> Resolved {
        Resolved {
            target_quality: self.target_vmaf(),
            min_saving: self.skip_below,
            output: self.save_to,
            output_pattern: self.output_pattern.clone(),
            encoder_speed: EncoderSpeed::Slow,
        }
    }
}

/// The settings a video is compressed with.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub target_quality: u8,
    /// 0 never skips small savings.
    pub min_saving: u8,
    pub output: OutputMode,
    pub output_pattern: String,
    pub encoder_speed: EncoderSpeed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_design() {
        let s = Settings::default();
        assert_eq!(s.quality, Quality::VisuallyLossless);
        assert_eq!(s.target_vmaf(), 95);
        assert_eq!(s.skip_below, 10);
        assert_eq!(s.save_to, OutputMode::NextToOriginal);
        assert_eq!(s.subfolders, FolderHandling::Ask);
        assert!(s.keep_awake);
        assert!(!s.notify, "off until notifications are known to be allowed");
        assert!(Settings::defaults(true).notify);
        assert!(!Settings::defaults(false).notify);
    }

    #[test]
    fn quality_maps_to_vmaf() {
        let at = |quality| {
            Settings {
                quality,
                custom_vmaf: 72,
                ..Settings::default()
            }
            .target_vmaf()
        };
        assert_eq!(at(Quality::Smallest), 85);
        assert_eq!(at(Quality::Balanced), 91);
        assert_eq!(at(Quality::VisuallyLossless), 95);
        assert_eq!(at(Quality::Archival), 98);
        assert_eq!(at(Quality::Custom), 72);
    }

    #[test]
    fn values_snap_to_their_limits() {
        let s = Settings {
            custom_vmaf: 120,
            skip_below: 7,
            ..Settings::default()
        }
        .clamped();
        assert_eq!((s.custom_vmaf, s.skip_below), (99, 10));
        let s = Settings {
            custom_vmaf: 3,
            skip_below: 0,
            ..Settings::default()
        }
        .clamped();
        assert_eq!((s.custom_vmaf, s.skip_below), (70, 0));
    }

    #[test]
    fn old_or_partial_files_fall_back_to_defaults() {
        let s: Settings =
            serde_json::from_str(r#"{"quality": "balanced", "encoderSpeed": "slow"}"#).unwrap();
        assert_eq!(s.quality, Quality::Balanced);
        assert_eq!(s.skip_below, 10);
    }

    #[test]
    fn the_old_default_name_moves_to_the_new_one() {
        let old = Settings {
            output_pattern: "{path}/{filename}.hevc.{ext}".into(),
            ..Settings::default()
        };
        assert_eq!(old.clamped().output_pattern, DEFAULT_PATTERN);
        let custom = Settings {
            output_pattern: "/Out/{filename}.hevc.{ext}".into(),
            ..Settings::default()
        };
        assert_eq!(
            custom.clamped().output_pattern,
            "/Out/{filename}.hevc.{ext}"
        );
    }

    #[test]
    fn resolves_for_the_pipeline() {
        let r = Settings::default().resolve();
        assert_eq!(r.target_quality, 95);
        assert_eq!(r.encoder_speed.preset(), "slow");
    }
}
