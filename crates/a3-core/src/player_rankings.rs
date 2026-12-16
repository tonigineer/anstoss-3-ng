//! The season's player lists as each league match moves them
//! (`FUN_007108d3` → `FUN_00741aef`, for both clubs of a match in a
//! played country, home first), in the lists block at `DAT_00b0b6b8` the
//! Liga pages draw ([`crate::statistics::torjaeger`] and its
//! neighbours): the top scorers, the assisters, the scorers, the own
//! goals, the free kicks, the penalties, the penalty killers, the clubs'
//! fair play and the Treter.
//!
//! The lists are never sorted whole: each match offers a list the men
//! its figures name, and a man goes in at his place or moves up to it
//! ([`place`]). So a tie keeps the newest first, and a man whose figure
//! fell back stays where he stood. A list that took a man notes the day
//! in the globals (`DAT_00b5df6c`, a word a list).
//!
//! Between matches a man's move out of a club or into one marks whether
//! his top scorers' entry still plays in the league ([`left`],
//! [`joined`]).

use crate::records::{Player, Records};
use crate::statistics::{
    league_of, league_size, ALL_TIME_ENTRIES, ALL_TIME_ENTRY, ALL_TIME_MATCHES, ALL_TIME_SCORERS, COUNTRY_ENTRIES,
    COUNTRY_SCORERS, FAIR_LEAGUE, FAIR_LIST, FAIR_RECORD, LISTS, LISTS_AT,
};

/// A list of the block: its address, its length per league slot, its
/// entry's width and count, where the entry keeps the key it is ordered
/// by, and which of the days at `DAT_00b5df6c` it notes.
struct List {
    at: usize,
    league: usize,
    entry: usize,
    count: usize,
    key: usize,
    day: usize,
}

/// The top scorers (`DAT_00b0b6f4`, `FUN_007421bb`): id, names, whether
/// he still plays in a played league (+6), the club's number (+7), his
/// league goals as the key (+8), the last match's (+9), then his free
/// kicks, penalties, goals from distance, headers and cup goals.
const TOR: List = List { at: 0xb0b6f4, league: 0x640, entry: 0x10, count: 100, key: 8, day: 0 };
/// The assisters (`DAT_00b0f574`, `FUN_00742c42`): id, names, the club's
/// number, his assists as the key, the last match's.
const VORLAGEN: List = List { at: 0xb0f574, league: 200, entry: 10, count: 20, key: 7, day: 1 };
/// The scorers' points (`DAT_00b0fd44`, `FUN_00742548`): id, names, the
/// club's number, goals and assists together as the key, then his goals,
/// the last match's, his assists and the last match's.
const SCORER: List = List { at: 0xb0fd44, league: 0xf0, entry: 0xc, count: 20, key: 7, day: 2 };
/// The own goals (`DAT_00b106a4`, `FUN_00742f35`): id, names, the club's
/// number, his own goals as the key.
const EIGENTORE: List = List { at: 0xb106a4, league: 0xa0, entry: 8, count: 20, key: 7, day: 3 };
/// The free kicks (`DAT_00b10ce4`, `FUN_007431cd`): id, names, the club's
/// number, those he took, those he scored as the key, the missed.
const FREISTOSS: List = List { at: 0xb10ce4, league: 200, entry: 10, count: 20, key: 8, day: 4 };
/// The penalties (`DAT_00b114b4`, `FUN_007434df`), laid out as the free
/// kicks.
const ELFMETER: List = List { at: 0xb114b4, league: 200, entry: 10, count: 20, key: 8, day: 5 };
/// The penalty killers (`DAT_00b11c84`, `FUN_00743811`): id, names, the
/// club's number, the big chances he saved as the key, those he let in.
const KILLER: List = List { at: 0xb11c84, league: 200, entry: 10, count: 20, key: 7, day: 6 };
/// The Treter (`DAT_00b1283c`, `FUN_00743dd4`): id, names, the club's
/// number, his league reds, yellow-reds and yellows, ordered by
/// [`card_points`] from the first of them.
const TRETER: List = List { at: 0xb1283c, league: 200, entry: 10, count: 20, key: 7, day: 8 };
/// The clubs' fair play (`DAT_00b12454`, `FUN_00743b29`) keeps no men,
/// only the day it last moved.
const FAIR_DAY: usize = 7;

