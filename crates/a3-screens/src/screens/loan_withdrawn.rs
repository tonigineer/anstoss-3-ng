//! A human club's man taken off the list as it closes for loans
//! ([`a3_core::transfer_week::LoanWithdrawn`], the start dialog's event
//! 0xa4, `CMyStartDialog::FUN_005a4a2f`, run modally by `FUN_007a0bfd`):
//! 288 `CTransferKeinIntLeihe` (`FUN_005a4bcd`) puts his name
//! (`FUN_006feb4d(0)`) into its text's "%s" with `sprintf`, then his club's
//! phrases (`FUN_0063dd1c` of `DAT_00a321f6`, `DAT_00a321f8`;
//! `FUN_00733486`) into its "V"s. The ball plays `DAT_0089f2f4`'s frames
//! every 200 ms; OK (`OnClicked_IDC_TRANS_KEIN_INT_LEIHE_OK_005a4cdb`)
//! closes, and nothing more happens.

use std::collections::HashMap;

use a3_core::cycle::dialogs::LOAN_WITHDRAWN;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// The text, OK and ball (`FUN_005a4b65`).
const TEXT: u16 = 3946;
const OK: u16 = 3947;
const BALL: u16 = 1336;

/// The dialog keeps its title to itself; the caption bar takes it, as the
/// original writes it there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&LOAN_WITHDRAWN) else { return };
    let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct LoanWithdrawn;

impl Screen for LoanWithdrawn {
    fn ids(&self) -> &[u16] {
        &[LOAN_WITHDRAWN]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        if let Some(b) = control(dialog, BALL).and_then(|b| view.anim_mut(b)) {
            b.frames = super::popups::BALL_FRAMES.collect();
            b.playing = true;
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Args::LoanWithdrawn(told) = args else { return };
        let Some(c) = control(dialog, TEXT) else { return };
        let name = cx.state.records.as_ref().and_then(|r| r.known_as(told.player)).unwrap_or_default();
        let text = dialog.controls[c].text.replacen("%s", &name, 1);
        let (country, number) = told.club;
        let words = match cx.game.world.slot_of(country.into()).zip(usize::try_from(number).ok()) {
            Some(club) => cx.game.with_club(&text, club),
            None => text,
        };
        view.set_text(c, words);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
