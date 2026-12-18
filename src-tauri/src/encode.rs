//! Building ffmpeg arguments that follow the Apple playback rules.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::args;
use crate::probe::{Container, Hdr, MediaInfo};
use crate::settings::OutputMode;

/// An HEVC level with its Main-tier VBV limits (kbit/s and kbit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub idc: &'static str,
    pub max_rate: u32,
    pub buf_size: u32,
}

/// (level, max luma picture size, max luma sample rate, max bit rate = max CPB, Main tier)
const LEVELS: &[(&str, u64, u64, u32)] = &[
    ("4", 2_228_224, 66_846_720, 12_000),
    ("4.1", 2_228_224, 133_693_440, 20_000),
    ("5", 8_912_896, 267_386_880, 25_000),
    ("5.1", 8_912_896, 534_773_760, 40_000),
    ("5.2", 8_912_896, 1_069_547_520, 60_000),
    ("6", 35_651_584, 1_069_547_520, 60_000),
    ("6.1", 35_651_584, 2_139_095_040, 120_000),
    ("6.2", 35_651_584, 4_278_190_080, 240_000),
];

/// The lowest level (4 or above) that fits the picture size and frame rate.
/// 4K60 lands on 5.1.
pub fn level_for(width: u32, height: u32, fps: f64) -> Level {
    let ps = width as u64 * height as u64;
    let sr = (ps as f64 * fps.max(1.0)).ceil() as u64;
    let &(idc, _, _, rate) = LEVELS
        .iter()
        .find(|(_, max_ps, max_sr, _)| ps <= *max_ps && sr <= *max_sr)
        .unwrap_or(LEVELS.last().expect("levels table is not empty"));
    Level {
        idc,
        max_rate: rate,
        buf_size: rate,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AudioPlan {
    None,
    Copy,
    Aac { bit_rate_k: u32 },
}

/// Copies audio unless Apple devices can't play the codec in this container.
pub fn audio_plan(info: &MediaInfo) -> AudioPlan {
    if info.audio.is_empty() {
        return AudioPlan::None;
    }
    let playable = info.audio.iter().all(|a| {
        matches!(a.codec.as_str(), "aac" | "alac" | "mp3" | "ac3" | "eac3")
            || (info.container == Container::Mov && a.codec.starts_with("pcm_"))
    });
    if playable {
        AudioPlan::Copy
    } else {
        let channels = info.audio.iter().map(|a| a.channels).max().unwrap_or(2);
        AudioPlan::Aac {
            bit_rate_k: if channels <= 2 { 256 } else { 448 },
        }
    }
}

/// Whether the output keeps the source's Dolby Vision. Profile 8 (8.1 HDR10,
/// 8.2 SDR and 8.4 HLG, which iPhones record) has a base layer that plays
/// on its own, so ffmpeg can re-encode it and carry each frame's metadata
/// (the RPU) across. Other profiles are saved as their base layer.
pub fn keeps_dolby_vision(info: &MediaInfo) -> bool {
    matches!(
        info.hdr,
        Hdr::DolbyVision {
            profile: 8,
            compatibility: 1 | 2 | 4
        }
    )
}

/// How the output's HDR is signalled. Dolby Vision is encoded as its HLG or
/// PQ base layer, with its metadata carried across when it's kept.
pub fn output_transfer(info: &MediaInfo) -> Option<&'static str> {
    match &info.hdr {
        Hdr::Sdr => None,
        Hdr::Hlg => Some("arib-std-b67"),
        Hdr::Pq => Some("smpte2084"),
        Hdr::DolbyVision { .. } => match info.color.transfer.as_deref() {
            Some("smpte2084") => Some("smpte2084"),
            _ => Some("arib-std-b67"),
        },
    }
}

pub struct EncodeSettings<'a> {
    pub crf: f32,
    pub preset: &'a str,
}

