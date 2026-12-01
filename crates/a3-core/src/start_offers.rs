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
/// the sponsor's annoyance in the talks (+4) and their rounds (+5), the
/// annoyance at which he leaves (+6, 21), the money, the extras for the
/// title, a European place, the cup's final, a cup round and +0x1c, the
/// attendance bonus, then the gate it asks (+0x24). Beside each the
/// start keeps the manager's demand the talks (dialog 248) go by: half
/// again of each sum with three years (`DAT_01be1018`, its cut at +3
/// never cleared, so nought after loading), the demand of the last round
/// (`DAT_01be0f78`, never written by the start) and the spinners' tops,
/// twice each sum and ten thousand, down to ten thousands
/// (`DAT_01be0ed8`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SponsorOffer {
    pub number: i16,
    pub years: u8,
    pub cut: u8,
    pub annoyance: u8,
    pub rounds: u8,
    pub talks: u8,
    pub sums: [i32; 7],
    pub gate: i32,
    pub demand: [i32; 7],
    pub demand_years: u8,
    pub demand_cut: u8,
    pub asked: [i32; 7],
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
/// The years the manager's demand starts at (`DAT_01be101a`).
const DEMAND_YEARS: u8 = 3;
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
            offer.demand = offer.sums.map(|v| v.wrapping_mul(15) / 10);
            offer.demand_years = DEMAND_YEARS;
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
    stepped(&offer.sums)
}

/// Seven sums each in its unit, rounded down onto the steps (the talks'
/// `FUN_00575711`, the comparison's `FUN_00574212`).
pub fn stepped(sums: &[i32; 7]) -> [i32; 7] {
    std::array::from_fn(|k| demand_at(k, demand_place(k, sums[k])))
}

/// Where a sum stands on its spinner in the talks (`FUN_005c690b` of the
/// sum in its unit).
pub fn demand_place(k: usize, sum: i32) -> i32 {
    crate::finances::step_of(&COMPARED_STEPS, i64::from(sum) / COMPARED_UNITS[k])
}

