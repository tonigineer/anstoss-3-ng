//! The European cups' knock-out rounds drawn on the results page of a
//! European day (`FUN_0062dfa3`, after [`crate::europe_groups`]), and
//! their winners crowned.
//!
//! The Champions League (`FUN_0041c6a9`): on the second stage's last
//! return day (id 0xd, with 2) the quarter-finals, each group's second at
//! home to another group's first, the groups' order one of two drawn
//! (`FUN_0078a810(2)`: 0 the exe's 0x8772e8, else 0x8772e0); on the
//! quarter-finals' return day (0xf, with 5) the semi-finals, the winners
//! of ties 1 and 2 and of 3 and 4, the first tie's sides then drawn
//! (`FUN_00411217(.., 2, 0)`); on the semi-finals' (0x11, with 6) the
//! final; on the final's day (0x18, with 7) its winner made the world
//! cup's home side (the entrants' +0x708). The stage counter
//! (`DAT_00b5d164`) turns 5, 6 and 7.
//!
//! The UEFA cup (`FUN_0041fd7e(r)`, on the return days 3, 5, 7, 9, 0xd,
//! 0xf, 0x11 with r = 0 … 6): round r's winners fill round r + 1's ties
//! in their order, two to a tie, its losers leave Europe (`FUN_00422b35`,
//! 0x4000 off); after the qualifiers (41 ties in the first season, 44
//! later) the clubs entered directly (the entrants' +0x112) and the
//! Champions League's qualifiers' losers (+0x3fa) make 96, after the
//! second round (24 ties) the group thirds (+0x292) make 32; then every
//! side moves to a drawn place (`FUN_00411217`: after the qualifiers
//! `FUN_0041198e`, else `FUN_00675698` and `FUN_00411fc0`). The round
//! counter (`DAT_00b5d166`) turns r + 1.
//!
//! The finals' winners are the cups' holders (`FUN_00424207` from
//! `FUN_0041e4cd`, `FUN_00424298` from `FUN_0042079d`: 0xae6dd4's +0 and
//! +8), the day kept beside them (0xb5df94, 0xb5df98).
//!
//! Left out: the ranking points and the money of the drawn
//! (`FUN_00423f47`, `FUN_0069e453`, `FUN_0040b5a9`), the human's notices
//! (`FUN_0075473f`), the squads unloaded (`FUN_00630044`), the finals'
//! list of twenty the save does not keep (0xb1a348, 0xb1a5c8) and the
//! honours of the final's clubs (`FUN_0062bfc9`, `FUN_006bcd93`).

use crate::europe_entry::{clear_drawn, set_club_flags, shuffle_sides, spread, CHAMPIONS, ENTRANTS, IN_EUROPE, UEFA_CUP, UEFA_TIES};
use crate::opponent::PAIRING;
use crate::random::Random;
use crate::records::Records;

const KIND: u32 = 0x7f00_0000;
const EUROPEAN: u32 = 0x5000_0000;
const KIND_RETURN: u32 = 0xff00_0000;
const EUROPEAN_RETURN: u32 = 0xd000_0000;

/// The Champions League's quarter-finals', semi-finals' and final's first
/// ties (the object's +0xf50, +0xf54, +0xf58).
const QUARTERS: usize = 0xf30;
const SEMIS: usize = 0xf34;
const FINAL: usize = 0xf38;
/// The second stage's tables (`europe_groups`), a group's 0x50, a row's 0x14.
const TABLES_SECOND: usize = 0xde2;
const TABLE: usize = 0x50;
const ROW: usize = 0x14;
/// The groups whose second plays at a quarter-final's first's home.
const QUARTER_ORDERS: [[usize; 4]; 2] = [[3, 1, 0, 2], [1, 2, 3, 0]];
/// The world cup's home side in the entrants' block (0x8e83b0).
const WORLD_HOME: usize = 0x708;
/// The cups' holders and the days they won (`FUN_00424207`, `FUN_00424298`).
const HOLDERS: &str = "0xae6dd4";
const CHAMPIONS_HOLDER: usize = 0;
const UEFA_HOLDER: usize = 8;
const CHAMPIONS_WON: usize = 0xb5df94;
const UEFA_WON: usize = 0xb5df98;
/// The Champions League's stage counter's values after its draws.
const STAGE_QUARTERS: i16 = 5;
const STAGE_SEMIS: i16 = 6;
const STAGE_FINAL: i16 = 7;

