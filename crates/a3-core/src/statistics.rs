//! The statistics archive (dialog 18, `CArchivTabControl`; STATISTIKEN.md
//! in the RE repo): its pages by category, which of them a club sees, and
//! the league tables its first pages show.
//!
//! The page table (`0x87a818`) holds eight categories of entries: the
//! statistics department's level a page needs, its condition, its name,
//! the strip it steps with and the code its category draws it by. Which
//! pages are listed is `FUN_00458d3d`'s: the level, then the condition —
//! the saved table at `0xb5e026` the day's run sets, else a few rules of
//! their own —, the countries played, an own club.

use std::io;

use a3_files::exe::Exe;

use chrono::NaiveDate;

use crate::opponent::{CUPS_AT, League, PAIRING, PAIRINGS};
use crate::random::Random;
use crate::records::{Manager, Player, Records, Team};

pub const CATEGORIES: usize = 8;
/// The categories' names: Tabellen, Mannschaft, Liga, Aktuelles,
/// Historisches, Stadion, Finanzen, Spiel (`0x87ca10`).
pub const CATEGORY_NAMES: [u16; CATEGORIES] = [2000, 2001, 2002, 2003, 2004, 2005, 2006, 4718];

const PAGES_AT: u32 = 0x87a818;
const CATEGORY_BYTES: usize = 0x3c0;
const ENTRY: usize = 12;

/// A page of the archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    /// The statistics department's level it needs.
    pub level: i16,
    /// Its condition (& 0x7ff), a country slot (& 0x7000) and whether it
    /// needs an own club (0x8000).
    pub flags: u16,
    /// Its name's text; with 0x10000 a European cup's name, the Champions
    /// League's for 1.
    pub name: u32,
    /// The strip it steps through ([`Strip`]).
    pub selector: i16,
    /// What its category draws.
    pub code: i16,
}

pub const CONDITION: u16 = 0x7ff;
pub const SLOT: u16 = 0x7000;
pub const OWN_CLUB: u16 = 0x8000;
/// A name that is a European cup's.
pub const CUP_NAME: u32 = 0x10000;
/// The codes that name a past season: the season so many back + 100.
pub const PAST_SEASONS: std::ops::RangeInclusive<u16> = 0x65..=0x6e;

/// The archive's pages, category by category, and the two thresholds of
/// a strength's upgrade by the length of the league (`DAT_00876d86`).
pub struct Pages {
    pub categories: Vec<Vec<Page>>,
    pub upgrade: Vec<u8>,
    /// The countries the Tab. sonstige Länder names when not played
    /// (`DAT_008a3820`).
    pub other_countries: Vec<u16>,
}

const OTHER_COUNTRIES_AT: u32 = 0x8a3820;
const OTHER_COUNTRIES: usize = 11;

const UPGRADE_AT: u32 = 0x876d86;
const UPGRADE_BUCKETS: usize = 7;
const UPGRADE_BUCKET: usize = 0x1a;

impl Pages {
    pub fn load(exe: &Exe) -> io::Result<Self> {
        let bytes = exe.bytes(PAGES_AT, CATEGORIES * CATEGORY_BYTES)?;
        let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let categories = (0..CATEGORIES)
            .map(|c| {
                (0..CATEGORY_BYTES / ENTRY)
                    .map(|i| c * CATEGORY_BYTES + i * ENTRY)
                    .map(|at| Page {
                        level: word(at) as i16,
                        flags: word(at + 2),
                        name: u32::from(word(at + 4)) | u32::from(word(at + 6)) << 16,
                        selector: word(at + 8) as i16,
                        code: word(at + 10) as i16,
                    })
                    .take_while(|p| p.name != 0)
                    .collect()
            })
            .collect();
        let upgrade = exe.bytes(UPGRADE_AT, UPGRADE_BUCKETS * UPGRADE_BUCKET)?.to_vec();
        let other_countries = exe.u16s(OTHER_COUNTRIES_AT, OTHER_COUNTRIES)?;
        Ok(Self { categories, upgrade, other_countries })
    }
}

/// What the conditions ask of the club and its manager.
pub struct Club<'a> {
    pub records: &'a Records,
    /// Its team and its manager; none for a national team.
    pub team: Option<&'a Team>,
    pub manager: Option<&'a Manager>,
    /// Its squad's ids.
    pub squad: &'a [u16],
}

/// The statistics department's level, 0 to 3 (club +0x5e1); 2 without a
/// club.
pub fn level(team: Option<&Team>) -> i16 {
    const DEPARTMENT: usize = 0x5e1 + crate::finances::CLUB_TO_TEAM;
    team.map_or(2, |t| i16::from(t.get::<i8>(DEPARTMENT)))
}

/// The day's table of conditions (`DAT_00b5e026`, `FUN_0045ae9c`).
const CONDITIONS_AT: usize = 0xb5e026;
const CONDITIONS: u16 = 121;
/// Leagues from this level on keep no record of their own.
const RECORDED_LEAGUES: u8 = 6;
const LAST_MATCHDAYS: usize = 5;
const SMALL_LEAGUE: usize = 18;
/// Club +0x5a9: the club's tickets left to the agency.
const AGENCY: usize = 0x5a9 + crate::finances::CLUB_TO_TEAM;
const FIRST_WEEK: u16 = 6;
const STATUS_BIT: u8 = 2;
/// The manager object's +0x94, which `FUN_006a426b` copies from the
/// record's +0x180.
const MANAGER_SEASONS: usize = 0x180;
const ENGLAND: i16 = 16;
/// The stored statistics of each human's last match.
const MATCH_STATISTICS: &str = "0x1c26dd8";

/// Whether a page's condition holds (`FUN_00458d3d`): by the day's table,
/// else by its own rule; codes without one never hold.
pub fn condition(club: &Club, code: u16) -> bool {
    let records = club.records;
    let globals = &records.globals;
    if code < CONDITIONS && globals.get::<i16>(CONDITIONS_AT + 2 * usize::from(code)) != 0 {
        return true;
    }
    let league = club.team.and_then(|t| {
        (t.level() < RECORDED_LEAGUES).then(|| League::of(records, t.country().into(), t.level()))?
    });
    let squad = |f: &dyn Fn(&crate::records::Player) -> bool| {
        club.squad.iter().filter_map(|&id| records.player(id)).any(f)
    };
    let games_at = |home: bool| {
        let (Some(team), Some(league)) = (club.team, league.as_ref()) else { return false };
        let place = usize::from(team.league_place());
        (0..league.played()).flat_map(|md| league.games(md)).any(|(h, a, result)| {
            result.is_some() && if home { h == place } else { a == place }
        })
    };
    match code {
        6 => club.manager.is_some_and(|m| m.status() & STATUS_BIT != 0),
        7 => league.as_ref().is_some_and(|l| {
            l.played() + LAST_MATCHDAYS >= l.matchdays() && l.played() < l.matchdays()
        }),
        8 => squad(&|p| p.own_goals() != 0),
        9 => squad(&|p| p.joker_goals() != 0),
        0xa => squad(&|p| p.goals()[0] != 0 || p.assists() != 0),
        0xb => squad(&|p| p.assists() != 0),
        0xf => {
            let teams = league.as_ref().map_or(SMALL_LEAGUE, League::teams);
            globals.seasons() >= 2 || league.as_ref().map_or(0, League::played) >= teams
        }
        0x10 => {
            club.team.is_some_and(|t| t.get::<u8>(AGENCY) == 0) && globals.day() > FIRST_WEEK
        }
        0x11 => club.manager.is_some_and(|m| m.get::<i16>(MANAGER_SEASONS) > 1),
        0x12 | 0x14 => games_at(true),
        0x13 => games_at(false),
        0x26 => club.team.is_some(),
        // The last match's statistics hold players (`FUN_00721968`: the
        // human's block at `0x1c26dd8`, its count first).
        0x27 => club.team.is_some_and(|t| !match_lines(records, t, false).is_empty()),
        0x28 => globals.main_country() == ENGLAND,
        0x29..=0x2c => globals.more_countries()[usize::from(code - 0x29)] == ENGLAND,
        c if PAST_SEASONS.contains(&c) => c - 100 < globals.seasons(),
        _ => false,
    }
}

/// Whether a page is listed for the club at its department's `level`.
pub fn listed(club: &Club, level: i16, page: &Page) -> bool {
    let slot = (page.flags & SLOT) >> 12;
    page.level <= level
        && condition(club, page.flags & CONDITION)
        && i32::from(slot) <= i32::from(club.records.globals.more_count()) + 1
        && (page.flags & OWN_CLUB == 0 || club.team.is_some())
}

/// The kinds of league table (`FUN_007293ea`): all games, at home, away,
/// the first and the second half of the season, the first and the second
/// half of the games, and with two points for a win.
pub const ALL: u8 = 0;
pub const HOME: u8 = 1;
pub const AWAY: u8 = 2;
pub const FIRST_ROUND: u8 = 3;
pub const SECOND_ROUND: u8 = 4;
pub const FIRST_HALF: u8 = 5;
pub const SECOND_HALF: u8 = 6;
pub const TWO_POINTS: u8 = 7;

/// A row of a league table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// The team's place in the league, and its number.
    pub place: usize,
    pub team: i16,
    pub games: i32,
    pub points: i32,
    pub goals_for: i32,
    pub goals_against: i32,
    pub won: i32,
    pub drawn: i32,
    pub lost: i32,
    /// Its flags (team +0x12a): its penalty points (& 3), 0x80 sent to
    /// the bottom.
    flags: u16,
}

impl Row {
    /// Whether the club is sent to the bottom of its table (its flags'
    /// 0x80): it goes down whatever its place.
    pub fn sent_down(&self) -> bool {
        self.flags & LAST != 0
    }
}

const PENALTY: u16 = 3;
const PENALTY_POINTS: i32 = 3;
const LAST: u16 = 0x80;
/// The rule that gives a point more for three goals.
const THREE_GOALS: u32 = 0x80;
const BONUS_GOALS: i32 = 3;
pub(crate) const TEAM_FLAGS: usize = 0x12a;
/// The tie-break by goals scored first.
const GOALS_FIRST: i16 = 1;

/// A league's table of `kind` as the archive reckons it from the results
/// (`FUN_007293ea` with all penalties, sorted by `FUN_0072b9b9`).
pub fn table(records: &Records, league: &League, kind: u8) -> Vec<Row> {
    reckon(records, league, kind, true)
}

/// A league's games in the season results' cross-table (`FUN_00445951`'s
/// cells into `CTabellenWnd`): row and column by the league place the
/// schedule plays by, from zero — the season's starting order, not
/// today's standings; the cell of a row and a column holds the game the
/// row's club had at home against the column's, its two scores, and none
/// while it was not played.
pub fn cross_table(league: &League) -> Vec<Vec<Option<(u8, u8)>>> {
    let mut cells = vec![vec![None; league.teams()]; league.teams()];
    for md in 0..league.played() {
        for (hp, ap, result) in league.games(md) {
            let Some([home, away, _, _]) = result else { continue };
            if let Some(row) = cells.get_mut(hp)
                && let Some(cell) = row.get_mut(ap)
            {
                *cell = Some((home, away));
            }
        }
    }
    cells
}

/// The goal pages' codes: Trefferübersicht, kassierte Tore, Tordifferenz
/// and Tore total — all four `FUN_0044917a` draws as one graph under the
/// header text 0xa50, only its array differing.
pub const GOAL_PAGES: [i16; 4] = [0xa, 0x1e, 0x1f, 0x20];

/// The four goal pages' sums (`FUN_00448c76`): over the league's played
/// games, each club's goals scored, conceded, the difference and both
/// together — the four short arrays its `local_a8`, `local_1234`,
/// `local_78` and `local_44` fill, by the league's own places.
pub fn goal_sums(league: &League) -> Vec<[i16; 4]> {
    let mut sums = vec![[0i16; 4]; league.teams()];
    for md in 0..league.played() {
        for (hp, ap, result) in league.games(md) {
            let Some([home, away, _, _]) = result else { continue };
            let (home, away) = (i16::from(home), i16::from(away));
            for (p, own, other) in [(hp, home, away), (ap, away, home)] {
                if let Some(s) = sums.get_mut(p) {
                    s[0] = s[0].wrapping_add(own);
                    s[1] = s[1].wrapping_add(other);
                    s[2] = s[2].wrapping_add(own.wrapping_sub(other));
                    s[3] = s[3].wrapping_add(own.wrapping_add(other));
                }
            }
        }
    }
    sums
}

/// `FUN_0044917a`'s graph order out of `goal_sums`' array `mode`: the
/// clubs by descending value as its exchange sort leaves them — every
/// place from the first up takes the first of the rest that beats it,
/// swapping with it, so a tie keeps its place but a beaten club gets
/// shuffled down — and the axis' end, the next full score of 25 over
/// the greatest value, 25 where there is none. Its plot of 376 pixels
/// stands against that end.
pub fn goal_graph(sums: &[[i16; 4]], mode: usize) -> (Vec<(usize, i16)>, i32) {
    let mut order: Vec<usize> = (0..sums.len()).collect();
    for i in 0..sums.len().saturating_sub(1) {
        for j in i + 1..sums.len() {
            if sums[order[i]][mode] < sums[order[j]][mode] {
                order.swap(i, j);
            }
        }
    }
    let rows: Vec<(usize, i16)> =
        order.iter().map(|&p| (p, sums[p][mode])).collect();
    let top = i32::from(rows.first().map_or(0, |&(_, value)| value));
    let axis = ((top + 24) / 25).max(1) * 25;
    (rows, axis)
}

/// The Mannschaft category's pages over the own squad (`FUN_004677f5`):
/// the Torjägerliste under text 2413 (`FUN_00469f05(0)`), the Scorer
/// under 3037 (`FUN_0046b87a`), the Fairneß under 2404 (`FUN_004679ef`),
/// the Vorlagen under 3036 (`FUN_0046b4cf`) and the Gelbe Karten under
/// 2405 (`FUN_00467de7`).
pub const SQUAD_SCORERS_PAGE: i16 = 0;
/// The Torjägerliste plus under 2412 (`FUN_00469f05(1)`), from the
/// second department on.
pub const SQUAD_SCORERS_PLUS_PAGE: i16 = 0x1c;
/// The Heimtorjäger under 2411 (`FUN_00469b36`), from the second
/// department on.
pub const SQUAD_HOME_SCORERS_PAGE: i16 = 0x12;
/// The Einsätze hintereinander under 2408 (`FUN_0046895a`), from the
/// second department on.
pub const SQUAD_IN_A_ROW_PAGE: i16 = 0x15;
/// The Fairneßvergleich under 2416 (`FUN_0046a76a`), from the second
/// department on.
pub const SQUAD_FAIRNESS_MATCHES_PAGE: i16 = 0x16;
/// The Chancen under 2410 (`FUN_00469067`), from the second department on.
pub const SQUAD_CHANCES_PAGE: i16 = 0x14;
/// The Notenschnitt Mannschaft, a line graph under 2419 (`FUN_0046ee67`),
/// from the second department on.
pub const SQUAD_TEAM_GRADES_PAGE: i16 = 0x17;
/// The Formverlauf Mannschaft, a line graph under 3496 (`FUN_0046fbb3`),
/// from the second department on.
pub const SQUAD_LINES_FORM_PAGE: i16 = 0x18;
/// The Torjäger ewig under 2414 (`FUN_0046a366`), the Einsätze ewig
/// under 2407 (`FUN_00468695`).
pub const SQUAD_ALL_TIME_PAGE: i16 = 1;
pub const SQUAD_ALL_TIME_MATCHES_PAGE: i16 = 5;
pub const SQUAD_POINTS_PAGE: i16 = 2;
/// The Joker under 3038 (`FUN_0046bd01`), once the squad has a joker
/// goal.
pub const SQUAD_JOKER_PAGE: i16 = 3;
/// The Einsätze under 2406 (`FUN_004681ce`).
pub const SQUAD_MATCHES_PAGE: i16 = 4;
pub const SQUAD_FAIRNESS_PAGE: i16 = 6;
pub const SQUAD_ASSISTS_PAGE: i16 = 0xc;
/// The Mannschaft's Eigentore under 2409 (`FUN_00468c74`), once the
/// squad has an own goal.
pub const SQUAD_OWN_GOALS_PAGE: i16 = 0xd;
pub const SQUAD_YELLOW_PAGE: i16 = 0xe;
/// The Spielereigenschaften under 4739 (`FUN_00471109`).
pub const SQUAD_TRAITS_PAGE: i16 = 0x1d;
/// The Mannschaft's Restprogramm (`FUN_0046d3d6`), for the last five
/// matchdays of the own club's league.
pub const REST_PROGRAM_PAGE: i16 = 0x1a;
/// The Vereinsresultate under 3041 (`FUN_0046ce89`).
pub const SQUAD_FIXTURES_PAGE: i16 = 0x19;
/// The Notenschnitt Spieler under 3043 (`FUN_0046e649`).
pub const SQUAD_GRADES_PAGE: i16 = 0xf;
/// The Wer kam? Wer ging? under 2628 (`FUN_0046ad89`).
pub const SQUAD_TRANSFERS_PAGE: i16 = 8;
/// The Trefferverteilung under 2415 (`FUN_004704ea`).
pub const SQUAD_GOAL_MINUTES_PAGE: i16 = 0xb;
/// The Formverlauf and the Mannschaftswerte, line graphs under 2420 and
/// 3495 (`FUN_0046f282`, `FUN_0046f51d`).
pub const SQUAD_FORM_PAGE: i16 = 0x11;
pub const SQUAD_VALUES_PAGE: i16 = 0x10;
/// The Tabellenplatzentwicklung under 3055 (`FUN_0047004e`).
pub const SQUAD_PLACES_PAGE: i16 = 0x1b;
/// The Spielertrends under 2421 (`FUN_0046dbe2`).
pub const SQUAD_TRENDS_PAGE: i16 = 7;
/// The Angstgegner and the Lieblingsgegner under 3040 and 3039
/// (`FUN_0046cb0e`, `FUN_0046c518`).
pub const SQUAD_FOES_PAGE: i16 = 9;
pub const SQUAD_FAVOURITES_PAGE: i16 = 0xa;

/// The own squad by the names its players go by (`FUN_00471109`): the
/// same exchange sort, a place swapping with the first of the rest whose
/// name `strcmp` puts before its own, byte by byte in the game's code
/// page.
pub fn squad_by_name(records: &Records, team: &Team) -> Vec<u16> {
    use a3_files::bitmap_font::to_cp1252;
    let ids = team.players();
    let name = |id: u16| -> Vec<u8> {
        let name = records.known_as(id).unwrap_or_default();
        name.chars().map(|c| to_cp1252(c).unwrap_or(b'?')).collect()
    };
    let names: Vec<Vec<u8>> = ids.iter().map(|&id| name(id)).collect();
    let mut order: Vec<usize> = (0..ids.len()).collect();
    for i in 0..order.len() {
        for j in i + 1..order.len() {
            if names[order[j]] < names[order[i]] {
                order.swap(i, j);
            }
        }
    }
    order.iter().map(|&k| ids[k]).collect()
}

/// One of the club's scorers under its manager (`FUN_00633115`, the list
/// of fifty entries of 0x16 at the human club's extra +0x15b0 that
/// `FUN_00741bb3` keeps after each match, the most goals first): his
/// names' pool ids, his goals in the league's three levels, his matches,
/// and his goals this season and the two before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllTimeScorer {
    pub first: u16,
    pub last: u16,
    pub goals: [i16; 3],
    pub matches: i16,
    pub seasons: [u8; 3],
}

pub(crate) const ALL_TIME_SCORERS: usize = 0x15b0;
pub(crate) const ALL_TIME_MATCHES: usize = 0x19fc;
pub(crate) const ALL_TIME_ENTRY: usize = 0x16;
pub(crate) const ALL_TIME_ENTRIES: usize = 50;

/// One of the club's lists under its manager in the extra block, its
/// entries of 0x16 as stored.
fn all_time_list(records: &Records, team: &Team, at: usize) -> Vec<[u8; ALL_TIME_ENTRY]> {
    let Some(slot) = usize::from(team.human()).checked_sub(1) else { return Vec::new() };
    let Some(extra) = records.extras.get(slot) else { return Vec::new() };
    (0..ALL_TIME_ENTRIES).map(|k| extra.get(at + k * ALL_TIME_ENTRY)).collect()
}

/// The own club's all-time scorers in their stored order, those with a
/// player's id.
pub fn all_time_scorers(records: &Records, team: &Team) -> Vec<AllTimeScorer> {
    all_time_list(records, team, ALL_TIME_SCORERS)
        .into_iter()
        .filter(|e| e[0] != 0 || e[1] != 0)
        .map(|e| {
            let word = |at: usize| u16::from_le_bytes([e[at], e[at + 1]]);
            AllTimeScorer {
                first: word(2),
                last: word(4),
                goals: [word(0xa), word(0xc), word(0xe)].map(|g| g as i16),
                matches: word(0x10) as i16,
                seasons: [e[0x12], e[0x13], e[0x14]],
            }
        })
        .collect()
}

/// One of the club's most fielded players under its manager
/// (`FUN_00633291`, fifty entries of 0x16 at extra +0x19fc, kept by the
/// matches in all): his names' pool ids, his matches in all, in the
/// league's three levels, in the cup and for his country.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllTimeMatches {
    pub first: u16,
    pub last: u16,
    pub matches: i16,
    pub levels: [i16; 3],
    pub cup: i16,
    pub internationals: i16,
}

/// The own club's all-time appearances: how many entries hold an id —
/// the row count the page hands the window — and those whose id is
/// above 0 as a signed number, which it draws.
pub fn all_time_matches(records: &Records, team: &Team) -> (usize, Vec<AllTimeMatches>) {
    let list = all_time_list(records, team, ALL_TIME_MATCHES);
    let word = |e: &[u8; ALL_TIME_ENTRY], at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
    let held = list.iter().filter(|e| word(e, 0) != 0).count();
    let rows = list
        .iter()
        .filter(|e| word(e, 0) > 0)
        .map(|e| AllTimeMatches {
            first: word(e, 2) as u16,
            last: word(e, 4) as u16,
            matches: word(e, 0xa),
            levels: [word(e, 0xc), word(e, 0xe), word(e, 0x10)],
            cup: word(e, 0x12),
            internationals: word(e, 0x14),
        })
        .collect();
    (held, rows)
}

/// A transfer under the club's manager (`FUN_00632f5f`: a count at the
/// human club's extra +0xdde and a hundred entries of 0x14 from +0xde0):
/// the year and week — 0xff at the season's start — the kind (1 came, 2
/// sold, 3 loaned out, 4 loaned, 5 to the youth, 6 to the amateurs, 7
/// career's end, 8 invalid), the player's names, the other club's
/// country and number, his strength and position, and the fee in
/// thousands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub year: i16,
    pub week: u8,
    pub kind: u8,
    pub first: u16,
    pub last: u16,
    pub country: u8,
    pub club: i16,
    pub strength: u8,
    pub position: u8,
    pub fee: i32,
}

const TRANSFERS_COUNT: usize = 0xdde;
const TRANSFERS: usize = 0xde0;
const TRANSFER_ENTRY: usize = 0x14;
const TRANSFERS_MOST: usize = 100;

/// The club's transfers under its manager, the oldest first.
pub fn transfers(records: &Records, team: &Team) -> Vec<Transfer> {
    let Some(slot) = usize::from(team.human()).checked_sub(1) else { return Vec::new() };
    let Some(extra) = records.extras.get(slot) else { return Vec::new() };
    let count = usize::try_from(extra.get::<i16>(TRANSFERS_COUNT)).unwrap_or(0);
    (0..count.min(TRANSFERS_MOST))
        .map(|k| {
            let e: [u8; TRANSFER_ENTRY] = extra.get(TRANSFERS + k * TRANSFER_ENTRY);
            let word = |at: usize| u16::from_le_bytes([e[at], e[at + 1]]);
            Transfer {
                year: word(0) as i16,
                week: e[2],
                kind: e[3],
                first: word(4),
                last: word(6),
                country: e[8],
                club: word(0xa) as i16,
                strength: e[0xc],
                position: e[0xd],
                fee: i32::from_le_bytes([e[0x10], e[0x11], e[0x12], e[0x13]]),
            }
        })
        .collect()
}

/// The club's goals and the goals against it by the minute they fell
/// (`FUN_00632068` at the human club's extra +0x914, `FUN_00632133` at
/// +0x9dc): a hundred minutes of two bytes, in home and in away matches.
pub fn goal_minutes(records: &Records, team: &Team) -> [[[u8; 2]; 100]; 2] {
    const OWN: usize = 0x914;
    const AGAINST: usize = 0x9dc;
    let mut minutes = [[[0; 2]; 100]; 2];
    let Some(slot) = usize::from(team.human()).checked_sub(1) else { return minutes };
    let Some(extra) = records.extras.get(slot) else { return minutes };
    for (side, at) in [OWN, AGAINST].into_iter().enumerate() {
        for (m, minute) in minutes[side].iter_mut().enumerate() {
            *minute = extra.get(at + 2 * m);
        }
    }
    minutes
}

/// The human managers' clubs (`FUN_006355f4`: four entries of eight
/// bytes at `DAT_00b5cbe2`, a country byte and the club's number at +2,
/// and their count at `DAT_00b5cc02`).
pub fn human_clubs(records: &Records) -> Vec<(u8, i16)> {
    const LIST: usize = 0xb5cbe2;
    const COUNT: usize = 0xb5cc02;
    const MOST: usize = 4;
    let count = usize::try_from(records.globals.get::<i16>(COUNT)).unwrap_or(0).min(MOST);
    (0..count)
        .map(|k| LIST + 8 * k)
        .map(|at| (records.globals.get::<u8>(at), records.globals.get::<i16>(at + 2)))
        .collect()
}

/// A club's league place after each matchday, 0 for one not played
/// (`FUN_0063ef2b`, the team record's 46 bytes at +0x2ca).
pub fn places_by_matchday(team: &Team) -> [u8; 46] {
    const PLACES: usize = 0x2ca;
    team.get(PLACES)
}

/// How many clubs a league has (`FUN_00635a35`): its own count where the
/// country is kept in full and the level one of the six, else 18.
pub fn league_size(records: &Records, country: u16, level: u8) -> i32 {
    const ELSEWHERE: i32 = 0x12;
    if level >= 6 || !records.countries.has_teams(country.into()) {
        return ELSEWHERE;
    }
    League::of(records, country, level).map_or(ELSEWHERE, |l| l.teams() as i32)
}

/// A league match of the club this season with its chances (`FUN_00469067`):
/// the matchday, whether at home, the other club's number, the chances
/// of both sides that day (the club object's +0xd8e and +0xdbc, which
/// `FUN_0063b75a` fills from the extra block's +0x8b8 and +0x8e6) and the
/// goals, home side first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChanceMatch {
    pub matchday: usize,
    pub home: bool,
    pub opponent: i16,
    pub chances: [u8; 2],
    pub goals: [u8; 2],
}

/// The club's played league matches, matchday by matchday from the
/// schedule's rows, with both sides' chances: own first, the other's
/// second.
pub fn chance_matches(records: &Records, team: &Team) -> Vec<ChanceMatch> {
    const OWN_CHANCES: usize = 0x8b8;
    const THEIR_CHANCES: usize = 0x8e6;
    let Some(league) = League::of(records, team.country().into(), team.level()) else {
        return Vec::new();
    };
    let extra = usize::from(team.human()).checked_sub(1).and_then(|s| records.extras.get(s));
    let chances_on = |at: usize, md: usize| extra.map_or(0, |e| e.get::<u8>(at + md));
    let place = usize::from(team.league_place());
    (0..league.matchdays())
        .filter_map(|md| {
            let (home, away, goals) = league.result(md + 1, place)?;
            let (h, a) = goals?;
            let at_home = home == place;
            let other = if at_home { away } else { home };
            Some(ChanceMatch {
                matchday: md + 1,
                home: at_home,
                opponent: league.team(other),
                chances: [chances_on(OWN_CHANCES, md), chances_on(THEIR_CHANCES, md)],
                goals: [h, a],
            })
        })
        .collect()
}

/// A league match of the club this season with its fair-play points
/// (`FUN_0046a76a`): whether at home, the other club's number, the two
/// bytes of the club's and the opponent's points that day (the extra
/// block's +0xaa4 and +0xad2 by fixture, `FUN_006321fe`: the points in
/// the low seven bits, a flag in the eighth) and the goals, home first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FairMatch {
    pub home: bool,
    pub opponent: i16,
    pub points: [u8; 2],
    pub goals: [u8; 2],
}

