//! A human club's year calendar (JAHRESKALENDER.md in the RE repo): an
//! entry for every day of the season — training camps, tournaments,
//! friendlies, matches, parties and events — which the calendar screen
//! shows a month at a time, books by dragging, and changes by a click.

use std::io;

use a3_files::exe::Exe;

use crate::records::{PLANNER_DAYS, PLANNER_ENTRY, Planner, Records};

/// The kinds of days.
pub const CAMP: u8 = 1;
pub const TOURNAMENT: u8 = 2;
pub const INDOOR_TOURNAMENT: u8 = 3;
pub const BEACH_TOURNAMENT: u8 = 4;
pub const FRIENDLY: u8 = 5;
pub const MATCH: u8 = 6;
pub const PARTY: u8 = 7;
pub const EVENT: u8 = 8;
/// The last day anything may be booked on.
pub const LAST_BOOKING: usize = 336;

/// A match entry's fields: its competition code, both teams (country and
/// number), the goals, whether the result is known.
const MATCH_CODE: usize = 4;
const MATCH_HOME: usize = 8;
const MATCH_AWAY: usize = 0xc;
const MATCH_GOALS: usize = 0x10;
const MATCH_FLAGS: usize = 0x14;
const RESULT_KNOWN: u8 = 0x20;
/// A camp marker's +4: 1 its first day, 0 its last; +6 its place.
const CAMP_START: usize = 4;
const CAMP_PLACE: usize = 6;

const KINDS_AT: u32 = 0x8a8140;
const KIND_SIZE: usize = 5;
const KINDS: usize = 12;
/// A kind's columns in the table: shown, days needed, allowed in a camp,
/// deleted by a click.
const SHOWN: usize = 0;
const DAYS_NEEDED: usize = 2;
const IN_CAMP: usize = 3;
const DELETABLE: usize = 4;
const EVENTS_AT: u32 = 0x882b4c;
const EVENTS: usize = 7;
const PARTIES_AT: u32 = 0x882b5c;
const PARTIES: usize = 6;
/// The camps' places: 26 records of 0x38 bytes ([`Place`]).
const PLACES_AT: u32 = 0x8ab318;
const PLACES: u32 = 26;
const PLACE_SIZE: u32 = 0x38;
/// The places' pictures and balls, by the records' indices (a u16 every
/// four bytes).
const PLACE_PICTURES_AT: u32 = 0x88b72c;
const PLACE_PICTURES: usize = 21;
const BALL_PICTURES_AT: u32 = 0x88b780;
const BALL_PICTURES: usize = 5;
/// A group of places with one map point for all (`FUN_005cd5b7`): the
/// sub-choice offers at most this many of the others.
const GROUP_OFFERS: usize = 3;

/// A training camp's place (`DAT_008ab318`): its picture's and its ball's
/// indices, what is drunk there (0 vodka, 1 water, 2 to 4 that many
/// glasses of sparkling wine less one), the cost, its point on the world
/// map (x below 0 none), the season it opens after (below 1 always), set
/// when only the lottery's lucky season shows it, the control that stands
/// for it, its group (below 1 none), and its name's text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub picture: u8,
    pub drink: u8,
    pub ball: u8,
    pub cost: i32,
    pub at: (i16, i16),
    pub first_year: i16,
    pub lucky: bool,
    pub control: i16,
    pub group: i16,
    pub name: u16,
}

/// A day of the calendar, as stored.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Day([u8; PLANNER_ENTRY]);

impl Day {
    pub fn kind(&self) -> u8 {
        self.0[0]
    }

    fn word(&self, at: usize) -> i16 {
        i16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    /// A party's or an event's value, a camp marker's start flag.
    pub fn value(&self) -> i16 {
        self.word(4)
    }

    /// A camp's place, from 1 (0 not known).
    pub fn place(&self) -> i16 {
        self.word(CAMP_PLACE)
    }

    pub fn camp_start(&self) -> bool {
        self.kind() == CAMP && self.word(CAMP_START) != 0
    }

    /// A tournament's or friendly's club: country and number.
    pub fn club(&self) -> (u8, i16) {
        (self.0[4], self.word(6))
    }

    /// A match's competition code, teams, and result if known.
    pub fn match_code(&self) -> u32 {
        u32::from_le_bytes(self.0[MATCH_CODE..MATCH_CODE + 4].try_into().unwrap_or_default())
    }

    pub fn teams(&self) -> [(u8, i16); 2] {
        [
            (self.0[MATCH_HOME], self.word(MATCH_HOME + 2)),
            (self.0[MATCH_AWAY], self.word(MATCH_AWAY + 2)),
        ]
    }

    pub fn result(&self) -> Option<(u8, u8)> {
        (self.0[MATCH_FLAGS] & RESULT_KNOWN != 0)
            .then_some((self.0[MATCH_GOALS], self.0[MATCH_GOALS + 1]))
    }
}

/// The game's tables of the calendar.
pub struct YearTables {
    kinds: Vec<u8>,
    /// The events' and parties' texts, by their values.
    pub event_texts: Vec<u16>,
    pub party_texts: Vec<u16>,
    /// The camps' places' names, from place 1.
    pub place_texts: Vec<u16>,
    /// The camps' places, and the pictures of their places and balls.
    pub places: Vec<Place>,
    pub place_pictures: Vec<u16>,
    pub ball_pictures: Vec<u16>,
    /// The ball read for a camp's last day, whose marker names no place:
    /// the byte a place before the table's first (`DAT_008ab31a` − 0x38).
    pub no_place_ball: u8,
}

impl YearTables {
    pub fn load(exe: &Exe) -> io::Result<Self> {
        let places: Vec<Place> = (0..PLACES)
            .map(|p| {
                let b = exe.bytes(PLACES_AT + p * PLACE_SIZE, PLACE_SIZE as usize)?;
                let word = |at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
                Ok(Place {
                    picture: b[0],
                    drink: b[1],
                    ball: b[2],
                    cost: i32::from_le_bytes([b[4], b[5], b[6], b[7]]),
                    at: (word(8), word(0xa)),
                    first_year: word(0xc),
                    lucky: word(0xe) >= 1,
                    control: word(0x10),
                    group: word(0x12),
                    name: word(0x36) as u16,
                })
            })
            .collect::<io::Result<_>>()?;
        Ok(Self {
            kinds: exe.bytes(KINDS_AT, KINDS * KIND_SIZE)?.to_vec(),
            event_texts: exe.u16s(EVENTS_AT, EVENTS)?,
            party_texts: exe.u16s(PARTIES_AT, PARTIES)?,
            place_texts: places.iter().map(|p| p.name).collect(),
            places,
            place_pictures: every_fourth(exe, PLACE_PICTURES_AT, PLACE_PICTURES)?,
            ball_pictures: every_fourth(exe, BALL_PICTURES_AT, BALL_PICTURES)?,
            no_place_ball: exe.bytes(PLACES_AT - PLACE_SIZE + 2, 1)?[0],
        })
    }

    /// Whether a place may be chosen this season (`FUN_005ccf5a`): it opens
    /// after the season's year, and a lucky one only while the lottery
    /// (`DAT_00b5d174`) stands at 0.
    pub fn open(&self, place: usize, year: i32, lottery: u16) -> bool {
        self.places.get(place).is_some_and(|p| {
            (p.first_year < 1 || i32::from(p.first_year) < year) && (!p.lucky || lottery == 0)
        })
    }

    /// Whether a place's first season has come: the sub-choice tells the
    /// others "Noch nicht möglich!" (`FUN_005cd5b7`).
    pub fn begun(&self, place: usize, year: i32) -> bool {
        self.places.get(place).is_some_and(|p| p.first_year < 1 || i32::from(p.first_year) < year)
    }

    /// The other places of a place's group, at most three, in their order;
    /// none for a place without one.
    pub fn group_of(&self, place: usize) -> Vec<usize> {
        let Some(group) = self.places.get(place).map(|p| p.group).filter(|&g| g >= 1) else {
            return Vec::new();
        };
        (0..self.places.len())
            .filter(|&k| k != place && self.places[k].group == group)
            .take(GROUP_OFFERS)
            .collect()
    }

    fn of(&self, kind: u8, column: usize) -> u8 {
        self.kinds.get(usize::from(kind) * KIND_SIZE + column).copied().unwrap_or(0)
    }

    /// Whether a day's kind shows in the calendar (`FUN_0072ef9e`).
    pub fn shown(&self, kind: u8) -> bool {
        self.of(kind, SHOWN) != 0
    }

    /// Whether a click deletes it: parties and events (`FUN_0072daf8`).
    pub fn deletable(&self, kind: u8) -> bool {
        self.of(kind, DELETABLE) != 0
    }

    /// Whether the days a kind needs from a day on are all free
    /// (`FUN_0072e917`).
    pub fn free(&self, calendar: &Planner, day: usize, kind: u8) -> bool {
        let days = usize::from(self.of(kind, DAYS_NEEDED));
        (day..day + days).all(|d| d < PLANNER_DAYS && calendar.day(d).kind == 0)
    }

