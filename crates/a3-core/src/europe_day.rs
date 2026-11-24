//! The European cups' matches of a day: on a day the calendar's first row
//! codes European (`& 0x7f000000` = 0x50000000), the day's list takes the
//! Champions League's and the UEFA cup's pairings the day's id names
//! (`FUN_0062a325` → `FUN_00420b94`), and the matchday's end writes each
//! played match back into its pairing (`FUN_007108d3` → `FUN_00421d45`,
//! `FUN_0041e475` / `FUN_004206b5` → `FUN_004228a9`).
//!
//! The day's id is the code's low byte. The Champions League's
//! (`FUN_0041bee3` passes it on as it is): 0 and 1 the qualifiers' two legs
//! (`FUN_0041deb5`, the object's first sixteen pairings), 2 … 7 the first
//! group stage's six matchdays of sixteen games, 8 … 13 the second's six
//! of eight, 14 and 15 the quarter-finals' legs, 16 and 17 the
//! semi-finals' (`FUN_0041def1`), 0x18 the final (`FUN_0041e051`). The
//! UEFA cup's: 2 and 3 its qualifiers' legs (`FUN_00420319`, 41 pairings,
//! 44 from the second season on), 4 … 9 and 12 … 17 a round's two legs by
//! the exe's table at 0x877280 (`FUN_004203eb`, the round's pairings from
//! its start to the next's), 0x16 its final (`FUN_00420382`).
//!
//! A pairing is listed once both its sides stand (`FUN_00420e8d`, their
//! country bytes). A code with the top bit is a second leg: the pairing's
//! second side at home, the first leg's goals carried. The finals' and the
//! group games' codes are the objects' own (0x50080400, 0x50080100,
//! 0x50000700) and never a second leg; the finals' 0x80000 makes the one
//! game decide.
//!
//! `FUN_004228a9` writes a first leg's or a single game's goals (+8/+9,
//! the pairing's sides) with +0xc 0x20, and where the game decides the
//! winner (+0xd: 0 the first side) and the extra time's and penalties'
//! bits (0xc0); a second leg its goals (+0xa/+0xb) and the winner by the
//! sum, then the away goals (`FUN_00677ed4`), +0xc its 0xc0 bits and 0x30.
//! A side the match marks as having given up loses (`FUN_006fbae3`, the
//! sides' 0x80 at +0x13c/+0x330) — the replica's matches mark none.
//!
//! Left to the cups' other parts: the next rounds' draws, the gates, TV
//! money, prizes and ranking points (the rest of `FUN_00421d45`) and the
//! results page (`FUN_0062dfa3`) but for its groups
//! ([`crate::europe_groups`]).

use crate::calendar::Calendar;
use crate::europe_entry::{CHAMPIONS, UEFA_CUP, UEFA_TIES};
use crate::matches::{EVEN, score_tie};
use crate::opponent::PAIRING;
use crate::random::Random;
use crate::records::Records;

/// The first row's European day (`& 0x7f000000`).
const EUROPEAN: u32 = 0x5000_0000;
const KIND: u32 = 0x7f00_0000;
/// A code's second leg.
const SECOND_LEG: u32 = 0x8000_0000;
/// A single game that decides the tie (the finals' 0x80000).
const DECIDES: u32 = 0x0008_0000;
/// The objects' own codes for the games they list whatever the day says.
const CL_GROUPS: u32 = 0x5000_0700;
const CL_FINAL: u32 = 0x5008_0400;
const UEFA_FINAL: u32 = 0x5008_0100;
/// The Champions League's ends of its runs, the save block's +0xf28 …
/// +0xf38 (the object's +0xf48 … +0xf58): the first group-1 game, the
/// first group-2 game, quarter-final, semi-final and the final.
const CL_ENDS: usize = 0xf28;
/// The UEFA cup's rounds by the id's low six bits (0x877280), -1 none.
const UEFA_STAGES: [i8; 0x12] = [-1, -1, 0, 0, 1, 1, 2, 2, 3, 3, -1, -1, 4, 4, 5, 5, 6, 6];
const UEFA_QUALIFIERS: usize = 0x29;
const UEFA_QUALIFIERS_LATER: usize = 0x2c;
/// The day's ids of the finals.
const CL_FINAL_ID: u32 = 0x18;
const UEFA_FINAL_ID: u32 = 0x16;
/// The pairing's flags `FUN_004228a9` sets: a first leg or single game,
/// a second leg, and the match's extra time and penalties.
const FIRST_PLAYED: u8 = 0x20;
const SECOND_PLAYED: u8 = 0x30;
const OVERTIME: u8 = 0xc0;

