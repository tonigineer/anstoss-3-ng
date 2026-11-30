//! The contracts renewed in the season's 64th half week, day 224
//! (`FUN_00751c5c` in `FUN_006da3a9`'s week block at `DAT_00b5cbd2 ==
//! 0x40`, after the week's match list and before the clubs' week on the
//! market, `FUN_0042958d`): the game's country's clubs by number, then
//! each further country's (`FUN_00751c18`, `DAT_00ae5e06`), each through
//! `FUN_007519b9`.
//!
//! A human trainer in the last year of a contract that renews itself is
//! told it ends — the board's confidence under 60 and no majority of the
//! club's shares — or that it ran on a year. A computer club's trainer,
//! and its manager who is also trainer, on a safe job (under 2) at a
//! club six places or more past its goal or among the first three, is
//! offered a new contract; so is its manager while the season's books
//! stand in the black; a manager who is also trainer is asked whenever
//! either is. A club that has signed someone for next season asks none
//! (`FUN_0075234d`).

use crate::data::Data;
use crate::event_text::Posted;
use crate::random::Random;
use crate::records::Records;
use crate::staff_market::CO_POOL;

/// The half week the contracts are renewed in.
pub const HALF_WEEK: u16 = 0x40;

/// A human manager's contract (the manager object's +0x66, +0x6d, +0x46
/// and +0xba): the years left, the clause that renews it (bit 7 of
/// +0x179, `FUN_007564ed` on the object's +0x50), the byte that keeps him
/// out of it, and his flags, bit 1 the contract not renewed.
const YEARS_LEFT: usize = 0x172;
const CLAUSE_AT: usize = 0x179;
const RENEWS_ITSELF: u8 = 0x80;
const KEPT_OUT: usize = 0x130;
const FLAGS_AT: usize = 0x1f0;
const NOT_RENEWED: i16 = 2;
/// Under this the board lets the contract run out.
const CONFIDENCE_UNDER: i32 = 0x3c;
/// The two news (`FUN_005f1d98` under the board's event, `FUN_005f1e86`
/// under the club's): the contract ends; it ran on a year.
const BOARD_EVENT: u16 = 0x5f;
const ENDS_TEXT: u16 = 0x6cd;
const CLUB_EVENT: u16 = 0x5e;
const RUNS_ON_TEXT: u16 = 0x6ce;

/// The club's signings for next season (team +0xae, +0xb0; the club
/// object's +0x8c, +0x8e).
const SIGNED_AT: [usize; 2] = [0xae, 0xb0];
/// A computer trainer is offered one on a job under this safety, at a
/// club past its goal by more than this or placed under this.
const SAFE_UNDER: u8 = 2;
const PAST_GOAL: i32 = 2;
const PLACE_UNDER: u8 = 4;

/// A person's block (`FUN_006317c6`'s +6, +7, +0xa, +0xe, +0x10, +0x15):
/// his competence, his second rating, his birthday, his contract's
/// years, his salary and the byte that marks his terms asked.
const COMPETENCE: usize = 0x04;
const SECOND_RATING: usize = 0x05;
const YEARS: usize = 0x0c;
const SALARY: usize = 0x10;
const ASKED: usize = 0x15;
const PERSON_LAST: u16 = 0x5db;
/// The record's bytes before the block's.
const HEADER: usize = 0x20;
/// From 65 a man is asked nothing; from 60 one in ten is not either.
const TOO_OLD: i32 = 0x41;
const OLD: i32 = 0x3c;
const OLD_DIE: u32 = 10;
/// Only a contract of fewer years than this is renewed.
const YEARS_UNDER: u8 = 3;

/// The posts (`FUN_0040aa42`'s third parameter): a trainer, a manager,
/// a manager who is also trainer — paid as a trainer, by twelve tenths.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Post {
    Trainer = 1,
    Manager = 2,
    Both = 3,
}

/// The day's renewals ([`self`]); the news to the human trainers.
pub fn renew(records: &mut Records, data: &Data, random: &mut Random) -> Vec<Posted> {
    let mut posted = Vec::new();
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            club(records, data, (country, number), random, &mut posted);
        }
    }
    posted
}

