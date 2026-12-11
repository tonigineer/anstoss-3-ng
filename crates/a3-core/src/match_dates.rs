//! The dates a league match books for a club's men (`FUN_006a78a3` with
//! 1, run for the home club and then the away club before their minds
//! take the match, `FUN_007108d3`), and the goals of the match on each
//! scorer's career (`FUN_00741bb3`'s `FUN_00704b2a`) they read.
//!
//! Each man of the squad, in its order (club +0xb50, +0xe2): a man under
//! 21 whose one goal of the match was his first of the league season
//! and of his career in that league has its talk booked (kind 0x3f);
//! failing that, a man whose one goal was his first of the season, in
//! his first two seasons at the club, on the week's seventh day, has his
//! (0x3e) — and the club's first such man ends the look for both. A
//! scorer by trade (the first ability word's 0x80) with more than 29
//! league and cup matches and fewer than five goals in both has his
//! drought booked (0x35); the original's 0x37 beside it books nothing
//! (`FUN_006a6c20`'s default). Each booking draws its day, today and up
//! to three on, whatever the club; only a human's club keeps it in his
//! appointments (`FUN_006a6a37`).

use chrono::Datelike;

use crate::random::Random;
use crate::records::Records;

/// The talks booked (`FUN_006a6c20`'s cases): a youngster's first goal,
/// a first goal of the season, a scorer's drought.
const YOUNG_FIRST: u16 = 0x3f;
const SEASON_FIRST: u16 = 0x3e;
const DROUGHT: u16 = 0x35;
/// How many days on a booking may fall, from today (`FUN_0078a810(4)`).
const DAYS_ON: u32 = 4;
/// Below this age a first goal is a youngster's (`FUN_006ff01b` < 0x15).
const YOUNG: i32 = 0x15;
/// His seasons at the club (R+0x161, the handle's +0x98), below which a
/// first goal of the season is booked.
const SEASONS: usize = 0x161;
const FEW_SEASONS: u8 = 2;
/// The week's day a first goal of the season is booked on (day % 7).
const WEEK_DAY: usize = 6;
/// His cup matches this season (R+0x25e, the handle's +0x59) beside the
/// league's (R+0x253, +0x54); more than this many together, and fewer
/// than [`FEW_GOALS`] goals in both (R+0x23c, R+0x23d), is a drought.
const CUP_MATCHES: usize = 0x25e;
const MANY_MATCHES: u32 = 0x1d;
const FEW_GOALS: u32 = 5;
/// The scorer's bit of the first ability word (R+0x1c4, the handle's
/// +0xc).
const SCORER: u16 = 0x80;
/// A career station's goals (the station's +0xc, the record's +0x2c on).
const STATIONS: usize = 0x20;
const STATION: usize = 0x14;
const STATION_GOALS: usize = 0xc;

/// The match's goals of each man of a club's squad on his career
/// (`FUN_00741bb3` → `FUN_00704b2a`): his goals in the club's league slot
/// ([`crate::merchandise::goals_slot`]) and those of his last station.
pub fn book_career_goals(records: &mut Records, (nation, level): (u16, u8), team: u16) {
    let Some(t) = records.team(nation, team) else { return };
    let squad = t.players();
    let slot = crate::merchandise::goals_slot(records, u8::try_from(nation).unwrap_or(0), level);
    for id in squad {
        let Some(p) = records.player_mut(id) else { continue };
        let goals = i16::from(p.last_goals() as i8);
        if goals == 0 {
            continue;
        }
        let mut career = p.career_goals();
        if let Some(g) = career.get_mut(slot) {
            *g = g.wrapping_add(goals as u16);
            p.set_career_goals(career);
        }
        if let Some(last) = usize::try_from(p.career_count()).ok().filter(|&n| (1..=15).contains(&n)) {
            let at = STATIONS + (last - 1) * STATION + STATION_GOALS;
            p.put::<i16>(at, p.get::<i16>(at).wrapping_add(goals));
        }
    }
}

