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
//! Not ported yet, and drawing in the original: the "Saufabend" (1), the
//! Italian dinner (2), the Christmas party (3), the season's end party
//! (4) and the association's party (5), with their costs (club +0x2c0)
//! and their own counters (team +0x8e8).

use crate::event_text::Posted;
use crate::mood::MoodTables;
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
pub fn hold(records: &mut Records, mood: &MoodTables, club: (u8, i16), party: u16) -> Option<Posted> {
    if party != CLUB_PARTY {
        return None;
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
        let posted = hold(&mut records, &mood, club, CLUB_PARTY).unwrap();
        let team = records.team(u16::from(club.0), club.1 as u16).unwrap();
        assert_eq!((team.get::<u32>(CLUB_FLAGS) & PARTIES) >> PARTIES_SHIFT, held + 1);
        let by = if before < 100 { 5 } else { MOOD_BY_COUNT[held as usize] };
        assert_eq!(i32::from(team.mood()), (i32::from(before) + by).clamp(0, 200));
        for (&id, &was) in squad.iter().zip(&fresh) {
            assert_eq!(records.player(id).unwrap().freshness()[0], (was - 1000).max(0), "{id}");
        }
        assert_eq!((posted.code, posted.text), if by < 1 { DISLIKED } else { LIKED });
        assert!(hold(&mut records, &mood, club, 2).is_none(), "the Italian dinner waits");
    }
}
