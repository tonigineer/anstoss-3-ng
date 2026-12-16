//! The titles a club's trainer counts in his career (`FUN_006b50a4` →
//! `FUN_006b5190`): a club with no human manager (club +0x8b) credits its
//! trainer (team +0x9e), with none its manager-trainer (+0x9c), one title
//! of the kind in his person record (`FUN_006b53ad`): the championship at
//! +0x3c, the cup at +0x3e, the European cups at +0x40 (kinds 6 to 8),
//! the supercups and the like at +0x42 (5, 9 to 12) and a promotion at
//! +0x44 (2, counted for the whole staff by [`crate::promotion::count`]).
//! A kind without a counter (the cup's finalist, 0xd) credits nothing. A
//! club with a human manager instead credits his own career record
//! ([`crate::career`], `FUN_006b5497` and `FUN_006b583a`). The trainers'
//! all-time list beside ([`enter_all_time`]) takes the man's row anew
//! with every title his counters take; the club's trophies
//! (`FUN_0061436f`) are not built.
//!
//! The championship counts on the champions' day, half week 0x5c
//! (`FUN_006da3a9` → `FUN_0071d351`): every played country's first league
//! honours its leader by the table then (`FUN_007293ea`) — its season
//! played out by then in the kept one. The cup counts its final's winner
//! and its loser the finalist's part (`FUN_006ce00e`), as do the
//! supercups' (`FUN_006cc61b`, kind 5). Kinds 0xb and 0xc are a national
//! team's world's and European title, won only in an international
//! tournament's final (`FUN_0067e911`), which the fixture's calendar has
//! none of — England's league cup, for all that it is a cup beside the
//! league's, awards nothing through it.

use crate::records::Records;

pub const CHAMPIONSHIP: u8 = 1;
pub const PROMOTION: u8 = 2;
pub const CUP: u8 = 4;
pub const SUPERCUP: u8 = 5;
pub const CUP_FINALIST: u8 = 0xd;

/// The half week of the champions' day (`DAT_00b5cbd2 == 0x5c`).
pub const CHAMPIONS_DAY: u16 = 0x5c;

const LAST_PERSON: u16 = 0x5db;

/// Where a kind of title counts in the person record, if anywhere.
fn counter(kind: u8) -> Option<usize> {
    match kind {
        1 => Some(0x3c),
        2 => Some(0x44),
        4 => Some(0x3e),
        5 | 9..=12 => Some(0x42),
        6..=8 => Some(0x40),
        _ => None,
    }
}

/// The kinds a club marks in its season's titles (`DAT_008a56b8`, the
/// kinds of a promotion and below not among them); [`crate::career`]
/// sorts the same kinds into a career's window of titles.
const MARKED: [bool; 14] = [false, true, false, false, true, true, true, true, true, true, true, true, true, false];

/// Whether the game marks a kind of title at all.
pub fn marked(kind: u8) -> bool {
    MARKED.get(usize::from(kind)).copied().unwrap_or(false)
}
/// The season's titles in the past seasons' byte (team +0x11e, the club
/// object's +0xee): its low two bits, three at most.
const SEASON_TITLES: usize = 0x11e;

/// A club's title of `kind` (`FUN_006b50a4`): its trainer counts it
/// ([`honour`]), the club marks it among the season's titles (+0x11e's
/// low two bits one more, three at most; `FUN_00698e00`), and for the
/// cup every man of its squad counts it in his second honour (player
/// +0x29a, `FUN_006b4fdb`). (A human club's season object, `FUN_0061436f`,
/// and the European cups' squads, `FUN_006b501e`, `FUN_006b5061`, are not
/// built.)
pub fn title(records: &mut Records, country: u16, number: u16, kind: u8) {
    honour(records, country, number, kind);
    if marked(kind) && let Some(t) = records.team_mut(country, number) {
        let v = t.get::<u8>(SEASON_TITLES);
        let titles = ((v & 3) + 1).min(3);
        t.put::<u8>(SEASON_TITLES, v & !3 | titles);
    }
    if kind == CUP {
        let squad = records.team(country, number).map_or_else(Vec::new, |t| t.players());
        for id in squad {
            if let Some(p) = records.player_mut(id) {
                let mut h = p.honours();
                h[1] = h[1].wrapping_add(1);
                p.set_honours(h);
            }
        }
    }
}

/// The bytes of a cup's pairing the cup winners list keeps.
pub const FINAL_PAIRING: usize = 0xe;
/// The day of the last cup final (`_DAT_00b5df8e`).
const LAST_CUP_FINAL_DAY: usize = 0xb5df8e;

/// A country's cup final decided (`FUN_006ced69`, and `FUN_00634ba3` in
/// `FUN_006ce00e`): the country's cup winners list drops its oldest of
/// twenty and keeps the final last — the start year and the pairing with
/// its score —, the winner counts one cup more in the second titles list
/// (the lists block +0x105e0, 0xd8 a slot), and the day is noted.
pub fn cup_final(records: &mut Records, country: u16, tie: &[u8]) {
    use crate::statistics::{CUP_WINNERS, LISTS, TITLES, TITLES_SLOT};
    let Some(tie) = tie.get(..FINAL_PAIRING) else { return };
    let year = records.globals.start_year();
    let day = records.globals.day();
    let slot = usize::from(records.countries.slot(usize::from(country)));
    let w = usize::from(tie[0xd] != 0) * 4;
    let winner = u16::from_le_bytes([tie[w + 2], tie[w + 3]]);
    if let Some(b) = records.block_mut(LISTS) {
        let (at, per) = CUP_WINNERS;
        let from = at + slot * per;
        if let Some(list) = b.get_mut(from..from + per) {
            list.copy_within(0x10.., 0);
            let e = &mut list[per - 0x10..];
            e[0..2].copy_from_slice(&year.to_le_bytes());
            e[2..2 + FINAL_PAIRING].copy_from_slice(tie);
        }
        let titles = TITLES[1] + slot * TITLES_SLOT + usize::from(winner) * 2;
        if let Some(t) = b.get_mut(titles..titles + 2) {
            let v = i16::from_le_bytes([t[0], t[1]]).wrapping_add(1);
            t.copy_from_slice(&v.to_le_bytes());
        }
    }
    records.globals.put::<u16>(LAST_CUP_FINAL_DAY, day);
}

