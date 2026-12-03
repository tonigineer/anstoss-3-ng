//! The team meeting before a human club's match (dialog 390,
//! `CMannschaftsbesprechung`).
//!
//! The matches' walk posts event 0xc5 for each human club side of the
//! day's matches while the day's live flag is up (`FUN_006ef296`'s
//! kick-off loop, `FUN_006ef262`; a national side's 0xc6 is left out),
//! the home side first. The event (`CMyStartDialog::FUN_00654845`) clears
//! the club's chosen speech (+0x11e2) and opens the dialog when the
//! club's training flags plan a meeting before the match (+0xdf8's
//! 0x1000, [`crate::training::MEETING`]), the flag staying until a
//! training dialog clears it.
//!
//! The dialog lists the speeches of one of four kinds (`FUN_00513839`,
//! `DAT_008851b8`), each speech a record of `DAT_00884c90`: its words,
//! and whether a national side may hold it (+6 bit 0) and whether it
//! needs the league's first meeting of the two clubs this season behind
//! it (+6 bit 1, `FUN_0040d972` with the home side first). OK keeps the
//! chosen speech as the club's +0x11e2.

use crate::matches::Fixture;
use crate::records::Records;
use crate::season::Manager;
use crate::world::World;

/// Where a speech's words stand: the game's texts, or the event texts
/// (`texte/ereignis.saq`) for a record whose +8 has bit 31
/// (`FUN_005ef430` on the table at `0xa2fae8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    Text(u16),
    Event(u16),
}

/// The record's +6: a speech a national side does not hold, and one
/// that needs the two clubs' league meeting this season behind it.
const CLUB_ONLY: u8 = 1;
const AFTER_FIRST_LEG: u8 = 2;

/// The speeches, from 1 (`DAT_00884c90`, 0x18 bytes each): their words
/// (+8) and the list's flags (+6).
pub const SPEECHES: [(Words, u8); 54] = {
    let mut speeches = [(Words::Text(0), 0); 54];
    let flags: [u8; 54] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 0, 3, 1, //
        0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0,
    ];
    let mut k = 0;
    while k < 54 {
        // 3774 onwards for the first 43, the event texts 2046 onwards
        // for the rest.
        let words = if k < 43 { Words::Text(3774 + k as u16) } else { Words::Event(2046 + (k - 43) as u16) };
        speeches[k] = (words, flags[k]);
        k += 1;
    }
    speeches
};

/// The four kinds the bar switches between — "Gegner", "Taktik",
/// "Kritik", "Motivation" — and their speeches in the list's order
/// (`DAT_008851b8`, a count and up to 22 speeches each).
pub const KINDS: [&[u8]; 4] = [
    &[1, 2, 3, 4, 5, 6, 7],
    &[8, 9, 10, 11, 12, 13, 14, 45, 46, 49, 50],
    &[15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 53],
    &[28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 47, 48, 51, 52, 54],
];

/// The national side's number.
const NATIONAL: i16 = 200;

/// One human club's meeting before its match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meeting {
    /// The manager, by his place among the season's managers.
    pub manager: usize,
    /// His club and the opponent, by country and number, and whether his
    /// club plays at home (the dialog's +0x17f8).
    pub club: (u8, i16),
    pub opponent: (u8, i16),
    pub home: bool,
    pub fixture: Fixture,
}

/// The day's meetings, before any match is played: one for each human
/// club side whose training plans one, in the order of the matches, the
/// home side first; none without the live flag.
pub fn due(records: &Records, world: &World, managers: &[Manager], day: usize, fixtures: &[([(u8, i16); 2], Fixture)]) -> Vec<Meeting> {
    if !crate::prematch::live(records, day) {
        return Vec::new();
    }
    let mut due = Vec::new();
    for &(sides, fixture) in fixtures {
        for (k, &club) in sides.iter().enumerate() {
            let Some(team) = u16::try_from(club.1).ok().and_then(|n| records.team(club.0.into(), n)) else { continue };
            // The event goes to the club's human (club +0x8a, the
            // record's first human byte).
            if club.1 == NATIONAL || team.humans()[0] == 0 || team.training_flags() & crate::training::MEETING == 0 {
                continue;
            }
            let key = world.slot_of(club.0.into()).zip(usize::try_from(club.1).ok());
            let Some(manager) = managers.iter().position(|m| m.club.is_some() && m.club == key) else { continue };
            due.push(Meeting { manager, club, opponent: sides[1 - k], home: k == 0, fixture });
        }
    }
    due
}

/// The speeches the list shows of a kind (`FUN_00513839`).
pub fn listed(records: &Records, calendar: &crate::calendar::Calendar, meeting: &Meeting, kind: usize) -> Vec<u8> {
    let team = |(country, number): (u8, i16)| records.team(country.into(), u16::try_from(number).ok()?);
    let (own, other) = (team(meeting.club), team(meeting.opponent));
    let (home, away) = if meeting.home { (own, other) } else { (other, own) };
    let met = || match (home, away) {
        (Some(home), Some(away)) => crate::opponent::first_leg(records, calendar, home, away).is_some(),
        _ => false,
    };
    let national = meeting.club.1 == NATIONAL;
    KINDS.get(kind).map_or(&[][..], |k| k)
        .iter()
        .copied()
        .filter(|&speech| {
            let flags = SPEECHES[usize::from(speech) - 1].1;
            if national {
                flags & CLUB_ONLY == 0
            } else {
                flags & AFTER_FIRST_LEG == 0 || met()
            }
        })
        .collect()
}

/// The club's chosen speech, 0 none (club +0x11e2, which the human's
/// extra data keeps).
pub fn keep(records: &mut Records, (country, number): (u8, i16), speech: i16) {
    let human = u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)).map_or(0, |t| usize::from(t.human()));
    if let Some(extra) = human.checked_sub(1).and_then(|k| records.extras.get_mut(k)) {
        extra.set_meeting_speech(speech);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_speech_stands_in_one_kind() {
        let mut seen = [0; 54];
        for kind in KINDS {
            for &s in kind {
                seen[usize::from(s) - 1] += 1;
            }
        }
        assert!(seen.iter().all(|&n| n == 1));
        assert_eq!(SPEECHES[42].0, Words::Text(3816));
        assert_eq!(SPEECHES[43].0, Words::Event(2046));
        assert_eq!(SPEECHES[25].1, CLUB_ONLY | AFTER_FIRST_LEG);
    }
}
