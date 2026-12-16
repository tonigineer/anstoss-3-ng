//! What a league day leaves on its countries once the day's elevens are
//! closed (`FUN_0072530e`, called by `FUN_007108d3` right after
//! `FUN_005dd992`): each league played rebuilds its clubs' statistics
//! tables ([`crate::club_tables`]; it draws nothing), and each
//! country one of whose leagues played gives twenty of its forty
//! referees a game of their own and rebuilds its referees' list
//! (`FUN_007251be`) — the main country once after all its leagues,
//! every further country right after its first league.
//!
//! A referee's record (0x34 bytes at `DAT_019f4ef8` + id × 0x34, the
//! save's `0x19f4ed8[id]`): +5 his competence, +9 his games, +0xa the sum
//! of his grades in tenths, +0xc the day he last had a game.

use crate::league::LeagueTables;
use crate::random::Random;
use crate::records::Records;

/// A country's referees, its slot's forty from `slot × 40 + 1` on, and
/// the twenty of them a day gives a game (`FUN_00675698(0x14, 0x28)`).
const PER_COUNTRY: usize = 40;
const GAMES_A_DAY: usize = 20;
/// The record's competence, games, grades' sum and day.
const COMPETENCE: usize = 5;
const GAMES: usize = 9;
const GRADES: usize = 0xa;
const LAST_DAY: usize = 0xc;
/// A game's grade in tenths, held between these.
const BEST: i16 = 2;
const WORST: i16 = 12;
/// A country's referees' list (`DAT_00b08384` + slot × 0x5d4, the save's
/// `0xb08364[slot]`): forty rows of 0x24 — the id, the name in 30
/// letters (+2), the games (+0x20) and the mean grade (+0x22).
const LIST: u32 = 0xb08364;
const ROW: usize = 0x24;
const NAME: std::ops::Range<usize> = 2..0x20;
const ROW_GAMES: usize = 0x20;
const ROW_GRADE: usize = 0x22;
/// The mean grade of a man without games (`FUN_00724345`'s 0x46).
const NO_GRADE: i16 = 70;

/// The day's end over the leagues played (`FUN_0072530e`).
pub fn day_end(records: &mut Records, league: &LeagueTables, played: &[(u16, u8)], random: &mut Random) {
    let globals = &records.globals;
    let main = u16::try_from(globals.main_country()).unwrap_or(0);
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let others: Vec<u16> = globals.more_countries()[..more].iter().map(|&c| c as u16).collect();
    let levels = records.countries.leagues(usize::from(main)).max(0) as u8;
    // The clubs' tables of each main league played (`FUN_00724739`) come
    // first; then the main country's referees once.
    let mut any = false;
    for level in (0..levels).filter(|&level| played.contains(&(main, level))) {
        crate::club_tables::rebuild(records, league, main, level);
        any = true;
    }
    if any {
        referees_day(records, main, random);
    }
    for country in others {
        if played.contains(&(country, 0)) {
            crate::club_tables::rebuild(records, league, country, 0);
            referees_day(records, country, random);
        }
    }
}

/// A country's referees at the day's end (`FUN_007251be`): twenty of its
/// forty drawn apart, each whose last game lies before today has one more,
/// graded 6 − below(c/3) + below(5)·3/2 − c/3 tenths by his competence c,
/// held between 2 and 12, and today as his last day; then the list.
fn referees_day(records: &mut Records, country: u16, random: &mut Random) {
    let slot = usize::from(records.countries.slot(usize::from(country)));
    let today = records.globals.day() as i16;
    for k in crate::cup_draw::choose(GAMES_A_DAY, PER_COUNTRY, random) {
        let id = (slot * PER_COUNTRY + 1 + k) as i16;
        let Some(r) = records.referee_record_mut(id).filter(|r| r.len() > LAST_DAY + 1) else { continue };
        let word = |r: &[u8], at: usize| i16::from_le_bytes([r[at], r[at + 1]]);
        if word(r, LAST_DAY) >= today {
            continue;
        }
        r[GAMES] = r[GAMES].wrapping_add(1);
        let third = u32::from(r[COMPETENCE]) / 3;
        let luck = random.below(third) as i16;
        let grade = (6 - luck + random.below(5) as i16 * 3 / 2 - third as i16).clamp(BEST, WORST);
        let sum = word(r, GRADES).wrapping_add(grade);
        r[GRADES..GRADES + 2].copy_from_slice(&sum.to_le_bytes());
        r[LAST_DAY..LAST_DAY + 2].copy_from_slice(&today.to_le_bytes());
    }
    rebuild_list(records, slot);
}

