//! The computer clubs' trainers and managers hired anew: at the season's
//! end behind the staff's ageing (`FUN_006b5a01`'s last walk,
//! `FUN_0040925d` for each played country), and twice as the new season
//! opens, each time behind the co-trainers' markets made anew
//! (`FUN_0065e659`'s `FUN_00409130`, `FUN_00409a3f`, `FUN_006c26e5`), and
//! at each week's turn (`FUN_006c26e5` alone).
//!
//! A club's trainer comes from its country's co-trainers' market, a man
//! of the competence its class asks (`FUN_0040a569`); its manager from
//! the country's list of the free men whose second rating is not below
//! their competence (`FUN_0040a70f`), of the second rating its class asks.
//! Neither takes a manager-trainer: the pick for one finds nobody
//! (`FUN_0040a561`). A post a human is to take (team +0xae, +0xb0 below
//! nought) waits for him; his taking it (`FUN_006c1f3e`) is not built.

use crate::career::JobNote;
use crate::random::Random;
use crate::records::{Records, Team};
use crate::staff_market::{
    CO_FIRST, CO_LAST, CO_MARKET, CO_PAST, CO_POOL, ask_terms, edit, enter, manager_pay, market_name, pick,
    read_market, trainer_pay, write_market,
};

/// A pool block's fields (the copy's +6, +7, +8, +0xe, +0xf, +0x10,
/// +0x14, +0x15, +0x16, +0x18 and +0x20 of `FUN_006317c6`): competence
/// and second rating, the way he works with a team, his contract years, a
/// byte the season end clears, his salary, a byte and a word a signing
/// clears, the years he asks, a word the new season clears, and the club
/// he is promised to (country, then its number at +0x30).
const COMPETENCE: usize = 0x04;
const SECOND_RATING: usize = 0x05;
const STYLE: usize = 0x06;
const YEARS: usize = 0x0c;
const SEASON_BYTE: usize = 0x0d;
const SALARY: usize = 0x10;
const SIGNING_BYTE: usize = 0x14;
const YEARS_ASKED: usize = 0x15;
const SIGNING_WORD: usize = 0x16;
const ASKED_WORD: usize = 0x18;
const PROMISED: usize = 0x2e;
const PROMISED_NUMBER: usize = 0x30;

/// A country's list of managers holds fifty; past them every free man
/// goes to the market (`FUN_0040a31f`).
const LIST_MOST: usize = 0x32;
/// The tries a pick makes (`FUN_0040a569`, `FUN_0040a70f`).
const TRIES: usize = 5;
/// The season's end looks twice, the second time over the band walked
/// anew (`FUN_0040917b`); the new season twice (`FUN_0065e659`).
const ROUNDS: usize = 2;
/// A signing's years: one to three (`FUN_006fe181`).
const CONTRACT_DIE: u32 = 3;
/// The posts as `FUN_006fe0b1` names them, also the staff's index.
const TRAINER: i16 = 1;
const MANAGER: i16 = 2;
/// A club with neither looks for one man to be both by a draw of a
/// hundred under five, under ninety in the country 16 (`FUN_006c20f6`).
const ONE_MAN_DIE: u32 = 100;
const ONE_MAN_UNDER: u32 = 5;
const ONE_MAN_COUNTRY: u8 = 0x10;
const ONE_MAN_COUNTRY_UNDER: u32 = 90;
/// The human signed to come as trainer, as manager: minus his number
/// (the club object's +0x8c, +0x8e).
const ENGAGED_TRAINER: usize = 0xae;
const ENGAGED_MANAGER: usize = 0xb0;
/// The classes and the rating that splits them (`FUN_0040a8b2`).
const SMALL_CLASS: i8 = 3;
const BIG_CLASS: i8 = 7;
const GOOD: i8 = 7;
const BEST: i16 = 15;
/// What a new trainer does to the team (`FUN_00714519`).
const MOST: i32 = 200;
const RESPECT_GAIN: i32 = 3;

type Club = (u16, u16);

/// The season's end: in each played country the band walked for the
/// market and the list of managers, then every computer club without a
/// trainer or a manager looks for them (`FUN_0040925d`). The ticker of
/// jobs names the men who take a post it lists.
pub fn close_season(records: &mut Records, notes: &mut Vec<JobNote>, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        walk_band(records, country, random);
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            look_at_season_end(records, (country, number), notes, random);
        }
    }
}