    /// Whether a kind may be booked during a camp: friendlies only
    /// (`FUN_0072f552`).
    pub fn allowed_in_camp(&self, kind: u8) -> bool {
        self.of(kind, IN_CAMP) != 0
    }
}

pub fn day(calendar: &Planner, day: usize) -> Day {
    Day(calendar.entry(day))
}

/// Whether a day lies in a training camp: a camp marker, or after the
/// last one marked as starting one (`FUN_0072f096`).
pub fn in_camp(calendar: &Planner, d: usize) -> bool {
    if day(calendar, d).kind() == CAMP {
        return true;
    }
    (0..d)
        .rev()
        .find(|&e| day(calendar, e).kind() == CAMP)
        .is_some_and(|e| day(calendar, e).camp_start())
}

/// From this day on the calendar has no club in a camp (`FUN_005eab71`,
/// `FUN_005eac44`).
pub const CAMP_DAYS: usize = 0x16b;

/// The place of the camp a day lies in, from 1: the last camp marker's
/// up to the day, 0 for none or for a camp's last day, whose marker names
/// none (`FUN_0072f34b`).
pub fn camp_place(calendar: &Planner, d: usize) -> i16 {
    (0..=d)
        .rev()
        .find(|&e| day(calendar, e).kind() == CAMP)
        .map_or(0, |e| day(calendar, e).place())
}

/// The level of the camp a club's calendar has it in on a day, as the
/// day's training reads it (`FUN_006504e9`): none outside a camp and
/// from [`CAMP_DAYS`] on (`FUN_005eab71`), else its place's ball
/// (`DAT_008ab31a`, `FUN_005eac44`) — on the camp's last day the byte
/// before the table's first, [`YearTables::no_place_ball`].
pub fn camp_level(tables: &YearTables, calendar: &Planner, d: usize) -> Option<u8> {
    if d >= CAMP_DAYS || !in_camp(calendar, d) {
        return None;
    }
    match camp_place(calendar, d) {
        0 => Some(tables.no_place_ball),
        place => tables.places.get(usize::try_from(place - 1).ok()?).map(|p| p.ball),
    }
}

/// A party or an event booked on a day, what else its entry held cleared
/// (`FUN_0072ede4`).
pub fn book(calendar: &mut Planner, d: usize, kind: u8, value: i16) {
    let mut entry = [0; PLANNER_ENTRY];
    entry[0] = kind;
    entry[1] = 1;
    entry[4..6].copy_from_slice(&value.to_le_bytes());
    calendar.set_entry(d, entry);
}

/// A friendly booked from a day (`FUN_0072ede4` with the drag's entry,
/// `FUN_0075f2e2`): the opponent's country and number, what else the
/// entry held cleared.
pub fn book_friendly(calendar: &mut Planner, d: usize, (country, number): (u8, i16)) {
    let mut entry = [0; PLANNER_ENTRY];
    entry[0] = FRIENDLY;
    entry[1] = 1;
    entry[4] = country;
    entry[6..8].copy_from_slice(&number.to_le_bytes());
    calendar.set_entry(d, entry);
}

/// A camp booked from a day: its first day with the place, from 1, and
/// the next as its last (`FUN_0072e973`, `FUN_0072f30d`); a click in the
/// calendar's camp column moves the end.
pub fn book_camp(calendar: &mut Planner, d: usize, place: i16) {
    for (day, start) in [(d, 1i16), (d + 1, 0)] {
        let mut entry = [0; PLANNER_ENTRY];
        entry[0] = CAMP;
        entry[1] = 1;
        entry[CAMP_START..CAMP_START + 2].copy_from_slice(&start.to_le_bytes());
        if start != 0 {
            entry[CAMP_PLACE..CAMP_PLACE + 2].copy_from_slice(&place.to_le_bytes());
        }
        calendar.set_entry(day, entry);
    }
}

/// A day's entry gone (`FUN_0072dc32`).
pub fn clear(calendar: &mut Planner, d: usize) {
    calendar.set_entry(d, [0; PLANNER_ENTRY]);
}

/// The last camp's end moved to a day after today, if that may be: there
/// is a camp starting before it, not over before today, and nothing but
/// it from its start to the day (`FUN_0072f235`, `FUN_0072f191`,
/// `FUN_0072f39a`). Whether anything moved.
pub fn move_camp_end(calendar: &mut Planner, d: usize, today: usize) -> bool {
    if d <= today || d >= PLANNER_DAYS {
        return false;
    }
    let Some(start) = (0..d).rev().find(|&e| day(calendar, e).camp_start()) else {
        return false;
    };
    let over = start < today
        && (start + 1..today).any(|e| {
            let entry = day(calendar, e);
            entry.kind() == CAMP && !entry.camp_start()
        });
    if over {
        return false;
    }
    if (start..=d).any(|e| !matches!(day(calendar, e).kind(), 0 | CAMP)) {
        return false;
    }
    if day(calendar, d).kind() == CAMP {
        return false;
    }
    let end = |e: usize, calendar: &Planner| {
        let entry = day(calendar, e);
        entry.kind() == CAMP && !entry.camp_start()
    };
    if in_camp(calendar, d) {
        // Inside the camp: the end comes forward to the day.
        let Some(old) = (d + 1..PLANNER_DAYS).find(|&e| day(calendar, e).kind() == CAMP) else {
            return false;
        };
        if !end(old, calendar) {
            return false;
        }
        let mut entry = calendar.entry(d);
        clear(calendar, old);
        entry[0] = CAMP;
        calendar.set_entry(d, entry);
    } else {
        // After it: the end goes on to the day.
        let Some(old) = (1..d).rev().find(|&e| day(calendar, e).kind() == CAMP) else {
            return false;
        };
        if !end(old, calendar) {
            return false;
        }
        clear(calendar, old);
        let mut entry = [0; PLANNER_ENTRY];
        entry[0] = CAMP;
        calendar.set_entry(d, entry);
    }
    true
}

/// The season's days a club's fixtures may fall on (`FUN_0072e5d0`).
const SEASON_DAYS: usize = 364;
/// A calendar code's competition (its top byte less the high bit): below
/// this a league matchday, then the cup's, the relegation's.
const COMPETITION: u32 = 0x7f00_0000;
const LEAGUE_CODES: u32 = 0x3f;
const CUP: u32 = 0x4000_0000;
const RELEGATION: u32 = 0x1000_0000;
const SUPERCUP: u32 = 0x3000_0000;
/// The Intertoto's days in the calendar's first row (`FUN_004217d9`): six
/// half-days of legs over three rounds, counted on from 1.
const INTERTOTO: u32 = 0x2000_0000;
/// The European cups' days in the calendar's first row
/// (`FUN_0062d181` → `FUN_0042108d`): the code's low byte names the match.
const EUROPEAN: u32 = 0x5000_0000;
/// An Intertoto tie in the entrants' list: the two clubs' four bytes each,
/// the home club's first, then six bytes of the goals played. The
/// champion's cup's pairings stand the same, from the start of its object.
const INTERTOTO_TIE: usize = 0xe;
/// England's league cup's days (`FUN_006ceeb9`), its object a cup's.
const LEAGUE_CUP: u32 = 0x0100_0000;
/// The code's matchday or round, and the final's mark of a neutral ground.
const MATCHDAY: u32 = 0x3f;
const FINAL: usize = 6;
const NEUTRAL: u32 = 0x8008_0000;
const NEUTRAL_FINAL: u32 = 0x0008_0000;
/// A cup code's high bit: the tie stands the other way round.
const TURNED: u32 = 0x8000_0000;
/// A cup pairing's flags at +0xc, and the flag a turned tie keeps.
const PAIRING_FLAGS: usize = 0xc;
const KEPT_TURNED: u8 = 0x10;
/// The clubs' leagues below this are leagues (club +0x105).
const NO_LEAGUE: u8 = 10;
/// A match entry's ground: the hosting club again.
const MATCH_VENUE: usize = 0x16;
/// The cups' grounds of a neutral final, by the country's cup system
/// (`DAT_00b21aa6`, a u16 every four bytes, in the block from 0xb1f860).
const FINALS_BLOCK: &str = "0xb1f860";
const FINAL_GROUNDS: usize = 0xb21aa6 - 0xb1f860;
/// The grounds the finders hand the ticket office, four bytes each — the
/// country, a byte unused, the club's number — in the same block: the
/// supercup's by the country's slot (`DAT_00b21a90`), the cup's final's by
/// slot (`DAT_00b21aa4`), the champion's cup's final's (`DAT_00b21ab8`)
/// and the German supercup's first four ties' (`DAT_00b21acc`).
const SUPERCUP_GROUNDS: usize = 0xb21a90 - 0xb1f860;
const CUP_FINAL_GROUNDS: usize = 0xb21aa4 - 0xb1f860;
const CHAMPIONS_FINAL_GROUND: usize = 0xb21ab8 - 0xb1f860;
const LEAGUE_CUP_GROUNDS: usize = 0xb21acc - 0xb1f860;
/// The second European final's ground (`DAT_00b21abc`), and the two the
/// turn sets by rule (`DAT_00b21ac4`, `DAT_00b21ac8`).
const SECOND_FINAL_GROUND: usize = 0xb21abc - 0xb1f860;
const FIXED_FINAL_GROUND: usize = 0xb21ac4 - 0xb1f860;
const COPIED_FINAL_GROUND: usize = 0xb21ac8 - 0xb1f860;
/// The four ties of the Ligapokal.
const LEAGUE_CUP_TIES: usize = 4;
/// The lands a European final is drawn among (`DAT_008ad4e0`, a word
/// every four bytes).
const FINAL_LANDS: [u8; 12] = [23, 47, 51, 24, 6, 58, 13, 16, 14, 20, 28, 63];
/// A final's land is drawn again while its biggest ground holds no more
/// than this, five tries at most.
const FINAL_SEATS: i32 = 30_000;
const FINAL_TRIES: usize = 5;
/// England's grounds of a supercup or a final: its national stadium,
/// taken to hold a hundred thousand (`FUN_0078fb5b`).
const ENGLAND: u8 = 16;
const NATIONAL_GROUND: i16 = 0xd3;
const NATIONAL_SEATS: i32 = 100_000;
/// The land whose national stadium the third final always takes.
const FIXED_FINAL_LAND: u8 = 0x1e;
/// The Ligapokal's ties are drawn among this many places of a league
/// table, whatever its size.
const LEAGUE_CUP_PLACES: u32 = 18;

/// The grounds of the season drawn at its turn (`FUN_0078fc80`, the new
/// season's block of `FUN_006da3a9`), into the block at `DAT_00b21a90`:
/// each played country's slot takes a club of its first league drawn for
/// the supercup and its cup final's ground — the biggest stadium of its
/// clubs, Germany's the Olympiastadion's club of Berlin, England's its
/// national stadium for both. Germany's four Ligapokal ties are drawn among
/// the first eighteen places of its second league when it is the main
/// country, of its first otherwise. Two European finals go to the biggest
/// ground of a land drawn out of [`FINAL_LANDS`] till it holds more than
/// thirty thousand; a third stands at land 30's national stadium, a
/// fourth where the first does.
pub fn draw_grounds(records: &mut Records, random: &mut crate::random::Random) {
    let more = usize::try_from(records.globals.more_count()).unwrap_or(0);
    let main = records.globals.main_country();
    let mut writes: Vec<(usize, u8, i16)> = Vec::new();
    for slot in 0..=more {
        let Ok(country) = u8::try_from(records.countries.slot_country(slot + 1)) else { continue };
        let (supercup, cup_final) = (SUPERCUP_GROUNDS + 4 * slot, CUP_FINAL_GROUNDS + 4 * slot);
        if country == ENGLAND {
            writes.push((supercup, country, NATIONAL_GROUND));
            writes.push((cup_final, country, NATIONAL_GROUND));
            continue;
        }
        // FUN_00692045's copy of the first league: its size, its places.
        let first = crate::opponent::League::of(records, country.into(), 0);
        let teams = first.as_ref().map_or(0, |l| l.teams() as u32);
        let place = random.below(teams) as usize;
        writes.push((supercup, country, first.as_ref().map_or(0, |l| l.team(place))));
        if country == GERMANY {
            let league = if main == i16::from(GERMANY) { crate::opponent::League::of(records, country.into(), 1) } else { first };
            for tie in 0..LEAGUE_CUP_TIES {
                let place = random.below(LEAGUE_CUP_PLACES) as usize;
                writes.push((LEAGUE_CUP_GROUNDS + 4 * tie, country, league.as_ref().map_or(0, |l| l.team(place))));
            }
            writes.push((cup_final, country, olympiastadion(records)));
        } else {
            let count = records.countries.team_count(country.into());
            writes.push((cup_final, country, biggest_ground(records, country, count)));
        }
    }
    for at in [CHAMPIONS_FINAL_GROUND, SECOND_FINAL_GROUND] {
        for _ in 0..FINAL_TRIES {
            let land = FINAL_LANDS[random.below(FINAL_LANDS.len() as u32) as usize];
            let (number, seats) = final_ground(records, land);
            writes.push((at, land, number));
            if seats > FINAL_SEATS {
                break;
            }
        }
    }
    writes.push((FIXED_FINAL_GROUND, FIXED_FINAL_LAND, NATIONAL_GROUND));
    let Some(block) = records.block_mut(FINALS_BLOCK) else { return };
    for (at, country, number) in writes {
        if let Some(g) = block.get_mut(at..at + 4) {
            g[0] = country;
            g[2..4].copy_from_slice(&number.to_le_bytes());
        }
    }
    if let Some(g) = block.get(CHAMPIONS_FINAL_GROUND..CHAMPIONS_FINAL_GROUND + 4).map(|g| <[u8; 4]>::try_from(g).unwrap()) {
        if let Some(c) = block.get_mut(COPIED_FINAL_GROUND..COPIED_FINAL_GROUND + 4) {
            c.copy_from_slice(&g);
        }
    }
}

/// A land's ground of a European final and what it holds (`FUN_0078fb5b`).
fn final_ground(records: &Records, land: u8) -> (i16, i32) {
    if land == ENGLAND {
        return (NATIONAL_GROUND, NATIONAL_SEATS);
    }
    let number = biggest_ground(records, land, records.countries.team_count(land.into()));
    (number, crate::presale::ground_capacity(records, land, number))
}

/// The club of a country's first `count` whose stadium holds the most, the
/// first of them on a tie, club 1 when none holds any (`FUN_0078fbe5`).
fn biggest_ground(records: &Records, country: u8, count: i16) -> i16 {
    let (mut best, mut most) = (1, 0);
    for number in 0..count {
        let held = crate::presale::ground_capacity(records, country, number);
        if most < held {
            (best, most) = (number, held);
        }
    }
    best
}

/// Germany's cup final's ground (`FUN_00790016`): the first of its clubs
/// whose stadium stands in a town of "Berlin" and bears "Olympia" in its
/// name, else the biggest.
fn olympiastadion(records: &Records) -> i16 {
    let count = records.countries.team_count(GERMANY.into());
    let has = |field: &[u8], word: &[u8]| {
        let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
        field[..end].windows(word.len()).any(|w| w == word)
    };
    for number in 0..count {
        let Some(i) = records.team_index(GERMANY.into(), number as u16) else { continue };
        let Some(b) = records.block(&format!("0x1a48138[{i}]")) else { continue };
        // The stadium's view 0: its name at +2, its town at +0x20.
        if has(b.get(0x20..0x38).unwrap_or(&[]), b"Berlin") && has(b.get(2..0x20).unwrap_or(&[]), b"Olympia") {
            return number;
        }
    }
    biggest_ground(records, GERMANY, count)
}

/// The new season's calendars (`FUN_00775219`'s `FUN_0072dcbf`, then
/// `FUN_0072f6f3` once the fixtures stand): every human's week planner and
/// year calendar emptied, and the year calendar given his club's fixtures
/// of the season (`FUN_0072e5d0`) — the league's matchdays, home and away,
/// and the cup's rounds as long as the club is in it, the drawn tie named.
/// The supercup's days follow its object ([`book_supercup`]), England's
/// league cup's its own as the cup's do. (The European cups', the world
/// cup's and the relegation's days, and a national coach's matches, are
/// not built.)
pub fn open_season(records: &mut Records, calendar: &crate::calendar::Calendar) {
    for planner in records.planners.iter_mut().chain(records.calendars.iter_mut()) {
        for d in 0..PLANNER_DAYS {
            planner.set_entry(d, [0; PLANNER_ENTRY]);
        }
    }
    rebook_fixtures(records, calendar);
}

/// Every human's year calendar given his club's fixtures anew
/// (`FUN_0072f6f3`), as each matchday's end does once its clubs have noted
/// their next matches (`FUN_007108d3` behind `FUN_0062c74b`): a cup round
/// the club is no longer in loses its day's kind there and keeps the rest
/// of the entry, so a club knocked out of the cup sees its later rounds
/// fall from the calendar at the next matchday anywhere among the played
/// countries.
pub fn rebook_fixtures(records: &mut Records, calendar: &crate::calendar::Calendar) {
    for n in 0..usize::from(records.globals.humans()) {
        let Some(m) = records.managers.get(n) else { continue };
        let (country, number) = (m.country(), m.team());
        if country == 0 {
            continue;
        }
        let Some(mut planner) = records.calendars.get(n).cloned() else { continue };
        book_fixtures(records, calendar, (country, number), &mut planner);
        if let Some(c) = records.calendars.get_mut(n) {
            *c = planner;
        }
    }
}

/// A club's fixtures into its calendar (`FUN_0072e5d0`).
fn book_fixtures(records: &Records, calendar: &crate::calendar::Calendar, (country, number): (u16, u16), planner: &mut Planner) {
    let Some(team) = records.team(country, number) else { return };
    for d in 0..SEASON_DAYS {
        let code = fixture(records, calendar, team, d);
        if code == 0 {
            continue;
        }
        match code & COMPETITION {
            c if c < LEAGUE_CODES => book_league(records, team, d, code, planner),
            CUP => {
                let slot = records.countries.slot(usize::from(team.country()));
                if let Some(cup) = records.block(&format!("{:#x}[{slot}]", crate::opponent::CUPS_AT)) {
                    book_cup(records, cup, team, d, code, planner);
                }
            }
            // England's league cup (`FUN_0072dfa4`): its object's tie for
            // an English club in it (`FUN_006d1cc9`, the cup's test on
            // `0x1ba7488`), any other club's match taken off the day.
            LEAGUE_CUP => match records.block(crate::cup_draw::LEAGUE_CUP) {
                Some(cup) if team.country() == ENGLAND => book_cup(records, cup, team, d, code, planner),
                _ => drop_match(planner, d),
            },
            SUPERCUP => book_supercup(records, team, d, code, planner),
            _ => {}
        }
    }
}

/// What a club has on a day (`FUN_0062a0ad`): its league's matchday or
/// relegation tie, else its country's day (the cup's), else the
/// calendar's first row's.
fn fixture(records: &Records, calendar: &crate::calendar::Calendar, team: &crate::records::Team, d: usize) -> u32 {
    let country = u16::from(team.country());
    if records.countries.kind(country.into()) == 1 {
        if team.level() < NO_LEAGUE
            && let Some(row) = calendar.row(country, usize::from(team.level()))
        {
            let code = calendar.entry(row, d);
            if code != 0 && code & COMPETITION < LEAGUE_CODES || code & COMPETITION == RELEGATION {
                return code;
            }
        }
        if let Some(row) = calendar.row(country, 0) {
            let code = calendar.entry(row, d);
            if code & COMPETITION != 0 {
                return code;
            }
        }
    }
    let code = calendar.entry(0, d);
    if code & COMPETITION != 0 { code } else { 0 }
}

fn put_word(e: &mut [u8; PLANNER_ENTRY], at: usize, v: u16) {
    e[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

/// A league matchday (`FUN_0072dd36`): both clubs, the hosting one again,
/// the score once the league has played it.
fn book_league(records: &Records, team: &crate::records::Team, d: usize, code: u32, planner: &mut Planner) {
    let Some(league) = crate::opponent::League::of(records, u16::from(team.country()), team.level()) else { return };
    let mut e = planner.entry(d);
    e[0] = MATCH;
    e[1] = 1;
    e[MATCH_CODE..MATCH_CODE + 4].copy_from_slice(&code.to_le_bytes());
    let country = team.country();
    e[MATCH_HOME] = country;
    e[MATCH_AWAY] = country;
    let matchday = (code & MATCHDAY) as usize;
    let place = usize::from(team.league_place());
    let own = u16::from(team.number());
    let game = league.result(matchday, place);
    let other = game.map_or(0, |(home, away, _)| league.team(if home == place { away } else { home }) as u16);
    let at_home = game.is_some_and(|(home, _, _)| home == place);
    let (home, away) = if at_home { (own, other) } else { (other, own) };
    put_word(&mut e, MATCH_HOME + 2, home);
    put_word(&mut e, MATCH_AWAY + 2, away);
    if matchday <= league.played()
        && let Some((_, _, Some((h, a)))) = game
    {
        e[MATCH_GOALS] = h;
        e[MATCH_GOALS + 1] = a;
        e[MATCH_FLAGS] = RESULT_KNOWN;
    }
    e[MATCH_VENUE] = country;
    put_word(&mut e, MATCH_VENUE + 2, home);
    planner.set_entry(d, e);
}

/// A cup round's day (`FUN_0072ded2`): the club still in the cup — its
/// tie of the round named when drawn, the host as its ground (a final on
/// neutral ground the cup's) — or the day's match taken off.
fn book_cup(records: &Records, cup: &[u8], team: &crate::records::Team, d: usize, code: u32, planner: &mut Planner) {
    let mut e = planner.entry(d);
    if !in_cup(cup, team, code) {
        drop_match(planner, d);
        return;
    }
    e[0] = MATCH;
    e[1] = 1;
    e[MATCH_CODE..MATCH_CODE + 4].copy_from_slice(&code.to_le_bytes());
    let mode = usize::from(cup.get(0x24 - 0x20).copied().unwrap_or(0));
    let round = (code & MATCHDAY) as usize;
    let Some((start, count)) = crate::opponent::cup_pairings(mode, round) else {
        planner.set_entry(d, e);
        return;
    };
    let pairing = |k: usize| {
        let at = crate::opponent::PAIRINGS + k * crate::opponent::PAIRING;
        cup.get(at..at + crate::opponent::PAIRING)
    };
    let own = |side: &[u8]| side[0] == team.country() && u16::from_le_bytes([side[2], side[3]]) == u16::from(team.number());
    let found = (start..start + count).filter_map(pairing).find(|p| own(&p[0..4]) || own(&p[4..8]));
    if let Some(p) = found {
        let turned = code & TURNED != 0;
        let (first, second, goals) = if turned { (4, 0, [p[0xb], p[0xa]]) } else { (0, 4, [p[8], p[9]]) };
        e[MATCH_HOME..MATCH_HOME + 4].copy_from_slice(&p[first..first + 4]);
        e[MATCH_AWAY..MATCH_AWAY + 4].copy_from_slice(&p[second..second + 4]);
        e[MATCH_GOALS..MATCH_GOALS + 2].copy_from_slice(&goals);
        e[MATCH_FLAGS] = p[PAIRING_FLAGS];
        if turned && e[MATCH_FLAGS] & KEPT_TURNED == 0 {
            e[MATCH_FLAGS] = 0;
        }
        let ground: [u8; 4] = e[MATCH_HOME..MATCH_HOME + 4].try_into().unwrap_or_default();
        e[MATCH_VENUE..MATCH_VENUE + 4].copy_from_slice(&ground);
        if round == FINAL && code & NEUTRAL == NEUTRAL_FINAL {
            let system = usize::from(records.countries.cup_system(usize::from(team.country())));
            let at = FINAL_GROUNDS + system * 4;
            let number = records.block(FINALS_BLOCK).and_then(|b| b.get(at..at + 2)).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            e[MATCH_VENUE] = cup.first().copied().unwrap_or(0);
            e[MATCH_VENUE + 1] = 0;
            put_word(&mut e, MATCH_VENUE + 2, number);
        }
    }
    planner.set_entry(d, e);
}

/// A national cup final's neutral ground (`FUN_006d1d93`): the cup's
/// country (the cup object's +0x20) and the club number the entry of its
/// cup system names (`DAT_00b21aa6`).
pub(crate) fn cup_final_ground(records: &Records, country: u8) -> (u8, i16) {
    let system = usize::from(records.countries.cup_system(usize::from(country)));
    let at = FINAL_GROUNDS + system * 4;
    let number = records.block(FINALS_BLOCK).and_then(|b| b.get(at..at + 2)).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    (country, number)
}

/// A day's match taken off when the club plays none there.
fn drop_match(planner: &mut Planner, d: usize) {
    let mut e = planner.entry(d);
    if e[0] == MATCH {
        e[0] = 0;
        planner.set_entry(d, e);
    }
}

/// A supercup's day (`FUN_0072e066`): the club in the supercup's round
/// ([`in_supercup`]), its tie named when the club stands in it — a
/// tournament's tie of the round, else the one tie, the other way round
/// when the code says so (`FUN_006cda6f`, `FUN_0041a943`) — the host as
/// its ground.
fn book_supercup(records: &Records, team: &crate::records::Team, d: usize, code: u32, planner: &mut Planner) {
    let slot = records.countries.slot(usize::from(team.country()));
    let Some(object) = records.block(&format!("{:#x}[{slot}]", crate::supercup::OBJECT)) else { return };
    let tournament = crate::supercup::is_tournament(records, u16::from(team.country()));
    let mut e = planner.entry(d);
    if !in_supercup(object, team, code, tournament) {
        if e[0] == MATCH {
            e[0] = 0;
            planner.set_entry(d, e);
        }
        return;
    }
    e[0] = MATCH;
    e[1] = 1;
    e[MATCH_CODE..MATCH_CODE + 4].copy_from_slice(&code.to_le_bytes());
    let (tie, turned) = if tournament {
        (crate::supercup::TIES + (code & MATCHDAY) as usize * crate::supercup::TIE, false)
    } else {
        (crate::supercup::FINAL_TIE, code & TURNED != 0)
    };
    if let Some(p) = object.get(tie..tie + crate::supercup::TIE)
        && (supercup_side(&p[0..4], team) || supercup_side(&p[4..8], team))
    {
        let (first, second, goals) = if turned { (4, 0, [p[0xb], p[0xa]]) } else { (0, 4, [p[8], p[9]]) };
        e[MATCH_HOME..MATCH_HOME + 4].copy_from_slice(&p[first..first + 4]);
        e[MATCH_AWAY..MATCH_AWAY + 4].copy_from_slice(&p[second..second + 4]);
        e[MATCH_GOALS..MATCH_GOALS + 2].copy_from_slice(&goals);
        e[MATCH_FLAGS] = p[PAIRING_FLAGS];
        if turned && e[MATCH_FLAGS] & KEPT_TURNED == 0 {
            e[MATCH_FLAGS] = 0;
        }
        let ground: [u8; 4] = e[MATCH_HOME..MATCH_HOME + 4].try_into().unwrap_or_default();
        e[MATCH_VENUE..MATCH_VENUE + 4].copy_from_slice(&ground);
    }
    planner.set_entry(d, e);
}

/// A club's next match as the club object keeps it (+0xb44 …, team
/// +0x250 …): the day, the opponent, where (0 at home, 1 away), the kind
/// (2 the league, 3 the cup, 4 the supercup) and the round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextMatch {
    pub day: i16,
    pub opponent: (u8, i16),
    pub venue: i16,
    pub kind: u8,
    pub round: u8,
}

const LOOK_AHEAD: usize = 63;
const NEXT_LEAGUE: u8 = 2;
const NEXT_CUP: u8 = 3;
const NEXT_SUPERCUP: u8 = 4;
/// The champion's cup's kind, the first of the international ones.
const NEXT_EUROPE: u8 = 5;
/// The UEFA cup's kind, which `FUN_0062bfc9` reads off the finder's
/// `0x100` bit — the champion's cup answers with the `0x400` one.
const NEXT_UEFA: u8 = 7;
const NEXT_INTERTOTO: u8 = 8;
/// The world's days on the calendar's first row, both played as a final
/// (round 7): the European supercup's (`FUN_00421b79`, kind 9) and the
/// world cup's against South America's champion (`FUN_00421d07`, kind 10).
const NEXT_EUROPEAN_SUPERCUP: u8 = 9;
const NEXT_WORLD_CUP: u8 = 10;
const WORLD_ROUND: u8 = 7;
/// The relegation's days in a club's league row (`FUN_0062bfc9`'s 0xb,
/// round 0), the referee drawn as the league's.
const NEXT_RELEGATION: u8 = 0xb;
const EUROPEAN_SUPERCUP_DAY: u32 = 0x6000_0000;
const WORLD_CUP_DAY: u32 = 0x7000_0000;
/// Their ties in the European entrants' object, one each of
/// [`INTERTOTO_TIE`]'s form: the European supercup's at `0x8e83a2`, the
/// world cup's at `0x8e83b0`.
const EUROPEAN_SUPERCUP_TIE: usize = 0x6fa;
const WORLD_CUP_TIE: usize = 0x708;
const SUPERCUP_STAGES: [u8; 5] = [5, 5, 6, 6, 7];

/// A club's next match from the day after `today` on, within 63 days
/// (`FUN_0062bfc9` with `FUN_0062d181`): the first day its league plays a
/// matchday, its cup — or England's league cup — a round it is in, its
/// supercup a round it plays, an Intertoto tie it stands in —
/// the opponent named once the tie stands, none before. The first row of
/// the calendar is read before the club's own rows, so its international
/// and European days stand for a club's league and cup rows; of their codes
/// the Intertoto's and the European ones are built — the champion's cup
/// first, and the UEFA cup's table where its finder has nothing for the
/// id — and the world's two finals, the European supercup's and the world
/// cup's, where the club is one of the tie's sides. A relegation's day in
/// the club's own league row names its match there ([`relegation_tie`]);
/// one in its country's first row alone is not the club's.
pub fn next_match(records: &Records, calendar: &crate::calendar::Calendar, team: &crate::records::Team, today: usize) -> Option<NextMatch> {
    let country = team.country();
    for d in today + 1..=(today + LOOK_AHEAD).min(SEASON_DAYS - 1) {
        let at = |opponent: (u8, i16), venue: i16, kind: u8, round: u8| NextMatch { day: d as i16, opponent, venue, kind, round };
        let first = calendar.entry(0, d);
        if first != 0 {
            if first & COMPETITION == INTERTOTO {
                if let Some((opponent, venue)) = intertoto_tie(records, calendar, team, first) {
                    return Some(at(opponent, venue, NEXT_INTERTOTO, 0));
                }
            }
            if first & COMPETITION == EUROPEAN {
                if let Some((opponent, venue, round)) = champions_tie(records, team, first) {
                    return Some(at(opponent, venue, NEXT_EUROPE, round));
                }
                // The champion's cup's finder misses the club; the one days
                // of its qualifiers' two legs and of the neutral final
                // return without a second look, the rest fall through to
                // the UEFA cup's finders by the same id (`FUN_0041fa14`).
                let uefa = match first & 0xff {
                    2 | 3 => uefa_tie(records, team).map(|(o, v)| (o, v, 0)),
                    4..=9 | 0xc..=0x11 => uefa_counter_run(records, team, first),
                    UEFA_FINAL => uefa_final(records, team).map(|(o, v)| (o, v, 0)),
                    _ => None,
                };
                if let Some((opponent, venue, round)) = uefa {
                    return Some(at(opponent, venue, NEXT_UEFA, round));
                }
            }
            for (day, tie, kind) in [(EUROPEAN_SUPERCUP_DAY, EUROPEAN_SUPERCUP_TIE, NEXT_EUROPEAN_SUPERCUP), (WORLD_CUP_DAY, WORLD_CUP_TIE, NEXT_WORLD_CUP)] {
                if first & COMPETITION == day {
                    if let Some((opponent, venue)) = world_tie(records, team, tie) {
                        return Some(at(opponent, venue, kind, WORLD_ROUND));
                    }
                }
            }
            continue;
        }
        let code = fixture(records, calendar, team, d);
        if code == 0 {
            continue;
        }
        match code & COMPETITION {
            c if c < LEAGUE_CODES => {
                let Some(league) = crate::opponent::League::of(records, u16::from(country), team.level()) else { continue };
                let place = usize::from(team.league_place());
                let Some((home, away, _)) = league.result((code & MATCHDAY) as usize, place) else { continue };
                let (other, venue) = if home == place { (away, 0) } else { (home, 1) };
                return Some(at((country, league.team(other)), venue, NEXT_LEAGUE, 0));
            }
            CUP | LEAGUE_CUP => {
                let slot = records.countries.slot(usize::from(country));
                let name = if code & COMPETITION == LEAGUE_CUP {
                    crate::cup_draw::LEAGUE_CUP.to_owned()
                } else {
                    format!("{:#x}[{slot}]", crate::opponent::CUPS_AT)
                };
                let Some(cup) = records.block(&name) else { continue };
                if !in_cup(cup, team, code) {
                    continue;
                }
                let round = (code & MATCHDAY) as u8;
                let mode = usize::from(cup.get(0x24 - 0x20).copied().unwrap_or(0));
                let tie = crate::opponent::cup_pairings(mode, usize::from(round)).and_then(|(start, count)| {
                    (start..start + count)
                        .filter_map(|k| {
                            let p = crate::opponent::PAIRINGS + k * crate::opponent::PAIRING;
                            cup.get(p..p + 8)
                        })
                        .find(|p| supercup_side(&p[0..4], team) || supercup_side(&p[4..8], team))
                        .map(<[u8]>::to_vec)
                });
                // A round not drawn yet is passed over.
                let Some(p) = tie else { continue };
                let at_home = supercup_side(&p[0..4], team) != (code & TURNED != 0);
                let o = if supercup_side(&p[0..4], team) { &p[4..8] } else { &p[0..4] };
                return Some(at((o[0], i16::from_le_bytes([o[2], o[3]])), i16::from(!at_home), NEXT_CUP, round));
            }
            RELEGATION => {
                let own = calendar.row(u16::from(country), usize::from(team.level())).map_or(0, |row| calendar.entry(row, d));
                if own & COMPETITION != RELEGATION {
                    continue;
                }
                if let Some((opponent, venue)) = relegation_tie(records, team, own) {
                    return Some(at(opponent, venue, NEXT_RELEGATION, 0));
                }
            }
            SUPERCUP => {
                let slot = records.countries.slot(usize::from(country));
                let Some(object) = records.block(&format!("{:#x}[{slot}]", crate::supercup::OBJECT)) else { continue };
                let tournament = crate::supercup::is_tournament(records, u16::from(country));
                if !in_supercup(object, team, code, tournament) {
                    continue;
                }
                let round = (code & MATCHDAY) as usize;
                let tie_at = if tournament && round < 4 { crate::supercup::TIES + round * crate::supercup::TIE } else { crate::supercup::FINAL_TIE };
                let p = object.get(tie_at..tie_at + 8).map(<[u8]>::to_vec).unwrap_or_default();
                let theirs = |side: &[u8]| (side[0], i16::from_le_bytes([side[2], side[3]]));
                // A seed waiting for its opponent is passed over; the
                // rounds count on from 5 — 5 the first two ties, 6 the
                // next two, 7 the final (`FUN_006cd7fb`).
                if p.len() != 8 || !(supercup_side(&p[0..4], team) || supercup_side(&p[4..8], team)) {
                    continue;
                }
                let first = supercup_side(&p[0..4], team);
                let at_home = first != (code & TURNED != 0);
                let stage = SUPERCUP_STAGES[round.min(SUPERCUP_STAGES.len() - 1)];
                return Some(at(theirs(if first { &p[4..8] } else { &p[0..4] }), i16::from(!at_home), NEXT_SUPERCUP, stage));
            }
            _ => continue,
        }
    }
    None
}

/// Every played club's next match noted anew (`FUN_0062bfc9`): its
/// opponent, kind and referee cleared first, then the match found set; a
/// human club has its referee drawn for it ([`human_referee`]).
/// A human club's cup tie found this way opens its sales record at once
/// (the original's `FUN_0077d425`), the home club's prices and all; the
/// ticket office's block holds a club's own fixtures, so a computer club's
/// tie opens nothing.
pub fn note_next_matches(records: &mut Records, data: &crate::data::Data, today: usize, random: &mut crate::random::Random) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            note_next_match(records, data, country, number, today, random);
        }
    }
}

