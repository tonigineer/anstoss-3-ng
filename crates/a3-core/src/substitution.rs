//! The break's substitutions (dialog 93, `CHalbzeitpause`: taking hold of
//! a man, `FUN_004bd272`, and letting go of him, `FUN_004bd5ca` from
//! `OnLButtonUp_004bce95`), the notice that no more may come on
//! (dialog 23, `CAuswechslungNichtMoeglich`, `FUN_004bd440`) and the talk
//! with the man taken off (dialog 496,
//! `CDiEinzelgespraechNachAuswechslung`, `FUN_00492948`).
//!
//! A man of the bench let go of on a place of the pitch comes on for the
//! man who stood there: the bench's place empties, the man taken off
//! leaves the line-up (`FUN_00414b75`), and the man coming on joins the
//! side's list of the men who played (+0x9e, `FUN_00414c0a`), whose places
//! past the eleven count the substitutions made (+0x44, `FUN_00659053`,
//! at most the allowed +0xc2). With as many made as allowed, taking hold
//! of a bench's place brings dialog 23 instead. Two men of the pitch let
//! go of on each other swap their places.
//!
//! Not yet followed: a man let go of on an empty place of a side with a
//! man sent off (text 1446 over the club's `FUN_006f6bd0` and the side's
//! +0x45) and the question over more than three foreigners on the pitch
//! (`FUN_007058c8` where `DAT_0089e0b8` holds the club's nation), both
//! with the sendings-off and the foreigners the replica's break leaves
//! out; a friendly's count of substitutions (`DAT_00b5d168` for a record
//! whose +0x24 is set); and a man of the pitch moved to a spot of his own
//! (`FUN_004be289` answering −2).

use crate::halftime::{BREAK_MINUTE, Break};
use crate::random::Random;
use crate::records::Records;

/// How many may come on: the side's +0xc2, at 3 for a league or cup
/// match (`FUN_006ef296` for a record whose +0x24 is nought).
pub const ALLOWED: usize = 3;

/// The reasons dialog 496 offers the man taken off (6238's items):
/// "Sollte sich seinen Beifall abholen", "Schonung für das nächste
/// Spiel", "Taktische Gründe", "Mußte irgend etwas ändern",
/// "Spielpraxis für Mitspieler", "Schien müde zu sein", "Schlechte
/// Leistung", "Schnauze voll von ihm".
pub const REASONS: usize = 8;

/// A grade byte's tenths.
const TENTHS: u8 = 0x3f;
/// The grade of a man the half did not grade.
const UNGRADED: u8 = 35;
/// A matchday row's bit for a man who played in it (+0x319).
const PLAYED: u8 = 0x80;
/// The matchdays `FUN_0070607a` looks back over.
const LOOK_BACK: usize = 10;

/// The substitutions made at the break (+0x44, `FUN_00659053`).
pub fn made(b: &Break) -> usize {
    b.came_on.len().min(ALLOWED)
}

/// Whether a place of the bench may be taken hold of (`FUN_004bd272`'s
/// second kind): not with as many made as allowed, which brings dialog
/// 23 whatever the place holds.
pub fn may_bring_on(b: &Break) -> bool {
    made(b) < ALLOWED
}

/// The man of the bench's place `bench` comes on for the man of the
/// pitch's place `field`, as `FUN_004bd5ca` lets go of him: the ids of
/// the man taken off, 0 for an empty place, and of the man coming on;
/// nothing with an empty bench's place or no more allowed. `id` tells a
/// squad index's man.
pub fn bring_on(b: &mut Break, bench: usize, field: usize, id: impl Fn(usize) -> u16) -> Option<(u16, u16)> {
    if !may_bring_on(b) {
        return None;
    }
    let lineup = b.lineup.as_mut()?;
    let on = (*lineup.bench.get(bench)?)?;
    let off = *lineup.field.get(field)?;
    lineup.field[field] = Some(on);
    lineup.bench[bench] = None;
    b.came_on.push(id(on));
    Some((off.map_or(0, &id), id(on)))
}

/// Two men of the pitch let go of on each other swap their places
/// (`FUN_004bd5ca`'s first kind); whether anything moved.
pub fn swap(b: &mut Break, from: usize, to: usize) -> bool {
    let Some(lineup) = b.lineup.as_mut() else { return false };
    if from == to || from >= lineup.field.len() || to >= lineup.field.len() || lineup.field[from].is_none() {
        return false;
    }
    lineup.field.swap(from, to);
    true
}

/// Whether the man taken off asks why (`FUN_00492948`): only a man no
/// injury keeps out (the handle's +0x2c below 1), then one in ten, then
/// a hundred's draw no more than half the minutes left and four for each
/// point of his strength (the handle's +2).
pub fn asks_why(records: &Records, off: u16, random: &mut Random) -> bool {
    let Some(p) = records.player(off) else { return false };
    if crate::training_day::days_out(records, p) >= 1 {
        return false;
    }
    if random.below(10) != 0 {
        return false;
    }
    let odds = i32::from(90 - BREAK_MINUTE) / 2 + 4 * i32::from(p.strength());
    random.below(100) as i32 <= odds
}

