//! The amateur clubs past a played country's teams as the club cache
//! loads them (`FUN_0063dd1c`: a country of the first kind loads a
//! number from its team count on by `FUN_0063d949`, and gives it back by
//! `FUN_0063dc2d`). Such a club keeps no team record: its forty records
//! a country (`0x1a1a698`, 0x128 bytes each, the country's slot times
//! forty and the number past the teams) hold its name, its squad's count
//! and ids, and the 0xaa bytes of its line-up, from the eleven to the
//! formation. The club object it fills is blank but for those and a few
//! constants; the replica stands it as a team of the records' shape
//! ([`view`]) that [`Records::team`] finds in place of the team the
//! number would point past the country's into, and gives it back after
//! the match day ([`release`]).

use crate::records::{Records, Team};

/// The countries whose clubs past their teams are amateur clubs
/// (`DAT_00ae61ae` 1), forty a country, in five country slots.
const AMATEURS_KIND: u8 = 1;
const AMATEURS: usize = 0x28;
const SLOTS: usize = 5;
pub(crate) const VIEWS: usize = SLOTS * AMATEURS;
/// The amateur records (`0x1a1a698[slot][k]`): the save's block starts
/// at the record's +0x20 — the name, the squad's count at +0x37, its ids
/// from +0x38, the line-up's 0xaa bytes at +0x7e.
const BLOCK_AT: u32 = 0x1a1a698;
const NAME: usize = 0x20 - 0x20;
const NAME_LEN: usize = 0x17;
const COUNT: usize = 0x37 - 0x20;
const IDS: usize = 0x38 - 0x20;
const LINEUP: usize = 0x7e - 0x20;
const LINEUP_LEN: usize = 0xaa;
/// Where the team record keeps what the club object's +0xa9a holds: the
/// eleven, the bench, the marking, the spots and areas, the set piece,
/// the cohesion and the formation.
const TEAM_LINEUP: usize = 0x148;
const TEAM_NAME: usize = 0x20;
/// The level an amateur club plays at (club +0x105), its fans' class
/// (+0xec), the tactics' bytes (+0xa8 …) and the two at 50 (+0xa0, +0xa4),
/// the anti-offside byte (+0xa1), the set pieces' word (+0xa2), the
/// cohesion.
const LEVEL: u8 = 11;
const FANS_CLASS: u8 = 6;
const TACTIC: u8 = 3;
const HALF: u8 = 50;
const ANTI_OFFSIDE: u8 = 4;
const SET_PIECES: u16 = 0x1252;
const COHESION: u8 = 100;
/// The will to win an amateur club plays with (`FUN_0069ee6d`: a club
/// whose first word carries 0xe000, the loader's 0x2000 for an amateur,
/// wills 150 whatever its record), as the view's base.
const WILL: i16 = 150;
/// Team +0xca (club +0xa4).
const TEAM_A4: usize = 0xca;
/// The club's ticket prices by competition (club +0x49c and +0x4a6, five
/// words each), `DAT_00a3b420` and `DAT_00a3b418`.
const PRICES: [(usize, i16); 2] = [(0x49c + crate::finances::CLUB_TO_TEAM, 10), (0x4a6 + crate::finances::CLUB_TO_TEAM, 20)];
const PRICE_COLUMNS: usize = 5;

/// Where an amateur club's view stands among [`Records`]' views: a
/// country of the first kind and a number from its team count on, its
/// slot's forty; none for any other club.
pub(crate) fn view_at(records: &Records, country: u16, number: u16) -> Option<usize> {
    let c = usize::from(country);
    if records.countries.kind(c) != AMATEURS_KIND {
        return None;
    }
    let k = usize::try_from(i32::from(number) - i32::from(records.countries.team_count(c))).ok()?;
    let slot = usize::from(records.countries.slot(c));
    (k < AMATEURS && slot < SLOTS).then_some(slot * AMATEURS + k)
}

fn block_name(records: &Records, country: u16, number: u16) -> String {
    let c = usize::from(country);
    let k = i32::from(number) - i32::from(records.countries.team_count(c));
    format!("{BLOCK_AT:#x}[{}][{k}]", records.countries.slot(c))
}

