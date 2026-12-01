//! The match screen (dialog 203, `CSpielBildschirm`): while the day's
//! matches walk their minutes, the human clubs' matches show live, up to
//! four, each on its page.
//!
//! The original runs the screen beside the walk in text mode or with the
//! goal boxes (the game option "Spieldarstellung", byte 0x10 of the
//! switches at `0xb5d13c`, at 0x1b or 0x22) with the switch 0x13 on, once
//! the day's row holds a human's match (`FUN_006f3b7a`: `DAT_01bad05c`);
//! the 3D modes take their own way and "Aus" none. Both play the minutes
//! alike (`FUN_006f352e` with its third parameter one), so the replica
//! walks the day as before and the screen replays what the walk logged,
//! a minute at a time: the clubs, the crowd, both sides' tactics and
//! elevens, the score as it stood.

use crate::matches::Fixture;
use crate::records::{Records, Team};
use crate::sim;

/// The game option "Spieldarstellung" and the switch the live display
/// needs on (bytes 0x10 and 0x13 of the switches at `0xb5d13c`).
const DISPLAY: usize = 0x10;
const DISPLAY_ON: usize = 0x13;
/// Text mode and the goal boxes run the match screen (`FUN_006f3b7a`).
const TEXT_MODE: u8 = 0x1b;
const GOAL_BOXES: u8 = 0x22;
/// The pages the screen has, one to four matches (`CSpiel1` to `CSpiel4`,
/// the screen's +0x1994).
pub const MOST: usize = 4;
/// A human's settings of the live display (the four objects at
/// `0x1bdd618`, 0x28 apart): the speed of play at +0x23 on a day with a
/// human's match (+0x24 without), which the screen's slider sets
/// (`OnClicked_IDC_SPIEL_SCHIEBER_SPIELGESCHWINDIGKEIT`).
const SETTINGS: &str = "0x1bdd618";
const SPEED: usize = 0x23;
/// A minute of the walk waits `1200 - 30·speed` milliseconds, five at
/// least (`FUN_006f46bd`).
const MINUTE_MS: (i32, i32, i32) = (1200, 30, 5);

/// Whether the day's human matches show on the match screen: the display
/// in text mode or with the goal boxes, its switch on.
pub fn shown(records: &Records) -> bool {
    let options = records.globals.game_options();
    matches!(options[DISPLAY], TEXT_MODE | GOAL_BOXES) && options[DISPLAY_ON] == 1
}

/// How long a minute of the walk stands for the human `number` (1 to 4),
/// in seconds.
pub fn minute_secs(records: &Records, number: usize) -> f32 {
    let speed = records
        .block(&format!("{SETTINGS}[{}]", number.clamp(1, MOST) - 1))
        .and_then(|b| b.get(SPEED).copied())
        .map_or(0, i32::from);
    (MINUTE_MS.0 - MINUTE_MS.1 * speed).max(MINUTE_MS.2) as f32 / 1000.0
}

/// A human's match as the screen shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveMatch {
    /// Home side first, by country and number.
    pub sides: [(u8, i16); 2],
    pub fixture: Option<Fixture>,
    /// The crowd the walk reckoned.
    pub attendance: i32,
    /// Which sides a human coaches: only theirs may change the tactic
    /// (`FUN_00542270` over the record's +0x24/+0x25).
    pub humans: [bool; 2],
    /// Each side's way of playing as each half kicks off, by the names of
    /// "Spielweise" (the live block's +0x26/+0x28, the record's side
    /// +0x30).
    pub tilts: [[u8; 2]; 2],
    /// Each side's eleven as it kicked off, by id.
    pub elevens: [[u16; 11]; 2],
    /// Each goal's minute and side (1 home, 2 away), in order.
    pub goals: Vec<(u8, u8)>,
}

impl LiveMatch {
    /// The score once the minute is played.
    pub fn score_at(&self, minute: i16) -> [u8; 2] {
        let mut score = [0u8; 2];
        for &(at, side) in &self.goals {
            if i16::from(at) <= minute && (1..=2).contains(&side) {
                score[usize::from(side - 1)] += 1;
            }
        }
        score
    }
}

/// The day's human matches before the walk, up to four: the sides, the
/// competition, who coaches them and how they mean to play.
pub fn before(records: &Records, fixtures: &[([(u8, i16); 2], Fixture)]) -> Vec<LiveMatch> {
    let team = |(country, number): (u8, i16)| records.team(country.into(), u16::try_from(number).ok()?);
    fixtures
        .iter()
        .take(MOST)
        .map(|&(sides, fixture)| LiveMatch {
            sides,
            fixture: Some(fixture),
            humans: sides.map(|(country, number)| crate::statistics::is_human(records, country, number)),
            tilts: [sides.map(|side| team(side).map_or(0, Team::style)); 2],
            ..LiveMatch::default()
        })
        .collect()
}

/// What the walk left of a match: its sides, the goals' log and the
/// elevens it kicked off with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Walked {
    pub sides: [(u8, i16); 2],
    pub goals: Vec<(u8, u8)>,
    pub elevens: [[u16; 11]; 2],
    pub tilts: [[u8; 2]; 2],
}

impl Walked {
    pub fn of(m: &sim::Match) -> Self {
        Self {
            sides: [(m.ids[0] as u8, m.ids[1] as i16), (m.ids[2] as u8, m.ids[3] as i16)],
            goals: m.goal_log.iter().copied().take_while(|g| g.1 != 0).collect(),
            elevens: [m.sides[0].started, m.sides[1].started],
            tilts: m.tilts,
        }
    }
}

/// The walk's logs and crowds into the matches.
pub fn after(live: &mut [LiveMatch], walked: &[Walked], faced: &[crate::matches::Faced]) {
    for m in live {
        if let Some(w) = walked.iter().find(|w| w.sides == m.sides) {
            m.goals = w.goals.clone();
            m.elevens = w.elevens;
            m.tilts = w.tilts;
        }
        if let Some(f) = faced.iter().find(|f| f.sides == m.sides) {
            m.attendance = f.attendance;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_stands_as_the_minute_has_it() {
        let m = LiveMatch { goals: vec![(12, 2), (45, 1), (88, 1)], ..LiveMatch::default() };
        assert_eq!(m.score_at(0), [0, 0]);
        assert_eq!(m.score_at(12), [0, 1]);
        assert_eq!(m.score_at(45), [1, 1]);
        assert_eq!(m.score_at(90), [2, 1]);
    }

    #[test]
    fn the_walk_logs_each_goal_with_its_minute() {
        let mut m = sim::Match::default();
        m.goal_log[0] = (7, 1);
        m.goal_log[1] = (60, 2);
        assert_eq!(Walked::of(&m).goals, vec![(7, 1), (60, 2)]);
    }
}
