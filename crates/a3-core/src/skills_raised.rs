//! The points a raised standing leaves a man on his abilities
//! (`CEigenschaftenSteig`, dialog 375 "Steigerung der Fähigkeiten",
//! `IDD_EIGENSCHAFTEN_STEIG`): when the week's judging ([`crate::judging`])
//! raised his standing, his number went out as event 0x106, and the start
//! dialog's handler opens this dialog for him — but only while the new
//! standing leaves him points at all (`CMyStartDialog::FUN_004f5ff9`'s
//! guard `FUN_006a61e5() * 7 + (mgr +0x2f - 1) * -5 > 0`).
//!
//! His abilities table is one row of seven values per standing, rows 0
//! to 15 (record +0x34). The row of the standing last told — the +0x24
//! byte [`crate::judging`] writes before it changes his level — is what
//! the dialog shows; when that row is not whole, its seven not the sum
//! that standing was worth, the dialog takes the first whole row under
//! his standing, his own row never tried, and noughts when it finds none
//! or his standing is nought (`FUN_0048ca5c`, `FUN_0048c9ba`). Each of
//! the seven sliders stands at the value it was given and reaches to 15:
//! the abilities only ever rise (`FUN_007ad9f3(start, 15)`). OK, the one
//! button, carries the chosen values into his standing's row and rebuilds
//! the incomplete rows between it and the told standing's from the row
//! one above — every value over the told row's stepping down one, those
//! standing at or under it counted — and then takes as many of the
//! counted off again from the front, seven sweeps over (`FUN_0048d2a0`).

use crate::records::Manager;

/// The standing whose row was last told and shows (`FUN_006a634d`; the
/// record's +0x24, written by `FUN_006a6327` as [`crate::judging`] found
/// his standing — the same byte its `STANDING_AT` keeps).
const STANDING_AT: usize = 0x24;
/// His playing strength as a player-manager (the manager object's +0x2f,
/// record +0x33: 1 to 7, and 0 where he never stood as a player).
const STRENGTH_AT: usize = 0x33;

/// What the standing is worth to him (`FUN_004f5ff9`'s guard, the
/// dialog's allowed sum at +0x1960, and `FUN_0048d5d1`'s counting):
/// seven to the standing, less five for every point of strength past the
/// first, never under nought.
pub fn points(standing: i32, strength: u8) -> i32 {
    (standing * 7 + (i32::from(strength) - 1) * -5).max(0)
}

/// His points at his standing and at the standing of the row last told;
/// the difference of the two stands by the seven sliders
/// (`FUN_0048ca5c`).
pub fn points_of(manager: &Manager) -> (i32, i32) {
    let strength = manager.get::<u8>(STRENGTH_AT);
    let told = i32::from(manager.get::<u8>(STANDING_AT));
    (points(manager.standing(), strength), points(told, strength))
}

/// Whether the row of `standing` is whole: its seven add to what that
/// standing was worth (`FUN_0048c9ba`; no row under 1 is asked).
fn whole(manager: &Manager, standing: i32) -> bool {
    if standing < 1 {
        return true;
    }
    let rows = manager.abilities();
    let Some(row) = usize::try_from(standing).ok().and_then(|r| rows.get(r)) else {
        return false;
    };
    let sum: i32 = row.iter().map(|&v| i32::from(v)).sum();
    sum == points(standing, manager.get::<u8>(STRENGTH_AT))
}

/// The seven values the dialog opens with (`FUN_0048ca5c`): the row of
/// the standing last told while it is whole, else the first whole row
/// under his standing — his own row never tried — and noughts when he
/// has no standing or no whole row at all.
pub fn open_row(manager: &Manager) -> [i16; 7] {
    let standing = manager.standing();
    if standing < 1 {
        return [0; 7];
    }
    let mut row = i32::from(manager.get::<u8>(STANDING_AT));
    if !whole(manager, row) {
        row = standing;
        loop {
            row -= 1;
            if row < 1 || whole(manager, row) {
                break;
            }
        }
    }
    if row < 1 {
        [0; 7]
    } else {
        let rows = manager.abilities();
        usize::try_from(row).ok().and_then(|r| rows.get(r)).copied().unwrap_or([0; 7])
    }
}

