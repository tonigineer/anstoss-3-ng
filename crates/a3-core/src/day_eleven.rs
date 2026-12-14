//! The league's Elf des Tages as a matchday picks it, and what it leaves
//! on its men at the day's end (`FUN_007108d3`).
//!
//! A league's eleven (0x2c bytes at `DAT_00b1300c` + its index × 0x2c in
//! the lists block, [`crate::statistics::day_eleven`]) holds eleven ids,
//! the number of the club each played for (+0x16) and the score that won
//! him his place (+0x21). The league's first match of the day clears it
//! (`FUN_00635aaf` → `FUN_00639b50`); each of its matches then offers
//! both sides' men (`FUN_005dc8ef`): first each side's keeper of the
//! line-up for the first place (`FUN_005dcea5`), then the men of the home
//! squad who stood from the kick-off, then the away squad's, each by the
//! kind of position he played (the record's +0x25d) for the places of
//! the slot's formation whose kind fits, taking the first whose score he
//! beats. After the day's reports (`FUN_005dd992` → `FUN_005dd7cb`) every
//! man of the eleven of each league played counts one more such day, a
//! man in poor form may grow fonder of his team, and those of a
//! country's first league go into its Elf des Jahres.

use crate::lineup::Tables;
use crate::random::Random;
use crate::records::Records;
use crate::statistics::{DAY_ELEVEN, DAY_ELEVEN_LEAGUE, LISTS, YEAR_ELEVEN};

/// An eleven's rows: the ids, the clubs' numbers, the scores.
const PLACES: usize = 11;
const CLUBS: usize = 0x16;
const SCORES: usize = 0x21;
/// The kind of position he played (his live +0x28, saved at +0x25d).
const PLAYED_KIND: usize = 0x25d;
/// His match bits' kick-off mark (the live +0x57's bit 0).
const STARTED: u8 = 1;
/// The minutes a man must have played to be picked (more than these;
/// a striker's fewer), and a keeper's under which his score halves.
const FULL_MINUTES: u8 = 0x4a;
const STRIKER_MINUTES: u8 = 0x2c;
const KEEPER_MINUTES: u8 = 0x50;
/// The kinds of position the picking tells apart (the record's +0x25d).
const LIBERO: u8 = 2;
const STOPPER: u8 = 3;
const DEFENSIVE_MIDFIELD: u8 = 8;
const STRIKER: u8 = 10;
/// Under this form today (`FUN_006ff037`) a man of the eleven draws for
/// more contentment with the team (`FUN_00700a6d(1)`).
const POOR_FORM: i32 = 0xf;
const TEAM: usize = 1;
/// A second count of his days in the eleven (`FUN_00704890`), beside
/// the season's (+0x268); no reader traced.
const ELEVENS: usize = 0x2a2;

/// The league's eleven, read and written in the lists block.
fn eleven_mut(records: &mut Records, index: usize) -> Option<&mut [u8]> {
    let from = DAY_ELEVEN + index * DAY_ELEVEN_LEAGUE;
    records.block_mut(LISTS)?.get_mut(from..from + DAY_ELEVEN_LEAGUE)
}

/// The league's first match of the day clears its eleven, a league of a
/// country the game follows only (`FUN_00635aaf`).
pub fn clear(records: &mut Records, (nation, level): (u16, u8)) {
    let Some(index) = crate::statistics::league_of(records, nation, level) else { return };
    if let Some(e) = eleven_mut(records, index) {
        e.fill(0);
    }
}

/// A side of the match as the picking reads it: its club's number, its
/// goals and plain chances (the match record's +0xe/+0x10 and
/// +0x95/+0x289), and the foe's.
#[derive(Clone, Copy)]
struct Side {
    team: u16,
    goals: i16,
    chances: i16,
    conceded: i16,
    foe_chances: i16,
}