/// The sum a spinner's place stands for (`FUN_005c69c9` times the unit).
pub fn demand_at(k: usize, place: i32) -> i32 {
    (crate::finances::amount_at(&COMPARED_STEPS, place) * COMPARED_UNITS[k]) as i32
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

/// The talks' tops for the cut (in hundredths) and the years.
pub const MOST_CUT: i32 = 40;
pub const YEARS_RANGE: (i32, i32) = (1, 5);
/// The rounds of talks counted (+5 stops at twenty).
const MOST_ROUNDS: u8 = 20;

/// The most a column of the talks pays a year (`FUN_00575797`,
/// `FUN_0057593a`, the demand's `FUN_00575b00`): the sums, of the title
/// and a European place the larger alone (the title where it is larger),
/// a cup round five times; an amateur side neither of those two.
pub fn talks_most(sums: &[i32; 7], amateurs: bool) -> i32 {
    (0..7).fold(0i32, |most, k| match k {
        TITLE_SUM | EUROPEAN_PLACE_SUM if amateurs => most,
        TITLE_SUM if sums[EUROPEAN_PLACE_SUM] < sums[TITLE_SUM] => most.wrapping_add(sums[k]),
        EUROPEAN_PLACE_SUM if sums[TITLE_SUM] <= sums[EUROPEAN_PLACE_SUM] => most.wrapping_add(sums[k]),
        TITLE_SUM | EUROPEAN_PLACE_SUM => most,
        CUP_ROUND_SUM => most.wrapping_add(sums[k].wrapping_mul(5)),
        _ => most.wrapping_add(sums[k]),
    })
}

/// Whether the sponsor's offer meets the demand (`FUN_00576844`): no sum
/// below it (an amateur side's title and European place aside), the same
/// years and a cut no higher. Verhandeln is shut while it does.
pub fn meets(offer: &SponsorOffer, amateurs: bool) -> bool {
    let counted = |k: usize| !(amateurs && (k == TITLE_SUM || k == EUROPEAN_PLACE_SUM));
    (0..7).all(|k| !counted(k) || offer.sums[k] >= offer.demand[k])
        && offer.years == offer.demand_years
        && offer.cut <= offer.demand_cut
}

/// A round of talks with a main sponsor (`FUN_00575d4b`, dialog 248's
/// Verhandeln). Each sum (an amateur side's title and European place
/// aside) is weighed by the demand in hundredths of the offer, ftol'd
/// into a word: from 101 the sponsor is asked for more by that less 90,
/// below 100 for less by 110 less it, an offer of nothing for more by 60.
/// The money, and a cup round asked above 10 000, are weighed three
/// times, the rest once:
/// - asked for less, the offer falls to the demand and each time the
///   annoyance (+4) eases by one, below 80 only by a draw of a hundred
///   under the weight;
/// - asked for more up to 60, a draw below the weight and five raises
///   the annoyance (later times only while none did), an offer of
///   nothing becomes a quarter of the demand and one, then the offer
///   rises by four to eight hundredths; above 60 each hundred over a
///   hundred raises it on nine draws of ten, the rest by a draw below
///   five times it, and the offer rises by 7–15 hundredths, from a
///   weight of 150 (as the last time began) by 16–26;
/// - asked for exactly it, the offer comes up to the demand;
///
/// and no sum rises past the demand. Then each sum whose demand rose
/// since the last round raises the annoyance, after easing it once for
/// each other of the first six asked for less by more than 14 (below 100
/// by a draw). The first round points the last round's demand at the
/// demand itself (`*(this+0x3f88) = *(this+0x3f84)`, a pointer, so for
/// as long as the dialog stays open nothing counts as raised;
/// `aliased`), a round of a dialog opened again compares with
/// `DAT_01be0f78`. From the third round the years come one nearer the
/// demand on a draw below 80; a cut above the demand falls by ten (at an
/// annoyance from 6, a draw below 30) or five (above 10, a draw below
/// 50), and one then below the demand clears the demand's cut. From the
/// fourth round the annoyance rises at least by one, and when it rose a
/// draw below three times the manager's negotiating (`skill`, his
/// level's first ability, mgr +0x17fa) eases it by one.
pub fn talk(offer: &mut SponsorOffer, amateurs: bool, aliased: &mut bool, skill: i32, random: &mut Random) {
    let mut times = [1u8; 7];
    times[0] = 3;
    if offer.demand[CUP_ROUND_SUM] > TEN_THOUSAND {
        times[CUP_ROUND_SUM] = 3;
    }
    if offer.rounds == 0 {
        *aliased = true;
    }
    if offer.rounds < MOST_ROUNDS {
        offer.rounds += 1;
    }
    let before = offer.annoyance;
    let mut way = [0i8; 7];
    let mut weight = [0i16; 7];
    for k in 0..7 {
        if offer.sums[k] < 1 {
            (weight[k], way[k]) = (60, 1);
            continue;
        }
        let share = (i64::from(offer.demand[k]) * 100 / i64::from(offer.sums[k])) as i16;
        weight[k] = share;
        if share >= 101 {
            (weight[k], way[k]) = (share.wrapping_sub(90), 1);
        } else if share < 100 {
            (weight[k], way[k]) = (110i16.wrapping_sub(share), -1);
        }
    }
    let counted = |k: usize| !(amateurs && (k == TITLE_SUM || k == EUROPEAN_PLACE_SUM));
    let ease = |offer: &mut SponsorOffer, random: &mut Random, w: i16, by_draw: bool| {
        if (!by_draw || (random.below(100) as i16) < w) && offer.annoyance != 0 {
            offer.annoyance -= 1;
        }
    };
    let raise = |offer: &mut SponsorOffer, k: usize, hundredths: i64| {
        offer.sums[k] = offer.sums[k].wrapping_add((hundredths * i64::from(offer.sums[k]) / 100) as i32);
    };
    for k in (0..7).filter(|&k| counted(k)) {
        match way[k] {
            -1 => {
                offer.sums[k] = offer.demand[k];
                for _ in 0..times[k] {
                    ease(offer, random, weight[k], weight[k] < 80);
                }
            }
            0 => offer.sums[k] = offer.sums[k].max(offer.demand[k]),
            _ if weight[k] < 61 => {
                let mut raised = 0;
                for n in 1..=times[k] {
                    if (raised == 0 || n == 1) && (random.below(100) as i32) < i32::from(weight[k]) + 5 {
                        offer.annoyance = offer.annoyance.wrapping_add(1);
                        raised += 1;
                    }
                }
                if offer.sums[k] == 0 {
                    offer.sums[k] = offer.demand[k] / 4 + 1;
                }
                let by = i64::from(random.below(5)) + 4;
                raise(offer, k, by);
            }
            _ => {
                let mut last = weight[k];
                for _ in 0..times[k] {
                    last = weight[k];
                    while weight[k] > 100 {
                        if random.below(10) != 0 {
                            offer.annoyance = offer.annoyance.wrapping_add(1);
                        }
                        weight[k] -= 100;
                    }
                    if (random.below(100) as i32) < i32::from(weight[k]) * 5 {
                        offer.annoyance = offer.annoyance.wrapping_add(1);
                    }
                }
                let by = if last < 150 { i64::from(random.below(9)) + 7 } else { i64::from(random.below(11)) + 16 };
                raise(offer, k, by);
            }
        }
        offer.sums[k] = offer.sums[k].min(offer.demand[k]);
    }
    for k in (0..7).filter(|&k| counted(k)) {
        for _ in 0..times[k] {
            let last = if *aliased { offer.demand[k] } else { offer.asked[k] };
            if last >= offer.demand[k] {
                continue;
            }
            for l in (0..6).filter(|&l| l != k && way[l] < 0 && weight[l] > 14) {
                ease(offer, random, weight[l], weight[l] < 100);
            }
            offer.annoyance = offer.annoyance.wrapping_add(1);
            offer.asked[k] = offer.demand[k];
        }
    }
    if offer.rounds > 2 && random.below(100) < 80 {
        if offer.demand_years < offer.years {
            offer.years -= 1;
        } else if offer.years < offer.demand_years {
            offer.years += 1;
        }
    }
    if offer.demand_cut < offer.cut {
        let by = if offer.annoyance >= 6 && random.below(100) <= 29 {
            10
        } else if offer.annoyance > 10 && random.below(100) < 50 {
            5
        } else {
            0
        };
        if by < offer.cut {
            offer.cut -= by;
        }
        if offer.cut < offer.demand_cut {
            offer.demand_cut = 0;
        }
    }
    if offer.rounds > 3 {
        offer.annoyance = if before < offer.annoyance { offer.annoyance.wrapping_add(1) } else { before.wrapping_add(1) };
    }
    if before < offer.annoyance && random.below(100) < skill.wrapping_mul(3) as u32 && offer.annoyance != 0 {
        offer.annoyance -= 1;
    }
}

/// The contract signed (`FUN_00671bce` on the club's +0x210, then dialog
/// 124's `0x4efd47`): the sponsor's number at club +0x4ea, the years,
/// cut, annoyance, rounds and limit at +0x509…+0x50d, the seven sums from
/// +0x510 and the gate at +0x52c; an amateur side has neither the title's
/// nor a European place's extra.
pub fn sign(team: &mut Team, offer: &SponsorOffer, amateurs: bool) {
    let club = |o: usize| o + CLUB_TO_TEAM;
    team.put::<i16>(club(SPONSOR_NUMBER), offer.number);
    team.put::<u8>(club(SPONSOR_YEARS), offer.years);
    for (k, v) in [offer.cut, offer.annoyance, offer.rounds, offer.talks].into_iter().enumerate() {
        team.put::<u8>(club(SPONSOR_YEARS + 1 + k), v);
    }
    for (k, &v) in offer.sums.iter().enumerate() {
        team.put::<i32>(club(SPONSOR_SUMS + 4 * k), v);
    }
    team.put::<i32>(club(SPONSOR_GATE), offer.gate);
    if amateurs {
        for k in [TITLE_SUM, EUROPEAN_PLACE_SUM] {
            team.put::<i32>(club(SPONSOR_SUMS + 4 * k), 0);
        }
    }
}

const SPONSOR_SUMS: usize = 0x510;
const SPONSOR_GATE: usize = 0x52c;
const ATTENDANCE_BONUS: usize = 0x528;
/// The sponsor every main sponsor leaving the talks leaves the club
/// with (`FUN_0071684e`), for a year.
const FALLBACK_SPONSOR: i16 = 500;
const FALLBACK_EXTRA: i32 = 10;
const THOUSAND: i32 = 1000;
/// The team's home games of the season and their gates (club +0xd24,
/// +0xd28), at most 23 kept.
const HOME_GAMES: usize = 0x260;
const HOME_GATES: usize = 0x264;
const GATES_KEPT: u8 = 23;
const FALLBACK_GATE_UP: i32 = 2000;
const FALLBACK_BELOW_CAPACITY: i32 = 500;

/// The sponsor a club falls back on when the last main sponsor left the
/// talks (`FUN_0071684e`): number 500 for a year, no cut, each sum a third
/// of the first offer's and ten, down to thousands; the gate the season's
/// home average (the league's figure without a home game) and two
/// thousand, down to thousands, within 500 below the stadium, down to
/// 500s, and with none the bonus nought. (A human club's
/// `FUN_00418035`, a standing's change, is not built.)
pub fn fall_back(records: &mut Records, i: usize) {
    let first = records.start_offers.sponsors.iter().find(|o| o.years != 0).map_or([0; 7], |o| o.sums);
    let capacity = crate::settlement::stadium_capacity(records, i);
    let Some(team) = records.teams.get_mut(i) else { return };
    let club = |o: usize| o + CLUB_TO_TEAM;
    team.put::<i16>(club(SPONSOR_NUMBER), FALLBACK_SPONSOR);
    team.put::<u8>(club(SPONSOR_YEARS), 1);
    team.put::<u8>(club(SPONSOR_YEARS + 1), 0);
    for (k, &v) in first.iter().enumerate() {
        team.put::<i32>(club(SPONSOR_SUMS + 4 * k), (v / 3 + FALLBACK_EXTRA) / THOUSAND * THOUSAND);
    }
    let games = team.get::<u8>(HOME_GAMES);
    let mut gate = if games == 0 {
        crate::settlement::FIRST_CROWDS[usize::from(team.level().min(2))]
    } else {
        let sum = (0..usize::from(games.min(GATES_KEPT))).fold(0i32, |s, k| s.wrapping_add(team.get::<i32>(HOME_GATES + 4 * k)));
        sum / i32::from(games)
    };
    gate = (gate + FALLBACK_GATE_UP) / THOUSAND * THOUSAND;
    if capacity - FALLBACK_BELOW_CAPACITY < gate {
        gate = (capacity - FALLBACK_BELOW_CAPACITY) / FALLBACK_BELOW_CAPACITY * FALLBACK_BELOW_CAPACITY;
    }
    if gate < 1 {
        team.put::<i32>(club(ATTENDANCE_BONUS), 0);
        gate = 0;
    }
    team.put::<i32>(club(SPONSOR_GATE), gate);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round of talks: asked for less the offer falls to the demand and
    /// the sponsor calms; asked for far more he rises and so does his
    /// annoyance, the offer never past the demand; the first round's
    /// demand counts as never raised while the dialog stays open, one
    /// opened again counts the demand raised since `DAT_01be0f78`.
    #[test]
    fn a_round_of_talks_with_a_main_sponsor() {
        let base = SponsorOffer {
            number: 41,
            years: 2,
            cut: 20,
            annoyance: 5,
            talks: SPONSOR_TALKS,
            sums: [1_000_000, 500_000, 400_000, 300_000, 50_000, 600_000, 100_000],
            gate: 20_000,
            demand_years: 2,
            demand_cut: 20,
            ..Default::default()
        };
        for seed in 1..30 {
            let mut lower = SponsorOffer { demand: base.sums.map(|v| v / 2), ..base };
            let mut aliased = false;
            talk(&mut lower, false, &mut aliased, 0, &mut Random::new(seed));
            assert!(aliased && lower.rounds == 1);
            assert_eq!(lower.sums, lower.demand);
            assert!(lower.annoyance <= 5, "{lower:?}");
            assert!(meets(&lower, false));
            let mut more = SponsorOffer { demand: base.sums.map(|v| v * 3), ..base };
            let mut aliased = false;
            talk(&mut more, false, &mut aliased, 0, &mut Random::new(seed));
            assert!(more.annoyance > 5, "{more:?}");
            assert!((0..7).all(|k| more.sums[k] > base.sums[k] && more.sums[k] <= more.demand[k]), "{more:?}");
            assert!(!meets(&more, false));
            // A dialog opened again: each raised demand annoys him once more.
            let resumed = SponsorOffer { rounds: 1, ..more };
            let (mut once, mut again) = (resumed, SponsorOffer { asked: resumed.demand, ..resumed });
            let (mut a, mut b) = (false, false);
            talk(&mut once, false, &mut a, 0, &mut Random::new(seed));
            talk(&mut again, false, &mut b, 0, &mut Random::new(seed));
            assert!(!a && once.asked == once.demand);
            assert_eq!(once.annoyance, again.annoyance.wrapping_add(7), "{once:?} {again:?}");
        }
        // The column's most: the larger of the title and a European place.
        assert_eq!(talks_most(&base.sums, false), 1_000_000 + 500_000 + 300_000 + 250_000 + 600_000 + 100_000);
        assert_eq!(talks_most(&base.sums, true), 1_000_000 + 300_000 + 250_000 + 600_000 + 100_000);
        assert_eq!(stepped(&[1_234_567, 0, 0, 0, 123_456, 0, 0])[..1], [1_200_000]);
    }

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
                assert_eq!((s.demand, s.demand_years), (s.sums.map(|v| v * 15 / 10), 3));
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
