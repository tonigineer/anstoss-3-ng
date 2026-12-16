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
//! The Intertoto's days (`& 0x7f000000` = 0x20000000, from the second
//! season on) list its ties in the entrants' block (`FUN_004217be` →
//! `FUN_004212b0`): the code's number counts the six legs from 1, the
//! rounds' twelve, twelve and six ties from ties 0, 12 and 24, the
//! return leg (0x80080000) deciding. `FUN_00422775` writes each game
//! back by `FUN_004228a9` and books no money, only the played clubs'
//! runs, bans and the visitor's travel ([`intertoto_records`]). The
//! return days draw the next round
//! ([`crate::europe_rounds::intertoto_results`]).
//!
//! Each game then books its money as `FUN_00421d45` does
//! ([`book_money`]): the home club's gate and, in the UEFA cup, its TV
//! money; a UEFA cup game then its clubs' ranking points
//! ([`ranking_points`]), a Champions League game its TV money, points
//! bonus and ranking points ([`cl_money`]), and both cups' finals and
//! ties what they do to the clubs, their men and the humans running them
//! ([`uefa_honours`], [`cl_game`], [`final_honours`]). Around them every
//! game keeps its clubs' runs and its winner's trainers' points
//! ([`before_money`]), their European record, bans, travel and special
//! bonus ([`after_honours`]). Left to the cups' other parts: the results
//! page (`FUN_0062dfa3`) but for its groups ([`crate::europe_groups`]).

use crate::calendar::Calendar;
use crate::data::Data;
use crate::mood::MoodTables;
use crate::europe_entry::{CHAMPIONS, ENTRANTS, INTERTOTO_TIES, UEFA_CUP, UEFA_TIES};
use crate::finances::CLUB_TO_TEAM;
use crate::opponent::PAIRING;
use crate::random::Random;
use crate::records::Records;
use crate::sim;

/// The first row's European day (`& 0x7f000000`).
const EUROPEAN: u32 = 0x5000_0000;

/// Whether a day's first row is a European cups' day.
pub(crate) fn european(code: u32) -> bool {
    code & KIND == EUROPEAN
}

/// The first row's Intertoto day, and its rounds' first ties and how
/// many each lists (`FUN_004212b0`'s arguments).
const INTERTOTO: u32 = 0x2000_0000;
const INTERTOTO_ROUNDS: [(usize, usize); 3] = [(0, 12), (12, 12), (24, 6)];
const INTERTOTO_LEGS: u32 = 6;
/// The first row's European supercup day (`FUN_004217fc`): its one game,
/// the entrants' tie at 0x8e83a2 (the block's +0x6fa) with its first
/// side at home and on its ground, coded 0x60080000.
const SUPERCUP: u32 = 0x6000_0000;
const SUPERCUP_GAME: u32 = 0x6008_0000;
const SUPERCUP_TIE: usize = 0x6fa;
/// The first row's world cup day (`FUN_00421bb7`): its one game, the
/// entrants' tie at 0x8e83b0 (the block's +0x708) — the champion's cup's
/// winner at home against South America's champion — coded 0x70080000,
/// on the ground the season's turn fixed (`FUN_00790258`, `DAT_00b21ac4`).
const WORLD_CUP: u32 = 0x7000_0000;
const WORLD_CUP_GAME: u32 = 0x7008_0000;
const WORLD_CUP_TIE: usize = 0x708;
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

/// The listing's own bits of a game's kind (`FUN_00420e8d`'s first
/// argument less the run's first pairing): the Champions League's, the
/// UEFA cup's, the Intertoto's.
const CL_LISTED: u32 = 0x5000_0400;
const UEFA_LISTED: u32 = 0x5000_0100;
/// The stages a listing lays at the match's +0x26.
const GROUPS_1: i16 = 1;
const GROUPS_2: i16 = 2;
const QUARTER_FINALS_STAGE: i16 = 5;
const SEMI_FINALS_STAGE: i16 = 6;
const FINAL_STAGE: i16 = 7;
/// The match's +0x1d bits that settle a game whatever its goals
/// (`FUN_004228a9`): 4 the home side loses it, 2 the visitor.
const HOME_LOSES: u8 = 4;
const AWAY_LOSES: u8 = 2;

/// A run of pairings the day lists: the object's block, where its
/// pairings start in it, the first and how many, and the list's code;
/// what the listing (`FUN_00420e8d`) ors into each game's kind, the
/// object's bits it adds the pairing's number to, and the stage it lays.
struct Run {
    block: &'static str,
    base: usize,
    first: usize,
    count: usize,
    code: u32,
    or: u32,
    listed: u32,
    stage: i16,
}