/// The day ids and what they draw.
const QUARTERS_DAY: u32 = 0xd;
const SEMIS_DAY: u32 = 0xf;
const FINAL_DAY: u32 = 0x11;
const CL_FINAL_ID: u32 = 0x18;
const UEFA_FINAL_ID: u32 = 0x16;
const UEFA_DAYS: [u32; 7] = [3, 5, 7, 9, 0xd, 0xf, 0x11];

/// The entrants' lists the UEFA cup's rounds take in: those entered
/// directly and their count, the qualifiers' losers, the group thirds.
const DIRECT: usize = 0x112;
const DIRECT_COUNT: usize = 0x04;
const LOSERS: usize = 0x3fa;
const THIRDS: usize = 0x292;
/// The first round's and the third's sides.
const FIRST_ROUND_SIDES: usize = 0x60;
const THIRD_ROUND_SIDES: usize = 0x20;
/// The qualifiers' ties in the first season and later, the second round's.
const QUALIFIER_TIES_FIRST: usize = 0x29;
const QUALIFIER_TIES: usize = 0x2c;
const SECOND_ROUND_TIES: usize = 0x18;
/// The UEFA cup's final tie (0x98).
const UEFA_FINAL_TIE: usize = 7;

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

fn number(s: [u8; 4]) -> i16 {
    i16::from_le_bytes([s[2], s[3]])
}

/// The winner and the loser of the tie at `at` (`FUN_00422a7c`,
/// `FUN_00422b35`: +0xd 0 the first side's).
fn sides(b: &[u8], at: usize) -> ([u8; 4], [u8; 4]) {
    let (h, a) = (id(b, at), id(b, at + 4));
    if b.get(at + 0xd).copied().unwrap_or(0) == 0 { (h, a) } else { (a, h) }
}

/// What the results page of a European day draws of the cups' knock-out
/// rounds (`FUN_0062dfa3`).
pub fn results_day(records: &mut Records, code: u32, random: &mut Random) {
    let day = code & 0x3f;
    if code & KIND_RETURN == EUROPEAN_RETURN {
        match day {
            QUARTERS_DAY => draw_quarters(records, random),
            SEMIS_DAY => draw_semis(records, random),
            FINAL_DAY => draw_final(records),
            _ => {}
        }
        if let Some(r) = UEFA_DAYS.iter().position(|&d| d == day) {
            draw_uefa(records, r, random);
        }
    } else if code & KIND == EUROPEAN {
        match day {
            UEFA_FINAL_ID => crown(records, UEFA_CUP, UEFA_TIES + long_at(records, UEFA_CUP, 4 * UEFA_FINAL_TIE) * PAIRING, UEFA_HOLDER, UEFA_WON),
            CL_FINAL_ID => {
                world_home(records);
                let at = long_at(records, CHAMPIONS, FINAL) * PAIRING;
                crown(records, CHAMPIONS, at, CHAMPIONS_HOLDER, CHAMPIONS_WON);
            }
            _ => {}
        }
    }
}

fn long_at(records: &Records, block: &str, at: usize) -> usize {
    records.block(block).map_or(0, |b| long(b, at))
}