/// The slot's referees' list anew (`FUN_007243da`): its rows cleared but
/// for their names (`FUN_00724282`), then each of the forty in id order
/// put in (`FUN_00724345`) by the list's sorted insert (`FUN_006c5bac`).
fn rebuild_list(records: &mut Records, slot: usize) {
    let rows: Vec<[u8; ROW]> = (1..=PER_COUNTRY).map(|k| row(records, (slot * PER_COUNTRY + k) as i16)).collect();
    let Some(list) = records.block_mut(&format!("{LIST:#x}[{slot}]")) else { return };
    let Some(list) = list.get_mut(..PER_COUNTRY * ROW) else { return };
    for r in list.chunks_exact_mut(ROW) {
        r[..2].fill(0);
        r[ROW_GAMES..ROW].fill(0);
    }
    for r in &rows {
        insert(list, r, rank);
    }
}

/// A referee's row (`FUN_00724345`): his id, his full name
/// (`FUN_00637cbb`), his games and his grades' sum ten times over his
/// games, 70 without any.
fn row(records: &Records, id: i16) -> [u8; ROW] {
    let mut row = [0u8; ROW];
    row[..2].copy_from_slice(&id.to_le_bytes());
    crate::records::put_text(&mut row[NAME], &records.referee_name(id).unwrap_or_default());
    let Some(r) = records.referee_record(id).filter(|r| r.len() > GRADES + 1) else { return row };
    let games = r[GAMES];
    let grade = match games {
        0 => NO_GRADE,
        n => (i32::from(i16::from_le_bytes([r[GRADES], r[GRADES + 1]])) * 10 / i32::from(n)) as i16,
    };
    row[ROW_GAMES..ROW_GAMES + 2].copy_from_slice(&u16::from(games).to_le_bytes());
    row[ROW_GRADE..ROW_GRADE + 2].copy_from_slice(&grade.to_le_bytes());
    row
}

/// The list's order (`FUN_007242e1`): above the other by the higher mean
/// grade, on the same by as many games at least; 1 above, -1 below. The
/// insert puts a man only before one he ranks above, so men of the same
/// grade stay in id order whatever their games.
fn rank(a: &[u8], b: &[u8]) -> i32 {
    let word = |r: &[u8], at: usize| i16::from_le_bytes([r[at], r[at + 1]]);
    match word(a, ROW_GRADE).cmp(&word(b, ROW_GRADE)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal if word(a, ROW_GAMES) < word(b, ROW_GAMES) => -1,
        std::cmp::Ordering::Equal => 0,
    }
}

/// The sorted insert (`FUN_006c5bac`): a row not ranking above the last
/// stays out; else it goes before the first it ranks above, and a row
/// holding its first two words (`FUN_006c5b66`) gives way to it, else the
/// last falls out. The list's rows are as long as the new one.
pub(crate) fn insert(list: &mut [u8], new: &[u8], rank: fn(&[u8], &[u8]) -> i32) {
    let row = new.len();
    let n = if row == 0 { 0 } else { list.len() / row };
    let at = |k: usize| k * row..(k + 1) * row;
    if n == 0 || rank(new, &list[at(n - 1)]) <= 0 {
        return;
    }
    let place = (0..n).find(|&k| rank(new, &list[at(k)]) > 0).unwrap_or(n);
    let same = (0..n).find(|&k| list[at(k)][..4] == new[..4]).unwrap_or(n);
    let end = if same == n { n - 1 } else { same };
    if place <= end {
        list.copy_within(place * row..end * row, (place + 1) * row);
        list[at(place)].copy_from_slice(new);
    } else {
        list[at(same)].copy_from_slice(new);
    }
}