/// Whether the game keeps a club's records: its country played
/// (`FUN_00676c03`) and its number within the country's clubs
/// (`DAT_00ae5e06`).
fn kept(records: &Records, country: u16, number: u16) -> bool {
    records.globals.played(country as i16) && i32::from(number) < i32::from(records.countries.team_count(usize::from(country)))
}

/// A European cup won (`FUN_00634cb8` → `FUN_00634c47`): a kept club
/// counts one more in the third of its titles lists (the lists block
/// +0x10a18, 0xd8 a slot), the record champions' European cups.
pub fn european_title(records: &mut Records, country: u16, number: u16) {
    use crate::statistics::{LISTS, TITLES, TITLES_SLOT};
    if !kept(records, country, number) {
        return;
    }
    let slot = usize::from(records.countries.slot(usize::from(country)));
    let at = TITLES[2] + slot * TITLES_SLOT + usize::from(number) * 2;
    if let Some(w) = records.block_mut(LISTS).and_then(|b| b.get_mut(at..at + 2)) {
        let v = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
        w.copy_from_slice(&v.to_le_bytes());
    }
}

/// Where a kind of title counts in a club's history (`FUN_00640a11`'s
/// kinds, each a count and the calendar years of its last five): the
/// championship at +0 (`FUN_00640d8b`, the champions' day's), the
/// Champions League at +0x44 (kind 0, `FUN_00640e6f`), the UEFA cup at
/// +0x2c (kind 2, `FUN_00640f59`).
pub const HISTORY_CHAMPIONSHIP: usize = 0;
pub const HISTORY_CHAMPIONS_LEAGUE: usize = 0x44;
pub const HISTORY_UEFA_CUP: usize = 0x2c;
/// The European supercup at +0x50 (kind 3, `FUN_006410ab`).
pub const HISTORY_EUROPEAN_SUPERCUP: usize = 0x50;
/// The world cup at +0x5c (kind 4, `FUN_00641120`).
pub const HISTORY_WORLD_CUP: usize = 0x5c;

/// Where a club's history counts its European games won, drawn and lost,
/// a word each (`FUN_006412b6`).
pub const HISTORY_EUROPEAN_GAMES: usize = 0x74;

/// Where a club's history counts its national cup's games won, drawn and
/// lost, a word each (`FUN_0064124b`).
const HISTORY_CUP_GAMES: usize = 0x6e;

/// A European game into a kept club's history (`FUN_006407f9`, between
/// `FUN_0064059d` and `FUN_006405f6`): more goals than the other one
/// more won, as many one more drawn, fewer one more lost.
pub fn history_european_game(records: &mut Records, country: u16, number: u16, own: u8, other: u8) {
    history_game(records, (country, number), own, other, HISTORY_EUROPEAN_GAMES);
}

/// A national cup's game into a kept club's history (`FUN_00640754`,
/// called by `FUN_006ce00e` for the match's first side and then its
/// second, each with its own goals first), counted as a European one is.
/// A tie the shoot-out decides counts as drawn: the penalties never reach
/// the match's goals. England's league cup counts nowhere, its call of
/// `FUN_006ce00e` passing 1, which skips the count (0x6ce1e5).
pub fn history_cup_game(records: &mut Records, country: u16, number: u16, own: u8, other: u8) {
    history_game(records, (country, number), own, other, HISTORY_CUP_GAMES);
}

fn history_game(records: &mut Records, (country, number): (u16, u16), own: u8, other: u8, games: usize) {
    if !kept(records, country, number) {
        return;
    }
    let Some(index) = records.team_index(country, number) else { return };
    let which = match own.cmp(&other) {
        std::cmp::Ordering::Greater => 0,
        std::cmp::Ordering::Equal => 1,
        std::cmp::Ordering::Less => 2,
    };
    let at = index * HISTORY_CLUB + games + 2 * which;
    if let Some(w) = records.block_mut(HISTORY).and_then(|b| b.get_mut(at..at + 2)) {
        let v = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
        w.copy_from_slice(&v.to_le_bytes());
    }
}

/// Where a club's history counts its league games won, drawn and lost
/// (+0x68, a word each), its league points (+0x7a) and its league goals
/// scored and conceded (+0x7c, +0x7e).
const HISTORY_LEAGUE_GAMES: usize = 0x68;
const HISTORY_LEAGUE_POINTS: usize = 0x7a;
const HISTORY_LEAGUE_GOALS: usize = 0x7c;

/// A league game into a kept club's history (`FUN_006406af`, called by
/// `FUN_007108d3` for the home side and then the away side, each with its
/// own goals first; its count `FUN_00641195`): the goals both ways added,
/// a win three points and one more won, a draw one point and one more
/// drawn, a defeat one more lost.
pub fn history_league_game(records: &mut Records, country: u16, number: u16, own: u8, other: u8) {
    if !kept(records, country, number) {
        return;
    }
    let Some(index) = records.team_index(country, number) else { return };
    let (which, points) = match own.cmp(&other) {
        std::cmp::Ordering::Greater => (0, 3),
        std::cmp::Ordering::Equal => (1, 1),
        std::cmp::Ordering::Less => (2, 0),
    };
    let at = index * HISTORY_CLUB;
    let Some(h) = records.block_mut(HISTORY).and_then(|b| b.get_mut(at..at + HISTORY_CLUB)) else { return };
    let mut add = |at: usize, by: i16| {
        let v = i16::from_le_bytes([h[at], h[at + 1]]).wrapping_add(by);
        h[at..at + 2].copy_from_slice(&v.to_le_bytes());
    };
    add(HISTORY_LEAGUE_GOALS, i16::from(own));
    add(HISTORY_LEAGUE_GOALS + 2, i16::from(other));
    add(HISTORY_LEAGUE_POINTS, points);
    add(HISTORY_LEAGUE_GAMES + 2 * which, 1);
}

