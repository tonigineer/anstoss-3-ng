//! The clubs' statistics tables a league day rebuilds for each league
//! played (`FUN_00724739(country, level)`, called by `FUN_0072530e`): the
//! league's lists, by its list index (`FUN_00677b07`), cleared first and
//! then refilled club by club in the league's own order (the copy
//! `FUN_00692045` makes, its +0x26), each club fetched as the game builds
//! it (`FUN_0063dd1c`) and put back unchanged (`FUN_0063a317`). Nothing is
//! drawn.
//!
//! Each list is an object of `base + index × stride` whose data the save
//! keeps from its +0x20 (the block named by the base), and whose list
//! control stands behind the data: its capacity, its rows and their size.
//! A club's row goes in by the control's sorted insert (`FUN_006c5bac`
//! through its vtable +0xc), its order the list's comparator (vtable +4):
//! for every list here the word at +4, strictly greater, its second word
//! deciding only between below and level. A row of the same country and
//! number (vtable +8, `FUN_006c5b66`) gives way.
//!
//! Then each club's men in squad order (the club's +0xb50, the live
//! objects whose +0x55 … +0x57 and +0xc3 are the record's +0x254, +0x255,
//! +0x25b and +0x277): those who came on today go to the list of the most
//! often brought on, those who went off whole (not sent off) to the
//! most often taken off, and a scorer of a first-league club to the
//! scorers' quota list of his country (never cleared); then the team
//! counts the day's on and off and the comers-on's goals on, and its rows
//! of the substitutions' lists follow.
//!
//! Between them the fans, the day's form and the men's months at the
//! club go to their lists, and the club's gates of the season are written
//! anew at its place in the league's attendance slot.

use crate::league::LeagueTables;
use crate::opponent::League;
use crate::records::{Records, Team};

/// A list: its base and stride, the size of its rows, and how its clear
/// leaves it.
struct List {
    base: u32,
    rows: usize,
    row: usize,
    clear: Clear,
    /// Bytes the original leaves as its stack held them (the row's byte
    /// behind a country stored as a byte); the replica writes nought, so
    /// only the test against the original's kept saves
    /// (`a_league_day_rebuilds_the_tables_a_save_keeps`) reads them, to
    /// mask them out.
    #[cfg_attr(not(test), allow(dead_code))]
    loose: &'static [usize],
}

enum Clear {
    /// All its data nought (`FUN_007cff4b`).
    All,
    /// The series' clear (`FUN_00722860`, `FUN_007229f6`): each row's
    /// country and its words +4, +6 and +8 nought, its number and its
    /// opponent kept.
    Series,
    /// The season target's (`FUN_00722fa2`): each row's country nought and
    /// its value −100, its number kept.
    Target,
    /// Not cleared by the day: the list goes on from day to day.
    Never,
}