/// The men's lists' insert (`CNormaleListe::FUN_006c58fe`): a row whose
/// value does not beat the last's stays out; else it goes before the
/// first row it beats, and where the man (the id, its first word) stands
/// already it goes over his row, the rows between moving down only when
/// that place lies above his row. The list's rows are as long as the new
/// one.
pub(crate) fn offer(list: &mut [u8], new: &[u8], value: fn(&[u8]) -> i32) {
    let row = new.len();
    let n = list.len().checked_div(row).unwrap_or(0);
    let at = |k: usize| k * row..(k + 1) * row;
    if n == 0 || value(new) <= value(&list[at(n - 1)]) {
        return;
    }
    let beats = (0..n).find(|&k| value(new) > value(&list[at(k)])).unwrap_or(n);
    match (0..n).find(|&k| list[at(k)][..2] == new[..2]) {
        None => {
            list.copy_within(beats * row..(n - 1) * row, (beats + 1) * row);
            list[at(beats)].copy_from_slice(new);
        }
        Some(own) => {
            list[at(own)].copy_from_slice(new);
            if beats < own {
                list.copy_within(beats * row..own * row, (beats + 1) * row);
                list[at(beats)].copy_from_slice(new);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(name: &str) -> Option<Records> {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept").join(name);
        if !path.exists() {
            eprintln!("no {name} among the kept saves");
            return None;
        }
        Some(Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap())
    }

    /// A man the list holds keeps his one row: a better value moves it up
    /// before the first row it beats, a worse one takes his row where it
    /// stands, as the original's insert does; a value not above the
    /// last's stays out.
    #[test]
    fn a_listed_man_keeps_one_row_and_only_a_better_value_moves_it() {
        let value = |e: &[u8]| i32::from(e[2]);
        let mut list = vec![1, 0, 5, 2, 0, 4, 3, 0, 2, 0, 0, 0];
        offer(&mut list, &[3, 0, 6], value);
        assert_eq!(list, [3, 0, 6, 1, 0, 5, 2, 0, 4, 0, 0, 0]);
        offer(&mut list, &[1, 0, 1], value);
        assert_eq!(list, [3, 0, 6, 1, 0, 1, 2, 0, 4, 0, 0, 0]);
        offer(&mut list, &[4, 0, 0], value);
        assert_eq!(list, [3, 0, 6, 1, 0, 1, 2, 0, 4, 0, 0, 0]);
    }

    /// On save A the main country's day gives up to twenty of its referees
    /// a game graded 2 to 12 and today as their day, and the list comes
    /// out from the worst mean grade down with every referee of the slot.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_league_day_rests_twenty_referees_and_sorts_the_list() {
        let Some(mut records) = kept("A.an3") else { return };
        let main = records.globals.main_country() as u16;
        let slot = usize::from(records.countries.slot(usize::from(main)));
        let ids: Vec<i16> = (1..=PER_COUNTRY).map(|k| (slot * PER_COUNTRY + k) as i16).collect();
        let before: Vec<Vec<u8>> = ids.iter().map(|&id| records.referee_record(id).unwrap().to_vec()).collect();
        let today = records.globals.day() as i16;
        let mut random = Random::new(7);
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").unwrap());
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        day_end(&mut records, &league, &[(main, 0)], &mut random);
        let word = |r: &[u8], at: usize| i16::from_le_bytes([r[at], r[at + 1]]);
        let mut rested = 0;
        for (id, old) in ids.iter().zip(&before) {
            let new = records.referee_record(*id).unwrap();
            if new == old.as_slice() {
                continue;
            }
            rested += 1;
            assert_eq!(new[GAMES], old[GAMES].wrapping_add(1));
            assert!((BEST..=WORST).contains(&(word(new, GRADES) - word(old, GRADES))));
            assert_eq!(word(new, LAST_DAY), today);
        }
        assert!(rested <= GAMES_A_DAY && rested > 0, "{rested}");
        let list = records.block(&format!("{LIST:#x}[{slot}]")).unwrap()[..PER_COUNTRY * ROW].to_vec();
        let rows: Vec<&[u8]> = list.chunks_exact(ROW).collect();
        assert!(rows.windows(2).all(|w| word(w[0], ROW_GRADE) >= word(w[1], ROW_GRADE)));
        let mut listed: Vec<i16> = rows.iter().map(|r| word(r, 0)).collect();
        listed.sort();
        assert_eq!(listed, ids);
    }
}
