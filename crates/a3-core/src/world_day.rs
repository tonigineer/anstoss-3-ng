//! The world's day (`FUN_006504b6` running `FUN_007848fa` with the day
//! of the week): on the first weekday every club of the countries
//! played besides the main one lives its day, on the second the main
//! country's clubs do, on the third the clubs of the countries not
//! played rest ([`rest_of_world`]); the game day counter stands in
//! `DAT_00b5cbd4`, and the day's close steps it and the date
//! (`step_date`), which every reckoning of days out and the autosaves
//! go by; into a new month it runs the month's business ([`month`]).
//!
//! One club's day (`FUN_00784a6d`), a club's week, goes over every
//! player of its squad: a roll of a hundred for the player's mood
//! (`FUN_007849f3`, whose two weight tables only decide what follows the
//! roll), the week's form booked ([`book_form`]), a dose wearing off
//! ([`wear_off`], `FUN_006ff7ef`), the week's offences and earlier cases
//! aging, a long absence counted unvisited ([`unvisited`]), and, for the
//! computer clubs, the day off (`FUN_00786622`, [`day_off`]): three
//! points of condition go, five of freshness come, every part of his
//! contentment steps nearer a hundred, and a roll of ten thousand that
//! comes out 0 or 1 rolls a seven more. The squad's mean form goes into
//! a human club's form curve ([`form_curve`]), a human trainer answers
//! for his tired youngsters ([`tired_youth`]). A club with humans at its
//! record's +0xa8 — a trainer and a manager by number — instead rolls a
//! three after its squad, which out of 0 costs its public image a point,
//! and the roll of a hundred on its run-time word +0xa7 stands for every
//! club whose word is set. Its will to win steps nearer nought
//! (`FUN_0069f0b5`), its mood towards the middle ([`MOOD_STEPS`]).
//!
//! The driver then rounds the human clubs of the globals' list once a
//! day ([`luck_round_of_list`]): every squad player shifts his
//! freshness, loses fifty of his condition, and rolls seven of the
//! tens — a 0-roll nudges the contentment part it stands for a step
//! nearer a hundred ([`nudge`], [`crate::mood::change`]). Behind the
//! counter's
//! increment the day walks its schedule table once ([`schedule_walk`]):
//! a roll of a hundred steps the walk index and the index rolls over
//! the table's rows ([`schedule_day`]).
//!
//! Not ported yet, and drawing in the original when they run: that
//! hundred-roll on +0xa7, whose table no save hands the replica, and
//! what the rolls answer to — the moods, the play and the club's
//! standing; the weekly parts of
//! the other weekdays (`FUN_00648e0d` with hundreds on the fourth,
//! `FUN_00786080` on the sixth).

use crate::computer_training::{cond_percent, fresh_percent, train};
use crate::finances::CLUB_TO_TEAM;
use crate::mood::{self, MoodTables};
use crate::random::Random;
use crate::records::{Player, Records, Team};

/// The day of the world: `weekday` 0 sends the clubs of the more
/// countries through [`club`], 1 runs the week's marks of the human
/// managers ([`crate::manager_marks::week`]) and then those of the main
/// country and counts the season's week, 2 the rest of
/// the world, 4 moves the funds' prices ([`fund_week`]) and then runs the
/// bank's week of the clubs ([`crate::bank_week::week`]); the other
/// weekdays' steps are not here. The mood's
/// tables give a man the reasons a club's week finds him
/// ([`unvisited`]).
pub fn day(
    records: &mut Records,
    weekday: i32,
    mood: &MoodTables,
    league: &crate::league::LeagueTables,
    random: &mut Random,
) {
    match weekday {
        0 => {
            let countries = records.globals.more_countries();
            let more = records.globals.more_count().max(0) as usize;
            for k in 0..more.min(countries.len()) {
                clubs_of(records, countries[k], mood, random);
            }
        }
        1 => {
            // The marks fall before the country's clubs, as the original's
            // driver runs them, so their two-rolls keep the day's order.
            crate::manager_marks::week(records, league, random);
            clubs_of(records, records.globals.main_country(), mood, random);
            let weeks = records.globals.season_weeks();
            records.globals.set_season_weeks(weeks.wrapping_add(1));
        }
        2 => rest_of_world(records, random),
        4 => {
            fund_week(&mut records.globals, random);
            crate::bank_week::week(records);
        }
        _ => {}
    }
    luck_round_of_list(records, random);
    // The game's day counter steps on (`DAT_00b5cbd4`), then the day's
    // step (`FUN_00675a73(1)`): the schedule walk, the date after it.
    records.globals.set_day(records.globals.day().wrapping_add(1));
    schedule_walk(records, random);
    if let Some(year) = step_date(&mut records.globals) {
        if year {
            fill_day_table(records);
        }
        month(records, random);
    }
}

/// A new month's business (`FUN_007853a7`, which the date's step calls
/// once it stands in the new month, behind the year's table): every club
/// of the main country by its number, then the first league's of each
/// further country played in its listing's order (`FUN_00692045` with
/// level 0), lives its month (`FUN_00784f66`, [`club_month`]); in the
/// first month of a quarter (the month's number by three leaving one)
/// the bank's rates move ([`quarter_rates`], `FUN_006489c8`). Then the
/// human managers live their month ([`managers_month`]) and every
/// referee's +8 halves ([`referees_month`]). A quarter's month books each
/// club's loans and bank interest ([`crate::finances::quarter_books`])
/// and turns its men ([`quarter_men`]); not here yet: the rest of
/// `FUN_00784f66`, the halvings. Behind the bank's rates the quarter's
/// call money earns ([`quarter_interest`]).
pub(crate) fn month(records: &mut Records, random: &mut Random) {
    let month = records.globals.date()[1];
    let mut walk = Vec::new();
    if let Ok(main) = u16::try_from(records.globals.main_country()) {
        for number in 0..records.countries.team_count(usize::from(main)).max(0) {
            walk.push((main, number as u16));
        }
    }
    let countries = records.globals.more_countries();
    let more = (records.globals.more_count().max(0) as usize).min(countries.len());
    for &country in &countries[..more] {
        let Ok(country) = u16::try_from(country) else { continue };
        let Some(league) = crate::opponent::League::of(records, country, 0) else { continue };
        walk.extend((0..league.teams()).map(|place| (country, league.team(place) as u16)));
    }
    for club in walk {
        club_month(records, club, month, random);
    }
    managers_month(records);
    if month % 3 == 1 {
        quarter_rates(&mut records.globals, random);
        quarter_interest(&mut records.globals);
    }
    referees_month(records);
}

/// The human manager record's contract club (the object's +0x4a country
/// byte and +0x4c number, the record's +0x156 and +0x158) and its bits
/// (+0x4e, the record's +0x15a: 2 books his pay as the manager's, else
/// as the trainer's); the national contract's salary a year (+0x1f7c);
/// his private block (+0x1c4, `FUN_006a5d6e`) with the wife at his side
/// at +2 (`FUN_00532570`); the state bits (the object's +0x17dc).
const CONTRACT_COUNTRY: usize = 0x156;
const CONTRACT_NUMBER: usize = 0x158;
const CONTRACT_BITS: usize = 0x15a;
const AS_MANAGER: u16 = 2;
const NATIONAL_SALARY: usize = 0x1f7c;
const WIFE_AT_SIDE: usize = 0x1c4 + 2;
const MANAGER_STATE: usize = 0x1f1c;
const STATE_CLEARED: u32 = 8;
/// What a month of living costs a human (`DAT_00a3b3d0`), from the
/// standing of ten on (`DAT_00a3b3c4`), half again with his wife.
const LIVING: i32 = 4000;
const LIVING_HIGH: i32 = 7500;
const LIVING_HIGH_FROM: i32 = 10;

/// The human managers' month (`FUN_007853a7` after the clubs, walking
/// them in their order, `FUN_006a421a` up to `DAT_00b5cbce`): one under
/// a contract with a club (+0x4a) books a twelfth of its pay (+0x50) on
/// that club's staff sum (+0x280) and on its manager's (+0x25c) or
/// trainer's (+0x260) wages; one coaching a nation (+0x17e6) earns a
/// twelfth of that salary into his money (+0x98) and his season's pay
/// slot (`FUN_006a57b6`); every one pays his living off his money; bit 8
/// of his state clears. No draws, no January remainder.
fn managers_month(records: &mut Records) {
    let order = records.globals.order();
    let humans = usize::from(records.globals.humans()).min(order.len());
    for &human in &order[..humans] {
        let Some(m) = usize::try_from(human - 1).ok().and_then(|i| records.managers.get(i)) else { continue };
        let country = m.get::<u8>(CONTRACT_COUNTRY);
        let (number, as_manager, pay) = (m.get::<i16>(CONTRACT_NUMBER), m.get::<u16>(CONTRACT_BITS) & AS_MANAGER != 0, m.pay_fixed() / 12);
        if country != 0 {
            if let Some(team) = u16::try_from(number).ok().and_then(|n| records.team_mut(u16::from(country), n)) {
                add_club(team, STAFF_WAGES, pay);
                add_club(team, if as_manager { MANAGER_WAGES } else { TRAINER_WAGES }, pay);
            }
        }
        let m = &mut records.managers[(human - 1) as usize];
        if m.national_team() != 0 {
            let pay = m.get::<i32>(NATIONAL_SALARY) / 12;
            m.set_cash(m.cash().wrapping_add(pay));
            if let Ok(season) = usize::try_from(m.get::<i16>(PAY_SEASONS)) {
                let slot = PAY_SLOTS + 4 * season;
                m.put::<i32>(slot, m.get::<i32>(slot).wrapping_add(pay));
            }
        }
        let mut living = if m.standing() >= LIVING_HIGH_FROM { LIVING_HIGH } else { LIVING };
        if m.get::<u8>(WIFE_AT_SIDE) != 0 {
            living += living / 2;
        }
        m.set_cash(m.cash().wrapping_sub(living));
        m.put::<u32>(MANAGER_STATE, m.get::<u32>(MANAGER_STATE) & !STATE_CLEARED);
    }
}

/// The month's end of the referees' +8 (`FUN_007853a7`'s last loop over
/// ids 1 to 240, `FUN_0063161e` and `FUN_006316f7`): it halves.
fn referees_month(records: &mut Records) {
    for id in 1..=240 {
        if let Some(record) = records.referee_record_mut(id) {
            if let Some(b) = record.get_mut(8) {
                *b >>= 1;
            }
        }
    }
}

/// What a club's month draws (`FUN_007856fb`, 0x785bae): outside July the
/// sum at +0x2b8 grows by a twentieth of the stadium's +0x1b0 and a roll
/// of four twentieths more, the product divided unsigned; July's opening
/// draws nothing and raises it to +0x1b0 at least (the run-time club's
/// offsets, the team record's [`CLUB_TO_TEAM`] further on).
/// Its end releases the club with every part (`FUN_0063df96`), which
/// stores each man back ([`crate::training_day::store_back`]).
fn club_month(records: &mut Records, (country, number): (u16, u16), month: u16, random: &mut Random) {
    book_month(records, (country, number), month);
    let roll = (month != 7).then(|| random.below(4) as i32);
    let Some(team) = records.team_mut(country, number) else { return };
    let (stadium, sum) = (team.get::<i32>(0x1b0 + CLUB_TO_TEAM), team.get::<i32>(0x2b8 + CLUB_TO_TEAM));
    let sum = match roll {
        None => sum.max(stadium),
        Some(roll) => sum.wrapping_add(stadium / 20).wrapping_add((roll.wrapping_mul(stadium) as u32 / 20) as i32),
    };
    team.put::<i32>(0x2b8 + CLUB_TO_TEAM, sum);
    if let Some(index) = records.team_index(country, number) {
        fans_month(records, index);
    }
    if month % 3 == 1 {
        if let Some(team) = records.team_mut(country, number) {
            crate::finances::quarter_books(team);
        }
        quarter_men(records, (country, number));
    }
    // The club's release with every part (`FUN_0063df96`, 0x785399)
    // stores each man back: an injury run out by the new month's day heals.
    crate::training_day::store_squad(records, (country, number));
}