/// The quarter-finals drawn (`FUN_0041c6a9(2)`).
fn draw_quarters(records: &mut Records, random: &mut Random) {
    crate::europe_groups::rank_second(records);
    let order = QUARTER_ORDERS[usize::from(random.below(2) != 0)];
    let Some(b) = records.block_mut(CHAMPIONS) else { return };
    let first = long(b, QUARTERS);
    let row = |b: &[u8], g: usize, place: usize| {
        let at = TABLES_SECOND + g * TABLE + place * ROW;
        (b.get(at + 2).copied().unwrap_or(0), [b.get(at).copied().unwrap_or(0), b.get(at + 1).copied().unwrap_or(0)])
    };
    let mut drawn = Vec::new();
    for (k, &g) in order.iter().enumerate() {
        let at = (first + k) * PAIRING;
        // `FUN_00425300`: the country and the number, the byte between kept.
        for (side, (country, n)) in [(0, row(b, g, 1)), (4, row(b, k, 0))] {
            if let Some(s) = b.get_mut(at + side..at + side + 4) {
                s[0] = country;
                s[2..4].copy_from_slice(&n);
                drawn.push((country, i16::from_le_bytes(n)));
            }
        }
    }
    for (country, n) in drawn {
        clear_drawn(records, country, n);
    }
    records.globals.set_europe_stage(STAGE_QUARTERS);
}

/// The winners of `from`'s ties two by two into `to`'s, each drawn club's
/// +0x744 cleared (`FUN_00422a7c`, `FUN_0063f74a`).
fn advance(records: &mut Records, from: usize, to: usize, ties: usize) {
    let Some(b) = records.block_mut(CHAMPIONS) else { return };
    let (from, to) = (long(b, from), long(b, to));
    let mut drawn = Vec::new();
    for k in 0..ties {
        let (winner, _) = sides(b, (from + k) * PAIRING);
        put_id(b, (to + k / 2) * PAIRING + 4 * (k % 2), winner);
        drawn.push(winner);
    }
    for w in drawn {
        clear_drawn(records, w[0], number(w));
    }
}

/// The semi-finals drawn (`FUN_0041c6a9(5)`), the first's sides then
/// placed by `FUN_00411217(.., 2, 0)`.
fn draw_semis(records: &mut Records, random: &mut Random) {
    advance(records, QUARTERS, SEMIS, 4);
    if let Some(b) = records.block_mut(CHAMPIONS) {
        let first = long(b, SEMIS);
        shuffle_sides(b, first * PAIRING, 2, inverse(&crate::cup_draw::order(2, random)));
    }
    records.globals.set_europe_stage(STAGE_SEMIS);
}

/// The final drawn (`FUN_0041c6a9(6)`).
fn draw_final(records: &mut Records) {
    advance(records, SEMIS, FINAL, 2);
    records.globals.set_europe_stage(STAGE_FINAL);
}

/// The final's winner the world cup's home side (`FUN_0041c6a9(7)`).
fn world_home(records: &mut Records) {
    let Some(b) = records.block(CHAMPIONS) else { return };
    let (winner, _) = sides(b, long(b, FINAL) * PAIRING);
    if let Some(e) = records.block_mut(ENTRANTS) {
        put_id(e, WORLD_HOME, winner);
    }
    clear_drawn(records, winner[0], number(winner));
}

/// A final's winner the cup's holder, the day kept (`FUN_00424207`,
/// `FUN_00424298`).
fn crown(records: &mut Records, block: &str, at: usize, holder: usize, won: usize) {
    let Some(b) = records.block(block) else { return };
    if b.get(at + 0xc).is_none_or(|f| *f == 0) {
        return;
    }
    let (winner, _) = sides(b, at);
    if let Some(h) = records.block_mut(HOLDERS) {
        put_id(h, holder, winner);
    }
    let day = records.globals.day();
    records.globals.put::<u16>(won, day);
}

/// `FUN_00675698`'s list from `FUN_00675630`'s draws: where each went.
fn inverse(order: &[usize]) -> Vec<usize> {
    let mut at = vec![0; order.len()];
    for (slot, &k) in order.iter().enumerate() {
        at[k] = slot;
    }
    at
}

