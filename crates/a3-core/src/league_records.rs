//! What a league match leaves in its league object besides the table,
//! as the matchday's end keeps it (`FUN_007108d3`'s league branch, on the
//! copy `FUN_00692045` makes and `FUN_0069238b` writes back): the
//! matchday's fullest and emptiest ground with their clubs, the season's
//! best matchday crowd, the cards of the matchday and of the season and
//! the season's goals; each result's count in the league's results object
//! (`FUN_006911bb`); and the Toto's first scorer, cleared as the day's list
//! takes the league (`FUN_0062a325` → `FUN_00691983`).

use crate::records::Records;

/// The leagues' objects (`0x1a09d48[li]`, 0x1a88 bytes); the save holds
/// each from +0x20, so every offset below is the object's less that.
const LEAGUE_AT: u32 = 0x1a09d48;
const BASE: usize = 0x20;
/// The matchday's fullest ground: its crowd, whether a full house stood
/// at it or at any fuller one the matchday saw before, the home club's
/// country byte and number (the copy's +0x1124..+0x112c).
const FULLEST: usize = 0x1a28 - BASE;
const FULLEST_SOLD_OUT: usize = 0x1a2c - BASE;
const FULLEST_COUNTRY: usize = 0x1a2e - BASE;
const FULLEST_TEAM: usize = 0x1a30 - BASE;
/// The matchday's emptiest ground the same way (the copy's +0x1130..).
const EMPTIEST: usize = 0x1a34 - BASE;
const EMPTIEST_SOLD_OUT: usize = 0x1a38 - BASE;
const EMPTIEST_COUNTRY: usize = 0x1a3a - BASE;
const EMPTIEST_TEAM: usize = 0x1a3c - BASE;
/// What the emptiest ground starts the matchday at.
const EMPTIEST_START: i32 = 999_999;
/// The season's best matchday by its crowd in all (the copy's +0x113c).
const BEST_MATCHDAY: usize = 0x1a40 - BASE;
/// The matchday's cards, yellow, second yellow and red (the copy's
/// +0x1140..), the season's goals (+0x1146) and the season's cards
/// (+0x1148..).
const MATCHDAY_CARDS: usize = 0x1a44 - BASE;
const SEASON_GOALS: usize = 0x1a4a - BASE;
const SEASON_CARDS: usize = 0x1a4c - BASE;
/// The Toto's first scorer of the matchday (`FUN_006919b5`).
const FIRST_SCORER: usize = 0x1a54 - BASE;

/// The leagues' results objects (`0x1a06008[li]`, 0x620 bytes, the save
/// holding each from +0x20): how often each result up to 15 goals a side
/// came out, all time as dwords by home and away goals, and this season
/// as words behind them.
const RESULTS_AT: u32 = 0x1a06008;
const ALL_TIME_ROW: usize = 0x40;
const SEASON: usize = 0x400;
const SEASON_ROW: usize = 0x20;
const MOST_GOALS: u8 = 0x10;

/// A side's cards of the match as `FUN_00745e29` counts its men who
/// played: yellow, second yellow, red.
pub(crate) type Cards = [i16; 3];

fn index(records: &Records, nation: u16, level: u8) -> usize {
    usize::try_from(i32::from(records.countries.first_league(usize::from(nation))) + i32::from(level)).unwrap_or(usize::MAX)
}

fn league<'a>(records: &'a mut Records, (nation, level): (u16, u8)) -> Option<&'a mut [u8]> {
    let name = format!("{LEAGUE_AT:#x}[{}]", index(records, nation, level));
    records.block_mut(&name)
}

fn put<const N: usize>(block: &mut [u8], at: usize, bytes: [u8; N]) {
    if let Some(s) = block.get_mut(at..at + N) {
        s.copy_from_slice(&bytes);
    }
}

fn i16_at(block: &[u8], at: usize) -> i16 {
    block.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
}

