//! The season's promotions and relegations (`FUN_006b24f2`, per country
//! played `FUN_006af7a5`), the clubs' season flags they give
//! (`FUN_006b2543`) and the leagues the new season opens with
//! (`FUN_00774088`).
//!
//! At the season's end every played country draws next season's clubs of
//! its leagues from the closed tables and keeps them beside the current
//! ones (the league block's +0x52; `FUN_006926f7`); its country block
//! books who went down, who came up and who was sent down whatever his
//! place, at most four of each a level. A country with its first league
//! played alone (`FUN_006b2212`) sends the bottom of the table out of the
//! league and draws as many clubs from those outside it; Germany, played
//! as the main country (`FUN_006ae26f`), moves its four leagues — the
//! Bundesliga, the 2. Bundesliga and two Regionalligen — in one: the
//! Bundesliga's bottom three down, the 2. Bundesliga's top three up and
//! its bottom four into the Regionalligen, whose best two each go up; the
//! Regionalligen take, beside their own staying clubs and the clubs from
//! above, four clubs from outside the leagues each, drawn by region, and
//! are split again by region and by how far south a club lies, their
//! bottom four each falling out. A club's reserve team plays no league
//! with its first team's.
//!
//! The flags of the season follow for every club of the country (its
//! team +0x110, the letters of the tables): the champion, the runner-up,
//! the cup's winner and finalist, the promoted and the relegated — the
//! settlement pays the season by them — and the leagues take their new
//! clubs. At the new season's first init each club then stands at its
//! league's level and its place in the list; a club in no league at 10.
//!
//! The promoted and relegated clubs' squads count it, every player one
//! promotion or relegation more, the main country's players offered to
//! the record lists of the most of them (`FUN_007104dc`).
//!
//! Countries 0x14 and 0x1c, played as the main country (`FUN_006b07f0`,
//! `FUN_006b0d18`, the same routine but for the country), move their
//! two leagues in one: the first league's bottom down, all but those sent
//! down into the second, whose top fills the places; the second's bottom
//! out, one fewer for each club the first sent down, and its places
//! filled from below it. Country 0x3f as the main country
//! (`FUN_006b122e`) sends three or four of its first league down, fills
//! it with the second's top but its reserve teams, and fills the second
//! with three drawn from outside the leagues. Country 0x10 as the main
//! country (`FUN_006af8fd`) moves four leagues in one: each lower
//! league's top two (the fourth's top three) go up with the winner of its
//! play-off final, the first's bottom three (four with a fourth sent
//! down, the final's loser then up too) down, the second's and third's
//! bottom three and four down, the fourth's last out and one drawn from
//! outside the leagues.
//!
//! Countries 0x3b and 0x18, played as the main country or not, end their
//! first league in two play-off groups (their records in `0x1baa1e0`,
//! their tables `FUN_006d75a9`): 0x3b (`FUN_006b1920`) keeps its final
//! round's eight but the sent down and fills the league from the
//! relegation round's top, its first league's clubs below those places
//! down; 0x18 (`FUN_006b1c01`) sends its last down, takes the riser its
//! play-offs' set-up kept and each group's winner for its sixteenth and
//! seventeenth places, a winner from below sending that place down.
//! Both countries' records stand up on their own: on the last matchday
//! of one of the country's leagues the day's end ([`set_up`]) lays them.
//! 0x18 draws seven clubs from below, keeps the first of them as the
//! riser in the country block and fills the two groups with the other
//! six; 0x3b (`FUN_006d6c77`) splits its closed first league into the
//! final round of its top eight with halved starting points and the
//! relegation round of its bottom four with four clubs drawn from
//! below. Without the records — 0x18 in a season without its set-up,
//! 0x3b without a closed league of twelve places — both fall back to
//! the plain rule. England, as the main country only, lays on any of
//! its lower leagues' last matchdays a knock-out record for each of the
//! three (`FUN_006d656c`): the third against the sixth and the fourth
//! against the fifth, in the fourth league the fourth against the
//! seventh and the fifth against the sixth, the final left free.
//!
//! Left out: Germany's rules before 2000 (`FUN_006915f1`); what the
//! booked moves set off besides — the news (`FUN_006143d2`); the
//! European places' flags. Each club's record of moves (`FUN_00726382`,
//! `FUN_007264bf`, by slot `FUN_00634d9c`, `FUN_00634eff`, and its
//! history, `FUN_00640b2d`, `FUN_00640b9f`) counts every booked move. The clubs from outside
//! are drawn with the replica's own generator.

use crate::calendar::Calendar;
use crate::opponent::{LEAGUE_FIELDS, League};
use crate::random::Random;
use crate::records::Records;
use crate::statistics::{self, ALL, Row};
use crate::tickets::{self, TicketTables};

const GERMANY: u16 = 0xe;
/// The countries whose two leagues move in one when they are the main
/// country (`FUN_006af7a5` → `FUN_006b07f0` for 0x14, `FUN_006b0d18` for
/// 0x1c).
const TWO_LEAGUES: [u16; 2] = [0x14, 0x1c];

/// Whether a country moves its two leagues in one (`FUN_006af7a5`): only
/// as the main country; else its first league goes by the plain rule.
fn moves_two(country: u16, main: u16) -> bool {
    TWO_LEAGUES.contains(&country) && country == main
}
/// The country whose single league skips reserve teams among its risers
/// and books its relegated a level down (`FUN_006b1f12`); as the main
/// country it moves two leagues by its own rule (`FUN_006b122e`).
const FAR: u16 = 0x3f;

/// A league block's words: its clubs, how many go up and down, the list
/// of its clubs and next season's list.
const TEAMS: usize = 0;
const UP: usize = 0x1e;
const DOWN: usize = 0x20;
const CURRENT: usize = 0x22;
const NEXT: usize = 0x52;
const LIST: usize = 24;
/// From the bottom, so many places at most go down.
const BOTTOM: usize = 5;

/// The country block's books (the block holds the object from its +0x20):
/// per level how many went down and came up and per first two levels how
/// many were sent down, then the lists, four clubs a level.
const DOWN_COUNTS: usize = 0x1d2;
const UP_COUNTS: usize = 0x1da;
const FORCED_COUNTS: usize = 0x1e2;
const DOWN_LISTS: usize = 0x1e6;
const UP_LISTS: usize = 0x206;
const FORCED_LISTS: usize = 0x226;
const BOOKED: usize = 4;

/// A club outside the leagues stands at this level.
const OUTSIDE: u8 = 10;
/// Team +0x924's bit for the southern region.
const SOUTH: u8 = 2;
/// The Regionalligen's sort key for a club from outside.
const FROM_OUTSIDE: i16 = 0x18;
const DRAWN_PER_REGION: usize = 4;
const REGIONAL_CLUBS: usize = 36;
/// The clubs in the first league every season (`DAT_00b1710e`, four bytes
/// a club, 0x1b0 a league slot, in the lists block).
const TOP_SEASONS: usize = 0xb1710e - 0xb0b6b8;
const TOP_SEASONS_SLOT: usize = 0x1b0;
/// The season flags the books set, and those of team +0x110 they leave.
const CHAMPION: u16 = 0x1;
const RUNNER_UP: u16 = 0x2;
pub(crate) const PROMOTED: u16 = 0x4;
pub(crate) const RELEGATED: u16 = 0x8;
const CUP_WINNER: u16 = 0x1000;
const CUP_FINALIST: u16 = 0x2000;
const FLAGS_SET: u16 = 0xf87f;
const NO_CLUB: usize = 200;
/// The count of leagues the main country's flags walk (its block's +0x24,
/// the object's +0x44).
const MAIN_LEAGUES: usize = 0x24;

/// A country's books of the season's moves (the object's +0x110 …); two
/// books are the same when their lists are.
#[derive(Clone, Debug, Default)]
pub struct Moves {
    pub down: [Vec<i16>; 4],
    pub up: [Vec<i16>; 4],
    pub forced: [Vec<i16>; 2],
    /// Every move as it was booked, up or down, with its level — the
    /// lists above keep four a level only (the record of moves counts
    /// them all).
    log: Vec<(bool, usize, i16)>,
}

impl PartialEq for Moves {
    fn eq(&self, other: &Self) -> bool {
        (&self.down, &self.up, &self.forced) == (&other.down, &other.up, &other.forced)
    }
}

impl Eq for Moves {}

fn book(list: &mut Vec<i16>, team: i16) {
    if list.len() < BOOKED {
        list.push(team);
    }
}

impl Moves {
    fn relegate(&mut self, level: usize, team: i16) {
        book(&mut self.down[level], team);
        self.log.push((false, level, team));
    }

    fn promote(&mut self, level: usize, team: i16) {
        book(&mut self.up[level], team);
        self.log.push((true, level, team));
    }

    fn force(&mut self, level: usize, team: i16) {
        book(&mut self.forced[level], team);
    }

    /// Whether a club came up from a level (`FUN_00680569`), was sent
    /// down from one (`FUN_00680623`), went down from one (`FUN_006805c6`).
    fn promoted(&self, level: usize, team: i16) -> bool {
        self.up[level].contains(&team)
    }

    fn forced_at(&self, level: usize, team: i16) -> bool {
        self.forced[level].contains(&team)
    }

    fn relegated_at(&self, level: usize, team: i16) -> bool {
        self.down[level].contains(&team)
    }

    /// The books as a country block keeps them.
    pub fn read(block: &[u8]) -> Self {
        let word = |at: usize| block.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
        let list = |counts: usize, lists: usize, level: usize| -> Vec<i16> {
            let n = usize::try_from(word(counts + 2 * level)).unwrap_or(0).min(BOOKED);
            (0..n).map(|k| word(lists + level * 2 * BOOKED + 2 * k)).collect()
        };
        Self {
            down: std::array::from_fn(|l| list(DOWN_COUNTS, DOWN_LISTS, l)),
            up: std::array::from_fn(|l| list(UP_COUNTS, UP_LISTS, l)),
            forced: std::array::from_fn(|l| list(FORCED_COUNTS, FORCED_LISTS, l)),
            log: Vec::new(),
        }
    }

    /// Into the country block: the counts, and the lists' first entries —
    /// the others stand as they stood (`FUN_00680d37`).
    fn store(&self, block: &mut [u8]) {
        let mut put = |at: usize, v: i16| {
            if let Some(w) = block.get_mut(at..at + 2) {
                w.copy_from_slice(&v.to_le_bytes());
            }
        };
        let lists: [(&[Vec<i16>], usize, usize); 3] = [
            (&self.down, DOWN_COUNTS, DOWN_LISTS),
            (&self.up, UP_COUNTS, UP_LISTS),
            (&self.forced, FORCED_COUNTS, FORCED_LISTS),
        ];
        for (levels, counts, at) in lists {
            for (level, list) in levels.iter().enumerate() {
                put(counts + 2 * level, list.len() as i16);
                for (k, &team) in list.iter().enumerate() {
                    put(at + level * 2 * BOOKED + 2 * k, team);
                }
            }
        }
    }
}

/// A league as the draw reads it: its size, its moves and its closed table.
struct Closed {
    teams: usize,
    up: usize,
    first_down: usize,
    rows: Vec<Row>,
}

fn league_word(records: &Records, country: u16, level: u8, field: usize) -> i16 {
    League::block_name(records, country, level)
        .and_then(|name| records.block(&name))
        .and_then(|b| b.get(LEAGUE_FIELDS + field..LEAGUE_FIELDS + field + 2))
        .map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
}

fn closed(records: &Records, country: u16, level: u8) -> Option<Closed> {
    let league = League::of(records, country, level)?;
    let teams = usize::try_from(league_word(records, country, level, TEAMS)).ok()?.min(LIST);
    let down = usize::try_from(league_word(records, country, level, DOWN)).unwrap_or(0);
    let up = usize::try_from(league_word(records, country, level, UP)).unwrap_or(0);
    let rows = statistics::table(records, &league, ALL);
    (rows.len() >= teams).then_some(Closed { teams, up, first_down: teams.saturating_sub(down), rows })
}

/// A club's first team when it is a reserve team (`FUN_0063e793`).
fn first_team(records: &Records, country: u16, team: i16) -> Option<i16> {
    let parent = records.team(country, u16::try_from(team).ok()?)?.linked()[0];
    (parent >= 0).then_some(i16::from(parent))
}

/// A club's level (`FUN_0063e2df`): 10 outside the leagues.
fn level(records: &Records, country: u16, team: i16) -> u8 {
    u16::try_from(team).ok().and_then(|n| records.team(country, n)).map_or(OUTSIDE, |t| t.level())
}

/// A random order of `n` (`FUN_00675630`): each place in turn drawn
/// among those still free.
pub(crate) fn permutation(n: usize, random: &mut Random) -> Vec<usize> {
    let mut order: Vec<Option<usize>> = vec![None; n];
    for k in 0..n {
        loop {
            let at = random.below(n as u32) as usize;
            if order[at].is_none() {
                order[at] = Some(k);
                break;
            }
        }
    }
    order.into_iter().map(|k| k.unwrap_or(0)).collect()
}

/// Who may come up into a country's first league (`FUN_00680706`): with
/// one league the clubs outside it, in their order; else the second
/// league's clubs.
pub(crate) fn risers(records: &Records, country: u16) -> Vec<i16> {
    if records.countries.leagues(usize::from(country)) == 1 {
        (0..records.countries.team_count(usize::from(country)).max(0))
            .filter(|&k| level(records, country, k) > 9)
            .collect()
    } else {
        League::of(records, country, 1).map_or_else(Vec::new, |l| (0..l.teams()).map(|i| l.team(i)).collect())
    }
}

/// The plain rule for a country's first league (`FUN_006b2212`, and for
/// `FAR` `FUN_006b1f12`): from the bottom up to five places, a club sent
/// down whatever its place and every club below the safe places go out,
/// the others stay in their table's order, and the places left fill with
/// the clubs drawn from those who may come up.
fn single(records: &Records, country: u16, moves: &mut Moves, order_of: &mut Orders) -> Option<Vec<i16>> {
    let l = closed(records, country, 0)?;
    let down_level = usize::from(country == FAR);
    let mut place = l.teams as isize - 1;
    while place >= l.teams as isize - BOTTOM as isize {
        let row = l.rows[place as usize];
        if row.sent_down() {
            moves.force(0, row.team);
        } else if (place as usize) < l.first_down {
            break;
        }
        moves.relegate(down_level, row.team);
        place -= 1;
    }
    let mut next: Vec<i16> = l.rows[..(place + 1).max(0) as usize].iter().map(|r| r.team).collect();
    let pool = risers(records, country);
    let order = order_of(pool.len(), None);
    let mut k = 0;
    while next.len() < l.teams && k < pool.len() {
        let team = pool[order[k]];
        k += 1;
        if country == FAR && first_team(records, country, team).is_some() {
            continue;
        }
        next.push(team);
        moves.promote(0, team);
    }
    Some(next)
}

/// Who may come up into a country's second league (`FUN_006807da`): with
/// fewer than three leagues the clubs outside them, in their order; else
/// the clubs of its third league on.
pub(crate) fn below_second(records: &Records, country: u16) -> Vec<i16> {
    let leagues = records.countries.leagues(usize::from(country));
    if leagues < 3 {
        (0..records.countries.team_count(usize::from(country)).max(0))
            .filter(|&k| level(records, country, k) > 9)
            .collect()
    } else {
        (2..leagues as u8)
            .filter_map(|l| League::of(records, country, l))
            .flat_map(|l| (0..l.teams()).map(move |i| l.team(i)).collect::<Vec<_>>())
            .collect()
    }
}

/// A closed table as the two leagues' rule reads it: its first place
/// going down and its clubs top down, each with whether it was sent down.
struct Standing {
    first_down: usize,
    clubs: Vec<(i16, bool)>,
}

