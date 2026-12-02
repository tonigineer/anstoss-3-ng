//! A marked match's goal in its box (dialog 279, `CTorboxTor`), which
//! the match screen opens with the goal boxes on (`FUN_00590f69` on the
//! message 0xb9 the walk posts behind the duel, `FUN_0065c3fd`; the walk
//! waits for it). Its statics (`FUN_00591451`): the first club (3813),
//! "- %s" with the second (3814), "Tor für %s" with the scoring club
//! and "%s Minute" with the minute's ordinal as "%s (%s)!" (3812), the
//! score "%d : %d" (3815), the scorer's name (`FUN_006feb4d`) with
//! "(%s Tor)" of his goals' ordinal behind it where the competition
//! counts them (3816), and the man who laid it on, or "Keiner" (3817).
//! A thread closes it after 3.5 seconds (`FUN_00591a75` waiting 0xdac
//! ms, then the message 0xc000, `OnUserC000_00591af8`). The goal's
//! sound (waves/07.wav, louder for the first club's) stays silent.

use a3_core::live::GoalBox;

use super::announcement::ordinal;
use super::finances::printf;
use super::{Args, Cx, Outcome, Reply, Screen, set};
use crate::pointer::Target;
use crate::view::View;

pub(crate) const GOAL_BOX: u16 = 279;
/// The statics (`FUN_0059137e`).
const FIRST: u16 = 3813;
const SECOND: u16 = 3814;
const GOAL: u16 = 3812;
const SCORE: u16 = 3815;
const SCORER: u16 = 3816;
const ASSIST: u16 = 3817;
/// "Tor für %s", "(%s Tor)", "%s Minute", "Keiner".
const GOAL_FOR: u16 = 0x764;
const COUNT: u16 = 0x765;
const MINUTE: u16 = 0x770;
const NOBODY: u16 = 0xc8a;
/// How long it stands (+0x9c8).
const STANDS: f32 = 3.5;

#[derive(Default)]
pub struct GoalBoxScreen {
    timer: f32,
}

impl Screen for GoalBoxScreen {
    fn ids(&self) -> &[u16] {
        &[GOAL_BOX]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        self.timer = 0.0;
        let Args::GoalBox(b) = args else { return };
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

/// The statics' texts.
fn texts(cx: &Cx, b: &GoalBox) -> [(u16, String); 6] {
    let records = cx.state.records.as_ref();
    let game = cx.game;
    let club = |(country, number): (u8, i16)| game.club_name(records, country, number);
    let name = |id: u16| records.and_then(|r| r.known_as(id)).unwrap_or_default();
    let goal = printf(game.text(GOAL_FOR), &[&club(b.sides[b.scoring])]);
    let minute = printf(game.text(MINUTE), &[&ordinal(b.minute)]);
    let mut scorer = name(b.scorer);
    if let Some(n) = b.count {
        scorer.push_str(&printf(game.text(COUNT), &[&ordinal(n)]));
    }
    let assist = if b.assist == 0 { game.text(NOBODY).to_owned() } else { name(b.assist) };
    [
        (FIRST, club(b.sides[0])),
        (SECOND, format!("- {}", club(b.sides[1]))),
        (GOAL, format!("{goal} ({minute})!")),
        (SCORE, format!("{} : {}", b.score[0], b.score[1])),
        (SCORER, scorer),
        (ASSIST, assist),
    ]
}
