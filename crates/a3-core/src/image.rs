//! A human manager's image, weighed as every week begins
//! (`FUN_00757da9(club, 1)`, from `FUN_0064e25b`'s loop over the human
//! clubs): the first of these that holds names it, written to his record's
//! +0x1f90 (`FUN_006a58fc`), which the honours page shows as text
//! `0x887af8[image]` (5579: "harter Hund", "Schleifer" ...).
//!
//! Nothing is weighed for a club without a human trainer (club +0x8a) or
//! while he has been at the club four weeks or less (`FUN_006fe28c`).
//! Then: a man of the squad banned (1, `FUN_00757ae2`); the season's
//! training hard (2, `FUN_00757b51`); dirty tricks above four (3,
//! `FUN_00757d68`); his week templates in the last 21 weeks clever (10,
//! `FUN_00757c99`); the media's liking of him above 89 (12,
//! `FUN_006a5a7d`); club +0xfe five or more (7) or +0xff set (8); the
//! team meetings' count above three (13, `FUN_00698e92`); his career
//! block's byte +0x19bf at 2 (4) or 0 (5) late in a season of more than
//! sixty half weeks; in the first season with +0x96 under five (14); at
//! the top standing with the career's +0x1e (17). Else one in ten it goes
//! back to nought ("kein Image"), and nine in ten it stays.
//! `FUN_00757d88`, `FUN_00757da2` and `FUN_00757d61` (11, 15, 6) always
//! say no.

use crate::random::Random;
use crate::records::Records;

/// Where the record keeps the image (`Manager` +0x1f90).
pub const IMAGE_AT: usize = 0x1f90;
/// Days at the club before the image is weighed.
const SETTLED: i32 = 28;
/// A squad man banned (R+0x26b bit 4; a national team's R+0x26c,
/// `FUN_006fefb5`).
const BANNED: u8 = 0x10;
const BAN_AT: usize = 0x26b;
const NATIONAL_BAN_AT: usize = 0x26c;
const NATIONAL: u16 = 200;
/// The week templates chosen, counted from the first season's start: the
/// template's number plus one at +4 of each 0x3a (the manager object's
/// +0x724).
const WEEK_TEMPLATES: usize = 0x870;
const WEEK: usize = 0x3a;
const LOOKED_BACK: i32 = 21;
const HARD: [i16; 3] = [1, 2, 3];
const HARD_WEEKS: i32 = 9;
const CLEVER: [i16; 5] = [4, 5, 6, 7, 9];
const CLEVER_WEEKS: i32 = 8;
/// The season's training units counted (11 to 37) and the four hard ones
/// (the club object's +0xcf6, +0xcf8, +0xce2, +0xd10), at sixty percent.
const COUNTED: std::ops::RangeInclusive<usize> = 11..=37;
const HARD_UNITS: [usize; 4] = [16, 17, 6, 29];
const HARD_SHARE: i32 = 60;
/// The dirty tricks' bits in the set pieces' word (club +0xa2, team +0xc8).
const TRICKS: u16 = 0x7000;
const TRICKS_ABOVE: u16 = 4;
/// The media's liking (the object's +0x3c, record +0x128) times his
/// third ability at his standing four times over plus eighty, in percent.
const MEDIA: usize = 2;
const MEDIA_ABOVE: i32 = 89;
/// The human club's extra bytes behind club +0xfe and +0xff.
const TEMPER_AT: usize = 0x8a3;
const TEMPER_FROM: u8 = 5;
const SOFT_AT: usize = 0x8a4;
/// The team meetings (club +0xdf8 bits 5 to 7, team +0x308).
const MEETINGS: u32 = 0xe0;
const MEETINGS_ABOVE: u32 = 3;
/// The career byte (the object's +0x17cf) and the season's bounds.
const CAREER_BYTE: usize = 0x19bf;
const HALF_WEEKS_ABOVE: u16 = 60;
const MONTH_BELOW: u16 = 4;
/// The object's +0x96 (record +0x182) in the first season.
const FIRST_SEASON_BELOW: i16 = 5;
/// The top standing, and the career block's word it wants.
const TOP: i32 = 15;
const CAREER_WORD: usize = 0x1e;
const RESET_ODDS: u32 = 10;

