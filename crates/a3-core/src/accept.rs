//! What the original does for the club a human manager has just signed
//! with (`FUN_00751141` → `FUN_006fd390`), as far as it draws, in its
//! order: the board's confidence (`FUN_007700df`), a second value of 50
//! to 69 (`FUN_006c6110`, the manager object's +0xa2, meaning not
//! traced), the club's next match noted with its referee drawn
//! (`FUN_0062bfc9`), the players' appointments (`FUN_006a810a`), the
//! friendships and feuds in the squad (`FUN_006fe41f`) and the rooms of
//! the training camp (`FUN_005da566`). The grounds' map follows
//! ([`crate::grounds::generate`]).

use crate::random::Random;
use crate::records::Records;

/// A player's team-mates (player record): three friends, three he does
/// not like, his best friend and the one he hates, two he clashes with
/// on the pitch and two he understands blindly.
const FRIENDS: usize = 0x1f8;
const DISLIKES: usize = 0x1fe;
const BEST: usize = 0x204;
const HATES: usize = 0x206;
const CLASHES: usize = 0x208;
const UNDERSTANDS: usize = 0x20c;
/// His room in the training camp, a signed byte (-1 none).
const ROOM: usize = 0xc9;
/// The camp's rooms before the odd men double up.
const ROOMS: i16 = 0x14;
/// Ids from here on are no players of the squad's own.
const PLAYERS: u16 = 0x4269;
/// The confidence's floor and ceiling (`FUN_007700df`).
const CONFIDENCE_LEAST: i32 = 0x41;
const CONFIDENCE_MOST: i32 = 100;
/// The second value's range and base (`FUN_006c6110`).
const SECOND_ROLL: u32 = 0x14;
const SECOND_BASE: i16 = 0x32;
/// A human club's data areas, one for each of the four humans: the
/// extra data's byte that marks it in use, two of its words set apart
/// for a fresh club, the manager's word naming the area he took, and the
/// third of the four blocks cleared with it, by its address.
const AREA_IN_USE: usize = 0x20;
const AREA_LOWEST: (usize, i32) = (0x2548, 999_999);
const AREA_HIGHEST: (usize, i32) = (0x2558, 1_000_000_000);
const MANAGER_AREA: usize = 0x1c;
const AREA_BLOCK: u32 = 0xa53e38;
/// The recursions of the lists' unlinking stop here; the original's
/// `FUN_00703930` can call itself for ever on a list it fails to clear.
const DEPTH: u8 = 8;

/// What the taking leaves the manager with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    /// The board's confidence in percent.
    pub confidence: i16,
    /// `FUN_006c6110`'s 50 to 69.
    pub second: i16,
}

/// The manager in record slot `slot`, whose record already names his
/// club, takes it over: the draws of `FUN_006fd390` before the grounds'
/// map. The confidence goes to his record with its ups and swings
/// cleared (the object's +0x9c, +0x9e to +0xa1).
pub fn take(records: &mut Records, data: &crate::data::Data, slot: usize, random: &mut Random) -> Taken {
    let manager = &records.managers[slot];
    let (country, number) = (manager.country(), manager.team());
    // `FUN_007700df`: the luck is drawn first, whatever stands after.
    let luck = random.below(4) as i32;
    let standing = manager.standing();
    let board = records.team(country, number).map_or(0, |t| i32::from(t.board()));
    let confidence = if crate::stock::majority(records, slot) {
        CONFIDENCE_MOST
    } else {
        (luck + CONFIDENCE_LEAST + standing / 2 + board * 3).clamp(CONFIDENCE_LEAST, CONFIDENCE_MOST)
    } as i16;
    let second = random.below(SECOND_ROLL) as i16 + SECOND_BASE;
    let manager = &mut records.managers[slot];
    manager.set_confidence(confidence);
    manager.set_confidence_ups([0; 2]);
    manager.set_confidence_swings([0; 2]);
    let today = records.globals.day();
    crate::year::note_next_match(records, data, country, number, usize::from(today), random);
    let year = records.globals.start_year();
    let date = crate::calendar::date(i32::from(year), usize::from(today));
    crate::rollover::club_appointments(records, slot, date, year, random);
    let squad = records.team(country, number).map_or_else(Vec::new, |t| t.players());
    relations(records, &squad, random);
    rooms(records, &squad, random);
    Taken { confidence, second }
}

