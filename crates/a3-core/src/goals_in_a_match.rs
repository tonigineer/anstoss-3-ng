//! The most goals one man scored in a match, a list of each country by
//! its slot ("Meiste Tore in einem Spiel", `CMeisteToreInSpielSpieler`,
//! `0xaf2fac[slot]`: twenty rows of 0x16 bytes), never cleared. After
//! each first-league match (`FUN_007108d3`'s `FUN_007250cb`, right after
//! the clean sheets) the home side's scorers in squad order, then the
//! visitors', are offered (`FUN_00723a09`) to the list of the home
//! club's country, each with the other side as his opponent; a man
//! already listed keeps one row ([`crate::day_tables::offer`], by his
//! goals, `0x7239bc`).

use crate::records::{Player, Records};

const LIST: u32 = 0xaf2fac;
const ROWS: usize = 20;
const ROW: usize = 0x16;
/// A row's goals.
const GOALS: usize = 6;
/// The man's goals of the match (R+0x277, the live object's +0xc3).
const MATCH_GOALS: usize = 0x277;
/// The nickname is shown instead of his names (R+0x1b4 bit 31,
/// `FUN_006feadd`).
const NICKNAME_SHOWN: u32 = 0x8000_0000;
/// The row's bytes the builder never writes, and where in a club's
/// trophy record ([`crate::trophies`]) the stack holds them from.
const LEFT_OVER: [(usize, usize); 8] =
    [(9, 0x55), (0xd, 0x59), (0x10, 0x5c), (0x11, 0x5d), (0x12, 0x5e), (0x13, 0x5f), (0x14, 0x60), (0x15, 0x61)];

/// A league match's scorers offered, home first (`FUN_007250cb`); only a
/// first-league club at home (club +0x105) offers any.
pub fn after_match(records: &mut Records, country: u16, home: u16, away: u16) {
    if records.team(country, home).is_none_or(|t| t.level() != 0) {
        return;
    }
    let slot = usize::from(records.countries.slot(usize::from(country)));
    // The row is built in a frame of `FUN_00723a09` that lies where the
    // match's last booking into the trophy records (`FUN_007108d3`'s
    // second `FUN_006406af`, the visitors') held the visitors' record, so
    // the bytes it leaves unwritten are that record's.
    let visitors = crate::trophies::history(records, country, away);
    let left = visitors.bytes();
    for (side, other) in [(home, away), (away, home)] {
        let squad = records.team(country, side).map_or_else(Vec::new, |t| t.players());
        for id in squad {
            let Some(mut r) = records.player(id).and_then(|p| row(p, id, country, other)) else { continue };
            for (at, from) in LEFT_OVER {
                r[at] = left[from];
            }
            if let Some(list) = records.block_mut(&format!("{LIST:#x}[{slot}]")).and_then(|b| b.get_mut(..ROWS * ROW)) {
                crate::day_tables::offer(list, &r, |e| i32::from(i16::from_le_bytes([e[GOALS], e[GOALS + 1]])));
            }
        }
    }
}

/// A scorer's row (`FUN_00723a09`): his id, his first and last name or
/// nought and his nickname, his goals, his own club (a byte and a word)
/// and the opponent's (the same).
fn row(p: &Player, id: u16, country: u16, other: u16) -> Option<[u8; ROW]> {
    let goals = p.get::<u8>(MATCH_GOALS);
    if goals == 0 {
        return None;
    }
    let (first, last) = if p.shown() & NICKNAME_SHOWN != 0 { (0, p.nickname()) } else { (p.first_name(), p.last_name()) };
    let [own_country, own_number] = p.club();
    let mut r = [0u8; ROW];
    r[..2].copy_from_slice(&id.to_le_bytes());
    r[2..4].copy_from_slice(&first.to_le_bytes());
    r[4..6].copy_from_slice(&last.to_le_bytes());
    r[GOALS..GOALS + 2].copy_from_slice(&u16::from(goals).to_le_bytes());
    r[8] = own_country;
    r[0xa..0xc].copy_from_slice(&u16::from(own_number).to_le_bytes());
    r[0xc] = (country & 0xff) as u8;
    r[0xe..0x10].copy_from_slice(&(other & 0xff).to_le_bytes());
    Some(r)
}