/// One league match offers both sides' men for the league's eleven
/// (`FUN_005dc8ef(record, home, away, league)`): `goals` and `chances`
/// home first.
pub fn after_match(
    records: &mut Records,
    pitch: &Tables,
    (nation, level): (u16, u8),
    (home, away): (u16, u16),
    goals: [u8; 2],
    chances: [u8; 2],
) {
    let Some(index) = crate::statistics::league_of(records, nation, level) else { return };
    let slot = usize::from(records.countries.slot(usize::from(nation)));
    let kinds = pitch.eleven_kinds(slot);
    let [g, c] = [goals.map(i16::from), chances.map(i16::from)];
    let sides = [
        Side { team: home, goals: g[0], chances: c[0], conceded: g[1], foe_chances: c[1] },
        Side { team: away, goals: g[1], chances: c[1], conceded: g[0], foe_chances: c[0] },
    ];
    let Some(mut eleven) = eleven_mut(records, index).map(|e| <[u8; DAY_ELEVEN_LEAGUE]>::try_from(&*e).unwrap())
    else {
        return;
    };
    for side in sides {
        keeper(records, nation, side, &mut eleven);
    }
    for side in sides {
        let Some(t) = records.team(nation, side.team) else { continue };
        for id in t.players() {
            let Some(p) = records.player(id) else { continue };
            if p.match_bits() & STARTED == 0 {
                continue;
            }
            let man = Man {
                id,
                club: side.team as u8,
                kind: p.get::<u8>(PLAYED_KIND),
                minutes: p.minutes(),
                grade: i16::from(p.grade() & 0xf),
                goals: i16::from(p.last_goals()),
                assists: i16::from(p.last_assists()),
            };
            field_man(&man, side, &kinds, &pitch.eleven_rows, &mut eleven);
        }
    }
    if let Some(e) = eleven_mut(records, index) {
        e.copy_from_slice(&eleven);
    }
}

/// The score a place holds.
fn score(eleven: &[u8], place: usize) -> i16 {
    i16::from(eleven[SCORES + place])
}

fn take(eleven: &mut [u8], place: usize, id: u16, club: u8, score: u8) {
    eleven[2 * place..2 * place + 2].copy_from_slice(&id.to_le_bytes());
    eleven[CLUBS + place] = club;
    eleven[SCORES + place] = score;
}

/// The side's keeper of the line-up (the club's +0xa9a) for the first
/// place (`FUN_005dcea5`): the foe's chances over the goals he let in
/// (two more than its chances with none), five for each grade better
/// than six (his grade's twice in the low four bits, halved), halved
/// under eighty minutes; none without a grade.
fn keeper(records: &Records, nation: u16, side: Side, eleven: &mut [u8]) {
    let Some(id) = records.team(nation, side.team).map(|t| t.lineup()[0]).filter(|&id| id != 0) else { return };
    let Some(p) = records.player(id) else { return };
    let grade = i16::from(p.grade() & 0xf) / 2;
    if grade == 0 {
        return;
    }
    let mut value = if side.conceded == 0 { side.foe_chances + 2 } else { side.foe_chances / side.conceded };
    value = value.wrapping_add((6 - grade) * 5);
    if p.minutes() < KEEPER_MINUTES {
        value /= 2;
    }
    if score(eleven, 0) < value {
        take(eleven, 0, id, side.team as u8, value as u8);
    }
}

/// What the picking reads of a man who stood from the kick-off.
struct Man {
    id: u16,
    club: u8,
    kind: u8,
    minutes: u8,
    grade: i16,
    goals: i16,
    assists: i16,
}

