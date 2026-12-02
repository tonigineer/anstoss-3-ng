//! The break's talk with one man (dialog 497, `CDiEinzelgespraechHalbzeit`,
//! opened by the break's tactics' "Einzelgespräch",
//! `OnClicked_IDC_HALBZEIT_EINZELGESPRAECHE_004c1aed`): once a break
//! the manager praises, criticises, builds up or wakes up one of the men
//! on the pitch, and the man answers.
//!
//! The list (`FUN_00490936`) holds the places of the club's formation
//! (+0xa9a) whose man is a real one (under 0x4269) and stands graded on
//! the pitch (`FUN_00657fb0`), with his grade at the 45th minute
//! (`FUN_006580b2(match, id, 0x2d)`). Each talk sets the break's flag
//! (the dialog's +0x1820, which its opener lays back on the block's
//! +0x210) and weighs the man's grade, the others' grades, his age
//! (`FUN_006ff01b`), his form today (`FUN_006ff037`), how content he is
//! with trainer, team and club together (`FUN_006ff14d`) and the
//! traits of his handle's +0x10 and +0x12 (the record's two trait
//! words): his answer is a text of `ereignis.saq` with his name, his
//! contentment with the trainer moves (`FUN_007007a1`), and his part in
//! the match (`FUN_004905e8` over `FUN_00658864`), which the replica
//! keeps on the break for the match it has already played.
//!
//! Criticising a man who played well, or building up one who needs it
//! not, with a mole among the eleven and the bench (`FUN_006493e0`)
//! reaches the press: the headlines 0x6a1 and 0x6a2 (`FUN_00789c32`)
//! are not posted, as elsewhere, the press round is stepped
//! (`FUN_0069fe73(1)`).

use chrono::NaiveDate;

use crate::halftime::Break;
use crate::live::Shown;
use crate::random::Random;
use crate::records::{Player, Records};

/// The talks, as the dialog's buttons 6240 to 6243 hold them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Talk {
    /// "Spieler loben" (`OnClicked_IDC_LOBEN_00490cfe`).
    Praise,
    /// "Spieler kritisieren" (`OnClicked_IDC_KRITISIEREN_0049125a`).
    Criticise,
    /// "Spieler aufbauen" (`OnClicked_IDC_AUFBAUEN_00491c2d`).
    BuildUp,
    /// "Spieler aufwecken" (`OnClicked_IDC_AUFWECKEN_004920d0`).
    WakeUp,
}

/// The ids from which a man is a manager who plays, not one listed.
const FIRST_MANAGER: u16 = 0x4269;
/// A grade byte's tenths and its marks; a man graded on the pitch bears
/// one (`FUN_00657fb0`).
const TENTHS: u8 = 0x3f;
const MARKS: u8 = 0xc0;
/// A national team's number (club +0x103), whose break hides no mole.
const NATIONAL: i16 = 200;

/// The second trait word's bits (the handle's +0x12): "Führungsperson",
/// "Hitzkopf", "Phlegma", "Musterprofi", "Sensibelchen", "Starallüren";
/// the first word's "Kämpfernatur" (+0x10).
const LEADER: u16 = 0x1;
const HOTHEAD: u16 = 0x2;
const PHLEGM: u16 = 0x20;
const MODEL_PRO: u16 = 0x100;
const SENSITIVE: u16 = 0x400;
const STAR: u16 = 0x800;
const FIGHTER: u16 = 0x1;

/// What a talk did to the man beside his answer: his part in the match,
/// his contentment with the trainer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Moved {
    lift: i16,
    trainer: i32,
}

/// The men the dialog lists, in the formation's order.
pub fn listed(b: &Break) -> Vec<Shown> {
    b.eleven.iter().copied().filter(|s| s.id != 0 && s.id < FIRST_MANAGER && s.grade & MARKS != 0).collect()
}

/// A listed man's grade at the break in tenths; 3.5 for a man the match
/// did not enter.
pub fn grade(s: &Shown) -> u8 {
    s.grade & TENTHS
}

/// How content he is with trainer, team and club together, 0 to 120
/// (`FUN_006ff14d`).
pub fn content(p: &Player) -> i32 {
    let parts = crate::mood::parts(p);
    ((parts[0] + parts[1] + parts[2]) / 3).clamp(0, crate::mood::MOST)
}

