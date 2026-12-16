//! Which way a club's fans' class (club +0xec, team +0x11c) leans for the
//! season's turn: the byte beside it (club +0xed, team +0x11d), which
//! `FUN_0078fa0d` reads to step the class. Every league match sets it
//! again for both sides (`FUN_0078f8ff`, home first, in `FUN_007108d3`'s
//! loop after the league is written back with `FUN_0069238b`), so a save
//! taken after a matchday holds the lean the table gave each club.

use crate::league::{self, LeagueTables};
use crate::records::Records;

const LEAN: usize = 0x11d;
/// Three two-bit counts (club +0xee) that `FUN_00698dbf` sums.
const COUNTS: usize = 0x11e;
/// Five flags (club +0xef) that `FUN_00698e6b` asks all set.
const FLAGS: usize = 0x11f;
const ALL_FLAGS: u8 = 0x1f;
/// A signed swing (club +0x10e) that leans the class down below -3 and up
/// above 3.
const SWING: usize = 0x137;
/// The season's flags; bit 2 the club was promoted (`FUN_0069a1e1`).
const SEASON_FLAGS: usize = 0x110;
const PROMOTED: u16 = 4;
/// The ground's byte the lean starts from: `FUN_00638335` copies the first
/// 0xd0 bytes past the stadium's header (`FUN_007190c8` with part 0) and
/// the rule reads the copy's +0x67, the stadium block's +0x67.
const STADIUM_AT: u32 = 0x1a48138;
const STADIUM_BYTE: usize = 0x67;

/// Sets the lean of `club` after its league match (`FUN_0078f8ff`).
/// `matchdays` is the league's count as the match has written it back,
/// which `FUN_00692744` reads.
pub fn after_match(records: &mut Records, tables: &LeagueTables, (country, number): (u16, u16), matchdays: usize) {
    let ground = records
        .team_index(country, number)
        .and_then(|i| records.block(&format!("{STADIUM_AT:#x}[{i}]")))
        .and_then(|b| b.get(STADIUM_BYTE).copied());
    let Some(team) = records.team(country, number) else { return };
    // The original copies a foreign club's ground from another table;
    // only the played leagues come here, so a club without a ground
    // block keeps its byte.
    let Some(ground) = ground else { return };
    let counts = team.get::<u8>(COUNTS);
    let summed = (counts & 3) + ((counts >> 2) & 3) + ((counts >> 4) & 3);
    let mut lean = u8::from(ground == 0);
    if summed >= 3 {
        lean = 2;
    } else if team.get::<u8>(FLAGS) & ALL_FLAGS == ALL_FLAGS {
        lean = 3;
    } else if team.get::<i8>(SWING) < -3 {
        lean = 6;
    } else if team.get::<i8>(SWING) > 3 {
        lean = 7;
    }
    if team.get::<u16>(SEASON_FLAGS) & PROMOTED != 0
        && matchdays as i16 > 5
        && counts & 3 == 0
        && league::above_target(records, tables, team) as i16 > 5
    {
        lean = 5;
    }
    if let Some(t) = records.team_mut(country, number) {
        t.put::<u8>(LEAN, lean);
    }
}