/// The word of marks on a man (R+0x1e2, the handle's +0xba) whose two
/// bits 0x300 count down by the quarter, and the reason their running
/// out takes from him.
const MARKS: usize = 0x1e2;
const QUARTER_COUNT: u16 = 0x300;
const QUARTER_REASON: u32 = 0x2000;

/// The quarter's turn on a club's men (`FUN_00784f66` with its third
/// argument set, the month's number by three leaving one, 0x7850c8): each
/// man's count at 0x300 of his marks halves, the word's other bits kept,
/// and a count that stands at nought takes the reason 0x2000 from him and
/// reckons his morale anew from his contentment (`FUN_00770942`) — so
/// every man of a club the month walks has his morale caught up with what
/// the days before moved without it.
fn quarter_men(records: &mut Records, (country, number): (u16, u16)) {
    let Some(team) = records.team(country, number) else { return };
    for id in team.players() {
        let Some(p) = records.player_mut(id) else { continue };
        let marks = p.get::<u16>(MARKS);
        let count = ((marks as i16 >> 1) as u16) & QUARTER_COUNT;
        if count == 0 {
            mood::clear_reasons(p, QUARTER_REASON);
        }
        p.put::<u16>(MARKS, (marks & !QUARTER_COUNT) | count);
    }
}

/// The salary's unit (`DAT_00a3b3e4`), the unit of the January remainder
/// a man's own account takes (`DAT_00a3b420`), and of the sum at +0x2c0
/// (`DAT_00a3b3bc`).
const THOUSAND: i32 = 1000;
const TEN: i32 = 10;
const RELEASE_UNIT: i32 = 50_000;
/// The days an injured man's salary passes over to the insurance.
const SICK_PAY_DAYS: i16 = 30;
/// The country whose clubs pay the compulsory insurance on the wages.
const COMPULSORY_COUNTRY: u8 = 0x0e;
/// The club object's wage fields (+0x260 the trainer's, +0x25c the
/// manager's, +0x264 the co-trainer's, +0x268 the second coach's, +0x280
/// the staff's sum, +0x284 the squad's, +0x29c the insurance, +0x298 the
/// sick pay the insurance takes over, +0x290 the youth's) and +0x1ec,
/// the sponsors' money.
const TRAINER_WAGES: usize = 0x260;
const MANAGER_WAGES: usize = 0x25c;
const CO_TRAINER_WAGES: usize = 0x264;
const COACH_WAGES: usize = 0x268;
const STAFF_WAGES: usize = 0x280;
const SQUAD_WAGES: usize = 0x284;
const INSURANCE: usize = 0x29c;
const SICK_PAY: usize = 0x298;
const YOUTH_WAGES: usize = 0x290;
const SPONSORS: usize = 0x1ec;
/// The club object's +0x303: set, its men's own insurance stays unpaid.
const NO_OWN_INSURANCE: usize = 0x303;
/// The players' own extra insurance a year, in thousands (player +0x1f4,
/// the object's +0xbc).
const OWN_INSURANCE: usize = 0x1f4;
/// A person's pay a year (+0x30 of `0xbe3920`'s and `0xbe17f8`'s
/// records, the copy's +0x10), and the ids a person may have.
const PERSON_PAY: usize = 0x30;
const PERSONS_MOST: i16 = 0x5db;
const KEEPER_POOL: &str = "0xbe17f8";
/// A human manager's pay a year, the years his contract runs, his own
/// money, his status (3: the board's man, unpaid as manager) and the
/// seasons' pay with its slots (the record's +0x15c, +0x172, +0x118,
/// +0x22, +0x18a8 and +0x18ac; the object's +0x50, +0x66, +0x98, +0x22,
/// +0x1758, +0x175c).
const PAY_SEASONS: usize = 0x18a8;
const PAY_SLOTS: usize = 0x18ac;
const UNPAID_STATUS: u8 = 3;

/// Adds to a club object's field, as the team record holds it.
fn add_club(team: &mut Team, at: usize, v: i32) {
    let at = at + CLUB_TO_TEAM;
    team.put::<i32>(at, team.get::<i32>(at).wrapping_add(v));
}

/// A twelfth of a year's sum, and in January (`DAT_00b5cbdc` 1) the
/// remainder the twelve months leave besides.
fn twelfth(sum: i32, month: u16) -> i32 {
    let rest = if month == 1 { sum % 12 } else { 0 };
    (sum / 12).wrapping_add(rest)
}