/// The rows each list holds.
const ROWS: usize = 24;
/// The best and the worst series (`DAT_00ae6e70`, `DAT_00ae7bb8`, 0x154 a
/// league): country, number, the points of the run (+4), its games (+6),
/// the draws since the last defeat resp. win (+8), and the number last
/// lost to resp. beaten (+0xa, −1 none).
const BEST_SERIES: List = List { base: 0xae6e50, rows: ROWS, row: 12, clear: Clear::Series, loose: &[] };
const WORST_SERIES: List = List { base: 0xae7b98, rows: ROWS, row: 12, clear: Clear::Series, loose: &[] };
/// The minutes without a goal and without one against (`DAT_00ae8900`,
/// `DAT_00ae90a8`, 0xc4 a league): the team's +0x108 and +0x10a.
const NO_GOAL: List = List { base: 0xae88e0, rows: ROWS, row: 6, clear: Clear::All, loose: &[] };
const NO_GOAL_AGAINST: List = List { base: 0xae9088, rows: ROWS, row: 6, clear: Clear::All, loose: &[] };
/// The penalties awarded and scored (`DAT_00aeab60`, 0xf4 a league; the
/// club's +0xdea and +0xdeb, the team's +0x332 and +0x333).
const PENALTIES: List = List { base: 0xaeab40, rows: ROWS, row: 8, clear: Clear::All, loose: &[] };
const PENALTIES_STRIDE: u32 = 0xf4;
/// The places above the season's target (`DAT_00aec230`, 0xc4 a league).
const TARGET: List = List { base: 0xaec210, rows: ROWS, row: 6, clear: Clear::Target, loose: &[] };
const NO_TARGET: i16 = -100;
/// When the goals fell (`DAT_00aed360`, 0x1a0 a league): no list but a row
/// a club in the league's order, its goals for and against in the six
/// quarter hours (the team's +0x88c and +0x892, a byte each).
const SLICES: List = List { base: 0xaed340, rows: ROWS, row: 16, clear: Clear::All, loose: &[] };
/// The clean sheets (`DAT_00af07b8`, 0xf4 a league): the team's +0x338, and
/// its games, the club's +0xd24 and +0xd25 (the team's +0x260, +0x261).
const CLEAN: List = List { base: 0xaf0798, rows: ROWS, row: 8, clear: Clear::All, loose: &[] };
/// The clubs' substitutions (`DAT_00ae9850`, `DAT_00aea1d8`, 0xf4 a
/// league): the men brought on (the team's +0x339, `FUN_00722d1c`, only
/// with any) and their goals (+0x33b), the men taken off (+0x33a,
/// `FUN_00722dda`, only with any; its second word nought).
const SUBS_ON: List = List { base: 0xae9830, rows: ROWS, row: 8, clear: Clear::All, loose: &[] };
const SUBS_OFF: List = List { base: 0xaea1b8, rows: ROWS, row: 8, clear: Clear::All, loose: &[] };
/// The comers-on's goals (`DAT_00af1140`, 0xf4 a league, `FUN_007236b4`):
/// all of them (+0x33b) and today's (+0x33c), every club.
const SUB_GOALS: List = List { base: 0xaf1120, rows: ROWS, row: 8, clear: Clear::All, loose: &[] };
/// The men most often brought on and taken off (`DAT_00aee3a0`,
/// `DAT_00aeef08`, 0x124 a league, `FUN_00723291`, `FUN_0072336f`): twenty
/// rows of the man's id and names, his count (+6), and his club's country
/// (a byte, +8) and number (+0xa); by the count, more first
/// (`FUN_00723244`, `FUN_00723322`).
const MOST_ON: List = List { base: 0xaee380, rows: PLAYER_ROWS, row: 12, clear: Clear::All, loose: &[9] };
const MOST_OFF: List = List { base: 0xaeeee8, rows: PLAYER_ROWS, row: 12, clear: Clear::All, loose: &[9] };
/// The scorers' quota (`DAT_00af3968`, 0x174 a country by its slot,
/// `FUN_00723b58`): twenty rows of the man's id and names, his own club's
/// country (a byte, +6) and number (+8), his goals (+0xa) and games
/// (+0xc) in its league's slot, and 1; by goals a hundred games, on the
/// same by more goals (`FUN_00723ab2`). The day never clears it.
const QUOTA: List = List { base: 0xaf3948, rows: PLAYER_ROWS, row: 16, clear: Clear::Never, loose: &[7] };
const PLAYER_ROWS: usize = 20;
/// The fans (`DAT_00aeb4e8`, 0x154 a league, `FUN_00722f4e`): their number
/// (an i32 at +4), and their share, ten times the number over the
/// country's base (+8); by the number (`FUN_00722f09`).
const FANS: List = List { base: 0xaeb4c8, rows: ROWS, row: 12, clear: Clear::All, loose: &[] };
/// The day's form (`DAT_00aec9d8`, 0xf4 a league, `FUN_007230e1`): ten
/// times the mean grade of the men who started (the record's +0x273, its
/// low four bits), and how many of the club's men the league's Elf des
/// Tages holds; by the form (`FUN_00723094`).
const FORM: List = List { base: 0xaec9b8, rows: ROWS, row: 8, clear: Clear::All, loose: &[] };
/// The men's months at the club (`DAT_00aefa70`, 0x154 a league,
/// `FUN_0072344d`): the squad's last man's months over the squad's size
/// (the sum the loop adds up is never read), the size, and the longest
/// serving man's name (his nickname when it is shown, else his last name)
/// and months; by the first (`FUN_00723400`).
const TENURE: List = List { base: 0xaefa50, rows: ROWS, row: 12, clear: Clear::All, loose: &[] };
/// The fans' base by the country's system (`DAT_008a7d70` by
/// `DAT_00ae5d0c`), the league level's weight (`DAT_008a7d9c`), that of
/// the table place by level (`DAT_008a7db4`) and by place
/// (`DAT_008a7dd0`).
const FANS_BASE: [i32; 11] = [60000, 40000, 40000, 40000, 40000, 130000, 12000, 6000, 4000, 5000, 50000];
const FANS_LEVEL: [i32; 6] = [18, 7, 5, 5, 5, 5];
const FANS_PLACE_LEVEL: [i32; 7] = [12, 5, 3, 3, 3, 3, 0];
const FANS_PLACE: [i32; 25] = [17, 17, 13, 10, 10, 10, 6, 6, 6, 6, 2, 2, 2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
/// The country whose lower leagues share the level's weight among them
/// beyond the second.
const GERMANY: u16 = 0xe;
/// Under or at this the league's divisor counts as a hundred.
const FANS_DIVISOR: i16 = 100;
/// The team's fields the fans read: the fans' class (club +0xec), the
/// table place and the last season's (club +0x109, +0x10b), the season's
/// flags (`FUN_0069a161`, `FUN_0069a2e5`, `FUN_0069a261`, `FUN_0069a2a3`)
/// and the byte `FUN_0069a031` reads.
const FANS_CLASS: usize = 0x11c;
const PLACE: usize = 0x132;
const LAST_PLACE: usize = 0x134;
const FLAGS: usize = 0x110;
const MORE_FLAGS: usize = 0x8ea;
/// What the flags add to the fans, five times the base each: bit 0 of
/// the flags 15, else a 0x40 of the byte 10 or a 0x20 5; then 0x4000 10,
/// 0x1000 8 and 0x2000 2.
const FLAG_POINTS: [(u16, i32); 3] = [(0x4000, 10), (0x1000, 8), (0x2000, 2)];
const STARTED: u8 = 1;
const GRADE: u8 = 0xf;
/// The places of the Elf des Tages.
const ELEVEN: usize = 11;
/// The team's home games and their gates (club +0xd24, the i32s from
/// +0xd28), its place in the league's order (club +0x106).
const HOME_GATES: usize = 0x264;
const ORDER: usize = 0x12f;
const FULL: i32 = 100;
/// The quota counts from the fourth season (`DAT_00b5cbc8` over 3) and
/// men of more than a hundred games in the slot.
const QUOTA_SEASONS: u16 = 3;
const QUOTA_GAMES: u16 = 100;

/// The team record's fields the rows read (`FUN_0069ddf8` … `FUN_0069e1c7`).
const SERIES: usize = 0xfe;
const DRAWS_SINCE_LOST: usize = 0x100;
const DRAWS_SINCE_WON: usize = 0x102;
const SERIES_POINTS: usize = 0x104;
const LAST_BEATEN: usize = 0x106;
const LAST_LOST_TO: usize = 0x107;
const MINUTES_NO_GOAL: usize = 0x108;
const MINUTES_NO_GOAL_AGAINST: usize = 0x10a;
const PENALTIES_AWARDED: usize = 0x332;
const CLEAN_SHEETS: usize = 0x338;
const GAMES: usize = 0x260;
const SCORED_SLICES: usize = 0x88c;
const CONCEDED_SLICES: usize = 0x892;
const SLICE_COUNT: usize = 6;
/// The team's substitution counts (`FUN_0069e767`, `FUN_0069e6d5`,
/// `FUN_0069e5f5`, a byte each): brought on, taken off, the comers-on's
/// goals, and today's of those.
const ON: usize = 0x339;
const OFF: usize = 0x33a;
const ON_GOALS: usize = 0x33b;
const ON_GOALS_TODAY: usize = 0x33c;
/// The match bits (R+0x25b, L+0x57): came on (2), went off (4), sent off
/// (0x10, 0x20 for a straight red).
const CAME_ON: u8 = 2;
const WENT_OFF: u8 = 4;
const SENT_OFF: u8 = 0x30;
/// A man's counts of coming on and going off (R+0x254, R+0x255, L+0x55,
/// L+0x56), his goals of the match (R+0x277, L+0xc3), his own club
/// (R+0x220, L+6 and +7).
const TIMES_ON: usize = 0x254;
const TIMES_OFF: usize = 0x255;
const MATCH_GOALS: usize = 0x277;
/// The nickname is shown instead of his names (R+0x1b4 bit 31,
/// `FUN_006feadd`).
const NICKNAME_SHOWN: u32 = 0x8000_0000;
/// The kinds of country (`DAT_00ae61ae`) whose clubs keep team records.
const KEPT_KINDS: [u8; 2] = [1, 2];
const OUTSIDE: u8 = 10;

/// A league's tables anew (`FUN_00724739`).
pub fn rebuild(records: &mut Records, league: &LeagueTables, country: u16, level: u8) {
    let Some(index) = crate::statistics::league_of(records, country, level) else { return };
    let numbers: Vec<i16> = match League::of(records, country, level) {
        Some(l) => (0..l.teams()).map(|i| l.team(i)).collect(),
        None => return,
    };
    for list in LISTS {
        clear(records, list, index);
    }
    let slot = usize::from(records.countries.slot(usize::from(country)));
    let fans = Fans::of(records, country, level);
    for (i, &number) in numbers.iter().enumerate() {
        let rows = match records.team(country, number as u16) {
            Some(team) => Rows::of(records, league, team, country, number),
            None => Rows::of_none(country, number),
        };
        put(records, &BEST_SERIES, index, &rows.best);
        put(records, &WORST_SERIES, index, &rows.worst);
        put(records, &NO_GOAL, index, &rows.no_goal);
        put(records, &NO_GOAL_AGAINST, index, &rows.no_goal_against);
        put(records, &PENALTIES, index, &rows.penalties);
        if let Some(team) = records.team(country, number as u16) {
            let r = row(country, number, &[]);
            let (f, share) = fans.of_team(team);
            let mut fans_row = r.clone();
            fans_row.extend_from_slice(&f.to_le_bytes());
            fans_row.extend_from_slice(&share.to_le_bytes());
            fans_row.extend_from_slice(&fans_tail(index).to_le_bytes());
            let form_row = form_row(records, team, country, number);
            let tenure_row = tenure_row(records, team, country, number);
            let gates = gates(records, team, country, number, numbers.len());
            let order = usize::from(team.get::<u8>(ORDER));
            put(records, &FANS, index, &fans_row);
            put(records, &FORM, index, &form_row);
            put(records, &TENURE, index, &tenure_row);
            crate::statistics::set_attendance(records, index, order, gates);
        }
        put(records, &TARGET, index, &rows.target);
        put(records, &CLEAN, index, &rows.clean);
        subs(records, country, number, index, slot);
        // The slices go to the club's own row, unsorted (`FUN_007244e2`).
        if let Some(data) = block(records, &SLICES, index) {
            if let Some(r) = data.get_mut(i * SLICES.row..(i + 1) * SLICES.row) {
                r.copy_from_slice(&rows.slices);
            }
        }
    }
}

/// The lists a league day clears and fills.
const LISTS: [&List; 16] = [
    &BEST_SERIES, &WORST_SERIES, &NO_GOAL, &NO_GOAL_AGAINST, &SUBS_ON, &SUBS_OFF, &PENALTIES, &FANS, &TARGET,
    &FORM, &SLICES, &MOST_ON, &MOST_OFF, &TENURE, &CLEAN, &SUB_GOALS,
];

/// What the fans of a league's clubs are reckoned from
/// (`FUN_00724739`): the country's base, the level's weight — in the
/// German leagues below the second shared among those beyond two —, the
/// league's divisor, and whether a matchday has been played.
struct Fans {
    base: i32,
    weight: i32,
    divisor: i32,
    level: usize,
    played: bool,
}

impl Fans {
    fn of(records: &Records, country: u16, level: u8) -> Self {
        let system = usize::from(records.countries.cup_system(usize::from(country)));
        let base = FANS_BASE.get(system).copied().unwrap_or(0);
        let mut weight = FANS_LEVEL.get(usize::from(level)).copied().unwrap_or(0);
        let leagues = i32::from(records.countries.leagues(usize::from(country)));
        if country == GERMANY && level >= 2 && leagues > 2 {
            weight /= leagues - 2;
        }
        let league = League::of(records, country, level);
        let divisor = league.as_ref().map_or(0, |l| l.fans_divisor());
        let divisor = if divisor <= 1 { FANS_DIVISOR } else { divisor };
        let played = league.is_some_and(|l| l.played() != 0);
        Self { base, weight, divisor: i32::from(divisor), level: usize::from(level), played }
    }

    /// A club's fans and their share (`FUN_00724739` before
    /// `FUN_00722f4e`): the base by the fans' class over the divisor, by
    /// the weight; before the first matchday ten times that, after it six
    /// times and the table place's part (the last season's place while it
    /// has none); and five times the base for each of its flags' points.
    /// The share is ten times the fans over the base, by the float's
    /// truncation, nought for none.
    fn of_team(&self, team: &Team) -> (i32, i16) {
        let class = i32::from(team.get::<u8>(FANS_CLASS));
        let mut f = (self.base.wrapping_mul(7 - class) / self.divisor).wrapping_mul(self.weight);
        if !self.played {
            f = f.wrapping_mul(10);
        } else {
            let place = match team.get::<u8>(PLACE) {
                0 => team.get::<u8>(LAST_PLACE),
                p => p,
            };
            let by_place = FANS_PLACE.get(usize::from(place)).copied().unwrap_or(0);
            let by_level = FANS_PLACE_LEVEL.get(self.level).copied().unwrap_or(0);
            f = f.wrapping_mul(6).wrapping_add((self.base / 5).wrapping_mul(by_level).wrapping_mul(by_place) / 10);
        }
        let flags = team.get::<u16>(FLAGS);
        let more = team.get::<u8>(MORE_FLAGS);
        let mut points = if flags & 1 != 0 {
            15
        } else if more & 0x40 != 0 {
            10
        } else if more & 0x20 != 0 {
            5
        } else {
            0
        };
        points += FLAG_POINTS.iter().filter(|&&(bit, _)| flags & bit != 0).map(|&(_, p)| p).sum::<i32>();
        f = f.wrapping_add(self.base.wrapping_mul(points).wrapping_mul(5));
        let share = if f < 1 || self.base == 0 { 0 } else { (i64::from(f) * 10 / i64::from(self.base)) as i16 };
        (f, share)
    }
}

/// The fans' row's last word, which `FUN_00722f4e` never writes: its
/// frame's row ends two bytes into the stack word where the penalties'
/// row builder before it (`FUN_00722ea5`, called from the same depth of
/// `FUN_00724739` with one argument fewer) kept its list object's address,
/// and no call between reaches that deep. So the word is that address's
/// upper half, 0xae for every league; the kept saves all carry it.
fn fans_tail(index: usize) -> u16 {
    ((PENALTIES.base + index as u32 * PENALTIES_STRIDE) >> 16) as u16
}

/// A club's row of the day's form (`FUN_007230e1`).
fn form_row(records: &Records, team: &Team, country: u16, number: i16) -> Vec<u8> {
    let squad = team.players();
    let (mut sum, mut started) = (0i16, 0i16);
    for p in squad.iter().filter_map(|&id| records.player(id)) {
        if p.match_bits() & STARTED != 0 {
            sum = sum.wrapping_add(i16::from(p.grade() & GRADE));
            started += 1;
        }
    }
    let form = if started < 1 { 0 } else { (i32::from(sum) * 10 / i32::from(started)) as i16 };
    // `FUN_006968c4` over the eleven of the club's own league.
    let eleven = crate::statistics::day_eleven(records, country, team.level());
    let picked = eleven[..ELEVEN].iter().filter(|&&(id, _)| id != 0 && squad.contains(&id)).count() as i16;
    row(country, number, &[form, picked])
}

/// A club's row of the men's months at the club (`FUN_0072344d`, each
/// man's by `FUN_006ff5d5`).
fn tenure_row(records: &Records, team: &Team, country: u16, number: i16) -> Vec<u8> {
    let squad = team.players();
    let (mut last, mut most, mut name) = (0i16, -1i16, 0i16);
    for p in squad.iter().filter_map(|&id| records.player(id)) {
        last = crate::news::months_at_the_club(records, p) as i16;
        if last > most {
            most = last;
            name = (if p.shown() & NICKNAME_SHOWN != 0 { p.nickname() } else { p.last_name() }) as i16;
        }
    }
    let size = squad.len() as i16;
    let mean = if size < 1 { 0 } else { last / size };
    row(country, number, &[mean, size, name, most])
}

/// A club's gates of the season (the end of `FUN_00724739`): the sum of
/// its home gates but the last of a double round, its home games, and the
/// share of its ground's places they filled, in percent, from nought to
/// a hundred (`FUN_00638335`'s +0x3c).
fn gates(records: &Records, team: &Team, country: u16, number: i16, teams: usize) -> crate::statistics::Attendance {
    let total = (0..teams.saturating_sub(1)).fold(0i32, |sum, k| sum.wrapping_add(team.get::<i32>(HOME_GATES + 4 * k)));
    let games = team.get::<u8>(GAMES);
    let mut percent = 0;
    if total > 0 && games != 0 {
        let places = crate::presale::ground_capacity(records, country as u8, number);
        if places > 0 {
            percent = total.wrapping_mul(100) / i32::from(games) / places;
        }
        percent = percent.clamp(0, FULL);
    }
    crate::statistics::Attendance { total, games: i16::from(games), percent: percent as i16 }
}

/// A club's men and substitutions (the squad loop of `FUN_00724739`):
/// each man who came on put on the list of the most often brought on by
/// his count, counted, his goals summed; each who went off and was not
/// sent off on the list of the most often taken off; each scorer of a
/// first-league club on his country's quota list. Then the team's counts
/// on, and its rows of the substitutions' lists.
fn subs(records: &mut Records, country: u16, number: i16, index: usize, slot: usize) {
    let Some(team) = records.team(country, number as u16) else { return };
    let first_league = team.level() == 0;
    let squad = team.players();
    let (mut on, mut off, mut goals) = (0u8, 0u8, 0u8);
    for id in squad {
        let Some(p) = records.player(id) else { continue };
        let bits = p.match_bits();
        let scored = p.get::<u8>(MATCH_GOALS);
        let man = man_row(p, id);
        let club = |value: u8| {
            let mut r = man.to_vec();
            r.extend_from_slice(&u16::from(value).to_le_bytes());
            r.extend_from_slice(&[(country & 0xff) as u8, 0]);
            r.extend_from_slice(&((number & 0xff) as u16).to_le_bytes());
            r
        };
        let on_row = (bits & CAME_ON != 0).then(|| club(p.get::<u8>(TIMES_ON)));
        let off_row = (bits & WENT_OFF != 0 && bits & SENT_OFF == 0).then(|| club(p.get::<u8>(TIMES_OFF)));
        let quota_row = (scored != 0 && first_league).then(|| quota_row(records, p, man)).flatten();
        if let Some(r) = on_row {
            put(records, &MOST_ON, index, &r);
            goals = goals.wrapping_add(scored);
            on = on.wrapping_add(1);
        }
        if let Some(r) = off_row {
            put(records, &MOST_OFF, index, &r);
            off = off.wrapping_add(1);
        }
        if let Some(r) = quota_row {
            put(records, &QUOTA, slot, &r);
        }
    }
    let Some(team) = records.team_mut(country, number as u16) else { return };
    let byte = |team: &Team, at: usize| team.get::<u8>(at);
    team.put(ON, byte(team, ON).wrapping_add(on));
    team.put(OFF, byte(team, OFF).wrapping_add(off));
    team.put(ON_GOALS, byte(team, ON_GOALS).wrapping_add(goals));
    team.put(ON_GOALS_TODAY, goals);
    let (on, off, goals, today) = (byte(team, ON), byte(team, OFF), byte(team, ON_GOALS), byte(team, ON_GOALS_TODAY));
    let word = |b: u8| i16::from(b);
    if on > 0 {
        put(records, &SUBS_ON, index, &row(country, number, &[word(on), word(goals)]));
    }
    if off > 0 {
        put(records, &SUBS_OFF, index, &row(country, number, &[word(off), 0]));
    }
    put(records, &SUB_GOALS, index, &row(country, number, &[word(goals), word(today)]));
}

/// A man's id and names as the lists keep them (`FUN_006fea5e` …): his
/// first and last name, or nought and his nickname when it is shown.
fn man_row(p: &crate::records::Player, id: u16) -> [u8; 6] {
    let (first, last) = if p.shown() & NICKNAME_SHOWN != 0 { (0, p.nickname()) } else { (p.first_name(), p.last_name()) };
    let mut r = [0u8; 6];
    r[..2].copy_from_slice(&id.to_le_bytes());
    r[2..4].copy_from_slice(&first.to_le_bytes());
    r[4..].copy_from_slice(&last.to_le_bytes());
    r
}

/// A scorer's quota row (`FUN_00723b58`): from the fourth season, a man
/// of more than a hundred games in his own club's league slot
/// (`FUN_00677bdb` of its level, `FUN_0063e2df`) with goals in it.
fn quota_row(records: &Records, p: &crate::records::Player, man: [u8; 6]) -> Option<Vec<u8>> {
    let [own_country, own_number] = p.club();
    let level = match records.countries.kind(usize::from(own_country)) {
        k if KEPT_KINDS.contains(&k) => {
            let clubs = records.countries.team_count(usize::from(own_country));
            (i16::from(own_number) < clubs)
                .then(|| records.team(u16::from(own_country), u16::from(own_number)))
                .flatten()
                .map_or(OUTSIDE, |t| t.level())
        }
        _ => 0,
    };
    let at = crate::merchandise::goals_slot(records, own_country, level);
    let games = p.career_appearances().get(at).copied().unwrap_or(0) as i16;
    let goals = p.career_goals().get(at).copied().unwrap_or(0) as i16;
    if records.globals.seasons() <= QUOTA_SEASONS || games <= QUOTA_GAMES as i16 || goals == 0 {
        return None;
    }
    let mut r = man.to_vec();
    r.extend_from_slice(&[own_country, 0]);
    for w in [i16::from(own_number), goals, games, 1] {
        r.extend_from_slice(&w.to_le_bytes());
    }
    Some(r)
}

/// A club's rows of the lists.
struct Rows {
    best: Vec<u8>,
    worst: Vec<u8>,
    no_goal: Vec<u8>,
    no_goal_against: Vec<u8>,
    penalties: Vec<u8>,
    target: Vec<u8>,
    clean: Vec<u8>,
    slices: Vec<u8>,
}

impl Rows {
    fn of(records: &Records, league: &LeagueTables, team: &Team, country: u16, number: i16) -> Self {
        let word = |at: usize| team.get::<i16>(at);
        let byte = |at: usize| i16::from(team.get::<u8>(at));
        let signed = |at: usize| i16::from(team.get::<i8>(at));
        let series = word(SERIES);
        // The best (`FUN_00722933`): a run of wins counts its points and
        // the draws since; else only the draws since the last defeat.
        let best = if series < 1 {
            [word(DRAWS_SINCE_LOST), 0, word(DRAWS_SINCE_LOST), signed(LAST_LOST_TO)]
        } else {
            let points = word(SERIES_POINTS).wrapping_add(word(DRAWS_SINCE_LOST));
            [points, series, word(DRAWS_SINCE_LOST), signed(LAST_LOST_TO)]
        };
        // The worst (`FUN_00722ac9`): a run of defeats by the same.
        let worst = if series < 0 {
            let points = word(SERIES_POINTS).wrapping_add(word(DRAWS_SINCE_WON));
            [points, series.wrapping_neg(), word(DRAWS_SINCE_WON), signed(LAST_BEATEN)]
        } else {
            [word(DRAWS_SINCE_WON), 0, word(DRAWS_SINCE_WON), signed(LAST_BEATEN)]
        };
        // Above the target the places ahead of it, short of it those
        // lacking, negated (`FUN_00775fa0`).
        let target = crate::league::above_target(records, league, team) as i16;
        let mut slices = row(country, number, &[]);
        slices.resize(SLICES.row, 0);
        for k in 0..SLICE_COUNT {
            slices[4 + k] = team.get::<u8>(SCORED_SLICES + k);
            slices[4 + SLICE_COUNT + k] = team.get::<u8>(CONCEDED_SLICES + k);
        }
        Self {
            best: row(country, number, &best),
            worst: row(country, number, &worst),
            no_goal: row(country, number, &[word(MINUTES_NO_GOAL)]),
            no_goal_against: row(country, number, &[word(MINUTES_NO_GOAL_AGAINST)]),
            penalties: row(country, number, &[byte(PENALTIES_AWARDED), byte(PENALTIES_AWARDED + 1)]),
            target: row(country, number, &[target]),
            clean: row(country, number, &[byte(CLEAN_SHEETS), byte(GAMES) + byte(GAMES + 1)]),
            slices,
        }
    }

    /// A club the game keeps no team record of: its accessors answer
    /// nought, its opponents −1 (`FUN_0069df56`, `FUN_0069df92`).
    fn of_none(country: u16, number: i16) -> Self {
        let mut slices = row(country, number, &[]);
        slices.resize(SLICES.row, 0);
        Self {
            best: row(country, number, &[0, 0, 0, -1]),
            worst: row(country, number, &[0, 0, 0, -1]),
            no_goal: row(country, number, &[0]),
            no_goal_against: row(country, number, &[0]),
            penalties: row(country, number, &[0, 0]),
            target: row(country, number, &[0]),
            clean: row(country, number, &[0, 0]),
            slices,
        }
    }
}

/// A row: the club's country and number as words (its +0x104 and +0x103
/// bytes), then its words.
fn row(country: u16, number: i16, words: &[i16]) -> Vec<u8> {
    let mut r = Vec::with_capacity(4 + 2 * words.len());
    r.extend_from_slice(&(country & 0xff).to_le_bytes());
    r.extend_from_slice(&(number & 0xff).to_le_bytes());
    for w in words {
        r.extend_from_slice(&w.to_le_bytes());
    }
    r
}

fn block<'a>(records: &'a mut Records, list: &List, index: usize) -> Option<&'a mut [u8]> {
    records.block_mut(&format!("{:#x}[{index}]", list.base))?.get_mut(..list.rows * list.row)
}