/// A run of pairings the day lists: the object's block, where its
/// pairings start in it, the first and how many, and the list's code.
struct Run {
    block: &'static str,
    base: usize,
    first: usize,
    count: usize,
    code: u32,
}

/// The day's runs (`FUN_00420b94`): the Champions League's first, then
/// the UEFA cup's.
fn runs(records: &Records, code: u32) -> Vec<Run> {
    let mut runs = Vec::new();
    if code & KIND != EUROPEAN {
        return runs;
    }
    let id = code & 0xff;
    let day = code & 0xffff_ff00;
    if let Some(b) = records.block(CHAMPIONS) {
        let end = |k: usize| -> usize {
            b.get(CL_ENDS + 4 * k..CL_ENDS + 4 * k + 4)
                .and_then(|w| usize::try_from(i32::from_le_bytes(w.try_into().ok()?)).ok())
                .unwrap_or(0)
        };
        let cl = |first: usize, count: usize, code: u32| Run { block: CHAMPIONS, base: 0, first, count, code };
        let run = match id {
            0 | 1 => Some(cl(0, end(0), day)),
            CL_FINAL_ID => Some(cl(end(4), 1, CL_FINAL)),
            _ => match id - 2 {
                p @ 0..6 => Some(cl(end(0) + p as usize * 16, 16, CL_GROUPS)),
                p @ 6..12 => Some(cl(end(1) + (p as usize - 6) * 8, 8, CL_GROUPS)),
                12 | 13 => Some(cl(end(2), 4, day)),
                14 | 15 => Some(cl(end(3), 2, day)),
                _ => None,
            },
        };
        runs.extend(run);
    }
    if let Some(b) = records.block(UEFA_CUP) {
        let start = |s: usize| -> usize {
            b.get(4 * s..4 * s + 4)
                .and_then(|w| usize::try_from(i32::from_le_bytes(w.try_into().ok()?)).ok())
                .unwrap_or(0)
        };
        let uefa = |first: usize, count: usize, code: u32| Run { block: UEFA_CUP, base: UEFA_TIES, first, count, code };
        let run = match id {
            2 | 3 => {
                let count = if records.globals.seasons() < 2 { UEFA_QUALIFIERS } else { UEFA_QUALIFIERS_LATER };
                Some(uefa(0, count, day))
            }
            4..=9 | 0xc..=0x11 => {
                let s = usize::try_from(UEFA_STAGES[(id & 0x3f) as usize]).unwrap_or(0);
                Some(uefa(start(s), start(s + 1).saturating_sub(start(s)), day))
            }
            UEFA_FINAL_ID => Some(uefa(start(7), 1, UEFA_FINAL)),
            _ => None,
        };
        runs.extend(run);
    }
    runs
}

/// Play the European games of the season's day into their pairings.
pub fn play_day(records: &mut Records, calendar: &Calendar, day: usize, random: &mut Random) {
    for run in runs(records, calendar.entry(0, day)) {
        for k in run.first..run.first + run.count {
            let at = run.base + k * PAIRING;
            let Some(mut tie) = records.block(run.block).and_then(|b| b.get(at..at + PAIRING)).and_then(|p| <[u8; PAIRING]>::try_from(p).ok()) else {
                continue;
            };
            if tie[0] == 0 || tie[4] == 0 {
                continue;
            }
            let sides = tie;
            let strength = |side: usize| {
                let number = i16::from_le_bytes([sides[side + 2], sides[side + 3]]);
                u16::try_from(number)
                    .ok()
                    .and_then(|n| records.team(u16::from(sides[side]), n))
                    .map(|t| t.strengths())
                    .filter(|s| *s != [0; 4])
                    .unwrap_or(EVEN)
            };
            play(&mut tie, run.code, strength(0), strength(4), random);
            if let Some(p) = records.block_mut(run.block).and_then(|b| b.get_mut(at..at + PAIRING)) {
                p.copy_from_slice(&tie);
            }
        }
    }
    // Then the day's results page: the group tables and the draws
    // (`FUN_0062dfa3`, [`crate::europe_groups::results_day`]).
    crate::europe_groups::results_day(records, calendar.entry(0, day), random);
    crate::europe_rounds::results_day(records, calendar.entry(0, day), random);
}