/// The club's fixtures (`FUN_0062af24`) as far as its league has played
/// (the league copy's +0x1a), those with a result.
pub fn fair_matches(
    records: &Records,
    calendar: &crate::calendar::Calendar,
    team: &Team,
) -> Vec<FairMatch> {
    const OWN: usize = 0xaa4;
    const THEIRS: usize = 0xad2;
    let Some(league) = League::of(records, team.country().into(), team.level()) else {
        return Vec::new();
    };
    let extra = usize::from(team.human()).checked_sub(1).and_then(|s| records.extras.get(s));
    let byte = |at: usize, k: usize| extra.map_or(0, |e| e.get::<u8>(at + k));
    let place = usize::from(team.league_place());
    crate::opponent::fixture_days(records, calendar, team)
        .iter()
        .take(league.played())
        .enumerate()
        .filter_map(|(k, f)| {
            let (_, _, goals) = league.result(k + 1, place)?;
            let (h, a) = goals?;
            Some(FairMatch {
                home: f.home,
                opponent: f.opponent,
                points: [byte(OWN, k), byte(THEIRS, k)],
                goals: [h, a],
            })
        })
        .collect()
}

/// The club's mean grade and its opponents' by league matchday
/// (`FUN_006323e4`: 46 bytes each at the human club's extra +0xb00 and
/// +0xb2e), as many as the league has played (`FUN_00692744`).
pub fn team_grades(records: &Records, team: &Team) -> [Vec<u8>; 2] {
    const OWN: usize = 0xb00;
    const THEIRS: usize = 0xb2e;
    let played = League::of(records, team.country().into(), team.level())
        .filter(|_| team.level() < 6)
        .map_or(0, |l| l.played());
    let Some(extra) = usize::from(team.human()).checked_sub(1).and_then(|s| records.extras.get(s))
    else {
        return [Vec::new(), Vec::new()];
    };
    [OWN, THEIRS].map(|at| (0..played.min(46)).map(|md| extra.get::<u8>(at + md)).collect())
}

/// The weeks a human club keeps of itself in its extra block, at most
/// fifty: its form week by week (`FUN_006325ca`, a count at +0xb5c and the
/// bytes from +0xb5e), and the team's values (`FUN_00632833`, a count at
/// +0xb90 and seven bytes a week from +0xb92 — will to win, mood,
/// cohesion, condition, freshness, respect and one more).
pub fn weekly_form(records: &Records, team: &Team) -> Vec<u8> {
    weekly(records, team, 0xb5c, 1).into_iter().map(|w| w[0]).collect()
}

/// The form of the team's three lines week by week (`FUN_00632b5a`, a
/// count at +0xcf0 and three bytes a week from +0xcf2).
pub fn weekly_lines(records: &Records, team: &Team) -> Vec<[u8; 3]> {
    weekly(records, team, 0xcf0, 3).into_iter().map(|w| [w[0], w[1], w[2]]).collect()
}

pub fn weekly_values(records: &Records, team: &Team) -> Vec<[u8; 7]> {
    weekly(records, team, 0xb90, 7)
        .into_iter()
        .map(|w| std::array::from_fn(|k| w.get(k).copied().unwrap_or(0)))
        .collect()
}

fn weekly(records: &Records, team: &Team, at: usize, size: usize) -> Vec<Vec<u8>> {
    const MOST: usize = 50;
    let Some(slot) = usize::from(team.human()).checked_sub(1) else { return Vec::new() };
    let Some(extra) = records.extras.get(slot) else { return Vec::new() };
    let count = usize::try_from(extra.get::<i16>(at)).unwrap_or(0).min(MOST);
    (0..count)
        .map(|k| (0..size).map(|b| extra.get::<u8>(at + 2 + k * size + b)).collect())
        .collect()
}

/// The club's league record against one club of its country
/// (`FUN_0040c97b`'s entries of seven words): its number, the games, the
/// points the club took and gave, the goals for and against and their
/// difference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opponent {
    pub team: i16,
    pub games: i16,
    pub points: i16,
    pub given: i16,
    pub goals: i16,
    pub against: i16,
    pub diff: i16,
}

/// Which of the club's matches `opponents` counts: at home, away, both.
pub const HOME_MATCHES: u8 = 1;
pub const AWAY_MATCHES: u8 = 2;

/// The club's league record against every club of its country
/// (`FUN_0040c97b`), the matches of `mode` counted — three points a win,
/// one each a draw (`FUN_0040d1a1`) — and sorted with the exchange sort:
/// the most points taken over given first, then the more taken, the
/// better difference, the more goals. The seasons before come from the
/// league archive (`archived_games`), this season's from the fixtures.
pub fn opponents(
    records: &Records,
    calendar: &crate::calendar::Calendar,
    team: &Team,
    mode: u8,
) -> Vec<Opponent> {
    let country = team.country();
    let count = usize::try_from(records.countries.team_count(country.into())).unwrap_or(0);
    let mut table: Vec<Opponent> =
        (0..count).map(|n| Opponent { team: n as i16, ..Opponent::default() }).collect();
    let league = League::of(records, country.into(), team.level());
    let place = usize::from(team.league_place());
    let fixtures = crate::opponent::fixture_days(records, calendar, team);
    for (i, f) in fixtures.iter().enumerate() {
        let counted = mode & if f.home { HOME_MATCHES } else { AWAY_MATCHES } != 0;
        let result = league.as_ref().and_then(|l| l.result(i + 1, place));
        let (Some((_, _, Some((home, away)))), true) = (result, counted) else { continue };
        let Some(e) = usize::try_from(f.opponent).ok().and_then(|n| table.get_mut(n)) else {
            continue;
        };
        let (own, other) = if f.home { (home, away) } else { (away, home) };
        add_game(e, i16::from(own), i16::from(other));
    }
    for (number, at_home, away) in crate::opponent::archived_games(records, team) {
        let Some(e) = table.get_mut(usize::from(number)) else { continue };
        for (bit, game) in [(HOME_MATCHES, at_home), (AWAY_MATCHES, away)] {
            if mode & bit == 0 {
                continue;
            }
            let Some((own, other)) = game else { continue };
            add_game(e, i16::from(own), i16::from(other));
        }
    }
    for e in &mut table {
        e.diff = e.goals - e.against;
    }
    let better = |a: &Opponent, b: &Opponent| {
        let key = |e: &Opponent| (e.points - e.given, e.points, e.diff, e.goals);
        key(b) > key(a)
    };
    for i in 0..table.len() {
        for j in i + 1..table.len() {
            if better(&table[i], &table[j]) {
                table.swap(i, j);
            }
        }
    }
    table
}

/// One match added to the record (`FUN_0040d1a1`): the game, its points
/// and its goals.
fn add_game(e: &mut Opponent, own: i16, other: i16) {
    e.games += 1;
    match own.cmp(&other) {
        std::cmp::Ordering::Greater => e.points += 3,
        std::cmp::Ordering::Equal => {
            e.points += 1;
            e.given += 1;
        }
        std::cmp::Ordering::Less => e.given += 3,
    }
    e.goals += own;
    e.against += other;
}

/// How many matchdays the club's league has (`FUN_00692997`): the
/// league's own (G+2) where its country is kept in full and the level
/// one of its leagues, 34 past them, 18 outside the six top levels or a
/// country not kept.
pub fn league_length(records: &Records, team: &Team) -> i16 {
    const ELSEWHERE: i16 = 0x12;
    const PAST_THE_LEAGUES: i16 = 0x22;
    let (country, level) = (usize::from(team.country()), team.level());
    if level >= 6 || !records.countries.has_teams(country) {
        return ELSEWHERE;
    }
    if i16::from(level) >= records.countries.leagues(country) {
        return PAST_THE_LEAGUES;
    }
    League::of(records, country as u16, level).map_or(0, |l| l.matchdays() as i16)
}

/// The goals a player still needs for an upgrade of his strength
/// (`FUN_0040f78f`), none from 12 on: the two thresholds of his strength
/// in the bucket of the league's length, (matchdays − 22) / 4 between 0
/// and 6 — the first against R+0x274, the second against his goals
/// from distance, with the head and of the fifth kind — and the smaller
/// of what is left, 0 once one is passed.
pub fn goals_to_upgrade(table: &[u8], player: &Player, length: i16) -> Option<i16> {
    let strength = usize::from(player.strength());
    if strength >= 12 {
        return None;
    }
    let bucket = usize::try_from(((length - 22) / 4).clamp(0, 6)).unwrap_or(0);
    let at = strength * 2 + bucket * UPGRADE_BUCKET;
    let (first, second) = (
        i16::from(table.get(at).copied().unwrap_or(0)),
        i16::from(table.get(at + 1).copied().unwrap_or(0)),
    );
    let counted = i16::from(player.upgrade_count());
    let [_, _, distance, head, fifth] = player.goal_kinds().map(i16::from);
    let goals = distance + head + fifth;
    Some(if first < counted || second < goals { 0 } else { (first - counted).min(second - goals) })
}

/// Which of the Spielertrends' five groups a player falls in
/// (`FUN_0046dbe2`), 0 almost surely down to 4 almost surely up: his
/// chances up and down by his age, then by his talent and strength, none
/// down at strength 1 or below, then weighed by his D-Form's whole
/// number; the greater of the two decides, above 80 or 35.
pub fn trend_group(player: &Player, age: i32, d_form: i32) -> usize {
    let strength = player.strength();
    let keeper_or_libero = matches!(player.positions()[0], 1 | 2);
    let (mut up, mut down): (f64, f64) = match age {
        ..22 => (30.0, 0.0),
        22..26 => (20.0, 0.0),
        26..30 => (10.0, 0.0),
        30..34 => (5.0, if keeper_or_libero { 10.0 } else { 20.0 }),
        34..40 => (0.0, 30.0),
        _ => (0.0, 50.0),
    };
    match player.talent() {
        0 => {
            if age < 25 {
                up += up / 2.0;
            } else if age < 29 {
                up += up / 4.0;
            }
        }
        1 => {
            if strength >= 12 {
                up = 0.0;
            } else if age < 25 {
                up += up / 4.0;
            }
        }
        3 => {
            if strength > 8 {
                up = 0.0;
            }
            down += down / 4.0;
        }
        4 => {
            if strength > 7 {
                up = 0.0;
            }
            down += down / 2.0;
        }
        _ => {
            if strength > 9 {
                up = 0.0;
            }
        }
    }
    if strength < 2 {
        down = 0.0;
    }
    match d_form / 10 {
        17.. => up *= 3.0,
        15..=16 => up += up,
        13..=14 => up *= 1.5,
        ..6 => down += down,
        _ => down *= 1.5,
    }
    if up <= down {
        if down > 80.0 {
            0
        } else if down > 35.0 {
            1
        } else {
            2
        }
    } else if up > 80.0 {
        4
    } else if up > 35.0 {
        3
    } else {
        2
    }
}

/// A squad player's grades in this season's league matches
/// (`FUN_0046e649`): for each of the club's fixtures (`FUN_0062af24`) his
/// match byte R+0x319 (`FUN_006ff47f`) — played or came on or went off in
/// bits 6 and 7, a grade in half steps in bits 2 to 5 — summed with the
/// graded matches counted, at home and away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grades {
    pub sum: i16,
    pub home: [i16; 2],
    pub away: [i16; 2],
}

impl Grades {
    /// The mean grade in half steps as the page keeps it, a float — 101
    /// without a graded match.
    pub fn mean(&self) -> f32 {
        match self.home[1] + self.away[1] {
            n if n < 1 => 101.0,
            n => f32::from(self.sum) / f32::from(n),
        }
    }
}

/// The squad's grades in its order.
pub fn squad_grades(
    records: &Records,
    calendar: &crate::calendar::Calendar,
    team: &Team,
) -> Vec<(u16, Grades)> {
    const PLAYED: u8 = 0xc0;
    const GRADE: u8 = 0x3c;
    let fixtures = crate::opponent::fixture_days(records, calendar, team);
    team.players()
        .into_iter()
        .map(|id| {
            let mut g = Grades::default();
            let bytes = records.player(id).map_or([0; 46], |p| p.matchdays());
            for (k, f) in fixtures.iter().enumerate() {
                let b = bytes.get(k).copied().unwrap_or(0);
                let grade = i16::from((b & GRADE) >> 2);
                if b & PLAYED == 0 || grade == 0 {
                    continue;
                }
                g.sum += grade;
                let side = if f.home { &mut g.home } else { &mut g.away };
                side[0] += grade;
                side[1] += 1;
            }
            (id, g)
        })
        .collect()
}

/// A player's D-Form (`FUN_006ff257`): the mean of his weekly forms this
/// season, ten times over and cut to a whole number — the sum at R+0x1e0
/// over the weeks at R+0x27b — or 100 before the first week.
pub fn d_form(player: &Player) -> i32 {
    match player.season_form_weeks() {
        0 => 100,
        weeks => i32::from(player.season_form()) * 10 / i32::from(weeks),
    }
}

/// A player's age on a day as the game counts it (`FUN_006ff01b`).
pub fn age_on(player: &Player, today: NaiveDate) -> i32 {
    crate::autolineup::age(player.birthday(), today)
}

/// A player's form today as the lists show it (`FUN_006ff037`).
pub fn form_today(player: &Player) -> i32 {
    crate::lineup::form(crate::load::fitness(player))
}

/// The Einsätze's Tendenz beside it: "+" while his form today stands
/// above it, "-" below, a space level.
pub fn form_trend(player: &Player) -> &'static str {
    let now = form_today(player) * 10;
    match now.cmp(&d_form(player)) {
        std::cmp::Ordering::Greater => "+",
        std::cmp::Ordering::Less => "-",
        std::cmp::Ordering::Equal => " ",
    }
}

/// The own squad in a page's order (`FUN_0046767e`'s exchange sort over
/// the indexes `FUN_00467645` lays out): the players as the club lists
/// them that the page keeps — it leaves the others out before it sorts —
/// every place from the first up swapping with the first of the rest
/// whose key is greater.
pub fn squad_by(
    records: &Records,
    team: &Team,
    keep: impl Fn(&Player) -> bool,
    key: impl Fn(&Player) -> i32,
) -> Vec<u16> {
    let ids: Vec<u16> =
        team.players().into_iter().filter(|&id| records.player(id).is_none_or(&keep)).collect();
    let keys: Vec<i32> = ids.iter().map(|&id| records.player(id).map_or(0, &key)).collect();
    let mut order: Vec<usize> = (0..ids.len()).collect();
    for i in 0..order.len() {
        for j in i + 1..order.len() {
            if keys[order[i]] < keys[order[j]] {
                order.swap(i, j);
            }
        }
    }
    order.iter().map(|&k| ids[k]).collect()
}

/// The Aktuelles category's pages (`FUN_0044fe45`): the Tore pro
/// Spieltag under 3700 (`FUN_00455d6c`) and the Beste Schiris under 4712
/// (`FUN_00457711`).
pub const GOALS_PER_MATCHDAY_PAGE: i16 = 0xb;
pub const REFEREES_PAGE: i16 = 0x14;
/// The Zeitungsmeldungen under 4709 (`FUN_004571ee`) and the europ.
/// Vereinsrangliste under 4717 (`FUN_00457b04`).
pub const NEWSPAPER_PAGE: i16 = 0x12;
/// The Qualifikationsgruppen under 3535 or 3536 (`FUN_004555ee`), its
/// strip the six groups.
pub const QUALIFIERS_PAGE: i16 = 9;
pub const QUALIFIER_STRIP: i16 = 0x17;
/// The Serien under 2928 (`FUN_0044ffb3`).
pub const SERIES_PAGE: i16 = 1;
/// The Letzter Spieltag under 3530 (`FUN_0045491f`).
pub const LAST_MATCHDAY_PAGE: i16 = 6;
/// The Tab. sonstige Länder under 4711 (`FUN_00457449`).
pub const OTHER_TABLES_PAGE: i16 = 0x13;
/// The Historisches' 5-Jahreswertung (`FUN_0045fac1`), Tabellenführungen
/// (`FUN_00463a9b`) and Ligapokal/Supercup (`FUN_0046364c`).
pub const FIVE_YEARS_PAGE: i16 = 0x17;
pub const LEADERS_PAGE: i16 = 0x21;
/// The Supertransfers (`FUN_0046217a`) and the Meiste Zuschauer national
/// and intern. (`FUN_0046556e`, `FUN_004657b4`).
pub const SUPERTRANSFERS_PAGE: i16 = 0x27;
pub const CROWDS_PAGE: i16 = 0x30;
pub const INTERNATIONAL_CROWDS_PAGE: i16 = 0x31;
/// The Abs. and Rel. ewige Tabelle (`FUN_00460f97`, `FUN_00461ac7`).
pub const ABSOLUTE_PAGE: i16 = 0x23;
pub const RELATIVE_PAGE: i16 = 0x24;
/// The Trainerrauswürfe (`FUN_00465cfa`) and the Häufigstes Ergebnis
/// (`FUN_0046686a`).
pub const SACKED_PAGE: i16 = 0x33;
pub const SCORES_PAGE: i16 = 0x39;
pub const FINALS_PAGE: i16 = 0x28;
/// The Historisches' Endtabelle of the seasons gone by (`FUN_0045ebbf`),
/// the last one at code 0, the archive's slot nine less the code.
pub const FINAL_TABLE_PAGES: std::ops::RangeInclusive<i16> = 0..=9;
/// The Historisches' Resultate of the seasons gone by (`FUN_00463e8d`),
/// the last one at 0xa, the archive's slot 0x13 less the code.
pub const ARCHIVED_RESULTS_PAGES: std::ops::RangeInclusive<i16> = 0xa..=0x13;
/// The Historisches' Rekorde (`FUN_0045f7a5`) and Für die Ewigkeit
/// (`FUN_0045f8e5`).
pub const RECORDS_PAGE: i16 = 0x1d;
pub const ALL_TIME_RECORDS_PAGE: i16 = 0x1e;
/// The Elf des Tages under 2975 (`FUN_00451e0d`), the Elf des Jahres
/// under 2976 (`FUN_004523ce`).
pub const DAY_ELEVEN_PAGE: i16 = 3;
pub const YEAR_ELEVEN_PAGE: i16 = 4;
/// The Spielplan under 4747 (`FUN_0044edba`).
pub const PLAN_PAGE: i16 = 0x11;
/// The Spielbericht under 2977 (`FUN_004529f3`).
pub const REPORT_PAGE: i16 = 0;
/// The Stars der Ligen under 3699 (`FUN_00455aaf`), the
/// Mannschaftsvergleich under 2956 (`FUN_00450c3f`, its strip the other
/// human clubs).
pub const STARS_PAGE: i16 = 0xa;
pub const COMPARISON_PAGE: i16 = 5;
pub const OTHER_HUMANS_STRIP: i16 = 0xe;

/// The human club's runs (`FUN_00632de8`: 0x56 bytes at its extra block's
/// +0xd88), as the Serien states them (`FUN_0044ffb3`): each run that has
/// reached its mark, by its text and its count, then the season's
/// biggest home and away wins and defeats where they scored, by text,
/// opponent and the two scores.
pub enum Run {
    Count(u16, i32),
    Record(u16, i16, [i16; 2]),
}

pub fn runs(records: &Records, team: &Team) -> Vec<Run> {
    const RUNS: usize = 0xd88;
    const SIZE: usize = 0x56;
    let Some(extra) = usize::from(team.human()).checked_sub(1).and_then(|s| records.extras.get(s))
    else {
        return Vec::new();
    };
    let b: [u8; SIZE] = extra.get(RUNS);
    let byte = |at: usize| i32::from(b[at]);
    let word = |at: usize| i32::from(i16::from_le_bytes([b[at], b[at + 1]]));
    // Field, its mark, the fields it must differ from, its text.
    let counts: [(i32, i32, &[i32], u16); 23] = [
        (byte(0), 3, &[], 2929),
        (byte(1), 3, &[], 2930),
        (byte(2), 3, &[], 2931),
        (byte(4), 5, &[byte(0)], 2932),
        (byte(3), 5, &[byte(1), byte(2)], 2933),
        (byte(5), 3, &[], 2934),
        (byte(6), 3, &[], 2935),
        (byte(7), 25, &[], 2936),
        (byte(8), 3, &[], 2937),
        (word(0xa), 200, &[], 2938),
        (word(0xc), 360, &[], 2939),
        (word(0xe), 300, &[], 2940),
        (word(0x10), 180, &[], 2941),
        (byte(0x12), 11, &[], 2942),
        (byte(0x13), 5, &[], 2943),
        (byte(0x14), 5, &[byte(0x13)], 2944),
        (byte(0x15), 5, &[], 2945),
        (byte(0x16), 5, &[], 2946),
        (word(0x18), 1500, &[], 2947),
        (byte(0x22), 4, &[], 2948),
        (byte(0x23), 5, &[], 2949),
        (byte(0x24), 5, &[], 2950),
        (byte(0x25), 10, &[], 2951),
    ];
    let mut runs: Vec<Run> = counts
        .iter()
        .filter(|(value, mark, unlike, _)| value >= mark && !unlike.contains(value))
        .map(|&(value, _, _, text)| Run::Count(text, value))
        .collect();
    for (at, text) in [(0x2a, 2952), (0x34, 2953), (0x3e, 2954), (0x48, 2955)] {
        let scores = [word(at) as i16, word(at + 2) as i16];
        if scores[0] != 0 {
            runs.push(Run::Record(text, word(at + 4) as i16, scores));
        }
    }
    runs
}

/// A national team's group of the qualifiers or the finals (0xda bytes
/// each from `DAT_01ba07e0`, the qualifiers' six first): its count of
/// countries, the countries, the results by slot ([home][away], 0xff
/// before the match), and the pairings by matchday, three pairs of slots
/// a day. Reads past the group fall into the next, as the original's do.
pub struct NationsGroup<'a> {
    data: &'a [u8],
}

const GROUPS: &str = "0x1ba07c0";
const GROUP: usize = 0xda;
const GROUP_RESULTS: usize = 0xe;
const GROUP_RESULT_ROW: usize = 0x18;
const GROUP_PAIRINGS: usize = 0x9e;
const GROUP_MATCHDAY: usize = 6;
/// The human managers' national teams (`DAT_00b5d17a`, `FUN_006b990d`):
/// four entries of 8, a country byte and the team's number at +2, 200.
const HUMAN_NATIONS: usize = 0xb5d17a;
const NATIONAL: i16 = 200;

/// A country's line in a group's table (`FUN_006b7dac`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupLine {
    pub country: u16,
    pub games: i16,
    pub points: i16,
    pub goals: i16,
    pub against: i16,
}

impl<'a> NationsGroup<'a> {
    pub fn of(records: &'a Records, group: usize) -> Option<Self> {
        Some(Self { data: records.block(GROUPS)?.get(group * GROUP..)? })
    }

    fn word(&self, at: usize) -> i16 {
        self.data.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    }

    fn byte(&self, at: usize) -> u8 {
        self.data.get(at).copied().unwrap_or(0)
    }

    pub fn count(&self) -> usize {
        usize::try_from(self.word(0)).unwrap_or(0)
    }

    pub fn country(&self, slot: usize) -> u16 {
        self.word(2 + 2 * slot) as u16
    }

    /// The result of a pair of slots, home first; none before the match.
    pub fn result(&self, home: usize, away: usize) -> Option<(u8, u8)> {
        let at = GROUP_RESULTS + home * GROUP_RESULT_ROW + away * 4;
        (self.byte(at) != 0xff).then(|| (self.byte(at), self.byte(at + 1)))
    }

    /// A matchday's pair of slots (`FUN_006b8149`), none where a slot lies
    /// past the group's countries.
    pub fn pair(&self, matchday: usize, game: usize) -> Option<(usize, usize)> {
        let at = GROUP_PAIRINGS + matchday * GROUP_MATCHDAY + game * 2;
        let (home, away) = (usize::from(self.byte(at)), usize::from(self.byte(at + 1)));
        (home < self.count() && away < self.count()).then_some((home, away))
    }

    /// The table (`FUN_006b7dac`): every result of the 2n − 2 matchdays'
    /// pairs counted, three points a win, one a draw, then the bubble sort
    /// `FUN_0072b9b9` — by the points, the difference, the goals and the
    /// games, the better first, ties in the slots' order.
    pub fn table(&self) -> Vec<GroupLine> {
        let n = self.count().min(6);
        let line = |k: usize| GroupLine { country: self.country(k), ..GroupLine::default() };
        let mut lines: Vec<GroupLine> = (0..n).map(line).collect();
        for md in 0..(2 * n).saturating_sub(2) {
            for game in 0..n / 2 {
                let at = GROUP_PAIRINGS + md * GROUP_MATCHDAY + game * 2;
                let (home, away) = (usize::from(self.byte(at)), usize::from(self.byte(at + 1)));
                let (Some((h, a)), true) = (self.result(home, away), home < n && away < n) else {
                    continue;
                };
                let (h, a) = (i16::from(h), i16::from(a));
                for (slot, own, other) in [(home, h, a), (away, a, h)] {
                    let line = &mut lines[slot];
                    line.games += 1;
                    line.goals += own;
                    line.against += other;
                    line.points += match own.cmp(&other) {
                        std::cmp::Ordering::Greater => 3,
                        std::cmp::Ordering::Equal => 1,
                        std::cmp::Ordering::Less => 0,
                    };
                }
            }
        }
        let key = |l: &GroupLine| (l.points, l.goals - l.against, l.goals, l.games);
        loop {
            let mut swapped = false;
            for k in 0..lines.len().saturating_sub(1) {
                if key(&lines[k]) < key(&lines[k + 1]) {
                    lines.swap(k, k + 1);
                    swapped = true;
                }
            }
            if !swapped {
                break;
            }
        }
        lines
    }
}

/// Whether a human manager coaches a country's national team
/// (`FUN_00677428` with 200).
pub fn coached_nation(records: &Records, country: u16) -> bool {
    (0..4).any(|k| {
        let at = HUMAN_NATIONS + 8 * k;
        u16::from(records.globals.get::<u8>(at)) == country
            && records.globals.get::<i16>(at + 2) == NATIONAL
    })
}

/// A club's gate at its last home game (`FUN_0063f021`): of the gates its
/// record keeps, the one its count of home games names, none past 23.
pub fn last_gate(team: &Team) -> i32 {
    match usize::from(team.home_games()) {
        n @ 1..=23 => team.gates()[n - 1],
        _ => 0,
    }
}

/// The table of a country the game does not play in full (`DAT_00b9f918`,
/// 0xc a country the save keeps: the country, the matchdays it has drawn
/// lots for, and the points of its eight clubs, `FUN_0068127b`), as
/// `FUN_00681520` lays it out: the clubs' numbers with their points, by
/// the bubble sort (`FUN_0072b9b9` with `FUN_0072bc49`) the most points
/// first, ties in the clubs' order — unsorted before the first matchday.
pub fn other_table(records: &Records, country: u16) -> Vec<(i16, i32)> {
    const TABLES: &str = "0xb9f8f8";
    const ENTRY: usize = 0xc;
    const CLUBS: usize = 8;
    let Some(e) = records.block(TABLES).and_then(|b| {
        b.get(usize::from(country) * ENTRY..(usize::from(country) + 1) * ENTRY)
    }) else {
        return Vec::new();
    };
    let mut rows: Vec<(i16, i32)> =
        (0..CLUBS).map(|k| (k as i16, i32::from(e[4 + k]))).collect();
    if i16::from_le_bytes([e[2], e[3]]) != 0 {
        rows.sort_by(|a, b| b.1.cmp(&a.1));
    }
    rows
}
pub const CLUB_RANKING_PAGE: i16 = 0x15;

/// A club of the European club ranking (`DAT_00b080d8`, thirty entries of
/// 0x14 that `FUN_007255ec` rebuilds each day, the best first): its
/// country and number, and its points — in all, from the league, the
/// European cups and the cup, as the page shows them (+4, +8, +0x10, +0xc).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RankedClub {
    pub country: u8,
    pub club: i16,
    pub points: [f32; 4],
}

pub fn club_ranking(records: &Records) -> Vec<RankedClub> {
    const LIST: &str = "0xb080d8";
    const ENTRY: usize = 0x14;
    let Some(b) = records.block(LIST) else { return Vec::new() };
    b.chunks_exact(ENTRY)
        .map(|e| {
            let float = |at: usize| f32::from_le_bytes([e[at], e[at + 1], e[at + 2], e[at + 3]]);
            RankedClub {
                country: i16::from_le_bytes([e[0], e[1]]) as u8,
                club: i16::from_le_bytes([e[2], e[3]]),
                points: [float(4), float(8), float(0x10), float(0xc)],
            }
        })
        .collect()
}

/// A headline of the newspaper's list (`FUN_00721707`: a count and twenty
/// entries of 0xc4 the save keeps at `DAT_00b0a0a8`, the newest first):
/// its day, month and year and its two lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Headline {
    pub date: (u8, u8, u16),
    pub lines: [String; 2],
}

