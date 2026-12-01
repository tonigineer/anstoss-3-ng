//! The offers a human club's season start makes beside the plan
//! (`CMyStartDialog::FUN_00715be2`, the start dialog's `FUN_006720d8`):
//! the main sponsors' (dialog 124's logos), the single boards' and the
//! two boards agencies' (the boards' details), the fan article agencies'
//! ([`crate::agencies`], dialog 115) and the outfitters'. None of them is
//! kept in a save.

use crate::agencies::Offer;
use crate::finances::CLUB_TO_TEAM;
use crate::random::Random;
use crate::records::{Records, Team};

/// A main sponsor's offer, forty bytes (`DAT_01be10b8`, at most four):
/// its number (from one), its years (+2), the cut on relegation (+3),
/// the talks' figure at +6 (21), the money, the extras for the title, a
/// European place, the cup's final, a cup round and +0x1c, the
/// attendance bonus, then the gate it asks (+0x24). Beside each the
/// start keeps two bounds the talks go by: half again of each sum with
/// three years (`DAT_01be1018`), and twice each sum and ten thousand,
/// down to ten thousands (`DAT_01be0ed8`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SponsorOffer {
    pub number: i16,
    pub years: u8,
    pub cut: u8,
    pub talks: u8,
    pub sums: [i32; 7],
    pub gate: i32,
    pub most: [i32; 7],
    pub twice: [i32; 7],
}

/// A board's offer, eight bytes (`DAT_01be0e38`, at most nineteen of the
/// twenty): its number (from the cup system's forty on), its years, how
/// many boards, the sum for each. A boards agency's offer
/// (`DAT_01be0e28`, `DAT_01be0e30`) is laid out alike, its count nought
/// and its sum for all, its count the rounds of talks. A board's rounds
/// of talks are counted at +3 ([`crate::boards`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub number: u8,
    pub years: u8,
    pub count: u8,
    pub rounds: u8,
    pub sum: i32,
}

/// What the last human season start offered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartOffers {
    pub sponsors: Vec<SponsorOffer>,
    pub boards: Vec<Board>,
    pub board_agencies: [Board; 2],
    pub outfitters: [Offer; 2],
}

/// The main sponsor's years and number (club +0x509, +0x4ea).
const SPONSOR_YEARS: usize = 0x509;
const SPONSOR_NUMBER: usize = 0x4ea;
const SPONSORS_PER_SYSTEM: i32 = 40;
/// The sponsor number that is no sponsor's.
const NO_SPONSOR_NUMBER: u16 = 500;
const SPONSOR_TRIES: usize = 10;
const SPONSOR_TALKS: u8 = 21;
/// `DAT_00a3b3bc`, `DAT_00a3b3cc`, `DAT_00a3b37c`.
const TEN_THOUSAND: i32 = 10_000;
const FIVE_THOUSAND: i32 = 5_000;
const ROUND_CHANGE: i32 = 100_000;
/// The boards' unit (`DAT_00a3b3fc`) and the drawn package's
/// (`DAT_00a3b3e8`).
const BOARD_UNIT: i32 = 100;
const PACKAGE_UNIT: i32 = 800;
const MOST_BOARDS: i32 = 19;
/// The boards a club can sell, whose best offers the first agency pays.
const SOLD_BOARDS: usize = 14;
/// The numbers the boards are drawn among (`FUN_00675698(0x1e, 0x28)`).
const BOARD_PICKS: (usize, u32) = (30, 40);
const AGENCIES: u32 = 10;
const FEWEST_GATES: i32 = 501;
const FEW_GATES: i32 = 2000;
const FLAGS_AT: usize = 0x110;
const CHAMPION: u16 = 1;
const PROMOTED: u16 = 4;
const EUROPEAN_PLACE: u16 = 0x10;
const CUP_WINNER: u16 = 0x1000;
/// The club's signed count (club +0x10e).
const COUNT_AT: usize = 0x137;
/// The credit class (club +0xec).
const CLASS_AT: usize = 0x11c;

