//! The association's licence for the new season (FINANZUEBERSICHT.md §4.3
//! in the RE repo): how likely the club is to get it, the conditions the
//! association set it (club +0x101 and the amounts at +0x5d8 to +0x5dc),
//! and how far the club breaks them. Only German clubs are judged; the
//! others always get it.

use crate::finances::{self, CLUB_TO_TEAM};
use crate::random::Random;
use crate::records::{Records, Team};

/// The country whose clubs the association judges.
const GERMANY: u8 = 14;
/// Club +0x8b (team +0xa9): the human manager; the club's class +0x11e0
/// (a byte at team +0x875); the credit class +0xec (team +0x11c); the
/// conditions +0x101 (team +0x12b) and the refusal at +0x100 (team
/// +0x12a).
const MANAGER: usize = 0xa9;
const CLUB_CLASS: usize = 0x875;
const CREDIT_CLASS: usize = 0x11c;
const CONDITIONS: usize = 0x12b;
const VERDICT: usize = 0x12a;
/// The conditions' bits: no stadium building, no training camps, the
/// spectators to reckon with, the most debt next year, a transfer budget,
/// a transfer surplus, the most player salaries.
pub const NO_BUILDING: u8 = 1;
pub const NO_CAMPS: u8 = 2;
pub const SPECTATORS: u8 = 4;
pub const DEBT: u8 = 8;
pub const TRANSFER_BUDGET: u8 = 0x10;
pub const TRANSFER_SURPLUS: u8 = 0x20;
pub const SALARIES: u8 = 0x40;
/// The verdict's bit: the licence refused.
pub const REFUSED: u8 = 0x80;
/// The amounts, in the club object: the most debt in millions, the
/// spectators in thousands, the salaries and transfers in 100.000s.
const MOST_DEBT: usize = 0x5d8;
const MOST_SPECTATORS: usize = 0x5d9;
const MOST_SALARIES: usize = 0x5da;
const TRANSFER_SUM: usize = 0x5dc;
/// What the breach reckons with: the season's transfers net, the players'
/// salaries, the camps', the stadium's building costs.
const TRANSFERS: usize = 0x258;
const PLAYER_SALARIES: usize = 0x284;
const CAMP_COSTS: usize = 0x2a4;
const BUILDING_COSTS: usize = 0x2d8;
/// The money units (`DAT_00a3b330`, `DAT_00a3b37c`, `DAT_00a3b36c`,
/// `DAT_00a3b348`; peeked in a running original).
pub const MILLION: i64 = 1_000_000;
pub const HUNDRED_THOUSAND: i64 = 100_000;
const BUILDING_ALLOWANCE: i64 = 200_000;
const LARGE_BREACH: i64 = 500_000;
/// The chance's bounds by league: where it is certain and where it is
/// gone (`DAT_00a3b2cc`, `DAT_00a3b2bc`, `DAT_00a3b2e4`, `DAT_00a3b330`,
/// `DAT_00a3b2f4`); a first season's club in more debt than 10 Mio with
/// still less cash than its figure gets it (`DAT_00a3b2d0`).
const FIRST_SEASON_DEBT: i64 = 10_000_000;
/// Down to this the figure stands alone; below, it counts the transfers
/// agreed for the season's end (`FUN_006946ac`: `DAT_00a3b2cc`,
/// `DAT_00a3b2e4`, `DAT_00a3b308`).
const TRANSFERS_COUNTED: [i64; 3] = [12_000_000, 6_000_000, 3_000_000];

fn club<T: crate::records::Field>(team: &Team, at: usize) -> T {
    team.get(at + CLUB_TO_TEAM)
}

/// The conditions the association set, by their bits.
pub fn conditions(team: &Team) -> u8 {
    team.get(CONDITIONS)
}

/// Whether the licence was refused at the season's end.
pub fn refused(team: &Team) -> bool {
    team.get::<u8>(VERDICT) & REFUSED != 0
}

/// The most debt allowed next year; the spectators to reckon with at
/// most; the most player salaries; the transfer sum (budget or surplus).
pub fn most_debt(team: &Team) -> i64 {
    i64::from(club::<u8>(team, MOST_DEBT)) * MILLION
}

pub fn most_spectators(team: &Team) -> i32 {
    i32::from(club::<u8>(team, MOST_SPECTATORS)) * 1000
}