pub fn x265_params(info: &MediaInfo) -> String {
    let level = level_for(info.width, info.height, info.max_fps);
    let mut p = vec![
        "log-level=error".to_string(),
        "aq-mode=3".to_string(),
        format!("level-idc={}", level.idc),
        "no-high-tier=1".to_string(),
        format!("vbv-maxrate={}", level.max_rate),
        format!("vbv-bufsize={}", level.buf_size),
        "repeat-headers=1".to_string(),
    ];
    let transfer = output_transfer(info);
    let primaries = if transfer.is_some() {
        Some("bt2020")
    } else {
        info.color.primaries.as_deref()
    };
    let matrix = if transfer.is_some() {
        Some("bt2020nc")
    } else {
        info.color.matrix.as_deref()
    };
    if let Some(v) = primaries {
        p.push(format!("colorprim={v}"));
    }
    if let Some(v) = transfer.or(info.color.transfer.as_deref()) {
        p.push(format!("transfer={v}"));
    }
    if let Some(v) = matrix {
        p.push(format!("colormatrix={v}"));
    }
    p.push(format!(
        "range={}",
        if info.color.range.as_deref() == Some("pc") {
            "full"
        } else {
            "limited"
        }
    ));
    if transfer == Some("smpte2084") {
        p.push("hdr10=1".into());
        p.push("hdr10-opt=1".into());
    }
    p.join(":")
}

/// `dolby_vision` carries each frame's Dolby Vision metadata into the
/// encode; it's off for samples and for sources whose Dolby Vision isn't
/// kept, so nothing depends on libx265's automatic choice.
fn video_codec_args(info: &MediaInfo, enc: &EncodeSettings, dolby_vision: bool) -> Vec<OsString> {
    let mut a = args![
        "-c:v",
        "libx265",
        "-preset",
        enc.preset,
        "-crf",
        format!("{:.1}", enc.crf),
        "-pix_fmt",
        "yuv420p10le",
        "-profile:v",
        "main10",
        "-x265-params",
        x265_params(info),
        "-fps_mode",
        "passthrough",
        "-dolbyvision",
        if dolby_vision { "1" } else { "0" },
    ];
    if let Some(t) = output_transfer(info) {
        a.extend(args![
            "-color_primaries",
            "bt2020",
            "-color_trc",
            t,
            "-colorspace",
            "bt2020nc"
        ]);
    }
    a
}

/// Encodes `frames` frames starting at `start` seconds into a Matroska sample.
pub fn sample_args(
    info: &MediaInfo,
    src: &Path,
    start: f64,
    frames: u64,
    enc: &EncodeSettings,
    out: &Path,
) -> Vec<OsString> {
    let mut a = args![
        "-y",
        "-noautorotate",
        "-ss",
        format!("{start:.3}"),
        "-i",
        src,
        "-map",
        "0:v:0",
        "-an",
        "-sn",
        "-dn",
        "-frames:v",
        frames.to_string(),
    ];
    a.extend(video_codec_args(info, enc, false));
    a.extend(args!["-f", "matroska", out]);
    a
}

/// The full encode: video re-encoded, audio copied (or AAC), metadata and
/// rotation kept, +faststart, same container type as the source.
pub fn full_args(info: &MediaInfo, src: &Path, enc: &EncodeSettings, out: &Path) -> Vec<OsString> {
    let mut a = args![
        "-y",
        "-noautorotate",
        "-i",
        src,
        "-map",
        "0:v:0",
        "-map_metadata",
        "0",
        "-map_chapters",
        "0",
    ];
    let dolby_vision = keeps_dolby_vision(info);
    a.extend(video_codec_args(info, enc, dolby_vision));
    // Tagged hvc1 even with Dolby Vision, as iPhones save profile 8: the
    // base layer plays anywhere, and the Dolby Vision configuration record
    // (dvcC/dvvC) beside it tells Apple's players to use the metadata.
    // Writing that record needs "unofficial" (and, for .mov, Tamp's ffmpeg
    // patch).
    a.extend(args!["-tag:v", "hvc1"]);
    if dolby_vision {
        a.extend(args!["-strict", "unofficial"]);
    }
    match audio_plan(info) {
        AudioPlan::None => {}
        AudioPlan::Copy => a.extend(args!["-map", "0:a", "-c:a", "copy"]),
        AudioPlan::Aac { bit_rate_k } => a.extend(args![
            "-map",
            "0:a",
            "-c:a",
            "aac",
            "-b:a",
            format!("{bit_rate_k}k")
        ]),
    }
    let movflags = if info.container == Container::Mov {
        "+faststart+use_metadata_tags"
    } else {
        "+faststart"
    };
    a.extend(args![
        "-movflags",
        movflags,
        "-f",
        info.container.muxer(),
        out
    ]);
    a
}