/// `FUN_007519b9` on one club.
fn club(records: &mut Records, data: &Data, club: (u16, u16), random: &mut Random, posted: &mut Vec<Posted>) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let verdict = crate::season::club_verdict(records, &data.rules, team);
    let good = verdict > PAST_GOAL || team.table_place() < PLACE_UNDER;
    let [boss, trainer, manager] = team.staff();
    let [human_trainer, human_manager] = team.humans();
    let in_black = crate::finances::booked_result(team) > 0;
    let job = |records: &Records, id: u16| -> u8 {
        (1..=PERSON_LAST).contains(&id).then(|| records.persons.get(usize::from(id)).map(|p| p.job())).flatten().unwrap_or(0)
    };
    let mut trainer_asked = false;
    let mut manager_asked = false;
    if human_trainer == 0 {
        trainer_asked = trainer != 0 && job(records, trainer) < SAFE_UNDER && good;
    } else {
        human_contract(records, club, usize::from(human_trainer) - 1, posted);
    }
    if human_manager == 0 {
        if boss != 0 {
            trainer_asked |= job(records, boss) < SAFE_UNDER && good;
        } else if manager != 0 {
            manager_asked = in_black;
        }
    }
    // `FUN_0040ab5d`
    if !trainer_asked && !manager_asked {
        return;
    }
    let signed = records.team(club.0, club.1).is_some_and(|t| SIGNED_AT.iter().any(|&at| t.get::<i16>(at) != 0));
    if signed {
        return;
    }
    if boss != 0 {
        person(records, boss, Post::Both, random);
    }
    if trainer != 0 && trainer_asked {
        person(records, trainer, Post::Trainer, random);
    }
    if manager != 0 && manager_asked {
        person(records, manager, Post::Manager, random);
    }
}

/// A human trainer in his contract's last year (`FUN_007519b9` on the
/// manager object `FUN_006a426b` gives).
fn human_contract(records: &mut Records, club: (u16, u16), slot: usize, posted: &mut Vec<Posted>) {
    let Some(m) = records.managers.get(slot) else { return };
    if m.get::<i16>(YEARS_LEFT) != 1 || m.get::<u8>(CLAUSE_AT) & RENEWS_ITSELF == 0 || m.get::<u8>(KEPT_OUT) != 0 {
        return;
    }
    let ends = crate::stock::confidence(records, slot) < CONFIDENCE_UNDER && !crate::stock::majority(records, slot);
    let m = &mut records.managers[slot];
    if ends {
        m.put::<i16>(FLAGS_AT, m.get::<i16>(FLAGS_AT) | NOT_RENEWED);
        posted.push(Posted::plain(club, BOARD_EVENT, ENDS_TEXT));
    } else {
        m.put::<i16>(YEARS_LEFT, 2);
        posted.push(Posted::plain(club, CLUB_EVENT, RUNS_ON_TEXT));
    }
}