/// A manager of a game held in records signs with `club`
/// (`FUN_00751141`): the club takes a data area of its own
/// ([`data_area`]), his record names the area and the club, the club's
/// record him, the taking draws ([`take`]), the club's grounds are laid
/// out new unless kept ([`crate::grounds::generate::new_grounds`], the
/// map's `rand()` seeded `seed`) and the season follows the club as the
/// records hold it. False when the manager or the club is not in the records.
pub fn sign(
    season: &mut crate::season::Season,
    records: &mut Records,
    data: &crate::data::Data,
    manager: usize,
    club: (usize, usize),
    seed: u32,
) -> bool {
    let (Some(slot), Some(nation)) = (records.human_slot(manager), data.world.country(club.0).map(|c| c.nation)) else {
        return false;
    };
    let number = club.1 as u16;
    let area = data_area(records, (nation, number));
    let record = &mut records.managers[slot];
    record.put::<u16>(MANAGER_AREA, area);
    record.set_status(crate::load::HIRED);
    record.set_country(nation);
    record.set_team(number);
    if let Some(team) = records.team_mut(nation, number) {
        // The club's pair of human bytes (club +0x88 and +0x89): the new
        // trainer and the man under contract both stand at his slot.
        team.set_humans([slot as u8 + 1; 2]);
    }
    crate::career::rebuild_human_clubs(records);
    take(records, data, slot, &mut season.random);
    if let Err(err) = crate::grounds::generate::new_grounds(records, &data.dir, (nation, number), seed, &mut season.random) {
        tracing::warn!("new grounds: {err}");
    }
    let confidence = records.managers[slot].shown_confidence();
    season.take_held_club(manager, club, confidence);
    if let Some(followed) = crate::load::club(records, data, club) {
        season.clubs.insert(club, followed);
    }
    true
}

/// The club a human signs with gets a data area of its own, first thing
/// in the signing (`FUN_0063a4de` → `FUN_0063a3c9`): without one
/// (team +0xb5 nought) it takes the first of the four whose extra data is
/// not in use, cleared with the area's other three blocks, its two words
/// set, marked in use and named in the club's +0xb5; the number it took
/// is returned, and 0 for a club that kept its own or when all four are
/// in use. The original's training, its load and its save find the
/// human's plan and his men's own training there: a club left without one
/// is trained as a computer's.
pub fn data_area(records: &mut Records, (nation, number): (u16, u16)) -> u16 {
    if records.team(nation, number).is_none_or(|team| team.human() != 0) {
        return 0;
    }
    let Some(n) = records.extras.iter().take(crate::records::MANAGERS).position(|e| e.get::<u8>(AREA_IN_USE) == 0)
    else {
        tracing::warn!("Kein Datenbereich mehr frei");
        return 0;
    };
    let zeros = |size: usize| vec![0u8; size];
    if let Ok(extra) = crate::records::Extra::new(&zeros(crate::records::Extra::SIZE)) {
        records.extras[n] = extra;
    }
    records.extras[n].put::<i32>(AREA_LOWEST.0, AREA_LOWEST.1);
    records.extras[n].put::<i32>(AREA_HIGHEST.0, AREA_HIGHEST.1);
    if let Some(team) = records.team_mut(nation, number) {
        team.set_human(n as u8 + 1);
    }
    records.extras[n].put::<u8>(AREA_IN_USE, 1);
    if let Some(block) = records.block_mut(&format!("{AREA_BLOCK:#x}[{n}]")) {
        block.fill(0);
    }
    if let (Some(trikot), Ok(clear)) = (
        records.trikots.get_mut(n),
        crate::records::TrikotBlock::new(&zeros(crate::records::TrikotBlock::SIZE)),
    ) {
        *trikot = clear;
    }
    if let (Some(store), Ok(clear)) = (
        records.individual.get_mut(n),
        crate::records::IndividualStore::new(&zeros(crate::records::IndividualStore::SIZE)),
    ) {
        *store = clear;
    }
    n as u16 + 1
}