pub fn most_salaries(team: &Team) -> i64 {
    i64::from(club::<u16>(team, MOST_SALARIES)) * HUNDRED_THOUSAND
}

pub fn transfer_sum(team: &Team) -> i64 {
    i64::from(club::<i16>(team, TRANSFER_SUM)) * HUNDRED_THOUSAND
}

/// The club's figure for the licence (`FUN_00623024`): its finances
/// (`FUN_00621eac`), and — where they come to little — the fees of the
/// transfers agreed for the season's end, those it sells and those it buys
/// alike, added (`FUN_0070f041`'s two lists).
pub fn figure(records: &Records, team: &Team) -> i64 {
    let f = finances::figure(team, records.globals.fund_prices());
    if stands_alone(team, f) {
        return f;
    }
    let own = (team.country(), i16::from(team.number()));
    records.agreed().iter().fold(f, |sum, a| {
        let counted = a.seller == own || (a.buyer == own && !a.flagged);
        if counted { sum.wrapping_add(i64::from(a.fee)) } else { sum }
    })
}

/// Whether the figure stands on its own (`FUN_006946ac`): any club abroad,
/// a German one above minus 12 Mio in the first league, 6 Mio in the
/// second, 3 Mio below.
fn stands_alone(team: &Team, f: i64) -> bool {
    if team.country() != GERMANY {
        return true;
    }
    let level = usize::from(team.level()).min(2);
    f > -TRANSFERS_COUNTED[level]
}

/// The chance of the licence for the new season, in percent
/// (`FUN_006941c5`): 100 abroad and for a club without a human manager
/// whose class (+0x11e0) is past the fourth. Otherwise by the figure: in the
/// first league certain above minus 12 Mio, gone below minus 24 Mio, in
/// between 220 less a point a 100.000; in the second league certain above
/// minus 6 Mio, gone below minus 12 Mio, 160 less a point a 100.000;
/// further down certain from minus 1 Mio on, gone from minus 4 Mio, 125
/// less two and a half points a 100.000. The first two leagues give it
/// in the first season to a club over 10 Mio in debt with less cash than
/// its figure. Then the credit class and the club's class add 10 or 5
/// for 0 or 1, take 5 or 10 for 5 or 6. Not kept within 0..100.
pub fn chance(records: &Records, team: &Team) -> i32 {
    if team.country() != GERMANY {
        return 100;
    }
    let class = i16::from(team.get::<u8>(CLUB_CLASS));
    if team.get::<u8>(MANAGER) == 0 && class > 3 {
        return 100;
    }
    let f = figure(records, team);
    let cash = club::<i64>(team, 0x210);
    let first_season = records.globals.seasons() == 1;
    let rich_debtor = first_season && cash <= -FIRST_SEASON_DEBT && cash < f;
    let lacking = (-f) / HUNDRED_THOUSAND;
    let mut chance = match team.level() {
        0 => {
            if rich_debtor || f > -12_000_000 {
                return 100;
            }
            if f < -24_000_000 {
                return 0;
            }
            100 - (lacking - 120) as i32
        }
        1 => {
            if rich_debtor || f > -6_000_000 {
                return 100;
            }
            if f < -12_000_000 {
                return 0;
            }
            100 - (lacking - 60) as i32
        }
        _ => {
            if f >= -MILLION {
                return 100;
            }
            if f <= -4_000_000 {
                return 0;
            }
            100 - ((lacking - 10) * 25 / 10) as i32
        }
    };
    for kind in [i16::from(team.get::<u8>(CREDIT_CLASS)), class] {
        chance += match kind {
            0 => 10,
            1 => 5,
            5 => -5,
            6 => -10,
            _ => 0,
        };
    }
    chance
}

