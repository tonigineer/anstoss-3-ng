//! The week's marks of the human managers (`FUN_00417a8a`), the first
//! step of the world's day when the second weekday comes
//! ([`crate::world_day::day`]).
//!
//! Every club with a human manager marks him with the board's
//! confidence as it stands for him (`FUN_007701b2`,
//! [`crate::stock::confidence`]): under sixty it costs him two with
//! the public, one with the fans and two with the media; under
//! seventy one with each (`FUN_00418394`, and `FUN_004184d4` holds
//! all three bytes to 0 and 100). The confidence steps through his
//! history of ten periods, into its sum and count, and a manager
//! without the majority of his own club (`FUN_00406b4f`,
//! [`crate::stock::majority`]) moves his nerves with it
//! ([`nerves_by`], `FUN_006be77f`); nerves under forty after that
//! lift five, unclamped. The week then books his nerves into the sum
//! of his week's marks and counts one week; past day 180 a club whose
//! fan bit 8 stands clear rolls two, and the fans take one more off
//! when the club stands under the target it set itself
//! (`FUN_00775fa0`, [`crate::league::above_target`]). One more week
//! counts towards the level's tasks (the record's +0x19ae), which
//! [`crate::judging`] leaves unported.
//!
//! Behind the clubs, a human of the manager list without a club loses
//! one standing mark (`FUN_006dd9d7`) and lifts his nerves five when
//! they stand under 76 (`FUN_006be897`, clamped by `FUN_006be903`);
//! his weeks' sum and count move as the clubbed managers' do.

use crate::league::LeagueTables;
use crate::random::Random;
use crate::records::{Manager, Records};

/// The confidence under these which the week costs the manager
/// popularity (`FUN_007701b2` read by `FUN_00417a8a`).
const UNPOPULAR: i32 = 60;
const UNEASY: i32 = 70;
/// Past the game's day the fans' rolls join in (`DAT_00b5cbd4`).
const ROLLS_FROM: u16 = 0xb4;
/// The club object's +0xf9 (the team record's +0x127): bit 8 clear
/// lets the week roll its fans' marks. What else the bit carries is
/// not followed.
const FAN_BITS: usize = 0x127;
const ROLLED: u8 = 8;
/// Nerves under this after the confidence's shift lift five
/// unclamped; the clubless lift their nerves at all under 76, kept
/// to 0 and 100 (`FUN_006be897`).
const NERVES_LIFT: i16 = 40;
const NERVES_FREE: i16 = 76;

/// The week's marks: first every played nation's clubs by number —
/// standing in for the loaded club list the original walks
/// (`FUN_006355f4`) — then the humans of the manager list without a
/// club. One roll of two per club past day 180, nothing before.
pub fn week(records: &mut Records, league: &LeagueTables, random: &mut Random) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            clubbed(records, league, (country, number), random);
        }
    }
    let humans = usize::from(records.globals.humans()).min(records.managers.len());
    for slot in 0..humans {
        if records.managers[slot].country() != 0 {
            continue;
        }
        lose_marking(&mut records.managers[slot]);
    }
}

/// What the week leaves a manager without a club: one standing mark
/// off (`FUN_006dd9d7`), the nerves lift under 76 (`FUN_006be897`),
/// and the sum of the weeks' marks and their count move.
fn lose_marking(m: &mut Manager) {
    m.set_standing_marks(m.standing_marks().wrapping_sub(1));
    if m.nerves() < NERVES_FREE {
        m.set_nerves((m.nerves() + 5).clamp(0, 100));
    }
    m.set_marks_sum(m.marks_sum().wrapping_add(m.nerves()));
    m.set_marks_weeks(m.marks_weeks().wrapping_add(1));
}

