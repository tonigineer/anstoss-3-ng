//! A loan's end at the options' half week ([`a3_core::deals::LoanEnd`],
//! the start dialog's messages 0x101 to 0x104, each run modally by
//! `FUN_007a0bfd`): the man's name (`FUN_006feb4d`) put into the text's
//! own "%s"s, then the club's phrases (`FUN_00733486`) into its "V"s.
//!
//! - 141 `CLeiheKauf` (`FUN_004ff091`): the computer borrower took the
//!   option up; the name, the price (handle +0x90 × `DAT_00a3b294`,
//!   `FUN_004daf8f`), the borrower's phrases.
//! - 142 `CLeiheKeinKauf` (`FUN_004ff4b2`): it let the option go; the name,
//!   the borrower's phrases.
//! - 145 `CLeihevertragAusgelaufen` (`FUN_004ffcc8`): the human borrower
//!   asked; the name, the price (× `DAT_00a3b3e4`) and the years his
//!   contract still runs (handle +0x94, `FUN_00730bdc`), no phrases. OK
//!   takes the option up (`DAT_00a321ee = 1`), "Abbruch" lets it go (2);
//!   "Spielerinfo" calls an empty function (`FUN_0055d90f`).
//! - 146 `CLeiheOhneOptionAusgelaufen` (`FUN_004ff851`): a loan without an
//!   option run out; the name, the lender's phrases.
//!
//! The ball plays `DAT_0089f2f4`'s frames in 141 and 142, the question's
//! `DAT_0089f2b0` forth and back in 145 and 146, every 200 ms.

use a3_core::cycle::dialogs::{LOAN_ASKED, LOAN_BOUGHT, LOAN_NOT_BOUGHT, LOAN_OVER};
use a3_core::deals::LoanEnd;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// Each dialog's text, OK and ball (`DoDataExchange`).
const TEXTS: [(u16, u16, u16, u16); 4] =
    [(LOAN_BOUGHT, 2492, 2493, 2494), (LOAN_NOT_BOUGHT, 2495, 2496, 1336), (LOAN_ASKED, 2501, 2502, 2504), (LOAN_OVER, 2506, 2507, 2508)];
/// Dialog 145's "Abbruch" and "Spielerinfo".
const ASKED_NO: u16 = 2503;
const ASKED_INFO: u16 = 2505;
/// The money's unit (`DAT_00a3b294`, `DAT_00a3b3e4`).
const UNIT: i64 = 1000;

#[derive(Default)]
pub struct LoanEndings;

impl Screen for LoanEndings {
    fn ids(&self) -> &[u16] {
        &[LOAN_BOUGHT, LOAN_NOT_BOUGHT, LOAN_ASKED, LOAN_OVER]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Some(&(id, text, ok, ball)) = which(dialog) else { return };
        if let Some(b) = control(dialog, ball).and_then(|b| view.anim_mut(b)) {
            b.frames = if id == LOAN_BOUGHT || id == LOAN_NOT_BOUGHT {
                super::popups::BALL_FRAMES.collect()
            } else {
                super::popups::question_frames()
            };
            b.playing = true;
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => matches!(dialog.controls[c].id, Some(i) if i == ok || (id == LOAN_ASKED && i == ASKED_NO)),
            _ => false,
        });
        let Args::LoanEnd(end) = args else { return };
        let Some(c) = control(dialog, text) else { return };
        let words = words(cx, id, &end, &dialog.controls[c].text);
        view.set_text(c, words);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Button(c) = target else { return Outcome::Stay };
        let Some(&(id, _, ok, _)) = which(cx.dialog) else { return Outcome::Stay };
        match cx.dialog.controls[c].id {
            Some(i) if i == ok => Outcome::Close(Reply::Ok),
            Some(ASKED_NO) if id == LOAN_ASKED => Outcome::Close(Reply::Cancel),
            // "Spielerinfo" does nothing (`FUN_0055d90f`).
            Some(ASKED_INFO) => Outcome::Stay,
            _ => Outcome::Stay,
        }
    }
}

/// Which of the four the dialog is, by its text's id.
fn which(dialog: &Dialog) -> Option<&'static (u16, u16, u16, u16)> {
    TEXTS.iter().find(|t| control(dialog, t.1).is_some())
}

/// The dialog's words for the loan's end.
fn words(cx: &Cx, id: u16, end: &LoanEnd, text: &str) -> String {
    let game = cx.game;
    let name = cx.state.records.as_ref().and_then(|r| r.known_as(end.player)).unwrap_or_default();
    let price = super::playerinfo::money(game, i64::from(end.price) * UNIT);
    let text = text.replacen("%s", &name, 1);
    let (text, club) = match id {
        LOAN_BOUGHT => (text.replacen("%s", &price, 1), Some(end.borrower)),
        LOAN_NOT_BOUGHT => (text, Some(end.borrower)),
        LOAN_ASKED => (text.replacen("%s", &price, 1).replacen("%s", &super::contacts::years_word(game, end.years), 1), None),
        _ => (text, Some(end.lender)),
    };
    match club.and_then(|(country, number)| Some((game.world.slot_of(country.into())?, usize::try_from(number).ok()?))) {
        Some(club) => game.with_club(&text, club),
        None => text,
    }
}
