//! The clubs' weekly look at their staff (`FUN_00751194` behind the
//! co-trainers' markets, at a week's start past the season's first half
//! week): the game's country's clubs by number (`FUN_007511fa`), then
//! each further country's first league in its own order (`FUN_00751270`,
//! the copy `FUN_00692045` makes), each club through `FUN_0075133e` —
//! a club of a league class under ten only. A German club's human
//! trainer feels its licence in the board's confidence (`FUN_007704dd`),
//! a human trainer his week's league result against the season's goal
//! (`FUN_00770658`); a computer club's trainer, and its manager or its
//! manager who is also trainer, has his job's safety judged by his
//! streak (`FUN_007516a4`), a human trainer his board's verdict. Then
//! the club's mark of its week's matches goes back to nought.
//!
//! A verdict of three for a man, and a board's danger of three for a
//! human trainer, put his row on the endangered list of
//! `CGefaehrdeteJobs` ([`crate::jobs_at_risk`], `FUN_005df411`,
//! `FUN_005df335`). The pacing word (`DAT_01bac560` +0x24, `FUN_006cbcf6`)
//! no save keeps and nothing here reads; it is not built. The clubs
//! looking for a manager or a trainer by league (`DAT_01c46f68`, the save's
//! block `0x1c46f48`), which the job enquiry's lists read, are emptied
//! before the look and filled club by club behind it ([`vacancies`]).

use crate::data::Data;
use crate::finances::CLUB_TO_TEAM;
use crate::random::Random;
use crate::records::Records;

/// The club's mark of its week's matches (club +0xde, team +0x10c):
/// nought none, 1 a competitive match, 2 a league match.
const PLAYED_AT: usize = 0x10c;
const PLAYED: u8 = 1;
const PLAYED_LEAGUE: u8 = 2;
/// Only clubs of a league class under this are looked at (club +0x105).
const LEVEL_UNDER: u8 = 10;
/// The country whose clubs' licence weighs on a human trainer.
const GERMANY: u8 = 14;
/// The club's unbeaten run (club +0xda), its last result's code in the
/// low three bits of its form (club +0xd8; 0/1 a win, 2/3 a defeat), its
/// marks (club +0xdf1, bit 4 the ultimatum) and its season's flags
/// (`f_110`; bits 0x4000 and 0x8000, `FUN_0069a2e5`, `FUN_0069a327`).
const UNBEATEN_AT: usize = 0xf8;
const FORM_AT: usize = 0xfc;
const CLUB_MARKS_AT: usize = 0x303;
const ULTIMATUM: u8 = 4;
const FLAGS_AT: usize = 0x110;
const SPARING_FLAGS: u16 = 0xc000;
/// A person's copy (`FUN_006317c6`, ids 1 to 0x5db): his job's safety
/// (+0xf, the record's +0x2d) and his streak (+0x16, the record's +0x36).
const PERSON_LAST: u16 = 0x5db;
const PERSON_STREAK: usize = 0x36;
/// The posts judged (`FUN_007516a4`'s fourth parameter): a trainer — or
/// a manager who is also trainer —, a manager, whose club's money in the
/// black keeps him safe.
const TRAINER: u16 = 1;
const MANAGER: u16 = 2;
/// The safest and the least safe a job stands at.
const JOB_MOST: i16 = 5;
/// The human's job's danger (the manager object's +0x25, the record's
/// +0x25), the game option "with dismissals" (`DAT_00b5d158`), the
/// confidence he is held at after a defeat under the ultimatum, from
/// which he is safe, and to which a safe one's is raised.
const DANGER_AT: usize = 0x25;
const DISMISSALS: usize = 0xb5d158;
const ULTIMATUM_CONFIDENCE: i32 = 0x31;
const SAFE_FROM: i32 = 0x51;
const SAFE_RAISED_TO: i16 = 0x3c;

