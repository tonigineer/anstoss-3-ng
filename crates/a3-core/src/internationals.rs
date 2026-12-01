//! The nations' international dates: the national teams play their
//! booked matches on the weekday's 3 and 6 (`FUN_006bd980`).
//!
//! The original walks the day of the hub at state 4: after the youth
//! leagues (`FUN_0062a959`) and just before the day of the world
//! (`FUN_006504b6`). The replica plays its youth leagues after the
//! day's matches, so this lands where the world's day is.
//!
//! What a nation owes is booked every Monday from the international
//! calendar (`FUN_006bd31f` writes 1 or 2 per nation into the table at
//! `DAT_001ba06d0`, one for a four-day call, two for a seven-day one);
//! a new game of the replica books it as the week's calls come, and here
//! the counters run down, one per date played.
//!
//! The original plays over the nation's cached player handles; the
//! fields it reads were copied off the player's record when the cache
//! loaded it (`FUN_00636638`): strength at handle +0x2, the main
//! position at +0x3, and the cap counter at +0x61 — which the cache
//! writes back to the record's +0x266 when the player is released,
//! caps and all. What it decides per player: one under his nation's
//! strength byte (`DAT_00ae6223`) is skipped a third of the times, the
//! rest earn a cap, and their position rolls for a goal — the goals go
//! straight into the record (`FUN_00704a1c`, +0x214). The original
//! keeps the squad tables of its roster beside (`FUN_005dc461`): no
//! draw, no copy into the save, so the replica books none of it.

use crate::random::Random;
use crate::records::Records;
use crate::season_odds::{
    NATIONAL_COUNT, NATIONAL_SQUAD, NATIONAL_TEAMS, NATION_STRENGTH, NATIONS,
};

/// How many international dates each nation still owes this week
/// (`DAT_001ba06d0`, an i16 per nation).
const GATES: &str = "0x1ba06d0";

/// The day's internationals, if the weekday is a 3 or a 6
/// (`FUN_006bd980` over the nations 1..=0x74).
pub fn play_day(records: &mut Records, today: i32, random: &mut Random) {
    let weekday = today.rem_euclid(7);
    if weekday != 3 && weekday != 6 {
        return;
    }
    let Some(gates) = records.block(GATES) else { return };
    let booked: Vec<usize> = (1..NATIONS)
        .filter(|&n| i16::from_le_bytes([gates[2 * n], gates[2 * n + 1]]) > 0)
        .collect();
    for nation in booked {
        let standard = records.countries.get::<u8>(NATION_STRENGTH + nation);
        // The squad the national side travels with: the ids its record
        // lists, in order (`FUN_00635f76` loads them for the original).
        let squad: Vec<(u16, u8, u8)> = records
            .block(&format!("{NATIONAL_TEAMS:#x}[{nation}]"))
            .map_or(Vec::new(), |b| {
                let count =
                    i16::from_le_bytes([b[NATIONAL_COUNT], b[NATIONAL_COUNT + 1]]).max(0) as usize;
                (0..count)
                    .filter_map(|k| b.get(NATIONAL_SQUAD + 2 * k..NATIONAL_SQUAD + 2 * k + 2))
                    .map(|w| u16::from_le_bytes([w[0], w[1]]))
                    .filter_map(|id| {
                        // A handle the cache would not have for a player
                        // the records do not keep.
                        records.player(id).map(|p| (id, p.strength(), p.positions()[0]))
                    })
                    .collect()
            });
        let turns: Vec<(u16, u16, bool)> = squad
            .iter()
            .map(|&(id, strength, position)| {
                let (goals, played) = turn(standard, strength, position, random);
                (id, goals, played)
            })
            .collect();
        for (id, goals, played) in turns {
            let Some(p) = records.player_mut(id) else { continue };
            if !played {
                // The skipped stay whole: no cap, no goal, no table.
                continue;
            }
            // The cap of anyone who stood on the pitch, the goals of
            // those who found the net; both wrap as their byte and word.
            p.set_kind_12_matches(p.kind_12_matches().wrapping_add(1));
            if goals > 0 {
                p.set_international_goals(p.international_goals().wrapping_add(goals));
            }
        }
        // One date less, played or not — the original decrements after
        // its player loop and only for a nation that owed one.
        if let Some(gates) = records.block_mut(GATES) {
            let owed = i16::from_le_bytes([gates[2 * nation], gates[2 * nation + 1]]);
            gates[2 * nation..2 * nation + 2].copy_from_slice(&(owed - 1).to_le_bytes());
        }
    }
}

/// The international calendar's kinds on the week's Wednesday
/// (`FUN_00629d80` on `DAT_00b5cbd6 + 3`): the World Cup's qualifiers and
/// the nations' friendlies.
const QUALIFIERS: u32 = 0x0800_0000;
const FRIENDLIES: u32 = 0x0400_0000;
/// The human coaches of nations (`DAT_00b5d17a`, `FUN_006b990d`): four
/// entries of eight bytes, the nation's byte and the team, 200 a
/// national side.
const HUMAN_NATIONS: usize = 0xb5d17a;
const HUMAN_NATION_ENTRY: usize = 8;
const NATIONAL_SIDE: i16 = 200;
/// The country kind whose nations call in one of two friendly weeks
/// (`DAT_00ae61ae` 2).
const KIND_FOREIGN: u8 = 2;
/// A nation's call: by the qualifiers or a human (`& 3` 1), or of its
/// own (9, or 10 for the long one).
const CALLED: u16 = 9;
/// The qualifiers' six groups (the save block `0x1ba07c0`, whose data
/// starts at 0x1ba07e0), 0xda bytes each: the count of nations, their
/// words, and from +0x9e each matchday's three pairings of indices.
const QUALIFIER_GROUPS: u32 = 0x1ba07c0;
const GROUP: usize = 0xda;

/// The qualifiers' matchday a calendar entry names: its slot, five on in
/// odd years (`FUN_0067d772` on `entry & 0x3f` and `DAT_00b5cbca`).
fn qualifier_matchday(records: &Records, entry: u32) -> usize {
    usize::from(entry as u16 & 0x3f) + usize::from(records.globals.start_year() % 2) * 5
}

/// A matchday's pairings of the qualifiers, group by group and in each
/// its three in order (`FUN_006b8149` on `0x1ba07e0 + group × 0xda`): the
/// pairing's two indices (+0x9e + matchday × 6 + k × 2 and the byte
/// behind) both under the group's count, their nations the words at
/// +2 + index × 2. The group, the pairing's place and the two nations.
fn qualifier_pairings(records: &Records, matchday: usize) -> Vec<(usize, usize, i16, i16)> {
    group_pairings(records, 0..6, 3, matchday)
}

