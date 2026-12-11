//! The player-manager who has to hang up his boots (`CSpielertrainer45Jahre`,
//! dialog 221 "Rücktritt als Spieler"): as the season's half weeks reach
//! 0x61 the day's ticker runs [`retire`] (`FUN_005697bf`, a step of
//! `FUN_006da3a9`'s states 4 and 0xe). It walks the humans in play order
//! (`FUN_006a421a`) and takes every one of them past 43 years of age
//! (`FUN_006a54d0` on his record's birthday at +0x2e), still a player
//! (his object's +0x26, the record's +0x2e8, standing at 1) and named to a
//! club (+0x1e), out of that club's squad ([`a3_core::career::player_manager_leaves`],
//! `FUN_0070ddbf`) and marks him a player no longer (the same byte to 2,
//! which only this step ever writes). Each of them is told of it on his own:
//! one event 0xb3 per man (`FUN_00650669` with his number at +0x1a), which
//! the start dialog runs modally as dialog 221 (`FUN_00569892`) and whose
//! answer it drops.

use crate::records::Records;

/// The half week the step runs in (`DAT_00b5cbd2 == 0x61`).
pub const HALF_WEEK: u16 = 0x61;
/// Past this age a player-manager must stop (`0x2b`).
const OVER_YEARS: i32 = 43;
/// Still a player-manager, and what the step leaves behind.
const PLAYING: i16 = 1;
pub const RETIRED: i16 = 2;

/// The player-managers past 43 of the humans in play order, in that order:
/// each leaves his club's squad and plays no more, and the start dialog
/// tells him of it.  The slots returned are the humans', by their number.
pub fn retire(records: &mut Records) -> Vec<usize> {
    let order = records.globals.order();
    let humans = &order[..usize::from(records.globals.humans()).min(order.len())];
    let today = crate::free_agents::today(records);
    let mut told = Vec::new();
    for &human in humans {
        let Ok(slot) = usize::try_from(human - 1) else { continue };
        let Some(m) = records.managers.get(slot) else { continue };
        if m.playing() != PLAYING || m.country() == 0 {
            continue;
        }
        let born =
            chrono::NaiveDate::from_ymd_opt(i32::from(m.birth_year()), u32::from(m.birth_month()), u32::from(m.birth_day()));
        if today.map_or(0, |d| crate::autolineup::age(born, d)) <= OVER_YEARS {
            continue;
        }
        let club = (m.country() as u8, m.team());
        crate::career::player_manager_leaves(records, slot, club);
        if let Some(m) = records.managers.get_mut(slot) {
            m.set_playing(RETIRED);
        }
        told.push(slot);
    }
    told
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The man past 43 still a player at his club hangs up his boots; the
    /// younger, the one who played no more and the one without a club are
    /// left where they stand.
    #[test]
    fn only_the_player_manager_past_43_stops_playing() {
        let mut records = Records::blank();
        records.globals.set_humans(4);
        records.globals.set_order([1, 2, 3, 4]);
        records.globals.set_date([15, 8, 2025]);
        // 45 on the day, and 43: past 43 only the first counts.
        for (slot, year) in [(0usize, 1980), (1, 1982), (2, 1980), (3, 1980)] {
            let m = &mut records.managers[slot];
            m.set_birth_day(1);
            m.set_birth_month(1);
            m.set_birth_year(year);
            m.set_playing(PLAYING);
            if slot != 3 {
                m.set_country(1);
                m.set_team(2);
            }
        }
        // The one who stopped playing before keeps his 0.
        records.managers[2].set_playing(0);
        assert_eq!(retire(&mut records), [0]);
        assert_eq!(records.managers[0].playing(), RETIRED);
        assert_eq!(records.managers[1].playing(), PLAYING);
        assert_eq!(records.managers[2].playing(), 0);
        assert_eq!(records.managers[3].playing(), PLAYING);
    }
}