/// A title into a kept club's history (`FUN_0064059d` …
/// `FUN_006405f6`, the object `0xa6d348`, 0x80 a club): one more at `at`
/// and the calendar year (`DAT_00b5cbde`) among the last five after it,
/// the oldest moved out.
pub fn history_title(records: &mut Records, country: u16, number: u16, at: usize) {
    if !kept(records, country, number) {
        return;
    }
    let year = records.globals.date()[2] as i16;
    let Some(index) = records.team_index(country, number) else { return };
    let from = index * HISTORY_CLUB + at;
    let Some(h) = records.block_mut(HISTORY).and_then(|b| b.get_mut(from..from + HISTORY_YEARS_END)) else { return };
    let count = i16::from_le_bytes([h[0], h[1]]);
    if count < 5 {
        let at = 2 + 2 * usize::try_from(count).unwrap_or(0);
        h[at..at + 2].copy_from_slice(&year.to_le_bytes());
    } else {
        h.copy_within(4..12, 2);
        h[10..12].copy_from_slice(&year.to_le_bytes());
    }
    h[0..2].copy_from_slice(&count.wrapping_add(1).to_le_bytes());
}

/// A club's title of `kind` in one man's career (`FUN_006b5190`): a
/// computer club credits its trainer, one with a human manager (club
/// +0x8b) credits the career record of his slot ([`crate::career::title`],
/// `FUN_006b5497`).
pub fn honour(records: &mut Records, country: u16, number: u16, kind: u8) {
    let Some(team) = records.team(country, number) else { return };
    let human = team.humans()[1];
    if human != 0 {
        if let Some(slot) = usize::from(human).checked_sub(1) {
            crate::career::title(records, slot, country, number, kind);
        }
        return;
    }
    let [manager_trainer, trainer, _] = team.staff();
    let id = if trainer != 0 { trainer } else { manager_trainer };
    credit(records, id, country, kind);
}

/// A person's title of `kind` (`FUN_006b53ad`): his counter one more
/// (`FUN_00408d4e` to `FUN_00408e0a`) and, with the club's country
/// played (`FUN_00676c03`), his row anew in that country's all-time list
/// (`FUN_00725f33`). A kind without a counter enters the row as it was.
pub fn credit(records: &mut Records, id: u16, country: u16, kind: u8) {
    if id == 0 || id > LAST_PERSON {
        return;
    }
    if let (Some(at), Some(p)) = (counter(kind), records.persons.get_mut(usize::from(id))) {
        p.put::<i16>(at, p.get::<i16>(at).wrapping_add(1));
    }
    if records.globals.played(country as i16) {
        let row = person_row(records, id);
        enter_all_time(records, country, &row);
    }
}

/// The trainers' all-time list of a played country (the object
/// `0xaf7450`, 0x37c a country by its slot, `DAT_00ae5c97`; its list at
/// +0x368 a `CNormaleAngestelltenListe` over the data from +0x20): twenty
/// rows of 0x2a — a person's id or a human's number negated, the name in
/// thirty bytes, the championships, the cups, the European cups, the
/// promotions and the others.
const ALL_TIME: u32 = 0xaf7450;
pub const ALL_TIME_ROW: usize = 0x2a;
const ALL_TIME_ROWS: usize = 20;
const ROW_NAME: usize = 30;

fn row_word(row: &[u8], at: usize) -> i32 {
    i32::from(i16::from_le_bytes([row[at], row[at + 1]]))
}

/// `FUN_00725e61`: above the other by the championships, cups and
/// European cups summed (`FUN_00725dc6`), then by the championships, then
/// by all five summed (`FUN_00725dea`); 1 above, -1 below, 0 even.
fn rank(a: &[u8], b: &[u8]) -> i32 {
    let three = |r: &[u8]| (0..3).map(|k| row_word(r, 0x20 + 2 * k)).sum::<i32>();
    let five = |r: &[u8]| (0..5).map(|k| row_word(r, 0x20 + 2 * k)).sum::<i32>();
    let order = three(a).cmp(&three(b)).then(row_word(a, 0x20).cmp(&row_word(b, 0x20))).then(five(a).cmp(&five(b)));
    order as i32
}

/// A row into a played country's all-time list (the sorted insert of
/// `FUN_006c5bac`'s kind, keyed by the id at +0): one that does not rank
/// above the twentieth stays out; else it goes before the first row it
/// ranks above, a row of the same id giving way to it, or the last row.
pub fn enter_all_time(records: &mut Records, country: u16, row: &[u8; ALL_TIME_ROW]) {
    let slot = records.countries.slot(usize::from(country));
    let Some(b) = records.block_mut(&format!("{ALL_TIME:#x}[{slot}]")) else { return };
    let Some(b) = b.get_mut(..ALL_TIME_ROWS * ALL_TIME_ROW) else { return };
    enter_ranked(b, row, rank);
}

/// The sorted insert of a `CNormaleAngestelltenListe` (its vtable +0xc,
/// keyed by the id at +0) into its rows `b`, each as long as `row`, by the
/// list's comparator `rank`.
pub(crate) fn enter_ranked(b: &mut [u8], row: &[u8], rank: impl Fn(&[u8], &[u8]) -> i32) {
    let size = row.len();
    let rows = b.len() / size;
    if rows == 0 {
        return;
    }
    let at = |k: usize| k * size..(k + 1) * size;
    if rank(row, &b[at(rows - 1)]) <= 0 {
        return;
    }
    let place = (0..rows).find(|&k| rank(row, &b[at(k)]) > 0).unwrap_or(rows);
    let same = (0..rows).find(|&k| b[at(k)][..2] == row[..2]).unwrap_or(rows);
    let end = if same == rows { rows - 1 } else { same };
    if place <= end {
        b.copy_within(place * size..end * size, (place + 1) * size);
        b[at(place)].copy_from_slice(row);
    } else {
        b[at(same)].copy_from_slice(row);
    }
}

