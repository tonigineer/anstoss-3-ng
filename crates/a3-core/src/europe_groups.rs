//! The Champions League's two group stages: drawn on the results page of
//! a European day (`FUN_0062dfa3`, after the day's games), their games
//! played by [`crate::europe_day::play_day`], their tables rebuilt from
//! the played games on every group day.
//!
//! On the qualifiers' return day (code `& 0xff000000` = 0xd0000000, id 1)
//! the first stage is drawn (the object's vtable +8, `FUN_0041bf88`): the
//! qualifiers' winners join the sixteen seeds (`FUN_00422a7c` into the
//! entrants' +0x52), their losers go to the UEFA cup's first round
//! (`FUN_00419ecf`, the entrants' +0x3fa), the 32 ordered by how many of
//! their country are among them (the most first, a country's clubs
//! together, countries by number), cut into four pots of eight and each
//! pot spread over the eight groups in a drawn order (`FUN_00675630`).
//! On the first stage's last return day (id 7) the second is drawn
//! (vtable +0xc with 1, `FUN_0041c6a9`): the eight groups' first and
//! second, each of the four groups taking one of groups 1 and 5's four,
//! one of 2 and 6's, of 3 and 7's and of 4 and 8's, each in a drawn
//! order; the eight thirds go to the UEFA cup's third round
//! (`FUN_00419e09`, the entrants' +0x292).
//!
//! A group of four plays three matchdays of two games and their returns
//! (the exe's table at 0x8772d4): the first stage's pairings from +0xf48's
//! (16) on, its returns 48 later, the second's from +0xf4c's (112) on,
//! its returns 24 later; matchday r's games of group g at r·16 + 2g (r·8
//! in the second).
//!
//! The first stage's draw gives each drawn club of a played country
//! 1.8 Mio TV money and its country a ranking point (`FUN_0041bf88`'s
//! tail, `FUN_00423f47`). Left to the cups' other parts: the clubs'
//! histories there (`FUN_00640c11`) and the results page itself; the
//! knock-out rounds' draws are [`crate::europe_rounds`].

use crate::europe_entry::{CHAMPIONS, ENTRANTS};
use crate::opponent::PAIRING;
use crate::random::Random;
use crate::records::Records;

/// The day codes' kinds (`FUN_0062dfa3`): a European day, and one that
/// is a return day as well.
const EUROPEAN: u32 = 0x5000_0000;
const KIND: u32 = 0x7f00_0000;
const EUROPEAN_RETURN: u32 = 0xd000_0000;
const KIND_RETURN: u32 = 0xff00_0000;
/// The return days' ids that draw: the first stage, the second.
const DRAW_FIRST: u32 = 1;
const DRAW_SECOND: u32 = 7;

/// The object's block (the object's +0x20 on): the groups, 0x30 a group
/// of four ids 0xc apart; the tables, 0x50 a group of four rows of 0x14.
const GROUPS_FIRST: usize = 0x922;
const GROUPS_SECOND: usize = 0xaa2;
const GROUP: usize = 0x30;
const GROUP_SLOT: usize = 0xc;
const TABLES_FIRST: usize = 0xb62;
const TABLES_SECOND: usize = 0xde2;
const TABLE: usize = 0x50;
const ROW: usize = 0x14;
/// The first group-1 and group-2 pairings (+0xf48, +0xf4c).
const FIRST_GAME: usize = 0xf28;
const SECOND_GAME: usize = 0xf2c;
/// The points for a win at home and away, and the word whose 0x80 gives
/// one more for over three goals (+0xf64, +0xf66, +0xf68, `FUN_0041beca`).
const WIN_HOME: usize = 0xf44;
const WIN_AWAY: usize = 0xf46;
const RULES: usize = 0xf48;
const GOAL_BONUS: u16 = 0x80;
const GOAL_BONUS_ABOVE: u8 = 3;
/// A pairing's first game played (+0xc).
const PLAYED: u8 = 0x20;