/// The new season's hiring (`FUN_0065e659`): the years every man of the
/// played bands asks and the word beside them at nought
/// (`FUN_00409130`), then twice the co-trainers' markets made anew
/// ([`crate::staff_market::build_co_markets`]) and every club of the
/// played countries looking for the posts it has empty, but a club a
/// manager has a talk booked with (`FUN_006c26e5`). The ticker of jobs is
/// not at hand here; the season's end has named its men.
pub fn open_season(records: &mut Records, random: &mut Random) {
    let countries = crate::opponent::played_nations(records);
    for &country in &countries {
        let (first, past) = band(records, country);
        for id in first.max(1)..past.min(CO_LAST + 1) {
            edit(records, CO_POOL, id, |b| {
                b[YEARS_ASKED] = 0;
                b[ASKED_WORD..ASKED_WORD + 2].fill(0);
            });
        }
    }
    let mut notes = Vec::new();
    for _ in 0..ROUNDS {
        crate::staff_market::build_co_markets(records, random);
        look_everywhere(records, &mut notes, random);
    }
}

/// The week's start past the season's first half week (`FUN_006da3a9`'s
/// state 1 under `DAT_00b5cbd2 != 0`, `FUN_00751194` → `FUN_0040a2d4`):
/// the game's country's band walked, then each further country's — the
/// free men for the co-trainers' market asking terms and entered in it as
/// it stands, the managers' list made anew. The clubs' weekly look at
/// their staff behind it (`FUN_007511fa`, `FUN_00751270` →
/// `FUN_0075133e`) is [`crate::staff_look::week_start`].
pub fn week_start(records: &mut Records, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        walk_band(records, country, random);
    }
}

/// The week's turn (`FUN_006da3a9` case 2, and case 0xc in the weeks past
/// the season's last, behind the careers ended by `FUN_006c5190`, the
/// game not ending): every club of the played countries looks for the
/// posts it has empty, but a club a manager has a talk booked with
/// (`FUN_006c26e5`). A club its human has left takes its trainer and its
/// manager here, from the markets as they stand, and the ticker's entry
/// for it names them, the manager last (`FUN_005df904`). Before it the
/// original runs `FUN_006fd099`, `FUN_006c2892` and `FUN_006c2c98`, after
/// it `FUN_006d2cc3`, none of them built here.
pub fn week(records: &mut Records, notes: &mut Vec<JobNote>, random: &mut Random) {
    look_everywhere(records, notes, random);
}

/// `FUN_006c26e5`: the game's country (`DAT_00b5cbb0`) and the others
/// played (`DAT_00b5cbb4`), each club in its order (`FUN_006c2730`).
fn look_everywhere(records: &mut Records, notes: &mut Vec<JobNote>, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            look_at_new_season(records, (country, number), notes, random);
        }
    }
}

fn band(records: &Records, country: u16) -> (i16, i16) {
    let band = usize::from(records.countries.cup_system(usize::from(country)));
    (records.countries.get::<i16>(CO_FIRST + 2 * band), records.countries.get::<i16>(CO_PAST + 2 * band))
}

fn slot(records: &Records, country: u16) -> u8 {
    records.countries.slot(usize::from(country))
}

/// `FUN_0040a31f`'s walk of a country's band: of the free men no club is
/// promised, the first fifty whose second rating is not below their
/// competence for the managers' list, every other for the market.
fn sort_band(records: &Records, country: u16) -> (Vec<(i16, i16)>, Vec<i16>) {
    let (first, past) = band(records, country);
    let (mut market, mut list) = (Vec::new(), Vec::new());
    for id in first.max(1)..past.min(CO_LAST + 1) {
        let Some(b) = records.block(&format!("{CO_POOL}[{id}]")) else { continue };
        if b[YEARS] != 0 || b[PROMISED] != 0 {
            continue;
        }
        let (comp, second) = (b[COMPETENCE] as i8, b[SECOND_RATING] as i8);
        if second < comp || list.len() >= LIST_MOST {
            market.push((id, i16::from(comp)));
        } else {
            list.push(id);
        }
    }
    (market, list)
}