/// `n` numbers below `most`, all apart (`FUN_00675698`): each drawn
/// again while it was drawn before.
pub(crate) fn distinct(n: usize, most: u32, random: &mut Random) -> Vec<u32> {
    let most = if (most as usize) < n { n as u32 } else { most };
    let mut picks: Vec<u32> = Vec::with_capacity(n);
    for _ in 0..n {
        let v = loop {
            let v = random.below(most);
            if !picks.contains(&v) {
                break v;
            }
        };
        picks.push(v);
    }
    picks
}

/// The crowd the offers go by (`local_74`): in the game's first season
/// the league's figure (`DAT_008a7b04`), after it last season's home
/// gates' average, 2000 when below 501 (a league of fewer than two
/// clubs, `FUN_00635a8a`, would take the league's figure).
fn crowd(team: &Team, second: bool) -> i32 {
    if !second {
        return crate::settlement::FIRST_CROWDS[usize::from(team.level().min(2))];
    }
    let average = crate::settlement::home_average(team);
    if average < FEWEST_GATES { FEW_GATES } else { average }
}

fn round_package(sum: i32) -> i32 {
    let unit = if sum < ROUND_CHANGE { FIVE_THOUSAND } else { TEN_THOUSAND };
    sum / unit * unit
}

/// A boards agency's offer (`FUN_0071774b`): its years, and the sum
/// given, or with none ten to thirteen drawn times 800 times the row.
fn package(number: u8, years: u8, sum: i32, row: i32, random: &mut Random) -> Board {
    let sum = if sum == 0 { (random.below(4) as i32 + 10) * PACKAGE_UNIT * row } else { sum };
    Board { number, years, count: 0, rounds: 0, sum }
}