/// Copies an encode with its Dolby Vision metadata removed: the fallback
/// when Dolby Vision didn't survive the encode.
pub fn strip_dolby_vision_args(info: &MediaInfo, encoded: &Path, out: &Path) -> Vec<OsString> {
    let movflags = if info.container == Container::Mov {
        "+faststart+use_metadata_tags"
    } else {
        "+faststart"
    };
    args![
        "-y",
        "-i",
        encoded,
        "-map",
        "0",
        "-map_metadata",
        "0",
        "-c",
        "copy",
        "-bsf:v",
        "dovi_rpu=strip=1",
        "-tag:v",
        "hvc1",
        "-movflags",
        movflags,
        "-f",
        info.container.muxer(),
        out,
    ]
}

/// Tone-maps HDR to SDR BT.709. Applied identically to the reference and the
/// encode before VMAF scoring.
const TONEMAP: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv";

pub fn vmaf_model(info: &MediaInfo) -> &'static str {
    if info.width as u64 * info.height as u64 > 2560 * 1440 {
        "vmaf_4k_v0.6.1"
    } else {
        "vmaf_v0.6.1"
    }
}

/// Scores `distorted` against the source, optionally from `start` for
/// `frames` frames, writing per-frame scores to `log` as JSON.
pub fn vmaf_args(
    info: &MediaInfo,
    distorted: &Path,
    src: &Path,
    range: Option<(f64, u64)>,
    log: &Path,
) -> Vec<OsString> {
    let prep = if info.hdr.is_hdr() {
        format!("{TONEMAP},format=yuv420p10le")
    } else {
        "format=yuv420p10le".to_string()
    };
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let log = log.to_string_lossy().replace('\'', "");
    // Frames are paired by position, not timestamp: the encode keeps every
    // frame, but its timestamps can round differently (a Matroska sample
    // stores milliseconds; 29.97 fps doesn't land on them), which paired
    // some frames with their neighbours. `shortest` stops at the encode's
    // last frame instead of repeating it against the rest of the original.
    let graph = format!(
        "[0:v]{prep},settb=1,setpts=N[d];[1:v]{prep},settb=1,setpts=N[r];\
         [d][r]libvmaf=model=version={}:log_fmt=json:log_path='{log}':n_threads={threads}:shortest=1",
        vmaf_model(info)
    );
    let mut a = args!["-noautorotate", "-i", distorted];
    if let Some((start, _)) = range {
        a.extend(args!["-ss", format!("{start:.3}")]);
    }
    a.extend(args!["-noautorotate", "-i", src, "-lavfi", graph]);
    if let Some((_, frames)) = range {
        a.extend(args!["-frames:v", frames.to_string()]);
    }
    a.extend(args!["-f", "null", "-"]);
    a
}

/// What a whole-video `vmaf_args` run's progress time counts up to. Its
/// frames are renumbered so that frame N is at N seconds, so this is the
/// number of frames (fps is the average, so variable frame rate fits too).
pub fn vmaf_progress_total(info: &MediaInfo) -> f64 {
    (info.duration * info.fps).max(1.0)
}