/// The club object `FUN_0063d949` fills for an amateur club, as a team:
/// its name, country and number, level 11 (+0x105), place 0, fans' class
/// 6 (+0xec), its squad (`FUN_006362a0`) and its line-up's bytes, the
/// formation then 0 and the cohesion 100, the tactics 3, 3 and 3 (+0xa8
/// …), the offside trap and +0xa4 at 50, the anti-offside 4, the set
/// pieces 0x1252, its ticket prices 10 and 20, no human, and the will of
/// 150 its club word gives it ([`WILL`]). Everything else is nought, as
/// the cache's blank slot (`FUN_00639e63`'s memset).
pub(crate) fn view(records: &Records, country: u16, number: u16) -> Option<Team> {
    let block = records.block(&block_name(records, country, number))?;
    let mut team = Team::new(&vec![0u8; Team::SIZE]).ok()?;
    let name = &block[NAME..NAME + NAME_LEN];
    let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(NAME_LEN)];
    for (i, &b) in name.iter().enumerate() {
        team.put::<u8>(TEAM_NAME + i, b);
    }
    team.set_country(country as u8);
    team.set_number(number as u8);
    team.set_level(LEVEL);
    team.set_league_place(0);
    team.set_credit_class(FANS_CLASS);
    for (i, &b) in block[LINEUP..LINEUP + LINEUP_LEN].iter().enumerate() {
        team.put::<u8>(TEAM_LINEUP + i, b);
    }
    team.set_formation(0);
    team.set_cohesion(COHESION);
    team.set_style(TACTIC);
    team.set_effort(TACTIC);
    team.set_hardness(TACTIC);
    team.set_offside(HALF);
    team.put::<u8>(TEAM_A4, HALF);
    team.set_anti_offside(ANTI_OFFSIDE);
    team.set_set_pieces(SET_PIECES);
    team.set_will_base(WILL);
    for (at, price) in PRICES {
        for k in 0..PRICE_COLUMNS {
            team.put::<i16>(at + 2 * k, price);
        }
    }
    let count = usize::from(block[COUNT]);
    let ids: Vec<u16> =
        (0..count).filter_map(|i| block.get(IDS + 2 * i..IDS + 2 * i + 2)).map(|w| u16::from_le_bytes([w[0], w[1]])).collect();
    team.set_players(&ids);
    Some(team)
}

/// Each amateur club loaded given back (`FUN_0063dc2d`): its line-up's
/// bytes, its squad's count and ids into its record; the rest of its
/// object is lost, the next load blank again.
pub fn release(records: &mut Records) {
    for at in 0..records.amateurs.len() {
        let Some(Some(team)) = records.amateurs[at].take() else { continue };
        let (country, number) = (u16::from(team.country()), u16::from(team.number()));
        let name = block_name(records, country, number);
        let ids = team.players();
        let Some(block) = records.block_mut(&name) else { continue };
        for i in 0..LINEUP_LEN {
            block[LINEUP + i] = team.get::<u8>(TEAM_LINEUP + i);
        }
        block[COUNT] = ids.len() as u8;
        for (i, id) in ids.iter().enumerate() {
            if let Some(w) = block.get_mut(IDS + 2 * i..IDS + 2 * i + 2) {
                w.copy_from_slice(&id.to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    /// England's 47th club is an amateur one past its 26 teams: the
    /// records find it as the cache loads it — its name, level 11, no
    /// squad, the will of 150, no human — and not the team its number
    /// points to past England's; a line-up written into it goes back to
    /// its record at the day's end, the next load reading it there, and
    /// a team keeps answering for itself.
    #[test]
    #[ignore = "reads the kept saves beside $ANSTOSS3_DIR"]
    fn an_amateur_club_stands_as_the_cache_loads_it() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        assert_eq!(records.countries.team_count(16), 26);
        let past = records.team_index(16, 47).map(|i| records.teams[i].name()).unwrap();
        let view = records.team(16, 47).expect("the amateur club");
        assert_eq!(view.name(), "FC Darlington");
        assert_ne!(view.name(), past);
        assert_eq!((view.level(), view.players(), view.will(), view.humans()), (LEVEL, Vec::new(), WILL, [0, 0]));
        assert_eq!((view.style(), view.effort(), view.hardness(), view.cohesion()), (TACTIC, TACTIC, TACTIC, COHESION));
        assert_eq!(records.team(16, 21).map(|t| t.number()), Some(21), "a team stays itself");
        records.team_mut(16, 47).unwrap().set_spots([[3, 4]; 11]);
        release(&mut records);
        let block = records.block(&block_name(&records, 16, 47)).unwrap();
        assert_eq!(&block[LINEUP + 0x194 - TEAM_LINEUP..LINEUP + 0x194 - TEAM_LINEUP + 4], &[3, 0, 4, 0]);
        assert_eq!(records.team(16, 47).unwrap().spots(), [[3, 4]; 11], "the next load reads it back");
    }
}
