//! A marked match's chance in its box (dialog 368, `CTorboxChance`,
//! `FUN_0058fa77`) and the no-goal box behind it (dialog 369,
//! `CTorboxKeinTor`, `FUN_00590aaa`), which the match screen opens with
//! the goal boxes on: the pass's end posts 0xc4 for a chance
//! (`FUN_0058f9c9`: the chance box, then the no-goal box) and 0xb9 for a
//! goal (`FUN_00590f69`: the chance box under a throw, then the goal's).
//! The chance box (`FUN_0058fc61`) names the club (4607) under
//! "Möglichkeit für:" and lists "Vorlage von %s" (0xe5f) where a man laid
//! it on; a thread posts 0xc000 after 1.5 seconds (+0xec4), and its first
//! (`OnUserC000_00590038`, `FUN_0058fe9f`) lists the man's line by the
//! chance's kind and stands 2 seconds more, its second closes it. The
//! no-goal box shows "Kein Tor!" (4608), or 0xe65 where the throw said
//! so (`FUN_00590c06`), and closes after 3.5 seconds (+0x5e4).

use a3_core::live::ChanceBox;

use super::finances::printf;
use super::{control, set, Args, Cx, Outcome, Reply, Screen};
use crate::pointer::Target;
use crate::view::View;

pub(crate) const CHANCE_BOX: u16 = 368;
pub(crate) const NO_GOAL_BOX: u16 = 369;
/// The chance box's list and club (+0x6a8, +0x520); the no-goal box's
/// static (+0x520).
const LINES: u16 = 4605;
const CLUB: u16 = 4607;
const NO_GOAL: u16 = 4608;
/// "Vorlage von %s"; the man's line by the kind (`DAT_00b621a8`); the
/// no-goal box's other words.
const LAID_ON: u16 = 0xe5f;
const KINDS: [u16; 4] = [0xe66, 0xe60, 0xe61, 0xe62];
const SAID: u16 = 0xe65;
/// How long the chance box stands before its line and after it, and the
/// no-goal box.
const FIRST: f32 = 1.5;
const THEN: f32 = 2.0;
const STANDS: f32 = 3.5;

/// The name a man goes by (`FUN_006feb4d`).
fn name(cx: &Cx, id: u16) -> String {
    cx.state.records.as_ref().and_then(|r| r.known_as(id)).unwrap_or_default()
}

#[derive(Default)]
pub struct ChanceBoxScreen {
    chance: ChanceBox,
    timer: f32,
    lined: bool,
}

impl ChanceBoxScreen {
    fn push(cx: &Cx, view: &mut View, line: String) {
        if let Some(rows) = control(cx.dialog, LINES).and_then(|c| view.list_mut(c)) {
            rows.rows.push(line);
        }
    }
}

impl Screen for ChanceBoxScreen {
    fn ids(&self) -> &[u16] {
        &[CHANCE_BOX]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        (self.timer, self.lined) = (0.0, false);
        let Args::ChanceBox(c) = args else { return };
        self.chance = c;
        let records = cx.state.records.as_ref();
        let (country, number) = c.sides[c.named.min(1)];
        set(view, cx.dialog, CLUB, cx.game.club_name(records, country, number));
        if let Some(rows) = control(cx.dialog, LINES).and_then(|l| view.list_mut(l)) {
            rows.rows.clear();
        }
        if c.assist != 0 {
            Self::push(cx, view, printf(cx.game.text(LAID_ON), &[&name(cx, c.assist)]));
        }
    }

    fn input(&mut self, _: &mut Cx, _: &mut View, _: Target, _: bool) -> Outcome {
        Outcome::Stay
    }

    fn tick(&mut self, cx: &mut Cx, view: &mut View, seconds: f32) -> Outcome {
        self.timer += seconds;
        if !self.lined && self.timer >= FIRST {
            let c = self.chance;
            if c.man != 0 {
                let text = KINDS[usize::from(c.kind).min(3)];
                Self::push(cx, view, printf(cx.game.text(text), &[&name(cx, c.man)]));
            }
            (self.timer, self.lined) = (0.0, true);
        }
        if self.lined && self.timer >= THEN { Outcome::Close(Reply::Ok) } else { Outcome::Stay }
    }
}

#[derive(Default)]
pub struct NoGoalBoxScreen {
    timer: f32,
}

impl Screen for NoGoalBoxScreen {
    fn ids(&self) -> &[u16] {
        &[NO_GOAL_BOX]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        self.timer = 0.0;
        if let Args::ChanceBox(ChanceBox { said: true, .. }) = args {
            set(view, cx.dialog, NO_GOAL, cx.game.text(SAID).to_owned());
        }
    }

    fn input(&mut self, _: &mut Cx, _: &mut View, _: Target, _: bool) -> Outcome {
        Outcome::Stay
    }

    fn tick(&mut self, _: &mut Cx, _: &mut View, seconds: f32) -> Outcome {
        self.timer += seconds;
        if self.timer >= STANDS { Outcome::Close(Reply::Ok) } else { Outcome::Stay }
    }
}