/// A person's name as the lists write it, "Surname, F." (`FUN_00408caf`),
/// 29 letters at most, into the thirty bytes `field`.
pub(crate) fn put_short_name(records: &Records, id: u16, field: &mut [u8]) {
    let Some(p) = records.persons.get(usize::from(id)) else { return };
    let [first, last] = p.names();
    let initial = records.name(first).chars().next().map(String::from).unwrap_or_default();
    let name = format!("{}, {initial}.", records.name(last));
    crate::records::put_text(field, &name.chars().take(ROW_NAME - 1).collect::<String>());
}

/// A person's row (`FUN_00725f33`): his id, "Surname, F." (`FUN_00408caf`,
/// 29 letters at most) and his counters — the championships (+0x3c), the
/// cups (+0x3e), the European cups (+0x40), the promotions (+0x44) and
/// the supercups and the like (+0x42).
fn person_row(records: &Records, id: u16) -> [u8; ALL_TIME_ROW] {
    let mut row = [0u8; ALL_TIME_ROW];
    row[..2].copy_from_slice(&id.to_le_bytes());
    let Some(p) = records.persons.get(usize::from(id)) else { return row };
    put_short_name(records, id, &mut row[2..2 + ROW_NAME]);
    for (k, at) in [0x3c, 0x3e, 0x40, 0x44, 0x42].into_iter().enumerate() {
        row[0x20 + 2 * k..0x22 + 2 * k].copy_from_slice(&p.get::<i16>(at).to_le_bytes());
    }
    row
}

/// A human's row (`FUN_00725fba`): his number negated, "Surname, F"
/// and his career's counters as they stand before the title counts
/// (`FUN_006b5497` builds it before `FUN_006b583a` counts): the
/// championships (+0), the cups (+2), the European cups (+0xc), the
/// promotions (+0x16) and the others summed (+0x14, +6, +0x1e, +0x1a).
pub fn manager_row(records: &Records, slot: usize) -> Option<[u8; ALL_TIME_ROW]> {
    let m = records.managers.get(slot)?;
    let car = records.career(slot)?;
    let word = |at: usize| i16::from_le_bytes([car[at], car[at + 1]]);
    let mut row = [0u8; ALL_TIME_ROW];
    row[..2].copy_from_slice(&m.human().wrapping_neg().to_le_bytes());
    let initial = m.first_name().chars().next().map(String::from).unwrap_or_default();
    crate::records::put_text(&mut row[2..2 + ROW_NAME], &format!("{}, {initial}", m.last_name()));
    let others = [0x14, 6, 0x1e, 0x1a].into_iter().fold(0i16, |s, at| s.wrapping_add(word(at)));
    for (k, v) in [word(0), word(2), word(0xc), word(0x16), others].into_iter().enumerate() {
        row[0x20 + 2 * k..0x22 + 2 * k].copy_from_slice(&v.to_le_bytes());
    }
    Some(row)
}

/// The champions' day (`FUN_0071d351`): every played country's first
/// league's leader by the table then is its champion —
/// - the country's champions list drops its oldest of twenty and keeps
///   the new one last (`FUN_0071d54b`, `FUN_0071d76d`): the start year,
///   the club's country and number, its points and goals;
/// - the club counts one title more in the first of its titles lists
///   (`FUN_00634a1d`: the lists block +0x101a8, 0xd8 a slot);
/// - it marks the title in its honours byte (team +0x8ea, 0x80;
///   `FUN_00699fe1`) and every man of its squad counts it in his own
///   first honour (player +0x299, `FUN_007045c9` in `FUN_0071d2d0`);
/// - its history (the object `0xa6d348`, 0x80 a club) counts one title
///   more at +0 and keeps the calendar year among the last five after it
///   (`FUN_0064089e`, `FUN_00640d8b`);
/// - a club a human runs books his champions' party fifteen days ahead,
///   kind 0x6a in his appointments (`FUN_006a6c20` in `FUN_0071d2d0`: the
///   day counter `DAT_00b5cbd4` + 15 as its date, `FUN_006769bb`; its
///   other words left as the stack holds them, here 0);
/// - and it takes the title ([`title`]).
///
/// (The party itself when it falls due, `FUN_006a700a` case 0x6a, and
/// country 0x3b's champion from its final round, `FUN_006d8bb0`, are
/// not taken: the final and relegation round stand up now, but their
/// fourteen rounds are not played.)
const CHAMPION_MARK: u8 = 0x80;
const HISTORY: &str = "0xa6d348";
const HISTORY_CLUB: usize = 0x80;
const HISTORY_YEARS_END: usize = 0xc;
const TEAM_HONOURS: usize = 0x8ea;
/// The champions' party among a human's appointments, and how many days
/// after the champions' day it falls (`FUN_006a6c20`, case 0x6a).
const PARTY: u16 = 0x6a;
const PARTY_DAYS: i16 = 0xf;
const CHAMPION_ENTRY: usize = 0xc;

