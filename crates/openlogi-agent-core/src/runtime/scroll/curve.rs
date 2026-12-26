//! Speed-dependent wheel distance: a slow turn moves a few pixels per step
//! for precision, a fast one moves the full distance.
//!
//! The constants were fitted to recordings of Logi Options+ driving an MX
//! Master 4. Distances are pixels per physical wheel step, so macOS's own
//! wheel acceleration takes no part.

use std::time::Instant;

use super::HidppWheel;

/// Reports closer together than this are treated as this far apart: Bluetooth
/// delivers several at once, which would read as an impossible speed.
const MIN_INTERVAL_MS: f64 = 7.5;

struct Shape {
    /// Pixels per step at or below `slow_below` steps per second.
    slow: f64,
    /// Pixels per step at or above `full_above` steps per second.
    full: f64,
    slow_below: f64,
    full_above: f64,
    /// Time constant the measured speed is averaged over.
    smoothing_ms: f64,
    power: f64,
}

const MAIN: Shape = Shape {
    slow: 0.798,
    full: 6.85,
    slow_below: 51.548,
    full_above: 98.102,
    smoothing_ms: 153.589,
    power: 1.436,
};

/// The thumb wheel cannot spin freely, so it reaches full distance sooner.
const THUMB: Shape = Shape {
    slow: 3.0,
    full: 18.0,
    slow_below: 10.0,
    full_above: 45.0,
    smoothing_ms: 80.0,
    power: 1.2,
};

/// How a device tunes the curve.
#[derive(Debug, Clone, Copy)]
pub(super) struct CurveTuning {
    /// Multiplies every distance.
    pub(super) scale: f64,
    /// Multiplies the speeds the curve runs between; `0` always gives the
    /// full distance.
    pub(super) gentle: f64,
}

/// One wheel's running speed.
#[derive(Default)]
pub(super) struct WheelCurve {
    last: Option<Instant>,
    speed: f64,
}

impl WheelCurve {
    /// Pixels each of `steps` covers, reported at `at`.
    pub(super) fn pixels_per_step(
        &mut self,
        wheel: HidppWheel,
        steps: f64,
        tuning: CurveTuning,
        at: Instant,
    ) -> f64 {
        let shape = match wheel {
            HidppWheel::Main => MAIN,
            HidppWheel::Thumb => THUMB,
        };
        if let Some(last) = self.last {
            let elapsed_ms = at.saturating_duration_since(last).as_secs_f64() * 1000.0;
            let keep = (-elapsed_ms / shape.smoothing_ms).exp();
            let instant = 1000.0 * steps.abs() / elapsed_ms.max(MIN_INTERVAL_MS);
            self.speed = keep.mul_add(self.speed, (1.0 - keep) * instant);
        }
        self.last = Some(at);
        let slow_below = shape.slow_below * tuning.gentle;
        let full_above = shape.full_above * tuning.gentle;
        let progress = if full_above > slow_below {
            ((self.speed - slow_below) / (full_above - slow_below))
                .clamp(0.0, 1.0)
                .powf(shape.power)
        } else {
            1.0
        };
        tuning.scale * (shape.full - shape.slow).mul_add(progress, shape.slow)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const FITTED: CurveTuning = CurveTuning {
        scale: 1.0,
        gentle: 1.0,
    };

    /// Cumulative distance of `reports` (milliseconds, signed steps).
    fn distance(wheel: HidppWheel, reports: &[(u64, f64)]) -> f64 {
        let (mut curve, start) = (WheelCurve::default(), Instant::now());
        reports
            .iter()
            .map(|&(ms, steps)| {
                steps
                    * curve.pixels_per_step(wheel, steps, FITTED, start + Duration::from_millis(ms))
            })
            .sum()
    }

    fn steady(interval_ms: u64, steps: f64) -> Vec<(u64, f64)> {
        (0..60).map(|i| (i * interval_ms, steps)).collect()
    }

    /// Totals from the standalone helpers these curves were tuned in.
    #[test]
    fn matches_the_recorded_reference_distances() {
        for (wheel, interval, steps, expected) in [
            (HidppWheel::Main, 100, 1.0, 48.0),
            (HidppWheel::Main, 15, 1.0, 86.0),
            (HidppWheel::Main, 8, -2.0, -727.0),
            (HidppWheel::Thumb, 120, 1.0, 180.0),
            (HidppWheel::Thumb, 40, -1.0, -485.0),
            (HidppWheel::Thumb, 10, 1.0, 1030.0),
        ] {
            let actual = distance(wheel, &steady(interval, steps));
            assert!(
                (actual - expected).abs() <= 1.0,
                "{wheel:?} every {interval} ms: {actual} instead of {expected}"
            );
        }
    }

    #[test]
    fn a_pause_returns_to_the_precise_distance() {
        let (mut curve, start) = (WheelCurve::default(), Instant::now());
        for (ms, steps) in steady(8, 2.0) {
            curve.pixels_per_step(
                HidppWheel::Main,
                steps,
                FITTED,
                start + Duration::from_millis(ms),
            );
        }
        let later = start + Duration::from_secs(5);
        let resumed = curve.pixels_per_step(HidppWheel::Main, 1.0, FITTED, later);
        assert!((resumed - MAIN.slow).abs() < 1e-6);
    }

    /// Gentle at 0 moves the full distance from the very first step.
    #[test]
    fn gentle_off_always_moves_the_full_distance() {
        let tuning = CurveTuning {
            scale: 2.0,
            gentle: 0.0,
        };
        let first =
            WheelCurve::default().pixels_per_step(HidppWheel::Main, 1.0, tuning, Instant::now());
        assert!((first - 2.0 * MAIN.full).abs() < 1e-6);
    }
}
