//! The elections over a club's board and the talk that ends a board's
//! crisis: dialog 438 animates one election's counts (`CDiVorstandswahl`,
//! the curves of `FUN_007793ee`), dialog 440 is the president's talk
//! (`CDiPraesidentenGespraech`, `CMyStartDialog::FUN_006d36bd`).
//!
//! The week case 2 runs the elections in its own order (`FUN_00779571`,
//! `FUN_00779a35`): a human's own club comes to the vote on the half
//! weeks 33 to 39, his own, and the run ends with the first election
//! that comes; the listed clubs all vote on the half week 31.  The
//! club's shareholders vote against the board, the shares not counted
//! fall in by the board's strength, and the outcome sets the club's
//! board anew — or hands it to the opposition's man.

use crate::event_text::Posted;
use crate::random::Random;
use crate::records::Records;
use crate::{league, stock};

/// The game texts: the news a shareholder's vote puts, the talk's alert
/// title, its two openings and the close behind the president's name,
/// and the election's two winners.
pub const VOTE_NEWS: u16 = 1813;
pub const TALK_TITLE: u16 = 2502;
pub const TALK_FIRST: u16 = 4500;
pub const TALK_SECOND: u16 = 4501;
pub const TALK_CLOSE: u16 = 4502;
pub const WON_BOARD: u16 = 4509;
pub const WON_OPPOSITION: u16 = 4510;

/// The board's strength (team +0x871, club +0xfc), the old board's
/// temperament (team +0x123) and whether the club's shares stand out
/// (team +0x872, the settlement's `SHARED_AT`).
const STRENGTH_AT: usize = 0x871;
const SHARED_AT: usize = 0x872;
const TEMPERAMENT_AT: usize = 0x123;
/// The president's name places and birthday at team +0x8f0 and the
/// opposition leader's at +0x8f8: a takeover trades the two names
/// (words) and the two birthdays (dwords, `FUN_0069b7df`).
const PRESIDENT_AT: usize = 0x8f0;
const OPPOSITION_AT: usize = 0x8f8;
/// The manager's marks byte (save +0x19a) and the club's (+0x303), as
/// `private_news` keeps them: the crisis waits to be talked out, the
/// talk leaves its sparing behind, and a refusal an ultimatum.
const MARKS_AT: usize = 0x19a;
const SPARED: u8 = 2;
const CRISIS_DUE: u8 = 4;
const CLUB_MARKS_AT: usize = 0x303;
const CLUB_ULTIMATUM: u8 = 4;
/// The manager's standing (save +0x184) and the opposition's liking of
/// him (+0x198): a takeover at his own club trades the two
/// (`FUN_00779571`).
const CONFIDENCE_AT: usize = 0x184;
const LIKING_AT: usize = 0x198;
/// The national side of the main country: its team lives out of the
/// main array, and the board writers touch only the main array (their
/// guard on the header word & 0xe000).
const NATIONAL_SIDE: u16 = 200;
/// The dialog's steps to the end (`FUN_007793ee`'s hundred stores,
/// `CDiVorstandswahl`'s tick to 0x31).
const STEPS: usize = 50;
/// The listed elections' tally as the original lays it out (0x1c bytes:
/// the entry int at +0, a flag byte per human, a shares int per
/// human).
const TALLY_LEN: usize = 0x1c;

/// What a board of this strength is made of and how its vote falls
/// (the table at `DAT_008a5acc`, seven rows of seven words by strength):
/// the chance the first branch carries, the temperament a takeover
/// gives, and each branch's share and span — the first branch gives its
/// share of the shares not counted to the opposition, the second its
/// share to the board.
#[derive(Clone, Copy, Debug)]
struct Odds {
    chance: i32,
    temperament: u8,
    share: i32,
    span: i32,
    other_share: i32,
    other_span: i32,
}

const ODDS: [Odds; 7] = [
    Odds { chance: 0, temperament: 0, share: 0, span: 0, other_share: 75, other_span: 25 },
    Odds { chance: 0, temperament: 0, share: 51, span: 5, other_share: 70, other_span: 20 },
    Odds { chance: 5, temperament: 1, share: 51, span: 10, other_share: 65, other_span: 20 },
    Odds { chance: 25, temperament: 2, share: 60, span: 15, other_share: 60, other_span: 15 },
    Odds { chance: 40, temperament: 4, share: 65, span: 20, other_share: 51, other_span: 5 },
    Odds { chance: 70, temperament: 5, share: 70, span: 20, other_share: 51, other_span: 5 },
    // Strength six: the first branch always, its odds words nought
    // short of one (a `rand(−1)` in C is nought).
    Odds { chance: 100, temperament: 6, share: -1, span: -1, other_share: -1, other_span: -1 },
];

