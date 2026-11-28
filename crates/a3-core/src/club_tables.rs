//! The clubs' statistics tables a league day rebuilds for each league
//! played (`FUN_00724739(country, level)`, called by `FUN_0072530e`): the
//! league's lists, by its list index (`FUN_00677b07`), cleared first and
//! then refilled club by club in the league's own order (the copy
//! `FUN_00692045` makes, its +0x26), each club fetched as the game builds
//! it (`FUN_0063dd1c`) and put back unchanged (`FUN_0063a317`). Nothing is
//! drawn.
//!
//! Each list is an object of `base + index × stride` whose data the save
//! keeps from its +0x20 (the block named by the base), and whose list
//! control stands behind the data: its capacity, its rows and their size.
//! A club's row goes in by the control's sorted insert (`FUN_006c5bac`
//! through its vtable +0xc), its order the list's comparator (vtable +4):
//! for every list here the word at +4, strictly greater, its second word
//! deciding only between below and level. A row of the same country and
//! number (vtable +8, `FUN_006c5b66`) gives way.
//!
//! Not here yet: the substitutions and their players (the team's +0x339
//! … +0x33c counted on, `FUN_0069e767` …), the fans, the form, the market
//! values and the attendances.

use crate::league::LeagueTables;
use crate::opponent::League;
use crate::records::{Records, Team};

/// A list: its base and stride, the size of its rows, and how its clear
/// leaves it.
struct List {
    base: u32,
    row: usize,
    clear: Clear,
}

enum Clear {
    /// All its data nought (`FUN_007cff4b`).
    All,
    /// The series' clear (`FUN_00722860`, `FUN_007229f6`): each row's
    /// country and its words +4, +6 and +8 nought, its number and its
    /// opponent kept.
    Series,
    /// The season target's (`FUN_00722fa2`): each row's country nought and
    /// its value −100, its number kept.
    Target,
}

/// The rows each list holds.
const ROWS: usize = 24;
/// The best and the worst series (`DAT_00ae6e70`, `DAT_00ae7bb8`, 0x154 a
/// league): country, number, the points of the run (+4), its games (+6),
/// the draws since the last defeat resp. win (+8), and the number last
/// lost to resp. beaten (+0xa, −1 none).
const BEST_SERIES: List = List { base: 0xae6e50, row: 12, clear: Clear::Series };
const WORST_SERIES: List = List { base: 0xae7b98, row: 12, clear: Clear::Series };
/// The minutes without a goal and without one against (`DAT_00ae8900`,
/// `DAT_00ae90a8`, 0xc4 a league): the team's +0x108 and +0x10a.
const NO_GOAL: List = List { base: 0xae88e0, row: 6, clear: Clear::All };
const NO_GOAL_AGAINST: List = List { base: 0xae9088, row: 6, clear: Clear::All };
/// The penalties awarded and scored (`DAT_00aeab60`, 0xf4 a league; the
/// club's +0xdea and +0xdeb, the team's +0x332 and +0x333).
const PENALTIES: List = List { base: 0xaeab40, row: 8, clear: Clear::All };
/// The places above the season's target (`DAT_00aec230`, 0xc4 a league).
const TARGET: List = List { base: 0xaec210, row: 6, clear: Clear::Target };
const NO_TARGET: i16 = -100;
/// When the goals fell (`DAT_00aed360`, 0x1a0 a league): no list but a row
/// a club in the league's order, its goals for and against in the six
/// quarter hours (the team's +0x88c and +0x892, a byte each).
const SLICES: List = List { base: 0xaed340, row: 16, clear: Clear::All };
/// The clean sheets (`DAT_00af07b8`, 0xf4 a league): the team's +0x338, and
/// its games, the club's +0xd24 and +0xd25 (the team's +0x260, +0x261).
const CLEAN: List = List { base: 0xaf0798, row: 8, clear: Clear::All };

/// The team record's fields the rows read (`FUN_0069ddf8` … `FUN_0069e1c7`).
const SERIES: usize = 0xfe;
const DRAWS_SINCE_LOST: usize = 0x100;
const DRAWS_SINCE_WON: usize = 0x102;
const SERIES_POINTS: usize = 0x104;
const LAST_BEATEN: usize = 0x106;
const LAST_LOST_TO: usize = 0x107;
const MINUTES_NO_GOAL: usize = 0x108;
const MINUTES_NO_GOAL_AGAINST: usize = 0x10a;
const PENALTIES_AWARDED: usize = 0x332;
const CLEAN_SHEETS: usize = 0x338;
const GAMES: usize = 0x260;
const SCORED_SLICES: usize = 0x88c;
const CONCEDED_SLICES: usize = 0x892;
const SLICE_COUNT: usize = 6;