/// The matchday's end's look past its list's clubs (`FUN_0062c74b`, at
/// 0x712ae8 in `FUN_007108d3`): each side of a played country
/// (`FUN_00676c03`), but a nation's (number 200), notes its next match
/// (`FUN_0062bfc9`, [`note_next_matches`] here) and, where that match has
/// an opponent (club +0xb46, team +0x252), loads the opponent as well
/// (`FUN_0063dd1c(+0xb46, +0xb48, 0xffff)`) to note its next match and
/// gives it back (`FUN_0063df96`), home side first. A club abroad — a
/// country of neither kind that keeps its teams, such as the world cup's
/// South American champion — comes into a fresh slot of the club cache
/// (`FUN_00639e63`) and draws its +0x9e there (`FUN_0063d5fa`,
/// [`crate::transfer_week::load_abroad`]); a club with a team record or
/// an amateur one (`FUN_0063b75a`, `FUN_0063d949`) draws nothing.
pub fn load_next_opponents(records: &Records, sides: &[[(u8, i16); 2]], random: &mut crate::random::Random) {
    const NATION: i16 = 200;
    for &(country, number) in sides.iter().flatten() {
        if number == NATION || !records.globals.played(i16::from(country)) {
            continue;
        }
        let Some(team) = u16::try_from(number).ok().and_then(|n| records.team(u16::from(country), n)) else { continue };
        let foe = usize::from(team.next_country());
        if foe != 0 && !matches!(records.countries.kind(foe), 1 | 2) {
            crate::transfer_week::load_abroad(random);
        }
    }
}

