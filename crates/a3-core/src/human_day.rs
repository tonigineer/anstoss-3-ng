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
//! [`crate::month_award`]), and the events themselves and the rest of the
//! day after the day's news picked its category. The rare event of one in
//! a hundred runs in [`rare_happening`].

use crate::event_text::{Fill, Posted};
use crate::random::Random;
use crate::records::Records;

/// No event slot for a human today.
pub const NONE: i16 = -1;
pub(crate) const HUMANS: usize = 4;

/// The event gates of the day (`FUN_0064f981` from its first draw): one
/// chance in twenty that nobody gets an event, else one in a hundred for
/// the rare one ([`rare_happening`], `0x64fa5a`, whose own draws come
/// here too), then for each of the four human slots two chances in three
/// of an event, the slot given the day of the week (`weekday`).
pub fn event_slots(
    random: &mut Random,
    weekday: i16,
    month_first: bool,
    records: Option<&mut Records>,
    posted: &mut Vec<Posted>,
) -> [i16; HUMANS] {
    if random.below(20) == 0 {
        return [NONE; HUMANS];
    }
    let mut records = records;
    // A month's first day names its trainer of the month behind the gate
    // (`FUN_007489cb`, `_DAT_00b5cbda` == 1).
    if month_first {
        if let Some(records) = records.as_deref_mut() {
            crate::month_award::name(records, random);
        }
    }
    // One in a hundred of the days brings one of the rare happenings
    // (`FUN_005ea5ce`).
    if random.below(100) == 0 {
        if let Some(records) = records.as_deref_mut() {
            rare_happening(records, posted, random);
        }
    }
    std::array::from_fn(|_| if random.below(3) == 0 { NONE } else { weekday })
}

/// The news the rare happenings come up in (`FUN_005f3291(0x5a, …)`),
/// without a club of their own (`FUN_005ef45d(0, 0, 0x5a)`).
const RARE_NEWS: u16 = 0x5a;

/// The rare happenings and their weights, which `FUN_005ea5b6` registers
/// from the pairs at `DAT_0088e05c` into the table at `DAT_00a2ebf8`: 1 a
/// referee in money trouble, 2 nothing at all, 3 the association raising
/// its point bonus, 4 the foreign limits lifted and 5 — thirty parts of
/// the fifty-seven — again nothing.
const RARE: [(u32, u32); 5] = [(11, 1), (12, 2), (3, 3), (1, 4), (30, 5)];
const RARE_TOTAL: u32 = 11 + 12 + 3 + 1 + 30;

/// The three texts of a referee newly short of money (`FUN_005f3291`
/// over the table at `DAT_0088e070`), which the pick of one in three
/// chooses.
const REFEREE_TEXTS: [u16; 3] = [0x2d9, 0x2da, 0x2db];

/// A referee's record +8, whose bit 0x80 the happening sets when he was
/// clean so far (`FUN_006316f7` writes the record back).
const TAKES_MONEY: usize = 8;
const REFEREE_TAKES: u8 = 0x80;
/// Forty referees per country, the id the two draws give
/// (`FUN_0063161e` over the block at `DAT_019f4ed8`).
const REFEREES_PER_COUNTRY: u32 = 0x28;

/// The point bonus at most ([`crate::europe_day::POINTS_BONUS`] under
/// `DAT_00a3b348`) the association still raises, by 20 000 at a time
/// (`DAT_00a3b3ac`), and its news of both amounts; the year from which
/// the foreign limits stand lifted, and its news. The flags at
/// `DAT_00b5dfa8` hold bit 4 for the one and bit 0x10 for the other, so
/// each of them happens once in the game.
const BONUS_BELOW: i32 = 500_000;
const BONUS_STEP: i32 = 20_000;
const BONUS_NEWS: u16 = 0x300;
const LIMITS_YEAR: u16 = 2006;
const LIMITS_NEWS: u16 = 0x301;
const RARE_FLAGS: usize = 0xb5dfa8;
const BONUS_DONE: u8 = 4;
const LIMITS_DONE: u8 = 0x10;

/// The rare happening of one in a hundred days (`FUN_005ea5ce`): the
/// table's pick first — and only the referee's happening brings more
/// draws, a referee picked from the countries played taking the bit if he
/// did not take money yet and telling which of his three misfortunes it
/// was. The association's two news only ever run once each.
pub fn rare_happening(records: &mut Records, posted: &mut Vec<Posted>, random: &mut Random) {
    match crate::training_day::pick(&RARE, RARE_TOTAL, random) {
        1 => {
            let countries = u32::try_from(records.globals.more_count() + 1).unwrap_or(1);
            let referee = (random.below(countries) * REFEREES_PER_COUNTRY
                + random.below(REFEREES_PER_COUNTRY)
                + 1) as i16;
            if records.referee_record(referee).is_some_and(|r| r[TAKES_MONEY] != 0) {
                return;
            }
            if let Some(record) = records.referee_record_mut(referee) {
                record[TAKES_MONEY] |= REFEREE_TAKES;
            }
            let which = usize::try_from(random.below(REFEREE_TEXTS.len() as u32)).unwrap_or(0);
            posted.push(Posted {
                club: (0, 0),
                code: RARE_NEWS,
                text: REFEREE_TEXTS[which],
                fill: Fill::Referee(referee),
            });
        }
        3 if records.globals.get::<i32>(crate::europe_day::POINTS_BONUS) < BONUS_BELOW
            && records.globals.start_year() >= 2000
            && records.globals.get::<u8>(RARE_FLAGS) & BONUS_DONE == 0 =>
        {
            let bonus = records.globals.get::<i32>(crate::europe_day::POINTS_BONUS) + BONUS_STEP;
            records.globals.put::<i32>(crate::europe_day::POINTS_BONUS, bonus);
            let flags = records.globals.get::<u8>(RARE_FLAGS);
            records.globals.put::<u8>(RARE_FLAGS, flags | BONUS_DONE);
            posted.push(Posted {
                club: (0, 0),
                code: RARE_NEWS,
                text: BONUS_NEWS,
                fill: Fill::Money(BONUS_STEP, bonus),
            });
        }
        4 if records.globals.date()[2] >= LIMITS_YEAR
            && records.globals.get::<u8>(RARE_FLAGS) & LIMITS_DONE == 0 =>
        {
            let flags = records.globals.get::<u8>(RARE_FLAGS);
            records.globals.put::<u8>(RARE_FLAGS, flags | LIMITS_DONE);
            posted.push(Posted::plain((0, 0), RARE_NEWS, LIMITS_NEWS));
        }
        _ => {}
    }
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
    /// a hundred and three for each slot — and a slot drawn 0 gets none;
    /// without the game's records the rare happening draws nothing more.
    #[test]
    fn the_gates_draw_six_times_unless_nobody_meets_one() {
        let mut random = Random::from_state(12345, 67890);
        let mut copy = random.clone();
        let first = copy.below(20);
        assert_ne!(first, 0, "a seed where somebody may meet an event");
        assert_ne!(copy.below(100), 0, "a seed without the rare happening");
        let thirds: Vec<u32> = (0..4).map(|_| copy.below(3)).collect();
        let slots = event_slots(&mut random, 5, false, None, &mut Vec::new());
        assert!(random == copy);
        for (slot, third) in slots.iter().zip(thirds) {
            assert_eq!(*slot, if third == 0 { NONE } else { 5 });
        }
    }
}