pub fn thumbnail_args(info: &MediaInfo, src: &Path, out: &Path) -> Vec<OsString> {
    let at = (info.duration * 0.1).min(5.0);
    let vf = if info.hdr.is_hdr() {
        format!("{TONEMAP},format=yuv420p,scale=320:-2")
    } else {
        "scale=320:-2".to_string()
    };
    args![
        "-y",
        "-v",
        "error",
        "-ss",
        format!("{at:.2}"),
        "-i",
        src,
        "-frames:v",
        "1",
        "-vf",
        vf,
        "-q:v",
        "4",
        out
    ]
}

/// `clip.mov` → `clip.tamp.mov`, next to the original.
pub fn output_path(src: &Path) -> PathBuf {
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let ext = src
        .extension()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    src.with_file_name(format!("{stem}.tamp.{ext}"))
}

/// Expands a Custom save pattern for `src`. `{path}` is the original's
/// folder, `{filename}` its name without the extension and `{ext}` its
/// extension. `~` is the home folder, and a relative result is taken from the
/// original's folder. Uses the platform's own path handling.
pub fn expand_pattern(pattern: &str, src: &Path) -> std::result::Result<PathBuf, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err("The path pattern is empty.".into());
    }
    let folder = src.parent().unwrap_or_else(|| Path::new(""));
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let ext = src
        .extension()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    // At the very start, {path} is the full folder. Anywhere else it nests
    // under what comes before it, so its leading slash (and on Windows its
    // drive letter) is left out: "/Out/{path}" → "/Out/Users/me/Videos".
    let full = folder.to_string_lossy().into_owned();
    let nested = folder
        .components()
        .filter_map(|c| match c {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(std::path::MAIN_SEPARATOR_STR);
    let text = pattern
        .split("{path}")
        .enumerate()
        .map(|(i, piece)| match i {
            0 => piece.to_string(),
            1 if pattern.starts_with("{path}") => format!("{full}{piece}"),
            _ => format!("{nested}{piece}"),
        })
        .collect::<String>()
        .replace("{filename}", &stem)
        .replace("{ext}", &ext);
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let expanded = match text.strip_prefix("~/").or(text.strip_prefix("~\\")) {
        Some(rest) => home()
            .map(|h| h.join(rest))
            .unwrap_or_else(|| PathBuf::from(&text)),
        None if text == "~" => home().unwrap_or_else(|| PathBuf::from(&text)),
        None => PathBuf::from(&text),
    };
    let path = if expanded.is_absolute() {
        expanded
    } else {
        folder.join(expanded)
    };
    if text.ends_with('/') || text.ends_with('\\') || path.file_name().is_none() {
        return Err("The path pattern needs a file name.".into());
    }
    if path == src {
        return Err("The path pattern points at the original file.".into());
    }
    Ok(path)
}

/// Where the compressed file goes for this setting.
pub fn target_path(
    src: &Path,
    output: OutputMode,
    pattern: &str,
) -> std::result::Result<PathBuf, String> {
    match output {
        OutputMode::NextToOriginal => Ok(output_path(src)),
        OutputMode::ReplaceOriginal => Ok(src.to_path_buf()),
        OutputMode::Custom => expand_pattern(pattern, src),
    }
}

/// `path` if nothing is there, otherwise the first free `name 2.rest`,
/// `name 3.rest`, … (the number goes before the first dot of the name).
pub fn free_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (head, tail) = match name.find('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name.as_str(), ""),
    };
    (2..)
        .map(|n| path.with_file_name(format!("{head} {n}{tail}")))
        .find(|p| !p.exists())
        .expect("an unused name exists")
}

