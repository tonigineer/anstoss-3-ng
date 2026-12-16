//! What a league day leaves on the men of the countries not played
//! (`FUN_0041108a`, called by `FUN_007108d3` after `FUN_0072530e` when the
//! day's row held a league match): every club of every country from 1 to
//! 0x74 that the game does not follow (`FUN_00676c03`), in its numbers'
//! order, gives each of its men a grade for the day and moves his
//! condition a little by his form today (`FUN_00410f80`).
//!
//! Every matchday of the calendar's first league row the countries of
//! eight clubs not played draw their clubs' results by lots
//! (`FUN_0062ea8b`, [`lots`]).
//!
//! Seam: the human clubs' watch lists take the day's mark of a watched man
//! (`FUN_00418d23`, `DAT_00a4d118`), as after the league's own matches.

use crate::calendar::Calendar;
use crate::random::Random;
use crate::records::Records;

/// The form today (`FUN_006ff037`) under which a man counts as a poor one,
/// and under which as a very poor one.
const POOR: i32 = 0x10;
const VERY_POOR: i32 = 5;
/// The condition in hundredths (`FUN_00411130`), held between these.
const CONDITION_MOST: i32 = 10_000;
const POINT: i32 = 100;

/// The day of the countries not played (`FUN_0041108a`).
pub fn day_end(records: &mut Records, random: &mut Random) {
    for country in 1..0x75i16 {
        if records.globals.played(country) {
            continue;
        }
        for number in 0..records.countries.team_count(country as usize).max(0) {
            let Some(team) = records.team(country as u16, number as u16) else { continue };
            for id in team.players() {
                if let Some(player) = records.player_mut(id).filter(|_| id != 0) {
                    man(player, random);
                }
            }
            // The club is loaded and released with every part (0xffff,
            // `FUN_0063df96`), so an injury run out by today heals here
            // in a country no match of its own ever releases.
            crate::training_day::store_squad(records, (country as u16, number as u16));
        }
    }
}

/// One man's day (`FUN_00410f80`'s body): a roll of five for his grade
/// (the handle's +0xb8, the record's +0x273) — four to eight, a very poor
/// form's one worse, a form of sixteen or more one better — and his
/// condition a point up or down by a roll of three, or two by a roll of
/// four from that good form on (`FUN_00411130`, in its bounds).
fn man(player: &mut crate::records::Player, random: &mut Random) {
    let form = crate::statistics::form_today(player);
    let roll = random.below(5) as u8;
    let (step, grade) = if form < POOR {
        let step = random.below(3) as i32 - 1;
        (step, if form < VERY_POOR { roll + 5 } else { roll + 4 })
    } else {
        (random.below(4) as i32 - 2, roll + 3)
    };
    let condition = (i32::from(player.condition()) + step * POINT).clamp(0, CONDITION_MOST);
    player.set_condition(condition as i16);
    player.set_grade(grade);
}

/// The calendar's row whose matchdays the lots follow (`DAT_00891a90`,
/// row 1), its values below 0x3f a matchday.
const LOTS_ROW: usize = 1;
const LOTS_MATCHDAYS: u32 = 0x3f;
/// The countries of eight clubs (`DAT_00ae61ae`'s second kind).
const EIGHT_CLUBS: u8 = 2;
const CLUBS: u16 = 8;
/// Their tables (`DAT_00b9f918`, 0xc a country: the country, the
/// matchdays drawn (+2), a byte of points for each club (+4)).
const TABLES: &str = "0xb9f8f8";
const ENTRY: usize = 0xc;
const DRAWN: usize = 2;
const POINTS: usize = 4;
/// The league's slot of the clubs' ranking points (`FUN_0069e453`).
const LEAGUE_SLOT: usize = 0;

/// The day's lots (`FUN_0062ea8b` with the day): on a matchday of the
/// first league row each country of eight clubs not played draws its
/// clubs' results (`FUN_0068127b`) — on the first matchday a roll of
/// three a draw's one or else a win's three, from the second on a roll of
/// six three for nought to two, one for three or four, none for five (a
/// matchday nought, which no day passes, sets every club's three) — each
/// club booking them as ranking points with a game (none for nothing),
/// then the country a matchday more drawn.
pub fn lots(records: &mut Records, calendar: &Calendar, day: usize, random: &mut Random) {
    let value = calendar.entry(LOTS_ROW, day);
    if value == 0 || value >= LOTS_MATCHDAYS {
        return;
    }
    let matchday = value & LOTS_MATCHDAYS;
    for country in 1..0x75u16 {
        if records.globals.played(country as i16) || records.countries.kind(usize::from(country)) != EIGHT_CLUBS {
            continue;
        }
        let at = usize::from(country) * ENTRY;
        for number in 0..CLUBS {
            let points = match matchday {
                0 => None,
                1 => Some(if random.below(3) == 0 { 1 } else { 3 }),
                _ => match random.below(6) {
                    0..=2 => Some(3),
                    3 | 4 => Some(1),
                    _ => Some(0),
                },
            };
            if let Some(table) = records.block_mut(TABLES).and_then(|b| b.get_mut(at..at + ENTRY)) {
                let club = &mut table[POINTS + usize::from(number)];
                *club = match points {
                    None => 3,
                    Some(p) => club.wrapping_add(p),
                };
            }
            let points = points.unwrap_or(3);
            if points > 0 {
                crate::europe_day::rank(records, (country as u8, Some(number)), LEAGUE_SLOT, f32::from(points), 1);
            }
        }
        if let Some(table) = records.block_mut(TABLES).and_then(|b| b.get_mut(at..at + ENTRY)) {
            let drawn = i16::from_le_bytes([table[DRAWN], table[DRAWN + 1]]).wrapping_add(1);
            table[DRAWN..DRAWN + 2].copy_from_slice(&drawn.to_le_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Player;

    /// A man worn out (form nought) takes a grade of five to nine and a
    /// point of condition up, none or down, never below nought; a man at
    /// the top form of twenty a grade of three to seven and up to two
    /// points either way, never above a hundred — each from one roll of
    /// five and one of three or four, in that order.
    #[test]
    fn a_man_abroad_takes_his_day_by_his_form() {
        for seed in 0..40 {
            let mut worn = Player::new(&vec![0; Player::SIZE]).unwrap();
            let mut fit = Player::new(&vec![0; Player::SIZE]).unwrap();
            fit.set_condition(10_000);
            fit.set_freshness([4_000, 3_000, 3_000]);
            fit.set_mood(20);
            assert_eq!(crate::statistics::form_today(&worn), 0);
            assert_eq!(crate::statistics::form_today(&fit), 20);
            let mut random = Random::new(seed);
            let mut dice = random.clone();
            man(&mut worn, &mut random);
            man(&mut fit, &mut random);
            let (worn_grade, worn_step) = (dice.below(5) as u8 + 5, dice.below(3) as i32 - 1);
            let (fit_grade, fit_step) = (dice.below(5) as u8 + 3, dice.below(4) as i32 - 2);
            assert_eq!(worn.grade(), worn_grade);
            assert_eq!(i32::from(worn.condition()), (worn_step * 100).max(0));
            assert_eq!(fit.grade(), fit_grade);
            assert_eq!(i32::from(fit.condition()), (10_000 + fit_step * 100).min(10_000));
        }
    }
}