/// A man who stood from the kick-off, by the kind he played
/// (`FUN_005dc8ef`'s switch): played long enough with a grade, he scores
/// his goals and assists and two and a half for each grade (twice
/// counted) better than six, and the kind's own share; the first place
/// of a fitting kind whose score he beats is his.
fn field_man(man: &Man, side: Side, kinds: &[u8; PLACES], rows: &[[i16; crate::lineup::ELEVEN_ROW]; 3], eleven: &mut [u8]) {
    let enough = if man.kind == STRIKER { STRIKER_MINUTES } else { FULL_MINUTES };
    if man.minutes <= enough || man.grade == 0 {
        return;
    }
    let graded = (12 - man.grade) * 5 / 2;
    let points = man.goals + man.assists;
    // The defence's share: ten less the foe's chances without a goal let
    // in, else eight over the goals less them; halved for all but the
    // libero (`FUN_005dcfbd` against `FUN_005dd0f5`, `FUN_005dd2e4`).
    let held = |chances: i16| if side.conceded == 0 { 10 - chances } else { 8 / side.conceded - chances };
    let mut first = |kind: u8, value: i16| {
        let place = (0..PLACES).find(|&k| kinds[k] == kind && score(eleven, k) < value);
        if let Some(k) = place {
            take(eleven, k, man.id, man.club, value as u8);
        }
        place.is_some()
    };
    match man.kind {
        // the libero (`FUN_005dcfbd`)
        LIBERO => {
            first(LIBERO, held(side.foe_chances).wrapping_add(points).wrapping_add(graded));
        }
        // the stopper, failing his own a libero's place at half his
        // score (`FUN_005dd0f5`)
        STOPPER => {
            let value = held(side.foe_chances / 2).wrapping_add(points).wrapping_add(graded);
            if !first(STOPPER, value) {
                first(LIBERO, value / 2);
            }
        }
        // the full backs, on their own kind (`FUN_005dd2e4`)
        4 | 5 => {
            first(man.kind, held(side.foe_chances / 2).wrapping_add(points).wrapping_add(graded));
        }
        // the wide men and the attacking midfield (`FUN_005dd53e`): his
        // side's chances besides, and down the row of kinds he may take
        // one less a step — what he is offered held at one at the least,
        // what a place keeps the step's own, a byte below one wrapping
        6 | 7 | 9 => {
            let row = &rows[match man.kind {
                6 => 2,
                7 => 0,
                _ => 1,
            }];
            let base = man.assists.wrapping_add(man.goals).wrapping_add(side.chances).wrapping_add(graded);
            if base <= 0 {
                return;
            }
            for (step, &kind) in row.iter().enumerate() {
                let step = step as i16;
                let offered = (base - step).max(1);
                if let Some(k) = (0..PLACES).find(|&k| i16::from(kinds[k]) == kind && score(eleven, k) < offered) {
                    take(eleven, k, man.id, man.club, (base as u8).wrapping_sub(step as u8));
                    return;
                }
            }
        }
        // the defensive midfield: ten less the foe's chances
        // (`FUN_005dd435`)
        DEFENSIVE_MIDFIELD => {
            first(DEFENSIVE_MIDFIELD, (man.assists + 10 + man.goals - side.foe_chances).wrapping_add(graded));
        }
        // the striker: his goals twice, one more, half his side's goals,
        // two for each grade (`FUN_005dd6ba`)
        STRIKER => {
            let value = man.assists + man.goals * 2 + 1 + side.goals / 2 + (12 - man.grade) * 4 / 2;
            first(STRIKER, value);
        }
        _ => {}
    }
}

/// The day's end over the eleven of each league played
/// (`FUN_005dd992`): the main country's leagues in order, then the
/// first league of each other country the game follows.
pub fn day_end(records: &mut Records, played: &[(u16, u8)], random: &mut Random) {
    let globals = &records.globals;
    let main = u16::try_from(globals.main_country()).unwrap_or(0);
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let others: Vec<u16> = globals.more_countries()[..more].iter().map(|&c| c as u16).collect();
    let levels = records.countries.leagues(usize::from(main)).max(0) as u8;
    let leagues: Vec<(u16, u8)> =
        (0..levels).map(|level| (main, level)).chain(others.into_iter().map(|c| (c, 0))).collect();
    for league in leagues {
        if played.contains(&league) {
            close(records, league, random);
        }
    }
}

