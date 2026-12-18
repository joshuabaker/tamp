//! The per-file pipeline: probe, quality search, skip check, encode, verify.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::encode::{self, AudioPlan, EncodeSettings};
use crate::error::{Error, Result};
use crate::probe::{self, Hdr, MediaInfo};
use crate::search::{self, Attempt, Estimate, MinSaving};
use crate::settings::{OutputMode, Resolved};
use crate::tools::{Job, Tools, run_ffmpeg};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Analysing,
    SearchingQuality,
    Encoding,
    Verifying,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum Outcome {
    Done {
        output: PathBuf,
        size: u64,
        saving_percent: f64,
        vmaf_low: f64,
        vmaf_mean: f64,
        crf: f32,
        replaced_original: bool,
    },
    Skipped {
        reason: SkipReason,
    },
}

/// Why a video was left alone. Both show as "Skipped".
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum SkipReason {
    /// The predicted saving was below the minimum.
    TooSmall {
        saving_percent: f64,
        /// Bytes the new file would have saved.
        saved: u64,
        min_saving: MinSaving,
    },
    /// The encoded file wasn't smaller than the original, so it was deleted.
    NoSaving { size: u64, original: u64 },
    /// A file is already where the new one would go, so nothing was done.
    OutputExists { path: PathBuf },
}

/// The file already where the new one would go, if any. Replacing the
/// original has no separate output; `except` is a file Tamp may replace
/// (Redo's earlier output).
pub fn existing_output(src: &Path, settings: &Resolved, except: Option<&Path>) -> Option<PathBuf> {
    if settings.output == OutputMode::ReplaceOriginal {
        return None;
    }
    let target = encode::target_path(src, settings.output, &settings.output_pattern).ok()?;
    (target.exists() && except != Some(target.as_path())).then_some(target)
}

/// How long work takes on this Mac, in wall-clock seconds per second of
/// video, measured on the samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rates {
    pub encode: f64,
    pub score: f64,
}

/// Receives progress from the pipeline.
pub trait Reporter {
    fn stage(&mut self, stage: Stage, progress: f64);
    fn info(&mut self, info: &MediaInfo);
    fn estimate(&mut self, estimate: &Estimate);
    fn note(&mut self, note: String);
    /// Called as each CRF attempt starts (1-based) during the search.
    fn attempt(&mut self, _number: usize, _max: usize) {}
    /// Speeds measured on the samples, for time estimates.
    fn rates(&mut self, _rates: Rates) {}
}

pub struct Context<'a> {
    pub tools: &'a Tools,
    pub job: &'a Job,
    /// Scratch folder for samples and logs. Removed afterwards.
    pub work_dir: PathBuf,
    /// Moves a file to the Trash.
    pub trash: &'a dyn Fn(&Path) -> Result<()>,
}

pub fn run(
    ctx: &Context,
    src: &Path,
    settings: &Resolved,
    rep: &mut dyn Reporter,
) -> Result<Outcome> {
    std::fs::create_dir_all(&ctx.work_dir)?;
    let target = encode::target_path(src, settings.output, &settings.output_pattern)
        .map_err(Error::Destination)?;
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| Error::Destination(e.to_string()))?;
    }
    // Written beside the destination, so the final rename stays on one drive.
    let partial = encode::partial_path(&target);
    let result = run_inner(ctx, src, settings, &target, &partial, rep);
    let _ = std::fs::remove_dir_all(&ctx.work_dir);
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