/// The Herbstmeister (`FUN_0071d175` on the half weeks 0x2f to 0x38,
/// `FUN_0071d686`): a country whose half week has come — its entry of
/// `DAT_008a7cb8` by its index, the main country's at `0xb5cbb2`, the
/// more countries' at `0xb5cbbc` beside them at `0xb5cbb4` — enters its
/// first league's leader by the table then into its list of autumn
/// champions as the champions' list keeps its own.
const AUTUMN_DAYS: [u16; 5] = [48, 54, 48, 56, 56];
pub const AUTUMN_FIRST: u16 = 0x2f;
pub const AUTUMN_LAST: u16 = 0x38;
const MAIN_INDEX: usize = 0xb5cbb2;
const MORE_COUNTRIES: usize = 0xb5cbb4;
const MORE_INDEX: usize = 0xb5cbbc;
const MORE_COUNT: usize = 0xb5cbae;

pub fn autumn_day(records: &mut Records, half_week: u16) {
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    let mut countries = vec![(main, records.globals.get::<i16>(MAIN_INDEX))];
    for k in 0..usize::try_from(records.globals.get::<i16>(MORE_COUNT)).unwrap_or(0).min(4) {
        let country = records.globals.get::<i16>(MORE_COUNTRIES + 2 * k);
        countries.push((u16::try_from(country).unwrap_or(0), records.globals.get::<i16>(MORE_INDEX + 2 * k)));
    }
    for (country, index) in countries {
        let due = usize::try_from(index).ok().and_then(|i| AUTUMN_DAYS.get(i)).copied();
        if due == Some(half_week) {
            enter_leader(records, country, crate::statistics::AUTUMN, crate::statistics::ALL);
        }
    }
}

/// A country's first league's leader by the table of `kind` into one of
/// its lists of twenty champions' entries, the oldest dropped
/// (`FUN_0071d76d`): the start year, the club's country and number, its
/// points and goals. Gives the leader's number.
fn enter_leader(records: &mut Records, country: u16, (at, per): (usize, usize), kind: u8) -> Option<u16> {
    let league = crate::opponent::League::of(records, country, 0)?;
    let row = crate::statistics::table(records, &league, kind).first().cloned()?;
    let number = u16::try_from(row.team).ok()?;
    let year = records.globals.start_year();
    let slot = usize::from(records.countries.slot(usize::from(country)));
    let list = records.block_mut(crate::statistics::LISTS)?.get_mut(at + slot * per..at + (slot + 1) * per)?;
    list.copy_within(CHAMPION_ENTRY.., 0);
    let e = &mut list[per - CHAMPION_ENTRY..];
    e[0..2].copy_from_slice(&year.to_le_bytes());
    e[2] = country as u8;
    e[3] = 0;
    e[4..6].copy_from_slice(&row.team.to_le_bytes());
    e[6..8].copy_from_slice(&(row.points as i16).to_le_bytes());
    e[8..10].copy_from_slice(&(row.goals_for as i16).to_le_bytes());
    e[10..12].copy_from_slice(&(row.goals_against as i16).to_le_bytes());
    Some(number)
}

/// The season's top scorers the same half week (`FUN_0071cd1f` →
/// `FUN_0071cd6f` per played country, its first league's list of
/// scorers — the main country's first, a more country's by its place
/// after six, `FUN_00677b07`): the country's Torschützenkönige move on a
/// season, the oldest dropped, and the new one holds the first three of
/// those tied with the leader — each ten bytes: his names, his club's
/// number, his goals and the start year; every one so tied counts it in
/// his honours (player +0x29f, `FUN_007047a3`); and every scorer of the
/// list with goals at least the tenth best tally's goes into the ten best
/// tallies, above those he equals. (The runtime note of the country's top
/// scorer, `DAT_01c6857e`, is not kept.)
const SCORER_ENTRY: usize = 0x10;
const SCORERS: usize = 100;
const TIED: usize = 10;
const KING_SEASON: usize = 0x1e;
const TALLY: usize = 10;

pub fn top_scorers_day(records: &mut Records) {
    use crate::statistics::{KINGS, LISTS, TALLIES, TOR_LEAGUE, TOR_LIST};
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    let mut countries = vec![(main, 0usize)];
    for k in 0..usize::try_from(records.globals.get::<i16>(MORE_COUNT)).unwrap_or(0).min(4) {
        let country = records.globals.get::<i16>(MORE_COUNTRIES + 2 * k);
        countries.push((u16::try_from(country).unwrap_or(0), k + 6));
    }
    let year = records.globals.start_year();
    for (country, index) in countries {
        let slot = usize::from(records.countries.slot(usize::from(country)));
        let Some(b) = records.block_mut(LISTS) else { return };
        let from = TOR_LIST + index * TOR_LEAGUE;
        let Some(list) = b.get(from..from + TOR_LEAGUE).map(<[u8]>::to_vec) else { continue };
        let entry = |k: usize| &list[k * SCORER_ENTRY..(k + 1) * SCORER_ENTRY];
        let tally = |e: &[u8]| -> [u8; TALLY] {
            let mut t = [0u8; TALLY];
            t[0..4].copy_from_slice(&e[2..6]);
            t[4..6].copy_from_slice(&u16::from(e[7]).to_le_bytes());
            t[6..8].copy_from_slice(&u16::from(e[8]).to_le_bytes());
            t[8..10].copy_from_slice(&year.to_le_bytes());
            t
        };
        let (at, per) = KINGS;
        let kings = at + slot * per;
        let Some(k) = b.get_mut(kings..kings + per) else { continue };
        k.copy_within(KING_SEASON.., 0);
        k[per - KING_SEASON..].fill(0);
        let lead = entry(0)[8];
        let mut tied = Vec::new();
        for i in (0..TIED).take_while(|&i| entry(i)[8] == lead) {
            if i < 3 {
                let at = per - KING_SEASON + i * TALLY;
                k[at..at + TALLY].copy_from_slice(&tally(entry(i)));
            }
            let id = u16::from_le_bytes([entry(i)[0], entry(i)[1]]);
            if id != 0 {
                tied.push(id);
            }
        }
        let (at, per) = TALLIES;
        let best = at + slot * per;
        if let Some(t) = b.get_mut(best..best + per) {
            let goals = |t: &[u8], k: usize| i16::from_le_bytes([t[k * TALLY + 6], t[k * TALLY + 7]]);
            for i in (0..SCORERS).take_while(|&i| entry(i)[8] != 0) {
                let g = i16::from(entry(i)[8]);
                if goals(t, 9) > g {
                    continue;
                }
                let mut e = 8i32;
                while e >= 0 && goals(t, e as usize) <= g {
                    let k = e as usize;
                    t.copy_within(k * TALLY..(k + 1) * TALLY, (k + 1) * TALLY);
                    e -= 1;
                }
                let k = (e + 1) as usize;
                t[k * TALLY..(k + 1) * TALLY].copy_from_slice(&tally(entry(i)));
            }
        }
        for id in tied {
            if let Some(p) = records.player_mut(id) {
                let mut h = p.honours();
                h[6] = h[6].wrapping_add(1);
                p.set_honours(h);
            }
        }
    }
}

