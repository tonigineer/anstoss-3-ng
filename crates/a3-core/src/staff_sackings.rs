//! The week start's sackings (`FUN_00751d76` in `FUN_006da3a9`'s state 1
//! under `DAT_00b5cbd2 != 0`, behind the clubs' look at their staff and
//! the shareholders' vote, [`crate::stock::vote`]): every club of the game's
//! country, then of each further played country, by number
//! (`FUN_00751cad`). A computer club lets its trainer go when the
//! shareholders voted against him with more than half, or when his job's
//! safety stands past three ([`crate::staff_look`]) and its country's
//! co-trainers' market holds a man for it (`FUN_00752188`); its manager
//! alike by the list of managers (`FUN_00752258`); a manager who is also
//! trainer by either vote or his job alone (`FUN_007520c9`). The post
//! stays empty until the week's turn fills it ([`crate::staff_hires::week`]).
//! Then the club's votes go back to nought.
//!
//! A human trainer in danger past three may hear his board stand by him
//! once, one week in ten while it spares him the crisis meeting
//! (`FUN_00751e8a`). A human voted out, or in danger past three with no
//! board to stand by him, is dismissed (`FUN_005e070a`, [`dismissed`]);
//! one spared whose word to leave (+0x1f4) stands says goodbye
//! ([`crate::career::goodbye`]). Either way he stands without a club.
//! The club notes the dismissal for the day's loop, which shows it in
//! the press conference `CEntlassung` ([`crate::goodbye`], dialog
//! [`crate::cycle::dialogs::DISMISSAL`]). Where the dismissal offered a
//! severance, the severance dialog `CAbfindungDialog`
//! ([`crate::cycle::dialogs::SEVERANCE`]) then asks its two rows: take
//! it ([`take_severance`]) or have the club go on paying his salary
//! ([`keep_salary`]). The offers of a running season to a clubless
//! human are not built.
//!
//! The man let go and the human dismissed put their row on the dismissed
//! list of `CGefaehrdeteJobs` ([`crate::jobs_at_risk`], `FUN_005df644`,
//! `FUN_005df566`).

use crate::career::{Farewell, JobNote, MOST_JOB_NOTES};
use crate::event_text::{Fill, Posted};
use crate::random::Random;
use crate::records::Records;
use crate::staff_market::CO_POOL;

/// A vote above this many percent sacks (club +0x90 the trainer's, +0x91
/// the manager's; [`crate::records::Team::votes`]); a job's safety past
/// this (the person's +0xf, the record's +0x2d) puts him at risk.
const VOTE_OVER: u8 = 0x32;
const JOB_OVER: u8 = 3;
/// The posts as `FUN_005e0541` takes them: the trainer, the manager, the
/// manager who is also trainer.
const TRAINER: i16 = 1;
const MANAGER: i16 = 2;
const BOTH: i16 = 3;
/// The persons `FUN_006317c6` copies.
const PERSON_LAST: u16 = 0x5db;
/// A person's fields, counted as [`crate::records::Person`] counts them
/// (the pool's +0x20 on): his contract's years, his salary, the years he
/// asks, his job's safety, the year he became a trainer and his
/// dismissals (`FUN_00408ee1`, `FUN_00408f37`).
const YEARS: usize = 0x2c;
const JOB: usize = 0x2d;
const SALARY: usize = 0x30;
const YEARS_ASKED: usize = 0x35;
const TRAINER_SINCE: usize = 0x46;
const DISMISSALS: usize = 0x48;
/// The club's staff costs (club +0x280), the managers' and the trainers'
/// share of them (+0x25c, +0x260), each as the team record keeps it.
const STAFF_COSTS: usize = 0x280 + crate::finances::CLUB_TO_TEAM;
const MANAGERS_COSTS: usize = 0x25c + crate::finances::CLUB_TO_TEAM;
const TRAINERS_COSTS: usize = 0x260 + crate::finances::CLUB_TO_TEAM;
/// A severance (`FUN_00622527`): an eighth of the salary for each month
/// left, a hundred to a hundred and twenty percent of it, a thousand at
/// least (`DAT_00a3b3e4`).
const SEVERANCE_EIGHTH: f64 = 8.0;
const SEVERANCE_DIE: u32 = 21;
const SEVERANCE_FROM: i64 = 100;
const SEVERANCE_LEAST: i32 = 1000;
/// A league's first trainer sacked this season (the league object's
/// +0x1a56, `FUN_00691a1b`, `FUN_00691a4b`), its matchdays in all and
/// played (G+2, G+0x16).
const LEAGUE_AT: &str = "0x1a09d48";
const FIRST_SACKED: usize = crate::opponent::LEAGUE_FIELDS + 0x1a06;
const MATCHDAYS: usize = crate::opponent::LEAGUE_FIELDS + 2;
const PLAYED: usize = crate::opponent::LEAGUE_FIELDS + 0x16;
/// The trainers sacked most often in a played country (the object
/// `0xaf85bc`, 0x354 a country by its slot, its list at +0x340 a
/// `CNormaleAngestelltenListe` over the data from +0x20): twenty rows of
/// 0x28 — the id, the name in thirty bytes, the dismissals, the years as
/// a trainer, the club's country byte and number ([`crate::statistics::sacked`]).
const SACKED_AT: &str = "0xaf85bc";
const SACKED_ROW: usize = 0x28;
const SACKED_ROWS: usize = 20;
/// The human's danger (the record's +0x25), the board's marks on him
/// (+0x19a, the object's +0xa4: 2 spares him the crisis meeting, 8 the
/// board has stood by its trainer) and the word of his leaving (+0x1f4,
/// the object's +0xbe).
const DANGER_AT: usize = 0x25;
const MARKS_AT: usize = 0x19a;
const SPARED: u8 = 2;
const STOOD_BY: u8 = 8;
/// The board stands by its trainer one week in ten, in one of four
/// speeches (`IDS_KEINE_ENTLASSUNG1` …, the game's texts 0x1197 to
/// 0x119a), posted as event 0x60 (`FUN_005f1dfa`), and the confidence
/// gains twenty-five (`FUN_0041857b`).
const STAND_BY_DIE: u32 = 10;
const SPEECHES: u32 = 4;
const SPEECH: u16 = 0x1197;
const SPEECH_EVENT: u16 = 0x60;
const STAND_BY_GAIN: i16 = 0x19;
/// The human's word to leave (+0x1f4, the object's +0xbe), marked with
/// these bits when he goes by it.
const WORD_AT: usize = 0x1f4;
const WORD_KEPT: i16 = 3;
/// What a dismissal costs the human (`FUN_005dff2f`): standing marks
/// (`FUN_006dd8af`, more with his club in the relegation places), nerves
/// (`FUN_006be818`) and popularity with the public and the fans
/// (`FUN_004184d4`).
const STANDING_LOST: i32 = 0x32;
const STANDING_LOST_GOING_DOWN: i32 = 0x50;
const NERVES_LOST: i16 = 15;
const POPULARITY_LOST: [i8; 3] = [-8, -4, 0];
/// The players who would follow their trainer (the global block at
/// 0x1c53cc8): a count and fifty pairs of the human's number and a
/// player's id, the oldest dropped for a new one (`FUN_0076425b`). A
/// player who thinks him a great trainer (the record's +0x1b0 bit
/// 0x80000, the object's +0x20) goes in (`FUN_007644a6`).
const FOLLOWERS_AT: &str = "0x1c53cc8";
const FOLLOWERS: usize = 50;
const GREAT_TRAINER: u32 = 0x80000;