/// A competitive match's mark on one of its clubs (`FUN_006f94a2`, in
/// the day's walk `FUN_006f0efd` after each match's books, both sides):
/// a match whose record's +0x24 is nought — no friendly — marks the club
/// 1, a league match (its kind `& 0x7f000000` nought) 2, and cancels the
/// attacks the club's human trainer ordered from the black cash box
/// (`FUN_0069ca0e(0)`, the manager object's +0xf8).
pub fn mark_played(records: &mut Records, (country, number): (u16, u16), league: bool) {
    let Some(team) = records.team_mut(country, number) else { return };
    team.put::<u8>(PLAYED_AT, if league { PLAYED_LEAGUE } else { PLAYED });
    let trainer = team.humans()[0];
    if league {
        if let Some(m) = usize::from(trainer).checked_sub(1).and_then(|s| records.managers.get_mut(s)) {
            m.set_illegal_closed(0);
        }
    }
}

/// The week's look ([`self`]), the clubs in the original's order. Each
/// club is loaded with every part and released after its look
/// (`FUN_007511fa`, `FUN_00751270`: 0xffff, `FUN_0063df96`), whatever
/// its class, so its squad is stored back: an injury run out since the
/// weekend's match heals here.
pub fn week_start(records: &mut Records, data: &Data, jobs: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    if let Some(b) = records.block_mut(VACANCIES) {
        b.fill(0);
    }
    let countries = crate::opponent::played_nations(records);
    let Some((&main, more)) = countries.split_first() else { return };
    for number in 0..records.countries.team_count(usize::from(main)).max(0) as u16 {
        look(records, data, (main, number), jobs, random);
        crate::training_day::store_squad(records, (main, number));
    }
    for &country in more {
        let numbers: Vec<i16> = crate::opponent::League::of(records, country, 0)
            .map(|l| (0..l.teams()).map(|i| l.team(i)).collect())
            .unwrap_or_default();
        for number in numbers.into_iter().filter_map(|n| u16::try_from(n).ok()) {
            look(records, data, (country, number), jobs, random);
            crate::training_day::store_squad(records, (country, number));
        }
    }
}

/// The clubs looking for staff (`0x1c46f48`, its data from `0x1c46f68`):
/// by league (`DAT_00ae5fda` of the country and the club's class), the
/// counts of those looking at once, then of those looking for next
/// season, then 24 club numbers a league for each.
const VACANCIES: &str = "0x1c46f48";
const LOOKING_NEXT: usize = 0x14;
const CLUBS_AT_ONCE: usize = 0x28;
const CLUBS_NEXT: usize = 0x208;
const LEAGUE_CLUBS: usize = 0x30;
/// Only leagues of a class under this list their clubs.
const LISTED_UNDER: u8 = 7;
/// A man's contract years (the person's +0x2c, a human's +0x172): one
/// means it runs out with the season.
const CONTRACT_YEARS: usize = 0x2c;
const LAST_YEAR: i16 = 1;

/// A club's entry among the vacancies (`FUN_00764523`, the end of
/// `FUN_0075133e`): at once where the boss's post stands empty and the
/// manager's or the trainer's with it, a human counting as the man in
/// his post; for next season where the manager's contract — the boss's
/// while the post of manager is empty, a human's own — or the trainer's
/// runs out with the season.
fn vacancies(records: &mut Records, club: (u16, u16)) {
    let Some(team) = records.team(club.0, club.1) else { return };
    if team.level() >= LISTED_UNDER {
        return;
    }
    let league = i32::from(records.countries.first_league(usize::from(club.0))) + i32::from(team.level());
    let Ok(league) = usize::try_from(league) else { return };
    let [boss, trainer, manager] = team.staff();
    let [human_trainer, human_manager] = team.humans();
    let last_year = |id: u16| {
        (1..=PERSON_LAST).contains(&id)
            && records.persons.get(usize::from(id)).is_some_and(|p| i16::from(p.get::<u8>(CONTRACT_YEARS)) == LAST_YEAR)
    };
    let at_once = boss == 0 && ((human_manager == 0 && manager == 0) || (human_trainer == 0 && trainer == 0));
    let mut next = if human_manager != 0 {
        usize::from(human_manager)
            .checked_sub(1)
            .and_then(|slot| records.managers.get(slot))
            .is_some_and(|m| m.contract_years() == LAST_YEAR)
    } else if manager != 0 {
        last_year(manager)
    } else {
        boss != 0 && last_year(boss)
    };
    next |= trainer != 0 && last_year(trainer);
    let number = u16::from(team.number());
    let Some(b) = records.block_mut(VACANCIES) else { return };
    let mut add = |counts: usize, clubs: usize| {
        let count_at = counts + 2 * league;
        let Some(count) = b.get(count_at..count_at + 2).map(|w| i16::from_le_bytes([w[0], w[1]])) else { return };
        let at = clubs + league * LEAGUE_CLUBS + 2 * usize::try_from(count).unwrap_or(0);
        if let Some(slot) = b.get_mut(at..at + 2) {
            slot.copy_from_slice(&number.to_le_bytes());
            b[count_at..count_at + 2].copy_from_slice(&(count + 1).to_le_bytes());
        }
    };
    if at_once {
        add(0, CLUBS_AT_ONCE);
    }
    if next {
        add(LOOKING_NEXT, CLUBS_NEXT);
    }
}

