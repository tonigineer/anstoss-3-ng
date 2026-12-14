//! A manager's goodbye from his club (`FUN_006da0fe`, behind
//! `FUN_006da1ac` at a career's end, reason 4): first the club notes the
//! departure (`FUN_005dfec7`) in the list of departures waiting to be
//! shown (`DAT_00a2ea68`, ten slots of 0x18 bytes). The day's loop
//! (`FUN_006da3a9`) takes them out (`FUN_005dfe23`): one that is to be
//! shown and whose day has come goes to its manager as message 0x108,
//! the dismissal dialog `CEntlassung` (`FUN_00494339`), and every slot is
//! cleared either way. No save keeps the list.

use crate::records::Records;

/// The slots of the list (`FUN_005dfdd5` looks at ten).
pub const SLOTS: usize = 10;

/// The career record's club stations: their count and their rows, each
/// with the championships won there at +0x18 (`FUN_006fe2e3` reading
/// +0x1dc of the last).
const CLUB_STATIONS: usize = 0x1c2;
const CLUBS_AT: usize = 0x1c4;
const STATION: usize = 0x1c;
const WON_CHAMPIONSHIPS: usize = 0x18;

/// One departure (`FUN_005dfd08`'s slot; word 0, the slot's use, is 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Notice {
    /// The manager's number (manager +0x1a, word 1).
    pub manager: i16,
    /// Word 2: 3 at the career's end.
    pub kind: i16,
    /// Why he goes (word 3): 4 at the career's end.
    pub reason: i16,
    /// The club he leaves (club +0x104 and +0x103, words 4 and 5).
    pub country: u8,
    pub number: u16,
    /// His championships at that club: the mark of his last club station
    /// in the career record (`FUN_006fe2e3(manager, -1)`, word 6).
    pub championships: u8,
    /// The days since he signed with it (`FUN_006fe28c`, word 7).
    pub days: i16,
    /// The day it is noted on (`DAT_00b5cbd4`, word 8).
    pub day: i16,
    /// Whether and how it is shown (word 9): 0 keeps it from showing.
    pub shown: u16,
    /// The dword at word 10.
    pub extra: u32,
}

/// The list of departures (`DAT_00a2ea68`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notices {
    slots: [Option<Notice>; SLOTS],
}

impl Notices {
    /// Into the first free slot (`FUN_005dfdd5`); with all ten taken the
    /// notice is dropped.
    pub fn post(&mut self, notice: Notice) -> bool {
        match self.slots.iter_mut().find(|s| s.is_none()) {
            Some(slot) => {
                *slot = Some(notice);
                true
            }
            None => false,
        }
    }

    /// The day's turn (`FUN_005dfe23`): the notices to be shown whose day
    /// has come, in slot order; the list is empty afterwards.
    pub fn due(&mut self, today: i16) -> Vec<Notice> {
        self.slots
            .iter_mut()
            .filter_map(Option::take)
            .filter(|n| n.shown != 0 && n.day <= today)
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }
}

/// The tone `CEntlassung`'s init (`FUN_00494624`) picks for the notice,
/// counting the speech it shows up from its game text 3083 — the chain
/// over the notice's reason, its championships and days, the league's
/// matchdays played (G+0x16, none below the sixth level, `FUN_00692744`),
/// the club's place (+0x132), the man's unrest (+0x180) and level
/// (+0x23), and the title his club won (team +0x110 bit 1,
/// `FUN_0069a161`); the three random tones draw on the game's random as
/// the original does.
///
/// The init also reads the standing of the club among its league's
/// clubs (`FUN_00775f3c`, which `FUN_00775e0a` walks up from its place
/// and returns nought or the number of clubs it passes, never below
/// nought); the init's two branches on that verdict below -3 and below
/// -1 stand dead for every club and are left out here.
pub fn dismissal_tone(records: &Records, notice: &Notice, random: &mut crate::random::Random) -> i16 {
    const TEAM_ACHIEVEMENTS: usize = 0x110;
    const WON_TITLE: u16 = 0x1;
    // The expiry's two reasons stand in the message instead of a
    // speech; the init reads no chain for them and draws nothing.
    if matches!(notice.reason, 1 | 2) {
        return 0;
    }
    let slot = usize::try_from(notice.manager - 1).unwrap_or(usize::MAX);
    let team = records.team(u16::from(notice.country), notice.number);
    let played = team
        .filter(|t| t.level() < 6)
        .and_then(|t| crate::opponent::League::of(records, u16::from(t.country()), t.level()))
        .map_or(0, |l| i32::try_from(l.played()).unwrap_or(0));
    let (days, champ) = (i32::from(notice.days), i32::from(notice.championships));
    let place = team.map_or(0, |t| u32::from(t.table_place()));
    let unrest = records.managers.get(slot).map_or(0, |m| i32::from(m.unrest_count()));
    let level = records.managers.get(slot).map_or(0, |m| u32::from(m.level()));
    let title = team.is_some_and(|t| t.get::<u16>(TEAM_ACHIEVEMENTS) & WON_TITLE != 0);
    let mut below = |n| i16::try_from(random.below(n)).unwrap_or(0);
    if notice.reason == 4 && unrest <= 2 && !title {
        0
    } else if notice.reason == 4 {
        1
    } else if notice.reason == 6 && champ >= 3 {
        2
    } else if notice.reason == 6 {
        3
    } else if days >= 0x709 && champ >= 3 {
        4
    } else if days >= 0x709 {
        5
    } else if days >= 0x2d1 {
        6
    } else if played >= 6 && played <= 0x18 && place >= 0x11 {
        7 + below(2)
    // The init reads the standing verdict (`FUN_00775f3c`) here and
    // below it; its walk returns nought or a count above nought, so
    // its branches on below -3 (9 + a draw) and below -1 (12) are dead.
    } else if days < 0x3c {
        15 + below(3)
    } else if level >= 0xb {
        18
    } else if days < 0x169 {
        19
    } else {
        20
    }
}