fn run_inner(
    ctx: &Context,
    src: &Path,
    settings: &Resolved,
    destination: &Path,
    partial: &Path,
    rep: &mut dyn Reporter,
) -> Result<Outcome> {
    // 1. Probe.
    rep.stage(Stage::Analysing, 0.0);
    let info = probe::probe(ctx.tools, src)?;
    rep.info(&info);
    if let Hdr::DolbyVision { profile, .. } = info.hdr
        && !encode::keeps_dolby_vision(&info)
    {
        rep.note(format!(
            "Dolby Vision profile {profile} can't be kept, so it was saved as {}.",
            dolby_vision_base(&info)
        ));
    }
    rep.stage(Stage::Analysing, 1.0);

    // 2. Quality search on samples.
    let target = settings.target_quality as f64;
    let preset = settings.encoder_speed.preset();
    let samples = search::plan_samples(info.duration, info.fps);
    let sample_seconds: f64 = samples.iter().map(|s| s.seconds).sum();
    let mut attempts: Vec<Attempt> = Vec::new();
    rep.stage(Stage::SearchingQuality, 0.0);
    while let Some(crf) = search::next_crf(&attempts, target) {
        let step = attempts.len();
        rep.attempt(step + 1, search::MAX_STEPS);
        let mut scores = Vec::new();
        let mut bytes = 0u64;
        let (mut encode_time, mut score_time) = (0.0f64, 0.0f64);
        for (i, sample) in samples.iter().enumerate() {
            let base = (step as f64 + i as f64 / samples.len() as f64) / search::MAX_STEPS as f64;
            let span = 1.0 / (samples.len() as f64 * search::MAX_STEPS as f64);
            let out = ctx.work_dir.join(format!("sample-{i}.mkv"));
            let enc = EncodeSettings { crf, preset };
            let started = Instant::now();
            run_ffmpeg(
                ctx.job,
                &ctx.tools.ffmpeg,
                &encode::sample_args(&info, src, sample.start, sample.frames, &enc, &out),
                "Encoding a sample",
                Some(sample.seconds),
                &mut |p| rep.stage(Stage::SearchingQuality, base + span * 0.8 * p),
            )?;
            encode_time += started.elapsed().as_secs_f64();
            bytes += std::fs::metadata(&out)?.len();
            let started = Instant::now();
            let log = ctx.work_dir.join(format!("vmaf-{i}.json"));
            run_ffmpeg(
                ctx.job,
                &ctx.tools.ffmpeg,
                &encode::vmaf_args(&info, &out, src, Some((sample.start, sample.frames)), &log),
                "Scoring a sample",
                None,
                &mut |_| {},
            )?;
            score_time += started.elapsed().as_secs_f64();
            scores.extend(search::parse_vmaf_log(&std::fs::read_to_string(&log)?)?);
            rep.stage(Stage::SearchingQuality, base + span);
        }
        rep.rates(Rates {
            encode: encode_time / sample_seconds.max(0.001),
            score: score_time / sample_seconds.max(0.001),
        });
        attempts.push(Attempt {
            crf,
            score: search::percentile(&scores, search::PERCENTILE),
            bytes_per_second: bytes as f64 / sample_seconds.max(0.001),
        });
        // Stop as soon as no attempt to come could make it worth encoding.
        if let Some(best_possible) = search::hopeless(
            &attempts,
            target,
            info.duration,
            audio_bytes(&info),
            info.size,
            settings.min_saving,
        ) {
            if ctx.job.is_cancelled() {
                return Err(Error::Cancelled);
            }
            rep.estimate(&best_possible);
            return Ok(Outcome::Skipped {
                reason: SkipReason::TooSmall {
                    saving_percent: best_possible.saving_percent,
                    saved: info.size.saturating_sub(best_possible.size),
                    min_saving: settings.min_saving,
                },
            });
        }
    }
    let chosen = search::best(&attempts, target).ok_or(Error::Tool {
        step: "Searching quality",
        detail: "no samples were scored".into(),
    })?;

    // 3. Skip check.
    let est = search::estimate(chosen, target, info.duration, audio_bytes(&info), info.size);
    rep.estimate(&est);
    if !est.met_target {
        rep.note(format!(
            "Even the highest quality setting scored {:.1}, below the target of {}.",
            est.score, settings.target_quality
        ));
    }
    if ctx.job.is_cancelled() {
        return Err(Error::Cancelled);
    }
    if !settings.min_saving.is_off() && search::should_skip(&est, info.size, settings.min_saving) {
        return Ok(Outcome::Skipped {
            reason: SkipReason::TooSmall {
                saving_percent: est.saving_percent,
                saved: info.size.saturating_sub(est.size),
                min_saving: settings.min_saving,
            },
        });
    }

    // 4. Full encode.
    rep.stage(Stage::Encoding, 0.0);
    let enc = EncodeSettings {
        crf: chosen.crf,
        preset,
    };
    run_ffmpeg(
        ctx.job,
        &ctx.tools.ffmpeg,
        &encode::full_args(&info, src, &enc, partial),
        "Encoding",
        Some(info.duration),
        &mut |p| rep.stage(Stage::Encoding, p),
    )?;
    if encode::keeps_dolby_vision(&info) {
        keep_dolby_vision_or_fall_back(ctx, &info, partial, rep)?;
    }

    // 5. Verify the whole output.
    rep.stage(Stage::Verifying, 0.0);
    let log = ctx.work_dir.join("vmaf-full.json");
    run_ffmpeg(
        ctx.job,
        &ctx.tools.ffmpeg,
        &encode::vmaf_args(&info, partial, src, None, &log),
        "Verifying",
        // Scoring renumbers frames as seconds (`setpts=N`), so ffmpeg's
        // progress time is a frame count: measure it against the frames.
        Some(encode::vmaf_progress_total(&info)),
        &mut |p| rep.stage(Stage::Verifying, p),
    )?;
    let scores = search::parse_vmaf_log(&std::fs::read_to_string(&log)?)?;
    let vmaf_low = search::percentile(&scores, search::PERCENTILE);
    let vmaf_mean = search::mean(&scores);
    let size = std::fs::metadata(partial)?.len();
    // Cancelled after verifying finished: nothing is put in place.
    if ctx.job.is_cancelled() {
        let _ = std::fs::remove_file(partial);
        return Err(Error::Cancelled);
    }
    if size >= info.size {
        std::fs::remove_file(partial)?;
        return Ok(Outcome::Skipped {
            reason: SkipReason::NoSaving {
                size,
                original: info.size,
            },
        });
    }

    // 6. Put the verified file in place.
    let (output, replaced_original) = match settings.output {
        OutputMode::NextToOriginal | OutputMode::Custom => {
            // The target is only taken during a Redo; the queue swaps it in.
            let out = encode::free_path(destination);
            std::fs::rename(partial, &out)?;
            (out, false)
        }
        OutputMode::ReplaceOriginal => match (ctx.trash)(src) {
            Ok(()) => {
                std::fs::rename(partial, src)?;
                (src.to_path_buf(), true)
            }
            Err(err) => {
                let out = encode::free_path(&encode::output_path(src));
                std::fs::rename(partial, &out)?;
                rep.note(format!("{err} Saved next to it instead."));
                (out, false)
            }
        },
    };
    rep.stage(Stage::Verifying, 1.0);
    Ok(Outcome::Done {
        output,
        size,
        saving_percent: search::saving_percent(info.size, size),
        vmaf_low,
        vmaf_mean,
        crf: chosen.crf,
        replaced_original,
    })
}