type Club = (u16, u16);

/// The week start's sackings ([`self`]): the game's country's clubs, then
/// each further played country's, all by number. The ticker of jobs gets
/// an entry for each man let go; the board's word for a human trainer it
/// stands by goes into `posted`. The slots of the humans who left their
/// clubs, in that order.
pub fn week_start(records: &mut Records, f: &mut Farewell, posted: &mut Vec<Posted>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) -> Vec<usize> {
    let mut left = Vec::new();
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            look(records, (country, number), f, posted, risks, random, &mut left);
        }
    }
    left
}

/// `FUN_00751cad` on one club.
fn look(records: &mut Records, club: Club, f: &mut Farewell, posted: &mut Vec<Posted>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random, left: &mut Vec<usize>) {
    let Some(team) = records.team(club.0, club.1) else { return };
    match usize::from(team.humans()[0]).checked_sub(1) {
        None if team.staff()[1] != 0 => computer_trainer(records, club, f.notes, risks, random),
        None => {}
        Some(slot) => {
            if human_trainer(records, club, slot, f, posted, risks, random) {
                left.push(slot);
            }
        }
    }
    let Some(team) = records.team(club.0, club.1) else { return };
    let [boss, _, manager] = team.staff();
    match usize::from(team.humans()[1]).checked_sub(1) {
        None if manager != 0 => computer_manager(records, club, f.notes, risks, random),
        None if boss != 0 => manager_trainer(records, club, f.notes, risks, random),
        None => {}
        Some(slot) => {
            if human_manager(records, club, slot, f, risks, random) {
                left.push(slot);
            }
        }
    }
    if let Some(team) = records.team_mut(club.0, club.1) {
        team.set_votes([0, 0]);
    }
}

/// A person's job's safety (`FUN_006317c6`'s +0xf).
fn job(records: &Records, id: u16) -> u8 {
    records.persons.get(usize::from(id)).filter(|_| (1..=PERSON_LAST).contains(&id)).map_or(0, |p| p.get(JOB))
}

/// `FUN_00752188`: the vote, or his job at risk with a man on the
/// market for the club's class (`FUN_0040a569`, drawn only then).
fn computer_trainer(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (id, vote, class) = (team.staff()[1], team.votes()[0], team.class() as i8);
    let risk = job(records, id) > JOB_OVER;
    if !(vote > VOTE_OVER || id == 0 || risk) {
        return;
    }
    let pick = crate::staff_hires::pick_trainer(records, club.0, class, random);
    if vote > VOTE_OVER || id != 0 && risk && pick > 0 {
        first_sacked(records, club, id as i16);
        release(records, club, TRAINER, notes, risks, random);
    }
}

/// `FUN_00752258`: as the trainer, by the manager's vote and the list of
/// managers (`FUN_0040a70f`).
fn computer_manager(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (id, vote, class) = (team.staff()[2], team.votes()[1], team.class() as i8);
    let risk = job(records, id) > JOB_OVER;
    if !(vote > VOTE_OVER || id == 0 || risk) {
        return;
    }
    let pick = crate::staff_hires::pick_manager(records, club.0, class, random);
    if vote > VOTE_OVER || id != 0 && risk && pick > 0 {
        release(records, club, MANAGER, notes, risks, random);
    }
}

/// `FUN_007520c9`: either vote or his job at risk, no new man asked.
fn manager_trainer(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (id, [trainer_vote, manager_vote]) = (team.staff()[0], team.votes());
    if trainer_vote > VOTE_OVER || manager_vote > VOTE_OVER || job(records, id) > JOB_OVER {
        first_sacked(records, club, id as i16);
        release(records, club, BOTH, notes, risks, random);
    }
}