fn clear(records: &mut Records, list: &List, index: usize) {
    let Some(data) = block(records, list, index) else { return };
    for r in data.chunks_exact_mut(list.row) {
        match list.clear {
            Clear::All => r.fill(0),
            Clear::Series => {
                r[..2].fill(0);
                r[4..10].fill(0);
            }
            Clear::Target => {
                r[..2].fill(0);
                r[4..6].copy_from_slice(&NO_TARGET.to_le_bytes());
            }
            Clear::Never => {}
        }
    }
}

fn put(records: &mut Records, list: &List, index: usize, new: &[u8]) {
    let rank = match list.base {
        b if b == MOST_ON.base || b == MOST_OFF.base => by_count,
        b if b == QUOTA.base => by_quota,
        b if b == FANS.base => by_fans,
        b if b == FORM.base || b == TENURE.base => by_word,
        _ => by_first,
    };
    if let Some(data) = block(records, list, index) {
        crate::day_tables::insert(data, new, rank);
    }
}

fn word(r: &[u8], at: usize) -> i16 {
    r.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
}

/// The men's lists' comparator (`FUN_00723244`, `FUN_00723322`): above
/// the other by the greater count at +6.
fn by_count(a: &[u8], b: &[u8]) -> i32 {
    word(a, 6).cmp(&word(b, 6)) as i32
}