impl Standing {
    fn of(l: &Closed) -> Self {
        Standing { first_down: l.first_down, clubs: l.rows[..l.teams].iter().map(|r| (r.team, r.sent_down())).collect() }
    }
}

/// Country 0x14's or 0x1c's two leagues as the main country
/// (`FUN_006b07f0`, `FUN_006b0d18`).
fn two_leagues(records: &Records, country: u16, moves: &mut Moves, order_of: &mut Orders) -> Option<[Vec<i16>; 2]> {
    let first = Standing::of(&closed(records, country, 0)?);
    let second = Standing::of(&closed(records, country, 1)?);
    let pool = below_second(records, country);
    Some(move_two(&first, &second, &pool, moves, order_of))
}

/// The rule itself: from the first league's bottom up to five places a
/// club sent down is booked so and goes out of the leagues, every other
/// below the safe places goes down into the second league; the second's
/// top fills the first's places; from the second's bottom up to five
/// places the sent down go out (the original books the first league's
/// club at that place as sent down) and the others below the safe places,
/// raised by the first league's sent down, go out too; the second keeps
/// the clubs come down first, then its own between its promoted and its
/// relegated, and fills from below it in the drawn order — no promotion
/// booked for those.
fn move_two(first: &Standing, second: &Standing, pool: &[i16], moves: &mut Moves, order_of: &mut Orders) -> [Vec<i16>; 2] {
    let (teams0, teams1) = (first.clubs.len(), second.clubs.len());
    let mut next1 = Vec::new();
    let mut sent = 0;
    let mut place = teams0 as isize - 1;
    while place >= teams0 as isize - BOTTOM as isize && place >= 0 {
        let (team, sent_down) = first.clubs[place as usize];
        if sent_down {
            moves.force(0, team);
            moves.relegate(0, team);
            sent += 1;
        } else if (place as usize) < first.first_down {
            break;
        } else {
            moves.relegate(0, team);
            next1.push(team);
        }
        place -= 1;
    }
    let mut next0: Vec<i16> = first.clubs[..(place + 1).max(0) as usize].iter().map(|c| c.0).collect();
    let mut taken = 0;
    while next0.len() < teams0 && taken < teams1 {
        let team = second.clubs[taken].0;
        moves.promote(0, team);
        next0.push(team);
        taken += 1;
    }
    let mut place = teams1 as isize - 1;
    while place >= teams1 as isize - BOTTOM as isize && place >= 0 {
        let (team, sent_down) = second.clubs[place as usize];
        if sent_down {
            if let Some(&(theirs, _)) = first.clubs.get(place as usize) {
                moves.force(0, theirs);
            }
            moves.relegate(1, team);
        } else if (place as usize) < second.first_down + sent {
            break;
        } else {
            moves.relegate(1, team);
        }
        place -= 1;
    }
    let kept = (place + 1).max(0) as usize;
    next1.extend(second.clubs[taken.min(kept)..kept].iter().map(|c| c.0));
    let order = order_of(pool.len(), None);
    let mut k = 0;
    while next1.len() < teams1 && k < pool.len() {
        next1.push(pool[order[k]]);
        k += 1;
    }
    [next0, next1]
}

/// Country 0x3f's two leagues as the main country (`FUN_006b122e`).
fn far_leagues(records: &Records, moves: &mut Moves, order_of: &mut Orders) -> Option<[Vec<i16>; 2]> {
    let first = Standing::of(&closed(records, FAR, 0)?);
    let second = Standing::of(&closed(records, FAR, 1)?);
    let clubs: Vec<i16> = (0..records.countries.team_count(usize::from(FAR)).max(0)).collect();
    let parent = |team| first_team(records, FAR, team);
    let level = |team| level(records, FAR, team);
    Some(move_far(&first, &second, &clubs, &parent, &level, moves, order_of))
}

/// The rule itself: from the first league's bottom up to four places a
/// club sent down is booked so and goes down, every other below the safe
/// places goes down; the first keeps its top but four when all four went,
/// else but three, and those (sent down or not) head the second; the
/// second's clubs but its reserve teams (`FUN_0063e793`) fill the first's
/// places top down, each promoted. The second keeps its clubs top down
/// but those promoted, a reserve whose first team was sent down or went
/// down going down instead, till it holds three fewer than its size —
/// that one and every club below it are booked down; three drawn
/// (`FUN_00675698`) among the clubs outside the leagues fill it: no
/// reserve team but one whose first team stays in the first league or
/// came up into it. No promotion booked for those.
fn move_far(
    first: &Standing,
    second: &Standing,
    clubs: &[i16],
    parent: &dyn Fn(i16) -> Option<i16>,
    level: &dyn Fn(i16) -> u8,
    moves: &mut Moves,
    order_of: &mut Orders,
) -> [Vec<i16>; 2] {
    let (teams0, teams1) = (first.clubs.len(), second.clubs.len());
    let mut place = teams0 as isize - 1;
    while place >= teams0 as isize - 4 && place >= 0 {
        let (team, sent_down) = first.clubs[place as usize];
        if sent_down {
            moves.force(0, team);
        } else if (place as usize) < first.first_down {
            break;
        }
        moves.relegate(0, team);
        place -= 1;
    }
    let kept = teams0.saturating_sub(if place == teams0 as isize - 5 { 4 } else { 3 });
    let mut next0: Vec<i16> = first.clubs[..kept].iter().map(|c| c.0).collect();
    let mut next1: Vec<i16> = first.clubs[kept..].iter().map(|c| c.0).collect();
    for &(team, _) in second.clubs.iter().filter(|c| parent(c.0).is_none()) {
        if next0.len() >= teams0 {
            break;
        }
        moves.promote(0, team);
        next0.push(team);
    }
    let mut place = 0;
    while place < teams1 {
        let team = second.clubs[place].0;
        if parent(team).is_some_and(|p| moves.forced_at(0, p) || moves.relegated_at(0, p)) {
            moves.relegate(1, team);
        } else if !moves.promoted(0, team) {
            next1.push(team);
            // The loop leaves at this club, and the one below books it
            // down as well (0x6b16f4).
            if next1.len() == teams1.saturating_sub(3) {
                break;
            }
        }
        place += 1;
    }
    for &(team, _) in &second.clubs[place..] {
        moves.relegate(1, team);
    }
    let pool: Vec<i16> = clubs
        .iter()
        .copied()
        .filter(|&team| level(team) >= OUTSIDE)
        .filter(|&team| match parent(team) {
            None => true,
            Some(p) => match level(p) {
                0 => !moves.forced_at(0, p) && !moves.relegated_at(0, p),
                1 => moves.promoted(0, p),
                _ => false,
            },
        })
        .collect();
    next1.extend(order_of(pool.len(), Some(3)).into_iter().take(3).filter_map(|k| pool.get(k).copied()));
    [next0, next1]
}

/// The play-offs (`0x1baa1e0`; the block holds the object from its
/// +0x20): ten records of 0x1d0 — the country, the level it plays up into
/// the next one above, whether it is a knock-out, its pairings of 0xe from
/// +0x36, the final the third — and their count at the object's +0x1240.
pub(crate) const PLAYOFFS: &str = "0x1baa1e0";
const PLAYOFF: usize = 0x1d0;
const PLAYOFF_COUNT: usize = 0x1240 - 0x20;
const PLAYOFF_LEVEL: usize = 2;
const PLAYOFF_KNOCKOUT: usize = 8;
const PLAYOFF_PAIRINGS: usize = 0x36;
const PLAYOFF_FINAL: usize = 2;
const ENGLAND: u16 = 0x10;

/// A play-off record's clubs: their count at +4, their numbers from +0xc
/// a word each.
const PLAYOFF_TEAMS: usize = 4;
const PLAYOFF_NUMBERS: usize = 0xc;

/// The play-off record a club's relegation days ask (`FUN_006d8dc4` with
/// `FUN_006d86ce`): of countries 0x18 and 0x3b the first of the
/// country's records that lists the club's number (`FUN_006d706b`),
/// England's the one of the club's level, any other country's its first
/// whatever the level. The block and the record's offset in it.
pub(crate) fn playoff_record<'a>(records: &'a Records, team: &crate::records::Team) -> Option<(&'a [u8], usize)> {
    let block = records.block(PLAYOFFS)?;
    let word = |at: usize| block.get(at..at + 2).map(|w| i16::from_le_bytes([w[0], w[1]]));
    let country = u16::from(team.country());
    let count = usize::try_from(word(PLAYOFF_COUNT)?).unwrap_or(0);
    let lists = |rec: usize| {
        let teams = usize::try_from(word(rec + PLAYOFF_TEAMS).unwrap_or(0)).unwrap_or(0);
        (0..teams).any(|k| word(rec + PLAYOFF_NUMBERS + k * 2) == Some(i16::from(team.number())))
    };
    let rec = (0..count).map(|k| k * PLAYOFF).find(|&rec| {
        word(rec) == Some(country as i16)
            && match country {
                ENGLAND => word(rec + PLAYOFF_LEVEL) == Some(i16::from(team.level())),
                GROUPS | FINAL_ROUND => lists(rec),
                _ => true,
            }
    })?;
    Some((block, rec))
}

/// The winner and the loser of a country's play-off final for a level
/// (`FUN_006d8d18`, `FUN_006d8d6e`: its record by `FUN_006d86ce`, the
/// pairing's home side won when its +0xd is 0, `FUN_006d857c`,
/// `FUN_006d85f7`). None without the record, or for a play-off played as
/// a group (`FUN_006d75a9`, the table's first), which the country's rule
/// does not meet.
fn playoff_final(block: &[u8], country: u16, level: u8) -> Option<(i16, i16)> {
    let word = |at: usize| block.get(at..at + 2).map(|w| i16::from_le_bytes([w[0], w[1]]));
    let count = usize::try_from(word(PLAYOFF_COUNT)?).unwrap_or(0);
    let rec = (0..count)
        .map(|k| k * PLAYOFF)
        .find(|&rec| word(rec) == Some(country as i16) && word(rec + PLAYOFF_LEVEL) == Some(i16::from(level)))?;
    let knockout = block.get(rec + PLAYOFF_KNOCKOUT..rec + PLAYOFF_KNOCKOUT + 4)?;
    if knockout.iter().all(|&b| b == 0) {
        return None;
    }
    let tie = rec + PLAYOFF_PAIRINGS + PLAYOFF_FINAL * crate::opponent::PAIRING;
    let (home, away) = (word(tie + 2)?, word(tie + 6)?);
    // The original keeps the byte of each side.
    let (home, away) = (home & 0xff, away & 0xff);
    Some(if *block.get(tie + 0xd)? == 0 { (home, away) } else { (away, home) })
}

/// The countries whose first league ends in two play-off groups, played
/// or not as the main country (`FUN_006af7a5`): 0x3b's final round and
/// relegation round (`FUN_006b1920`), 0x18's two groups (`FUN_006b1c01`).
const FINAL_ROUND: u16 = 0x3b;
const GROUPS: u16 = 0x18;
/// Country 0x18's riser from the league below, which its play-offs'
/// set-up keeps in the country block (`FUN_006811f1`, read back by
/// `FUN_0068123a`: the object's +0x256).
const RISER: usize = 0x256 - 0x20;

/// A play-off group's table (`FUN_006d9048`: the record by `FUN_006d86ce`
/// whose +2 is the group, its table by `FUN_006d75a9`), as the clubs and
/// whether each is sent down.
fn group(records: &Records, country: u16, group: i16) -> Option<Vec<(i16, bool)>> {
    let block = records.block(PLAYOFFS)?;
    let word = |at: usize| block.get(at..at + 2).map(|w| i16::from_le_bytes([w[0], w[1]]));
    let count = usize::try_from(word(PLAYOFF_COUNT)?).unwrap_or(0);
    let rec = (0..count)
        .map(|k| k * PLAYOFF)
        .find(|&rec| word(rec) == Some(country as i16) && word(rec + PLAYOFF_LEVEL) == Some(group))?;
    let flags = |team: i16| {
        u16::try_from(team).ok().and_then(|t| records.team(country, t)).map_or(0, |t| t.get::<u16>(statistics::TEAM_FLAGS))
    };
    let rows = statistics::group_table(block.get(rec..rec + PLAYOFF)?, flags);
    Some(rows.iter().map(|r| (r.team, r.sent_down())).collect())
}

/// A table's club at a place, nought past its end (the original's tables
/// are cleared to eight rows).
fn at(table: &[(i16, bool)], place: usize) -> (i16, bool) {
    table.get(place).copied().unwrap_or((0, false))
}

/// Country 0x3b's first league (`FUN_006b1920`): the final round's eight
/// stay but those sent down from its bottom, who go down; the relegation
/// round's top fills the league, its clubs from below booked up, and its
/// first league's clubs left over go down.
fn move_final_round(final_round: &[(i16, bool)], relegation: &[(i16, bool)], current: &[i16], teams: usize, moves: &mut Moves) -> Vec<i16> {
    let mut last = 7isize;
    while last >= 0 && at(final_round, last as usize).1 {
        let team = at(final_round, last as usize).0;
        moves.force(0, team);
        moves.relegate(0, team);
        last -= 1;
    }
    let mut next: Vec<i16> = (0..(last + 1) as usize).map(|k| at(final_round, k).0).collect();
    let mut k = 0;
    while next.len() < teams {
        let team = at(relegation, k).0;
        next.push(team);
        if !current.contains(&team) {
            moves.promote(0, team);
        }
        k += 1;
    }
    for k in k..8 {
        let team = at(relegation, k).0;
        if current.contains(&team) {
            moves.relegate(0, team);
        }
    }
    next
}

/// Country 0x18's first league (`FUN_006b1c01`): its last down (sent
/// down or not), its top fifteen stay, the riser from below takes the
/// sixteenth place, and each group's winner the next — a club from below
/// up, the league's sixteenth for the first group, its seventeenth for
/// the second, then down.
fn move_groups(table: &[(i16, bool)], groups: [&[(i16, bool)]; 2], riser: i16, current: &[i16], moves: &mut Moves) -> Vec<i16> {
    let (last, sent) = at(table, 17);
    if sent {
        moves.force(0, last);
    }
    moves.relegate(0, last);
    let mut next: Vec<i16> = (0..15).map(|k| at(table, k).0).collect();
    next.push(riser);
    moves.promote(0, riser);
    for (group, place) in groups.into_iter().zip([15, 16]) {
        let winner = at(group, 0).0;
        next.push(winner);
        if !current.contains(&winner) {
            moves.promote(0, winner);
            moves.relegate(0, at(table, place).0);
        }
    }
    next
}

/// Country 0x3b's or 0x18's first league by its play-off groups; none
/// without their records, as a season the replica played has (the plain
/// rule then).
fn by_groups(records: &Records, country: u16, moves: &mut Moves) -> Option<Vec<i16>> {
    let groups = [group(records, country, 0)?, group(records, country, 1)?];
    let league = League::of(records, country, 0)?;
    let current: Vec<i16> = (0..league.teams()).map(|i| league.team(i)).collect();
    if country == FINAL_ROUND {
        let teams = usize::try_from(league_word(records, country, 0, TEAMS)).ok()?.min(LIST);
        return Some(move_final_round(&groups[0], &groups[1], &current, teams, moves));
    }
    let l = closed(records, country, 0)?;
    let table: Vec<(i16, bool)> = l.rows.iter().map(|r| (r.team, r.sent_down())).collect();
    let slot = records.countries.slot(usize::from(country));
    let riser = records
        .block(&format!("0x19f7fd0[{slot}]"))
        .and_then(|b| b.get(RISER..RISER + 2))
        .map(|w| i16::from_le_bytes([w[0], w[1]]))?;
    Some(move_groups(&table, [&groups[0], &groups[1]], riser, &current, moves))
}