/// The man's grade at the break in tenths (`FUN_006580b2` at the 45th
/// minute), from the eleven the walk laid.
pub fn grade(b: &Break, man: u16) -> u8 {
    b.eleven.iter().find(|s| s.id == man && s.grade & !TENTHS != 0).map_or(UNGRADED, |s| s.grade & TENTHS)
}

/// How many matchdays back he last played, looking back ten from the
/// one before `matchdays`; nought for none (`FUN_0070607a`).
fn last_played(rows: &[u8], matchdays: usize) -> usize {
    let first = matchdays.saturating_sub(LOOK_BACK);
    (first..matchdays).rev().find(|&k| rows.get(k).is_some_and(|r| r & PLAYED != 0)).map_or(0, |k| matchdays - k)
}

/// The reason given to the man taken off (`OnClicked_IDC_ART_00493228`)
/// moves his contentment with the trainer (`FUN_007007a1`); what it
/// stands at afterwards (`FUN_007008b9`).
pub fn answer(records: &mut Records, b: &Break, man: u16, reason: usize) -> Option<i32> {
    let grade = grade(b, man);
    let minute = BREAK_MINUTE;
    let [own, other] = b.own_goals().map(i32::from);
    let (country, number) = b.club;
    let matchdays = u16::try_from(number)
        .ok()
        .and_then(|n| records.team(country.into(), n))
        .map_or(0, |t| crate::league::matchdays(records, t))
        + 1;
    let p = records.player(man)?;
    let fresh = crate::lineup::freshness(crate::load::fitness(p));
    let share = i32::from(p.league_matches()) * 100 / matchdays as i32;
    let back = last_played(&p.matchdays(), matchdays);
    let by = match reason {
        0 if grade < 25 && minute > 74 => 5,
        0 if grade < 36 => -2,
        0 => -10,
        1 if fresh < 50 => 2,
        1 if fresh > 80 => -3,
        1 => 0,
        2 if (own - other).abs() < 2 => -2,
        2 => -4,
        3 if own - other == 0 || own - other == -1 => -2,
        3 if own - other < -1 => -1,
        3 => -10,
        4 if share < 20 => 1,
        4 if matchdays < 11 || back < 6 => -2,
        4 => -6,
        5 if fresh < 50 && minute > 60 => 3,
        5 if fresh < 70 && minute > 60 => 1,
        5 => -3,
        6 if grade < 25 => -15,
        6 if grade < 35 => -10,
        6 if grade < 45 => -5,
        6 if grade < 55 => 1,
        6 => 3,
        7 if grade < 51 => -20,
        7 => -5,
        _ => return None,
    };
    let p = records.player_mut(man)?;
    if by != 0 {
        crate::mood::change_trainer(p, by);
    }
    Some(crate::mood::parts(p)[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::halftime::Lineup;

    fn break_with(bench: usize) -> Break {
        let mut lineup = Lineup::default();
        for k in 0..11 {
            lineup.field[k] = Some(k);
        }
        for k in 0..bench {
            lineup.bench[k] = Some(11 + k);
        }
        Break { lineup: Some(lineup), ..Break::default() }
    }

    #[test]
    fn a_man_of_the_bench_comes_on_three_times_at_most() {
        let mut b = break_with(5);
        let id = |p: usize| 100 + p as u16;
        assert_eq!(bring_on(&mut b, 0, 3, id), Some((103, 111)));
        let lineup = b.lineup.unwrap();
        assert_eq!(lineup.field[3], Some(11));
        assert_eq!(lineup.bench[0], None);
        assert_eq!(bring_on(&mut b, 0, 4, id), None, "an empty place of the bench");
        assert_eq!(bring_on(&mut b, 1, 4, id), Some((104, 112)));
        assert_eq!(bring_on(&mut b, 2, 3, id), Some((111, 113)), "the man who came on goes off again");
        assert_eq!(made(&b), 3);
        assert!(!may_bring_on(&b));
        assert_eq!(bring_on(&mut b, 3, 5, id), None);
        assert_eq!(b.came_on, [111, 112, 113]);
    }

    #[test]
    fn two_men_of_the_pitch_swap() {
        let mut b = break_with(0);
        assert!(swap(&mut b, 1, 9));
        assert_eq!(b.lineup.unwrap().field[1], Some(9));
        assert!(!swap(&mut b, 2, 2));
    }

    #[test]
    fn the_last_match_played_counts_back_from_the_one_before() {
        let mut rows = [0u8; 46];
        assert_eq!(last_played(&rows, 12), 0);
        rows[9] = PLAYED;
        assert_eq!(last_played(&rows, 12), 3);
        rows[1] = PLAYED;
        rows[9] = 0;
        assert_eq!(last_played(&rows, 12), 0, "ten back reach the third");
        assert_eq!(last_played(&rows, 5), 4);
    }
}