/// `FUN_005e0541`: the post let go. A trainer's post empty hands a
/// manager-trainer the manager's alone, a manager's empty hands him the
/// trainer's; the post of both lets all three go. The trainer's goes with
/// the league's first sacked asked for the club's human trainer's number,
/// as the original passes it (club +0x8a, nought for a computer club).
fn release(records: &mut Records, club: Club, post: i16, notes: &mut Vec<JobNote>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let ([boss, trainer, manager], human) = (team.staff(), team.humans()[0]);
    let mut staff = [boss, trainer, manager];
    match post {
        TRAINER if trainer == 0 => {
            if boss != 0 {
                first_sacked(records, club, boss as i16);
                staff = [0, 0, boss];
            }
        }
        TRAINER => {
            first_sacked(records, club, i16::from(human));
            let_go(records, club, trainer, TRAINER, notes, risks, random);
            staff[1] = 0;
        }
        MANAGER if manager == 0 => {
            if boss != 0 {
                staff = [0, boss, 0];
            }
        }
        MANAGER => {
            let_go(records, club, manager, MANAGER, notes, risks, random);
            staff[2] = 0;
        }
        _ => {
            if trainer != 0 {
                first_sacked(records, club, trainer as i16);
                let_go(records, club, trainer, TRAINER, notes, risks, random);
            }
            if manager != 0 {
                let_go(records, club, manager, MANAGER, notes, risks, random);
            }
            if boss != 0 {
                first_sacked(records, club, boss as i16);
                let_go(records, club, boss, BOTH, notes, risks, random);
            }
            staff = [0, 0, 0];
        }
    }
    if let Some(team) = records.team_mut(club.0, club.1) {
        team.set_staff(staff);
    }
}

/// `FUN_005e0367`: in a played country, a club of one of its leagues
/// whose season still runs names the league's first trainer sacked, if
/// it has none yet.
fn first_sacked(records: &mut Records, club: Club, id: i16) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (country, level) = (team.country(), i16::from(team.level()));
    if id == 0 || !records.globals.played(i16::from(country)) || level > records.countries.leagues(usize::from(country)) {
        return;
    }
    let index = records.countries.first_league(usize::from(country)) + level;
    let Some(b) = records.block_mut(&format!("{LEAGUE_AT}[{index}]")) else { return };
    let word = |b: &[u8], at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    if word(b, PLAYED) < word(b, MATCHDAYS) && word(b, FIRST_SACKED) == 0 {
        if let Some(w) = b.get_mut(FIRST_SACKED..FIRST_SACKED + 2) {
            w.copy_from_slice(&id.to_le_bytes());
        }
    }
}

/// `FUN_005e0423`: the man let go is paid his severance into the club's
/// staff costs, its trainers' with the post's low bit, else its
/// managers'; his contract's years, the years he asks and his salary go
/// to nought, the ticker of jobs notes the club's post
/// (`FUN_005df851`), his dismissals count one more (`FUN_00408f08`) and,
/// in a played country, the list of the most sacked takes his row anew
/// (`FUN_007260ee`).
fn let_go(records: &mut Records, club: Club, id: u16, post: i16, notes: &mut Vec<JobNote>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(p) = records.persons.get(usize::from(id)).filter(|_| (1..=PERSON_LAST).contains(&id)) else { return };
    let (years, salary) = (p.get::<u8>(YEARS), p.get::<i32>(SALARY));
    let paid = severance(records, i16::from(years), salary, random);
    let Some(team) = records.team_mut(club.0, club.1) else { return };
    team.put::<i32>(STAFF_COSTS, team.get::<i32>(STAFF_COSTS).wrapping_add(paid));
    let share = if post & 1 == 0 { MANAGERS_COSTS } else { TRAINERS_COSTS };
    team.put::<i32>(share, team.get::<i32>(share).wrapping_add(paid));
    let country = team.country();
    rewrite(records, id, |p| {
        p.put::<u8>(YEARS, 0);
        p.put::<u8>(YEARS_ASKED, 0);
        p.put::<i32>(SALARY, 0);
        p.put::<i16>(DISMISSALS, p.get::<i16>(DISMISSALS).wrapping_add(1));
    });
    if notes.len() < MOST_JOB_NOTES {
        notes.push(JobNote { first: 0, second: id as i16, kind: post, club: (country, club.1), told: false, live: false });
    }
    if let (Some(p), Some(t)) = (
        records.persons.get(usize::from(id)).filter(|_| (1..=PERSON_LAST).contains(&id)),
        records.team(club.0, club.1),
    ) {
        crate::jobs_at_risk::add_person(risks, crate::jobs_at_risk::DISMISSED_MOST, id, p.competence() as u8, p.get::<u8>(0x25), post, (country, club.1), t.table_place());
    }
    if records.globals.played(i16::from(country)) {
        enter_sacked(records, club, id);
    }
}

/// `FUN_00622527`: the months his contract has left — the season's rest
/// by the month (`DAT_0089e220`, `_DAT_00b5cbdc`) and twelve for each
/// further year, one without years — times an eighth of his salary, in
/// single precision; times a hundred to a hundred and twenty percent, a
/// twelfth of that cut to whole (`ftol`).
fn severance(records: &Records, years: i16, salary: i32, random: &mut Random) -> i32 {
    let month = records.globals.get::<i16>(crate::settlement::MONTH_AT);
    let months = match years {
        0 => 1,
        y => {
            let left = usize::try_from(month).ok().and_then(|m| crate::settlement::MONTHS_LEFT.get(m)).copied().unwrap_or(0);
            (i32::from(y) - 1) * 12 + left
        }
    };
    let part = (f64::from(salary) / SEVERANCE_EIGHTH * f64::from(months)) as f32;
    let share = i64::from(random.below(SEVERANCE_DIE)) + SEVERANCE_FROM;
    crate::tickets::ftol(share as f64 * f64::from(part) / 100.0 / 12.0).max(SEVERANCE_LEAST)
}