/// The rounds of a play-off group (`DAT_008a6538`, written by
/// `FUN_006d69f8`): three matchdays, each pairing the four places, the
/// first of each pair at home.
const GROUP_ROUNDS: [u8; 12] = [0, 1, 2, 3, 2, 0, 3, 1, 0, 3, 1, 2];

/// The rounds of an eight-club play-off group (`DAT_008a6550`, written
/// by `FUN_006d6c77`): fourteen matchdays, four pairs of places apiece,
/// the first of each pair at home.
const FINAL_ROUND_ROUNDS: [u8; 112] = [
    0, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 0, 5, 6, 7, 4, 0, 5, 2, 7, 4, 1, 6, 3, 1, 6, 3, 4, 5, 2, 7, 0, 3, 1, 5, 7,
    2, 0, 4, 6, 1, 5, 0, 4, 7, 3, 6, 2, 1, 7, 5, 3, 2, 4, 6, 0, 7, 1, 3, 5, 4, 2, 0, 6, 5, 1, 4, 0, 3, 7, 2, 6,
    1, 3, 7, 5, 0, 2, 6, 4, 6, 1, 4, 3, 2, 5, 0, 7, 5, 0, 7, 2, 1, 4, 3, 6, 2, 1, 0, 3, 6, 5, 4, 7, 1, 0, 3, 2,
    5, 4, 7, 6,
];

/// What `FUN_006d64df` clears of a play-off record: country, level and
/// the word at +8 to nought and one, the played flag, the points, the
/// pairings and the rounds to nought, the scores to 0xff; the bytes at
/// +0x2e it leaves.
fn clear_play_off(block: &mut [u8], rec: usize) {
    let b = &mut block[rec..rec + PLAYOFF];
    b[..8].fill(0);
    b[8..12].copy_from_slice(&1i32.to_le_bytes());
    b[0x1c..0x2e].fill(0);
    b[0x36..0xd0].fill(0);
    b[0xd0..].fill(0xff);
}

/// Country 0x18's group record as `FUN_006d69f8` lays it: the country
/// and the group, the four clubs — the first league's sixteenth place
/// for the first group, its seventeenth for the second, and three of
/// the clubs from below — and the three rounds with free scores.
fn lay_group_record(block: &mut [u8], rec: usize, group: i16, place: i16, below: &[i16; 6]) {
    let b = &mut block[rec..rec + PLAYOFF];
    b[0..2].copy_from_slice(&GROUPS.to_le_bytes());
    b[2..4].copy_from_slice(&group.to_le_bytes());
    b[4..6].copy_from_slice(&(PLAYOFF_TEAMS as i16).to_le_bytes());
    b[8..12].copy_from_slice(&0i32.to_le_bytes());
    let teams = std::iter::once(place).chain(below[group as usize * 3..][..3].iter().copied());
    for (k, team) in teams.enumerate() {
        b[PLAYOFF_NUMBERS + k * 2..][..2].copy_from_slice(&team.to_le_bytes());
    }
    for round in 0..3 {
        b[0x60 + round * 8..0x64 + round * 8].copy_from_slice(&GROUP_ROUNDS[round * 4..][..4]);
    }
    b[0xd0..].fill(0xff);
}

/// The two group records `FUN_006d8ea5` adds to the play-off block,
/// each by `FUN_006d8658` with `FUN_006d69f8`: none past the tenth,
/// and `FUN_00675630`'s order of the clubs from below drawn for both
/// groups though only the first's is kept — the second group takes the
/// first's three remaining clubs and draws its order for nothing. The
/// riser, the order's first club, is returned for the country block
/// (`FUN_006811f1`).
fn lay_play_off_groups(block: &mut [u8], below: &[i16], table: &[i16], random: &mut Random) -> Option<i16> {
    let mut riser = None;
    let mut six = [0i16; 6];
    for group in 0..2i16 {
        let count = i16::from_le_bytes([block[PLAYOFF_COUNT], block[PLAYOFF_COUNT + 1]]);
        if count >= 10 {
            break;
        }
        let order = permutation(below.len(), random);
        if group == 0 {
            riser = Some(below[order[0]]);
            six = [1, 2, 3, 4, 5, 6].map(|k| below[order[k]]);
        }
        let rec = usize::try_from(count).unwrap_or(0) * PLAYOFF;
        clear_play_off(block, rec);
        lay_group_record(block, rec, group, table[15 + usize::try_from(group).unwrap_or(0)], &six);
        block[PLAYOFF_COUNT..PLAYOFF_COUNT + 2].copy_from_slice(&(count + 1).to_le_bytes());
    }
    riser
}

/// Four distinct places among `n` (`FUN_00675698` asked for four): each
/// in turn drawn among those still free; with fewer than four places it
/// draws from nought to three all the same.
fn drawn_four(n: usize, random: &mut Random) -> [usize; 4] {
    let n = n.max(4);
    let mut taken = vec![false; n];
    let mut places = [0; 4];
    for place in &mut places {
        loop {
            let at = random.below(n as u32) as usize;
            if !taken[at] {
                taken[at] = true;
                *place = at;
                break;
            }
        }
    }
    places
}

/// Country 0x3b's group record as `FUN_006d6c77` lays it: the country
/// and the group, eight clubs and their starting points — the final
/// round's, the first league's top eight with halved points, or the
/// relegation round's, the league's bottom four with four of the clubs
/// from below at drawn places, from nought — and the fourteen rounds
/// with free scores.
fn lay_final_round_record(
    block: &mut [u8],
    rec: usize,
    group: i16,
    table: &[(i16, i32)],
    below: &[i16],
    random: &mut Random,
) {
    clear_play_off(block, rec);
    let b = &mut block[rec..rec + PLAYOFF];
    b[0..2].copy_from_slice(&FINAL_ROUND.to_le_bytes());
    b[2..4].copy_from_slice(&group.to_le_bytes());
    b[4..6].copy_from_slice(&8i16.to_le_bytes());
    b[8..12].copy_from_slice(&0i32.to_le_bytes());
    let put = |b: &mut [u8], at: usize, v: i16| b[at..at + 2].copy_from_slice(&v.to_le_bytes());
    if group == 0 {
        for k in 0..8 {
            put(b, PLAYOFF_NUMBERS + k * 2, table[k].0);
            put(b, 0x1e + k * 2, ((table[k].1 + 1) >> 1) as i16);
        }
    } else {
        let drawn = drawn_four(below.len(), random);
        for k in 0..4 {
            put(b, PLAYOFF_NUMBERS + k * 2, table[8 + k].0);
            put(b, PLAYOFF_NUMBERS + (4 + k) * 2, below.get(drawn[k]).copied().unwrap_or(0));
        }
    }
    for md in 0..14 {
        b[0x60 + md * 8..0x68 + md * 8].copy_from_slice(&FINAL_ROUND_ROUNDS[md * 8..][..8]);
    }
    b[0xd0..].fill(0xff);
}

/// The two group records `FUN_006d8ea5` adds for 0x3b, each by
/// `FUN_006d8658` with `FUN_006d6c77`: none past the tenth, the record
/// at the block's count and the count on.
fn lay_final_round_records(block: &mut [u8], table: &[(i16, i32)], below: &[i16], random: &mut Random) {
    for group in 0..2i16 {
        let count = i16::from_le_bytes([block[PLAYOFF_COUNT], block[PLAYOFF_COUNT + 1]]);
        if count >= 10 {
            break;
        }
        let rec = usize::try_from(count).unwrap_or(0) * PLAYOFF;
        lay_final_round_record(block, rec, group, table, below, random);
        block[PLAYOFF_COUNT..PLAYOFF_COUNT + 2].copy_from_slice(&(count + 1).to_le_bytes());
    }
}

/// Country 0x3b's play-off set-up on its own: its closed first league
/// split into the final round of the top eight, whose points start at
/// half theirs, and the relegation round of the bottom four with four
/// clubs from below (`FUN_00680706`), their places drawn.
fn set_up_final_round(records: &mut Records, country: u16, random: &mut Random) {
    let l = match closed(records, country, 0) {
        Some(c) => c,
        None => return,
    };
    // The original reads the order's top eight and bottom four whatever
    // the leagues hold; the replica needs the twelve places.
    if l.rows.len() < 12 {
        return;
    }
    let table: Vec<(i16, i32)> = l.rows.iter().map(|r| (r.team, r.points)).collect();
    let below = risers(records, country);
    if let Some(block) = records.block_mut(PLAYOFFS) {
        lay_final_round_records(block, &table, &below, random);
    }
}

/// Country 0x18's play-off set-up on its own: seven clubs drawn from
/// those who may come up (`FUN_00680706`, `FUN_00675630`), the riser
/// into the country block's +0x256 and the six with the first league's
/// sixteenth and seventeenth places into the two group records. The day's
/// dialog word the
/// original clears beside it (`DAT_00a3b4e6`) belongs to the relegation
/// dialog the replica has not.
pub fn set_up_play_off_groups(records: &mut Records, country: u16, random: &mut Random) {
    if country != GROUPS {
        return;
    }
    let below = risers(records, country);
    let table: Vec<i16> = match closed(records, country, 0) {
        Some(c) => c.rows.iter().map(|r| r.team).collect(),
        None => return,
    };
    // The original reads the order's first seven places and the table's
    // sixteenth and seventeenth whatever the leagues hold.
    if below.len() < 7 || table.len() < 17 {
        return;
    }
    let slot = records.countries.slot(usize::from(country));
    let riser = records.block_mut(PLAYOFFS).and_then(|b| lay_play_off_groups(b, &below, &table, random));
    if let (Some(riser), Some(b)) = (riser, records.block_mut(&format!("0x19f7fd0[{slot}]"))) {
        b[RISER..RISER + 2].copy_from_slice(&riser.to_le_bytes());
    }
}

/// The day's end look for the play-offs' set-up (`FUN_0062eac3`'s
/// `FUN_0062e8fb` over the main country's every league and each further
/// played country's first): on the day whose entry on the league's
/// calendar row (`FUN_00698f51`) is the league's last matchday
/// (`FUN_00692a30`'s word at +2), the country's play-offs stand up. Of
/// `FUN_006d645f`'s three countries 0x18 and 0x3b ask it of any of their
/// leagues ([`set_up_play_off_groups`], [`set_up_final_round`]), England
/// of its lower ones only (`FUN_0062e8bc`), which never meets it as a
/// further country ([`set_up_england`]).
pub fn set_up(records: &mut Records, calendar: &Calendar, day: usize, random: &mut Random) {
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    let mut countries: Vec<(u16, usize)> =
        (0..records.countries.leagues(usize::from(main)).max(0) as usize).map(|level| (main, level)).collect();
    let further = records.globals.more_countries();
    let more = usize::try_from(records.globals.more_count()).unwrap_or(0).min(further.len());
    countries.extend(further[..more].iter().filter_map(|&c| u16::try_from(c).ok()).map(|c| (c, 0)));
    for (country, level) in countries {
        if country != GROUPS && country != FINAL_ROUND && (country != ENGLAND || level == 0) {
            continue;
        }
        let (Some(row), Some(league)) = (calendar.row(country, level), League::of(records, country, level as u8)) else {
            continue;
        };
        let code = calendar.entry(row, day);
        if league.matchdays() != 0 && code as i32 == league.matchdays() as i32 {
            match country {
                GROUPS => set_up_play_off_groups(records, country, random),
                ENGLAND => set_up_england(records),
                _ => set_up_final_round(records, country, random),
            }
        }
        // `FUN_0062e9b7` behind `FUN_0062e8fb`, England's lower leagues'.
        if country == ENGLAND && code & 0x7f08_0000 == RELEGATION_DAY | DAY_DECIDES && code & 3 == 0 {
            set_up_england_final(records, level as u8);
        }
    }
}

/// A relegation day on a league row (`& 0x7f000000`, `FUN_0062a325`):
/// its matchday in the low six bits, its second game turned
/// (0x80000000), with 0x200000 a replay, a first game a replay may
/// follow (0x100000) or one that decides (0x80000). England's rows
/// play the semi-finals' first legs on day 324 (0x10000000), their
/// second on 334 (0x90080000) and the final on 338 (0x10080001).
const DAY_KIND: u32 = 0x7f00_0000;
const RELEGATION_DAY: u32 = 0x1000_0000;
const DAY_MATCHDAY: u32 = 0x3f;
const DAY_TURNED: u32 = 0x8000_0000;
const DAY_REPLAY: u32 = 0x0020_0000;
const DAY_REPLAYABLE: u32 = 0x0010_0000;
const DAY_DECIDES: u32 = 0x0008_0000;
/// A round-robin record's matchdays played (+0x1c, `FUN_006d72b6`), its
/// pairs of places (+0x60, eight bytes a matchday) and its scores
/// (+0xd0: 0x20 a home side, 4 an away one — the goals and the half's).
const PLAYOFF_PLAYED: usize = 0x1c;
const PLAYOFF_SCHEDULE: usize = 0x60;
const PLAYOFF_SCORES: usize = 0xd0;
/// A knock-out record's ties of a matchday (`FUN_006d73a3`): their count
/// from +0x2e and the first one's index from +0x32, a word a matchday.
const PLAYOFF_TIES: usize = 0x2e;
const PLAYOFF_FIRST_TIE: usize = 0x32;

/// The records a relegation day plays (`FUN_006d89ba`): England's the
/// one of the row's level, 0x18's and 0x3b's both groups; each only
/// where the block holds it (`FUN_006d8956` by `FUN_006d86ce`).
fn day_records(block: &[u8], country: u16, level: u8) -> Vec<usize> {
    let word = |at: usize| block.get(at..at + 2).map(|w| i16::from_le_bytes([w[0], w[1]]));
    let groups: &[i16] = match country {
        ENGLAND => &[0],
        GROUPS | FINAL_ROUND => &[0, 1],
        _ => return Vec::new(),
    };
    let count = word(PLAYOFF_COUNT).and_then(|c| usize::try_from(c).ok()).unwrap_or(0).min(10);
    groups
        .iter()
        .map(|&g| if country == ENGLAND { i16::from(level) } else { g })
        .filter_map(|g| {
            (0..count).map(|k| k * PLAYOFF).find(|&rec| word(rec) == Some(country as i16) && word(rec + PLAYOFF_LEVEL) == Some(g))
        })
        .collect()
}