pub fn newspaper(records: &Records) -> Vec<Headline> {
    const LIST: &str = "0xb0a088";
    const ENTRY: usize = 0xc4;
    const LINE: usize = 0x60;
    const MOST: usize = 20;
    let Some(b) = records.block(LIST) else { return Vec::new() };
    let count = usize::try_from(i16::from_le_bytes([b[0], b[1]])).unwrap_or(0).min(MOST);
    let text = |bytes: &[u8]| {
        let end = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
        a3_files::sav::cp1252(&bytes[..end])
    };
    (0..count)
        .filter_map(|k| b.get(2 + k * ENTRY..2 + (k + 1) * ENTRY))
        .map(|e| Headline {
            date: (e[0], e[1], u16::from_le_bytes([e[2], e[3]])),
            lines: [text(&e[4..4 + LINE]), text(&e[4 + LINE..4 + 2 * LINE])],
        })
        .collect()
}

/// The goals of each matchday the league has played, both sides' summed
/// over its pairs (`FUN_00455d6c`).
pub fn goals_per_matchday(league: &League) -> Vec<i32> {
    (0..league.played())
        .map(|md| {
            league
                .games(md)
                .iter()
                .filter_map(|&(_, _, result)| result)
                .map(|[home, away, _, _]| i32::from(home) + i32::from(away))
                .sum()
        })
        .collect()
}

/// The human club's last match as the Spielbericht tells it
/// (`FUN_0063f430`, 0x614 bytes): the report its manager's slot keeps
/// (`DAT_00a53e38`, 0x634 a slot), which the save holds in the report's
/// own layout; none before a first match.
#[derive(Clone, Debug)]
pub struct Report(Vec<u8>);

/// A goal of the report: the scorer's id, the score after it, the minute
/// and its kind (5 an own goal, 0 a penalty, 100 a penalty missed, more
/// one without a minute).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportGoal {
    pub id: u16,
    pub score: [u8; 2],
    pub minute: u8,
    pub kind: u8,
}

/// Something else that happened (`R+0x5c8`): its kind — a penalty saved,
/// a second yellow, a red card, an injury, a manager sent to the stand —
/// its minute and the two it was about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportEvent {
    pub kind: u8,
    pub minute: u8,
    pub ids: [i16; 2],
}

const REPORTS: u32 = 0xa53e38;
const REPORT_SIZE: usize = 0x614;
/// The away side's figures stand this far after the home side's.
const AWAY_SIDE: usize = 0x1f4;

pub fn match_report(records: &Records, team: &Team) -> Option<Report> {
    let slot = usize::from(team.human()).checked_sub(1)?;
    let b = records.block(&format!("{REPORTS:#x}[{slot}]"))?;
    (b.len() >= REPORT_SIZE && b[0] != 0).then(|| Report(b.to_vec()))
}

impl Report {
    fn byte(&self, at: usize) -> u8 {
        self.0[at]
    }

    fn word(&self, at: usize) -> i16 {
        i16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    fn long(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.0[at..at + 4].try_into().unwrap())
    }

    /// The two sides, home first: their country and number.
    pub fn sides(&self) -> [(u8, i16); 2] {
        [(self.byte(0), self.word(2)), (self.byte(4), self.word(6))]
    }

    /// The eleven and the seven reserves of one side, by record id; 0 a
    /// slot nobody filled. The away side's stand at +0x2a4 and +0x2ba,
    /// where `CSpielberichtAufstellung` reads its two lists.
    pub fn line_up(&self, away: bool) -> (Vec<i16>, Vec<i16>) {
        let at = if away { AWAY_SIDE } else { 0 };
        let ids = |start: usize, count: usize| {
            (0..count).map(|k| self.word(start + at + 2 * k)).collect()
        };
        (ids(0xb0, 11), ids(0xc6, 7))
    }

    /// The first leg's score, home side's first, where the match was a
    /// second leg.
    pub fn first_leg(&self) -> Option<[u8; 2]> {
        (self.byte(0xc) & 0x10 != 0).then(|| [self.byte(9), self.byte(8)])
    }

    /// The half's score, home side's first (+0x12, +0x13).
    pub fn half(&self) -> [u8; 2] {
        [self.byte(0x12), self.byte(0x13)]
    }

    /// The record's flag byte (+0x1d): bit 0 a match not played, 0x80
    /// extra time, 0x40 penalties.
    pub fn state(&self) -> u8 {
        self.byte(0x1d)
    }

    /// The TV station that showed it (+0x60f, see
    /// [`crate::report::station_name`]).
    pub fn station(&self) -> u8 {
        self.byte(0x60f)
    }

    /// Whether it went to extra time, to penalties.
    pub fn extra(&self) -> (bool, bool) {
        let flags = self.byte(0xc);
        (flags & 0x80 != 0, flags & 0x40 != 0)
    }

    pub fn goals(&self) -> [i16; 2] {
        [self.word(0xe), self.word(0x10)]
    }

    /// What the match was: a league's below 0x3f, else a cup's by its
    /// high bits.
    pub fn competition(&self) -> u32 {
        self.long(0x20) as u32
    }

    /// Whose ground it was played on: country and number.
    pub fn venue(&self) -> (u16, u16) {
        (self.word(0x28) as u16, self.word(0x2a) as u16)
    }

    pub fn attendance(&self) -> i32 {
        self.long(0x34)
    }

    pub fn income(&self) -> i32 {
        self.long(0x3c)
    }

    pub fn referee(&self) -> i16 {
        self.word(0x44e)
    }

    pub fn weather(&self) -> u8 {
        self.byte(0x466)
    }

    pub fn scorers(&self) -> Vec<ReportGoal> {
        let count = usize::try_from(self.word(0x498)).unwrap_or(0).min(30);
        (0..count)
            .map(|k| 0x49c + 10 * k)
            .map(|at| ReportGoal {
                id: self.word(at) as u16,
                score: [self.byte(at + 5), self.byte(at + 6)],
                minute: self.byte(at + 7),
                kind: self.byte(at + 8),
            })
            .collect()
    }

    pub fn events(&self) -> Vec<ReportEvent> {
        let count = usize::try_from(self.word(0x49a)).unwrap_or(0).min(10);
        (0..count)
            .map(|k| 0x5c8 + 6 * k)
            .map(|at| ReportEvent {
                kind: self.byte(at),
                minute: self.byte(at + 1),
                ids: [self.word(at + 2), self.word(at + 4)],
            })
            .collect()
    }

    /// Each side's second yellows, yellows, corners and chances.
    pub fn comparison(&self) -> [[i32; 2]; 4] {
        let both = |f: &dyn Fn(usize) -> i32, at: usize| [f(at), f(at + AWAY_SIDE)];
        let word = |at| i32::from(self.word(at));
        let byte = |at| i32::from(self.byte(at));
        [both(&word, 0x138), both(&word, 0x130), both(&word, 0x136), both(&byte, 0x95)]
    }

    /// Each side's bonuses paid, bonuses received and television money.
    pub fn money(&self) -> [[i32; 2]; 3] {
        [0x148, 0x144, 0x140].map(|at| [self.long(at), self.long(at + AWAY_SIDE)])
    }

    /// The referee's verdict and the match's rating, by their lists'
    /// places; the minutes the ball was in play; the television's share
    /// in percent; the best player's id.
    pub fn verdict(&self) -> i16 {
        self.word(0x608)
    }

    pub fn rating(&self) -> i16 {
        self.word(0x60a)
    }

    pub fn minutes(&self) -> i16 {
        self.word(0x60c)
    }

    pub fn tv_share(&self) -> u8 {
        self.byte(0x60e)
    }

    pub fn best(&self) -> u16 {
        self.word(0x610) as u16
    }
}

/// The league's Elf des Tages (`FUN_00451e0d`, `DAT_00b1300c` in the
/// lists block, 0x2c a league): its eleven players' ids, 0 an empty
/// place, each with the number of the club he played for that day.
pub(crate) const DAY_ELEVEN: usize = 0x7954;
pub(crate) const DAY_ELEVEN_LEAGUE: usize = 0x2c;

pub fn day_eleven(records: &Records, country: u16, level: u8) -> [(u16, u8); 11] {
    let mut eleven = [(0, 0); 11];
    let b = list_bytes(records, country, level, DAY_ELEVEN, DAY_ELEVEN_LEAGUE, 0x2c, 1);
    if let Some(b) = b {
        for (i, place) in eleven.iter_mut().enumerate() {
            *place = (u16::from_le_bytes([b[2 * i], b[2 * i + 1]]), b[0x16 + i]);
        }
    }
    eleven
}

/// The game's records, as the Rekorde shows them (`FUN_0045f7a5`): 0x420
/// bytes at `DAT_00b5cd1c` in the globals block; the Für die Ewigkeit's
/// set of the installation has the same layout (`alltimes.saq`).
pub const RECORDS_SIZE: usize = 0x420;
const RECORDS_AT: usize = 0xb5cd1c;

pub fn game_records(records: &Records) -> Vec<u8> {
    let g = &records.globals;
    (0..RECORDS_SIZE).map(|k| g.get::<u8>(RECORDS_AT + k)).collect()
}

/// The 5-Jahreswertung (`FUN_0045fac1`): the 37 countries of the
/// European ranking as the globals keep them (`DAT_00b5d1a8`, 0x24 each):
/// the country, its total and its points of the last six seasons, the
/// oldest first; the season that drops out (+8) is not shown.
pub const RANKING_COUNTRIES: usize = 0x25;
const RANKING_AT: usize = 0xb5d1a8;

pub fn five_years(records: &Records) -> Vec<(u16, [f32; 7])> {
    let g = &records.globals;
    (0..RANKING_COUNTRIES)
        .map(|i| RANKING_AT + i * 0x24)
        .map(|at| {
            let points =
                [4, 0xc, 0x10, 0x14, 0x18, 0x1c, 0x20].map(|k| f32::from_bits(g.get(at + k)));
            (g.get::<i16>(at) as u16, points)
        })
        .collect()
}

/// The ranking's row: the country, its total, seven seasons from +8.
const RANKING_ROW: usize = 0x24;
const RANKING_TOTAL: usize = 4;
const RANKING_SEASONS: usize = 8;

/// The season's end moves the European ranking on a season
/// (`FUN_00423cad`): every country's seasons shift down by one, the oldest
/// dropping out and the new one at naught, its total the last five summed
/// anew (an empty row's at naught); then the rows by their totals, the
/// highest first, by an exchange sort (`FUN_00423bd5`). Its notice, event
/// 0xcf, is dialog 301 ([`crate::cycle::dialogs::EUROPEAN_RANKING`]).
pub fn roll_ranking(records: &mut Records) {
    let g = &mut records.globals;
    let float = |g: &crate::records::Globals, at: usize| f32::from_bits(g.get::<u32>(at));
    for k in 0..RANKING_COUNTRIES {
        let at = RANKING_AT + k * RANKING_ROW;
        if g.get::<i16>(at) == 0 {
            g.put::<u32>(at + RANKING_TOTAL, 0);
            continue;
        }
        for s in 0..6 {
            let next = g.get::<u32>(at + RANKING_SEASONS + 4 * (s + 1));
            g.put::<u32>(at + RANKING_SEASONS + 4 * s, next);
        }
        let total = (1..6).fold(0.0f32, |t, s| t + float(g, at + RANKING_SEASONS + 4 * s));
        g.put::<u32>(at + RANKING_TOTAL, total.to_bits());
        g.put::<u32>(at + RANKING_SEASONS + 4 * 6, 0);
    }
    let row = |g: &crate::records::Globals, k: usize| -> Vec<u8> {
        (0..RANKING_ROW).map(|b| g.get::<u8>(RANKING_AT + k * RANKING_ROW + b)).collect()
    };
    let put_row = |g: &mut crate::records::Globals, k: usize, bytes: &[u8]| {
        for (b, &v) in bytes.iter().enumerate() {
            g.put::<u8>(RANKING_AT + k * RANKING_ROW + b, v);
        }
    };
    for i in 0..RANKING_COUNTRIES {
        for j in i + 1..RANKING_COUNTRIES {
            let total = |g: &crate::records::Globals, k: usize| float(g, RANKING_AT + k * RANKING_ROW + RANKING_TOTAL);
            if total(g, i) < total(g, j) {
                let (a, b) = (row(g, i), row(g, j));
                put_row(g, i, &b);
                put_row(g, j, &a);
            }
        }
    }
}

/// A transfer of the Supertransfers (`FUN_0046217a`: fifty of 0x1c bytes
/// at `DAT_00b1b2e8` in the lists block, the dearest first, as
/// `FUN_0070eccd` keeps them): the player's names, his fee in ten
/// thousands, the clubs he came from and went to, his position and
/// strength.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Supertransfer {
    pub names: [u16; 2],
    pub fee: u32,
    pub from: (u8, i16),
    pub to: (u8, i16),
    pub position: u8,
    pub strength: u8,
}

const SUPERTRANSFERS: usize = 0xfc30;

pub fn supertransfers(records: &Records) -> Vec<Supertransfer> {
    let list = SUPERTRANSFERS..SUPERTRANSFERS + 50 * 0x1c;
    let Some(b) = records.block(LISTS).and_then(|b| b.get(list)) else { return Vec::new() };
    b.chunks_exact(0x1c)
        .map(|e| {
            let word = |at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
            Supertransfer {
                names: [word(2) as u16, word(4) as u16],
                fee: u32::from_le_bytes(e[0xc..0x10].try_into().unwrap()),
                from: (e[0x10], word(0x12)),
                to: (e[0x14], word(0x16)),
                position: e[0x18],
                strength: e[0x19],
            }
        })
        .collect()
}

/// A match of the Meiste Zuschauer lists (`FUN_0046556e`, `FUN_004657b4`:
/// twenty of 0x18 bytes, the league's at `DAT_00af5d94` and 0x214 a
/// league by its list index, the international one at `DAT_00af725c`):
/// the attendance, both sides, the goals and the second result, and the
/// match's flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Crowd {
    pub attendance: u32,
    pub home: (u8, i16),
    pub away: (u8, i16),
    pub goals: [u8; 2],
    pub second: [u8; 2],
    pub flags: u8,
}

pub fn crowds(records: &Records, country: u16, level: u8) -> Vec<Crowd> {
    let Some(index) = league_of(records, country, level) else { return Vec::new() };
    crowd_list(records.block(&format!("0xaf5d74[{index}]")))
}

pub fn international_crowds(records: &Records) -> Vec<Crowd> {
    crowd_list(records.block("0xaf723c"))
}

fn crowd_list(block: Option<&[u8]>) -> Vec<Crowd> {
    let Some(b) = block else { return Vec::new() };
    b.chunks_exact(0x18)
        .take(20)
        .map(|e| {
            let word = |at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
            Crowd {
                attendance: u32::from_le_bytes(e[0..4].try_into().unwrap()),
                home: (e[8], word(0xa)),
                away: (e[0xc], word(0xe)),
                goals: [e[0x10], e[0x11]],
                second: [e[0x12], e[0x13]],
                flags: e[0x14],
            }
        })
        .collect()
}

/// The row `FUN_00725d61` builds from a match record for both lists: the
/// attendance at its +0x34, the ground's nation byte and owning id (the
/// record's +0x28 and +0x2a), then the record's own first thirteen bytes —
/// both sides' country, level byte and team, the goals at its +8 and the
/// second result at its +0xa — and the low word of its +0xc, the family
/// stamp's slot, whose stamp sits in the upper bytes and so reads nought;
/// the last two bytes the builder never writes at all, as the insert
/// copies the full 24-byte row while the frame holds only 22 — the kept
/// saves carry whatever stood on the stack there (a league row 0x4fc, a
/// national game 0xa6); the replica leaves them nought.
fn crowd_row(level: u8, ground: (u8, u16), crowd: &Crowd) -> [u8; 0x18] {
    let mut row = [0u8; 0x18];
    row[0..4].copy_from_slice(&crowd.attendance.to_le_bytes());
    row[4] = ground.0;
    row[6..8].copy_from_slice(&ground.1.to_le_bytes());
    row[8] = crowd.home.0;
    row[9] = level;
    row[0xa..0xc].copy_from_slice(&crowd.home.1.to_le_bytes());
    row[0xc] = crowd.away.0;
    row[0xd] = level;
    row[0xe..0x10].copy_from_slice(&crowd.away.1.to_le_bytes());
    row[0x10] = crowd.goals[0];
    row[0x11] = crowd.goals[1];
    row[0x12] = crowd.second[0];
    row[0x13] = crowd.second[1];
    row[0x14] = crowd.flags;
    row
}

/// The crowd lists' insert (`FUN_006c5bac` on the vftable `0x831cb0`),
/// a row beating another by its attendance.
fn insert_crowd(rows: &mut [u8], row: [u8; 0x18]) {
    let att = |e: &[u8]| i32::from_le_bytes([e[0], e[1], e[2], e[3]]);
    offer(rows, &row, |new, old| att(new) > att(old));
}

/// The insert the game's ranked lists share (`FUN_006c5bac`, their
/// vftables' +0xc): a row no better than the last's drops out; the new
/// row takes the first place whose row it beats, the rows before that
/// place shifting down over the weakest. A row whose first two words
/// stand in the list already (`FUN_006c5b66`, the vftables' +8: a crowd
/// list's attendance, the club ranking's club) is its twin: the new one
/// replaces it there, and only when that twin stands behind the place
/// does the shift free the place as well. The saved lists keep their
/// rows and no count of their own, so the shift simply loses the last.
pub(crate) fn offer(rows: &mut [u8], row: &[u8], beats: impl Fn(&[u8], &[u8]) -> bool) {
    let size = row.len();
    let n = rows.len() / size;
    let at = |k: usize| k * size;
    if n == 0 || !beats(row, &rows[at(n - 1)..at(n)]) {
        return;
    }
    let i = (0..n).find(|&k| beats(row, &rows[at(k)..at(k + 1)])).unwrap_or(n - 1);
    match (0..n).find(|&k| rows[at(k)..at(k) + 4] == row[..4]) {
        // The twin stands at or before the place: it is simply replaced.
        Some(j) if j <= i => rows[at(j)..at(j + 1)].copy_from_slice(row),
        // The twin stands behind it: it goes, and the rows before the
        // place shift down over its old ground.
        Some(j) => {
            for k in (i + 1..=j).rev() {
                rows.copy_within(at(k - 1)..at(k), at(k));
            }
            rows[at(i)..at(i + 1)].copy_from_slice(row);
        }
        None => {
            for k in (i + 1..n).rev() {
                rows.copy_within(at(k - 1)..at(k), at(k));
            }
            rows[at(i)..at(i + 1)].copy_from_slice(row);
        }
    }
}

/// A played match's crowd goes into the lists, as the day's settlement
/// (`FUN_007108d3`) hands every open record of the day both to
/// `FUN_0072540e` — which finds the league's list at `DAT_00af5d74` by the
/// record's country and level bytes — and, always, to `FUN_0072544d` for
/// the international list at `DAT_00af723c`. The record's family at +0x20
/// decides the first of these: masked with `0x7f000000` it is compared
/// against `0x3f` (0x712962), so only the league's family nought reaches
/// the league's list — cup, league cup, supercup and Europe's games go to
/// the international one alone. `into_league` carries that. A record settled a second time
/// (its +0x24 no nought) never enters at all; the replica settles every
/// match once.
pub fn book_crowd(
    records: &mut Records,
    into_league: bool,
    country: u16,
    level: u8,
    ground: (u8, u16),
    crowd: Crowd,
) {
    if crowd.attendance == 0 {
        return;
    }
    let row = crowd_row(level, ground, &crowd);
    if into_league
        && let Some(index) = league_of(records, country, level)
        && let Some(list) = records.block_mut(&format!("0xaf5d74[{index}]"))
    {
        insert_crowd(list, row);
    }
    if let Some(list) = records.block_mut("0xaf723c") {
        insert_crowd(list, row);
    }
}

/// A country's all-time first-league figures (`FUN_0072b25b` mode 0):
/// each club number's games, points, goals for and against over its
/// seasons there (`DAT_00b131c4` in the lists block, 0xa20 a country by
/// its slot, twelve words a club — all, at home, away), this season's
/// table of the first league added (`FUN_007293ea`); nothing for a
/// country not played.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Eternal {
    pub team: i16,
    pub games: i32,
    pub points: i32,
    pub goals_for: i32,
    pub goals_against: i32,
}

const ETERNAL: (usize, usize) = (0x7b0c, 0xa20);

/// Up to which season the all-time tables hold their seasons
/// (`DAT_00b5df80`): the season's end sets it one past the closing season.
const ETERNAL_SEASON: usize = 0xb5df80;

/// The season's end folds each played country's first-league season into
/// its all-time tables (`FUN_006b3111` for the first league, from
/// `FUN_006b2e88` per country played): every club's games, points and
/// goals for and against of all its matches, of its home and of its away
/// matches (`FUN_007293ea` in its three modes) join its twelve words, and
/// the tables count the season as held.
pub fn fold_eternal(records: &mut Records) {
    let globals = &records.globals;
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let countries: Vec<i16> =
        std::iter::once(globals.main_country()).chain(globals.more_countries()[..more].iter().copied()).collect();
    let mut adds: Vec<(usize, u8, Vec<Row>)> = Vec::new();
    for country in countries {
        let Ok(country) = u16::try_from(country) else { continue };
        let Some(league) = League::of(records, country, 0) else { continue };
        let slot = usize::from(records.countries.slot(country.into()));
        for kind in [ALL, HOME, AWAY] {
            adds.push((slot, kind, table(records, &league, kind)));
        }
    }
    let seasons = records.globals.seasons();
    let Some(block) = records.block_mut(LISTS) else { return };
    let (at, per_slot) = ETERNAL;
    for (slot, kind, rows) in adds {
        for row in rows {
            let Ok(team) = usize::try_from(row.team) else { continue };
            let from = at + slot * per_slot + 24 * team + 8 * usize::from(kind);
            for (k, add) in [row.games, row.points, row.goals_for, row.goals_against].into_iter().enumerate() {
                if let Some(w) = block.get_mut(from + 2 * k..from + 2 * k + 2) {
                    let old = i16::from_le_bytes([w[0], w[1]]);
                    w.copy_from_slice(&old.wrapping_add(add as i16).to_le_bytes());
                }
            }
        }
    }
    records.globals.put::<u16>(ETERNAL_SEASON, seasons.wrapping_add(1));
}

pub fn eternal(records: &Records, country: u16) -> Vec<Eternal> {
    eternal_of(records, country, ALL)
}

/// The same of the home games or the away games only (`FUN_0072b25b`
/// modes 1 and 2: the club's next four words, or the four after), with
/// this season's home or away table: the ewige Heim- and
/// Auswärtstabelle (`FUN_004613db`, `FUN_00461751`).
pub const ETERNAL_HOME_PAGE: i16 = 0x36;
pub const ETERNAL_AWAY_PAGE: i16 = 0x37;

pub fn eternal_of(records: &Records, country: u16, kind: u8) -> Vec<Eternal> {
    if !records.globals.played(country as i16) {
        return Vec::new();
    }
    let (at, per_slot) = ETERNAL;
    let from = at + usize::from(records.countries.slot(country.into())) * per_slot;
    let Some(b) = records.block(LISTS).and_then(|b| b.get(from..from + per_slot)) else {
        return Vec::new();
    };
    let word =
        |at: usize| b.get(at..at + 2).map_or(0, |w| i32::from(i16::from_le_bytes([w[0], w[1]])));
    let teams = records.countries.team_count(country.into()).max(0);
    let mut rows: Vec<Eternal> = (0..teams)
        .map(|t| {
            let at = 24 * t as usize + 8 * usize::from(kind);
            Eternal {
                team: t,
                games: word(at),
                points: word(at + 2),
                goals_for: word(at + 4),
                goals_against: word(at + 6),
            }
        })
        .collect();
    if let Some(league) = League::of(records, country, 0) {
        for row in table(records, &league, kind) {
            if let Some(e) = usize::try_from(row.team).ok().and_then(|t| rows.get_mut(t)) {
                e.games += row.games;
                e.points += row.points;
                e.goals_for += row.goals_for;
                e.goals_against += row.goals_against;
            }
        }
    }
    rows
}

/// The Abs. ewige Tabelle's order (`FUN_0072b9b9` with `FUN_0072bc49`):
/// points, then the goal difference, then goals scored, then more games
/// first; clubs alike keep their numbers' order.
pub fn absolute_order(rows: &mut [Eternal]) {
    rows.sort_by_key(|e| {
        let diff = e.goals_for - e.goals_against;
        std::cmp::Reverse((e.points, diff, e.goals_for, e.games))
    });
}

/// The Rel. ewige Tabelle's order (`FUN_00461ac7`): an exchange sort
/// that leaves out the last club number. A club without games gives way
/// to one with; of two with games, at equal points and games the better
/// difference, then the more goals go first, else the higher points a
/// game in single precision.
pub fn relative_order(rows: &mut [Eternal]) {
    let n = rows.len();
    for i in 0..n.saturating_sub(2) {
        for j in i + 1..n - 1 {
            let (a, b) = (rows[i], rows[j]);
            let swap = if a.games == 0 {
                b.games > 0
            } else if b.games > 0 {
                if a.points == b.points && a.games == b.games {
                    let (da, db) = (a.goals_for - a.goals_against, b.goals_for - b.goals_against);
                    da < db || (da == db && a.goals_for < b.goals_for)
                } else {
                    (a.points as f32 / a.games as f32) < (b.points as f32 / b.games as f32)
                }
            } else {
                false
            };
            if swap {
                rows.swap(i, j);
            }
        }
    }
}

/// The league's results by score (`FUN_0046686a` by `FUN_007218db`: the
/// object at `DAT_01a06008` and 0x620 a league by its list index, its
/// data from +0x20): how often each score up to 15 goals a side came out,
/// in all and this season. The most frequent twenty, those of a count
/// alike in the order of their goals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    pub goals: [u8; 2],
    pub season: i16,
    pub total: u32,
}

const SCORES: u32 = 0x1a06008;
const SCORES_SHOWN: usize = 20;

pub fn frequent_scores(records: &Records, country: u16, level: u8) -> Vec<Score> {
    let Some(index) = league_of(records, country, level) else { return Vec::new() };
    let Some(b) = records.block(&format!("{SCORES:#x}[{index}]")) else { return Vec::new() };
    let mut scores: Vec<Score> = (0..16u8)
        .flat_map(|h| (0..16u8).map(move |a| (h, a)))
        .filter_map(|(h, a)| {
            let k = usize::from(h) * 16 + usize::from(a);
            let total = u32::from_le_bytes(b.get(4 * k..4 * k + 4)?.try_into().ok()?);
            let season = b.get(0x400 + 2 * k..0x402 + 2 * k)?;
            let season = i16::from_le_bytes([season[0], season[1]]);
            (total != 0).then_some(Score { goals: [h, a], season, total })
        })
        .collect();
    scores.sort_by_key(|s| std::cmp::Reverse(s.total));
    scores.truncate(SCORES_SHOWN);
    scores
}

/// The trainers sacked most often in a country (`FUN_00465cfa` by
/// `FUN_007213cd`: the object at `DAT_00af85bc` and 0x354 a country by its
/// slot, its data from +0x20): twenty entries of an id, a name, the
/// dismissals, the time as a trainer and the club that sacked him last;
/// those with a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sacked {
    pub name: String,
    pub dismissals: i16,
    pub time: i16,
    pub club: (u8, i16),
}

const SACKED: u32 = 0xaf85bc;

pub fn sacked(records: &Records, country: u16) -> Vec<Sacked> {
    let slot = records.countries.slot(country.into());
    let Some(b) = records.block(&format!("{SACKED:#x}[{slot}]")) else { return Vec::new() };
    b.chunks_exact(0x28)
        .take(20)
        .filter(|e| e[2] != 0)
        .map(|e| {
            let word = |at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
            let end = e[2..0x20].iter().position(|&c| c == 0).unwrap_or(30);
            Sacked {
                name: a3_files::sav::cp1252(&e[2..2 + end]),
                dismissals: word(0x20),
                time: word(0x22),
                club: (e[0x24], word(0x26)),
            }
        })
        .collect()
}

/// The Tabellenführungen (`FUN_00463a9b` by `FUN_00642b23`:
/// `DAT_00b1710c` in the lists block, 0x1b0 a country by its slot): for
/// each club number the matchdays it led the first league
/// (`FUN_00728fd9`) and its seasons in it (`FUN_00774088`). The clubs
/// that led, most matchdays first, then fewer seasons, then by number.
const LEADERS: (usize, usize) = (0xba54, 0x1b0);

pub fn leaderships(records: &Records, country: u16) -> Vec<(i16, i16, i16)> {
    let (at, per_slot) = LEADERS;
    let from = at + usize::from(records.countries.slot(country.into())) * per_slot;
    let Some(b) = records.block(LISTS).and_then(|b| b.get(from..from + per_slot)) else {
        return Vec::new();
    };
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    let teams = records.countries.team_count(country.into()).max(0);
    let mut led: Vec<(i16, i16, i16)> = (0..teams)
        .map(|t| (t, word(4 * t as usize), word(4 * t as usize + 2)))
        .filter(|&(_, count, _)| count != 0)
        .collect();
    led.sort_by_key(|&(t, count, seasons)| (std::cmp::Reverse(count), seasons, t));
    led
}

