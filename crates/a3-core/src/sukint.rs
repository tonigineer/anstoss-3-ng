//! The trainer's interview after his club's league match (dialog 444,
//! `IDD_SUKINTERVIEW`, "ANSTOSS3 - Trainerinterview"). The settlement
//! walking the day's row of matches (`FUN_006f0efd`) hands every league
//! match between two managed clubs that did not draw to `FUN_0072868d`:
//! it rolls the match's four question sections (`FUN_0078a810` at 6, 5,
//! 6 and 7 questions, rerolled while the drawn question's fact does not
//! hold) and stores which was asked (`FUN_00728f20`, keeping the last
//! two). `FUN_0072853d` then posts the dialog for every club's own match
//! — the manager answering is asked the winner's two sections, 0 and 2,
//! or the loser's, 1 and 3. The words stand in `texte/sukint.txt`; the
//! names go into `%1` (the interviewed trainer) and `%2` (his opposing
//! manager). Nothing else reads the answers back.

use crate::records::{Records, Team};

/// The four sections' question counts (`FUN_0072868d`'s rolls).
const COUNTS: [u32; 4] = [6, 5, 6, 7];
/// A trainer stands long at his club past a year on the day
/// (`FUN_006fe28c` over club +0x90 … +0x92 against the game's date).
const A_YEAR: i32 = 364;
/// The number of a national side's club (`FUN_00677428`).
const NATIONAL_SIDE: u16 = 200;

/// What the dialog asks the human: his two sections in order, and the
/// names the lines take.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Interview {
    /// The interviewed trainer, `%1`.
    pub first: String,
    /// His opposing manager, `%2`.
    pub second: String,
    /// Section and question of each page to come, the winner's sections
    /// 0 and 2 or the loser's 1 and 3.
    pub asked: Vec<(usize, usize)>,
    /// The next of them the dialog shows.
    pub at: usize,
}

impl Interview {
    /// The page now standing: its section and question.
    pub fn page(&self) -> Option<(usize, usize)> {
        self.asked.get(self.at).copied()
    }

    /// The page was answered; whether another follows.
    pub fn go_on(&mut self) -> bool {
        self.at += 1;
        self.at < self.asked.len()
    }
}

/// The two sections a club answers, winner's or loser's.
fn sections(winner: bool) -> [usize; 2] {
    if winner {
        [0, 2]
    } else {
        [1, 3]
    }
}

/// The match's facts (`FUN_0072868d`'s locals), the winner's side
/// first: the goal difference, the two clubs' strengths on the day
/// (club +0xdf2, [`crate::sim::Side::day`]) apart, the two clubs'
/// standing bits (club +0xa2 & 0x7000) apart — a read the replica
/// documents no further, so it keeps the original's —, both trainers
/// long at their clubs, the loser's confidence and its last matchdays,
/// and its cards.
struct Facts {
    margin: i32,
    day_apart: i32,
    standing_apart: i32,
    both_long: bool,
    losing_confidence: i32,
    last_matchdays: bool,
    going_down: bool,
    no_cards: bool,
}

/// The months a trainer stands at his club (club +0x90 day, +0x91
/// month, +0x92 year, `FUN_006fe28c`).
fn months(records: &Records, team: &Team) -> i32 {
    let hired = crate::goodbye::day_number(
        i32::from(team.get::<u8>(0x90)),
        i32::from(team.get::<u8>(0x91)),
        i32::from(team.get::<u16>(0x92)),
    );
    let [d, m, y] = records.globals.date().map(|w| i32::from(w as i16));
    crate::goodbye::day_number(d, m, y) - hired
}

/// Whether the drawn question's fact holds (`FUN_0078a810`'s extra
/// condition); questions the decompile leaves unconditional stand
/// always. The two conditions whose second half the decompile garbled
/// — the second section's fourth question and the third section's
/// second — stand as the readable half reads, ever true. The fourth
/// question of the first section weighs a copy `FUN_0072868d` keeps at
/// the winner's own goal difference, never under −5; the third of its
/// third section weighs a goal expectation the original never brings
/// over five.
fn holds(section: usize, question: usize, facts: &Facts) -> bool {
    let q = question + 1;
    match (section, q) {
        // The winner's first section.
        (0, 2) => facts.margin == 1,
        (0, 3) => facts.day_apart < -12,
        (0, 4) => false,
        (0, 5) => facts.both_long,
        // The loser's first section.
        (1, 3) => facts.margin > 2,
        (1, 4) => true,
        // The winner's second section.
        (2, 2) => facts.day_apart < 0,
        (2, 3) => false,
        (2, 4) => facts.standing_apart < -2 && facts.day_apart < -5,
        (2, 5) => facts.both_long,
        // The loser's second section.
        (3, 1) => facts.standing_apart < -2,
        (3, 2) => facts.losing_confidence < 60,
        // The same question asked of a second manager's board, which
        // stands posted for no club of the played leagues (`FUN_00406b4f`).
        (3, 3) => false,
        (3, 4) => facts.last_matchdays && facts.going_down,
        (3, 5) => facts.margin > 2,
        (3, 6) => facts.no_cards,
        _ => true,
    }
}

/// The manager a club answers with: its human's name, else its staff's
/// first trainer as a person of the pool ([`crate::court`]'s read).
fn manager_name(records: &Records, team: &Team) -> Option<String> {
    if team.humans()[0] != 0 {
        let boss = records.managers.get(usize::from(team.humans()[0]) - 1)?;
        return Some(format!("{} {}", boss.first_name(), boss.last_name()));
    }
    let staff = team.staff();
    let person = if staff[0] != 0 { staff[0] } else { staff[1] };
    let names = records.persons.get(usize::from(person))?.names();
    Some(format!("{} {}", records.name(names[0]), records.name(names[1])))
}

