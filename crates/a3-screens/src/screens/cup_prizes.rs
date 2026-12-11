//! The prize money a human's club sets for its cup's next round (dialog
//! 120, `CKalkPokalpreiseFestlegen`) and, behind the cup results where
//! the club's set prizes already stand, the prize it won for the rounds
//! behind (dialog 341, `CKalkSiegpraemie`) — both opened by the cup
//! results' handler over its own entries (`FUN_0052b2bf`'s loop over the
//! block at `0xa3b4f8`). 120 seeds its four bars from the club's prize
//! record (`+0x49c`, `+0x4a6`, `+0x4b0`, `+0x4ba`) and each bar steps its
//! value over a fixed money ladder (`FUN_00678260`/`216`/`1cc` and the
//! tables at `0xba0bd0`, `0xba0c18`, `0xba0b28`, all computed
//! constants); the fifth bar picks the entry money, 0 to 1000 steps of a
//! hundred. The total line shows the payout of the four ladders
//! (`FUN_00719d27`); the replica sums their values. OK closes and the
//! opener writes the four ladders to the club's next round
//! (`+0x49e`…`+0x4bc`) and the entry money to `+0x4c8`
//! (`FUN_007a0bfd` behind the modal). 341 shows one entry bar, 0 to 1000
//! hundred-steps too; OK there writes the round prizes as the opener's
//! constants (15 and 25 three, `DAT_00a3b41c`/`DAT_00a3b414`) and the
//! bar's money to `+0x4c8`. Money is read off the game's number lines
//! (`FUN_004daf8f`, text 2155…2157).
//!
//! Not built: the round-name line 120 keeps from its template (its names
//! live in the runtime table `0xae5940`), and the payout table behind
//! `FUN_00719d27`, so the total sums the four ladders.

use std::collections::HashMap;

use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, control, set};
use crate::controls::slider;
use crate::game::Game;
use crate::pointer::Target;
use crate::view::View;

use a3_core::cycle::dialogs::{CUP_BONUS, CUP_PRIZES};

/// IDC_KALK_EINTRITT_OK (`0x8f0`).
const OK: u16 = 0x8f0;
/// The entry-money bar (dialog 120's +0x5f4).
const PCT: u16 = 0x8ed;
/// The four ladder bars, in the order their money ladder runs
/// (small 5…40, two of the middle 10…90, the big 50…150 by twos).
const BARS: [(u16, u16, Ladder); 4] = [
    (0x8ee, 0x8e4, Ladder::Middle),
    (0x8ef, 0x8e5, Ladder::Small),
    (0x1810, 0x1812, Ladder::Middle),
    (0x1811, 0x1813, Ladder::Big),
];
/// The line beside the entry-money bar.
const PCT_LINE: u16 = 0x8e7;
/// The round's payout line.
const TOTAL: u16 = 0x8e6;

/// IDC_KALK_SIEG_OK (`0x1127`).
const BONUS_OK: u16 = 0x1127;
/// The entry-money bar (dialog 341's +0x6b8).
const BONUS_PCT: u16 = 0x1126;
/// The line beside it.
const BONUS_PCT_LINE: u16 = 0x1120;
/// The round line, and the name lines.
const BONUS_ROUND: u16 = 0x1125;
const BONUS_NAMES: [u16; 2] = [0x1122, 0x1123];
/// The line hidden whenever a round stands (`FUN_004e4296`).
const BONUS_HIDDEN: u16 = 0x1124;

/// The club's money ladder a bar steps over, a computed constant table
/// (the C arrays at `0xba0bd0`, `0xba0c18` and `0xba0b28`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ladder {
    /// 5, 6, … 40.
    Small,
    /// 10, 11, … 90.
    Middle,
    /// 50, 52, … 150.
    Big,
}

impl Ladder {
    /// The bar's last step (`DAT_00ba0cbe` and the ranges `FUN_007ad9f3`
    /// sets).
    fn max(self) -> i32 {
        match self {
            Ladder::Small => 35,
            Ladder::Middle | Ladder::Big => 80,
        }
    }

    /// The rung at a bar step (the tables' values; past 50 the big
    /// ladder holds at its last).
    fn rung(self, pos: i32) -> i16 {
        let pos = pos.clamp(0, self.max());
        match self {
            Ladder::Small => (5 + pos) as i16,
            Ladder::Middle => (10 + pos) as i16,
            Ladder::Big => (50 + 2 * pos.min(50)) as i16,
        }
    }

    /// The bar step for a seeded money (`FUN_00678260`, `FUN_00678216`,
    /// `FUN_006781cc`): the first rung that reaches it.
    fn pos(self, value: i16) -> i32 {
        let mut pos = 0;
        while self.rung(pos) < value && pos < self.max() {
            pos += 1;
        }
        pos
    }
}