/// A record's matchday as the day's match list (`FUN_006d73a3`) lays it
/// and the settlement writes it back (`FUN_006d9019` → `FUN_006d72b6`).
/// A round-robin record pairs its places by the matchday's bytes, the
/// first at home, each score into the home place's row at the away
/// place's column (`FUN_004a9330`: the goals, then the half's), and
/// counts the matchday played. A knock-out record plays the matchday's
/// ties (`FUN_006cc1c6`, the venue turned on a second game) and stores
/// each as a cup's (`FUN_006cc255`, [`crate::matches::score_tie`]). The
/// games are scored like the cup's; the match list's doping control and
/// the gates, crowds and reports of these games are left out.
fn play_record(rec: &mut [u8], code: u32, strength: &dyn Fn(u8, i16) -> [i16; 4], random: &mut Random) {
    use crate::matches::{HOME_EDGE, goals, score_tie};
    use crate::opponent::PAIRING;
    let word = |rec: &[u8], at: usize| rec.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    let matchday = (code & DAY_MATCHDAY) as usize;
    let country = rec[0];
    if rec[PLAYOFF_KNOCKOUT..PLAYOFF_KNOCKOUT + 4].iter().all(|&b| b == 0) {
        let teams = usize::try_from(word(rec, PLAYOFF_TEAMS)).unwrap_or(0).min(8);
        let day = PLAYOFF_SCHEDULE + matchday * 8;
        if day + 8 > PLAYOFF_SCORES {
            return;
        }
        for k in (0..teams).step_by(2) {
            let (h, a) = (usize::from(rec[day + k]), usize::from(rec[day + k + 1]));
            if h >= 8 || a >= 8 {
                continue;
            }
            let home = strength(country, word(rec, PLAYOFF_NUMBERS + h * 2));
            let away = strength(country, word(rec, PLAYOFF_NUMBERS + a * 2));
            let (hg, hh) = goals(home, away, HOME_EDGE, random);
            let (ag, ah) = goals(away, home, -HOME_EDGE, random);
            let at = PLAYOFF_SCORES + h * 0x20 + a * 4;
            rec[at..at + 4].copy_from_slice(&[hg, ag, hh, ah]);
        }
        rec[PLAYOFF_PLAYED..PLAYOFF_PLAYED + 2].copy_from_slice(&(matchday as i16 + 1).to_le_bytes());
        return;
    }
    let turned = code & DAY_TURNED != 0;
    let how = [turned, turned && code & DAY_REPLAY != 0, !turned && code & DAY_REPLAYABLE != 0, code & DAY_DECIDES != 0 || turned];
    let count = usize::try_from(word(rec, PLAYOFF_TIES + matchday * 2)).unwrap_or(0);
    let first = usize::try_from(word(rec, PLAYOFF_FIRST_TIE + matchday * 2)).unwrap_or(0);
    for k in first..first + count {
        let at = PLAYOFF_PAIRINGS + k * PAIRING;
        let Some(mut tie) = rec.get(at..at + PAIRING).and_then(|t| <[u8; PAIRING]>::try_from(t).ok()) else { continue };
        let side = |x: usize| strength(tie[x], i16::from_le_bytes([tie[x + 2], tie[x + 3]]));
        let (h, a) = if turned { (4, 0) } else { (0, 4) };
        let (home, away) = (side(h), side(a));
        score_tie(&mut tie, home, away, how, random);
        rec[at..at + PAIRING].copy_from_slice(&tie);
    }
}

/// The relegation days' matches (`FUN_0062a325` on a row whose day is
/// coded 0x10000000, `FUN_006d89ba`): with nothing on the calendar's
/// row 0 that day, the main country's leagues by level, then each
/// further country's first, play the matchday their records hold. A
/// club's strengths as the cup's ties take them, even where its record
/// carries none. Whether the day listed any such record.
pub fn play_day(records: &mut Records, calendar: &Calendar, day: usize, random: &mut Random) -> bool {
    let mut listed = false;
    if calendar.entry(0, day) & DAY_KIND != 0 {
        return listed;
    }
    for (country, level) in leagues_listed(records) {
        let Some(row) = calendar.row(country, usize::from(level)) else { continue };
        let code = calendar.entry(row, day);
        if code & DAY_KIND != RELEGATION_DAY {
            continue;
        }
        let Some(block) = records.block(PLAYOFFS) else { continue };
        for rec in day_records(block, country, level) {
            let Some(mut bytes) = records.block(PLAYOFFS).and_then(|b| b.get(rec..rec + PLAYOFF)).map(<[u8]>::to_vec) else {
                continue;
            };
            listed = true;
            let strength = |c: u8, number: i16| {
                u16::try_from(number)
                    .ok()
                    .and_then(|n| records.team(u16::from(c), n))
                    .map(|t| t.strengths())
                    .filter(|s| *s != [0; 4])
                    .unwrap_or(crate::matches::EVEN)
            };
            play_record(&mut bytes, code, &strength, random);
            if let Some(b) = records.block_mut(PLAYOFFS) {
                b[rec..rec + PLAYOFF].copy_from_slice(&bytes);
            }
        }
    }
    listed
}

/// The main country's leagues by level, then each further country's
/// first (`DAT_00b5cbb0`, `DAT_00b5cbb4`), as the day's list and its
/// end walk them.
fn leagues_listed(records: &Records) -> Vec<(u16, u8)> {
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    let mut leagues: Vec<(u16, u8)> =
        (0..records.countries.leagues(usize::from(main)).clamp(0, 0xff) as u8).map(|level| (main, level)).collect();
    let further = records.globals.more_countries();
    let more = usize::try_from(records.globals.more_count()).unwrap_or(0).min(further.len());
    leagues.extend(further[..more].iter().filter_map(|&c| u16::try_from(c).ok()).map(|c| (c, 0)));
    leagues
}

/// England's final drawn after the semi-finals' second legs
/// (`FUN_0062e9b7`: a lower league's row coded 0x10080000 in
/// `& 0x7f080000` with nought in the low two bits; `FUN_006d8fbe`,
/// `FUN_006d8abc`, `FUN_006d6f59`): the first semi-final's winner the
/// final's home side, the second's its away side, each side as
/// `FUN_00422a7c` copies it — the country byte, the byte behind it and
/// the club's word, the home side where the tie's +0xd is nought. The
/// day's dialog word beside it (`DAT_00a3b4e6`, 2) belongs to the
/// relegation dialog the replica has not.
fn set_up_england_final(records: &mut Records, level: u8) {
    let Some(block) = records.block_mut(PLAYOFFS) else { return };
    if let Some(&rec) = day_records(block, ENGLAND, level).first() {
        lay_england_final(block, rec);
    }
}

/// The final's two sides from the semi-finals' winners of the record at
/// `rec` ([`set_up_england_final`]).
fn lay_england_final(block: &mut [u8], rec: usize) {
    use crate::opponent::PAIRING;
    let tie = |k: usize| rec + PLAYOFF_PAIRINGS + k * PAIRING;
    for (semi, side) in [(0, 0), (1, 4)] {
        let t = tie(semi);
        let from = if block[t + 0xd] == 0 { t } else { t + 4 };
        let winner: [u8; 4] = [block[from], block[from + 1], block[from + 2], block[from + 3]];
        let to = tie(PLAYOFF_FINAL) + side;
        block[to..to + 4].copy_from_slice(&winner);
    }
}

/// Country 0x10's play-off record for a lower league as `FUN_006d656c`
/// lays it on the cleared record: the country and the level, a knock-out
/// (+8 one), the words at +0x2e to +0x34 at 2, 1, 0 and 2 as the original
/// sets them (no reader in the replica yet), and the two semi-finals from
/// the league's closed table (`FUN_00692045`, `FUN_007293ea`), each side
/// the country's byte and the club's word, the home side first: the third
/// against the sixth and the fourth against the fifth, in the fourth
/// league (`level` 3) the fourth against the seventh and the fifth
/// against the sixth. The final, the third tie, stays free.
fn lay_england_record(block: &mut [u8], rec: usize, level: i16, table: &[i16]) {
    clear_play_off(block, rec);
    let b = &mut block[rec..rec + PLAYOFF];
    let put = |b: &mut [u8], at: usize, v: i16| b[at..at + 2].copy_from_slice(&v.to_le_bytes());
    put(b, 0, ENGLAND as i16);
    put(b, PLAYOFF_LEVEL, level);
    b[PLAYOFF_KNOCKOUT..PLAYOFF_KNOCKOUT + 4].copy_from_slice(&1i32.to_le_bytes());
    for (at, v) in [(0x2e, 2), (0x30, 1), (0x32, 0), (0x34, 2)] {
        put(b, at, v);
    }
    let place = |p: usize| table.get(p).copied().unwrap_or(0);
    let semis = if level == 3 { [(3, 6), (4, 5)] } else { [(2, 5), (3, 4)] };
    for (k, (home, away)) in semis.into_iter().enumerate() {
        let tie = PLAYOFF_PAIRINGS + k * crate::opponent::PAIRING;
        b[tie] = ENGLAND as u8;
        put(b, tie + 2, place(home));
        b[tie + 4] = ENGLAND as u8;
        put(b, tie + 6, place(away));
    }
}

/// The three records `FUN_006d8ea5` adds for 0x10, its second, third and
/// fourth league's, each by `FUN_006d8658` with `FUN_006d656c`: none past
/// the tenth, the record at the block's count and the count on.
fn lay_england_records(block: &mut [u8], tables: &[Vec<i16>; 3]) {
    for (level, table) in (1..=3i16).zip(tables) {
        let count = i16::from_le_bytes([block[PLAYOFF_COUNT], block[PLAYOFF_COUNT + 1]]);
        if count >= 10 {
            break;
        }
        let rec = usize::try_from(count).unwrap_or(0) * PLAYOFF;
        lay_england_record(block, rec, level, table);
        block[PLAYOFF_COUNT..PLAYOFF_COUNT + 2].copy_from_slice(&(count + 1).to_le_bytes());
    }
}

/// England's play-off set-up as the main country: its three lower
/// leagues' knock-out records from their closed tables. Each of those
/// leagues' last matchdays brings one, a day they share three. The
/// original then has the semi-finals' four clubs of each note their
/// next matches (`FUN_006d8b15`'s `FUN_006d6f9f`, `FUN_006d649f`), as
/// the day's end does for every club after the set-up.
fn set_up_england(records: &mut Records) {
    let tables = [1u8, 2, 3].map(|level| {
        closed(records, ENGLAND, level).map(|c| c.rows.iter().map(|r| r.team).collect()).unwrap_or_default()
    });
    if let Some(block) = records.block_mut(PLAYOFFS) {
        lay_england_records(block, &tables);
    }
}

/// Country 0x10's four leagues as the main country (`FUN_006af8fd`). The
/// replica plays no relegation days yet, so a final stands free (both
/// sides the same) or its record is missing: the league's best placed
/// beyond the risers then goes up as the winner, the next as the loser.
fn england(records: &Records, moves: &mut Moves, order_of: &mut Orders) -> Option<[Vec<i16>; 4]> {
    let mut leagues = Vec::new();
    for level in 0..4 {
        leagues.push(Standing::of(&closed(records, ENGLAND, level)?));
    }
    let leagues: [Standing; 4] = leagues.try_into().ok()?;
    let finals = [1u8, 2, 3].map(|level| {
        let played = records.block(PLAYOFFS).and_then(|b| playoff_final(b, ENGLAND, level));
        played.filter(|(winner, loser)| winner != loser).unwrap_or_else(|| {
            let first = if level == 3 { 3 } else { 2 };
            let club = |k: usize| leagues[usize::from(level)].clubs.get(k).map_or(0, |c| c.0);
            (club(first), club(first + 1))
        })
    });
    let pool: Vec<i16> = (0..records.countries.team_count(usize::from(ENGLAND)).max(0))
        .filter(|&k| level(records, ENGLAND, k) == OUTSIDE)
        .collect();
    Some(move_england(&leagues, &finals, &pool, moves, order_of))
}

/// The rule itself over the four tables top down, each league's clubs
/// after the one above's as the original lays them out: the first's last
/// three go down and its fourth last when sent down; the second's top two
/// and its play-off's winner fill its places, the loser too when four went
/// down (the original books the slot after it, never written, as come up:
/// 0x6afe02, left out). The second keeps the clubs from above, its
/// play-off's clubs not gone up, then its own on till three short of its
/// size or a club sent down, the rest down; the third's top two and its
/// play-off's winner fill it, the loser while it is short. The third
/// keeps the like and its own on but its last four, which go down; the
/// fourth's top three and its play-off's winner fill it, the loser while
/// it is short. The fourth keeps the four from above, its play-off's
/// clubs not gone up and its own but the last, which goes out, and fills
/// from outside the leagues in the drawn order, each booked as come up.
fn move_england(
    leagues: &[Standing; 4],
    finals: &[(i16, i16); 3],
    pool: &[i16],
    moves: &mut Moves,
    order_of: &mut Orders,
) -> [Vec<i16>; 4] {
    let n = leagues.each_ref().map(|l| l.clubs.len());
    let rows: Vec<(i16, bool)> = leagues.iter().flat_map(|l| l.clubs.iter().copied()).collect();
    let team = |p: usize| rows.get(p).map_or(0, |r| r.0);
    let sent = |p: usize| rows.get(p).is_some_and(|r| r.1);
    let (s1, s2, s3) = (n[0], n[0] + n[1], n[0] + n[1] + n[2]);
    let end = s3 + n[3];
    // The last two of a league's next clubs, those its play-off sent up.
    let gone_up = |list: &[i16], size: usize| [size.wrapping_sub(2), size.wrapping_sub(1)].map(|k| list.get(k).copied());
    let mut next: [Vec<i16>; 4] = Default::default();
    let mut down = 0;
    for place in (n[0].saturating_sub(4)..n[0]).rev() {
        if sent(place) || place + 3 >= n[0] {
            next[1].push(team(place));
            down += 1;
            moves.relegate(0, team(place));
        }
    }
    next[0].extend((0..n[0].saturating_sub(if down == 4 { 4 } else { 3 })).map(team));
    for p in [s1, s1 + 1] {
        next[0].push(team(p));
        moves.promote(0, team(p));
    }
    let (won, lost) = finals[0];
    next[0].push(won);
    moves.promote(0, won);
    if down == 4 {
        next[0].push(lost);
    }
    let up = gone_up(&next[0], n[0]);
    next[1].extend((s1 + 2..s1 + 6).map(team).filter(|&t| !up.contains(&Some(t))));
    let mut p = s1 + 6;
    while (next[1].len() as isize) < n[1] as isize - 3 && !sent(p) {
        next[1].push(team(p));
        p += 1;
    }
    for p in p..s2 {
        next[2].push(team(p));
        moves.relegate(1, team(p));
    }
    for (level, top, from) in [(1, 2, s2), (2, 3, s3)] {
        for p in from..from + top {
            next[level].push(team(p));
            moves.promote(level, team(p));
        }
        let (won, lost) = finals[level];
        next[level].push(won);
        moves.promote(level, won);
        if next[level].len() != n[level] {
            next[level].push(lost);
            moves.promote(level, lost);
        }
        let up = gone_up(&next[level], n[level]);
        let below: Vec<i16> = (from + top..from + top + 4).map(team).filter(|&t| !up.contains(&Some(t))).collect();
        next[level + 1].extend(below);
        if level == 1 {
            next[2].extend((s2 + 6..s3.saturating_sub(4)).map(team));
            for p in s3.saturating_sub(4).max(s2 + 6)..s3 {
                next[3].push(team(p));
                moves.relegate(2, team(p));
            }
        }
    }
    next[3].extend((s3 + 7..end.saturating_sub(1)).map(team));
    for p in end.saturating_sub(1).max(s3 + 7)..end {
        moves.relegate(3, team(p));
    }
    let order = order_of(pool.len(), None);
    for &k in &order {
        if next[3].len() >= n[3] {
            break;
        }
        next[3].push(pool[k]);
        moves.promote(3, pool[k]);
    }
    next
}

/// A club of the Regionalligen's pool (`FUN_0068fb1e`): its region and
/// how far south it lies (team +0x924's bit, team +0x310).
#[derive(Clone, Copy)]
struct Placed {
    team: i16,
    region: i16,
    south: i16,
}

fn placed(records: &Records, team: i16) -> Placed {
    let t = u16::try_from(team).ok().and_then(|n| records.team(GERMANY, n));
    Placed {
        team,
        region: t.map_or(0, |t| i16::from(t.legal_form() & SOUTH != 0)),
        south: t.map_or(0, |t| t.map_at()[1]),
    }
}

/// The n-th best club of a Regionalliga that is no reserve team
/// (`FUN_006b3a90` from 2000, `FUN_006b39d1`): the k-th riser of the
/// four, two from each.
fn regional_riser(records: &Records, k: usize) -> i16 {
    let Some(l) = closed(records, GERMANY, (k / 2 + 2) as u8) else { return 0 };
    let n = k & 1;
    let mut left = n as isize;
    for row in l.rows.iter().take(l.teams) {
        if first_team(records, GERMANY, row.team).is_none() {
            left -= 1;
            if left < 0 {
                return row.team;
            }
        }
    }
    l.rows.get(n).map_or(0, |r| r.team)
}