/// What a Dolby Vision source is saved as when its Dolby Vision isn't kept.
fn dolby_vision_base(info: &MediaInfo) -> &'static str {
    if encode::output_transfer(info) == Some("smpte2084") {
        "HDR10"
    } else {
        "HLG"
    }
}

/// Checks that the encode kept Dolby Vision. If it didn't, the metadata is
/// stripped and the file retagged hvc1, so it plays as plain HLG (or HDR10),
/// and the video's details say why.
fn keep_dolby_vision_or_fall_back(
    ctx: &Context,
    info: &MediaInfo,
    partial: &Path,
    rep: &mut dyn Reporter,
) -> Result<()> {
    let kept = probe::probe_as(ctx.tools, partial, info.container)
        .is_ok_and(|out| matches!(out.hdr, Hdr::DolbyVision { .. }));
    if kept {
        return Ok(());
    }
    // Beside the in-progress file, so the rename below stays on one volume.
    let mut stripped = partial.as_os_str().to_owned();
    stripped.push("-stripped");
    let stripped = PathBuf::from(stripped);
    run_ffmpeg(
        ctx.job,
        &ctx.tools.ffmpeg,
        &encode::strip_dolby_vision_args(info, partial, &stripped),
        "Encoding",
        None,
        &mut |_| {},
    )?;
    std::fs::rename(&stripped, partial)?;
    rep.note(format!(
        "Dolby Vision couldn't be kept, so it was saved as {}.",
        dolby_vision_base(info)
    ));
    Ok(())
}

/// Bytes the audio will take in the output.
fn audio_bytes(info: &MediaInfo) -> u64 {
    let seconds = info.duration.max(0.0);
    match encode::audio_plan(info) {
        AudioPlan::None => 0,
        AudioPlan::Copy => info
            .audio
            .iter()
            .map(|a| (a.bit_rate.unwrap_or(192_000) as f64 / 8.0 * seconds) as u64)
            .sum(),
        AudioPlan::Aac { bit_rate_k } => {
            (bit_rate_k as f64 * 1000.0 / 8.0 * seconds) as u64 * info.audio.len() as u64
        }
    }
}

/// Grabs a frame for the queue's thumbnail.
pub fn thumbnail(tools: &Tools, info: &MediaInfo, src: &Path, out: &Path) -> Result<()> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let job = Job::default();
    run_ffmpeg(
        &job,
        &tools.ffmpeg,
        &encode::thumbnail_args(info, src, out),
        "Making a thumbnail",
        None,
        &mut |_| {},
    )
}
