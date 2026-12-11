//! The break's tactics (dialog 498, `CHalbzeitTaktik`), opened by the
//! break's bar ([`super::halftime`]): the club's tactics screen without
//! its title, referee and win bonus, over the side's copy the break holds
//! (`FUN_006495b1`, [`a3_core::halftime::Break::side`]).
//!
//! Its fill (`FUN_004c059d`) shows the side's stepping buttons, special
//! tactic, yes-or-no options and sides, and "Stollen ausfahren" (6282,
//! the side's +0xe0 bit 0x40, `OnClicked_IDC_HALBZEIT_TAKTIK_STOLLEN`);
//! the passing sliders, the offside trap's strength and the picks' combo
//! boxes are the club's, and what they set goes to the club's record and
//! the manager's extra as on the tactics screen (`FUN_0069ba78`,
//! `FUN_0069bf78` and theirs). The bar of the manager's breaks (6269) as
//! the break's. The buttons' states go to the side as it is left
//! (`FUN_004c1798`): by OK, done (`FUN_004c1798` then `EndDialog(1)`),
//! or by its bar's first item, back to the break (100,
//! `OnClicked_IDC_HALBZEIT_LEISTE_004c1994`). "Einzelgespräch" (6268,
//! `OnClicked_IDC_HALBZEIT_EINZELGESPRAECHE_004c1aed`) opens the talk
//! with one man ([`super::halftime_one`]) once a break, afterwards the
//! notice 4439; its notice 4440 for a block outside the break never
//! comes, the replica opening this dialog from the break alone. The
//! bar's comparison waits.

use a3_core::cycle::dialogs::NOTICE;
use a3_core::halftime::{Break, TO_BREAK};
use a3_core::tactics::{PICKS, Pick, SIDES, Tactics};

use super::halftime::{current, key_of, show_matches};
use super::tactics::{self, SIDE_OPTIONS, SPECIAL, YES, YES_NO};
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert};
use crate::controls::options::NONE;
use crate::pointer::Target;
use crate::view::View;

pub const TACTICS: u16 = a3_core::cycle::dialogs::HALFTIME_TACTICS;
/// The bar: back to the break, the comparison.
const BAR: u16 = 6267;
const BACK: usize = 0;
const MATCHES: u16 = 6269;
const STUDS: u16 = 6282;
/// "Einzelgespräch", the talk with one man (dialog 497), and the notice
/// once the break has had it ("nur einmal pro Halbzeitpause").
const TALKS: u16 = 6268;
const ONCE_A_BREAK: u16 = 4439;
const OK: u16 = 1;

#[derive(Default)]
pub struct HalftimeTactics {
    /// The players each combo box lists after "keiner", in its rows.
    rows: [Vec<Pick>; PICKS],
}

/// The break's club's key in the season.
fn club_key(cx: &Cx, b: &Break) -> Option<(usize, usize)> {
    key_of(cx, b.club)
}

/// Changes the break the dialog shows.
fn change_break(cx: &mut Cx, change: impl FnOnce(&mut Break)) {
    let Some(season) = cx.state.season.as_mut() else { return };
    let at = season.halftime_at;
    if let Some(b) = season.halftime.get_mut(at) {
        change(b);
    }
}

/// The stepping buttons' states into the side's tactics (`FUN_004c1798`).
fn keep_buttons(cx: &mut Cx, view: &View) {
    let states = tactics::button_states(cx, view);
    let tables = &cx.game.rules.tactics;
    let mut side = match current(cx) {
        Some(b) => b.side,
        None => return,
    };
    side.keep_buttons(tables, states);
    change_break(cx, |b| b.side = side);
}

/// Changes the side's tactics.
fn change_side(cx: &mut Cx, change: impl FnOnce(&mut Tactics)) {
    change_break(cx, |b| change(&mut b.side));
}

impl Screen for HalftimeTactics {
    fn ids(&self) -> &[u16] {
        &[TACTICS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let Some(b) = current(cx) else { return };
        let Some(key) = club_key(cx, &b) else { return };
        let Some(club) = cx.state.season.as_ref().and_then(|s| s.clubs.get(&key)).map(|c| c.tactics) else {
            return;
        };
        tactics::show(cx, view, &b.side, &club);
        if let Some(c) = control(dialog, STUDS) {
            view.set_chosen(c, if b.studs { 0 } else { NONE });
        }
        // The opponent's picks list the other side's squad (the block's
        // second club, `FUN_006495b1`).
        let theirs = b.sides.into_iter().find(|&side| side != b.club).and_then(|side| key_of(cx, side));
        let next = tactics::next_match_of(cx, key).map(|mut next| {
            if let Some(theirs) = theirs {
                next.opponent = theirs;
            }
            next
        });
        self.rows = tactics::fill_picks(cx, view, key, next.as_ref());
        show_matches(cx, view, &b);
        // The bar stands with none of its items chosen (`FUN_007a71d7`).
        if let Some(c) = control(dialog, BAR) {
            view.set_chosen(c, NONE);
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(_) => true,
            Target::Option { control: c, item } => match dialog.controls[c].id {
                Some(MATCHES) | Some(BAR) => item == 0,
                _ => true,
            },
            _ => true,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id.unwrap_or(0);
        if tactics::step(cx, view, target) {
            return Outcome::Stay;
        }
        let Some(key) = current(cx).and_then(|b| club_key(cx, &b)) else { return Outcome::Stay };
        if tactics::pick_or_pass(cx, view, target, key, &self.rows) {
            return Outcome::Stay;
        }
        match target {
            Target::Button(c) if id(c) == OK => {
                keep_buttons(cx, view);
                return Outcome::Close(Reply::Ok);
            }
            Target::Button(c) if id(c) == TALKS => {
                return if current(cx).is_some_and(|b| b.spoken) {
                    Outcome::Popup(Request::with(NOTICE, Args::Text(ONCE_A_BREAK)))
                } else {
                    Outcome::Popup(Request::new(super::halftime_one::ONE_TO_ONE))
                };
            }
            Target::Option { control: c, item: BACK } if id(c) == BAR => {
                keep_buttons(cx, view);
                return Outcome::Close(Reply::Choice(TO_BREAK));
            }
            Target::Option { control: c, item } if id(c) == SPECIAL => {
                change_side(cx, |t| t.set_special(item));
            }
            Target::Option { control: c, item } => {
                let on = view.options(c).is_some_and(|o| o.selected().is_some());
                if let Some(&(_, flag)) = YES_NO.iter().find(|&&(o, _)| o == id(c)) {
                    change_side(cx, |t| t.set(flag, item == YES));
                } else if let Some(i) = SIDE_OPTIONS.iter().position(|&o| o == id(c)) {
                    change_side(cx, |t| t.set(SIDES[i], on));
                } else if id(c) == STUDS {
                    change_break(cx, |b| b.studs = on);
                }
            }
            _ => {}
        }
        Outcome::Stay
    }
}
