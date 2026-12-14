//! The board election's vote (dialog 438, `CDiVorstandswahl`,
//! `IDD_VORSTANDSWAHL`): a worker thread wakes every 150 ms
//! (`FUN_005cae5f`) and the dialog (`OnUser480`) walks both count
//! curves one step per wake — fifty steps, the counts sprintf'd with
//! three decimals at the curve's point every time —; past the last
//! step the winner's line goes up and the dialog closes. The counts
//! and curves are [`a3_core::board_election`]'s.

use a3_core::cycle::dialogs::BOARD_ELECTION;

use super::{Args, Cx, Outcome, Reply, Screen, set};
use crate::pointer::Target;
use crate::view::View;

/// The incumbent's percent, the challenger's, the winner's line, OK.
const INCUMBENT: u16 = 5357;
const CHALLENGER: u16 = 5358;
const WINNER: u16 = 5359;
const OK: u16 = 1;
/// The worker's wake: `WaitForSingleObject(event, 0x96)`.
const STEP_SECONDS: f32 = 0.15;

#[derive(Default)]
pub struct BallotScreen {
    /// The step the counts stand at (`this + 0x560`, clamped to the
    /// curve's last point).
    step: i32,
    /// How long since the last wake.
    shown: f32,
}

impl BallotScreen {
    /// The counts at the curve's point `step`, both sprintf'd as the
    /// original does at every wake.
    fn counts(&mut self, cx: &mut Cx, view: &mut View) {
        let (Some(poll), dialog) =
            (cx.state.season.as_ref().and_then(|s| s.ballot), cx.dialog)
        else {
            return;
        };
        let at = self.step.min(poll.curve_inc.len() as i32 - 1) as usize;
        set(view, dialog, INCUMBENT, format!("{:.3}%", poll.curve_inc[at]));
        set(view, dialog, CHALLENGER, format!("{:.3}%", poll.curve_chal[at]));
    }
}

impl Screen for BallotScreen {
    fn ids(&self) -> &[u16] {
        &[BOARD_ELECTION]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        self.step = 0;
        self.shown = 0.0;
        self.counts(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            // The original's OK stops the worker and closes; the
            // bitmaps beside the counts are no buttons.
            Target::Button(c) if dialog.controls[c].id == Some(OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }

    fn tick(&mut self, cx: &mut Cx, view: &mut View, seconds: f32) -> Outcome {
        self.shown += seconds;
        let mut outcome = Outcome::Stay;
        while self.shown >= STEP_SECONDS {
            self.shown -= STEP_SECONDS;
            self.step += 1;
            self.counts(cx, view);
            if self.step > 0x30 {
                // The last wake: the winner's line goes up and the
                // dialog closes itself.
                if let (Some(poll), Some(game)) =
                    (cx.state.season.as_ref().and_then(|s| s.ballot), Some(cx.game))
                {
                    let id = a3_core::board_election::winner(poll.incumbent, poll.challenger);
                    set(view, cx.dialog, WINNER, game.text(id).to_owned());
                }
                outcome = Outcome::Close(Reply::Ok);
                break;
            }
        }
        outcome
    }
}