fn i32_at(block: &[u8], at: usize) -> i32 {
    block.get(at..at + 4).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn add_i16(block: &mut [u8], at: usize, n: i16) {
    let v = i16_at(block, at).wrapping_add(n);
    put(block, at, v.to_le_bytes());
}

/// The league's first match of the day opens its matchday's records
/// (`FUN_00635aaf`): no fullest ground yet, the emptiest at 999 999, both
/// without a full house, and no cards. Only the clubs' country bytes go;
/// their numbers stay until a ground takes the place.
pub(crate) fn open_matchday(records: &mut Records, league_of: (u16, u8)) {
    let Some(b) = league(records, league_of) else { return };
    put(b, FULLEST, 0i32.to_le_bytes());
    put(b, FULLEST_COUNTRY, [0]);
    put(b, FULLEST_SOLD_OUT, 0i16.to_le_bytes());
    put(b, EMPTIEST, EMPTIEST_START.to_le_bytes());
    put(b, EMPTIEST_COUNTRY, [0]);
    put(b, EMPTIEST_SOLD_OUT, 0i16.to_le_bytes());
    put(b, MATCHDAY_CARDS, [0; 6]);
}

/// A match's crowd against the matchday's fullest and emptiest grounds
/// (`FUN_007108d3` at 0x710c0b): a crowd above the fullest, or below the
/// emptiest, takes the place with its home club, the first of equal
/// crowds keeping it, and marks a full house where it filled the ground
/// (`FUN_00638335`'s +0x3c). A place taken by a crowd short of its ground
/// keeps the mark an earlier one left.
pub(crate) fn book_gate(records: &mut Records, league_of: (u16, u8), team: u16, crowd: i32, capacity: i32) {
    let Some(b) = league(records, league_of) else { return };
    let nation = u8::try_from(league_of.0).unwrap_or(0);
    for (at, sold_out, country, number, taken) in [
        (FULLEST, FULLEST_SOLD_OUT, FULLEST_COUNTRY, FULLEST_TEAM, crowd > i32_at(b, FULLEST)),
        (EMPTIEST, EMPTIEST_SOLD_OUT, EMPTIEST_COUNTRY, EMPTIEST_TEAM, crowd < i32_at(b, EMPTIEST)),
    ] {
        if !taken {
            continue;
        }
        put(b, at, crowd.to_le_bytes());
        put(b, country, [nation]);
        put(b, number, team.to_le_bytes());
        if crowd >= capacity {
            put(b, sold_out, 1i16.to_le_bytes());
        }
    }
}

/// The matchday's crowd in all against the season's best matchday
/// (`FUN_007108d3` at 0x710f2b, match by match as the matchday's crowd
/// grows, which comes to its total).
pub(crate) fn book_matchday_crowd(records: &mut Records, league_of: (u16, u8), crowd: i32) {
    let Some(b) = league(records, league_of) else { return };
    if i32_at(b, BEST_MATCHDAY) < crowd {
        put(b, BEST_MATCHDAY, crowd.to_le_bytes());
    }
}

/// A match's goals into the season's (`FUN_007108d3` at 0x710bcd).
pub(crate) fn book_goals(records: &mut Records, league_of: (u16, u8), goals: [u8; 2]) {
    let Some(b) = league(records, league_of) else { return };
    add_i16(b, SEASON_GOALS, i16::from(goals[0]) + i16::from(goals[1]));
}

/// A side's cards into the matchday's and the season's (`FUN_007108d3`
/// after each `FUN_00745e29`, home first).
pub(crate) fn book_cards(records: &mut Records, league_of: (u16, u8), cards: Cards) {
    let Some(b) = league(records, league_of) else { return };
    for (k, &n) in cards.iter().enumerate() {
        add_i16(b, MATCHDAY_CARDS + 2 * k, n);
        add_i16(b, SEASON_CARDS + 2 * k, n);
    }
}

/// The match's result counted in its league's results object, all time
/// and this season (`FUN_006911bb`, by the home club's league), where
/// neither side scored more than 15.
pub(crate) fn count_result(records: &mut Records, (nation, level): (u16, u8), goals: [u8; 2]) {
    let [home, away] = goals;
    if home >= MOST_GOALS || away >= MOST_GOALS {
        return;
    }
    let name = format!("{RESULTS_AT:#x}[{}]", index(records, nation, level));
    let Some(b) = records.block_mut(&name) else { return };
    let (home, away) = (usize::from(home), usize::from(away));
    let at = home * ALL_TIME_ROW + away * 4;
    let all = i32_at(b, at).wrapping_add(1);
    put(b, at, all.to_le_bytes());
    add_i16(b, SEASON + home * SEASON_ROW + away * 2, 1);
}

/// The league's first goal of the walk names the matchday's first scorer
/// where its list cleared him (`FUN_00740aad` → `FUN_007408d1` as the
/// goal falls, for a league below the sixth): the walk plays its row
/// minute by minute, each minute its matches in the row's order, so the
/// earliest logged goal wins and, in one minute, the match first in the
/// row. `row` holds the league's matches as the row walked them. The log
/// holds a half's added time at its last minute, so two first goals in
/// one half's added time go by the row's order alone.
pub(crate) fn walk_first_scorer(records: &mut Records, (nation, level): (u16, u8), row: &[crate::sim::Match]) {
    if level >= 6 {
        return;
    }
    let first = row
        .iter()
        .enumerate()
        .filter_map(|(k, m)| {
            let &(minute, side) = m.goal_log.first().filter(|g| g.1 != 0)?;
            let id = m.sides.get(usize::from(side) - 1)?.goal_book[0].0;
            Some(((minute, k), id))
        })
        .min_by_key(|&(at, _)| at)
        .map(|(_, id)| id);
    let Some(id) = first.filter(|&id| id != 0) else { return };
    let Some(b) = league(records, (nation, level)) else { return };
    if i16_at(b, FIRST_SCORER) == 0 {
        put(b, FIRST_SCORER, id.to_le_bytes());
    }
}

/// The day's list taking a league that plays on its day clears the
/// matchday's first scorer for its goals to set (`FUN_00691983`), the
/// week's start listing the day six on as the day itself does.
pub(crate) fn clear_first_scorer(records: &mut Records, league_of: (u16, u8)) {
    let Some(b) = league(records, league_of) else { return };
    put(b, FIRST_SCORER, 0u16.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matchday's grounds go by the first of equal crowds, and a full
    /// house once marked stays with the places taken after it; the next
    /// matchday opens them again, the clubs' numbers left standing.
    #[test]
    fn the_matchday_keeps_its_fullest_and_emptiest_grounds() {
        let mut records = Records::blank();
        let at = (0, 0);
        let read = |r: &Records| {
            let b = r.block(&format!("{LEAGUE_AT:#x}[0]")).unwrap();
            let u16_at = |k: usize| u16::from_le_bytes([b[k], b[k + 1]]);
            [
                (i32_at(b, FULLEST), i16_at(b, FULLEST_SOLD_OUT), u16_at(FULLEST_TEAM)),
                (i32_at(b, EMPTIEST), i16_at(b, EMPTIEST_SOLD_OUT), u16_at(EMPTIEST_TEAM)),
            ]
        };
        open_matchday(&mut records, at);
        assert_eq!(read(&records), [(0, 0, 0), (EMPTIEST_START, 0, 0)]);
        book_gate(&mut records, at, 3, 20_000, 20_000);
        book_gate(&mut records, at, 5, 30_000, 40_000);
        book_gate(&mut records, at, 7, 30_000, 30_000);
        book_gate(&mut records, at, 9, 10_000, 50_000);
        book_gate(&mut records, at, 11, 10_000, 10_000);
        assert_eq!(read(&records), [(30_000, 1, 5), (10_000, 1, 9)]);
        book_matchday_crowd(&mut records, at, 90_000);
        book_matchday_crowd(&mut records, at, 80_000);
        open_matchday(&mut records, at);
        assert_eq!(read(&records), [(0, 0, 5), (EMPTIEST_START, 0, 9)]);
        let b = records.block(&format!("{LEAGUE_AT:#x}[0]")).unwrap();
        assert_eq!(i32_at(b, BEST_MATCHDAY), 90_000);
    }

    /// Each result counts all time and this season, a side with sixteen
    /// goals not at all.
    #[test]
    fn a_result_counts_up_to_fifteen_goals_a_side() {
        let mut records = Records::blank();
        count_result(&mut records, (0, 0), [2, 1]);
        count_result(&mut records, (0, 0), [2, 1]);
        count_result(&mut records, (0, 0), [16, 0]);
        let b = records.block(&format!("{RESULTS_AT:#x}[0]")).unwrap();
        assert_eq!(i32_at(b, 2 * ALL_TIME_ROW + 4), 2);
        assert_eq!(i16_at(b, SEASON + 2 * SEASON_ROW + 2), 2);
        assert_eq!(b.iter().map(|&x| u32::from(x)).sum::<u32>(), 4);
    }
}