/// One election: the news its votes put and the counts its dialog
/// animates.
#[derive(Clone, Debug)]
pub struct Ballot {
    pub poll: Poll,
    pub posted: Vec<Posted>,
}

/// The election dialog 438 animates: the two candidates' percents
/// (`FUN_007793ee` keeps them in `DAT_01c5c390`/458 for the dialog's
/// winner) and the fifty steps each takes to them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Poll {
    pub club: (u16, u16),
    pub incumbent: f32,
    pub challenger: f32,
    pub curve_inc: [f32; STEPS],
    pub curve_chal: [f32; STEPS],
}

/// The dialog's counts (`FUN_007793ee`): fifty steps to the ends, each
/// taking its fifth's weight of the candidate's percent; the five
/// weights (0.01, 0.015, 0.02, 0.025, 0.03) of each candidate are
/// shuffled twenty times first, one pair in each array per turn.
fn walk(incumbent: f32, challenger: f32, random: &mut Random) -> ([f32; STEPS], [f32; STEPS]) {
    let mut first: [f32; 5] = std::array::from_fn(|j| j as f32 * 0.005 + 0.01);
    let mut second = first;
    for _ in 0..20 {
        let (a, b) = (random.below(5) as usize, random.below(5) as usize);
        first.swap(a, b);
        let (a, b) = (random.below(5) as usize, random.below(5) as usize);
        second.swap(a, b);
    }
    let (mut inc, mut chal) = ([0.0; STEPS], [0.0; STEPS]);
    let (mut ci, mut cc) = (0.0, 0.0);
    for i in 0..STEPS {
        ci += incumbent * first[i / 10];
        cc += challenger * second[i / 10];
        inc[i] = ci;
        chal[i] = cc;
    }
    (inc, chal)
}

/// The original's `rand(n)`: the remainder of the draw below n, nought
/// for a nought or smaller n (only the strength-six row's branch draws
/// there, and its chance of 100 never reaches that draw).
fn drawn(random: &mut Random, n: i32) -> i32 {
    if n <= 0 {
        0
    } else {
        random.below(n as u32) as i32
    }
}

/// Whether the club's board the election turns over stands in the main
/// team array: the national sides and the amateur clubs live elsewhere,
/// and the original's board writers (`FUN_0069b51f`, `FUN_0069b7df`)
/// only touch the main array.
fn electable(records: &Records, (country, number): (u16, u16)) -> bool {
    number != NATIONAL_SIDE && crate::amateur_club::view_at(records, country, number).is_none()
}

/// The board keeps its seats and sets its strength to the level the
/// percent it won with came out at (`FUN_0069b51f`).
fn keep_board(records: &mut Records, club: (u16, u16), level: u8) {
    if let Some(team) = records.team_mut(club.0, club.1) {
        team.put::<u8>(STRENGTH_AT, level);
    }
}

/// The strength the kept board sets itself at: more than 90 percent
/// makes the first kind, more than 60 the fourth, below that the fifth
/// (`FUN_00779571`'s ladder on the incumbent's percent).
fn kept_level(incumbent: f64) -> u8 {
    if incumbent > 90.0 {
        1
    } else if incumbent > 80.0 {
        2
    } else if incumbent > 70.0 {
        3
    } else if incumbent > 60.0 {
        4
    } else {
        5
    }
}

/// The opposition's man takes the club's board (`FUN_0069b7df`): the
/// strength takes the old board's temperament, the new board's
/// temperament is the row's, and the president's and the opposition
/// leader's names and birthdays trade places.
fn take_board(records: &mut Records, club: (u16, u16), temperament: u8) {
    let Some(team) = records.team_mut(club.0, club.1) else {
        return;
    };
    let old_board = team.get::<u8>(TEMPERAMENT_AT);
    team.put::<u8>(STRENGTH_AT, old_board);
    team.set_board(temperament);
    for at in [PRESIDENT_AT, OPPOSITION_AT] {
        let (a, b) = (team.get::<u16>(at), team.get::<u16>(at + 2));
        team.put::<u16>(at, b);
        team.put::<u16>(at + 2, a);
    }
    let (a, b) = (team.get::<u32>(PRESIDENT_AT + 4), team.get::<u32>(OPPOSITION_AT + 4));
    team.put::<u32>(PRESIDENT_AT + 4, b);
    team.put::<u32>(OPPOSITION_AT + 4, a);
}