/// The season start's offers (`FUN_00715be2`), in its order of draws:
/// - the main sponsors' count: in the game's first season three for the
///   first league's champion or a European cup's holder, else three by a
///   draw of three (none drawn for them), else two; after it four for a
///   crowd above 35 000, the champion or a holder, three above 25 000,
///   two above 15 000 or with the club's count not below nought, else one;
/// - without a main sponsor (+0x509) the offers, each by `FUN_00716be0`
///   ([`crate::settlement::sponsor_offer`]): the first from the present
///   sponsor for the champion or a promoted club, the others drawn among
///   the system's forty, ten tries to find one not offered yet;
/// - the boards' count: fifteen and a draw of four, two more and a draw
///   of two for the champion or a promoted club, one and a draw of two
///   for a European place, two and a draw of two for the cup's winner, a
///   holder or a crowd above 40 000, one to three by the manager's
///   standing (above 4, 7, 10), one for each step of the credit class won
///   by a draw of two, at most nineteen; each board one of thirty apart
///   among the system's forty, one board below 50 of a hundred, two below
///   90, else three, one or two years, three to nine hundreds times the
///   row of `DAT_008a7aa8`;
/// - the boards agencies: the first a year for the fourteen best boards'
///   sums, the second 80 to 90 hundredths of it for two or three years,
///   each down to 5 000s, from 100 000 on to 10 000s;
/// - the fan agencies' and the outfitters' two each, two of ten apart,
///   by `FUN_007174c2` ([`crate::settlement::offer`]).
///
/// (The club's +0xfb the start sets nought after the sponsors is not
/// kept in the team record.)
pub fn draw(records: &mut Records, i: usize, system: usize, second: bool, skill: i64, random: &mut Random) {
    let held = crate::settlement::holder_of(records, i);
    let capacity = crate::settlement::stadium_capacity(records, i);
    let team = &records.teams[i];
    let flags = team.get::<u16>(FLAGS_AT);
    let champion = flags & CHAMPION != 0;
    let promoted = flags & PROMOTED != 0;
    let level = usize::from(team.level().min(2));
    let crowd = crowd(team, second);
    let sponsors = if !second {
        if (level == 0 && champion) || held != 0 || random.below(3) == 0 { 3 } else { 2 }
    } else if crowd < 35_001 && !champion && held == 0 {
        if crowd >= 25_001 {
            3
        } else if crowd > 15_000 || team.get::<i8>(COUNT_AT) >= 0 {
            2
        } else {
            1
        }
    } else {
        4
    };
    let mut offers = StartOffers::default();
    if team.get::<u8>(SPONSOR_YEARS + CLUB_TO_TEAM) == 0 {
        let present = team.get::<u16>(SPONSOR_NUMBER + CLUB_TO_TEAM);
        let mut number: i32 = if (promoted || champion) && present != NO_SPONSOR_NUMBER { i32::from(present as i16) - 1 } else { -1 };
        let first = system as i32 * SPONSORS_PER_SYSTEM;
        for _ in 0..sponsors {
            if number < 0 {
                for _ in 0..SPONSOR_TRIES {
                    number = random.below(SPONSORS_PER_SYSTEM as u32) as i32 + first;
                    if !offers.sponsors.iter().any(|o| i32::from(o.number) == number + 1) {
                        break;
                    }
                }
            }
            let mut offer = crate::settlement::sponsor_offer(team, system, held, crowd, capacity, second, random);
            offer.number = (number + 1) as i16;
            offer.talks = SPONSOR_TALKS;
            offer.most = offer.sums.map(|v| v.wrapping_mul(15) / 10);
            offer.twice = offer.sums.map(|v| TEN_THOUSAND.wrapping_add(v.wrapping_mul(2)) / TEN_THOUSAND * TEN_THOUSAND);
            offers.sponsors.push(offer);
            number = -1;
        }
    }
    let first_draw = random.below(4) as i32;
    let mut boards = first_draw + 15;
    if champion || promoted {
        boards = random.below(2) as i32 + first_draw + 17;
    }
    if flags & EUROPEAN_PLACE != 0 {
        boards += 1 + random.below(2) as i32;
    }
    if flags & CUP_WINNER != 0 || held != 0 || crowd > 40_000 {
        boards += 2 + random.below(2) as i32;
    }
    boards += match skill {
        11.. => 3,
        8..=10 => 2,
        5..=7 => 1,
        _ => 0,
    };
    for _ in 0..team.get::<u8>(CLASS_AT) {
        if random.below(2) != 0 {
            boards += 1;
        }
    }
    let boards = boards.min(MOST_BOARDS) as usize;
    let row = crate::settlement::BOARD_ROWS.get(system * 3 + level).copied().unwrap_or(0);
    let picks = distinct(BOARD_PICKS.0, BOARD_PICKS.1, random);
    let base = (system as i32 * SPONSORS_PER_SYSTEM) as u8;
    for &pick in picks.iter().take(boards) {
        let count = match random.below(100) {
            0..50 => 1,
            50..90 => 2,
            _ => 3,
        };
        let years = random.below(2) as u8 + 1;
        let sum = (random.below(7) as i32 + 3) * BOARD_UNIT * row;
        offers.boards.push(Board { number: base.wrapping_add(1).wrapping_add(pick as u8), years, count, rounds: 0, sum });
    }
    let mut taken = vec![false; offers.boards.len()];
    let mut best: i32 = 0;
    for _ in 0..SOLD_BOARDS {
        let mut pick: Option<usize> = None;
        let mut most = -1;
        for (k, b) in offers.boards.iter().enumerate() {
            if !taken[k] && most < b.sum {
                most = b.sum;
                pick = Some(k);
            }
        }
        if let Some(k) = pick {
            best = best.wrapping_add(most);
            taken[k] = true;
        }
    }
    let picks = distinct(2, AGENCIES, random);
    let sum = round_package(best);
    offers.board_agencies[0] = package(picks[0] as u8 + 1, 1, sum, row, random);
    let sum = round_package(((random.below(11) + 80) as i64 * i64::from(sum as u32) / 100) as i32);
    let years = random.below(2) as u8 + 2;
    offers.board_agencies[1] = package(picks[1] as u8 + 1, years, sum, row, random);
    let team = &records.teams[i];
    let agencies = pair(team, system, crowd, random);
    offers.outfitters = pair(team, system, crowd, random);
    records.agency_offers = agencies;
    records.start_offers = offers;
}

