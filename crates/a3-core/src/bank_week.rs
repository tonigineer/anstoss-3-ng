//! The bank's week of the clubs (`FUN_00648231` for the main country,
//! `FUN_00648713` for each further one, both on the world's fourth
//! weekday behind the funds' week, `FUN_007848fa`): every club of the
//! country, by its number up to the country's count (`DAT_00ae5e06`, all
//! leagues, unlike the month's walk), goes through `FUN_006482a6` and back
//! into its record (`FUN_0063de51`, mask 0xf7ff).

use crate::finances::{self, LOANS};
use crate::records::{Globals, Records, Team};

/// The week's interest is kept at the club object's +0x4f4
/// ([`Team::bank_interest`]) until the quarter books it (`FUN_00784f66`,
/// `FUN_00648040`); the overdraft the bank allows ([`Team::overdraft`],
/// +0x4f0) counts in these.
const OVERDRAFT_UNIT: i32 = 100_000;
/// The overdraft's own share of the week is reckoned from its units in
/// tens (`DAT_00a3b420`), the rest of the money in thousands: both come to
/// a tenth of a true week's interest at 7/360 of a year.
const FRAME_TENS: i32 = 10;
const THOUSANDS: i64 = 1000;
const WEEK: i64 = 7;
const YEAR_HUNDREDTHS: i64 = 36_000;
const FRAME_YEAR: i32 = 3600;
/// A computer club deeper in the red than three millions (`DAT_00a3b308`)
/// borrows two (`DAT_00a3b314`) for 2000 of the game's days, unless two of
/// its loans still run; with more than two in the bank, it pays back the
/// first early-repayable loan the money covers.
const DEEP: i64 = 3_000_000;
const COMPUTER_LOAN: i64 = 2_000_000;
const COMPUTER_LOAN_DAYS: i16 = 2000;
const MOST_RUNNING: u32 = 2;

pub(crate) fn week(records: &mut Records) {
    let globals = &records.globals;
    let countries = globals.more_countries();
    let more = (globals.more_count().max(0) as usize).min(countries.len());
    let walk: Vec<i16> = std::iter::once(globals.main_country()).chain(countries[..more].iter().copied()).collect();
    let bank = Bank::of(globals);
    for country in walk {
        let Ok(country) = u16::try_from(country) else { continue };
        for number in 0..records.countries.team_count(usize::from(country)).max(0) {
            if let Some(team) = records.team_mut(country, number as u16) {
                club_week(team, &bank);
            }
        }
    }
}

/// What the week reads of the game: its day counter (`DAT_00b5cbd4`), the
/// bank day (`FUN_00676a74`), the funds' prices and the bank's rates.
struct Bank {
    today: i16,
    bank_day: i16,
    prices: [i32; 5],
    rates: [i16; 6],
    beyond_rate: i32,
    overdraft_rate: i16,
    balance_rate: i16,
}

impl Bank {
    fn of(globals: &Globals) -> Self {
        let [day, month, _] = globals.date();
        Self {
            today: globals.day() as i16,
            bank_day: finances::bank_day(day, month),
            prices: globals.fund_prices(),
            rates: finances::credit_rates(globals.credit_rate()),
            beyond_rate: i32::from(globals.loan_rate()),
            overdraft_rate: globals.overdraft_rate(),
            balance_rate: globals.balance_rate(),
        }
    }
}

/// The club's money in the bank (`FUN_0061fd97`).
fn money(team: &Team, prices: [i32; 5]) -> i64 {
    finances::cash_and_result(team).wrapping_sub(finances::deposits(team, prices)).wrapping_add(finances::loans(team))
}

/// `FUN_006482a6`: loans whose end the day counter reached close, a
/// computer club (no manager at +0x8b) borrows or pays back, then the
/// week's interest on what is left. Within the overdraft's frame the
/// original still takes the branch for money beyond it, so the part
/// "beyond" comes out negative and pays the club back at the loan rate,
/// while the whole frame costs its overdraft rate.
fn club_week(team: &mut Team, bank: &Bank) {
    let mut running = 0;
    let mut free = None;
    for slot in 0..LOANS {
        let (in_use, _, _, end) = finances::loan_slot(team, slot);
        if !in_use {
            free.get_or_insert(slot);
        } else if bank.today < end {
            running += 1;
        } else {
            finances::close_loan(team, slot, bank.bank_day);
            free.get_or_insert(slot);
        }
    }
    let mut money = money(team, bank.prices);
    if team.humans()[1] == 0 {
        if money < -DEEP {
            if running < MOST_RUNNING
                && let Some(slot) = free
            {
                finances::grant_loan(team, slot, COMPUTER_LOAN, bank.rates, bank.bank_day, COMPUTER_LOAN_DAYS);
                money = self::money(team, bank.prices);
            }
        } else if money > COMPUTER_LOAN {
            let covered = (0..LOANS).find(|&slot| {
                let (_, repayable, principal, _) = finances::loan_slot(team, slot);
                repayable && principal < money
            });
            if let Some(slot) = covered {
                finances::close_loan(team, slot, bank.bank_day);
                money = self::money(team, bank.prices);
            }
        }
    }
    let mut interest = team.bank_interest();
    if money < 0 {
        let frame = i32::from(team.overdraft());
        let limit = frame.wrapping_mul(OVERDRAFT_UNIT);
        if money < i64::from(limit) {
            let beyond = (money.wrapping_neg().wrapping_sub(i64::from(limit)) as i32) / THOUSANDS as i32;
            let cost = beyond.wrapping_mul(bank.beyond_rate).wrapping_mul(WEEK as i32) / YEAR_HUNDREDTHS as i32;
            interest = interest.wrapping_sub(cost);
            let cost = frame
                .wrapping_mul(FRAME_TENS)
                .wrapping_mul(i32::from(bank.overdraft_rate))
                .wrapping_mul(WEEK as i32)
                / FRAME_YEAR;
            interest = interest.wrapping_sub(cost);
        } else {
            interest = interest.wrapping_add(week_of(money, bank.overdraft_rate));
        }
    } else {
        interest = interest.wrapping_add(week_of(money, bank.balance_rate));
    }
    team.set_bank_interest(interest);
}

fn week_of(money: i64, rate: i16) -> i32 {
    ((money / THOUSANDS).wrapping_mul(i64::from(rate)).wrapping_mul(WEEK) / YEAR_HUNDREDTHS) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finances::CLUB_TO_TEAM;

    #[test]
    fn a_computer_club_deep_in_the_red_borrows_and_pays_its_frame_and_beyond() {
        let mut team = Team::new(&[0; Team::SIZE]).unwrap();
        team.put::<i64>(0x210 + CLUB_TO_TEAM, -4_000_000);
        team.set_overdraft(10);
        team.set_bank_interest(5);
        let bank = Bank {
            today: 131,
            bank_day: 45,
            prices: [1000; 5],
            rates: finances::credit_rates(1100),
            beyond_rate: 1300,
            overdraft_rate: 1050,
            balance_rate: 100,
        };
        club_week(&mut team, &bank);
        let (in_use, repayable, principal, end) = finances::loan_slot(&team, 0);
        assert!(in_use && repayable);
        assert_eq!((principal, end), (COMPUTER_LOAN, 45 + COMPUTER_LOAN_DAYS));
        assert_eq!(finances::loans_of(&team)[0].rates, [1100, 1075, 1050]);
        // Two millions in the red, one beyond a frame of one million:
        // 1000 × 13 % × 7 / 36000 and the frame's 10 × 10 × 10.5 % × 7 / 3600.
        assert_eq!(team.bank_interest(), 5 - 252 - 204);
    }
}