/// The pairings of a matchday in the groups of the block `0x1ba07c0`
/// numbered `groups`, `per_day` of them a group (`FUN_006b8149`).
fn group_pairings(
    records: &Records,
    groups: std::ops::Range<usize>,
    per_day: usize,
    matchday: usize,
) -> Vec<(usize, usize, i16, i16)> {
    let blocks = records.block(&format!("{QUALIFIER_GROUPS:#x}")).map(<[u8]>::to_vec).unwrap_or_default();
    let word = |b: &[u8], at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    let mut pairings = Vec::new();
    for group in groups {
        let Some(g) = blocks.get(group * GROUP..(group + 1) * GROUP) else { break };
        let count = word(g, 0);
        for k in 0..per_day {
            let at = 0x9e + matchday * 6 + k * 2;
            let (Some(&home), Some(&away)) = (g.get(at), g.get(at + 1)) else { continue };
            if i16::from(home) >= count || i16::from(away) >= count {
                continue;
            }
            pairings.push((group, k, word(g, 2 + 2 * usize::from(home)), word(g, 2 + 2 * usize::from(away))));
        }
    }
    pairings
}

/// The day's qualifiers as the match list holds them (`FUN_0062a325`
/// with the World Cup's qualifiers on row 0 of the calendar,
/// `FUN_0067d891`): each pairing of the matchday a match of the two
/// national sides (club 200), the home nation's ground at +0x28 with
/// club nought at +0x2a, its kind `0x08000000 + group × 0x1e + matchday
/// × 3 + k` and its stage nought. Nothing is drawn; any other day lists
/// none here.
pub fn qualifiers_row(records: &Records, calendar: &crate::calendar::Calendar, day: usize) -> Vec<crate::sim::Match> {
    let entry = calendar.entry(0, day);
    if entry & 0x7f00_0000 != QUALIFIERS {
        return Vec::new();
    }
    let matchday = qualifier_matchday(records, entry);
    qualifier_pairings(records, matchday)
        .into_iter()
        .map(|(group, k, home, away)| {
            let mut m = crate::sim::Match::default();
            m.ids = [home as u8 as u16, NATIONAL_SIDE as u16, away as u8 as u16, NATIONAL_SIDE as u16];
            m.home_nation = home as u8;
            m.home_id = 0;
            m.kind = QUALIFIERS + (group * 0x1e + matchday * 3 + k) as u32;
            m.stage = 0;
            m
        })
        .collect()
}

/// The tournament's days on row 0 of the calendar, the low six bits
/// the matchday: three of the groups, then the knockout rounds.
pub(crate) const TOURNAMENT: u32 = 0x0200_0000;
/// The tournament's groups follow the qualifiers' six in the block
/// (`0x1ba0cfc`), eight in a world cup's year and four else, each with
/// two pairings a matchday.
const TOURNAMENT_GROUPS: usize = 6;
const GROUP_MATCHDAYS: u32 = 3;
/// The tournament's grounds, their numbers from 200 on (+0x2a), and the
/// four of them a group's matchday draws.
const GROUNDS: usize = 12;
const GROUND_BASE: u16 = 200;
const GROUNDS_DRAWN: usize = 4;
/// The tournaments' hosts by year (`DAT_00ae6298[(year % 100) / 2]`).
const HOSTS_AT: usize = 0xae6298;

/// A tournament's day as the match list holds it (`FUN_0062a325` with
/// the tournament on row 0 of the calendar, `FUN_0067dde0`), only in a
/// year one is played (`FUN_0067bbed`, the start year odd). A group's
/// matchday first draws four of the twelve grounds apart
/// (`FUN_00675698(4, 12)`, 0x675722) and keeps the rest in their order;
/// then each group, eight in a world cup's year (`FUN_0067bb89`) and four
/// else, lists its two pairings of the day (`FUN_006b8149` on `0x1ba0cfc
/// + group × 0xda`) as matches of the two national sides (club 200),
/// their kind `0x02000000 + matchday × 2 + group × 8 + k` and their stage
/// one. A match a human's nation plays (`FUN_00677428`) takes the first
/// drawn ground, any other its group's among those kept (+0x2a, 200 on);
/// in a world cup's year next year's host (`DAT_00ae6298[((year + 1) %
/// 100) / 2]`) stands at +0x28. A knockout day lists its round's ties
/// ([`knockout_row`]) without a draw.
pub fn tournament_row(
    records: &Records,
    calendar: &crate::calendar::Calendar,
    day: usize,
    random: &mut Random,
) -> Vec<crate::sim::Match> {
    let entry = calendar.entry(0, day);
    let year = i32::from(records.globals.start_year());
    let matchday = entry & 0x3f;
    if entry & 0x7f00_0000 != TOURNAMENT || year % 2 != 1 {
        return Vec::new();
    }
    let world_cup = matches!(year % 4, 0 | 1);
    let next_host = records.countries.get::<u8>(HOSTS_AT + usize::try_from((year + 1) % 100 / 2).unwrap_or(0));
    if matchday >= GROUP_MATCHDAYS {
        return knockout_row(records, matchday, world_cup, next_host);
    }
    let drawn = crate::cup_draw::choose(GROUNDS_DRAWN, GROUNDS, random);
    let kept: Vec<usize> = (0..GROUNDS).filter(|g| !drawn.contains(g)).collect();
    let groups = if world_cup { 8 } else { 4 };
    let host = if world_cup { next_host } else { 0 };
    group_pairings(records, TOURNAMENT_GROUPS..TOURNAMENT_GROUPS + groups, 2, matchday as usize)
        .into_iter()
        .map(|(group, k, home, away)| {
            let group = group - TOURNAMENT_GROUPS;
            let human = |n: i16| crate::statistics::is_human(records, n as u8, NATIONAL_SIDE);
            let ground = if human(home) || human(away) { drawn[0] } else { kept[group] };
            let mut m = crate::sim::Match::default();
            m.ids = [home as u8 as u16, NATIONAL_SIDE as u16, away as u8 as u16, NATIONAL_SIDE as u16];
            m.home_nation = host;
            m.home_id = GROUND_BASE + ground as u16;
            m.kind = TOURNAMENT + matchday * 2 + (group * 8 + k) as u32;
            m.stage = 1;
            m
        })
        .collect()
}