/// Two offers of two of ten apart, each by `FUN_007174c2`.
fn pair(team: &Team, system: usize, crowd: i32, random: &mut Random) -> [Offer; 2] {
    let picks = distinct(2, AGENCIES, random);
    let mut made = [Offer::default(); 2];
    for (offer, pick) in made.iter_mut().zip(picks) {
        let (years, sum) = crate::settlement::offer(team, system, crowd, random);
        *offer = Offer { agency: pick as u8 + 1, years, rounds: 0, sum };
    }
    made
}

/// Whether a board's offer stands (`FUN_005c8c22`'s look over the twenty
/// for one with years).
pub fn a_board_offered(records: &Records) -> bool {
    records.start_offers.boards.iter().any(|b| b.years != 0)
}

/// What the comparison of the main sponsors' offers (dialog 247,
/// `CSponsorVergleich`) counts towards each offer's most: the cup rounds
/// won (dialog 124's +0x1a18, three as the sponsor search opens) and
/// which of the seven sums (the preparation's calculation's +0x1536,
/// eight words, all set as it opens; the eighth is never read).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub rounds: i16,
    pub counted: [bool; 7],
}

impl Default for Comparison {
    fn default() -> Self {
        Self { rounds: 3, counted: [true; 7] }
    }
}

/// The comparison's sums: the money, the title, a European place, the
/// cup won, a cup round, the European cup won, the attendance bonus.
pub const TITLE_SUM: usize = 1;
pub const EUROPEAN_PLACE_SUM: usize = 2;
pub const CUP_ROUND_SUM: usize = 4;

/// The units the comparison rounds each sum in (`DAT_00a3b3e4`, the cup
/// round's `DAT_00a3b3fc`; the constructor 0x573310 sets them) and its
/// steps (0x8899d8).
const COMPARED_UNITS: [i64; 7] = [1000, 1000, 1000, 1000, 100, 1000, 1000];
const COMPARED_STEPS: [(i64, i64); 7] =
    [(100, 1), (300, 5), (1000, 10), (3000, 50), (6000, 100), (10_000, 500), (crate::finances::ON, 1000)];

/// An offer's seven sums as the comparison shows them (`FUN_00574212`):
/// each in its unit, rounded down onto the steps.
pub fn compared_sums(offer: &SponsorOffer) -> [i32; 7] {
    use crate::finances::{amount_at, step_of};
    std::array::from_fn(|k| {
        let unit = COMPARED_UNITS[k];
        let at = step_of(&COMPARED_STEPS, i64::from(offer.sums[k]) / unit);
        (amount_at(&COMPARED_STEPS, at) * unit) as i32
    })
}

