//! The perimeter boards and the outfitter as the season preparation lets
//! them (KALKULATION.md §4.1): the boards' calculation (dialog 111,
//! `CKalkBandenwerbung`) shows the boards let one by one and the firms'
//! offers for them that the season start made ([`crate::start_offers`]);
//! a firm's offer is talked over in dialog 112 (`CKalkBandenVerhandeln`)
//! and taken into a free board. The two boards agencies' offers and the
//! two outfitters' (dialog 490, `CKalkAusruester`) are talked over and
//! signed in place, as the fan article agencies' are ([`crate::agencies`]).

use crate::agencies::{self, Offer};
use crate::finances::CLUB_TO_TEAM;
use crate::random::Random;
use crate::records::Team;
use crate::start_offers::Board;

/// The boards a club lets one by one: fourteen of eight bytes from club
/// +0x530 — the firm, its years, how many boards, a byte, the sum for
/// each.
pub const SLOTS: usize = 14;
const SLOTS_AT: usize = 0x530;
const SLOT: usize = 8;
/// The boards agency's eight bytes (club +0x5a0) and the outfitter's
/// (+0x5b0), laid out alike, the sum for all.
const AGENCY_AT: usize = 0x5a0;
const OUTFITTER_AT: usize = 0x5b0;
/// The most rounds a firm talks (`FUN_004e0415`), the chance it leaves
/// at most fifty hundredths less two for each of the manager's skill;
/// a raise of a tenth below four times the skill, else of a twentieth,
/// at least the boards' unit (`DAT_00a3b3fc`).
const MOST_ROUNDS: u8 = 99;
const LEAVING_MOST: i64 = 50;
const BOARD_UNIT: i32 = 100;

fn read(team: &Team, club: usize) -> Board {
    let at = club + CLUB_TO_TEAM;
    Board {
        number: team.get::<u8>(at),
        years: team.get::<u8>(at + 1),
        count: team.get::<u8>(at + 2),
        rounds: team.get::<u8>(at + 3),
        sum: team.get::<i32>(at + 4),
    }
}

fn write(team: &mut Team, club: usize, b: &Board) {
    let at = club + CLUB_TO_TEAM;
    for (k, v) in [b.number, b.years, b.count, b.rounds].into_iter().enumerate() {
        team.put::<u8>(at + k, v);
    }
    team.put::<i32>(at + 4, b.sum);
}

/// The fourteen boards let one by one, each as it stands.
pub fn slots(team: &Team) -> [Board; SLOTS] {
    std::array::from_fn(|k| read(team, SLOTS_AT + SLOT * k))
}

/// Whether a board is let one by one (`FUN_0071680a`).
pub fn any_let(team: &Team) -> bool {
    slots(team).iter().any(|b| b.years != 0)
}

/// The boards agency's eight bytes and the outfitter's.
pub fn agency(team: &Team) -> Board {
    read(team, AGENCY_AT)
}

pub fn outfitter(team: &Team) -> Board {
    read(team, OUTFITTER_AT)
}

/// The boards let one by one, as the calculation sums them
/// (`FUN_004e12e9`): how many, how many of them for more than a year,
/// what they bring; nothing while an agency has the boards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub sold: i32,
    pub beyond: i32,
    pub income: i32,
}

pub fn tally(team: &Team) -> Tally {
    if agency(team).years != 0 {
        return Tally::default();
    }
    slots(team).iter().filter(|b| b.years != 0).fold(Tally::default(), |t, b| Tally {
        sold: t.sold + i32::from(b.count),
        beyond: t.beyond + if b.years > 1 { i32::from(b.count) } else { 0 },
        income: t.income.wrapping_add(b.sum.wrapping_mul(i32::from(b.count))),
    })
}

/// The firms' offers that stand, as the list shows them: up to the first
/// without years (`FUN_004e11f1`).
pub fn standing(offers: &[Board]) -> impl Iterator<Item = &Board> {
    offers.iter().take_while(|b| b.years != 0)
}

/// A firm's offer taken (`FUN_004e1d8d`), when it stands: into the first
/// free board with its sum as shown (`FUN_007169f0`), if one is free,
/// and gone from the offers; then the offers kept within the boards
/// still free (`FUN_004e1e9f`): each count at most what is left, all
/// years nought once the fourteen are let.
pub fn take(team: &mut Team, offers: &mut Vec<Board>, k: usize) {
    let Some(&offer) = offers.get(k) else { return };
    if offer.years == 0 {
        return;
    }
    if let Some(free) = slots(team).iter().position(|b| b.years == 0) {
        let sum = agencies::shown(offer.sum);
        write(team, SLOTS_AT + SLOT * free, &Board { sum, ..offer });
    }
    offers.remove(k);
    let sold: i32 =
        slots(team).iter().filter(|b| b.years != 0).map(|b| i32::from(b.count)).sum();
    let left = SLOTS as i32 - sold;
    for o in offers.iter_mut() {
        if left > 0 {
            if i32::from(o.count) > left {
                o.count = left as u8;
            }
        } else {
            o.years = 0;
        }
    }
}