/// `FUN_0075133e` on one club.
fn look(records: &mut Records, data: &Data, club: (u16, u16), jobs: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    if team.level() >= LEVEL_UNDER {
        return;
    }
    let played = team.get::<u8>(PLAYED_AT);
    let human = usize::from(team.humans()[0]).checked_sub(1);
    if let Some(slot) = human {
        licence_mood(records, club, slot, random);
        if played == PLAYED_LEAGUE {
            result_mood(records, data, club, slot, random);
        }
    }
    let Some(team) = records.team(club.0, club.1) else { return };
    let [boss, trainer, manager] = team.staff();
    match human {
        None if trainer != 0 => judge(records, data, club, trainer, TRAINER, TRAINER as i16, jobs, random),
        None => {}
        Some(slot) => board_verdict(records, club, slot, played, jobs),
    }
    if boss == 0 {
        if manager != 0 {
            judge(records, data, club, manager, MANAGER, MANAGER as i16, jobs, random);
        }
    } else {
        judge(records, data, club, boss, TRAINER, 3, jobs, random);
    }
    if let Some(team) = records.team_mut(club.0, club.1) {
        team.put::<u8>(PLAYED_AT, 0);
    }
    vacancies(records, club);
}

/// One staff man's job judged (`FUN_006317c6`, `FUN_007516a4`,
/// `FUN_006318f4`): an id past the persons reads as nought and is not
/// written back. At a safety of three his row goes on the endangered
/// list (`FUN_005df411`, by the kind `FUN_0075133e` gives the post).
fn judge(records: &mut Records, data: &Data, club: (u16, u16), id: u16, post: u16, kind: i16, jobs: &mut Vec<crate::jobs_at_risk::JobRisk>, random: &mut Random) {
    let known = (1..=PERSON_LAST).contains(&id);
    let person = records.persons.get(usize::from(id)).filter(|_| known);
    let (job, streak) = person.map_or((0, 0), |p| (i16::from(p.job()), p.get::<i16>(PERSON_STREAK)));
    let job = job_verdict(records, data, club, job, streak, post, random);
    let figures = records.persons.get(usize::from(id)).filter(|_| known).map(|p| (p.competence(), p.get::<u8>(DANGER_AT)));
    let place = records.team(club.0, club.1).map_or(0, |t| t.table_place());
    if let Some(p) = records.persons.get_mut(usize::from(id)).filter(|_| known) {
        p.set_job(job as u8);
    }
    if job == 3 {
        if let Some((competence, danger)) = figures {
            crate::jobs_at_risk::add_person(jobs, crate::jobs_at_risk::ENDANGERED_MOST, id, competence as u8, danger, kind, (club.0 as u8, club.1), place);
        }
    }
}