/// The board's confidence of the club's manager ([`crate::stock`]),
/// posted for no club outside the humans — a computer club's trainer
/// stands safe.
fn confidence(records: &Records, team: &Team) -> i32 {
    match usize::from(team.humans()[0]).checked_sub(1) {
        Some(slot) => crate::stock::confidence(records, slot),
        None => 100,
    }
}

/// The league matchdays still to play (`FUN_00692997` less the played
/// [`crate::league::matchdays`]).
fn matchdays_left(records: &Records, team: &Team) -> i32 {
    crate::development::season_matches(records, u16::from(team.country()), team.level())
        - crate::league::matchdays(records, team) as i32
}

/// The interviews the day's row calls for: every league match between
/// two managed clubs that did not draw rolls its four sections, and
/// the first of them a human played leaves his two questions
/// ([`sections`]). The original rolls within the settlement's walk of
/// the row, `FUN_006f0efd`; the replica rolls the row whole once it
/// stands played.
pub fn settle(records: &Records, row: &[crate::sim::Match], random: &mut crate::random::Random) -> Option<Interview> {
    // A game with fewer than two managers standing speaks no interview
    // (`FUN_0072868d`'s opening `DAT_00b5cbce < 2`).
    if records.globals.humans() < 2 {
        return None;
    }
    let mut human = None;
    for m in row {
        // Leagues only — the settlement's walk hands on the day's cup
        // and European kinds (`FUN_006f0efd`) —, no draw, no national
        // side, both clubs managed.
        if m.kind & 0x7f00_0000 != 0 || m.goals[0] == m.goals[1] {
            continue;
        }
        let (Some(h), Some(a)) = (records.team(m.ids[0], m.ids[1]), records.team(m.ids[2], m.ids[3])) else {
            continue;
        };
        if m.ids[1] == NATIONAL_SIDE || m.ids[3] == NATIONAL_SIDE {
            continue;
        }
        let (Some(hn), Some(an)) = (manager_name(records, h), manager_name(records, a)) else {
            continue;
        };
        let (w, l) = if m.goals[0] > m.goals[1] { (0, 1) } else { (1, 0) };
        let (sw, sl) = (&m.sides[w], &m.sides[l]);
        let (tw, tl) = if w == 0 { (h, a) } else { (a, h) };
        let facts = Facts {
            margin: i32::from(m.goals[w]) - i32::from(m.goals[l]),
            day_apart: i32::from(sw.day[0]) - i32::from(sl.day[0]),
            standing_apart: i32::from((tw.get::<u16>(0xa2) & 0x7000) >> 12)
                - i32::from((tl.get::<u16>(0xa2) & 0x7000) >> 12),
            both_long: months(records, tw) > A_YEAR && months(records, tl) > A_YEAR,
            losing_confidence: confidence(records, tl),
            last_matchdays: matchdays_left(records, tl) < 10,
            going_down: crate::career::going_down(records, (u8::try_from(m.ids[l * 2]).unwrap_or(0), m.ids[l * 2 + 1])),
            no_cards: sl.cautions[0] == 0 && sl.cautions[1] == 0 && sl.reds == 0 && sl.straight_reds == 0,
        };
        let mut asked = Vec::new();
        for (section, &count) in COUNTS.iter().enumerate() {
            let question = loop {
                let q = random.below(count) as usize;
                if holds(section, q, &facts) {
                    break q;
                }
            };
            asked.push((section, question));
        }
        // The dialog stands posted once per club of its own match
        // (`FUN_0072853d`); the replica answers it for the human's
        // first match of the day only.
        for side in 0..2 {
            let team = if side == 0 { h } else { a };
            if human.is_some() || team.humans()[0] == 0 {
                continue;
            }
            let winner = side == w;
            human = Some(Interview {
                first: (if side == 0 { hn.clone() } else { an.clone() }),
                second: (if side == 0 { an.clone() } else { hn.clone() }),
                asked: sections(winner).iter().map(|&s| asked[s]).collect(),
                at: 0,
            });
        }
    }
    human
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winner_answers_his_sections_zero_and_two() {
        assert_eq!(sections(true), [0, 2]);
        assert_eq!(sections(false), [1, 3]);
    }

    #[test]
    fn every_section_keeps_a_pickable_question_even_at_plain_facts() {
        let facts = Facts {
            margin: 0,
            day_apart: 0,
            standing_apart: 0,
            both_long: false,
            losing_confidence: 100,
            last_matchdays: false,
            going_down: false,
            no_cards: false,
        };
        for (section, &count) in COUNTS.iter().enumerate() {
            assert!(
                (0..count as usize).any(|q| holds(section, q, &facts)),
                "section {section} would reroll forever"
            );
        }
        assert!(!holds(0, 1, &facts), "the one-goal question stands with a draw's facts");
        assert!(holds(0, 1, &Facts { margin: 1, ..facts }));
        assert!(holds(3, 6, &facts), "the cardless question stands on its facts");
    }

    #[test]
    fn the_two_pages_answer_themselves_away() {
        let mut interview = Interview { asked: vec![(0, 1), (2, 3)], at: 0, ..Default::default() };
        assert_eq!(interview.page(), Some((0, 1)));
        assert!(interview.go_on(), "the second question follows");
        assert_eq!(interview.page(), Some((2, 3)));
        assert!(!interview.go_on(), "the dialog closes after its two");
        assert_eq!(interview.page(), None);
    }
}