/// `FUN_0040a31f`: the country's managers' list made anew, and the men
/// for the market asking terms ([`ask_terms`]) and entered in its
/// co-trainers' market as it stands.
fn walk_band(records: &mut Records, country: u16, random: &mut Random) {
    let (men, list) = sort_band(records, country);
    let name = market_name(CO_MARKET, records, country);
    let mut market = read_market(records, &name);
    for (id, comp) in men {
        edit(records, CO_POOL, id, |b| ask_terms(b, random));
        enter(&mut market, id, comp, random);
    }
    write_market(records, &name, &market);
    records.manager_lists.insert(slot(records, country), list);
}

/// `FUN_0040917b`: a club without humans, short of its trainer or its
/// manager, looks twice, the second time over its band walked anew.
fn look_at_season_end(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, random: &mut Random) {
    if records.team(club.0, club.1).is_none_or(|t| t.humans() != [0, 0]) {
        return;
    }
    for round in 0..ROUNDS {
        let Some(team) = records.team(club.0, club.1) else { return };
        let staff = team.staff();
        if staff[0] != 0 || staff[1] != 0 && staff[2] != 0 {
            break;
        }
        if round == 1 {
            walk_band(records, club.0, random);
        }
        fill(records, club, staff[1] != 0, staff[2] != 0, notes, random);
    }
}

/// `FUN_006c2774`: a club looks for the posts neither a human nor a man
/// of its staff holds.
fn look_at_new_season(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, random: &mut Random) {
    if crate::contract::club_in_talks(records, (club.0 as u8, club.1 as i16)) {
        return;
    }
    let Some(team) = records.team(club.0, club.1) else { return };
    let (staff, humans) = (team.staff(), team.humans());
    let trainer = humans[0] != 0 || staff[1] != 0 || staff[0] != 0;
    let manager = humans[1] != 0 || staff[2] != 0 || staff[0] != 0;
    fill(records, club, trainer, manager, notes, random);
}

/// `FUN_006c265c`: with neither post held both are looked for
/// (`FUN_006c20f6`); then the trainer's post if still empty
/// (`FUN_006c240c`), then the manager's (`FUN_006c2534`).
fn fill(records: &mut Records, club: Club, trainer: bool, manager: bool, notes: &mut Vec<JobNote>, random: &mut Random) {
    if !trainer && !manager {
        look_for_both(records, club, notes, random);
    }
    for (post, engaged) in [(TRAINER, ENGAGED_TRAINER), (MANAGER, ENGAGED_MANAGER)] {
        let Some(team) = records.team(club.0, club.1) else { return };
        let (staff, humans) = (team.staff(), team.humans());
        let k = post as usize;
        if humans[k - 1] == 0 && staff[k] == 0 && staff[0] == 0 && team.get::<i16>(engaged) >= 0 {
            hire(records, club, post, notes, random);
        }
    }
}

/// `FUN_006c20f6`: a club without trainer and manager — no human signed
/// for both — looks by a draw for one man to be both and finds none
/// (`FUN_006c2228`), or else for its trainer and its manager.
fn look_for_both(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (trainer, manager) = (team.get::<i16>(ENGAGED_TRAINER), team.get::<i16>(ENGAGED_MANAGER));
    if manager < 0 && manager == trainer {
        return;
    }
    let country = team.country();
    let r = random.below(ONE_MAN_DIE);
    if country == ONE_MAN_COUNTRY && r < ONE_MAN_COUNTRY_UNDER || r < ONE_MAN_UNDER {
        return;
    }
    hire(records, club, TRAINER, notes, random);
    hire(records, club, MANAGER, notes, random);
}

/// `FUN_0040a8b2`: a club under class 3 takes a man below seven, one
/// under class 7 a man of seven and more, a bigger class anyone.
fn fits(rating: i8, class: i8) -> bool {
    if class < SMALL_CLASS {
        rating < GOOD
    } else if class < BIG_CLASS {
        rating >= GOOD
    } else {
        true
    }
}

/// `FUN_006c22ea`, `FUN_006c2289`: the pick for the post, signed if any.
fn hire(records: &mut Records, club: Club, post: i16, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let class = team.class() as i8;
    let id = match post {
        TRAINER => pick_trainer(records, club.0, class, random),
        _ => pick_manager(records, club.0, class, random),
    };
    if id != 0 {
        sign(records, club, id, post, notes, random);
    }
}