fn word(records: &Records, id: i16, at: usize) -> i16 {
    records.player(id as u16).map_or(0, |p| p.get::<i16>(at))
}

fn put(records: &mut Records, id: i16, at: usize, value: i16) {
    if let Some(p) = records.player_mut(id as u16) {
        p.put(at, value);
    }
}

/// Clears a man's link at `at` (best friend or hated one) and, through
/// the man it named, that man's own (`FUN_00703a0c`, `FUN_00703b1a`).
fn clear(records: &mut Records, a: i16, at: usize, depth: u8) {
    let other = word(records, a, at);
    if other != 0 && depth < DEPTH {
        put(records, a, at, 0);
        clear(records, other, at, depth + 1);
    }
}

/// Clears the link at `at` when it names `b` (`FUN_00703a80`,
/// `FUN_00703b8e`).
fn drop_link(records: &mut Records, a: i16, b: i16, at: usize) {
    if word(records, a, at) == b {
        put(records, a, at, 0);
        clear(records, b, at, 1);
    }
}

/// Takes `b` off a's list of three at `at`, the rest moving up, and a
/// off b's (`FUN_00703854`, `FUN_00703930`). The list's last place is
/// cleared at `zero`: the friends' own, but the dislikes' clears the
/// third friend and leaves the last dislike standing twice.
fn unlist(records: &mut Records, a: i16, b: i16, at: usize, zero: usize, depth: u8) {
    let mut k = 0;
    while k < 3 && word(records, a, at + k * 2) != b {
        if word(records, a, at + k * 2) == 0 {
            return;
        }
        k += 1;
    }
    if k >= 3 || depth >= DEPTH {
        return;
    }
    while k < 2 {
        let next = word(records, a, at + (k + 1) * 2);
        put(records, a, at + k * 2, next);
        k += 1;
    }
    put(records, a, zero + k * 2, 0);
    unlist(records, b, a, at, zero, depth + 1);
}

/// Puts `b` on a's list of three at `at` (`FUN_007032db`, `FUN_007033a5`):
/// nothing when he is on it; a full list loses its first man; `b` goes
/// in the first empty place — one past the list where none is left.
fn enlist(records: &mut Records, a: i16, b: i16, at: usize, zero: usize) {
    let mut k = 0;
    while k < 3 {
        let here = word(records, a, at + k * 2);
        if here == b {
            return;
        }
        if here == 0 {
            break;
        }
        k += 1;
    }
    if k == 3 {
        let first = word(records, a, at);
        unlist(records, a, first, at, zero, 0);
    }
    let mut k = 0;
    while k < 3 && word(records, a, at + k * 2) != 0 {
        k += 1;
    }
    put(records, a, at + k * 2, b);
}

/// Takes `b` off a's pair at `at`, the second moving up
/// (`FUN_0070374a`, `FUN_007035ec`); b's own pair stays.
fn unpair(records: &mut Records, a: i16, b: i16, at: usize) {
    for k in 0..2 {
        let here = word(records, a, at + k * 2);
        if here == b {
            if k == 0 {
                let second = word(records, a, at + 2);
                put(records, a, at, second);
            }
            put(records, a, at + 2, 0);
        } else if here == 0 {
            return;
        }
    }
}

/// Puts `b` in a's pair at `at` (`FUN_00703550`, `FUN_007036ae`): a full
/// pair loses its first and `b` takes the second place.
fn pair(records: &mut Records, a: i16, b: i16, at: usize) {
    let mut k = 0;
    while k < 2 {
        let here = word(records, a, at + k * 2);
        if here == b {
            return;
        }
        if here == 0 {
            break;
        }
        k += 1;
    }
    if k == 2 {
        let first = word(records, a, at);
        unpair(records, a, first, at);
        k = 1;
    }
    put(records, a, at + k * 2, b);
}

