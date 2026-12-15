//! Time estimates for the queue's "9 minutes left" and "Should take about
//! 48 minutes".

use crate::pipeline::{Rates, Stage};
use crate::search;

/// Search steps a typical video needs. Used before the search finishes.
const TYPICAL_STEPS: f64 = 5.0;

/// Speeds normalised per megapixel, so a rate measured on one video can
/// estimate another of a different size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRates {
    pub encode: f64,
    pub score: f64,
}

impl PixelRates {
    pub fn from_rates(rates: Rates, width: u32, height: u32) -> PixelRates {
        let mp = megapixels(width, height);
        PixelRates {
            encode: rates.encode / mp,
            score: rates.score / mp,
        }
    }

    pub fn for_video(self, width: u32, height: u32) -> Rates {
        let mp = megapixels(width, height);
        Rates {
            encode: self.encode * mp,
            score: self.score * mp,
        }
    }
}

fn megapixels(width: u32, height: u32) -> f64 {
    (width as f64 * height as f64 / 1e6).max(0.01)
}

fn sample_seconds(duration: f64, fps: f64) -> f64 {
    search::plan_samples(duration, fps)
        .iter()
        .map(|s| s.seconds)
        .sum()
}

/// The whole job, before it starts.
pub fn total(duration: f64, fps: f64, rates: Rates) -> f64 {
    let per_second = rates.encode + rates.score;
    TYPICAL_STEPS * sample_seconds(duration, fps) * per_second + duration * per_second
}

/// What's left of a running job. `stage_elapsed` is the time spent in the
/// current stage so far; `attempts_done` counts finished search steps.
pub fn remaining(
    stage: Stage,
    progress: f64,
    stage_elapsed: f64,
    attempts_done: usize,
    duration: f64,
    fps: f64,
    rates: Option<Rates>,
) -> Option<f64> {
    let by_progress = || {
        (progress > 0.02 && stage_elapsed > 1.0)
            .then(|| stage_elapsed / progress * (1.0 - progress))
    };
    match stage {
        Stage::Analysing | Stage::SearchingQuality => {
            let r = rates?;
            let steps_left = (TYPICAL_STEPS - attempts_done as f64).max(1.0);
            let per_second = r.encode + r.score;
            Some(steps_left * sample_seconds(duration, fps) * per_second + duration * per_second)
        }
        Stage::Encoding => {
            let verify = rates.map(|r| r.score * duration).unwrap_or(0.0);
            let encode =
                by_progress().or_else(|| rates.map(|r| r.encode * duration * (1.0 - progress)))?;
            Some(encode + verify)
        }
        Stage::Verifying => {
            by_progress().or_else(|| rates.map(|r| r.score * duration * (1.0 - progress)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATES: Rates = Rates {
        encode: 2.0,
        score: 0.5,
    };

    #[test]
    fn rates_scale_with_picture_size() {
        let px = PixelRates::from_rates(RATES, 1920, 1080);
        let uhd = px.for_video(3840, 2160);
        assert!((uhd.encode - 8.0).abs() < 1e-9);
        assert!((uhd.score - 2.0).abs() < 1e-9);
    }

    #[test]
    fn totals_include_search_encode_and_verify() {
        // 60 s video: 3 samples of 3 s, 5 steps, at 2.5 s per second.
        assert_eq!(total(60.0, 30.0, RATES), 5.0 * 9.0 * 2.5 + 60.0 * 2.5);
    }

    #[test]
    fn encoding_uses_progress_once_it_has_some() {
        let left = remaining(Stage::Encoding, 0.5, 100.0, 5, 60.0, 30.0, Some(RATES)).unwrap();
        assert_eq!(left, 100.0 + 30.0);
        let early = remaining(Stage::Encoding, 0.0, 0.0, 5, 60.0, 30.0, Some(RATES)).unwrap();
        assert_eq!(early, 120.0 + 30.0);
        assert_eq!(
            remaining(Stage::Encoding, 0.0, 0.0, 5, 60.0, 30.0, None),
            None
        );
    }

    #[test]
    fn searching_needs_measured_rates() {
        assert_eq!(
            remaining(Stage::SearchingQuality, 0.1, 5.0, 0, 60.0, 30.0, None),
            None
        );
        let left = remaining(
            Stage::SearchingQuality,
            0.1,
            5.0,
            2,
            60.0,
            30.0,
            Some(RATES),
        )
        .unwrap();
        assert_eq!(left, 3.0 * 9.0 * 2.5 + 60.0 * 2.5);
    }
}