pub fn champions_day(records: &mut Records) {
    use crate::statistics::{CHAMPIONS, LISTS, TITLES, TITLES_SLOT};
    for country in crate::opponent::played_nations(records) {
        let Some(number) = enter_leader(records, country, CHAMPIONS, crate::statistics::ALL) else { continue };
        let slot = usize::from(records.countries.slot(usize::from(country)));
        if let Some(b) = records.block_mut(LISTS) {
            let titles = TITLES[0] + slot * TITLES_SLOT + usize::from(number) * 2;
            if let Some(w) = b.get_mut(titles..titles + 2) {
                let v = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
                w.copy_from_slice(&v.to_le_bytes());
            }
        }
        // The club's history: one title more and its year among the last
        // five (`FUN_0064089e`, `FUN_00640d8b`).
        history_title(records, country, number, HISTORY_CHAMPIONSHIP);
        let squad = records.team(country, number).map_or_else(Vec::new, |t| t.players());
        if let Some(t) = records.team_mut(country, number) {
            t.put::<u8>(TEAM_HONOURS, t.get::<u8>(TEAM_HONOURS) | CHAMPION_MARK);
        }
        for id in squad {
            if let Some(p) = records.player_mut(id) {
                let mut h = p.honours();
                h[0] = h[0].wrapping_add(1);
                p.set_honours(h);
            }
        }
        let human = records.team(country, number).map_or(0, |t| t.human());
        if let Some(date) = records.globals.date_of(records.globals.day() as i16 + PARTY_DAYS) {
            use chrono::Datelike;
            let entry = crate::rollover::appointment(date.day() as u8, date.month() as u8, date.year() as u16, PARTY, 0, 0);
            crate::rollover::book_appointment(records, human, entry);
        }
        title(records, country, number, CHAMPIONSHIP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The season's champions and cup winners count their titles as the
    /// original's: from the kept day-63 save to the season's end the
    /// trainer — with none the manager-trainer — of every champion (by the
    /// champions list) and cup winner (flag 0x1000) gains the title, as
    /// the replica's honour gives it; and the champions' day, run over the
    /// season's end with what it moves set back to the day-63 save's,
    /// writes the champions lists, the titles counts, the honours byte,
    /// the clubs' histories and the squads' honours as the original did.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_titles_count_in_the_trainers_careers_as_the_original() {
        use a3_files::an3::Save;
        use crate::statistics::{CHAMPIONS, LISTS, TITLES, TITLES_SLOT};
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (a, end, new) = (read("A.an3"), read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let mut ours = read("A.an3");
        let mut count = 0;
        for country in crate::opponent::played_nations(&new) {
            if let Some(champion) = crate::statistics::champions(&end, country).first() {
                title(&mut ours, country, champion.club.1 as u16, CHAMPIONSHIP);
                count += 1;
            }
            for number in 0..new.countries.team_count(usize::from(country)).max(0) as u16 {
                if new.team(country, number).unwrap().get::<u16>(0x110) & 0x1000 != 0 {
                    title(&mut ours, country, number, CUP);
                    count += 1;
                    // The cup's men count it.
                    for id in end.team(country, number).unwrap().players() {
                        let (Some(was), Some(now)) = (a.player(id), end.player(id)) else { continue };
                        if was.birthday() == now.birthday() && a.team(country, number).unwrap().players().contains(&id) {
                            assert_eq!(ours.player(id).unwrap().honours()[1], now.honours()[1], "player {id}'s cups");
                        }
                    }
                }
            }
        }
        assert_eq!(count, 10, "five champions and five cup winners");
        // The season's titles, but where a European one came beside.
        let mut marked = 0;
        for i in 0..ours.teams.len() {
            let (x, y) = (ours.teams[i].get::<u8>(SEASON_TITLES) & 3, end.teams[i].get::<u8>(SEASON_TITLES) & 3);
            if x != a.teams[i].get::<u8>(SEASON_TITLES) & 3 {
                marked += 1;
                assert!(x == y || y > x, "team {i}'s season titles {x} {y}");
            }
        }
        assert_eq!(marked, 10, "ten clubs marked");
        for id in 1..=usize::from(LAST_PERSON) {
            for at in [0x3c, 0x3e] {
                assert_eq!(ours.persons[id].get::<i16>(at), end.persons[id].get::<i16>(at), "person {id} +{at:#x}");
            }
        }
        // The all-time lists take the rows as the original's, the
        // European cups and the supercups the replica does not play
        // credited as the season's end counts them.
        for country in crate::opponent::played_nations(&new) {
            for number in 0..end.countries.team_count(usize::from(country)).max(0) as u16 {
                let [manager_trainer, trainer, _] = end.team(country, number).unwrap().staff();
                let id = if trainer != 0 { trainer } else { manager_trainer };
                for (at, kind) in [(0x40, 6), (0x42, SUPERCUP)] {
                    while id != 0 && ours.persons[usize::from(id)].get::<i16>(at) < end.persons[usize::from(id)].get::<i16>(at) {
                        credit(&mut ours, id, country, kind);
                    }
                }
            }
            let rows = crate::statistics::successful_trainers(&end, country);
            assert!(rows.len() >= 2, "{country}'s list");
            assert_eq!(crate::statistics::successful_trainers(&ours, country), rows, "{country}'s all-time trainers");
        }
        // The champions' day over the season's end, set back.
        let mut day = read("SeasonEnd364.an3");
        let lists = a.block(LISTS).unwrap().to_vec();
        {
            let b = day.block_mut(LISTS).unwrap();
            for country in crate::opponent::played_nations(&new) {
                let slot = usize::from(a.countries.slot(usize::from(country)));
                for (at, per) in [CHAMPIONS, (TITLES[0], TITLES_SLOT)] {
                    let r = at + slot * per..at + (slot + 1) * per;
                    b[r.clone()].copy_from_slice(&lists[r]);
                }
            }
        }
        for i in 0..day.teams.len() {
            let v = a.teams[i].get::<u8>(TEAM_HONOURS);
            day.teams[i].put::<u8>(TEAM_HONOURS, v);
        }
        let history = a.block(HISTORY).unwrap().to_vec();
        day.block_mut(HISTORY).unwrap().copy_from_slice(&history);
        for id in 1..day.players.len().min(a.players.len()) {
            let h = a.players[id].honours();
            day.players[id].set_honours(h);
        }
        for id in 1..=usize::from(LAST_PERSON) {
            let v = a.persons[id].get::<i16>(0x3c);
            day.persons[id].put::<i16>(0x3c, v);
        }
        champions_day(&mut day);
        // And the cups' finals, as the season's end holds them.
        {
            use crate::statistics::CUP_WINNERS;
            let b = day.block_mut(LISTS).unwrap();
            for country in crate::opponent::played_nations(&new) {
                let slot = usize::from(a.countries.slot(usize::from(country)));
                for (at, per) in [CUP_WINNERS, (TITLES[1], TITLES_SLOT)] {
                    let r = at + slot * per..at + (slot + 1) * per;
                    b[r.clone()].copy_from_slice(&lists[r]);
                }
            }
        }
        for country in crate::opponent::played_nations(&new) {
            let slot = end.countries.slot(usize::from(country));
            let cup = end.block(&format!("{:#x}[{slot}]", crate::opponent::CUPS_AT)).unwrap();
            let mode = usize::from(cup[0x24 - 0x20]).min(5);
            let (start, _) = crate::opponent::cup_pairings(mode, 6).unwrap();
            let at = crate::opponent::PAIRINGS + start * crate::opponent::PAIRING;
            let tie = cup[at..at + FINAL_PAIRING].to_vec();
            cup_final(&mut day, country, &tie);
        }
        // The Herbstmeister by the first round's table, which on the
        // countries' autumn days stood played.
        {
            let b = day.block_mut(LISTS).unwrap();
            for country in crate::opponent::played_nations(&new) {
                let slot = usize::from(a.countries.slot(usize::from(country)));
                let (at, per) = crate::statistics::AUTUMN;
                let r = at + slot * per..at + (slot + 1) * per;
                b[r.clone()].copy_from_slice(&lists[r]);
            }
        }
        for country in crate::opponent::played_nations(&new) {
            enter_leader(&mut day, country, crate::statistics::AUTUMN, crate::statistics::FIRST_ROUND);
        }
        // The top scorers of the season the same day.
        {
            let b = day.block_mut(LISTS).unwrap();
            for country in crate::opponent::played_nations(&new) {
                let slot = usize::from(a.countries.slot(usize::from(country)));
                for (at, per) in [crate::statistics::KINGS, crate::statistics::TALLIES] {
                    let r = at + slot * per..at + (slot + 1) * per;
                    b[r.clone()].copy_from_slice(&lists[r]);
                }
            }
        }
        let kings_before: Vec<u8> = day.players.iter().map(|p| p.honours()[6]).collect();
        for id in 1..day.players.len().min(a.players.len()) {
            let mut h = day.players[id].honours();
            h[6] = a.players[id].honours()[6];
            day.players[id].set_honours(h);
        }
        top_scorers_day(&mut day);
        let mut kings = 0;
        for id in 1..day.players.len().min(a.players.len()) {
            if a.players[id].birthday() != end.players[id].birthday() {
                continue;
            }
            assert_eq!(day.players[id].honours()[6], end.players[id].honours()[6], "player {id}'s scorers' crowns");
            kings += i32::from(end.players[id].honours()[6] != a.players[id].honours()[6]);
        }
        assert!(kings >= 5 && kings_before.len() > 0, "{kings} top scorers");
        let (x, y) = (day.block(LISTS).unwrap(), end.block(LISTS).unwrap());
        for country in crate::opponent::played_nations(&new) {
            let slot = usize::from(a.countries.slot(usize::from(country)));
            for (at, per) in [CHAMPIONS, (TITLES[0], TITLES_SLOT), crate::statistics::CUP_WINNERS, (TITLES[1], TITLES_SLOT), crate::statistics::AUTUMN, crate::statistics::KINGS, crate::statistics::TALLIES] {
                let r = at + slot * per..at + (slot + 1) * per;
                assert_eq!(x[r.clone()], y[r], "{country}'s list at {at:#x}");
            }
        }
        for i in 0..day.teams.len() {
            assert_eq!(day.teams[i].get::<u8>(TEAM_HONOURS) & CHAMPION_MARK, end.teams[i].get::<u8>(TEAM_HONOURS) & CHAMPION_MARK, "team {i}'s mark");
            let r = i * HISTORY_CLUB..i * HISTORY_CLUB + HISTORY_YEARS_END;
            if r.end <= day.block(HISTORY).unwrap().len() {
                assert_eq!(day.block(HISTORY).unwrap()[r.clone()], end.block(HISTORY).unwrap()[r], "team {i}'s history");
            }
        }
        let mut squads = 0;
        for country in crate::opponent::played_nations(&new) {
            let Some(champion) = crate::statistics::champions(&end, country).first().cloned() else { continue };
            for id in end.team(country, champion.club.1 as u16).unwrap().players() {
                if id == 0 || a.players[usize::from(id)].birthday() != end.players[usize::from(id)].birthday() {
                    continue;
                }
                assert_eq!(day.player(id).unwrap().honours()[0], end.player(id).unwrap().honours()[0], "player {id}'s titles");
                squads += 1;
            }
        }
        assert!(squads > 80, "{squads} champions' men");
        for id in 1..=usize::from(LAST_PERSON) {
            assert_eq!(day.persons[id].get::<i16>(0x3c), end.persons[id].get::<i16>(0x3c), "person {id}'s championships");
        }
    }

    /// The half weeks name their champions as the replica's own season
    /// stands: walking the kept day-63 save through the autumn every
    /// country's Herbstmeister enters its list once, and walking the kept
    /// late second season past the champions' day every country's champion
    /// and top scorers enter theirs — the season's year and the table's
    /// leader newest.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_half_weeks_name_their_champions() {
        use a3_files::an3::Save;
        use crate::random::Random;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let mut random = Random::new(4);
        let mut autumn = read("A.an3");
        let before: Vec<usize> = crate::opponent::played_nations(&autumn)
            .iter()
            .map(|&c| crate::statistics::autumn_champions(&autumn, c).0.len())
            .collect();
        for day in 64..230 {
            crate::development::half_week(&mut autumn, day, &mut random);
        }
        for (k, country) in crate::opponent::played_nations(&autumn).into_iter().enumerate() {
            let (list, _) = crate::statistics::autumn_champions(&autumn, country);
            assert_eq!(list.len(), (before[k] + 1).min(20), "{country}'s Herbstmeister once");
            let league = crate::opponent::League::of(&autumn, country, 0).unwrap();
            let leader = crate::statistics::table(&autumn, &league, crate::statistics::ALL)[0].team;
            assert_eq!((list[0].year, list[0].club.1), (autumn.globals.start_year() as i16, leader), "{country}");
        }
        let mut late = read("S2late.an3");
        let kings: Vec<usize> =
            crate::opponent::played_nations(&late).iter().map(|&c| crate::statistics::top_scorers(&late, c).len()).collect();
        for day in 299..340 {
            crate::development::half_week(&mut late, day, &mut random);
        }
        for (k, country) in crate::opponent::played_nations(&late).into_iter().enumerate() {
            let champions = crate::statistics::champions(&late, country);
            let league = crate::opponent::League::of(&late, country, 0).unwrap();
            let leader = crate::statistics::table(&late, &league, crate::statistics::ALL)[0].team;
            assert_eq!((champions[0].year, champions[0].club.1), (late.globals.start_year() as i16, leader), "{country}'s champion");
            let crowned = crate::statistics::top_scorers(&late, country);
            assert!(crowned.len() > kings[k] || crowned.len() >= 3 * 19, "{country}'s kings: {} after {}", crowned.len(), kings[k]);
            assert_eq!(crowned[0].year, late.globals.start_year() as i16, "{country}'s newest kings");
        }
    }

    /// A human's champions book their party: on the kept day-63 save made
    /// the leader of the first played league a human's (slot 2), the
    /// champions' day puts kind 0x6a into that human's appointments,
    /// dated fifteen days on, in date order; the other humans' lists stay
    /// as they were.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_human_champion_books_the_party_fifteen_days_on() {
        use a3_files::an3::Save;
        use crate::rollover::{APPOINTMENT, APPOINTMENTS, APPOINTMENT_LIST};
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let country = crate::opponent::played_nations(&records)[0];
        let league = crate::opponent::League::of(&records, country, 0).unwrap();
        let leader = crate::statistics::table(&records, &league, crate::statistics::ALL)[0].team as u16;
        for t in records.teams.iter_mut() {
            if t.human() == 2 {
                t.set_human(0);
            }
        }
        records.team_mut(country, leader).unwrap().set_human(2);
        let before = records.block(APPOINTMENTS).unwrap().to_vec();
        champions_day(&mut records);
        let after = records.block(APPOINTMENTS).unwrap();
        for slot in [0, 2, 3] {
            let r = slot * APPOINTMENT_LIST..(slot + 1) * APPOINTMENT_LIST;
            assert_eq!(after[r.clone()], before[r], "slot {}'s list", slot + 1);
        }
        let list = &after[APPOINTMENT_LIST..2 * APPOINTMENT_LIST];
        let count = usize::from(u16::from_le_bytes([list[0], list[1]]));
        let old = usize::from(u16::from_le_bytes([before[APPOINTMENT_LIST], before[APPOINTMENT_LIST + 1]]));
        assert_eq!(count, (old + 1).min(20));
        let entries: Vec<&[u8]> = (0..count).map(|i| &list[2 + i * APPOINTMENT..2 + (i + 1) * APPOINTMENT]).collect();
        let party: Vec<&&[u8]> = entries.iter().filter(|e| u16::from_le_bytes([e[4], e[5]]) == 0x6a).collect();
        assert_eq!(party.len(), 1, "one party");
        let due = records.globals.date_of(records.globals.day() as i16 + 15).unwrap();
        {
            use chrono::Datelike;
            assert_eq!((party[0][0], party[0][1], u16::from_le_bytes([party[0][2], party[0][3]])), (due.day() as u8, due.month() as u8, due.year() as u16));
        }
        let key = |e: &[u8]| (u16::from_le_bytes([e[2], e[3]]), e[1], e[0]);
        assert!(entries.windows(2).all(|w| key(w[0]) <= key(w[1])), "in date order");
    }
}