/// One club's next match noted anew (`FUN_0062bfc9` on the club), as
/// [`note_next_matches`] does it for each.
pub fn note_next_match(records: &mut Records, data: &crate::data::Data, country: u16, number: u16, today: usize, random: &mut crate::random::Random) {
    let Some(team) = records.team(country, number) else { return };
    // A club in no league is not looked at; it keeps what it had.
    if team.level() >= NO_LEAGUE {
        return;
    }
    let next = next_match(records, &data.calendar, team, today);
    let human = team.humans() != [0, 0];
    // The cup, the champion's cup, the UEFA cup or the Intertoto
    // tie the club's next match is, as the ticket office sees it:
    // the two clubs with the home one first, the day and the round.
    // Only a human club keeps a ticket office — the block holds its
    // own fixtures and no other club's, as the week's
    // `FUN_0077ca2b` already shows. The world's days are not
    // noted, and would open nothing ([`crate::presale::open_international`]).
    let tie = next.filter(|m| human && matches!(m.kind, NEXT_CUP | NEXT_SUPERCUP | NEXT_EUROPE | NEXT_UEFA | NEXT_INTERTOTO));
    let listed = tie.and_then(|m| listed_ground(records, &data.calendar, team, &m));
    let own = (team.country(), i16::from(team.number()));
    // The referee is drawn before the tie's sales record opens.
    let referee = next
        .filter(|_| human)
        .and_then(|m| human_referee(records, &data.calendar, own, &m, listed.is_some(), today as i32, random));
    let Some(team) = records.team_mut(country, number) else { return };
    team.set_next_country(0);
    team.set_next_number(0);
    team.set_next_kind(0);
    team.set_referee(referee.unwrap_or(0));
    if let Some(m) = next {
        team.set_next_day(m.day);
        team.set_next_country(m.opponent.0);
        team.set_next_number(m.opponent.1);
        team.set_next_venue(m.venue);
        team.set_next_kind(m.kind);
        team.set_next_round(m.round);
    }
    if let Some(m) = tie {
        let own = (team.country(), team.number() as i16);
        let (home, away) = if m.venue == 0 { (own, m.opponent) } else { (m.opponent, own) };
        if let Some(ground) = listed {
            // `FUN_0062bfc9` pushes 7 for a final and 1 for a
            // supercup tie; the stage at +0xb4d never reaches the
            // record.
            let mark = if m.kind == NEXT_SUPERCUP { crate::presale::LISTED_SUPERCUP } else { crate::presale::LISTED_FINAL };
            crate::presale::open_listed(records, i16::from(m.kind), home, away, ground, m.day, mark, today as i32, random, &data.presale);
        } else if matches!(m.kind, NEXT_EUROPE | NEXT_UEFA | NEXT_INTERTOTO) {
            crate::presale::open_international(records, i16::from(m.kind), home, away, m.day, m.round, today as i32, random, &data.presale);
        } else if m.kind == NEXT_SUPERCUP {
            crate::presale::open_supercup(records, home, away, m.day, today as i32, random, &data.presale);
        } else {
            crate::presale::open_cup(records, home, away, m.day, m.round, today as i32, random, &data.presale);
        }
    }
}