/// One human club's manager lives the week: the club's +0x8b stands
/// for his number, and the mark of the board's confidence runs over
/// his record.
fn clubbed(records: &mut Records, league: &LeagueTables, (country, number): (u16, u16), random: &mut Random) {
    // Read the club and the market's answer before the manager's own
    // record is touched; the roll falls between this club's clubs'
    // neighbours, as the original's does.
    let Some(team) = records.team(country, number) else { return };
    let human = team.humans()[1];
    if human == 0 {
        return;
    }
    let slot = usize::from(human) - 1;
    if records.managers.get(slot).is_none() {
        return;
    }
    let confidence = crate::stock::confidence(records, slot);
    let own = crate::stock::majority(records, slot);
    let fans_lost = if records.globals.day() > ROLLS_FROM && team.get::<u8>(FAN_BITS) & ROLLED == 0 {
        let roll = random.below(2) as i32;
        if crate::league::above_target(records, league, team) < 0 {
            roll + 1
        } else {
            roll
        }
    } else {
        0
    };
    let m = &mut records.managers[slot];
    if confidence < UNPOPULAR {
        cheer(m, [-2, -1, -2]);
    } else if confidence < UNEASY {
        cheer(m, [-1, -1, -1]);
    }
    let mut history = m.confidence_history();
    history.rotate_left(1);
    history[9] = u8::try_from(confidence).unwrap_or(0);
    m.set_confidence_history(history);
    m.set_confidence_sum(m.confidence_sum().wrapping_add(confidence as i16));
    m.set_confidence_weeks(m.confidence_weeks().wrapping_add(1));
    if !own {
        m.set_nerves((m.nerves() + nerves_by(confidence)).clamp(0, 100));
        if m.nerves() < NERVES_LIFT {
            m.set_nerves(m.nerves() + 5);
        }
    }
    m.set_marks_sum(m.marks_sum().wrapping_add(m.nerves()));
    m.set_marks_weeks(m.marks_weeks().wrapping_add(1));
    if fans_lost != 0 {
        cheer(m, [0, -fans_lost, 0]);
    }
    m.set_task_weeks(m.task_weeks().wrapping_add(1));
}

/// The three bytes of a man's popularity each step by this much,
/// kept to 0 and 100 (`FUN_00418394` for a human club, holding the
/// bytes by `FUN_004184d4`).
fn cheer(m: &mut Manager, by: [i32; 3]) {
    let before = m.popularity();
    m.set_popularity(std::array::from_fn(|k| (i32::from(before[k]) + by[k]).clamp(0, 100) as u8));
}