/// One game of a pairing as `FUN_004228a9` writes it: `first` and
/// `second` the pairing's sides' strengths, the code's second leg putting
/// the second at home.
fn play(tie: &mut [u8; PAIRING], code: u32, first: [i16; 4], second: [i16; 4], random: &mut Random) {
    let turned = code & SECOND_LEG != 0;
    let decides = turned || code & DECIDES != 0;
    let (home, away) = if turned { (second, first) } else { (first, second) };
    let winner = tie[0xd];
    let (.., flags, _) = score_tie(tie, home, away, [turned, false, false, decides], random);
    if turned {
        tie[0xc] = flags & OVERTIME | SECOND_PLAYED;
    } else {
        tie[0xc] = (if decides { flags & OVERTIME } else { 0 }) | FIRST_PLAYED;
        if !decides {
            tie[0xd] = winner;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A first leg stands alone, the second decides on the sum and then
    /// the away goals, and a final decides in its one game.
    #[test]
    fn the_legs_write_their_pairing_as_the_original() {
        let mut random = Random::new(7);
        for _ in 0..200 {
            let mut tie = [0u8; PAIRING];
            tie[0] = 14;
            tie[4] = 6;
            tie[0xd] = 0;
            play(&mut tie, 0x5000_0400, EVEN, EVEN, &mut random);
            assert_eq!(tie[0xc], FIRST_PLAYED);
            assert_eq!(tie[0xd], 0);
            let (a1, b1) = (tie[8], tie[9]);
            play(&mut tie, 0xd000_0400, EVEN, EVEN, &mut random);
            assert_eq!(tie[0xc] & !OVERTIME, SECOND_PLAYED);
            assert_eq!((tie[8], tie[9]), (a1, b1), "the first leg stays");
            let (a, b) = (u16::from(a1) + u16::from(tie[0xa]), u16::from(b1) + u16::from(tie[0xb]));
            if tie[0xc] & OVERTIME == 0 {
                // `FUN_00677ed4`: the sum, then the away goals.
                let won_a = a > b || a == b && tie[0xa] > b1;
                assert!(a != b || tie[0xa] != b1, "a level tie goes on");
                assert_eq!(tie[0xd], u8::from(!won_a), "{a1}:{b1} {}:{}", tie[0xa], tie[0xb]);
            }
            let mut fin = [0u8; PAIRING];
            fin[0] = 14;
            fin[4] = 6;
            play(&mut fin, CL_FINAL, EVEN, EVEN, &mut random);
            assert_eq!(fin[0xc] & !OVERTIME, FIRST_PLAYED);
            if fin[0xc] & OVERTIME == 0 {
                assert_ne!(fin[8], fin[9]);
                assert_eq!(fin[0xd], u8::from(fin[8] < fin[9]));
            }
        }
    }

    /// The new season's Champions League qualifiers, as the original drew
    /// them into `NewSeason000.an3`, play on their two days: every
    /// pairing takes its first leg, nothing else of the object moving,
    /// then its second and a winner, and the groups are drawn.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_champions_leagues_qualifiers_play_their_two_legs() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let before = ours.block(CHAMPIONS).unwrap().to_vec();
        let days: Vec<usize> = (0..364)
            .filter(|&d| data.calendar.entry(0, d) & KIND == EUROPEAN && data.calendar.entry(0, d) & 0xff < 2)
            .collect();
        assert_eq!(days.len(), 2, "the qualifiers' two days");
        assert_eq!(data.calendar.entry(0, days[1]) & SECOND_LEG, SECOND_LEG, "the second is the return leg");
        let mut random = Random::new(3);
        let ties = |r: &Records| -> Vec<[u8; PAIRING]> {
            let b = r.block(CHAMPIONS).unwrap();
            (0..16).map(|k| b[k * PAIRING..(k + 1) * PAIRING].try_into().unwrap()).collect()
        };
        assert!(ties(&ours).iter().all(|t| t[0] != 0 && t[4] != 0 && t[0xc] == 0), "drawn and unplayed");
        play_day(&mut ours, &data.calendar, days[0], &mut random);
        assert!(ties(&ours).iter().all(|t| t[0xc] == FIRST_PLAYED));
        assert!(ours.block(CHAMPIONS).unwrap()[16 * PAIRING..] == before[16 * PAIRING..], "only the qualifiers moved");
        play_day(&mut ours, &data.calendar, days[1], &mut random);
        for t in ties(&ours) {
            assert_eq!(t[0xc] & !OVERTIME, SECOND_PLAYED);
            assert!(t[0xd] < 2);
        }
        assert_eq!(ours.globals.europe_stage(), 1, "the return day draws the groups");
        assert!(ties(&ours).iter().any(|t| t[8] + t[0xa] != 0 || t[9] + t[0xb] != 0), "goals scored");
    }
}
