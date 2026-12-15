//! The CRF search: sample placement, VMAF percentiles and the interpolated
//! binary search. Everything here is pure so it can be unit-tested quickly.

use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};

pub const MIN_CRF: f32 = 8.0;
pub const MAX_CRF: f32 = 40.0;
pub const MAX_STEPS: usize = 7;
/// The search stops once the passing and failing CRFs are this close.
pub const PRECISION: f32 = 0.5;
/// The low percentile of per-frame VMAF scores the target applies to.
pub const PERCENTILE: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub start: f64,
    pub frames: u64,
    pub seconds: f64,
}

/// Places 3–5 short samples evenly through the video (one sample covering
/// the whole thing for very short clips).
pub fn plan_samples(duration: f64, fps: f64) -> Vec<Sample> {
    let fps = if fps > 0.0 { fps } else { 30.0 };
    if duration <= 12.0 {
        let seconds = duration.max(0.1);
        return vec![Sample {
            start: 0.0,
            frames: ((seconds * fps).floor() as u64).max(1),
            seconds,
        }];
    }
    let count = if duration < 120.0 {
        3
    } else if duration < 600.0 {
        4
    } else {
        5
    };
    let seconds = 3.0;
    let frames = (seconds * fps).round() as u64;
    (0..count)
        .map(|i| {
            let centre = duration * (i as f64 + 0.5) / count as f64;
            Sample {
                start: (centre - seconds / 2.0).clamp(0.0, (duration - seconds).max(0.0)),
                frames,
                seconds,
            }
        })
        .collect()
}

/// Reads per-frame VMAF scores from libvmaf's JSON log.
pub fn parse_vmaf_log(json: &str) -> Result<Vec<f64>> {
    let root: Value = serde_json::from_str(json).map_err(|e| Error::BadVmafLog(e.to_string()))?;
    let frames = root["frames"]
        .as_array()
        .ok_or_else(|| Error::BadVmafLog("no frames".into()))?;
    let scores: Vec<f64> = frames
        .iter()
        .filter_map(|f| f["metrics"]["vmaf"].as_f64())
        .collect();
    if scores.is_empty() {
        return Err(Error::BadVmafLog("no scores".into()));
    }
    Ok(scores)
}

/// Linear-interpolated percentile (0–100) of `scores`.
pub fn percentile(scores: &[f64], p: f64) -> f64 {
    if scores.is_empty() {
        return 0.0;
    }
    let mut sorted = scores.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let rank = (p / 100.0).clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    sorted[lo] + (sorted[hi] - sorted[lo]) * (rank - lo as f64)
}

pub fn mean(scores: &[f64]) -> f64 {
    if scores.is_empty() {
        0.0
    } else {
        scores.iter().sum::<f64>() / scores.len() as f64
    }
}

/// One tried CRF: its score at the target percentile and the video bytes per
/// second it produced.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub crf: f32,
    pub score: f64,
    pub bytes_per_second: f64,
}

/// Where to start: higher targets need lower CRFs.
pub fn first_crf(target: f64) -> f32 {
    round_half((22.0 + (95.0 - target) * 0.6) as f32).clamp(MIN_CRF, MAX_CRF)
}

fn round_half(x: f32) -> f32 {
    (x * 2.0).round() / 2.0
}

/// The next CRF to try, or `None` when the search is done.
///
/// Brackets the target between the highest passing CRF and the lowest
/// failing one, then interpolates linearly between their scores.
pub fn next_crf(attempts: &[Attempt], target: f64) -> Option<f32> {
    if attempts.is_empty() {
        return Some(first_crf(target));
    }
    if attempts.len() >= MAX_STEPS {
        return None;
    }
    let tried = |crf: f32| attempts.iter().any(|a| (a.crf - crf).abs() < 0.01);
    let pass = attempts
        .iter()
        .filter(|a| a.score >= target)
        .max_by(|a, b| a.crf.total_cmp(&b.crf));
    let fail = attempts
        .iter()
        .filter(|a| a.score < target)
        .min_by(|a, b| a.crf.total_cmp(&b.crf));

    let next = match (pass, fail) {
        (Some(p), None) => {
            if p.crf >= MAX_CRF {
                return None;
            }
            (p.crf + 6.0).min(MAX_CRF)
        }
        (None, Some(f)) => {
            if f.crf <= MIN_CRF {
                return None;
            }
            (f.crf - 6.0).max(MIN_CRF)
        }
        (Some(p), Some(f)) => {
            if f.crf - p.crf <= PRECISION {
                return None;
            }
            let span = p.score - f.score;
            let t = if span > 0.0 {
                ((p.score - target) / span) as f32
            } else {
                0.5
            };
            let guess = round_half(p.crf + t * (f.crf - p.crf));
            guess.clamp(p.crf + PRECISION, f.crf - PRECISION)
        }
        (None, None) => unreachable!("attempts is not empty"),
    };
    let next = round_half(next);
    if tried(next) { None } else { Some(next) }
}

