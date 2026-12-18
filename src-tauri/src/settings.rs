//! Settings. Each window has its own copy; the last one changed is saved
//! and used for the next launch.

use crate::search::MinSaving;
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

/// The x265 preset: how hard the encoder works. The quality search hits the
/// same VMAF target whatever the preset, so faster presets don't look worse,
/// they make bigger files; slower ones make smaller files and take longer.
/// Past slow the files barely shrink: measured on a real iPhone clip,
/// veryslow took about 6× as long as slow for files no smaller at the same
/// VMAF (December 2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncoderSpeed {
    Ultrafast,
    Superfast,
    #[serde(alias = "veryFast")]
    Veryfast,
    Faster,
    #[default]
    Fast,
    Medium,
    Slow,
    Slower,
    #[serde(alias = "verySlow")]
    Veryslow,
    Placebo,
}

impl EncoderSpeed {
    pub fn preset(self) -> &'static str {
        match self {
            EncoderSpeed::Ultrafast => "ultrafast",
            EncoderSpeed::Superfast => "superfast",
            EncoderSpeed::Veryfast => "veryfast",
            EncoderSpeed::Faster => "faster",
            EncoderSpeed::Fast => "fast",
            EncoderSpeed::Medium => "medium",
            EncoderSpeed::Slow => "slow",
            EncoderSpeed::Slower => "slower",
            EncoderSpeed::Veryslow => "veryslow",
            EncoderSpeed::Placebo => "placebo",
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
    /// Use the custom thresholds below instead of `skip_below`.
    pub skip_custom: bool,
    /// Custom: skip when the predicted saving is below this percentage.
    pub custom_skip_percent: f64,
    /// Custom: skip when the predicted saving is below this many megabytes
    /// (1 MB = 1,000,000 bytes, as Finder counts).
    pub custom_skip_mb: f64,
    pub encoder_speed: EncoderSpeed,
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
            quality: Quality::Balanced,
            custom_vmaf: 95,
            skip_below: 10,
            skip_custom: false,
            custom_skip_percent: 10.0,
            custom_skip_mb: 0.0,
            encoder_speed: EncoderSpeed::default(),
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
        self.custom_skip_percent = if self.custom_skip_percent.is_finite() {
            self.custom_skip_percent.clamp(0.0, 100.0)
        } else {
            Settings::default().custom_skip_percent
        };
        self.custom_skip_mb = if self.custom_skip_mb.is_finite() {
            self.custom_skip_mb.clamp(0.0, 1_000_000.0)
        } else {
            0.0
        };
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

    /// The smallest saving worth encoding for.
    pub fn min_saving(&self) -> MinSaving {
        if self.skip_custom {
            MinSaving {
                percent: self.custom_skip_percent,
                bytes: (self.custom_skip_mb * 1_000_000.0).round() as u64,
            }
        } else {
            MinSaving::percent(self.skip_below as f64)
        }
    }

    /// What the pipeline needs, fixed when a video starts.
    pub fn resolve(&self) -> Resolved {
        Resolved {
            target_quality: self.target_vmaf(),
            min_saving: self.min_saving(),
            output: self.save_to,
            output_pattern: self.output_pattern.clone(),
            encoder_speed: self.encoder_speed,
        }
    }
}

/// The settings a video is compressed with.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub target_quality: u8,
    pub min_saving: MinSaving,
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
        assert_eq!(s.quality, Quality::Balanced);
        assert_eq!(s.target_vmaf(), 91);
        assert_eq!(s.skip_below, 10);
        assert_eq!(s.min_saving(), MinSaving::percent(10.0));
        assert_eq!(s.encoder_speed, EncoderSpeed::Fast);
        assert_eq!(s.resolve().encoder_speed.preset(), "fast");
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
        assert_eq!(s.encoder_speed, EncoderSpeed::Slow);
        let s: Settings = serde_json::from_str(r#"{"encoderSpeed": "veryslow"}"#).unwrap();
        assert_eq!(s.encoder_speed.preset(), "veryslow");
    }

    #[test]
    fn custom_skip_uses_both_thresholds() {
        let s = Settings {
            skip_custom: true,
            custom_skip_percent: 2.5,
            custom_skip_mb: 0.01,
            ..Settings::default()
        };
        assert_eq!(
            s.min_saving(),
            MinSaving {
                percent: 2.5,
                bytes: 10_000
            }
        );
        let s = Settings {
            custom_skip_percent: 250.0,
            custom_skip_mb: -3.0,
            ..s
        }
        .clamped();
        assert_eq!((s.custom_skip_percent, s.custom_skip_mb), (100.0, 0.0));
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
        assert_eq!(r.target_quality, 91);
        assert_eq!(r.encoder_speed.preset(), "fast");
        assert_eq!(r.min_saving, MinSaving::percent(10.0));
    }
}