/// How far the club breaks its conditions (`FUN_00694e6f`), nought or
/// below: its debt over the limit, the transfers against their budget or
/// surplus, the salaries over their limit (wherever one is set), the camps'
/// costs where it may hold none, the building costs past 200.000 where it
/// may not build.
pub fn breach(records: &Records, team: &Team) -> i64 {
    let flags = conditions(team);
    if flags == 0 {
        return 0;
    }
    let mut room = 0i64;
    if flags & DEBT != 0 {
        room = most_debt(team).wrapping_sub(figure(records, team));
    }
    let transfers = i64::from(club::<i32>(team, TRANSFERS));
    if flags & TRANSFER_BUDGET != 0 {
        room += transfer_sum(team) + transfers;
    } else if flags & TRANSFER_SURPLUS != 0 {
        room += transfers - transfer_sum(team);
    }
    if club::<u16>(team, MOST_SALARIES) != 0 {
        room += most_salaries(team) - i64::from(club::<i32>(team, PLAYER_SALARIES));
    }
    if flags & NO_CAMPS != 0 {
        room -= i64::from(club::<u32>(team, CAMP_COSTS));
    }
    if flags & NO_BUILDING != 0 {
        let building = club::<i64>(team, BUILDING_COSTS);
        if building > BUILDING_ALLOWANCE {
            room -= building - BUILDING_ALLOWANCE;
        }
    }
    room.min(0)
}

/// How bad a breach is (`FUN_006951ae`): 0 within 200.000, 1 within
/// 500.000, 2 beyond.
pub fn breach_size(breach: i64) -> usize {
    if breach >= -BUILDING_ALLOWANCE {
        0
    } else if breach >= -LARGE_BREACH {
        1
    } else {
        2
    }
}

/// Whether the club's licence verdict falls in a German lower league,
/// which sends a refused club down to the amateurs (`FUN_00676d28`).
pub fn lower_league(team: &Team) -> bool {
    team.country() == GERMANY && (2..=5).contains(&team.level())
}

/// The half week the association judges the licences (`DAT_00b5cbd2 ==
/// 0x54`, day 294): `FUN_006da3a9` calls [`verdict`] (`FUN_00693c19`)
/// there behind the betting shop's redraw, then takes the season's
/// articles off the ranges ([`crate::merchandise::licence_day`]).
pub const VERDICT_HALF_WEEK: u16 = 0x54;
/// More refusals than this, and every club after gets its licence.
const REFUSALS_MOST: i16 = 3;
/// The verdict's further bits: a refused club above the German lower
/// leagues (0x90 with [`REFUSED`]), a club sent down by a breach (0xa0);
/// the next season's points taken, three a step (+0x100's bits 2 and 3,
/// which the new season shifts into this season's).
const REFUSED_ABOVE: u8 = 0x10;
const BREACH_DOWN: u8 = 0x20;
const NEXT_POINTS: u8 = 0xc;
const NEXT_POINT_STEP: u8 = 4;
const POINTS_A_STEP: i16 = 3;
/// The association's rating (club +0x102, team +0x12c): its low five
/// bits count the steps down, 0x20 and 0x40 pull it one further; a
/// large breach marks it (0x80), and any of the three top bits spares a
/// club from being sent down for one.
const ASSOCIATION: usize = 0x12c;
const STEPS: u8 = 0x1f;
const PULLED: u8 = 0x60;
const MARKS: u8 = 0xe0;
const LARGE_BREACH_MARK: u8 = 0x80;
/// The amount a breach costs, in 10.000s (club +0x5de), and the human
/// club's other costs it is booked with (club +0x2c0, `DAT_00a3b3bc`).
const PENALTY_AMOUNT: usize = 0x5de;
const OTHER_COSTS: usize = 0x2c0;
const FINE_UNIT: i32 = 10_000;
/// What a verdict against him costs a human with the board
/// (`FUN_00418065(0, 0, 0, -20)`).
const CONFIDENCE_LOST: i32 = -20;
/// How hard the association comes down, 0 to 2, by the credit class
/// (`0x8a4650`; the ninth word is the next datum's, read for class 8).
const SEVERITY_BY_CREDIT: [i16; 9] = [0, 0, 1, 1, 1, 2, 2, 0, 0x534d];
/// The breach's chances by severity, in percent (`0x8a45d8` on, three
/// words each): a small breach only warned (case 1) or warned with no
/// fine (2); a middle one fined outright (case 4); one fined after a
/// warning (7, else 8) with three points (`0x8a45f0`); a large one of a
/// marked club whose cases go easy (10) and the points they take, three
/// (`0x8a45fc`) or six (`0x8a4602`), else the hard case (11), its three
/// (`0x8a4608`) or nine (`0x8a460e`).
const WARNED: [i16; 3] = [100, 70, 0];
const WARNED_UNFINED: [i16; 3] = [80, 40, 0];
const FINED_OUTRIGHT: [i16; 3] = [0, 40, 80];
const WARNED_AGAIN: [i16; 3] = [70, 40, 0];
const MIDDLE_THREE: [i16; 3] = [0, 10, 30];
const EASY: [i16; 3] = [10, 30, 30];
const EASY_THREE: [i16; 3] = [5, 15, 40];
const EASY_SIX: [i16; 3] = [0, 0, 30];
const HARD_THREE: [i16; 3] = [0, 10, 30];
const HARD_NINE: [i16; 3] = [0, 0, 10];
/// The amounts by severity, a base and a range drawn above it
/// (`0x8a4614` on): the small breach's (case 3), the middle one's
/// outright (4), its marked club's (6) and its warned (8), the large
/// one's hard case (11).
const SMALL_FINE: [(i16, i16); 3] = [(10, 6), (15, 6), (20, 6)];
const MIDDLE_FINE: [(i16, i16); 3] = [(0, 1), (40, 21), (60, 21)];
const MARKED_FINE: [(i16, i16); 3] = [(25, 26), (50, 31), (0, 1)];
const WARNED_FINE: [(i16, i16); 3] = [(20, 11), (30, 21), (50, 31)];
const HARD_FINE: [(i16, i16); 3] = [(40, 61), (80, 61), (120, 81)];
/// A small breach of a marked club at the hardest severity: one in five
/// times 40 and up to 60 more (case 0).
const SPARED_ONE_IN: u32 = 5;
const SPARED_FINE: (i16, u32) = (40, 0x3d);
/// The middle breach of a marked club at the hardest severity (case 5).
const MARKED_HARD_FINE: i16 = 100;

