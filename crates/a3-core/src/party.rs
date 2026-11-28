//! The parties a human manager booked in his year calendar (entry kind 7,
//! its +4 the party's value; JAHRESKALENDER.md 2.4), held on their day:
//! the planners' pump (`FUN_0072fd53`, from the human clubs' day
//! `FUN_0064f981` after the training) hands a manager with a club his
//! day's party (`FUN_005f1208`), and `FUN_005f0a47` holds it. Whatever
//! the party, the week's message takes text 3661 and the manager's last
//! name ("%s %s", `FUN_0064f405`).
//!
//! The "Vereinsfest" (value 0): the club's count of them (club +0xdf8
//! bits 5 to 7, team +0x308, `FUN_00698e92`, up to 7) goes one up and
//! the team's mood moves by the table at `0x88e1c8` for the count before
//! — five if the mood stands under a hundred (club +0x9e) — telling the
//! squad ([`crate::interview::team_mood`], `FUN_007147ce`); every man of
//! the squad loses ten freshness points (`FUN_0074b2ee`, `FUN_005e5f40`
//! on the handle's +0x18, a hundredth a point, within 0 and 10 000);
//! the event comes up in the window with a picture (dialog 360): code
//! 0x54 and text 0x3a2 when the mood rose, else 0x53 and 0x3a3. The
//! fifth one's headline (`FUN_00789c32(7, 0x625, …)`) is not posted, as
//! no headline is yet.
//!
//! The Italian dinner (2) costs 2 000 (`DAT_00a3b3dc`) and counts up to
//! three (team +0x8e8 bits 0 and 1, `FUN_00699835`); up to the second
//! it brings two men at odds together ([`at_odds`], `FUN_005ecf3b`), the
//! one making up with the other (`FUN_00703d61`) and the news naming
//! both (code 0x63, text 0x62f; none to bring together 0x62e), the third
//! on only says so (0x630). The association's party (5) costs 50 000
//! (`DAT_00a3b38c`); the first (team +0x8e8 bits 4 and 5, `FUN_00699a5b`)
//! tells one of two texts on a toss (0x64c, 0x64b), any later one
//! tells 0x64d.
//!
//! Not ported yet, and drawing in the original: the "Saufabend" (1), the
//! Christmas party (3) and the season's end party (4), with their costs
//! (club +0x2c0) and their own counters.

use crate::event_text::Posted;
use crate::mood::MoodTables;
use crate::random::Random;
use crate::records::Records;

/// The calendar's party entry and the "Vereinsfest" among its values.
pub const CALENDAR_PARTY: u8 = 7;
const CLUB_PARTY: u16 = 0;
/// The week's message of a party day (`FUN_00730300(0xe4d)`).
pub const MESSAGE: u16 = 0xe4d;
/// The club's flags (club +0xdf8, team +0x308) and the count of club
/// parties in its bits 5 to 7.
const CLUB_FLAGS: usize = 0x308;
const PARTIES_SHIFT: u32 = 5;
const PARTIES: u32 = 7 << PARTIES_SHIFT;
/// The mood a club party brings by how many were held before (`0x88e1c8`),
/// and what it brings a team in a mood under a hundred.
const MOOD_BY_COUNT: [i32; 8] = [25, 15, 10, 5, 0, -5, -5, -5];
const LOW_MOOD: i32 = 100;
const LOW_MOOD_LIFT: i32 = 5;
/// The freshness points the squad leaves at the party.
const TIRED: i32 = 10;
const FRESH_MOST: i32 = 10_000;
/// The picture events' code and text: the party went down well, or not.
const LIKED: (u16, u16) = (0x54, 0x3a2);
const DISLIKED: (u16, u16) = (0x53, 0x3a3);

/// Holds the party of value `party` for the human club `club`, and gives
/// the event it posts.
pub fn hold(records: &mut Records, mood: &MoodTables, club: (u8, i16), party: u16, random: &mut Random) -> Option<Posted> {
    match party {
        CLUB_PARTY => {}
        DINNER => return dinner(records, (u16::from(club.0), club.1 as u16), random),
        ASSOCIATION_PARTY => return association_party(records, (u16::from(club.0), club.1 as u16), random),
        _ => return None,
    }
    let (country, number) = (u16::from(club.0), club.1 as u16);
    let team = records.team_mut(country, number)?;
    let flags: u32 = team.get(CLUB_FLAGS);
    let held = (flags & PARTIES) >> PARTIES_SHIFT;
    team.put(CLUB_FLAGS, flags & !PARTIES | (held + 1).min(7) << PARTIES_SHIFT);
    let by = if i32::from(team.mood()) < LOW_MOOD { LOW_MOOD_LIFT } else { MOOD_BY_COUNT[held as usize] };
    let squad = team.players();
    crate::interview::team_mood(records, mood, club, by);
    for id in squad {
        if let Some(p) = records.player_mut(id) {
            let mut fresh = p.freshness();
            fresh[0] = (i32::from(fresh[0]) - TIRED * 100).clamp(0, FRESH_MOST) as i16;
            p.set_freshness(fresh);
        }
    }
    let (code, text) = if by < 1 { DISLIKED } else { LIKED };
    Some(Posted::plain((country, number), code, text))
}