/// Money in the game's own lines: the millions, thousands and units
/// text (2155, 2156, 2157) taking the sign and the parts
/// (`FUN_004daf8f`); a positive money drops its sign's two places.
fn money(game: &Game, value: i32) -> String {
    let (sign, v) = if value < 0 {
        ('-', -(i64::from(value)))
    } else {
        (' ', i64::from(value))
    };
    let (text, parts) = if v < 1_000 {
        (game.text(2157), vec![sign.to_string(), v.to_string()])
    } else if v < 1_000_000 {
        (
            game.text(2156),
            vec![sign.to_string(), (v / 1_000).to_string(), (v % 1_000).to_string()],
        )
    } else {
        (
            game.text(2155),
            vec![
                sign.to_string(),
                (v / 1_000_000).to_string(),
                ((v % 1_000_000) / 10_000).to_string(),
            ],
        )
    };
    money_in(&text, &parts, sign == ' ')
}

/// Fills a money line's `%s` and `%d` places one by one, a positive
/// money dropping the formatted text's first two places.
fn money_in(text: &str, parts: &[String], positive: bool) -> String {
    let mut out = String::from(text);
    for part in parts {
        if let Some(at) = out.find("%s").or(out.find("%d")) {
            out.replace_range(at..at + 2, part);
        }
    }
    if positive {
        out.chars().skip(2).collect()
    } else {
        out
    }
}

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [CUP_PRIZES, CUP_BONUS] {
        let Some(dialog) = dialogs.get_mut(&id) else { continue };
        let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
        dialog.controls.insert(0, caption);
    }
}

/// The club's prize record offsets, in the team's bytes.
const PRIZES: usize = 0x49c;
/// …and the next round's, where OK writes.
const SET: usize = 0x49e;
/// The entry money the opener writes at `+0x4c8`.
const ENTRY: usize = 0x4c8;

/// A club's offsets in its team record.
const fn club(at: usize) -> usize {
    at + a3_core::finances::CLUB_TO_TEAM
}

/// Dialog 120: the next round's four ladder prizes and the entry money.
#[derive(Default)]
pub struct Prizes {
    country: u8,
    number: i16,
    /// The four ladder values (+0x12a0…+0x12ac).
    rungs: [i16; 4],
    /// The entry money in hundred steps (+0x12b0).
    pct: i32,
}

impl Screen for Prizes {
    fn ids(&self) -> &[u16] {
        &[CUP_PRIZES]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::CupPrizes { slot, country, number, .. } = args else { return };
        self.country = country;
        self.number = number;
        let game = cx.game;
        // Seeded from the club's prize record (`FUN_004e2dfa`).
        self.rungs = cx.state.records.as_ref().map_or([0; 4], |records| {
            let team = records.team(u16::from(country), u16::try_from(number).unwrap_or(0));
            [PRIZES, PRIZES + 10, PRIZES + 20, PRIZES + 30].map(|at| {
                team.map_or(0, |t| t.get::<i16>(club(at)))
            })
        });
        self.pct = 0;
        // The cup's name in the caption (the table at `0x883470` under
        // the club's country, `FUN_004e3138`'s 0x40000000 branch).
        set(view, dialog, CAPTION_ID, game.text(2048 + u16::from(slot)).to_owned());
        // The four bars at their rungs, each label its money.
        for (k, (bar, line, ladder)) in BARS.iter().enumerate() {
            let pos = ladder.pos(self.rungs[k]);
            if let Some(c) = control(dialog, *bar) {
                let handle = slider::handle_for(&dialog.controls[c], ladder.max() + 1);
                if let Some(value) = view.value_mut(c) {
                    value.range = (0, ladder.max());
                    value.value = pos;
                    value.handle = Some(handle);
                }
            }
            set(view, dialog, *line, money(game, i32::from(self.rungs[k])));
        }
        // The entry-money bar at 0, its line too.
        if let Some(c) = control(dialog, PCT) {
            let handle = slider::handle_for(&dialog.controls[c], 1001);
            if let Some(value) = view.value_mut(c) {
                value.range = (0, 1000);
                value.value = 0;
                value.handle = Some(handle);
            }
        }
        set(view, dialog, PCT_LINE, money(game, 0));
        self.show_total(game, view, dialog);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let game = cx.game;
        match target {
            // OK closes; the opener's write-back happens here.
            Target::Button(c) if control(dialog, OK) == Some(c) => {
                self.write(cx);
                Outcome::Close(Reply::Ok)
            }
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } => {
                let pos = view.value(c).map_or(0, |v| v.value);
                if let Some(k) = BARS.iter().position(|(bar, _, _)| control(dialog, *bar) == Some(c)) {
                    let (bar, line, ladder) = BARS[k];
                    let _ = bar;
                    self.rungs[k] = ladder.rung(pos);
                    set(view, dialog, line, money(game, i32::from(self.rungs[k])));
                    self.show_total(game, view, dialog);
                } else if control(dialog, PCT) == Some(c) {
                    self.pct = pos;
                    set(view, dialog, PCT_LINE, money(game, pos * 100));
                }
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }
}

impl Prizes {
    /// The payout line (`FUN_004e3c28`): the replica sums the four
    /// ladders where the original's payout table (`FUN_00719d27`) is not
    /// decoded.
    fn show_total(&self, game: &Game, view: &mut View, dialog: &Dialog) {
        let sum: i32 = self.rungs.map(i32::from).iter().sum();
        set(view, dialog, TOTAL, money(game, sum));
    }

