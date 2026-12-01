//! The season's preparation (dialog 419, `CVorbereitung`), the human
//! club's last word on its new season before the summary (dialog 421):
//! what it opens with (`FUN_005c85b2`, `FUN_005c8276`), the plan its
//! figures write (`FUN_005c841e`), the questions its OK asks and what its
//! OK does (`FUN_005c8c22`).

use crate::finances::CLUB_TO_TEAM;
use crate::random::Random;
use crate::records::{Records, Team};

/// The four investments, in the dialog's order: youth work, the
/// amateurs, the player watchers, the talent scouts (the dialog's
/// +0x2a5c, +0x2a60, +0x2a64, +0x2a68 over club +0x1a8, +0x18c, +0x174,
/// +0x164).
pub const INVESTMENTS: [usize; 4] = [0x1a8, 0x18c, 0x174, 0x164];
/// Their spinners' step (`DAT_00a3b3bc`) and the most each goes to
/// (`DAT_00a3b2e8` twice, `DAT_00a3b330`, `DAT_00a3b314`).
pub const STEP: i32 = 10_000;
pub const MOST: [i32; 4] = [5_000_000, 5_000_000, 1_000_000, 2_000_000];
/// The fitness coaches (club +0x1f8), none to two.
pub const HANDS: usize = 0x1f8;
pub const HANDS_MOST: i32 = 2;
/// The statistics department's level (club +0x5e1, none to three), the
/// computer department (+0x5e2), the away journeys' way (+0x1fa: train,
/// bus, plane) and the insurance taken (+0x1fb).
pub const STATISTICS: usize = 0x5e1;
pub const COMPUTERS: usize = 0x5e2;
pub const JOURNEYS: usize = 0x1fa;
pub const INSURED: usize = 0x1fb;

/// The questions the OK asks, each answered with OK to go on: no main
/// sponsor, no fan articles ordered, no statistics nor computer
/// department, no statistics department, no computer department.
pub const NO_SPONSOR: u16 = 3119;
pub const NO_BOARDS: u16 = 3120;
/// The boards agency's years and the fourteen boards (club +0x5a1, +0x530).
const BOARDS_AGENCY_YEARS: usize = 0x5a1;
const BOARDS: usize = 0x530;
const SOLD_BOARDS: usize = 14;
pub const NO_ARTICLES: u16 = 4805;
pub const NO_DEPARTMENTS: u16 = 3121;
pub const NO_STATISTICS: u16 = 3122;
pub const NO_COMPUTERS: u16 = 3123;

/// The main sponsor's and the fan article agency's contract years.
const SPONSOR_YEARS: usize = 0x509;
const AGENCY_YEARS: usize = 0x5a9;

fn club<T: crate::records::Field>(team: &Team, at: usize) -> T {
    team.get::<T>(at + CLUB_TO_TEAM)
}

/// The investments as the club plans them (`FUN_005c8276`): a reserve
/// team's first team's youth, amateurs and talent scouts, its own
/// watchers.
fn investments(records: &Records, team: &Team) -> [i32; 4] {
    let first = (team.linked()[0] >= 0)
        .then(|| records.team(u16::from(team.country()), u16::from(team.linked()[0] as u8)))
        .flatten();
    let source = first.unwrap_or(team);
    [club(source, 0x1a8), club(source, 0x18c), club(team, 0x174), club(source, 0x164)]
}

/// The preparation as it stands while open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preparation {
    /// The club is a reserve team (`FUN_0063e793`, its +0x872): its
    /// first team's sums stand in the figures, and its own three go to
    /// nought.
    pub reserve: bool,
    /// The four investments ([`INVESTMENTS`]).
    pub investments: [i32; 4],
    /// The co-trainer and the goalkeeping trainer proposed (+0x2a6e,
    /// +0x2a70), none where the club has one.
    pub proposals: [i16; 2],
    /// How the shirt numbers go (+0x2a72): 0 as the manager gave them
    /// out himself ("selbst bestimmt", which the dialog 170 behind
    /// "Rückennummern verteilen" sets), 1 as last season, 2 by strength,
    /// 3 by position.
    pub shirts: u8,
    /// Whether the team elects its captain (+0x2a74 nought) or the
    /// manager names him.
    pub elected: bool,
}

/// What the OK did, for the summary's lines (the dialog 421's +0xa80,
/// +0xa84, +0xa8c): the co-trainer and the goalkeeping trainer hired, the
/// captain elected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub co_hired: bool,
    pub keeper_hired: bool,
    pub elected: bool,
}

impl Done {
    /// As one number, a bit each.
    pub fn bits(self) -> usize {
        usize::from(self.co_hired) | usize::from(self.keeper_hired) << 1 | usize::from(self.elected) << 2
    }

    pub fn from_bits(bits: usize) -> Self {
        Self { co_hired: bits & 1 != 0, keeper_hired: bits & 2 != 0, elected: bits & 4 != 0 }
    }
}