/// The rows of the severance dialog, as its answer comes back: 0 lets
/// the club go on paying, 1 takes the severance (`CAbfindungDialog`'s
/// chosen row, 1 the one it sends to `FUN_006225c1`).
pub const KEEP: usize = 0;
pub const TAKE: usize = 1;
/// The flag a clubless contract runs under, the club that goes on
/// paying it with its number, and the posts he held there (the manager
/// record's +0x156, +0x158 and +0x15a; [`crate::career`]'s turn counts
/// those years down while the flag stands).
const CLUBLESS: usize = 0x156;
const PAID_BY: usize = 0x158;
const PAID_POSTS: usize = 0x15a;
/// The managers' line of the club's season plan, club +0x154, which the
/// clearing re-plans ([`crate::settlement`]'s staff plan).
const PLAN_MANAGERS: usize = 0x154 + crate::finances::CLUB_TO_TEAM;

/// The severance dialog's taking row (`FUN_006225c1`, the posts' kind 3
/// hard in the click): the money goes to the man's own, to the club's
/// staff costs and to the managers' line of its season plan alike, and
/// the clubless flag goes back to nought — no further salary.
pub fn take_severance(records: &mut Records, slot: usize, club: (u8, u16), money: i32) {
    if let Some(m) = records.managers.get_mut(slot) {
        m.set_cash(m.cash().wrapping_add(money));
        m.put(CLUBLESS, 0u8);
    }
    let Some(team) = records.team_mut(u16::from(club.0), club.1) else { return };
    team.put::<i32>(STAFF_COSTS, team.get::<i32>(STAFF_COSTS).wrapping_add(money));
    team.put::<i32>(PLAN_MANAGERS, team.get::<i32>(PLAN_MANAGERS).wrapping_add(money));
}

/// The severance dialog's paying row (`FUN_00622639`): he holds no post,
/// but the flag a clubless contract runs under stands at the club's
/// country, with its number and the kind 3 hard in the click; its years
/// are counted down as he stays clubless ([`crate::career`]).
pub fn keep_salary(records: &mut Records, slot: usize, club: (u8, u16)) {
    let Some(m) = records.managers.get_mut(slot) else { return };
    m.put::<u8>(CLUBLESS, club.0);
    m.put::<u16>(PAID_BY, club.1);
    m.put::<u16>(PAID_POSTS, 3);
}

/// The man's record changed in both copies the replica keeps: the pool's
/// block as the save holds it and the person parsed from it, the latter
/// the one the week's rules write.
fn rewrite(records: &mut Records, id: u16, f: impl FnOnce(&mut crate::records::Person)) {
    let Some(p) = records.persons.get_mut(usize::from(id)) else { return };
    f(p);
    let bytes = p.bytes().to_vec();
    if let Some(b) = records.block_mut(&format!("{CO_POOL}[{id}]")) {
        let n = b.len().min(bytes.len());
        b[..n].copy_from_slice(&bytes[..n]);
    }
}

/// `FUN_007260ee`: his row — id, name, dismissals, his years as a trainer
/// counted from the season's year on (`DAT_00b5cbca` + 1), the club —
/// into the country's list of the most sacked, by the dismissals
/// (`FUN_007260a1`).
fn enter_sacked(records: &mut Records, club: Club, id: u16) {
    let Some(p) = records.persons.get(usize::from(id)) else { return };
    let mut row = [0u8; SACKED_ROW];
    row[..2].copy_from_slice(&id.to_le_bytes());
    crate::honours::put_short_name(records, id, &mut row[2..0x20]);
    let since = (records.globals.start_year() as i16).wrapping_add(1).wrapping_sub(p.get::<i16>(TRAINER_SINCE));
    row[0x20..0x22].copy_from_slice(&p.get::<i16>(DISMISSALS).to_le_bytes());
    row[0x22..0x24].copy_from_slice(&since.to_le_bytes());
    enter_sacked_row(records, club, row);
}

/// `FUN_0072616c`: the human's row — his number negated, "Surname, F"
/// (`"%s, %c"`), the dismissals of his career (the career record's
/// +0x1ba) and his years as a trainer (+0x124, the object's +0x38) —
/// into the list of the most sacked of his club's country.
fn enter_sacked_human(records: &mut Records, club: Club, slot: usize) {
    let (Some(m), Some(car)) = (records.managers.get(slot), records.career(slot)) else { return };
    let mut row = [0u8; SACKED_ROW];
    row[..2].copy_from_slice(&(-(slot as i16 + 1)).to_le_bytes());
    let initial = m.first_name().chars().next().map(String::from).unwrap_or_default();
    crate::records::put_text(&mut row[2..0x20], &format!("{}, {initial}", m.last_name()));
    row[0x20..0x22].copy_from_slice(&car[CAREER_DISMISSED..CAREER_DISMISSED + 2]);
    row[0x22..0x24].copy_from_slice(&m.trainer_years().to_le_bytes());
    enter_sacked_row(records, club, row);
}

/// The career record's count of dismissals ([`crate::career::left_club`]).
const CAREER_DISMISSED: usize = 0x1ba;

