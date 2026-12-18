//! End-to-end pipeline tests on short generated clips. They need the
//! sidecars in `src-tauri/binaries/` (run `scripts/setup-sidecars.sh`) and
//! skip with a message when those are missing.
//!
//! Dolby Vision can't be generated with ffmpeg alone: set TAMP_DV_FIXTURE to
//! the path of a short iPhone Dolby Vision clip to include it.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tamp_lib::error::Result;
use tamp_lib::pipeline::{self, Context, Outcome, Reporter, SkipReason, Stage};
use tamp_lib::probe::{self, Hdr, MediaInfo};
use tamp_lib::search::{Estimate, MinSaving};
use tamp_lib::settings::{EncoderSpeed, OutputMode, Resolved};
use tamp_lib::tools::{Job, Tools};
use tamp_lib::{encode, tools};

// Test clips are made with encoders in Tamp's own ffmpeg build, which has
// no libx264 or libopus (Tamp only decodes those): mpeg4 stands in for a
// high-quality camera source and opus is ffmpeg's native encoder.

fn tools() -> Option<Tools> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries");
    let suffix = format!("-{}-apple-darwin", std::env::consts::ARCH);
    match Tools::in_dir(&dir, &suffix) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("SKIPPED: {e}");
            None
        }
    }
}

fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tamp-it-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ffmpeg(t: &Tools, args: &[&str]) {
    let status = Command::new(&t.ffmpeg)
        .args(["-hide_banner", "-v", "error", "-y"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "ffmpeg {args:?} failed");
}

fn ffprobe_json(t: &Tools, path: &Path, extra: &[&str]) -> Value {
    let out = Command::new(&t.ffprobe)
        .args(["-v", "error", "-print_format", "json"])
        .args(extra)
        .arg(path)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

/// Presentation timestamps of every video frame.
fn frame_times(t: &Tools, path: &Path) -> Vec<String> {
    let v = ffprobe_json(
        t,
        path,
        &["-select_streams", "v:0", "-show_entries", "packet=pts_time"],
    );
    let mut times: Vec<String> = v["packets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["pts_time"].as_str().map(str::to_string))
        .collect();
    times.sort_by(|a, b| {
        a.parse::<f64>()
            .unwrap()
            .total_cmp(&b.parse::<f64>().unwrap())
    });
    times
}

/// True if the `moov` atom comes before `mdat` (faststart).
fn is_faststart(path: &Path) -> bool {
    let data = std::fs::read(path).unwrap();
    let mut pos = 0usize;
    while pos + 8 <= data.len() {
        let size = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &data[pos + 4..pos + 8];
        if kind == b"moov" {
            return true;
        }
        if kind == b"mdat" {
            return false;
        }
        if size < 8 {
            return false;
        }
        pos += size;
    }
    false
}

#[derive(Default)]
struct Log {
    stages: Vec<Stage>,
    estimate: Option<Estimate>,
    notes: Vec<String>,
}

impl Reporter for Log {
    fn stage(&mut self, stage: Stage, _progress: f64) {
        if self.stages.last() != Some(&stage) {
            self.stages.push(stage);
        }
    }
    fn info(&mut self, _info: &MediaInfo) {}
    fn estimate(&mut self, e: &Estimate) {
        self.estimate = Some(*e);
    }
    fn note(&mut self, n: String) {
        self.notes.push(n);
    }
}

fn settings(target: u8, min_saving: u8, output: OutputMode) -> Resolved {
    Resolved {
        target_quality: target,
        min_saving: MinSaving::percent(min_saving as f64),
        output,
        output_pattern: tamp_lib::settings::DEFAULT_PATTERN.to_string(),
        encoder_speed: EncoderSpeed::Slow,
    }
}

fn no_trash(_: &Path) -> Result<()> {
    panic!("nothing should be trashed")
}

fn run(t: &Tools, dir: &Path, src: &Path, s: &Resolved) -> (Outcome, Log) {
    let job = Job::default();
    let ctx = Context {
        tools: t,
        job: &job,
        work_dir: dir.join("work"),
        trash: &no_trash,
    };
    let mut log = Log::default();
    let outcome = pipeline::run(&ctx, src, s, &mut log).expect("pipeline succeeds");
    (outcome, log)
}

/// A high-bitrate H.264 source so HEVC always saves space.
fn make_sdr(t: &Tools, path: &Path) {
    ffmpeg(
        t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=30:d=3",
            "-f",
            "lavfi",
            "-i",
            "sine=d=3",
            "-c:v",
            "mpeg4",
            "-q:v",
            "1",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-metadata",
            "creation_time=2024-05-01T10:00:00Z",
            "-metadata",
            "location=+51.5074-000.1278/",
            "-movflags",
            "+use_metadata_tags",
            path.with_extension("tmp.mov").to_str().unwrap(),
        ],
    );
    ffmpeg(
        t,
        &[
            "-display_rotation",
            "90",
            "-i",
            path.with_extension("tmp.mov").to_str().unwrap(),
            "-c",
            "copy",
            "-map_metadata",
            "0",
            "-movflags",
            "+use_metadata_tags",
            path.to_str().unwrap(),
        ],
    );
    std::fs::remove_file(path.with_extension("tmp.mov")).unwrap();
}

#[test]
fn sdr_end_to_end_follows_the_apple_rules() {
    let Some(t) = tools() else { return };
    let dir = work_dir("sdr");
    let src = dir.join("Clip.mov");
    make_sdr(&t, &src);
    let before = frame_times(&t, &src);

    let (outcome, log) = run(&t, &dir, &src, &settings(90, 1, OutputMode::NextToOriginal));
    let Outcome::Done {
        output,
        size,
        vmaf_low,
        ..
    } = outcome
    else {
        panic!("expected Done, got {outcome:?}");
    };
    assert_eq!(output, dir.join("Clip.tamp.mov"));
    assert!(src.exists(), "the original is kept");
    assert!(size < std::fs::metadata(&src).unwrap().len());
    assert!(vmaf_low > 80.0, "verified score {vmaf_low}");
    assert_eq!(
        log.stages,
        vec![
            Stage::Analysing,
            Stage::SearchingQuality,
            Stage::Encoding,
            Stage::Verifying
        ]
    );
    assert!(log.estimate.is_some());
    assert!(!encode::partial_path(&encode::output_path(&src)).exists());

    let info = probe::probe(&t, &output).unwrap();
    assert_eq!(info.codec, "hevc");
    assert_eq!(info.bit_depth, 10);
    assert_eq!(info.rotation, 90);
    assert_eq!(info.audio[0].codec, "aac");
    assert!(info.creation_time.is_some() && info.has_location);
    let v = ffprobe_json(&t, &output, &["-show_streams"]);
    assert_eq!(v["streams"][0]["codec_tag_string"], "hvc1");
    assert!(is_faststart(&output));
    assert_eq!(frame_times(&t, &output), before, "no trimming or retiming");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn variable_frame_rate_keeps_timestamps_and_converts_opus() {
    let Some(t) = tools() else { return };
    let dir = work_dir("vfr");
    let src = dir.join("Screen.mp4");
    // 30 fps for one second, then 15 fps for two.
    ffmpeg(
        &t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=30:d=3",
            "-f",
            "lavfi",
            "-i",
            "sine=d=3",
            "-vf",
            "select='lt(t\\,1)+not(mod(n\\,2))'",
            "-fps_mode",
            "vfr",
            "-c:v",
            "mpeg4",
            "-q:v",
            "1",
            "-c:a",
            "opus",
            "-strict",
            "-2",
            src.to_str().unwrap(),
        ],
    );
    let src_info = probe::probe(&t, &src).unwrap();
    assert!(src_info.variable_frame_rate, "fixture is VFR");
    let before = frame_times(&t, &src);

    let (outcome, _) = run(&t, &dir, &src, &settings(90, 1, OutputMode::NextToOriginal));
    let Outcome::Done { output, .. } = outcome else {
        panic!("expected Done, got {outcome:?}");
    };
    assert_eq!(output, dir.join("Screen.tamp.mp4"));
    let info = probe::probe(&t, &output).unwrap();
    assert_eq!(info.audio[0].codec, "aac", "Opus becomes AAC");
    assert_eq!(info.variable_frame_rate, src_info.variable_frame_rate);
    assert_eq!(frame_times(&t, &output), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hlg_stays_hlg() {
    let Some(t) = tools() else { return };
    let dir = work_dir("hlg");
    let src = dir.join("HLG.mov");
    ffmpeg(
        &t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=30:d=2",
            "-f",
            "lavfi",
            "-i",
            "sine=d=2",
            "-vf",
            "zscale=tin=bt709:pin=bt709:min=bt709:t=arib-std-b67:p=bt2020:m=bt2020nc:r=tv,format=yuv420p10le",
            "-color_primaries",
            "bt2020",
            "-color_trc",
            "arib-std-b67",
            "-colorspace",
            "bt2020nc",
            "-c:v",
            "libx265",
            "-x265-params",
            "log-level=error:qp=2:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc",
            "-c:a",
            "aac",
            "-shortest",
            "-tag:v",
            "hvc1",
            src.to_str().unwrap(),
        ],
    );
    assert_eq!(probe::probe(&t, &src).unwrap().hdr, Hdr::Hlg);

    let (outcome, _) = run(&t, &dir, &src, &settings(90, 1, OutputMode::NextToOriginal));
    let Outcome::Done { output, .. } = outcome else {
        panic!("expected Done, got {outcome:?}");
    };
    let info = probe::probe(&t, &output).unwrap();
    assert_eq!(info.hdr, Hdr::Hlg);
    assert_eq!(info.color.primaries.as_deref(), Some("bt2020"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn small_savings_are_skipped() {
    let Some(t) = tools() else { return };
    let dir = work_dir("skip");
    let src = dir.join("Tiny.mp4");
    ffmpeg(
        &t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=30:d=2",
            "-c:v",
            "libx265",
            "-x265-params",
            "log-level=error:crf=40",
            "-tag:v",
            "hvc1",
            src.to_str().unwrap(),
        ],
    );
    let (outcome, log) = run(
        &t,
        &dir,
        &src,
        &settings(95, 50, OutputMode::NextToOriginal),
    );
    assert!(
        matches!(
            outcome,
            Outcome::Skipped {
                reason: SkipReason::TooSmall { min_saving, .. }
            } if min_saving == MinSaving::percent(50.0)
        ),
        "got {outcome:?}"
    );
    assert!(log.estimate.unwrap().saving_percent < 50.0);
    assert!(!log.stages.contains(&Stage::Encoding));
    assert!(!dir.join("Tiny.tamp.mp4").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_saving_is_skipped_and_the_new_file_deleted() {
    let Some(t) = tools() else { return };
    let dir = work_dir("nosaving");
    let src = dir.join("Small.mp4");
    // Already tiny HEVC: reaching VMAF 99 needs a much bigger file.
    ffmpeg(
        &t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=30:d=2",
            "-c:v",
            "libx265",
            "-x265-params",
            "log-level=error:crf=40",
            "-tag:v",
            "hvc1",
            src.to_str().unwrap(),
        ],
    );
    // 0 means "Never skip", so the encode runs and the size check catches it.
    let (outcome, log) = run(&t, &dir, &src, &settings(99, 0, OutputMode::NextToOriginal));
    let Outcome::Skipped {
        reason: SkipReason::NoSaving { size, original },
    } = outcome
    else {
        panic!("expected Skipped (no saving), got {outcome:?}");
    };
    assert!(size >= original);
    assert!(log.stages.contains(&Stage::Verifying));
    assert!(!dir.join("Small.tamp.mp4").exists());
    assert!(!encode::partial_path(&encode::output_path(&src)).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn custom_pattern_saves_into_a_new_folder() {
    let Some(t) = tools() else { return };
    let dir = work_dir("custom");
    let src = dir.join("Clip.mov");
    make_sdr(&t, &src);
    let mut s = settings(90, 1, OutputMode::Custom);
    s.output_pattern = "{path}/Compressed/{filename}-small.{ext}".into();
    let (outcome, _) = run(&t, &dir, &src, &s);
    let Outcome::Done { output, .. } = outcome else {
        panic!("expected Done, got {outcome:?}");
    };
    assert_eq!(output, dir.join("Compressed/Clip-small.mov"));
    assert!(output.exists() && src.exists());
    assert!(!encode::partial_path(&output).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn replace_original_trashes_only_after_verifying() {
    let Some(t) = tools() else { return };
    let dir = work_dir("replace");
    let src = dir.join("Clip.mov");
    make_sdr(&t, &src);
    let original_size = std::fs::metadata(&src).unwrap().len();
    let trash_dir = dir.join("Trash");
    std::fs::create_dir_all(&trash_dir).unwrap();
    let trash = |p: &Path| -> Result<()> {
        // The verified output must exist before the original is trashed.
        assert!(encode::partial_path(p).exists());
        std::fs::rename(p, trash_dir.join(p.file_name().unwrap()))?;
        Ok(())
    };
    let job = Job::default();
    let ctx = Context {
        tools: &t,
        job: &job,
        work_dir: dir.join("work"),
        trash: &trash,
    };
    let outcome = pipeline::run(
        &ctx,
        &src,
        &settings(90, 1, OutputMode::ReplaceOriginal),
        &mut Log::default(),
    )
    .unwrap();
    let Outcome::Done {
        output,
        replaced_original,
        ..
    } = outcome
    else {
        panic!("expected Done");
    };
    assert!(replaced_original);
    assert_eq!(output, src);
    assert_eq!(probe::probe(&t, &src).unwrap().codec, "hevc");
    assert_eq!(
        std::fs::metadata(trash_dir.join("Clip.mov")).unwrap().len(),
        original_size
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn uhd_60_uses_level_5_1_and_the_4k_model() {
    let Some(t) = tools() else { return };
    let dir = work_dir("4k60");
    let src = dir.join("UHD.mp4");
    ffmpeg(
        &t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=3840x2160:r=60:d=0.5",
            "-c:v",
            "mpeg4",
            "-q:v",
            "2",
            src.to_str().unwrap(),
        ],
    );
    let info = probe::probe(&t, &src).unwrap();
    assert_eq!((info.width, info.height, info.fps), (3840, 2160, 60.0));
    assert_eq!(encode::vmaf_model(&info), "vmaf_4k_v0.6.1");
    assert!(encode::x265_params(&info).contains("level-idc=5.1"));

    // A quick encode with the real arguments, at a fast preset.
    let out = dir.join("UHD.tamp.mp4");
    let enc = encode::EncodeSettings {
        crf: 30.0,
        preset: "ultrafast",
    };
    tools::run_ffmpeg(
        &Job::default(),
        &t.ffmpeg,
        &encode::full_args(&info, &src, &enc, &out),
        "Encoding",
        Some(info.duration),
        &mut |_| {},
    )
    .unwrap();
    let v = ffprobe_json(&t, &out, &["-show_streams"]);
    assert_eq!(v["streams"][0]["codec_tag_string"], "hvc1");
    assert_eq!(
        v["streams"][0]["level"], 153,
        "level 5.1 is signalled as 153"
    );
    assert_eq!(v["streams"][0]["profile"], "Main 10");
    let _ = std::fs::remove_dir_all(&dir);
}

/// dovi_tool, used only to make the Dolby Vision test clip: from
/// TAMP_DOVI_TOOL, or where AGENTS.md's setup command installs it.
fn dovi_tool() -> Option<PathBuf> {
    let path = std::env::var_os("TAMP_DOVI_TOOL")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("target/dovi_tool/bin/dovi_tool")
        });
    path.is_file().then_some(path)
}

/// A clip like an iPhone's: HLG with Dolby Vision profile 8.4 metadata on
/// every frame. dovi_tool makes the metadata; ffmpeg muxes it as hvc1 with
/// a Dolby Vision configuration record, as an iPhone does.
fn make_dolby_vision(t: &Tools, dovi: &Path, dir: &Path, out: &Path) {
    let base = dir.join("base.hevc");
    let with_rpu = dir.join("dv.hevc");
    let rpu = dir.join("rpu.bin");
    let config = dir.join("dv.json");
    let hlg = "colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc";
    let vbv = "level-idc=51:vbv-maxrate=40000:vbv-bufsize=40000";
    ffmpeg(
        t,
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=640x360:r=30:d=2",
            "-vf",
            "zscale=tin=bt709:pin=bt709:min=bt709:t=arib-std-b67:p=bt2020:m=bt2020nc:r=tv,format=yuv420p10le",
            "-c:v",
            "libx265",
            "-x265-params",
            &format!("log-level=error:qp=2:{hlg}"),
            "-f",
            "hevc",
            base.to_str().unwrap(),
        ],
    );
    std::fs::write(
        &config,
        r#"{"cm_version":"V29","profile":"8.4","length":60,"level6":{"max_display_mastering_luminance":1000,"min_display_mastering_luminance":1,"max_content_light_level":1000,"max_frame_average_light_level":400}}"#,
    )
    .unwrap();
    let dovi_tool = |args: &[&str]| {
        let status = Command::new(dovi)
            .args(args)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "dovi_tool {args:?} failed");
    };
    dovi_tool(&[
        "generate",
        "-j",
        config.to_str().unwrap(),
        "-o",
        rpu.to_str().unwrap(),
    ]);
    dovi_tool(&[
        "inject-rpu",
        "-i",
        base.to_str().unwrap(),
        "--rpu-in",
        rpu.to_str().unwrap(),
        "-o",
        with_rpu.to_str().unwrap(),
    ]);
    ffmpeg(
        t,
        &[
            "-i",
            with_rpu.to_str().unwrap(),
            "-f",
            "lavfi",
            "-i",
            "sine=d=2",
            "-c:a",
            "aac",
            "-shortest",
            "-c:v",
            "libx265",
            "-dolbyvision",
            "1",
            "-x265-params",
            &format!("log-level=error:crf=1:{hlg}:{vbv}"),
            "-color_primaries",
            "bt2020",
            "-color_trc",
            "arib-std-b67",
            "-colorspace",
            "bt2020nc",
            "-tag:v",
            "hvc1",
            "-strict",
            "unofficial",
            out.to_str().unwrap(),
        ],
    );
}

/// Each frame's Dolby Vision metadata (RPU), extracted with dovi_tool.
fn rpus(t: &Tools, dovi: &Path, dir: &Path, video: &Path, name: &str) -> Vec<u8> {
    let hevc = dir.join(format!("{name}.hevc"));
    let rpu = dir.join(format!("{name}-rpu.bin"));
    ffmpeg(
        t,
        &[
            "-i",
            video.to_str().unwrap(),
            "-map",
            "0:v:0",
            "-c:v",
            "copy",
            "-bsf:v",
            "hevc_mp4toannexb",
            "-f",
            "hevc",
            hevc.to_str().unwrap(),
        ],
    );
    let status = Command::new(dovi)
        .args([
            "extract-rpu",
            "-i",
            hevc.to_str().unwrap(),
            "-o",
            rpu.to_str().unwrap(),
        ])
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "dovi_tool extract-rpu failed");
    std::fs::read(rpu).unwrap()
}

/// The Dolby Vision configuration record of the first video stream.
fn dovi_record(t: &Tools, path: &Path) -> Option<Value> {
    let v = ffprobe_json(t, path, &["-show_streams", "-select_streams", "v:0"]);
    v["streams"][0]["side_data_list"]
        .as_array()?
        .iter()
        .find(|d| d["side_data_type"] == "DOVI configuration record")
        .cloned()
}

#[test]
fn iphone_dolby_vision_is_kept() {
    let Some(t) = tools() else { return };
    let dir = work_dir("dv");
    let src = dir.join("DV.mov");
    if let Ok(fixture) = std::env::var("TAMP_DV_FIXTURE") {
        std::fs::copy(fixture, &src).unwrap();
    } else if let Some(dovi) = dovi_tool() {
        make_dolby_vision(&t, &dovi, &dir, &src);
    } else {
        eprintln!(
            "SKIPPED: needs dovi_tool to make a Dolby Vision clip (see AGENTS.md), or TAMP_DV_FIXTURE"
        );
        return;
    }
    let source = probe::probe(&t, &src).unwrap();
    assert!(matches!(
        source.hdr,
        Hdr::DolbyVision {
            profile: 8,
            compatibility: 4
        }
    ));

    let (outcome, log) = run(&t, &dir, &src, &settings(90, 1, OutputMode::NextToOriginal));
    let Outcome::Done { output, .. } = outcome else {
        panic!("expected Done, got {outcome:?} ({:?})", log.notes)
    };
    assert!(
        !log.notes.iter().any(|n| n.contains("Dolby Vision")),
        "no fallback note: {:?}",
        log.notes
    );
    let v = ffprobe_json(&t, &output, &["-show_streams", "-select_streams", "v:0"]);
    assert_eq!(v["streams"][0]["codec_tag_string"], "hvc1");
    assert_eq!(v["streams"][0]["color_transfer"], "arib-std-b67");
    let record = dovi_record(&t, &output).expect("Dolby Vision configuration record");
    assert_eq!(record["dv_profile"], 8);
    assert_eq!(record["dv_bl_signal_compatibility_id"], 4);
    // Every frame keeps its metadata: same frame count as the source...
    assert_eq!(frame_times(&t, &output).len(), frame_times(&t, &src).len());
    // ...and, read back with dovi_tool, the very same metadata.
    if let Some(dovi) = dovi_tool() {
        assert_eq!(
            rpus(&t, &dovi, &dir, &output, "out"),
            rpus(&t, &dovi, &dir, &src, "src"),
            "each frame's Dolby Vision metadata comes through unchanged"
        );
    }
    assert_eq!(
        probe::probe(&t, &output).unwrap().rotation,
        source.rotation,
        "rotation kept"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