/// The league slots the lists keep, and so the day's marks
/// (`DAT_01c446ec`, ten bytes).
pub(crate) const SLOTS: usize = 10;

/// Whether the man's lists name him by his nickname alone (R+0x1b4's bit
/// 31, `FUN_006feadd`): the top scorers' and the scorers' lists then keep
/// no first name and the nickname as the last.
const BY_NICKNAME: u32 = 0x8000_0000;

/// A man's figures as the club's copy of him holds them at the update
/// (`FUN_00636638`'s L, saved at R+0x23c and on).
struct Figures {
    id: u16,
    names: [u16; 2],
    shown_names: [u16; 2],
    goals: u8,
    cup_goals: u8,
    kinds: [u8; 5],
    last_goals: u8,
    assists: u8,
    last_assists: u8,
    own_goals: u8,
    penalties: [u8; 2],
    free_kicks: [u8; 2],
    saves: u8,
    conceded: u8,
    /// His league cards of the season: yellows, reds, yellow-reds.
    cards: [u8; 3],
    played: bool,
}

impl Figures {
    fn of(id: u16, p: &Player) -> Self {
        let names = [p.first_name(), p.last_name()];
        Self {
            id,
            names,
            shown_names: if p.shown() & BY_NICKNAME != 0 { [0, p.nickname()] } else { names },
            goals: p.goals()[0],
            cup_goals: p.goals()[1],
            kinds: p.goal_kinds(),
            last_goals: p.last_goals(),
            assists: p.assists(),
            last_assists: p.last_assists(),
            own_goals: p.own_goals(),
            penalties: p.penalties(),
            free_kicks: p.free_kicks(),
            saves: p.saves(),
            conceded: p.conceded(),
            cards: p.league_cards(),
            played: p.match_bits() & PLAYED != 0,
        }
    }
}

/// The match bit (R+0x25b) of a man who played, the one the Treter and
/// the fair play's cards (`FUN_00745e29`) look at.
const PLAYED: u8 = 1;

/// The game walks into a day's matches (`FUN_00710839` → `FUN_007440c8`):
/// every league's lists owe their last match's figures a clearing.
pub(crate) fn arm(records: &mut Records) {
    records.lists_armed = [true; SLOTS];
}

/// One club's men into its league's lists after a league match
/// (`FUN_00741aef`), its squad in its order: the slot's last match
/// figures cleared, if the day has not yet (`FUN_007440de`); each man who
/// scored into the top scorers and the scorers (`FUN_00741bb3`); each man
/// with assists into the assisters and again into the scorers
/// (`FUN_00742c42`); then each man with an own goal, a free-kick goal, a
/// penalty goal or a saved big chance into that list, one list after the
/// other (`FUN_00742f35`, `FUN_007431cd`, `FUN_007434df`, `FUN_00743811`);
/// last each man who played into the Treter and the club's cards of the
/// match into its fair play (`FUN_00743b29`).
pub(crate) fn after_match(records: &mut Records, (nation, level): (u16, u8), team: u16) {
    let Some(slot) = league_of(records, nation, level) else { return };
    let Some(squad) = records.team(nation, team).map(|t| t.players()) else { return };
    let men: Vec<Figures> = squad.iter().filter_map(|&id| records.player(id).map(|p| Figures::of(id, p))).collect();
    let cards = crate::matches::cards(records, nation, team);
    let teams = usize::try_from(league_size(records, nation, level)).unwrap_or(0);
    let club = team as u8;
    let today = records.globals.day() as i16;
    let mut moved = records.globals.lists_moved();
    let armed = records.lists_armed.get_mut(slot).map(std::mem::take).unwrap_or(false);
    let Some(block) = records.block_mut(LISTS) else { return };
    if armed {
        let tor = list(block, &TOR, slot);
        tor.chunks_exact_mut(TOR.entry).for_each(|e| e[9] = 0);
        let vorlagen = list(block, &VORLAGEN, slot);
        vorlagen.chunks_exact_mut(VORLAGEN.entry).for_each(|e| e[8] = 0);
    }
    let mut took = |list: &List| moved[list.day] = today;
    for man in men.iter().filter(|m| m.last_goals != 0) {
        if top_scorer(block, slot, club, man) {
            took(&TOR);
        }
        if scorer(block, slot, club, man) {
            took(&SCORER);
        }
    }
    for man in men.iter().filter(|m| m.assists != 0) {
        if assister(block, slot, club, man) {
            took(&VORLAGEN);
        }
        if scorer(block, slot, club, man) {
            took(&SCORER);
        }
    }
    for man in men.iter().filter(|m| m.own_goals != 0) {
        if own_goal(block, slot, club, man) {
            took(&EIGENTORE);
        }
    }
    for man in men.iter().filter(|m| m.free_kicks[1] != 0) {
        if free_kick(block, slot, club, man) {
            took(&FREISTOSS);
        }
    }
    for man in men.iter().filter(|m| m.penalties[1] != 0) {
        if penalty(block, slot, club, man) {
            took(&ELFMETER);
        }
    }
    for man in men.iter().filter(|m| m.saves != 0) {
        if killer(block, slot, club, man) {
            took(&KILLER);
        }
    }
    for man in men.iter().filter(|m| m.played) {
        if treter(block, slot, club, man) {
            took(&TRETER);
        }
    }
    fair_play(block, slot, club, teams, cards);
    moved[FAIR_DAY] = today;
    records.globals.set_lists_moved(moved);
}

