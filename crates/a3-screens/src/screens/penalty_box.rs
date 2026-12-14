//! A marked match's shootout kick in its box (dialog 340,
//! `CTorboxElfer`), which the match screen opens with the goal boxes on
//! (the message 0xb9 that `FUN_0065c545` posts from the detailed roll,
//! `FUN_0073e017`, behind each kick with a taker). Its statics
//! (`FUN_005904fc`): the first club (0x111a), "- %s" with the second
//! (0x111b), 0xb27 for a goal or 0xb28 for a miss with the kicking club's
//! phrases (0x1119, `FUN_00733401`), the shootout's score "%d : %d"
//! (0x111c), the taker's name (0x111e, `FUN_006feb4d`) and, for a miss,
//! 0xb29 below it (0x111d). A thread closes it after 3.5 seconds
//! (`FUN_00590881` waiting 0xdac ms, then the message 0xc000,
//! `OnUserC000_00590904`).

use a3_core::live::PenaltyBox;

use super::{Args, Cx, Outcome, Reply, Screen, set};
use crate::pointer::Target;
use crate::view::View;

pub(crate) const PENALTY_BOX: u16 = 340;
/// The statics (`FUN_0059040e`).
const KICK: u16 = 0x1119;
const FIRST: u16 = 0x111a;
const SECOND: u16 = 0x111b;
const SCORE: u16 = 0x111c;
const MISSED_LINE: u16 = 0x111d;
const TAKER: u16 = 0x111e;
/// The kick's line for a goal and for a miss, and the miss's own line.
const SCORED: u16 = 0xb27;
const MISSED: u16 = 0xb28;
const MISS_NOTE: u16 = 0xb29;
/// How long it stands (+0xa8c).
const STANDS: f32 = 3.5;

#[derive(Default)]
pub struct PenaltyBoxScreen {
    timer: f32,
}

impl Screen for PenaltyBoxScreen {
    fn ids(&self) -> &[u16] {
        &[PENALTY_BOX]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        self.timer = 0.0;
        let Args::PenaltyBox(b) = args else { return };
        for (id, text) in texts(cx, &b) {
            set(view, dialog, id, text);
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

/// The statics' texts; the miss's line only for a miss.
pub(crate) fn texts(cx: &Cx, b: &PenaltyBox) -> Vec<(u16, String)> {
    let records = cx.state.records.as_ref();
    let game = cx.game;
    let club = |(country, number): (u8, i16)| game.club_name(records, country, number);
    let (country, number) = b.sides[usize::from(!b.first_kicks)];
    let slot = game.world.slot_of(u16::from(country)).unwrap_or(0);
    let line = if b.missed { MISSED } else { SCORED };
    let kick = game.with_club(game.text(line), (slot, usize::try_from(number).unwrap_or(0)));
    let taker = records.and_then(|r| r.known_as(b.taker)).unwrap_or_default();
    let mut texts = vec![
        (FIRST, club(b.sides[0])),
        (SECOND, format!("- {}", club(b.sides[1]))),
        (KICK, kick),
        (SCORE, format!("{} : {}", b.score[0], b.score[1])),
        (TAKER, taker),
    ];
    if b.missed {
        texts.push((MISSED_LINE, game.text(MISS_NOTE).to_owned()));
    }
    texts
}