/// The tournament's knockout ties after its groups in the block
/// (`0x1ba13cc`), fourteen bytes each, the home side's four bytes (the
/// nation's byte, the team's word at +2) and the visitor's.
const KNOCKOUT_TIES: usize = 0x1ba13cc - 0x1ba07e0;
const KNOCKOUT_TIE: usize = 0xe;
/// A knockout tie's kind, the tie's number added: its 0x80000 decides.
pub(crate) const KNOCKOUT: u32 = 0x0208_0000;
/// The knockout days by their matchday from three (`FUN_0067dde0`): the
/// first tie and how many, the ground's number less the tie's (+0x2a)
/// and the stage (+0x26) — the last sixteen, only in a world cup's year,
/// then the quarter-finals, semi-finals and final.
const KNOCKOUT_DAYS: [(usize, usize, u16, i16); 4] = [(0, 8, 200, 4), (8, 4, 0xc6, 5), (12, 2, 0xc5, 6), (14, 1, 0xc5, 7)];

/// A tournament's knockout day as the match list holds it
/// (`FUN_0067dde0` on a matchday from three): its round's ties copied
/// from the block as they stand (their eight bytes the two sides),
/// next year's host at +0x28 whatever the tournament, the tie's ground
/// at +0x2a, the kind [`KNOCKOUT`] + the tie and the round's stage. The
/// last sixteen's day lists nothing outside a world cup's year
/// (`FUN_0067bb89`).
fn knockout_row(records: &Records, matchday: u32, world_cup: bool, host: u8) -> Vec<crate::sim::Match> {
    let Some(&(first, count, ground, stage)) = KNOCKOUT_DAYS.get(matchday as usize - GROUP_MATCHDAYS as usize) else {
        return Vec::new();
    };
    if first == 0 && !world_cup {
        return Vec::new();
    }
    let block = records.block(&format!("{QUALIFIER_GROUPS:#x}")).unwrap_or_default();
    let word = |b: &[u8], at: usize| b.get(at..at + 2).map_or(0, |w| u16::from_le_bytes([w[0], w[1]]));
    (first..first + count)
        .map(|tie| {
            let at = KNOCKOUT_TIES + tie * KNOCKOUT_TIE;
            let t = block.get(at..at + 8).unwrap_or(&[0; 8]);
            let mut m = crate::sim::Match::default();
            m.ids = [u16::from(t[0]), word(t, 2), u16::from(t[4]), word(t, 6)];
            m.home_nation = host;
            m.home_id = ground + tie as u16;
            m.kind = KNOCKOUT + tie as u32;
            m.stage = stage;
            m
        })
        .collect()
}

/// The nations' calls of the week (`FUN_006bd31f`, the week's turn of
/// `FUN_006da3a9` state 1 on a day that is a multiple of seven, last in
/// its block): with friendlies on Wednesday each human's nation and his
/// booked opponent for the date are called, every other nation of the
/// eight-club countries one in two times, the rest by their odds
/// (`0x8a5770`); in a week without qualifiers or friendlies one in three
/// times, on an even day of February to April or August to November,
/// each nation outside the table at `0x89e0b8` by twice its odds, its
/// call nine or ten. The qualifiers' week calls without a draw (the
/// groups' pairings, `FUN_006b8149`), which is not built. As its call
/// comes each nation names its squad anew (`select_squad`,
/// `FUN_006bc85c`), and it is that squad whose men stand away from their
/// clubs for the window the call names (`call_in`); the calls are
/// returned, by nation. The humans' event 0xab (`FUN_006b91af`) is not
/// built.
pub fn week_calls(records: &mut Records, data: &crate::data::Data, random: &mut Random) -> Vec<(u8, u16)> {
    let globals = &records.globals;
    let day = i32::from(globals.day());
    if day % 7 != 0 {
        return Vec::new();
    }
    let mut calls = [0u16; NATIONS];
    let wednesday = (i32::from(globals.week_start()) + 3).max(0) as usize;
    let entry = data.calendar.entry(0, wednesday);
    let odds = |n: usize| u32::from(data.rules.national_odds.get(n).copied().unwrap_or(0));
    match entry & 0x7f00_0000 {
        QUALIFIERS => {
            // The qualifiers' matchday of the week: the calendar's slot,
            // five on in odd years (`FUN_0067d772`). Each of the six groups
            // (`0x1ba07e0 + group × 0xda`) names its three pairings of that
            // day (`FUN_006b8149`); both sides are called, the long way when
            // no human's nation plays. Every other country of the world
            // with clubs (`DAT_00ae61ae`) is called the long way too.
            let matchday = qualifier_matchday(records, entry);
            for (_, _, home, away) in qualifier_pairings(records, matchday) {
                let home = home.clamp(0, NATIONS as i16 - 1) as usize;
                let away = away.clamp(0, NATIONS as i16 - 1) as usize;
                let human = |n: usize| crate::statistics::is_human(records, n as u8, NATIONAL_SIDE);
                let call = if !human(home) && !human(away) { CALLED } else { 1 };
                calls[home] = call;
                calls[away] = call;
            }
            for nation in 1..0x75 {
                if calls[nation] == 0 && records.countries.kind(nation) != 0 {
                    calls[nation] = CALLED;
                }
            }
        }
        FRIENDLIES => {
            let slot = (entry & 0x3f) as usize;
            for k in 0..4 {
                let at = HUMAN_NATIONS + k * HUMAN_NATION_ENTRY;
                let nation = usize::from(globals.get::<u8>(at));
                if nation == 0 || globals.get::<i16>(at + 2) != NATIONAL_SIDE {
                    continue;
                }
                calls[nation] = 1;
                let booked = crate::national::friendly_booked(records, nation as i16);
                if let Some(pick) = booked.get(slot).filter(|p| p.land() != 0) {
                    calls[usize::from(pick.land()).min(NATIONS - 1)] = 1;
                }
            }
            for nation in 1..0x75 {
                if calls[nation] != 0 {
                    continue;
                }
                let called = if records.countries.kind(nation) == KIND_FOREIGN {
                    random.below(2) != 0
                } else {
                    random.below(odds(nation)) == 0
                };
                if called {
                    calls[nation] = CALLED;
                }
            }
        }
        _ => {
            let month = globals.date()[1];
            if random.below(3) == 0 && day % 2 == 0 && ((2..=4).contains(&month) || (8..=11).contains(&month)) {
                for nation in 1..0x75 {
                    let european = data.rules.pitch.european.get(nation).copied().unwrap_or(false);
                    if !european && random.below(odds(nation) << 1) == 0 {
                        calls[nation] = random.below(2) as u16 + CALLED;
                    }
                }
            }
        }
    }
    let called: Vec<(u8, u16)> = (1..0x75)
        .filter(|&n| calls[n] != 0 && !crate::statistics::is_human(records, n as u8, NATIONAL_SIDE))
        .map(|n| (n as u8, calls[n]))
        .collect();
    let men = club_men(records);
    for &(nation, call) in &called {
        // A call by the qualifiers or a human holds a man four days, a
        // nation's own seven when it is the long kind (`& 8`)
        // (`FUN_006bd31f`'s `(call & 3) == 1 ? 4 : 7`, `call & 8 != 0`).
        let days = if call & 3 == 1 { 4 } else { 7 };
        // The nation first names its squad anew, and it is that squad the
        // call holds away from the clubs (`FUN_006bc85c(nation, 0)`).
        select_squad(records, usize::from(nation), &men, Naming::Call);
        call_in(records, usize::from(nation), days, call & 8 != 0);
    }
    called
}

