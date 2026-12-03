//! The player-manager who turned 45 hanging up his boots (dialog 221
//! `CSpielertrainer45Jahre`, the start dialog's event 0xb3,
//! `CMyStartDialog::FUN_00569892`, run modally by `FUN_007a0bfd`): the half
//! week's 0x61 took him out of his club's squad and marked him a player no
//! more ([`a3_core::player_coach::retire`]); the dialog only tells him so,
//! its text fixed ("Sie sind jetzt 45 Jahre alt und müssen aus
//! gesundheitlichen Gründen Ihre aktive Karriere beenden."). The ball
//! (1336) plays `DAT_0089f328`'s frames; the button (2077) closes, and the
//! answer is dropped — the man stays his club's trainer.

use std::collections::HashMap;

use a3_core::cycle::dialogs::PLAYER_COACH_45;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// The button and the ball (`FUN_0056991f`'s dialog, `FUN_0079bcb0`).
const CLOSE: u16 = 2077;
const BALL: u16 = 1336;

/// The dialog keeps its title to itself; the caption bar takes it, as the
/// original writes it there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&PLAYER_COACH_45) else { return };
    let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct Retired;

impl Screen for Retired {
    fn ids(&self) -> &[u16] {
        &[PLAYER_COACH_45]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        if let Some(b) = control(dialog, BALL).and_then(|b| view.anim_mut(b)) {
            b.frames = super::popups::BALL_FRAMES.collect();
            b.playing = true;
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(CLOSE),
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(CLOSE) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