/// The humans' manager records in the order the week's loops take them:
/// (record slot, human number 1 to 4 as portfolio and as `record+0x1a`).
fn humans(records: &Records) -> Vec<(usize, i16)> {
    records
        .globals
        .slots()
        .iter()
        .enumerate()
        .filter(|(_, slot)| **slot > 0)
        .map(|(slot, &human)| (slot, human))
        .collect()
}

/// The week's election at a human's own club (`FUN_00779571`): the
/// first human whose club's gates stand is voted over, and the run ends
/// with it — no second club of the week comes to the vote.
///
/// The gates: the club stands in the records, its shares do not stand
/// out (the team's +0x872 byte below nought, `FUN_0063e793`; a country
/// without array counts as standing out is nought, which also votes
/// on), the half week is 33 to 39 and names this human (half weeks 33
/// and 34 the first, 35 and 36 the second, and so on), and the club
/// stands on the market with shares left to be had.
pub fn own_club(records: &mut Records, random: &mut Random) -> Option<Ballot> {
    let half_weeks = records.globals.half_weeks();
    for (slot, human) in humans(records) {
        let Some(record) = records.managers.get(slot) else {
            continue;
        };
        if record.country() == 0 {
            continue;
        }
        let club = (record.country(), record.team());
        let Some(team) = records.team(club.0, club.1) else {
            continue;
        };
        if team.get::<i8>(SHARED_AT) >= 0 {
            continue;
        }
        if !(0x1f < half_weeks && half_weeks < 0x28) {
            continue;
        }
        if i32::from(half_weeks - 0x1e) / 2 != i32::from(human) {
            continue;
        }
        let Some((place, total)) =
            stock::listing(records, record.country() as u8, record.team() as i16)
        else {
            continue;
        };
        if total == 0 {
            continue;
        }
        let other = stock::sellable(records, place);
        if other == 0 {
            continue;
        }
        let odds = ODDS[team.get::<u8>(STRENGTH_AT) as usize];
        let mut posted = Vec::new();
        let mut counted = 0i32;
        let mut against = 0f32;
        for &(_, holder) in &humans(records) {
            let shares = stock::holding(records, holder, place);
            if shares == 0 {
                continue;
            }
            posted.push(Posted::plain(club, 1, VOTE_NEWS));
            // The original asks every holder which side he joins
            // (`FUN_005f2813`); off the network, and with the quiet
            // first season's flag off, he always joins the opposition.
            against += shares as f32;
            counted += shares;
        }
        let rest = (other - counted) as f32;
        let (board, challenger) = if (random.below(100) as i32) < odds.chance {
            let part = (drawn(random, odds.span) + odds.share) as f32 / 100.0;
            (rest * (1.0 - part), rest * part)
        } else {
            let part = (drawn(random, odds.other_span) + odds.other_share) as f32 / 100.0;
            (rest * part, rest * (1.0 - part))
        };
        let incumbent = (board / other as f32) * 100.0;
        let challenger = ((challenger + against) / other as f32) * 100.0;
        let (curve_inc, curve_chal) = walk(incumbent, challenger, random);
        if challenger <= incumbent {
            let level = kept_level(incumbent as f64);
            if electable(records, club) {
                keep_board(records, club, level);
            }
        } else {
            if electable(records, club) {
                take_board(records, club, odds.temperament);
            }
            // At his own club the man trades his standing for the
            // opposition's liking of him.
            if let Some(manager) = records.managers.get_mut(slot) {
                let (a, b) = (
                    manager.get::<u16>(CONFIDENCE_AT),
                    manager.get::<u16>(LIKING_AT),
                );
                manager.put::<u16>(CONFIDENCE_AT, b);
                manager.put::<u16>(LIKING_AT, a);
            }
        }
        return Some(Ballot {
            poll: Poll {
                club,
                incumbent,
                challenger,
                curve_inc,
                curve_chal,
            },
            posted,
        });
    }
    None
}

/// A tally's entry int, the place it stands for (`+0`, possibly
/// corrupted by the marks below).
fn entry_of(tally: &[u8; TALLY_LEN]) -> i32 {
    i32::from_le_bytes(tally[..4].try_into().unwrap())
}

/// Marking a human's vote on a tally, as the original lays it out: the
/// flag byte at `+k` and the entry's shares in all at `+8+k*4`.  The
/// marks at +1 to +3 fall on the entry int's high bytes, and the vote
/// loop reads the flags at `+3+k` — the original's own mismatch, which
/// only human 4's mark (at +4) survives to be read as human 1's vote.
fn mark(tally: &mut [u8; TALLY_LEN], k: usize, total: i32) {
    if let Some(byte) = tally.get_mut(k) {
        *byte = 1;
    }
    let at = 8 + k * 4;
    if let Some(four) = tally.get_mut(at..at + 4) {
        four.copy_from_slice(&total.to_le_bytes());
    }
}

