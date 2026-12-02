//! A purchase talk's end ([`a3_core::transfers::MoveNotice`], the start
//! dialog's messages 0x11c, 0x11b and 0x112, each run modally by
//! `FUN_007a0bfd`): the text's own "%s"s filled with `sprintf`.
//!
//! - 230 `CSpielerwechselFixeAbloese` (`FUN_0056bdc4`) and 231
//!   `CSpielerwechselFixSofort` (`FUN_0056c114`): he goes for his release
//!   fee at the season's end or at once; his name (`FUN_006feb4d(0)`),
//!   the fee (`DAT_00a32200`, `FUN_004daf8f`), then the buyer's phrases
//!   (`FUN_0063dd1c` of `DAT_00a321f6`, `DAT_00a321f8`; `FUN_00733486`)
//!   into its "V"s.
//! - 237 `CSpielerwechselVerbesserte` (`FUN_0056c4e5`): he stays on his
//!   club's new terms; his name alone.
//!
//! The ball plays `DAT_0089f2f4`'s frames every 200 ms; OK closes.

use a3_core::cycle::dialogs::{FIXED_FEE_AT_ONCE, FIXED_FEE_SEASON_END, STAYS};
use a3_core::transfers::MoveNotice;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// Each dialog's text, OK and ball (`DoDataExchange`).
const CONTROLS: [(u16, u16, u16, u16); 3] =
    [(FIXED_FEE_SEASON_END, 3347, 3348, 2898), (FIXED_FEE_AT_ONCE, 3349, 3350, 2898), (STAYS, 3362, 3363, 3364)];

#[derive(Default)]
pub struct TransferMoves;

impl Screen for TransferMoves {
    fn ids(&self) -> &[u16] {
        &[FIXED_FEE_SEASON_END, FIXED_FEE_AT_ONCE, STAYS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Some(&(id, text, ok, ball)) = which(dialog) else { return };
        if let Some(b) = control(dialog, ball).and_then(|b| view.anim_mut(b)) {
            b.frames = super::popups::BALL_FRAMES.collect();
            b.playing = true;
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(ok),
            _ => false,
        });
        let Args::MoveNotice(notice) = args else { return };
        let Some(c) = control(dialog, text) else { return };
        let words = words(cx, id, &notice, &dialog.controls[c].text);
        view.set_text(c, words);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Button(c) = target else { return Outcome::Stay };
        match which(cx.dialog) {
            Some(&(_, _, ok, _)) if cx.dialog.controls[c].id == Some(ok) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

/// Which of the three the dialog is, by its text's id.
fn which(dialog: &Dialog) -> Option<&'static (u16, u16, u16, u16)> {
    CONTROLS.iter().find(|t| control(dialog, t.1).is_some())
}

/// The dialog's words for the talk's end.
fn words(cx: &Cx, id: u16, notice: &MoveNotice, text: &str) -> String {
    let game = cx.game;
    let name = cx.state.records.as_ref().and_then(|r| r.known_as(notice.player)).unwrap_or_default();
    let text = text.replacen("%s", &name, 1);
    if id == STAYS {
        return text;
    }
    let text = text.replacen("%s", &super::playerinfo::money(game, i64::from(notice.fee)), 1);
    let (country, number) = notice.buyer;
    match game.world.slot_of(country.into()).zip(usize::try_from(number).ok()) {
        Some(club) => game.with_club(&text, club),
        None => text,
    }
}