/// OK (`OnClicked_IDC_EIGEN_BEF_OK_0048d2a0`): the chosen seven go into
/// the row of his standing; of the rows between it and the standing last
/// told, every one that is not whole — counting down from just under his
/// own — is built from the row one above it, each value over the told
/// row's stepping down one and those at or under it (or nought) counted,
/// and as many of the counted are then taken off again, from the first
/// ability on, in seven sweeps over the row.
pub fn commit(manager: &mut Manager, chosen: [i16; 7]) {
    let strength = manager.get::<u8>(STRENGTH_AT);
    let standing = usize::try_from(manager.standing()).unwrap_or(0);
    let told = usize::from(manager.get::<u8>(STANDING_AT));
    let mut rows = manager.abilities();
    if let Some(row) = rows.get_mut(standing) {
        *row = chosen;
    }
    let base = rows[told.min(rows.len() - 1)];
    let mut row = standing;
    loop {
        if row == 0 {
            break;
        }
        row -= 1;
        if row <= told {
            break;
        }
        let want = points(i32::try_from(row).unwrap_or(0), strength);
        if rows[row].iter().map(|&v| i32::from(v)).sum::<i32>() == want {
            continue;
        }
        let mut counted = 0;
        for c in 0..7 {
            rows[row][c] = rows[row + 1][c];
            if rows[row][c] == 0 || rows[row][c] <= base[c] {
                counted += 1;
            } else {
                rows[row][c] -= 1;
            }
        }
        for _ in 0..7 {
            for c in 0..7 {
                if counted == 0 {
                    break;
                }
                if base[c] < rows[row][c] {
                    rows[row][c] -= 1;
                    counted -= 1;
                }
            }
        }
    }
    manager.set_abilities(rows);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager(level: u8, strength: u8, told: u8) -> Manager {
        let mut m = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        m.set_level(level);
        m.put::<u8>(STRENGTH_AT, strength);
        m.put::<u8>(STANDING_AT, told);
        m
    }

    /// Strength past the first takes five off every standing, and
    /// noughts stay noughts.
    #[test]
    fn points_follow_the_standing_and_his_strength() {
        assert_eq!(points(0, 1), 0);
        assert_eq!(points(1, 1), 7);
        assert_eq!(points(4, 7), 0);
        assert_eq!(points(5, 7), 5);
    }

    /// The dialog opens at the told standing's row; when that row is not
    /// whole it falls to the first whole row under his standing, never
    /// his own, and to noughts where none is whole.
    #[test]
    fn it_opens_at_the_told_row_or_the_first_whole_one_under_it() {
        let mut m = manager(3, 1, 2);
        let mut rows = m.abilities();
        rows[2] = [3, 3, 3, 2, 2, 1, 1]; // 15, not the 14 a standing 2 is worth
        rows[1] = [1, 1, 1, 1, 1, 1, 1]; // whole: the seven of a standing 1
        m.set_abilities(rows);
        assert_eq!(open_row(&m), [1, 1, 1, 1, 1, 1, 1]);
        assert_eq!(points_of(&m), (21, 14));
        // Nothing whole under his standing, and his own row never tried.
        let m = manager(3, 1, 3);
        assert_eq!(open_row(&m), [0; 7]);
    }

    /// OK writes his standing's row and rebuilds the incomplete rows
    /// between it and the told standing's out of the row above, back
    /// under that row's values.
    #[test]
    fn ok_writes_his_row_and_rebuilds_the_rows_under_it() {
        let mut m = manager(3, 1, 0);
        let mut rows = m.abilities();
        rows[2] = [9, 5, 0, 0, 0, 0, 0]; // whole: 14 for a standing 2
        rows[1] = [3, 2, 1, 0, 0, 0, 0]; // 6, not the seven a standing 1 is worth
        m.set_abilities(rows);
        commit(&mut m, [3; 7]); // his standing 3 is worth 21
        let rows = m.abilities();
        assert_eq!(rows[3], [3; 7]);
        assert_eq!(rows[2], [9, 5, 0, 0, 0, 0, 0]);
        // Copied down from the row above — 8 and 4, five noughts counted —
        // then three sweeps took the counted off the two that stand over.
        assert_eq!(rows[1], [5, 2, 0, 0, 0, 0, 0]);
    }
}