/// The month's bookings of a club (`FUN_007856fb` before its draw): the
/// staff's wages a twelfth into their fields and the staff's sum — the
/// trainer (+0x80) or the human trainer (+0x8a, `FUN_00785d6e`), the
/// manager who is also trainer (+0x7e), else the manager (+0x82), or the
/// human manager (+0x8b, `FUN_00785edd`), the co-trainer (+0x84) and the
/// second coach (+0x86, `FUN_00785c58`); a human's twelfth goes to his
/// own money and his season's pay as well, none while his contract has
/// no year left. Each man of the squad under contract books his salary
/// a twelfth on his account, in thousands (`FUN_007062ad`; in January the
/// remainder of ten times it); an injured one's thirty days on from the
/// injury pass to the insurance (+0x298) by thirtieths. The squad's
/// twelfth at +0x284, a hundredth of it in the compulsory country at
/// +0x29c with the twelfth of the men's own insurance; the youth's
/// wages (`FUN_00623118`) at +0x290; a month of perimeter advertising
/// at +0x1ec (`FUN_0061ffe4`).
fn book_month(records: &mut Records, (country, number): (u16, u16), month: u16) {
    let Some(team) = records.team(country, number) else { return };
    let [staff, trainer, manager] = team.staff().map(|id| id as i16);
    let (co_trainer, coach) = (team.co_trainer(), team.second_coach());
    let [human_trainer, human_manager] = team.humans();
    let (club_country, club_number) = (team.country(), team.number());
    let own_insurance = team.get::<u8>(NO_OWN_INSURANCE + CLUB_TO_TEAM) == 0;
    let players = team.players();
    let person = |records: &Records, id: i16| {
        if (1..=PERSONS_MOST).contains(&id) {
            records.persons.get(id as usize).map_or(0, |p| p.get::<i32>(PERSON_PAY))
        } else {
            0
        }
    };
    let keeper = |records: &Records, id: i16| {
        records
            .block(&format!("{KEEPER_POOL}[{id}]"))
            .and_then(|b| b.get(PERSON_PAY - 0x20..PERSON_PAY - 0x1c))
            .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let mut wages: Vec<(usize, i32)> = Vec::new();
    // The humans' pay, booked on them as on the club.
    let human = |records: &mut Records, n: u8, manager: bool| -> Option<i32> {
        let m = records.managers.get_mut(usize::from(n).checked_sub(1)?)?;
        if m.contract_years() < 1 || (manager && m.status() == UNPAID_STATUS) {
            return None;
        }
        let pay = twelfth(m.pay_fixed(), month);
        m.set_cash(m.cash().wrapping_add(pay));
        let slot = PAY_SLOTS + 4 * usize::try_from(m.get::<i16>(PAY_SEASONS)).ok()?;
        m.put::<i32>(slot, m.get::<i32>(slot).wrapping_add(pay));
        Some(pay)
    };
    if human_trainer == 0 {
        if trainer > 0 {
            wages.push((TRAINER_WAGES, twelfth(person(records, trainer), month)));
        }
    } else if let Some(pay) = human(records, human_trainer, false) {
        wages.push((TRAINER_WAGES, pay));
    }
    if human_manager == 0 {
        if staff != 0 {
            wages.push((MANAGER_WAGES, twelfth(person(records, staff), month)));
        } else if manager > 0 {
            wages.push((MANAGER_WAGES, twelfth(person(records, manager), month)));
        }
    } else if let Some(pay) = human(records, human_manager, true) {
        wages.push((MANAGER_WAGES, pay));
    }
    if co_trainer > 0 {
        wages.push((CO_TRAINER_WAGES, twelfth(person(records, co_trainer), month)));
    }
    if coach > 0 {
        wages.push((COACH_WAGES, twelfth(keeper(records, coach), month)));
    }
    let today = records.globals.day() as i16;
    let (mut squad, mut sick, mut cover) = (0i32, 0i32, 0i32);
    for id in players {
        let days_out = records.player(id).map_or(0, |p| crate::load::days_to(&records.globals, p.injured_to()));
        let start = i32::from(records.globals.start_year());
        let Some(p) = records.player_mut(id) else { continue };
        let left = i32::from(p.contract() & 0xfff) - start;
        if 0 < left {
            let salary = i32::from(p.salary());
            if days_out < 1 {
                squad = squad.wrapping_add(salary);
            } else {
                let mut since = today.wrapping_sub(p.injured_on() as i16);
                if !(0..=SICK_PAY_DAYS).contains(&since) {
                    since = SICK_PAY_DAYS;
                }
                let since = i32::from(since);
                squad = squad.wrapping_add(salary * (i32::from(SICK_PAY_DAYS) - since) / i32::from(SICK_PAY_DAYS));
                sick = sick.wrapping_add(salary * since / i32::from(SICK_PAY_DAYS));
            }
            let mut earned = p.earned().wrapping_add((salary / 12).wrapping_mul(THOUSAND));
            if month == 1 {
                earned = earned.wrapping_add(salary.wrapping_mul(TEN) % 12);
            }
            p.set_earned(earned);
        }
        if own_insurance {
            cover = cover.wrapping_add(i32::from(p.get::<i16>(OWN_INSURANCE)));
        }
    }
    let (squad, cover, sick) = (squad.wrapping_mul(THOUSAND), cover.wrapping_mul(THOUSAND), sick.wrapping_mul(THOUSAND));
    let youth = crate::youth::youths(records, club_country, u16::from(club_number))
        .0
        .iter()
        .filter_map(|&id| records.player(id))
        .filter(|p| i32::from(records.globals.start_year()) < i32::from(p.contract() & 0xfff))
        .fold(0i32, |sum, p| sum.wrapping_add(i32::from(p.salary())))
        .wrapping_mul(THOUSAND);
    let perimeter = records
        .team_index(country, number)
        .map_or(0, |i| crate::forecast::perimeter_by(records, i, &crate::settlement::PERIMETER_PER_LEVEL));
    let Some(team) = records.team_mut(country, number) else { return };
    for (at, v) in wages {
        add_club(team, STAFF_WAGES, v);
        add_club(team, at, v);
    }
    add_club(team, SQUAD_WAGES, squad / 12);
    if club_country == COMPULSORY_COUNTRY {
        add_club(team, INSURANCE, squad / 100);
    }
    add_club(team, INSURANCE, cover / 12);
    add_club(team, SICK_PAY, sick / 12);
    add_club(team, YOUTH_WAGES, youth / 12);
    if month == 1 {
        add_club(team, SQUAD_WAGES, squad % 12);
        add_club(team, INSURANCE, cover % 12);
        add_club(team, YOUTH_WAGES, youth % 12);
    }
    add_club(team, SPONSORS, perimeter);
}

/// The club object's +0xf9 (the record's +0x127) and +0xfa (+0x128).
const FAN_BITS: usize = 0x127;
const FAN_MONTHS: usize = 0x128;
/// A person's popularity with the public, the fans and the media (+0x4a
/// of `0xbe3920`'s record), and a human's (+0x126).
const PERSON_POPULARITY: usize = 0x4a;

/// The end of `FUN_007856fb`: with bit 0 of the club's +0xf9, bit 2 set
/// books a sum at +0x2c0 and counts a month at +0xfa, and the man who
/// runs the club wins a point with the fans (`FUN_00418394(0, 1, 0)`,
/// each of the three kept to 0..100, `FUN_004184d4`); without bit 2,
/// bits 0 and 2 go.
fn fans_month(records: &mut Records, index: usize) {
    let Some(team) = records.teams.get_mut(index) else { return };
    let bits = team.get::<u8>(FAN_BITS);
    if bits & 1 == 0 {
        return;
    }
    if bits & 2 == 0 {
        team.put::<u8>(FAN_BITS, bits & 0xfa);
        return;
    }
    add_club(team, 0x2c0, RELEASE_UNIT);
    team.put::<u8>(FAN_MONTHS, team.get::<u8>(FAN_MONTHS).wrapping_add(1));
    let cheer = |p: [u8; 3]| p.map(|v| v as i8).map(|v| v.max(0).min(100) as u8);
    let human_manager = team.humans()[1];
    let [staff, _, manager] = team.staff().map(|id| id as i16);
    if human_manager != 0 {
        let Some(m) = records.managers.get_mut(usize::from(human_manager) - 1) else { return };
        let [public, fans, media] = m.popularity();
        m.set_popularity(cheer([public, (fans as i8).wrapping_add(1) as u8, media]));
    } else {
        let id = if staff != 0 { staff } else { manager };
        if id == 0 || !(1..=PERSONS_MOST).contains(&id) {
            return;
        }
        let Some(p) = records.persons.get_mut(id as usize) else { return };
        let [public, fans, media] = [0, 1, 2].map(|k| p.get::<u8>(PERSON_POPULARITY + k));
        let now = cheer([public, (fans as i8).wrapping_add(1) as u8, media]);
        for (k, v) in now.into_iter().enumerate() {
            p.put::<u8>(PERSON_POPULARITY + k, v);
        }
    }
}

/// The bank's quarter (`FUN_006489c8`): a roll of three raises its rates
/// for loans, the overdraft, a year's credit, the credit less the band's
/// cut and call money by a quarter of a percent on 0, lowers them on 1,
/// and leaves them on 2; what the account earns stays.
fn quarter_rates(globals: &mut crate::records::Globals, random: &mut Random) {
    let step: i16 = match random.below(3) {
        0 => 25,
        1 => -25,
        _ => return,
    };
    globals.set_loan_rate(globals.loan_rate().wrapping_add(step));
    globals.set_overdraft_rate(globals.overdraft_rate().wrapping_add(step));
    globals.set_credit_rate(globals.credit_rate().wrapping_add(step));
    globals.set_rate_below_credit(globals.rate_below_credit().wrapping_add(step));
    globals.set_deposit_rate(globals.deposit_rate().wrapping_add(step));
}

/// The funds' week (`FUN_00648e0d`, the world's fourth weekday): the
/// fourth fund's price first, then the third, the second and the first
/// (`DAT_00b5cc9c`, `cc98`, `cc94`, `cc90`; call money, the nought one,
/// grows by the quarter's interest instead) each by a roll of a hundred:
/// under each bound of its row its factor in a hundred, the last factor
/// past all of them; times the price in the original's 32 bits, over a
/// hundred.
const FUND_WEEK: [(usize, &[(i32, i32)]); 4] = [
    (4, &[(4, 125), (10, 115), (20, 107), (50, 102), (80, 98), (90, 92), (96, 84), (100, 74)]),
    (3, &[(3, 115), (10, 108), (20, 104), (50, 101), (80, 99), (90, 96), (97, 92), (100, 85)]),
    (2, &[(1, 112), (7, 105), (13, 102), (50, 101), (87, 99), (93, 98), (99, 95), (100, 88)]),
    (1, &[(1, 112), (5, 105), (9, 103), (15, 102), (63, 101), (89, 99), (94, 98), (99, 94), (100, 88)]),
];

fn fund_week(globals: &mut crate::records::Globals, random: &mut Random) {
    let mut prices = globals.fund_prices();
    for (fund, row) in FUND_WEEK {
        let roll = random.below(100) as i32;
        let factor = row.iter().find(|&&(bound, _)| roll < bound).map_or(100, |&(_, factor)| factor);
        prices[fund] = prices[fund].wrapping_mul(factor) / 100;
    }
    globals.set_fund_prices(prices);
}

/// The quarter's interest on call money (`FUN_006491c4`): the first
/// fund's price (`DAT_00b5cc8c`) grows by a quarter of what call money
/// pays (`DAT_00b5cc8a`, in 1/100 %, the quarter cut toward nought),
/// times 10000 plus that over 10000, in the original's 32 bits.
fn quarter_interest(globals: &mut crate::records::Globals) {
    let mut prices = globals.fund_prices();
    let quarter = i32::from(globals.deposit_rate()) / 4;
    prices[0] = prices[0].wrapping_mul(quarter + 10000) / 10000;
    globals.set_fund_prices(prices);
}

/// The days of the months (`DAT_008a3088`, by the month; February's
/// stand apart, by the leap rule).
const MONTH_DAYS: [u16; 13] = [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Whether a year has 366 days (`FUN_00675e65`).
fn leap(year: u16) -> bool {
    year.is_multiple_of(400) || (!year.is_multiple_of(100) && year.is_multiple_of(4))
}

/// The date one day on (`FUN_00675a73(1)` behind its schedule walk): the
/// day of the month and the day of the year count up; past the month's
/// last day — February's 28th, or its 29th in a leap year — the month
/// steps, and past December the year: January then, its day of the year
/// counted from nought and the year's length set anew. Returns, once the
/// month stepped, whether the year rolled — [`day`] then lays the day
/// table down anew ([`fill_day_table`]) and runs the new month's
/// business ([`month`], `FUN_007853a7`).
fn step_date(globals: &mut crate::records::Globals) -> Option<bool> {
    let [mut day, mut month, mut year] = globals.date();
    let mut of_year = globals.day_of_year().wrapping_add(1);
    day = day.wrapping_add(1);
    let mut rolled = None;
    if month == 2 {
        let last = if leap(year) { 29 } else { 28 };
        if last < day {
            day -= last;
            month = 3;
            rolled = Some(false);
        }
    } else if let Some(&last) = MONTH_DAYS.get(usize::from(month))
        && last < day
    {
        day -= last;
        month += 1;
        rolled = Some(false);
        if 12 < month {
            of_year = day.wrapping_sub(1);
            month = 1;
            year = year.wrapping_add(1);
            globals.set_year_days(if leap(year) { 366 } else { 365 });
            rolled = Some(true);
        }
    }
    globals.set_date([day, month, year]);
    globals.set_day_of_year(of_year);
    rolled
}

/// The block the day table lives in (`DAT_00b1f860`, shared with the
/// archive and the betting lists).
pub(crate) const DAY_TABLE: &str = "0xb1f860";
/// Where the table's pairs of days begin in the block (`DAT_00b1f874`).
const DAY_PAIRS: usize = 0x14;

/// The table of the coming days (`FUN_00675eb3`), laid down when the
/// calendar rolls: at a year's end within [`day`] and at the season's
/// opening ([`crate::settlement`]). A booking `k` days out takes its date
/// from entry `day_of_year + k` there (`FUN_00637177`).
pub(crate) fn fill_day_table(records: &mut Records) {
    let (year, of_year) = (records.globals.date()[2], records.globals.day_of_year());
    let block = records
        .block_mut(DAY_TABLE)
        .expect("the block the day table lives in");
    fill_day_pairs(block, year, of_year);
}

/// Both fills of the table: from the day of the year on, every of the
/// 2000 entries names its year and its day within that year, the entries
/// before the starting day left as they stand; the ten u16s at the head
/// count up the days of the ten years after the date's year.
fn fill_day_pairs(block: &mut [u8], base: u16, of_year: u16) {
    let (mut year, mut of_year, mut len) =
        (base, u32::from(of_year), if leap(base) { 366 } else { 365 });
    for k in of_year..2000 {
        let at = DAY_PAIRS + k as usize * 4;
        block[at..at + 2].copy_from_slice(&year.to_le_bytes());
        block[at + 2..at + 4].copy_from_slice(&(of_year as u16).to_le_bytes());
        of_year += 1;
        if len <= of_year {
            of_year = 0;
            year += 1;
            len = if leap(year) { 366 } else { 365 };
        }
    }
    let mut acc: u16 = 0;
    for j in 0..10 {
        block[j * 2..j * 2 + 2].copy_from_slice(&acc.to_le_bytes());
        acc += if leap(base.wrapping_add(j as u16 + 1)) { 366 } else { 365 };
    }
}

/// The day's step behind the counter's increment (`FUN_00675a73(1)`):
/// one roll of a hundred nudges the walk index at +0xb5df6a one step
/// towards its phase's target ([`walk_next`], `FUN_00783dc3`), and the
/// index then picks the day's rolls over the schedule table
/// ([`schedule_day`], `FUN_00783ea3`), which [`rotate`] has just
/// shifted by the walk's pair (the rotation `FUN_007842a1` draws
/// nothing); the day then re-rolls the table's fives ([`reroll_fives`])
/// and in the late phases fades some of its threes ([`fade_threes`],
/// `FUN_0078418b`). The phase is the date's month (+0xb5cbdc), which
/// [`step_date`] moves on after the walk. Index and table stay as the
/// day left them: the table is the sales grid the crowds of the coming
/// days take their part from ([`crate::presale`]'s `FUN_00783a13`).
fn schedule_walk(records: &mut Records, random: &mut Random) {
    /// The walk's target per phase (`DAT_008acfec`, `FUN_00675a73`'s
    /// `_DAT_00b5cbdc` index).
    const TARGETS: [i16; 13] = [0, 5, 4, 3, 3, 2, 1, 0, 0, 1, 2, 3, 4];
    /// The table's shift per walk index (`DAT_008ad008`, handed to
    /// `FUN_007842a1` beside the index).
    const SHIFTS: [(i16, i16); 6] = [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1)];
    let phase = records.globals.get::<i16>(0xb5cbdc);
    let target = TARGETS.get(phase.max(0) as usize).copied().unwrap_or(0);
    let walk = records.globals.get::<i16>(WALK);
    let roll = i16::try_from(random.below(100)).unwrap();
    let walk = walk_next(walk, target, roll);
    let mut table: [u8; TABLE] = records.globals.get(SCHEDULE);
    if let Some(&(dx, dy)) = usize::try_from(walk).ok().and_then(|w| SHIFTS.get(w)) {
        rotate(&mut table, dx, dy);
    }
    schedule_day(walk, &mut table, random);
    reroll_fives(&mut table, random);
    if 5 < phase && phase < 9 {
        fade_threes(&mut table, random);
    }
    records.globals.put::<i16>(WALK, walk);
    records.globals.put(SCHEDULE, table);
}

/// The walk index (`DAT_00b5df6a`) and the schedule table
/// (`DAT_00b5d92a`) in the globals.
const WALK: usize = 0xb5df6a;
const SCHEDULE: usize = 0xb5d92a;

/// The schedule table: forty rows of forty cells of small numbers,
/// at +0xb5d92a in the globals.
const TABLE: usize = 1600;

/// The table's day shift (`FUN_007842a1`): its cells step by the walk's
/// shift pair, and the rows and columns they shift out of keep their
/// old numbers — the table is copied first, and only the shifted cells
/// are written again.
fn rotate(table: &mut [u8; TABLE], dx: i16, dy: i16) {
    let source = *table;
    let (x0, x1): (i32, i32) = if dx < 0 { (1, 40) } else if dx == 0 { (0, 40) } else { (0, 39) };
    let (y0, y1): (i32, i32) = if dy < 0 { (1, 40) } else if dy == 0 { (0, 40) } else { (0, 39) };
    for x in x0..x1 {
        for y in y0..y1 {
            let at = usize::try_from(y + x * 40).unwrap();
            let to = usize::try_from(y + i32::from(dy) + (x + i32::from(dx)) * 40).unwrap();
            table[to] = source[at];
        }
    }
}

/// The day's numbers over the schedule table (`FUN_00783ea3`): the walk
/// index says which rows and columns get new numbers out of its rolls.
fn schedule_day(walk: i16, table: &mut [u8; TABLE], random: &mut Random) {
    let mut roll = |range: u32| u8::try_from(random.below(range)).unwrap();
    match walk {
        0 => {
            for row in 0..40 {
                table[39 + row * 40] = roll(2);
            }
        }
        1 => {
            for row in 0..40 {
                table[39 + row * 40] = roll(2);
            }
            for column in 0..20 {
                table[column] = roll(5) + 1;
            }
            for column in 20..40 {
                table[column] = roll(3) + 1;
            }
        }
        2 => {
            for column in 0..20 {
                table[column] = roll(5) + 1;
            }
            for column in 20..40 {
                table[column] = roll(3) + 1;
            }
        }
        3 => {
            for column in 0..20 {
                table[column] = roll(4);
            }
            for column in 20..40 {
                table[column] = roll(3) + 1;
            }
            for row in 0..40 {
                table[row * 40] = roll(4) + 1;
            }
        }
        4 => {
            for row in 0..40 {
                table[row * 40] = roll(4) + 1;
            }
        }
        5 => {
            for row in 0..40 {
                table[row * 40] = roll(3) + 1;
            }
            for column in 0..40 {
                table[1560 + column] = roll(4);
            }
        }
        _ => {}
    }
}

/// The day's re-roll of the table's fives (`FUN_0078418b`'s first
/// loop): every five over the whole table rolls a two and stands
/// again as a two or a three.
fn reroll_fives(table: &mut [u8; TABLE], random: &mut Random) {
    for cell in table.iter_mut() {
        if *cell == 5 {
            *cell = 2 + u8::try_from(random.below(2)).unwrap();
        }
    }
}

/// The late season's fading of the table's threes (`FUN_0078418b`'s
/// second loop, only in phases six to eight): every three rolls a
/// hundred, and a ten of them turn the cell into a six.
fn fade_threes(table: &mut [u8; TABLE], random: &mut Random) {
    for cell in table.iter_mut() {
        if *cell == 3 && random.below(100) < 10 {
            *cell = 6;
        }
    }
}

/// A day's nudge of the walk index (`FUN_00783dc3`): below eighty it
/// climbs towards the target, between eighty and ninety it only climbs
/// out of the two lowest rows, and from ninety it sinks.
fn walk_next(walk: i16, target: i16, roll: i16) -> i16 {
    if walk == target && roll < 0x50 {
        return walk;
    }
    if walk < target && roll < 0x50 {
        walk + 1
    } else if target < walk && roll < 0x50 {
        walk - 1
    } else if roll < 0x5a {
        if walk < 2 {
            walk + 1
        } else {
            walk
        }
    } else if 0 < walk {
        walk - 1
    } else {
        walk
    }
}

/// The round the day's driver runs after the weekday switch, over the
/// globals' list of human clubs (`FUN_007845aa` behind the wrapper
/// `FUN_007848f0`): the list stands at +0xb5cbe2 — one entry eight bytes
/// apart, the country's byte and the club's number two further — and its
/// count at +0xb5cc02; on every club every squad player rolls seven of
/// the tens, [`luck_round`].
fn luck_round_of_list(records: &mut Records, random: &mut Random) {
    let list: [u8; 32] = records.globals.get(0xb5cbe2);
    let count = records.globals.get::<i16>(0xb5cc02).max(0) as usize;
    for entry in list.chunks(8).take(count) {
        let country = u16::from(entry[0]);
        let number = u16::from_le_bytes([entry[2], entry[3]]);
        let Some(team) = records.team(country, number) else { continue };
        let ids = team.players();
        let human = team.humans() != [0, 0];
        let manager = human
            .then(|| records.managers.iter().find(|m| m.country() == country && m.team() == number))
            .flatten();
        let rank = manager.map_or(3, |m| (m.difficulty() & 0x7f).min(4) as usize);
        for id in ids {
            if let Some(player) = records.player_mut(id) {
                luck_player(player, FRESHENED[rank], random);
            }
        }
    }
}

/// The freshness a day's round adds to a squad player, by the class of
/// his club's manager (`FUN_007845aa`'s table at `DAT_008ad040`); a
/// club the game runs itself, with no manager of its own, sits at the
/// fourth.
const FRESHENED: [i16; 5] = [89, 85, 81, 70, 64];

/// One player's turn in the round (`FUN_007845aa`'s player body): the
/// last session's freshness stands in for the open one, that one drops
/// to nought, the season's gains a manager's step and stop at ten
/// thousand, and fifty of condition goes; then seven rolls of ten, a
/// 0-roll nudging one contentment part ([`nudge`]) in the loop's order:
/// trainer, team, private life, distractions, press, club, offers.
fn luck_player(player: &mut Player, freshened: i16, random: &mut Random) {
    let mut freshness = player.freshness();
    freshness[1] = freshness[2];
    freshness[2] = 0;
    freshness[0] = freshness[0].wrapping_add(freshened);
    if 10_000 < freshness[0] {
        freshness[0] = 10_000;
    }
    player.set_freshness(freshness);
    player.set_condition((i32::from(player.condition()) - 50).clamp(0, 10_000) as i16);
    for slot in [0, 1, 4, 5, 3, 2, 6] {
        if random.below(10) == 0 {
            nudge(player, slot);
        }
    }
}

/// A contentment part a step nearer a hundred, nought and the parts
/// above it staying put; his morale moves with it (`FUN_007007a1` and
/// its six twins, each called behind its slot's 0-roll).
fn nudge(player: &mut Player, slot: usize) {
    let value = i32::from(player.contentment()[slot]);
    if value < 100 {
        mood::change(player, slot, 1);
    } else if 100 < value {
        mood::change(player, slot, -1);
    }
}

/// The clubs of one country, the records' count of them in the order
/// they stand in their country (`FUN_00784f27` and `FUN_00784ee8`).
fn clubs_of(records: &mut Records, country: i16, mood: &MoodTables, random: &mut Random) {
    let Ok(id) = u16::try_from(country) else {
        return;
    };
    for number in 0..records.countries.team_count(id as usize).max(0) {
        let Ok(number) = u16::try_from(number) else {
            continue;
        };
        club(records, (id, number), mood, random);
    }
}

/// One club's day (`FUN_00784a6d`): every squad player gets the roll
/// of a hundred, his form of the week booked ([`book_form`]), his dose
/// wearing off, his offences of the week turned last week's
/// (`FUN_00702ebc`: R+0x297 shifted by four), his earlier cases aging
/// (L+0x31, R+0x22b: the top two bits kept, the low three halved, the
/// three between cleared), a long absence counted ([`unvisited`]), the
/// weeks before a club looks at him again one less (L+0xc8, R+0x27a,
/// not below nought), and — unless the club is a human one at its
/// record's +0xa8 — he has his day off with the roll of ten thousand in
/// it. Behind the squad the human clubs' form curve takes the squad's
/// mean form in tenths ([`form_curve`], `FUN_006326b3`), a human
/// trainer answers for his tired youngsters ([`tired_youth`]), the
/// club's will to win steps nearer nought and its mood towards the
/// middle ([`MOOD_STEPS`]); the human club rolls a three, whose 0 costs
/// its public image a point (`FUN_00698d01(-1)`); in the game's first
/// twelve days a club with no human trainer takes its trainer's image
/// lift ([`early_image`]).
fn club(records: &mut Records, (country, number): (u16, u16), mood: &MoodTables, random: &mut Random) {
    let Some(team) = records.team(country, number) else { return };
    let humans = team.humans();
    let human = humans != [0, 0];
    let squad = team.players();
    let mut forms = 0i16;
    for &id in &squad {
        let days = records.player(id).map_or(0, |p| crate::training_day::days_out(records, p));
        let mut player = records.player_mut(id);
        let played = player.as_deref().is_some_and(|p| p.match_bits() != 0);
        mood_roll(player.as_deref_mut(), played, random);
        if let Some(player) = player.as_deref_mut() {
            let form = crate::statistics::form_today(player) as i16;
            book_form(player, form, !human);
            wear_off(player);
            player.set_offences(player.offences() >> 4);
            let earlier = player.get::<u8>(EARLIER);
            player.put::<u8>(EARLIER, (earlier & 0xc0).wrapping_add((earlier & 7) >> 1));
            if days > 7 {
                unvisited(player, mood);
            }
            let asked = player.get::<i8>(ASKED);
            player.put::<i8>(ASKED, if asked < 1 { 0 } else { asked - 1 });
            forms = forms.wrapping_add(form);
        }
        if !human {
            day_off(player, random);
        }
    }
    if !squad.is_empty() {
        form_curve(records, (country, number), (i32::from(forms) * 10 / squad.len() as i32) as u8);
    }
    tired_youth(records, (country, number));
    if let Some(team) = records.team_mut(country, number) {
        calm(team);
        let mood = i32::from(team.mood());
        if let Some(&(_, by)) = MOOD_STEPS.iter().find(|&&(under, _)| mood < under) {
            team.set_mood((mood + by) as u8);
        } else if MOOD_HIGH < mood {
            team.set_mood((mood - 2) as u8);
        }
    }
    if human && random.below(3) == 0 {
        image_by(records, (country, number), -1);
    }
    if records.globals.day() < EARLY_DAYS && humans[0] == 0 {
        let lift = early_image(records, (country, number));
        image_by(records, (country, number), lift);
    }
    // The club released (`FUN_0063df96`, `FUN_0063d860`'s
    // `FUN_0063633f`) stores every man of its squad back: an injury run
    // out by today heals with it.
    crate::training_day::store_squad(records, (country, number));
}

/// A man's earlier cases (L+0x31, R+0x22b; [`crate::court`]).
const EARLIER: usize = 0x22b;
/// The weeks before a club looks at him again (L+0xc8, R+0x27a;
/// [`crate::bids`]).
const ASKED: usize = 0x27a;

/// The week's form of a man (`FUN_006ff037`, his form today) booked:
/// into the season's sum (L+0xb0, R+0x1e0) and its weeks (L+0xb2,
/// R+0x27b), a computer club's man also as the form his trend is
/// reckoned against (L+0x0a, R+0x34d), and into the ring of his last 26
/// weeks (`FUN_0070528c`): the place his week count names keeps its top
/// three bits and takes the form, and the count, past 51, comes round to
/// 26 again.
fn book_form(player: &mut Player, form: i16, computer: bool) {
    player.set_season_form(player.season_form().wrapping_add(form));
    player.set_season_form_weeks(player.season_form_weeks().wrapping_add(1));
    if computer {
        player.set_last_form(form as u8);
    }
    let weeks = player.form_weeks();
    let mut ring = player.form_ring();
    let at = usize::from(weeks) % RING;
    ring[at] = ring[at] & 0xe0 | form as u8;
    player.set_form_ring(ring);
    let weeks = weeks.wrapping_add(1);
    player.set_form_weeks(if usize::from(weeks) > 2 * RING - 1 { (usize::from(weeks) % RING + RING) as u8 } else { weeks });
}

/// The weeks the form ring holds.
const RING: usize = 26;

/// A man out more than seven days counts one more day unvisited
/// (`FUN_007061c4`: R+0x270's low six bits, the visits above kept);
/// never visited and six days on, he takes the reason 0x100 against the
/// club (`FUN_00770800`), which costs his morale.
fn unvisited(player: &mut Player, mood: &MoodTables) {
    let visits = player.visits();
    let visits = ((visits & UNVISITED) + 1) | visits & !UNVISITED;
    player.set_visits(visits);
    if visits >> 6 == 0 && visits & UNVISITED == UNVISITED_REASON_AFTER {
        mood.set_reasons(player, NOT_VISITED);
    }
}

/// The days unvisited in the visits byte, the day the reason comes, and
/// the reason.
const UNVISITED: u8 = 0x3f;
const UNVISITED_REASON_AFTER: u8 = 6;
const NOT_VISITED: u32 = 0x100;

/// A human club's form curve (`FUN_006326b3`): a club of a country the
/// game follows whose team names a human slot (+0xb5, 1 to 4) adds the
/// week's mean form to its slot's fifty weeks (the extra block's +0xb5c
/// count and +0xb5e bytes); full, the oldest week makes room.
fn form_curve(records: &mut Records, (country, number): (u16, u16), form: u8) {
    if !records.globals.played(country as i16) {
        return;
    }
    let Some(slot) = records.team(country, number).map(|t| t.human()).filter(|s| (1..=4).contains(s)) else { return };
    let Some(extra) = records.extras.get_mut(usize::from(slot) - 1) else { return };
    let count = extra.get::<i16>(CURVE_COUNT).max(0) as usize;
    if count < CURVE_WEEKS {
        extra.put::<u8>(CURVE + count, form);
        extra.put::<i16>(CURVE_COUNT, count as i16 + 1);
    } else {
        for k in 0..CURVE_WEEKS - 1 {
            let next = extra.get::<u8>(CURVE + k + 1);
            extra.put::<u8>(CURVE + k, next);
        }
        extra.put::<u8>(CURVE + CURVE_WEEKS - 1, form);
        extra.put::<i16>(CURVE_COUNT, CURVE_WEEKS as i16);
    }
}

/// The form curve in a human slot's extra block (`DAT_00a58bd4` +
/// slot × 0x2940).
const CURVE_COUNT: usize = 0xb5c;
const CURVE: usize = 0xb5e;
const CURVE_WEEKS: usize = 50;

/// A human trainer's tired youngsters (`FUN_006dd53d`): every man of the
/// squad under twenty (`FUN_006ff01b`) with his freshness under twenty
/// percent (`FUN_006ff649`) costs the trainer two of his season's youth
/// marks (the manager object's +0xc8).
fn tired_youth(records: &mut Records, (country, number): (u16, u16)) {
    let Some(team) = records.team(country, number) else { return };
    let Some(slot) = usize::from(team.humans()[0]).checked_sub(1) else { return };
    let [day, month, year] = records.globals.date();
    let Some(today) = chrono::NaiveDate::from_ymd_opt(i32::from(year), u32::from(month), u32::from(day)) else { return };
    let tired = team
        .players()
        .iter()
        .filter_map(|&id| records.player(id))
        .filter(|p| crate::statistics::age_on(p, today) < YOUNG && fresh_percent(p) < TIRED)
        .count() as i32;
    if let Some(m) = records.managers.get_mut(slot) {
        m.set_youth_marks(m.youth_marks().wrapping_sub(2 * tired));
    }
}

const YOUNG: i32 = 20;
const TIRED: i16 = 20;

/// The club's mood a week on (the club object's +0x9e, 0 to 200): under
/// 50 ten up, under 80 five, under 100 two; past 160 two down.
const MOOD_STEPS: [(i32, i32); 3] = [(50, 10), (80, 5), (100, 2)];
const MOOD_HIGH: i32 = 160;

/// The game's first days, in which a club with no human trainer takes
/// its trainer's image lift.
const EARLY_DAYS: u16 = 12;

/// The image lift of a club's trainer in the game's first days: its
/// trainer (club +0x80), else its manager-trainer (+0x7e), by his copy
/// (`FUN_006317c6`) — a focus of 3 (person +0x26) lifts a fifth of his
/// kind (+0x24) and one, any other nought.
fn early_image(records: &Records, (country, number): (u16, u16)) -> i32 {
    let Some(team) = records.team(country, number) else { return 0 };
    let staff = team.staff();
    let person = if staff[1] != 0 { staff[1] } else { staff[0] };
    match records.persons.get(usize::from(person)).filter(|_| person != 0) {
        Some(p) if p.get::<u8>(PERSON_FOCUS) == IMAGE_FOCUS => i32::from(p.get::<i8>(PERSON_KIND)) / 5 + 1,
        _ => 0,
    }
}

/// The person bytes of a trainer's kind and focus, and the focus on the
/// club's image.
const PERSON_KIND: usize = 0x24;
const PERSON_FOCUS: usize = 0x26;
const IMAGE_FOCUS: u8 = 3;

/// The club's public image moved (`FUN_00698d01`), kept to 10..50.
fn image_by(records: &mut Records, (country, number): (u16, u16), by: i32) {
    if let Some(team) = records.team_mut(country, number) {
        team.set_public_image((i32::from(team.public_image()) + by).clamp(10, 50) as u8);
    }
}

/// The mood's roll (`FUN_007849f3`, `DAT_008ad050`, eight bytes a mood):
/// by his mood (+0x353, nought to twenty) the chance in a hundred and
/// the step it moves — one pair for a man who stood the last match (the
/// handle's +0x57, the record's match bits +0x25b) or a resting club's,
/// whose every man counts as one (`FUN_0078680a`), and one for the rest.
/// Who played drifts back to ten; who did not sinks to four.
const MOOD_ROLLS: [[i16; 4]; 21] = [
    [50, 1, 20, 1],
    [50, 1, 20, 1],
    [40, 1, 10, 1],
    [40, 1, 10, 1],
    [30, 1, 0, 0],
    [30, 1, 10, -1],
    [20, 1, 10, -1],
    [20, 1, 10, -1],
    [10, 1, 20, -1],
    [10, 1, 20, -1],
    [0, 0, 20, -1],
    [10, -1, 30, -1],
    [10, -1, 30, -1],
    [20, -1, 30, -1],
    [20, -1, 40, -1],
    [30, -1, 40, -1],
    [30, -1, 40, -1],
    [40, -1, 50, -1],
    [40, -1, 50, -1],
    [50, -1, 50, -1],
    [50, -1, 50, -1],
];

/// One man's mood roll ([`MOOD_ROLLS`]): a roll of a hundred under his
/// mood's chance moves the mood by its step, held in nought to twenty
/// (`FUN_006ff0d0`). The roll is drawn for a place with no man as well.
fn mood_roll(player: Option<&mut Player>, played: bool, random: &mut Random) {
    let roll = random.below(100) as i32;
    let Some(player) = player else { return };
    let Some(row) = usize::try_from(player.mood()).ok().and_then(|m| MOOD_ROLLS.get(m)) else { return };
    let (chance, by) = if played { (row[0], row[1]) } else { (row[2], row[3]) };
    if roll < i32::from(chance) {
        crate::sim::mood_by(player, i32::from(by));
    }
}

/// A dose wearing off (`FUN_006ff7ef`): the two bits of his doping
/// byte that count it down shift once, and while it still holds, the
/// condition kind (`doping::CONDITION`) takes five points of it again.
fn wear_off(player: &mut Player) {
    let byte = player.doping();
    let byte = (byte & DOSE) >> 1 | byte & !DOSE;
    player.set_doping(byte);
    if byte & DOSE != 0 && (byte >> 2) & 3 == crate::doping::CONDITION {
        player.set_condition(train(player.condition(), -5));
    }
}

/// The bits of the doping byte that count a dose down.
const DOSE: u8 = 0x03;

/// A computer club player's day off (`FUN_00786622`): three points of
/// condition go and five of freshness come, each part of his
/// contentment steps nearer a hundred in the round's order, and a roll
/// of ten thousand that comes out 0 or 1 moves his contentment with
/// the trainer or the team by a seven's roll less three.
fn day_off(mut player: Option<&mut Player>, random: &mut Random) {
    if let Some(player) = player.as_deref_mut() {
        player.set_condition(train(player.condition(), -3));
        let mut fresh = player.freshness();
        fresh[0] = train(fresh[0], 5);
        player.set_freshness(fresh);
        for slot in [0, 1, 4, 5, 3, 2, 6] {
            nudge(player, slot);
        }
    }
    let slot = random.below(10_000) as usize;
    if slot < 2 {
        let by = random.below(7) as i32 - 3;
        if let Some(player) = player {
            mood::change(player, slot, by);
        }
    }
}

/// A club's will to win a step nearer nought (`FUN_0069f0b5`).
fn calm(team: &mut Team) {
    let will = team.will_to_win();
    team.set_will_to_win(will - will.signum());
}

/// The rest of the world's week (`FUN_00786931` on the third weekday):
/// the clubs of every country not played (`FUN_00676c03`) rest
/// ([`rest`]) up to the season's bounds ([`rest_bounds`]).
fn rest_of_world(records: &mut Records, random: &mut Random) {
    let bounds = rest_bounds(records.globals.day() as i16);
    for country in 1..0x75i16 {
        if records.globals.played(country) {
            continue;
        }
        for number in 0..records.countries.team_count(country as usize).max(0) {
            rest(records, (country as u16, number as u16), bounds, random);
        }
    }
}

/// How fit and how fresh the resting clubs get (`FUN_00786424` with
/// 0x10), in percent, by the game's day: the first six weeks' table
/// (`DAT_008ad0f8`, `DAT_008ad104`), then eighty less a fifteenth and
/// an eighth of the day, and from the day 322 on seventy and eighty.
fn rest_bounds(day: i16) -> (i16, i16) {
    if day >= 0x142 {
        (70, 80)
    } else if day < 0x2a {
        let week = (day / 7).max(0) as usize;
        (REST_CONDITION[week], REST_FRESHNESS[week])
    } else {
        (0x50 - day / 15, 0x50 - day / 8)
    }
}

/// The first six weeks' bounds of the resting clubs (`DAT_008ad0f8`,
/// `DAT_008ad104`).
const REST_CONDITION: [i16; 6] = [50, 54, 58, 62, 66, 70];
const REST_FRESHNESS: [i16; 6] = [80, 30, 30, 40, 60, 65];

/// One resting club (`FUN_0078680a`): its bounds moved by a roll of ten
/// up and five down, every player two points of condition and three of
/// freshness richer — half of what then stands above a bound going
/// again — and his mood's roll of a hundred; then its will to win steps
/// nearer nought.
fn rest(records: &mut Records, (country, number): (u16, u16), (condition, freshness): (i16, i16), random: &mut Random) {
    let condition = (condition + random.below(10) as i16).min(100);
    let freshness = (freshness - random.below(5) as i16).max(0);
    let Some(team) = records.team(country, number) else { return };
    for id in team.players() {
        let mut player = records.player_mut(id);
        if let Some(player) = player.as_deref_mut() {
            rest_man(player, (condition, freshness));
        }
        mood_roll(player, true, random);
    }
    if let Some(team) = records.team_mut(country, number) {
        calm(team);
    }
    // `FUN_00786931` releases the club with every part (`FUN_0063df96`):
    // a lapsed injury or absence of a resting country's man ends here.
    crate::training_day::store_squad(records, (country, number));
}

/// One man's rest (`FUN_0078680a`'s player body): two points of
/// condition, half of what then stands above the club's bound going
/// again, and three of freshness the same way.
fn rest_man(player: &mut Player, (condition, freshness): (i16, i16)) {
    player.set_condition(train(player.condition(), 2));
    let now = cond_percent(player);
    if condition < now {
        player.set_condition(train(player.condition(), -(now - condition) / 2));
    }
    let mut fresh = player.freshness();
    fresh[0] = train(fresh[0], 3);
    player.set_freshness(fresh);
    let now = fresh_percent(player);
    if freshness < now {
        let mut fresh = player.freshness();
        fresh[0] = train(fresh[0], -(now - freshness) / 2);
        player.set_freshness(fresh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rest of the world's week against the original's: from the
    /// oracle's dump of Probe1's day 37 to the one of day 38, the third
    /// weekday's walk, every club of the countries not played rests as
    /// one roll of ten and one of five on the season's bounds have it —
    /// the rolls themselves come behind the day's matches, whose draws
    /// are not the replica's yet. Most of them gain the whole two and
    /// three points; some stand at a bound.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn the_world_rests_as_the_original() {
        use a3_files::an3::Save;
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle dumps of Probe1's week among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let dumps = std::path::PathBuf::from(oracle).join("runs/check/save-a");
        if !dumps.join("day-038.an3").exists() {
            eprintln!("no oracle dumps of Probe1's week among the saves; tools/oracle/check.sh writes them");
            return;
        }
        let dump = |day: u16| Records::from_save(Save::read(&dumps.join(format!("day-{day:03}.an3"))).unwrap()).unwrap();
        let (before, after) = (dump(37), dump(38));
        assert_eq!(before.globals.day() % 7, 2);
        let (condition, freshness) = rest_bounds(before.globals.day() as i16);
        assert_eq!((condition, freshness), (70, 65));
        let (mut clubs, mut bound) = (0, 0);
        for country in 1..0x75i16 {
            if before.globals.played(country) {
                continue;
            }
            for number in 0..before.countries.team_count(country as usize).max(0) as u16 {
                let Some(team) = before.team(country as u16, number) else { continue };
                let squad = team.players();
                // A club abroad in a tournament here wears its match on
                // top (its men's third freshness word moves).
                let fresh = |records: &Records, id: u16| records.player(id).unwrap().freshness()[2];
                if squad.iter().any(|&id| fresh(&after, id) != 0 && fresh(&after, id) != fresh(&before, id)) {
                    continue;
                }
                let rests = |rolls: (i16, i16)| {
                    let bounds = ((condition + rolls.0).min(100), (freshness - rolls.1).max(0));
                    squad.iter().all(|&id| {
                        let mut man = before.player(id).unwrap().clone();
                        rest_man(&mut man, bounds);
                        let theirs = after.player(id).unwrap();
                        (man.condition(), man.freshness()) == (theirs.condition(), theirs.freshness())
                    })
                };
                let rolls: Vec<(i16, i16)> = (0..10).flat_map(|a| (0..5).map(move |b| (a, b))).filter(|&r| rests(r)).collect();
                assert!(!rolls.is_empty(), "{country}/{number} rests otherwise than any rolls");
                clubs += 1;
                bound += usize::from(rolls.len() < 50);
            }
        }
        assert!(100 < clubs && 0 < bound, "{clubs} clubs rested, {bound} at a bound");
    }

    /// The month's business against the original's trace of the season
    /// run: from the dump of day 85 (30 September) the generator walks
    /// the trace's draws up to the date's step into October, and there
    /// the replica's month over the dump's records throws the 185 draws
    /// the original's `FUN_007853a7` throws — a four for each club of the
    /// main country and of the further countries' first leagues, then
    /// the quarter's three — and leaves the generator to throw what the
    /// trace throws next. The clubs' sums at +0x2b8, the bank's rates and
    /// the month's bookings — the staff's, the squad's and the youth's
    /// wages, the insurance, the sick pay, the perimeter advertising and
    /// the men's accounts — come out as the dump of day 86 holds them.
    #[test]
    #[ignore = "reads the oracle's season run from $ANSTOSS3_ORACLE"]
    fn a_new_month_draws_as_the_original() {
        use a3_files::an3::Save;
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle season run among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let runs = std::path::PathBuf::from(oracle).join("runs");
        let read = |day: u16| Save::read(&runs.join(format!("season/day-{day:03}.an3")));
        let (Ok(trace), Ok(dump), Ok(next)) = (std::fs::read(runs.join("draws.bin")), read(85), read(86)) else {
            eprintln!("no oracle season run among the saves; tools/oracle/season.sh writes it");
            return;
        };
        let u32_at = |r: &[u8], at: usize| u32::from_le_bytes(r[at..at + 4].try_into().unwrap());
        // The main generator's draws that move it: range, result, and
        // whether the month's business (0x7853a7..0x7856fb) stands on
        // the draw's stack.
        let draws: Vec<(u32, u32, bool)> = trace
            .chunks_exact(48)
            .filter(|r| r[12] == 0 && u32_at(r, 4) >= 2)
            .map(|r| (u32_at(r, 4), u32_at(r, 8), (0..48).step_by(4).any(|at| at != 4 && at != 8 && at != 12 && (0x7853a7..0x7856fb).contains(&u32_at(r, at)))))
            .collect();
        let fits = |r: &Random, next: &[(u32, u32, bool)]| {
            let (mut r, mut odds) = (r.clone(), 0.0f64);
            for d in next {
                if odds > 48.0 {
                    return true;
                }
                if r.below(d.0) != d.1 {
                    return false;
                }
                odds += f64::from(d.0).log2();
            }
            true
        };
        let word = |name: &str| i64::from(i32::from_le_bytes(dump.block(name).unwrap().data[..4].try_into().unwrap()));
        let mut random = Random::from_state(word("0x89dcc0"), word("0x89dcc4"));
        let start = (0..draws.len() - 8).find(|&i| fits(&random, &draws[i..])).expect("day 85's generator in the trace");
        let from = (start..draws.len()).find(|&i| draws[i].2).expect("a month's business behind day 85");
        let to = (from..draws.len()).find(|&i| !draws[i].2).unwrap();
        assert_eq!(to - from, 185);
        for d in &draws[start..from] {
            random.below(d.0);
        }
        let mut records = Records::from_save(dump).unwrap();
        let next = Records::from_save(next).unwrap();
        assert_eq!(step_date(&mut records.globals), Some(false));
        assert_eq!(records.globals.date(), [1, 10, 2025]);
        records.globals.set_day(records.globals.day().wrapping_add(1));
        let before = Records::from_save(read(85).unwrap()).unwrap();
        month(&mut records, &mut random);
        assert!(fits(&random, &draws[to..]), "the month leaves the generator where the trace goes on");
        let rates = |g: &crate::records::Globals| {
            [g.loan_rate(), g.balance_rate(), g.overdraft_rate(), g.credit_rate(), g.rate_below_credit(), g.deposit_rate()]
        };
        assert_eq!(rates(&records.globals), rates(&next.globals));
        assert_ne!(before.globals.fund_prices()[0], next.globals.fund_prices()[0], "the quarter moves call money");
        assert_eq!(records.globals.fund_prices()[0], next.globals.fund_prices()[0], "call money's price");
        let main = records.globals.main_country() as u16;
        let (mut clubs, mut agree) = (0, 0);
        for number in 0..records.countries.team_count(usize::from(main)).max(0) as u16 {
            let (ours, theirs) = (records.team(main, number).unwrap(), next.team(main, number).unwrap());
            clubs += 1;
            let sum = |team: &Team| team.get::<i32>(0x2b8 + CLUB_TO_TEAM);
            agree += usize::from(sum(ours) == sum(theirs));
        }
        assert_eq!((clubs, agree), (clubs, clubs), "the main country's sums at +0x2b8");
        // The month's bookings: the wages' and incomes' fields of every
        // club the month walks, and the men's accounts.
        // Only the clubs whose squads the day's other business leaves as
        // they stood: the same men on the same terms, none fresh hurt.
        let booked = [0x260, 0x25c, 0x264, 0x268, 0x280, 0x284, 0x29c, 0x298, 0x290, 0x1ec, 0x2c0];
        let men = |r: &Records, t: &Team| {
            t.players().iter().map(|&id| r.player(id).map(|p| (id, p.salary(), p.contract(), p.injured_to()))).collect::<Vec<_>>()
        };
        let (mut wrong, mut compared, mut paid) = (Vec::new(), 0, Vec::new());
        for (ours, theirs) in records.teams.iter().zip(&next.teams) {
            if men(&records, ours) != men(&next, theirs) {
                continue;
            }
            compared += 1;
            if u16::from(ours.country()) == main {
                paid.extend(ours.players());
            }
            for at in booked {
                let (a, b) = (ours.get::<i32>(at + CLUB_TO_TEAM), theirs.get::<i32>(at + CLUB_TO_TEAM));
                if a != b {
                    wrong.push((ours.country(), ours.number(), at, a, b));
                }
            }
        }
        assert!(wrong.is_empty(), "{} fields off, first {:x?}", wrong.len(), &wrong[..wrong.len().min(8)]);
        assert!(compared > 150, "{compared} clubs compared");
        // The accounts of the main country's men, of those no match bonus
        // of the day reached (the day's bonuses come in hundreds).
        let account = |r: &Records, id: u16| r.player(id).map_or(0, |p| p.earned());
        let earned = paid
            .into_iter()
            .filter(|&id| (account(&next, id) - account(&before, id)) % 1000 == 0)
            .filter(|&id| account(&records, id) != account(&next, id))
            .collect::<Vec<_>>();
        assert!(earned.is_empty(), "{} accounts off, first {:?}", earned.len(), &earned[..earned.len().min(8)]);
        // The humans' money after their pay, the nation's and the living,
        // and the referees' halved +8.
        let cash = |r: &Records| r.humans().map(|m| (m.cash(), m.get::<u32>(MANAGER_STATE) & STATE_CLEARED)).collect::<Vec<_>>();
        assert_eq!(cash(&records), cash(&next), "the humans' money");        let halved = |r: &Records| (1..=240).map(|id| r.referee_record(id).map(|b| b[8])).collect::<Vec<_>>();
        assert_eq!(halved(&records), halved(&next), "the referees' +8");
    }

    /// The date's day step: within a month, over a month's end, over
    /// February's in a leap year and not, and over the year's end, the
    /// day of the year counted from nought in the new January.
    #[test]
    fn a_quarter_grows_call_money_by_a_quarter_of_its_rate() {
        let zeros = vec![0; crate::records::Globals::SIZE];
        let mut g = crate::records::Globals::new(&zeros).unwrap();
        g.set_fund_prices([100_000, 7, 8, 9, 10]);
        g.set_deposit_rate(350);
        quarter_interest(&mut g);
        assert_eq!(g.fund_prices(), [100_870, 7, 8, 9, 10]);
        g.set_deposit_rate(-3);
        quarter_interest(&mut g);
        assert_eq!(g.fund_prices()[0], 100_870, "a quarter cut toward nought");
        g.set_deposit_rate(-7);
        quarter_interest(&mut g);
        assert_eq!(g.fund_prices()[0], 100_859);
    }

    #[test]
    fn the_date_steps_over_months_and_years() {
        let zeros = vec![0; crate::records::Globals::SIZE];
        let mut globals = crate::records::Globals::new(&zeros).unwrap();
        let step = |globals: &mut crate::records::Globals, date: [u16; 3], of_year: u16| {
            globals.set_date(date);
            globals.set_day_of_year(of_year);
            step_date(globals);
            (globals.date(), globals.day_of_year())
        };
        assert_eq!(step(&mut globals, [8, 9, 2025], 250), ([9, 9, 2025], 251));
        assert_eq!(step(&mut globals, [30, 9, 2025], 272), ([1, 10, 2025], 273));
        assert_eq!(step(&mut globals, [28, 2, 2026], 58), ([1, 3, 2026], 59));
        assert_eq!(step(&mut globals, [28, 2, 2028], 58), ([29, 2, 2028], 59));
        assert_eq!(step(&mut globals, [29, 2, 2028], 59), ([1, 3, 2028], 60));
        assert_eq!(step(&mut globals, [31, 12, 2025], 364), ([1, 1, 2026], 0));
        assert_eq!(globals.year_days(), 365);
        step(&mut globals, [31, 12, 2027], 364);
        assert_eq!(globals.year_days(), 366);
    }

    /// The year's end asks for the day table; an ordinary day and a
    /// month's end do not.
    #[test]
    fn only_the_year_end_rolls_the_year() {
        let zeros = vec![0; crate::records::Globals::SIZE];
        let mut globals = crate::records::Globals::new(&zeros).unwrap();
        globals.set_date([15, 5, 2026]);
        globals.set_day_of_year(134);
        assert_eq!(step_date(&mut globals), None);
        globals.set_date([30, 9, 2025]);
        globals.set_day_of_year(272);
        assert_eq!(step_date(&mut globals), Some(false), "into October a month's business");
        globals.set_date([28, 2, 2026]);
        globals.set_day_of_year(58);
        assert_eq!(step_date(&mut globals), Some(false), "into March as well");
        globals.set_date([31, 12, 2025]);
        globals.set_day_of_year(364);
        assert_eq!(step_date(&mut globals), Some(true), "into January the table goes down anew");
    }

    /// The day table: from the day of the year on, every of the 2000
    /// entries names its year and its day within that year — 2026 and
    /// 2027 with 365 days, 2028 with 366 —, the entries before the
    /// starting day left standing; the ten u16s at the head count up the
    /// days of the ten years after the date's year.
    #[test]
    fn the_day_table_names_the_coming_days() {
        let mut block = vec![0xff; DAY_PAIRS + 2000 * 4];
        fill_day_pairs(&mut block, 2026, 186);
        let entry = |k: usize| {
            (
                u16::from_le_bytes(block[DAY_PAIRS + k * 4..][..2].try_into().unwrap()),
                u16::from_le_bytes(block[DAY_PAIRS + k * 4 + 2..][..2].try_into().unwrap()),
            )
        };
        assert_eq!(
            (entry(0), entry(185)),
            ((0xffff, 0xffff), (0xffff, 0xffff)),
            "the days before the starting day stand"
        );
        assert_eq!(entry(186), (2026, 186), "today's entry");
        assert_eq!(entry(364), (2026, 364));
        assert_eq!(entry(365), (2027, 0), "2026 has 365 days");
        assert_eq!(entry(729), (2027, 364));
        assert_eq!(entry(730), (2028, 0));
        assert_eq!(entry(1095), (2028, 365), "2028 has 366");
        assert_eq!(entry(1096), (2029, 0));
        let offset = |j: usize| u16::from_le_bytes(block[j * 2..][..2].try_into().unwrap());
        assert_eq!(
            (offset(0), offset(1), offset(2), offset(3), offset(4)),
            (0, 365, 731, 1096, 1461),
            "the ten coming years' day offsets"
        );
    }

    /// The mood's tables from the installation's game.
    fn mood_tables() -> MoodTables {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").unwrap());
        crate::data::Data::load(&dir).unwrap().rules.discipline.mood
    }

    /// The quarter's turn on a club's men (`FUN_00784f66`'s loop at
    /// 0x7850c8, October's month on save A's clubs): a man whose count at
    /// 0x300 of his marks halves to nought loses the reason 0x2000 and has
    /// his morale reckoned anew from the contentment the days moved
    /// without it; one whose count stays (0x400 halving to 0x200) keeps
    /// both; November's month touches neither.
    #[test]
    fn the_quarter_reckons_the_mens_morale_anew() {
        let Some(mut records) = save_a() else { return };
        let club = (1..0x75u16)
            .flat_map(|c| (0..records.countries.team_count(usize::from(c)).max(0) as u16).map(move |n| (c, n)))
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.players().len() > 3))
            .unwrap();
        let squad = records.team(club.0, club.1).unwrap().players();
        let men = [(squad[0], 0x0108u16), (squad[1], 0x0400), (squad[2], 0)];
        for &(id, marks) in &men {
            let p = records.player_mut(id).unwrap();
            p.put::<u16>(MARKS, marks);
            p.set_flags(p.flags() | QUARTER_REASON);
            p.set_morale(3);
        }
        let mut random = Random::from_state(20261128, 1);
        club_month(&mut records, club, 11, &mut random);
        for &(id, marks) in &men {
            let p = records.player(id).unwrap();
            assert_eq!((p.morale(), p.get::<u16>(MARKS), p.flags() & QUARTER_REASON), (3, marks, QUARTER_REASON), "{id}");
        }
        club_month(&mut records, club, 10, &mut random);
        for (&(id, _), (marks, renewed)) in men.iter().zip([(0x0008u16, true), (0x0600, false), (0, true)]) {
            let p = records.player(id).unwrap();
            assert_eq!(p.get::<u16>(MARKS), marks, "{id}");
            assert_eq!(p.flags() & QUARTER_REASON == 0, renewed, "{id}");
            assert_eq!(p.morale(), if renewed { mood::morale(p) } else { 3 }, "{id}");
        }
        assert_ne!(mood::morale(records.player(men[0].0).unwrap()), 3);
    }

    /// The month's end stores every man of the club back (`FUN_0063df96`
    /// at the end of `FUN_00784f66`): an injury that ran out by the new
    /// month's day heals, its end, day and visits cleared, the kind kept;
    /// one lasting on stays.
    #[test]
    fn a_new_month_heals_the_injuries_run_out() {
        let Some(mut records) = save_a() else { return };
        let club = (1..0x75u16)
            .flat_map(|c| (0..records.countries.team_count(usize::from(c)).max(0) as u16).map(move |n| (c, n)))
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.players().len() > 3))
            .unwrap();
        let squad = records.team(club.0, club.1).unwrap().players();
        let [_, _, year] = records.globals.date();
        let today = records.globals.day_of_year();
        for (&id, to) in squad.iter().zip([[year, today], [year - 1, 200], crate::medical::date_in(&records.globals, 9)]) {
            let p = records.player_mut(id).unwrap();
            p.set_injury_kind(4);
            p.set_injured_on(today.wrapping_sub(20));
            p.set_visits(2);
            p.set_injured_to(to);
        }
        let mut random = Random::from_state(20261129, 1);
        club_month(&mut records, club, 11, &mut random);
        for (i, &id) in squad[..3].iter().enumerate() {
            let p = records.player(id).unwrap();
            let healed = i < 2;
            assert_eq!(p.injured_to() == [0, 0], healed, "{id}");
            assert_eq!((p.injured_on() == 0, p.visits() == 0), (healed, healed), "{id}");
            assert_eq!(p.injury_kind(), 4, "{id}");
        }
        assert_eq!(days_out_of(&records, squad[2]), 9);
    }

    fn days_out_of(records: &Records, id: u16) -> i32 {
        crate::training_day::days_out(records, records.player(id).unwrap())
    }

    /// Save A from the installation, when there is one.
    fn save_a() -> Option<Records> {
        let dir = std::env::var("ANSTOSS3_DIR").unwrap_or_default();
        let path = std::path::Path::new(&dir).join("saves/A.an3");
        if dir.is_empty() || !path.exists() {
            eprintln!("no A among the saves; the club's day goes unchecked");
            return None;
        }
        Some(Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap())
    }

    /// A computer club's day: every squad player gets the roll of a
    /// hundred and the roll of ten thousand, and only the ten thousand
    /// out of 0 or 1 the roll of a seven; between, his day off takes
    /// three points of condition and brings five of freshness.
    #[test]
    fn a_computer_club_rolls_over_its_squad_and_rests() {
        let Some(mut records) = save_a() else { return };
        let (country, number) = (1..0x75u16)
            .flat_map(|c| (0..records.countries.team_count(usize::from(c)).max(0) as u16).map(move |n| (c, n)))
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.humans() == [0, 0] && t.players().len() > 10))
            .unwrap();
        let squad = records.team(country, number).unwrap().players();
        let before: Vec<Player> = squad.iter().map(|&id| records.player(id).unwrap().clone()).collect();
        let mut random = Random::from_state(20261101, 4);
        let mut copy = random.clone();
        club(&mut records, (country, number), &mood_tables(), &mut random);
        for _ in &squad {
            copy.below(100);
            if copy.below(10_000) < 2 {
                copy.below(7);
            }
        }
        assert!(random == copy, "the club's day, draw for draw");
        for (id, was) in squad.iter().zip(&before) {
            let now = records.player(*id).unwrap();
            if was.doping() & DOSE != 0 {
                continue;
            }
            assert_eq!(now.condition(), (was.condition() - 300).clamp(0, 10_000), "{id}");
            assert_eq!(now.freshness()[0], (was.freshness()[0] + 500).clamp(0, 10_000), "{id}");
            assert_eq!(now.freshness()[1..], was.freshness()[1..], "{id}");
        }
    }

    /// The human club — a trainer or a manager at its record's +0xa8 —
    /// rolls the ten thousand over no player and a three once at the
    /// end; its men have no day off.
    #[test]
    fn a_human_club_rolls_the_three_after_its_squad() {
        let Some(mut records) = save_a() else { return };
        let (country, number) = (1..0x75u16)
            .flat_map(|c| (0..records.countries.team_count(usize::from(c)).max(0) as u16).map(move |n| (c, n)))
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.humans() != [0, 0]))
            .unwrap();
        let squad = records.team(country, number).unwrap().players();
        let fitness = |records: &Records| -> Vec<_> {
            squad.iter().map(|&id| records.player(id).map(|p| (p.condition(), p.freshness()))).collect()
        };
        let before = fitness(&records);
        let mut random = Random::from_state(20261101, 5);
        let mut copy = random.clone();
        club(&mut records, (country, number), &mood_tables(), &mut random);
        for _ in &squad {
            copy.below(100);
        }
        copy.below(3);
        assert!(random == copy, "no ten thousand, one three");
        assert_eq!(fitness(&records), before);
    }

    /// A dose counts down at the club's day, and the condition kind
    /// takes five points while it holds.
    #[test]
    fn a_dose_wears_off() {
        let mut player = Player::new(&vec![0u8; Player::SIZE]).unwrap();
        player.set_condition(6000);
        player.set_doping(0x40 | crate::doping::CONDITION << 2 | 3);
        wear_off(&mut player);
        assert_eq!((player.doping(), player.condition()), (0x40 | crate::doping::CONDITION << 2 | 1, 5500));
        wear_off(&mut player);
        assert_eq!((player.doping(), player.condition()), (0x40 | crate::doping::CONDITION << 2, 5500));
    }

    /// One player's turn: his freshness shifts, fifty of condition
    /// goes, and he rolls seven of the tens — no more, whatever the
    /// rolls answer to.
    #[test]
    fn a_players_turn_shifts_his_freshness_and_rolls() {
        let mut player = Player::new(&vec![0u8; Player::SIZE]).unwrap();
        player.set_freshness([500, 300, 700]);
        player.set_condition(10_000);
        let mut random = Random::from_state(20261101, 6);
        let mut copy = random.clone();
        luck_player(&mut player, 70, &mut random);
        for _ in 0..7 {
            copy.below(10);
        }
        assert!(random == copy, "seven tens, no more");
        assert_eq!(player.freshness(), [570, 700, 0]);
        assert_eq!(player.condition(), 9_950);
    }

    /// The funds' week moves the four priced funds once each, the fourth
    /// first, each by its row's factor for its roll, and leaves call
    /// money.
    #[test]
    fn the_funds_week_moves_each_by_its_roll() {
        let mut records = Records::blank();
        records.globals.set_fund_prices([1000; 5]);
        let mut r = Random::from_state(7, 7);
        let mut expect = Random::from_state(7, 7);
        let rolls: Vec<i32> = (0..4).map(|_| expect.below(100) as i32).collect();
        fund_week(&mut records.globals, &mut r);
        assert_eq!(r, expect, "four rolls of a hundred");
        let prices = records.globals.fund_prices();
        assert_eq!(prices[0], 1000, "call money stays");
        for ((fund, row), roll) in FUND_WEEK.iter().zip(rolls) {
            let factor = row.iter().find(|&&(bound, _)| roll < bound).unwrap().1;
            assert_eq!(prices[*fund], 10 * factor, "fund {fund} by roll {roll}");
        }
    }

    /// The mood rolls are the game's own (`DAT_008ad050`), and one
    /// roll under the chance moves a mood a step back to ten.
    #[test]
    fn the_mood_rolls_are_the_games() {
        let mut man = Player::new(&vec![0; Player::SIZE]).unwrap();
        man.set_mood(9);
        // The first roll of a fresh generator, searched for one under 10.
        let seed = (1..).find(|&s| Random::from_state(s, s).below(100) < 10).unwrap();
        mood_roll(Some(&mut man), true, &mut Random::from_state(seed, seed));
        assert_eq!(man.mood(), 10);
        mood_roll(Some(&mut man), true, &mut Random::from_state(seed, seed));
        assert_eq!(man.mood(), 10, "ten stays where a man played");
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else {
            eprintln!("no installation; the mood rows go unchecked");
            return;
        };
        let exe = a3_files::exe::Exe::open(&std::path::Path::new(&dir).join("anstoss3.exe")).unwrap();
        let rows = exe.bytes(0x8ad050, 8 * MOOD_ROLLS.len()).unwrap();
        for (mood, row) in rows.chunks(8).enumerate() {
            let words: Vec<i16> = row.chunks(2).map(|w| i16::from_le_bytes([w[0], w[1]])).collect();
            assert_eq!(words, MOOD_ROLLS[mood], "mood {mood}'s row");
        }
    }

    /// A 0-roll's nudge: a part under a hundred climbs a step, one
    /// above it sinks one — to the setter's ceiling at a hundred and
    /// twenty — and a hundred stays; his morale follows the sum.
    #[test]
    fn a_nudge_walks_one_step_to_a_hundred() {
        let mut player = Player::new(&vec![0u8; Player::SIZE]).unwrap();
        player.set_contentment([50, 150, 100, 100, 100, 100, 100]);
        nudge(&mut player, 0);
        nudge(&mut player, 1);
        nudge(&mut player, 2);
        assert_eq!(player.contentment(), [51, 120, 100, 100, 100, 100, 100]);
        assert_eq!(player.morale(), 71, "six hundred seventy one less six hundred");
    }

    /// A hundred and twenty of a part stays its ceiling, and nought
    /// its floor, as the setter clamps both.
    #[test]
    fn a_nudge_never_leaves_nought_or_a_hundred_twenty() {
        let mut player = Player::new(&vec![0u8; Player::SIZE]).unwrap();
        player.set_contentment([0, 120, 101, 99, 100, 100, 100]);
        nudge(&mut player, 0);
        nudge(&mut player, 1);
        nudge(&mut player, 2);
        nudge(&mut player, 3);
        assert_eq!(player.contentment(), [1, 119, 100, 100, 100, 100, 100]);
    }

    /// A day's nudge of the walk index: it climbs and sinks towards
    /// the target below eighty, climbs out of the two lowest rows
    /// between eighty and ninety, and sinks from ninety.
    #[test]
    fn the_walk_steps_one_per_roll() {
        assert_eq!(walk_next(0, 1, 50), 1, "climb");
        assert_eq!(walk_next(4, 1, 50), 3, "sink");
        assert_eq!(walk_next(1, 1, 50), 1, "at the target");
        assert_eq!(walk_next(1, 1, 84), 2, "a middling roll leaves the target");
        assert_eq!(walk_next(0, 1, 84), 1, "out of the bottom");
        assert_eq!(walk_next(3, 1, 84), 3, "only the bottom climbs");
        assert_eq!(walk_next(3, 1, 95), 2, "from ninety it sinks");
        assert_eq!(walk_next(0, 9, 95), 0, "and never below zero");
    }

    /// The walk index's day over the schedule table: which rows get
    /// new numbers, and how many rolls that is.
    #[test]
    fn the_schedule_day_rolls_its_rows() {
        let days: [(i16, &[(u32, usize)]); 7] = [
            (0, &[(2, 40)]),
            (1, &[(2, 40), (5, 20), (3, 20)]),
            (2, &[(5, 20), (3, 20)]),
            (3, &[(4, 20), (3, 20), (4, 40)]),
            (4, &[(4, 40)]),
            (5, &[(3, 40), (4, 40)]),
            (6, &[]),
        ];
        for (walk, rows) in days {
            let mut random = Random::from_state(20261101, 8);
            let mut copy = random.clone();
            let mut table = [0u8; TABLE];
            schedule_day(walk, &mut table, &mut random);
            for (range, count) in rows {
                for _ in 0..*count {
                    copy.below(*range);
                }
            }
            assert!(random == copy, "walk {walk}'s rolls");
        }
    }

    /// A shift of the table: its cells step by the pair, and the strip
    /// they shift out of keeps its old numbers.
    #[test]
    fn the_table_shifts_its_cells() {
        let mut table = [0u8; TABLE];
        for x in 0..40 {
            for y in 0..40 {
                table[y + x * 40] = u8::try_from((x * 3 + y) % 20).unwrap();
            }
        }
        let before = table;
        rotate(&mut table, 1, -1);
        for x in 1..40 {
            for y in 0..39 {
                assert_eq!(table[y + x * 40], before[y + 1 + (x - 1) * 40], "shifted cell");
            }
        }
        for y in 0..40 {
            assert_eq!(table[y], before[y], "the emptied column stays");
        }
        for x in 0..40 {
            assert_eq!(table[39 + x * 40], before[39 + x * 40], "the emptied row stays");
        }
    }

    /// The day's re-roll: every five of the table rolls a two, and no
    /// other cell rolls at all.
    #[test]
    fn the_fives_reroll_and_nothing_else() {
        let mut table = [0u8; TABLE];
        table[7] = 5;
        table[8] = 4;
        table[500] = 3;
        table[1599] = 5;
        let mut random = Random::from_state(20261101, 9);
        let mut copy = random.clone();
        reroll_fives(&mut table, &mut random);
        let first = copy.below(2);
        let second = copy.below(2);
        assert!(random == copy, "one two per five");
        assert!(table[7] == 2 + u8::try_from(first).unwrap(), "a re-rolled five");
        assert!(table[1599] == 2 + u8::try_from(second).unwrap(), "the last one too");
        assert_eq!(table[8], 4, "a four sleeps");
        assert_eq!(table[500], 3, "a three sleeps");
    }

    /// A computer club's week books each man's form three ways — the
    /// season's sum and weeks, the ring's next place and the form his
    /// trend is reckoned against — the same form each, and turns the
    /// week's offences last week's.
    #[test]
    fn a_clubs_week_books_every_mans_form() {
        let Some(mut records) = save_a() else { return };
        let (country, number) = (1..0x75u16)
            .flat_map(|c| (0..records.countries.team_count(usize::from(c)).max(0) as u16).map(move |n| (c, n)))
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.humans() == [0, 0] && t.players().len() > 10))
            .unwrap();
        let squad = records.team(country, number).unwrap().players();
        let before: Vec<Player> = squad.iter().map(|&id| records.player(id).unwrap().clone()).collect();
        club(&mut records, (country, number), &mood_tables(), &mut Random::from_state(20261128, 1));
        for (id, was) in squad.iter().zip(&before) {
            let now = records.player(*id).unwrap();
            let form = now.season_form().wrapping_sub(was.season_form());
            assert!((0..=0x1f).contains(&form), "man {id}: a week's form, {form}");
            assert_eq!(now.season_form_weeks(), was.season_form_weeks() + 1, "man {id}");
            assert_eq!(i16::from(now.last_form()), form, "man {id}");
            let at = usize::from(was.form_weeks()) % RING;
            assert_eq!(i16::from(now.form_ring()[at] & 0x1f), form, "man {id}");
            let weeks = was.form_weeks() + 1;
            assert_eq!(now.form_weeks(), if weeks > 51 { weeks % 26 + 26 } else { weeks }, "man {id}");
            assert_eq!(now.offences(), was.offences() >> 4, "man {id}");
        }
    }

    /// Six days out unvisited and never visited, a man takes the reason
    /// 0x100 against his club, which his morale feels; the seventh day
    /// only counts on.
    #[test]
    fn six_days_unvisited_turn_a_man_against_his_club() {
        let Some(mut records) = save_a() else { return };
        let (country, number) = (1..0x75u16)
            .flat_map(|c| (0..records.countries.team_count(usize::from(c)).max(0) as u16).map(move |n| (c, n)))
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.humans() == [0, 0] && t.players().len() > 10))
            .unwrap();
        let squad = records.team(country, number).unwrap().players();
        let (one, two) = (squad[0], squad[1]);
        for (id, visits) in [(one, 5u8), (two, 6)] {
            crate::medical::injure_for(&mut records, id, 30);
            let p = records.player_mut(id).unwrap();
            p.set_visits(visits);
            p.set_flags(p.flags() & !NOT_VISITED);
        }
        let mood = mood_tables();
        club(&mut records, (country, number), &mood, &mut Random::from_state(20261128, 2));
        let p = records.player(one).unwrap();
        assert_eq!((p.visits(), p.flags() & NOT_VISITED), (6, NOT_VISITED));
        let mut checked = p.clone();
        checked.set_morale(0);
        assert_eq!(p.morale(), mood::morale(&checked), "his morale reckoned anew");
        let p = records.player(two).unwrap();
        assert_eq!((p.visits(), p.flags() & NOT_VISITED), (7, 0));
    }

    /// The day's walk leaves its index and its table for the next day:
    /// the table comes back shifted and re-rolled, with no five left.
    #[test]
    fn the_day_keeps_its_schedule_table() {
        let Some(mut records) = save_a() else { return };
        let before: [u8; TABLE] = records.globals.get(SCHEDULE);
        let walk = records.globals.get::<i16>(WALK);
        let mut random = Random::from_state(20261128, 3);
        let mut copy = random.clone();
        schedule_walk(&mut records, &mut random);
        let phase = records.globals.get::<i16>(0xb5cbdc);
        let target = [0, 5, 4, 3, 3, 2, 1, 0, 0, 1, 2, 3, 4][phase.max(0) as usize];
        let next = walk_next(walk, target, copy.below(100) as i16);
        assert_eq!(records.globals.get::<i16>(WALK), next, "the walk's index kept");
        let after: [u8; TABLE] = records.globals.get(SCHEDULE);
        assert!(after != before, "the table kept as the day left it");
        assert!(!after.contains(&5), "its fives re-rolled");
    }
}