/// The dates the match books for the men of a club's squad
/// (`FUN_006a78a3(club, 1)`), on the season's `day`; after a cup tie
/// (`FUN_006a78a3(club, 0)`, `league` false) only the drought's, the
/// goals' talks skipped.
pub fn after_match(records: &mut Records, (nation, team): (u16, u16), day: usize, league: bool, random: &mut Random) {
    let Some(t) = records.team(nation, team) else { return };
    let (squad, human) = (t.players(), t.human());
    let slot = crate::merchandise::goals_slot(records, t.country(), t.level());
    let today = crate::free_agents::today(records);
    let mut told = !league;
    for id in squad {
        let Some(p) = records.player(id) else { continue };
        let mut kinds = Vec::new();
        if !told {
            let age = today.map_or(0, |d| crate::autolineup::age(p.birthday(), d));
            let first = p.last_goals() == 1 && p.goals()[0] == 1;
            if age < YOUNG && first && p.career_goals().get(slot) == Some(&1) {
                kinds.push(YOUNG_FIRST);
            } else if first && p.get::<u8>(SEASONS) < FEW_SEASONS && day % 7 == WEEK_DAY {
                kinds.push(SEASON_FIRST);
                told = true;
            }
        }
        let matches = u32::from(p.league_matches()) + u32::from(p.get::<u8>(CUP_MATCHES));
        let goals = p.goals();
        if matches > MANY_MATCHES && u32::from(goals[0]) + u32::from(goals[1]) < FEW_GOALS && p.good() & SCORER != 0 {
            kinds.push(DROUGHT);
        }
        for kind in kinds {
            book(records, human, kind, id, day, random);
        }
    }
}

/// One talk booked for a man (`FUN_006a6c20`): its day drawn from today
/// on, its date into the human's list by the day (`FUN_006769bb`,
/// `FUN_006a6a37`) — the entry's kind and man, its value word left as the
/// original's stack holds it, here nought.
fn book(records: &mut Records, human: u8, kind: u16, id: u16, day: usize, random: &mut Random) {
    let on = random.below(DAYS_ON) as usize + day;
    let Some(date) = records.globals.date_of(on as i16) else { return };
    let entry = crate::rollover::appointment(date.day() as u8, date.month() as u8, date.year() as u16, kind, 0, id);
    crate::rollover::book_appointment(records, human, entry);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Records;

    /// A youngster's one goal of the match, his first of the season and
    /// of his career in the league, books his talk on one of the next
    /// four days — one draw; with his career goal booked already a second
    /// time, nothing is drawn on a day not the week's seventh.
    #[test]
    #[ignore = "reads the oracle's kept saves beside $ANSTOSS3_DIR"]
    fn a_youngsters_first_goal_books_his_talk() {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = a3_files::an3::Save::read(&dir.parent().unwrap().join("saves-kept/A.an3")).unwrap();
        let mut records = Records::from_save(save).unwrap();
        let (country, number) = crate::statistics::human_clubs(&records)[0];
        let (nation, team) = (u16::from(country), number as u16);
        let t = records.team(nation, team).unwrap();
        let (human, level) = (t.human(), t.level());
        let today = crate::free_agents::today(&records).unwrap();
        let young = t
            .players()
            .into_iter()
            .find(|&id| records.player(id).is_some_and(|p| crate::autolineup::age(p.birthday(), today) < YOUNG))
            .expect("a man under 21 in the human's squad");
        for id in records.team(nation, team).unwrap().players() {
            let p = records.player_mut(id).unwrap();
            p.set_last_goals(u8::from(id == young));
            let mut goals = p.goals();
            goals[0] = u8::from(id == young);
            p.set_goals(goals);
            p.set_good(0);
        }
        let slot = crate::merchandise::goals_slot(&records, country, level);
        let p = records.player_mut(young).unwrap();
        let mut career = p.career_goals();
        career[slot] = 0;
        p.set_career_goals(career);
        book_career_goals(&mut records, (nation, level), team);
        assert_eq!(records.player(young).unwrap().career_goals()[slot], 1);
        let list = |records: &Records| {
            let at = usize::from(human - 1) * crate::rollover::APPOINTMENT_LIST;
            records.block(crate::rollover::APPOINTMENTS).unwrap()[at..at + crate::rollover::APPOINTMENT_LIST].to_vec()
        };
        let before = list(&records);
        // How far the generator went: its next draw against a fresh one's
        // after `skipped` throws.
        let went = |mut random: Random, skipped: usize| {
            let mut fresh = Random::new(7);
            for _ in 0..skipped {
                fresh.below(DAYS_ON);
            }
            random.below(1_000_000) == fresh.below(1_000_000)
        };
        let mut random = Random::new(7);
        after_match(&mut records, (nation, team), 1, true, &mut random);
        assert!(went(random, 1), "the talk drew other than once");
        let after = list(&records);
        let booked = (0..20)
            .map(|i| &after[2 + i * 14..16 + i * 14])
            .find(|e| u16::from_le_bytes([e[4], e[5]]) == YOUNG_FIRST && u16::from_le_bytes([e[8], e[9]]) == young);
        assert!(booked.is_some(), "no talk booked for the youngster: {before:?} -> {after:?}");
        book_career_goals(&mut records, (nation, level), team);
        let mut random = Random::new(7);
        after_match(&mut records, (nation, team), 1, true, &mut random);
        assert!(went(random, 0), "a second career goal still drew");
    }
}