impl Preparation {
    /// The preparation's opening (`FUN_005c85b2`): the proposals of the
    /// club's extra data for its empty posts
    /// ([`crate::staff_market::proposals`]), the investments as the club
    /// plans them (`FUN_005c8276`: a reserve team's first team's youth,
    /// amateurs and talent scouts, its own watchers), the shirt numbers
    /// as last season and the captain elected.
    pub fn open(records: &Records, team: &Team) -> Self {
        let reserve = team.linked()[0] >= 0;
        let investments = investments(records, team);
        let proposed = crate::staff_market::proposals(records, team);
        let held = [team.co_trainer(), team.second_coach()];
        let proposals = std::array::from_fn(|post| if held[post] != 0 { 0 } else { proposed[post] });
        Self { reserve, investments, proposals, shirts: 1, elected: true }
    }

    /// The investments read anew from the plan, as the calculation the
    /// preparation opens left them (`FUN_005c8276`).
    pub fn reread(&mut self, records: &Records, team: &Team) {
        self.investments = investments(records, team);
    }

    /// The figures into the club's plan (`FUN_005c841e`), which every
    /// spinner's step and the OK write: a reserve team's youth, amateurs
    /// and talent scouts at nought.
    pub fn write_plan(&self, team: &mut Team) {
        for (k, &at) in INVESTMENTS.iter().enumerate() {
            let v = if self.reserve && k != 2 { 0 } else { self.investments[k] };
            team.put::<i32>(at + CLUB_TO_TEAM, v);
        }
    }

    /// The shirt numbers' next way, round from position to last season's
    /// (`OnClicked_IDC_SAISONS_EINST_TEXT_RUECKENNR`).
    pub fn next_shirts(&mut self) {
        self.shirts = if self.shirts >= 3 { 1 } else { self.shirts + 1 };
    }

    /// What the OK does after its questions (`FUN_005c8c22`): each
    /// proposed trainer hired ([`crate::staff_market::hire`]), the shirt
    /// numbers given out — as last season the season's own way, by
    /// strength or by position all of them anew, the two the same
    /// (`FUN_006d924a` with 0 or 1), as the manager gave them out not
    /// at all —, the captain left to the team's
    /// election, and the plan written. Not built: the sponsor a club
    /// without one falls back on (`FUN_0071684e`) and the election itself
    /// (`FUN_006dc1fb`), which the summary reads as the duty list stands.
    pub fn finish(&self, records: &mut Records, index: usize, random: &mut Random) -> Done {
        let Some(team) = records.teams.get(index) else { return Done::default() };
        let side = (u16::from(team.country()), u16::from(team.number()));
        let mut done = Done::default();
        for (post, &id) in self.proposals.iter().enumerate() {
            if id != 0 {
                crate::staff_market::hire(records, side, post, id);
                match post {
                    0 => done.co_hired = true,
                    _ => done.keeper_hired = true,
                }
            }
        }
        if self.shirts != 0 {
            crate::settlement::renumber_shirts(records, index, self.shirts != 1, random);
        }
        done.elected = self.elected;
        if let Some(team) = records.teams.get_mut(index) {
            self.write_plan(team);
        }
        done
    }
}

/// The questions the OK asks before it does anything, in its order
/// (`FUN_005c8c22`): without a main sponsor for the new season; without
/// a fan article agency and with nothing of the range in stock or on
/// order (`FUN_00610e48` over `FUN_00614089`'s copy); without one or both
/// of the departments. Between the first two the boards' (3120): without
/// a boards agency (+0x5a1), fewer than fourteen boards sold over the
/// fourteen places with years (+0x530, eight bytes each: +1 the years,
/// +2 the count) while one of the season start's board offers stands
/// (`DAT_01be0e39`, [`crate::start_offers`]).
pub fn questions(records: &Records, team: &Team) -> Vec<u16> {
    let mut asked = Vec::new();
    if club::<u8>(team, SPONSOR_YEARS) == 0 {
        asked.push(NO_SPONSOR);
    }
    if club::<u8>(team, BOARDS_AGENCY_YEARS) == 0 {
        let sold: u32 = (0..SOLD_BOARDS)
            .filter(|k| club::<u8>(team, BOARDS + 8 * k + 1) != 0)
            .map(|k| u32::from(club::<u8>(team, BOARDS + 8 * k + 2)))
            .sum();
        if sold < SOLD_BOARDS as u32 && crate::start_offers::a_board_offered(records) {
            asked.push(NO_BOARDS);
        }
    }
    if club::<u8>(team, AGENCY_YEARS) == 0
        && !crate::merchandise::Range::of(records, team).is_some_and(|r| r.has_goods())
    {
        asked.push(NO_ARTICLES);
    }
    match (club::<u8>(team, STATISTICS) == 0, club::<u8>(team, COMPUTERS) == 0) {
        (true, true) => asked.push(NO_DEPARTMENTS),
        (true, false) => asked.push(NO_STATISTICS),
        (false, true) => asked.push(NO_COMPUTERS),
        (false, false) => {}
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shirt_numbers_way_goes_round() {
        let mut p = Preparation { shirts: 1, ..Preparation::default() };
        let ways: Vec<u8> = (0..4).map(|_| {
            p.next_shirts();
            p.shirts
        }).collect();
        assert_eq!(ways, [2, 3, 1, 2]);
    }

    #[test]
    fn done_survives_its_bits() {
        for bits in 0..8 {
            assert_eq!(Done::from_bits(bits).bits(), bits);
        }
    }
}