/// The Ligapokal/Supercup's finals (`FUN_0046364c` by `FUN_006429fb`:
/// `DAT_00b19150` in the lists block, 0x140 a country by its slot): twenty
/// entries of the year and the final's pairing, kept packed at the end
/// (`FUN_006cd999`); those that name a club, the newest first.
const FINALS: (usize, usize) = (0xda98, 0x140);
const FINALS_KEPT: usize = 20;

pub fn league_cup_finals(records: &Records, country: u16) -> Vec<(i16, CupPairing)> {
    let (at, per_slot) = FINALS;
    let from = at + usize::from(records.countries.slot(country.into())) * per_slot;
    let Some(b) = records.block(LISTS).and_then(|b| b.get(from..from + per_slot)) else {
        return Vec::new();
    };
    let entry = |k: usize| &b[k * 0x10..(k + 1) * 0x10];
    let count = (0..FINALS_KEPT).filter(|&k| entry(k)[2] != 0).count();
    (count.saturating_sub(FINALS_KEPT)..count)
        .map(|k| entry(FINALS_KEPT - 1 - k))
        .map(|e| (i16::from_le_bytes([e[0], e[1]]), pairing(&e[2..])))
        .collect()
}

/// The Historisches' Int. Wettbewerbe (`FUN_0045feac`), Torschützenkönige
/// (`FUN_004608ce`), Torrekorde (`FUN_00460c7a`) and Rekordnationalspieler
/// (`FUN_00461e6a`), and the international competitions' strip (kind 12).
pub const INTERNATIONAL_PAGE: i16 = 0x14;
pub const KINGS_PAGE: i16 = 0x19;
pub const TALLIES_PAGE: i16 = 0x1a;
pub const CAPS_PAGE: i16 = 0x1c;
pub const INTERNATIONAL_STRIP: i16 = 12;

/// The finals of the Champions League, the UEFA cup, the European
/// Supercup and the club world cup in the lists block (`DAT_00b1a348`,
/// `DAT_00b1a5c8`, `DAT_00b1a708`, `DAT_00b1a848`): twenty entries each,
/// the year and the final's pairing, the newest last (`FUN_00424207`).
const INTERNATIONAL_FINALS: [usize; 4] = [0xec90, 0xef10, 0xf050, 0xf190];

/// An international final: the year, both clubs by country and number,
/// the goals (the pairing's first leg, +0xa and +0xb) and how it was
/// decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InternationalFinal {
    pub year: i16,
    pub a: (u8, i16),
    pub b: (u8, i16),
    pub goals: (u8, u8),
    pub penalties: bool,
    pub extra_time: bool,
}

/// The finals of the competition at `list` (0 to 3) kept so far, the
/// newest first, as the page adds them at its head.
pub fn international_finals(records: &Records, list: usize) -> Vec<InternationalFinal> {
    let Some(&at) = INTERNATIONAL_FINALS.get(list) else { return Vec::new() };
    let Some(b) = records.block(LISTS).and_then(|b| b.get(at..at + FINALS_KEPT * 0x10)) else {
        return Vec::new();
    };
    let word = |e: &[u8], k: usize| i16::from_le_bytes([e[k], e[k + 1]]);
    (0..FINALS_KEPT)
        .rev()
        .map(|k| &b[k * 0x10..(k + 1) * 0x10])
        .filter(|e| word(e, 0) != 0)
        .map(|e| InternationalFinal {
            year: word(e, 0),
            a: (e[2], word(e, 4)),
            b: (e[6], word(e, 8)),
            goals: (e[0xa], e[0xb]),
            penalties: e[0xe] & 0x40 != 0,
            extra_time: e[0xe] & 0x80 != 0,
        })
        .collect()
}

/// A season's top scorer or a best tally: his names in the pool, his
/// club's number in the country, his goals and the season's year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    pub names: [u16; 2],
    pub team: i16,
    pub goals: i16,
    pub year: i16,
}

/// The lists block's ten-byte tallies of a country (`DAT_00b19790`, 600
/// bytes a country by its slot: twenty seasons of up to three top scorers,
/// written at the season's end by `FUN_0071cd6f`; `DAT_00b1797c`, 100
/// bytes a slot: the ten best tallies of a season).
pub(crate) const KINGS: (usize, usize) = (0xe0d8, 600);
pub(crate) const TALLIES: (usize, usize) = (0xc2c4, 100);
const KING_SEASON: usize = 0x1e;
const KINGS_PER_SEASON: usize = 3;

fn tally(e: &[u8]) -> Tally {
    let word = |k: usize| i16::from_le_bytes([e[k], e[k + 1]]);
    Tally { names: [word(0) as u16, word(2) as u16], team: word(4), goals: word(6), year: word(8) }
}

fn country_list(records: &Records, country: u16, (at, per_slot): (usize, usize)) -> Option<&[u8]> {
    let from = at + usize::from(records.countries.slot(country.into())) * per_slot;
    records.block(LISTS).and_then(|b| b.get(from..from + per_slot))
}

/// The Torschützenkönige: the seasons from the newest down to the second
/// kept — the oldest is never shown —, up to three tied top scorers each.
pub fn top_scorers(records: &Records, country: u16) -> Vec<Tally> {
    let Some(b) = country_list(records, country, KINGS) else { return Vec::new() };
    (1..b.len() / KING_SEASON)
        .rev()
        .flat_map(|s| (0..KINGS_PER_SEASON).map(move |k| s * KING_SEASON + k * 10))
        .map(|at| tally(&b[at..at + 10]))
        .filter(|t| t.year != 0)
        .collect()
}

/// The Torrekorde: the ten best tallies, best first.
pub fn best_tallies(records: &Records, country: u16) -> Vec<Tally> {
    let Some(b) = country_list(records, country, TALLIES) else { return Vec::new() };
    (0..10).map(|k| tally(&b[k * 10..k * 10 + 10])).filter(|t| t.year != 0).collect()
}

/// The Rekordnationalspieler of a country (`DAT_00b1af00`, 200 bytes a
/// slot): twenty entries of a player's id, his names, his caps and
/// whether he still plays; those with an id.
const CAPS: (usize, usize) = (0xf848, 200);

pub fn most_capped(records: &Records, country: u16) -> Vec<([u16; 2], u8, bool)> {
    let Some(b) = country_list(records, country, CAPS) else { return Vec::new() };
    let word = |k: usize| u16::from_le_bytes([b[k], b[k + 1]]);
    (0..20)
        .map(|k| k * 10)
        .filter(|&at| word(at) != 0)
        .map(|at| ([word(at + 2), word(at + 4)], b[at + 8], b[at + 9] != 0))
        .collect()
}

/// The Historisches' Nat. Meister (`FUN_004629fe`) and Nat. Pokalsieger
/// (`FUN_00463213`), Europameister and Weltmeister (`FUN_0046445e`,
/// `FUN_004647b4`), their top scorers (`FUN_00464b0a`, `FUN_00464d01`),
/// Trainer des Jahres, Spieler des Jahres and Fußballer Europas
/// (`FUN_00464ef8`, `FUN_00465122`, `FUN_0046534c`) and the Erfolgreichste
/// Trainer (`FUN_00465abb`).
pub const CHAMPIONS_PAGE: i16 = 0x1f;
pub const CUP_WINNERS_PAGE: i16 = 0x20;
pub const EUROS_PAGE: i16 = 0x29;
pub const WORLD_CUPS_PAGE: i16 = 0x2a;
pub const EURO_SCORERS_PAGE: i16 = 0x2b;
pub const WORLD_CUP_SCORERS_PAGE: i16 = 0x2c;
pub const TRAINER_AWARD_PAGE: i16 = 0x2d;
pub const PLAYER_AWARD_PAGE: i16 = 0x2e;
pub const EUROPE_AWARD_PAGE: i16 = 0x2f;
pub const SUCCESSFUL_TRAINERS_PAGE: i16 = 0x32;

/// A country's champions (`DAT_00b181b0`, 0xf0 bytes a slot; written by
/// `FUN_0071d54b`): twenty entries of 0xc bytes — the year, the club's
/// country and number, its points and goals —, the newest last.
pub(crate) const CHAMPIONS: (usize, usize) = (0xcaf8, 0xf0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Champion {
    pub year: i16,
    pub club: (u8, i16),
    pub points: i16,
    pub goals_for: i16,
    pub goals_against: i16,
}

/// The kept champions, the newest first: as many as name a club, counted
/// back from the last entry.
pub fn champions(records: &Records, country: u16) -> Vec<Champion> {
    let Some(b) = country_list(records, country, CHAMPIONS) else { return Vec::new() };
    let entry = |k: usize| &b[k * 0xc..(k + 1) * 0xc];
    let word = |e: &[u8], at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
    let count = (0..20).filter(|&k| entry(k)[2] != 0).count();
    (20 - count..20)
        .rev()
        .map(entry)
        .map(|e| Champion {
            year: word(e, 0),
            club: (e[2], word(e, 4)),
            points: word(e, 6),
            goals_for: word(e, 8),
            goals_against: word(e, 0xa),
        })
        .collect()
}

/// A country's cup winners (`DAT_00b18b10`, 0x140 bytes a slot; written
/// by `FUN_006ced69`): twenty finals of the year and the pairing, the
/// newest first, as many as name a club counted back from the last.
pub(crate) const CUP_WINNERS: (usize, usize) = (0xd458, 0x140);

pub fn cup_winners(records: &Records, country: u16) -> Vec<(i16, CupPairing)> {
    let Some(b) = country_list(records, country, CUP_WINNERS) else { return Vec::new() };
    let entry = |k: usize| &b[k * 0x10..(k + 1) * 0x10];
    let count = (0..20).filter(|&k| entry(k)[2] != 0).count();
    (20 - count..20)
        .rev()
        .map(entry)
        .map(|e| (i16::from_le_bytes([e[0], e[1]]), pairing(&e[2..])))
        .collect()
}

/// The European championships' and the world cups' records (`DAT_00b1e832`
/// and `DAT_00b1e650` in the lists block; written by `FUN_0067d229`): a
/// count, then twenty of 0x18 bytes — the year, the host, the final's
/// pairing and the top scorer's names, nation and goals.
pub(crate) const EUROS: usize = 0x1317a;
pub(crate) const WORLD_CUPS: usize = 0x12f98;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tournament {
    pub year: i16,
    pub host: i16,
    pub final_: CupPairing,
    pub scorer: [u16; 2],
    pub scorer_nation: u8,
    pub scorer_goals: u8,
}

/// The tournaments kept, the newest first.
pub fn tournaments(records: &Records, world: bool) -> Vec<Tournament> {
    let at = if world { WORLD_CUPS } else { EUROS };
    let Some(b) = records.block(LISTS).and_then(|b| b.get(at..at + 2 + 20 * 0x18)) else {
        return Vec::new();
    };
    let word = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    let count = usize::try_from(word(0)).unwrap_or(0).min(20);
    (0..count)
        .rev()
        .map(|k| 2 + k * 0x18)
        .map(|e| Tournament {
            year: word(e),
            host: word(e + 2),
            final_: pairing(&b[e + 4..e + 0x12]),
            scorer: [word(e + 0x12) as u16, word(e + 0x14) as u16],
            scorer_nation: b[e + 0x16],
            scorer_goals: b[e + 0x17],
        })
        .collect()
}

/// An award of a season: the year, the name as stored, the club by
/// country and number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Award {
    pub year: i16,
    pub name: String,
    pub club: (u8, i16),
}

/// The awards kept (`FUN_00748880`, `FUN_007488d4` a country by its slot
/// at 0x2d2 bytes in the blocks `0x1c45838` and `0x1c449f8`;
/// `FUN_00748928` one list in `0x1c44700`): a count, then twenty of 0x24
/// bytes, the newest first. `kind` 0 the trainer, 1 the player of the
/// year, 2 Europe's footballer; a country not played has none.
pub fn awards(records: &Records, kind: usize, country: u16) -> Vec<Award> {
    let (block, at) = match kind {
        0 | 1 => {
            let globals = &records.globals;
            let more = usize::try_from(globals.more_count()).unwrap_or(0);
            let played = globals.main_country() == country as i16
                || globals.more_countries().iter().take(more).any(|&c| c == country as i16);
            if !played {
                return Vec::new();
            }
            let slot = usize::from(records.countries.slot(country.into()));
            (if kind == 0 { "0x1c45838" } else { "0x1c449f8" }, slot * 0x2d2)
        }
        _ => ("0x1c44700", 0),
    };
    let Some(b) = records.block(block).and_then(|b| b.get(at..at + 2 + 20 * 0x24)) else {
        return Vec::new();
    };
    let word = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    let count = usize::try_from(word(0)).unwrap_or(0).min(20);
    (0..count)
        .rev()
        .map(|k| 2 + k * 0x24)
        .map(|e| Award {
            year: word(e),
            name: crate::records::text(&b[e + 2..], 30),
            club: (b[e + 0x20], word(e + 0x22)),
        })
        .collect()
}

/// The most successful trainers of a country (`FUN_0072134f`: the block
/// `0xaf7450[slot]`), twenty of 0x2a bytes: a person's id or a manager's
/// number negated, the name, the titles, cups, European cups, promotions
/// and the others; those with an id, in the kept order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuccessfulTrainer {
    pub name: String,
    pub titles: i16,
    pub cups: i16,
    pub european: i16,
    pub promotions: i16,
    pub others: i16,
}

pub fn successful_trainers(records: &Records, country: u16) -> Vec<SuccessfulTrainer> {
    let slot = records.countries.slot(country.into());
    let Some(b) = records.block(&format!("0xaf7450[{slot}]")) else { return Vec::new() };
    let word = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    (0..20)
        .map(|k| k * 0x2a)
        .filter(|&e| e + 0x2a <= b.len() && word(e) != 0)
        .map(|e| SuccessfulTrainer {
            name: crate::records::text(&b[e + 2..], 30),
            titles: word(e + 0x20),
            cups: word(e + 0x22),
            european: word(e + 0x24),
            promotions: word(e + 0x26),
            others: word(e + 0x28),
        })
        .collect()
}

/// The Historisches' Beste Mannschaft (`FUN_004665dd`).
pub const BEST_TEAMS_PAGE: i16 = 0x38;

/// Each completed season's strongest squad (`FUN_007215e7`: the object
/// `0xb07ff0`'s data, twenty of ten bytes — the season's year, the
/// club by country and number, its squad's strength summed and how many;
/// `FUN_00726660` at the season's end), the oldest first: as many as
/// seasons have ended since the game began, nineteen at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BestTeam {
    pub year: i16,
    pub club: (u8, i16),
    pub strength: i16,
    pub squad: i16,
}

pub fn best_teams(records: &Records) -> Vec<BestTeam> {
    let Some(b) = records.block("0xb07ff0").and_then(|b| b.get(..200)) else {
        return Vec::new();
    };
    let globals = &records.globals;
    let ended = (i32::from(globals.start_year()) - i32::from(globals.year())).clamp(0, 19) as usize;
    let word = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    (0..ended)
        .map(|k| k * 10)
        .map(|e| BestTeam { year: word(e), club: (b[e + 2], word(e + 4)), strength: word(e + 6), squad: word(e + 8) })
        .collect()
}

/// The Historisches at the statistics department's higher levels:
/// Herbstmeister (`FUN_00462d17`), Rekordmeister (`FUN_004624fc`),
/// Rekordaufsteiger and Rekordabsteiger (`FUN_00465f1a`, `FUN_00466266`),
/// Meiste Aufstiege and Meiste Abstiege (`FUN_00466c6f`, `FUN_00466e72`).
pub const AUTUMN_CHAMPIONS_PAGE: i16 = 0x25;
pub const RECORD_CHAMPIONS_PAGE: i16 = 0x26;
pub const RECORD_PROMOTED_PAGE: i16 = 0x34;
pub const RECORD_RELEGATED_PAGE: i16 = 0x35;
pub const MOST_PROMOTIONS_PAGE: i16 = 0x3a;
pub const MOST_RELEGATIONS_PAGE: i16 = 0x3b;

/// The half-season leaders (`DAT_00b18660`, 0xf0 a slot; `FUN_0071d686`
/// at the half-season's turn) laid like the champions.
pub(crate) const AUTUMN: (usize, usize) = (0xcfa8, 0xf0);

fn champion_entries(records: &Records, country: u16, list: (usize, usize)) -> Vec<Champion> {
    let Some(b) = country_list(records, country, list) else { return Vec::new() };
    let word = |e: &[u8], at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
    (0..20)
        .map(|k| &b[k * 0xc..(k + 1) * 0xc])
        .map(|e| Champion {
            year: word(e, 0),
            club: (e[2], word(e, 4)),
            points: word(e, 6),
            goals_for: word(e, 8),
            goals_against: word(e, 0xa),
        })
        .collect()
}

/// The Herbstmeister, the newest first, and the share of them that went
/// on to be champions: an entry counts where the champions' list holds
/// the same club for its year at the same place or the next.
pub fn autumn_champions(records: &Records, country: u16) -> (Vec<Champion>, Option<f64>) {
    let h = champion_entries(records, country, AUTUMN);
    let m = champion_entries(records, country, CHAMPIONS);
    if h.is_empty() || m.is_empty() {
        return (Vec::new(), None);
    }
    let (mut n, mut hits) = (0, 0);
    for i in (0..20).filter(|&i| h[i].club.0 != 0) {
        n += 1;
        if h[i].year == m[i].year {
            hits += i32::from(h[i].club == m[i].club);
        } else if i < 19 && h[i].year == m[i + 1].year {
            hits += i32::from(h[i].club == m[i + 1].club);
        }
    }
    let rows = h.into_iter().rev().filter(|c| c.club.0 != 0).collect();
    (rows, (n > 0).then(|| f64::from(hits) * 100.0 / f64::from(n)))
}

/// The record champions (three i16 arrays by team number, 0xd8 bytes a
/// slot: titles `DAT_00b1b860`, cups `DAT_00b1bc98`, European cups
/// `DAT_00b1c0d0`): the country's clubs sorted as the page's exchange
/// sort leaves them — more titles, then cups, then European cups first,
/// full ties never swapped, the loop not stable —, those with a title,
/// a hundred at most.
pub(crate) const TITLES: [usize; 3] = [0x101a8, 0x105e0, 0x10a18];
pub(crate) const TITLES_SLOT: usize = 0xd8;

pub fn record_champions(records: &Records, country: u16) -> Vec<(i16, [i16; 3])> {
    let n = usize::try_from(records.countries.team_count(country.into())).unwrap_or(0).min(TITLES_SLOT / 2);
    let lists: Vec<&[u8]> =
        TITLES.iter().filter_map(|&at| country_list(records, country, (at, TITLES_SLOT))).collect();
    if lists.len() < 3 {
        return Vec::new();
    }
    let value = |t: usize| -> [i16; 3] {
        std::array::from_fn(|k| i16::from_le_bytes([lists[k][2 * t], lists[k][2 * t + 1]]))
    };
    let mut p: Vec<usize> = (0..n).collect();
    for i in 0..n {
        for j in 0..i {
            let (a, b) = (value(p[i]), value(p[j]));
            if a > b {
                p.swap(i, j);
            }
        }
    }
    let count = (0..n).filter(|&t| value(t)[0] > 0).count().min(100);
    p.into_iter().take(count).map(|t| (t as i16, value(t))).collect()
}

/// The promotions and relegations each club had (`FUN_0072144b`: the
/// object `0xb06cd8`, four i16 a team — the total and by the league
/// left —; `FUN_00721518`: `0xb07558`, five), the main country's 108
/// entries from the start, sorted by the total as the page's exchange
/// sort leaves them, those with any.
pub fn record_moves(records: &Records, relegations: bool) -> Vec<(i16, Vec<i16>)> {
    let (block, width) = if relegations { ("0xb07558", 5) } else { ("0xb06cd8", 4) };
    let Some(b) = records.block(block) else { return Vec::new() };
    let entry = |t: usize| -> Vec<i16> {
        (0..width)
            .map(|k| {
                let at = (t * width + k) * 2;
                b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
            })
            .collect()
    };
    const TEAMS: usize = 108;
    let mut p: Vec<usize> = (0..TEAMS).collect();
    for i in 0..TEAMS - 1 {
        for j in i + 1..TEAMS {
            if entry(p[i])[0] < entry(p[j])[0] {
                p.swap(i, j);
            }
        }
    }
    p.into_iter().map(|t| (t as i16, entry(t))).filter(|(_, e)| e[0] != 0).collect()
}

/// The players promoted or relegated most often with the main country's
/// clubs (`FUN_00721647`: the object `0xb06bb4`; `FUN_007216a7`:
/// `0xb06a90`): twenty of 0xc bytes — the player's id, his names, his
/// club by country and number, how often —, those with an id.
pub fn most_moves(records: &Records, relegations: bool) -> Vec<([u16; 2], (u8, i16), i16)> {
    let block = if relegations { "0xb06a90" } else { "0xb06bb4" };
    let Some(b) = records.block(block).and_then(|b| b.get(..20 * 0xc)) else { return Vec::new() };
    let word = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    (0..20)
        .map(|k| k * 0xc)
        .filter(|&e| word(e) != 0)
        .map(|e| ([word(e + 2) as u16, word(e + 4) as u16], (b[e + 6], word(e + 8)), word(e + 0xa)))
        .collect()
}

/// A player of a country's all-time lists, kept for its first league
/// (`FUN_005dbf39`, `FUN_005db9b7`): his names in the pool, whether he
/// still plays in the country, his club's number there, and the list's
/// figures — goals, the third column and games for the scorers, games,
/// cup games and caps for the appearances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AllTime {
    pub names: [u16; 2],
    pub active: bool,
    pub team: u8,
    pub figures: [i16; 3],
}

/// The Ewige Torjägerliste (`FUN_0045f3c0`, `DAT_00b17b70` in the lists
/// block, 0x140 a country by its slot) and the Ewige Einsätze
/// (`FUN_0045f0d4`, `DAT_00b1a988`, 0x118 a slot): twenty entries each,
/// those with a first figure.
pub(crate) const COUNTRY_SCORERS: (usize, usize, usize) = (0xc4b8, 0x140, 0x10);
const COUNTRY_GAMES: (usize, usize, usize) = (0xf2d0, 0x118, 0xe);
pub(crate) const COUNTRY_ENTRIES: usize = 20;

pub fn all_time_scorers_of(records: &Records, country: u16) -> Vec<AllTime> {
    all_time(records, country, COUNTRY_SCORERS, |e, word| AllTime {
        names: [word(0) as u16, word(2) as u16],
        active: e[8] != 0,
        team: e[9],
        figures: [word(0xa), word(0xc), word(0xe)],
    })
}

pub fn all_time_games_of(records: &Records, country: u16) -> Vec<AllTime> {
    all_time(records, country, COUNTRY_GAMES, |e, word| AllTime {
        names: [word(0) as u16, word(2) as u16],
        active: e[8] != 0,
        team: e[9],
        figures: [word(0xa), i16::from(e[0xc]), i16::from(e[0xd])],
    })
}

fn all_time(
    records: &Records,
    country: u16,
    (at, per_slot, entry): (usize, usize, usize),
    read: impl Fn(&[u8], &dyn Fn(usize) -> i16) -> AllTime,
) -> Vec<AllTime> {
    let from = at + usize::from(records.countries.slot(country.into())) * per_slot;
    let Some(b) = records.block(LISTS).and_then(|b| b.get(from..from + per_slot)) else {
        return Vec::new();
    };
    (0..COUNTRY_ENTRIES)
        .map(|i| &b[i * entry..(i + 1) * entry])
        .map(|e| read(e, &|at| i16::from_le_bytes([e[at], e[at + 1]])))
        .filter(|a| a.figures[0] != 0)
        .collect()
}

/// A club's column of the Mannschaftsvergleich (`FUN_00450c3f`), over
/// its squad: its mean age in tenths, the young (under 22) and the old
/// (over 32), the first-league appearances (`FUN_00704bfb` over the
/// leagues 0, 4, 5, 6 and 7), the foreigners (`FUN_00676e4c`), the
/// home-grown (`FUN_0070583d`), the mean condition and freshness
/// (`FUN_00457e00`, `FUN_006ff649`) and the mean form in tenths
/// (`FUN_006ff037`); for the keepers, the defence, the midfield and the
/// attack by the main position (`FUN_00677c44`, `FUN_00677c5f`,
/// `FUN_00677ca7`) and for all how many, their D-Form's mean
/// (`FUN_006ff257`; for all the form's instead) and their league goals.
/// The means are whole numbers before the tenths.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub age: i32,
    pub young: i32,
    pub old: i32,
    pub appearances: i32,
    pub foreigners: i32,
    pub home_grown: i32,
    pub condition: i32,
    pub freshness: i32,
    pub form: i32,
    pub lines: [(i32, i32, i32); 5],
}

const FIRST_LEAGUES: [usize; 5] = [0, 4, 5, 6, 7];
const HOME_GROWN: u8 = 0x10;

pub fn comparison(records: &Records, team: &Team, today: NaiveDate) -> Comparison {
    let players: Vec<&Player> =
        team.players().iter().filter_map(|&id| records.player(id)).collect();
    let n = players.len() as i32;
    let mean = |sum: i32, count: i32| if count > 0 { sum / count } else { 0 };
    let mut c = Comparison::default();
    let mut sums = [0; 5];
    let (mut ages, mut forms) = (0, 0);
    for p in &players {
        let age = age_on(p, today);
        ages += age * 10;
        c.young += i32::from(age < 22);
        c.old += i32::from(age > 32);
        let apps = p.career_appearances();
        c.appearances += FIRST_LEAGUES.iter().map(|&k| i32::from(apps[k])).sum::<i32>();
        c.foreigners += i32::from(foreign(p.nation(), team.country().into()));
        c.home_grown += i32::from(p.manner() & HOME_GROWN != 0);
        let fitness = crate::load::fitness(p);
        c.condition += crate::lineup::condition(fitness);
        c.freshness += crate::lineup::freshness(fitness);
        forms += form_today(p) * 10;
        let line = match p.positions()[0] {
            1 => 0,
            2..=5 => 1,
            6..=9 => 2,
            _ => 3,
        };
        let goals = i32::from(p.goals()[0]);
        c.lines[line].0 += 1;
        sums[line] += d_form(p);
        c.lines[line].2 += goals;
        c.lines[4].2 += goals;
    }
    c.age = mean(ages, n);
    c.condition = mean(c.condition, n);
    c.freshness = mean(c.freshness, n);
    c.form = mean(forms, n);
    for (line, sum) in c.lines.iter_mut().zip(sums).take(4) {
        line.1 = mean(sum, line.0);
    }
    c.lines[4].0 = n;
    c.lines[4].1 = c.form;
    c
}

/// Whether a nation is foreign to a country (`FUN_00676e4c`): another,
/// the Britons counting as one where the country is one of theirs.
fn foreign(nation: u8, country: u16) -> bool {
    if BRITISH.iter().any(|&b| u16::from(b) == country) {
        !BRITISH.contains(&nation)
    } else {
        u16::from(nation) != country
    }
}

/// The league's best player at each position (`FUN_00455aaf` by
/// `FUN_00642bad`: 0x8c bytes at `DAT_00b0b01c` by the league's list
/// index), as `FUN_007256af` found them: his id, names, strength in
/// tenths, club and age; a place no one held stays empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Star {
    pub id: u16,
    pub names: [u16; 2],
    pub strength: i16,
    pub club: (u8, i16),
    pub age: i16,
}

const STARS: u32 = 0xb0affc;
pub const STAR_PLACES: usize = 10;

pub fn league_stars(records: &Records, country: u16, level: u8) -> [Star; STAR_PLACES] {
    let mut stars = [Star::default(); STAR_PLACES];
    let Some(index) = league_of(records, country, level) else { return stars };
    let Some(b) = records.block(&format!("{STARS:#x}[{index}]")) else { return stars };
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    for (p, star) in stars.iter_mut().enumerate() {
        let at = 14 * p;
        *star = Star {
            id: word(at) as u16,
            names: [word(at + 2) as u16, word(at + 4) as u16],
            strength: word(at + 6),
            club: (b.get(at + 8).copied().unwrap_or(0), word(at + 0xa)),
            age: word(at + 0xc),
        };
    }
    stars
}

/// A country's Elf des Jahres so far (`FUN_004523ce` by `FUN_0064214b`:
/// 0x2c bytes at `DAT_00a2e0f8` by the country's slot): as the day's,
/// and how often each made the day's eleven.
pub(crate) const YEAR_ELEVEN: u32 = 0xa2e0d8;

pub fn year_eleven(records: &Records, country: u16) -> [(u16, u8, u8); 11] {
    let mut eleven = [(0, 0, 0); 11];
    let from = usize::from(records.countries.slot(country.into())) * DAY_ELEVEN_LEAGUE;
    let b = records.block(&format!("{YEAR_ELEVEN:#x}")).and_then(|b| b.get(from..from + 0x2c));
    if let Some(b) = b {
        for (i, place) in eleven.iter_mut().enumerate() {
            *place = (u16::from_le_bytes([b[2 * i], b[2 * i + 1]]), b[0x16 + i], b[0x21 + i]);
        }
    }
    eleven
}