/// The association's rating from its byte (`FUN_00695073`): 5 for up to
/// one step down, 4 to four, 3 to eight, 2 to 22, 1 beyond; a pull takes
/// one more down to 1.
fn rating(association: u8) -> i16 {
    let rating = match association & STEPS {
        0..=1 => 5,
        2..=4 => 4,
        5..=8 => 3,
        9..=22 => 2,
        _ => 1,
    };
    if association & PULLED != 0 && rating > 1 { rating - 1 } else { rating }
}

/// How hard the association comes down on the club, 0 to 2
/// (`FUN_0069510c`): by its credit class, one less for the lowest
/// rating, one more for the third; the two best ratings 2 outright.
fn severity(team: &Team) -> usize {
    let mut severity = SEVERITY_BY_CREDIT.get(usize::from(team.get::<u8>(CREDIT_CLASS))).copied().unwrap_or(0);
    match rating(team.get::<u8>(ASSOCIATION)) {
        1 => severity -= 1,
        2 => {}
        3 => severity += 1,
        _ => return 2,
    }
    severity.clamp(0, 2) as usize
}

/// What a breach cost the club (`FUN_006951dc`'s fourth argument): its
/// amount in 10.000s, the points taken next season, whether it is sent
/// down, and the case (0 to 11) whose text tells it (`DAT_008a4594`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Penalty {
    pub amount: i32,
    pub points: i16,
    pub down: bool,
    pub case: i16,
}

/// The amount a breach costs, a base and a draw above it, into the club's
/// +0x5de.
fn fine(team: &mut Team, (base, range): (i16, i16), random: &mut Random) -> i32 {
    let amount = base.wrapping_add(random.below(range as u32) as i16);
    team.put::<i16>(PENALTY_AMOUNT + CLUB_TO_TEAM, amount);
    i32::from(amount)
}

/// The next season's points taken, by their steps; the points as the
/// penalty tells them.
fn take_points(team: &mut Team, steps: u8) -> i16 {
    team.put::<u8>(VERDICT, team.get::<u8>(VERDICT) | steps * NEXT_POINT_STEP);
    i16::from(steps) * POINTS_A_STEP
}