/// How safe a staff man's job stands after the week (`FUN_007516a4`):
/// after a competitive match his streak may move it a step — at its
/// threshold by the board's make-up (club +0xf5), or, losing and with a
/// tenth's roll at or above the board, by a squad too good for its place
/// (club +0x109, +0x9c) —; a streak of six or more makes it safe, a good
/// one may ease it a step from four on, a manager whose club is in the
/// black (`FUN_0062218e`) is safe, and a step taken may be given back to
/// a club at the top, of a season's flag or unbeaten in three. Five at
/// most.
fn job_verdict(records: &Records, data: &Data, club: (u16, u16), mut job: i16, streak: i16, post: u16, random: &mut Random) -> i16 {
    let Some(team) = records.team(club.0, club.1) else { return job };
    let board = i16::from(team.board());
    let place = team.table_place();
    let strength = team.squad_strength();
    let mut stepped = false;
    if team.get::<u8>(PLAYED_AT) != 0 {
        let threshold = match job {
            0 => Some(-6 - (board >> 1)),
            1 => Some(-8 - (board >> 1)),
            2 => Some(-12 - board),
            3 => Some(-16 - board),
            _ => None,
        };
        if threshold.is_some_and(|t| streak <= t) {
            job += 1;
            stepped = true;
        }
        if random.below(2) != 0 && streak < 0 && !stepped && random.below(10) >= board as u32 {
            let worse = if place >= 6 && strength >= 0x60 || place >= 9 && strength >= 0x56 {
                true
            } else {
                random.below(3) != 0
                    && (place >= 12 && strength >= 0x4c || place > 14 && strength > 0x41 || place > 17)
            };
            if worse {
                job += 1;
                stepped = true;
            }
        }
    }
    if streak >= 6 {
        stepped = false;
        job = 0;
    } else if streak > 0 && random.below(5) == 0 && job > 3 {
        job -= 1;
    }
    if post & MANAGER != 0 && in_the_black(records, data, club) {
        stepped = false;
        job = 0;
    }
    if stepped
        && random.below(3) == 0
        && (place == 1 || team.get::<u16>(FLAGS_AT) & SPARING_FLAGS != 0 || team.get::<u8>(UNBEATEN_AT) == 3)
    {
        job -= 1;
    }
    job.min(JOB_MOST)
}

/// The balance sheet's "wie bisher" above nought (`FUN_0062218e`).
fn in_the_black(records: &Records, data: &Data, club: (u16, u16)) -> bool {
    records
        .team_index(club.0, club.1)
        .and_then(|index| crate::forecast::Forecast::new(records, index, &data.rules.forecast, &data.calendar))
        .is_some_and(|f| f.so_far() > 0)
}

/// A German club's licence on its human trainer's board
/// (`FUN_007704dd`): with its figure (`FUN_00621eac`) under its cash and
/// shares, a chance of the licence (`FUN_006941c5`) under ten moves the
/// confidence by a fourth's roll less one, under fifty takes a third's
/// roll off, under a hundred one in five times one.
fn licence_mood(records: &mut Records, club: (u16, u16), slot: usize, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    if team.country() != GERMANY {
        return;
    }
    let held = team
        .get::<i64>(0x210 + CLUB_TO_TEAM)
        .wrapping_add(i64::from(team.get::<i32>(0x2d0 + CLUB_TO_TEAM)));
    if crate::finances::figure(team, records.globals.fund_prices()) >= held {
        return;
    }
    let chance = crate::licence::chance(records, team);
    let by = if chance < 10 {
        random.below(4) as i16 - 1
    } else if chance < 50 {
        -(random.below(3) as i16)
    } else if chance < 100 && random.below(100) < 20 {
        -1
    } else {
        0
    };
    move_confidence(records, slot, by);
}

/// A human trainer's week with a league match (`FUN_00770658`): the
/// season's standing against its goal (`FUN_00775fd7`) rolls the
/// confidence's move — six places ahead a third's roll, two a half's,
/// level one in five times one, behind a third's roll off, five behind
/// one more —; a win moves nothing, a draw no more than one down while
/// fewer than seven behind.
fn result_mood(records: &mut Records, data: &Data, club: (u16, u16), slot: usize, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let verdict = crate::season::club_verdict(records, &data.rules, team);
    let mut by = if verdict >= 6 {
        random.below(3) as i16
    } else if verdict >= 2 {
        random.below(2) as i16
    } else if verdict >= 0 {
        i16::from(random.below(100) < 20)
    } else if verdict >= -4 {
        -(random.below(3) as i16)
    } else {
        -(random.below(3) as i16) - 1
    };
    let last = team.get::<u16>(FORM_AT) & 7;
    if last <= 1 {
        by = 0;
    } else if last > 3 && verdict < 0 && verdict > -7 && by < -1 {
        by += 2;
    }
    move_confidence(records, slot, by);
}