/// A referee of a country's list (`FUN_0072172c`: forty entries of 0x24
/// in the save's block of the country's slot, `DAT_00b08384`): his id,
/// name, matches and his mean grade in twentieths, which the game keeps
/// sorted from the worst down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Referee {
    pub id: i16,
    pub name: String,
    pub matches: i16,
    pub grade: i16,
}

pub fn referees(records: &Records, country: u16) -> Vec<Referee> {
    const LIST: u32 = 0xb08364;
    const ENTRY: usize = 0x24;
    const ENTRIES: usize = 40;
    const NAME: usize = 30;
    let slot = records.countries.slot(country.into());
    let Some(b) = records.block(&format!("{LIST:#x}[{slot}]")) else { return Vec::new() };
    (0..ENTRIES)
        .filter_map(|k| b.get(k * ENTRY..(k + 1) * ENTRY))
        .map(|e| {
            let word = |at: usize| i16::from_le_bytes([e[at], e[at + 1]]);
            let name = &e[2..2 + NAME];
            let end = name.iter().position(|&c| c == 0).unwrap_or(NAME);
            Referee {
                id: word(0),
                name: a3_files::sav::cp1252(&name[..end]),
                matches: word(0x20),
                grade: word(0x22),
            }
        })
        .collect()
}

/// The Liga category's first two pages: the Torjägerliste and the
/// Scorer, under the single header texts 0xa99 and 0xa9b; behind them
/// the Vorlagen, the Freistoßschützen and the Elfmeterschützen, under
/// 0xa9a, 0xa9d and 0xa9e (`FUN_0044a02e`, `FUN_0044ab7a`,
/// `FUN_0044af3b`).
pub const TOR_PAGE: i16 = 0;
pub const SCORER_PAGE: i16 = 1;
pub const VORLAGEN_PAGE: i16 = 2;
pub const FREISTOSS_PAGE: i16 = 3;
pub const ELFMETER_PAGE: i16 = 4;
/// The Elfmeterkiller and the Eigentore, under 0xa9f and 0xa9c
/// (`FUN_0044b2fc`, `FUN_0044a810`); the Fairneß and the
/// Chancenverwertung between them list clubs instead, under 0xaa1 and
/// 0xaa2 (`FUN_0044bb6d`, `FUN_0044c08e`).
pub const KILLER_PAGE: i16 = 5;
/// The Treter under 0xaa0 (`FUN_0044b6e0`), shown from the second
/// department on.
pub const TRETER_PAGE: i16 = 9;
/// The Schirilieblinge under 0xb6f (`FUN_0044c57e`), from the second
/// department on.
pub const REFEREE_PAGE: i16 = 0xa;
pub const FAIRNESS_PAGE: i16 = 6;
pub const CHANCEN_PAGE: i16 = 7;
pub const EIGENTORE_PAGE: i16 = 8;

/// One player of the Liga lists: the name pool's ids of the name as the
/// list holds it, his club's number, with the figures the page shows in
/// its columns' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LigaRow {
    /// His first and last name's ids in the pool.
    pub first: u16,
    pub last: u16,
    /// The club's number in its country.
    pub team: i16,
    pub values: [u16; 6],
}

/// The block holding this season's player lists (`DAT_00b0b6b8`): the
/// game keeps one list per league as the cycle plays and the archive
/// draws just that — `FUN_00721dce` copies a league's list out, and the
/// sorting itself, done by a threaded engine, belongs to the live game
/// updating the lists match by match, never to the page. A top scorer's
/// entry of 0x10 at `DAT_00b0b6f4` holds his id, his names, a flag, his
/// club's number, his goals, a counter the page never shows, and the
/// columns' free kicks, penalties, headers, goals from distance and cup
/// goals; a scorer's entry of 0xc at `DAT_00b0fd46` holds his names, his
/// club's number and the columns' point, goals, matchdays he scored and
/// assisted on and his assists. A row is drawn once its first column
/// stands above 0.
pub(crate) const LISTS: &str = "0xb0b6b8";
pub(crate) const TOR_LIST: usize = 0x3c;
pub(crate) const TOR_LEAGUE: usize = 0x640;
const SCORER_LIST: usize = 0x468e;
const SCORER_LEAGUE: usize = 0xf0;

/// The lists the new season's first init clears (`FUN_0065e659`), by
/// address and length: the top scorers and the other player lists, the
/// scorers' points, the fair-play tables, the Elf des Tages and the
/// referees' favourites — every table of the block from `DAT_00b0b6f4` up
/// to the all-time tables at `DAT_00b131c4`, and the referees' at
/// `DAT_00b1e290`.
const SEASON_CLEARS: [(usize, usize); 11] = [
    (0xb0b6f4, 16000),
    (0xb0f574, 2000),
    (0xb106a4, 0x640),
    (0xb10ce4, 2000),
    (0xb114b4, 2000),
    (0xb11c84, 2000),
    (0xb0fd44, 0x960),
    (0xb12454, 1000),
    (0xb1283c, 2000),
    (0xb1300c, 0x1b8),
    (0xb1e290, 0x3c0),
];
pub(crate) const LISTS_AT: usize = 0xb0b6b8;

/// The new season's lists (`FUN_0065e659`): every table of the season
/// cleared, then the fair-play and the referees' tables seeded with each
/// league's clubs in table order (`FUN_0065ebe9`) — the main country's
/// leagues by level, a more country's first league behind them — a club
/// by the low byte of its number, its counts at nought. Beside it the
/// thirty numbers of the season's luck are drawn anew, each below 30.
pub fn open_lists(records: &mut Records, random: &mut Random) {
    let globals = &records.globals;
    let main = globals.main_country();
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let mut seeds: Vec<(usize, Vec<i16>)> = Vec::new();
    if let Ok(country) = u16::try_from(main) {
        for level in 0..records.countries.leagues(usize::from(country)).max(0) {
            let Some(league) = League::of(records, country, level as u8) else { continue };
            seeds.push((level as usize, (0..league.teams()).map(|i| league.team(i)).collect()));
        }
    }
    for &country in &globals.more_countries()[..more] {
        let Ok(country) = u16::try_from(country) else { continue };
        let (Some(slot), Some(league)) = (league_of(records, country, 0), League::of(records, country, 0)) else {
            continue;
        };
        seeds.push((slot, (0..league.teams()).map(|i| league.team(i)).collect()));
    }
    if let Some(block) = records.block_mut(LISTS) {
        for (at, len) in SEASON_CLEARS {
            if let Some(s) = block.get_mut(at - LISTS_AT..at - LISTS_AT + len) {
                s.fill(0);
            }
        }
        for (slot, teams) in seeds {
            for (k, team) in teams.into_iter().enumerate() {
                let fair = FAIR_LIST + slot * FAIR_LEAGUE + 4 * k;
                let referee = REFEREE_LIST + slot * REFEREE_LEAGUE + 4 * k;
                if let Some(b) = block.get_mut(fair) {
                    *b = team as u8;
                }
                if let Some(s) = block.get_mut(referee..referee + 2) {
                    s.copy_from_slice(&u16::from(team as u8).to_le_bytes());
                }
            }
        }
    }
    draw_luck(records, random);
}

/// The season's thirty luck numbers (`FUN_0065e659`'s loop at 0x65e835,
/// just before the lists are cleared): each drawn below 30.
pub(crate) fn draw_luck(records: &mut Records, random: &mut Random) {
    let values = std::array::from_fn(|_| random.below(LUCK_BELOW) as i16);
    records.luck.set_values(values);
}

/// The season's luck draws below this.
const LUCK_BELOW: u32 = 30;

/// Which league's list a page reads (`FUN_00677b07`): the main country's
/// by its level, and the more countries' first leagues, behind the main
/// country's six.
pub(crate) fn league_of(records: &Records, country: u16, level: u8) -> Option<usize> {
    let country = i16::try_from(country).ok()?;
    let globals = &records.globals;
    if globals.main_country() == country {
        return (level < 6).then_some(usize::from(level));
    }
    let more = usize::try_from(globals.more_count()).unwrap_or(0);
    (0..more)
        .find(|&k| globals.more_countries()[k] == country)
        .map(|k| k + 6)
}

/// The ten seasons gone by of each kept league (`0xb21adc` in the block
/// from `0xb1f860`, GEGNERINFO §9): a slot of 0x972 bytes a season, ten
/// slots a league, the oldest first. A slot holds its country, how many
/// teams, whether they met four times, its sort rule, the teams' numbers,
/// a penalty byte each, a mark per place and the results, a row of 0x60
/// bytes per home side, four bytes a game.
const ARCHIVE_BLOCK: &str = "0xb1f860";
const ARCHIVE_AT: usize = 0xb21adc - 0xb1f860;
const ARCHIVE_LEAGUE: usize = 0x5e74;
const ARCHIVE_SEASON: usize = 0x972;
pub const ARCHIVE_SEASONS: usize = 10;
const ARCHIVE_ROW: usize = 0x60;
/// The final places of a country's leagues in its country block
/// (`0x19f7fd0[slot]`, the object's +0x46 — the block holds it from its
/// +0x20 —, a row of 0x18 a level): the clubs' numbers by place.
const PLACES_AT: usize = 0x46 - 0x20;
const PLACES_ROW: usize = 0x18;

/// Every club's squad strength by season (`0xaf9660[slot]`, from +0x20):
/// 108 clubs of five entries of four bytes — the league's level, a naught,
/// the sum of the squad's strengths —, the newest last; and its table
/// place by season (`0xafc130[slot]`): twenty entries of four bytes — the
/// level, a naught, the place —, the newest last.
const STRENGTHS_AT: u32 = 0xaf9660;
const PLACES_BY_SEASON_AT: u32 = 0xafc130;
const HISTORY_CLUBS: usize = 0x6c;
const STRENGTH_ENTRY: usize = 0x14;
const PLACE_ENTRY: usize = 0x50;
/// The strongest squad of each season of the game (`0xb07ff0`, from +0x20):
/// twenty entries of ten bytes — the year, the country, the club, the sum
/// of strengths, the squad's size —; the year it last moved on at +0xbe.
const STRONGEST_AT: &str = "0xb07ff0";
const STRONGEST: usize = 10;
const STRONGEST_SEASONS: i32 = 20;
const STRONGEST_MOVED: usize = 0xbe;
/// The year the game began (`DAT_00b5cbcc`).
const FIRST_YEAR: usize = 0xb5cbcc;
/// A player's goals season by season (R+0x2a9): bit 7 that the season
/// counts, at most 63 goals; twenty seasons, then moving on.
const SEASON_GOALS: usize = 0x2a9;
const SEASON_GOALS_LEN: usize = 20;

/// The season's goals into his history (`FUN_007042ec` → `FUN_0070518c`):
/// his goals of every kind, at most 63, with the season's bit. A full
/// history moves on by a byte first — and the original then writes one
/// byte behind it, into the first of the strengths', as the replica does.
fn note_season_goals(p: &mut Player) {
    if p.career_count() <= 0 {
        return;
    }
    let goals = p.goal_kinds().iter().map(|&g| u16::from(g)).sum::<u16>().min(0x3f) as u8;
    let byte = |p: &Player, k: usize| p.get::<u8>(SEASON_GOALS + k);
    let mut k = (0..SEASON_GOALS_LEN).find(|&k| byte(p, k) == 0).unwrap_or(SEASON_GOALS_LEN);
    if k == SEASON_GOALS_LEN {
        for i in 0..SEASON_GOALS_LEN - 1 {
            let next = byte(p, i + 1);
            p.put::<u8>(SEASON_GOALS + i, next);
        }
        k = SEASON_GOALS_LEN;
    }
    p.put::<u8>(SEASON_GOALS + k, goals.wrapping_add(0x80));
}

/// The season's end keeps each played club's strength and place
/// (`FUN_007255a1`, per country `FUN_00725460`): both histories move on by
/// a season for all 108 clubs; then each club's squad strength (the sum of
/// its players' — every one with a career noting his season's goals) and
/// its table place go into the newest entries with its level, and the
/// strongest squad of the season so far into its record list.
pub fn archive_strengths(records: &mut Records) {
    let year = records.globals.start_year() as i16;
    let season = i32::from(year) - i32::from(records.globals.get::<i16>(FIRST_YEAR));
    for country in crate::opponent::played_nations(records) {
        let slot = records.countries.slot(usize::from(country));
        let strengths = format!("{STRENGTHS_AT:#x}[{slot}]");
        let places = format!("{PLACES_BY_SEASON_AT:#x}[{slot}]");
        if let Some(b) = records.block_mut(&strengths).filter(|b| b.len() >= HISTORY_CLUBS * STRENGTH_ENTRY) {
            for club in 0..HISTORY_CLUBS {
                let at = club * STRENGTH_ENTRY;
                b.copy_within(at + 4..at + STRENGTH_ENTRY, at);
            }
        }
        if let Some(b) = records.block_mut(&places).filter(|b| b.len() >= HISTORY_CLUBS * PLACE_ENTRY) {
            for club in 0..HISTORY_CLUBS {
                let at = club * PLACE_ENTRY;
                b.copy_within(at + 4..at + PLACE_ENTRY, at);
            }
        }
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            let Some(team) = records.team(country, number) else { continue };
            let (level, place, squad) = (team.level(), team.table_place(), team.players());
            let mut sum: i16 = 0;
            for &id in &squad {
                if let Some(p) = records.player_mut(id) {
                    sum = sum.wrapping_add(i16::from(p.strength()));
                    note_season_goals(p);
                }
            }
            let club = usize::from(number);
            if let Some(b) = records.block_mut(&strengths).filter(|b| club < HISTORY_CLUBS && b.len() >= HISTORY_CLUBS * STRENGTH_ENTRY) {
                let at = club * STRENGTH_ENTRY + 0x10;
                b[at] = level;
                b[at + 1] = 0;
                b[at + 2..at + 4].copy_from_slice(&sum.to_le_bytes());
            }
            if sum > 0 {
                note_strongest(records, season, year, (country as u8, number), sum, squad.len() as i16);
            }
            if let Some(b) = records.block_mut(&places).filter(|b| club < HISTORY_CLUBS && b.len() >= HISTORY_CLUBS * PLACE_ENTRY) {
                let at = club * PLACE_ENTRY + 0x4c;
                b[at] = level;
                b[at + 1] = 0;
                b[at + 2..at + 4].copy_from_slice(&u16::from(place).to_le_bytes());
            }
        }
    }
}

/// A squad into the season's strongest if it beats the one standing
/// (`FUN_00726660`); past twenty seasons the list moves on once a year.
fn note_strongest(records: &mut Records, season: i32, year: i16, club: (u8, u16), sum: i16, size: i16) {
    let Some(b) = records.block_mut(STRONGEST_AT).filter(|b| b.len() >= STRONGEST_MOVED + 2) else { return };
    let word = |b: &[u8], at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
    let mut k = season;
    if k >= STRONGEST_SEASONS {
        if word(b, STRONGEST_MOVED) != year {
            let n = STRONGEST_SEASONS as usize;
            b.copy_within(STRONGEST..n * STRONGEST, 0);
            // The original clears the sum one entry past the list.
            let past = n * STRONGEST + 6;
            if past + 2 <= b.len() {
                b[past..past + 2].fill(0);
            }
        }
        k = STRONGEST_SEASONS - 1;
    }
    let Ok(k) = usize::try_from(k) else { return };
    let at = k * STRONGEST;
    if word(b, at + 6) < sum {
        b[at..at + 2].copy_from_slice(&year.to_le_bytes());
        b[at + 2] = club.0;
        b[at + 4..at + 6].copy_from_slice(&club.1.to_le_bytes());
        b[at + 6..at + 8].copy_from_slice(&sum.to_le_bytes());
        b[at + 8..at + 10].copy_from_slice(&size.to_le_bytes());
    }
}

/// The first 268 teams the season's end walks (`FUN_006b2eed`).
const CLOSED_TEAMS: usize = 0x10c;
/// What it keeps of each: its table place as the last season's (+0x132
/// into +0x134); for a club in a league the sum of its home gates (+0x340,
/// the club object's +0xd84) and its count of home games (+0x260 into
/// +0x92e) — the new season's attendance plan divides them —, for one in
/// no league 500 and a hundred for each credit class below eight.
const LAST_PLACE: usize = 0x134;
pub(crate) const GATES_SUM: usize = 0x340;
pub(crate) const HOME_GAMES_KEPT: usize = 0x92e;

pub(crate) fn close_tables(records: &mut Records) {
    for team in records.teams.iter_mut().take(CLOSED_TEAMS) {
        team.put::<u8>(LAST_PLACE, team.table_place());
        if team.level() < 10 {
            let sum = team.gates().iter().fold(0i32, |s, &g| s.wrapping_add(g));
            team.put::<i32>(GATES_SUM, sum);
            team.put::<u16>(HOME_GAMES_KEPT, u16::from(team.home_games()));
        } else {
            team.put::<i32>(GATES_SUM, (8 - i32::from(team.credit_class())) * 100 + 500);
        }
    }
}

/// The season's end archives the played leagues' seasons (`FUN_006b3111`
/// from `FUN_006b2eed`: the main country's every league, a more
/// country's first): a league's ten kept seasons move on by one, the
/// oldest falling away, and the newest slot takes the closed season — its
/// country, its fields (how many clubs, whether they met four times, the
/// sort rule and the others the block keeps at +2, +8, +0xa, +0x14,
/// +0x1e and +0x20), each club's number and penalty byte, the marks of
/// its places and every result. The club bytes past the league's count
/// stay as the slot held them, as in the original. Beside it the
/// country's block keeps the season's final places, a club's number per
/// place (`FUN_007293ea`).
pub fn archive_leagues(records: &mut Records) {
    use crate::opponent::{LEAGUE_FIELDS, MARKS, RESULTS};
    close_tables(records);
    let globals = &records.globals;
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let mut leagues: Vec<(u16, u8)> = Vec::new();
    if let Ok(main) = u16::try_from(globals.main_country()) {
        leagues.extend((0..records.countries.leagues(usize::from(main)).max(0)).map(|l| (main, l as u8)));
    }
    leagues.extend(globals.more_countries()[..more].iter().filter_map(|&c| u16::try_from(c).ok()).map(|c| (c, 0)));
    for (country, level) in leagues {
        let (Some(index), Some(league)) = (league_of(records, country, level), League::of(records, country, level))
        else {
            continue;
        };
        let Some(source) = League::block_name(records, country, level)
            .and_then(|name| records.block(&name))
            .and_then(|b| b.get(LEAGUE_FIELDS..))
            .map(<[u8]>::to_vec)
        else {
            continue;
        };
        let word = |at: usize| source.get(at..at + 2).map_or([0; 2], |w| [w[0], w[1]]);
        let teams = usize::try_from(i16::from_le_bytes(word(0))).unwrap_or(0).min(24);
        let numbers: Vec<i16> = (0..teams).map(|k| i16::from_le_bytes(word(0x22 + 2 * k))).collect();
        // Each club's penalty byte (`FUN_0063e470`, team +0x12a).
        let penalties: Vec<u8> = numbers
            .iter()
            .map(|&n| {
                u16::try_from(n).ok().and_then(|n| records.team(country, n)).map_or(0, |t| t.get::<u8>(TEAM_FLAGS))
            })
            .collect();
        let places: Vec<u8> = table(records, &league, ALL).iter().map(|row| row.team as u8).collect();
        let slot = records.countries.slot(country.into());
        if let Some(block) = records.block_mut(&format!("0x19f7fd0[{slot}]")) {
            for (place, &team) in places.iter().enumerate() {
                if let Some(b) = block.get_mut(PLACES_AT + usize::from(level) * PLACES_ROW + place) {
                    *b = team;
                }
            }
        }
        let Some(archive) = records.block_mut(ARCHIVE_BLOCK) else { continue };
        let at = ARCHIVE_AT + index * ARCHIVE_LEAGUE;
        let newest = at + (ARCHIVE_SEASONS - 1) * ARCHIVE_SEASON;
        if archive.len() < newest + ARCHIVE_SEASON {
            continue;
        }
        archive.copy_within(at + ARCHIVE_SEASON..newest + ARCHIVE_SEASON, at);
        let s = &mut archive[newest..newest + ARCHIVE_SEASON];
        s[0..2].copy_from_slice(&(country as i16).to_le_bytes());
        for (to, from) in [(2, 0), (4, 0x1a), (6, 8), (8, 0xa), (0xa, 0x1e), (0xc, 0x20), (0xe, 2), (0x10, 0x14)] {
            s[to..to + 2].copy_from_slice(&word(from));
        }
        for k in 0..teams {
            s[0x12 + k] = numbers[k] as u8;
            s[0x2a + k] = penalties[k];
        }
        if let Some(marks) = source.get(MARKS..MARKS + 0x30) {
            s[0x42..0x72].copy_from_slice(marks);
        }
        if let Some(results) = source.get(RESULTS..RESULTS + 24 * ARCHIVE_ROW) {
            s[0x72..0x72 + 24 * ARCHIVE_ROW].copy_from_slice(results);
        }
    }
}

/// A game never played keeps its home goals at 0xff.
const UNPLAYED: u8 = 0xff;
/// A penalty byte's points docked, three each, and its bit for the
/// bottom of the table.
const DOCKED: u8 = 3;
const BOTTOM: u8 = 0x80;

/// A row of a season gone by (`FUN_0072af32`'s 0x14 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FinalRow {
    pub team: u8,
    pub penalty: u8,
    pub games: i16,
    pub points: i16,
    pub goals_for: i16,
    pub goals_against: i16,
}

/// A league's table of a season gone by, as the Historisches' Endtabelle
/// shows it (`FUN_0072b18a`, `FUN_0072af32`, `FUN_0072b9b9`): its country,
/// its rows in their order and the mark of each place. `slot` counts from
/// the oldest kept season; 9 is the last one played.
pub struct FinalTable {
    pub country: u16,
    pub rows: Vec<FinalRow>,
    pub marks: Vec<i16>,
    /// The teams in the archive's order, and each one's home games
    /// against every other in that order, the first meeting; none where
    /// it was never played.
    pub teams: Vec<u8>,
    pub games: Vec<Vec<Option<(u8, u8)>>>,
}

pub fn final_table(records: &Records, country: u16, level: u8, slot: usize) -> Option<FinalTable> {
    let league = league_of(records, country, level)?;
    if slot >= ARCHIVE_SEASONS {
        return None;
    }
    let at = ARCHIVE_AT + league * ARCHIVE_LEAGUE + slot * ARCHIVE_SEASON;
    let s = records.block(ARCHIVE_BLOCK)?.get(at..at + ARCHIVE_SEASON)?;
    let short = |at: usize| i16::from_le_bytes([s[at], s[at + 1]]);
    let n = usize::try_from(short(2)).ok().filter(|&n| n > 0 && n <= 24)?;
    let rounds = if s[4] != 0 { 2 } else { 1 };
    let mut rows: Vec<FinalRow> =
        (0..n).map(|i| FinalRow { team: s[0x12 + i], penalty: s[0x2a + i], ..FinalRow::default() }).collect();
    for i in 0..n {
        for j in (0..n).filter(|&j| j != i) {
            for round in 0..rounds {
                let at = 0x72 + i * ARCHIVE_ROW + (j + round * n) * 4;
                let (home, away) = (s[at], s[at + 1]);
                if home == UNPLAYED {
                    continue;
                }
                let (h, a) = (i16::from(home), i16::from(away));
                let (hp, ap) = match h.cmp(&a) {
                    std::cmp::Ordering::Greater => (3, 0),
                    std::cmp::Ordering::Equal => (1, 1),
                    std::cmp::Ordering::Less => (0, 3),
                };
                for (k, gf, ga, p) in [(i, h, a, hp), (j, a, h, ap)] {
                    let row = &mut rows[k];
                    row.games += 1;
                    row.goals_for += gf;
                    row.goals_against += ga;
                    row.points += p;
                }
            }
        }
    }
    for row in &mut rows {
        row.points -= 3 * i16::from(row.penalty & DOCKED);
    }
    // The bubble sort keeps equal rows in their order: the docked to the
    // bottom, then by points, then by the league's rule — goals scored
    // before the difference for rule 1, else the difference first —, the
    // more games first.
    let rule = short(0x10);
    let key = |r: &FinalRow| {
        let diff = r.goals_for - r.goals_against;
        let (first, second) = if rule == 1 { (r.goals_for, diff) } else { (diff, r.goals_for) };
        (r.penalty & BOTTOM == 0, r.points, first, second, r.games)
    };
    rows.sort_by(|a, b| key(b).cmp(&key(a)));
    let marks = (0..n).map(|i| short(0x42 + 2 * i)).collect();
    let teams = (0..n).map(|i| s[0x12 + i]).collect();
    let games = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| {
                    let at = 0x72 + i * ARCHIVE_ROW + j * 4;
                    (i != j && s[at] != UNPLAYED).then_some((s[at], s[at + 1]))
                })
                .collect()
        })
        .collect();
    Some(FinalTable { country: u16::try_from(short(0)).unwrap_or(country), rows, marks, teams, games })
}

/// A league's list in the block: its base, row and entry widths.
fn list_bytes(
    records: &Records,
    country: u16,
    level: u8,
    at: usize,
    row: usize,
    entry: usize,
    count: usize,
) -> Option<&[u8]> {
    let league = league_of(records, country, level)?;
    let from = at + league * row;
    records.block(LISTS)?.get(from..from + count * entry)
}

/// The league's top scorers this season (`FUN_00449bd6`): the saved
/// list's hundred entries; his goals, free kicks, penalties, headers,
/// goals from distance and cup goals stand in the columns.
pub fn torjaeger(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    let Some(b) = list_bytes(records, country, level, TOR_LIST, TOR_LEAGUE, 0x10, 100) else {
        return Vec::new();
    };
    (0..100)
        .filter_map(|i| {
            let e = &b[i * 0x10..i * 0x10 + 0x10];
            (e[8] != 0).then(|| LigaRow {
                first: u16::from_le_bytes([e[2], e[3]]),
                last: u16::from_le_bytes([e[4], e[5]]),
                team: i16::from(e[7]),
                values: [e[8], e[10], e[11], e[12], e[13], e[14]].map(u16::from),
            })
        })
        .collect()
}

/// Book one goal of a drawn match into the league's season list
/// (`FUN_00449bd6`): the scorer's entry — his id, his names' pool ids,
/// his club's number and his goal count — opens at the list's first free
/// slot when he has none, and the entries are held in descending goals.
/// A walked match leaves its figures on its men, and the lists weigh
/// those as the original does ([`crate::player_rankings`]).
pub fn book_goal(
    records: &mut Records,
    country: u16,
    level: u8,
    id: u16,
    first: u16,
    last: u16,
    team: u8,
) {
    let Some(league) = league_of(records, country, level) else {
        return;
    };
    let from = TOR_LIST + league * TOR_LEAGUE;
    let Some(block) = records.block_mut(LISTS) else {
        return;
    };
    let Some(entries) = block.get_mut(from..from + 100 * 0x10) else {
        return;
    };
    let at = |k: usize| k * 0x10;
    let mut k = (0..100).find(|&k| {
        u16::from_le_bytes([entries[at(k)], entries[at(k) + 1]]) == id
    });
    if k.is_none() {
        k = (0..100).find(|&k| u16::from_le_bytes([entries[at(k)], entries[at(k) + 1]]) == 0);
        if let Some(k) = k {
            entries[at(k)..at(k) + 2].copy_from_slice(&id.to_le_bytes());
            entries[at(k) + 2..at(k) + 4].copy_from_slice(&first.to_le_bytes());
            entries[at(k) + 4..at(k) + 6].copy_from_slice(&last.to_le_bytes());
            entries[at(k) + 7] = team;
        }
    }
    let Some(mut k) = k else { return };
    entries[at(k) + 8] = entries[at(k) + 8].saturating_add(1);
    while k > 0 && entries[at(k) + 8] > entries[at(k - 1) + 8] {
        for j in 0..0x10 {
            entries.swap(at(k - 1) + j, at(k) + j);
        }
        k -= 1;
    }
}

/// The three saved lists that share one shape (`DAT_00b0f576`,
/// `DAT_00b10ce6` and `DAT_00b114b6`, inside the same block): twenty
/// entries of 10 with the names' pool ids, the club's number, and from
/// the gate byte on the figures of their columns.
const SHORT_LISTS: [(usize, usize); 3] = [(0x3ebe, 200), (0x562e, 200), (0x5dfe, 200)];

/// One of those twenty-entry lists.
fn short_list(records: &Records, country: u16, level: u8, which: usize) -> Vec<LigaRow> {
    let (at, row) = SHORT_LISTS[which];
    let Some(b) = list_bytes(records, country, level, at, row, 10, 0x14) else {
        return Vec::new();
    };
    (0..0x14)
        .filter_map(|i| {
            let e = &b[i * 10..i * 10 + 10];
            (e[5] != 0).then(|| LigaRow {
                first: u16::from_le_bytes([e[0], e[1]]),
                last: u16::from_le_bytes([e[2], e[3]]),
                team: i16::from(e[4]),
                values: [e[5], e[6], e[7], e[8], e[9], 0].map(u16::from),
            })
        })
        .collect()
}