/// A day with a cup match (`FUN_007108d3`'s end, `FUN_005db9a3` →
/// `FUN_007428b2`): every top scorer still in a played league takes his
/// cup goals anew, and the list notes the day.
pub(crate) fn cup_goals(records: &mut Records) {
    let today = records.globals.day() as i16;
    let Some(block) = records.block(LISTS) else { return };
    let mut listed = Vec::new();
    for slot in 0..SLOTS {
        let from = TOR.at - LISTS_AT + slot * TOR.league;
        for k in 0..TOR.count {
            let Some(e) = block.get(from + k * TOR.entry..from + (k + 1) * TOR.entry) else { continue };
            let id = u16::from_le_bytes([e[0], e[1]]);
            if e[6] != 0 && id != 0 {
                listed.push((from + k * TOR.entry, id));
            }
        }
    }
    if listed.is_empty() {
        return;
    }
    let goals: Vec<(usize, u8)> =
        listed.into_iter().map(|(at, id)| (at, records.player(id).map_or(0, |p| p.goals()[1]))).collect();
    let mut moved = records.globals.lists_moved();
    moved[TOR.day] = today;
    records.globals.set_lists_moved(moved);
    if let Some(block) = records.block_mut(LISTS) {
        for (at, cup) in goals {
            block[at + 0xe] = cup;
        }
    }
}

/// The national side's number, whose club keeps no list of its most
/// fielded (`FUN_00633291`).
const NATIONAL_SIDE: u16 = 200;

/// A man leaves a club of a played country (`FUN_005dbeb7`, from every
/// move out: a transfer or a loan, a release, a career's end, an amateur
/// given up): the country's all-time scorers no longer count him among
/// its players (`FUN_005dc3d9`, his first entry by his id at +4), and the
/// club's league and its human's scorers mark him gone ([`mark`],
/// `FUN_007429a0`).
pub(crate) fn left(records: &mut Records, id: u16, (country, number): (u16, u16)) {
    if !records.globals.played(country as i16) {
        return;
    }
    let (at, per_slot, entry) = COUNTRY_SCORERS;
    let from = at + usize::from(records.countries.slot(usize::from(country))) * per_slot;
    if let Some(e) = records
        .block_mut(LISTS)
        .and_then(|b| b.get_mut(from..from + COUNTRY_ENTRIES * entry))
        .and_then(|l| l.chunks_exact_mut(entry).find(|e| u16::from_le_bytes([e[4], e[5]]) == id))
    {
        e[8] = 0;
    }
    mark(records, id, (country, number), false);
}