    /// The opener's write-back (`FUN_007a0bfd` after the modal, its
    /// 0x40000000 branch): the four ladders to the club's next round and
    /// the entry money in hundred steps to `+0x4c8`.
    fn write(&self, cx: &mut Cx) {
        if let Some(records) = cx.state.records.as_mut() {
            if let Some(team) = records.team_mut(u16::from(self.country), u16::try_from(self.number).unwrap_or(0)) {
                for (k, at) in [SET, SET + 10, SET + 20, SET + 30].iter().enumerate() {
                    team.put::<i16>(club(*at), self.rungs[k]);
                }
                team.put::<i32>(club(ENTRY), self.pct * 100);
            }
        }
    }
}

/// Dialog 341: the entry money won for the rounds behind.
#[derive(Default)]
pub struct Bonus {
    country: u8,
    number: i16,
    /// The entry money in hundred steps (+0x9f4).
    pct: i32,
}

impl Screen for Bonus {
    fn ids(&self) -> &[u16] {
        &[CUP_BONUS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::CupPrizes { slot, country, number, round, .. } = args else { return };
        self.country = country;
        self.number = number;
        self.pct = 0;
        let game = cx.game;
        // The cup's name (`FUN_004e4296`'s 0x40000000 branch, the table
        // at `0x883470`).
        let name = game.text(2048 + u16::from(slot)).to_owned();
        set(view, dialog, CAPTION_ID, name.clone());
        for id in BONUS_NAMES {
            set(view, dialog, id, name.clone());
        }
        // The round's name from 161's table; the runtime table
        // `0xae5940` behind the original's line is not read here.
        if let Some(c) = control(dialog, BONUS_HIDDEN) {
            view.controls[c].hidden = true;
        }
        let round_name = super::cup_results::ROUND_NAMES
            .get(usize::try_from(round).unwrap_or(0))
            .map_or_else(String::new, |&t| game.text(t).to_owned());
        set(view, dialog, BONUS_ROUND, round_name);
        // The entry bar, 0 to 1000 hundred-steps.
        if let Some(c) = control(dialog, BONUS_PCT) {
            let handle = slider::handle_for(&dialog.controls[c], 1001);
            if let Some(value) = view.value_mut(c) {
                value.range = (0, 1000);
                value.value = 0;
                value.handle = Some(handle);
            }
        }
        set(view, dialog, BONUS_PCT_LINE, money(game, 0));
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            // OK closes; the opener writes its constants and the money.
            Target::Button(c) if control(dialog, BONUS_OK) == Some(c) => {
                self.write(cx);
                Outcome::Close(Reply::Ok)
            }
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. }
                if control(dialog, BONUS_PCT) == Some(c) =>
            {
                self.pct = view.value(c).map_or(0, |v| v.value);
                set(view, dialog, BONUS_PCT_LINE, money(cx.game, self.pct * 100));
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }
}

impl Bonus {
    /// The opener's write-back for 341: the four round prizes as its
    /// constants (`DAT_00a3b41c` 15 and `DAT_00a3b414` 25 three) and the
    /// entry money to `+0x4c8`.
    fn write(&self, cx: &mut Cx) {
        if let Some(records) = cx.state.records.as_mut() {
            if let Some(team) = records.team_mut(u16::from(self.country), u16::try_from(self.number).unwrap_or(0)) {
                for (k, at) in [SET, SET + 10, SET + 20, SET + 30].iter().enumerate() {
                    team.put::<i16>(club(*at), [15, 25, 25, 25][k]);
                }
                team.put::<i32>(club(ENTRY), self.pct * 100);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ladders_hold_the_computed_tables() {
        assert_eq!(Ladder::Small.rung(0), 5);
        assert_eq!(Ladder::Small.rung(10), 15);
        assert_eq!(Ladder::Small.rung(35), 40);
        assert_eq!(Ladder::Middle.rung(15), 25);
        assert_eq!(Ladder::Middle.rung(80), 90);
        assert_eq!(Ladder::Big.rung(0), 50);
        assert_eq!(Ladder::Big.rung(25), 100);
        assert_eq!(Ladder::Big.rung(80), 150);
    }

    #[test]
    fn a_bar_step_round_trips_its_rung() {
        for ladder in [Ladder::Small, Ladder::Middle, Ladder::Big] {
            for pos in 0..=ladder.max() {
                let rung = ladder.rung(pos);
                assert_eq!(ladder.pos(rung), pos.min(ladder.max().min(
                    if ladder == Ladder::Big { 50 } else { ladder.max() }
                )));
            }
        }
        // Seeded money below the first rung and above the last clamps.
        assert_eq!(Ladder::Middle.pos(0), 0);
        assert_eq!(Ladder::Middle.pos(500), 80);
    }

    #[test]
    fn money_drops_a_positive_sign() {
        let parts = |v: i64| vec![" ".to_owned(), v.to_string()];
        assert_eq!(money_in("%s %d DM", &parts(123), true), "123 DM");
        assert_eq!(money_in("%s %d DM", &["-".to_owned(), "123".to_owned()], false), "- 123 DM");
    }
}
