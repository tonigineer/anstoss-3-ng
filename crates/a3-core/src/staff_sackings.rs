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
//! (`FUN_00751e8a`). His dismissal itself (`FUN_005e070a`: his club's
//! goodbye `FUN_005e0283`, the dismissal dialog, his search for a new
//! club) and the goodbye of a human whose word +0x1f4 stands
//! (`FUN_006da1ac(manager, club, 1, 4, 1)`) are not built: he stays.
//!
//! The list of the dismissed `CGefaehrdeteJobs` keeps at 0xa2e440
//! (`FUN_005df644`) no save keeps and nothing here reads; it is not built.

use crate::career::{JobNote, MOST_JOB_NOTES};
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

type Club = (u16, u16);

/// The week start's sackings ([`self`]): the game's country's clubs, then
/// each further played country's, all by number. The ticker of jobs gets
/// an entry for each man let go; the board's word for a human trainer it
/// stands by goes into `posted`.
pub fn week_start(records: &mut Records, notes: &mut Vec<JobNote>, posted: &mut Vec<Posted>, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            look(records, (country, number), notes, posted, random);
        }
    }
}

/// `FUN_00751cad` on one club.
fn look(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, posted: &mut Vec<Posted>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    match usize::from(team.humans()[0]).checked_sub(1) {
        None if team.staff()[1] != 0 => computer_trainer(records, club, notes, random),
        None => {}
        Some(slot) => human_trainer(records, club, slot, posted, random),
    }
    let Some(team) = records.team(club.0, club.1) else { return };
    let [boss, _, manager] = team.staff();
    match usize::from(team.humans()[1]).checked_sub(1) {
        None if manager != 0 => computer_manager(records, club, notes, random),
        None if boss != 0 => manager_trainer(records, club, notes, random),
        None => {}
        Some(slot) => human_manager(records, club, slot),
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
fn computer_trainer(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (id, vote, class) = (team.staff()[1], team.votes()[0], team.class() as i8);
    let risk = job(records, id) > JOB_OVER;
    if !(vote > VOTE_OVER || id == 0 || risk) {
        return;
    }
    let pick = crate::staff_hires::pick_trainer(records, club.0, class, random);
    if vote > VOTE_OVER || id != 0 && risk && pick > 0 {
        first_sacked(records, club, id as i16);
        release(records, club, TRAINER, notes, random);
    }
}

/// `FUN_00752258`: as the trainer, by the manager's vote and the list of
/// managers (`FUN_0040a70f`).
fn computer_manager(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (id, vote, class) = (team.staff()[2], team.votes()[1], team.class() as i8);
    let risk = job(records, id) > JOB_OVER;
    if !(vote > VOTE_OVER || id == 0 || risk) {
        return;
    }
    let pick = crate::staff_hires::pick_manager(records, club.0, class, random);
    if vote > VOTE_OVER || id != 0 && risk && pick > 0 {
        release(records, club, MANAGER, notes, random);
    }
}

/// `FUN_007520c9`: either vote or his job at risk, no new man asked.
fn manager_trainer(records: &mut Records, club: Club, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let (id, [trainer_vote, manager_vote]) = (team.staff()[0], team.votes());
    if trainer_vote > VOTE_OVER || manager_vote > VOTE_OVER || job(records, id) > JOB_OVER {
        first_sacked(records, club, id as i16);
        release(records, club, BOTH, notes, random);
    }
}

/// `FUN_005e0541`: the post let go. A trainer's post empty hands a
/// manager-trainer the manager's alone, a manager's empty hands him the
/// trainer's; the post of both lets all three go. The trainer's goes with
/// the league's first sacked asked for the club's human trainer's number,
/// as the original passes it (club +0x8a, nought for a computer club).
fn release(records: &mut Records, club: Club, post: i16, notes: &mut Vec<JobNote>, random: &mut Random) {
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
            let_go(records, club, trainer, TRAINER, notes, random);
            staff[1] = 0;
        }
        MANAGER if manager == 0 => {
            if boss != 0 {
                staff = [0, boss, 0];
            }
        }
        MANAGER => {
            let_go(records, club, manager, MANAGER, notes, random);
            staff[2] = 0;
        }
        _ => {
            if trainer != 0 {
                first_sacked(records, club, trainer as i16);
                let_go(records, club, trainer, TRAINER, notes, random);
            }
            if manager != 0 {
                let_go(records, club, manager, MANAGER, notes, random);
            }
            if boss != 0 {
                first_sacked(records, club, boss as i16);
                let_go(records, club, boss, BOTH, notes, random);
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
fn let_go(records: &mut Records, club: Club, id: u16, post: i16, notes: &mut Vec<JobNote>, random: &mut Random) {
    let Some(p) = records.persons.get(usize::from(id)).filter(|_| (1..=PERSON_LAST).contains(&id)) else { return };
    let (years, salary) = (p.get::<u8>(YEARS), p.get::<i32>(SALARY));
    let paid = severance(records, years, salary, random);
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
    if records.globals.played(i16::from(country)) {
        enter_sacked(records, club, id);
    }
}

/// `FUN_00622527`: the months his contract has left — the season's rest
/// by the month (`DAT_0089e220`, `_DAT_00b5cbdc`) and twelve for each
/// further year, one without years — times an eighth of his salary, in
/// single precision; times a hundred to a hundred and twenty percent, a
/// twelfth of that cut to whole (`ftol`).
fn severance(records: &Records, years: u8, salary: i32, random: &mut Random) -> i32 {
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
/// not having stood by him yet, stands by him this week.
fn human_trainer(records: &mut Records, club: Club, slot: usize, posted: &mut Vec<Posted>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let vote = team.votes()[0];
    let Some(m) = records.managers.get(slot) else { return };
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
        return;
    }
    // Sacked (`vote > VOTE_OVER || danger > JOB_OVER`) by
    // `FUN_005e070a(manager, club, 1)`; else, his word +0x1f4 standing,
    // `FUN_006da1ac` — neither is built.
    let _ = (vote, danger);
}

/// `FUN_00752007`: the vote against him above half, or a danger past
/// three, sacks him (`FUN_005e070a`), which is not built.
fn human_manager(records: &Records, club: Club, slot: usize) {
    let _ = (records, club, slot);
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
        week_start(&mut records, &mut notes, &mut posted, &mut Random::from_state(12345, 67890));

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
}