/// A man joins a club of a played country (`FUN_005dbefc`, after a
/// transfer, a loan or a signing): the club's league and its human's
/// scorers mark him back ([`mark`], `FUN_00742af1`), and so do the human's
/// most fielded (`FUN_007448c5`), the national side keeping none.
pub(crate) fn joined(records: &mut Records, id: u16, (country, number): (u16, u16)) {
    if !records.globals.played(country as i16) {
        return;
    }
    mark(records, id, (country, number), true);
    if let Some(team) = records.team(country, number).filter(|t| t.humans() != [0, 0] && number != NATIONAL_SIDE) {
        let manager = team.human();
        mark_under_manager(records, id, manager, ALL_TIME_MATCHES, true);
    }
}

/// Whether a man still plays in the league of a played country's club
/// (`FUN_007429a0` clearing, `FUN_00742af1` setting): his entry among
/// the top scorers of its slot (`FUN_00677a97`: the main country's by the
/// club's level, unchecked), if he has one, takes the mark and the list
/// notes the day though the mark stood so already; a human club's scorers
/// under its manager mark him alike.
fn mark(records: &mut Records, id: u16, (country, number): (u16, u16), plays: bool) {
    let Some(team) = records.team(country, number) else { return };
    let (level, human, manager) = (team.level(), team.humans() != [0, 0], team.human());
    let slot = if records.globals.main_country() == country as i16 {
        Some(usize::from(level))
    } else {
        league_of(records, country, level)
    };
    let today = records.globals.day() as i16;
    let marked = slot.filter(|&s| s < SLOTS).is_some_and(|slot| {
        let Some(block) = records.block_mut(LISTS) else { return false };
        list(block, &TOR, slot)
            .chunks_exact_mut(TOR.entry)
            .find(|e| u16::from_le_bytes([e[0], e[1]]) == id)
            .map(|e| e[6] = u8::from(plays))
            .is_some()
    });
    if marked {
        let mut moved = records.globals.lists_moved();
        moved[TOR.day] = today;
        records.globals.set_lists_moved(moved);
    }
    if human {
        mark_under_manager(records, id, manager, ALL_TIME_SCORERS, plays);
    }
}

/// One of a human club's lists under its manager (`FUN_00633115`,
/// `FUN_00633291`: the extra of its manager slot, one to four): the
/// first entry of the man's id and birth year (the club's copy's +0xce,
/// which tells a reused id apart) says whether he plays for the club.
fn mark_under_manager(records: &mut Records, id: u16, manager: u8, at: usize, plays: bool) {
    let year = records.player(id).map_or(0, Player::birth_year);
    let Some(extra) = usize::from(manager).checked_sub(1).and_then(|slot| records.extras.get_mut(slot)) else {
        return;
    };
    if let Some(e) = (0..ALL_TIME_ENTRIES)
        .map(|k| at + k * ALL_TIME_ENTRY)
        .find(|&e| extra.get::<u16>(e) == id && extra.get::<u16>(e + 6) == year)
    {
        extra.put::<u16>(e + 8, u16::from(plays));
    }
}

fn list<'a>(block: &'a mut [u8], list: &List, slot: usize) -> &'a mut [u8] {
    let from = list.at - LISTS_AT + slot * list.league;
    &mut block[from..from + list.count * list.entry]
}

/// The top scorers (`FUN_007421bb`): a listed man is rewritten only once
/// his goals changed, and his names and mark stay as they went in.
fn top_scorer(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let key = man.goals;
    place(list(block, &TOR, slot), &TOR, (man.id, u16::from(key)), |e| e[8] != key, |e, new| {
        if new {
            write_names(e, man.shown_names);
            e[6] = 1;
        }
        e[7] = club;
        e[8] = key;
        e[9] = man.last_goals;
        e[0xa] = man.kinds[1];
        e[0xb] = man.kinds[0];
        e[0xc] = man.kinds[3];
        e[0xd] = man.kinds[2];
        e[0xe] = man.cup_goals;
    })
}