/// The listed clubs' elections of the half week 31 (`FUN_00779a35`):
/// first every human's portfolio puts a tally for each club he holds
/// more than nine percent of (a club's first shareholder opens its
/// tally), then each tally votes.  Unlike his own club's election this
/// runs over all clubs at once, counts the shares raw (no clamp of the
/// original's first pass) and in doubles, and a takeover leaves the
/// manager where he stands.
pub fn listed(records: &mut Records, random: &mut Random) -> Vec<Ballot> {
    if records.globals.half_weeks() != 0x1f {
        return Vec::new();
    }
    let people = humans(records);
    let mut tallies: Vec<[u8; TALLY_LEN]> = Vec::new();
    for (k, &(_, human)) in people.iter().enumerate() {
        let k = k + 1;
        for (place, shares) in stock::portfolio_slots(records, human) {
            let total = stock::entry_total(records, place);
            if total == 0 || shares * 100 / total <= 9 {
                continue;
            }
            // The original's look for a manager at the club
            // (`FUN_00677428 < 1`) passes either way: found it hands
            // short nought-minus-one, not found nought.
            if let Some(tally) = tallies.iter_mut().find(|t| entry_of(t) == place as i32) {
                mark(tally, k, total);
            } else {
                let mut fresh = [0u8; TALLY_LEN];
                fresh[..4].copy_from_slice(&(place as i32).to_le_bytes());
                mark(&mut fresh, k, total);
                tallies.push(fresh);
            }
        }
    }
    let mut out = Vec::new();
    for tally in tallies {
        let Ok(place) = usize::try_from(entry_of(&tally)) else {
            continue;
        };
        let (total, other) = stock::entry_shares(records, place);
        if total == 0 {
            continue;
        }
        if other == 0 {
            continue;
        }
        let Some((country, number)) = stock::entry_club(records, place) else {
            continue;
        };
        let club = (u16::from(country), number as u16);
        let Some(team) = records.team(club.0, club.1) else {
            continue;
        };
        let odds = ODDS[team.get::<u8>(STRENGTH_AT) as usize];
        let mut posted = Vec::new();
        let mut counted = 0f64;
        let mut against = 0f64;
        for j in 1..=people.len() {
            if tally.get(3 + j).is_none_or(|&flag| flag == 0) {
                continue;
            }
            let at = 8 + j * 4;
            let weight = match tally.get(at..at + 4) {
                Some(four) => i32::from_le_bytes(four.try_into().unwrap()),
                None => 0,
            };
            if weight == 0 {
                continue;
            }
            posted.push(Posted::plain(club, 1, VOTE_NEWS));
            against += weight as f64;
            counted += weight as f64;
        }
        let rest = other as f64 - counted;
        let (board, challenger) = if (random.below(100) as i32) < odds.chance {
            let part = (drawn(random, odds.span) + odds.share) as f64 / 100.0;
            (rest * (1.0 - part), rest * part)
        } else {
            let part = (drawn(random, odds.other_span) + odds.other_share) as f64 / 100.0;
            (rest * part, rest * (1.0 - part))
        };
        let incumbent = (board / other as f64) * 100.0;
        let challenger = ((challenger + against) / other as f64) * 100.0;
        let (curve_inc, curve_chal) = walk(incumbent as f32, challenger as f32, random);
        if challenger <= incumbent {
            let level = kept_level(incumbent);
            if electable(records, club) {
                keep_board(records, club, level);
            }
        } else if electable(records, club) {
            take_board(records, club, odds.temperament);
        }
        out.push(Ballot {
            poll: Poll {
                club,
                incumbent: incumbent as f32,
                challenger: challenger as f32,
                curve_inc,
                curve_chal,
            },
            posted,
        });
    }
    out
}

/// The winner's word behind the dialog's counts (`CDiVorstandswahl`'s
/// close, comparing `DAT_01c5c390` and `DAT_01c5c458`): the board keeps
/// its seats when it is ahead, the opposition's word when it is not.
pub fn winner(incumbent: f32, challenger: f32) -> u16 {
    if challenger <= incumbent {
        WON_BOARD
    } else {
        WON_OPPOSITION
    }
}

/// The current manager's club from his record, none when he has
/// none (`record+0x1e` and `+0x20`).
pub fn club_of(records: &Records, slot: usize) -> Option<(u16, u16)> {
    let record = records.managers.get(slot)?;
    (record.country() != 0).then(|| (record.country(), record.team()))
}