/// A human club's referee for its next match (`FUN_0062bfc9`'s draws),
/// none where the original's fixture list for the day comes out empty:
/// the league's and the relegation's from the country's men (`FUN_006cdc0f`), the cup's and the
/// supercup's too, holding either way on a listed — neutral — ground
/// (`FUN_006cdbf1`, a German supercup tie always); the international ones
/// from the foreign men (`FUN_00424407`) — a champion's or UEFA cup tie on
/// a day of the European code, either way for its days 20 to 24
/// (`FUN_0062cf7f`), an Intertoto tie on one of its days (`FUN_0062d067`),
/// the world cup's on its day (`FUN_00630d38`) and the European
/// supercup's, both finals, either way. The home club comes first, the
/// club itself where it plays at home.
fn human_referee(records: &mut Records, calendar: &crate::calendar::Calendar, own: (u8, i16), m: &NextMatch, listed: bool, today: i32, random: &mut crate::random::Random) -> Option<i16> {
    let first = usize::try_from(m.day).map_or(0, |d| calendar.entry(0, d));
    let (home, away) = if m.venue == 0 { (own, m.opponent) } else { (m.opponent, own) };
    let national = |records: &mut Records, random: &mut crate::random::Random, both: bool| {
        crate::referee_booking::national(records, home.0, home.1, away.1, m.day, today, both, random)
    };
    let international = |records: &mut Records, random: &mut crate::random::Random, both: bool| {
        crate::referee_booking::international(records, home, away, m.day, today, both, random)
    };
    Some(match m.kind {
        NEXT_LEAGUE | NEXT_RELEGATION => national(records, random, false),
        NEXT_CUP | NEXT_SUPERCUP => national(records, random, listed),
        NEXT_EUROPE..=NEXT_UEFA if first & COMPETITION == EUROPEAN => {
            international(records, random, EUROPEAN_FINALS.contains(&(first & 0x1f)))
        }
        NEXT_INTERTOTO if first & COMPETITION == INTERTOTO => international(records, random, false),
        NEXT_EUROPEAN_SUPERCUP => international(records, random, true),
        NEXT_WORLD_CUP if first & COMPETITION == WORLD_CUP_DAY => international(records, random, true),
        _ => return None,
    })
}

/// A European final's neutral ground, which the finals' lists write into
/// the match's +0x28: the champion's cup's (`FUN_0041e051`,
/// `DAT_00b21ab8`), the UEFA cup's (`FUN_00420382` → `FUN_00790248`,
/// `DAT_00b21abc`).
pub(crate) fn european_final_ground(records: &Records, champions: bool) -> (u8, i16) {
    let at = if champions { CHAMPIONS_FINAL_GROUND } else { SECOND_FINAL_GROUND };
    records.block(FINALS_BLOCK).and_then(|b| b.get(at..at + 4)).map_or((0, 0), |g| (g[0], i16::from_le_bytes([g[2], g[3]])))
}

/// The world cup's ground, which its list writes into the match's +0x28
/// (`FUN_00421bb7` → `FUN_00790258`, `DAT_00b21ac4`): the one the
/// season's turn fixed at land 30's national stadium.
pub(crate) fn world_cup_ground(records: &Records) -> (u8, i16) {
    records.block(FINALS_BLOCK).and_then(|b| b.get(FIXED_FINAL_GROUND..FIXED_FINAL_GROUND + 4)).map_or((0, 0), |g| (g[0], i16::from_le_bytes([g[2], g[3]])))
}

/// The German league's country, whose supercup the finder grounds apart.
const GERMANY: u8 = 0x0e;
/// The champion's cup's days whose tie the list builder `FUN_0062cf7f`
/// marks as a final: the first row's id, its low five bits, from 20 to 24.
const EUROPEAN_FINALS: std::ops::RangeInclusive<u32> = 0x14..=0x18;

/// The supercup ground the day's listing hands a tie that decides on a
/// neutral pitch (`FUN_0079020a`): the country's slot's entry, whatever
/// round it is — where the fixture list's finder takes a German tie's
/// first four to the Ligapokal's grounds ([`listed_ground`]).
pub(crate) fn supercup_ground(records: &Records, slot: usize) -> (u8, i16) {
    records
        .block(FINALS_BLOCK)
        .and_then(|b| b.get(SUPERCUP_GROUNDS + slot * 4..SUPERCUP_GROUNDS + slot * 4 + 4))
        .map_or((0, 0), |g| (g[0], i16::from_le_bytes([g[2], g[3]])))
}

/// Whether the ticket office opens a human club's noted tie over the day's
/// fixture list, and the ground that list names (`FUN_0062bfc9`'s gate
/// `local_1ec`, the +8 word of the list's first entry, with `local_1f8`
/// the ground the finder wrote). The cup's list builder `FUN_0062cd4b`
/// sets the word for the final on a neutral ground — id 6 under the
/// 0x80000 flag — and for every supercup day under that flag, the
/// European one `FUN_0062cf7f` for its days 20 to 24; a German supercup
/// tie goes over the list whatever the word says. The grounds are the
/// finders': the cup final's drawn for the country's slot
/// (`FUN_006d1104`), the champion's cup's own (`FUN_0041e17c`), and the
/// supercup's (`FUN_006cd7fb`) — the slot's for a neutral day, and for
/// Germany the Ligapokal's ground of each of its first four ties, the
/// slot's for its final; the UEFA cup's final, day 22, its own
/// (`FUN_0042055a`).
pub(crate) fn listed_ground(records: &Records, calendar: &crate::calendar::Calendar, team: &crate::records::Team, m: &NextMatch) -> Option<(u8, i16)> {
    let day = usize::try_from(m.day).ok()?;
    let slot = usize::from(records.countries.slot(usize::from(team.country())));
    let ground = |at: usize| {
        records.block(FINALS_BLOCK).and_then(|b| b.get(at..at + 4)).map_or((0, 0), |g| (g[0], i16::from_le_bytes([g[2], g[3]])))
    };
    match m.kind {
        NEXT_EUROPE | NEXT_UEFA => {
            let listed = EUROPEAN_FINALS.contains(&(calendar.entry(0, day) & 0x1f));
            // Of the UEFA cup's days only its final, 22, is one of them.
            listed.then(|| ground(if m.kind == NEXT_EUROPE { CHAMPIONS_FINAL_GROUND } else { SECOND_FINAL_GROUND }))
        }
        NEXT_CUP => {
            let code = fixture(records, calendar, team, day);
            (code & 0x1f == FINAL as u32 && code & NEUTRAL == NEUTRAL_FINAL).then(|| ground(CUP_FINAL_GROUNDS + slot * 4))
        }
        NEXT_SUPERCUP => {
            let code = fixture(records, calendar, team, day);
            let tie = (code & MATCHDAY) as usize;
            if team.country() == GERMANY {
                Some(ground(if tie < 4 { LEAGUE_CUP_GROUNDS + tie * 4 } else { SUPERCUP_GROUNDS + slot * 4 }))
            } else {
                (code & NEUTRAL == NEUTRAL_FINAL).then(|| ground(SUPERCUP_GROUNDS + slot * 4))
            }
        }
        _ => None,
    }
}

/// A human's supercup days from `from` on booked again from the object as
/// it now stands, his club's next ties named once drawn.
pub(crate) fn rebook_supercup(records: &mut Records, calendar: &crate::calendar::Calendar, slot: usize, (country, number): (u16, u16), from: usize) {
    let Some(team) = records.team(country, number).cloned() else { return };
    let Some(mut planner) = records.calendars.get(slot).cloned() else { return };
    for d in from..SEASON_DAYS {
        let code = fixture(records, calendar, &team, d);
        if code != 0 && code & COMPETITION == SUPERCUP {
            book_supercup(records, &team, d, code, &mut planner);
        }
    }
    if let Some(c) = records.calendars.get_mut(slot) {
        *c = planner;
    }
}

/// A side of a supercup tie is the club's (`FUN_006782aa`).
fn supercup_side(side: &[u8], team: &crate::records::Team) -> bool {
    side[0] == team.country() && u16::from_le_bytes([side[2], side[3]]) == u16::from(team.number())
}

/// The Intertoto tie a club plays on one of the first row's six days
/// (`FUN_004217d9` → `FUN_004213b2`, with `FUN_00676aaf` and `FUN_00676b58`
/// reading the tie): the code's number counts the half-days of legs on, so
/// an odd one is the return leg, and the round's ties stand in the European
/// entrants' list, counted from the round's first to the next round's first
/// (`Calendar::intertoto_ties`). The original looks only from the second
/// season on, and writes the round as 0.
fn intertoto_tie(records: &Records, calendar: &crate::calendar::Calendar, team: &crate::records::Team, code: u32) -> Option<((u8, i16), i16)> {
    if records.globals.seasons() <= 1 {
        return None;
    }
    let half = (code & MATCHDAY).checked_sub(1)?;
    if half >= 6 {
        return None;
    }
    let (first, last) = calendar.intertoto_ties((half >> 1) as usize)?;
    let ties = records.block(crate::europe_entry::ENTRANTS)?;
    let turned = half & 1 == 1;
    for n in first..last {
        let at = crate::europe_entry::INTERTOTO_TIES + n * INTERTOTO_TIE;
        let Some(t) = ties.get(at..at + INTERTOTO_TIE) else { continue };
        if t[0] == 0 {
            continue;
        }
        let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
        // The home club plays the first leg at home, the return leg away;
        // the other way round for the club of the tie's second side.
        if supercup_side(&t[0..4], team) {
            return Some((side(4), i16::from(turned)));
        }
        if supercup_side(&t[4..8], team) {
            return Some((side(0), i16::from(!turned)));
        }
    }
    None
}

/// The champion's cup tie a club plays on one of the first row's European
/// days (`FUN_0042108d`, which first asks the object's own id check
/// `FUN_0041bee3` and then its finder `FUN_0041e1c9`, with `FUN_00676aaf`
/// and `FUN_00676b58` reading the tie): the code's low byte names the
/// match — 0 and 1 the qualifier's two legs, 2 … 7 the group stage's six
/// matchdays of sixteen ties each, 8 … 13 the second group stage's six of
/// eight, 14 and 15 the semi-final's legs, 16 and 17 the final's and 24 the
/// final on a neutral ground. The rounds' ties stand in the object's own
/// run, counted by its five ends at +0xf48 … +0xf58 (the save block's
/// +0xf28 … +0xf38): sixteen of them for the qualifier, then 96, 48, four
/// and two. A group stage's day carries one entry per fixture, whose first
/// side plays at home; on a knockout day the odd id is the return leg,
/// where the entry's second side plays at home instead. The kind is 5
/// throughout and the round 0, 2, 3, 5, 6 and 7 by the id. Ids 2 and 3
/// fall through to the UEFA cup's table — [`uefa_tie`] — when the finder
/// has nothing; the qualifier and final days answer nought even then.
fn champions_tie(records: &Records, team: &crate::records::Team, code: u32) -> Option<((u8, i16), i16, u8)> {
    let b = records.block(crate::europe_entry::CHAMPIONS)?;
    let end = |at: usize| -> Option<i64> {
        Some(i64::from(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?)))
    };
    let (qualifier, second, semi, final_, decider) = (end(0xf28)?, end(0xf2c)?, end(0xf30)?, end(0xf34)?, end(0xf38)?);
    let id = i64::from(code & 0xff);
    let (first, last, turned, round) = match id {
        0 | 1 => (0, qualifier, id == 1, 0),
        2..=7 => (qualifier + (id - 2) * 16, qualifier + (id - 1) * 16, false, 2),
        8..=13 => (second - 48 + (id - 2) * 8, second - 48 + (id - 1) * 8, false, 3),
        14 | 15 => (semi, final_, id == 15, 5),
        16 | 17 => (final_, decider, id == 17, 6),
        0x18 => (decider, decider + 1, false, 7),
        _ => return None,
    };
    for n in first.max(0)..last {
        let at = usize::try_from(n).ok()? * INTERTOTO_TIE;
        let Some(t) = b.get(at..at + INTERTOTO_TIE) else { continue };
        let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
        // The entry's first side plays at home, the second away; the return
        // leg turns that round.
        if supercup_side(&t[0..4], team) {
            return Some((side(4), i16::from(turned), round));
        }
        if supercup_side(&t[4..8], team) {
            return Some((side(0), i16::from(!turned), round));
        }
    }
    None
}

/// The UEFA cup tie a club plays on one of the European days whose id the
/// champion's cup's finder passes over (`FUN_0042108d` id 2 and 3 falling
/// through to `FUN_0042046e`, which reads the tie with `FUN_00676aaf`): the
/// ties stand in the UEFA cup object's own run — the save block's +0x20 —
/// 41 of them while the associations serve their first season, 44 from the
/// second on. The entry's first side plays at home, the second away; the
/// object keeps its sides in the order of the leg coming, so both legs'
/// days read the one way. The kind is 7 and the round 0. The later
/// rounds' days ask [`uefa_counter_run`], the final's [`uefa_final`].
fn uefa_tie(records: &Records, team: &crate::records::Team) -> Option<((u8, i16), i16)> {
    let ties = records.block(crate::europe_entry::UEFA_CUP)?;
    let count = if records.globals.seasons() < 2 { 0x29 } else { 0x2c };
    for n in 0..count {
        let at = crate::europe_entry::UEFA_TIES + n * INTERTOTO_TIE;
        let Some(t) = ties.get(at..at + INTERTOTO_TIE) else { continue };
        if t[0] == 0 {
            continue;
        }
        let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
        // The first-listed side plays at home; the object has turned its
        // sides for the leg coming, so the note needs no parity of its own.
        if supercup_side(&t[0..4], team) {
            return Some((side(4), 0));
        }
        if supercup_side(&t[4..8], team) {
            return Some((side(0), 1));
        }
    }
    None
}