/// A row with its club (country byte at +0x24, number at +0x26) into the
/// club's country's list of the most sacked, by the dismissals
/// (`FUN_007260a1`, the list's +0xc).
fn enter_sacked_row(records: &mut Records, club: Club, mut row: [u8; SACKED_ROW]) {
    row[0x24] = club.0 as u8;
    row[0x26..0x28].copy_from_slice(&club.1.to_le_bytes());
    let slot = records.countries.slot(usize::from(club.0));
    let Some(b) = records.block_mut(&format!("{SACKED_AT}[{slot}]")) else { return };
    let Some(b) = b.get_mut(..SACKED_ROWS * SACKED_ROW) else { return };
    let word = |r: &[u8]| i16::from_le_bytes([r[0x20], r[0x21]]);
    crate::honours::enter_ranked(b, &row, |a, b| word(a).cmp(&word(b)) as i32);
}

/// `FUN_00751e8a`: the vote against him above half sacks him; a danger
/// past three too, unless the board, sparing him the crisis meeting and
/// not having stood by him yet, stands by him this week. Whether he left
/// his club ([`leave`]).
fn human_trainer(records: &mut Records, club: Club, slot: usize, f: &mut Farewell, posted: &mut Vec<Posted>, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) -> bool {
    let Some(team) = records.team(club.0, club.1) else { return false };
    let vote = team.votes()[0];
    let Some(m) = records.managers.get(slot) else { return false };
    let (marks, danger) = (m.get::<u8>(MARKS_AT), m.get::<u8>(DANGER_AT));
    if danger > JOB_OVER
        && marks & SPARED != 0
        && marks & STOOD_BY == 0
        && random.below(STAND_BY_DIE) == 0
    {
        let text = SPEECH + random.below(SPEECHES) as u16;
        posted.push(Posted { club, code: SPEECH_EVENT, text, fill: Fill::GameNamed(0) });
        if let Some(m) = records.managers.get_mut(slot) {
            m.put::<u8>(MARKS_AT, marks | STOOD_BY);
        }
        crate::staff_look::move_confidence(records, slot, STAND_BY_GAIN);
        return false;
    }
    leave(records, club, slot, vote > VOTE_OVER || danger > JOB_OVER, f, risks, random)
}

/// `FUN_00752007`: the vote against him above half, or a danger past
/// three, sacks him. Whether he left his club ([`leave`]).
fn human_manager(records: &mut Records, club: Club, slot: usize, f: &mut Farewell, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) -> bool {
    let Some(team) = records.team(club.0, club.1) else { return false };
    let vote = team.votes()[1];
    let Some(m) = records.managers.get(slot) else { return false };
    let danger = m.get::<u8>(DANGER_AT);
    leave(records, club, slot, vote > VOTE_OVER || danger > JOB_OVER, f, risks, random)
}

/// The end of `FUN_00751e8a` and `FUN_00752007`: a human `sacked` is
/// dismissed (`FUN_005e070a(manager, club, 1)`: the league's first
/// sacked asked for his number negated, `FUN_005e0367`, then
/// [`dismissed`]); one spared whose word to leave stands marks it kept
/// and says goodbye (`FUN_006da1ac(manager, club, 1, 4, 1)`). Whether he
/// left.
fn leave(records: &mut Records, club: Club, slot: usize, sacked: bool, f: &mut Farewell, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) -> bool {
    if sacked {
        first_sacked(records, club, -(slot as i16 + 1));
        dismissed(records, f, slot, (club.0 as u8, club.1), 1, risks, random);
        return true;
    }
    let Some(m) = records.managers.get_mut(slot) else { return false };
    let word = m.get::<i16>(WORD_AT);
    if word == 0 {
        return false;
    }
    m.put::<i16>(WORD_AT, word | WORD_KEPT);
    crate::career::goodbye(records, f, slot, (club.0 as u8, club.1), 1);
    true
}

/// The human in `slot` dismissed by `club` (`FUN_005e0283(manager, club,
/// 3, shown)`), his posts the low two bits of his state (+0x22):
/// - the club notes the departure for reason 3, with his posts and the
///   severance his contract's years and fixed pay make (`FUN_00622527`
///   on the object's +0x66 and +0x50; `FUN_005dfec7`), for the dismissal
///   dialog to show;
/// - his last station closes for reason 3 ([`crate::career::left_club`]);
/// - it costs him 50 standing marks, 80 with the club in the relegation
///   places, and 15 of his nerves, and his playing self leaves the squad
///   (`FUN_005dff2f`, its `FUN_0070ddbf` as in
///   [`crate::career::leaving_costs`]);
/// - the players who think him a great trainer would follow him
///   ([`followers`]), and the club and its players are let go
///   ([`crate::career::release_club`]; `FUN_005dff60`);
/// - he counts one dismissal more (the object's +0x17cc), his popularity
///   with the public and the fans falls by 8 and 4 (0 to 100), his
///   contract ends ([`crate::career::end_contract`]'s rest) and the list
///   of the most sacked of the club's country takes his row
///   ([`enter_sacked_human`]; `FUN_005dffe7`);
/// - as manager, his club's deposits are dissolved (`FUN_005e0147`),
///   the table of the human clubs is rebuilt and the club goes on the
///   ticker of jobs (`FUN_005df799`).
pub fn dismissed(records: &mut Records, f: &mut Farewell, slot: usize, club: (u8, u16), shown: u16, risks: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(m) = records.managers.get(slot) else { return };
    let posts = m.status() & 3;
    let (years, pay) = (m.contract_years(), m.pay_fixed());
    let extra = severance(records, years, pay, random);
    f.notices.post(crate::goodbye::notice(records, slot, club, 3, i16::from(posts), shown, extra as u32));
    crate::career::left_club(records, slot, 3);
    let lost = if crate::career::going_down(records, club) { STANDING_LOST_GOING_DOWN } else { STANDING_LOST };
    if let Some(m) = records.managers.get_mut(slot) {
        m.set_standing_marks(m.standing_marks().wrapping_sub(lost));
        m.set_nerves((m.nerves() - NERVES_LOST).clamp(0, 100));
    }
    crate::career::player_manager_leaves(records, slot, club);
    followers(records, slot, club);
    crate::career::release_club(records, f.clubs, f.world, club);
    if let Some(m) = records.managers.get_mut(slot) {
        let mut popularity = m.popularity();
        for (p, by) in popularity.iter_mut().zip(POPULARITY_LOST) {
            *p = (*p as i8).wrapping_add(by).clamp(0, 100) as u8;
        }
        m.set_popularity(popularity);
    }
    crate::career::end_contract_counting(records, slot, Some(crate::career::DISMISSALS_AT));
    enter_sacked_human(records, (u16::from(club.0), club.1), slot);
    if posts & 2 != 0 {
        crate::career::dissolve_deposits(records, club);
    }
    crate::career::rebuild_human_clubs(records);
    crate::career::post_vacancy(f.notes, slot, club, 3);
    if let (Some(m), Some(t)) = (records.managers.get(slot), records.team(u16::from(club.0), club.1)) {
        crate::jobs_at_risk::add_manager(risks, crate::jobs_at_risk::DISMISSED_MOST, m, 3, club, t.table_place());
    }
}

