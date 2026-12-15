//! Reading a source video's properties with ffprobe.

use serde::Serialize;
use serde_json::Value;
use std::path::Path;

use crate::args;
use crate::error::{Error, Result};
use crate::tools::{Tools, run_capture};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Container {
    Mp4,
    Mov,
    M4v,
}

impl Container {
    pub fn from_path(path: &Path) -> Option<Container> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "mp4" => Some(Container::Mp4),
            "mov" => Some(Container::Mov),
            "m4v" => Some(Container::M4v),
            _ => None,
        }
    }

    /// The ffmpeg muxer name.
    pub fn muxer(self) -> &'static str {
        match self {
            Container::Mov => "mov",
            Container::Mp4 | Container::M4v => "mp4",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Hdr {
    Sdr,
    Hlg,
    Pq,
    DolbyVision { profile: u8, compatibility: u8 },
}

impl Hdr {
    pub fn is_hdr(&self) -> bool {
        !matches!(self, Hdr::Sdr)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColorTags {
    pub primaries: Option<String>,
    pub transfer: Option<String>,
    pub matrix: Option<String>,
    pub range: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioStream {
    pub codec: String,
    pub channels: u32,
    pub bit_rate: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub container: Container,
    pub size: u64,
    pub duration: f64,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    /// Average frame rate.
    pub fps: f64,
    /// Highest frame rate the stream declares (r_frame_rate).
    pub max_fps: f64,
    pub variable_frame_rate: bool,
    pub bit_depth: u32,
    pub frame_count: Option<u64>,
    pub hdr: Hdr,
    pub color: ColorTags,
    pub rotation: i32,
    pub audio: Vec<AudioStream>,
    pub creation_time: Option<String>,
    pub has_location: bool,
    pub video_bit_rate: Option<u64>,
}

pub fn probe(tools: &Tools, path: &Path) -> Result<MediaInfo> {
    let probe_args = args![
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        path
    ];
    let json = run_capture(&tools.ffprobe, &probe_args, "Reading the video")?;
    let container = Container::from_path(path)
        .ok_or_else(|| Error::Probe("not an MP4, MOV or M4V file".into()))?;
    parse(&json, container)
}

/// Reads a file whose name doesn't say what it is (such as the in-progress
/// file), as `container`.
pub fn probe_as(tools: &Tools, path: &Path, container: Container) -> Result<MediaInfo> {
    let probe_args = args![
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        path
    ];
    let json = run_capture(&tools.ffprobe, &probe_args, "Reading the video")?;
    parse(&json, container)
}

pub fn parse(json: &str, container: Container) -> Result<MediaInfo> {
    let root: Value = serde_json::from_str(json).map_err(|e| Error::Probe(e.to_string()))?;
    let streams = root["streams"].as_array().cloned().unwrap_or_default();
    let format = &root["format"];

    let video = streams
        .iter()
        .find(|s| {
            s["codec_type"] == "video"
                && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0
        })
        .ok_or(Error::NoVideoStream)?;

    let fps = rate(video["avg_frame_rate"].as_str());
    let max_fps = rate(video["r_frame_rate"].as_str()).max(fps);
    let variable_frame_rate = fps > 0.0 && (max_fps - fps).abs() / fps > 0.01;

    let pix_fmt = video["pix_fmt"].as_str().unwrap_or("");
    let bit_depth = video["bits_per_raw_sample"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(if pix_fmt.contains("10") {
            10
        } else if pix_fmt.contains("12") {
            12
        } else {
            8
        });

    let color = ColorTags {
        primaries: tag_str(&video["color_primaries"]),
        transfer: tag_str(&video["color_transfer"]),
        matrix: tag_str(&video["color_space"]),
        range: tag_str(&video["color_range"]),
    };

    let side_data = video["side_data_list"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let dovi = side_data
        .iter()
        .find(|d| d["side_data_type"] == "DOVI configuration record");
    let rotation = side_data
        .iter()
        .find_map(|d| d["rotation"].as_f64())
        .map(|r| r.round() as i32)
        .or_else(|| {
            video["tags"]["rotate"]
                .as_str()
                .and_then(|r| r.parse::<i32>().ok())
                .map(|r| -r)
        })
        .unwrap_or(0);

    let hdr = if let Some(d) = dovi {
        Hdr::DolbyVision {
            profile: d["dv_profile"].as_u64().unwrap_or(0) as u8,
            compatibility: d["dv_bl_signal_compatibility_id"].as_u64().unwrap_or(0) as u8,
        }
    } else {
        match color.transfer.as_deref() {
            Some("arib-std-b67") => Hdr::Hlg,
            Some("smpte2084") => Hdr::Pq,
            _ => Hdr::Sdr,
        }
    };

    let audio = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .map(|s| AudioStream {
            codec: s["codec_name"].as_str().unwrap_or("unknown").to_string(),
            channels: s["channels"].as_u64().unwrap_or(2) as u32,
            bit_rate: num(&s["bit_rate"]),
        })
        .collect();

    let duration = num_f(&format["duration"])
        .or_else(|| num_f(&video["duration"]))
        .unwrap_or(0.0);
    let tags = &format["tags"];
    let creation_time = tags["com.apple.quicktime.creationdate"]
        .as_str()
        .or_else(|| tags["creation_time"].as_str())
        .map(str::to_string);
    let has_location = tags
        .as_object()
        .map(|t| t.keys().any(|k| k.contains("location")))
        .unwrap_or(false);

    Ok(MediaInfo {
        container,
        size: num(&format["size"]).unwrap_or(0),
        duration,
        codec: video["codec_name"]
            .as_str()
            .unwrap_or("unknown")
            .to_string(),
        width: video["width"].as_u64().unwrap_or(0) as u32,
        height: video["height"].as_u64().unwrap_or(0) as u32,
        fps,
        max_fps,
        variable_frame_rate,
        bit_depth,
        frame_count: num(&video["nb_frames"]),
        hdr,
        color,
        rotation,
        audio,
        creation_time,
        has_location,
        video_bit_rate: num(&video["bit_rate"]),
    })
}

fn rate(s: Option<&str>) -> f64 {
    let Some(s) = s else { return 0.0 };
    match s.split_once('/') {
        Some((n, d)) => {
            let n: f64 = n.parse().unwrap_or(0.0);
            let d: f64 = d.parse().unwrap_or(0.0);
            if d > 0.0 { n / d } else { 0.0 }
        }
        None => s.parse().unwrap_or(0.0),
    }
}

fn tag_str(v: &Value) -> Option<String> {
    v.as_str()
        .filter(|s| !s.is_empty() && *s != "unknown")
        .map(str::to_string)
}

fn num(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

fn num_f(v: &Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(video_extra: &str, format_tags: &str) -> String {
        format!(
            r#"{{
            "streams": [
                {{"codec_type": "video", "codec_name": "hevc", "width": 3840, "height": 2160,
                  "avg_frame_rate": "60/1", "r_frame_rate": "60/1", "pix_fmt": "yuv420p10le",
                  "nb_frames": "120", "bit_rate": "50000000", "disposition": {{"attached_pic": 0}}
                  {video_extra}}},
                {{"codec_type": "audio", "codec_name": "aac", "channels": 2, "bit_rate": "192000"}}
            ],
            "format": {{"size": "12345678", "duration": "2.000000", "tags": {{ {format_tags} }} }}
        }}"#
        )
    }

    #[test]
    fn reads_sdr_4k60() {
        let info = parse(&sample("", ""), Container::Mov).unwrap();
        assert_eq!((info.width, info.height), (3840, 2160));
        assert_eq!(info.fps, 60.0);
        assert!(!info.variable_frame_rate);
        assert_eq!(info.hdr, Hdr::Sdr);
        assert_eq!(info.bit_depth, 10);
        assert_eq!(info.size, 12_345_678);
        assert_eq!(info.audio[0].codec, "aac");
    }

    #[test]
    fn reads_hlg() {
        let info = parse(
            &sample(
                r#","color_transfer": "arib-std-b67", "color_primaries": "bt2020", "color_space": "bt2020nc""#,
                "",
            ),
            Container::Mov,
        )
        .unwrap();
        assert_eq!(info.hdr, Hdr::Hlg);
        assert_eq!(info.color.primaries.as_deref(), Some("bt2020"));
    }

    #[test]
    fn reads_dolby_vision_and_rotation() {
        let extra = r#","color_transfer": "arib-std-b67",
            "side_data_list": [
                {"side_data_type": "DOVI configuration record", "dv_profile": 8, "dv_bl_signal_compatibility_id": 4},
                {"side_data_type": "Display Matrix", "rotation": -90}
            ]"#;
        let info = parse(&sample(extra, ""), Container::Mov).unwrap();
        assert_eq!(
            info.hdr,
            Hdr::DolbyVision {
                profile: 8,
                compatibility: 4
            }
        );
        assert_eq!(info.rotation, -90);
    }

    #[test]
    fn detects_variable_frame_rate() {
        let json = sample("", "").replace(
            r#""avg_frame_rate": "60/1""#,
            r#""avg_frame_rate": "2400/49""#,
        );
        let info = parse(&json, Container::Mov).unwrap();
        assert!(info.variable_frame_rate);
        assert_eq!(info.max_fps, 60.0);
    }

    #[test]
    fn reads_apple_metadata() {
        let tags = r#""com.apple.quicktime.creationdate": "2024-05-01T10:00:00+0100",
            "com.apple.quicktime.location.ISO6709": "+51.5074-000.1278/""#;
        let info = parse(&sample("", tags), Container::Mov).unwrap();
        assert_eq!(
            info.creation_time.as_deref(),
            Some("2024-05-01T10:00:00+0100")
        );
        assert!(info.has_location);
    }

    #[test]
    fn rejects_audio_only_files() {
        let json = r#"{"streams": [{"codec_type": "audio", "codec_name": "aac"}], "format": {}}"#;
        assert!(matches!(
            parse(json, Container::Mp4),
            Err(Error::NoVideoStream)
        ));
    }
}