/// A league's tables anew (`FUN_00724739`).
pub fn rebuild(records: &mut Records, league: &LeagueTables, country: u16, level: u8) {
    let Some(index) = crate::statistics::league_of(records, country, level) else { return };
    let numbers: Vec<i16> = match League::of(records, country, level) {
        Some(l) => (0..l.teams()).map(|i| l.team(i)).collect(),
        None => return,
    };
    for list in [&BEST_SERIES, &WORST_SERIES, &NO_GOAL, &NO_GOAL_AGAINST, &PENALTIES, &TARGET, &SLICES, &CLEAN] {
        clear(records, list, index);
    }
    for (i, &number) in numbers.iter().enumerate() {
        let rows = match records.team(country, number as u16) {
            Some(team) => Rows::of(records, league, team, country, number),
            None => Rows::of_none(country, number),
        };
        put(records, &BEST_SERIES, index, &rows.best);
        put(records, &WORST_SERIES, index, &rows.worst);
        put(records, &NO_GOAL, index, &rows.no_goal);
        put(records, &NO_GOAL_AGAINST, index, &rows.no_goal_against);
        put(records, &PENALTIES, index, &rows.penalties);
        put(records, &TARGET, index, &rows.target);
        put(records, &CLEAN, index, &rows.clean);
        // The slices go to the club's own row, unsorted (`FUN_007244e2`).
        if let Some(data) = block(records, &SLICES, index) {
            if let Some(r) = data.get_mut(i * SLICES.row..(i + 1) * SLICES.row) {
                r.copy_from_slice(&rows.slices);
            }
        }
    }
}

/// A club's rows of the lists.
struct Rows {
    best: Vec<u8>,
    worst: Vec<u8>,
    no_goal: Vec<u8>,
    no_goal_against: Vec<u8>,
    penalties: Vec<u8>,
    target: Vec<u8>,
    clean: Vec<u8>,
    slices: Vec<u8>,
}

impl Rows {
    fn of(records: &Records, league: &LeagueTables, team: &Team, country: u16, number: i16) -> Self {
        let word = |at: usize| team.get::<i16>(at);
        let byte = |at: usize| i16::from(team.get::<u8>(at));
        let signed = |at: usize| i16::from(team.get::<i8>(at));
        let series = word(SERIES);
        // The best (`FUN_00722933`): a run of wins counts its points and
        // the draws since; else only the draws since the last defeat.
        let best = if series < 1 {
            [word(DRAWS_SINCE_LOST), 0, word(DRAWS_SINCE_LOST), signed(LAST_LOST_TO)]
        } else {
            let points = word(SERIES_POINTS).wrapping_add(word(DRAWS_SINCE_LOST));
            [points, series, word(DRAWS_SINCE_LOST), signed(LAST_LOST_TO)]
        };
        // The worst (`FUN_00722ac9`): a run of defeats by the same.
        let worst = if series < 0 {
            let points = word(SERIES_POINTS).wrapping_add(word(DRAWS_SINCE_WON));
            [points, series.wrapping_neg(), word(DRAWS_SINCE_WON), signed(LAST_BEATEN)]
        } else {
            [word(DRAWS_SINCE_WON), 0, word(DRAWS_SINCE_WON), signed(LAST_BEATEN)]
        };
        // Above the target the places ahead of it, short of it those
        // lacking, negated (`FUN_00775fa0`).
        let target = crate::league::above_target(records, league, team) as i16;
        let mut slices = row(country, number, &[]);
        slices.resize(SLICES.row, 0);
        for k in 0..SLICE_COUNT {
            slices[4 + k] = team.get::<u8>(SCORED_SLICES + k);
            slices[4 + SLICE_COUNT + k] = team.get::<u8>(CONCEDED_SLICES + k);
        }
        Self {
            best: row(country, number, &best),
            worst: row(country, number, &worst),
            no_goal: row(country, number, &[word(MINUTES_NO_GOAL)]),
            no_goal_against: row(country, number, &[word(MINUTES_NO_GOAL_AGAINST)]),
            penalties: row(country, number, &[byte(PENALTIES_AWARDED), byte(PENALTIES_AWARDED + 1)]),
            target: row(country, number, &[target]),
            clean: row(country, number, &[byte(CLEAN_SHEETS), byte(GAMES) + byte(GAMES + 1)]),
            slices,
        }
    }

    /// A club the game keeps no team record of: its accessors answer
    /// nought, its opponents −1 (`FUN_0069df56`, `FUN_0069df92`).
    fn of_none(country: u16, number: i16) -> Self {
        let mut slices = row(country, number, &[]);
        slices.resize(SLICES.row, 0);
        Self {
            best: row(country, number, &[0, 0, 0, -1]),
            worst: row(country, number, &[0, 0, 0, -1]),
            no_goal: row(country, number, &[0]),
            no_goal_against: row(country, number, &[0]),
            penalties: row(country, number, &[0, 0]),
            target: row(country, number, &[0]),
            clean: row(country, number, &[0, 0]),
            slices,
        }
    }
}

