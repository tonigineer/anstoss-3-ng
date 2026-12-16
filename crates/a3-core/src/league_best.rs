//! Each league's best man at every position, found anew as the week
//! starts (`FUN_0064e40f`'s `FUN_0072582e`, right after the load's hold
//! is tested): the main country's leagues, then every further country's
//! first (`FUN_007256af`). The league's list (`0xb0affc` by its list
//! index, ten entries of 14 bytes, read by
//! [`crate::statistics::league_stars`]) is cleared, then its clubs in the
//! league's order hand in their squads' men in squad order: a man passed
//! over (`FUN_00706a7e`) does not count, any other takes his main
//! position's place when he is stronger (`FUN_006a115b`) than the man
//! holding it, so of equals the first found keeps it. Nothing is drawn.

use crate::opponent::League;
use crate::records::{Player, Records};

const STARS: u32 = 0xb0affc;
const PLACES: usize = crate::statistics::STAR_PLACES;
const ENTRY: usize = 14;
/// An entry's strength, in tenths.
const STRENGTH: usize = 6;
/// R+0x271's top two bits at 1: he is passed over.
const PASSED_OVER: u8 = 1;
/// The nickname is shown instead of his names (R+0x1b4 bit 31,
/// `FUN_006feadd`).
const NICKNAME_SHOWN: u32 = 0x8000_0000;

/// The week's lists of the leagues played (`FUN_0072582e`).
pub fn week_start(records: &mut Records) {
    let globals = &records.globals;
    let main = u16::try_from(globals.main_country()).unwrap_or(0);
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let others: Vec<u16> = globals.more_countries()[..more].iter().map(|&c| c as u16).collect();
    let levels = records.countries.leagues(usize::from(main)).max(0) as u8;
    for level in 0..levels {
        rebuild(records, main, level);
    }
    for country in others {
        rebuild(records, country, 0);
    }
}

/// A league's list anew (`FUN_007256af`).
fn rebuild(records: &mut Records, country: u16, level: u8) {
    let Some(index) = crate::statistics::league_of(records, country, level) else { return };
    let numbers: Vec<i16> = match League::of(records, country, level) {
        Some(l) => (0..l.teams()).map(|i| l.team(i)).collect(),
        None => return,
    };
    let mut list = [0u8; PLACES * ENTRY];
    for number in numbers {
        let Some(team) = records.team(country, number as u16) else { continue };
        for id in team.players() {
            let Some(p) = records.player(id).filter(|p| p.picks() >> 6 != PASSED_OVER) else { continue };
            let Some(place) = usize::from(p.positions()[0]).checked_sub(1).filter(|&k| k < PLACES) else { continue };
            let strength = crate::lineup::strength(&crate::load::player(records, p), crate::load::fitness(p), p.doping()) as i16;
            let entry = &mut list[place * ENTRY..(place + 1) * ENTRY];
            if strength > i16::from_le_bytes([entry[STRENGTH], entry[STRENGTH + 1]]) {
                write(entry, records, p, id, (country, number), strength);
            }
        }
    }
    if let Some(block) = records.block_mut(&format!("{STARS:#x}[{index}]")).and_then(|b| b.get_mut(..PLACES * ENTRY)) {
        block.copy_from_slice(&list);
    }
}

/// A man's entry (`FUN_00726a3a`): his id, his first and last name or
/// nought and his nickname, his strength, the club handing him in (its
/// country a byte, the byte behind it left as the clear left it, and its
/// number) and his age (`FUN_006ff01b`).
fn write(entry: &mut [u8], records: &Records, p: &Player, id: u16, (country, number): (u16, i16), strength: i16) {
    let (first, last) = if p.shown() & NICKNAME_SHOWN != 0 { (0, p.nickname()) } else { (p.first_name(), p.last_name()) };
    let age = crate::free_agents::age(records, p) as i16;
    entry[..2].copy_from_slice(&id.to_le_bytes());
    entry[2..4].copy_from_slice(&first.to_le_bytes());
    entry[4..6].copy_from_slice(&last.to_le_bytes());
    entry[STRENGTH..STRENGTH + 2].copy_from_slice(&strength.to_le_bytes());
    entry[8] = (country & 0xff) as u8;
    entry[0xa..0xc].copy_from_slice(&(number & 0xff).to_le_bytes());
    entry[0xc..0xe].copy_from_slice(&age.to_le_bytes());
}