/// One staff man's contract (`FUN_006317c6`, `FUN_0040aa42`,
/// `FUN_006318f4`): too old, or old and a tenth's roll of nought, he is
/// marked asked and nothing more; else with fewer than three years left
/// and not yet asked he is marked asked and offered a salary as the
/// market pays his post (`FUN_00409015` by his competence,
/// `FUN_00409040` by his second rating); at a ninth of it no less than a
/// tenth of his own he signs on for one or two years more at it. An id
/// past the persons is copied as noughts and not written back.
fn person(records: &mut Records, id: u16, post: Post, random: &mut Random) {
    if !(1..=PERSON_LAST).contains(&id) {
        return;
    }
    let Some(mut b) = records.persons.get(usize::from(id)).map(|p| p.bytes().to_vec()) else { return };
    let age = crate::staff_aging::age(records, &b);
    if age >= TOO_OLD || age >= OLD && random.below(OLD_DIE) == 0 {
        b[ASKED] = 1;
    } else if b[YEARS] < YEARS_UNDER && b[ASKED] == 0 {
        b[ASKED] = 1;
        let mut offer = match post {
            Post::Trainer | Post::Both => crate::staff_market::trainer_pay(b[COMPETENCE] as i8, random),
            Post::Manager => crate::staff_market::manager_pay(b[SECOND_RATING] as i8, random),
        };
        if post == Post::Both {
            offer = offer / 10 * 12;
        }
        let salary = i32::from_le_bytes(b[SALARY..SALARY + 4].try_into().unwrap());
        if offer / 9 >= salary / 10 {
            b[YEARS] = b[YEARS].wrapping_add(1 + random.below(2) as u8);
            b[SALARY..SALARY + 4].copy_from_slice(&offer.to_le_bytes());
        }
    }
    // The fields it changed, into the person and his block alike: the
    // rest of the person may hold what the week wrote since the load.
    let fields = [YEARS..YEARS + 1, SALARY..SALARY + 4, ASKED..ASKED + 1];
    if let Some(p) = records.persons.get_mut(usize::from(id)) {
        for f in fields.clone() {
            for at in f {
                p.put::<u8>(HEADER + at, b[at]);
            }
        }
    }
    if let Some(block) = records.block_mut(&format!("{CO_POOL}[{id}]")) {
        for f in fields {
            if let Some(to) = block.get_mut(f.clone()) {
                to.copy_from_slice(&b[f]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    /// Save A's first computer club with a trainer, no manager who is
    /// also trainer and no signing, placed first: its trainer of 50 on a
    /// safe job with a year left at a salary of one signs on for one or
    /// two years more at his market's pay; at 70 he is marked asked and
    /// keeps his terms. No human hears of it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_safe_trainer_signs_on_and_an_old_one_is_left() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        if !keeps.join("A.an3").exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = Data::load(&dir).unwrap();
        let country = records.globals.main_country() as u16;
        let number = (0..records.countries.team_count(usize::from(country)) as u16)
            .find(|&n| {
                let t = records.team(country, n).unwrap();
                let [boss, trainer, _] = t.staff();
                t.humans() == [0, 0] && boss == 0 && (1..=PERSON_LAST).contains(&trainer)
                    && SIGNED_AT.iter().all(|&at| t.get::<i16>(at) == 0)
            })
            .unwrap();
        records.team_mut(country, number).unwrap().set_table_place(1);
        let trainer = usize::from(records.team(country, number).unwrap().staff()[1]);
        let year = records.globals.date()[2] as i16;
        let set = |records: &mut Records, age: i16| {
            let p = &mut records.persons[trainer];
            p.put::<[u8; 2]>(HEADER + 0x08, [1, 1]);
            p.put::<i16>(HEADER + 0x0a, year - age);
            p.put::<u8>(HEADER + YEARS, 1);
            p.put::<u8>(HEADER + ASKED, 0);
            p.put::<i32>(HEADER + SALARY, 1);
            p.set_job(0);
        };
        set(&mut records, 50);
        let mut posted = Vec::new();
        club(&mut records, &data, (country, number), &mut Random::from_state(12345, 67890), &mut posted);
        let p = &records.persons[trainer];
        assert_eq!(p.get::<u8>(HEADER + ASKED), 1);
        assert!((2..=3).contains(&p.get::<u8>(HEADER + YEARS)), "{}", p.get::<u8>(HEADER + YEARS));
        let salary = p.get::<i32>(HEADER + SALARY);
        assert!(salary > 1);
        let block = records.block(&format!("{CO_POOL}[{trainer}]")).unwrap();
        assert_eq!(i32::from_le_bytes(block[SALARY..SALARY + 4].try_into().unwrap()), salary);

        set(&mut records, 70);
        club(&mut records, &data, (country, number), &mut Random::from_state(12345, 67890), &mut posted);
        let p = &records.persons[trainer];
        assert_eq!((p.get::<u8>(HEADER + ASKED), p.get::<u8>(HEADER + YEARS), p.get::<i32>(HEADER + SALARY)), (1, 1, 1));
        assert!(posted.is_empty());
    }
}
