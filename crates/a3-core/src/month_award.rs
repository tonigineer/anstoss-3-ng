//! The trainer of the month (`FUN_007489cb`), named on a month's first
//! day by the human clubs' day (`FUN_0064f981` when the day of the month,
//! `_DAT_00b5cbda`, is 1, behind its gate draw that somebody may meet an
//! event): the points the month's won cup and European games brought
//! ([`crate::europe_day::month_points`]) are weighed over every club of
//! the countries the game holds teams of, and then all are cleared.

use crate::europe_day::{MONTH_POINTS_HUMAN, MONTH_POINTS_PERSON};
use crate::random::Random;
use crate::records::Records;

/// The countries looked at (1 to 0x74) and the points a winner needs
/// more than (the scan starts at 4, so only a better or equal mark
/// counts).
const COUNTRIES: usize = 0x74;
const LEAST: i16 = 4;
/// The human winner's count of months won, at his career record's +0x22
/// (`FUN_006311da` / `FUN_006313f8`).
const MONTHS_WON: usize = 0x22;

/// `FUN_007489cb`: over the countries of a kind (`DAT_00ae61ae`), each of
/// their clubs (`DAT_00ae5e06`) in turn: its human trainer (club +0x8a,
/// his record's +0x2132), its trainer and its manager-trainer (club +0x80,
/// +0x7e; the person's +0x52) — a higher mark takes the lead, an equal
/// one by a draw in three: the human's on a nought, the persons' on
/// anything else. A human leading with more than 3 counts the month won
/// (the notice 0x713 the original posts him when it may, `FUN_005f1d98`,
/// is not built). Then every person's and every human's points go back to
/// nought (`FUN_0074894c`).
pub fn name(records: &mut Records, random: &mut Random) {
    let mut best = LEAST;
    let mut leader: i32 = 0;
    for country in 1..=COUNTRIES {
        if records.countries.kind(country) == 0 {
            continue;
        }
        let clubs = records.countries.team_count(country).max(0) as u16;
        for number in 0..clubs {
            let Some(team) = records.team(country as u16, number) else { continue };
            let (human, [manager_trainer, trainer, _]) = (team.humans()[0], team.staff());
            if human != 0 {
                let points = usize::from(human)
                    .checked_sub(1)
                    .and_then(|i| records.managers.get(i))
                    .map_or(0, |m| m.get::<i16>(MONTH_POINTS_HUMAN));
                if best < points || (points == best && random.below(3) == 0) {
                    leader = -i32::from(human);
                    best = points;
                }
            }
            for id in [trainer, manager_trainer] {
                if id == 0 {
                    continue;
                }
                let points = records.persons.get(usize::from(id)).map_or(0, |p| p.get::<i16>(MONTH_POINTS_PERSON));
                if best < points || (points == best && random.below(3) != 0) {
                    leader = i32::from(id);
                    best = points;
                }
            }
        }
    }
    if best > LEAST - 1 && leader < 0 {
        let slot = usize::try_from(-leader - 1).unwrap_or(0);
        if let Some(career) = records.career_mut(slot)
            && let Some(w) = career.get_mut(MONTHS_WON..MONTHS_WON + 2)
        {
            let won = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
            w.copy_from_slice(&won.to_le_bytes());
        }
    }
    let held: Vec<(u16, i16)> = (0..records.persons.len())
        .map(|id| (id as u16, records.persons[id].get::<i16>(MONTH_POINTS_PERSON)))
        .filter(|&(_, v)| v != 0)
        .collect();
    for (id, v) in held {
        crate::europe_day::add_month_points(records, id, -v);
    }
    let humans = usize::from(records.globals.humans());
    for manager in records.managers.iter_mut().take(humans) {
        manager.put::<i16>(MONTH_POINTS_HUMAN, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save_a() -> Option<Records> {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR")?);
        let save = a3_files::an3::Save::read(&dir.parent()?.join("saves-kept/A.an3")).ok()?;
        Records::from_save(save).ok()
    }

    /// Save A's month: two persons standing at 6 against the rest at 2
    /// and 4, the first of them leads unless the second wins its draw;
    /// afterwards nobody holds a point.
    #[test]
    #[ignore = "reads save A from $ANSTOSS3_DIR"]
    fn the_month_goes_to_the_most_points_and_clears_them() {
        let Some(mut records) = save_a() else {
            eprintln!("no A among the saves");
            return;
        };
        // The first three trainers in the scan's order.
        let staffed: Vec<u16> = (1..=COUNTRIES)
            .filter(|&c| records.countries.kind(c) != 0)
            .flat_map(|c| (0..records.countries.team_count(c).max(0) as u16).map(move |n| (c as u16, n)))
            .filter_map(|(c, n)| records.team(c, n).map(|t| t.staff()[1]))
            .filter(|&id| id != 0)
            .take(3)
            .collect();
        assert_eq!(staffed.len(), 3);
        for (&id, points) in staffed.iter().zip([6i16, 6, 4]) {
            let held = records.persons[usize::from(id)].get::<i16>(MONTH_POINTS_PERSON);
            crate::europe_day::add_month_points(&mut records, id, points - held);
        }
        records.managers[0].put::<i16>(MONTH_POINTS_HUMAN, 2);
        let before = records.career(0).map(|c| i16::from_le_bytes([c[MONTHS_WON], c[MONTHS_WON + 1]]));
        let mut random = Random::from_state(12345, 67890);
        let mut copy = random.clone();
        name(&mut records, &mut random);
        // The second 6 ties the first and draws; the 4 lies below.
        copy.below(3);
        assert!(random == copy, "one draw for the one tie");
        assert!(records.persons.iter().all(|p| p.get::<i16>(MONTH_POINTS_PERSON) == 0));
        let pool = |id: u16| records.block(&format!("{}[{id}]", crate::staff_market::CO_POOL)).map(|b| i16::from_le_bytes([b[0x32], b[0x33]]));
        assert!(staffed.iter().all(|&id| pool(id) == Some(0)), "the save's copy cleared too");
        assert_eq!(records.managers[0].get::<i16>(MONTH_POINTS_HUMAN), 0);
        let after = records.career(0).map(|c| i16::from_le_bytes([c[MONTHS_WON], c[MONTHS_WON + 1]]));
        assert_eq!(before, after, "no human leads");
    }
}