/// The parties' values: the Italian dinner and the association's party.
const DINNER: u16 = 2;
const ASSOCIATION_PARTY: u16 = 5;
/// The club's other costs (club +0x2c0) a party goes to, and what the
/// dinner and the association's party cost (`DAT_00a3b3dc`, `DAT_00a3b38c`).
const COSTS: usize = 0x2c0 + crate::finances::CLUB_TO_TEAM;
const DINNER_COST: i32 = 2_000;
const ASSOCIATION_COST: i32 = 50_000;
/// The team's party counters (+0x8e8): the dinners in bits 0 and 1, the
/// association's parties in bits 4 and 5, three at most.
const PARTY_COUNTS: usize = 0x8e8;
const DINNERS: (u32, u8) = (0, 3);
const ASSOCIATION_PARTIES: (u32, u8) = (4, 3);
const COUNTED_MOST: u8 = 3;
/// The news a party posts (code 0x63, the plain text window): the dinner
/// with two men made up, with none to, and once too often; the
/// association's party once too often.
const PARTY_NEWS: u16 = 0x63;
const DINNER_MADE_UP: u16 = 0x62f;
const DINNER_NONE: u16 = 0x62e;
const DINNER_AGAIN: u16 = 0x630;
/// The association's first party by the toss: nought 0x64c, one 0x64b.
const ASSOCIATION_TOSSED: [u16; 2] = [0x64c, 0x64b];
const ASSOCIATION_AGAIN: u16 = 0x64d;
/// The men the pick looks at: no manager's own record (ids over 0x4268),
/// 35 at most.
const MANAGERS_FROM: u16 = 0x4268;
const AT_ODDS_MOST: usize = 0x23;

/// The party's cost booked with the club's other costs.
fn pay(records: &mut Records, (country, number): (u16, u16), cost: i32) {
    if let Some(team) = records.team_mut(country, number) {
        let costs: i32 = team.get(COSTS);
        team.put(COSTS, costs.wrapping_add(cost));
    }
}

/// One more of a party on the team's counter, three at most
/// (`FUN_00699835`, `FUN_00699a5b`), and the count before.
fn count_up(records: &mut Records, (country, number): (u16, u16), (shift, mask): (u32, u8)) -> u8 {
    let Some(team) = records.team_mut(country, number) else { return 0 };
    let counts: u8 = team.get(PARTY_COUNTS);
    let before = (counts >> shift) & mask;
    team.put(PARTY_COUNTS, counts & !(mask << shift) | (before + 1).min(COUNTED_MOST) << shift);
    before
}

/// Two men of the squad at odds (`FUN_005ecf3b`): of those who hate a
/// team-mate (R+0x206) or dislike one first (R+0x1fe), one drawn, and
/// the one he hates, else the first he dislikes, if he plays here.
fn at_odds(records: &Records, (country, number): (u16, u16), random: &mut Random) -> Option<(u16, u16)> {
    let squad = records.team(country, number)?.players();
    let odds: Vec<u16> = squad
        .iter()
        .copied()
        .filter(|&id| id <= MANAGERS_FROM && records.player(id).is_some_and(|p| p.hates() != 0 || p.dislikes()[0] != 0))
        .take(AT_ODDS_MOST)
        .collect();
    let one = *odds.get(random.below(odds.len() as u32) as usize)?;
    let p = records.player(one)?;
    let here = |id: u16| (id != 0 && squad.contains(&id)).then_some(id);
    Some((one, here(p.hates()).or_else(|| here(p.dislikes()[0]))?))
}

/// The Italian dinner (`FUN_005f0a47`'s case 2).
fn dinner(records: &mut Records, club: (u16, u16), random: &mut Random) -> Option<Posted> {
    pay(records, club, DINNER_COST);
    if count_up(records, club, DINNERS) + 1 >= COUNTED_MOST {
        return Some(Posted::plain(club, PARTY_NEWS, DINNER_AGAIN));
    }
    let Some((one, other)) = at_odds(records, club, random) else {
        return Some(Posted::plain(club, PARTY_NEWS, DINNER_NONE));
    };
    crate::talk::make_up(records, one, other);
    Some(Posted { club, code: PARTY_NEWS, text: DINNER_MADE_UP, fill: crate::event_text::Fill::Numbered(one, other) })
}