/// The scorers' points (`FUN_00742548`): goals and assists weighed as a
/// word, kept as a byte; a listed man is always rewritten.
fn scorer(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let key = u16::from(man.goals) + u16::from(man.assists);
    place(list(block, &SCORER, slot), &SCORER, (man.id, key), |_| true, |e, new| {
        if new {
            write_names(e, man.shown_names);
        }
        e[6] = club;
        e[7] = key as u8;
        e[8] = man.goals;
        e[9] = man.last_goals;
        e[0xa] = man.assists;
        e[0xb] = man.last_assists;
    })
}

/// The assisters (`FUN_00742c42`): a listed man is rewritten only once
/// his assists changed. A new man's last match's assists are not written
/// (0x742e2b on): he keeps those of the entry he pushed down.
fn assister(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let key = man.assists;
    place(list(block, &VORLAGEN, slot), &VORLAGEN, (man.id, u16::from(key)), |e| e[7] != key, |e, new| {
        if new {
            write_names(e, man.names);
        } else {
            e[8] = man.last_assists;
        }
        e[6] = club;
        e[7] = key;
    })
}

/// The own goals (`FUN_00742f35`): a listed man is rewritten only once his
/// own goals changed.
fn own_goal(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let key = man.own_goals;
    place(list(block, &EIGENTORE, slot), &EIGENTORE, (man.id, u16::from(key)), |e| e[7] != key, |e, new| {
        if new {
            write_names(e, man.names);
        }
        e[6] = club;
        e[7] = key;
    })
}

/// The free kicks (`FUN_007431cd`): a listed man is always rewritten.
fn free_kick(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    taken_and_scored(block, &FREISTOSS, slot, club, man, man.free_kicks, |_| true)
}

/// The penalties (`FUN_007434df`): a listed man is rewritten only when the
/// penalties his entry says he took stand apart from his penalty goals
/// among the goals' kinds: 0x74370d compares the man's +0x42 where the
/// field it writes is his +0x4c.
fn penalty(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let goals = man.kinds[0];
    taken_and_scored(block, &ELFMETER, slot, club, man, man.penalties, |e| e[7] != goals)
}

fn taken_and_scored(
    block: &mut [u8],
    of: &List,
    slot: usize,
    club: u8,
    man: &Figures,
    [taken, scored]: [u8; 2],
    rewrite: impl FnOnce(&mut [u8]) -> bool,
) -> bool {
    place(list(block, of, slot), of, (man.id, u16::from(scored)), rewrite, |e, new| {
        if new {
            write_names(e, man.names);
        }
        e[6] = club;
        e[7] = taken;
        e[8] = scored;
        e[9] = taken.wrapping_sub(scored);
    })
}

/// The penalty killers (`FUN_00743811`): a listed man always takes the
/// club, and the rest only once his saves or the goals he let in changed.
fn killer(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let (saves, conceded) = (man.saves, man.conceded);
    let rewrite = |e: &mut [u8]| {
        e[6] = club;
        e[7] != saves || e[8] != conceded
    };
    place(list(block, &KILLER, slot), &KILLER, (man.id, u16::from(saves)), rewrite, |e, new| {
        if new {
            write_names(e, man.names);
            e[6] = club;
        }
        e[7] = saves;
        e[8] = conceded;
    })
}

/// The Treter (`FUN_00743dd4`): every man who played is weighed, so a man
/// without a card goes in too while the list has room for a key of
/// nought; the page shows only those with points. A listed man is always
/// rewritten.
fn treter(block: &mut [u8], slot: usize, club: u8, man: &Figures) -> bool {
    let [yellow, red, yellow_red] = man.cards;
    let key = points(red, yellow_red, yellow);
    place_by(list(block, &TRETER, slot), &TRETER, (man.id, key), card_points, |_| true, |e, new| {
        if new {
            write_names(e, man.names);
        }
        e[6] = club;
        e[7] = red;
        e[8] = yellow_red;
        e[9] = yellow;
    })
}

/// Five a red card, three a yellow-red, one a yellow: the Treter's and
/// the fair play's weight.
fn points(red: u8, yellow_red: u8, yellow: u8) -> u16 {
    u16::from(red) * 5 + u16::from(yellow_red) * 3 + u16::from(yellow)
}