/// Every club's men once, in the order the nation's lists take them: by
/// country, the clubs in their order, the men in the club's list
/// (`FUN_006bc1e5`).
pub(crate) fn club_men(records: &Records) -> Vec<u16> {
    let mut men: Vec<u16> = Vec::new();
    for country in 1..0x75u16 {
        let count = records.countries.team_count(usize::from(country)).max(0) as u16;
        for number in 0..count {
            let Some(index) = records.team_index(country, number) else {
                continue;
            };
            men.extend_from_slice(&records.teams[index].players());
        }
    }
    men
}

/// How a nation names its squad from its lists (`FUN_006bc906`'s second
/// argument): for a call, a man more than a week hurt stays at home and
/// a position takes past its least until the squad has its total so far;
/// for the tournament, a man under 22 days hurt goes and each position
/// takes its least alone.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Naming {
    Call,
    Tournament,
}

/// The nation's rated lists a call names its squad from, kept in the
/// save at `0xa81678`: eleven lists of `0x56` bytes by the main position,
/// each a count then places four bytes wide — the id and his rating
/// (`FUN_006bc85c` rebuilds them, `FUN_006bc906` names the squad).
const POOL: usize = 0xa81678;
/// A place of a list, a list of the table, the table's bytes, and its
/// lists over the positions 0 to 10.
const POOL_ENTRY: usize = 4;
const POOL_LIST: usize = 0x56;
const POOL_BYTES: usize = 0x3b2;
const POOL_LISTS: usize = 0x3b2 / 0x56;
/// The most a position's list keeps (`FUN_006bb8b9`'s cap, 0x13).
const POOL_MOST: usize = 0x13;
/// What a call names by position (`FUN_006bc906`'s tables at `0x8a5740`
/// and `0x8a574c`, one byte per position): the least it takes from the
/// position's list, and the least named over the positions so far — the
/// two sum to the 22 a squad holds, so the least of one position is the
/// most the next positions may leave it.
const QUOTA_LESS: [u8; 11] = [0, 3, 2, 4, 2, 1, 1, 1, 1, 3, 4];
const QUOTA_TOTAL: [u8; 11] = [0, 3, 5, 9, 11, 12, 13, 14, 15, 18, 22];
/// A man no nation may name: bit 1 of his ending career and of the byte
/// beside it (`NO_NATIONAL`, the handle's +0xb3 and +0xb6).
const NO_NATIONAL: u8 = 2;
/// The call-up's mark: a two in the reason's low half, the club's byte
/// +0x26b, above `FUN_006fe907`'s four-bit reason.
const CALLED_AWAY: u8 = 2;

/// The nation's squad named anew (`FUN_006bc85c` with the `naming`,
/// then `FUN_006bc906`): its lists of rated men are built
/// from the men already listed, ten to the good, and from every man of
/// that nation at every club — one under the bar of either flag is out,
/// as is every man on a long absence; a man between his 24th and his
/// 31st year is three to the good. The squad then empties and fills from
/// those lists, best first by position, a man of no long absence and fit
/// enough for the [`Naming`], until each position has what it names; the
/// 22 a squad may hold close the list.  Nothing is drawn between the men.
pub(crate) fn select_squad(records: &mut Records, nation: usize, men: &[u16], naming: Naming) {
    let mut pool = vec![Vec::new(); POOL_LISTS];
    let today = records
        .globals
        .date_of(i16::try_from(records.globals.day()).unwrap_or(0));
    // The men the nation's lists held at all, rated from its record
    // again and ten to the good for standing in them (`FUN_006bc747`).
    let listed: Vec<u16> = records
        .block(&format!("{POOL:#x}[{nation}]"))
        .map_or(Vec::new(), |b| {
            (1..=10usize)
                .flat_map(|position| {
                    let at = position * POOL_LIST;
                    let Some(w) = b.get(at..at + 2) else { return Vec::new() };
                    let count = i16::from_le_bytes([w[0], w[1]]).max(0) as usize;
                    (0..count.min(POOL_MOST))
                        .filter_map(|k| b.get(at + 2 + k * POOL_ENTRY..at + 4 + k * POOL_ENTRY))
                        .map(|w| u16::from_le_bytes([w[0], w[1]]))
                        .filter(|&id| id != 0)
                        .collect()
                })
                .collect()
        });
    for id in listed {
        let Some(p) = records.player(id) else { continue };
        if barred(p, nation) {
            continue;
        }
        let rating = i32::from(p.strength()) * 10 + crate::statistics::form_today(p) + 10;
        offer(&mut pool, p, id, rating);
    }
    // and every other man of the nation the clubs hold, in the order the
    // original walks them (`FUN_006bc1e5`)
    for &id in men {
        let Some(p) = records.player(id) else { continue };
        if barred(p, nation) || crate::load::days_to(&records.globals, p.long_to()) != 0 {
            continue;
        }
        let mut rating = i32::from(p.strength()) * 10 + crate::statistics::form_today(p);
        let age = today.map_or(0, |d| crate::statistics::age_on(p, d));
        if 0x17 < age && age < 0x1f {
            rating += 3;
        }
        offer(&mut pool, p, id, rating);
    }
    write_pool(records, nation, &pool);
    // The squad emptied and named from the lists (`FUN_006bc906`): the
    // fit of each position's best, until the position has its least and,
    // for a call, the squad its total.
    let mut squad: Vec<u16> = Vec::new();
    let mut named = 0usize;
    for position in 1..=10usize {
        let mut from_list = 0usize;
        for k in 0..pool[position].len() {
            let id = pool[position][k].0;
            let fit = records.player(id).is_some_and(|p| {
                let hurt = crate::load::days_to(&records.globals, p.injured_to());
                crate::load::days_to(&records.globals, p.long_to()) == 0
                    && match naming {
                        Naming::Call => hurt <= 7,
                        Naming::Tournament => hurt < 0x16,
                    }
            });
            if !fit {
                continue;
            }
            crate::national::call_up(&mut squad, records, id);
            named += 1;
            from_list += 1;
            if (naming == Naming::Tournament || named >= usize::from(QUOTA_TOTAL[position]))
                && from_list >= usize::from(QUOTA_LESS[position])
            {
                break;
            }
        }
    }
    crate::national::set_squad(records, nation as i16, &squad);
}