/// The day number of a date (`FUN_00675795`, called as
/// `FUN_00675e49(day, month, year)`): March is the year's first month.
pub(crate) fn day_number(day: i32, month: i32, year: i32) -> i32 {
    let (month, year) = if month < 3 { (month + 9, year - 1) } else { (month - 3, year) };
    (year / 100) * 146_097 / 4 + (year % 100) * 1461 / 4 + 719_469 + day + (month * 153 + 2) / 5
}

/// The days since the human in `slot` signed with his club
/// (`FUN_006fe28c`): today's day number less that of his signing.
pub(crate) fn days_at_club(records: &Records, slot: usize) -> i32 {
    let [d, m, y] = records.globals.date().map(|w| i32::from(w as i16));
    records.managers.get(slot).map_or(0, |mgr| {
        day_number(d, m, y)
            - day_number(
                i32::from(mgr.signed_day() as i8),
                i32::from(mgr.signed_month() as i8),
                i32::from(mgr.signed_year() as i16),
            )
    })
}

/// The notice the club of `country` and `number` gives of the human in
/// `slot` leaving it (`FUN_005dfec7(manager, club, reason, kind, shown,
/// extra)`), stamped with today's day and date.
pub fn notice(
    records: &Records,
    slot: usize,
    (country, number): (u8, u16),
    reason: i16,
    kind: i16,
    shown: u16,
    extra: u32,
) -> Notice {
    let championships = records
        .career(slot)
        .and_then(|car| {
            let last = usize::from(*car.get(CLUB_STATIONS)?).checked_sub(1)?;
            car.get(CLUBS_AT + last * STATION + WON_CHAMPIONSHIPS).copied()
        })
        .unwrap_or(0);
    let days = days_at_club(records, slot);
    Notice {
        manager: slot as i16 + 1,
        kind,
        reason,
        country,
        number,
        championships,
        days: days as i16,
        day: records.globals.day() as i16,
        shown,
        extra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_numbers_count_days() {
        assert_eq!(day_number(1, 3, 2025) - day_number(28, 2, 2025), 1);
        assert_eq!(day_number(1, 1, 2026) - day_number(1, 1, 2025), 365);
        assert_eq!(day_number(1, 3, 2024) - day_number(28, 2, 2024), 2);
    }

    #[test]
    fn ten_slots_and_the_day_takes_them_all() {
        let mut list = Notices::default();
        let at = |day, shown| Notice { day, shown, ..Default::default() };
        for i in 0..SLOTS {
            assert!(list.post(at(i as i16, u16::from(i % 2 == 0))));
        }
        assert!(!list.post(at(0, 1)), "an eleventh is dropped");
        let shown = list.due(4);
        assert_eq!(shown.iter().map(|n| n.day).collect::<Vec<_>>(), vec![0, 2, 4]);
        assert!(list.is_empty(), "the later and the silent are cleared as well");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_club_notes_his_departure() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let records = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let slot = records.globals.slots().iter().position(|&s| s > 0).unwrap();
        let mgr = &records.managers[slot];
        let club = (mgr.country() as u8, mgr.team());
        assert_ne!(club.0, 0, "the human has a club");
        let n = notice(&records, slot, club, 4, 3, 0x80, 0);
        assert_eq!((n.manager, n.kind, n.reason, n.shown), (slot as i16 + 1, 3, 4, 0x80));
        assert_eq!((n.country, n.number), club);
        assert_eq!(n.day, records.globals.day() as i16);
        assert!(n.days >= 0, "signed before today: {}", n.days);
        let car = records.career(slot).unwrap();
        let count = usize::from(car[CLUB_STATIONS]);
        let expected = if count == 0 { 0 } else { car[CLUBS_AT + (count - 1) * STATION + WON_CHAMPIONSHIPS] };
        assert_eq!(n.championships, expected);
    }

    /// Save A's human's club with its league's matchdays past the branch
    /// window, its place, title, and his unrest and level all set: the
    /// tone his notice picks walks the init's chain — the quiet farewell
    /// and the loud one, the championships, the long service, the deep
    /// place drawing, the young spell drawing, and the rest by level
    /// and days — while the expiry's two reasons take no chain at all.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_tone_walks_the_notice_and_the_club() {
        use a3_files::an3::Save;
        const LEAGUE_AT: u32 = 0x1a09d48;
        const LEAGUE_FIELDS: usize = 0x30;
        const PLAYED: usize = 0x16;
        const ACHIEVEMENTS: usize = 0x110;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let save = dir.parent().unwrap().join("saves-kept/A.an3");
        if !save.exists() {
            eprintln!("no A among the saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&save).unwrap()).unwrap();
        let slot = records.globals.slots().iter().position(|&s| s > 0).unwrap();
        let (country, number) = {
            let m = &records.managers[slot];
            (m.country(), m.team())
        };
        let level = records.team(country, number).expect("the human's club").level();
        if level < 6 {
            let index = records.countries.first_league(usize::from(country)) + i16::from(level);
            let block = records.block_mut(&format!("{LEAGUE_AT:#x}[{index}]")).unwrap();
            block[LEAGUE_FIELDS + PLAYED..LEAGUE_FIELDS + PLAYED + 2].copy_from_slice(&12i16.to_le_bytes());
        }
        records.managers[slot].set_unrest_count(0);
        records.managers[slot].set_level(5);
        records.team_mut(country, number).unwrap().put::<u16>(ACHIEVEMENTS, 0);
        records.team_mut(country, number).unwrap().set_table_place(3);
        let notice = |reason, championships, days| Notice {
            manager: slot as i16 + 1,
            kind: 3,
            reason,
            country: country as u8,
            number,
            championships,
            days,
            day: 1,
            shown: 1,
            extra: 0,
        };
        let tone = |records: &Records, n: &Notice| dismissal_tone(records, n, &mut crate::random::Random::from_state(7, 9));

        let quiet = notice(4, 0, 100);
        assert_eq!(tone(&records, &quiet), 0, "reason 4, no unrest, no title");
        records.managers[slot].set_unrest_count(3);
        assert_eq!(tone(&records, &quiet), 1, "unrest of three or more");
        records.managers[slot].set_unrest_count(0);
        records.team_mut(country, number).unwrap().put::<u16>(ACHIEVEMENTS, 1);
        assert_eq!(tone(&records, &quiet), 1, "a title won, however quiet the man");
        records.team_mut(country, number).unwrap().put::<u16>(ACHIEVEMENTS, 0);
        assert_eq!(tone(&records, &notice(6, 3, 0)), 2, "championships in hand");
        assert_eq!(tone(&records, &notice(6, 2, 0)), 3, "but a pair of them");
        assert_eq!(tone(&records, &notice(3, 3, 0x709)), 4, "long service and titles");
        assert_eq!(tone(&records, &notice(3, 0, 0x709)), 5, "long service alone");
        assert_eq!(tone(&records, &notice(3, 0, 0x2d1)), 6, "past two seasons");
        let middle = notice(3, 0, 0x100);
        if level < 6 {
            records.team_mut(country, number).unwrap().set_table_place(0x11);
            let t = tone(&records, &middle);
            assert!(matches!(t, 7 | 8), "deep in the table at matchday 30, got {t}");
        }
        records.team_mut(country, number).unwrap().set_table_place(3);
        assert_eq!(tone(&records, &middle), 19, "a youngish spell, no story in it");
        records.managers[slot].set_level(0xb);
        assert_eq!(tone(&records, &middle), 18, "a trainer of eleven levels or more");
        records.managers[slot].set_level(5);
        assert_eq!(tone(&records, &notice(3, 0, 0x169)), 20, "half a season and nothing said");
        let young = notice(3, 0, 0x30);
        assert!(matches!(tone(&records, &young), 15 | 16 | 17), "under sixty days draws its tone");
        assert_eq!(tone(&records, &notice(1, 0, 0x30)), 0, "the expiry's word needs no chain");
        assert_eq!(tone(&records, &notice(2, 0, 0x30)), 0, "nor its other one");
    }
}