/// The day's runs (`FUN_00420b94`): the Champions League's first, then
/// the UEFA cup's.
fn runs(records: &Records, code: u32) -> Vec<Run> {
    let mut runs = Vec::new();
    if code & KIND == INTERTOTO {
        // `FUN_004212b0`: nothing in the first season, and a leg's
        // number from 1; the return leg's pairings coded 0x80080000.
        let leg = (code & 0x3f).wrapping_sub(1);
        if records.globals.seasons() > 1 && leg < INTERTOTO_LEGS {
            let (first, count) = INTERTOTO_ROUNDS[leg as usize / 2];
            let turned = if leg & 1 == 1 { SECOND_LEG | DECIDES } else { 0 };
            runs.push(Run {
                block: ENTRANTS,
                base: INTERTOTO_TIES,
                first,
                count,
                code: INTERTOTO | turned | first as u32,
                or: turned,
                listed: INTERTOTO,
                stage: 0,
            });
        }
        return runs;
    }
    for (day, base, game) in [(SUPERCUP, SUPERCUP_TIE, SUPERCUP_GAME), (WORLD_CUP, WORLD_CUP_TIE, WORLD_CUP_GAME)] {
        if code & KIND == day {
            runs.push(Run {
                block: ENTRANTS,
                base,
                first: 0,
                count: 1,
                code: game,
                or: game,
                listed: 0,
                stage: 0,
            });
            return runs;
        }
    }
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
        let cl = |first: usize, count: usize, code: u32, stage: i16| Run {
            block: CHAMPIONS,
            base: 0,
            first,
            count,
            code,
            or: code,
            listed: CL_LISTED,
            stage,
        };
        // `FUN_0041deb5`, `FUN_0041def1`, `FUN_0041e051`
        let run = match id {
            0 | 1 => Some(cl(0, end(0), day, 0)),
            CL_FINAL_ID => Some(cl(end(4), 1, CL_FINAL, FINAL_STAGE)),
            _ => match id - 2 {
                p @ 0..6 => Some(cl(end(0) + p as usize * 16, 16, CL_GROUPS, GROUPS_1)),
                p @ 6..12 => Some(cl(end(1) + (p as usize - 6) * 8, 8, CL_GROUPS, GROUPS_2)),
                12 | 13 => Some(cl(end(2), 4, day, QUARTER_FINALS_STAGE)),
                14 | 15 => Some(cl(end(3), 2, day, SEMI_FINALS_STAGE)),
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
        let uefa = |first: usize, count: usize, code: u32, stage: i16| Run {
            block: UEFA_CUP,
            base: UEFA_TIES,
            first,
            count,
            code,
            or: code,
            listed: UEFA_LISTED,
            stage,
        };
        // `FUN_00420319`, `FUN_004203eb` (its stage the round's), `FUN_00420382`
        let run = match id {
            2 | 3 => {
                let count = if records.globals.seasons() < 2 { UEFA_QUALIFIERS } else { UEFA_QUALIFIERS_LATER };
                Some(uefa(0, count, day, 0))
            }
            4..=9 | 0xc..=0x11 => {
                let s = usize::try_from(UEFA_STAGES[(id & 0x3f) as usize]).unwrap_or(0);
                Some(uefa(start(s), start(s + 1).saturating_sub(start(s)), day, s as i16))
            }
            UEFA_FINAL_ID => Some(uefa(start(7), 1, UEFA_FINAL, FINAL_STAGE)),
            _ => None,
        };
        runs.extend(run);
    }
    runs
}

/// A listed pairing as `FUN_00420e8d` lays it in the day's row: the
/// home side first — on a return leg the pairing's second, the first
/// leg's goals carried (+0x08/+0x09) —, the ground the home side's
/// (+0x28; a final's the neutral one its list writes), the kind the
/// run's code or'd with the object's bits and the pairing's number, and
/// the stage (+0x26).
fn listing(run: &Run, k: usize, tie: &[u8; PAIRING], final_ground: Option<(u8, i16)>) -> sim::Match {
    let side = |s: usize| (tie[s], u16::from_le_bytes([tie[s + 2], tie[s + 3]]));
    let turned = run.or & SECOND_LEG != 0;
    let (home, away) = if turned { (side(4), side(0)) } else { (side(0), side(4)) };
    let mut m = sim::Match::default();
    m.ids = [u16::from(home.0), home.1, u16::from(away.0), away.1];
    if turned {
        m.leg = [tie[8], tie[9]];
    }
    (m.home_nation, m.home_id) = (home.0, home.1);
    if let Some((nation, id)) = final_ground {
        (m.home_nation, m.home_id) = (nation, id as u16);
    }
    m.kind = (run.or | (run.listed + run.first as u32)) + (k - run.first) as u32;
    m.stage = run.stage;
    m
}

/// Play the European games of the season's day into their pairings: the
/// day's list ([`runs`], [`listing`]) stands in one row the pre-match
/// walk and the minutes play together (`FUN_00710839` → `FUN_006f38b0`:
/// `FUN_006ef296`, then `FUN_006f352e`); then each game writes its goals
/// back into its pairing ([`settle`]) and books what it brings. What the walk told the
/// human clubs; each meeting's report line goes into `notices`.
pub fn play_day(records: &mut Records, data: &Data, day: usize, sides: &mut Vec<[(u8, i16); 2]>, notices: &mut Vec<u16>, random: &mut Random) -> Vec<crate::event_text::Posted> {
    let (calendar, mood) = (&data.calendar, &data.rules.discipline.mood);
    let runs = runs(records, calendar.entry(0, day));
    let mut listed = Vec::new();
    let mut row = Vec::new();
    for (r, run) in runs.iter().enumerate() {
        for k in run.first..run.first + run.count {
            let at = run.base + k * PAIRING;
            let Some(tie) = records.block(run.block).and_then(|b| b.get(at..at + PAIRING)).and_then(|p| <[u8; PAIRING]>::try_from(p).ok()) else {
                continue;
            };
            if tie[0] == 0 || tie[4] == 0 {
                continue;
            }
            let final_ground = match run.code {
                CL_FINAL => Some(crate::year::european_final_ground(records, true)),
                UEFA_FINAL => Some(crate::year::european_final_ground(records, false)),
                WORLD_CUP_GAME => Some(crate::year::world_cup_ground(records)),
                _ => None,
            };
            row.push(listing(run, k, &tie, final_ground));
            listed.push((r, k, at, tie));
        }
    }
    let mut posted = Vec::new();
    if !row.is_empty() {
        posted = sim::pre_match_walk(&mut row, records, data, random);
        // The same kick-off loop asks each side's club object its team
        // meeting before the minutes (`FUN_005141c9`), each drawing its
        // report line for the alert 380.
        for k in 0..row.len() {
            for which in 0..2 {
                if let notice @ 1.. = crate::team_meeting::take_effect(records, data, day, &mut row[k], which, random) {
                    notices.push(notice);
                }
            }
        }
        sim::play_matches(&mut row, true, Some(records), None, Some(data), random);
        // The graded pass's men off the pitch (`FUN_006f86e1`'s
        // `FUN_006f8d88`): each a sat-out step, the walk having worn
        // those who stood.
        for m in &row {
            for which in 0..2 {
                let stood: Vec<u16> = sim::stood_men(m, which, records).into_iter().map(|(id, _)| id).collect();
                sim::sat_out_rest(records, (m.ids[which * 2] as u8, m.ids[which * 2 + 1]), &stood);
            }
        }
        crate::career::nerves_after_walk(records, &row, random);
    }
    // The row's sides for the matchday's end's second look
    // (`FUN_0062c74b`, [`crate::year::load_next_opponents`]).
    sides.extend(row.iter().map(|m| [(m.ids[0] as u8, m.ids[1] as i16), (m.ids[2] as u8, m.ids[3] as i16)]));
    // The matchday's end (`FUN_007108d3`) over the row in its order.
    for ((r, k, at, mut tie), m) in listed.into_iter().zip(&row) {
        let run = &runs[r];
        settle(&mut tie, m);
        // `FUN_0063f9e8`: the pairing as both clubs' last match, the
        // match's home side 1 and its visitor 0.
        crate::league_clubs::last_match(records, (m.ids[0], m.ids[1]), 1, &tie, false, 0);
        crate::league_clubs::last_match(records, (m.ids[2], m.ids[3]), 0, &tie, false, 0);
        let (sides, goals) = game(&tie, run.code);
        // The walk marks both clubs' week with a competitive match
        // (`FUN_006f94a2`).
        for &(country, number) in &sides {
            if let Some(number) = number {
                crate::staff_look::mark_played(records, (u16::from(country), number), false);
            }
        }
        // And the human managers' counts (`FUN_006f0efd`).
        for (k, &(country, number)) in sides.iter().enumerate() {
            if let Some(number) = number {
                crate::career::book_match(records, (country, number), EUROPEAN, goals[k] > goals[1 - k]);
            }
        }
        // `FUN_00422775`: the Intertoto's games book nothing.
        // The game's straight reds with the kinds they were given for
        // (`FUN_00674e74` → `FUN_00674a06` at the sending-off).
        let reds: Vec<(u16, i16)> = m.sides.iter().flat_map(|s| s.red_kinds).filter(|r| r.0 != 0).collect();
        if run.code == SUPERCUP_GAME {
            supercup(records, data, (&tie, m), day, &reds);
        } else if run.code == WORLD_CUP_GAME {
            world_cup(records, (&tie, m));
        } else if run.block == ENTRANTS {
            intertoto_records(records, sides, goals, &reds);
            let played: Vec<Side> = sides.into_iter().filter(|s| records.globals.played(i16::from(s.0))).collect();
            next_marks(records, data, &played, day);
        } else {
            before_money(records, sides, goals);
            book_money(records, mood, run.block == CHAMPIONS, k, run.code, &tie, m.gate);
            crate::europe_entry::game_country_points(records, run.code, &tie);
        }
        if run.block == UEFA_CUP {
            uefa_honours(records, mood, k, run.code, &tie);
            ranking_points(records, k, run.code, &tie);
        }
        if run.block != ENTRANTS {
            let ground = match run.code {
                CL_FINAL => crate::year::european_final_ground(records, true),
                UEFA_FINAL => crate::year::european_final_ground(records, false),
                _ => club(sides[0]).unwrap_or_default(),
            };
            after_honours(records, ground, sides, goals, &reds);
            next_marks(records, data, &sides, day);
        }
        if let Some(p) = records.block_mut(run.block).and_then(|b| b.get_mut(at..at + PAIRING)) {
            p.copy_from_slice(&tie);
        }
        // Every game's crowd goes into the international list of the
        // biggest (`FUN_0072544d`, at the record's end of the loop), on
        // the game's ground, its sides' level bytes nought and its goals
        // as the record keeps them: the pairing's, both legs' in the
        // pairing's order.
        let side = |which: usize| (m.ids[which * 2] as u8, m.ids[which * 2 + 1] as i16);
        crate::statistics::book_crowd(
            records,
            false,
            u16::from(m.home_nation),
            0,
            (m.home_nation, m.home_id),
            crate::statistics::Crowd {
                attendance: u32::try_from(m.crowd.max(0)).unwrap_or(0),
                home: side(0),
                away: side(1),
                goals: [tie[8], tie[9]],
                second: [tie[0xa], tie[0xb]],
                flags: 0,
            },
        );
    }
    // Then the day's results page: the group tables and the draws
    // (`FUN_0062dfa3`, [`crate::europe_groups::results_day`]).
    crate::europe_groups::results_day(records, calendar.entry(0, day), random);
    crate::europe_rounds::results_day(records, calendar.entry(0, day), random);
    crate::europe_rounds::intertoto_results(records, calendar, calendar.entry(0, day), random);
    posted
}

/// [`play_day`] on the day.
#[cfg(test)]
pub(crate) fn play_on(records: &mut Records, data: &Data, day: usize, random: &mut Random) {
    play_day(records, data, day, &mut Vec::new(), &mut Vec::new(), random);
}

/// The club's season's European gates (club +0x238, `f_238`), its TV
/// money (+0x244), and the European TV deal's signing sum and sum per
/// game (+0x5e8, +0x5ec, signed at the season's start).
const BOOKED_EUROPE: usize = 0x238 + CLUB_TO_TEAM;
const TELEVISION: usize = 0x244 + CLUB_TO_TEAM;
const TV_SIGNING: usize = 0x5e8 + CLUB_TO_TEAM;
const TV_PER_GAME: usize = 0x5ec + CLUB_TO_TEAM;
/// The finals' pairings, which book no gate: the UEFA cup's start[7]
/// (0x98) and the Champions League's +0xf58 (166, a constant).
const UEFA_FINAL_TIE: usize = 0x98;
const CL_FINAL_TIE: usize = 166;
/// The UEFA cup's first and second rounds (pairings 0x32 … 0x79), whose
/// TV Germany markets centrally: a German club with the team's +0x110
/// bit 0x20 (`FUN_0069a121`) takes `DAT_00a3b314` a game instead.
const CENTRAL_TV: std::ops::RangeInclusive<usize> = 0x32..=0x79;
const GERMANY: u8 = 0xe;
const CENTRALLY_MARKETED: u16 = 0x20;
const CENTRAL_TV_MONEY: i32 = 2_000_000;

/// A game's money as `FUN_00421d45` books it, after the pairing is
/// written: the home club (the second side on a return leg) adds the
/// match's gate (+0x38, the walk's crowd reckoned it) to its European
/// gates unless the game is a final.
/// In the UEFA cup (code 0x100) the home club then takes its TV deal's
/// signing sum and sum per game, the signing sum cleared — or the central
/// sum where Germany markets the round —, and at the final the other
/// club takes the home club's sum per game as well. The Champions
/// League books its own ([`cl_money`]).
fn book_money(records: &mut Records, mood: &MoodTables, cl: bool, index: usize, code: u32, tie: &[u8; PAIRING], gate: i32) {
    let side = |s: usize| (tie[s], u16::try_from(i16::from_le_bytes([tie[s + 2], tie[s + 3]])).ok());
    let (home, away) = if code & SECOND_LEG != 0 { (side(4), side(0)) } else { (side(0), side(4)) };
    let (country, Some(number)) = home else { return };
    let last = if cl { CL_FINAL_TIE } else { UEFA_FINAL_TIE };
    if index < last {
        if let Some(t) = records.team_mut(u16::from(country), number) {
            t.put::<i32>(BOOKED_EUROPE, t.get::<i32>(BOOKED_EUROPE).wrapping_add(gate));
        }
    }
    if cl {
        cl_money(records, mood, index, code, tie, home, away);
        return;
    }
    let Some(t) = records.team_mut(u16::from(country), number) else { return };
    let per_game = t.get::<i32>(TV_PER_GAME);
    if CENTRAL_TV.contains(&index) && country == GERMANY && t.get::<u16>(0x110) & CENTRALLY_MARKETED != 0 {
        t.put::<i32>(TELEVISION, t.get::<i32>(TELEVISION).wrapping_add(CENTRAL_TV_MONEY));
    } else {
        let sum = per_game.wrapping_add(t.get::<i32>(TV_SIGNING));
        t.put::<i32>(TELEVISION, t.get::<i32>(TELEVISION).wrapping_add(sum));
        t.put::<i32>(TV_SIGNING, 0);
    }
    if index == UEFA_FINAL_TIE
        && let (country, Some(number)) = away
        && let Some(t) = records.team_mut(u16::from(country), number)
    {
        t.put::<i32>(TELEVISION, t.get::<i32>(TELEVISION).wrapping_add(per_game));
    }
}

/// A team's ranking points of the season by competition (+0x930, four
/// floats) and its games counted for them (+0x940, four shorts), both
/// cleared at the season's end; the UEFA cup books into slot 3.
const RANK_POINTS: usize = 0x930;
const RANK_GAMES: usize = 0x940;
const UEFA_SLOT: usize = 3;
/// The UEFA cup's rounds by their first pairing: the qualifiers before
/// 0x32 score half a point, the rounds from 0x92 (the quarter-finals)
/// two, the others one; a win three times that, the final's winner six.
const FIRST_ROUND: usize = 0x32;
const QUARTER_FINALS: usize = 0x92;
const WIN: f32 = 3.0;
const FINAL_WIN: f32 = 6.0;

/// One club's ranking points and games in a slot (`FUN_0069e453`(slot,
/// points, games) on the club object; a club whose id has the top bits
/// 0xe000 books none).
pub(crate) fn rank(records: &mut Records, side: Side, slot: usize, points: f32, games: i16) {
    let (country, Some(number)) = side else { return };
    if let Some(t) = records.team_mut(u16::from(country), number) {
        let (p, g) = (RANK_POINTS + 4 * slot, RANK_GAMES + 2 * slot);
        t.put::<f32>(p, t.get::<f32>(p) + points);
        t.put::<i16>(g, t.get::<i16>(g).wrapping_add(games));
    }
}

/// A UEFA cup game's ranking points as `FUN_00421d45` books them (code
/// & 0x700 = 0x100; the Champions League's none here): the final's winner
/// by the game's goals (+8 > +9, else the second side) six; any other
/// game's winner by its goals — a second leg's +0xa/+0xb, a first leg's
/// +8/+9, both in the pairing's order — three times the round's points,
/// a draw the round's points to both.
fn ranking_points(records: &mut Records, index: usize, code: u32, tie: &[u8; PAIRING]) {
    let side = |s: usize| (tie[s], u16::try_from(i16::from_le_bytes([tie[s + 2], tie[s + 3]])).ok());
    if index == UEFA_FINAL_TIE {
        let winner = if tie[8] > tie[9] { side(0) } else { side(4) };
        rank(records, winner, UEFA_SLOT, FINAL_WIN, 1);
        return;
    }
    let points = if index < FIRST_ROUND {
        0.5
    } else if index < QUARTER_FINALS {
        1.0
    } else {
        2.0
    };
    let (first, second) = if code & SECOND_LEG != 0 { (tie[0xa], tie[0xb]) } else { (tie[8], tie[9]) };
    match first.cmp(&second) {
        std::cmp::Ordering::Greater => rank(records, side(0), UEFA_SLOT, points * WIN, 1),
        std::cmp::Ordering::Less => rank(records, side(4), UEFA_SLOT, points * WIN, 1),
        std::cmp::Ordering::Equal => {
            rank(records, side(4), UEFA_SLOT, points, 1);
            rank(records, side(0), UEFA_SLOT, points, 1);
        }
    }
}

/// The Champions League's slot of the ranking points, its points bonus
/// a game (`DAT_00b5dfac`, 300 000 at a new game, raised by the league's
/// talks) and the club's account of them (club +0x24c).
const CL_SLOT: usize = 2;
pub(crate) const POINTS_BONUS: usize = 0xb5dfac;
const CL_PRIZES: usize = 0x24c + CLUB_TO_TEAM;
/// The TV money a game brings (`DAT_00a3b3e4` × 600, × 4800, × 6000):
/// both clubs of a group game, the home club of a quarter- or
/// semi-final; the final's winner's and loser's (× 12000, × 7000).
const CL_GROUP_TV: i32 = 600_000;
const CL_QUARTER_TV: i32 = 4_800_000;
const CL_SEMI_TV: i32 = 6_000_000;
const CL_FINAL_WINNER: i32 = 12_000_000;
const CL_FINAL_LOSER: i32 = 7_000_000;
/// The groups' rounds score a point, the knock-out rounds two; the tie's
/// winner from the quarter-finals on one more, as no game.
const CL_GROUP_POINTS: f32 = 1.0;
const CL_TIE_POINTS: f32 = 2.0;
const CL_TIE_WON: f32 = 1.0;

/// The Champions League's run ends (the object's +0xf48 … +0xf58).
fn cl_end(records: &Records, k: usize) -> usize {
    records
        .block(CHAMPIONS)
        .and_then(|b| b.get(CL_ENDS + 4 * k..CL_ENDS + 4 * k + 4))
        .and_then(|w| usize::try_from(i32::from_le_bytes(w.try_into().ok()?)).ok())
        .unwrap_or(0)
}

fn add(records: &mut Records, side: Side, at: usize, money: i32) {
    if let (country, Some(number)) = side
        && let Some(t) = records.team_mut(u16::from(country), number)
    {
        t.put::<i32>(at, t.get::<i32>(at).wrapping_add(money));
    }
}

/// A Champions League game's money and ranking points (`FUN_0041ef40`,
/// `home` and `away` the game's): nothing in the qualifiers; a group game
/// gives both clubs the group TV money, a quarter- or semi-final the home
/// club its round's; the final's winner by its goals (+8 > +9, else the
/// away club) the winner's sum, its honours ([`final_honours`]) and six
/// points, the loser the loser's sum and its part. Before the final each
/// game books its points bonus and what it does to its clubs
/// ([`cl_game`]).
///
/// (A human club's co-trainer (club +0x84) the final takes away one time
/// in ten, the human told by his manager's +0xe4 bits 0x8000000 or
/// 0x4000000, asks of the match record the clock's marks of its goals
/// (+0xe, +0x10, +0x1a, +0x1b), which the replica's stand-in games leave
/// unwritten.)
fn cl_money(records: &mut Records, mood: &MoodTables, index: usize, code: u32, tie: &[u8; PAIRING], home: Side, away: Side) {
    let (groups, quarters, semis, last) = (cl_end(records, 0), cl_end(records, 2), cl_end(records, 3), cl_end(records, 4));
    if index < groups {
        return;
    }
    if index < quarters {
        cl_game(records, mood, code, false, tie, home, away, CL_GROUP_POINTS);
        add(records, home, TELEVISION, CL_GROUP_TV);
        add(records, away, TELEVISION, CL_GROUP_TV);
    } else if index < last {
        cl_game(records, mood, code, index >= semis, tie, home, away, CL_TIE_POINTS);
        add(records, home, TELEVISION, if index < semis { CL_QUARTER_TV } else { CL_SEMI_TV });
    } else {
        let (winner, loser) = if tie[8] > tie[9] { (home, away) } else { (away, home) };
        add(records, winner, TELEVISION, CL_FINAL_WINNER);
        add(records, loser, TELEVISION, CL_FINAL_LOSER);
        final_honours(records, mood, &CL_FINAL_HONOURS, winner, loser);
        rank(records, winner, CL_SLOT, FINAL_WIN, 1);
    }
}

/// One game's points bonus, ranking points and honours (`FUN_0041e8df`,
/// a second leg `FUN_0041ed16`): the winner by the game's goals takes
/// twice the bonus and three times the round's points, a draw the bonus
/// and the points to both — on a second leg both of a draw's points to
/// the away club, the original's slip. A group game's (its code's 0x300)
/// or a second leg's winner raises its human trainer's standing with the
/// board by two, a draw both by one ([`board`]), and a beaten club far
/// the stronger loses its standing ([`upset`]); a group game's winner
/// pays its squad's bonuses besides ([`bonuses`]). A second leg then
/// gives the tie's winner (`FUN_00677ed4`: the sum, then the away goals;
/// level, the pairing's first side, `FUN_0041eb5f` / `FUN_0041ec39`) its
/// point and its honours ([`through`]), a semi-final's winner more
/// standing and fifty marks.
#[allow(clippy::too_many_arguments)]
fn cl_game(records: &mut Records, mood: &MoodTables, code: u32, semi: bool, tie: &[u8; PAIRING], home: Side, away: Side, points: f32) {
    let bonus = records.globals.get::<i32>(POINTS_BONUS);
    let second = code & SECOND_LEG != 0;
    let honours = second || code & GROUP_CODE != 0;
    // The game's goals, the home club's first: the pairing's +8/+9, a
    // second leg's +0xb/+0xa.
    let (h, a) = if second { (tie[0xb], tie[0xa]) } else { (tie[8], tie[9]) };
    let won = |records: &mut Records, winner: Side, loser: Side| {
        add(records, winner, CL_PRIZES, bonus.wrapping_mul(2));
        if honours {
            if !second {
                bonuses(records, winner);
            }
            board(records, winner, 2);
            upset(records, winner, loser);
        }
        rank(records, winner, CL_SLOT, points * WIN, 1);
    };
    match h.cmp(&a) {
        std::cmp::Ordering::Greater => won(records, home, away),
        std::cmp::Ordering::Less => won(records, away, home),
        std::cmp::Ordering::Equal => {
            add(records, home, CL_PRIZES, bonus);
            add(records, away, CL_PRIZES, bonus);
            if honours {
                board(records, home, 1);
                board(records, away, 1);
            }
            rank(records, if second { away } else { home }, CL_SLOT, points, 1);
            rank(records, away, CL_SLOT, points, 1);
        }
    }
    if second {
        // `FUN_00677ed4`(+8, +0xa, +9, +0xb) 2: the pairing's second
        // side, the home club (`FUN_0041eb5f`).
        let (winner, loser) = if second_side_through(tie) { (home, away) } else { (away, home) };
        through(records, mood, winner, loser);
        rank(records, winner, CL_SLOT, CL_TIE_WON, 0);
        if semi {
            standing(records, winner, SEMI_WON, SEMI_CONFIDENCE);
            marks(records, winner, SEMI_MARKS);
        }
    }
}

/// Whether a two-legged tie's second side goes through (`FUN_00677ed4`
/// (+8, +0xa, +9, +0xb) 2): more goals over both legs, or as many and
/// more away — the first side's away goals the second leg's +0xa, the
/// second side's the first leg's +9; level on both, the first side.
fn second_side_through(tie: &[u8; PAIRING]) -> bool {
    let (first, other) = (u16::from(tie[8]) + u16::from(tie[0xa]), u16::from(tie[9]) + u16::from(tie[0xb]));
    other > first || other == first && tie[0xa] < tie[9]
}

/// A UEFA cup game's honours as `FUN_00421d45` books them (code & 0x700 =
/// 0x100): the final's winner by its goals (+8 > +9, else the second
/// side) and its loser theirs ([`final_honours`]); a second leg's tie
/// winner (by [`second_side_through`], the home club the second side)
/// fifteen marks and what a tie won brings ([`through`]), a semi-final's
/// (pairings 0x96 and 0x97) more standing and fifty marks. First legs
/// and the qualifiers' first games book none. (The final's result screen,
/// `FUN_006e3151` → dialog 0x131, is not shown.)
fn uefa_honours(records: &mut Records, mood: &MoodTables, index: usize, code: u32, tie: &[u8; PAIRING]) {
    let side = |s: usize| (tie[s], u16::try_from(i16::from_le_bytes([tie[s + 2], tie[s + 3]])).ok());
    if index == UEFA_FINAL_TIE {
        let (winner, loser) = if tie[8] > tie[9] { (side(0), side(4)) } else { (side(4), side(0)) };
        final_honours(records, mood, &UEFA_FINAL_HONOURS, winner, loser);
        return;
    }
    if code & SECOND_LEG == 0 {
        return;
    }
    let (winner, loser) = if second_side_through(tie) { (side(4), side(0)) } else { (side(0), side(4)) };
    upset(records, winner, loser);
    marks(records, winner, UEFA_TIE_MARKS);
    shift(records, mood, winner, TIE_WON);
    shift(records, mood, loser, LOST);
    bonuses(records, winner);
    if UEFA_SEMI_FINALS.contains(&index) {
        standing(records, winner, SEMI_WON, SEMI_CONFIDENCE);
        marks(records, winner, SEMI_MARKS);
    }
}

/// A side of a pairing or game: its country and its number, none where
/// the pairing's word is negative.
type Side = (u8, Option<u16>);

/// The group games' code bits (`CL_GROUPS`' 0x700 & 0x300), with which
/// `FUN_0041e8df` books a game's honours.
const GROUP_CODE: u32 = 0x300;
/// What a final does (`FUN_0041ef40`'s and `FUN_00421d45`'s last game):
/// the winner's and the loser's popularity with the public, the fans and
/// the media and the board's confidence ([`standing`]), the winner's
/// trainer's marks, the title and the finalist's part
/// ([`crate::honours::title`]), and where the club's history keeps it.
struct Final {
    won: ([i32; 3], i32),
    lost: ([i32; 3], i32),
    marks: i32,
    title: u8,
    finalist: u8,
    history: usize,
}
const CL_FINAL_HONOURS: Final = Final {
    won: ([20, 25, 10], 20),
    lost: ([-5, -5, -6], -6),
    marks: 250,
    title: 6,
    finalist: 0xe,
    history: crate::honours::HISTORY_CHAMPIONS_LEAGUE,
};
const UEFA_FINAL_HONOURS: Final = Final {
    won: ([16, 16, 8], 16),
    lost: ([-4, -4, -2], -4),
    marks: 200,
    title: 8,
    finalist: 0xf,
    history: crate::honours::HISTORY_UEFA_CUP,
};
/// The team's will to win, mood and respect a final won, a tie won and
/// either lost move (`FUN_00714463`, `FUN_0071448e`, `FUN_007144b9`).
const FINAL_WON: [i32; 3] = [-5, 2, 5];
const TIE_WON: [i32; 3] = [2, 2, 2];
const LOST: [i32; 3] = [-3, -3, -2];
/// A semi-final won (`FUN_0041eb5f`, `FUN_00421d45`): standing, the
/// board's confidence and marks; the UEFA cup's semi-finals' pairings.
const SEMI_WON: [i32; 3] = [4, 6, 4];
const SEMI_CONFIDENCE: i32 = 5;
const SEMI_MARKS: i32 = 50;
const UEFA_SEMI_FINALS: std::ops::Range<usize> = 0x96..0x98;
/// The marks a UEFA cup tie won brings its trainer.
const UEFA_TIE_MARKS: i32 = 15;
/// A beaten club this much the stronger by its squad (club +0x9c) than
/// its winner loses that much standing (`FUN_004226c3`), the first that
/// holds.
const UPSETS: [(i32, [i32; 3]); 2] = [(0x14, [-6, -9, -6]), (0xc, [-4, -6, -4])];
/// The team's will to win and respect within their bounds (team +0x95a
/// within ±200, `FUN_0069efe8`; club +0x92 within 0 and 200,
/// `FUN_00714849`).
const WILL_MOST: i32 = 200;
const RESPECT_MOST: i32 = 200;
/// The team's mood within 0 and 200 (club +0x9e, `FUN_007147ce`).
const MOOD_MOST: i32 = 200;
/// The club's bonuses paid (club +0x288) and its European cup bonus a
/// man and game (club +0x4cc, cleared at the group draw).
const BONUSES_PAID: usize = 0x288 + CLUB_TO_TEAM;
const CUP_BONUS: usize = 0x4cc + CLUB_TO_TEAM;

fn club(side: Side) -> Option<(u8, i16)> {
    let (country, Some(number)) = side else { return None };
    Some((country, number as i16))
}

/// A final's honours (`FUN_0041ef40`, `FUN_00421d45`): the winner's and
/// the loser's standing, the winner's trainer's marks, the title to the
/// winner and the finalist's part to the loser, the winner's squad's
/// bonuses, its sponsor's extra and its human's title premium
/// ([`crate::settlement::europe_title`]), the teams' moods, and the
/// winner's European cup in its titles list and its history.
fn final_honours(records: &mut Records, mood: &MoodTables, f: &Final, winner: Side, loser: Side) {
    standing(records, winner, f.won.0, f.won.1);
    standing(records, loser, f.lost.0, f.lost.1);
    marks(records, winner, f.marks);
    if let ((wc, Some(wn)), (lc, Some(ln))) = (winner, loser) {
        crate::honours::title(records, u16::from(wc), wn, f.title);
        crate::honours::title(records, u16::from(lc), ln, f.finalist);
    }
    bonuses(records, winner);
    shift(records, mood, winner, FINAL_WON);
    shift(records, mood, loser, LOST);
    if let (country, Some(number)) = winner {
        crate::settlement::europe_title(records, u16::from(country), number);
        crate::honours::european_title(records, u16::from(country), number);
        crate::honours::history_title(records, u16::from(country), number, f.history);
    }
}

/// A tie won (`FUN_0041eb5f`, `FUN_0041ec39`): the beaten club's upset,
/// both teams' moods, the winner's squad's bonuses.
fn through(records: &mut Records, mood: &MoodTables, winner: Side, loser: Side) {
    upset(records, winner, loser);
    shift(records, mood, winner, TIE_WON);
    shift(records, mood, loser, LOST);
    bonuses(records, winner);
}

/// The popularity of a club's trainer and manager and the board's
/// confidence (`FUN_00418065`, [`crate::exhibition::move_standing`]).
fn standing(records: &mut Records, side: Side, by: [i32; 3], confidence: i32) {
    if let Some(c) = club(side) {
        crate::exhibition::move_standing(records, c, by, confidence);
    }
}

/// The human trainer's season marks (`FUN_006dd987`).
fn marks(records: &mut Records, side: Side, by: i32) {
    if let Some(c) = club(side) {
        crate::standing::marks(records, c, by);
    }
}

/// A beaten club's standing by its winner's strength (`FUN_004226c3`):
/// its squad's (club +0x9c) more than twenty over the winner's costs it
/// 6/9/6, more than twelve 4/6/4, the confidence kept.
fn upset(records: &mut Records, winner: Side, loser: Side) {
    let strength = |r: &Records, s: Side| club(s).and_then(|(c, n)| r.team(u16::from(c), n as u16)).map(|t| i32::from(t.squad_strength()));
    let (Some(w), Some(l)) = (strength(records, winner), strength(records, loser)) else { return };
    if let Some(&(_, by)) = UPSETS.iter().find(|&&(over, _)| w + over < l) {
        standing(records, loser, by, 0);
    }
}

/// A human trainer's standing with the board by a game (`FUN_006cdb29`).
fn board(records: &mut Records, side: Side, by: i8) {
    if let Some(c) = club(side) {
        crate::standing::board(records, c, by);
    }
}

/// The squad's bonuses for a game won (`FUN_00713f1c`): each man of it
/// (club +0xe2) the club's special bonus for the game ([`special_bonus`])
/// and its European cup bonus into its bonuses paid.
fn bonuses(records: &mut Records, side: Side) {
    let special = special_bonus(records, side);
    pay_squad(records, side, |t| special.wrapping_add(t.get::<i32>(CUP_BONUS)));
}

/// `FUN_00713f1c` itself: the sum a man the club's record gives, times
/// its squad (club +0xe2), into its bonuses paid.
fn pay_squad(records: &mut Records, side: Side, per_man: impl Fn(&crate::records::Team) -> i32) {
    let Some((country, number)) = club(side) else { return };
    if let Some(t) = records.team_mut(u16::from(country), number as u16) {
        let paid = i32::from(t.player_count() as i16).wrapping_mul(per_man(t));
        t.put::<i32>(BONUSES_PAID, t.get::<i32>(BONUSES_PAID).wrapping_add(paid));
    }
}

/// The special bonus a club plays the game for (club +0xb0): a human
/// club's from its extra data (+0x394, the tactics' "Sonderprämie",
/// `FUN_00639e63`), a computer club's object none.
fn special_bonus(records: &Records, side: Side) -> i32 {
    extra_slot(records, side).and_then(|x| records.extras.get(x)).map_or(0, |x| x.special_bonus())
}

fn extra_slot(records: &Records, side: Side) -> Option<usize> {
    let (country, number) = club(side)?;
    let human = records.team(u16::from(country), number as u16)?.human();
    usize::from(human).checked_sub(1)
}

/// A game's sides at home and away and their goals in that order (the
/// match's +0xe and +0x10): a second leg's home the pairing's second
/// side, its goals +0xb and +0xa.
fn game(tie: &[u8; PAIRING], code: u32) -> ([Side; 2], [u8; 2]) {
    let side = |s: usize| (tie[s], u16::try_from(i16::from_le_bytes([tie[s + 2], tie[s + 3]])).ok());
    if code & SECOND_LEG != 0 { ([side(4), side(0)], [tie[0xb], tie[0xa]]) } else { ([side(0), side(4)], [tie[8], tie[9]]) }
}

/// The team's runs (`FUN_0069e937`, team +0x948 …): games without a
/// goal, without one conceded, won and lost in a row, a draw ending the
/// last two; the league's own four (+0x94c, +0x94e, +0x954, +0x956) the
/// third argument moves beside them, which a European game leaves (0)
/// and a league match does not (1, `FUN_007108d3`).
const NO_GOAL_RUN: usize = 0x948;
const CLEAN_RUN: usize = 0x94a;
const WON_RUN: usize = 0x950;
const LOST_RUN: usize = 0x952;
const LEAGUE_RUNS: usize = 4;

fn streaks(records: &mut Records, side: Side, own: u8, other: u8) {
    let Some((country, number)) = club(side) else { return };
    team_runs(records, (country, number as u16), own, other, false);
}

pub(crate) fn team_runs(records: &mut Records, (country, number): (u8, u16), own: u8, other: u8, league: bool) {
    let Some(t) = records.team_mut(u16::from(country), number) else { return };
    for (at, on) in [(NO_GOAL_RUN, own == 0), (CLEAN_RUN, other == 0), (WON_RUN, own > other), (LOST_RUN, own < other)] {
        let ats: &[usize] = if league { &[at, at + LEAGUE_RUNS] } else { &[at] };
        for &at in ats {
            t.put::<i16>(at, if on { t.get::<i16>(at).wrapping_add(1) } else { 0 });
        }
    }
}

/// The points toward the trainer of the month a game's winner brings
/// (`FUN_0040b67b` with 2 → `FUN_0040b5a9`): its human trainer's (club
/// +0x8a) at his record's +0x2132 (`FUN_006a6727`), its trainer's and
/// its manager-trainer's (club +0x80, +0x7e) at their persons' +0x52
/// (`FUN_00408f6d`). The month's best is named from them
/// ([`crate::month_award`]). A draw brings none.
pub(crate) const MONTH_POINTS_HUMAN: usize = 0x2132;
pub(crate) const MONTH_POINTS_PERSON: usize = 0x52;
const GAME_WON_POINTS: i16 = 2;

/// A person's points of the month moved, in both copies the replica
/// keeps of him (the pool's block the save holds and the parsed person).
pub(crate) fn add_month_points(records: &mut Records, id: u16, by: i16) {
    let Some(p) = records.persons.get_mut(usize::from(id)) else { return };
    let v = p.get::<i16>(MONTH_POINTS_PERSON).wrapping_add(by);
    p.put::<i16>(MONTH_POINTS_PERSON, v);
    let at = MONTH_POINTS_PERSON - 0x20;
    if let Some(w) = records.block_mut(&format!("{}[{id}]", crate::staff_market::CO_POOL)).and_then(|b| b.get_mut(at..at + 2)) {
        w.copy_from_slice(&v.to_le_bytes());
    }
}

pub(crate) fn month_points(records: &mut Records, side: Side) {
    let Some((country, number)) = club(side) else { return };
    let Some(t) = records.team(u16::from(country), number as u16) else { return };
    let (trainer, [manager_trainer, coach, _]) = (t.humans()[0], t.staff());
    if let Some(m) = usize::from(trainer).checked_sub(1).and_then(|i| records.managers.get_mut(i)) {
        m.put::<i16>(MONTH_POINTS_HUMAN, m.get::<i16>(MONTH_POINTS_HUMAN).wrapping_add(GAME_WON_POINTS));
    }
    for id in [coach, manager_trainer] {
        if id != 0 {
            add_month_points(records, id, GAME_WON_POINTS);
        }
    }
}

/// What a European game does to its clubs before its money
/// (`FUN_00421d45`'s head): both teams' runs, the winner's trainers'
/// points.
fn before_money(records: &mut Records, [home, away]: [Side; 2], [h, a]: [u8; 2]) {
    streaks(records, home, h, a);
    streaks(records, away, a, h);
    match h.cmp(&a) {
        std::cmp::Ordering::Greater => month_points(records, home),
        std::cmp::Ordering::Less => month_points(records, away),
        std::cmp::Ordering::Equal => {}
    }
}

/// And after its honours (`FUN_00421d45`'s tail): each kept club's
/// European record in its history ([`crate::honours::history_european_game`]),
/// both squads' men booked ([`bans_served`]) and marked for their
/// next match ([`next_marks`], called after it), each side away from
/// `ground` (the match's +0x28, `FUN_006782aa`) its travel ([`travel`]),
/// and a human club's special bonus spent (club +0xb0 = 0). The club's
/// next match, its men's marks for it and a computer side's line-up
/// (`FUN_00710893`: `FUN_0062bfc9`, `FUN_0062f609`, `FUN_0042a76e`) the
/// replica reckons where they are asked for, and the club object written
/// back (`FUN_0063df96`) is the record itself.
fn after_honours(records: &mut Records, ground: (u8, i16), sides: [Side; 2], [h, a]: [u8; 2], reds: &[(u16, i16)]) {
    for (side, own, other) in [(sides[0], h, a), (sides[1], a, h)] {
        if let Some((country, number)) = club(side) {
            crate::honours::history_european_game(records, u16::from(country), number as u16, own, other);
        }
    }
    for side in sides {
        bans_served(records, side, reds);
    }
    for side in sides {
        if club(side).is_some_and(|c| c != ground) {
            travel(records, side, ground);
        }
    }
    for side in sides {
        if let Some(x) = extra_slot(records, side).and_then(|x| records.extras.get_mut(x)) {
            x.set_special_bonus(0);
        }
    }
}

/// What the European supercup's winner and loser take: the prize
/// (`DAT_00a3b330`), the standing with the public, the fans and the
/// media and the board's confidence (`FUN_00418065`), the winner's
/// trainer's marks (`FUN_006dd987`) and the title's kind
/// (`FUN_006b50a4`).
const SUPERCUP_PRIZE: i32 = 1_000_000;
const SUPERCUP_WON: ([i32; 3], i32) = ([2, 2, 1], 2);
const SUPERCUP_LOST: ([i32; 3], i32) = ([-2, -2, -1], -2);
const SUPERCUP_MARKS: i32 = 15;
const SUPERCUP_TITLE: u8 = 9;
/// The bonus a man the club offers for the supercup (club +0x4d0), the
/// only sum its winner's squad is paid (`FUN_00713f1c`).
const SUPERCUP_BONUS: usize = 0x4d0 + CLUB_TO_TEAM;

/// The European supercup's game at the matchday's end (`FUN_007108d3`'s
/// branch for 0x60000000, the pairing written before): `FUN_0042190a`
/// gives both clubs `DAT_00a3b314` of TV money, the winner (+0xd, 0 the
/// first side) the prize into its prizes (club +0x24c), its squad its
/// supercup bonus ([`pay_squad`]) and its standing, the loser as much off, the
/// winner's trainer his marks, the title, its human's premium
/// ([`crate::settlement::title_premium`]) and the title in its history.
/// Then both teams' runs (`FUN_0069e937` with 0: the visitor's against
/// its own goals, the original passing the match's +0x10 twice), half
/// the gate (+0x38) on each club's European gates (club +0x238), both
/// squads' men booked ([`bans_served`], `FUN_00744fe1`) and marked for
/// their next match (`FUN_00710893`), and the visitor's travel to the
/// ground (`FUN_00622472` with 1). Left out: the game's line in the
/// supercups' list (`FUN_00424329`, `DAT_00b1a708`) and the title's
/// news (`FUN_006e32f7`, event 0x131).
fn supercup(records: &mut Records, data: &Data, (tie, m): (&[u8; PAIRING], &sim::Match), day: usize, reds: &[(u16, i16)]) {
    let (sides, _) = game(tie, SUPERCUP_GAME);
    for side in sides {
        add(records, side, TELEVISION, CENTRAL_TV_MONEY);
    }
    let (winner, loser) = if tie[0xd] == 0 { (sides[0], sides[1]) } else { (sides[1], sides[0]) };
    add(records, winner, CL_PRIZES, SUPERCUP_PRIZE);
    pay_squad(records, winner, |t| t.get::<i32>(SUPERCUP_BONUS));
    standing(records, winner, SUPERCUP_WON.0, SUPERCUP_WON.1);
    standing(records, loser, SUPERCUP_LOST.0, SUPERCUP_LOST.1);
    marks(records, winner, SUPERCUP_MARKS);
    if let (country, Some(number)) = winner {
        crate::honours::title(records, u16::from(country), number, SUPERCUP_TITLE);
        crate::settlement::title_premium(records, u16::from(country), number);
        crate::honours::history_title(records, u16::from(country), number, crate::honours::HISTORY_EUROPEAN_SUPERCUP);
    }
    let [h, a] = m.goals.map(|g| g as u8);
    streaks(records, sides[0], h, a);
    streaks(records, sides[1], a, a);
    for side in sides {
        add(records, side, BOOKED_EUROPE, m.gate / 2);
    }
    for side in sides {
        bans_served(records, side, reds);
    }
    next_marks(records, data, &sides, day);
    if let Some(ground) = club(sides[0]) {
        travel(records, sides[1], ground);
    }
}

/// What the world cup brings the champion's cup's winner, its first
/// side (`FUN_00421bfa`): the TV money (`DAT_00a3b308`), and should it
/// win (the pairing's +0xd nought) the prize (`FUN_0042183e` with 1,
/// `DAT_00a3b330`), the standing as the supercup's winner's, its
/// trainer's marks, the title's kind, its human's premium and the title
/// in its history (kind 4, +0x5c). The club abroad it meets is given
/// nothing.
const WORLD_CUP_TV: i32 = 3_000_000;
const WORLD_CUP_TITLE: u8 = 10;
/// What the trip costs the first side (`DAT_00a3b37c` on club +0x2a8).
const WORLD_CUP_TRIP: i32 = 100_000;

/// The world cup's game at the matchday's end (`FUN_007108d3`'s branch
/// for 0x70000000, the pairing written before): the first side's runs
/// (`FUN_0069e937` with 0, the match's goals +0xe/+0x10), its money and
/// title (`FUN_00421bfa`, [`WORLD_CUP_TV`]) and its trip
/// ([`WORLD_CUP_TRIP`]). Left out: the game's line in the world cups'
/// list (`FUN_00424398`).
fn world_cup(records: &mut Records, (tie, m): (&[u8; PAIRING], &sim::Match)) {
    let ([home, _], _) = game(tie, WORLD_CUP_GAME);
    let [h, a] = m.goals.map(|g| g as u8);
    streaks(records, home, h, a);
    add(records, home, TELEVISION, WORLD_CUP_TV);
    if tie[0xd] == 0 {
        add(records, home, CL_PRIZES, SUPERCUP_PRIZE);
        standing(records, home, SUPERCUP_WON.0, SUPERCUP_WON.1);
        marks(records, home, SUPERCUP_MARKS);
        if let (country, Some(number)) = home {
            crate::honours::title(records, u16::from(country), number, WORLD_CUP_TITLE);
            crate::settlement::title_premium(records, u16::from(country), number);
            crate::honours::history_title(records, u16::from(country), number, crate::honours::HISTORY_WORLD_CUP);
        }
    }
    add(records, home, TRAVEL, WORLD_CUP_TRIP);
}

/// An Intertoto game's (`FUN_00422775`): each side of a played country
/// its runs and its bans run down, the visitor its travel to the home
/// ground; no history, no trainers' points, no bonus.
fn intertoto_records(records: &mut Records, [home, away]: [Side; 2], [h, a]: [u8; 2], reds: &[(u16, i16)]) {
    let played = |r: &Records, side: Side| r.globals.played(i16::from(side.0));
    if played(records, home) {
        streaks(records, home, h, a);
        bans_served(records, home, reds);
    }
    if played(records, away) {
        streaks(records, away, a, h);
        bans_served(records, away, reds);
        if let Some(ground) = club(home) {
            travel(records, away, ground);
        }
    }
}

/// A man's European ban's kind (R+0x239, the club's player object's
/// +0x3b), cleared with the ban.
const EUROPE_BAN_KIND: usize = 0x239;
const BAN_GAMES: u8 = 0x1f;

/// The squad's men after a game (`FUN_00744fe1` → `FUN_00744ffe`,
/// `FUN_00745049` for each man of club +0xb50), by the bits the game's
/// walk left them (R+0x25b, the object's +0x57). One who played (bit 0)
/// counts the game among his season's and his career's European
/// appearances (R+0x264, R+0x265); a second yellow (0x10) counts his
/// yellow (R+0x235) and bans him a game, its kind 0x40; else a yellow
/// (8) counts, a straight red (0x20) keeps the ban's games — those its
/// kind gave at the sending-off (`FUN_00674a06` for a European game:
/// half the league's [`crate::matches::RED_BANS`] and one, ten at most,
/// the kind beside them, a human club's man an offence of level 2 noted
/// where the kind is one of [`NOTED_REDS`]) — and marks its length not
/// known yet (kind 0x80), and a man with neither stands
/// unbanned, his third yellow and every second after it, under no ban
/// kind yet, banning him a game (kind 0x20) — the check the second
/// yellow's branch makes reads the kind it just set and never bans. One
/// who did not play serves a game of his European ban (R+0x238, the
/// object's +0x3a), its kind (R+0x239) cleared with it. Every man's ban
/// of weeks (R+0x22a) runs a week shorter (`FUN_0070304f`,
/// `FUN_0070302d`). The position a human club's man learns from the
/// game (`FUN_00745281`, clubs with a manager at +0x8a/+0x8b) and the
/// human trainer's count of young men played (`FUN_006dd3dd`) wait.
/// A straight red's ban as `FUN_00674a06` books it for a European game —
/// and for any family it does not know, England's league cup's among
/// them: half the league's [`crate::matches::RED_BANS`] and one, ten at
/// most (R+0x238), its kind beside it (R+0x239), a human club's man an
/// offence of level 2 where the kind is one of [`NOTED_REDS`].
pub(crate) fn european_red(p: &mut crate::records::Player, kind: i16, human: bool) {
    let k = usize::from(kind as u8 & BAN_GAMES);
    p.set_europe_ban(((crate::matches::RED_BANS[k] >> 1) + 1).min(MOST_RED_GAMES));
    p.put::<u8>(EUROPE_BAN_KIND, kind as u8);
    if human && NOTED_REDS[k] != 0 {
        crate::discipline::note_offence(p, RED_OFFENCE);
    }
}

fn bans_served(records: &mut Records, side: Side, reds: &[(u16, i16)]) {
    let Some((country, number)) = club(side) else { return };
    let Some(team) = records.team(u16::from(country), number as u16) else { return };
    let (squad, human) = (team.players(), team.humans() != [0, 0]);
    for id in squad {
        if let Some(&(_, kind)) = reds.iter().find(|r| r.0 == id)
            && let Some(p) = records.player_mut(id)
        {
            european_red(p, kind, human);
        }
        let Some(p) = records.player_mut(id) else { continue };
        let bits = p.match_bits();
        if bits & PLAYED == 0 {
            let ban = p.europe_ban();
            if ban & BAN_GAMES != 0 {
                let left = ban.wrapping_sub(1);
                p.set_europe_ban(left);
                if left & BAN_GAMES == 0 {
                    p.put::<u8>(EUROPE_BAN_KIND, 0);
                    p.set_europe_ban(0);
                }
            }
        } else {
            p.put::<u8>(EUROPE_APPEARANCES, p.get::<u8>(EUROPE_APPEARANCES).wrapping_add(1));
            p.set_career_europe_appearances(p.career_europe_appearances().wrapping_add(1));
            let mut cards = p.europe_cards();
            if bits & SECOND_YELLOW != 0 {
                cards[0] = cards[0].wrapping_add(1);
                p.set_europe_cards(cards);
                p.put::<u8>(EUROPE_BAN_KIND, SECOND_YELLOW_BAN);
                p.set_europe_ban(1);
            } else {
                if bits & CAUTIONED != 0 {
                    cards[0] = cards[0].wrapping_add(1);
                    p.set_europe_cards(cards);
                }
                if bits & STRAIGHT_RED != 0 {
                    p.set_europe_ban(p.europe_ban() & BAN_GAMES);
                    p.put::<u8>(EUROPE_BAN_KIND, p.get::<u8>(EUROPE_BAN_KIND) | RED_BAN);
                } else {
                    p.set_europe_ban(0);
                    let yellows = cards[0];
                    if yellows >= 3 && yellows & 1 == 1 && bits & CAUTIONED != 0 && p.get::<u8>(EUROPE_BAN_KIND) == 0 {
                        p.set_europe_ban(1);
                        p.put::<u8>(EUROPE_BAN_KIND, YELLOWS_BAN);
                    }
                }
            }
        }
        if p.banned_weeks() > 0 {
            p.set_banned_weeks(p.banned_weeks() - 1);
        }
    }
}

/// A European red's ban in games at most, and the kinds whose red notes
/// a human club's man an offence (`DAT_008a0700`, of level 2).
const MOST_RED_GAMES: u8 = 10;
const NOTED_REDS: [u8; 32] = [0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
const RED_OFFENCE: u8 = 2;

/// The bits of a man's game (R+0x25b): he played, was cautioned, sent
/// off with a second yellow or straight (`sim`'s ledger bits), and the
/// European ban's kinds they leave (R+0x239).
const PLAYED: u8 = 1;
const CAUTIONED: u8 = 8;
const SECOND_YELLOW: u8 = 0x10;
const STRAIGHT_RED: u8 = 0x20;
const SECOND_YELLOW_BAN: u8 = 0x40;
const RED_BAN: u8 = 0x80;
const YELLOWS_BAN: u8 = 0x20;
/// His season's European appearances (R+0x264, the object's +0x5f).
const EUROPE_APPEARANCES: usize = 0x264;

/// Each side's men marked anew for the club's next match after the game
/// (`FUN_00710893` → `FUN_0062f609(club, −1)`): the match the club notes
/// next (`FUN_0062bfc9`, [`crate::year::next_match`] from the day after
/// `day`), its kind setting each man's suspension (R+0x229) by
/// [`crate::cards::next_match_mark`]; then a computer side lines up for
/// it (`FUN_0042a76e`), which the save keeps until the next kick-off.
fn next_marks(records: &mut Records, data: &Data, sides: &[Side], day: usize) {
    for &side in sides {
        let Some((country, number)) = club(side) else { continue };
        mark_for_next(records, &data.calendar, (country, number as u16), day);
        crate::autolineup::line_up_computer(records, data, u16::from(country), number as u16);
        crate::training_day::store_squad(records, (u16::from(country), number as u16));
    }
}

/// One club's men marked for its next match ([`next_marks`]).
pub(crate) fn mark_for_next(records: &mut Records, calendar: &Calendar, (country, number): (u8, u16), day: usize) {
    let Some(team) = records.team(u16::from(country), number) else { return };
    let kind = crate::year::next_match(records, calendar, team, day).map_or(0, |m| m.kind);
    crate::cards::mark_squad(records, (u16::from(country), number), kind);
}

/// A visiting side's travel (`FUN_00622472` with 1, club +0x2a8): to a
/// ground abroad `DAT_00a3b3dc` for each man of the squad (club +0xe2)
/// and ten more; to another ground of its own country the distance
/// (`FUN_0067792f`) times `DAT_00a3b418`.
const TRAVEL: usize = 0x2a8 + CLUB_TO_TEAM;
const TRIP_ABROAD: i32 = 2_000;
const TRIP_ESCORT: i32 = 10;
const TRIP_PER_UNIT: i32 = 20;

fn travel(records: &mut Records, side: Side, ground: (u8, i16)) {
    let Some((country, number)) = club(side) else { return };
    let Some(t) = records.team(u16::from(country), number as u16) else { return };
    let cost = if ground.0 != country {
        TRIP_ABROAD.wrapping_mul(i32::from(t.player_count() as i16) + TRIP_ESCORT)
    } else if ground.1 != number {
        distance(records, (country, number), ground).wrapping_mul(TRIP_PER_UNIT)
    } else {
        return;
    };
    if let Some(t) = records.team_mut(u16::from(country), number as u16) {
        t.put::<i32>(TRAVEL, t.get::<i32>(TRAVEL).wrapping_add(cost));
    }
}

/// A national cup side's travel (`FUN_00622472` with 0, club +0x2a8),
/// to a ground not its own: the distance (`FUN_0067792f`) times
/// `DAT_00a3b418` where the ground's club number is not its own, whatever
/// the ground's country.
pub(crate) fn cup_travel(records: &mut Records, (country, number): (u8, u16), ground: (u8, i16)) {
    if ground.1 == number as i16 {
        return;
    }
    let cost = distance(records, (country, number as i16), ground).wrapping_mul(TRIP_PER_UNIT);
    if let Some(t) = records.team_mut(u16::from(country), number) {
        t.put::<i32>(TRAVEL, t.get::<i32>(TRAVEL).wrapping_add(cost));
    }
}

/// Two clubs' distance (`FUN_0067792f`): the root of their map places'
/// squares, truncated; a club of a country not played, or past its
/// country's clubs, at the map's origin (`FUN_0063e837`).
pub(crate) fn distance(records: &Records, a: (u8, i16), b: (u8, i16)) -> i32 {
    let at = |(country, number): (u8, i16)| -> (i32, i32) {
        if !records.globals.played(i16::from(country)) || number >= records.countries.team_count(usize::from(country)) {
            return (0, 0);
        }
        u16::try_from(number).ok().and_then(|n| records.team(u16::from(country), n)).map_or((0, 0), |t| {
            let [x, y] = t.map_at();
            (i32::from(x), i32::from(y))
        })
    };
    let ((x1, y1), (x2, y2)) = (at(a), at(b));
    f64::from((x1 - x2) * (x1 - x2) + (y1 - y2) * (y1 - y2)).sqrt() as f32 as i32
}

/// The team's will to win, mood and respect moved (`FUN_0069efe8`,
/// `FUN_007147ce`, `FUN_00714849`), the mood telling a human's squad
/// (`FUN_00771701`, [`crate::interview::team_mood`]).
fn shift(records: &mut Records, mood: &MoodTables, side: Side, [will, by, respect]: [i32; 3]) {
    let Some(c) = club(side) else { return };
    let Some(t) = records.team_mut(u16::from(c.0), c.1 as u16) else { return };
    t.set_will_to_win((i32::from(t.will_to_win()) + will).clamp(-WILL_MOST, WILL_MOST) as i16);
    t.set_respect((i32::from(t.respect()) + respect).clamp(0, RESPECT_MOST) as i16);
    if t.humans() != [0, 0] {
        crate::interview::team_mood(records, mood, c, by);
    } else {
        t.set_mood((i32::from(t.mood()) + by).clamp(0, MOOD_MOST) as u8);
    }
}

/// Two legs' winner (`FUN_00677ed4`(+8, +0xa, +9, +0xb)): 1 the
/// pairing's first side by the sum, or level on it by the away goals, 2
/// the second, 0 level on both.
pub(crate) fn decided(tie: &[u8; PAIRING]) -> i32 {
    let (a, b, c, d) = (i32::from(tie[8]), i32::from(tie[0xa]), i32::from(tie[9]), i32::from(tie[0xb]));
    if c + d < a + b {
        1
    } else if a + b == c + d {
        if b < c {
            2
        } else if c < b {
            1
        } else {
            0
        }
    } else {
        2
    }
}

/// One walked game written into its pairing: the walk's end copies its
/// goals over the record's (`FUN_006f0efd`: a first leg's or a single
/// game's to +0x08/+0x09, a return leg's to +0x0a/+0x0b the pairing's
/// way round), and `FUN_004228a9` writes them into the pairing — a game
/// that decides (+0x20's 0x80000) its winner at +0xd (0 the first side;
/// level, which the penalties' goals leave none, the second) and its
/// extra time's and penalties' bits (0xc0), a return leg its winner by
/// the sum, then the away goals ([`decided`]). The match's bits 4 and 2
/// settle it against its home side or its visitor first.
pub(crate) fn settle(tie: &mut [u8; PAIRING], m: &sim::Match) {
    let flags = m.flags;
    if m.kind & SECOND_LEG == 0 {
        (tie[8], tie[9]) = (m.goals[0] as u8, m.goals[1] as u8);
        tie[0xc] = 0;
        if m.kind & DECIDES != 0 {
            tie[0xd] = if flags & HOME_LOSES != 0 {
                1
            } else if flags & AWAY_LOSES != 0 {
                0
            } else {
                u8::from(tie[8] <= tie[9])
            };
            tie[0xc] = flags & OVERTIME;
        }
        tie[0xc] |= FIRST_PLAYED;
    } else {
        (tie[0xa], tie[0xb]) = (m.goals[1] as u8, m.goals[0] as u8);
        tie[0xd] = u8::from(decided(tie) != 1);
        if flags & HOME_LOSES != 0 {
            tie[0xd] = 0;
        } else if flags & AWAY_LOSES != 0 {
            tie[0xd] = 1;
        } else {
            tie[0xc] = flags & OVERTIME;
        }
        tie[0xc] |= SECOND_PLAYED;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A walked game goes into its pairing as `FUN_006f0efd` and
    /// `FUN_004228a9` write it: a first leg stands alone, the return leg
    /// (the pairing's second side at home) decides on the sum and then
    /// the away goals, a final in its one game; extra time's and the
    /// penalties' bits ride along where the game decides, the listing's
    /// own match in its row as the walk takes it.
    #[test]
    fn the_walked_legs_write_their_pairing_as_the_original() {
        let game = |kind: u32, goals: [i16; 2], flags: u8| {
            let mut m = sim::Match::default();
            (m.kind, m.goals, m.flags) = (kind, goals, flags);
            m
        };
        let mut tie = [0u8; PAIRING];
        (tie[0], tie[4]) = (14, 6);
        settle(&mut tie, &game(0x5000_0400, [2, 1], sim::OVER));
        assert_eq!((tie[8], tie[9], tie[0xc], tie[0xd]), (2, 1, FIRST_PLAYED, 0));
        // 2:1 and 1:2 back, the second side's away goal deciding
        let mut back = tie;
        settle(&mut back, &game(0xd008_0400, [2, 1], sim::OVER));
        assert_eq!((back[8], back[9], back[0xa], back[0xb]), (2, 1, 1, 2), "the first leg stays");
        assert_eq!((back[0xc], back[0xd]), (SECOND_PLAYED, 1));
        // 0:1 back: the first side through; 1:0 back, level on the sum,
        // the second side on its away goal
        let mut back = tie;
        settle(&mut back, &game(0xd008_0400, [0, 1], sim::OVER));
        assert_eq!((back[0xa], back[0xb], back[0xd]), (1, 0, 0));
        let mut back = tie;
        settle(&mut back, &game(0xd008_0400, [1, 0], sim::OVER));
        assert_eq!((back[0xa], back[0xb], back[0xd]), (0, 1, 1));
        // level after extra time, the shootout's goals in the score
        let mut back = tie;
        settle(&mut back, &game(0xd008_0400, [2 + 4, 1 + 3], sim::OVER | sim::PENS | sim::EXTRA));
        assert_eq!((back[0xc], back[0xd]), (SECOND_PLAYED | OVERTIME, 1));
        // a final decides in its game, a level one for the second side
        let mut fin = [0u8; PAIRING];
        (fin[0], fin[4]) = (14, 6);
        settle(&mut fin, &game(CL_FINAL, [0, 1], sim::OVER | sim::EXTRA));
        assert_eq!((fin[8], fin[9], fin[0xc], fin[0xd]), (0, 1, FIRST_PLAYED | sim::EXTRA, 1));
        settle(&mut fin, &game(CL_FINAL, [1, 0], sim::OVER));
        assert_eq!((fin[0xc], fin[0xd]), (FIRST_PLAYED, 0));
        // the listing: a return leg's home the second side, the first
        // leg carried, its kind the run's code with the pairing's number
        let run = Run { block: UEFA_CUP, base: UEFA_TIES, first: 2, count: 3, code: 0xd008_0003, or: 0xd008_0003 & 0xffff_ff00, listed: UEFA_LISTED, stage: 0 };
        let m = listing(&run, 3, &tie, None);
        assert_eq!((m.ids, m.leg, m.home_nation, m.home_id), ([6, 0, 14, 0], [2, 1], 6, 0));
        assert_eq!((m.kind, m.stage), (0xd008_0103, 0));
        let fin = Run { block: CHAMPIONS, base: 0, first: 166, count: 1, code: CL_FINAL, or: CL_FINAL, listed: CL_LISTED, stage: FINAL_STAGE };
        let m = listing(&fin, 166, &tie, Some((0x0e, 3)));
        assert_eq!((m.ids, m.leg, m.home_nation, m.home_id), ([14, 0, 6, 0], [0, 0], 0x0e, 3));
        assert_eq!((m.kind, m.stage), (0x5008_04a6, FINAL_STAGE));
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
        play_on(&mut ours, &data, days[0], &mut random);
        assert!(ties(&ours).iter().all(|t| t[0xc] == FIRST_PLAYED));
        assert!(ours.block(CHAMPIONS).unwrap()[16 * PAIRING..] == before[16 * PAIRING..], "only the qualifiers moved");
        play_on(&mut ours, &data, days[1], &mut random);
        for t in ties(&ours) {
            assert_eq!(t[0xc] & !OVERTIME, SECOND_PLAYED);
            assert!(t[0xd] < 2);
        }
        assert_eq!(ours.globals.europe_stage(), 1, "the return day draws the groups");
        assert!(ties(&ours).iter().any(|t| t[8] + t[0xa] != 0 || t[9] + t[0xb] != 0), "goals scored");
    }

    /// The Champions League's qualifiers book each home club's gate, the
    /// visitors nothing; a UEFA cup's game adds the home club's TV deal's
    /// sums, its signing sum cleared.
    #[test]
    #[ignore]
    fn the_european_home_clubs_book_their_gates_and_tv_money() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(0, d) & KIND == EUROPEAN && data.calendar.entry(0, d) & 0xff == 0).unwrap();
        let sides = |r: &Records, s: usize| -> Vec<(u16, u16)> {
            let b = r.block(CHAMPIONS).unwrap();
            (0..16)
                .map(|k| &b[k * PAIRING..])
                .filter(|t| t[0] != 0 && t[4] != 0)
                .map(|t| (u16::from(t[s]), u16::from_le_bytes([t[s + 2], t[s + 3]])))
                .collect()
        };
        let money = |r: &Records, c: (u16, u16)| {
            let t = r.team(c.0, c.1).unwrap();
            [BOOKED_EUROPE, TELEVISION, TV_SIGNING, TV_PER_GAME].map(|at| t.get::<i32>(at))
        };
        assert_eq!(sides(&ours, 0).len(), 16, "the qualifiers drawn");
        // The visitor of a played country, which plans its crowds (the
        // others' plans stand at nought), put at home.
        let planned = |r: &Records, c: (u16, u16)| r.team(c.0, c.1).unwrap().get::<i32>(0x120 + CLUB_TO_TEAM) > 0;
        let k = sides(&ours, 4).into_iter().position(|c| planned(&ours, c) && crate::matches::capacity(&ours, c.0, c.1) > 0).unwrap();
        let b = ours.block_mut(CHAMPIONS).unwrap();
        let (a, z) = b[k * PAIRING..k * PAIRING + 8].split_at_mut(4);
        a.swap_with_slice(z);
        let (homes, aways) = (sides(&ours, 0), sides(&ours, 4));
        let before: Vec<_> = homes.iter().chain(&aways).map(|&c| money(&ours, c)).collect();
        play_on(&mut ours, &data, day, &mut Random::new(5));
        let after: Vec<_> = homes.iter().chain(&aways).map(|&c| money(&ours, c)).collect();
        let gates: i32 = (0..16).map(|k| after[k][0] - before[k][0]).sum();
        assert!(after[k][0] > before[k][0], "the host's gate booked");
        assert!((0..16).all(|k| after[k][0] >= before[k][0]) && gates > 0);
        assert!((0..16).all(|k| after[k][1..] == before[k][1..]), "the CL's qualifiers book no TV money");
        assert_eq!(after[16..], before[16..], "the visitors book nothing");
        // A UEFA cup's qualifier game on one of the ties.
        let tie: [u8; PAIRING] = ours.block(CHAMPIONS).unwrap()[k * PAIRING..(k + 1) * PAIRING].try_into().unwrap();
        let h = homes[k];
        ours.team_mut(h.0, h.1).unwrap().put::<i32>(TV_SIGNING, 300_000);
        ours.team_mut(h.0, h.1).unwrap().put::<i32>(TV_PER_GAME, 50_000);
        let b = money(&ours, h);
        book_money(&mut ours, &data.rules.discipline.mood, false, 0, 0, &tie, 0);
        let a = money(&ours, h);
        assert_eq!(a[1], b[1] + 350_000, "the TV money");
        assert_eq!(a[2], 0, "the signing sum paid once");
        assert_eq!(money(&ours, aways[k]), after[16 + k], "the visitor books nothing");
    }

    /// A UEFA cup game's ranking points: the round's points three times
    /// to the winner, once to both on a draw, six to the final's winner.
    #[test]
    #[ignore]
    fn the_uefa_cups_games_score_their_clubs_ranking_points() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let clubs: Vec<(u8, u16)> = (1..=40u16).filter(|&n| ours.team(u16::from(GERMANY), n).is_some()).take(2).map(|n| (GERMANY, n)).collect();
        let [a, b] = clubs[..] else { panic!("two German clubs") };
        let mut tie = [0u8; PAIRING];
        tie[0] = a.0;
        tie[2..4].copy_from_slice(&(a.1 as i16).to_le_bytes());
        tie[4] = b.0;
        tie[6..8].copy_from_slice(&(b.1 as i16).to_le_bytes());
        let score = |r: &Records, c: (u8, u16)| {
            let t = r.team(u16::from(c.0), c.1).unwrap();
            (t.get::<f32>(RANK_POINTS + 12), t.get::<i16>(RANK_GAMES + 6))
        };
        let (pa, pb) = (score(&ours, a), score(&ours, b));
        // A qualifier's first leg the first side wins: 1.5 to it.
        tie[8] = 2;
        ranking_points(&mut ours, 0, 0, &tie);
        assert_eq!(score(&ours, a), (pa.0 + 1.5, pa.1 + 1));
        assert_eq!(score(&ours, b), pb);
        // A quarter-final's second leg drawn: two to both.
        tie[0xa] = 1;
        tie[0xb] = 1;
        ranking_points(&mut ours, 0x92, SECOND_LEG, &tie);
        assert_eq!(score(&ours, a), (pa.0 + 3.5, pa.1 + 2));
        assert_eq!(score(&ours, b), (pb.0 + 2.0, pb.1 + 1));
        // The final the second side wins: six to it.
        tie[8] = 0;
        tie[9] = 1;
        ranking_points(&mut ours, UEFA_FINAL_TIE, UEFA_FINAL, &tie);
        assert_eq!(score(&ours, b), (pb.0 + 8.0, pb.1 + 2));
        assert_eq!(score(&ours, a), (pa.0 + 3.5, pa.1 + 2));
    }

    /// A Champions League game's money and points: the group game's TV
    /// money to both and the winner's bonus, a second leg's draw with its
    /// points twice to the visitor and the tie's point to its winner, the
    /// final's sums to its winner and loser.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_champions_leagues_games_pay_their_tv_money_and_bonuses() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mood = MoodTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        assert_eq!([0, 2, 3, 4].map(|k| cl_end(&ours, k)), [16, 160, 164, 166]);
        let bonus = ours.globals.get::<i32>(POINTS_BONUS);
        assert_eq!(bonus, 300_000, "a new game's bonus");
        let clubs: Vec<(u8, u16)> = (1..=40u16).filter(|&n| ours.team(u16::from(GERMANY), n).is_some()).take(2).map(|n| (GERMANY, n)).collect();
        let [a, b] = clubs[..] else { panic!("two German clubs") };
        let (sa, sb) = ((a.0, Some(a.1)), (b.0, Some(b.1)));
        let mut tie = [0u8; PAIRING];
        let state = |r: &Records, c: (u8, u16)| {
            let t = r.team(u16::from(c.0), c.1).unwrap();
            (t.get::<i32>(TELEVISION), t.get::<i32>(CL_PRIZES), t.get::<f32>(RANK_POINTS + 8), t.get::<i16>(RANK_GAMES + 4))
        };
        let (a0, b0) = (state(&ours, a), state(&ours, b));
        // A qualifier books nothing; a group game a wins at home 2:1.
        tie[8] = 2;
        tie[9] = 1;
        cl_money(&mut ours, &mood, 15, 0x5000_0400, &tie, sa, sb);
        assert_eq!((state(&ours, a), state(&ours, b)), (a0, b0));
        cl_money(&mut ours, &mood, 16, CL_GROUPS, &tie, sa, sb);
        assert_eq!(state(&ours, a), (a0.0 + 600_000, a0.1 + 2 * bonus, a0.2 + 3.0, a0.3 + 1));
        assert_eq!(state(&ours, b), (b0.0 + 600_000, b0.1, b0.2, b0.3));
        // A quarter-final's second leg at b's, drawn 1:1 after a's 2:1:
        // the draw's points both to the visitor a, the tie's point too.
        let (a1, b1) = (state(&ours, a), state(&ours, b));
        tie[0xa] = 1;
        tie[0xb] = 1;
        cl_money(&mut ours, &mood, 160, 0xd000_0400 | SECOND_LEG, &tie, sb, sa);
        assert_eq!(state(&ours, b), (b1.0 + 4_800_000, b1.1 + bonus, b1.2, b1.3));
        assert_eq!(state(&ours, a), (a1.0, a1.1 + bonus, a1.2 + 4.0 + 1.0, a1.3 + 2));
        // The final at a's the visitor b wins 0:1.
        let (a2, b2) = (state(&ours, a), state(&ours, b));
        tie[8] = 0;
        cl_money(&mut ours, &mood, 166, CL_FINAL, &tie, sa, sb);
        assert_eq!(state(&ours, b), (b2.0 + 12_000_000, b2.1, b2.2 + 6.0, b2.3 + 1));
        assert_eq!(state(&ours, a), (a2.0 + 7_000_000, a2.1, a2.2, a2.3));
    }

    /// The finals' and ties' honours: the UEFA cup's final won by the
    /// human's club at home — its title, history, marks, sponsor's extra,
    /// bonuses and moods, the loser's —, a Champions League group game's
    /// draw and win raising the human's standing with the board, and a
    /// semi-final gone through on the first leg's goals.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_european_finals_and_ties_bring_their_honours() {
        use a3_files::an3::Save;
        use crate::statistics::{LISTS, TITLES, TITLES_SLOT};
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mood = MoodTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let m = ours.human_slot(0).unwrap();
        let a = (ours.managers[m].country() as u8, ours.managers[m].team());
        assert!(ours.globals.played(i16::from(a.0)), "the human's country played");
        let b = (a.0, (0..40u16).find(|&n| n != a.1 && ours.team(u16::from(a.0), n).is_some_and(|t| t.humans() == [0, 0])).unwrap());
        let (sa, sb) = ((a.0, Some(a.1)), (b.0, Some(b.1)));
        let team = |r: &Records, c: (u8, u16)| r.team(u16::from(c.0), c.1).unwrap().clone();
        let titles = |r: &Records, c: (u8, u16)| {
            let at = TITLES[2] + usize::from(r.countries.slot(usize::from(c.0))) * TITLES_SLOT + 2 * usize::from(c.1);
            i16::from_le_bytes(r.block(LISTS).unwrap()[at..at + 2].try_into().unwrap())
        };
        let history = |r: &Records, c: (u8, u16)| {
            let at = r.team_index(u16::from(c.0), c.1).unwrap() * 0x80 + crate::honours::HISTORY_UEFA_CUP;
            r.block("0xa6d348").unwrap()[at..at + 0xc].to_vec()
        };
        let shifted = |before: &crate::records::Team, after: &crate::records::Team, [w, m, r]: [i32; 3]| {
            assert_eq!(i32::from(after.will_to_win()), (i32::from(before.will_to_win()) + w).clamp(-200, 200));
            assert_eq!(i32::from(after.mood()), (i32::from(before.mood()) + m).clamp(0, 200));
            assert_eq!(i32::from(after.respect()), (i32::from(before.respect()) + r).clamp(0, 200));
        };
        let marks = |r: &Records| r.managers[m].season_marks();
        let swings = |r: &Records| r.managers[m].confidence_swings()[0];
        ours.team_mut(u16::from(a.0), a.1).unwrap().put::<i32>(CUP_BONUS, 1_000);
        let paid = |r: &Records| team(r, a).get::<i32>(BONUSES_PAID);
        let squad = i32::from(team(&ours, a).player_count());
        // The UEFA cup's final a wins 2:1 at home.
        let mut tie = [0u8; PAIRING];
        tie[0] = a.0;
        tie[2..4].copy_from_slice(&(a.1 as i16).to_le_bytes());
        tie[4] = b.0;
        tie[6..8].copy_from_slice(&(b.1 as i16).to_le_bytes());
        tie[8] = 2;
        tie[9] = 1;
        let (ta, tb, ka, kb, ma, pa, ha) = (team(&ours, a), team(&ours, b), titles(&ours, a), titles(&ours, b), marks(&ours), paid(&ours), history(&ours, a));
        let sponsor = ta.get::<i32>(0x2f4 + CLUB_TO_TEAM);
        let extra = if ta.get::<u8>(0x509 + CLUB_TO_TEAM) != 0 && ta.get::<u8>(0x874) & 8 == 0 { ta.get::<i32>(0x524 + CLUB_TO_TEAM) } else { 0 };
        uefa_honours(&mut ours, &mood, UEFA_FINAL_TIE, UEFA_FINAL, &tie);
        assert_eq!(titles(&ours, a), ka + 1, "a European cup more");
        assert_eq!(titles(&ours, b), kb, "none to the loser");
        assert_eq!(marks(&ours), ma + 200);
        assert_eq!(team(&ours, a).get::<i32>(0x2f4 + CLUB_TO_TEAM), sponsor + extra, "the sponsor's extra");
        let premium = if ta.humans()[1] != 0 { ours.managers[m].title_premium() } else { 0 };
        assert_eq!(paid(&ours), pa + squad * 1_000 + premium, "the squad's bonuses and the title premium");
        shifted(&ta, &team(&ours, a), FINAL_WON);
        shifted(&tb, &team(&ours, b), LOST);
        let h = history(&ours, a);
        let count = i16::from_le_bytes([ha[0], ha[1]]);
        assert_eq!(i16::from_le_bytes([h[0], h[1]]), count + 1);
        let at = 2 + 2 * usize::try_from(count.min(4)).unwrap();
        assert_eq!(i16::from_le_bytes([h[at], h[at + 1]]), ours.globals.date()[2] as i16, "the year kept");
        // A Champions League group game drawn and one won: the human's
        // standing with the board one and two up, the win's bonuses.
        let (s0, p0) = (swings(&ours), paid(&ours));
        tie[8] = 1;
        tie[9] = 1;
        cl_game(&mut ours, &mood, CL_GROUPS, false, &tie, sa, sb, CL_GROUP_POINTS);
        assert_eq!(swings(&ours), s0 + 1);
        tie[8] = 2;
        tie[9] = 0;
        cl_game(&mut ours, &mood, CL_GROUPS, false, &tie, sa, sb, CL_GROUP_POINTS);
        assert_eq!(swings(&ours), s0 + 3);
        assert_eq!(paid(&ours), p0 + squad * 1_000);
        // A knock-out first leg books no honours.
        let p1 = paid(&ours);
        cl_game(&mut ours, &mood, 0x5000_0400, true, &tie, sa, sb, CL_TIE_POINTS);
        assert_eq!((swings(&ours), paid(&ours)), (s0 + 3, p1));
        // Its second leg at b's, b winning 1:0 after a's 2:0: a through.
        tie[0xa] = 0;
        tie[0xb] = 1;
        let (ta, tb, ma) = (team(&ours, a), team(&ours, b), marks(&ours));
        cl_game(&mut ours, &mood, 0x5000_0400 | SECOND_LEG, true, &tie, sb, sa, CL_TIE_POINTS);
        assert_eq!(marks(&ours), ma + SEMI_MARKS, "the semi-final's marks");
        assert_eq!(swings(&ours), s0 + 3, "the game lost");
        assert_eq!(paid(&ours), p1 + squad * 1_000, "the tie's bonuses");
        shifted(&ta, &team(&ours, a), TIE_WON);
        shifted(&tb, &team(&ours, b), LOST);
    }

    /// What every European game keeps: the human's club beaten 2:0 at a
    /// computer club of its country — the runs, the winner's trainers'
    /// points, the history's record, the bans run down, the trip by the
    /// distance, the special bonus paid with a win and then spent —, a
    /// draw abroad, and the Champions League's qualifiers played on
    /// `NewSeason000.an3`, every visitor from abroad paying its trip.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_european_games_keep_their_clubs_runs_records_bans_and_travel() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let m = ours.human_slot(0).unwrap();
        let a = (ours.managers[m].country() as u8, ours.managers[m].team());
        let b = (a.0, (0..40u16).find(|&n| n != a.1 && ours.team(u16::from(a.0), n).is_some_and(|t| t.humans() == [0, 0] && t.staff()[..2].iter().any(|&s| s != 0))).unwrap());
        let (sa, sb) = ((a.0, Some(a.1)), (b.0, Some(b.1)));
        let team = |r: &Records, c: (u8, u16)| r.team(u16::from(c.0), c.1).unwrap().clone();
        let runs = |r: &Records, c: (u8, u16)| [NO_GOAL_RUN, CLEAN_RUN, WON_RUN, LOST_RUN].map(|at| team(r, c).get::<i16>(at));
        let history = |r: &Records, c: (u8, u16)| {
            let at = r.team_index(u16::from(c.0), c.1).unwrap() * 0x80 + crate::honours::HISTORY_EUROPEAN_GAMES;
            let h = &r.block("0xa6d348").unwrap()[at..at + 6];
            [0, 2, 4].map(|k| i16::from_le_bytes([h[k], h[k + 1]]))
        };
        let travelled = |r: &Records, c: (u8, u16)| team(r, c).get::<i32>(TRAVEL);
        let x = usize::from(team(&ours, a).human()) - 1;
        let points = |r: &Records| (r.managers[m].get::<i16>(MONTH_POINTS_HUMAN), team(r, b).staff().map(|id| r.persons.get(usize::from(id)).map_or(0, |p| p.get::<i16>(MONTH_POINTS_PERSON))));
        // A's special bonus, paid with a win.
        ours.extras[x].set_special_bonus(5_000);
        let (paid, squad) = (team(&ours, a).get::<i32>(BONUSES_PAID), i32::from(team(&ours, a).player_count()));
        let cup = team(&ours, a).get::<i32>(CUP_BONUS);
        bonuses(&mut ours, sa);
        assert_eq!(team(&ours, a).get::<i32>(BONUSES_PAID), paid + squad * (5_000 + cup));
        // Two of a's men banned: one for two games, one for its last and
        // a week in the league.
        let men = team(&ours, a).players();
        let (one, two) = (men[0], men[1]);
        // neither played the game
        ours.player_mut(one).unwrap().set_match_bits(0x80);
        ours.player_mut(two).unwrap().set_match_bits(0);
        ours.player_mut(one).unwrap().set_europe_ban(2);
        ours.player_mut(one).unwrap().put::<u8>(EUROPE_BAN_KIND, 0x80);
        ours.player_mut(two).unwrap().set_europe_ban(1);
        ours.player_mut(two).unwrap().put::<u8>(EUROPE_BAN_KIND, 0x40);
        ours.player_mut(two).unwrap().set_banned_weeks(1);
        // B wins 2:0 at home.
        let (ra, rb, ha, hb, ta, tb, p) = (runs(&ours, a), runs(&ours, b), history(&ours, a), history(&ours, b), travelled(&ours, a), travelled(&ours, b), points(&ours));
        before_money(&mut ours, [sb, sa], [2, 0]);
        after_honours(&mut ours, (b.0, b.1 as i16), [sb, sa], [2, 0], &[]);
        assert_eq!(runs(&ours, b), [0, rb[1] + 1, rb[2] + 1, 0]);
        assert_eq!(runs(&ours, a), [ra[0] + 1, 0, 0, ra[3] + 1]);
        let q = points(&ours);
        assert_eq!(q.0, p.0, "the loser's trainer none");
        for k in 0..2 {
            let id = team(&ours, b).staff()[k];
            assert_eq!(q.1[k], p.1[k] + if id != 0 { GAME_WON_POINTS } else { 0 }, "the winner's trainers two");
        }
        assert_eq!(history(&ours, b), [hb[0] + 1, hb[1], hb[2]]);
        assert_eq!(history(&ours, a), [ha[0], ha[1], ha[2] + 1]);
        let r = |id: u16| ours.player(id).unwrap().clone();
        assert_eq!((r(one).europe_ban(), r(one).get::<u8>(EUROPE_BAN_KIND)), (1, 0x80));
        assert_eq!((r(two).europe_ban(), r(two).get::<u8>(EUROPE_BAN_KIND), r(two).banned_weeks()), (0, 0, 0));
        let [xa, ya] = team(&ours, a).map_at().map(i32::from);
        let [xb, yb] = team(&ours, b).map_at().map(i32::from);
        let d = f64::from((xa - xb).pow(2) + (ya - yb).pow(2)).sqrt() as i32;
        assert_eq!(travelled(&ours, a), ta + d * TRIP_PER_UNIT, "the trip by the distance");
        assert_eq!(travelled(&ours, b), tb, "at home none");
        assert_eq!(ours.extras[x].special_bonus(), 0, "the bonus spent");
        // A draw at a club abroad: the runs of wins and defeats end, no
        // points, a's trip abroad by its squad.
        let c = (1..=0x40u8).filter(|&k| k != a.0).find_map(|k| ours.team(u16::from(k), 0).map(|_| (k, 0u16))).unwrap();
        let (ta, p) = (travelled(&ours, a), points(&ours));
        before_money(&mut ours, [(c.0, Some(c.1)), sa], [1, 1]);
        after_honours(&mut ours, (c.0, c.1 as i16), [(c.0, Some(c.1)), sa], [1, 1], &[]);
        assert_eq!(runs(&ours, a), [0, 0, 0, 0]);
        assert_eq!(points(&ours), p);
        assert_eq!(travelled(&ours, a), ta + TRIP_ABROAD * (squad + TRIP_ESCORT));
        assert_eq!(history(&ours, a), [ha[0], ha[1] + 1, ha[2] + 1]);
        // The qualifiers' first day: every visitor from abroad pays its
        // trip, no host one.
        let mut ours = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(0, d) & KIND == EUROPEAN && data.calendar.entry(0, d) & 0xff == 0).unwrap();
        let ties: Vec<[u8; PAIRING]> = (0..16).map(|k| ours.block(CHAMPIONS).unwrap()[k * PAIRING..(k + 1) * PAIRING].try_into().unwrap()).collect();
        let at = |t: &[u8; PAIRING], s: usize| (t[s], u16::from_le_bytes([t[s + 2], t[s + 3]]));
        let before: Vec<[i32; 2]> = ties.iter().map(|t| [0, 4].map(|s| travelled(&ours, at(t, s)))).collect();
        play_on(&mut ours, &data, day, &mut Random::new(5));
        let mut abroad = 0;
        for (t, was) in ties.iter().zip(&before) {
            let (home, away) = (at(t, 0), at(t, 4));
            assert_eq!(travelled(&ours, home), was[0], "the host travels nowhere");
            if home.0 != away.0 {
                let squad = i32::from(team(&ours, away).player_count());
                assert_eq!(travelled(&ours, away), was[1] + TRIP_ABROAD * (squad + TRIP_ESCORT));
                abroad += 1;
            }
        }
        assert!(abroad > 0, "a visitor from abroad");
    }

    /// The men who played a European game take it as `FUN_00745049` books
    /// it: an appearance this season and in the career; a yellow counted,
    /// the third banning a game (kind 0x20); a second yellow counting its
    /// yellow and banning a game (kind 0x40); a straight red keeping the
    /// ban's games — those its kind gave, where the game told one — and
    /// its length not known (0x80). After it each man's
    /// mark for the club's next match is the ban that match's kind reads
    /// (`FUN_0062f66d`): a league match the league ban a red left while
    /// its day stands, the European cup the European ban.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_men_who_played_a_european_game_book_it_and_their_next_marks() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let club = (63u8, 14u16);
        let men = ours.team(u16::from(club.0), club.1).unwrap().players();
        let set = |r: &mut Records, id: u16, bits: u8, yellows: u8, ban: u8, kind: u8| {
            let p = r.player_mut(id).unwrap();
            p.set_match_bits(bits);
            p.set_europe_cards([yellows, 0, 0]);
            p.set_europe_ban(ban);
            p.put::<u8>(EUROPE_BAN_KIND, kind);
            p.set_banned_weeks(0);
        };
        set(&mut ours, men[0], PLAYED | CAUTIONED | 0x80, 2, 0, 0);
        set(&mut ours, men[1], PLAYED | SECOND_YELLOW, 0, 0, 0);
        set(&mut ours, men[2], PLAYED | STRAIGHT_RED, 0, 0, 0);
        set(&mut ours, men[3], 0x80, 0, 2, RED_BAN);
        set(&mut ours, men[4], PLAYED | CAUTIONED, 0, 0, 0);
        let apps = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (p.get::<u8>(EUROPE_APPEARANCES), p.career_europe_appearances())
        };
        let was: Vec<(u8, u8)> = men[..5].iter().map(|&id| apps(&ours, id)).collect();
        // Men[6] sent off straight for kind 0x1e: half its league games
        // and one (`FUN_00674a06`), its kind kept beside the 0x80 — as
        // the original's day-67 dump holds 28/22's 6756 (1, 0x9e).
        set(&mut ours, men[6], PLAYED | STRAIGHT_RED, 0, 0, 0);
        bans_served(&mut ours, (club.0, Some(club.1)), &[(men[6], 0x1e)]);
        assert_eq!(
            (ours.player(men[6]).unwrap().europe_ban(), ours.player(men[6]).unwrap().get::<u8>(EUROPE_BAN_KIND)),
            (1, 0x9e),
            "a red's games by its kind"
        );
        let r = |id: u16| {
            let p = ours.player(id).unwrap();
            (p.europe_cards()[0], p.europe_ban(), p.get::<u8>(EUROPE_BAN_KIND))
        };
        assert_eq!(r(men[0]), (3, 1, YELLOWS_BAN), "the third yellow bans a game");
        assert_eq!(r(men[1]), (1, 1, SECOND_YELLOW_BAN), "a second yellow bans a game");
        assert_eq!(r(men[2]), (0, 0, RED_BAN), "a red waits for its length");
        assert_eq!(r(men[3]), (0, 1, RED_BAN), "a game of the ban served");
        assert_eq!(r(men[4]), (1, 0, 0), "a first yellow counts");
        for (k, &id) in men[..5].iter().enumerate() {
            let (season, career) = was[k];
            let played = k != 3;
            assert_eq!(apps(&ours, id), (season + u8::from(played), career + u8::from(played)));
        }
        // The marks: a red's league ban while its day stands, gone once it
        // is past; the European cup's own ban.
        let today = ours.globals.day() as i16;
        let p = ours.player_mut(men[5]).unwrap();
        p.set_banned_weeks(0);
        p.set_league_ban([2, 0x8d]);
        p.set_sent_off_on(today + 10);
        p.set_europe_ban(1);
        let p = ours.player(men[5]).unwrap();
        assert_eq!(crate::cards::next_match_mark(&ours, 2, p), 2, "the league match: the red's games");
        assert_eq!(crate::cards::next_match_mark(&ours, 5, p), 1, "the European cup: its ban");
        assert_eq!(crate::cards::next_match_mark(&ours, 3, p), 2, "the cup: the red's games too");
        ours.player_mut(men[5]).unwrap().set_sent_off_on(today - 1);
        let p = ours.player(men[5]).unwrap();
        assert_eq!(crate::cards::next_match_mark(&ours, 2, p), 0, "the red's day past");
        ours.player_mut(men[5]).unwrap().set_banned_weeks(3);
        let p = ours.player(men[5]).unwrap();
        assert_eq!(crate::cards::next_match_mark(&ours, 5, p), 3, "a ban of weeks stands for any match");
    }

    /// The European supercup's day plays the entrants' tie, its first
    /// side at home: the pairing takes the game's goals and its winner,
    /// both clubs the supercup's TV money and half the gate each, the
    /// winner the prize.
    #[test]
    #[ignore]
    fn the_european_supercup_plays_its_tie_and_books_its_money() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(0, d) & KIND == SUPERCUP).unwrap();
        let tie = |r: &Records| -> [u8; PAIRING] { r.block(ENTRANTS).unwrap()[SUPERCUP_TIE..SUPERCUP_TIE + PAIRING].try_into().unwrap() };
        let before = tie(&ours);
        assert!(before[0] != 0 && before[4] != 0 && before[0xc] == 0, "A holds the supercup's sides, unplayed");
        let (sides, _) = game(&before, SUPERCUP_GAME);
        let money = |r: &Records| sides.map(|s| {
            let t = r.team(u16::from(s.0), s.1.unwrap()).unwrap();
            [TELEVISION, CL_PRIZES, BOOKED_EUROPE].map(|at| t.get::<i32>(at))
        });
        let was = money(&ours);
        play_on(&mut ours, &data, day, &mut Random::new(7));
        let after = tie(&ours);
        assert_eq!(after[..8], before[..8]);
        assert_eq!(after[0xc] & FIRST_PLAYED, FIRST_PLAYED, "the game written as a deciding one");
        let winner = usize::from(after[0xd]);
        assert!(winner < 2 && (winner == 1) == (after[8] < after[9]) || after[0xc] & OVERTIME != 0);
        let now = money(&ours);
        for k in 0..2 {
            assert_eq!(now[k][0] - was[k][0], CENTRAL_TV_MONEY, "the TV money");
            assert_eq!(now[k][1] - was[k][1], if k == winner { SUPERCUP_PRIZE } else { 0 }, "the prize");
        }
        let half = now[0][2] - was[0][2];
        assert!(half > 0 && now[1][2] - was[1][2] == half, "half the gate each");
    }

    /// The world cup's day plays the entrants' tie, the champion's cup's
    /// winner at home against South America's champion, a club abroad
    /// that keeps no team: the pairing takes the game, the first side its
    /// runs, the TV money, its trip and, should it win, the prize. The
    /// tie of `SeasonEnd364` (Juventus against FC Santos) is set back
    /// unplayed first.
    #[test]
    #[ignore]
    fn the_world_cup_plays_its_tie_against_the_club_abroad() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut ours = Records::from_save(Save::read(&keeps.join("SeasonEnd364.an3")).unwrap()).unwrap();
        let day = (0..364).find(|&d| data.calendar.entry(0, d) & KIND == WORLD_CUP).unwrap();
        let tie = |r: &Records| -> [u8; PAIRING] { r.block(ENTRANTS).unwrap()[WORLD_CUP_TIE..WORLD_CUP_TIE + PAIRING].try_into().unwrap() };
        ours.block_mut(ENTRANTS).unwrap()[WORLD_CUP_TIE + 8..WORLD_CUP_TIE + PAIRING].fill(0);
        let before = tie(&ours);
        let ([home, abroad], _) = game(&before, WORLD_CUP_GAME);
        assert!(home.0 != 0 && abroad.0 != 0, "the world cup's sides");
        assert!(ours.team(u16::from(abroad.0), abroad.1.unwrap()).is_none(), "a club abroad keeps no team");
        let money = |r: &Records| {
            let t = r.team(u16::from(home.0), home.1.unwrap()).unwrap();
            [TELEVISION, CL_PRIZES, TRAVEL].map(|at| t.get::<i32>(at))
        };
        let was = money(&ours);
        let runs = runs(&ours, data.calendar.entry(0, day));
        assert_eq!((runs.len(), runs[0].code, runs[0].base), (1, WORLD_CUP_GAME, WORLD_CUP_TIE), "the one game listed");
        play_on(&mut ours, &data, day, &mut Random::new(7));
        let after = tie(&ours);
        assert_eq!(after[..8], before[..8]);
        assert_eq!(after[0xc] & FIRST_PLAYED, FIRST_PLAYED, "the game written as a deciding one");
        let winner = after[0xd];
        let now = money(&ours);
        assert_eq!(now[0] - was[0], WORLD_CUP_TV, "the TV money");
        assert_eq!(now[1] - was[1], if winner == 0 { SUPERCUP_PRIZE } else { 0 }, "the prize");
        assert_eq!(now[2] - was[2], WORLD_CUP_TRIP, "the trip");
    }
}