/// A Treter entry's points, from its reds, yellow-reds and yellows.
fn card_points(e: &[u8]) -> u16 {
    points(e[7], e[8], e[9])
}

/// The clubs' fair play (`FUN_00743b29`): the club's row among as many
/// of the league's rows as it has clubs (`FUN_00635a35`) adds the
/// match's reds, yellow-reds and yellows, each a byte that wraps, and
/// moves up past every row with fewer points, a tie staying behind. The
/// season's record for one match goes to a match that reaches it, so on
/// a tie the later club takes it, the record of nought among them.
fn fair_play(block: &mut [u8], slot: usize, club: u8, teams: usize, [yellow, yellow_red, red]: [i16; 3]) {
    let from = FAIR_LIST + slot * FAIR_LEAGUE;
    let rows = &mut block[from..from + FAIR_RECORD];
    let row_points = |rows: &[u8], k: usize| points(rows[k * 4 + 1], rows[k * 4 + 2], rows[k * 4 + 3]);
    for k in 0..teams.min(FAIR_RECORD / 4) {
        if rows[k * 4] != club {
            continue;
        }
        let e = &mut rows[k * 4..k * 4 + 4];
        e[1] = e[1].wrapping_add(red as u8);
        e[2] = e[2].wrapping_add(yellow_red as u8);
        e[3] = e[3].wrapping_add(yellow as u8);
        let own = row_points(rows, k);
        let to = (0..k).rev().take_while(|&j| row_points(rows, j) < own).last().unwrap_or(k);
        rows[to * 4..(k + 1) * 4].rotate_right(4);
    }
    let of_match = i32::from(red) * 5 + i32::from(yellow_red) * 3 + i32::from(yellow);
    let record = &mut block[from + FAIR_RECORD..from + FAIR_LEAGUE];
    if i32::from(i16::from_le_bytes([record[2], record[3]])) <= of_match {
        record[..2].copy_from_slice(&u16::from(club).to_le_bytes());
        record[2..].copy_from_slice(&(of_match as i16).to_le_bytes());
    }
}

fn write_names(e: &mut [u8], [first, last]: [u16; 2]) {
    e[2..4].copy_from_slice(&first.to_le_bytes());
    e[4..6].copy_from_slice(&last.to_le_bytes());
}

/// One man offered to a list (the insert all seven lists share): he is
/// weighed only with a key at least the last entry's, an empty one
/// holding 0, and his place is the first whose key is no more than his,
/// so a tie goes in before the men it ties. A man not listed pushes the
/// rest down from there, the last falling off; a listed one is rewritten
/// where `rewrite` says so, which may write the entry itself, and then
/// moves up to the place, never down. Whether he was weighed, which notes
/// the list's day.
fn place(
    entries: &mut [u8],
    list: &List,
    man: (u16, u16),
    rewrite: impl FnOnce(&mut [u8]) -> bool,
    write: impl FnOnce(&mut [u8], bool),
) -> bool {
    place_by(entries, list, man, |e| u16::from(e[list.key]), rewrite, write)
}