/// The league's assisters this season (`FUN_0044a02e`): his assists and
/// the matchdays on which they came.
pub fn vorlagen(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    short_list(records, country, level, 0)
}

/// The league's free-kick takers (`FUN_0044ab7a`): the ones they took,
/// the converted and the missed.
pub fn freistosse(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    short_list(records, country, level, 1)
}

/// The league's penalty takers (`FUN_0044af3b`): the ones they got, the
/// converted and the missed.
pub fn elfmeter(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    short_list(records, country, level, 2)
}

/// The Elfmeterkiller's list (`DAT_00b11c86`): twenty entries of 10 as
/// the short lists', drawn once one of the two figures stands — the
/// penalties he saved and those he let in.
pub fn elfmeterkiller(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    let Some(b) = list_bytes(records, country, level, 0x65ce, 200, 10, 0x14) else {
        return Vec::new();
    };
    (0..0x14)
        .filter_map(|i| {
            let e = &b[i * 10..i * 10 + 10];
            (e[5] != 0 || e[6] != 0).then(|| LigaRow {
                first: u16::from_le_bytes([e[0], e[1]]),
                last: u16::from_le_bytes([e[2], e[3]]),
                team: i16::from(e[4]),
                values: [e[5], e[6], 0, 0, 0, 0].map(u16::from),
            })
        })
        .collect()
}

/// The own goal scorers (`FUN_0044a810` from `DAT_00b106a4`): twenty
/// entries of 8 — the man's id, his names' pool ids, the club's number
/// and his own goals.
pub fn eigentore(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    let Some(b) = list_bytes(records, country, level, 0x4fec, 0xa0, 8, 0x14) else {
        return Vec::new();
    };
    (0..0x14)
        .filter_map(|i| {
            let e = &b[i * 8..i * 8 + 8];
            (e[7] != 0).then(|| LigaRow {
                first: u16::from_le_bytes([e[2], e[3]]),
                last: u16::from_le_bytes([e[4], e[5]]),
                team: i16::from(e[6]),
                values: [e[7], 0, 0, 0, 0, 0].map(u16::from),
            })
        })
        .collect()
}

/// A club of the Fairneß table: its number, its points and the red,
/// yellow-red and yellow cards they count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FairRow {
    pub team: i16,
    pub points: i16,
    pub cards: [u8; 3],
}

/// The Fairneß page's data: the clubs, the matchdays played to average
/// over, and the season's record for one match, a club and its points.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fairness {
    pub rows: Vec<FairRow>,
    pub played: i16,
    pub record: Option<(i16, i16)>,
}

/// The league's fair-play table in the same block (`DAT_00b12454`): a
/// hundred bytes a league, a club's number and its red, yellow-red and
/// yellow cards of the season in four bytes each, then the record's
/// club and points (+0x60, +0x62).
pub(crate) const FAIR_LIST: usize = 0x6d9c;
pub(crate) const FAIR_LEAGUE: usize = 100;
pub(crate) const FAIR_RECORD: usize = 0x60;

/// The Fairneß Mannschaft (`FUN_0044bb6d`): the first as many of the
/// list's clubs as the league has, in the order the game keeps them —
/// `FUN_00743b29` moves a club up past those with fewer points after
/// each match — each worth five points a red card, three a yellow-red
/// and one a yellow; the matchdays played come from the league
/// (`FUN_00692045`'s copy, its +0x1a); the record stands once its
/// points do.
pub fn fairness(records: &Records, country: u16, level: u8) -> Fairness {
    let Some(league) = League::of(records, country, level) else { return Fairness::default() };
    let Some(b) = list_bytes(records, country, level, FAIR_LIST, FAIR_LEAGUE, 1, FAIR_LEAGUE)
    else {
        return Fairness::default();
    };
    let rows = (0..league.teams().min(FAIR_RECORD / 4))
        .map(|i| {
            let e = &b[i * 4..i * 4 + 4];
            let points = u16::from(e[1]) * 5 + u16::from(e[2]) * 3 + u16::from(e[3]);
            FairRow { team: i16::from(e[0]), points: points as i16, cards: [e[1], e[2], e[3]] }
        })
        .collect();
    let at = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    let points = at(FAIR_RECORD + 2);
    let record = (points != 0).then(|| (at(FAIR_RECORD), points));
    Fairness { rows, played: league.played() as i16, record }
}

/// The Liga's club pages from Mannschaftsübersicht on, by their codes:
/// Mannschaftsübersicht under 0xaa3 (`FUN_0044c9c7`), Durchschnittsalter
/// under 0xdd9 (`FUN_0044cd71`), Ausländer under 0xe75 (`FUN_0044d117`).
pub const OVERVIEW_PAGE: i16 = 0xb;
pub const AGE_PAGE: i16 = 0xc;
pub const FOREIGN_PAGE: i16 = 0xe;
/// Eingesetzte Spieler under 0xe7b (`FUN_0044d508`), from the second
/// department on.
pub const USED_PAGE: i16 = 0xf;
/// Plätze über Saisonziel under 0x1288 (`FUN_0044e23b`); Erhaltene
/// Elfmeter under 0x1287 (`FUN_0044df6d`); Häufigste
/// Einwechsl. and Auswechsl. under 0x1285 and 0x1286 (`FUN_0044d9d1`,
/// `FUN_0044dc9f`).
pub const TARGET_PAGE: i16 = 0x10;
/// Häufigste Einw. and Ausw. Spieler under 0x1289 and 0x1292
/// (`FUN_0044e53f`, `FUN_0044e839`).
pub const PLAYERS_IN_PAGE: i16 = 0x11;
pub const PLAYERS_OUT_PAGE: i16 = 0x12;
pub const PENALTIES_PAGE: i16 = 0x13;
pub const SUBS_IN_PAGE: i16 = 0x1e;
pub const SUBS_OUT_PAGE: i16 = 0x1f;
/// Tore nach Einwechsl. under 0x1291 (`FUN_0044fa30`).
pub const SUB_GOALS_PAGE: i16 = 0x1a;
/// The third department's pages under 0x128a, 0x128c and 0x128f
/// (`FUN_0044eb33`, `FUN_0044ef11`, `FUN_0044f358`, `FUN_0044f79f`),
/// only from its third level on: Tagesform, Wann trafen die Clubs and
/// die Gegner, Wie oft zu null.
pub const FORM_PAGE: i16 = 0x16;
pub const CLUB_MINUTES_PAGE: i16 = 0x17;
pub const FOE_MINUTES_PAGE: i16 = 0x18;
pub const CLEAN_SHEETS_PAGE: i16 = 0x19;

/// A club's figures as `FUN_00642cd4` gathers them for the club pages,
/// an entry of 0x1c bytes each: its number, its strength in tenths (+2),
/// its squad, their mean age (a float at +8), how many are under 22 and
/// over 30 (+0xe, +0x10), the foreigners among them (+0x14), the other
/// nations they come from (+0x16), the players it fielded this season
/// (+0x18) and how many of them are still in its squad (+0x1a).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClubFigures {
    pub team: i16,
    pub strength: i16,
    pub players: i16,
    pub average_age: f32,
    pub under_22: i16,
    pub over_30: i16,
    pub foreigners: i16,
    pub nations: i16,
    pub fielded: i16,
    pub fielded_in_squad: i16,
}

/// The nations `FUN_00676e4c` takes as one: England, Wales, Scotland and
/// Northern Ireland.
const BRITISH: [u8; 4] = [0x10, 0x2d, 0x39, 0x49];
/// The nations the count of nations runs over (its array of 0x75).
const NATIONS: usize = 0x75;
/// The players each club fielded this season (`DAT_00a7598a`, read by
/// `FUN_006403d2`): fifty ids a club by its index among all, a 0 ending
/// them early. The save keeps the object from its +0x20 on, a stamp
/// (`DAT_00a75988`) and then the lists.
const FIELDED: &str = "0xa75968";
const FIELDED_AT: usize = 2;
const FIELDED_MOST: usize = 50;
const FIELDED_STAMP: usize = 0;
const FIELDED_ENTRY: usize = FIELDED_MOST * 2;

/// The new season empties every played club's list of the players it
/// fielded and stamps the lists with the day (`FUN_00774088` per club,
/// `FUN_00772bee` → `FUN_006402d5`).
pub fn open_fielded(records: &mut Records) {
    let day = records.globals.day() as i16;
    let mut entries = Vec::new();
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            if let Some(index) = records.team_index(country, number) {
                entries.push(index);
            }
        }
    }
    let Some(b) = records.block_mut(FIELDED) else { return };
    if let Some(stamp) = b.get_mut(FIELDED_STAMP..FIELDED_STAMP + 2) {
        stamp.copy_from_slice(&day.to_le_bytes());
    }
    for index in entries {
        let at = FIELDED_AT + index * FIELDED_ENTRY;
        if let Some(list) = b.get_mut(at..at + FIELDED_ENTRY) {
            list.fill(0);
        }
    }
}

/// A man his club fielded goes onto its list (`FUN_0064033b`, from the
/// graded pass of every match, `FUN_006f86e1`, for each man who stood
/// minutes, and from a league match's books, `FUN_00744496`, for each who
/// played): a club of a played country among its numbered teams stamps
/// the lists with the day and takes him at its list's end, unless he
/// stands in it already or it holds fifty (`FUN_0064049e`).
pub(crate) fn field(records: &mut Records, (country, number): (u16, u16), id: u16) {
    let c = usize::from(country);
    if !records.globals.played(country as i16) || i32::from(number) >= i32::from(records.countries.team_count(c)) {
        return;
    }
    let index = usize::try_from(records.countries.first_team(c)).unwrap_or(0) + usize::from(number);
    let day = records.globals.day();
    let Some(b) = records.block_mut(FIELDED) else { return };
    b[FIELDED_STAMP..FIELDED_STAMP + 2].copy_from_slice(&day.to_le_bytes());
    let at = FIELDED_AT + index * FIELDED_ENTRY;
    let Some(list) = b.get_mut(at..at + FIELDED_ENTRY) else { return };
    for slot in list.chunks_exact_mut(2) {
        match u16::from_le_bytes([slot[0], slot[1]]) {
            0 => {
                slot.copy_from_slice(&id.to_le_bytes());
                return;
            }
            man if man == id => return,
            _ => {}
        }
    }
}

/// The league's clubs in the order of its table (`FUN_00642cd4`): for
/// each its squad as the club lists it, every player's age on `today`
/// (`FUN_0067582a`), whether he is a foreigner — of another nation than
/// `country`, a Briton only outside Britain — and how many nations
/// besides the country's own the squad brings.
pub fn club_figures(
    records: &Records,
    country: u16,
    level: u8,
    today: NaiveDate,
) -> Vec<ClubFigures> {
    let Some(league) = League::of(records, country, level) else { return Vec::new() };
    (0..league.teams())
        .map(|place| {
            let team = league.team(place);
            let mut figures = ClubFigures { team, ..ClubFigures::default() };
            let record = u16::try_from(team).ok().and_then(|t| records.team(country, t));
            let Some(record) = record else { return figures };
            figures.strength = strength(records, record);
            let ids = record.players();
            let mut sum = 0i16;
            let mut seen = [false; NATIONS];
            for player in ids.iter().filter_map(|&id| records.player(id)) {
                let age = crate::autolineup::age(player.birthday(), today) as i16;
                sum = sum.wrapping_add(age);
                figures.under_22 += i16::from(age < 22);
                figures.over_30 += i16::from(age > 30);
                let nation = player.nation();
                figures.foreigners += i16::from(foreign(nation, country));
                if let Some(seen) = seen.get_mut(usize::from(nation)) {
                    *seen = true;
                }
            }
            figures.players = ids.len() as i16;
            if figures.players >= 1 {
                figures.average_age = f32::from(sum) / f32::from(figures.players);
            }
            figures.nations = (0..NATIONS)
                .filter(|&n| seen[n] && n != usize::from(country))
                .count() as i16;
            // `FUN_006404ff`: the fielded players up to the first 0, and
            // how many of them the squad holds.
            let fielded = fielded(records, country, team);
            figures.fielded = fielded.len() as i16;
            figures.fielded_in_squad = fielded.iter().filter(|id| ids.contains(id)).count() as i16;
            figures
        })
        .collect()
}

/// How many of each kind of position a team's strength counts
/// (`FUN_007779e4`): its best two keepers, six defenders, five
/// midfielders and three strikers, by their main position — 1 the keeper,
/// 2 to 5 the defence, 6 to 9 the midfield, 10 the attack.
const STRENGTH_COUNTS: [usize; 4] = [2, 6, 5, 3];

/// A team's strength in tenths (`FUN_007779e4`): every player put into
/// his kind's list by his value (`FUN_00777544`) — ten times his strength,
/// five more for the traits of +0x1ca bit 1 or +0x1c8 bits 0x101, one more
/// for each of the eleven abilities he is good at — and the mean of each
/// list's best, ten times over, cut to a whole number; 1 when no list has
/// one. A list's slots start empty at 0, so a value of 0 never counts.
pub fn strength(records: &Records, team: &Team) -> i16 {
    let mut kinds: [Vec<i16>; 4] = Default::default();
    for player in team.players().iter().filter_map(|&id| records.player(id)) {
        let kind = match player.positions()[0] {
            1 => 0,
            2..=5 => 1,
            6..=9 => 2,
            10 => 3,
            _ => continue,
        };
        let [first, second] = player.traits();
        let mut value = u16::from(player.strength()) * 10;
        if second & 1 != 0 || first & 0x101 != 0 {
            value += 5;
        }
        value += (player.good() & 0x7ff).count_ones() as u16;
        kinds[kind].push(value as i16);
    }
    let (mut sum, mut count) = (0i16, 0i32);
    for (values, &best) in kinds.iter_mut().zip(&STRENGTH_COUNTS) {
        values.sort_unstable_by(|a, b| b.cmp(a));
        for &v in values.iter().filter(|&&v| v > 0).take(best) {
            sum = sum.wrapping_add(v);
            count += 1;
        }
    }
    if count < 1 { 1 } else { (i32::from(sum) * 10 / count) as i16 }
}

/// The squad's strength as the club keeps it at +0x9c (`FUN_006a10bb`,
/// stored by `FUN_006a10a0`): every player's strength on his main
/// position (`FUN_006a144e`) summed in 16 bits, a tenth of it.
pub fn squad_strength(tables: &crate::lineup::Tables, club: &crate::season::ClubState) -> i16 {
    let sum = club.players.iter().enumerate().fold(0i16, |sum, (p, player)| {
        let fitness = crate::lineup::fitness_of(&club.fitness, p);
        sum.wrapping_add(tables.strength_at(player, fitness, player.positions[0]) as i16)
    });
    sum / 10
}