/// One league's eleven at the day's end (`FUN_005dd7cb`): each man counts
/// one more day in it (the handle's +0x63, the record's +0x268, and
/// +0x2a2), one in form under fifteen is drawn a half's chance to grow
/// fonder of his team by one, and a man of the first league takes his
/// count to the country's Elf des Jahres — where he stands, else into
/// his place's when he counts as many days as its man at least.
fn close(records: &mut Records, (nation, level): (u16, u8), random: &mut Random) {
    let Some(index) = crate::statistics::league_of(records, nation, level) else { return };
    let Some(eleven) = eleven_mut(records, index).map(|e| e.to_vec()) else { return };
    let slot = usize::from(records.countries.slot(usize::from(nation)));
    for place in 0..PLACES {
        let id = u16::from_le_bytes([eleven[2 * place], eleven[2 * place + 1]]);
        if id == 0 {
            continue;
        }
        let Some(p) = records.player_mut(id) else { continue };
        p.set_of_the_day(p.of_the_day().wrapping_add(1));
        p.put::<u8>(ELEVENS, p.get::<u8>(ELEVENS).wrapping_add(1));
        if crate::statistics::form_today(p) < POOR_FORM && random.below(2) != 0 {
            crate::mood::change(p, TEAM, 1);
        }
        let (count, club) = (p.of_the_day(), p.club()[1]);
        if level == 0 {
            let from = slot * DAY_ELEVEN_LEAGUE;
            let year = records.block_mut(&format!("{YEAR_ELEVEN:#x}")).and_then(|b| b.get_mut(from..from + DAY_ELEVEN_LEAGUE));
            if let Some(year) = year {
                let at = (0..PLACES).find(|&k| u16::from_le_bytes([year[2 * k], year[2 * k + 1]]) == id);
                match at {
                    Some(k) => {
                        year[SCORES + k] = count;
                        year[CLUBS + k] = club;
                    }
                    None if year[SCORES + place] <= count => take(year, place, id, club, count),
                    None => {}
                }
            }
        }
        crate::training_day::store_back(records, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A libero, a stopper and a striker of one side against the places
    /// of a formation: the stopper with no stopper's place left takes the
    /// libero's at half his score; a striker under 45 minutes stays out.
    #[test]
    fn the_men_take_the_places_their_kinds_fit() {
        let kinds = [1, 2, 3, 4, 5, 8, 6, 7, 9, 10, 10];
        let rows = [[7, 9, 8, 4, 6, 5], [9, 7, 6, 8, 4, 5], [6, 9, 8, 5, 7, 4]];
        let side = Side { team: 4, goals: 2, chances: 6, conceded: 0, foe_chances: 3 };
        let mut eleven = [0u8; DAY_ELEVEN_LEAGUE];
        let man = |id, kind, minutes, grade, goals| Man {
            id,
            club: 4,
            kind,
            minutes,
            grade,
            goals,
            assists: 0,
        };
        // a libero of grade 2 (twice 4): 10 - 3 + 0 + 20 = 27
        field_man(&man(11, LIBERO, 90, 4, 0), side, &kinds, &rows, &mut eleven);
        assert_eq!((eleven[2], eleven[CLUBS + 1], eleven[SCORES + 1]), (11, 4, 27));
        // a stopper of grade 1 with a goal: 10 - 1 + 1 + 25 = 35 on the stopper's place
        field_man(&man(12, STOPPER, 90, 2, 1), side, &kinds, &rows, &mut eleven);
        assert_eq!((eleven[4], eleven[SCORES + 2]), (12, 35));
        // a second, of 36: his own place won
        field_man(&man(13, STOPPER, 90, 2, 2), side, &kinds, &rows, &mut eleven);
        assert_eq!((eleven[4], eleven[SCORES + 2]), (13, 36));
        // a third of 70 over 36 takes it again; one of 60 then finds none
        // and halves to 30, beating the libero's 27
        field_man(&man(14, STOPPER, 90, 2, 36), side, &kinds, &rows, &mut eleven);
        field_man(&man(15, STOPPER, 90, 2, 26), side, &kinds, &rows, &mut eleven);
        assert_eq!((eleven[4], eleven[2], eleven[SCORES + 1]), (14, 15, 30));
        // strikers: one of 44 minutes stays out, one of 45 is in
        field_man(&man(16, STRIKER, 44, 4, 1), side, &kinds, &rows, &mut eleven);
        assert_eq!(eleven[18], 0);
        field_man(&man(17, STRIKER, 45, 4, 1), side, &kinds, &rows, &mut eleven);
        // 0 + 2 + 1 + 1 + 16
        assert_eq!((eleven[18], eleven[SCORES + 9]), (17, 20));
        // a wide man of kind 7 takes his row's first kind, 7
        field_man(&man(18, 7, 90, 4, 0), side, &kinds, &rows, &mut eleven);
        assert_eq!((eleven[14], eleven[SCORES + 7]), (18, 26));
    }
}