/// The entrants' lists (the block from the object's +0x20): the seeds
/// and the qualifiers' winners behind them, the qualifiers' losers for
/// the UEFA cup and its count, the group thirds and theirs.
const SEEDS: usize = 0x12;
const WINNERS: usize = 0x52;
const DRAWN: usize = 32;
const LOSERS: usize = 0x3fa;
const LOSERS_COUNT: usize = 0x0c;
const THIRDS: usize = 0x292;
const THIRDS_COUNT: usize = 0x0a;
/// The countries `FUN_0041bf88` counts (1 … 0x74).
const COUNTRIES: usize = 0x75;
/// What a drawn club takes (`DAT_00a3b330` + `DAT_00a3b334`) into its
/// TV money (club +0x244), and the bonus it clears (club +0x4cc).
const GROUP_MONEY: i32 = 1_800_000;
const TELEVISION: usize = 0x244 + crate::finances::CLUB_TO_TEAM;
const CUP_BONUS: usize = 0x4cc + crate::finances::CLUB_TO_TEAM;

/// A group's three matchdays of two games, each the pair of slots the
/// first at home (0x8772d4).
const SCHEDULE: [[(usize, usize); 2]; 3] = [[(0, 3), (1, 2)], [(2, 0), (3, 1)], [(0, 1), (2, 3)]];

/// The stage counter's values after the draws (`DAT_00b5d164`).
const STAGE_FIRST: i16 = 1;
const STAGE_SECOND: i16 = 2;

/// A stage: its groups, tables, how many groups, its first game and how
/// far its returns lie behind.
#[derive(Clone, Copy)]
struct Stage {
    groups: usize,
    tables: usize,
    count: usize,
    first: usize,
    returns: usize,
}

const FIRST: Stage = Stage { groups: GROUPS_FIRST, tables: TABLES_FIRST, count: 8, first: FIRST_GAME, returns: 0x30 };
const SECOND: Stage = Stage { groups: GROUPS_SECOND, tables: TABLES_SECOND, count: 4, first: SECOND_GAME, returns: 0x18 };

fn word(b: &[u8], at: usize) -> i16 {
    b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
}

fn put_word(b: &mut [u8], at: usize, v: i16) {
    if let Some(w) = b.get_mut(at..at + 2) {
        w.copy_from_slice(&v.to_le_bytes());
    }
}

fn long(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4)
        .and_then(|w| usize::try_from(i32::from_le_bytes(w.try_into().ok()?)).ok())
        .unwrap_or(0)
}

fn id(b: &[u8], at: usize) -> [u8; 4] {
    b.get(at..at + 4).and_then(|s| s.try_into().ok()).unwrap_or([0; 4])
}

fn put_id(b: &mut [u8], at: usize, v: [u8; 4]) {
    if let Some(s) = b.get_mut(at..at + 4) {
        s.copy_from_slice(&v);
    }
}

/// A club put behind an entrants' list, its country and number only
/// (`FUN_00419ecf`, `FUN_00419e09`).
fn append(e: &mut [u8], list: usize, count: usize, side: [u8; 4]) {
    let n = word(e, count).max(0) as usize;
    if let Some(c) = e.get_mut(list + 4 * n) {
        *c = side[0];
    }
    put_word(e, list + 4 * n + 2, i16::from_le_bytes([side[2], side[3]]));
    put_word(e, count, n as i16 + 1);
}

/// What the results page of a European day does to the groups
/// (`FUN_0062dfa3`): the group days rebuild their stage's tables, the
/// qualifiers' and the first stage's last return days draw the next.
pub fn results_day(records: &mut Records, code: u32, random: &mut Random) {
    if code & KIND != EUROPEAN {
        return;
    }
    let id = code & 0x3f;
    match id {
        2..=7 => tables(records, FIRST),
        8..=0xd => tables(records, SECOND),
        _ => {}
    }
    if code & KIND_RETURN == EUROPEAN_RETURN {
        match id {
            DRAW_FIRST => draw_first(records, random),
            DRAW_SECOND => draw_second(records, random),
            _ => {}
        }
    }
}

/// The second stage's tables rebuilt (`FUN_0041d7f8`).
pub(crate) fn rank_second(records: &mut Records) {
    tables(records, SECOND);
}

