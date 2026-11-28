//! The human clubs' day (`FUN_0064f981`), as far as it is ported: the
//! draws that decide who may meet an event today, the day's advance
//! ticket sales ([`crate::presale::day`]) and, over the first six weeks,
//! the season tickets' ([`crate::tickets::season_ticket_day`]) and the
//! perimeter boards' ([`let_boards`]). The game draws everything from
//! one generator, so the replica draws these in the original's order even
//! where what follows them is not built yet.
//!
//! The slot a live gate draws is that day's own (`param_1` of
//! `FUN_0064f981`, the weekday it runs); a club meets the day's news
//! when its slot stands for that day, and the training runs for all
//! clubs in either case.
//!
//! Not ported yet, and drawing in the original when they run: the first
//! weekday's bulk (`FUN_0074ca91`, on day % 7 == 1), the monthly steps
//! (`FUN_00741829`, `FUN_00741672`; `FUN_007489cb` is
//! [`crate::month_award`]), the rare event of
//! one in a hundred (`FUN_005ea5ce`), and the events themselves and the
//! rest of the day after the day's news picked its category.

use crate::random::Random;
use crate::records::Records;

/// No event slot for a human today.
pub const NONE: i16 = -1;
pub(crate) const HUMANS: usize = 4;

/// The event gates of the day (`FUN_0064f981` from its first draw): one
/// chance in twenty that nobody gets an event, else one in a hundred for
/// the rare one, then for each of the four human slots two chances in
/// three of an event, the slot given the day of the week (`weekday`).
pub fn event_slots(random: &mut Random, weekday: i16, month_first: Option<&mut Records>) -> [i16; HUMANS] {
    if random.below(20) == 0 {
        return [NONE; HUMANS];
    }
    // A month's first day names its trainer of the month behind the gate
    // (`FUN_007489cb`, `_DAT_00b5cbda` == 1).
    if let Some(records) = month_first {
        crate::month_award::name(records, random);
    }
    let _rare = random.below(100) == 0;
    std::array::from_fn(|_| if random.below(3) == 0 { NONE } else { weekday })
}

/// The perimeter boards a human club has let, those it can let, what one
/// brings, and the sponsors' money they book into (club +0x304, +0x4ec,
/// +0x504, +0x2f4).
const BOARDS_LET: usize = 0x304;
const BOARDS: usize = 0x4ec;
const BOARD_RATE: usize = 0x504;
const SPONSOR_MONEY: usize = 0x2f4;

/// The perimeter boards let over the first six weeks (`FUN_0064f981`
/// after the season tickets' sales): at each human club the boards let
/// grow with the days towards all it can let — over the first two weeks
/// by the day's share of 28 with up to two more drawn, then by its share
/// of 35 with up to five, all of them from the 35th day —, never falling
/// back nor passing the boards there are; each new one books its rate.
pub fn let_boards(records: &mut Records, today: i32, random: &mut Random) {
    let at = |club: usize| club + crate::finances::CLUB_TO_TEAM;
    for (country, number) in crate::statistics::human_clubs(records) {
        let Some(team) = records.team_mut(u16::from(country), number as u16) else { continue };
        let old = team.get::<i16>(at(BOARDS_LET));
        let boards = team.get::<i32>(at(BOARDS));
        let mut now = if today < 14 {
            let drawn = random.below(3) as i16;
            (boards.wrapping_mul(today) / 28) as i16 + drawn
        } else if today < 35 {
            let drawn = random.below(6) as i16;
            (today.wrapping_mul(boards) / 35) as i16 + drawn
        } else {
            boards as i16
        };
        if today < 35 && now < old {
            now = old;
        }
        if boards < i32::from(now) {
            now = boards as i16;
        }
        if old < now {
            let money = team.get::<i32>(at(SPONSOR_MONEY));
            let rate = team.get::<i32>(at(BOARD_RATE));
            team.put::<i32>(at(SPONSOR_MONEY), (i32::from(now) - i32::from(old)).wrapping_mul(rate).wrapping_add(money));
        }
        team.put::<i16>(at(BOARDS_LET), now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gates take six draws when somebody may meet an event — twenty,
    /// a hundred and three for each slot — and a slot drawn 0 gets none.
    #[test]
    fn the_gates_draw_six_times_unless_nobody_meets_one() {
        let mut random = Random::from_state(12345, 67890);
        let mut copy = random.clone();
        let first = copy.below(20);
        assert_ne!(first, 0, "a seed where somebody may meet an event");
        copy.below(100);
        let thirds: Vec<u32> = (0..4).map(|_| copy.below(3)).collect();
        let slots = event_slots(&mut random, 5, None);
        assert!(random == copy);
        for (slot, third) in slots.iter().zip(thirds) {
            assert_eq!(*slot, if third == 0 { NONE } else { 5 });
        }
    }
}