/// `FUN_0040a569`: five picks of the country's co-trainers' market by the
/// competences the class prefers — under 3 up to seven, under 7 from
/// seven, beyond any — for a free man whose competence fits it.
pub(crate) fn pick_trainer(records: &Records, country: u16, class: i8, random: &mut Random) -> i16 {
    let market = read_market(records, &market_name(CO_MARKET, records, country));
    let (least, most) = if class >= BIG_CLASS {
        (0, BEST)
    } else if class < SMALL_CLASS {
        (0, i16::from(GOOD))
    } else {
        (i16::from(GOOD), BEST)
    };
    for _ in 0..TRIES {
        let id = pick(&market, least, most, random);
        if id != 0
            && let Some(b) = records.block(&format!("{CO_POOL}[{id}]"))
            && b[YEARS] == 0
            && fits(b[COMPETENCE] as i8, class)
        {
            return id;
        }
    }
    0
}

/// `FUN_0040a70f`: five draws of the country's managers' list for a free
/// man whose second rating fits the class. A list the season's end did
/// not make stands as the band does now, as the original's weekly walk
/// (`FUN_0040a2d4`) would have left it.
pub(crate) fn pick_manager(records: &Records, country: u16, class: i8, random: &mut Random) -> i16 {
    let fresh;
    let list = match records.manager_lists.get(&slot(records, country)) {
        Some(list) => list,
        None => {
            fresh = sort_band(records, country).1;
            &fresh
        }
    };
    if list.is_empty() {
        return 0;
    }
    for _ in 0..TRIES {
        let id = list[random.below(list.len() as u32) as usize];
        if let Some(b) = records.block(&format!("{CO_POOL}[{id}]"))
            && b[YEARS] == 0
            && fits(b[SECOND_RATING] as i8, class)
        {
            return id;
        }
    }
    0
}

/// The signing: the post his, the manager-trainer's empty, a trainer
/// settling in with the team ([`settle_in`]), the signing's byte and word
/// and the season's byte at nought (`FUN_006fe0b1`); then one to three
/// years at a salary by his competence, a manager's by his second rating
/// — promised to this club, the promise kept; to another, a year only
/// (`FUN_006fe181`). The ticker's entries for the club name him where
/// they list his post and are told where not (`FUN_005df904`).
fn sign(records: &mut Records, club: Club, id: i16, post: i16, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(b) = records.block(&format!("{CO_POOL}[{id}]")) else { return };
    let (comp, second, style) = (b[COMPETENCE] as i8, b[SECOND_RATING] as i8, b[STYLE]);
    let Some(team) = records.team_mut(club.0, club.1) else { return };
    let mut staff = team.staff();
    staff[0] = 0;
    staff[post as usize] = id as u16;
    team.set_staff(staff);
    if post == TRAINER {
        settle_in(team, style);
    }
    edit(records, CO_POOL, id, |b| {
        b[SIGNING_BYTE] = 0;
        b[SIGNING_WORD..SIGNING_WORD + 2].fill(0);
        b[SEASON_BYTE] = 0;
    });
    edit(records, CO_POOL, id, |b| {
        b[YEARS] = random.below(CONTRACT_DIE) as u8 + 1;
        let salary = match post {
            TRAINER => trainer_pay(comp, random),
            _ => manager_pay(second, random),
        };
        b[SALARY..SALARY + 4].copy_from_slice(&salary.to_le_bytes());
        if b[PROMISED] != 0 {
            let number = i16::from_le_bytes([b[PROMISED_NUMBER], b[PROMISED_NUMBER + 1]]);
            if u16::from(b[PROMISED]) == club.0 && number == club.1 as i16 {
                b[PROMISED] = 0;
                b[PROMISED_NUMBER..PROMISED_NUMBER + 2].fill(0);
            } else {
                b[YEARS] = 1;
            }
        }
    });
    for note in notes.iter_mut().filter(|n| n.club == (club.0 as u8, club.1)) {
        if note.kind & post == 0 {
            note.told = true;
        } else {
            note.first = id;
            note.live = true;
        }
    }
}