/// Weighs the image of the human trainer of the club (`FUN_00757da9`
/// with 1); `None` when nothing was weighed or it stays.
pub fn weigh(records: &mut Records, (country, number): (u8, i16), random: &mut Random) -> Option<i16> {
    let team = records.team(u16::from(country), u16::try_from(number).ok()?)?;
    let human = team.humans()[0];
    if human == 0 {
        return None;
    }
    let slot = usize::from(human) - 1;
    if crate::goodbye::days_at_club(records, slot) <= SETTLED {
        return None;
    }
    let m = records.managers.get(slot)?;
    let extra = usize::from(team.human()).checked_sub(1).and_then(|s| records.extras.get(s));
    let ban = if number as u16 == NATIONAL { NATIONAL_BAN_AT } else { BAN_AT };
    let week = i32::from(records.globals.day()) / 7;
    let templates = |kinds: &[i16]| -> Option<i32> {
        (week - 1 >= 8).then(|| {
            ((week - LOOKED_BACK).max(0)..week)
                .filter(|&k| kinds.contains(&m.get::<i16>(WEEK_TEMPLATES + k as usize * WEEK)))
                .count() as i32
        })
    };
    let hard = || -> bool {
        let Some(count) = templates(&HARD) else { return false };
        if count >= HARD_WEEKS {
            return true;
        }
        let units = extra.map_or([0; 39], |e| e.season_units());
        let all: i32 = COUNTED.map(|k| i32::from(units[k])).sum();
        let hard: i32 = HARD_UNITS.iter().map(|&k| i32::from(units[k])).sum();
        all >= 1 && hard * 100 / all >= HARD_SHARE
    };
    let media = || {
        let standing = m.standing().clamp(0, 15) as usize;
        let liking = i32::from(m.popularity()[MEDIA] as i8);
        (liking * (i32::from(m.abilities()[standing][2]) * 4 + 80) / 100).clamp(0, 100) > MEDIA_ABOVE
    };
    let [_, month, _] = records.globals.date();
    let late = records.globals.half_weeks() > HALF_WEEKS_ABOVE && month < MONTH_BELOW;
    let career = m.get::<u8>(CAREER_BYTE);
    let image = if team.players().iter().any(|&id| records.player(id).is_some_and(|p| p.get::<u8>(ban) & BANNED != 0)) {
        1
    } else if hard() {
        2
    } else if (team.set_pieces() & TRICKS) >> 12 > TRICKS_ABOVE {
        3
    } else if templates(&CLEVER).is_some_and(|n| n >= CLEVER_WEEKS) {
        10
    } else if media() {
        12
    } else if extra.is_some_and(|e| e.get::<u8>(TEMPER_AT) >= TEMPER_FROM) {
        7
    } else if extra.is_some_and(|e| e.get::<u8>(SOFT_AT) >= 1) {
        8
    } else if (team.training_flags() & MEETINGS) >> 5 > MEETINGS_ABOVE {
        13
    } else if career == 2 && late {
        4
    } else if career == 0 && late {
        5
    } else if records.globals.seasons() == 1 && m.second_count() < FIRST_SEASON_BELOW {
        14
    } else if m.standing() == TOP
        && usize::from(m.human())
            .checked_sub(1)
            .and_then(|h| records.career(h))
            .and_then(|c| c.get(CAREER_WORD..CAREER_WORD + 2))
            .is_some_and(|w| i16::from_le_bytes([w[0], w[1]]) != 0)
    {
        17
    } else if random.below(RESET_ODDS) == 0 {
        0
    } else {
        return None;
    };
    records.managers.get_mut(slot)?.put::<i16>(IMAGE_AT, image);
    Some(image)
}