/// The attempt to encode with: the highest CRF that met the target, or the
/// best-scoring one if none did.
pub fn best(attempts: &[Attempt], target: f64) -> Option<Attempt> {
    attempts
        .iter()
        .filter(|a| a.score >= target)
        .max_by(|a, b| a.crf.total_cmp(&b.crf))
        .or_else(|| attempts.iter().max_by(|a, b| a.score.total_cmp(&b.score)))
        .copied()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub crf: f32,
    pub score: f64,
    pub met_target: bool,
    pub size: u64,
    pub saving_percent: f64,
}

/// Predicts the output size from the chosen attempt plus the audio and a
/// small container overhead.
pub fn estimate(
    chosen: Attempt,
    target: f64,
    duration: f64,
    audio_bytes: u64,
    original: u64,
) -> Estimate {
    let video = chosen.bytes_per_second * duration;
    let size = ((video + audio_bytes as f64) * 1.005).round() as u64;
    Estimate {
        crf: chosen.crf,
        score: chosen.score,
        met_target: chosen.score >= target,
        size,
        saving_percent: saving_percent(original, size),
    }
}

pub fn saving_percent(original: u64, new: u64) -> f64 {
    if original == 0 {
        return 0.0;
    }
    (original as f64 - new as f64) / original as f64 * 100.0
}

/// True when the predicted saving is too small to be worth encoding.
pub fn should_skip(estimate: &Estimate, min_saving: u8) -> bool {
    estimate.saving_percent < min_saving as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attempt(crf: f32, score: f64) -> Attempt {
        Attempt {
            crf,
            score,
            bytes_per_second: 1.0,
        }
    }

    /// A fake encoder whose score falls linearly with CRF.
    fn simulate(target: f64, score_at: impl Fn(f32) -> f64) -> Vec<Attempt> {
        let mut attempts = Vec::new();
        while let Some(crf) = next_crf(&attempts, target) {
            attempts.push(attempt(crf, score_at(crf)));
        }
        attempts
    }

    #[test]
    fn percentile_interpolates() {
        let scores: Vec<f64> = (0..=100).map(f64::from).collect();
        assert_eq!(percentile(&scores, 5.0), 5.0);
        assert_eq!(percentile(&[90.0, 100.0], 50.0), 95.0);
        assert_eq!(percentile(&[42.0], 5.0), 42.0);
        assert!(percentile(&[99.0, 50.0, 98.0, 97.0], 5.0) < 60.0);
    }

    #[test]
    fn search_converges_on_the_highest_passing_crf() {
        let target = 95.0;
        let attempts = simulate(target, |crf| 110.0 - crf as f64 * 0.7);
        // Exact crossing is at CRF 21.43.
        let chosen = best(&attempts, target).unwrap();
        assert!(chosen.score >= target);
        assert!((20.5..=21.5).contains(&chosen.crf), "chose {}", chosen.crf);
        assert!(attempts.len() <= MAX_STEPS);
    }

    #[test]
    fn search_walks_up_when_everything_passes() {
        let attempts = simulate(80.0, |_| 99.0);
        assert_eq!(best(&attempts, 80.0).unwrap().crf, MAX_CRF);
    }

    #[test]
    fn search_gives_up_at_the_lowest_crf() {
        let attempts = simulate(99.0, |_| 90.0);
        let chosen = best(&attempts, 99.0).unwrap();
        assert_eq!(chosen.crf, MIN_CRF);
        assert!(chosen.score < 99.0);
    }

    #[test]
    fn never_repeats_a_crf() {
        let attempts = vec![attempt(22.0, 96.0), attempt(22.5, 94.0)];
        assert_eq!(next_crf(&attempts, 95.0), None);
    }

    #[test]
    fn plans_samples() {
        let short = plan_samples(8.0, 30.0);
        assert_eq!(short.len(), 1);
        assert_eq!(short[0].frames, 240);
        assert_eq!(plan_samples(60.0, 30.0).len(), 3);
        assert_eq!(plan_samples(300.0, 30.0).len(), 4);
        let long = plan_samples(3600.0, 60.0);
        assert_eq!(long.len(), 5);
        assert!(
            long.iter()
                .all(|s| s.start + s.seconds <= 3600.0 && s.frames == 180)
        );
        assert!(long.windows(2).all(|w| w[0].start < w[1].start));
    }

    #[test]
    fn estimates_and_skips() {
        let a = Attempt {
            crf: 24.0,
            score: 95.5,
            bytes_per_second: 1_000_000.0,
        };
        let e = estimate(a, 95.0, 10.0, 0, 20_000_000);
        assert_eq!(e.size, 10_050_000);
        assert!((e.saving_percent - 49.75).abs() < 0.01);
        assert!(!should_skip(&e, 10));
        assert!(should_skip(&e, 50));
    }

    #[test]
    fn reads_vmaf_logs() {
        let log = r#"{"frames": [{"metrics": {"vmaf": 97.5}}, {"metrics": {"vmaf": 93.0}}]}"#;
        assert_eq!(parse_vmaf_log(log).unwrap(), vec![97.5, 93.0]);
        assert!(parse_vmaf_log(r#"{"frames": []}"#).is_err());
    }
}