/// How the board's confidence moves the nerves of a manager without
/// his club's majority (`FUN_006be77f`); the shifts ride the clamped
/// add of `FUN_006be903`.
fn nerves_by(confidence: i32) -> i16 {
    if confidence == 100 {
        2
    } else if confidence < 55 {
        -5
    } else if confidence < 60 {
        -3
    } else if confidence < 70 {
        -2
    } else if confidence < 80 {
        -1
    } else if confidence > 90 {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    /// Save A's world, the exe's league tables beside it.
    fn world() -> Option<(Records, LeagueTables)> {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR")?);
        let kept = dir.parent()?.join("saves-kept").join("A.an3");
        let records = Records::from_save(Save::read(&kept).ok()?).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).ok()?;
        Some((records, LeagueTables::load(&exe).unwrap()))
    }

    /// The first club of the played nations without a human manager.
    fn free_club(records: &Records) -> (u16, u16) {
        crate::opponent::played_nations(records)
            .iter()
            .flat_map(|&country| {
                let count = records.countries.team_count(usize::from(country)).max(0) as u16;
                (0..count).map(move |number| (country, number))
            })
            .find(|&(c, n)| records.team(c, n).is_some_and(|t| t.humans()[1] == 0))
            .expect("a club without a human manager")
    }

    /// Point a manager at a club and cut his old one's claim on him,
    /// so the week marks him once: save A's humans all own a club, and
    /// the club would otherwise mark him with its own board.
    fn move_manager(records: &mut Records, slot: usize, (country, number): (u16, u16)) {
        let old = (records.managers[slot].country(), records.managers[slot].team());
        if let Some(team) = records.team_mut(old.0, old.1) {
            let humans = team.humans();
            team.set_humans([humans[0], 0]);
        }
        let m = &mut records.managers[slot];
        m.set_human(slot as u16 + 1);
        m.set_country(country);
        m.set_team(number);
    }

    /// A human manager under a board at sixty-five, his club a
    /// computer club: the week takes one off each of his popularity
    /// bytes, puts the sixty-five at the end of his history and into
    /// its sum and count, costs him two nerves, books them into his
    /// week's marks and counts the week and the task word up. A
    /// second human without a club loses one standing mark, lifts his
    /// nerves five and books those. Nothing is drawn.
    #[test]
    #[ignore = "reads save A from the oracle's saves-kept beside $ANSTOSS3_DIR"]
    fn a_week_of_marks_marks_the_humans() {
        let Some((mut records, league)) = world() else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let club = free_club(&records);
        move_manager(&mut records, 0, club);
        let clubless = (records.managers[1].country(), records.managers[1].team());
        if let Some(team) = records.team_mut(clubless.0, clubless.1) {
            let humans = team.humans();
            team.set_humans([humans[0], 0]);
        }
        let other = &mut records.managers[1];
        other.set_country(0);
        other.set_team(0);
        other.set_standing_marks(50);
        other.set_nerves(60);
        other.set_marks_sum(0);
        other.set_marks_weeks(0);
        // The test club claims its manager only after every claim was
        // cut: a save's manager can point at a club that does not
        // return the claim, the club `move_manager` just cleared.
        records.team_mut(club.0, club.1).unwrap().set_humans([0, 1]);
        let m = &mut records.managers[0];
        m.set_confidence(65);
        m.set_confidence_ups([0, 0]);
        m.set_confidence_swings([0, 0]);
        m.set_popularity([50, 50, 50]);
        m.set_nerves(80);
        m.set_confidence_history([0; 10]);
        m.set_marks_sum(0);
        m.set_marks_weeks(0);
        m.set_confidence_sum(0);
        m.set_confidence_weeks(0);
        m.set_task_weeks(0);
        records.globals.set_humans(2);
        records.globals.set_day(100);
        let mut dice = Random::from_state(1, 2);
        week(&mut records, &league, &mut dice);
        assert_eq!(dice.state(), (1, 2), "the week before day 181 draws nothing");
        let m = &records.managers[0];
        assert_eq!(m.popularity(), [49, 49, 49]);
        assert_eq!(m.confidence_history(), [0, 0, 0, 0, 0, 0, 0, 0, 0, 65]);
        assert_eq!((m.confidence_sum(), m.confidence_weeks()), (65, 1));
        assert_eq!(m.nerves(), 78);
        assert_eq!((m.marks_sum(), m.marks_weeks()), (78, 1));
        assert_eq!(m.task_weeks(), 1);
        let other = &records.managers[1];
        assert_eq!(other.standing_marks(), 49);
        assert_eq!(other.nerves(), 65);
        assert_eq!((other.marks_sum(), other.marks_weeks()), (65, 1));
    }

    /// Past day 180 the week rolls its two for every club whose fan
    /// bit 8 stands clear, and the fans take one more off when the
    /// club stands under the target it set itself: with save A's
    /// other clubs held back by that bit, only the test club's
    /// manager's club rolls, and its one draw of the same generator
    /// answers the replica's expectation.
    #[test]
    #[ignore = "reads save A from the oracle's saves-kept beside $ANSTOSS3_DIR"]
    fn the_late_week_rolls_the_fans_down() {
        let Some((mut records, league)) = world() else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let club = free_club(&records);
        move_manager(&mut records, 0, club);
        // Only the test club's fan bit stands clear, so the week's
        // roll falls for its manager alone.
        for country in crate::opponent::played_nations(&records) {
            for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
                if let Some(team) = records.team_mut(country, number) {
                    team.put::<u8>(FAN_BITS, team.get::<u8>(FAN_BITS) | ROLLED);
                }
            }
        }
        let team = records.team_mut(club.0, club.1).unwrap();
        team.set_humans([0, 1]);
        team.put::<u8>(FAN_BITS, team.get::<u8>(FAN_BITS) & !ROLLED);
        drop(team);
        let under = crate::league::above_target(&records, &league, records.team(club.0, club.1).unwrap()) < 0;
        let m = &mut records.managers[0];
        m.set_confidence(100);
        m.set_confidence_ups([0, 0]);
        m.set_confidence_swings([0, 0]);
        m.set_popularity([50, 50, 50]);
        records.globals.set_humans(1);
        records.globals.set_day(200);
        let mut probe = Random::from_state(7, 9);
        let roll = probe.below(2) as i32;
        let mut dice = Random::from_state(7, 9);
        week(&mut records, &league, &mut dice);
        assert_eq!(dice.state(), probe.state(), "one roll of two fell");
        assert_eq!(
            records.managers[0].popularity()[1],
            (50 - roll - i32::from(under)) as u8,
            "the fans took the roll off, one more under the target"
        );
    }
}