/// The most an offer pays a year as the comparison counts it
/// (`FUN_00574326`): the sums counted, a cup round times the rounds
/// won; with both the title and a European place counted only the
/// larger, the title where it is larger. An amateur side counts
/// neither of those two.
pub fn compared_most(sums: &[i32; 7], comparison: &Comparison, amateurs: bool) -> i32 {
    let counted = &comparison.counted;
    let either = if counted[TITLE_SUM] && counted[EUROPEAN_PLACE_SUM] {
        Some(if sums[EUROPEAN_PLACE_SUM] < sums[TITLE_SUM] { TITLE_SUM } else { EUROPEAN_PLACE_SUM })
    } else {
        None
    };
    (0..7).fold(0i32, |most, k| {
        let title_or_place = k == TITLE_SUM || k == EUROPEAN_PLACE_SUM;
        if (amateurs && title_or_place) || !counted[k] {
            return most;
        }
        if k == CUP_ROUND_SUM {
            return most.wrapping_add(sums[k].wrapping_mul(i32::from(comparison.rounds)));
        }
        if title_or_place && either.is_some_and(|e| e != k) {
            return most;
        }
        most.wrapping_add(sums[k])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The comparison rounds each sum onto its steps in its unit and
    /// counts the larger of the title and a European place, a cup round
    /// for each round won.
    #[test]
    fn the_comparison_rounds_and_counts_the_offers() {
        let offer = SponsorOffer {
            sums: [1_234_567, 2_750_000, 1_250_000, 1_400_000, 123_456, 3_499_999, 151_234],
            ..Default::default()
        };
        let sums = compared_sums(&offer);
        assert_eq!(sums, [1_200_000, 2_750_000, 1_250_000, 1_400_000, 120_000, 3_400_000, 150_000]);
        let all = Comparison::default();
        let most = 1_200_000 + 2_750_000 + 1_400_000 + 3 * 120_000 + 3_400_000 + 150_000;
        assert_eq!(compared_most(&sums, &all, false), most);
        let mut no_title = all;
        no_title.counted[TITLE_SUM] = false;
        no_title.rounds = 5;
        assert_eq!(compared_most(&sums, &no_title, false), most - 2_750_000 + 1_250_000 + 2 * 120_000);
        assert_eq!(compared_most(&sums, &all, true), most - 2_750_000);
    }

    /// On SeasonEnd364's human club, its main sponsor's years cleared:
    /// the sponsors' offers apart among the system's forty, each with its
    /// bounds; fifteen to nineteen boards at the row's hundreds; the first
    /// boards agency paying the fourteen best, the second 80 to 90
    /// hundredths of it; the agencies' and outfitters' pairs apart.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_start_makes_its_offers() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept").join("SeasonEnd364.an3");
        let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
        let i = records.teams.iter().position(|t| t.humans()[1] != 0 && records.globals.played(i16::from(t.country()))).unwrap();
        records.teams[i].put::<u8>(SPONSOR_YEARS + CLUB_TO_TEAM, 0);
        let system = usize::from(records.countries.cup_system(usize::from(records.teams[i].country())));
        let level = usize::from(records.teams[i].level().min(2));
        let row = crate::settlement::BOARD_ROWS[system * 3 + level];
        for seed in 1..40 {
            draw(&mut records, i, system, true, 6, &mut Random::new(seed));
            let o = &records.start_offers;
            assert!((1..=4).contains(&o.sponsors.len()));
            let first = system as i16 * 40;
            for (k, s) in o.sponsors.iter().enumerate() {
                assert!((first + 1..=first + 40).contains(&s.number), "{s:?}");
                assert!(o.sponsors[..k].iter().all(|t| t.number != s.number) || records.teams[i].get::<u16>(FLAGS_AT) & 5 != 0);
                assert!((1..=6).contains(&s.years) && s.talks == SPONSOR_TALKS);
                assert_eq!(s.most, s.sums.map(|v| v * 15 / 10));
                assert_eq!(s.twice, s.sums.map(|v| (v * 2 + 10_000) / 10_000 * 10_000));
            }
            assert!((15..=19).contains(&o.boards.len()));
            for b in &o.boards {
                assert!((1..=2).contains(&b.years) && (1..=3).contains(&b.count));
                assert!(b.sum % (100 * row) == 0 && (3..=9).contains(&(b.sum / (100 * row))));
            }
            let mut sums: Vec<i32> = o.boards.iter().map(|b| b.sum).collect();
            sums.sort_unstable_by(|a, b| b.cmp(a));
            let best: i32 = sums.iter().take(14).sum();
            let [a, b] = o.board_agencies;
            assert_eq!((a.years, a.sum), (1, round_package(best)));
            assert!((2..=3).contains(&b.years) && b.sum <= a.sum * 9 / 10 && b.sum >= round_package(a.sum * 8 / 10) - 10_000);
            assert_ne!(a.number, b.number);
            for pair in [records.agency_offers, o.outfitters] {
                assert_ne!(pair[0].agency, pair[1].agency);
                assert!(pair.iter().all(|p| (1..=10).contains(&p.agency) && (1..=2).contains(&p.years)));
            }
        }
    }
}