/// The hidden file the encode writes to before it's verified.
pub fn partial_path(src: &Path) -> PathBuf {
    let name = src
        .file_name()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    src.with_file_name(format!(".{name}.tamp-partial"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::{AudioStream, ColorTags};

    fn info(width: u32, height: u32, fps: f64) -> MediaInfo {
        MediaInfo {
            container: Container::Mov,
            size: 1,
            duration: 10.0,
            codec: "h264".into(),
            width,
            height,
            fps,
            max_fps: fps,
            variable_frame_rate: false,
            bit_depth: 8,
            frame_count: None,
            hdr: Hdr::Sdr,
            color: ColorTags::default(),
            rotation: 0,
            audio: vec![AudioStream {
                codec: "aac".into(),
                channels: 2,
                bit_rate: None,
            }],
            creation_time: None,
            has_location: false,
            video_bit_rate: None,
        }
    }

    #[test]
    fn picks_levels() {
        assert_eq!(level_for(1920, 1080, 30.0).idc, "4");
        assert_eq!(level_for(1920, 1080, 60.0).idc, "4.1");
        assert_eq!(level_for(3840, 2160, 30.0).idc, "5");
        assert_eq!(level_for(3840, 2160, 60.0).idc, "5.1");
        assert_eq!(level_for(3840, 2160, 120.0).idc, "5.2");
        let l = level_for(3840, 2160, 60.0);
        assert_eq!((l.max_rate, l.buf_size), (40_000, 40_000));
    }

    #[test]
    fn copies_apple_audio_and_converts_the_rest() {
        let mut i = info(1920, 1080, 30.0);
        assert_eq!(audio_plan(&i), AudioPlan::Copy);
        i.audio[0].codec = "opus".into();
        assert_eq!(audio_plan(&i), AudioPlan::Aac { bit_rate_k: 256 });
        i.audio[0].codec = "pcm_s16le".into();
        assert_eq!(audio_plan(&i), AudioPlan::Copy);
        i.container = Container::Mp4;
        assert!(matches!(audio_plan(&i), AudioPlan::Aac { .. }));
        i.audio.clear();
        assert_eq!(audio_plan(&i), AudioPlan::None);
    }

    #[test]
    fn x265_params_follow_the_rules() {
        let mut i = info(3840, 2160, 60.0);
        let p = x265_params(&i);
        assert!(p.contains("aq-mode=3"));
        assert!(p.contains("level-idc=5.1"));
        assert!(p.contains("vbv-maxrate=40000"));
        assert!(!p.contains("tune"));
        i.hdr = Hdr::Hlg;
        let p = x265_params(&i);
        assert!(p.contains("transfer=arib-std-b67") && p.contains("colorprim=bt2020"));
    }

    #[test]
    fn vmaf_pairs_frames_by_position_and_stops_with_the_encode() {
        let i = info(1920, 1080, 29.97);
        let a: Vec<String> = vmaf_args(
            &i,
            Path::new("/w/s.mkv"),
            Path::new("/v/a.mov"),
            Some((12.0, 60)),
            Path::new("/w/v.json"),
        )
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
        let graph = &a[a.iter().position(|s| s == "-lavfi").unwrap() + 1];
        assert_eq!(graph.matches("settb=1,setpts=N").count(), 2);
        assert!(!graph.contains("PTS-STARTPTS"));
        assert!(graph.contains("shortest=1"));
    }

    #[test]
    fn full_encode_keeps_iphone_dolby_vision_only() {
        let args_for = |profile, compatibility| -> Vec<String> {
            let mut i = info(1920, 1080, 30.0);
            i.hdr = Hdr::DolbyVision {
                profile,
                compatibility,
            };
            let enc = EncodeSettings {
                crf: 23.5,
                preset: "slow",
            };
            full_args(&i, Path::new("/v/a.mov"), &enc, Path::new("/v/out"))
                .into_iter()
                .map(|s| s.to_string_lossy().into_owned())
                .collect()
        };
        let has = |a: &[String], pair: [&str; 2]| {
            a.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1])
        };
        let iphone = args_for(8, 4);
        assert!(has(&iphone, ["-dolbyvision", "1"]));
        assert!(has(&iphone, ["-tag:v", "hvc1"]));
        assert!(has(&iphone, ["-strict", "unofficial"]));
        assert!(has(&iphone, ["-color_trc", "arib-std-b67"]));
        // Profile 5 has no base layer that plays on its own.
        let p5 = args_for(5, 0);
        assert!(has(&p5, ["-dolbyvision", "0"]));
        assert!(has(&p5, ["-tag:v", "hvc1"]));
    }

    #[test]
    fn full_encode_tags_hvc1_and_keeps_metadata() {
        let i = info(1920, 1080, 30.0);
        let a: Vec<String> = full_args(
            &i,
            Path::new("/v/a.mov"),
            &EncodeSettings {
                crf: 23.5,
                preset: "slow",
            },
            Path::new("/v/out"),
        )
        .into_iter()
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
        let has = |pair: [&str; 2]| a.windows(2).any(|w| w[0] == pair[0] && w[1] == pair[1]);
        assert!(has(["-tag:v", "hvc1"]));
        assert!(has(["-crf", "23.5"]));
        assert!(has(["-preset", "slow"]));
        assert!(has(["-map_metadata", "0"]));
        assert!(has(["-fps_mode", "passthrough"]));
        assert!(has(["-movflags", "+faststart+use_metadata_tags"]));
        assert!(has(["-f", "mov"]));
        assert!(has(["-c:a", "copy"]));
        assert!(a.contains(&"-noautorotate".to_string()));
        assert!(!a.iter().any(|s| s == "-t" || s == "-r"));
    }

    #[test]
    fn uses_the_4k_model_for_4k() {
        assert_eq!(vmaf_model(&info(3840, 2160, 30.0)), "vmaf_4k_v0.6.1");
        assert_eq!(vmaf_model(&info(1920, 1080, 30.0)), "vmaf_v0.6.1");
    }

    #[test]
    fn expands_save_patterns() {
        let src = Path::new("/v/Holiday.MOV");
        assert_eq!(
            expand_pattern(crate::settings::DEFAULT_PATTERN, src).unwrap(),
            output_path(src),
            "the default matches Next to the original"
        );
        assert_eq!(
            expand_pattern("/out/{filename}-small.{ext}", src).unwrap(),
            PathBuf::from("/out/Holiday-small.MOV")
        );
        assert_eq!(
            expand_pattern("Compressed/{filename}.{ext}", src).unwrap(),
            PathBuf::from("/v/Compressed/Holiday.MOV"),
            "relative to the original's folder"
        );
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert_eq!(
            expand_pattern("~/Movies/{filename}.{ext}", src).unwrap(),
            home.join("Movies/Holiday.MOV")
        );
        assert_eq!(
            expand_pattern("/my-custom-folder/hevc-stuff/{path}/{filename}.{ext}", src).unwrap(),
            PathBuf::from("/my-custom-folder/hevc-stuff/v/Holiday.MOV"),
            "{{path}} after other folders drops its leading slash"
        );
        assert_eq!(
            expand_pattern("{path}/Small/{filename}.{ext}", src).unwrap(),
            PathBuf::from("/v/Small/Holiday.MOV"),
            "{{path}} at the start is the full folder"
        );
        assert!(expand_pattern("{path}/{filename}.{ext}", src).is_err());
        assert!(expand_pattern("  ", src).is_err());
        assert!(expand_pattern("/out/", src).is_err());
    }

    #[test]
    fn numbers_taken_paths() {
        let dir = std::env::temp_dir().join(format!("tamp-free-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("Clip.tamp.mov");
        assert_eq!(free_path(&first), first);
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(free_path(&first), dir.join("Clip 2.tamp.mov"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn names_outputs() {
        assert_eq!(
            output_path(Path::new("/v/Holiday.MOV")),
            PathBuf::from("/v/Holiday.tamp.MOV")
        );
        assert_eq!(
            partial_path(Path::new("/v/a.mp4")),
            PathBuf::from("/v/.a.mp4.tamp-partial")
        );
    }
}