/// Whether the board's crisis still waits to be talked out (the talk's
/// gate, `private_news`'s mark on the manager's marks byte).
pub fn crisis_waits(records: &Records, slot: usize) -> bool {
    records
        .managers
        .get(slot)
        .is_some_and(|m| m.get::<u8>(MARKS_AT) & CRISIS_DUE != 0)
}

/// Which opening the president's call takes (`FUN_006d36bd`'s draw of
/// two, before the alert).
pub fn talk_intro(random: &mut Random) -> u16 {
    if random.below(2) == 0 {
        TALK_SECOND
    } else {
        TALK_FIRST
    }
}

/// The talk's three question seeds, by round (`DAT_01ba9ecc`'s shorts
/// at +0, +4 and +8 of the human's twelve bytes; dialog 440's lines
/// index the block's three questions by them): where the club stands
/// in the table — the original first looks at the squad's weakness, but
/// that draw is overwritten at once and leads nowhere —, how its board
/// stands, and whether the manager plays himself at the club (the two
/// bytes below 'P' at the original object's player positions, save
/// popularity[0] and [1]).
pub fn talk_seeds(records: &Records, slot: usize, random: &mut Random) -> [u16; 3] {
    let mut seeds = [1u16; 3];
    if let Some(club) = club_of(records, slot) {
        if let Some(team) = records.team(club.0, club.1) {
            seeds[0] = if league::place(team) < 3 { 2 } else { 1 };
            seeds[1] = match team.get::<u8>(STRENGTH_AT) {
                s if s >= 4 => 0,
                s if s < 2 => 2,
                _ => 1,
            };
        }
    }
    seeds[2] = match records.managers.get(slot).map(|m| m.popularity()) {
        Some([first, second, _]) if first < 0x50 && second < 0x50 => 0,
        _ => {
            if random.below(2) == 0 {
                2
            } else {
                1
            }
        }
    };
    seeds
}

/// What the talk leaves behind (`FUN_006d36bd`'s tail): the third
/// round's third answer costs five standing, its fourth ten and the
/// club's ultimatum with it; either way the crisis stops waiting and
/// the sparing is marked.  The standing clamps at 0 and 100
/// (`FUN_0041857b`).
pub fn talk_after(records: &mut Records, slot: usize, choice: usize) {
    if let Some(manager) = records.managers.get_mut(slot) {
        let delta = match choice {
            2 => -5,
            3 => -10,
            _ => 0,
        };
        if delta != 0 {
            manager.set_confidence((i32::from(manager.confidence()) + delta).clamp(0, 100) as i16);
        }
        let marks = manager.get::<u8>(MARKS_AT);
        manager.put::<u8>(MARKS_AT, (marks | SPARED) & !CRISIS_DUE);
    }
    if choice == 3 {
        if let Some(club) = club_of(records, slot) {
            if let Some(team) = records.team_mut(club.0, club.1) {
                let marks = team.get::<u8>(CLUB_MARKS_AT);
                team.put::<u8>(CLUB_MARKS_AT, marks | CLUB_ULTIMATUM);
            }
        }
    }
}

/// The club's president's first name, as dialog 440's lines take it
/// (`FUN_0069b5e7`): his name place in the pool at team +0x8f0; empty
/// for a club out of the main array, whose names the writer would not
/// touch.
pub fn president_first(records: &Records, club: (u16, u16)) -> String {
    if !electable(records, club) {
        return String::new();
    }
    records
        .team(club.0, club.1)
        .map_or_else(String::new, |t| records.name(t.get::<u16>(PRESIDENT_AT)).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_reach_the_ends() {
        let mut random = Random::new(7);
        let (inc, chal) = walk(60.0, 40.0, &mut random);
        // Each candidate's five weights sum to one, so every step of
        // each array stands within the ends and the last comes to it.
        for i in 0..STEPS {
            assert!(inc[i] <= 60.0001 && inc[i] >= 0.0);
            assert!(chal[i] <= 40.0001 && chal[i] >= 0.0);
        }
        assert!((inc[STEPS - 1] - 60.0).abs() < 0.01);
        assert!((chal[STEPS - 1] - 40.0).abs() < 0.01);
    }

    #[test]
    fn ladder_by_percent() {
        assert_eq!(kept_level(95.0), 1);
        assert_eq!(kept_level(90.0), 2);
        assert_eq!(kept_level(75.0), 3);
        assert_eq!(kept_level(61.0), 4);
        assert_eq!(kept_level(60.0), 5);
    }

    #[test]
    fn winner_is_ahead_or_behind() {
        assert_eq!(winner(50.0, 50.0), WON_BOARD);
        assert_eq!(winner(49.0, 51.0), WON_OPPOSITION);
    }
}
