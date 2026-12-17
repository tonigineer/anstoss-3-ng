//! Frame pacing. On Wayland with the NVIDIA driver, presenting a frame does
//! not wait for the display, so the app would render as fast as it can —
//! well over a thousand frames a second, with uneven gaps between them. This
//! holds every frame to the refresh rate of the monitor the window is on;
//! where vsync does wait, it never has to.

use std::time::{Duration, Instant};

use bevy::ecs::system::NonSendMarker;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy::winit::WINIT_WINDOWS;

const FALLBACK_HZ: f64 = 60.0;
/// Windows reports the refresh rate in whole hertz (`dmDisplayFrequency`,
/// which winit passes on), often rounded down: a 59.94 Hz display reads 59,
/// a 159.97 Hz one 159 or 160. Held to that rate, frames come a little
/// slower than the display wants them, and with vsync waiting, as it does
/// there, a refresh now and then shows no new frame. A hertz more keeps the
/// pacer ahead of the display, and vsync holds the rate.
const WHOLE_HZ_MARGIN: f64 = 1.0;
/// How often to look up which monitor the window is on.
const RECHECK: Duration = Duration::from_secs(1);
/// Sleeping wakes up late by up to a millisecond or so; the last stretch
/// before a frame is due is spent spinning instead.
const SPIN: Duration = Duration::from_micros(1500);

pub fn plugin(app: &mut App) {
    app.init_resource::<Pace>().add_systems(Last, wait);
}

#[derive(Resource)]
pub(crate) struct Pace {
    /// When the current frame may end.
    due: Instant,
    hz: f64,
    /// When the refresh rate is to be looked up again.
    checked: Instant,
}

impl Default for Pace {
    fn default() -> Self {
        Self { due: Instant::now(), hz: FALLBACK_HZ, checked: Instant::now() }
    }
}

impl Pace {
    /// The rate frames are held to, in hertz.
    pub(crate) fn hz(&self) -> f64 {
        self.hz
    }
}

fn wait(mut pace: ResMut<Pace>, window: Single<Entity, With<PrimaryWindow>>, _main: NonSendMarker) {
    let now = Instant::now();
    if now >= pace.checked {
        pace.checked = now + RECHECK;
        // Winit's windows live on the main thread, which `NonSendMarker` keeps
        // this system on.
        let hz = WINIT_WINDOWS.with_borrow(|windows| {
            let monitor = windows.get_window(*window)?.current_monitor()?;
            Some(f64::from(monitor.refresh_rate_millihertz()?) / 1000.0)
        });
        pace.hz = rate(hz, cfg!(windows));
    }

    let due = next_due(pace.due, now, pace.hz);
    pace.due = due;
    if let Some(sleep) = due.checked_duration_since(now).and_then(|d| d.checked_sub(SPIN)) {
        std::thread::sleep(sleep);
    }
    while Instant::now() < due {
        std::hint::spin_loop();
    }
}

/// The rate to hold frames to, from the refresh rate the monitor reports,
/// in whole hertz or not.
fn rate(reported: Option<f64>, whole_hz: bool) -> f64 {
    let hz = reported.filter(|&hz| hz >= 30.0).unwrap_or(FALLBACK_HZ);
    if whole_hz { hz + WHOLE_HZ_MARGIN } else { hz }
}

/// When the frame after the one due at `due` may end, at `hz`, it being
/// `now`.
fn next_due(due: Instant, now: Instant, hz: f64) -> Instant {
    // After a slow frame start afresh rather than racing to catch up.
    let frame = Duration::from_secs_f64(1.0 / hz);
    (due + frame).max(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long the model runs, and how long each frame's own work takes:
    /// between these, drawn from a fixed seed.
    const SECONDS: f64 = 60.0;
    const WORK_MS: (f64, f64) = (0.5, 3.0);

    /// A frame's work, in seconds, from a fixed sequence.
    fn work(seed: &mut u64) -> f64 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let unit = (*seed >> 11) as f64 / (1u64 << 53) as f64;
        (WORK_MS.0 + unit * (WORK_MS.1 - WORK_MS.0)) / 1000.0
    }

    /// The pacer on a display refreshing at `actual` Hz that Windows reports
    /// as `reported`, with Fifo's vsync: a frame shows at the first refresh
    /// at or after the pacer lets it go, and the next frame starts then. The
    /// refreshes a second that showed no new frame.
    fn missed_with_vsync(actual: f64, reported: f64) -> f64 {
        let start = Instant::now();
        let at = |secs: f64| start + Duration::from_secs_f64(secs);
        let hz = rate(Some(reported), true);
        let refresh = 1.0 / actual;
        let (mut seed, mut now, mut due) = (1, 0.0, start);
        let mut shown: Vec<u64> = Vec::new();
        while now < SECONDS {
            now += work(&mut seed);
            due = next_due(due, at(now), hz);
            now = now.max(due.duration_since(start).as_secs_f64());
            // Within a few nanoseconds of a refresh is on it.
            let tick = (now / refresh - 1e-6).ceil().max(0.0) as u64;
            now = tick as f64 * refresh;
            shown.push(tick);
        }
        let missed: u64 = shown.windows(2).map(|w| w[1] - w[0] - 1).sum();
        missed as f64 / SECONDS
    }

    /// The pacer alone, where presenting does not wait (Wayland with the
    /// NVIDIA driver): the widest and narrowest gap between two frames, in
    /// milliseconds.
    fn gaps_without_vsync(reported: f64) -> (f64, f64) {
        let start = Instant::now();
        let at = |secs: f64| start + Duration::from_secs_f64(secs);
        let hz = rate(Some(reported), false);
        let (mut seed, mut now, mut due) = (1, 0.0, start);
        let mut shown = Vec::new();
        while now < SECONDS {
            now += work(&mut seed);
            due = next_due(due, at(now), hz);
            now = now.max(due.duration_since(start).as_secs_f64());
            shown.push(now);
        }
        let gaps: Vec<f64> = shown.windows(2).map(|w| (w[1] - w[0]) * 1000.0).collect();
        let widest = gaps.iter().copied().fold(f64::MIN, f64::max);
        let narrowest = gaps.iter().copied().fold(f64::MAX, f64::min);
        (widest, narrowest)
    }

    /// Where vsync waits, as on Windows, no refresh goes by without a new
    /// frame, whatever the display's rate rounds down to; where it does not,
    /// the pacer alone keeps every gap the same. Prints the model's numbers.
    #[test]
    fn the_pacer_keeps_up_with_the_refresh() {
        for (actual, reported) in [
            (160.0, 160.0),
            (159.97, 159.0),
            (159.97, 160.0),
            (59.94, 59.0),
            (59.94, 60.0),
            (144.0, 144.0),
        ] {
            let missed = missed_with_vsync(actual, reported);
            println!("vsync\t{actual}\t{reported}\t{missed:.3}");
            assert_eq!(missed, 0.0, "{actual} Hz read as {reported}");
        }
        for reported in [160.0, 159.97, 144.0, 59.94] {
            let (widest, narrowest) = gaps_without_vsync(reported);
            println!(
                "no-vsync\t{reported}\t{widest:.6}\t{narrowest:.6}\t{:.6}",
                widest - narrowest
            );
            assert!((widest - 1000.0 / reported).abs() < 1e-6 && widest - narrowest < 1e-6);
        }
    }
}
