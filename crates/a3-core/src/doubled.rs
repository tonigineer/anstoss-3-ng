//! The players a game lists in two places at once — the check the
//! original's loader runs over every save it reads (`CDiLoad::FUN_0066f1ee`,
//! called with 1 at the end of `FUN_00678f07`). It counts every id in the
//! squads, the amateur pools, the youth teams, the free players and the
//! pool at 0xb628d8; one counted twice opens a message box, "Einige Spieler
//! doppelt", which has no owner and waits on the load dialog's own thread,
//! and then `FUN_0066e8f1` mends the lists. Under the probe nothing answers
//! that box, so a save of the replica's that lists a player twice never
//! leaves the original's load dialog 424.

use crate::records::{Records, TEAMS};

/// The ids the count covers (0x426d, the size of its table).
const COUNTED: usize = 0x426d;
/// The clubs that have an amateur pool and a youth team.
const CLUBS: usize = 0x10c;
/// A club's amateur pool (`0x8dd4c8[i]` from +0x20, as in
/// [`crate::youth`]): the five amateurs stand behind the five who moved
/// up, and only ids above nought count.
const AMATEURS_AT: u32 = 0x8dd4c8;
const AMATEURS: usize = 0xa;
const AMATEUR_COUNT: usize = 5;
/// A club's youth team (`0xb71b48[i]` from +0x20): its count, its ids.
const YOUTH_AT: u32 = 0xb71b48;
const YOUTH_COUNT: usize = 7;
const YOUTHS: usize = 0xa;
/// The free players (`DAT_00b68ea8`) and the pool behind 0xb628d8's first
/// 0x3c bytes (`DAT_00b62914`): entries of four bytes with the id first,
/// nought for none.
const FREE_AT: &str = "0xb68ea8";
const FREE: usize = 9000;
const POOL_AT: &str = "0xb628d8";
const POOL: (usize, usize) = (0x3c, 0x1964);
const ENTRY: usize = 4;

/// The ids listed more than once, in order.
pub fn doubled(records: &Records) -> Vec<u16> {
    let mut count = vec![0u8; COUNTED];
    let mut add = |id: i16| {
        if let Some(n) = usize::try_from(id).ok().and_then(|id| count.get_mut(id)) {
            *n = n.saturating_add(1);
        }
    };
    let word = |block: &[u8], at: usize| block.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    for (t, team) in records.teams.iter().enumerate().take(TEAMS) {
        for id in team.players() {
            add(id as i16);
        }
        if t >= CLUBS {
            continue;
        }
        if let Some(pool) = records.block(&format!("{AMATEURS_AT:#x}[{t}]")) {
            (0..AMATEUR_COUNT).map(|i| word(pool, AMATEURS + 2 * i)).filter(|&id| id > 0).for_each(&mut add);
        }
        if let Some(youth) = records.block(&format!("{YOUTH_AT:#x}[{t}]")) {
            let n = youth.get(YOUTH_COUNT).copied().unwrap_or(0);
            (0..usize::from(n)).map(|i| word(youth, YOUTHS + 2 * i)).for_each(&mut add);
        }
    }
    for (name, (from, entries)) in [(FREE_AT, (0, FREE)), (POOL_AT, POOL)] {
        if let Some(list) = records.block(name) {
            (0..entries).map(|i| word(list, from + ENTRY * i)).filter(|&id| id != 0).for_each(&mut add);
        }
    }
    (0..COUNTED).filter(|&id| count[id] > 1).map(|id| id as u16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_man_in_two_squads_or_a_squad_and_the_free_list_counts_twice() {
        let mut records = Records::blank();
        records.teams[0].set_players(&[5, 6, 7]);
        records.teams[300].set_players(&[6]);
        records.block_mut(FREE_AT).unwrap()[4 * 10..4 * 10 + 2].copy_from_slice(&7i16.to_le_bytes());
        records.block_mut(&format!("{AMATEURS_AT:#x}[1]")).unwrap()[AMATEURS..AMATEURS + 2].copy_from_slice(&5i16.to_le_bytes());
        assert_eq!(doubled(&records), [5, 6, 7]);
        records.teams[300].set_players(&[]);
        records.block_mut(FREE_AT).unwrap()[4 * 10..4 * 10 + 2].fill(0);
        records.block_mut(&format!("{AMATEURS_AT:#x}[1]")).unwrap()[AMATEURS..AMATEURS + 2].fill(0);
        assert_eq!(doubled(&records), Vec::<u16>::new());
    }
}