/// The UEFA cup's next round drawn (`FUN_0041fd7e(r)`).
fn draw_uefa(records: &mut Records, r: usize, random: &mut Random) {
    let Some(entrants) = records.block(ENTRANTS).map(<[u8]>::to_vec) else { return };
    let seasons = records.globals.seasons();
    let Some(b) = records.block_mut(UEFA_CUP) else { return };
    let (start, next) = (long(b, 4 * r), long(b, 4 * (r + 1)));
    let ties = match r {
        0 if seasons == 1 => QUALIFIER_TIES_FIRST,
        0 => QUALIFIER_TIES,
        2 => SECOND_ROUND_TIES,
        _ => next.saturating_sub(start),
    };
    let mut placed = Vec::new();
    let mut losers = Vec::new();
    for c in 0..ties {
        let (winner, loser) = sides(b, UEFA_TIES + (start + c) * PAIRING);
        placed.push(winner);
        losers.push(loser);
    }
    let cleared = placed.clone();
    let mut sides = ties;
    if r == 0 {
        let direct = usize::try_from(i16::from_le_bytes([entrants[DIRECT_COUNT], entrants[DIRECT_COUNT + 1]])).unwrap_or(0);
        placed.extend((0..direct).map(|k| id(&entrants, DIRECT + 4 * k)));
        let mut k = 0;
        while placed.len() < FIRST_ROUND_SIDES {
            placed.push(id(&entrants, LOSERS + 4 * k));
            k += 1;
        }
        sides = FIRST_ROUND_SIDES;
    } else if r == 2 {
        let mut k = 0;
        while placed.len() < THIRD_ROUND_SIDES {
            placed.push(id(&entrants, THIRDS + 4 * k));
            k += 1;
        }
        sides = THIRD_ROUND_SIDES;
    }
    for (c, side) in placed.iter().enumerate() {
        put_id(b, UEFA_TIES + (next + c / 2) * PAIRING + 4 * (c % 2), *side);
    }
    let perm = if r == 0 { spread(sides, random) } else { inverse(&crate::cup_draw::order(sides, random)) };
    shuffle_sides(b, UEFA_TIES + next * PAIRING, sides, perm);
    for l in losers {
        set_club_flags(records, l[0], number(l), 0, IN_EUROPE);
    }
    for w in cleared {
        clear_drawn(records, w[0], number(w));
    }
    records.globals.set_uefa_round(r as i16 + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    /// A new season's European days played to their end: every round of
    /// both cups takes the previous one's winners, the counters reach
    /// their last values and the finals' winners hold the cups.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_rounds_are_drawn_and_the_winners_crowned() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("NewSeason000.an3")).unwrap()).unwrap();
        let mut random = Random::new(7);
        crate::europe_entry::draw_uefa_qualifiers(&mut r, &mut random);
        let code = |d: usize| data.calendar.entry(0, d);
        let mut checked = 0;
        for d in 0..364 {
            if code(d) & KIND != EUROPEAN {
                continue;
            }
            crate::europe_day::play_day(&mut r, &data.calendar, d, &mut random);
            let id_ = code(d) & 0x3f;
            if code(d) & KIND_RETURN == EUROPEAN_RETURN && UEFA_DAYS.contains(&id_) && id_ != 3 && id_ != 7 {
                // The round's winners, all of them, make the next round.
                let b = r.block(UEFA_CUP).unwrap();
                let round = UEFA_DAYS.iter().position(|&x| x == id_).unwrap();
                let (start, next) = (long(b, 4 * round), long(b, 4 * (round + 1)));
                let mut winners: Vec<[u8; 4]> = (start..next).map(|k| sides(b, UEFA_TIES + k * PAIRING).0).collect();
                let mut drawn: Vec<[u8; 4]> =
                    (0..next - start).map(|c| id(b, UEFA_TIES + (next + c / 2) * PAIRING + 4 * (c % 2))).collect();
                winners.sort();
                drawn.sort();
                assert_eq!(winners, drawn, "UEFA round {round}'s winners");
                assert_eq!(r.globals.uefa_round(), round as i16 + 1);
                checked += 1;
            }
        }
        assert_eq!(checked, 5);
        assert_eq!(r.globals.uefa_round(), 7);
        assert_eq!(r.globals.europe_stage(), STAGE_FINAL);
        let cl = r.block(CHAMPIONS).unwrap();
        let (quarters, semis, fin) = (long(cl, QUARTERS), long(cl, SEMIS), long(cl, FINAL));
        let mut semi: Vec<[u8; 4]> = (0..4).map(|k| id(cl, semis * PAIRING + (k / 2) * PAIRING + 4 * (k % 2))).collect();
        let mut won: Vec<[u8; 4]> = (0..4).map(|k| sides(cl, (quarters + k) * PAIRING).0).collect();
        semi.sort();
        won.sort();
        assert_eq!(semi, won, "the quarter-finals' winners in the semi-finals");
        let finalists = [id(cl, fin * PAIRING), id(cl, fin * PAIRING + 4)];
        assert_eq!(finalists, [sides(cl, semis * PAIRING).0, sides(cl, (semis + 1) * PAIRING).0]);
        let champion = sides(cl, fin * PAIRING).0;
        assert_ne!(champion, [0; 4]);
        assert_eq!(id(r.block(HOLDERS).unwrap(), CHAMPIONS_HOLDER), champion);
        assert_eq!(id(r.block(ENTRANTS).unwrap(), WORLD_HOME), champion);
        let u = r.block(UEFA_CUP).unwrap();
        let uefa = sides(u, UEFA_TIES + long(u, 4 * UEFA_FINAL_TIE) * PAIRING).0;
        assert_ne!(uefa, [0; 4]);
        assert_eq!(id(r.block(HOLDERS).unwrap(), UEFA_HOLDER), uefa);
    }
}