/// The fans' comparator (`FUN_00722f09`): by the i32 at +4.
fn by_fans(a: &[u8], b: &[u8]) -> i32 {
    let double = |r: &[u8]| r.get(4..8).map_or(0, |w| i32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    double(a).cmp(&double(b)) as i32
}

/// The form's and the months' (`FUN_00723094`, `FUN_00723400`): by the
/// word at +4 alone.
fn by_word(a: &[u8], b: &[u8]) -> i32 {
    word(a, 4).cmp(&word(b, 4)) as i32
}

/// The quota's (`FUN_00723ab2`): above the other by more goals a hundred
/// games (+0xa, +0xc; nought without games), on the same by not fewer
/// goals level.
fn by_quota(a: &[u8], b: &[u8]) -> i32 {
    let quota = |r: &[u8]| match i32::from(word(r, 0xc)) {
        0 => 0,
        games => i32::from(word(r, 0xa)) * 100 / games,
    };
    match quota(a).cmp(&quota(b)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal if word(a, 0xa) < word(b, 0xa) => -1,
        std::cmp::Ordering::Equal => 0,
    }
}

/// The lists' comparator (`FUN_007228cf`, `FUN_00722b91` …): above the
/// other by the greater word at +4; level on the same unless the second
/// word at +6 is less (which only the insert's "not above" sees).
fn by_first(a: &[u8], b: &[u8]) -> i32 {
    let word = |r: &[u8], at: usize| r.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    match word(a, 4).cmp(&word(b, 4)) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Equal if word(a, 6) < word(b, 6) => -1,
        std::cmp::Ordering::Equal => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
    }

    fn kept(name: &str) -> Option<Records> {
        let path = dir().parent().unwrap().join("saves-kept").join(name);
        if !path.exists() {
            eprintln!("no {name} among the kept saves");
            return None;
        }
        Some(Records::from_save(a3_files::an3::Save::read(&path).unwrap()).unwrap())
    }

    /// The leagues a day can play: the main country's and each further
    /// country's first.
    fn leagues(records: &Records) -> Vec<(u16, u8)> {
        let g = &records.globals;
        let main = g.main_country() as u16;
        let mut out: Vec<(u16, u8)> = (0..records.countries.leagues(usize::from(main)).max(0) as u8).map(|l| (main, l)).collect();
        let more = usize::try_from(g.more_count()).unwrap_or(0).min(g.more_countries().len());
        out.extend(g.more_countries()[..more].iter().map(|&c| (c as u16, 0)));
        out
    }

    /// The day's substitutions of a league's clubs taken back off their
    /// teams' counts, as they stood before the day; where the men's match
    /// bits are still the day's, today's comers-on's goals the team keeps
    /// must be those they tell.
    fn undo_subs(records: &mut Records, country: u16, level: u8, fresh: bool) {
        let numbers: Vec<i16> = League::of(records, country, level).map(|l| (0..l.teams()).map(|i| l.team(i)).collect()).unwrap_or_default();
        for number in numbers {
            let Some(team) = records.team(country, number as u16) else { continue };
            let (mut on, mut off, mut goals) = (0u8, 0u8, 0u8);
            for id in team.players() {
                let Some(p) = records.player(id) else { continue };
                let bits = p.match_bits();
                if bits & CAME_ON != 0 {
                    on += 1;
                    goals += p.get::<u8>(MATCH_GOALS);
                }
                if bits & WENT_OFF != 0 && bits & SENT_OFF == 0 {
                    off += 1;
                }
            }
            if fresh {
                assert_eq!(team.get::<u8>(ON_GOALS_TODAY), goals, "{country}/{number}");
            }
            let team = records.team_mut(country, number as u16).unwrap();
            for (at, by) in [(ON, on), (OFF, off), (ON_GOALS, goals)] {
                team.put(at, team.get::<u8>(at).wrapping_sub(by));
            }
        }
    }

    /// The tables of a save rebuilt from its own clubs come out as the
    /// save keeps them, row for row of every league's lists, the gates of
    /// its attendance slot, and the teams' substitution counts with them. These saves
    /// lie after a league day with no other match since (a cup round or
    /// a friendly moves the minutes without a goal, and a save before the
    /// first league day keeps its lists empty); the rows behind the last
    /// club are left over from earlier days, their order history's. On
    /// S2 and S2c some clubs have played again since without moving the
    /// clubs' tables, their men's match bits no longer the league day's:
    /// the men's lists and the day's form are read on the others, and
    /// so are the months at the club, S2's date a month on since.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_league_day_rebuilds_the_tables_a_save_keeps() {
        let exe = a3_files::exe::Exe::open(&dir().join("anstoss3.exe")).unwrap();
        let tables = LeagueTables::load(&exe).unwrap();
        let mut leagues_seen = 0;
        let mut men_seen = 0;
        let mut fans_seen = 0;
        for (name, fresh) in [("A.an3", true), ("A2.an3", true), ("Ap.an3", true), ("Forl.an3", true), ("S2.an3", false), ("S2c.an3", false)] {
            let (Some(before), Some(mut after)) = (kept(name), kept(name)) else { continue };
            for (country, level) in leagues(&before) {
                undo_subs(&mut after, country, level, fresh);
                rebuild(&mut after, &tables, country, level);
                let index = crate::statistics::league_of(&before, country, level).unwrap();
                let slot = usize::from(before.countries.slot(usize::from(country)));
                for list in LISTS.iter().copied().chain([&QUOTA]) {
                    if !fresh && [MOST_ON.base, MOST_OFF.base, FORM.base, TENURE.base].contains(&list.base) {
                        continue;
                    }
                    let at = if list.base == QUOTA.base { slot } else { index };
                    let name_of = format!("{:#x}[{at}]", list.base);
                    let live = |r: &Records| -> Vec<Vec<i16>> {
                        let b = &r.block(&name_of).unwrap()[..list.rows * list.row];
                        b.chunks_exact(list.row)
                            .filter(|e| e[..2] != [0, 0])
                            .map(|e| {
                                let mut e = e.to_vec();
                                for &k in list.loose {
                                    e[k] = 0;
                                }
                                e.chunks_exact(2).map(|w| i16::from_le_bytes([w[0], w[1]])).collect()
                            })
                            .collect()
                    };
                    if list.base == MOST_ON.base {
                        men_seen += live(&before).len();
                    }
                    if list.base == FANS.base || list.base == TENURE.base {
                        fans_seen += live(&before).len();
                    }
                    assert_eq!(live(&after), live(&before), "{name} {country}/{level} {:#x}", list.base);
                }
                let teams = League::of(&before, country, level).map_or(0, |l| l.teams());
                let gates = |r: &Records| crate::statistics::league_attendance(r, index).map(|a| a[..teams].to_vec());
                assert_eq!(gates(&after), gates(&before), "{name} {country}/{level} gates");
                for number in (0..before.countries.team_count(usize::from(country)).max(0) as u16).filter(|_| fresh) {
                    let (Some(a), Some(b)) = (after.team(country, number), before.team(country, number)) else { continue };
                    let counts = |t: &Team| [ON, OFF, ON_GOALS, ON_GOALS_TODAY].map(|at| t.get::<u8>(at));
                    assert_eq!(counts(a), counts(b), "{name} {country}/{number}");
                }
                leagues_seen += 1;
            }
        }
        assert!(leagues_seen > 0 && men_seen > 0 && fans_seen > 0);
    }
}