/// A row: the club's country and number as words (its +0x104 and +0x103
/// bytes), then its words.
fn row(country: u16, number: i16, words: &[i16]) -> Vec<u8> {
    let mut r = Vec::with_capacity(4 + 2 * words.len());
    r.extend_from_slice(&(country & 0xff).to_le_bytes());
    r.extend_from_slice(&(number & 0xff).to_le_bytes());
    for w in words {
        r.extend_from_slice(&w.to_le_bytes());
    }
    r
}

fn block<'a>(records: &'a mut Records, list: &List, index: usize) -> Option<&'a mut [u8]> {
    records.block_mut(&format!("{:#x}[{index}]", list.base))?.get_mut(..ROWS * list.row)
}

fn clear(records: &mut Records, list: &List, index: usize) {
    let Some(data) = block(records, list, index) else { return };
    for r in data.chunks_exact_mut(list.row) {
        match list.clear {
            Clear::All => r.fill(0),
            Clear::Series => {
                r[..2].fill(0);
                r[4..10].fill(0);
            }
            Clear::Target => {
                r[..2].fill(0);
                r[4..6].copy_from_slice(&NO_TARGET.to_le_bytes());
            }
        }
    }
}

fn put(records: &mut Records, list: &List, index: usize, new: &[u8]) {
    if let Some(data) = block(records, list, index) {
        crate::day_tables::insert(data, new, by_first);
    }
}

/// The lists' comparator (`FUN_007228cf`, `FUN_00722b91` …): above the
/// other by the greater word at +4; level on the same unless the second
/// word at +6 is less (which only the insert's "not above" sees).
fn by_first(a: &[u8], b: &[u8]) -> i32 {
    let word = |r: &[u8], at: usize| r.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    match word(a, 4).cmp(&word(b, 4)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal if word(a, 6) < word(b, 6) => -1,
        std::cmp::Ordering::Equal => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
    }

    fn kept(name: &str) -> Option<Records> {
        let path = dir().parent().unwrap().join("saves-kept").join(name);
        if !path.exists() {
            eprintln!("no {name} among the kept saves");
            return None;
        }
        Some(Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap())
    }

    /// The leagues a day can play: the main country's and each further
    /// country's first.
    fn leagues(records: &Records) -> Vec<(u16, u8)> {
        let g = &records.globals;
        let main = g.main_country() as u16;
        let mut out: Vec<(u16, u8)> = (0..records.countries.leagues(usize::from(main)).max(0) as u8).map(|l| (main, l)).collect();
        let more = usize::try_from(g.more_count()).unwrap_or(0).min(g.more_countries().len());
        out.extend(g.more_countries()[..more].iter().map(|&c| (c as u16, 0)));
        out
    }

    /// The tables of a save rebuilt from its own clubs come out as the
    /// save keeps them, row for row of every league's lists. These saves
    /// lie after a league day with no other match since (a cup round or
    /// a friendly moves the minutes without a goal, and a save before the
    /// first league day keeps its lists empty); the rows behind the last
    /// club are left over from earlier days, their order history's.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_league_day_rebuilds_the_tables_a_save_keeps() {
        let exe = a3_files::exe::Exe::open(&dir().join("anstoss3.exe")).unwrap();
        let tables = LeagueTables::load(&exe).unwrap();
        let mut leagues_seen = 0;
        for name in ["A.an3", "A2.an3", "Ap.an3", "Forl.an3", "S2.an3", "S2c.an3"] {
            let (Some(before), Some(mut after)) = (kept(name), kept(name)) else { continue };
            for (country, level) in leagues(&before) {
                rebuild(&mut after, &tables, country, level);
                let index = crate::statistics::league_of(&before, country, level).unwrap();
                for list in [&BEST_SERIES, &WORST_SERIES, &NO_GOAL, &NO_GOAL_AGAINST, &PENALTIES, &TARGET, &SLICES, &CLEAN] {
                    let name_of = format!("{:#x}[{index}]", list.base);
                    let live = |r: &Records| -> Vec<Vec<i16>> {
                        let b = &r.block(&name_of).unwrap()[..ROWS * list.row];
                        b.chunks_exact(list.row)
                            .filter(|e| e[..2] != [0, 0])
                            .map(|e| e.chunks_exact(2).map(|w| i16::from_le_bytes([w[0], w[1]])).collect())
                            .collect()
                    };
                    assert_eq!(live(&after), live(&before), "{name} {country}/{level} {:#x}", list.base);
                }
                leagues_seen += 1;
            }
        }
        assert!(leagues_seen > 0);
    }
}