/// The Mannschaftsübersicht's order (`FUN_0044c9c7`): the strongest team
/// first, by the page's exchange sort.
pub fn by_strength(mut rows: Vec<ClubFigures>) -> Vec<ClubFigures> {
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if rows[i].strength < rows[j].strength {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// The ids of the players a club fielded this season (`FUN_006403d2`),
/// none for a number past the country's clubs.
fn fielded(records: &Records, country: u16, team: i16) -> Vec<u16> {
    let c = usize::from(country);
    if team < 0 || team >= records.countries.team_count(c) {
        return Vec::new();
    }
    let index = i32::from(records.countries.first_team(c)) + i32::from(team);
    let Some(b) = usize::try_from(index).ok().and_then(|i| {
        let at = FIELDED_AT + i * 2 * FIELDED_MOST;
        records.block(FIELDED)?.get(at..at + 2 * FIELDED_MOST)
    }) else {
        return Vec::new();
    };
    b.chunks_exact(2).map(|w| u16::from_le_bytes([w[0], w[1]])).take_while(|&id| id != 0).collect()
}

/// The Eingesetzte Spieler's order (`FUN_0044d508`): the most players
/// fielded first, of equal ones the fewer still in the squad, by the
/// same exchange sort.
pub fn by_fielded(mut rows: Vec<ClubFigures>) -> Vec<ClubFigures> {
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            let (a, b) = (&rows[i], &rows[j]);
            if a.fielded < b.fielded
                || a.fielded == b.fielded && b.fielded_in_squad < a.fielded_in_squad
            {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// The Durchschnittsalter's order (`FUN_0044cd71`): the youngest squad
/// first, by the page's exchange sort — every place from the first up
/// swapping with the first of the rest that is younger.
pub fn by_age(mut rows: Vec<ClubFigures>) -> Vec<ClubFigures> {
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if rows[j].average_age < rows[i].average_age {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// The Ausländer's order (`FUN_0044d117`): the most foreigners first,
/// on a tie the more nations, by the same exchange sort.
pub fn by_foreigners(mut rows: Vec<ClubFigures>) -> Vec<ClubFigures> {
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            let (a, b) = (&rows[i], &rows[j]);
            if a.foreigners < b.foreigners
                || a.foreigners == b.foreigners && a.nations < b.nations
            {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// A club of the club lists the game rebuilds for each league as the
/// season goes on (`FUN_00724739`): its country and number, and its
/// figures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClubCount {
    pub country: u16,
    pub team: i16,
    pub values: [i16; 2],
}

/// The penalties a club was awarded and scored (`DAT_00aeab60`, a list
/// object of 0xf4 a league whose 24 entries of 8 the save keeps): the
/// club's country and number, then its club's +0xdea and +0xdeb, the
/// most awarded first.
const PENALTY_CLUBS: &str = "0xaeab40";
/// The substitutions a club made (`DAT_00ae9850` and `DAT_00aea1d8`, of
/// the same shape): in — its team +0x339, and the goals its substitutes
/// scored, +0x33b — and out, +0x33a, its second figure always 0
/// (`FUN_00722dda` writes it so); the most first.
const SUBS_IN_CLUBS: &str = "0xae9830";
/// How many places a club stands above its season's target (`DAT_00aec230`,
/// 0xc4 a league, 24 entries of 6): its country and number, and the
/// places `FUN_00775fa0` reckons, below the target negative, the most
/// first; `FUN_00722fa2` clears the list to −100 before each rebuild.
const TARGET_CLUBS: &str = "0xaec210";
/// The goals a club's substitutes scored (`DAT_00af1140`, of the
/// penalties' shape): its team +0x33b, the most first, and +0x33c, those
/// of the last matchday.
const SUB_GOALS_CLUBS: &str = "0xaf1120";
const NO_TARGET: i16 = -100;
const SUBS_OUT_CLUBS: &str = "0xaea1b8";

/// A league's rebuilt club list as the page copies it out (`FUN_00721008`
/// and its siblings, by the league's list index `FUN_00677b07`): its
/// entries of `entry` bytes, as long as one names a country, 24 at most.
fn club_list(
    records: &Records,
    country: u16,
    level: u8,
    list: &str,
    entry: usize,
) -> Vec<ClubCount> {
    let Some(index) = league_of(records, country, level) else { return Vec::new() };
    let Some(b) = records.block(&format!("{list}[{index}]")) else { return Vec::new() };
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    (0..24)
        .map(|i| i * entry)
        .take_while(|&at| word(at) != 0)
        .map(|at| ClubCount {
            country: word(at) as u16,
            team: word(at + 2),
            values: [word(at + 4), if entry >= 8 { word(at + 6) } else { 0 }],
        })
        .collect()
}

/// The Erhaltene Elfmeter (`FUN_0044df6d`): each club's penalties awarded
/// and scored.
pub fn penalties_awarded(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    club_list(records, country, level, PENALTY_CLUBS, 8)
}

/// A player of the rebuilt player lists: his last name's id in the pool,
/// his club's country and number, and his count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerCount {
    pub last: u16,
    pub country: u8,
    pub team: i16,
    pub count: i16,
}

/// The players most often brought on and taken off (`DAT_00aee3a0` and
/// `DAT_00aeef08`, 0x124 a league, 20 entries of 12 the save keeps): his
/// id, his names' pool ids, his count (`L+0x55` and `L+0x56`), his club's
/// country byte and number, the most first. Only players with match bit 2
/// get into the first, with bit 4 and neither of 0x30 into the second.
const PLAYERS_IN: &str = "0xaee380";
const PLAYERS_OUT: &str = "0xaeeee8";

/// The Häufigste Einw. or Ausw. Spieler (`FUN_0044e53f`, `FUN_0044e839`):
/// the league's list as long as an entry holds a player.
pub fn player_substitutions(
    records: &Records,
    country: u16,
    level: u8,
    out: bool,
) -> Vec<PlayerCount> {
    let list = if out { PLAYERS_OUT } else { PLAYERS_IN };
    let Some(index) = league_of(records, country, level) else { return Vec::new() };
    let Some(b) = records.block(&format!("{list}[{index}]")) else { return Vec::new() };
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| u16::from_le_bytes([w[0], w[1]]));
    (0..20)
        .map(|i| i * 12)
        .take_while(|&at| word(at) != 0)
        .map(|at| PlayerCount {
            last: word(at + 4),
            country: b.get(at + 8).copied().unwrap_or(0),
            team: word(at + 0xa) as i16,
            count: word(at + 6) as i16,
        })
        .collect()
}

/// How often the referees favoured each club (`DAT_00b1e290` in the saved
/// lists' block, 0x60 a league): 24 pairs of the club's number and its
/// count, seeded at the season's start in table order; `FUN_007466b2`
/// adds to a club's count after each match, and it can fall below 0.
const REFEREE_LIST: usize = 0x12bd8;
const REFEREE_LEAGUE: usize = 0x60;

/// A league match's mark on the referees' favourites (`FUN_007466b2`
/// for each club): the club's count, found among as many pairs as its
/// league has clubs (`FUN_00692a88`), moves by `by` — the other side's
/// straight reds of the other table less its own.
pub(crate) fn favour_by_referees(records: &mut Records, country: u16, level: u8, team: u16, by: i16) {
    let Some(slot) = league_of(records, country, level) else { return };
    let teams = League::of(records, country, level).map_or(0, |l| l.teams()).min(24);
    let from = REFEREE_LIST + slot * REFEREE_LEAGUE;
    let Some(b) = records.block_mut(LISTS).and_then(|b| b.get_mut(from..from + REFEREE_LEAGUE)) else { return };
    if let Some(e) = (0..teams).map(|k| k * 4).find(|&e| u16::from_le_bytes([b[e], b[e + 1]]) == team) {
        let count = i16::from_le_bytes([b[e + 2], b[e + 3]]).wrapping_add(by);
        b[e + 2..e + 4].copy_from_slice(&count.to_le_bytes());
    }
}

/// The Schirilieblinge (`FUN_0044c57e`): as many of the pairs as the
/// league has clubs, by the page's exchange sort — the most favoured
/// first, every place swapping with the first of the rest that beats it.
pub fn referees_favourites(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    let teams = League::of(records, country, level).map_or(0, |l| l.teams()).min(24);
    let Some(b) = list_bytes(records, country, level, REFEREE_LIST, REFEREE_LEAGUE, 4, 24) else {
        return Vec::new();
    };
    let word = |at: usize| i16::from_le_bytes([b[at], b[at + 1]]);
    let mut rows: Vec<ClubCount> = (0..teams)
        .map(|i| ClubCount { country, team: word(i * 4), values: [word(i * 4 + 2), 0] })
        .collect();
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if rows[i].values[0] < rows[j].values[0] {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// The Plätze über Saisonziel (`FUN_0044e23b`): each club's places above
/// its target, the page passing over the entries still at −100 and
/// stopping at the first without a country.
pub fn above_target(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    let Some(index) = league_of(records, country, level) else { return Vec::new() };
    let Some(b) = records.block(&format!("{TARGET_CLUBS}[{index}]")) else { return Vec::new() };
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    let mut rows = Vec::new();
    for at in (0..24).map(|i| i * 6) {
        if word(at + 4) == NO_TARGET {
            continue;
        }
        if word(at) == 0 {
            break;
        }
        let (country, team) = (word(at) as u16, word(at + 2));
        rows.push(ClubCount { country, team, values: [word(at + 4), 0] });
    }
    rows
}

/// The Tore nach Einwechsl. (`FUN_0044fa30`): each club's goals by
/// substitutes, in all and on the last matchday — no more entries than
/// the league has clubs.
pub fn substitute_goals(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    let teams = League::of(records, country, level).map_or(0, |l| l.teams());
    let mut rows = club_list(records, country, level, SUB_GOALS_CLUBS, 8);
    rows.truncate(teams);
    rows
}

/// The Häufigste Einwechsl. (`FUN_0044d9d1`): each club's substitutes
/// brought on and the goals they scored.
pub fn substitutions_in(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    club_list(records, country, level, SUBS_IN_CLUBS, 8)
}

/// The Häufigste Auswechsl. (`FUN_0044dc9f`): each club's players taken
/// off.
pub fn substitutions_out(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    club_list(records, country, level, SUBS_OUT_CLUBS, 8)
}

/// The clubs' mean daily form (`DAT_00aec9d8` in the saved `0xaec9b8`
/// block, of the penalties' shape): the form `FUN_00721191` reckons as
/// the sum of the form nibbles (`+0xb8 & 0xf`) of the players who took
/// part, ten times, per player — none where nobody did — and the hits
/// over the eleven places, the best first.
const FORM_CLUBS: &str = "0xaec9b8";

/// The Tagesform (`FUN_0044eb33`): each club's form, the best first.
pub fn daily_form(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    club_list(records, country, level, FORM_CLUBS, 8)
}

/// How often each club kept the opponent goalless and how many games it
/// has played (`DAT_00af07b8` in the saved `0xaf0798` block, of the
/// penalties' shape): the clean sheets of its team's +0x338 and the
/// games club+0xd24 and +0xd25 together, the most first.
const CLEAN_CLUBS: &str = "0xaf0798";

/// The Wie oft zu null (`FUN_0044f79f`): each club's games and clean
/// sheets, the most first.
pub fn clean_sheets(records: &Records, country: u16, level: u8) -> Vec<ClubCount> {
    club_list(records, country, level, CLEAN_CLUBS, 8)
}

/// A club of the Wann trafen pages (`DAT_00aed360` in the saved
/// `0xaed340` block, 24 entries of 16): its country and number, its
/// goals for and against in the six quarter-hour slices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClubSlices {
    pub country: u16,
    pub team: i16,
    pub scored: [i16; 6],
    pub conceded: [i16; 6],
}

const SLICE_CLUBS: &str = "0xaed340";

/// The Wann trafen die Clubs and die Gegner (`FUN_0044ef11`,
/// `FUN_0044f358`): the league's slice table up to the first entry
/// without a country, by the page's exchange sort — the club with the
/// most goals scored first, resp. the most conceded.
pub fn goal_slices(records: &Records, country: u16, level: u8, foe: bool) -> Vec<ClubSlices> {
    let Some(index) = league_of(records, country, level) else { return Vec::new() };
    let Some(b) = records.block(&format!("{SLICE_CLUBS}[{index}]")) else { return Vec::new() };
    let word = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
    let mut rows: Vec<ClubSlices> = (0..24)
        .map(|i| i * 16)
        .take_while(|&at| word(at) != 0)
        .map(|at| ClubSlices {
            country: word(at),
            team: word(at + 2) as i16,
            scored: (4..10).map(|k| i16::from(b[at + k])).collect::<Vec<_>>().try_into().unwrap(),
            conceded: (0xa..0x10).map(|k| i16::from(b[at + k])).collect::<Vec<_>>().try_into().unwrap(),
        })
        .collect();
    let sum = |e: &ClubSlices| {
        if foe { e.conceded.iter().sum::<i16>() } else { e.scored.iter().sum::<i16>() }
    };
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if sum(&rows[i]) < sum(&rows[j]) {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// A club of the Chancenverwertung: its number, its quote in whole
/// percent, its chances and its goals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChanceRow {
    pub team: i16,
    pub quote: i16,
    pub chances: i16,
    pub goals: i16,
}

/// A team's goals this season (a byte at +0xea) and its chances (+0x2c8).
const TEAM_GOALS: usize = 0xea;
const TEAM_CHANCES: usize = 0x2c8;

/// The Chancenverwertung (`FUN_0044c08e`): no saved list, but the
/// league's clubs in the order of its table as `FUN_006430e4` copies
/// them out, each with its goals and chances and the quote of the two,
/// goals·100 / chances cut to a whole number, 0 without a chance — then
/// the page's own exchange sort by the quote, every place from the first
/// up swapping with the first of the rest that beats it, so equal quotes
/// can still change order.
pub fn chancen(records: &Records, country: u16, level: u8) -> Vec<ChanceRow> {
    let Some(league) = League::of(records, country, level) else { return Vec::new() };
    let mut rows: Vec<ChanceRow> = (0..league.teams())
        .map(|place| {
            let team = league.team(place);
            let record = u16::try_from(team).ok().and_then(|t| records.team(country, t));
            let goals = record.map_or(0, |t| i16::from(t.get::<u8>(TEAM_GOALS)));
            let chances = record.map_or(0, |t| t.get::<i16>(TEAM_CHANCES));
            let quote =
                if chances == 0 { 0 } else { (i32::from(goals) * 100 / i32::from(chances)) as i16 };
            ChanceRow { team, quote, chances, goals }
        })
        .collect();
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if rows[i].quote < rows[j].quote {
                rows.swap(i, j);
            }
        }
    }
    rows
}

/// The card collectors' list (`DAT_00b1283e`): twenty entries of 10 as
/// the keepers', his red, yellow-red and yellow cards behind the club's
/// number (`L+0x33`, `L+0x34`, `L+0x32`).
const TRETER_LIST: usize = 0x7186;

/// The Treter (`FUN_0044b6e0`): the players with a card, their points
/// reckoned on the page — five a red card, three a yellow-red, one a
/// yellow — in the list's order, then the three counts.
pub fn treter(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    let Some(b) = list_bytes(records, country, level, TRETER_LIST, 200, 10, 0x14) else {
        return Vec::new();
    };
    (0..0x14)
        .filter_map(|i| {
            let e = &b[i * 10..i * 10 + 10];
            let [red, yellow_red, yellow] = [e[5], e[6], e[7]].map(u16::from);
            let points = red * 5 + yellow_red * 3 + yellow;
            (points != 0).then(|| LigaRow {
                first: u16::from_le_bytes([e[0], e[1]]),
                last: u16::from_le_bytes([e[2], e[3]]),
                team: i16::from(e[4]),
                values: [points, red, yellow_red, yellow, 0, 0],
            })
        })
        .collect()
}

/// The league's scorers and assisters this season (`FUN_0044a3fa`): the
/// saved list's twenty entries; his point, goals, the matchdays he
/// scored and assisted on and his assists stand in the columns.
pub fn scorers(records: &Records, country: u16, level: u8) -> Vec<LigaRow> {
    let Some(b) = list_bytes(records, country, level, SCORER_LIST, SCORER_LEAGUE, 0xc, 0x14) else {
        return Vec::new();
    };
    (0..0x14)
        .filter_map(|i| {
            let e = &b[i * 0xc..i * 0xc + 0xc];
            (e[5] != 0).then(|| LigaRow {
                first: u16::from_le_bytes([e[0], e[1]]),
                last: u16::from_le_bytes([e[2], e[3]]),
                team: i16::from(e[4]),
                values: [e[5], e[6], e[7], e[8], e[9], 0].map(u16::from),
            })
        })
        .collect()
}

/// The table: with `rules` the penalty points and the point for three
/// goals count.
fn reckon(records: &Records, league: &League, kind: u8, rules: bool) -> Vec<Row> {
    let mut rows = reckon_with(records, league, kind, rules, rules);
    if league.played() != 0 {
        sort(&mut rows, league.tie_break() == GOALS_FIRST);
    }
    rows
}

/// A league's table of `kind` without the penalty points, and without
/// the sunk clubs sent to its bottom: `FUN_007293ea` with its third
/// argument 0, as the table after the matchday asks for the home and the
/// away table (`FUN_00729f35`) — `FUN_0072b9b9` then sorts by the
/// figures alone.
pub fn unpenalised_table(records: &Records, league: &League, kind: u8) -> Vec<Row> {
    // The point for three goals stands on the league's rule alone
    // (`FUN_00691b5f`), whatever the third argument.
    let mut rows = reckon_with(records, league, kind, false, true);
    if league.played() != 0 {
        rows.sort_by(|a, b| {
            let key = |r: &Row| {
                let diff = r.goals_for - r.goals_against;
                if league.tie_break() == GOALS_FIRST {
                    [r.points, r.goals_for, diff, r.games]
                } else {
                    [r.points, diff, r.goals_for, r.games]
                }
            };
            key(b).cmp(&key(a))
        });
    }
    rows
}

/// A league's table while its matchday is played (`FUN_006f9908`): the
/// table before the day ([`unpenalised_table`] of all games, kept from
/// then), each of the day's games added by its score so far — the side
/// ahead the league's points for a win at home or away, one each while
/// level, the point for three goals where the league gives it, the goals
/// both ways, no game counted —, then the penalty points taken off, none
/// below nought, and sorted as `FUN_0072b21e` does: the sunk clubs last,
/// then points, difference, goals and games (`FUN_0072bc49`, whatever the
/// league's tie-break). A game is its home and away club and its score.
pub fn live_table(league: &League, before: &[Row], games: &[(i16, i16, [u8; 2])]) -> Vec<Row> {
    let mut rows = before.to_vec();
    let (home_win, away_win) = league.win_points();
    let three_goals = league.flags() & THREE_GOALS != 0;
    for &(home, away, [gh, ga]) in games {
        let (gh, ga) = (i32::from(gh), i32::from(ga));
        let (mut ph, mut pa) = match gh.cmp(&ga) {
            std::cmp::Ordering::Greater => (home_win, 0),
            std::cmp::Ordering::Less => (0, away_win),
            std::cmp::Ordering::Equal => (1, 1),
        };
        if three_goals {
            ph += i32::from(gh >= BONUS_GOALS);
            pa += i32::from(ga >= BONUS_GOALS);
        }
        for row in &mut rows {
            if row.team == home {
                (row.points, row.goals_for, row.goals_against) = (row.points + ph, row.goals_for + gh, row.goals_against + ga);
            } else if row.team == away {
                (row.points, row.goals_for, row.goals_against) = (row.points + pa, row.goals_for + ga, row.goals_against + gh);
            }
        }
    }
    for row in &mut rows {
        if row.flags & PENALTY != 0 {
            row.points = (row.points - PENALTY_POINTS * i32::from(row.flags & PENALTY)).max(0);
        }
    }
    sort(&mut rows, false);
    rows
}

/// The rows counted, not sorted: with `penalties` the penalty points
/// taken off, with `bonus` the point for three goals given.
fn reckon_with(records: &Records, league: &League, kind: u8, penalties: bool, bonus: bool) -> Vec<Row> {
    let n = league.teams();
    let country = league.country();
    let mut rows: Vec<Row> = (0..n)
        .map(|place| {
            let team = league.team(place);
            let flags = u16::try_from(team)
                .ok()
                .and_then(|t| records.team(country, t))
                .map_or(0, |t| t.get::<u16>(TEAM_FLAGS));
            let points = if penalties { -PENALTY_POINTS * i32::from(flags & PENALTY) } else { 0 };
            Row { place, team, flags, points, ..Row::default() }
        })
        .collect();
    let (home_win, away_win) = league.win_points();
    let three_goals = bonus && league.flags() & THREE_GOALS != 0;
    // One side's game: its goals and the other's, the points of a win.
    let count = |row: &mut Row, own: i32, other: i32, win: i32, bonus: bool| {
        if own > other {
            row.points += win;
            row.won += 1;
        } else if own == other {
            row.points += 1;
            row.drawn += 1;
        } else {
            row.lost += 1;
        }
        row.goals_for += own;
        row.goals_against += other;
        if bonus && own >= BONUS_GOALS {
            row.points += 1;
        }
    };
    for md in 0..league.played() {
        for (h, a, result) in league.games(md) {
            let Some([gh, ga, hh, ha]) = result else { continue };
            let (gh, ga, hh, ha) = (i32::from(gh), i32::from(ga), i32::from(hh), i32::from(ha));
            if h >= n || a >= n {
                continue;
            }
            match kind {
                HOME => {
                    rows[h].games += 1;
                    count(&mut rows[h], gh, ga, home_win, three_goals);
                }
                AWAY => {
                    rows[a].games += 1;
                    count(&mut rows[a], ga, gh, away_win, three_goals);
                }
                TWO_POINTS => {
                    rows[h].games += 1;
                    rows[a].games += 1;
                    count(&mut rows[h], gh, ga, 2, false);
                    count(&mut rows[a], ga, gh, 2, false);
                }
                _ => {
                    // Every game counts as played, whichever half it is in.
                    rows[h].games += 1;
                    rows[a].games += 1;
                    if (kind == FIRST_ROUND && md >= n - 1) || (kind == SECOND_ROUND && md < n - 1)
                    {
                        continue;
                    }
                    let (gh, ga) = match kind {
                        FIRST_HALF => (hh, ha),
                        SECOND_HALF => (gh - hh, ga - ha),
                        _ => (gh, ga),
                    };
                    count(&mut rows[h], gh, ga, home_win, three_goals);
                    count(&mut rows[a], ga, gh, away_win, three_goals);
                }
            }
        }
    }
    for row in &mut rows {
        row.points = row.points.max(0);
    }
    rows
}

/// A play-off group's table (`FUN_006d75a9` of kind 0) from its record
/// (`0x1baa1e0`'s 0x1d0 bytes): its clubs (+4 their count, +0xc on), each
/// starting from its points at +0x1e on less three for each penalty of
/// its flags (`flags_of`: team +0x12a, `FUN_0063e470`), then its fourteen matchdays'
/// pairs of places (+0x60, 8 bytes a matchday) with the scores at +0xd0
/// (0x20 a home side, 4 an away one; 0xff unplayed); no points below
/// nought, and sorted only once a matchday is played (+0x1c).
pub(crate) fn group_table(rec: &[u8], flags_of: impl Fn(i16) -> u16) -> Vec<Row> {
    const COUNT: usize = 4;
    const TEAMS: usize = 0xc;
    const PLAYED: usize = 0x1c;
    const POINTS: usize = 0x1e;
    const SCHEDULE: usize = 0x60;
    const MATCHDAYS: usize = 14;
    const SCORES: usize = 0xd0;
    let word = |at: usize| rec.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    let byte = |at: usize| rec.get(at).copied().unwrap_or(0xff);
    let n = usize::try_from(word(COUNT)).unwrap_or(0).min(8);
    let mut rows: Vec<Row> = (0..n)
        .map(|i| {
            let team = word(TEAMS + 2 * i);
            let flags = flags_of(team);
            let points = i32::from(word(POINTS + 2 * i)) - PENALTY_POINTS * i32::from(flags & PENALTY);
            Row { place: i, team, points, flags, ..Row::default() }
        })
        .collect();
    for md in 0..MATCHDAYS {
        for a in (0..n).step_by(2) {
            let (home, away) = (usize::from(byte(SCHEDULE + md * 8 + a)), usize::from(byte(SCHEDULE + md * 8 + a + 1)));
            let at = SCORES + home * 0x20 + away * 4;
            let (h, g) = (byte(at), byte(at + 1));
            if h == 0xff || home >= n || away >= n {
                continue;
            }
            let (h, g) = (i32::from(h), i32::from(g));
            for (side, own, other) in [(home, h, g), (away, g, h)] {
                let r = &mut rows[side];
                r.games += 1;
                r.goals_for += own;
                r.goals_against += other;
                match own.cmp(&other) {
                    std::cmp::Ordering::Greater => {
                        r.points += 3;
                        r.won += 1;
                    }
                    std::cmp::Ordering::Equal => {
                        r.points += 1;
                        r.drawn += 1;
                    }
                    std::cmp::Ordering::Less => r.lost += 1,
                }
            }
        }
    }
    for row in &mut rows {
        row.points = row.points.max(0);
    }
    if word(PLAYED) != 0 {
        sort(&mut rows, false);
    }
    rows
}

/// The bubble sort (`FUN_0072b9b9`) keeps ties in the league's order, as a
/// stable sort does: the sunk teams last, then by points and the rest
/// (`FUN_0072bd12` by the goals scored first, else `FUN_0072bc49`).
fn sort(rows: &mut [Row], goals_first: bool) {
    rows.sort_by(|a, b| {
        let key = |r: &Row| {
            let diff = r.goals_for - r.goals_against;
            if goals_first {
                [r.points, r.goals_for, diff, r.games]
            } else {
                [r.points, diff, r.goals_for, r.games]
            }
        };
        (a.flags & LAST).cmp(&(b.flags & LAST)).then_with(|| key(b).cmp(&key(a)))
    });
}

/// "Meisterprognose" (`FUN_00445ded`): the matchdays to come played out by
/// the places of today's table — no penalty counted until the season is
/// over —, each game's goals drawn by how far apart the two stand, with
/// the random numbers started from the matchdays played, so the forecast
/// stays the same until the next matchday.
pub fn forecast(records: &Records, league: &League) -> Vec<Row> {
    const SEED: i64 = 1000;
    let played = league.played();
    let mut rows = reckon(records, league, ALL, played == league.matchdays());
    let start = SEED + played as i64;
    let mut random = Random::from_state(start, start);
    let ranks: Vec<usize> = {
        let mut by_place = vec![0; league.teams()];
        for (rank, row) in rows.iter().enumerate() {
            if let Some(slot) = by_place.get_mut(row.place) {
                *slot = rank;
            }
        }
        by_place
    };
    let (home_win, away_win) = league.win_points();
    let three_goals = league.flags() & THREE_GOALS != 0;
    for md in played..league.matchdays() {
        for (h, a, _) in league.games(md) {
            let (Some(&rh), Some(&ra)) = (ranks.get(h), ranks.get(a)) else { continue };
            let (gh, ga) = goals(&mut random, rh as i32 - ra as i32);
            let side = |row: &mut Row, own: i32, other: i32, win: i32| {
                if own > other {
                    row.points += win;
                    row.won += 1;
                } else if own == other {
                    row.points += 1;
                    row.drawn += 1;
                } else {
                    row.lost += 1;
                }
                row.goals_for += own;
                row.goals_against += other;
                if three_goals && own >= BONUS_GOALS {
                    row.points += 1;
                }
            };
            side(&mut rows[rh], gh, ga, home_win);
            side(&mut rows[ra], ga, gh, away_win);
        }
    }
    sort(&mut rows, false);
    rows
}

/// A forecast game's goals by how far the home side's place lies below
/// the away side's, `d` (the table in `FUN_00445ded`): a home win, a draw
/// or an away win, by a draw of 100 and the odds of the distance.
fn goals(random: &mut Random, d: i32) -> (i32, i32) {
    // The draw of 100 comes first, even where the distance decides alone.
    let r = random.below(100);
    let mut below = |n: u32| random.below(n) as i32;
    if d < -15 {
        let h = below(4) + 3;
        return (h, below(2));
    }
    if d >= 15 {
        let h = below(2);
        return (h, below(4) + 1);
    }
    // The odds of a home win and of no away win, and the goals each draws.
    let (home, draw, (hp, hq), d_goals, (ap, aq)) = match d {
        -15..=-11 => (80, 100, (5, 2), 2, (0, 0)),
        -10..=-6 => (70, 100, (4, 3), 3, (0, 0)),
        -5..=-1 => (60, 85, (3, 2), 2, (2, 3)),
        0..=4 => (40, 70, (3, 3), 3, (3, 3)),
        5..=9 => (20, 60, (2, 4), 2, (4, 2)),
        _ => (10, 30, (2, 5), 2, (5, 2)),
    };
    if r < home {
        won(random, hp, hq)
    } else if r < draw {
        let g = random.below(d_goals) as i32;
        (g, g)
    } else {
        let (a, h) = won(random, ap, aq);
        (h, a)
    }
}

/// Up to ten draws of the winner's goals and the loser's, until the
/// winner has more; the last stands otherwise (`FUN_0044695f`).
fn won(random: &mut Random, p: u32, q: u32) -> (i32, i32) {
    let mut x = (0, 0);
    for _ in 0..10 {
        let w = random.below(p) as i32;
        x = (w, random.below(q) as i32);
        if x.1 < x.0 {
            break;
        }
    }
    x
}

/// The letters a club's name carries in the tables (`FUN_0063e033`, text
/// 0x5d0 "MEANVCQ"): its flags (team +0x110; an amateur club's in its
/// country's block), the first that is set, then "P" or "F".
pub fn letters(records: &Records, country: u16, team: i16) -> u16 {
    const FLAGS: usize = 0x110;
    const AMATEURS: usize = 0x250;
    const AMATEUR: usize = 0x108;
    let Ok(number) = u16::try_from(team) else { return 0 };
    if let Some(t) = records.team(country, number) {
        return t.get::<u16>(FLAGS);
    }
    let count = usize::try_from(records.countries.team_count(country.into())).unwrap_or(0);
    let slot = records.countries.slot(country.into());
    match (records.countries.kind(country.into()), usize::from(number).checked_sub(count)) {
        (1, Some(k)) => records
            .block(&format!("0x19f7fd0[{slot}]"))
            .and_then(|b| b.get(AMATEURS + k * AMATEUR))
            .map_or(0, |&b| u16::from(b)),
        _ => 0,
    }
}

/// The national cups' pages in the tables' category (`FUN_004469c0`), and
/// the kind of strip that steps through their rounds (`FUN_004599d8`'s
/// cases 0x12..0x16, the cup of the slot typed there).
pub const CUP_PAGES: std::ops::RangeInclusive<i16> = 0x13..=0x17;
pub const CUP_STRIPS: std::ops::RangeInclusive<i16> = 0x12..=0x16;
/// The league cups' pages (`FUN_00446c74`) and their strip
/// (`FUN_004599d8`'s cases 0x1e..0x22): every page shows the one cup the
/// object at 0x1ba7488 keeps, the slot's country only naming it.
pub const LEAGUE_CUP_PAGES: std::ops::RangeInclusive<i16> = 0x21..=0x25;
pub const LEAGUE_CUP_STRIPS: std::ops::RangeInclusive<i16> = 0x1e..=0x22;

/// The cups' rounds by mode (the table at `0x8a5e10`, read by `FUN_006d124d`
/// for the start and `FUN_006d1228` for the count): where each round's
/// pairings stand and how many there are. Its seventh row, the final, is
/// the one the opponent's stand never reads — `opponent::ROUNDS` stops
/// before it.
const CUP_ROUNDS: [[(usize, usize); 7]; 6] = [
    [(0, 0), (0, 32), (32, 16), (48, 8), (56, 4), (60, 2), (62, 1)],
    [(0, 0), (0, 0), (32, 16), (48, 8), (56, 4), (60, 2), (62, 1)],
    [(0, 20), (20, 32), (52, 16), (68, 8), (76, 4), (80, 2), (82, 1)],
    [(0, 0), (20, 32), (52, 16), (68, 8), (76, 4), (80, 2), (82, 1)],
    [(0, 35), (35, 25), (60, 16), (76, 8), (84, 4), (88, 2), (90, 1)],
    [(0, 0), (35, 25), (60, 16), (76, 8), (84, 4), (88, 2), (90, 1)],
];

/// The rounds' names as the pages show them (the table at `0x87cacc`).
pub const CUP_ROUND_NAMES: [u16; 7] = [2118, 2119, 2120, 2121, 2122, 2123, 2124];

/// A pairing on the cup pages (the 0xe bytes `FUN_006d1272` copies to the
/// row `FUN_0044893f`): the two sides, the legs' goals where they were
/// played, and how the pairing was decided beyond full time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CupPairing {
    /// The country and the number of the home and of the away club; a
    /// country of 0 means no club there yet, the round not set.
    pub home_country: u8,
    pub home: i16,
    pub away_country: u8,
    pub away: i16,
    /// The first leg's goals (+8 and +9, flag 0x20) and the second's
    /// (+0xa and +0xb, flag 0x10).
    pub first: Option<(u8, u8)>,
    pub second: Option<(u8, u8)>,
    /// Whether penalties (0x40, "n.E.") or extra time (0x80, "n.V.")
    /// decided it.
    pub penalties: bool,
    pub extra_time: bool,
}

/// The cup record of a slot: `0x1ba5390` and 0x698 a slot, the record's
/// own bytes starting the block at 0x20.
fn cup(records: &Records, slot: usize) -> Option<&[u8]> {
    records.block(&format!("{CUPS_AT:#x}[{slot}]"))
}

/// The one cup record of the league cups' pages: the object at
/// `0x1ba7488`, laid out as a slot's.
fn league_cup(records: &Records) -> Option<&[u8]> {
    records.block("0x1ba7488")
}

/// The rounds a cup is played from and to (+0x26 and +0x28): the strip
/// steps through the names from the one to the other.
pub fn cup_rounds(records: &Records, slot: usize) -> (i16, i16) {
    rounds(cup(records, slot))
}

pub fn league_cup_rounds(records: &Records) -> (i16, i16) {
    rounds(league_cup(records))
}

fn rounds(cup: Option<&[u8]>) -> (i16, i16) {
    let Some(cup) = cup else { return (0, 0) };
    let number = |at: usize| {
        cup.get(at..at + 2)
            .map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    };
    (number(0x26 - 0x20), number(0x28 - 0x20))
}

/// The pairings of a cup's round, `start..start + count` as the mode's
/// row in the table has them — including the pairings where no club
/// stands yet, which the page shows as "ohne Verein".
pub fn cup_pairings(records: &Records, slot: usize, round: i16) -> Vec<CupPairing> {
    pairings(cup(records, slot), round)
}

pub fn league_cup_pairings(records: &Records, round: i16) -> Vec<CupPairing> {
    pairings(league_cup(records), round)
}

fn pairings(cup: Option<&[u8]>, round: i16) -> Vec<CupPairing> {
    let Some(cup) = cup else { return Vec::new() };
    let Some((start, count)) = usize::try_from(round)
        .ok()
        .and_then(|r| {
            let m = cup.get(0x24 - 0x20..0x26 - 0x20)?;
            let mode = usize::from(u16::from_le_bytes([m[0], m[1]]));
            CUP_ROUNDS.get(mode)?.get(r).copied()
        })
    else {
        return Vec::new();
    };
    (start..start + count)
        .filter_map(|q| cup.get(PAIRINGS + q * PAIRING..PAIRINGS + (q + 1) * PAIRING))
        .map(pairing)
        .collect()
}

/// One pairing's 0xe bytes: the two clubs by country and number, the
/// legs' goals where they were played, and how it was decided.
pub(crate) fn pairing(p: &[u8]) -> CupPairing {
    CupPairing {
        home_country: p[0],
        home: i16::from_le_bytes([p[2], p[3]]),
        away_country: p[4],
        away: i16::from_le_bytes([p[6], p[7]]),
        first: (p[0xc] & 0x20 != 0).then_some((p[8], p[9])),
        second: (p[0xc] & 0x10 != 0).then_some((p[0xa], p[0xb])),
        penalties: p[0xc] & 0x40 != 0,
        extra_time: p[0xc] & 0x80 != 0,
    }
}

/// The Europa League's page (`FUN_004483c7`) and the European Supercup's
/// (`FUN_0044858a`), and the EL's kind of strip (`FUN_004599d8`'s case 8;
/// the Supercup asks for kind 2, none).
pub const UEFA_PAGE: i16 = 0xf;
pub const SUPERCUP_PAGE: i16 = 0x10;
pub const UEFA_STRIP: i16 = 8;

/// The EL rounds' names as the strip shows them (the table at
/// `0x87ca80`; `0x87ca60` beside it counts the rounds played, one more
/// than the round counter).
pub const UEFA_ROUND_NAMES: [u16; 8] = [2118, 2119, 2120, 4287, 2121, 2122, 2123, 2124];

/// Where the EL keeps its rounds' starts and its pairings (the object at
/// `0x8e8940`, the data of `0x8e8960` and `0x8e8980`), and where the
/// Supercup keeps its one pairing (`0x8e83a2`).
const UEFA_AT: &str = "0x8e8940";
const UEFA_PAIRINGS: usize = 0x20;
const SUPERCUP_AT: &str = "0x8e7c88";
const SUPERCUP_PAIRING: usize = 0x6fa;

/// How many names the EL's strip has: as many rounds as are played, one
/// more than the counter.
pub fn uefa_round_count(records: &Records) -> usize {
    usize::try_from(records.globals.uefa_round()).unwrap_or(0).min(7) + 1
}

/// The pairings the EL page shows for a strip entry (`FUN_004483c7`):
/// `FUN_00448aca` rows of the round between the starts saved in the
/// object at `0x8e8940`. The qualification shows the 41 pairs before
/// round 1's start — 44 once the season runs past its first — and the
/// last round its one pairing.
pub fn uefa_pairings(records: &Records, entry: usize) -> Vec<CupPairing> {
    let Some(uefa) = records.block(UEFA_AT) else { return Vec::new() };
    let start = |i: usize| {
        usize::try_from(
            uefa.get(4 * i..4 * i + 4)
                .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        )
        .unwrap_or(0)
    };
    let count = match entry {
        0 => {
            if records.globals.seasons() > 1 {
                44
            } else {
                41
            }
        }
        7 => 1,
        i => start(i + 1).saturating_sub(start(i)),
    };
    (start(entry)..start(entry) + count)
        .filter_map(|q| uefa.get(UEFA_PAIRINGS + q * PAIRING..UEFA_PAIRINGS + (q + 1) * PAIRING))
        .map(pairing)
        .collect()
}

/// The European Supercup's one pairing (`0x8e83a2`): the two cups'
/// winners, met at the season's start.
pub fn supercup_pairing(records: &Records) -> Option<CupPairing> {
    let at = SUPERCUP_PAIRING;
    records.block(SUPERCUP_AT)?.get(at..at + PAIRING).map(pairing)
}

/// The Champions League's page (`FUN_00448131`) and its kind of strip
/// (`FUN_004599d8`'s case 6).
pub const CL_PAGE: i16 = 0xd;
pub const CL_STRIP: i16 = 6;

/// The CL rounds' names as the strip shows them (the table at
/// `0x87ca40`); `0x87ca30` beside it counts the names by the stage the
/// competition has reached.
pub const CL_ROUND_NAMES: [u16; 7] = [2118, 4800, 4801, 4802, 2122, 2123, 2124];
const CL_STAGE_NAMES: [usize; 8] = [1, 3, 4, 4, 4, 5, 6, 7];

/// Where the CL keeps its pairs (the object at `0x8e91e0`; its member at
/// 0x20, the decompile's pairing base, starts the block's data): the
/// groups' seeds — round 1's eight groups at 0x922, round 2's four at
/// 0xaa2, four 0xc-byte slots 0x30 apart —, the five ends of the
/// pairing runs (0xf28: the qualification's, round 1's, round 2's, the
/// semifinals', the final's), the win points home and away, and the goal
/// bonus's flag.
const CL_AT: &str = "0x8e91e0";
const CL_PAIRINGS: usize = 0x0;
const CL_SEEDS: [usize; 2] = [0x922, 0xaa2];
const CL_RUNS: usize = 0xf28;
const CL_WIN: usize = 0xf44;
const CL_BONUS: usize = 0xf48;

/// How many names the CL's strip has: as many as the stage reached.
pub fn cl_strip_count(records: &Records) -> usize {
    let stage = usize::try_from(records.globals.europe_stage()).unwrap_or(0).min(7);
    CL_STAGE_NAMES[stage]
}

/// Where an entry's pairings start (`FUN_0041e4f4`): the qualification
/// before round 1, the groups and their second round between the runs'
/// ends, the quarter-finals, semifinals and final behind them.
fn cl_start(cl: &[u8], i: usize) -> usize {
    let end = |k: usize| {
        usize::from(cl.get(CL_RUNS + 2 * k..CL_RUNS + 2 * k + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]])))
    };
    match i {
        0 => 0,
        1 => end(0),
        2 | 4 => end(1),
        5 => end(2),
        6 => end(3),
        3 | 7 => end(4),
        _ => end(4) + 1,
    }
}

/// The pairings of the CL page's strip entry (`FUN_00448131`): the
/// qualification and the knock-outs as ranges over the pairings, the
/// knock-out rounds one further than the strip names them — the original
/// notes that step in its own copy of the strip's position, but the
/// replica draws the step from the strip as it stands.
pub fn cl_pairings(records: &Records, entry: usize) -> Vec<CupPairing> {
    let Some(cl) = records.block(CL_AT) else { return Vec::new() };
    let (from, to) = match entry {
        0 => (cl_start(cl, 0), cl_start(cl, 1)),
        e @ 4..=6 => (cl_start(cl, e + 1), cl_start(cl, e + 2)),
        _ => return Vec::new(),
    };
    (from..to)
        .filter_map(|q| cl.get(CL_PAIRINGS + q * PAIRING..CL_PAIRINGS + (q + 1) * PAIRING))
        .map(pairing)
        .collect()
}

/// One group as the page draws it: its number, the pairings played on
/// its six days, and its table.
#[derive(Clone, Debug)]
pub struct ClGroup {
    pub number: usize,
    pub pairings: Vec<CupPairing>,
    pub table: Vec<ClRow>,
}

/// A row of a group's table: the club and the figures the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClRow {
    pub country: u8,
    pub club: i16,
    pub games: i16,
    pub points: i16,
    pub goals_for: i16,
    pub goals_against: i16,
}