/// Best friends (`FUN_00703c28`).
fn best_friends(records: &mut Records, a: i16, b: i16) {
    clear(records, a, BEST, 0);
    clear(records, b, BEST, 0);
    if word(records, a, HATES) == b {
        clear(records, a, HATES, 0);
    }
    unlist(records, a, b, FRIENDS, FRIENDS, 0);
    unlist(records, a, b, DISLIKES, FRIENDS, 0);
    put(records, a, BEST, b);
    put(records, b, BEST, a);
}

/// Sworn enemies (`FUN_00703ce5`).
fn enemies(records: &mut Records, a: i16, b: i16) {
    clear(records, a, HATES, 0);
    clear(records, b, HATES, 0);
    drop_link(records, a, b, BEST);
    unlist(records, a, b, FRIENDS, FRIENDS, 0);
    unlist(records, a, b, DISLIKES, FRIENDS, 0);
    put(records, a, HATES, b);
    put(records, b, HATES, a);
}

/// Friends, unless best friends already (`FUN_00703d8c`).
fn friends(records: &mut Records, a: i16, b: i16) {
    if word(records, a, BEST) == b {
        return;
    }
    drop_link(records, a, b, HATES);
    unlist(records, a, b, DISLIKES, FRIENDS, 0);
    enlist(records, a, b, FRIENDS, FRIENDS);
    enlist(records, b, a, FRIENDS, FRIENDS);
}

/// Not liking each other, unless enemies already (`FUN_00703df4`).
fn dislike(records: &mut Records, a: i16, b: i16) {
    if word(records, a, HATES) == b {
        return;
    }
    drop_link(records, a, b, BEST);
    unlist(records, a, b, FRIENDS, FRIENDS, 0);
    enlist(records, a, b, DISLIKES, FRIENDS);
    enlist(records, b, a, DISLIKES, FRIENDS);
}

/// Understanding each other blindly (`FUN_00703f07`).
fn understand(records: &mut Records, a: i16, b: i16) {
    unpair(records, a, b, CLASHES);
    pair(records, a, b, UNDERSTANDS);
    pair(records, b, a, UNDERSTANDS);
}

/// Clashing on the pitch (`FUN_00703f41`).
fn clash(records: &mut Records, a: i16, b: i16) {
    unpair(records, a, b, UNDERSTANDS);
    pair(records, a, b, CLASHES);
    pair(records, b, a, CLASHES);
}

/// The squad's friendships and feuds (`FUN_006fe41f`): with more than
/// six men three pairs of best friends and three of enemies, each six
/// drawn apart (`FUN_00675698`); with more than twelve up to two pairs
/// more that dislike each other or are friends, half and half, and one
/// or two foursomes of two who understand each other and two who clash.
fn relations(records: &mut Records, squad: &[u16], random: &mut Random) {
    let n = squad.len();
    let man = |k: usize| squad[k] as i16;
    if n > 6 {
        let pick = crate::cup_draw::choose(6, n, random);
        for k in (0..6).step_by(2) {
            best_friends(records, man(pick[k]), man(pick[k + 1]));
        }
        let pick = crate::cup_draw::choose(6, n, random);
        for k in (0..6).step_by(2) {
            enemies(records, man(pick[k]), man(pick[k + 1]));
        }
    }
    if n > 12 {
        for _ in 0..random.below(3) {
            let pick = crate::cup_draw::choose(2, n, random);
            if random.below(2) == 0 {
                dislike(records, man(pick[0]), man(pick[1]));
            } else {
                friends(records, man(pick[0]), man(pick[1]));
            }
        }
        let count = random.below(2) as usize * 4 + 4;
        let pick = crate::cup_draw::choose(count, n, random);
        for k in (0..count).step_by(4) {
            understand(records, man(pick[k]), man(pick[k + 1]));
            clash(records, man(pick[k + 2]), man(pick[k + 3]));
        }
    }
}

fn room(records: &Records, id: u16) -> i8 {
    records.player(id).map_or(0, |p| p.get::<i8>(ROOM))
}

fn set_room(records: &mut Records, id: u16, room: i16) {
    if let Some(p) = records.player_mut(id) {
        p.put::<i8>(ROOM, room as i8);
    }
}