/// A Regionalliga's season (`FUN_0069128a`): its clubs keyed by their
/// place, its best two that are no reserve team booked up, its staying
/// clubs into the pool — a reserve team only while its first team stays
/// in the top two leagues, else sent down — and its bottom four booked
/// down (a level 2 for both leagues, as the original books them).
fn regional(records: &Records, level: u8, keys: &mut [i16], pool: &mut Vec<Placed>, moves: &mut Moves) {
    let Some(l) = closed(records, GERMANY, level) else { return };
    let at = usize::from(level);
    for (place, row) in l.rows.iter().take(l.teams).enumerate() {
        if let Some(key) = usize::try_from(row.team).ok().and_then(|t| keys.get_mut(t)) {
            *key = place as i16 + 1;
        }
    }
    let mut up = 0;
    for row in l.rows.iter().take(l.teams) {
        if first_team(records, GERMANY, row.team).is_none() {
            moves.promote(at, row.team);
            up += 1;
            if up == l.up {
                break;
            }
        }
    }
    let mut place = 0;
    while place < l.first_down && !l.rows[place].sent_down() {
        let team = l.rows[place].team;
        if !moves.promoted(at, team) {
            match first_team(records, GERMANY, team) {
                None => pool.push(placed(records, team)),
                Some(first)
                    if !moves.forced_at(0, first) && !moves.forced_at(1, first) && !moves.relegated_at(1, first) =>
                {
                    pool.push(placed(records, team))
                }
                Some(_) => moves.force(1, team),
            }
        }
        place += 1;
    }
    let mut place = l.teams;
    while place > 0 {
        place -= 1;
        if place + 4 < l.teams {
            return;
        }
        let row = l.rows[place];
        if row.sent_down() {
            moves.force(1, row.team);
            continue;
        }
        if place < l.first_down {
            return;
        }
        moves.relegate(2, row.team);
    }
}

/// Moves `n` clubs from one region's candidates into the other's, the
/// nearest first: by how far south, ascending or descending, ties in
/// their order.
fn borrow(records: &Records, from: &mut Vec<i16>, to: &mut Vec<i16>, northernmost: bool) {
    let mut by: Vec<(i16, i16)> = from.iter().map(|&t| (placed(records, t).south, t)).collect();
    if northernmost {
        by.sort_by_key(|&(south, _)| south);
    } else {
        by.sort_by_key(|&(south, _)| std::cmp::Reverse(south));
    }
    for &(_, team) in by.iter().take(DRAWN_PER_REGION) {
        to.push(team);
        if let Some(k) = from.iter().position(|&t| t == team) {
            from.remove(k);
        }
    }
}

/// The original's exchange sort: each place takes the first of the rest
/// that comes before it, swapping as it goes.
fn exchange_sort<T>(items: &mut [T], before: impl Fn(&T, &T) -> bool) {
    for i in 0..items.len() {
        for j in i + 1..items.len() {
            if before(&items[j], &items[i]) {
                items.swap(i, j);
            }
        }
    }
}

/// Germany's four leagues from 2000 on (`FUN_006ae26f`).
fn germany(records: &Records, moves: &mut Moves, order_of: &mut Orders) -> Option<[Vec<i16>; 4]> {
    let (l0, l1) = (closed(records, GERMANY, 0)?, closed(records, GERMANY, 1)?);
    let mut pool: Vec<Placed> = Vec::new();
    let mut next1: Vec<i16> = Vec::new();
    let mut sent0 = 0;
    // The Bundesliga: its bottom down into the 2. Bundesliga, a club sent
    // down straight into the Regionalligen; the 2. Bundesliga's best up.
    let mut place = l0.teams as isize - 1;
    while place >= l0.teams as isize - BOTTOM as isize {
        let row = l0.rows[place as usize];
        if row.sent_down() {
            moves.force(0, row.team);
            moves.relegate(0, row.team);
            pool.push(placed(records, row.team));
            sent0 += 1;
        } else {
            if (place as usize) < l0.first_down {
                break;
            }
            moves.relegate(0, row.team);
            next1.push(row.team);
        }
        place -= 1;
    }
    let mut next0: Vec<i16> = l0.rows[..(place + 1).max(0) as usize].iter().map(|r| r.team).collect();
    let mut k = 0;
    while next0.len() < l0.teams && k < l1.rows.len() {
        let team = l1.rows[k].team;
        moves.promote(0, team);
        next0.push(team);
        k += 1;
    }
    // The 2. Bundesliga: its bottom into the Regionalligen — as many
    // fewer as the Bundesliga sent down —, the rest stays, and the
    // Regionalligen's best two each come up.
    let mut place = l1.teams as isize - 1;
    while place >= l1.teams as isize - BOTTOM as isize {
        let row = l1.rows[place as usize];
        if row.sent_down() {
            moves.force(0, row.team);
        } else if (place as usize) < l1.first_down + sent0 {
            break;
        }
        moves.relegate(1, row.team);
        pool.push(placed(records, row.team));
        place -= 1;
    }
    for row in l1.rows.iter().take((place + 1).max(0) as usize).skip(k) {
        next1.push(row.team);
    }
    let risen: [i16; 4] = std::array::from_fn(|k| regional_riser(records, k));
    for &team in &risen {
        moves.promote(1, team);
    }
    next1.extend(risen);
    // The Regionalligen: their staying clubs, the clubs from above and
    // eight from outside, four a region.
    let clubs = usize::try_from(records.countries.team_count(usize::from(GERMANY))).unwrap_or(0);
    let mut keys = vec![0i16; clubs];
    regional(records, 2, &mut keys, &mut pool, moves);
    regional(records, 3, &mut keys, &mut pool, moves);
    let (mut north, mut south): (Vec<i16>, Vec<i16>) = (Vec::new(), Vec::new());
    for team in 0..clubs as i16 {
        if level(records, GERMANY, team) <= 9 {
            continue;
        }
        let may = match first_team(records, GERMANY, team) {
            None => true,
            Some(first) => {
                level(records, GERMANY, first) < 2
                    && !moves.forced_at(0, first)
                    && !moves.forced_at(1, first)
                    && !moves.relegated_at(1, first)
            }
        };
        if !may {
            continue;
        }
        if placed(records, team).region == 0 {
            north.push(team);
        } else {
            south.push(team);
        }
        keys[team as usize] = FROM_OUTSIDE;
    }
    if north.len() < DRAWN_PER_REGION {
        borrow(records, &mut south, &mut north, true);
    }
    if south.len() < DRAWN_PER_REGION {
        borrow(records, &mut north, &mut south, false);
    }
    let order_north = order_of(north.len(), None);
    for &k in order_north.iter().take(DRAWN_PER_REGION) {
        moves.promote(2, north[k]);
        pool.push(placed(records, north[k]));
    }
    // The original draws the south's order into the same buffer, and its
    // fill below reads both regions through it.
    let order = order_of(south.len(), None);
    for &k in order.iter().take(DRAWN_PER_REGION) {
        moves.promote(3, south[k]);
        pool.push(placed(records, south[k]));
    }
    let (mut used_north, mut used_south, mut turn) = (DRAWN_PER_REGION, DRAWN_PER_REGION, 0);
    while pool.len() < REGIONAL_CLUBS {
        let take_north = |used: usize| used < north.len() && order.get(used).is_some_and(|&k| k < north.len());
        let take_south = |used: usize| used < south.len() && order.get(used).is_some_and(|&k| k < south.len());
        let north_first = turn % 2 == 0;
        if (north_first || !take_south(used_south)) && take_north(used_north) {
            let team = north[order[used_north]];
            moves.promote(2, team);
            pool.push(placed(records, team));
            used_north += 1;
        } else if take_south(used_south) {
            let team = south[order[used_south]];
            moves.promote(3, team);
            pool.push(placed(records, team));
            used_south += 1;
        } else {
            break;
        }
        turn += 1;
    }
    exchange_sort(&mut pool, |a, b| a.region < b.region || (a.region == b.region && a.south < b.south));
    let key = |p: &Placed| usize::try_from(p.team).ok().and_then(|t| keys.get(t)).copied().unwrap_or(0);
    let teams2 = closed(records, GERMANY, 2).map_or(LIST / 2 + 6, |l| l.teams).min(pool.len());
    let (north_league, south_league) = pool.split_at_mut(teams2);
    let teams3 = closed(records, GERMANY, 3).map_or(south_league.len(), |l| l.teams).min(south_league.len());
    exchange_sort(north_league, |a, b| key(a) < key(b));
    exchange_sort(&mut south_league[..teams3], |a, b| key(a) < key(b));
    let next2 = north_league.iter().map(|p| p.team).collect();
    let next3 = south_league[..teams3].iter().map(|p| p.team).collect();
    Some([next0, next1, next2, next3])
}

/// Next season's list into a league block's +0x52.
fn put_next(records: &mut Records, country: u16, level: u8, list: &[i16]) {
    let Some(name) = League::block_name(records, country, level) else { return };
    let Some(block) = records.block_mut(&name) else { return };
    for k in 0..LIST {
        let at = LEAGUE_FIELDS + NEXT + 2 * k;
        if let Some(w) = block.get_mut(at..at + 2) {
            w.copy_from_slice(&list.get(k).copied().unwrap_or(0).to_le_bytes());
        }
    }
}

/// The leagues drawn, by country and level.
pub type Drawn = Vec<(u16, u8)>;

/// Where the draws' random orders come from: `n` places in the order
/// they are taken, all of them (`None`, `FUN_00675630`) or only the
/// first `k` drawn (`Some(k)`, `FUN_00675698`).
pub type Orders<'a> = dyn FnMut(usize, Option<usize>) -> Vec<usize> + 'a;

/// The season's draw of every played country (`FUN_006b24f2`): its
/// books cleared and filled, next season's lists beside the current.
pub fn draw(records: &mut Records, random: &mut Random) -> Drawn {
    draw_with(records, &mut |n, k| match k {
        None => permutation(n, random),
        Some(k) => crate::cup_draw::choose(k, n, random),
    })
}

/// The same with the orders from `order_of`.
pub fn draw_with(records: &mut Records, order_of: &mut Orders) -> Drawn {
    let mut drawn = Drawn::new();
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    for country in crate::opponent::played_nations(records) {
        let mut moves = Moves::default();
        let lists: Vec<Vec<i16>> = if country == GERMANY && country == main {
            germany(records, &mut moves, order_of).map_or_else(Vec::new, |l| l.to_vec())
        } else if moves_two(country, main) {
            two_leagues(records, country, &mut moves, order_of).map_or_else(Vec::new, |l| l.to_vec())
        } else if country == ENGLAND && country == main {
            england(records, &mut moves, order_of).map_or_else(Vec::new, |l| l.to_vec())
        } else if country == FAR && country == main {
            far_leagues(records, &mut moves, order_of).map_or_else(Vec::new, |l| l.to_vec())
        } else if let Some(next) = [FINAL_ROUND, GROUPS]
            .contains(&country)
            .then(|| by_groups(records, country, &mut moves))
            .flatten()
        {
            vec![next]
        } else {
            single(records, country, &mut moves, order_of).into_iter().collect()
        };
        for (level, list) in lists.iter().enumerate() {
            put_next(records, country, level as u8, list);
            drawn.push((country, level as u8));
        }
        let slot = records.countries.slot(usize::from(country));
        if let Some(block) = records.block_mut(&format!("0x19f7fd0[{slot}]")) {
            moves.store(block);
        }
        record_moves(records, country, &moves.log);
    }
    drawn
}

/// A player's counts of promotions and relegations (R+0x350, +0x351).
const PROMOTIONS: usize = 0x350;
const RELEGATIONS: usize = 0x351;
/// The record lists of the players promoted and relegated most often with
/// the main country's clubs: twenty entries of 0xc bytes.
const MOST_PROMOTED: &str = "0xb06bb4";
const MOST_RELEGATED: &str = "0xb06a90";
const MOST: usize = 20;
const MOST_ENTRY: usize = 0xc;
/// Bit 31 of R+0x1b4: he is known by his nickname.
const BY_NICKNAME: u32 = 0x8000_0000;

/// An entry of a record list (`FUN_00723eaa`, `FUN_00723fdc`): his id,
/// his names — none and the nickname when he goes by it —, his club, the
/// count.
fn entry(player: &crate::records::Player, count: u8) -> [u8; MOST_ENTRY] {
    let (first, last) = if player.shown() & BY_NICKNAME != 0 {
        (0, player.nickname())
    } else {
        (player.first_name(), player.last_name())
    };
    let club = player.club();
    let mut e = [0u8; MOST_ENTRY];
    e[0..2].copy_from_slice(&player.id().to_le_bytes());
    e[2..4].copy_from_slice(&first.to_le_bytes());
    e[4..6].copy_from_slice(&last.to_le_bytes());
    e[6] = club[0];
    e[8..10].copy_from_slice(&u16::from(club[1]).to_le_bytes());
    e[10..12].copy_from_slice(&i16::from(count).to_le_bytes());
    e
}

/// Offers an entry to a record list (`CNormaleListe::FUN_006c58fe`, by
/// the count descending, `0x723f8f`): only one that beats the last; it
/// goes before the first it beats, over his own entry if he has one.
fn offer(list: &mut [u8], new: [u8; MOST_ENTRY]) {
    let count = |e: &[u8]| i16::from_le_bytes([e[10], e[11]]);
    let id = |e: &[u8]| u16::from_le_bytes([e[0], e[1]]);
    let at = |k: usize| k * MOST_ENTRY..(k + 1) * MOST_ENTRY;
    if list.len() < MOST * MOST_ENTRY || count(&new) <= count(&list[at(MOST - 1)]) {
        return;
    }
    let beats = (0..MOST).find(|&k| count(&new) > count(&list[at(k)])).unwrap_or(MOST);
    match (0..MOST).find(|&k| id(&list[at(k)]) == id(&new)) {
        None => {
            list.copy_within(beats * MOST_ENTRY..(MOST - 1) * MOST_ENTRY, (beats + 1) * MOST_ENTRY);
            list[at(beats)].copy_from_slice(&new);
        }
        Some(own) => {
            list[at(own)].copy_from_slice(&new);
            if beats < own {
                list.copy_within(beats * MOST_ENTRY..own * MOST_ENTRY, (beats + 1) * MOST_ENTRY);
                list[at(beats)].copy_from_slice(&new);
            }
        }
    }
}

const LAST_PERSON: u16 = 0x5db;

/// The squads of the season's promoted and relegated clubs count it
/// (`FUN_007104dc`, `FUN_00710373` per played country: `FUN_0071021f`,
/// `FUN_00710309`): every player one promotion or relegation more, and
/// with a club of the main country each offered to the record lists of
/// the most promotions and relegations. A promoted club with no human
/// trainer (club +0x8a) counts the promotion in its staff's careers too:
/// its trainer's, manager's and manager-trainer's person +0x44 one more
/// (`FUN_006b53ad` with kind 2, `FUN_00408e0a`) and its row anew in the
/// trainers' all-time list ([`crate::honours::credit`]).
pub fn count(records: &mut Records) {
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    for country in crate::opponent::played_nations(records) {
        let books = moves(records, country);
        for level in 0..books.up.len() {
            for (clubs, counter, list) in
                [(&books.up[level], PROMOTIONS, MOST_PROMOTED), (&books.down[level], RELEGATIONS, MOST_RELEGATED)]
            {
                for &club in clubs {
                    let Ok(number) = u16::try_from(club) else { continue };
                    let squad = records.team(country, number).map_or_else(Vec::new, |t| t.players());
                    if counter == PROMOTIONS {
                        let staff = records.team(country, number).filter(|t| t.humans()[0] == 0).map_or([0; 3], |t| t.staff());
                        for id in staff.into_iter().filter(|&id| id != 0 && id <= LAST_PERSON) {
                            crate::honours::credit(records, id, country, crate::honours::PROMOTION);
                        }
                    }
                    for &id in &squad {
                        if let Some(p) = records.player_mut(id) {
                            p.put::<u8>(counter, p.get::<u8>(counter).wrapping_add(1));
                        }
                    }
                    if country != main {
                        continue;
                    }
                    for &id in &squad {
                        let Some(p) = records.player(id) else { continue };
                        let n = p.get::<u8>(counter);
                        if n == 0 {
                            continue;
                        }
                        let new = entry(p, n);
                        if let Some(block) = records.block_mut(list) {
                            offer(block, new);
                        }
                    }
                }
            }
        }
    }
}