/// A firm that left the talks: its offer gone, the rest closed up
/// (`OnSelChange_IDC_KALK_BAND_LISTE`'s 10).
pub fn drop_offer(offers: &mut Vec<Board>, k: usize) {
    if k < offers.len() {
        offers.remove(k);
    }
}

/// How a round of talks with a firm ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// Nothing talked: the offer gone or talked out.
    None,
    Raised,
    /// The firm left the talks.
    Left,
}

/// A round of talks with a firm about its offer (`FUN_004e0415`), by the
/// manager's skill (`FUN_0040a0c5`): on an offer with years talked less
/// than 99 times, the round counted, and a draw below a hundred under ten
/// times the rounds (at most fifty less twice the skill) ends it; else a
/// second draw below four times the skill raises the sum a tenth, any
/// other a twentieth, at least a hundred.
pub fn talk(offer: &mut Board, skill: i64, random: &mut Random) -> Round {
    if offer.years == 0 || offer.rounds >= MOST_ROUNDS {
        return Round::None;
    }
    offer.rounds += 1;
    let chance = (i64::from(offer.rounds) * 10).min(LEAVING_MOST - 2 * skill);
    if i64::from(random.below(100)) < chance {
        return Round::Left;
    }
    let raise = if i64::from(random.below(100)) < skill * 4 { offer.sum / 10 } else { offer.sum / 20 };
    offer.sum = offer.sum.wrapping_add(raise.max(BOARD_UNIT));
    Round::Raised
}

/// A boards agency's offer as the fan article agencies' talks take it:
/// its count the rounds.
fn as_offer(b: &Board) -> Offer {
    Offer { agency: b.number, years: b.years, rounds: b.count, sum: b.sum }
}

/// A round of talks with a boards agency (`FUN_004e1fd9(.., 2)`), as with
/// a fan article agency ([`agencies::negotiate`]). Whether it stands.
pub fn negotiate_agency(offer: &mut Board, random: &mut Random) -> bool {
    let mut o = as_offer(offer);
    let stands = agencies::negotiate(&mut o, random);
    (offer.years, offer.count, offer.sum) = (o.years, o.rounds, o.sum);
    stands
}

/// A boards agency's offer signed (`FUN_004e217c`), when it stands: its
/// sum as shown, in the offer and in the club's eight bytes at +0x5a0.
/// Whether it was signed.
pub fn sign_agency(team: &mut Team, offer: &mut Board) -> bool {
    if offer.years == 0 {
        return false;
    }
    offer.sum = agencies::shown(offer.sum);
    write(team, AGENCY_AT, offer);
    true
}

/// An outfitter's offer signed (`FUN_004e00b8`) alike, at +0x5b0.
pub fn sign_outfitter(team: &mut Team, offer: &mut Offer) -> bool {
    if offer.years == 0 {
        return false;
    }
    offer.sum = agencies::shown(offer.sum);
    let b = Board { number: offer.agency, years: offer.years, count: offer.rounds, rounds: 0, sum: offer.sum };
    write(team, OUTFITTER_AT, &b);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Team {
        Team::new(&vec![0; Team::SIZE]).unwrap()
    }

    #[test]
    fn a_taken_offer_fills_a_free_board_and_caps_the_rest() {
        let mut team = team();
        for k in 0..5 {
            write(&mut team, SLOTS_AT + SLOT * k, &Board { number: 50, years: 1, count: 2, rounds: 0, sum: 1000 });
        }
        write(&mut team, SLOTS_AT + SLOT * 1, &Board::default());
        let mut offers = vec![
            Board { number: 41, years: 2, count: 3, rounds: 4, sum: 12_345 },
            Board { number: 42, years: 1, count: 3, rounds: 0, sum: 900 },
        ];
        take(&mut team, &mut offers, 0);
        let s = slots(&team);
        assert_eq!(s[1], Board { number: 41, years: 2, count: 3, rounds: 4, sum: 12_000 });
        // Eight and three let, three left: the other offer's count capped.
        assert_eq!(tally(&team), Tally { sold: 11, beyond: 3, income: 8 * 1000 + 36_000 });
        assert_eq!(offers, vec![Board { number: 42, years: 1, count: 3, rounds: 0, sum: 900 }]);
        write(&mut team, SLOTS_AT + SLOT * 6, &Board { number: 43, years: 1, count: 3, rounds: 0, sum: 1 });
        offers.push(Board { number: 44, years: 1, count: 1, rounds: 0, sum: 1 });
        take(&mut team, &mut offers, 1);
        assert!(offers.iter().all(|o| o.years == 0), "all fourteen let");
    }

    #[test]
    fn a_firm_raises_or_leaves() {
        let mut random = Random::new(3);
        let mut offer = Board { number: 41, years: 1, count: 1, rounds: 0, sum: 1500 };
        let mut sums = vec![offer.sum];
        loop {
            match talk(&mut offer, 5, &mut random) {
                Round::Raised => sums.push(offer.sum),
                Round::Left => break,
                Round::None => unreachable!(),
            }
        }
        assert!(sums.windows(2).all(|w| w[1] - w[0] >= 100));
        assert_eq!(usize::from(offer.rounds), sums.len());
    }
}