/// The squad's man of this id, if he is one (`FUN_006968c4`).
fn in_squad(squad: &[u16], id: i16) -> Option<u16> {
    squad.iter().copied().find(|&m| id != 0 && m as i16 == id)
}

/// The training camp's rooms (`FUN_005da566`), every man's cleared
/// first: best friends share one; then a man with friends in the squad
/// shares with one of them, drawn; then each man left with one drawn of
/// those left but the one he hates — alone where none is, his room noted
/// as half empty; past twenty rooms the last are put into the half-empty
/// ones, drawn.
fn rooms(records: &mut Records, squad: &[u16], random: &mut Random) {
    for &id in squad {
        set_room(records, id, -1);
    }
    let own = |id: u16| id < PLAYERS;
    let mut next: i16 = 0;
    for &id in squad {
        if !own(id) || room(records, id) >= 0 {
            continue;
        }
        let best = word(records, id as i16, BEST);
        if best <= 0 {
            continue;
        }
        if let Some(partner) = in_squad(squad, best) {
            set_room(records, id, next);
            set_room(records, partner, next);
            next += 1;
        }
    }
    for &id in squad {
        if !own(id) || room(records, id) >= 0 {
            continue;
        }
        let found: Vec<u16> = (0..3)
            .map(|k| word(records, id as i16, FRIENDS + k * 2))
            .filter(|&f| f > 0)
            .filter_map(|f| in_squad(squad, f))
            .collect();
        if found.is_empty() {
            continue;
        }
        let pick = found[random.below(found.len() as u32) as usize];
        if let Some(partner) = in_squad(squad, pick as i16) {
            set_room(records, id, next);
            set_room(records, partner, next);
            next += 1;
        }
    }
    let mut half_empty: Vec<i16> = Vec::new();
    for (i, &id) in squad.iter().enumerate() {
        if !own(id) || room(records, id) >= 0 {
            continue;
        }
        let hates = word(records, id as i16, HATES);
        let left: Vec<u16> = squad
            .iter()
            .enumerate()
            .filter(|&(j, &m)| j != i && room(records, m) < 0 && hates != m as i16)
            .map(|(_, &m)| m)
            .collect();
        set_room(records, id, next);
        if left.is_empty() {
            half_empty.push(next);
        } else {
            let pick = left[random.below(left.len() as u32) as usize];
            match in_squad(squad, pick as i16) {
                Some(partner) => set_room(records, partner, next),
                None => half_empty.push(next),
            }
        }
        next += 1;
    }
    for &id in squad {
        if !own(id) || room(records, id) >= 0 {
            continue;
        }
        if next < ROOMS {
            set_room(records, id, next);
            next += 1;
            continue;
        }
        let open: Vec<usize> = (0..half_empty.len()).filter(|&k| half_empty[k] >= 0).collect();
        if !open.is_empty() {
            let k = open[random.below(open.len() as u32) as usize];
            set_room(records, id, half_empty[k]);
            half_empty[k] = -1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two friends of a full list: the first goes, the new man comes last.
    #[test]
    fn a_full_list_of_friends_loses_its_first() {
        let mut records = Records::blank();
        let ids = [1i16, 2, 3, 4, 5];
        for &id in &ids[1..4] {
            enlist(&mut records, 1, id, FRIENDS, FRIENDS);
            enlist(&mut records, id, 1, FRIENDS, FRIENDS);
        }
        enlist(&mut records, 1, 5, FRIENDS, FRIENDS);
        let list: Vec<i16> = (0..3).map(|k| word(&records, 1, FRIENDS + k * 2)).collect();
        assert_eq!(list, [3, 4, 5]);
        // the first lost him too
        assert_eq!(word(&records, 2, FRIENDS), 0);
    }

    /// A club without a data area takes the first one not in use, cleared
    /// and with its two words set, and is named in it; a club that has
    /// one keeps it.
    #[test]
    fn a_signed_club_takes_the_first_free_data_area() {
        let mut records = Records::blank();
        records.extras[0].put::<u8>(AREA_IN_USE, 1);
        records.extras[1].put::<u8>(0x100, 7);
        assert_eq!(data_area(&mut records, (0, 0)), 2);
        assert_eq!(records.team(0, 0).unwrap().human(), 2);
        let area = &records.extras[1];
        assert_eq!(area.get::<u8>(AREA_IN_USE), 1);
        assert_eq!(area.get::<u8>(0x100), 0);
        assert_eq!(area.get::<i32>(AREA_LOWEST.0), AREA_LOWEST.1);
        assert_eq!(area.get::<i32>(AREA_HIGHEST.0), AREA_HIGHEST.1);
        assert_eq!(data_area(&mut records, (0, 0)), 0);
        assert_eq!(records.extras[2].get::<u8>(AREA_IN_USE), 0);
    }

    /// The new game's taking: from the generator as it stood when the
    /// offers were made (trace index 770407 of `runs/new-game`), the
    /// confidence, the second value, the next match's referee, the
    /// appointments, the squad's relations and the camp's rooms draw as
    /// the original's up to the grounds' map, whose first state is the
    /// one 4,721 draws before index 775208. The dump is taken after the
    /// taking: its bookings are let go again so the referee is drawn.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's trace and dumps from $ANSTOSS3_ORACLE"]
    fn a_clubless_managers_taking_draws_the_originals() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle trace of a new game among the saves: ANSTOSS3_DIR or ANSTOSS3_ORACLE is not set");
            return;
        };
        let runs = std::path::Path::new(&oracle).join("runs/new-game");
        let (Ok(trace), Ok(dump)) = (std::fs::read(runs.join("draws.bin")), a3_files::an3::Save::read(&runs.join("first-turn.an3"))) else {
            eprintln!("no oracle trace of a new game among the saves");
            return;
        };
        let data = crate::data::Data::load(std::path::Path::new(&game)).unwrap();
        let mut records = Records::from_save(dump).unwrap();
        let at = |r: &[u8], i: usize| u32::from_le_bytes(r[i..i + 4].try_into().unwrap());
        let theirs: Vec<(u32, u32)> = trace
            .chunks_exact(48)
            .skip(770_407)
            .take(770_484 - 770_407)
            .filter(|r| r[12] == 0 && at(r, 4) >= 2)
            .map(|r| (at(r, 4), at(r, 8)))
            .collect();
        let inverse = |a: i128, m: i128| {
            let (mut r, mut b, mut e) = (1i128, a, m - 2);
            while e > 0 {
                if e & 1 == 1 {
                    r = r * b % m;
                }
                b = b * b % m;
                e >>= 1;
            }
            r
        };
        let (m1, m2) = (2_147_483_563i128, 2_147_483_399i128);
        let (i1, i2) = (inverse(40_014, m1), inverse(40_692, m2));
        let (mut s1, mut s2) = (2_847_276i128, 1_767_428_961i128);
        for _ in 0..4_721 {
            s1 = s1 * i1 % m1;
            s2 = s2 * i2 % m2;
        }
        let end = Random::from_state(s1 as i64, s2 as i64);
        for _ in 0..theirs.len() {
            s1 = s1 * i1 % m1;
            s2 = s2 * i2 % m2;
        }
        let slot = (0..crate::records::MANAGERS).find(|&m| records.managers[m].country() != 0).expect("the manager who signed");
        if let Some(bookings) = records.block_mut("0x1bab640") {
            bookings.fill(0);
        }
        let mut random = Random::from_state(s1 as i64, s2 as i64);
        crate::random::record(true);
        let taken = take(&mut records, &data, slot, &mut random);
        let ours: Vec<(u32, u32)> = crate::random::recorded().iter().map(|d| (d.range, d.result)).collect();
        crate::random::record(false);
        let off = ours.iter().zip(&theirs).position(|(a, b)| a != b);
        assert_eq!((ours.len(), off), (theirs.len(), None), "the first draw off: {off:?}\nours {ours:?}\ntheirs {theirs:?}");
        assert_eq!(random, end);
        assert_eq!(taken.second, 50 + 9);
    }

    /// The new game's whole window of job offers: from the generator as
    /// it stood before `FUN_00754c95` (trace index 770224 of
    /// `runs/new-game`), the offers to the clubless manager, his signing
    /// with the club he took — the taking and the new grounds, laid out
    /// from the stadium's bits and the club's class as the trace's — draw
    /// as the original's up to index 775208. The dump is the first turn's:
    /// the manager is made clubless again, the bookings and the club's
    /// kept grounds let go.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's trace and dumps from $ANSTOSS3_ORACLE"]
    fn a_new_games_job_offers_and_signing_draw_the_originals() {
        let (Some(game), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no oracle trace of a new game among the saves: ANSTOSS3_DIR or ANSTOSS3_ORACLE is not set");
            return;
        };
        let runs = std::path::Path::new(&oracle).join("runs/new-game");
        let (Ok(trace), Ok(dump)) = (std::fs::read(runs.join("draws.bin")), a3_files::an3::Save::read(&runs.join("first-turn.an3"))) else {
            eprintln!("no oracle trace of a new game among the saves");
            return;
        };
        let data = crate::data::Data::load(std::path::Path::new(&game)).unwrap();
        let mut records = Records::from_save(dump).unwrap();
        let at = |r: &[u8], i: usize| u32::from_le_bytes(r[i..i + 4].try_into().unwrap());
        let theirs: Vec<(u32, u32)> = trace
            .chunks_exact(48)
            .skip(770_224)
            .take(775_208 - 770_224)
            .filter(|r| r[12] == 0 && at(r, 4) >= 2)
            .map(|r| (at(r, 4), at(r, 8)))
            .collect();
        let slot = (0..crate::records::MANAGERS).find(|&m| records.managers[m].country() != 0).expect("the manager who signed");
        let (nation, number) = (records.managers[slot].country(), records.managers[slot].team());
        let place = crate::grounds::generate::Surroundings::of(&records, nation as u8, number).unwrap();
        assert_eq!(
            place,
            crate::grounds::generate::Surroundings {
                big_stadium: true,
                site: 1,
                town: 1,
                city_left: true,
                motorway: true,
                tower: true,
                ..Default::default()
            }
        );
        if let Some(bookings) = records.block_mut("0x1bab640") {
            bookings.fill(0);
        }
        if let Some(keys) = records.block_mut("0x8ef338") {
            keys.fill(0);
        }
        let team = records.team_mut(nation, number).unwrap();
        let [_, second] = team.humans();
        team.set_humans([0, second]);
        let manager = &mut records.managers[slot];
        manager.set_status(0);
        manager.set_country(0);
        manager.set_team(0);
        let mut season = crate::load::season(&records, &data, Random::from_state(2_063_601_799, 1_799_675_265));
        let m = (0..season.managers.len()).find(|&m| records.human_slot(m) == Some(slot)).expect("the clubless manager");
        crate::random::record(true);
        crate::jobs::offer_jobs(&mut season, &data.world, &data.rules);
        let club = season.managers[m].offers.iter().map(|o| o.club).find(|c| data.world.country(c.0).is_some_and(|c| c.nation == nation) && c.1 == usize::from(number));
        let signed = club.is_some_and(|club| sign(&mut season, &mut records, &data, m, club, 1));
        let ours: Vec<(u32, u32)> = crate::random::recorded().iter().map(|d| (d.range, d.result)).collect();
        crate::random::record(false);
        let off = ours.iter().zip(&theirs).position(|(a, b)| a != b);
        assert!(signed, "the club {nation}/{number} among the offers {:?}, {} draws, off {off:?}", season.managers[m].offers.iter().map(|o| o.club).collect::<Vec<_>>(), ours.len());
        assert_eq!((ours.len(), off), (theirs.len(), None), "the first draw off: {off:?}\nours {:?}\ntheirs {:?}", off.map(|o| &ours[o.saturating_sub(3)..(o + 3).min(ours.len())]), off.map(|o| &theirs[o.saturating_sub(3)..(o + 3).min(theirs.len())]));
        assert_eq!(season.random, Random::from_state(2_847_276, 1_767_428_961));
        assert_eq!(season.managers[m].club, club);
    }
}