/// A stage's tables rebuilt from its played games and sorted
/// (`FUN_0041d6c1`, `FUN_0041d7f8`): every group's four in their slots'
/// order, each row (i16s) the club's number and country, nought, its
/// games, points, goals for and against, wins, draws and defeats
/// (`FUN_0041d931`), then the game's bubble sort (`FUN_0072b9b9` with
/// `FUN_0072bc49`).
fn tables(records: &mut Records, stage: Stage) {
    let Some(b) = records.block_mut(CHAMPIONS) else { return };
    let first = long(b, stage.first);
    let games = 2 * stage.returns;
    let (home_win, away_win) = (word(b, WIN_HOME), word(b, WIN_AWAY));
    let bonus = word(b, RULES) as u16 & GOAL_BONUS != 0;
    for g in 0..stage.count {
        let mut rows = [[0i16; 10]; 4];
        for (slot, row) in rows.iter_mut().enumerate() {
            let side = id(b, stage.groups + g * GROUP + slot * GROUP_SLOT);
            row[0] = i16::from_le_bytes([side[2], side[3]]);
            row[1] = i16::from(side[0]);
            for k in first..first + games {
                let at = k * PAIRING;
                if b.get(at + 0xc).is_none_or(|f| f & PLAYED == 0) {
                    continue;
                }
                let (home, away) = (id(b, at), id(b, at + 4));
                let is = |s: [u8; 4]| i16::from_le_bytes([s[2], s[3]]) == row[0] && i16::from(s[0]) == row[1];
                let (own, theirs, win) = if is(home) {
                    (b[at + 8], b[at + 9], home_win)
                } else if is(away) {
                    (b[at + 9], b[at + 8], away_win)
                } else {
                    continue;
                };
                match own.cmp(&theirs) {
                    std::cmp::Ordering::Greater => {
                        row[7] += 1;
                        row[4] += win;
                    }
                    std::cmp::Ordering::Equal => {
                        row[8] += 1;
                        row[4] += 1;
                    }
                    std::cmp::Ordering::Less => row[9] += 1,
                }
                row[3] += 1;
                row[5] += i16::from(own);
                row[6] += i16::from(theirs);
                if bonus && own > GOAL_BONUS_ABOVE {
                    row[4] += 1;
                }
            }
        }
        let below = |a: &[i16; 10], b: &[i16; 10]| (a[4], a[5] - a[6], a[5], a[3]) < (b[4], b[5] - b[6], b[5], b[3]);
        let mut swapped = true;
        while swapped {
            swapped = false;
            for i in 1..4 {
                if below(&rows[i - 1], &rows[i]) {
                    rows.swap(i - 1, i);
                    swapped = true;
                }
            }
        }
        for (slot, row) in rows.iter().enumerate() {
            for (n, v) in row.iter().enumerate() {
                put_word(b, stage.tables + g * TABLE + slot * ROW + 2 * n, *v);
            }
        }
    }
}

/// A stage's games written from its groups (`FUN_0041bf88`,
/// `FUN_0041c6a9(1)`): matchday r's two games of each group, then their
/// returns with the sides turned.
fn schedule(b: &mut [u8], stage: Stage) {
    let mut at = long(b, stage.first);
    for day in SCHEDULE {
        for g in 0..stage.count {
            for (home, away) in day {
                let side = |b: &[u8], s: usize| id(b, stage.groups + g * GROUP + s * GROUP_SLOT);
                let (h, a) = (side(b, home), side(b, away));
                put_id(b, at * PAIRING, h);
                put_id(b, at * PAIRING + 4, a);
                put_id(b, (at + stage.returns) * PAIRING, a);
                put_id(b, (at + stage.returns) * PAIRING + 4, h);
                at += 1;
            }
        }
    }
}