/// `FUN_00714519`: a new trainer moves the team's will (team +0x95a) up
/// twenty as his way is 2, fifteen as it is 4, else one, within ±200;
/// its mood (within 0 and 200) toward 240 by a quarter as his way is 1,
/// toward 180 as it is 0, a quarter down as it is 4, else ten down; its
/// respect three up, within 0 and 200. (A human club's mood shown anew,
/// `FUN_00771701`, is not built.)
fn settle_in(team: &mut Team, style: u8) {
    let will = match style {
        2 => 20,
        4 => 15,
        _ => 1,
    };
    team.set_will_to_win((i32::from(team.will_to_win()) + will).clamp(-MOST, MOST) as i16);
    let mood = i32::from(team.mood());
    let by = match style {
        1 => 0x3c - (mood >> 2),
        0 => 0x2d - (mood >> 2),
        4 => -(mood / 4),
        _ => -10,
    };
    team.set_mood((mood + by).clamp(0, MOST) as u8);
    team.set_respect((i32::from(team.respect()) + RESPECT_GAIN).clamp(0, MOST) as i16);
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    fn saves() -> Option<(std::path::PathBuf, std::path::PathBuf)> {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("SeasonEnd364.an3").exists() || !keeps.join("NewSeason000.an3").exists() {
            eprintln!("no SeasonEnd364 or NewSeason000 among the saves");
            return None;
        }
        Some((dir, keeps))
    }

    fn read(keeps: &std::path::Path, name: &str) -> Records {
        Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap()
    }

    fn block(r: &Records, id: u16) -> &[u8] {
        r.block(&format!("{CO_POOL}[{id}]")).unwrap()
    }

    /// The staff's turn from SeasonEnd364 as the original's NewSeason000
    /// has it: every computer club of the played countries with a trainer
    /// and a manager, none a manager-trainer, no man at two posts; each
    /// man new at his post signed for one to three years at a salary, the
    /// signing's bytes at nought, his competence (a trainer's) or second
    /// rating (a manager's) fitting the club's class of the season gone or
    /// the new one, a manager's second rating not below his competence.
    /// The played bands keep as many men free as the original's, those
    /// worth a post within five of its count.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_computer_clubs_fill_their_posts_as_the_original() {
        let Some((dir, keeps)) = saves() else { return };
        let data = crate::data::Data::load(&dir).unwrap();
        let (before, theirs, mut ours) =
            (read(&keeps, "SeasonEnd364.an3"), read(&keeps, "NewSeason000.an3"), read(&keeps, "SeasonEnd364.an3"));
        let mut random = Random::new(3);
        crate::season::close_goals(&mut ours, &data.rules);
        crate::rollover::close_played(&mut ours, &mut random);
        crate::settlement::close_managers(&mut ours, &mut random);
        crate::staff_aging::close_season(&mut ours, &mut random);
        close_season(&mut ours, &mut Vec::new(), &mut random);
        crate::settlement::open_season(&mut ours, &mut random);
        crate::staff_market::hire_proposed(&mut ours);
        let mut counts = Vec::new();
        for (k, r) in [&theirs, &ours].into_iter().enumerate() {
            let (mut held, mut hired) = (std::collections::HashSet::new(), 0);
            for country in crate::opponent::played_nations(&before) {
                for number in 0..before.countries.team_count(usize::from(country)).max(0) as u16 {
                    let (old, new) = (before.team(country, number).unwrap(), r.team(country, number).unwrap());
                    if new.humans() != [0, 0] {
                        continue;
                    }
                    let staff = new.staff();
                    assert!(staff[0] == 0 && staff[1] != 0 && staff[2] != 0, "{k}: {country}/{number} {staff:?}");
                    for post in 1..3 {
                        let id = staff[post];
                        assert!(held.insert(id), "{k}: {id} twice");
                        if id == old.staff()[post] {
                            continue;
                        }
                        hired += 1;
                        let b = block(r, id);
                        let (comp, second) = (b[COMPETENCE] as i8, b[SECOND_RATING] as i8);
                        assert!((1..=3).contains(&b[YEARS]), "{k}: {id}'s years");
                        assert_ne!(b[SALARY..SALARY + 4], [0; 4], "{k}: {id}'s salary");
                        assert_eq!((b[SEASON_BYTE], b[SIGNING_BYTE], &b[SIGNING_WORD..SIGNING_WORD + 2]), (0, 0, &[0, 0][..]));
                        let rating = if post == 1 { comp } else { second };
                        let classes = [old.class() as i8, new.class() as i8];
                        assert!(classes.iter().any(|&c| fits(rating, c)), "{k}: {id} at {comp}/{second} for {classes:?}");
                        assert!(post == 1 || second >= comp, "{k}: manager {id} at {comp}/{second}");
                    }
                }
            }
            let (mut free, mut worth) = (0, 0);
            for id in 1..930 {
                let b = block(r, id);
                let (comp, second) = (b[COMPETENCE] as i8, b[SECOND_RATING] as i8);
                if b[YEARS] == 0 {
                    free += 1;
                    worth += i32::from(i32::from(second) + 4 < i32::from(comp) || second < 2);
                }
            }
            assert!(hired > 30, "{k}: {hired} hired");
            counts.push((free, worth));
        }
        assert_eq!(counts[0].0, counts[1].0, "free men {counts:?}");
        assert!((counts[0].1 - counts[1].1).abs() <= 5, "worth a post {counts:?}");
    }

    /// A club whose trainer has gone at the season's end takes one of its
    /// market who fits its class, signed for one to three years; the team
    /// gains three of respect, and the ticker's entry for the club's job
    /// names him.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_club_without_its_trainer_signs_one_and_the_ticker_names_him() {
        let Some((_, keeps)) = saves() else { return };
        let mut r = read(&keeps, "SeasonEnd364.an3");
        let (country, number) = (14, 1);
        let team = r.team_mut(country, number).unwrap();
        let (old, respect, class) = (team.staff()[1], team.respect(), team.class() as i8);
        team.set_staff([0, 0, team.staff()[2]]);
        edit(&mut r, CO_POOL, old as i16, |b| b[YEARS] = 0);
        let mut notes = vec![JobNote { kind: 3, club: (country as u8, number), ..JobNote::default() }];
        close_season(&mut r, &mut notes, &mut Random::new(1));
        let team = r.team(country, number).unwrap();
        let id = team.staff()[1];
        assert!(id != 0 && id != old, "{id}");
        assert_eq!(team.respect(), respect + 3);
        let b = block(&r, id);
        assert!((1..=3).contains(&b[YEARS]));
        assert!(fits(b[COMPETENCE] as i8, class));
        assert_eq!((notes[0].first, notes[0].live), (id as i16, true));
    }

    /// The classes' men (`FUN_0040a8b2`): a small club one below seven, a
    /// middling one from seven, a big one anyone.
    /// The week's start on save A: each played country's co-trainers'
    /// market holds no man twice and at most thirty, the men it took free
    /// and promised to none, each of its band's free men past the
    /// managers' list asking years and a salary; the list holds at most
    /// fifty free men whose second rating is not below their competence.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_week_start_fills_the_co_trainers_markets() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept/A.an3");
        if !save.exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut ours = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let before: Vec<Vec<(i16, i16)>> = crate::opponent::played_nations(&ours)
            .into_iter()
            .map(|c| read_market(&ours, &market_name(CO_MARKET, &ours, c)))
            .collect();
        week_start(&mut ours, &mut Random::new(7));
        for (k, country) in crate::opponent::played_nations(&ours).into_iter().enumerate() {
            let market = read_market(&ours, &market_name(CO_MARKET, &ours, country));
            assert!(market.len() <= 30);
            let (first, past) = band(&ours, country);
            for (n, &(id, comp)) in market.iter().enumerate() {
                assert!(market[..n].iter().all(|&(other, _)| other != id), "{id} twice in {country}'s market");
                if before[k].contains(&(id, comp)) {
                    continue;
                }
                let b = block(&ours, id as u16);
                assert!((first..past).contains(&id) && b[YEARS] == 0 && b[PROMISED] == 0, "{id} in {country}'s market");
                assert_eq!(i16::from(b[COMPETENCE] as i8), comp);
                assert!(b[YEARS_ASKED] != 0 && b[SALARY..SALARY + 4] != [0; 4], "{id} asks no terms");
            }
            let list = &ours.manager_lists[&slot(&ours, country)];
            assert!(list.len() <= LIST_MOST);
            for &id in list {
                let b = block(&ours, id as u16);
                assert!(b[YEARS] == 0 && b[PROMISED] == 0 && b[SECOND_RATING] as i8 >= b[COMPETENCE] as i8);
            }
        }
    }

    #[test]
    fn a_class_takes_the_men_that_fit_it() {
        assert!(fits(6, 0) && !fits(7, 2));
        assert!(fits(7, 3) && !fits(6, 6) && fits(15, 6));
        assert!(fits(0, 7) && fits(15, 9));
    }
}