/// Whether a man stands outside a nation's lists: either flag's bit 1,
/// or he is not of that nation.
fn barred(p: &crate::records::Player, nation: usize) -> bool {
    usize::from(p.nation()) != nation
        || p.retiring() & NO_NATIONAL != 0
        || p.picks() & NO_NATIONAL != 0
}

/// One man offered to his position's list (`FUN_006bb8b9`): a man already
/// in it stays as he is; else he lands before every man as little rated
/// as he, and the list keeps its nineteen best.
fn offer(pool: &mut [Vec<(u16, i32)>], p: &crate::records::Player, id: u16, rating: i32) {
    let position = usize::from(p.positions()[0]);
    let Some(list) = pool.get_mut(position) else { return };
    if list.iter().any(|&(other, _)| other == id) {
        return;
    }
    let at = list.iter().position(|&(_, held)| held <= rating).unwrap_or(list.len());
    if at >= POOL_MOST {
        return;
    }
    list.insert(at, (id, rating));
    list.truncate(POOL_MOST);
}

/// The lists written back whole over the save's table, as the original
/// copies its rebuilt one over the old (`FUN_006bc85c`): the table
/// cleared, then each position its count and its places.
fn write_pool(records: &mut Records, nation: usize, pool: &[Vec<(u16, i32)>]) {
    let Some(table) = records.block_mut(&format!("{POOL:#x}[{nation}]")) else {
        return;
    };
    let room = table.len().min(POOL_BYTES);
    table[..room].fill(0);
    for (position, list) in pool.iter().enumerate() {
        let at = position * POOL_LIST;
        if at + 2 > room {
            break;
        }
        table[at..at + 2].copy_from_slice(&(list.len() as i16).to_le_bytes());
        for (k, &(id, rating)) in list.iter().enumerate() {
            let place = at + 2 + k * POOL_ENTRY;
            if place + POOL_ENTRY > room {
                break;
            }
            table[place..place + 2].copy_from_slice(&id.to_le_bytes());
            table[place + 2..place + 4].copy_from_slice(&(rating as i16).to_le_bytes());
        }
    }
}

/// The call-up of one nation (`FUN_006bcc34` → `FUN_006bcb10` over the
/// nation's squad, no draw between the men): every man its squad lists
/// stands away from his club for `days` (`news::send_away`'s setter,
/// `FUN_006fe907`'s rule that a trip already longer than this one is
/// left alone), and the long kind books the nation's dates in the table
/// at `0x1ba06d0` — one for four days, two for seven. The nation's table
/// of the clubs its men stand at (`+0x20`) and the morale bump a human's
/// own country takes from its internationals (`f_2c4`) are not built.
fn call_in(records: &mut Records, nation: usize, days: i32, long: bool) {
    let squad: Vec<u16> = records
        .block(&format!("{NATIONAL_TEAMS:#x}[{nation}]"))
        .map_or(Vec::new(), |b| {
            let count =
                i16::from_le_bytes([b[NATIONAL_COUNT], b[NATIONAL_COUNT + 1]]).max(0) as usize;
            (0..count)
                .filter_map(|k| b.get(NATIONAL_SQUAD + 2 * k..NATIONAL_SQUAD + 2 * k + 2))
                .map(|w| u16::from_le_bytes([w[0], w[1]]))
                .collect()
        });
    let to = crate::medical::date_in(&records.globals, days);
    for id in squad {
        let Some(p) = records.player(id) else { continue };
        if crate::load::days_to(&records.globals, p.away_to()) > days {
            continue;
        }
        let Some(p) = records.player_mut(id) else { continue };
        p.set_away_to(to);
        p.set_away_kind(p.away_kind() & 0xf0 | CALLED_AWAY);
    }
    if long {
        if let Some(gates) = records.block_mut(GATES) {
            let booked = u16::from(days > 5) + 1;
            gates[2 * nation..2 * nation + 2].copy_from_slice(&booked.to_le_bytes());
        }
    }
}