/// The confidence moved (`FUN_0041857b`, held to 0..100), the human's
/// difficulty (`FUN_006a64c7`) softening a fall: at nought to one down,
/// under three to two.
pub(crate) fn move_confidence(records: &mut Records, slot: usize, mut by: i16) {
    let Some(m) = records.managers.get_mut(slot) else { return };
    let difficulty = m.difficulty() & 0x7f;
    if difficulty < 1 {
        by = by.max(-1);
    } else if difficulty < 3 {
        by = by.max(-2);
    }
    m.set_confidence(m.confidence().wrapping_add(by).clamp(0, 100));
}

/// A human trainer's job's danger by his board (`FUN_0075133e`): its
/// confidence (`FUN_007701b2`), held at 0x31 after a league defeat under
/// the ultimatum; under 0x51 with dismissals played and the club not his
/// own, weighed by the shareholders' vote (club +0x90) it puts him at
/// one to four, else at nought with the confidence raised to 0x3c. At a
/// danger of three his row goes on the endangered list (`FUN_005df335`).
fn board_verdict(records: &mut Records, club: (u16, u16), slot: usize, played: u8, jobs: &mut Vec<crate::jobs_at_risk::JobRisk>) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let mut confidence = crate::stock::confidence(records, slot);
    if played == PLAYED_LEAGUE
        && team.get::<u8>(CLUB_MARKS_AT) & ULTIMATUM != 0
        && matches!(team.get::<u16>(FORM_AT) & 7, 2 | 3)
    {
        confidence = ULTIMATUM_CONFIDENCE;
    }
    let vote = i32::from(team.votes()[0]);
    let weighed = confidence < SAFE_FROM
        && records.globals.get::<u8>(DISMISSALS) != 0
        && !crate::stock::majority(records, slot);
    let place = team.table_place();
    let Some(m) = records.managers.get_mut(slot) else { return };
    if weighed {
        let s = (confidence * (100 - vote) / 100) as i16;
        let danger = match s {
            0x3d.. => 1,
            0x37.. => 2,
            0x32.. => 3,
            _ => 4,
        };
        m.put::<u8>(DANGER_AT, danger);
        if danger == 3 {
            crate::jobs_at_risk::add_manager(jobs, crate::jobs_at_risk::ENDANGERED_MOST, m, 3, (club.0 as u8, club.1), place);
        }
    } else {
        m.put::<u8>(DANGER_AT, 0);
        if confidence < i32::from(SAFE_RAISED_TO) {
            m.set_confidence(SAFE_RAISED_TO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    /// Save A's first German computer club with a trainer and a manager:
    /// a league match marks its week; the look then takes the trainer's
    /// long losing streak one step towards the sack, a manager's run of
    /// seven makes his job safe, and the mark goes back to nought. The
    /// human club's league match cancels its trainer's ordered attacks.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_week_judges_the_staff_by_their_streaks() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = Data::load(&dir).unwrap();
        let number = (0..records.countries.team_count(usize::from(GERMANY)) as u16)
            .find(|&n| {
                let t = records.team(u16::from(GERMANY), n).unwrap();
                let [boss, trainer, manager] = t.staff();
                t.level() < LEVEL_UNDER
                    && t.humans() == [0, 0]
                    && boss == 0
                    && trainer != 0
                    && manager != 0
                    && t.table_place() != 1
                    && t.get::<u16>(FLAGS_AT) & SPARING_FLAGS == 0
                    && t.get::<u8>(UNBEATEN_AT) != 3
            })
            .unwrap();
        let club = (u16::from(GERMANY), number);
        let [_, trainer, manager] = records.team(club.0, club.1).unwrap().staff();
        for (id, job, streak) in [(trainer, 0u8, -40i16), (manager, 4, 7)] {
            let p = &mut records.persons[usize::from(id)];
            p.set_job(job);
            p.put::<i16>(PERSON_STREAK, streak);
        }
        mark_played(&mut records, club, true);
        assert_eq!(records.team(club.0, club.1).unwrap().get::<u8>(PLAYED_AT), PLAYED_LEAGUE);
        look(&mut records, &data, club, &mut Vec::new(), &mut Random::from_state(12345, 67890));
        assert_eq!(records.persons[usize::from(trainer)].job(), 1);
        assert_eq!(records.persons[usize::from(manager)].job(), 0);
        assert_eq!(records.team(club.0, club.1).unwrap().get::<u8>(PLAYED_AT), 0);

        let human = (14, 84);
        let slot = usize::from(records.team(human.0, human.1).unwrap().humans()[0]) - 1;
        records.managers[slot].set_illegal_closed(0x8000_0000);
        mark_played(&mut records, human, false);
        assert_eq!(records.managers[slot].illegal_closed(), 0x8000_0000);
        mark_played(&mut records, human, true);
        assert_eq!(records.managers[slot].illegal_closed(), 0);
    }

    /// A club without a boss and a manager looks for one at once, and one
    /// whose trainer's contract runs out with the season for next season
    /// too, under its league's index (`FUN_00764523`); a club fully
    /// staffed for longer is not listed.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_club_short_of_staff_lists_itself_among_the_vacancies() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let (short, full) = {
            let computer = |n: &u16| {
                let t = records.team(u16::from(GERMANY), *n).unwrap();
                t.level() == 1 && t.humans() == [0, 0] && t.staff()[1] != 0
            };
            let mut numbers = (0..records.countries.team_count(usize::from(GERMANY)) as u16).filter(computer);
            (numbers.next().unwrap(), numbers.next().unwrap())
        };
        let trainer = records.team(u16::from(GERMANY), short).unwrap().staff()[1];
        records.team_mut(u16::from(GERMANY), short).unwrap().set_staff([0, trainer, 0]);
        records.persons[usize::from(trainer)].put::<u8>(CONTRACT_YEARS, 1);
        let [boss, coach, manager] = records.team(u16::from(GERMANY), full).unwrap().staff();
        records.team_mut(u16::from(GERMANY), full).unwrap().set_staff([boss, coach.max(1), manager.max(2)]);
        for id in records.team(u16::from(GERMANY), full).unwrap().staff() {
            records.persons[usize::from(id)].put::<u8>(CONTRACT_YEARS, 3);
        }
        records.block_mut(VACANCIES).unwrap().fill(0);
        vacancies(&mut records, (u16::from(GERMANY), short));
        vacancies(&mut records, (u16::from(GERMANY), full));
        let league = usize::try_from(records.countries.first_league(usize::from(GERMANY))).unwrap() + 1;
        let b = records.block(VACANCIES).unwrap();
        let word = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        assert_eq!((word(2 * league), word(CLUBS_AT_ONCE + league * LEAGUE_CLUBS)), (1, short));
        assert_eq!((word(LOOKING_NEXT + 2 * league), word(CLUBS_NEXT + league * LEAGUE_CLUBS)), (1, short));
    }

    /// The week's look releases every German club, even one of a class
    /// it does not judge: a man's injury run out by today heals with
    /// his visits, one still running stands.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_week_heals_a_lapsed_injury_at_every_club() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = Data::load(&dir).unwrap();
        let number = (0..records.countries.team_count(usize::from(GERMANY)) as u16)
            .find(|&n| records.team(u16::from(GERMANY), n).unwrap().level() >= LEVEL_UNDER)
            .expect("a German club of a class the look skips");
        let squad = records.team(u16::from(GERMANY), number).unwrap().players();
        let (healed, still) = (squad[0], squad[1]);
        let doy = records.globals.day_of_year();
        let [_, _, year] = records.globals.date();
        for (id, to) in [(healed, doy), (still, doy + 3)] {
            let p = records.player_mut(id).unwrap();
            p.set_injured_on(doy - 10);
            p.set_injured_to([year, to]);
            p.set_injury_kind(4);
            p.set_visits(2);
        }
        week_start(&mut records, &data, &mut Vec::new(), &mut Random::from_state(12345, 67890));
        let p = records.player(healed).unwrap();
        assert_eq!((p.injured_on(), p.injured_to(), p.visits(), p.injury_kind()), (0, [0, 0], 0, 4));
        let p = records.player(still).unwrap();
        assert_eq!((p.injured_on(), p.injured_to(), p.visits()), (doy - 10, [year, doy + 3], 2));
    }
}