/// The groups the strip entry stands on (`FUN_00448131` with
/// `FUN_00447c15`): round 1's groups 1-4 or 5-8, or the second round's.
/// A group's twelve pairings stand in six days of two, the day's stride
/// being the round's group count doubled.
pub fn cl_groups(records: &Records, entry: usize) -> Vec<ClGroup> {
    let Some(cl) = records.block(CL_AT) else { return Vec::new() };
    let (round, first) = match entry {
        1 => (0, 0),
        2 => (0, 4),
        3 => (1, 0),
        _ => return Vec::new(),
    };
    let total = if round == 0 { 8 } else { 4 };
    let start = cl_start(cl, if round == 0 { 1 } else { 2 });
    let tables = cl_table(cl, round);
    (first..first + 4)
        .map(|g| ClGroup {
            number: g,
            pairings: (0..6)
                .flat_map(|d| [0, 1].map(|k| start + g * 2 + d * total * 2 + k))
                .filter_map(|q| {
                    cl.get(CL_PAIRINGS + q * PAIRING..CL_PAIRINGS + (q + 1) * PAIRING)
                })
                .map(pairing)
                .collect(),
            table: tables[g].clone(),
        })
        .collect()
}

/// The groups' tables as `FUN_0041d6c1`, `FUN_0041d7f8` and `FUN_0041d931`
/// build them and the page never stores them: the seeds' four clubs each,
/// the played games of the round's pairing run added up, and the order by
/// points, goal difference, goals and games (`FUN_0072bc49`, kept by the
/// game's stable bubble sort).
fn cl_table(cl: &[u8], round: usize) -> Vec<Vec<ClRow>> {
    let total = if round == 0 { 8 } else { 4 };
    let start = cl_start(cl, if round == 0 { 1 } else { 2 });
    let days = if round == 0 { 0x60 } else { 0x30 };
    let win = |away: bool| {
        i16::try_from(
            cl.get(CL_WIN + if away { 2 } else { 0 }..CL_WIN + if away { 4 } else { 2 })
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]])),
        )
        .unwrap_or(3)
    };
    let bonus = cl
        .get(CL_BONUS..CL_BONUS + 4)
        .is_some_and(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) & 0x80 != 0);
    (0..total)
        .map(|g| {
            let mut rows: Vec<ClRow> = (0..4)
                .map(|k| {
                    let at = CL_SEEDS[round] + g * 0x30 + k * 0xc;
                    ClRow {
                        country: cl.get(at).copied().unwrap_or(0),
                        club: cl
                            .get(at + 2..at + 4)
                            .map_or(0, |b| i16::from_le_bytes([b[0], b[1]])),
                        ..Default::default()
                    }
                })
                .collect();
            for q in start..start + days {
                let Some(p) = cl.get(CL_PAIRINGS + q * PAIRING..CL_PAIRINGS + (q + 1) * PAIRING)
                else {
                    continue;
                };
                if p[0xc] & 0x20 == 0 {
                    continue;
                }
                let team = |c: usize| i16::from_le_bytes([p[c + 2], p[c + 3]]);
                let (a, b) = (i16::from(p[8]), i16::from(p[9]));
                for row in rows.iter_mut() {
                    let home = p[0] == row.country && team(0) == row.club;
                    let away = !home && p[4] == row.country && team(4) == row.club;
                    if !home && !away {
                        continue;
                    }
                    let (own, other) = if home { (a, b) } else { (b, a) };
                    row.games += 1;
                    row.goals_for += own;
                    row.goals_against += other;
                    row.points += if own > other {
                        win(!home)
                    } else if own == other {
                        1
                    } else {
                        0
                    };
                    if bonus && a + b > 3 {
                        row.points += 1;
                    }
                }
            }
            rows.sort_by(|x, y| {
                let key = |r: &ClRow| {
                    (i32::from(r.points), i32::from(r.goals_for - r.goals_against), i32::from(r.goals_for), i32::from(r.games))
                };
                key(y).cmp(&key(x))
            });
            rows
        })
        .collect()
}

/// Whether the club is one of the game's human ones (`FUN_00677428`):
/// a national team, number 200, among the four at `0xb5d17a`, other
/// clubs among those at `0xb5cbe2` — up to `0xb5cc02` of them.
pub fn is_human(records: &Records, country: u8, club: i16) -> bool {
    let at = if club == 200 { 0xb5d17a } else { 0xb5cbe2 };
    let count = if club == 200 { 4 } else { usize::from(records.globals.get::<u16>(0xb5cc02)) };
    (0..count).any(|k| {
        records.globals.get::<u8>(at + 8 * k) == country
            && records.globals.get::<i16>(at + 8 * k + 2) == club
    })
}

/// The Stadion category's pages, by the code its drawing picks in
/// `CArchivTabControl`: the three bar charts, the two development curves
/// and the five tables.
pub const STADION_FILL: i16 = 0;
pub const STADION_AWAY_FILL: i16 = 1;
pub const STADION_LEAGUE_CROWDS: i16 = 2;
pub const STADION_INCOME: i16 = 3;
pub const STADION_CROWD_DEVELOP: i16 = 4;
pub const STADION_FANS: i16 = 5;
pub const STADION_TICKET_DEVELOP: i16 = 6;
pub const STADION_MATCHDAY_CROWDS: i16 = 7;
pub const STADION_STADIUMS: i16 = 8;
pub const STADION_SEASON_TICKETS: i16 = 0xd;

/// The Finanzen category's pages, by the code its drawing picks in
/// `CArchivTabControl` (page table 0x87be98). The list's order differs
/// from the codes: the shirts' page carries code 7 and stands before the
/// sponsors' with code 6.
pub const FINANZEN_SEASONS: i16 = 0;
pub const FINANZEN_CASH: i16 = 1;
pub const FINANZEN_SALARIES: i16 = 2;
pub const FINANZEN_VALUES: i16 = 3;
pub const FINANZEN_TRANSFERS: i16 = 4;
pub const FINANZEN_MERCH: i16 = 5;
pub const FINANZEN_SPONSORS: i16 = 6;
pub const FINANZEN_SHIRTS: i16 = 7;

/// The Spiel category's pages, by code (`FUN_00471e25`): duels, passes,
/// distance run, the share of shots scored, the shots, and the fouls.
pub const SPIEL_DUELS: i16 = 0;
pub const SPIEL_PASSES: i16 = 1;
pub const SPIEL_DISTANCE: i16 = 2;
pub const SPIEL_SCORING: i16 = 3;
pub const SPIEL_SHOTS: i16 = 4;
pub const SPIEL_FOULS: i16 = 6;

/// A side's statistics in a match: a count, then a line per player.
const MATCH_SIDE: usize = 0x101c;
const MATCH_LINE: usize = 0xb8;
const MATCH_PLAYERS: i32 = 18;

/// A player's line in the stored statistics of a human club's last
/// match (`CDatenStatistikSpielTeam`, 0xb8 bytes): his name, the kind of
/// his position, his grade doubled, and the match's counts as i32 — the
/// minutes at +0x28, ball contacts +0x30, the distance run an f32 at
/// +0x34, duels won, lost and their quote +0x38..+0x40, fouls and fouled
/// +0x44, +0x48, the cards +0x50..+0x58, great, good and bad passes and
/// the misplaced quote +0x5c..+0x68, assists +0x70, shots, goals, the bar,
/// the post, wide, saved +0x74..+0x88 and the goal quote +0x8c.
#[derive(Clone, Debug)]
pub struct MatchLine(Vec<u8>);

impl MatchLine {
    pub fn name(&self) -> String {
        let name = &self.0[..0x20];
        a3_files::sav::cp1252(&name[..name.iter().position(|&b| b == 0).unwrap_or(0x20)])
    }

    /// The kind of his position, 1 the keeper to 10 the striker.
    pub fn position(&self) -> u8 {
        self.0[0x22]
    }

    /// His grade doubled, 2 to 12.
    pub fn grade(&self) -> i16 {
        i16::from_le_bytes([self.0[0x24], self.0[0x25]])
    }

    pub fn count(&self, at: usize) -> i32 {
        i32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
    }

    pub fn distance(&self) -> f32 {
        f32::from_bits(self.count(0x34) as u32)
    }
}

/// The stored statistics of a human club's last match, its own side's or
/// its opponent's (`FUN_00721968`, `FUN_00721b9b`: the human's block at
/// `0x1c26dd8`, the own side first): at most eighteen players, none for
/// a club without a human.
pub fn match_lines(records: &Records, team: &Team, opponent: bool) -> Vec<MatchLine> {
    let Some(block) = usize::from(team.human())
        .checked_sub(1)
        .and_then(|h| records.block(&format!("{MATCH_STATISTICS}[{h}]")))
    else {
        return Vec::new();
    };
    let side = if opponent { MATCH_SIDE } else { 0 };
    let Some(count) = block.get(side..side + 4) else { return Vec::new() };
    let count = i32::from_le_bytes([count[0], count[1], count[2], count[3]]).clamp(0, MATCH_PLAYERS);
    (0..count as usize)
        .filter_map(|k| block.get(side + 4 + k * MATCH_LINE..side + 4 + (k + 1) * MATCH_LINE))
        .map(|line| MatchLine(line.to_vec()))
        .collect()
}

/// Which of the kept leagues' record blocks a league's is: the main
/// country's levels first, then the more countries in their order
/// (`FUN_00677b07`; the block at `0x1c1e4c8` has one slot each).
pub fn attendance_slot(records: &Records, country: u16, level: u8) -> Option<usize> {
    if country as i16 == records.globals.main_country() && level < RECORDED_LEAGUES {
        Some(usize::from(level))
    } else {
        crate::opponent::more_league(records, country)
    }
}

/// What a league kept of its clubs' gates this season (`FUN_00677b07`
/// writes the slot, `0x1c1e4c8` + slot × 0xc0): the gate totals of its
/// teams by place, their home games and the utilisation in percent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attendance {
    pub total: i32,
    pub games: i16,
    pub percent: i16,
}

const ATTENDANCE_BLOCK: &str = "0x1c1e4c8";
const ATTENDANCE_SLOT: usize = 0xc0;
const ATTENDANCE_GAMES: usize = 0x60;
const ATTENDANCE_PERCENT: usize = 0x90;

pub fn league_attendance(records: &Records, slot: usize) -> Option<[Attendance; 24]> {
    let block = records.block(ATTENDANCE_BLOCK)?;
    let base = slot.checked_mul(ATTENDANCE_SLOT)?;
    let word = |at: usize| {
        block.get(at..at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]))
    };
    let double = |at: usize| {
        block
            .get(at..at + 4)
            .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    Some(std::array::from_fn(|i| Attendance {
        total: double(base + 4 * i),
        games: word(base + ATTENDANCE_GAMES + 2 * i),
        percent: word(base + ATTENDANCE_PERCENT + 2 * i),
    }))
}

/// A club's gates as the league day writes them anew at its place in the
/// slot (`FUN_00724739`).
pub(crate) fn set_attendance(records: &mut Records, slot: usize, place: usize, a: Attendance) {
    let Some(base) = slot.checked_mul(ATTENDANCE_SLOT) else { return };
    let Some(block) = records.block_mut(ATTENDANCE_BLOCK) else { return };
    let fields: [(usize, &[u8]); 3] = [
        (4 * place, &a.total.to_le_bytes()),
        (ATTENDANCE_GAMES + 2 * place, &a.games.to_le_bytes()),
        (ATTENDANCE_PERCENT + 2 * place, &a.percent.to_le_bytes()),
    ];
    for (at, bytes) in fields {
        if let Some(b) = block.get_mut(base + at..base + at + bytes.len()) {
            b.copy_from_slice(bytes);
        }
    }
}

/// Book one played home match of a league's club into its slot: the gate
/// added to the club's total, its home games raised, and the utilisation
/// re-reckoned — the total against the stadium's places over the games
/// (`FUN_00677b07`).
pub fn book_attendance(records: &mut Records, slot: usize, place: usize, gate: i32, capacity: i32) {
    let Some(base) = slot.checked_mul(ATTENDANCE_SLOT) else { return };
    let Some(block) = records.block_mut(ATTENDANCE_BLOCK) else { return };
    let Some(at) = base.checked_add(4 * place) else { return };
    let Some(games_at) = base.checked_add(ATTENDANCE_GAMES + 2 * place) else { return };
    let Some(percent_at) = base.checked_add(ATTENDANCE_PERCENT + 2 * place) else { return };
    let total = block
        .get(at..at + 4)
        .map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .wrapping_add(gate);
    let games =
        block.get(games_at..games_at + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]])) + 1;
    let percent = if capacity > 0 {
        i32::try_from(i64::from(total) * 100 / (i64::from(capacity) * i64::from(games)))
            .unwrap_or(i32::MAX)
    } else {
        0
    };
    if let Some(b) = block.get_mut(at..at + 4) {
        b.copy_from_slice(&total.to_le_bytes());
    }
    if let Some(b) = block.get_mut(games_at..games_at + 2) {
        b.copy_from_slice(&games.to_le_bytes());
    }
    if let Some(b) = block.get_mut(percent_at..percent_at + 2) {
        b.copy_from_slice(&i16::try_from(percent).unwrap_or(i16::MAX).to_le_bytes());
    }
}

/// One entry of the biggest-stadium lists (`CArchivTabControl`'s block at
/// `0xa3b640`, six lists of 0x4b0: `FUN_00638db7` copies one out): its
/// club and the capacity kept there, the strings behind it unused — the
/// names come from the stadium itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BigStadium {
    pub country: u16,
    pub team: i16,
    pub capacity: i32,
}

const STADIUM_LISTS: &str = "0xa3b640";
const STADIUM_LIST: usize = 0x4b0;
const STADIUM_ENTRY: usize = 0x3c;
const STADIUM_ENTRIES: usize = 20;

/// A list of the biggest stadiums: a country's own, by its slot among the
/// countries with tables (`Countries::slot`), or — with `None` — the
/// international one, which the last list of the block holds. Kept sorted
/// by capacity, biggest first, as the game put them there.
pub fn biggest_stadiums(records: &Records, slot: Option<usize>) -> Vec<BigStadium> {
    let block = match records.block(STADIUM_LISTS) {
        Some(b) => b,
        None => return Vec::new(),
    };
    let lists = block.len() / STADIUM_LIST;
    if lists == 0 {
        return Vec::new();
    }
    let base = slot.unwrap_or(lists - 1).min(lists - 1) * STADIUM_LIST;
    (0..STADIUM_ENTRIES)
        .map(|i| {
            let at = base + i * STADIUM_ENTRY;
            let word = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
            BigStadium {
                country: word(at) as u16,
                team: word(at + 2),
                capacity: i32::from_le_bytes([block[at + 4], block[at + 5], block[at + 6], block[at + 7]]),
            }
        })
        .filter(|s| s.capacity != 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crowd_insert_ranks_replaces_and_drops() {
        let row = |att: i32, team: u8| {
            let mut r = [0u8; 0x18];
            r[0..4].copy_from_slice(&att.to_le_bytes());
            r[8] = team;
            r
        };
        let mut rows = vec![0u8; 20 * 0x18];
        let held = |rows: &[u8], k: usize| i32::from_le_bytes(rows[k * 0x18..][0..4].try_into().unwrap());
        let side = |rows: &[u8], k: usize| rows[k * 0x18 + 8];
        // Better crowds shift in before the weaker ones; the twentieth
        // place never fills past the list's twenty rows.
        for att in [300, 800, 500] {
            insert_crowd(&mut rows, row(att, att as u8));
        }
        assert_eq!((held(&rows, 0), held(&rows, 1), held(&rows, 2), held(&rows, 3)), (800, 500, 300, 0));
        // The very same attendance replaces its twin where it stands: the
        // twin at 500 sits before the place a new 500 would take.
        insert_crowd(&mut rows, row(500, 7));
        assert_eq!((held(&rows, 0), held(&rows, 1), held(&rows, 2), held(&rows, 3)), (800, 500, 300, 0));
        assert_eq!(side(&rows, 1), 7);
        // Without a twin the rows below the place shift down and the
        // weakest loses its place.
        insert_crowd(&mut rows, row(700, 9));
        assert_eq!((held(&rows, 0), held(&rows, 1), held(&rows, 2), held(&rows, 3), held(&rows, 4)), (800, 700, 500, 300, 0));
        // A full list keeps its twenty: a crowd no better than the
        // weakest never enters at all.
        for att in (1..=16).rev() {
            insert_crowd(&mut rows, row(att, 0));
        }
        assert_eq!((held(&rows, 0), held(&rows, 19)), (800, 1));
        insert_crowd(&mut rows, row(1, 5));
        assert_eq!(side(&rows, 19), 0);
    }

    #[test]
    fn goal_graph_orders_and_scales() {
        // Two clubs level at the top keep the league's places, as the
        // exchange sort leaves them; the axis ends at the next 25.
        let sums = [[1, 5, -4, 6], [5, 1, 4, 6], [5, 2, 3, 7]];
        let (rows, axis) = goal_graph(&sums, 0);
        assert_eq!(rows, [(1, 5), (2, 5), (0, 1)]);
        assert_eq!(axis, 25);
        // The difference counts the goals against in as well, and a
        // negative best value still fills the first 25.
        let (rows, axis) = goal_graph(&sums, 2);
        assert_eq!(rows, [(1, 4), (2, 3), (0, -4)]);
        assert_eq!(axis, 25);
        let sums = [[-26, 0, -26, -26], [26, 0, 26, 26]];
        assert_eq!(goal_graph(&sums, 2).1, 50);
        assert_eq!(goal_graph(&[[-26, 0, -26, -26]], 2).1, 25);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_archived_season_adds_games_to_the_records() {
        use a3_files::an3::Save;
        use std::collections::BTreeMap;
        use std::path::PathBuf;

        // A2 with two seasons behind it and a hand-made archived league of
        // four clubs in slot 9 (the last completed season) of league 0:
        // the human club first, then three it also meets this season, and
        // six of their games; everything else stays "not played" (0xFF).
        let dir = PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&dir).unwrap();
        let mut records =
            Records::from_save(Save::read(&dir.join("saves/A2.an3")).unwrap()).unwrap();
        records.globals.set_seasons(2);
        let manager = records.humans().next().unwrap();
        let (country, club) = (manager.country(), manager.team());
        let number = u8::try_from(records.team(country, club).unwrap().number()).unwrap();
        let at = (0xb21adc - 0xb1f860) + 9 * 0x972;
        let block = records.block_mut("0xb1f860").unwrap();
        let slot = &mut block[at..at + 0x972];
        slot[0x72..].fill(0xFF);
        slot[0..2].copy_from_slice(&country.to_le_bytes());
        slot[2..4].copy_from_slice(&4u16.to_le_bytes());
        for (i, c) in [number, 0x06, 0x03, 0x16].into_iter().enumerate() {
            slot[0x12 + i] = c;
        }
        let game = |slot: &mut [u8], row: usize, col: usize, home: u8, away: u8| {
            let at = 0x72 + row * 0x60 + col * 4;
            slot[at] = home;
            slot[at + 1] = away;
        };
        game(slot, 0, 1, 2, 1); // own home against the first: won
        game(slot, 1, 0, 0, 2); // and away there: won
        game(slot, 0, 2, 1, 1); // own home against the second: a draw
        game(slot, 2, 0, 3, 0); // away there: lost
        game(slot, 0, 3, 0, 3); // own home against the third: lost
        game(slot, 3, 0, 1, 4); // away there: won

        let team = records.team(country, club).unwrap();
        let ago: BTreeMap<_, _> = crate::opponent::archived_games(&records, team)
            .into_iter()
            .map(|(n, h, a)| (n, (h, a)))
            .collect();
        for (n, h, a) in [
            (0x06u8, Some((2, 1)), Some((2, 0))),
            (0x03, Some((1, 1)), Some((0, 3))),
            (0x16, Some((0, 3)), Some((4, 1))),
        ] {
            assert_eq!(ago.get(&n), Some(&(h, a)), "against {n:#04x}");
        }

        // The seasons before merge into this season's record: three games
        // each, the points and goals the crafted games and A2's own
        // fixture of this season add up to.
        let rows = opponents(&records, &data.calendar, team, HOME_MATCHES | AWAY_MATCHES);
        let row = |n: i16| *rows.iter().find(|e| e.team == n).unwrap();
        assert_eq!(
            row(0x06),
            Opponent { team: 0x06, games: 3, points: 9, given: 0, goals: 7, against: 1, diff: 6 }
        );
        assert_eq!(
            row(0x16),
            Opponent { team: 0x16, games: 3, points: 3, given: 6, goals: 4, against: 6, diff: -2 }
        );
        assert_eq!(
            row(0x03),
            Opponent { team: 0x03, games: 3, points: 1, given: 7, goals: 2, against: 6, diff: -4 }
        );
    }

    /// The new season's lists over the original's pair (SeasonEnd364 →
    /// NewSeason000): every table the init clears stands at nought as the
    /// original's, but for the clubs seeded into the fair-play and the
    /// referees' tables — the original's are its new leagues' clubs in
    /// table order, the replica's its own leagues', which keep last
    /// season's clubs until promotions are built. The luck is drawn anew,
    /// each number below 30, in both.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_clears_its_lists_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        let luck = ours.luck.values();
        open_lists(&mut ours, &mut Random::new(9));
        assert_ne!(ours.luck.values(), luck);
        assert_ne!(theirs.luck.values(), luck);
        assert!(ours.luck.values().iter().chain(&theirs.luck.values()).all(|&v| (0..30).contains(&v)));
        // Where each table seeds its clubs, by the records' own leagues.
        let seeded = |records: &Records| {
            let mut at = std::collections::BTreeMap::new();
            let main = u16::try_from(records.globals.main_country()).unwrap();
            let mut leagues: Vec<(u16, u8)> =
                (0..records.countries.leagues(usize::from(main))).map(|l| (main, l as u8)).collect();
            let more = usize::try_from(records.globals.more_count()).unwrap();
            leagues.extend(records.globals.more_countries()[..more].iter().map(|&c| (c as u16, 0)));
            for (country, level) in leagues {
                let (slot, league) =
                    (league_of(records, country, level).unwrap(), League::of(records, country, level).unwrap());
                for k in 0..league.teams() {
                    let team = league.team(k) as u8;
                    at.insert(FAIR_LIST + slot * FAIR_LEAGUE + 4 * k, team);
                    at.insert(REFEREE_LIST + slot * REFEREE_LEAGUE + 4 * k, team);
                }
            }
            at
        };
        let (ours_at, theirs_at) = (seeded(&ours), seeded(&theirs));
        let (x, y) = (ours.block(LISTS).unwrap(), theirs.block(LISTS).unwrap());
        for (at, len) in SEASON_CLEARS {
            for i in at - LISTS_AT..at - LISTS_AT + len {
                assert_eq!(x[i], ours_at.get(&i).copied().unwrap_or(0), "the replica's byte {:#x}", LISTS_AT + i);
                assert_eq!(y[i], theirs_at.get(&i).copied().unwrap_or(0), "the original's byte {:#x}", LISTS_AT + i);
            }
        }
    }

    /// The season's end over the original's pair: the replica folds
    /// SeasonEnd364's first-league seasons into the all-time tables and
    /// every played country's twelve words a club stand as NewSeason000
    /// keeps them, the season counted as held.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_folds_the_all_time_tables_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        fold_eternal(&mut ours);
        assert_eq!(ours.globals.get::<u16>(ETERNAL_SEASON), theirs.globals.get::<u16>(ETERNAL_SEASON));
        let (at, per_slot) = ETERNAL;
        let mut moved = 0;
        for country in crate::opponent::played_nations(&before) {
            let slot = usize::from(before.countries.slot(country.into()));
            let range = at + slot * per_slot..at + (slot + 1) * per_slot;
            let (o, x, y) = (&before.block(LISTS).unwrap()[range.clone()], &ours.block(LISTS).unwrap()[range.clone()],
                &theirs.block(LISTS).unwrap()[range]);
            moved += o.iter().zip(y).filter(|(a, b)| a != b).count();
            assert_eq!(x, y, "country {country}'s all-time tables");
        }
        assert!(moved > 0, "the season moved the tables");
    }

    /// The fielded lists over the original's pair: emptied for the new
    /// season by the replica, they stand byte for byte as NewSeason000
    /// keeps them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_empties_the_fielded_lists_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        ours.globals.set_day(0);
        assert!(ours.block(FIELDED).unwrap().iter().any(|&b| b != 0));
        open_fielded(&mut ours);
        assert_eq!(ours.block(FIELDED), theirs.block(FIELDED));
    }

    /// The European ranking over the original's pair: SeasonEnd364's rolled
    /// on by the replica stands byte for byte as NewSeason000 keeps it —
    /// every row's seasons moved on, its total anew, the rows in order.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_rolls_the_european_ranking_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (read("SeasonEnd364.an3"), read("NewSeason000.an3"));
        roll_ranking(&mut ours);
        let rows = |r: &Records| (0..RANKING_COUNTRIES * RANKING_ROW).map(|k| r.globals.get::<u8>(RANKING_AT + k)).collect::<Vec<_>>();
        assert_eq!(rows(&ours), rows(&theirs));
        assert_eq!(five_years(&ours)[0].0, 16);
        assert_eq!(five_years(&ours)[1].0, 28, "Italy past Spain on the new totals");
    }

    /// The season's end over the original's pair: the played clubs'
    /// strengths and places archived by the replica stand in SeasonEnd364
    /// byte for byte as NewSeason000 keeps them, so does the season's
    /// strongest squad, and every player's goals by season. A man who
    /// ended his career went into the pool and came back as a new youth
    /// under the same id and names (born anew, his history empty), so the
    /// same man is the same names and birthday; none of the human's men
    /// was on trial for `FUN_0074d52b` to send back first.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_keeps_the_clubs_strengths_and_places_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        archive_strengths(&mut ours);
        for country in crate::opponent::played_nations(&before) {
            let slot = before.countries.slot(usize::from(country));
            for at in [STRENGTHS_AT, PLACES_BY_SEASON_AT] {
                let name = format!("{at:#x}[{slot}]");
                assert_eq!(ours.block(&name), theirs.block(&name), "{name}");
            }
        }
        assert_eq!(ours.block(STRONGEST_AT), theirs.block(STRONGEST_AT), "the strongest squads");
        let (mut same, mut differ, mut reborn) = (0, 0, 0);
        for id in 1..crate::records::PLAYERS as u16 {
            let (Some(o), Some(x), Some(y)) = (before.player(id), ours.player(id), theirs.player(id)) else { continue };
            if o.first_name() != y.first_name() || o.last_name() != y.last_name() {
                continue;
            }
            let goals = |p: &Player| (0..SEASON_GOALS_LEN).map(|k| p.get::<u8>(SEASON_GOALS + k)).collect::<Vec<_>>();
            if o.birthday() != y.birthday() {
                assert!(goals(y).iter().all(|&g| g == 0), "{id} born anew with goals");
                reborn += 1;
                continue;
            }
            if goals(x) == goals(y) { same += 1 } else { differ += 1 }
        }
        assert!(same > 16000 && differ == 0, "{same} players' goals as the original's, {differ} not");
        assert!(reborn >= 1, "the retired man of Germany's 66th born anew");
    }

    /// The season's end over the original's pair: archived by the replica,
    /// every played league's ten seasons in SeasonEnd364 stand byte for
    /// byte as NewSeason000 keeps them — the oldest gone, the closed season
    /// the newest — and so do the countries' final places.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_archives_its_leagues_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        archive_leagues(&mut ours);
        let mut leagues = 0;
        for country in crate::opponent::played_nations(&before) {
            let levels = if i16::try_from(country).ok() == Some(before.globals.main_country()) {
                before.countries.leagues(usize::from(country)) as u8
            } else {
                1
            };
            for level in 0..levels {
                let index = league_of(&before, country, level).unwrap();
                let at = ARCHIVE_AT + index * ARCHIVE_LEAGUE;
                let range = at..at + ARCHIVE_SEASONS * ARCHIVE_SEASON;
                let (o, x, y) = (
                    &before.block(ARCHIVE_BLOCK).unwrap()[range.clone()],
                    &ours.block(ARCHIVE_BLOCK).unwrap()[range.clone()],
                    &theirs.block(ARCHIVE_BLOCK).unwrap()[range],
                );
                assert_ne!(o, y, "country {country} league {level} moved on");
                for season in 0..ARCHIVE_SEASONS {
                    let r = season * ARCHIVE_SEASON..(season + 1) * ARCHIVE_SEASON;
                    if let Some(i) = (r.start..r.end).find(|&i| x[i] != y[i]) {
                        panic!("country {country} league {level} season {season} +{:#x}: {:#x} for {:#x}", i - r.start, x[i], y[i]);
                    }
                }
                leagues += 1;
            }
            let slot = before.countries.slot(country.into());
            let name = format!("0x19f7fd0[{slot}]");
            let rows = PLACES_AT..PLACES_AT + usize::from(levels) * PLACES_ROW;
            assert_eq!(ours.block(&name).unwrap()[rows.clone()], theirs.block(&name).unwrap()[rows], "{country}'s places");
        }
        assert!(leagues > 5, "{leagues} leagues archived");
    }
}