/// The association's party (`FUN_005f0a47`'s case 5).
fn association_party(records: &mut Records, club: (u16, u16), random: &mut Random) -> Option<Posted> {
    pay(records, club, ASSOCIATION_COST);
    let held = records.team(club.0, club.1).map_or(0, |t| (t.get::<u8>(PARTY_COUNTS) >> ASSOCIATION_PARTIES.0) & ASSOCIATION_PARTIES.1);
    if held != 0 {
        return Some(Posted::plain(club, PARTY_NEWS, ASSOCIATION_AGAIN));
    }
    count_up(records, club, ASSOCIATION_PARTIES);
    let text = ASSOCIATION_TOSSED[random.below(2) as usize];
    Some(Posted::plain(club, PARTY_NEWS, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Save A's club party on day 70: Union's squad a thousand hundredths
    /// fresher no more, its count of parties one up and the mood moved by
    /// the table for the count it stood at, the event the picture one.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_club_party_tires_the_squad_and_lifts_the_mood() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else { return };
        let dir = std::path::PathBuf::from(dir);
        let Ok(save) = a3_files::an3::Save::read(&dir.parent().unwrap().join("saves-kept/A.an3")) else {
            eprintln!("no A among the saves");
            return;
        };
        let mut records = Records::from_save(save).unwrap();
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let mood = MoodTables::load(&exe).unwrap();
        let slot = records.human_slot(0).unwrap();
        assert_eq!(records.calendars[slot].day(70).kind, CALENDAR_PARTY);
        assert_eq!(records.calendars[slot].day(70).player, CLUB_PARTY);
        let manager = &records.managers[slot];
        let club = (manager.country() as u8, manager.team() as i16);
        let team = records.team(u16::from(club.0), club.1 as u16).unwrap();
        let (flags, before): (u32, u8) = (team.get(CLUB_FLAGS), team.mood());
        let held = (flags & PARTIES) >> PARTIES_SHIFT;
        let squad = team.players();
        let fresh: Vec<i16> = squad.iter().map(|&id| records.player(id).unwrap().freshness()[0]).collect();
        let mut random = Random::from_state(4711, 815);
        let posted = hold(&mut records, &mood, club, CLUB_PARTY, &mut random).unwrap();
        let team = records.team(u16::from(club.0), club.1 as u16).unwrap();
        assert_eq!((team.get::<u32>(CLUB_FLAGS) & PARTIES) >> PARTIES_SHIFT, held + 1);
        let by = if before < 100 { 5 } else { MOOD_BY_COUNT[held as usize] };
        assert_eq!(i32::from(team.mood()), (i32::from(before) + by).clamp(0, 200));
        for (&id, &was) in squad.iter().zip(&fresh) {
            assert_eq!(records.player(id).unwrap().freshness()[0], (was - 1000).max(0), "{id}");
        }
        assert_eq!((posted.code, posted.text), if by < 1 { DISLIKED } else { LIKED });
        // Day 77's Italian dinner: its cost with the other costs, one more
        // dinner counted, and the two men it brings together made up.
        assert_eq!(records.calendars[slot].day(77).player, DINNER);
        let at = (u16::from(club.0), club.1 as u16);
        let team = records.team(at.0, at.1).unwrap();
        let (costs, counts): (i32, u8) = (team.get(COSTS), team.get(PARTY_COUNTS));
        let pair = at_odds(&records, at, &mut random.clone()).expect("men at odds in Union");
        let posted = hold(&mut records, &mood, club, DINNER, &mut random).unwrap();
        let team = records.team(at.0, at.1).unwrap();
        assert_eq!(team.get::<i32>(COSTS), costs + DINNER_COST);
        assert_eq!(team.get::<u8>(PARTY_COUNTS) & 3, (counts & 3) + 1);
        assert_eq!((posted.code, posted.text), (PARTY_NEWS, DINNER_MADE_UP));
        assert!(matches!(posted.fill, crate::event_text::Fill::Numbered(one, other) if (one, other) == pair));
        let one = records.player(pair.0).unwrap();
        assert!(one.hates() != pair.1 && !one.dislikes().contains(&pair.1), "{pair:?} made up");
        // The association's party: the first a toss, the next said again.
        let posted = hold(&mut records, &mood, club, ASSOCIATION_PARTY, &mut random).unwrap();
        assert!(ASSOCIATION_TOSSED.contains(&posted.text));
        let posted = hold(&mut records, &mood, club, ASSOCIATION_PARTY, &mut random).unwrap();
        assert_eq!(posted.text, ASSOCIATION_AGAIN);
        let team = records.team(at.0, at.1).unwrap();
        assert_eq!(team.get::<i32>(COSTS), costs + DINNER_COST + 2 * ASSOCIATION_COST);
    }
}