/// One international's turn for one selected player (`FUN_006bd980`'s
/// body over a handle): under his nation's standard a three skips him
/// whole; else he earns the cap, and his main position rolls the ten
/// for a goal — a centre-forward under a two for one to three, under a
/// seven for one, the other outfield above the half line under a two
/// for one, a keeper never, the rest under no other than zero.
/// Answers the goals he scored and whether he stood on the pitch at all
/// — the skipped earn neither cap nor goal.
fn turn(standard: u8, strength: u8, position: u8, random: &mut Random) -> (u16, bool) {
    if strength < standard && random.below(3) == 0 {
        return (0, false);
    }
    let goals = match position {
        10 => {
            let roll = random.below(10);
            if roll < 2 {
                random.below(3) as u16 + 1
            } else if roll < 7 {
                1
            } else {
                0
            }
        }
        p if p >= 6 => u16::from(random.below(10) < 2),
        1 => 0,
        _ => u16::from(random.below(10) == 0),
    };
    (goals, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tournament's first group day (342) as the original's week end
    /// of day 336 lists it: four of the twelve grounds drawn apart (4, 2,
    /// 5 and 9 from the seed the trace had there), then the groups' two
    /// pairings each, no human's nation among them, so each group plays
    /// on its own among the grounds kept; a knockout day draws nothing.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_tournament_group_day_draws_four_grounds() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle season dump among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/season/day-336.an3");
        if !path.exists() {
            eprintln!("no oracle season dump of day 336 among the saves");
            return;
        }
        let records = Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap();
        let data = crate::data::Data::load(&std::path::PathBuf::from(game)).unwrap();
        assert_eq!(data.calendar.entry(0, 342), TOURNAMENT);
        let seed = (1..).map(|s| Random::from_state(s, 7)).find(|r| {
            let mut r = r.clone();
            [4, 2, 5, 9].iter().all(|&g| r.below(12) == g)
        });
        let Some(mut random) = seed else { unreachable!() };
        let mut copy = random.clone();
        let row = tournament_row(&records, &data.calendar, 342, &mut random);
        (0..4).for_each(|_| { copy.below(12); });
        assert_eq!(random.below(1000), copy.below(1000));
        let groups = row.len() / 2;
        assert!(groups == 4 || groups == 8, "{} matches", row.len());
        let kept = [0u16, 1, 3, 6, 7, 8, 10, 11];
        for (n, m) in row.iter().enumerate() {
            assert_eq!(m.kind, TOURNAMENT + (n / 2 * 8 + n % 2) as u32);
            assert_eq!((m.ids[1], m.ids[3], m.stage), (200, 200, 1));
            assert_eq!(m.home_id, 200 + kept[n / 2]);
        }
        let mut copy = random.clone();
        assert_eq!(tournament_row(&records, &data.calendar, 353, &mut random).len(), 8);
        assert_eq!(random.below(1000), copy.below(1000));
    }

    /// The world cup's last sixteen (day 353) as the original lists and
    /// books it: from the dump of day 350, the groups closed, the day's
    /// row is the eight ties as the block holds them, at the grounds 200
    /// on, the stage four, next year's host at +0x28; each tie booked with
    /// the score and extra time the dump of day 354 holds comes out as
    /// the original wrote it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_last_sixteen_play_their_ties() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle season dump among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let run = std::path::PathBuf::from(oracle).join("runs/season");
        let (before, after) = (run.join("day-350.an3"), run.join("day-354.an3"));
        if !before.exists() || !after.exists() {
            eprintln!("no oracle season dumps of days 350 and 354 among the saves");
            return;
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&before).unwrap()).unwrap();
        let played = Records::from_save(a3_files::an3::Save::read(&after).unwrap()).unwrap();
        let data = crate::data::Data::load(&std::path::PathBuf::from(game)).unwrap();
        assert_eq!(data.calendar.entry(0, 353) & 0x7f00_003f, TOURNAMENT + 3);
        let mut random = Random::from_state(7, 7);
        let row = tournament_row(&records, &data.calendar, 353, &mut random);
        assert_eq!(random.below(1000), Random::from_state(7, 7).below(1000));
        let name = format!("{QUALIFIER_GROUPS:#x}");
        let ties = |r: &Records| r.block(&name).unwrap()[KNOCKOUT_TIES..KNOCKOUT_TIES + 8 * KNOCKOUT_TIE].to_vec();
        let (listed, booked) = (ties(&records), ties(&played));
        let host = records.countries.get::<u8>(HOSTS_AT + usize::from((records.globals.start_year() + 1) % 100 / 2));
        assert_eq!(row.len(), 8);
        for (k, m) in row.iter().enumerate() {
            let t = &listed[k * KNOCKOUT_TIE..];
            assert_eq!(m.ids, [u16::from(t[0]), 200, u16::from(t[4]), 200], "tie {k}");
            assert_ne!(t[0], 0, "tie {k}");
            assert_eq!((m.kind, m.home_id, m.stage, m.home_nation), (KNOCKOUT + k as u32, 200 + k as u16, 4, host));
            let result = &booked[k * KNOCKOUT_TIE..(k + 1) * KNOCKOUT_TIE];
            let mut m = m.clone();
            m.goals = [i16::from(result[8]), i16::from(result[9])];
            m.flags = result[0xc] & 0xc0;
            crate::national::book_knockout(&mut records, &m);
        }
        assert_eq!(ties(&records), booked);
    }

    /// Save A's week starting on day 70, a Wednesday of no international
    /// kind: the nations' calls cost one third's roll, which here calls
    /// nobody; on day 71, no multiple of seven, nothing is drawn.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn an_ordinary_week_calls_on_a_third() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        assert_eq!(data.calendar.entry(0, 73) & 0x7f00_0000 & (QUALIFIERS | FRIENDLIES), 0);
        records.globals.set_day(70);
        records.globals.set_week_start(70);
        let seed = (1..).map(|s| Random::from_state(s, 7)).find(|r| r.clone().below(3) != 0).unwrap();
        let (mut random, mut copy) = (seed.clone(), seed);
        assert!(week_calls(&mut records, &data, &mut random).is_empty());
        copy.below(3);
        assert_eq!(random.below(1000), copy.below(1000));
        records.globals.set_day(71);
        let mut copy = random.clone();
        assert!(week_calls(&mut records, &data, &mut random).is_empty());
        assert_eq!(random.below(1000), copy.below(1000));
    }

    /// A qualifiers' week calls without a draw: the nations of the groups'
    /// pairings and every other country with clubs, all for four days,
    /// and their squads stand away from their clubs.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_qualifiers_week_calls_the_groups_and_the_rest() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let wednesday = (3..365).find(|&d| data.calendar.entry(0, d) & 0x7f00_0000 == QUALIFIERS).unwrap();
        records.globals.set_day(140);
        records.globals.set_week_start((wednesday - 3) as _);
        let mut random = Random::from_state(7, 7);
        let mut copy = random.clone();
        let called = week_calls(&mut records, &data, &mut random);
        assert_eq!(random.below(1000), copy.below(1000));
        assert!(called.len() > 10);
        assert!(called.iter().all(|&(n, call)| call & 3 == 1 && records.countries.kind(n.into()) != 0 || call == 1));
        let away = records.teams.iter().flat_map(|t| t.players()).filter(|&id| {
            records.player(id).is_some_and(|p| p.away_kind() & 0xf == CALLED_AWAY && crate::load::days_to(&records.globals, p.away_to()) == 4)
        });
        assert!(away.count() > 100);
    }

    /// A qualifiers' day lists the groups' pairings as the nations'
    /// matches, and the walk reckons each one's gate at the home nation's
    /// ground: one throw under twenty a match for the visitors' share,
    /// the home side the rest, and the pitch of a played nation's first
    /// club wears once for every game on it; then the kick-off over the
    /// national club objects draws its press windows and tactics, and the
    /// sixth loop enters the men the blocks list, and then the row plays
    /// its minutes.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_qualifiers_day_reckons_each_gate_at_the_home_ground() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let wednesday = (3..365).find(|&d| data.calendar.entry(0, d) & 0x7f00_0000 == QUALIFIERS).unwrap();
        records.globals.set_day(wednesday as _);
        // the same save untouched by the walk, for the copy's minutes
        let mut twin = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        twin.globals.set_day(wednesday as _);
        let listed = qualifiers_row(&records, &data.calendar, wednesday);
        assert!(listed.len() > 6, "{} pairings", listed.len());
        assert!(listed.iter().all(|m| m.ids[1] == 200 && m.ids[3] == 200 && m.home_nation as u16 == m.ids[0] && m.home_id == 0));
        assert!(listed.iter().all(|m| m.kind & 0x7f00_0000 == QUALIFIERS));
        assert!(qualifiers_row(&records, &data.calendar, wednesday + 1).is_empty());
        let wear = |records: &Records, nation: u8| {
            crate::stadium::subs(records, nation, 0).map_or(0, |subs| subs.iter().map(|s| u32::from(s.0[0x68])).sum::<u32>())
        };
        let homes: Vec<u8> = listed.iter().map(|m| m.home_nation).collect();
        let worn_before: Vec<u32> = homes.iter().map(|&n| wear(&records, n)).collect();
        let sizes: Vec<i32> = listed.iter().map(|m| crate::crowd::ground_size(&records, (m.home_nation, 0))).collect();
        let mut random = Random::from_state(7, 7);
        let mut copy = random.clone();
        let (row, ..) = crate::matches::walk_day(&mut records, &data, wednesday, &[], Vec::new(), &mut random);
        assert_eq!(row.len(), listed.len());
        for (m, size) in row.iter().zip(&sizes) {
            let visitors = (size / 100) * (10 + copy.below(20) as i32);
            assert_eq!(m.fans, [size - visitors, visitors]);
        }
        // then the kick-off over the national club objects: the press
        // windows and three throws a side for the computer's tactics
        // over the save as the fourth loop left it, before the minutes
        // booked the nations' men
        let mut laid = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        laid.globals.set_day(wednesday as _);
        for m in &listed {
            for which in 0..2 {
                crate::national::line_up_computer(&mut laid, &data, m.ids[which * 2] as i16);
            }
        }
        let mut again = listed.clone();
        crate::sim::kick_off_nations(&mut again, &mut laid, &data, &mut copy);
        // and the sixth loop: the men entered from the blocks, a throw a
        // listed man, the half's added time, then the celebrity's tip
        crate::sim::ready_row(&mut again, &mut laid, &data, &mut copy);
        let _tip = crate::sim::celebrity_tip(&again, &laid, &mut copy);
        // and the minutes: the walk up to the tip on the untouched twin
        // draws what the copy drew, and the minutes after it the rest
        let mut early = Random::from_state(7, 7);
        let mut walked = qualifiers_row(&twin, &data.calendar, wednesday);
        crate::sim::pre_match(&mut walked, Some(&mut twin), &mut early);
        crate::sim::crowd_row(&mut walked, &mut twin, &data, &mut early);
        for m in &walked {
            for which in 0..2 {
                crate::national::line_up_computer(&mut twin, &data, m.ids[which * 2] as i16);
            }
        }
        crate::sim::kick_off_nations(&mut walked, &mut twin, &data, &mut early);
        crate::sim::ready_row(&mut walked, &mut twin, &data, &mut early);
        let _tip = crate::sim::celebrity_tip(&walked, &twin, &mut early);
        assert!(early == copy, "nothing drawn but the visitors' shares, the kick-off and the men up to the tip");
        crate::sim::play_matches(&mut walked, true, Some(&mut twin), None, Some(&data), &mut early);
        assert!(random == early, "then the minutes, the nations' row walked as the clubs' rows are");
        assert_eq!(row.iter().map(|m| m.goals).collect::<Vec<_>>(), walked.iter().map(|m| m.goals).collect::<Vec<_>>());
        for m in &again {
            for which in 0..2 {
                let team = crate::national::team(&laid, m.ids[which * 2] as i16).unwrap();
                assert_eq!(m.sides[which].entries[..11], team.lineup()[..], "nation {}", m.ids[which * 2]);
            }
        }
        assert!(again.iter().all(|m| m.sides.iter().all(|s| s.entries[0] != 0 && s.parts[0] > 0)));
        assert!(again.iter().all(|m| m.sides.iter().all(|s| s.talk_max == 3)));
        assert!(again.iter().any(|m| m.sides.iter().any(|s| s.tilt != 0)), "the computer's tilt laid over the sides");
        assert!(sizes.iter().any(|&s| s > 0));
        assert!(homes.iter().any(|&n| crate::stadium::subs(&records, n, 0).is_some()), "a played nation at home");
        for (k, &nation) in homes.iter().enumerate() {
            let games = homes.iter().filter(|&&n| n == nation).count() as u32;
            if crate::stadium::subs(&records, nation, 0).is_some() {
                assert_eq!(wear(&records, nation), worn_before[k] + games, "nation {nation}");
            }
        }
    }

    /// A qualifiers' day resets the nations' squads at their kick-off as
    /// a club's: a man cautioned in his club's last match stands
    /// uncautioned for the international (and so for his club's next
    /// match), and the match's end writes what it left on him — the
    /// eleven started, the rest no minutes.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_qualifiers_day_clears_the_nations_men_of_their_club_cautions() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let wednesday = (3..365).find(|&d| data.calendar.entry(0, d) & 0x7f00_0000 == QUALIFIERS).unwrap();
        records.globals.set_day(wednesday as _);
        let listed = qualifiers_row(&records, &data.calendar, wednesday);
        let nation = listed[0].ids[0] as i16;
        let squad = crate::national::team(&records, nation).unwrap().players();
        assert!(squad.len() > 11, "{} men", squad.len());
        for &id in &squad {
            let p = records.player_mut(id).unwrap();
            p.set_match_bits(8 | 1);
            p.set_minutes(77);
        }
        let mut row = listed.clone();
        sim_kick_off(&mut row, &mut records, &data);
        for &id in &squad {
            let p = records.player(id).unwrap();
            assert_eq!(p.match_bits() & 8, 0, "man {id} cautioned at the kick-off");
            assert_eq!(p.minutes(), 0, "man {id}");
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        records.globals.set_day(wednesday as _);
        for &id in &squad {
            records.player_mut(id).unwrap().set_match_bits(8 | 1);
        }
        let (row, ..) = crate::matches::walk_day(&mut records, &data, wednesday, &[], Vec::new(), &mut Random::from_state(7, 7));
        let m = &row[0];
        let eleven = crate::national::team(&records, nation).unwrap().lineup();
        for &id in &squad {
            let p = records.player(id).unwrap();
            if !m.sides[0].booked.contains(&id) {
                assert_eq!(p.match_bits() & 8, 0, "man {id} still cautioned");
            }
            if eleven.contains(&id) {
                assert_ne!(p.match_bits() & 3, 0, "man {id} of the eleven");
            } else if p.match_bits() & 3 == 0 {
                assert_eq!(p.minutes(), 0, "man {id} never on");
            }
        }
    }

    /// The fourth loop marks a computer nation's men with their nation's
    /// ban, which the store-back keeps: a man serving his club's
    /// suspension plays the international unsuspended and comes back
    /// free of it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_qualifiers_day_lifts_the_club_suspensions_of_the_nations_men() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(a3_files::an3::Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let wednesday = (3..365).find(|&d| data.calendar.entry(0, d) & 0x7f00_0000 == QUALIFIERS).unwrap();
        records.globals.set_day(wednesday as _);
        let listed = qualifiers_row(&records, &data.calendar, wednesday);
        let nation = listed[0].ids[0] as i16;
        assert!(!crate::opponent::played_nations(&records).contains(&(nation as u16)));
        let squad = crate::national::team(&records, nation).unwrap().players();
        for &id in &squad {
            records.player_mut(id).unwrap().set_suspension(1);
        }
        crate::matches::walk_day(&mut records, &data, wednesday, &[], Vec::new(), &mut Random::from_state(7, 7));
        for &id in &squad {
            let p = records.player(id).unwrap();
            let ban = crate::national::national_ban(&records, p.nation(), id);
            assert_eq!(p.suspension(), ban, "man {id}");
            if ban == 0 {
                assert_ne!(p.match_bits() & 0x80, 0, "man {id} kicked off suspended");
            }
        }
    }

    /// The qualifiers' row up to its kick-off as `walk_day` walks it.
    fn sim_kick_off(row: &mut [crate::sim::Match], records: &mut Records, data: &crate::data::Data) {
        let mut random = Random::from_state(7, 7);
        crate::sim::pre_match(row, Some(records), &mut random);
        crate::sim::crowd_row(row, records, data, &mut random);
        for m in row.iter() {
            for which in 0..2 {
                crate::national::line_up_computer(records, data, m.ids[which * 2] as i16);
            }
        }
        crate::sim::kick_off_nations(row, records, data, &mut random);
    }

    /// Under his nation's standard a player is skipped a third of the
    /// times, and a skip costs the ten he would have rolled; the ones
    /// who play roll a ten for their one in ten.
    #[test]
    fn the_weak_are_skipped_a_third_of_the_times() {
        let mut random = Random::from_state(20261105, 1);
        let mut copy = random.clone();
        let mut skipped = 0;
        for _ in 0..300 {
            let (goals, played) = turn(9, 5, 4, &mut random);
            if copy.below(3) == 0 {
                skipped += 1;
                assert_eq!((goals, played), (0, false), "the skip rolls nothing else");
            } else {
                assert_eq!(goals, u16::from(copy.below(10) == 0));
            }
        }
        assert!((60..140).contains(&skipped), "a third of 300, saw {skipped}");
        assert!(random == copy, "one three, and a ten for those who play");
    }

    /// A centre-forward at full standing: the ten under a two answers
    /// a three for one to three goals, the ten under a seven one goal,
    /// and the rest none.
    #[test]
    fn a_striker_rolls_the_ten_for_one_to_three() {
        let mut random = Random::from_state(20261105, 2);
        let mut copy = random.clone();
        let mut tallied = [0; 4];
        for _ in 0..300 {
            let (goals, played) = turn(0, 0, 10, &mut random);
            assert!(played, "no standing under it, no three");
            let roll = copy.below(10);
            let scored = if roll < 2 {
                copy.below(3) as u16 + 1
            } else if roll < 7 {
                1
            } else {
                0
            };
            assert_eq!(goals, scored);
            tallied[goals as usize] += 1;
        }
        assert!(tallied.iter().all(|&t| t > 0), "one to three and none: {tallied:?}");
        assert!(random == copy, "the three comes only under a two");
    }

    /// The keeper rolls nothing all night, the wing beyond the half
    /// line one ten; both still stand and earn the cap.
    #[test]
    fn keepers_roll_nothing_and_the_wing_one_ten() {
        let mut random = Random::from_state(20261105, 3);
        let mut copy = random.clone();
        for _ in 0..50 {
            assert_eq!(turn(0, 0, 1, &mut random), (0, true), "a keeper, no ten");
            let (goals, played) = turn(0, 0, 8, &mut random);
            assert_eq!(goals, u16::from(copy.below(10) < 2));
            assert!(played);
        }
        assert!(random == copy, "fifty tens, not more");
    }

    /// A date on a saved game: its squad read from the record, walked
    /// in order — the counter runs down, the caps of all who stand and
    /// the goals of those who score land in the players, and the
    /// weekday outside 3 and 6 moves nothing.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_saved_date_walks_its_squad_in_its_order() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records =
            Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        // Every saved game owes nothing; the counter is booked by hand
        // for the first nation that travels with a squad.
        let squad_of = |r: &Records, n: usize| -> Vec<(u16, u8, u8)> {
            r.block(&format!("{NATIONAL_TEAMS:#x}[{n}]")).map_or(Vec::new(), |b| {
                let count = i16::from_le_bytes([b[NATIONAL_COUNT], b[NATIONAL_COUNT + 1]]).max(0)
                    as usize;
                (0..count)
                    .filter_map(|k| b.get(NATIONAL_SQUAD + 2 * k..NATIONAL_SQUAD + 2 * k + 2))
                    .map(|w| u16::from_le_bytes([w[0], w[1]]))
                    .filter_map(|id| r.player(id).map(|p| (id, p.strength(), p.positions()[0])))
                    .collect()
            })
        };
        let nation = (1..NATIONS).find(|&n| !squad_of(&records, n).is_empty()).unwrap();
        let standard = records.countries.get::<u8>(NATION_STRENGTH + nation);
        let squad = squad_of(&records, nation);
        records.block_mut(GATES).unwrap()[2 * nation..2 * nation + 2]
            .copy_from_slice(&1i16.to_le_bytes());
        // A weekday that does not play leaves all of it alone.
        let mut idle = Random::new(7);
        let untouched = idle.clone();
        play_day(&mut records, 67, &mut idle);
        assert!(idle == untouched, "the 4th weekday rolls nothing");
        assert_eq!(i16::from_le_bytes(read_gate(&records, nation)), 1, "still owed");
        // The date itself, 66th day: draw for draw the walk's own.
        let mut random = Random::new(7);
        let mut copy = random.clone();
        let expected: Vec<(u16, u16, bool)> = squad
            .iter()
            .map(|&(id, strength, position)| {
                let (goals, played) = turn(standard, strength, position, &mut copy);
                (id, goals, played)
            })
            .collect();
        let before: Vec<(u16, u8, u16)> = squad
            .iter()
            .map(|&(id, _, _)| {
                let p = records.player(id).unwrap();
                (id, p.kind_12_matches(), p.international_goals())
            })
            .collect();
        play_day(&mut records, 66, &mut random);
        assert!(random == copy, "the squad's turns, draw for draw");
        assert_eq!(i16::from_le_bytes(read_gate(&records, nation)), 0, "the date played");
        for (b, e) in before.iter().zip(&expected) {
            let (id, caps, scored) = (b.0, b.1, b.2);
            let (played, goals) = (e.2, e.1);
            let p = records.player(id).unwrap();
            assert_eq!(p.kind_12_matches(), caps.wrapping_add(u8::from(played)), "player {id}");
            assert_eq!(p.international_goals(), scored.wrapping_add(goals), "player {id}");
        }
    }

    fn read_gate(r: &Records, n: usize) -> [u8; 2] {
        let g = r.block(GATES).unwrap();
        [g[2 * n], g[2 * n + 1]]
    }
}