/// Talks to the man, once a break: his answer's text, none when he is
/// not listed or the break has had its talk.
pub fn talk(records: &mut Records, b: &mut Break, man: u16, talk: Talk, today: NaiveDate, random: &mut Random) -> Option<u16> {
    if b.spoken {
        return None;
    }
    let listed = listed(b);
    let own = grade(listed.iter().find(|s| s.id == man)?);
    let others: Vec<(u16, u8)> = listed.iter().filter(|s| s.id != man).map(|s| (s.id, grade(s))).collect();
    let p = records.player(man)?;
    let age = crate::statistics::age_on(p, today);
    let form = crate::statistics::form_today(p);
    let content = content(p);
    let [first, second] = p.traits();
    let keeper = p.positions()[0] == crate::world::GOALKEEPER;
    b.spoken = true;
    let coin = |random: &mut Random, zero: u16, one: u16| if random.below(2) == 0 { zero } else { one };
    let (text, moved) = match talk {
        Talk::Praise => {
            // Praise for a man graded worse than three whom more than
            // two better men watch angers them.
            let better = others.iter().filter(|&&(_, g)| g < own).count();
            if own > 30 && better > 2 {
                let text = 2010 + random.below(4) as u16;
                for &(id, _) in &others {
                    if let Some(p) = records.player_mut(id) {
                        crate::mood::change_trainer(p, -2);
                    }
                }
                (text, Moved::default())
            } else {
                let draw = random.below(100);
                let lift = if draw < 45 { 3 } else if draw < 90 { 2 } else { 1 };
                let text = match () {
                    _ if second & STAR != 0 => coin(random, 2002, 2001),
                    _ if age < 22 => coin(random, 2004, 2003),
                    _ if form < 16 && second & LEADER == 0 => coin(random, 2009, 2008),
                    _ if form < 16 => 2007,
                    _ => coin(random, 2006, 2005),
                };
                (text, Moved { lift, trainer: 0 })
            }
        }
        Talk::Criticise => {
            let worse = others.iter().filter(|&&(_, g)| g > own).count();
            if own >= 45 {
                match () {
                    _ if second & MODEL_PRO != 0 || age < 22 => {
                        let moved = if random.below(2) == 0 {
                            Moved { lift: -3, trainer: -2 }
                        } else {
                            Moved { lift: 3, trainer: 2 }
                        };
                        (2014, moved)
                    }
                    _ if second & LEADER != 0 || first & FIGHTER != 0 => {
                        (coin(random, 2016, 2015), Moved { lift: 2, trainer: 0 })
                    }
                    _ if second & PHLEGM != 0 || content < 70 => (2017 + random.below(4) as u16, Moved::default()),
                    _ if second & HOTHEAD != 0 => (coin(random, 2022, 2021), Moved { lift: -3, trainer: -5 }),
                    _ if worse <= 3 => (2023, Moved { lift: random.below(2) as i16 + 1, trainer: 0 }),
                    _ => (2024, Moved { lift: -3, trainer: -3 }),
                }
            } else {
                press(records, b, false);
                // The handle's +0x80 byte, above nought, would answer
                // 2028 before the young man's 2029: no code fills it.
                match () {
                    _ if age > 22 || second & (HOTHEAD | STAR) != 0 => {
                        (coin(random, 2026, 2025), Moved { lift: 0, trainer: -20 })
                    }
                    _ if content < 70 => (2027, Moved { lift: -3, trainer: -15 }),
                    _ if age < 22 || second & SENSITIVE != 0 => (2029, Moved { lift: -6, trainer: -10 }),
                    _ if second & LEADER != 0 || first & FIGHTER != 0 => (2030, Moved { lift: 0, trainer: -2 }),
                    _ => (2031 + random.below(3) as u16, Moved { lift: -3, trainer: -5 }),
                }
            }
        }
        Talk::BuildUp => {
            // A man playing badly needs it; one between 3.5 and 4.5 too
            // while his side leads, or after his own goal. The ledger's
            // low two bits at 1 (`FUN_00658583`) with his side a goal
            // behind would count as well: nothing writes them.
            let [ours, theirs] = b.own_goals();
            let needs = own >= 45 || (own > 35 && (ours > theirs || b.own_netters.contains(&man)));
            if needs {
                let lift = random.below(2) as i16 + 1;
                let text = if form < 11 || man % 10 < 6 || keeper {
                    2035 + random.below(3) as u16
                } else {
                    2034
                };
                (text, Moved { lift, trainer: 0 })
            } else {
                press(records, b, true);
                (2038 + random.below(4) as u16, Moved { lift: -2, trainer: -5 })
            }
        }
        Talk::WakeUp => {
            if own > 45 && age >= 22 && second & SENSITIVE == 0 {
                (coin(random, 2043, 2042), Moved { lift: 3, trainer: 0 })
            } else {
                (coin(random, 2045, 2044), Moved { lift: -3, trainer: -10 })
            }
        }
    };
    if moved.lift != 0 {
        b.lift = Some((man, moved.lift));
    }
    if moved.trainer != 0
        && let Some(p) = records.player_mut(man)
    {
        crate::mood::change_trainer(p, moved.trainer);
    }
    Some(text)
}

/// A mole among the club's eleven and bench (`FUN_006493e0`) tells the
/// press: of a man criticised for a good half (0x6a1), or, `built` up,
/// of one built up who needed it not while the club stands in its
/// league's relegation places between its 11th and 24th matchday (0x6a2,
/// `FUN_00692744`, `FUN_00677d72`).
fn press(records: &mut Records, b: &Break, built: bool) {
    let (country, number) = b.club;
    let Ok(number) = u16::try_from(number) else { return };
    if b.club.1 == NATIONAL {
        return;
    }
    let Some(team) = records.team(country.into(), number) else { return };
    let men = team.lineup().into_iter().chain(team.bench());
    let mole = men
        .filter(|&id| id != 0)
        .any(|id| records.player(id).is_some_and(|p| p.shown() & crate::news::MOLE != 0));
    if !mole {
        return;
    }
    if built {
        let matchdays = crate::league::matchdays(records, team);
        if !(11..25).contains(&matchdays) || !crate::career::going_down(records, (country, number)) {
            return;
        }
    }
    if let Some(team) = records.team_mut(country.into(), number) {
        team.set_training_flags(crate::news::step_press(team.training_flags()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(id: u16, tenths: u8) -> Shown {
        Shown { id, grade: 0x80 | tenths, ..Shown::default() }
    }

    #[test]
    fn the_list_holds_the_graded_real_men() {
        let mut b = Break::default();
        b.eleven[0] = shown(5, 30);
        b.eleven[1] = Shown { id: 6, grade: 30, ..Shown::default() };
        b.eleven[2] = shown(17_001, 30);
        b.eleven[3] = shown(7, 45);
        let ids: Vec<u16> = listed(&b).iter().map(|s| s.id).collect();
        assert_eq!(ids, [5, 7]);
        assert_eq!(grade(&listed(&b)[1]), 45);
    }
}