/// The first group stage drawn (`FUN_0041bf88`).
fn draw_first(records: &mut Records, random: &mut Random) {
    let (Some(cl), Some(mut entrants)) = (records.block(CHAMPIONS).map(<[u8]>::to_vec), records.block(ENTRANTS).map(<[u8]>::to_vec))
    else {
        return;
    };
    let mut losers = Vec::new();
    for k in 0..long(&cl, FIRST_GAME) {
        let tie = &cl[k * PAIRING..(k + 1) * PAIRING];
        let (winner, loser) = if tie[0xd] == 0 { (0, 4) } else { (4, 0) };
        put_id(&mut entrants, WINNERS + 4 * k, id(tie, winner));
        let loser = id(tie, loser);
        append(&mut entrants, LOSERS, LOSERS_COUNT, loser);
        losers.push(loser);
    }
    let drawn: Vec<[u8; 4]> = (0..DRAWN).map(|k| id(&entrants, SEEDS + 4 * k)).collect();
    let mut counts = [0i16; COUNTRIES + 0x100];
    for d in &drawn {
        counts[usize::from(d[0])] += 1;
    }
    let most = counts.iter().copied().max().unwrap_or(0);
    let mut sorted = Vec::with_capacity(DRAWN);
    for n in (1..=most).rev() {
        for c in 1..COUNTRIES {
            if counts[c] == n {
                sorted.extend(drawn.iter().filter(|d| usize::from(d[0]) == c));
                counts[c] = 0;
            }
        }
    }
    sorted.resize(DRAWN, [0; 4]);
    let Some(b) = records.block_mut(CHAMPIONS) else { return };
    for pot in 0..4 {
        let order = crate::cup_draw::order(8, random);
        for g in 0..8 {
            put_id(b, FIRST.groups + g * GROUP + pot * GROUP_SLOT, sorted[order[g] + pot * 8]);
        }
    }
    schedule(b, FIRST);
    if let Some(e) = records.block_mut(ENTRANTS) {
        e.copy_from_slice(&entrants);
    }
    for l in losers {
        crate::europe_entry::clear_drawn(records, l[0], i16::from_le_bytes([l[2], l[3]]));
    }
    // Each drawn club of a played country (`FUN_00676c03`) takes the
    // stage's starting money and its country a ranking point; the bonus
    // at club +0x4cc is cleared.
    let groups = records.block(CHAMPIONS).map(<[u8]>::to_vec).unwrap_or_default();
    for g in 0..8 {
        for slot in 0..4 {
            let side = id(&groups, FIRST.groups + g * GROUP + slot * GROUP_SLOT);
            if !records.globals.played(i16::from(side[0])) {
                continue;
            }
            let number = u16::try_from(i16::from_le_bytes([side[2], side[3]])).ok();
            let Some(t) = number.and_then(|n| records.team_mut(u16::from(side[0]), n)) else { continue };
            t.put::<i32>(TELEVISION, t.get::<i32>(TELEVISION).wrapping_add(GROUP_MONEY));
            t.put::<i32>(CUP_BONUS, 0);
            crate::europe_entry::country_points(records, side[0], 1);
        }
    }
    tables(records, FIRST);
    records.globals.set_europe_stage(STAGE_FIRST);
}