#[cfg(test)]
mod kept {
    use super::*;
    use a3_files::an3::Save;

    /// Every kept save past the original's quarter-finals' draw has them
    /// as the port draws them: each group's second at home to a first, the
    /// groups in one of the two orders; past its semi-finals' draw, the
    /// quarter-finals' winners two by two.
    #[test]
    fn the_original_draws_the_quarter_finals_as_the_port() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let keeps = std::path::PathBuf::from(home).join(".local/share/anstoss-3.1/saves-kept");
        let mut seen = 0;
        for name in ["A.an3", "A2.an3", "Ap.an3", "S2.an3", "S2c.an3", "S2c3.an3", "S2late.an3", "S2late3.an3", "SeasonEnd364.an3", "Toni.an3", "Office.an3", "Forl.an3"] {
            let Some(r) = Save::read(&keeps.join(name)).ok().and_then(|s| Records::from_save(s).ok()) else { continue };
            let stage = r.globals.europe_stage();
            let b = r.block(CHAMPIONS).unwrap();
            if stage < STAGE_QUARTERS {
                continue;
            }
            let first = long(b, QUARTERS);
            let row = |g: usize, place: usize| {
                let at = TABLES_SECOND + g * TABLE + place * ROW;
                (b[at + 2], i16::from_le_bytes([b[at], b[at + 1]]))
            };
            let side = |at: usize| (b[at], number(id(b, at)));
            let fits = QUARTER_ORDERS.iter().any(|order| {
                (0..4).all(|k| side((first + k) * PAIRING) == row(order[k], 1) && side((first + k) * PAIRING + 4) == row(k, 0))
            });
            assert!(fits, "{name}: the quarter-finals");
            if stage >= STAGE_SEMIS {
                let semis = long(b, SEMIS);
                for t in 0..2 {
                    let mut drawn = [id(b, (semis + t) * PAIRING), id(b, (semis + t) * PAIRING + 4)];
                    let mut won = [sides(b, (first + 2 * t) * PAIRING).0, sides(b, (first + 2 * t + 1) * PAIRING).0];
                    drawn.sort();
                    won.sort();
                    assert_eq!(drawn, won, "{name}: semi-final {t}");
                }
            }
            seen += 1;
        }
        assert!(seen > 0, "no kept save among the saves past the quarter-finals' draw");
    }
}
