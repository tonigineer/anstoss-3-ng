//! The fan article agencies' offers the season start makes a human club
//! (`FUN_00715be2`, the start dialog's `FUN_006720d8`), and the talks of
//! the plan's merchandise (dialog 115) about them (dialog 112,
//! `CKalkFanagenturVerhandeln`).

use crate::finances::CLUB_TO_TEAM;
use crate::random::Random;
use crate::records::Team;

/// An agency's offer, eight bytes (`DAT_01be0e18`, `DAT_01be0e20`): which
/// agency (from one, its name text 1627 on), the years, the rounds of
/// talks so far, the sum a year.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    pub agency: u8,
    pub years: u8,
    pub rounds: u8,
    pub sum: i32,
}

/// The agencies the two offers are drawn from, two different ones
/// (`FUN_00675698(2, 10)`).
const AGENCIES: u32 = 10;
/// Gates of last season below this count as 2000 for the offers.
const FEWEST_GATES: i32 = 501;
const FEW_GATES: i32 = 2000;

/// The two offers (`FUN_00715be2`'s fourth part): two agencies drawn
/// apart, each offer as the shirt's and the television's
/// (`FUN_007174c2`), by the crowd of `local_74` — in the game's first
/// season the league's figure (`DAT_008a7b04`), after it last season's
/// home gates' average, 2000 when below 501 (a league of fewer than two
/// clubs, `FUN_00635a8a`, would take the league's figure). The sponsors',
/// boards' and outfitters' offers the original draws first are not made
/// yet, so the draws here come earlier in the stream than there.
pub fn draw(team: &Team, system: usize, second: bool, random: &mut Random) -> [Offer; 2] {
    let crowd = if second {
        let average = crate::settlement::home_average(team);
        if average < FEWEST_GATES { FEW_GATES } else { average }
    } else {
        crate::settlement::FIRST_CROWDS[usize::from(team.level().min(2))]
    };
    let picks = distinct(random);
    picks.map(|pick| {
        let (years, sum) = crate::settlement::offer(team, system, crowd, random);
        Offer { agency: pick + 1, years, rounds: 0, sum }
    })
}

fn distinct(random: &mut Random) -> [u8; 2] {
    let first = random.below(AGENCIES);
    let second = loop {
        let v = random.below(AGENCIES);
        if v != first {
            break v;
        }
    };
    [first as u8, second as u8]
}

/// The sum as the talks show and sign it (`FUN_007169f0`).
pub fn shown_sum(offer: &Offer) -> i32 {
    crate::settlement::round_by_size(offer.sum)
}

/// How much less willing an agency is with each round
/// (`OnClicked_IDC_KALK_BANDV_VERHANDELN`'s 2).
const EAGERNESS: i32 = 2;
const RAISE_LEAST: i32 = 1000;
const RAISE_ROUND: i32 = 10;

/// A round of talks (`FUN_004e2afc(2)`): a draw below a hundred; on an
/// offer still standing the round is counted, and a draw above ten times
/// the rounds less two raises the sum by a tenth, at least 1000, down to
/// tens (a draw below three would take a fifth when above the 2, which
/// it never is); else the agency is gone, its years nought. Whether the
/// offer still stands.
pub fn negotiate(offer: &mut Offer, random: &mut Random) -> bool {
    let r = random.below(100) as i32;
    if offer.years == 0 {
        return false;
    }
    offer.rounds = offer.rounds.wrapping_add(1);
    if i32::from(offer.rounds) * 10 - EAGERNESS < r {
        let _fifth = random.below(3) as i32 + 7 < EAGERNESS;
        let raise = (offer.sum / 10).max(RAISE_LEAST);
        offer.sum = offer.sum.wrapping_add(raise) / RAISE_ROUND * RAISE_ROUND;
        true
    } else {
        offer.years = 0;
        false
    }
}

/// The club's agency, its years, its rounds and the sum a year; the
/// merchandise's booked income.
const AGENCY: usize = 0x5a8;
const AGENCY_SUM: usize = 0x5ac;
const BOOKED_MERCHANDISE: usize = 0x30c;

/// The offer taken (`FUN_004e29e8`), when it stands: the club's booked
/// merchandise income and the agency's sum its shown sum, the agency's
/// four bytes the offer's first four (the agency, the years, the rounds
/// and the nought after them).
pub fn sign(team: &mut Team, offer: &Offer) {
    if offer.years == 0 {
        return;
    }
    let sum = shown_sum(offer);
    team.put::<i32>(BOOKED_MERCHANDISE + CLUB_TO_TEAM, sum);
    for (k, v) in [offer.agency, offer.years, offer.rounds, 0].into_iter().enumerate() {
        team.put::<u8>(AGENCY + k + CLUB_TO_TEAM, v);
    }
    team.put::<i32>(AGENCY_SUM + CLUB_TO_TEAM, sum);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_raises_or_ends_the_offer() {
        let mut random = Random::new(7);
        let mut offer = Offer { agency: 3, years: 2, rounds: 0, sum: 123_456 };
        let mut sums = vec![offer.sum];
        while negotiate(&mut offer, &mut random) {
            sums.push(offer.sum);
        }
        assert_eq!(offer.years, 0);
        assert!(offer.rounds >= 1 && usize::from(offer.rounds) == sums.len());
        for w in sums.windows(2) {
            assert_eq!(w[1], (w[0] + (w[0] / 10).max(1000)) / 10 * 10);
        }
        let rounds = offer.rounds;
        assert!(!negotiate(&mut offer, &mut random));
        assert_eq!(offer.rounds, rounds);
    }
}