/// The UEFA cup's rounds by the first row's id (the exe's static table at
/// 0x877280, a short each for the id's low six bits): ids 4 … 9 the
/// second round to the fourth, 12 … 17 the quarter-final to the
/// semi-final, a round's two legs in turn; -1 where no round stands.
const UEFA_STAGES: [i8; 0x12] = [-1, -1, 0, 0, 1, 1, 2, 2, 3, 3, -1, -1, 4, 4, 5, 5, 6, 6];
/// The UEFA cup's final on a neutral ground, its id on the first row.
const UEFA_FINAL: u32 = 0x16;
/// The UEFA cup's tie on a day of a later round (`FUN_004205a4`): the
/// round's ties stand in the object's run from its start to the next
/// round's — the starts at the save block's +0 a word each — the round
/// noted as the club's. An even id is the first leg, the entry's first
/// side at home (`FUN_00676aaf`); an odd one the return leg, its second
/// side at home (`FUN_00676b58`).
fn uefa_counter_run(records: &Records, team: &crate::records::Team, code: u32) -> Option<((u8, i16), i16, u8)> {
    let b = records.block(crate::europe_entry::UEFA_CUP)?;
    let stage = usize::try_from(*UEFA_STAGES.get((code & 0x3f) as usize)?).ok()?;
    let start = |s: usize| -> Option<i64> { Some(i64::from(i32::from_le_bytes(b.get(4 * s..4 * s + 4)?.try_into().ok()?))) };
    let (first, last) = (start(stage)?, start(stage + 1)?);
    let turned = code % 2 == 1;
    for n in first.max(0)..last {
        let at = crate::europe_entry::UEFA_TIES + usize::try_from(n).ok()? * INTERTOTO_TIE;
        let Some(t) = b.get(at..at + INTERTOTO_TIE) else { continue };
        let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
        if supercup_side(&t[0..4], team) {
            return Some((side(4), i16::from(turned), stage as u8));
        }
        if supercup_side(&t[4..8], team) {
            return Some((side(0), i16::from(!turned), stage as u8));
        }
    }
    None
}

/// The UEFA cup's final (`FUN_0042055a`): the one tie at the last round's
/// start (the save block's +0x1c), its first side at home, the ground the
/// turn drew for it (`DAT_00b21abc`, [`SECOND_FINAL_GROUND`]). The finder
/// writes no round; the original notes whatever word an earlier day's
/// finder left on its stack, which the replica does not follow — it
/// notes nought.
fn uefa_final(records: &Records, team: &crate::records::Team) -> Option<((u8, i16), i16)> {
    let b = records.block(crate::europe_entry::UEFA_CUP)?;
    let n = usize::try_from(i32::from_le_bytes(b.get(0x1c..0x20)?.try_into().ok()?)).ok()?;
    let at = crate::europe_entry::UEFA_TIES + n * INTERTOTO_TIE;
    let t = b.get(at..at + 8)?;
    let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
    if supercup_side(&t[0..4], team) {
        return Some((side(4), 0));
    }
    supercup_side(&t[4..8], team).then(|| (side(0), 1))
}

/// The world's final a club plays (`FUN_00676aaf` on the tie at `at` of
/// the European entrants' object): the first side at home, the second
/// away. The finders write the ground the turn set by rule
/// (`DAT_00b21ac8`, `DAT_00b21ac4`) as well, which opens no ticket office.
fn world_tie(records: &Records, team: &crate::records::Team, at: usize) -> Option<((u8, i16), i16)> {
    let t = records.block(crate::europe_entry::ENTRANTS)?.get(at..at + 8)?;
    let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
    if supercup_side(&t[0..4], team) {
        return Some((side(4), 0));
    }
    supercup_side(&t[4..8], team).then(|| (side(0), 1))
}

/// The relegation's match a club plays on a day of its league's row
/// (`FUN_006d9105` → `FUN_006d83ac` on [`crate::promotion::playoff_record`]):
/// a round-robin record (+8 nought) pairs its clubs by index for the
/// code's matchday, a byte each from +0x60 at eight a matchday, the
/// first at home and the opponent of the record's country; a knock-out
/// one asks its tie at +0x36 of 0xe a matchday, the first side at home
/// (`FUN_00676aaf`), the second where the code's high bit turns it
/// (`FUN_00676b58`).
fn relegation_tie(records: &Records, team: &crate::records::Team, code: u32) -> Option<((u8, i16), i16)> {
    let (block, rec) = crate::promotion::playoff_record(records, team)?;
    let word = |at: usize| block.get(at..at + 2).map(|w| u16::from_le_bytes([w[0], w[1]]));
    let matchday = (code & MATCHDAY) as usize;
    if block.get(rec + 8..rec + 0xc)?.iter().all(|&b| b == 0) {
        let teams = usize::try_from(word(rec + 4)? as i16).unwrap_or(0);
        let own = u16::from(team.number());
        for k in (0..teams).step_by(2) {
            let pair = rec + 0x60 + matchday * 8 + k;
            let number = |at: usize| block.get(at).and_then(|&i| word(rec + 0xc + usize::from(i) * 2));
            let (first, second) = (number(pair)?, number(pair + 1)?);
            if first == own {
                return Some(((block[rec], second as i16), 0));
            }
            if second == own {
                return Some(((block[rec], first as i16), 1));
            }
        }
        return None;
    }
    let at = rec + 0x36 + matchday * 0xe;
    let t = block.get(at..at + 8)?;
    let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
    let turned = u16::from(code & TURNED != 0);
    if supercup_side(&t[0..4], team) {
        return Some((side(4), turned as i16));
    }
    supercup_side(&t[4..8], team).then(|| (side(0), 1 - turned as i16))
}

/// Whether a club plays a supercup round (`FUN_006ccf10`): in the one
/// tie; in a tournament the round's tie, or — for the third and fourth
/// round — the first or second of the six waiting there, or a tie of an
/// earlier round not played yet that holds it, the final any tie not
/// played that might still send it there.
fn in_supercup(object: &[u8], team: &crate::records::Team, code: u32, tournament: bool) -> bool {
    use crate::supercup::{FINAL_TIE, SIX, TIE, TIES};
    let in_tie = |at: usize| object.get(at..at + 8).is_some_and(|p| supercup_side(&p[0..4], team) || supercup_side(&p[4..8], team));
    let open = |k: usize| object.get(TIES + k * TIE + PAIRING_FLAGS).copied().unwrap_or(0) == 0;
    let seed = |k: usize| object.get(SIX + 2 * k..SIX + 2 * k + 2).is_some_and(|w| u16::from_le_bytes([w[0], w[1]]) == u16::from(team.number()));
    if !tournament {
        return in_tie(FINAL_TIE);
    }
    match code & MATCHDAY {
        0 => in_tie(TIES),
        1 => in_tie(TIES + TIE),
        2 => in_tie(TIES + 2 * TIE) || seed(0) || open(0) && in_tie(TIES),
        3 => in_tie(TIES + 3 * TIE) || seed(1) || open(1) && in_tie(TIES + TIE),
        4 => {
            in_tie(FINAL_TIE)
                || open(2) && seed(0)
                || open(3) && seed(1)
                || (0..4).any(|k| open(k) && in_tie(TIES + k * TIE))
        }
        _ => false,
    }
}

