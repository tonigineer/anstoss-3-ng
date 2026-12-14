//! The shirt numbers a human club's manager gives out himself: all of
//! them from the season's preparation ("Rückennummern verteilen", dialog
//! 170, `CRueckennummernZuweisen`), and a new signing's at his turn
//! (dialog 168, `CRueckennummerNeuerSpieler`). Both write the number
//! straight into the man's record (+0x26 of the player object, R+0x223).

use std::ops::RangeInclusive;

use crate::records::Records;

/// The numbers the preparation's slider runs over
/// (`CRueckennummernZuweisen::FUN_0053867f`, `FUN_007ad9f3(1, 99)`), and
/// those a new signing may take (`FUN_00537e73`'s loop from 1 below 100).
pub const NUMBERS: RangeInclusive<u8> = 1..=99;

/// Whether another of the squad wears his number: his row of the
/// preparation's list stands red (`FUN_0053887a`, colour 0xff).
pub fn shared(records: &Records, squad: &[u16], id: u16) -> bool {
    let Some(own) = records.player(id).map(|r| r.shirt()) else { return false };
    squad.iter().any(|&p| p != id && records.player(p).is_some_and(|r| r.shirt() == own))
}

/// Whether every man of the squad wears a number and none another's: the
/// preparation's dialog closes on its OK only then, else it alerts
/// (`FUN_00538c86`).
pub fn all_given(records: &Records, squad: &[u16]) -> bool {
    squad.iter().all(|&id| records.player(id).is_some_and(|r| r.shirt() != 0) && !shared(records, squad, id))
}

/// The numbers no man of the squad wears, the lowest first: nought counts
/// as worn (`FUN_005381a3`), and the new signing's dialog lists the rest
/// of one to ninety-nine (`FUN_00537e73`).
pub fn free(records: &Records, squad: &[u16]) -> Vec<u8> {
    let worn: Vec<u8> = squad.iter().filter_map(|&p| records.player(p)).map(|r| r.shirt()).collect();
    NUMBERS.filter(|n| !worn.contains(n)).collect()
}

/// The squad's men without a number, in its order: the club manager's
/// turn opens the new signing's dialog for each (`FUN_00650b84`'s loop
/// over club +0xb50, the turns before the matches `FUN_00652a86` and
/// `FUN_0065337e` likewise). A transfer or a loan to a human's club
/// leaves the number at nought (`FUN_0070db4b`).
pub fn unnumbered(records: &Records, squad: &[u16]) -> Vec<u16> {
    squad.iter().copied().filter(|&id| records.player(id).is_some_and(|r| r.shirt() == 0)).collect()
}

/// His number, as the dialogs' sliders set it.
pub fn give(records: &mut Records, id: u16, number: u8) {
    if let Some(r) = records.player_mut(id) {
        r.set_shirt(number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn squad_of(numbers: &[u8]) -> (Records, Vec<u16>) {
        let mut records = Records::blank();
        let squad: Vec<u16> = (1..=numbers.len() as u16).collect();
        for (&id, &n) in squad.iter().zip(numbers) {
            give(&mut records, id, n);
        }
        (records, squad)
    }

    #[test]
    fn a_number_twice_or_none_keeps_the_dialog_open() {
        let (records, squad) = squad_of(&[1, 2, 3]);
        assert!(all_given(&records, &squad));
        assert!(!shared(&records, &squad, 2));
        let (records, squad) = squad_of(&[1, 2, 2]);
        assert!(!all_given(&records, &squad));
        assert!(shared(&records, &squad, 2) && shared(&records, &squad, 3) && !shared(&records, &squad, 1));
        let (records, squad) = squad_of(&[1, 0, 3]);
        assert!(!all_given(&records, &squad));
        assert_eq!(unnumbered(&records, &squad), vec![2]);
    }

    #[test]
    fn a_new_signing_picks_from_the_numbers_nobody_wears() {
        let (records, squad) = squad_of(&[1, 0, 3, 99, 120]);
        let free = free(&records, &squad);
        assert_eq!(free[..3], [2, 4, 5]);
        assert_eq!(free.len(), 96);
        assert!(!free.contains(&99) && !free.contains(&0));
    }
}