/// The second group stage drawn (`FUN_0041c6a9(1)`).
fn draw_second(records: &mut Records, random: &mut Random) {
    tables(records, FIRST);
    let Some(b) = records.block(CHAMPIONS).map(<[u8]>::to_vec) else { return };
    let row = |g: usize, place: usize| -> [u8; 4] {
        let at = TABLES_FIRST + g * TABLE + place * ROW;
        let [n0, n1] = word(&b, at).to_le_bytes();
        [b[at + 2], 0, n0, n1]
    };
    // Pot p: the first and second of groups p and p + 4.
    let pots: Vec<[[u8; 4]; 4]> = (0..4).map(|p| [row(p, 0), row(p, 1), row(p + 4, 0), row(p + 4, 1)]).collect();
    let orders: Vec<Vec<usize>> = (0..4).map(|_| crate::cup_draw::order(4, random)).collect();
    let thirds: Vec<[u8; 4]> = (0..8).map(|g| row(g, 2)).collect();
    let Some(b) = records.block_mut(CHAMPIONS) else { return };
    for g in 0..4 {
        for pot in 0..4 {
            put_id(b, SECOND.groups + g * GROUP + pot * GROUP_SLOT, pots[pot][orders[pot][g]]);
        }
    }
    schedule(b, SECOND);
    if let Some(e) = records.block_mut(ENTRANTS) {
        for t in thirds {
            append(e, THIRDS, THIRDS_COUNT, t);
        }
    }
    tables(records, SECOND);
    records.globals.set_europe_stage(STAGE_SECOND);
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    fn keeps() -> Option<std::path::PathBuf> {
        let keeps = std::path::PathBuf::from(std::env::var_os("HOME")?).join(".local/share/anstoss-3.1/saves-kept");
        keeps.exists().then_some(keeps)
    }

    fn kept(name: &str) -> Option<Records> {
        Records::from_save(Save::read(&keeps()?.join(name)).ok()?).ok()
    }

    /// The tables the original kept in its saves are the ones its games
    /// give, in both stages, after one matchday and at the season's end.
    #[test]
    fn the_tables_are_the_games_as_the_original_counts_them() {
        // The kept saves are played game files, not repo fixtures: CI
        // has none, and there is nothing to compare against without the
        // folder. The assertion still guards a machine that has the
        // folder but not the named saves.
        if keeps().is_none() {
            eprintln!("no kept saves at $HOME/.local/share/anstoss-3.1/saves-kept");
            return;
        }
        let mut seen = 0;
        for name in ["A.an3", "S2c.an3", "S2late.an3", "SeasonEnd364.an3"] {
            let Some(mut r) = kept(name) else { continue };
            seen += 1;
            let before = r.block(CHAMPIONS).unwrap().to_vec();
            tables(&mut r, FIRST);
            if r.globals.europe_stage() >= STAGE_SECOND {
                tables(&mut r, SECOND);
            }
            assert_eq!(r.block(CHAMPIONS).unwrap(), &before[..], "{name}");
        }
        assert!(seen > 0, "none among the saves");
    }

    /// The groups the original drew have their games where the schedule
    /// puts them, and the second stage takes each group's first two by
    /// its pots, the thirds the UEFA cup's.
    #[test]
    fn the_original_draws_as_the_port_schedules_them() {
        let Some(r) = kept("S2c.an3") else {
            eprintln!("S2c.an3 not among the saves");
            return;
        };
        let b = r.block(CHAMPIONS).unwrap().to_vec();
        let mut ours = b.clone();
        ours[..FIRST.groups].fill(0);
        schedule(&mut ours, FIRST);
        schedule(&mut ours, SECOND);
        for k in 16..160 {
            assert_eq!(ours[k * PAIRING..k * PAIRING + 8], b[k * PAIRING..k * PAIRING + 8], "pairing {k}");
        }
        let e = r.block(ENTRANTS).unwrap();
        assert_eq!(word(e, THIRDS_COUNT), 8);
        assert_eq!(word(e, LOSERS_COUNT), 16);
        for g in 0..8 {
            let third = TABLES_FIRST + g * TABLE + 2 * ROW;
            assert_eq!(e[THIRDS + 4 * g], b[third + 2]);
            assert_eq!(word(e, THIRDS + 4 * g + 2), word(&b, third));
        }
        for g in 0..4 {
            for pot in 0..4 {
                let s = id(&b, GROUPS_SECOND + g * GROUP + pot * GROUP_SLOT);
                let from: Vec<[u8; 4]> = [(pot, 0), (pot, 1), (pot + 4, 0), (pot + 4, 1)]
                    .iter()
                    .map(|&(gr, pl)| {
                        let at = TABLES_FIRST + gr * TABLE + pl * ROW;
                        let [n0, n1] = word(&b, at).to_le_bytes();
                        [b[at + 2], 0, n0, n1]
                    })
                    .collect();
                assert!(from.contains(&s), "group {g} slot {pot}: {s:?} not of {from:?}");
            }
        }
    }

    /// The new season's qualifiers played, the draw puts the sixteen seeds
    /// and the sixteen winners in eight groups of four, the losers into
    /// the UEFA cup, the first matchday then fills the tables, and the
    /// stage's last return day draws the second.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_first_stage_is_drawn_and_played() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let code = |d: usize| data.calendar.entry(0, d);
        let days: Vec<usize> = (0..364).filter(|&d| code(d) & KIND == EUROPEAN && code(d) & 0x3f < 8).collect();
        let mut random = Random::new(5);
        let losers_before = word(r.block(ENTRANTS).unwrap(), LOSERS_COUNT);
        let draw_day = days.iter().position(|&d| code(d) & 0x3f == 1 && code(d) & KIND_RETURN == EUROPEAN_RETURN).unwrap();
        for &d in &days[..draw_day] {
            crate::europe_day::play_on(&mut r, &data, d, &mut random);
        }
        let tv = |r: &Records, s: [u8; 4]| r.team(u16::from(s[0]), u16::from_le_bytes([s[2], s[3]])).map(|t| t.get::<i32>(TELEVISION));
        let main = r.globals.main_country() as u8;
        let season = |r: &Records| {
            let row = (0..0x25).map(|k| 0xb5d1a8 + k * 0x24).find(|&at| r.globals.get::<i16>(at) == i16::from(main)).unwrap();
            f32::from_bits(r.globals.get::<u32>(row + 0x20))
        };
        let (e, b) = (r.block(ENTRANTS).unwrap(), r.block(CHAMPIONS).unwrap());
        let candidates: Vec<[u8; 4]> = (0..16).map(|k| id(e, SEEDS + 4 * k)).chain((0..32).map(|k| id(b, (k / 2) * PAIRING + (k % 2) * 4))).collect();
        let tv_before: Vec<([u8; 4], Option<i32>)> = candidates.iter().map(|&s| (s, tv(&r, s))).collect();
        let season_before = season(&r);
        crate::europe_day::play_on(&mut r, &data, days[draw_day], &mut random);
        assert_eq!(r.globals.europe_stage(), STAGE_FIRST);
        let b = r.block(CHAMPIONS).unwrap().to_vec();
        let drawn: Vec<[u8; 4]> = (0..32).map(|k| id(&b, GROUPS_FIRST + (k / 4) * GROUP + (k % 4) * GROUP_SLOT)).collect();
        for &s in &drawn {
            let money = if r.globals.played(i16::from(s[0])) { GROUP_MONEY } else { 0 };
            let before = tv_before.iter().find(|c| c.0 == s).unwrap().1;
            assert_eq!(tv(&r, s), before.map(|m| m + money), "{s:?}'s starting money");
        }
        let ours = drawn.iter().filter(|s| s[0] == main).count() as f32;
        let entries = f32::from(r.globals.get::<u8>(0xb5cca6 + usize::from(main)));
        // Besides, the day's sixteen second legs score their countries'
        // points (`FUN_00423ad2`).
        let mut probe = Records::from_save(r.to_save()).unwrap();
        let before_games = season(&probe);
        for k in 0..16 {
            crate::europe_entry::game_country_points(&mut probe, 0x8000_0000, &b[k * PAIRING..(k + 1) * PAIRING]);
        }
        let games = season(&probe) - before_games;
        assert!(ours > 0.0 && (season(&r) - season_before - games - ours / entries).abs() < 1e-4, "the main country's points");
        let e = r.block(ENTRANTS).unwrap().to_vec();
        assert_eq!(word(&e, LOSERS_COUNT), losers_before + 16);
        let b = r.block(CHAMPIONS).unwrap().to_vec();
        let mut groups: Vec<[u8; 4]> = (0..32).map(|k| id(&b, GROUPS_FIRST + (k / 4) * GROUP + (k % 4) * GROUP_SLOT)).collect();
        let mut entered: Vec<[u8; 4]> = (0..32).map(|k| id(&e, SEEDS + 4 * k)).collect();
        groups.sort();
        entered.sort();
        assert_eq!(groups, entered, "the 32 in the groups");
        for k in 0..16 {
            let tie = &b[k * PAIRING..(k + 1) * PAIRING];
            let w = if tie[0xd] == 0 { 0 } else { 4 };
            assert_eq!(id(tie, w), id(&e, WINNERS + 4 * k));
        }
        let next = days[draw_day + 1];
        crate::europe_day::play_on(&mut r, &data, next, &mut random);
        let b = r.block(CHAMPIONS).unwrap();
        for g in 0..8 {
            let games: i16 = (0..4).map(|s| word(b, TABLES_FIRST + g * TABLE + s * ROW + 6)).sum();
            assert_eq!(games, 4, "group {g}: two games, four sides");
        }
        let thirds_before = word(r.block(ENTRANTS).unwrap(), THIRDS_COUNT);
        for &d in &days[draw_day + 2..] {
            crate::europe_day::play_on(&mut r, &data, d, &mut random);
        }
        assert_eq!(r.globals.europe_stage(), STAGE_SECOND, "the last return day draws the second stage");
        assert_eq!(word(r.block(ENTRANTS).unwrap(), THIRDS_COUNT), thirds_before + 8);
        let b = r.block(CHAMPIONS).unwrap();
        for g in 0..8 {
            let games: i16 = (0..4).map(|s| word(b, TABLES_FIRST + g * TABLE + s * ROW + 6)).sum();
            assert_eq!(games, 24, "group {g}: all its twelve games");
        }
    }
}