/// [`place`] with an entry's key weighed from more than its one byte.
fn place_by(
    entries: &mut [u8],
    list: &List,
    (id, key): (u16, u16),
    weigh: impl Fn(&[u8]) -> u16,
    rewrite: impl FnOnce(&mut [u8]) -> bool,
    write: impl FnOnce(&mut [u8], bool),
) -> bool {
    let (n, w) = (list.count, list.entry);
    let key_of = |e: &[u8], k: usize| weigh(&e[k * w..(k + 1) * w]);
    if key_of(entries, n - 1) > key {
        return false;
    }
    let at = (0..n).find(|&k| key >= key_of(entries, k)).unwrap_or(n - 1);
    let listed = (0..n).find(|&k| u16::from_le_bytes([entries[k * w], entries[k * w + 1]]) == id);
    match listed {
        None => {
            entries.copy_within(at * w..(n - 1) * w, (at + 1) * w);
            let e = &mut entries[at * w..(at + 1) * w];
            e[..2].copy_from_slice(&id.to_le_bytes());
            write(e, true);
        }
        Some(k) => {
            if rewrite(&mut entries[k * w..(k + 1) * w]) {
                write(&mut entries[k * w..(k + 1) * w], false);
                if at < k {
                    entries[at * w..(k + 1) * w].rotate_right(w);
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u16, key: u8) -> [u8; 10] {
        let mut e = [0u8; 10];
        e[..2].copy_from_slice(&id.to_le_bytes());
        e[7] = key;
        e
    }

    fn ids(entries: &[u8]) -> Vec<(u16, u8)> {
        entries.chunks_exact(10).map(|e| (u16::from_le_bytes([e[0], e[1]]), e[7])).collect()
    }

    #[test]
    fn a_list_places_a_tie_before_the_men_it_ties_and_moves_a_man_only_up() {
        let mut entries: Vec<u8> = [entry(1, 5), entry(2, 3), entry(3, 3), entry(0, 0)].concat();
        let list = List { at: 0, league: 0, entry: 10, count: 4, key: 7, day: 0 };
        let set = |key: u8| move |e: &mut [u8], _new: bool| e[7] = key;
        // A new man tying the second goes in before both of the tie.
        assert!(place(&mut entries, &list, (4, 3), |_| true, set(3)));
        assert_eq!(ids(&entries), [(1, 5), (4, 3), (2, 3), (3, 3)]);
        // The last listed moves up past the men he now ties.
        assert!(place(&mut entries, &list, (3, 5), |_| true, set(5)));
        assert_eq!(ids(&entries), [(3, 5), (1, 5), (4, 3), (2, 3)]);
        // A key under the last entry's is not weighed, nor listed.
        assert!(!place(&mut entries, &list, (9, 2), |_| true, set(2)));
        // A listed man whose key fell back keeps his place.
        assert!(place(&mut entries, &list, (3, 4), |_| true, set(4)));
        assert_eq!(ids(&entries), [(3, 4), (1, 5), (4, 3), (2, 3)]);
    }

    fn man(id: u16) -> Figures {
        Figures {
            id,
            names: [11, 12],
            shown_names: [0, 13],
            goals: 0,
            cup_goals: 0,
            kinds: [0; 5],
            last_goals: 0,
            assists: 0,
            last_assists: 0,
            own_goals: 0,
            penalties: [0; 2],
            free_kicks: [0; 2],
            saves: 0,
            conceded: 0,
            cards: [0; 3],
            played: false,
        }
    }

    #[test]
    fn every_man_who_played_goes_into_the_treter_while_it_has_room() {
        let mut block = vec![0u8; 0x8000];
        assert!(treter(&mut block, 0, 2, &Figures { played: true, ..man(3) }));
        // Two yellows and a yellow-red weigh five and pass the man without.
        assert!(treter(&mut block, 0, 2, &Figures { played: true, cards: [2, 0, 1], ..man(4) }));
        let at = TRETER.at - LISTS_AT;
        assert_eq!(block[at..at + 12], [4, 0, 11, 0, 12, 0, 2, 0, 1, 2, 3, 0]);
    }

    #[test]
    fn a_club_moves_up_the_fair_play_past_fewer_points_and_a_match_reaching_the_record_takes_it() {
        let mut block = vec![0u8; 0x8000];
        let from = FAIR_LIST + 2 * FAIR_LEAGUE;
        block[from..from + 12].copy_from_slice(&[4, 0, 1, 0, 5, 0, 0, 1, 6, 0, 0, 0]);
        // A yellow-red ties the first club's three points: past the
        // second, behind the first.
        fair_play(&mut block, 2, 6, 3, [0, 1, 0]);
        assert_eq!(block[from..from + 12], [4, 0, 1, 0, 6, 0, 1, 0, 5, 0, 0, 1]);
        assert_eq!(block[from + FAIR_RECORD..from + FAIR_LEAGUE], [6, 0, 3, 0]);
        // A row past the league's clubs takes no cards, but its match
        // still weighs for the record.
        fair_play(&mut block, 2, 5, 2, [1, 0, 1]);
        assert_eq!(block[from + 8..from + 12], [5, 0, 0, 1]);
        assert_eq!(block[from + FAIR_RECORD..from + FAIR_LEAGUE], [5, 0, 6, 0]);
    }

    #[test]
    fn a_listed_penalty_killer_takes_his_new_club_and_a_penalty_taker_is_weighed_by_his_penalty_goals() {
        let mut block = vec![0u8; 0x8000];
        let mut keeper = Figures { saves: 2, conceded: 1, ..man(7) };
        assert!(killer(&mut block, 0, 3, &keeper));
        let at = KILLER.at - LISTS_AT;
        assert_eq!(block[at..at + 9], [7, 0, 11, 0, 12, 0, 3, 2, 1]);
        // Unchanged figures leave the entry but for the club.
        assert!(killer(&mut block, 0, 5, &keeper));
        assert_eq!(block[at + 6..at + 9], [5, 2, 1]);
        keeper.conceded = 4;
        assert!(killer(&mut block, 0, 5, &keeper));
        assert_eq!(block[at + 7..at + 9], [2, 4]);

        let mut taker = Figures { penalties: [2, 1], kinds: [1, 0, 0, 0, 0], ..man(9) };
        assert!(penalty(&mut block, 0, 4, &taker));
        let at = ELFMETER.at - LISTS_AT;
        assert_eq!(block[at + 6..at + 10], [4, 2, 1, 1]);
        // His second penalty goal brings his goals' kind to the two he took
        // as his entry holds them, so the entry stays.
        taker.penalties = [3, 2];
        taker.kinds[0] = 2;
        assert!(penalty(&mut block, 0, 4, &taker));
        assert_eq!(block[at + 6..at + 10], [4, 2, 1, 1]);
        taker.penalties = [4, 3];
        taker.kinds[0] = 3;
        assert!(penalty(&mut block, 0, 4, &taker));
        assert_eq!(block[at + 6..at + 10], [4, 4, 3, 1]);
    }

    /// A top scorer of the first league who leaves his club is marked out
    /// of it and back in once he joins a club of it, the list noting the
    /// day each time; a man the list does not hold leaves the day alone.
    #[test]
    fn a_top_scorer_leaving_or_joining_a_club_marks_his_entry_and_the_day() {
        // The kept saves are played game files, not repo fixtures: CI has
        // none.
        let Some(keeps) = std::env::var_os("HOME")
            .map(|home| std::path::PathBuf::from(home).join(".local/share/anstoss-3.1/saves-kept"))
            .filter(|k| k.exists())
        else {
            eprintln!("no kept saves at $HOME/.local/share/anstoss-3.1/saves-kept");
            return;
        };
        let save = a3_files::an3::Save::read(&keeps.join("S2late.an3")).expect("S2late among the kept saves");
        let mut records = Records::from_save(save).unwrap();
        let main = records.globals.main_country() as u16;
        let at = TOR.at - LISTS_AT;
        let block = records.block(LISTS).unwrap()[at..at + TOR.count * TOR.entry].to_vec();
        let (k, id, club) = block
            .chunks_exact(TOR.entry)
            .enumerate()
            .map(|(k, e)| (k, u16::from_le_bytes([e[0], e[1]])))
            .find_map(|(k, id)| {
                let [country, number] = records.player(id)?.club();
                let club = (u16::from(country), u16::from(number));
                (club.0 == main && records.team(club.0, club.1)?.level() == 0).then_some((k, id, club))
            })
            .expect("a first league's top scorer at a club of it");
        let mark_of = |records: &Records| records.block(LISTS).unwrap()[at + k * TOR.entry + 6];
        assert_eq!(mark_of(&records), 1);
        records.globals.set_lists_moved([-1; 9]);
        let today = records.globals.day() as i16;
        left(&mut records, 0x7fff, club);
        assert_eq!(records.globals.lists_moved()[TOR.day], -1);
        left(&mut records, id, club);
        assert_eq!(mark_of(&records), 0);
        assert_eq!(records.globals.lists_moved(), [today, -1, -1, -1, -1, -1, -1, -1, -1]);
        records.globals.set_lists_moved([-1; 9]);
        joined(&mut records, id, club);
        assert_eq!(mark_of(&records), 1);
        assert_eq!(records.globals.lists_moved()[TOR.day], today);
    }
}