/// What the association makes of a licensed club's breach of its
/// conditions (`FUN_006951dc`), by its size: within 200.000 a warning or
/// a small fine, within 500.000 a fine and perhaps points, beyond a fine
/// with points — or, for a club whose rating is marked while fewer than
/// four were refused, the drop to the bottom (0xa0) — and the rating
/// marked. Whether a club has a step down at all, and how hard the
/// association comes down ([`severity`]), choose the chances.
fn penalise(team: &mut Team, breach: i64, refusals: i16, random: &mut Random) -> Penalty {
    team.put::<i16>(PENALTY_AMOUNT + CLUB_TO_TEAM, 0);
    let mut p = Penalty::default();
    let association = team.get::<u8>(ASSOCIATION);
    let stepped = association & STEPS != 0;
    let rating = rating(association);
    let s = severity(team);
    let hit = |random: &mut Random, table: [i16; 3]| (random.below(100) as i16) < table[s];
    if breach >= -BUILDING_ALLOWANCE {
        if !stepped || s != 2 || random.below(SPARED_ONE_IN) != 0 {
            if !stepped && hit(random, WARNED) {
                p.case = 1;
            } else if !stepped && hit(random, WARNED_UNFINED) {
                p.case = 2;
            } else {
                p.amount = fine(team, SMALL_FINE[s], random);
                p.case = 3;
            }
        } else {
            let amount = SPARED_FINE.0 + random.below(SPARED_FINE.1) as i16;
            team.put::<i16>(PENALTY_AMOUNT + CLUB_TO_TEAM, amount);
            p.amount = i32::from(amount);
            p.case = 0;
        }
    } else if breach >= -LARGE_BREACH {
        if stepped && hit(random, FINED_OUTRIGHT) {
            p.amount = fine(team, MIDDLE_FINE[s], random);
            p.case = 4;
        } else if !stepped {
            if hit(random, WARNED_AGAIN) {
                p.case = 7;
            } else {
                if hit(random, MIDDLE_THREE) {
                    p.points = take_points(team, 1);
                }
                p.amount = fine(team, WARNED_FINE[s], random);
                p.case = 8;
            }
        } else if s != 2 {
            p.amount = fine(team, MARKED_FINE[s], random);
            p.case = 6;
        } else {
            team.put::<i16>(PENALTY_AMOUNT + CLUB_TO_TEAM, MARKED_HARD_FINE);
            take_points(team, if rating < 2 { 2 } else { 1 });
            p.amount = i32::from(MARKED_HARD_FINE);
            p.points = i16::from((team.get::<u8>(VERDICT) & NEXT_POINTS) >> 2) * POINTS_A_STEP;
            p.case = 5;
        }
    } else {
        if association & MARKS == 0 || refusals > REFUSALS_MOST {
            if !stepped || !hit(random, EASY) {
                p.amount = fine(team, HARD_FINE[s], random);
                p.case = 11;
                if hit(random, HARD_THREE) {
                    p.points = take_points(team, 1);
                } else if hit(random, HARD_NINE) {
                    p.points = take_points(team, 3);
                }
            } else {
                p.case = 10;
                if hit(random, EASY_THREE) {
                    p.points = take_points(team, 1);
                } else if hit(random, EASY_SIX) {
                    p.points = take_points(team, 2);
                }
            }
        } else {
            p.case = 9;
            p.down = true;
            team.put::<u8>(VERDICT, team.get::<u8>(VERDICT) | REFUSED | BREACH_DOWN);
        }
        team.put::<u8>(ASSOCIATION, team.get::<u8>(ASSOCIATION) | LARGE_BREACH_MARK);
    }
    p
}

/// The association's verdict on the licences for the new season
/// (`FUN_00693c19`): first the human clubs (`DAT_00b5cbe2`), then —
/// where Germany is played, the main country or one more
/// (`FUN_00693ced`) — every German club no human holds, by its number.
/// Each is judged in turn ([`judge`]), the refusals counted across them.
pub fn verdict(records: &mut Records, random: &mut Random) {
    let humans = crate::statistics::human_clubs(records);
    let mut refusals = 0;
    for &club in &humans {
        judge(records, club, &mut refusals, random);
    }
    if records.globals.played(i16::from(GERMANY)) {
        for number in 0..records.countries.team_count(usize::from(GERMANY)).max(0) {
            if !humans.contains(&(GERMANY, number)) {
                judge(records, (GERMANY, number), &mut refusals, random);
            }
        }
    }
}