/// The clubs' record of moves, a played country's club by its place among
/// all teams (`FUN_00726382`: `0xb06cd8`, four i16 a club — its
/// promotions, and those into the first, second and third league;
/// `FUN_007264bf`: `0xb07558`, five — its relegations, and those out of
/// the first four), counted as the books take each move (`FUN_006b6a33`,
/// `FUN_006b6b22`), beyond the four a level the books keep as well. The
/// same moves count by country slot in the lists block (`FUN_00634d9c`:
/// 0xb1c508, 0x288 a slot, three i16 a club; `FUN_00634eff`: 0xb1d1b0,
/// 0x360 a slot, four), and a club up into the first or the second league
/// counts it in its history (`FUN_00640b2d`, `FUN_00640b9f`: the object
/// 0xa6d348, 0x80 a club, +0xc and +0xe).
const PROMOTION_RECORD: (&str, usize, usize) = ("0xb06cd8", 4, 3);
const RELEGATION_RECORD: (&str, usize, usize) = ("0xb07558", 5, 4);
const LISTS: &str = "0xb0b6b8";
const SLOT_PROMOTIONS: (usize, usize, usize, usize) = (0xb1c508 - 0xb0b6b8, 0x288, 6, 3);
const SLOT_RELEGATIONS: (usize, usize, usize, usize) = (0xb1d1b0 - 0xb0b6b8, 0x360, 8, 4);
const HISTORY: &str = "0xa6d348";
const HISTORY_CLUB: usize = 0x80;
const HISTORY_UP: [usize; 2] = [0xc, 0xe];

fn bump_word(block: &mut [u8], at: usize) {
    if let Some(w) = block.get_mut(at..at + 2) {
        let v = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
        w.copy_from_slice(&v.to_le_bytes());
    }
}

fn record_moves(records: &mut Records, country: u16, log: &[(bool, usize, i16)]) {
    let first = usize::try_from(records.countries.first_team(usize::from(country))).unwrap_or(0);
    let teams = records.countries.team_count(usize::from(country)).max(0);
    let slot = usize::from(records.countries.slot(usize::from(country)));
    for &(up, level, club) in log {
        if club < 0 || club >= teams {
            continue;
        }
        let (base, per_slot, per_club, kinds) = if up { SLOT_PROMOTIONS } else { SLOT_RELEGATIONS };
        if level < kinds
            && let Some(block) = records.block_mut(LISTS)
        {
            bump_word(block, base + slot * per_slot + club as usize * per_club + level * 2);
        }
        if let Some(&at) = HISTORY_UP.get(level).filter(|_| up)
            && let Some(block) = records.block_mut(HISTORY)
        {
            bump_word(block, (first + club as usize) * HISTORY_CLUB + at);
        }
        let (name, width, kinds) = if up { PROMOTION_RECORD } else { RELEGATION_RECORD };
        let Some(block) = records.block_mut(name) else { continue };
        let at = (first + club as usize) * width * 2;
        let mut add = |k: usize| {
            if let Some(w) = block.get_mut(at + 2 * k..at + 2 * k + 2) {
                let v = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
                w.copy_from_slice(&v.to_le_bytes());
            }
        };
        add(0);
        if level < kinds {
            add(1 + level);
        }
    }
}

/// The level a club plays next season by the drawn lists (`FUN_00692bf9`:
/// the league whose next list holds it — Germany from 2000 four at most —,
/// 10 in none, 0 for a country not played).
pub fn next_level(records: &Records, country: u16, team: i16) -> i16 {
    if !records.globals.played(country as i16) {
        return 0;
    }
    let mut leagues = records.countries.leagues(usize::from(country)).max(0);
    if country == GERMANY && records.globals.start_year() >= 2000 {
        leagues = leagues.min(4);
    }
    for level in 0..leagues as u8 {
        let Some(name) = League::block_name(records, country, level) else { continue };
        let Some(block) = records.block(&name) else { continue };
        let teams = usize::try_from(league_word(records, country, level, TEAMS)).unwrap_or(0).min(LIST);
        let found = (0..teams).any(|k| {
            let at = LEAGUE_FIELDS + NEXT + 2 * k;
            block.get(at..at + 2).is_some_and(|w| i16::from_le_bytes([w[0], w[1]]) == team)
        });
        if found {
            return i16::from(level);
        }
    }
    i16::from(OUTSIDE)
}

/// Next season's clubs of a league: its drawn list, or its list as it
/// stands when none is drawn.
pub fn next_list(records: &Records, country: u16, level: u8) -> Vec<i16> {
    let Some(block) = League::block_name(records, country, level).and_then(|name| records.block(&name)) else {
        return Vec::new();
    };
    let teams = usize::try_from(league_word(records, country, level, TEAMS)).unwrap_or(0).min(LIST);
    let read = |from: usize| -> Vec<i16> {
        (0..teams)
            .map(|k| {
                let at = LEAGUE_FIELDS + from + 2 * k;
                block.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
            })
            .collect()
    };
    let next = read(NEXT);
    if next.iter().all(|&t| t == 0) { read(CURRENT) } else { next }
}

/// The country's books, as its block keeps them.
pub fn moves(records: &Records, country: u16) -> Moves {
    let slot = records.countries.slot(usize::from(country));
    records.block(&format!("0x19f7fd0[{slot}]")).map_or_else(Moves::default, Moves::read)
}

/// The season's flags of every played country's clubs (`FUN_006b2543`:
/// `FUN_006b258c` for the main country, `FUN_006b290c` for the more,
/// `FUN_006b38ac`, `FUN_0063e0d1`): the first league's champion and
/// runner-up, the cup's winner and finalist, the promoted and the
/// relegated of every level booked — the more countries' of their first
/// level only —, and the sent down; they take team +0x110's bits of the
/// season, the others stay.
pub fn flag(records: &mut Records, tables: &TicketTables) {
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    // The main country's routine takes the new clubs of as many leagues
    // from its first as its block's count at +0x24 says (`FUN_006b258c`:
    // six for Germany's four) — the more countries' first leagues among
    // them have taken theirs when their own flags are reckoned.
    let early = {
        let slot = records.countries.slot(usize::from(main));
        let first = records.countries.first_league(usize::from(main));
        let count = records
            .block(&format!("0x19f7fd0[{slot}]"))
            .and_then(|b| b.get(MAIN_LEAGUES..MAIN_LEAGUES + 2))
            .map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
        first..first.saturating_add(count)
    };
    for country in crate::opponent::played_nations(records) {
        let clubs = usize::try_from(records.countries.team_count(usize::from(country))).unwrap_or(0);
        let mut flags = vec![0u16; clubs];
        let mut mark = |team: i16, flag: u16| {
            if let Some(f) = usize::try_from(team).ok().and_then(|t| flags.get_mut(t)) {
                *f |= flag;
            }
        };
        let switched = country != main && early.contains(&records.countries.first_league(usize::from(country)));
        let kept = if switched { swap_in_next(records, country) } else { None };
        let table = closed(records, country, 0);
        if let Some(old) = kept {
            put_current(records, country, &old);
        }
        if let Some(l) = table {
            if let Some(row) = l.rows.first() {
                mark(row.team, CHAMPION);
            }
            if let Some(row) = l.rows.get(1) {
                mark(row.team, RUNNER_UP);
            }
        }
        if let Some((winner, loser)) = u8::try_from(country).ok().and_then(|c| tickets::cup_final(records, c, tables)) {
            mark(winner as i16, CUP_WINNER);
            mark(loser as i16, CUP_FINALIST);
        }
        let books = moves(records, country);
        let levels = if country == main { 4 } else { 1 };
        for level in 0..levels {
            books.up[level].iter().for_each(|&t| mark(t, PROMOTED));
            books.down[level].iter().for_each(|&t| mark(t, RELEGATED));
        }
        books.forced.iter().flatten().for_each(|&t| mark(t, RELEGATED));
        if records.countries.kind(usize::from(country)) != 1 {
            continue;
        }
        for (number, &f) in flags.iter().enumerate().filter(|&(n, _)| n != NO_CLUB) {
            if let Some(team) = records.team_mut(country, number as u16) {
                team.put::<u16>(0x110, (team.get::<u16>(0x110) & !FLAGS_SET) | f);
            }
        }
    }
}

/// A country's first league with next season's clubs in its list; the
/// list it held, to put back.
fn swap_in_next(records: &mut Records, country: u16) -> Option<Vec<u8>> {
    let name = League::block_name(records, country, 0)?;
    let block = records.block_mut(&name)?;
    let (next, current) = (LEAGUE_FIELDS + NEXT, LEAGUE_FIELDS + CURRENT);
    let old = block.get(current..current + 2 * LIST)?.to_vec();
    block.copy_within(next..next + 2 * LIST, current);
    Some(old)
}

fn put_current(records: &mut Records, country: u16, list: &[u8]) {
    let Some(name) = League::block_name(records, country, 0) else { return };
    let Some(block) = records.block_mut(&name) else { return };
    let current = LEAGUE_FIELDS + CURRENT;
    if let Some(s) = block.get_mut(current..current + list.len()) {
        s.copy_from_slice(list);
    }
}

/// The drawn leagues take their new clubs (`FUN_006926aa` with
/// `FUN_0069238b`): next season's list becomes the league's list.
pub fn take(records: &mut Records, drawn: &Drawn) {
    for &(country, level) in drawn {
        let Some(name) = League::block_name(records, country, level) else { continue };
        let Some(block) = records.block_mut(&name) else { continue };
        let (next, current) = (LEAGUE_FIELDS + NEXT, LEAGUE_FIELDS + CURRENT);
        if block.len() >= next + 2 * LIST {
            block.copy_within(next..next + 2 * LIST, current);
        }
    }
}