/// Whether a club takes part in a cup round (`FUN_006d1bb5`): with no tie
/// from the drawn round on, when it has entered; with one, unless the
/// round lies before the drawn one, or it fell out where a later tie
/// stands.
fn in_cup(cup: &[u8], team: &crate::records::Team, code: u32) -> bool {
    let mode = usize::from(cup.get(0x24 - 0x20).copied().unwrap_or(0)).min(crate::opponent::ROUNDS.len() - 1);
    let rounds = &crate::opponent::ROUNDS[mode];
    let drawn = usize::from(cup.get(0x26 - 0x20).copied().unwrap_or(0)).min(rounds.len() - 1);
    let word = |at: usize| cup.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    let final_at = rounds[5].0 + rounds[5].1;
    let number = u16::from(team.number());
    let (mut first, mut own) = (None, None);
    for k in (rounds[drawn].0..=final_at).rev() {
        let at = crate::opponent::PAIRINGS + k * crate::opponent::PAIRING;
        if cup.get(at).copied().unwrap_or(0) == 0 {
            continue;
        }
        first.get_or_insert(k);
        if word(at + 2) == number || word(at + 6) == number {
            own = Some(k);
            break;
        }
    }
    let round_of = |k: usize| rounds.iter().position(|&(s, n)| (s..s + n).contains(&k)).map_or(-1, |r| r as i32);
    let asked = (code & 0xff) as i32;
    match own {
        None => {
            let entrants = usize::try_from(i16::from_le_bytes([cup[0x2a - 0x20], cup[0x2b - 0x20]])).unwrap_or(0);
            (0..entrants).any(|k| word(0x528 - 0x20 + 4 * k) == number)
        }
        Some(k) => {
            let (own, first) = (round_of(k), round_of(first.unwrap_or(k)));
            if asked < drawn as i32 {
                false
            } else if own < asked {
                own >= first
            } else {
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The turn's grounds drawn on NewSeason000 as the original drew them
    /// there: every slot's country, every cup final's ground (Hertha's
    /// Olympiastadion, the others' biggest, England's national stadium),
    /// the third final's and the fourth's as the first's come out byte for
    /// byte; the drawn ones by the same rule as the original's — the
    /// supercup's a club of the first league, the Ligapokal's of the first
    /// eighteen of the second, the finals' a land of the list at its
    /// biggest ground —, the words between untouched.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_turn_draws_its_grounds_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/NewSeason000.an3");
        if !path.exists() {
            eprintln!("no NewSeason000 among the kept saves");
            return;
        }
        let load = || Records::from_save(Save::read(&path).unwrap()).unwrap();
        let theirs = load();
        let end = LEAGUE_CUP_GROUNDS + 4 * LEAGUE_CUP_TIES;
        let at = |r: &Records, k: usize| {
            let b = r.block(FINALS_BLOCK).unwrap();
            (b[k], i16::from_le_bytes([b[k + 2], b[k + 3]]))
        };
        let in_league = |r: &Records, (country, number): (u8, i16), level: u8, places: usize| {
            let l = crate::opponent::League::of(r, country.into(), level).unwrap();
            (0..places).any(|p| l.team(p) == number)
        };
        let slots = usize::try_from(theirs.globals.more_count()).unwrap() + 1;
        for seed in 1..40 {
            let mut ours = load();
            for g in ours.block_mut(FINALS_BLOCK).unwrap()[SUPERCUP_GROUNDS..end].chunks_mut(4) {
                (g[0], g[2], g[3]) = (0x55, 0x55, 0x55);
            }
            let k = FIXED_FINAL_GROUND - 4;
            ours.block_mut(FINALS_BLOCK).unwrap()[k..k + 4].copy_from_slice(&[0; 4]);
            draw_grounds(&mut ours, &mut crate::random::Random::new(seed));
            let (a, b) = (ours.block(FINALS_BLOCK).unwrap(), theirs.block(FINALS_BLOCK).unwrap());
            assert_eq!(a[CUP_FINAL_GROUNDS..CHAMPIONS_FINAL_GROUND], b[CUP_FINAL_GROUNDS..CHAMPIONS_FINAL_GROUND], "the cup finals");
            assert_eq!(a[FIXED_FINAL_GROUND - 4..COPIED_FINAL_GROUND], b[FIXED_FINAL_GROUND - 4..COPIED_FINAL_GROUND]);
            assert_eq!(a[COPIED_FINAL_GROUND..LEAGUE_CUP_GROUNDS], a[CHAMPIONS_FINAL_GROUND..SECOND_FINAL_GROUND]);
            for r in [&ours, &theirs] {
                for s in 0..slots {
                    let (country, number) = at(r, SUPERCUP_GROUNDS + 4 * s);
                    assert_eq!(country, at(&theirs, SUPERCUP_GROUNDS + 4 * s).0);
                    if country == ENGLAND {
                        assert_eq!(number, NATIONAL_GROUND);
                    } else {
                        assert!(in_league(r, (country, number), 0, 24), "slot {s}: {country}.{number}");
                    }
                }
                for t in 0..LEAGUE_CUP_TIES {
                    let g = at(r, LEAGUE_CUP_GROUNDS + 4 * t);
                    assert!(g.0 == GERMANY && in_league(r, g, 1, LEAGUE_CUP_PLACES as usize), "tie {t}: {g:?}");
                }
                for k in [CHAMPIONS_FINAL_GROUND, SECOND_FINAL_GROUND] {
                    let (land, number) = at(r, k);
                    assert!(FINAL_LANDS.contains(&land));
                    assert_eq!(number, final_ground(r, land).0, "{land}.{number}");
                }
            }
        }
        assert_eq!(at(&theirs, CUP_FINAL_GROUNDS), (GERMANY, 11), "Hertha's ground");
    }

    /// On every kept save of the original — mid-season, the new season's
    /// first day, the second season after a cup exit — the calendar the
    /// replica builds from the save's fixtures holds the league's, the
    /// cup's and the supercup's days byte for byte as the original's
    /// calendar there; the other competitions' days (European cups, a
    /// national coach's) stay empty, the planner too.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_books_its_fixtures_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let (mut days, mut saves, mut supercup) = (0, 0, 0);
        for name in ["A.an3", "Ap.an3", "Toni.an3", "SeasonEnd364.an3", "NewSeason000.an3", "S2c.an3", "S2late.an3"] {
            let load = || Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
            let (mut ours, theirs) = (load(), load());
            open_season(&mut ours, &data.calendar);
            saves += 1;
            assert!(ours.planners.iter().all(|p| (0..PLANNER_DAYS).all(|d| p.entry(d)[0] == 0)), "{name}");
            for d in 0..PLANNER_DAYS {
                let (x, y) = (ours.calendars[0].entry(d), theirs.calendars[0].entry(d));
                let code = u32::from_le_bytes([y[4], y[5], y[6], y[7]]) & COMPETITION;
                if y[0] == MATCH && (code < LEAGUE_CODES || code == CUP || code == SUPERCUP) {
                    supercup += i32::from(code == SUPERCUP);
                    assert_eq!(x, y, "{name} day {d}");
                    days += 1;
                } else {
                    assert_eq!(x, [0; PLANNER_ENTRY], "{name} day {d}");
                }
            }
        }
        assert!(days > 36 * saves && supercup > 0, "{days} {supercup}");
    }

    /// On the original's saves the human clubs' referees come out as the
    /// original noted them: noted anew from the day before, a club whose
    /// next match stands as the save has it finds that match's booking and
    /// its man again.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_human_clubs_referees_come_out_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let mut seen = Vec::new();
        for name in ["NewSeason000.an3", "A.an3", "A2.an3", "S2c.an3", "S2late.an3"] {
            let path = keeps.join(name);
            if !path.exists() {
                eprintln!("no {name} among the kept saves");
                continue;
            }
            let load = || Records::from_save(Save::read(&path).unwrap()).unwrap();
            let theirs = load();
            let mut ours = load();
            let today = (theirs.globals.day() as usize).saturating_sub(1);
            let mut random = crate::random::Random::new(1);
            note_next_matches(&mut ours, &data, today, &mut random);
            for country in crate::opponent::played_nations(&theirs) {
                for t in 0..theirs.countries.team_count(usize::from(country)).max(0) as u16 {
                    let (Some(a), Some(b)) = (theirs.team(country, t), ours.team(country, t)) else { continue };
                    let next = |x: &crate::records::Team| (x.next_day(), x.next_country(), x.next_number(), x.next_venue(), x.next_kind());
                    if a.humans() == [0, 0] || a.level() >= NO_LEAGUE || next(a) != next(b) || a.next_kind() == 0 {
                        continue;
                    }
                    assert_eq!(b.referee(), a.referee(), "{name} {country}/{t} next {:?}", next(a));
                    seen.push((name, a.next_kind(), a.referee()));
                }
            }
        }
        assert!(seen.iter().filter(|s| s.2 != 0).count() >= 3, "{seen:?}");
        eprintln!("{seen:?}");
    }

    /// The matchday's end loads each listed side's next opponent: one
    /// abroad (the world cup's South American champion, country 8 on save
    /// A) draws once in its fresh slot, one with a team record nothing,
    /// and a nation's side or a country not played is not looked at
    /// (`FUN_0062c74b`, `FUN_0063d5fa`).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_listed_sides_opponent_abroad_draws_its_load() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let path = dir.parent().unwrap().join("saves-kept/A.an3");
        if !path.exists() {
            eprintln!("no A.an3 among the kept saves");
            return;
        }
        let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
        let home = crate::opponent::played_nations(&records)[0];
        let abroad = 8u8;
        assert!(!matches!(records.countries.kind(usize::from(abroad)), 1 | 2));
        let kept = (1..80u8).find(|&c| matches!(records.countries.kind(usize::from(c)), 1 | 2) && !records.globals.played(i16::from(c))).unwrap();
        for (number, foe) in [(0u16, abroad), (1, kept), (2, 0)] {
            let team = records.team_mut(home, number).unwrap();
            team.set_next_country(foe);
            team.set_next_number(3);
        }
        let not_played = (1..80u8).find(|&c| !records.globals.played(i16::from(c))).unwrap();
        let h = home as u8;
        let sides = [[(h, 0), (h, 1)], [(h, 2), (not_played, 0)], [(h, 200), (h, 200)]];
        let mut random = crate::random::Random::new(7);
        let mut expected = random.clone();
        load_next_opponents(&records, &sides, &mut random);
        expected.below(30);
        assert_eq!(random, expected);
    }

    /// On the original's saves — the new season's first day, mid-season,
    /// late in the second — every played club's next match as the replica
    /// finds it from the day before the save agrees with the one the
    /// original noted: the league's, the cup's, the supercup's, the
    /// Intertoto's, the champion's cup's and the UEFA cup's (the clubs in
    /// no league not looked at).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_clubs_next_matches_come_out_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let mut misses = Vec::new();
        let mut all = 0;
        let mut eight = 0;
        let mut five = 0;
        let mut seven = 0;
        for name in ["NewSeason000.an3", "A.an3", "S2late.an3"] {
            let n = Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
            // The saves stand before their day's matches: what they noted
            // was looked for from the day before on.
            let today = (n.globals.day() as usize).saturating_sub(1);
            for country in crate::opponent::played_nations(&n) {
                for t in 0..n.countries.team_count(usize::from(country)).max(0) as u16 {
                    let team = n.team(country, t).unwrap();
                    // Not looked at: a club in no league, and one whose next
                    // match is of a kind not built — the world's. The
                    // Intertoto's, the champion's cup's and the UEFA cup's
                    // are built, but a save stands where their words for a tie
                    // long played are what the note of that time left — the
                    // original notes a club again around every match of its
                    // own — so those are compared only while their day lies
                    // in the days looked over.
                    let day = team.next_day();
                    let fresh = day > 0 && day as usize > today && day as usize <= (today + LOOK_AHEAD).min(SEASON_DAYS - 1);
                    let built = matches!(team.next_kind(), NEXT_EUROPE | NEXT_UEFA | NEXT_INTERTOTO | NEXT_EUROPEAN_SUPERCUP | NEXT_WORLD_CUP) && fresh;
                    if team.next_country() == 0 && team.next_kind() == 0 || team.level() >= NO_LEAGUE
                        || (5..=10).contains(&team.next_kind()) && !built
                    {
                        continue;
                    }
                    all += 1;
                    if team.next_kind() == 8 {
                        eight += 1;
                    }
                    if team.next_kind() == NEXT_EUROPE {
                        five += 1;
                    }
                    if team.next_kind() == NEXT_UEFA {
                        seven += 1;
                    }
                    let mine = next_match(&n, &data.calendar, team, today);
                    let theirs = NextMatch {
                        day: team.next_day(),
                        opponent: (team.next_country(), team.next_number()),
                        venue: team.next_venue(),
                        kind: team.next_kind(),
                        round: team.next_round(),
                    };
                    if mine != Some(theirs) {
                        misses.push(format!("{name} {country}/{t}: mine {mine:?} theirs {theirs:?}"));
                    }
                }
            }
            // The UEFA cup's ties name clubs of unplayed countries as
            // well, and the original looked at those too: no fixture
            // stands in their league's rows, so the note of the tie is
            // their next match. They are compared on their own, over all
            // the countries — and their slots share one club's words over
            // the league's levels, which is why they count many to a tie.
            for country in 0..=255u16 {
                for t in 0..n.countries.team_count(usize::from(country)).max(0) as u16 {
                    let Some(team) = n.team(country, t) else { continue };
                    if team.next_kind() != NEXT_UEFA {
                        continue;
                    }
                    let day = team.next_day();
                    if day <= 0 || day as usize <= today || day as usize > (today + LOOK_AHEAD).min(SEASON_DAYS - 1) {
                        continue;
                    }
                    seven += 1;
                    let mine = next_match(&n, &data.calendar, team, today);
                    let theirs = NextMatch {
                        day,
                        opponent: (team.next_country(), team.next_number()),
                        venue: team.next_venue(),
                        kind: team.next_kind(),
                        round: team.next_round(),
                    };
                    if mine != Some(theirs) {
                        misses.push(format!("{name} {country}/{t}: mine {mine:?} theirs {theirs:?}"));
                    }
                }
            }
        }
        // The Intertoto's words are few but there: `NewSeason000.an3` stands
        // where five clubs of the played countries note a first leg on day 3.
        // The champion's cup's are more: 17 mid-season, 8 at the season's
        // start, where its qualifying rounds and its group stage are on.
        // The UEFA cup's are many: `A.an3` stands the day before a leg, so
        // its 41 ties note their two sides over the league's club slots.
        assert!(all > 400 && eight >= 5 && five >= 20 && seven >= 500 && misses.is_empty(), "{} misses of {all} ({eight} Intertoto, {five} European, {seven} UEFA):\n{}", misses.len(), misses.join("\n"));
    }

    /// The original's saves note no club's later UEFA round in the days
    /// looked over — the draw comes after their last notes — so the
    /// finders are read against the drawn ties themselves: on `S2c.an3`
    /// the quarter-final's (ties 138 … 145, ids 12 and 13: its legs the
    /// first side and then the second at home, round 4), on `S2late.an3`
    /// the final's (tie 152, id 22, the first side at home, round nought),
    /// the day before each.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_uefa_cups_later_rounds_name_the_drawn_ties() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let mut checked = 0;
        for (name, ties, round) in [("S2c.an3", 138..146, 4), ("S2late.an3", 152..153, 0)] {
            let n = Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
            let days: Vec<_> = (0..SEASON_DAYS).filter(|&d| {
                let c = data.calendar.entry(0, d);
                c & COMPETITION == EUROPEAN && (if round == 0 { c & 0xff == UEFA_FINAL } else { matches!(c & 0xff, 12 | 13) })
            }).collect();
            assert!(!days.is_empty(), "{name}");
            let b = n.block(crate::europe_entry::UEFA_CUP).unwrap().to_vec();
            for k in ties {
                let t = &b[crate::europe_entry::UEFA_TIES + k * INTERTOTO_TIE..][..8];
                let side = |x: usize| (t[x], i16::from_le_bytes([t[x + 2], t[x + 3]]));
                for &d in &days {
                    let back = data.calendar.entry(0, d) % 2 == 1;
                    for (own, other, home) in [(side(0), side(4), !back), (side(4), side(0), back)] {
                        let team = n.team(own.0.into(), own.1 as u16).unwrap();
                        let m = next_match(&n, &data.calendar, team, d - 1).unwrap();
                        assert_eq!(m, NextMatch { day: d as i16, opponent: other, venue: i16::from(!home), kind: NEXT_UEFA, round }, "{name} tie {k} day {d}");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked >= 34, "{checked}");
    }

    /// The world's two finals on the calendar's first row: a club on
    /// either side of the European supercup's or the world cup's tie notes
    /// it from the day before as a final (round 7) of kind 9 or 10, at home
    /// on the first side; a club in neither tie passes the day over. (No
    /// kept save stands where a played country's club is in one, so the
    /// tie is written into `A.an3`'s European object.)
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_worlds_finals_are_noted_as_a_clubs_next_match() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let mut n = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let country = crate::opponent::played_nations(&n)[0];
        let (home, away, other) = (n.team(country, 0).unwrap().clone(), n.team(country, 1).unwrap().clone(), n.team(country, 2).unwrap().clone());
        let side = |t: &crate::records::Team| [t.country(), 0, t.number(), 0];
        let mut checked = 0;
        for (code, tie, kind) in [(EUROPEAN_SUPERCUP_DAY, EUROPEAN_SUPERCUP_TIE, NEXT_EUROPEAN_SUPERCUP), (WORLD_CUP_DAY, WORLD_CUP_TIE, NEXT_WORLD_CUP)] {
            let Some(d) = (1..SEASON_DAYS).find(|&d| data.calendar.entry(0, d) & COMPETITION == code) else { continue };
            let b = n.block_mut(crate::europe_entry::ENTRANTS).unwrap();
            b[tie..tie + 4].copy_from_slice(&side(&home));
            b[tie + 4..tie + 8].copy_from_slice(&side(&away));
            let as_side = |t: &crate::records::Team| (t.country(), t.number() as i16);
            assert_eq!(next_match(&n, &data.calendar, &home, d - 1), Some(NextMatch { day: d as i16, opponent: as_side(&away), venue: 0, kind, round: WORLD_ROUND }), "day {d}");
            assert_eq!(next_match(&n, &data.calendar, &away, d - 1), Some(NextMatch { day: d as i16, opponent: as_side(&home), venue: 1, kind, round: WORLD_ROUND }), "day {d}");
            assert!(next_match(&n, &data.calendar, &other, d - 1).is_none_or(|m| m.day as usize != d), "day {d}");
            n.block_mut(crate::europe_entry::ENTRANTS).unwrap()[tie..tie + 8].fill(0);
            checked += 1;
        }
        assert_eq!(checked, 2, "both finals stand on the calendar's first row");
    }

    /// The world's days leave the office records alone: noted anew from the
    /// day before, a patched tie's sides do note the European supercup's or
    /// the world cup's final as their next match — kind 9 or 10, round 7 —
    /// but `FUN_0062bfc9` answers those kinds with neither of its two
    /// office writers, so the ticket office's block stands byte for byte as
    /// the save has it. (The tie is patched into `A.an3` as its sibling
    /// does.)
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_worlds_final_days_open_no_office_record() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let mut n = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let country = crate::opponent::played_nations(&n)[0];
        let (home, away) = (n.team(country, 0).unwrap().clone(), n.team(country, 1).unwrap().clone());
        let side = |t: &crate::records::Team| [t.country(), 0, t.number(), 0];
        let office = |r: &Records| r.block(crate::presale::SALES_AT).map(<[u8]>::to_vec);
        let noted = |t: &crate::records::Team| (t.next_day(), t.next_country(), t.next_number(), t.next_venue(), t.next_kind(), t.next_round());
        let mut checked = 0;
        for (code, tie, kind) in [(EUROPEAN_SUPERCUP_DAY, EUROPEAN_SUPERCUP_TIE, NEXT_EUROPEAN_SUPERCUP), (WORLD_CUP_DAY, WORLD_CUP_TIE, NEXT_WORLD_CUP)] {
            let Some(d) = (1..SEASON_DAYS).find(|&d| data.calendar.entry(0, d) & COMPETITION == code) else { continue };
            let b = n.block_mut(crate::europe_entry::ENTRANTS).unwrap();
            b[tie..tie + 4].copy_from_slice(&side(&home));
            b[tie + 4..tie + 8].copy_from_slice(&side(&away));
            let before = office(&n);
            let mut random = crate::random::Random::new(1);
            note_next_matches(&mut n, &data, d - 1, &mut random);
            let (h, a) = (n.team(country, 0).unwrap(), n.team(country, 1).unwrap());
            assert_eq!(noted(h), (d as i16, away.country(), away.number() as i16, 0, kind, WORLD_ROUND), "day {d} kind {kind}: the first side at home");
            assert_eq!(noted(a), (d as i16, home.country(), home.number() as i16, 1, kind, WORLD_ROUND), "day {d} kind {kind}: the second away");
            assert_eq!(office(&n), before, "day {d} kind {kind} opened an office record");
            n.block_mut(crate::europe_entry::ENTRANTS).unwrap()[tie..tie + 8].fill(0);
            checked += 1;
        }
        assert_eq!(checked, 2, "both finals stand on the calendar's first row");
    }

    /// A relegation's day in a club's league row: a round-robin play-off
    /// record pairs its clubs by index for the code's matchday, the first
    /// at home; a knock-out one names its tie, turned where the code says;
    /// a club of the level the record does not list passes the day over.
    /// Each notes it as kind 0xb, round 0. (Only countries 0x18 and 0x3b
    /// hold relegation days, and no kept save plays either, so `A.an3`
    /// takes the country as played and the record written in.)
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_relegation_day_is_noted_as_a_clubs_next_match() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let load = || Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let base = load();
        let mut checked = 0;
        for country in 0..=255u16 {
            for level in 0..base.countries.leagues(usize::from(country)).max(0) as u8 {
                let Some(row) = data.calendar.row(country, usize::from(level)) else { continue };
                let Some(d) = (1..SEASON_DAYS).find(|&d| data.calendar.entry(row, d) & COMPETITION == RELEGATION && data.calendar.entry(0, d) == 0) else { continue };
                let code = data.calendar.entry(row, d);
                let clubs: Vec<_> = (0..base.countries.team_count(usize::from(country)).max(0) as u16)
                    .filter_map(|t| base.team(country, t))
                    .filter(|t| t.level() == level)
                    .cloned()
                    .take(5)
                    .collect();
                let side = |t: &crate::records::Team| (t.country(), t.number() as i16);
                let note = |opponent: (u8, i16), venue: i16| Some(NextMatch { day: d as i16, opponent, venue, kind: NEXT_RELEGATION, round: 0 });
                for knockout in [false, true] {
                    let mut n = load();
                    n.countries.put(0xae61ae + usize::from(country), 1u8);
                    let b = n.block_mut(crate::promotion::PLAYOFFS).unwrap();
                    b.fill(0);
                    b[0x1240 - 0x20..0x1240 - 0x1e].copy_from_slice(&1i16.to_le_bytes());
                    b[0..2].copy_from_slice(&(country as i16).to_le_bytes());
                    b[2..4].copy_from_slice(&i16::from(level).to_le_bytes());
                    b[4..6].copy_from_slice(&4i16.to_le_bytes());
                    for (k, t) in clubs[..4].iter().enumerate() {
                        b[0xc + k * 2..0xe + k * 2].copy_from_slice(&u16::from(t.number()).to_le_bytes());
                    }
                    let md = (code & MATCHDAY) as usize;
                    let turned = i16::from(code & TURNED != 0);
                    if knockout {
                        b[8] = 1;
                        let at = 0x36 + md * 0xe;
                        b[at..at + 4].copy_from_slice(&[country as u8, 0, clubs[0].number(), 0]);
                        b[at + 4..at + 8].copy_from_slice(&[country as u8, 0, clubs[1].number(), 0]);
                        assert_eq!(next_match(&n, &data.calendar, &clubs[0], d - 1), note(side(&clubs[1]), turned), "{country}/{level} day {d}");
                        assert_eq!(next_match(&n, &data.calendar, &clubs[1], d - 1), note(side(&clubs[0]), 1 - turned), "{country}/{level} day {d}");
                        assert!(next_match(&n, &data.calendar, &clubs[2], d - 1).is_none_or(|m| m.day as usize != d));
                    } else {
                        b[0x60 + md * 8..0x64 + md * 8].copy_from_slice(&[3, 0, 1, 2]);
                        assert_eq!(next_match(&n, &data.calendar, &clubs[3], d - 1), note(side(&clubs[0]), 0), "{country}/{level} day {d}");
                        assert_eq!(next_match(&n, &data.calendar, &clubs[0], d - 1), note(side(&clubs[3]), 1), "{country}/{level} day {d}");
                        assert_eq!(next_match(&n, &data.calendar, &clubs[2], d - 1), note(side(&clubs[1]), 1), "{country}/{level} day {d}");
                        if let Some(other) = clubs.get(4) {
                            assert!(next_match(&n, &data.calendar, other, d - 1).is_none_or(|m| m.day as usize != d));
                        }
                    }
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 2, "the first leagues of 0x18 and 0x3b hold relegation days");
    }

    /// England's league cup in an English club's calendar: on the kept
    /// saves every one of its days names the club's tie while the club is
    /// in the cup — the host's ground, the same opponent its next match
    /// names the day before — and nothing once it is out. (No kept save
    /// has an English club noting a league cup tie as its next match.)
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_league_cup_books_its_days_as_the_original_notes_them() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let data = crate::data::Data::load(&dir).unwrap();
        let (mut days, mut named, mut noted, mut misses) = (0, 0, 0, Vec::new());
        for name in ["NewSeason000.an3", "A.an3", "S2c.an3", "S2late.an3"] {
            let n = Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
            if !crate::opponent::played_nations(&n).contains(&u16::from(ENGLAND)) {
                continue;
            }
            let cup = n.block(crate::cup_draw::LEAGUE_CUP).unwrap();
            for t in 0..n.countries.team_count(usize::from(ENGLAND)).max(0) as u16 {
                let team = n.team(u16::from(ENGLAND), t).unwrap();
                if team.level() >= NO_LEAGUE {
                    continue;
                }
                let mut planner = calendar();
                book_fixtures(&n, &data.calendar, (u16::from(ENGLAND), t), &mut planner);
                for d in 0..SEASON_DAYS {
                    let code = fixture(&n, &data.calendar, team, d);
                    if code & COMPETITION != LEAGUE_CUP {
                        continue;
                    }
                    days += 1;
                    let e = planner.entry(d);
                    assert_eq!(e[0] == MATCH, in_cup(cup, team, code), "{name} {t} day {d}");
                    if e[0] != MATCH || e[MATCH_HOME] == 0 {
                        continue;
                    }
                    named += 1;
                    let side = |at: usize| (e[at], i16::from_le_bytes([e[at + 2], e[at + 3]]));
                    assert!(side(MATCH_HOME) == (ENGLAND, t as i16) || side(MATCH_AWAY) == (ENGLAND, t as i16), "{name} {t} day {d}");
                    // The host's ground, a final on neutral ground the cup's.
                    if (code & MATCHDAY) as usize != FINAL || code & NEUTRAL != NEUTRAL_FINAL {
                        assert_eq!(e[MATCH_VENUE..MATCH_VENUE + 4], e[MATCH_HOME..MATCH_HOME + 4], "{name} {t} day {d}");
                    }
                    // The club's next match looked for the day before
                    // (`FUN_0062bfc9`) is this tie.
                    let (other, venue) = if side(MATCH_HOME) == (ENGLAND, t as i16) { (side(MATCH_AWAY), 0) } else { (side(MATCH_HOME), 1) };
                    let next = d.checked_sub(1).and_then(|y| next_match(&n, &data.calendar, team, y));
                    noted += 1;
                    if next.map(|m| (m.day as usize, m.opponent, m.venue, m.kind)) != Some((d, other, venue, NEXT_CUP)) {
                        misses.push(format!("{name} {t} day {d}: {other:?} {venue}, next {next:?}"));
                    }
                }
            }
        }
        assert!(days > 0 && named > 0 && noted > 0 && misses.is_empty(), "{days} days, {named} named, {noted} noted: {misses:?}");
    }

    fn calendar() -> Planner {
        Planner::new(&vec![0; Planner::SIZE]).unwrap()
    }

    fn camp(calendar: &mut Planner, start: usize, end: usize) {
        let mut first = [0; PLANNER_ENTRY];
        first[0] = CAMP;
        first[1] = 1;
        first[4] = 1;
        first[6] = 7;
        calendar.set_entry(start, first);
        let mut last = [0; PLANNER_ENTRY];
        last[0] = CAMP;
        last[1] = 1;
        calendar.set_entry(end, last);
    }

    #[test]
    fn a_camp_ends_later_or_sooner() {
        let mut c = calendar();
        camp(&mut c, 70, 71);
        assert!(in_camp(&c, 70) && in_camp(&c, 71) && !in_camp(&c, 72));
        assert!(move_camp_end(&mut c, 75, 65));
        assert_eq!(day(&c, 71).kind(), 0);
        assert!(in_camp(&c, 73) && day(&c, 75).kind() == CAMP && !in_camp(&c, 76));
        assert!(move_camp_end(&mut c, 72, 65));
        assert!(!in_camp(&c, 73) && day(&c, 72).kind() == CAMP);
        // Not on today or before.
        assert!(!move_camp_end(&mut c, 65, 65));
    }

    #[test]
    fn a_party_is_booked_and_cleared() {
        let mut c = calendar();
        book(&mut c, 80, PARTY, 2);
        assert_eq!((day(&c, 80).kind(), day(&c, 80).value()), (PARTY, 2));
        clear(&mut c, 80);
        assert_eq!(day(&c, 80).kind(), 0);
    }
}

/// A table of u16 values a u32 apart.
fn every_fourth(exe: &Exe, at: u32, count: usize) -> io::Result<Vec<u16>> {
    let bytes = exe.bytes(at, 4 * count)?;
    Ok(bytes.chunks(4).map(|c| u16::from_le_bytes([c[0], c[1]])).collect())
}