/// One club's verdict (`FUN_00693d7b`): a draw below 100 under its
/// [`chance`] — or more than three refused before it — gives it the
/// licence (bit 0x80 cleared); then, but in the German lower leagues, a
/// [`breach`] of its conditions is penalised ([`penalise`]), a human
/// club booking the amount with its other costs and its manager losing
/// twenty with the board. Otherwise it is refused: sent to the bottom
/// (0x80, 0x90 above the lower leagues), its human losing the same, one
/// refusal more. The human's texts (0x37d, 0x37e, 0x380 and the
/// breach's, `FUN_005f1e86`, `FUN_005f1eaf` with event 0x57) are not
/// posted yet.
fn judge(records: &mut Records, club: (u8, i16), refusals: &mut i16, random: &mut Random) {
    let Ok(number) = u16::try_from(club.1) else { return };
    let Some(team) = records.team(u16::from(club.0), number) else { return };
    let chance = chance(records, team) as i16;
    let human = team.humans() != [0, 0];
    let lower = team.country() == GERMANY && team.level() > 1;
    if (random.below(100) as i16) < chance || *refusals > REFUSALS_MOST {
        let Some(team) = records.team_mut(u16::from(club.0), number) else { return };
        team.put::<u8>(VERDICT, team.get::<u8>(VERDICT) & !REFUSED);
        if lower {
            return;
        }
        let Some(team) = records.team(u16::from(club.0), number) else { return };
        let breach = breach(records, team);
        if breach >= 0 {
            return;
        }
        let Some(team) = records.team_mut(u16::from(club.0), number) else { return };
        let penalty = penalise(team, breach, *refusals, random);
        if human {
            let costs = self::club::<i32>(team, OTHER_COSTS).wrapping_add(penalty.amount.wrapping_mul(FINE_UNIT));
            team.put::<i32>(OTHER_COSTS + CLUB_TO_TEAM, costs);
            crate::exhibition::move_standing(records, club, [0; 3], CONFIDENCE_LOST);
        }
    } else {
        let Some(team) = records.team_mut(u16::from(club.0), number) else { return };
        let bits = if lower { REFUSED } else { REFUSED | REFUSED_ABOVE };
        team.put::<u8>(VERDICT, team.get::<u8>(VERDICT) | bits);
        if human {
            crate::exhibition::move_standing(records, club, [0; 3], CONFIDENCE_LOST);
        }
        *refusals += 1;
    }
}

#[cfg(test)]
mod saves {
    use super::*;

    /// Five German computer clubs of save A left no chance (no class past
    /// the fourth, 100 Mio in debt, the first season past): the verdict refuses the first four by
    /// their number — sent to the bottom, those above the lower leagues
    /// marked 0x10 too — and licenses the fifth, more than three refused
    /// before it; without a breach every German club, the human's among
    /// them, costs one draw below 100.
    #[test]
    #[ignore = "reads save A beside an installed game from $ANSTOSS3_DIR"]
    fn the_association_refuses_four_clubs_at_most() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR").map(std::path::PathBuf::from) else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let Ok(save) = a3_files::an3::Save::read(&dir.parent().unwrap().join("saves-kept").join("A.an3")) else {
            eprintln!("no save A among the saves");
            return;
        };
        let mut records = Records::from_save(save).unwrap();
        records.globals.set_seasons(2);
        let germans = records.countries.team_count(usize::from(GERMANY)) as u16;
        let hopeless: Vec<u16> =
            (0..germans).filter(|&n| records.team(14, n).is_some_and(|t| t.humans() == [0, 0])).take(5).collect();
        for &n in &hopeless {
            let team = records.team_mut(14, n).unwrap();
            team.put::<u8>(CLUB_CLASS, 0);
            team.put::<i64>(0x210 + CLUB_TO_TEAM, -100 * MILLION);
            team.put::<u8>(VERDICT, 0);
            assert!(chance(&records, records.team(14, n).unwrap()) <= 0);
        }
        assert!((0..germans).all(|n| records.team(14, n).is_none_or(|t| breach(&records, t) == 0)));
        let mut random = Random::new(3);
        verdict(&mut records, &mut random);
        let mut expected = Random::new(3);
        (0..germans).for_each(|_| _ = expected.below(100));
        assert_eq!(random, expected);
        let bits: Vec<u8> =
            hopeless.iter().map(|&n| records.team(14, n).unwrap().get::<u8>(VERDICT) & (REFUSED | REFUSED_ABOVE)).collect();
        let refused: Vec<u8> = hopeless
            .iter()
            .map(|&n| if records.team(14, n).unwrap().level() > 1 { REFUSED } else { REFUSED | REFUSED_ABOVE })
            .collect();
        assert_eq!(bits, [&refused[..4], &[0]].concat());
    }
}