/// The new season's clubs at their leagues (`FUN_00774088` per country
/// played): every club of a league at the league's level and its place in
/// the list, the first league's clubs one more season up there in the
/// lists block's count, every other club of the country at 10.
pub fn place(records: &mut Records) {
    for country in crate::opponent::played_nations(records) {
        let clubs = usize::try_from(records.countries.team_count(usize::from(country))).unwrap_or(0);
        let mut listed = vec![false; clubs];
        let slot = usize::from(records.countries.slot(usize::from(country)));
        for level in 0..records.countries.leagues(usize::from(country)).max(0) as u8 {
            let Some(league) = League::of(records, country, level) else { continue };
            let teams: Vec<i16> = (0..league.teams()).map(|i| league.team(i)).collect();
            if level == 0
                && let Some(block) = records.block_mut("0xb0b6b8")
            {
                for &team in &teams {
                    let at = TOP_SEASONS + usize::try_from(team).unwrap_or(0) * 4 + slot * TOP_SEASONS_SLOT;
                    if let Some(w) = block.get_mut(at..at + 2) {
                        let n = i16::from_le_bytes([w[0], w[1]]).wrapping_add(1);
                        w.copy_from_slice(&n.to_le_bytes());
                    }
                }
            }
            for (place, &team) in teams.iter().enumerate() {
                let Ok(number) = u16::try_from(team) else { continue };
                if let Some(t) = records.team_mut(country, number) {
                    t.set_level(level);
                    t.set_league_place(place as u8);
                }
                if let Some(l) = listed.get_mut(usize::from(number)) {
                    *l = true;
                }
            }
        }
        for (number, _) in listed.iter().enumerate().filter(|&(_, &l)| !l) {
            if let Some(t) = records.team_mut(country, number as u16) {
                t.set_level(OUTSIDE);
                t.set_league_place(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A person's promotions in his career, which [`crate::honours::credit`]
    /// counts up.
    const STAFF_PROMOTIONS: usize = 0x44;

    #[test]
    fn a_permutation_takes_every_place_once() {
        let mut random = Random::new(4);
        for n in [0, 1, 2, 7, 20] {
            let mut order = permutation(n, &mut random);
            order.sort_unstable();
            assert_eq!(order, (0..n).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_books_keep_four_a_level() {
        let mut moves = Moves::default();
        for team in 1..=6 {
            moves.relegate(2, team);
        }
        moves.promote(0, 9);
        moves.force(1, 3);
        assert_eq!(moves.down[2], [1, 2, 3, 4]);
        assert_eq!(moves.log.len(), 7, "the record of moves takes all six and the promotion");
        let mut block = vec![0xffu8; 0x300];
        moves.store(&mut block);
        assert_eq!(Moves::read(&block), moves);
        assert_eq!(block[DOWN_LISTS], 0xff, "a level's list past its count stands");
    }

    /// Country 0x14's two leagues as the main country (`FUN_006b07f0`):
    /// the first's sent down go out, the rest of its bottom down; the
    /// second goes down one fewer for that, and the sent down of the second
    /// book the first's club at their place.
    #[test]
    fn two_leagues_move_as_the_original() {
        let standing = |base: i16, first_down: usize, sent: &[usize]| Standing {
            first_down,
            clubs: (0..18).map(|k| (base + k as i16, sent.contains(&k))).collect(),
        };
        let (first, second) = (standing(0, 15, &[17]), standing(100, 15, &[]));
        let mut moves = Moves::default();
        let pool = [200, 201, 202, 203];
        let [next0, next1] = move_two(&first, &second, &pool, &mut moves, &mut |n, _| (0..n).rev().collect());
        assert_eq!(next0, (0..15).chain(100..103).collect::<Vec<i16>>());
        assert_eq!(moves.down[0], [17, 16, 15]);
        assert_eq!(moves.forced[0], [17]);
        assert_eq!(moves.up[0], [100, 101, 102]);
        assert_eq!(moves.down[1], [117, 116], "one fewer down for the first's sent down");
        assert_eq!(next1, [16, 15].into_iter().chain(103..116).chain([203, 202, 201]).collect::<Vec<i16>>());
        assert!(moves.up[1].is_empty(), "the clubs from below are booked as nothing");
        let (first, second) = (standing(0, 15, &[]), standing(100, 15, &[16]));
        let mut moves = Moves::default();
        let [_, next1] = move_two(&first, &second, &pool, &mut moves, &mut |n, _| (0..n).collect());
        assert_eq!(moves.forced[0], [16], "the first league's club at the sent down's place");
        assert_eq!(moves.down[1], [117, 116, 115]);
        assert_eq!(next1, [17, 16, 15].into_iter().chain(103..115).chain(200..203).collect::<Vec<i16>>());
    }

    /// Country 0x3f's two leagues as the main country (`FUN_006b122e`):
    /// four of the first's bottom down when all four go (a reserve team
    /// skipped among the risers), else three whatever their books; the
    /// second keeps its own but the promoted till three short, that club
    /// and those below booked down, a reserve whose first team went down
    /// down as well; three drawn from outside, no reserve whose first team
    /// plays the second league.
    #[test]
    fn country_0x3f_moves_two_leagues_as_the_original() {
        let standing = |base: i16, first_down: usize, sent: &[usize]| Standing {
            first_down,
            clubs: (0..12).map(|k| (base + k as i16, sent.contains(&k))).collect(),
        };
        // 102 is the reserve team of 9, 104 of 11, 300 of 5, 301 of 101.
        let parent = |t: i16| match t {
            102 => Some(9),
            104 => Some(11),
            300 => Some(5),
            301 => Some(101),
            302 => Some(10),
            _ => None,
        };
        let level = |t: i16| match t {
            0..=11 => 0,
            100..=111 => 1,
            _ => OUTSIDE,
        };
        let clubs = [300, 301, 302, 303, 304, 5, 105];
        let (first, second) = (standing(0, 8, &[]), standing(100, 9, &[]));
        let mut moves = Moves::default();
        let mut draws = Vec::new();
        let [next0, next1] = move_far(&first, &second, &clubs, &parent, &level, &mut moves, &mut |n, k| {
            draws.push((n, k));
            (0..n).rev().collect()
        });
        assert_eq!(moves.down[0], [11, 10, 9, 8]);
        assert_eq!(next0, (0..8).chain([100, 101, 103, 105]).collect::<Vec<i16>>());
        assert_eq!(moves.up[0], [100, 101, 103, 105]);
        assert_eq!(draws, [(4, Some(3))], "300 (its first stays up), 301 (its first came up), 303, 304");
        assert_eq!(moves.down[1], [102, 104, 110, 111], "the reserves of 9 and 11, then the last kept on");
        assert_eq!(next1, [8, 9, 10, 11, 106, 107, 108, 109, 110, 304, 303, 301]);
        // One fewer down: the first keeps all but three, the bottom three
        // head the second whatever their books.
        let first = standing(0, 10, &[]);
        let mut moves = Moves::default();
        let [next0, next1] =
            move_far(&first, &second, &clubs, &parent, &level, &mut moves, &mut |n, _| (0..n).collect());
        assert_eq!(moves.down[0], [11, 10]);
        assert_eq!(next0, (0..9).chain([100, 101, 103]).collect::<Vec<i16>>());
        assert_eq!(moves.down[1], [104, 109, 110, 111], "9 stays up: its reserve stays");
        assert_eq!(next1, [9, 10, 11, 102, 105, 106, 107, 108, 109, 300, 301, 303]);
    }

    /// Country 0x3b's final round and relegation round (`FUN_006b1920`)
    /// and country 0x18's two groups (`FUN_006b1c01`).
    #[test]
    fn the_play_off_groups_move_as_the_original() {
        let table = |teams: &[i16], sent: &[i16]| -> Vec<(i16, bool)> { teams.iter().map(|&t| (t, sent.contains(&t))).collect() };
        // 0..12 the first league, 8..12 in the relegation round with 20..24.
        let current: Vec<i16> = (0..12).collect();
        let final_round = table(&[3, 0, 1, 2, 4, 5, 6, 7], &[7]);
        let relegation = table(&[20, 9, 21, 8, 10, 22, 11, 23], &[]);
        let mut moves = Moves::default();
        let next = move_final_round(&final_round, &relegation, &current, 12, &mut moves);
        assert_eq!(next, [3, 0, 1, 2, 4, 5, 6, 20, 9, 21, 8, 10]);
        assert_eq!(moves.forced[0], [7]);
        assert_eq!(moves.up[0], [20, 21]);
        assert_eq!(moves.down[0], [7, 11]);
        // 0x18: the last sent down, the first group won from below, the
        // second by the league's seventeenth.
        let league = table(&(0..18).collect::<Vec<i16>>(), &[17]);
        let current: Vec<i16> = (0..18).collect();
        let groups = [table(&[30, 15, 31], &[]), table(&[16, 32, 33], &[])];
        let mut moves = Moves::default();
        let next = move_groups(&league, [&groups[0], &groups[1]], 40, &current, &mut moves);
        assert_eq!(next, (0..15).chain([40, 30, 16]).collect::<Vec<i16>>());
        assert_eq!(moves.forced[0], [17]);
        assert_eq!(moves.down[0], [17, 15]);
        assert_eq!(moves.up[0], [40, 30]);
        assert_eq!(moves.log, [(false, 0, 17), (true, 0, 40), (true, 0, 30), (false, 0, 15)]);
    }

    /// A play-off group's table from its record (`FUN_006d75a9` of kind
    /// 0): the points it starts from less three a penalty, each played
    /// game counted on both sides, sorted once a matchday is played.
    #[test]
    fn a_play_off_group_tables_its_record() {
        let mut rec = vec![0u8; PLAYOFF];
        let mut put = |at: usize, v: i16| rec[at..at + 2].copy_from_slice(&v.to_le_bytes());
        put(4, 4);
        for (i, (team, points)) in [(10, 0), (11, 2), (12, 0), (13, 5)].into_iter().enumerate() {
            put(0xc + 2 * i, team);
            put(0x1e + 2 * i, points);
        }
        put(0x1c, 1);
        rec[0xd0..].fill(0xff);
        // Matchday one: 0 against 1, 2 against 3; matchday two unplayed.
        rec[0x60..0x64].copy_from_slice(&[0, 1, 2, 3]);
        rec[0x68..0x6c].copy_from_slice(&[1, 0, 3, 2]);
        rec[0xd0 + 0x20 * 0 + 4 * 1..][..2].copy_from_slice(&[2, 1]);
        rec[0xd0 + 0x20 * 2 + 4 * 3..][..2].copy_from_slice(&[0, 0]);
        let rows = statistics::group_table(&rec, |team| if team == 13 { 1 } else { 0 });
        let got: Vec<(i16, i32, i32)> = rows.iter().map(|r| (r.team, r.points, r.games)).collect();
        // 13 starts from 5 less a penalty's three, then draws.
        assert_eq!(got, [(10, 3, 1), (13, 3, 1), (11, 2, 1), (12, 1, 1)]);
    }

    /// The set-up's two group records (twice `FUN_006d8658` with
    /// `FUN_006d69f8`): the order's first club as the riser, the other
    /// six with the closed table's sixteenth and seventeenth places as
    /// the groups' clubs, the standing rounds and free scores; the
    /// second group's order is drawn and wasted, and a second set-up,
    /// as another league's last matchday brings one, adds a second pair.
    #[test]
    fn the_set_up_lays_the_two_group_records() {
        let mut block = vec![0u8; PLAYOFF_COUNT + 2];
        let below: Vec<i16> = (100..118).collect();
        let table: Vec<i16> = (0..18).collect();
        let mut random = Random::new(11);
        let riser = lay_play_off_groups(&mut block, &below, &table, &mut random).unwrap();
        let mut check = Random::new(11);
        let order = permutation(below.len(), &mut check);
        permutation(below.len(), &mut check); // the second group's draw, wasted
        assert_eq!(riser, below[order[0]], "the order's first club is the riser");
        let seven: Vec<i16> = std::iter::once(riser).chain((1..7).map(|k| below[order[k]])).collect();
        assert!(seven.iter().all(|club| below.contains(club)));
        let mut distinct = seven;
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), 7, "seven different clubs from below");
        let word = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
        assert_eq!(word(PLAYOFF_COUNT), 2);
        for (rec, group) in [(0, 0usize), (PLAYOFF, 1)] {
            assert_eq!(word(rec), 0x18);
            assert_eq!(word(rec + 2), group as i16);
            assert_eq!(word(rec + 4), 4);
            assert_eq!(word(rec + 8), 0);
            let want = [
                table[15 + group],
                below[order[1 + group * 3]],
                below[order[2 + group * 3]],
                below[order[3 + group * 3]],
            ];
            for (k, &team) in want.iter().enumerate() {
                assert_eq!(word(rec + 0xc + k * 2), team, "group {group} place {k}");
            }
            assert_eq!(&block[rec + 0x1e..rec + 0x2e], &[0u8; 16], "the points start free");
            assert_eq!(&block[rec + 0x60..rec + 0x64], &[0, 1, 2, 3]);
            assert_eq!(&block[rec + 0x68..rec + 0x6c], &[2, 0, 3, 1]);
            assert_eq!(&block[rec + 0x70..rec + 0x74], &[0, 3, 1, 2]);
            assert!(block[rec + 0x74..rec + 0xd0].iter().all(|&b| b == 0), "no rounds past the third");
            assert!(block[rec + 0xd0..rec + PLAYOFF].iter().all(|&b| b == 0xff), "every score free");
        }
        lay_play_off_groups(&mut block, &below, &table, &mut random);
        let at = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
        assert_eq!(at(PLAYOFF_COUNT), 4);
        assert_eq!(at(2 * PLAYOFF + 2), 0, "the second pair stands behind the first");
    }

    /// The 0x3b set-up's two records (twice `FUN_006d8658` with
    /// `FUN_006d6c77`): the final round of the table's top eight with
    /// halved points, the relegation round of the four lowest places
    /// with four clubs from below at drawn places and points from
    /// nought, both with the standing fourteen rounds and free scores;
    /// a second set-up adds a second pair.
    #[test]
    fn the_set_up_lays_the_final_and_relegation_round() {
        let mut block = vec![0u8; PLAYOFF_COUNT + 2];
        let below: Vec<i16> = (100..112).collect();
        let table: Vec<(i16, i32)> = (0..12).map(|p| (p as i16, (12 - p) * 2 + 1)).collect();
        let mut random = Random::new(7);
        lay_final_round_records(&mut block, &table, &below, &mut random);
        let word = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
        assert_eq!(word(PLAYOFF_COUNT), 2);
        let mut check = Random::new(7);
        let drawn = drawn_four(below.len(), &mut check);
        assert!(drawn.iter().all(|&k| k < below.len()), "drawn places of the clubs from below");
        for (rec, group) in [(0, 0usize), (PLAYOFF, 1)] {
            assert_eq!(word(rec), 0x3b);
            assert_eq!(word(rec + 2), group as i16);
            assert_eq!(word(rec + 4), 8);
            assert_eq!(word(rec + 8), 0);
            for k in 0..8 {
                let want = if group == 0 {
                    table[k].0
                } else if k < 4 {
                    table[8 + k].0
                } else {
                    below[drawn[k - 4]]
                };
                assert_eq!(word(rec + 0xc + k * 2), want, "group {group} place {k}");
            }
            for k in 0..8 {
                let want = if group == 0 { ((table[k].1 + 1) >> 1) as i16 } else { 0 };
                assert_eq!(word(rec + 0x1e + k * 2), want, "group {group} place {k} starting points");
            }
            assert_eq!(&block[rec + 0x60..rec + 0xd0], FINAL_ROUND_ROUNDS.as_slice(), "the fourteen rounds");
            assert!(block[rec + 0xd0..rec + PLAYOFF].iter().all(|&b| b == 0xff), "every score free");
        }
        lay_final_round_records(&mut block, &table, &below, &mut random);
        let count = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
        assert_eq!(count(PLAYOFF_COUNT), 4);
        assert_eq!(count(2 * PLAYOFF + 2), 0, "the second pair stands behind the first");
    }

    /// England's set-up (`FUN_006d8ea5` for 0x10, three times
    /// `FUN_006d8658` with `FUN_006d656c`): a knock-out record for each
    /// lower league, the third against the sixth and the fourth against
    /// the fifth, the fourth league's fourth against its seventh and
    /// fifth against its sixth, the final free and read as unplayed; a
    /// second set-up stops at the tenth record.
    #[test]
    fn england_lays_its_three_knock_out_records() {
        let mut block = vec![0u8; PLAYOFF_COUNT + 2];
        let tables = [1i16, 2, 3].map(|level| (0..24).map(|p| level * 100 + p).collect::<Vec<i16>>());
        lay_england_records(&mut block, &tables);
        let word = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
        assert_eq!(word(PLAYOFF_COUNT), 3);
        for (k, level) in [1i16, 2, 3].into_iter().enumerate() {
            let rec = k * PLAYOFF;
            assert_eq!((word(rec), word(rec + 2), word(rec + 4)), (0x10, level, 0));
            assert_eq!(&block[rec + 8..rec + 0xc], &[1, 0, 0, 0], "a knock-out");
            assert_eq!([0x2e, 0x30, 0x32, 0x34].map(|at| word(rec + at)), [2, 1, 0, 2]);
            let first = if level == 3 { 3 } else { 2 };
            let semis = [(first, first + 3), (first + 1, first + 2)];
            for (t, (home, away)) in semis.into_iter().enumerate() {
                let tie = rec + 0x36 + t * 0xe;
                assert_eq!((block[tie], word(tie + 2)), (0x10, level * 100 + home), "level {level} tie {t} home");
                assert_eq!((block[tie + 4], word(tie + 6)), (0x10, level * 100 + away), "level {level} tie {t} away");
            }
            assert!(block[rec + 0x52..rec + 0x60].iter().all(|&b| b == 0), "the final stands free");
            assert!(block[rec + 0xd0..rec + PLAYOFF].iter().all(|&b| b == 0xff));
            assert_eq!(playoff_final(&block, ENGLAND, level as u8), Some((0, 0)), "read as both sides the same");
        }
        for _ in 0..3 {
            lay_england_records(&mut block, &tables);
        }
        let word = |at: usize| i16::from_le_bytes([block[at], block[at + 1]]);
        assert_eq!(word(PLAYOFF_COUNT), 10, "none past the tenth");
        assert_eq!(word(9 * PLAYOFF + 2), 1);
    }

    /// Country 0x10's four leagues as the main country (`FUN_006af8fd`):
    /// the first's last three down, the second's top two and its
    /// play-off's winner up; with a fourth sent down four down and the
    /// loser up as well, unbooked; the third's bottom four and the
    /// fourth's last out, one drawn from outside.
    #[test]
    fn country_0x10_moves_four_leagues_as_the_original() {
        let standing = |base: i16, size: usize, sent: &[usize]| Standing {
            first_down: size - 3,
            clubs: (0..size).map(|k| (base + k as i16, sent.contains(&k))).collect(),
        };
        let leagues = [standing(0, 20, &[]), standing(100, 24, &[]), standing(200, 24, &[]), standing(300, 24, &[])];
        let finals = [(104, 105), (203, 202), (305, 303)];
        let pool = [400, 401, 402, 403, 404, 405];
        let mut moves = Moves::default();
        let mut draws = Vec::new();
        let next = move_england(&leagues, &finals, &pool, &mut moves, &mut |n, k| {
            draws.push((n, k));
            (0..n).rev().collect()
        });
        let range = |r: std::ops::Range<i16>| r.collect::<Vec<i16>>();
        let mut want0 = range(0..17);
        want0.extend([100, 101, 104]);
        assert_eq!(next[0], want0);
        let mut want1 = vec![19, 18, 17, 102, 103, 105];
        want1.extend(range(106..121));
        want1.extend([200, 201, 203]);
        assert_eq!(next[1], want1);
        let mut want2 = vec![121, 122, 123, 202, 204, 205];
        want2.extend(range(206..220));
        want2.extend([300, 301, 302, 305]);
        assert_eq!(next[2], want2);
        let mut want3 = vec![220, 221, 222, 223, 303, 304, 306];
        want3.extend(range(307..323));
        want3.push(405);
        assert_eq!(next[3], want3);
        assert_eq!(moves.down, [vec![19, 18, 17], vec![121, 122, 123], vec![220, 221, 222, 223], vec![323]]);
        assert_eq!(moves.up, [vec![100, 101, 104], vec![200, 201, 203], vec![300, 301, 302, 305], vec![405]]);
        assert_eq!(draws, [(6, None)]);
        assert!(moves.forced.iter().all(Vec::is_empty), "nothing booked as sent down");
        // The fourth last sent down: four go down, the loser comes up too,
        // booked as nothing; the second keeps neither play-off club.
        let leagues = [standing(0, 20, &[16]), standing(100, 24, &[]), standing(200, 24, &[]), standing(300, 24, &[])];
        let mut moves = Moves::default();
        let next = move_england(&leagues, &finals, &pool, &mut moves, &mut |n, _| (0..n).collect());
        let mut want0 = range(0..16);
        want0.extend([100, 101, 104, 105]);
        assert_eq!(next[0], want0);
        assert_eq!(moves.down[0], [19, 18, 17, 16]);
        assert_eq!(moves.up[0], [100, 101, 104]);
        let mut want1 = vec![19, 18, 17, 16, 102, 103];
        want1.extend(range(106..121));
        want1.extend([200, 201, 203]);
        assert_eq!(next[1], want1);
        assert_eq!(next[3].last(), Some(&400));
    }

    /// England's play-offs played out (`FUN_006d73a3`, `FUN_006d72b6`,
    /// `FUN_006d6f59`): the semi-finals' first legs only stand, the
    /// second legs, the venue turned, decide; the final takes their
    /// winners, the first's at home, and its winner is the rule's; a
    /// group of four plays its three matchdays into its table.
    #[test]
    fn the_play_off_records_play_their_matchdays() {
        let mut block = vec![0u8; PLAYOFF_COUNT + 4];
        let table: Vec<i16> = (1..=8).collect();
        lay_england_record(&mut block, 0, 2, &table);
        block[PLAYOFF_COUNT..PLAYOFF_COUNT + 2].copy_from_slice(&1i16.to_le_bytes());
        let even = |_: u8, _: i16| crate::matches::EVEN;
        let mut random = Random::new(7);
        let tie = |k: usize| PLAYOFF_PAIRINGS + k * crate::opponent::PAIRING;
        let mut rec = block[..PLAYOFF].to_vec();
        play_record(&mut rec, 0x1000_0000, &even, &mut random);
        for k in 0..2 {
            assert_eq!(rec[tie(k) + 0xc], 0x20, "a first leg only stands");
        }
        assert_eq!(&rec[tie(2)..tie(2) + 0xe], &[0; 0xe], "the final is not played yet");
        play_record(&mut rec, 0x9008_0000, &even, &mut random);
        for k in 0..2 {
            assert_eq!(rec[tie(k) + 0xc] & 0x38, 0x38, "the second leg decides");
            assert!(rec[tie(k) + 0xd] <= 1);
        }
        block[..PLAYOFF].copy_from_slice(&rec);
        assert_eq!(day_records(&block, ENGLAND, 2), vec![0]);
        assert!(day_records(&block, ENGLAND, 1).is_empty(), "no record of the level");
        lay_england_final(&mut block, 0);
        let winner = |k: usize| {
            let t = tie(k) + if block[tie(k) + 0xd] == 0 { 2 } else { 6 };
            i16::from_le_bytes([block[t], block[t + 1]])
        };
        let (first, second) = (winner(0), winner(1));
        assert!([3, 6].contains(&first) && [4, 5].contains(&second), "the third against the sixth, the fourth against the fifth");
        assert_eq!(block[tie(2)], ENGLAND as u8);
        assert_eq!(i16::from_le_bytes([block[tie(2) + 2], block[tie(2) + 3]]), first);
        assert_eq!(i16::from_le_bytes([block[tie(2) + 6], block[tie(2) + 7]]), second);
        let mut rec = block[..PLAYOFF].to_vec();
        play_record(&mut rec, 0x1008_0001, &even, &mut random);
        block[..PLAYOFF].copy_from_slice(&rec);
        assert_eq!(rec[tie(2) + 0xc] & 0x28, 0x28, "the final stands decided");
        let (won, lost) = playoff_final(&block, ENGLAND, 2).unwrap();
        assert!(won != lost && [first, second].contains(&won) && [first, second].contains(&lost));

        let mut group = vec![0u8; PLAYOFF];
        clear_play_off(&mut group, 0);
        lay_group_record(&mut group, 0, 0, 16, &[21, 22, 23, 24, 25, 26]);
        for md in 0..3 {
            play_record(&mut group, 0x1000_0000 | md, &even, &mut random);
        }
        assert_eq!(group[PLAYOFF_PLAYED], 3);
        let rows = statistics::group_table(&group, |_| 0);
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|r| r.games == 3), "each plays the three others");
        assert_eq!(rows.iter().map(|r| r.goals_for).sum::<i32>(), rows.iter().map(|r| r.goals_against).sum::<i32>());
        let mut teams: Vec<i16> = rows.iter().map(|r| r.team).collect();
        teams.sort();
        assert_eq!(teams, vec![16, 21, 22, 23]);
    }

    /// The play-off final's winner and loser by its record (`FUN_006d86ce`,
    /// `FUN_006d857c`, `FUN_006d85f7`): the away side when +0xd is set.
    #[test]
    fn a_playoff_final_names_its_winner() {
        let mut block = vec![0u8; PLAYOFF_COUNT + 4];
        let put = |b: &mut [u8], at: usize, v: i16| b[at..at + 2].copy_from_slice(&v.to_le_bytes());
        for (k, level, won_away) in [(0, 2, false), (1, 1, true)] {
            let rec = k * PLAYOFF;
            put(&mut block, rec, 0x10);
            put(&mut block, rec + PLAYOFF_LEVEL, level);
            block[rec + PLAYOFF_KNOCKOUT] = 1;
            let tie = rec + PLAYOFF_PAIRINGS + PLAYOFF_FINAL * crate::opponent::PAIRING;
            put(&mut block, tie + 2, 10 + level);
            put(&mut block, tie + 6, 20 + level);
            block[tie + 0xd] = u8::from(won_away);
        }
        put(&mut block, PLAYOFF_COUNT, 2);
        assert_eq!(playoff_final(&block, 0x10, 1), Some((21, 11)));
        assert_eq!(playoff_final(&block, 0x10, 2), Some((12, 22)));
        assert_eq!(playoff_final(&block, 0x10, 3), None, "no record");
        assert_eq!(playoff_final(&block, 0x18, 1), None);
        block[PLAYOFF + PLAYOFF_KNOCKOUT] = 0;
        assert_eq!(playoff_final(&block, 0x10, 1), None, "a group's table is not built");
        put(&mut block, PLAYOFF_COUNT, 1);
        assert_eq!(playoff_final(&block, 0x10, 2), Some((12, 22)));
    }

    /// Country 0x1c moves its two leagues as 0x14 does, but only as the
    /// main country (`FUN_006af7a5`); other countries never.
    #[test]
    fn country_0x1c_moves_two_leagues_as_the_main_country() {
        assert!(moves_two(0x1c, 0x1c));
        assert!(moves_two(0x14, 0x14));
        assert!(!moves_two(0x1c, 0xe), "else the plain rule (`FUN_006b2212`)");
        assert!(!moves_two(0x10, 0x10), "0x10 has a rule of its own");
        assert!(!moves_two(0xe, 0xe));
    }

    /// The season's end over the original's pair (SeasonEnd364 →
    /// NewSeason000), the draws fed the original's own picks — the clubs
    /// its books and its new lists name as come from outside: every
    /// played league's next clubs, every country's books, every player's
    /// counts of promotions and relegations, the record lists of them and
    /// every club's season flags stand as the original's (the more countries' first
    /// leagues the main country's routine switched early reckoning their
    /// champion and runner-up through their new clubs, as there), every
    /// club's record of promotions and relegations, and
    /// after the new season's placing every club's level and place in its
    /// list, and the first leagues' count of seasons.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_promotes_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs, before) =
            (read("SeasonEnd364.an3"), read("NewSeason000.an3"), read("SeasonEnd364.an3"));
        let list = |r: &Records, c: u16, l: u8| -> Vec<i16> {
            League::of(r, c, l).map_or_else(Vec::new, |x| (0..x.teams()).map(|i| x.team(i)).collect())
        };
        // The original's picks, draw by draw in the order the draws come.
        let mut picks: Vec<Vec<i16>> = Vec::new();
        for country in crate::opponent::played_nations(&before) {
            let books = moves(&theirs, country);
            if country == GERMANY {
                for (level, booked) in [(2u8, &books.up[2]), (3, &books.up[3])] {
                    let old: Vec<i16> = [1u8, 2, 3].iter().flat_map(|&l| list(&before, GERMANY, l)).collect();
                    let mut p: Vec<i16> = booked[2..].to_vec();
                    let more: Vec<i16> =
                        list(&theirs, GERMANY, level).into_iter().filter(|t| !old.contains(t) && !p.contains(t)).collect();
                    p.extend(more);
                    picks.push(p);
                }
            } else {
                picks.push(books.up[0].clone());
            }
        }
        let mut draws = picks.into_iter();
        let pools = candidate_pools(&before);
        let mut k = 0;
        draw_with(&mut ours, &mut |n, _| {
            let wanted = draws.next().unwrap_or_default();
            let pool = &pools[k];
            k += 1;
            assert_eq!(pool.len(), n, "draw {k}'s candidates");
            let mut order: Vec<usize> = wanted.iter().filter_map(|w| pool.iter().position(|t| t == w)).collect();
            assert_eq!(order.len(), wanted.len(), "draw {k}: every pick among the candidates");
            let rest: Vec<usize> = (0..n).filter(|i| !order.contains(i)).collect();
            order.extend(rest);
            order
        });
        for country in crate::opponent::played_nations(&before) {
            let levels = if country == GERMANY { 4 } else { 1 };
            for level in 0..levels {
                let name = League::block_name(&ours, country, level).unwrap();
                let b = ours.block(&name).unwrap();
                let teams = list(&theirs, country, level).len();
                let next: Vec<i16> = (0..teams)
                    .map(|k| i16::from_le_bytes([b[LEAGUE_FIELDS + NEXT + 2 * k], b[LEAGUE_FIELDS + NEXT + 2 * k + 1]]))
                    .collect();
                assert_eq!(next, list(&theirs, country, level), "{country} league {level}'s next clubs");
            }
            assert_eq!(moves(&ours, country), moves(&theirs, country), "{country}'s books");
        }
        // Every club's record of moves, the moves beyond the books' four
        // a level counted too, by slot as well, and its history.
        for name in [PROMOTION_RECORD.0, RELEGATION_RECORD.0, HISTORY] {
            let (x, y) = (ours.block(name).unwrap(), theirs.block(name).unwrap());
            assert!(x == y, "{name}: {} bytes differ", (0..x.len()).filter(|&k| x[k] != y[k]).count());
            assert_ne!(x, before.block(name).unwrap(), "{name} moved");
        }
        for (base, per_slot, _, _) in [SLOT_PROMOTIONS, SLOT_RELEGATIONS] {
            let (x, y) = (ours.block(LISTS).unwrap(), theirs.block(LISTS).unwrap());
            assert_eq!(x[base..base + 5 * per_slot], y[base..base + 5 * per_slot], "the lists block at {base:#x}");
            let was = before.block(LISTS).unwrap();
            assert_ne!(was[base..base + 5 * per_slot], y[base..base + 5 * per_slot], "{base:#x} moved");
        }
        count(&mut ours);
        for country in crate::opponent::played_nations(&before) {
            for n in 0..ours.countries.team_count(usize::from(country)) as u16 {
                for id in before.team(country, n).unwrap().players() {
                    let (x, y) = (ours.player(id).unwrap(), theirs.player(id).unwrap());
                    let counts = |p: &crate::records::Player| (p.get::<u8>(PROMOTIONS), p.get::<u8>(RELEGATIONS));
                    if before.player(id).unwrap().birthday() == y.birthday() {
                        assert_eq!(counts(x), counts(y), "player {id}'s promotions and relegations");
                    }
                }
            }
        }
        // The promoted clubs' staff count it in their careers.
        let mut moved = 0;
        for id in 1..=usize::from(LAST_PERSON).min(ours.persons.len() - 1) {
            let (x, y) = (ours.persons[id].get::<i16>(STAFF_PROMOTIONS), theirs.persons[id].get::<i16>(STAFF_PROMOTIONS));
            assert_eq!(x, y, "person {id}'s promotions");
            moved += i32::from(x != before.persons[id].get::<i16>(STAFF_PROMOTIONS));
        }
        assert!(moved > 20, "{moved} staff promoted");
        for country in crate::opponent::played_nations(&before) {
            let rows = crate::statistics::successful_trainers(&theirs, country);
            assert_eq!(crate::statistics::successful_trainers(&ours, country), rows, "{country}'s all-time trainers");
        }
        for list in [MOST_PROMOTED, MOST_RELEGATED] {
            let (x, y) = (ours.block(list).unwrap(), theirs.block(list).unwrap());
            for k in 0..MOST * MOST_ENTRY {
                if k % MOST_ENTRY != 7 {
                    assert_eq!(x[k], y[k], "{list} entry {} byte {}", k / MOST_ENTRY, k % MOST_ENTRY);
                }
            }
            assert_ne!(&x[..2], &[0, 0], "{list} filled");
        }
        let data = crate::data::Data::load(&dir).unwrap();
        flag(&mut ours, &data.rules.forecast.tickets);
        for country in crate::opponent::played_nations(&before) {
            for n in 0..ours.countries.team_count(usize::from(country)) as u16 {
                let (x, y) = (ours.team(country, n).unwrap(), theirs.team(country, n).unwrap());
                let season = |t: &crate::records::Team| t.get::<u16>(0x110) & 0x378f;
                assert_eq!(season(x), season(y), "club {country}/{n}'s season flags");
            }
        }
        let drawn: Drawn = crate::opponent::played_nations(&before)
            .into_iter()
            .flat_map(|c| (0..if c == GERMANY { 4 } else { 1 }).map(move |l| (c, l)))
            .collect();
        take(&mut ours, &drawn);
        let slots: Vec<usize> =
            crate::opponent::played_nations(&before).iter().map(|&c| usize::from(before.countries.slot(c.into()))).collect();
        let seasons = |r: &Records| -> Vec<u8> {
            let b = r.block("0xb0b6b8").unwrap();
            slots
                .iter()
                .flat_map(|&s| (0..TOP_SEASONS_SLOT / 4).map(move |k| TOP_SEASONS + s * TOP_SEASONS_SLOT + 4 * k))
                .flat_map(|at| [b[at], b[at + 1]])
                .collect()
        };
        let top_before = seasons(&ours);
        place(&mut ours);
        // The clubs' classes of the new season by their new places.
        crate::settlement::set_classes(&mut ours);
        for country in crate::opponent::played_nations(&before) {
            for n in 0..ours.countries.team_count(usize::from(country)) as u16 {
                let at = crate::settlement::CLASS_AT;
                let (x, y) = (ours.team(country, n).unwrap(), theirs.team(country, n).unwrap());
                assert_eq!(x.get::<u8>(at), y.get::<u8>(at), "club {country}/{n}'s class");
            }
        }
        assert_ne!(seasons(&ours), top_before);
        assert_eq!(seasons(&ours), seasons(&theirs), "the first leagues' seasons");
        for country in crate::opponent::played_nations(&before) {
            for n in 0..ours.countries.team_count(usize::from(country)) as u16 {
                let (x, y) = (ours.team(country, n).unwrap(), theirs.team(country, n).unwrap());
                assert_eq!((x.level(), x.league_place()), (y.level(), y.league_place()), "club {country}/{n}");
            }
        }
    }

    /// Every draw's candidates in the order the draw sees them, as the
    /// rules take them from the closed season (the draws come Germany's
    /// two regions first, then the more countries one each).
    fn candidate_pools(records: &Records) -> Vec<Vec<i16>> {
        let mut pools = Vec::new();
        for country in crate::opponent::played_nations(records) {
            if country == GERMANY {
                let mut moves = Moves::default();
                let _ = germany(records, &mut moves, &mut |n, _| (0..n).collect());
                // The regions' candidates: clubs outside the leagues by
                // region, as `germany` collects them before its draws.
                let relegated1 = moves.down[1].clone();
                let (mut north, mut south) = (Vec::new(), Vec::new());
                for team in 0..records.countries.team_count(usize::from(GERMANY)) as i16 {
                    if level(records, GERMANY, team) <= 9 {
                        continue;
                    }
                    let may = first_team(records, GERMANY, team)
                        .is_none_or(|f| level(records, GERMANY, f) < 2 && !relegated1.contains(&f));
                    if may {
                        if placed(records, team).region == 0 { north.push(team) } else { south.push(team) }
                    }
                }
                pools.push(north);
                pools.push(south);
            } else {
                pools.push(risers(records, country));
            }
        }
        pools
    }
}