/// `FUN_007644a6`: each player of the club's squad who thinks the human
/// in `slot` a great trainer goes on the list of those who would follow
/// him, unless he stands there for him already (`FUN_007641f7`).
fn followers(records: &mut Records, slot: usize, club: (u8, u16)) {
    let Some(team) = records.team(u16::from(club.0), club.1) else { return };
    let ids: Vec<u16> = team
        .players()
        .into_iter()
        .filter(|&id| records.player(id).is_some_and(|p| p.flags() & GREAT_TRAINER != 0))
        .collect();
    let number = (slot as i16 + 1).to_le_bytes();
    let Some(b) = records.block_mut(FOLLOWERS_AT) else { return };
    if b.len() < 2 + FOLLOWERS * 4 {
        return;
    }
    for id in ids {
        let pair = [number, (id as i16).to_le_bytes()].concat();
        let mut count = usize::try_from(i16::from_le_bytes([b[0], b[1]])).unwrap_or(0);
        if (0..count.min(FOLLOWERS)).any(|k| b[2 + 4 * k..6 + 4 * k] == pair[..]) {
            continue;
        }
        if count >= FOLLOWERS {
            b.copy_within(6..6 + (FOLLOWERS - 1) * 4, 2);
            count = FOLLOWERS - 1;
        }
        b[2 + 4 * count..6 + 4 * count].copy_from_slice(&pair);
        b[..2].copy_from_slice(&(count as i16 + 1).to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    const GERMANY: u16 = 14;

    fn save_a() -> Option<Records> {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept/A.an3");
        if !save.exists() {
            eprintln!("no A among the saves");
            return None;
        }
        Some(Records::from_save(Save::read(&save).unwrap()).unwrap())
    }

    fn data() -> crate::data::Data {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        crate::data::Data::load(&dir).unwrap()
    }

    /// Save A with nobody in danger and no votes, its human's word to
    /// leave not given: his slot and club.
    fn quiet(records: &mut Records) -> (usize, Club) {
        for country in crate::opponent::played_nations(records) {
            for n in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
                let Some(t) = records.team(country, n) else { continue };
                for id in t.staff().into_iter().filter(|&id| id != 0) {
                    rewrite(records, id, |p| p.put::<u8>(JOB, 0));
                }
                records.team_mut(country, n).unwrap().set_votes([0, 0]);
            }
        }
        let slot = records.globals.slots().iter().position(|&s| s > 0).unwrap();
        let m = &mut records.managers[slot];
        m.put::<u8>(DANGER_AT, 0);
        m.put::<i16>(WORD_AT, 0);
        (slot, (m.country(), m.team()))
    }

    /// Save A's human voted out by his shareholders is dismissed: he
    /// stands without a club and his club without him; the departure is
    /// noted for reason 3 with his posts and a severance; his career
    /// counts the dismissal, his record one more, his standing, nerves
    /// and popularity fall; the league names him its first sacked, the
    /// list of the most sacked takes "Surname, F", a player who thinks
    /// him a great trainer would follow him and the ticker of jobs notes
    /// the club come free.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_voted_out_human_is_dismissed_and_leaves_his_club() {
        let Some(mut records) = save_a() else { return };
        let (slot, club) = quiet(&mut records);
        let team = records.team(club.0, club.1).unwrap();
        let index = records.countries.first_league(usize::from(club.0)) + i16::from(team.level());
        let follower = team.players()[0];
        let p = records.player_mut(follower).unwrap();
        p.set_flags(p.flags() | GREAT_TRAINER);
        records.team_mut(club.0, club.1).unwrap().set_votes([60, 0]);
        let league = format!("{LEAGUE_AT}[{index}]");
        records.block_mut(&league).unwrap()[FIRST_SACKED..FIRST_SACKED + 2].fill(0);
        records.career_mut(slot).unwrap()[CAREER_DISMISSED..CAREER_DISMISSED + 2].copy_from_slice(&60i16.to_le_bytes());
        let down = crate::career::going_down(&records, (club.0 as u8, club.1));
        let m = &records.managers[slot];
        let (posts, standing, nerves, popularity) = (m.status() & 3, m.standing_marks(), m.nerves(), m.popularity());
        let counted = m.get::<u8>(crate::career::DISMISSALS_AT);
        let name = format!("{}, {}", m.last_name(), m.first_name().chars().next().unwrap());

        let (mut notes, mut posted) = (Vec::new(), Vec::new());
        let (data, mut clubs, mut notices) = (data(), Default::default(), crate::goodbye::Notices::default());
        let mut f = Farewell { clubs: &mut clubs, world: &data.world, notices: &mut notices, notes: &mut notes };
        let left = week_start(&mut records, &mut f, &mut posted, &mut Vec::new(), &mut Random::from_state(12345, 67890));

        assert_eq!(left, [slot]);
        let m = &records.managers[slot];
        assert_eq!((m.country(), m.team(), m.status()), (0, 0, 0));
        assert_eq!(records.team(club.0, club.1).unwrap().humans(), [0, 0]);
        assert_eq!(m.standing_marks(), standing - if down { 80 } else { 50 });
        assert_eq!(m.nerves(), (nerves - 15).max(0));
        assert_eq!(m.popularity(), [popularity[0].saturating_sub(8), popularity[1].saturating_sub(4), popularity[2]]);
        assert_eq!(m.get::<u8>(crate::career::DISMISSALS_AT), counted + 1);
        let car = records.career(slot).unwrap();
        assert_eq!(i16::from_le_bytes([car[CAREER_DISMISSED], car[CAREER_DISMISSED + 1]]), 61);
        let due = notices.due(i16::MAX);
        assert_eq!(due.len(), 1, "{due:?}");
        let n = due[0];
        assert_eq!((n.manager, n.reason, n.kind, n.shown), (slot as i16 + 1, 3, i16::from(posts), 1));
        assert_eq!((u16::from(n.country), n.number), club);
        assert!(n.extra >= SEVERANCE_LEAST as u32, "{n:?}");
        let number = -(slot as i16 + 1);
        assert!(notes.contains(&JobNote { first: 0, second: number, kind: 3, club: (club.0 as u8, club.1), told: false, live: false }), "{notes:?}");
        let first = records.block(&league).unwrap();
        assert_eq!(i16::from_le_bytes([first[FIRST_SACKED], first[FIRST_SACKED + 1]]), number);
        let sacked = crate::statistics::sacked(&records, club.0);
        assert_eq!((sacked[0].name.as_str(), sacked[0].dismissals), (name.as_str(), 61), "{sacked:?}");
        assert_eq!(sacked[0].club, (club.0 as u8, club.1 as i16));
        let b = records.block(FOLLOWERS_AT).unwrap();
        let count = i16::from_le_bytes([b[0], b[1]]) as usize;
        let pair = [(slot as i16 + 1).to_le_bytes(), (follower as i16).to_le_bytes()].concat();
        assert_eq!(&b[2 + 4 * (count - 1)..6 + 4 * (count - 1)], &pair[..]);
    }

    /// Save A's human, safe in his post but having given his word to
    /// leave, goes by it: the word marked kept, the departure noted for
    /// reason 4, his career counting a step down, his record an ended
    /// contract, and his club without him.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_human_whose_word_stands_says_goodbye() {
        let Some(mut records) = save_a() else { return };
        let (slot, club) = quiet(&mut records);
        records.managers[slot].put::<i16>(WORD_AT, 4);
        const ENDS_AT: usize = 0x19ac + 0x12;
        let ends = records.managers[slot].get::<u8>(ENDS_AT);
        let stepped = |r: &Records| {
            let car = r.career(slot).unwrap();
            i16::from_le_bytes([car[0x1bc], car[0x1bd]])
        };
        let before = stepped(&records);

        let (mut notes, mut posted) = (Vec::new(), Vec::new());
        let (data, mut clubs, mut notices) = (data(), Default::default(), crate::goodbye::Notices::default());
        let mut f = Farewell { clubs: &mut clubs, world: &data.world, notices: &mut notices, notes: &mut notes };
        let left = week_start(&mut records, &mut f, &mut posted, &mut Vec::new(), &mut Random::from_state(12345, 67890));

        assert_eq!(left, [slot]);
        let m = &records.managers[slot];
        assert_eq!((m.country(), m.get::<i16>(WORD_AT), m.get::<u8>(ENDS_AT)), (0, 7, ends + 1));
        assert_eq!(stepped(&records), before + 1);
        assert_eq!(records.team(club.0, club.1).unwrap().humans(), [0, 0]);
        let due = notices.due(i16::MAX);
        assert_eq!(due.iter().map(|n| (n.reason, n.kind, n.shown, n.extra)).collect::<Vec<_>>(), [(4, 3, 1, 0)]);
        assert!(notes.iter().any(|n| n.second == -(slot as i16 + 1) && n.kind == 3));
    }

    /// Save A's German computer clubs with a trainer and a manager: the
    /// one whose shareholders voted its trainer out lets him go — his post
    /// empty, his contract and salary at nought, his severance of a
    /// hundred to a hundred and twenty percent of an eighth of his
    /// salary's months left in the club's staff and trainers' costs, his
    /// dismissals one more, the ticker noting the club's trainer, the
    /// league naming its first trainer sacked and the country's list of
    /// the most sacked holding him — and its votes go back to nought. The
    /// clubs whose staff are safe keep them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_voted_out_trainer_is_let_go_with_his_severance() {
        let Some(mut records) = save_a() else { return };
        let clubs: Vec<u16> = (0..records.countries.team_count(usize::from(GERMANY)) as u16)
            .filter(|&n| {
                let t = records.team(GERMANY, n).unwrap();
                let [boss, trainer, manager] = t.staff();
                t.humans() == [0, 0] && boss == 0 && trainer != 0 && manager != 0
            })
            .collect();
        for n in 0..records.countries.team_count(usize::from(GERMANY)) as u16 {
            for id in records.team(GERMANY, n).unwrap().staff().into_iter().filter(|&id| id != 0) {
                rewrite(&mut records, id, |p| p.put::<u8>(JOB, 0));
            }
            records.team_mut(GERMANY, n).unwrap().set_votes([0, 0]);
        }
        let club = (GERMANY, clubs[0]);
        let team = records.team(club.0, club.1).unwrap();
        let [_, trainer, manager] = team.staff();
        let (staff_costs, trainers_costs) = (team.get::<i32>(STAFF_COSTS), team.get::<i32>(TRAINERS_COSTS));
        let index = records.countries.first_league(usize::from(GERMANY)) + i16::from(team.level());
        let p = &records.persons[usize::from(trainer)];
        let (years, salary, dismissals) = (p.get::<u8>(YEARS), p.get::<i32>(SALARY), p.get::<i16>(DISMISSALS));
        assert!(years > 0 && salary > 0, "{years} {salary}");
        records.team_mut(club.0, club.1).unwrap().set_votes([60, 0]);
        let league = format!("{LEAGUE_AT}[{index}]");
        records.block_mut(&league).unwrap()[FIRST_SACKED..FIRST_SACKED + 2].fill(0);

        let (mut notes, mut posted) = (Vec::new(), Vec::new());
        let (data, mut followed, mut notices) = (data(), Default::default(), Default::default());
        let mut f = Farewell { clubs: &mut followed, world: &data.world, notices: &mut notices, notes: &mut notes };
        let left = week_start(&mut records, &mut f, &mut posted, &mut Vec::new(), &mut Random::from_state(12345, 67890));
        assert!(left.is_empty());

        let team = records.team(club.0, club.1).unwrap();
        assert_eq!(team.staff()[1..], [0, manager]);
        assert_eq!(team.votes(), [0, 0]);
        let paid = team.get::<i32>(STAFF_COSTS) - staff_costs;
        assert_eq!(team.get::<i32>(TRAINERS_COSTS) - trainers_costs, paid);
        let month = records.globals.get::<i16>(crate::settlement::MONTH_AT) as usize;
        let months = (i32::from(years) - 1) * 12 + crate::settlement::MONTHS_LEFT[month];
        let base = f64::from(salary) / 8.0 * f64::from(months) / 12.0;
        let least = |v: f64| (v as i32).max(SEVERANCE_LEAST);
        assert!((least(base.floor())..=least((base * 1.2).ceil())).contains(&paid), "{paid} of {base}");
        let p = &records.persons[usize::from(trainer)];
        assert_eq!((p.get::<u8>(YEARS), p.get::<u8>(YEARS_ASKED), p.get::<i32>(SALARY)), (0, 0, 0));
        assert_eq!(p.get::<i16>(DISMISSALS), dismissals + 1);
        let b = records.block(&format!("{CO_POOL}[{trainer}]")).unwrap();
        assert_eq!(&b[..], p.bytes());
        assert_eq!(notes, [JobNote { first: 0, second: trainer as i16, kind: TRAINER, club: (club.0 as u8, club.1), told: false, live: false }]);
        let first = records.block(&league).unwrap();
        assert_eq!(i16::from_le_bytes([first[FIRST_SACKED], first[FIRST_SACKED + 1]]), trainer as i16);
        let sacked = crate::statistics::sacked(&records, GERMANY);
        assert!(sacked.iter().any(|s| s.club == (club.0 as u8, club.1 as i16) && s.dismissals == dismissals + 1), "{sacked:?}");
        assert!(posted.is_empty());
        for &n in &clubs[1..] {
            let t = records.team(GERMANY, n).unwrap();
            assert!(t.staff()[1] != 0 && t.staff()[2] != 0, "{n}");
        }
    }

    /// His dialog 1's taking row (`FUN_006225c1`): a man the club lets go
    /// takes his severance — into his own cash, into the club's staff
    /// costs and its managers' plan line alike — and the clubless flag
    /// goes back to nought, so no further salary runs.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_taken_severance_goes_to_the_man_and_his_old_club_alike() {
        let Some(mut records) = save_a() else { return };
        let (slot, club) = quiet(&mut records);
        records.managers[slot].put::<u8>(CLUBLESS, 1);
        let (cash, staff, plan) = {
            let team = records.team(club.0, club.1).unwrap();
            (records.managers[slot].cash(), team.get::<i32>(STAFF_COSTS), team.get::<i32>(PLAN_MANAGERS))
        };
        take_severance(&mut records, slot, (u8::try_from(club.0).unwrap(), club.1), 250_000);
        let m = &records.managers[slot];
        assert_eq!((m.cash(), m.get::<u8>(CLUBLESS)), (cash + 250_000, 0));
        let team = records.team(club.0, club.1).unwrap();
        assert_eq!(
            (team.get::<i32>(STAFF_COSTS), team.get::<i32>(PLAN_MANAGERS)),
            (staff + 250_000, plan + 250_000)
        );
    }

    /// His dialog 1's paying row (`FUN_00622639`): he leaves the money and
    /// keeps his salary instead — the flag a clubless contract runs under
    /// stands at the club he left, with its number and the kind 3 posts
    /// hard in the click, and neither purse moves.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn keeping_his_salary_lends_a_sacked_man_to_his_old_club() {
        let Some(mut records) = save_a() else { return };
        let (slot, club) = quiet(&mut records);
        let cash = records.managers[slot].cash();
        keep_salary(&mut records, slot, (u8::try_from(club.0).unwrap(), club.1));
        let m = &records.managers[slot];
        assert_eq!(
            (m.get::<u8>(CLUBLESS), m.get::<u16>(PAID_BY), m.get::<u16>(PAID_POSTS)),
            (club.0 as u8, club.1, 3)
        );
        assert_eq!(m.cash(), cash);
    }
}
