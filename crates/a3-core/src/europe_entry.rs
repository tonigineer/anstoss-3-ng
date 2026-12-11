//! The season's end enters next season's European cups (`FUN_0041ac69(0)`,
//! the entrants' object `CDatenEuropapokal` at 0x8e7c88).
//!
//! Every country of Europe gives its places first (`FUN_00422b88`): a
//! country kept in short its table's eight clubs, a cup winner drawn of its
//! first six and its seventh as the finalist; a played country its closed
//! first league's eight (`FUN_00423559` from its archive), its cup's winner
//! and finalist by their season flags, the gaps filled from its league's
//! list. By the five seasons of the European ranking (`FUN_00423dc1`) the
//! countries then fill the lists in turn: the Champions League's sixteen
//! seeds — its holder, the six best countries' runners-up, the champions
//! as far as they go —, its 32 qualifiers — the six best's thirds, the
//! three best's fourths, the next nine's runners-up, champions again —, the
//! UEFA cup's direct entrants up to 36 (39 in the game's first season) —
//! its holder, fifths and sixths, fourths and thirds by rank, the cup
//! winners or their finalists — and its 82 qualifiers, and the Intertoto
//! cup's two lists of 12 and 24 from the places left. A club stands in one
//! list at most; the Intertoto takes no club of a played country that has
//! not entered it (team +0x13d). The world cup's opponent is drawn among
//! South America's clubs (`FUN_0063f804`). Each played country's books
//! keep its clubs by cup (`FUN_006b3b92`).
//!
//! A new game enters its first season's cups the same way
//! (`FUN_0041ac69(1)`) but from what its files say of last season: a kept
//! country's champion and cup winner from `Internat.sav`'s `EUROSIEGER`,
//! a played country's places by its clubs' honours, the countries in the
//! ranking's order as it stands, and no Intertoto lists.

use crate::random::Random;
use crate::records::Records;

/// The entrants' block (from the object's +0x20): the lists' counts, the
/// UEFA cup's limit, the lists, the holders, the world cup's opponent and
/// every country's places.
pub(crate) const ENTRANTS: &str = "0x8e7c88";
const SEEDS: List = List { count: 0x00, at: 0x12, most: 16 };
const QUALIFIERS: List = List { count: 0x02, at: 0x92, most: 32 };
const UEFA: List = List { count: 0x04, at: 0x112, most: i16::MAX };
const UEFA_QUALIFIERS: List = List { count: 0x06, at: 0x2b2, most: 82 };
const INTERTOTO_A: List = List { count: 0x0e, at: 0x43a, most: 24 };
const INTERTOTO_B: List = List { count: 0x10, at: 0x49a, most: 20 };
/// The Intertoto's second list, which joins its second round
/// ([`crate::europe_rounds::intertoto_results`]).
pub(crate) const INTERTOTO_B_AT: usize = INTERTOTO_B.at;
const LISTS: [List; 6] = [SEEDS, QUALIFIERS, UEFA, UEFA_QUALIFIERS, INTERTOTO_A, INTERTOTO_B];
const UEFA_LIMIT: usize = 0x08;
const COUNTS: [usize; 9] = [0x00, 0x02, 0x04, 0x06, 0x08, 0x0a, 0x0c, 0x0e, 0x10];
const HOLDERS_KEPT: usize = 0x6fa;
const CLEARED: [(usize, usize); 3] = [(0x6fa, 0xe), (0x4ca, 0x230), (0x708, 0xe)];
const WORLD_OPPONENT: usize = 0x708 + 4;
const PLACES: usize = 0x716;
const PLACE_ROW: usize = 12;
const PLACE_COUNTRIES: usize = 0x75;
/// A place's slots: the first eight, the cup's winner and finalist.
const WINNER: usize = 8;
const FINALIST: usize = 9;

/// The holders of the European cups (`DAT_00ae6dd4`): the Champions
/// League's, a second (read in 1999 only) and the UEFA cup's, a country
/// byte and a club word each.
const HOLDERS: &str = "0xae6dd4";
/// The default holders' countries when none is known.
const UEFA_DEFAULT: u8 = 6;
const UEFA_DIRECT: i16 = 0x24;
const UEFA_DIRECT_FIRST: i16 = 0x27;
const INTERTOTO_B_FILLED: i16 = 12;
const INTERTOTO_A_FILLED: i16 = 24;
/// The European ranking (`DAT_00b5d1a8`): 37 rows of 0x24 — the country,
/// its total, its seasons' points.
const RANKING_AT: usize = 0xb5d1a8;
const RANKING_ROW: usize = 0x24;
const RANKED: usize = 0x25;
/// The row's running season, the last of its six (+8 … +0x20).
const RANKING_SEASON: usize = 0x20;
/// A club of a played country has entered the Intertoto cup (team +0x13d).
const INTERTOTO_ENTERED: usize = 0x13d;
/// The season flags a cup's winner and finalist take (team +0x110).
const CUP_WINNER: u16 = 0x1000;
const CUP_FINALIST: u16 = 0x2000;
/// The world cup's country whose champion meets Europe's, if it keeps
/// teams (`DAT_00ae62f4`, the countries by `DAT_0089e1a8`), and else the
/// clubs abroad (`0x1a28dd8[k]`, forty of them, their country and number at
/// +0x14) of these countries.
const WORLD_COUNTRY: usize = 0xae62f4;
const WORLD_COUNTRIES_WITH_TEAMS: [i16; 5] = [4, 7, 8, 0x21, 0x45];
const ABROAD: usize = 0x28;
const ABROAD_COUNTRY: usize = 0x14;
const SOUTH_AMERICA: [u8; 5] = [4, 7, 8, 0x21, 0x46];
const WORLD_DEFAULT: u8 = 8;
/// The title flag of a club's season (team +0x110 bit 1), and the
/// honours a new game's files give the runner-up and the UEFA cup's
/// clubs.
const TITLE: u16 = 1;
const RUNNER_UP: u16 = 2;
const FOR_UEFA: u16 = 0x10;
/// The country block's European books (from the object's +0x20): the
/// counts of the Champions League's, a fourth unused, the UEFA cup's and the
/// Intertoto's clubs, then their lists.
const BOOK_COUNTS: [usize; 4] = [0x1ac, 0x1ae, 0x1b0, 0x1b2];
const BOOK_CHAMPIONS: usize = 0x1b4;
const BOOK_UEFA: usize = 0x1c0;
const BOOK_INTERTOTO: usize = 0x1ca;
const COUNTRY_CLUBS: usize = 0x22;
const COUNTRY_PLACES: usize = 0x26;

#[derive(Clone, Copy)]
struct List {
    count: usize,
    at: usize,
    most: i16,
}

fn word(b: &[u8], at: usize) -> i16 {
    b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]))
}

fn put_word(b: &mut [u8], at: usize, v: i16) {
    if let Some(w) = b.get_mut(at..at + 2) {
        w.copy_from_slice(&v.to_le_bytes());
    }
}

/// The entrants as the season's end builds them.
struct Entrants<'a> {
    block: Vec<u8>,
    records: &'a Records,
}

impl Entrants<'_> {
    fn count(&self, list: List) -> i16 {
        word(&self.block, list.count)
    }

    fn entries(&self, list: List) -> impl Iterator<Item = (u8, i16)> + '_ {
        (0..self.count(list).max(0) as usize)
            .map(move |k| (self.block[list.at + 4 * k], word(&self.block, list.at + 4 * k + 2)))
    }

    /// Whether a club cannot enter: none, out of its country's clubs, or in
    /// a list already (`FUN_00419a20`).
    fn barred(&self, country: u8, team: i16) -> bool {
        if country == 0 || team < 0 {
            return true;
        }
        if i32::from(team) >= self.records.countries.team_count(usize::from(country)) as i32 {
            return true;
        }
        LISTS.iter().any(|&l| self.entries(l).any(|e| e == (country, team)))
    }

    fn push(&mut self, list: List, country: u8, team: i16) {
        let n = self.count(list).max(0) as usize;
        let at = list.at + 4 * n;
        if at + 4 <= self.block.len() {
            self.block[at] = country;
            put_word(&mut self.block, at + 2, team);
        }
        put_word(&mut self.block, list.count, n as i16 + 1);
    }

    /// Adds a club to a list: 0 taken, 1 the list full (or an Intertoto
    /// club not entered), -1 barred (`FUN_00419c9b` and its kin).
    fn add(&mut self, list: List, country: u8, team: i16) -> i32 {
        if self.barred(country, team) {
            return -1;
        }
        let full = if list.at == UEFA.at {
            self.count(UEFA_QUALIFIERS) >= word(&self.block, UEFA_LIMIT)
        } else {
            self.count(list) >= list.most
        };
        if full {
            return 1;
        }
        if (list.at == INTERTOTO_A.at || list.at == INTERTOTO_B.at)
            && self.records.globals.played(i16::from(country))
            && !entered_intertoto(self.records, country, team)
        {
            return 1;
        }
        self.push(list, country, team);
        0
    }

    fn place(&self, country: u8, slot: usize) -> i16 {
        let at = PLACES + usize::from(country) * PLACE_ROW + slot;
        i16::from(self.block.get(at).copied().unwrap_or(0xff) as i8)
    }

    fn set_place(&mut self, country: usize, slot: usize, team: i16) {
        let at = PLACES + country * PLACE_ROW + slot;
        if let Some(b) = self.block.get_mut(at) {
            *b = team as u8;
        }
    }
}

/// Whether a played country's club has entered the Intertoto cup
/// (`FUN_006414ff`).
fn entered_intertoto(records: &Records, country: u8, team: i16) -> bool {
    u16::try_from(team)
        .ok()
        .and_then(|t| records.team(u16::from(country), t))
        .is_some_and(|t| t.get::<u8>(INTERTOTO_ENTERED) != 0)
}

/// The countries by their last five seasons of the ranking, the best first
/// (`FUN_00423dc1`): the rows' second to sixth season summed, an exchange
/// sort; the unranked rows behind, country 0.
fn ranked(records: &Records) -> Vec<u8> {
    let g = &records.globals;
    let mut rows: Vec<(u8, f32)> = (0..RANKED)
        .map(|k| RANKING_AT + k * RANKING_ROW)
        .filter(|&at| g.get::<i16>(at) != 0)
        .map(|at| {
            let sum = (1..6).fold(0.0f32, |s, k| s + f32::from_bits(g.get::<u32>(at + 8 + 4 * k)));
            (g.get::<i16>(at) as u8, sum)
        })
        .collect();
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if rows[i].1 < rows[j].1 {
                rows.swap(i, j);
            }
        }
    }
    let mut countries: Vec<u8> = rows.into_iter().map(|r| r.0).collect();
    countries.resize(RANKED, 0);
    countries
}

/// The champion and cup winner of every kept country as a new game's
/// files have them (`Internat.sav`'s `EUROSIEGER`, `FUN_0068a5c1` into the
/// program's table `DAT_008ea150`, two bytes a country, not saved): none
/// is club 0 and 0.
pub type Winners = [[u8; 2]; PLACE_COUNTRIES];

/// Reads `EUROSIEGER` from `Internat.sav` in `dir`: a count, then a country
/// word and its champion's and cup winner's bytes each; the entry of the
/// world cup's country (`DAT_00ae62f4`) is skipped.
pub fn read_winners(dir: &std::path::Path, records: &Records) -> std::io::Result<Winners> {
    let file = a3_files::sav::Section::read(&crate::world::find(dir, "Internat.sav")?)?;
    let mut winners = [[0; 2]; PLACE_COUNTRIES];
    let Some(section) = file.child("EUROSIEGER") else { return Ok(winners) };
    let skipped = records.countries.get::<i16>(WORLD_COUNTRY);
    let value = |k: usize| section.number(k).unwrap_or(0);
    for n in 0..value(0).max(0) as usize {
        let country = value(1 + 3 * n) as i16;
        if country == skipped {
            continue;
        }
        if let Some(w) = usize::try_from(country).ok().and_then(|c| winners.get_mut(c)) {
            *w = [value(2 + 3 * n) as u8, value(3 + 3 * n) as u8];
        }
    }
    Ok(winners)
}

/// The season's end enters next season's European cups (`FUN_0041ac69(0)`).
pub fn qualify(records: &mut Records, random: &mut Random) {
    enter(records, random, None);
}

/// The countries give their places a first time as the season's flags
/// are taken (`FUN_00422b88(0)` in `FUN_006b2e88`, between the all-time
/// tables and the flags): the kept countries draw their cup winners, the
/// played ones place by the flags as they stand. The entry clears them
/// and gives them anew ([`qualify`]), so what lasts of this pass is its
/// draws.
pub fn give_places(records: &mut Records, random: &mut Random) {
    let Some(block) = records.block(ENTRANTS).map(<[u8]>::to_vec) else { return };
    let mut e = Entrants { block, records };
    places(&mut e, random, None);
    let block = e.block;
    if let Some(b) = records.block_mut(ENTRANTS) {
        b.copy_from_slice(&block);
    }
}

/// A new game enters its first season's European cups (`FUN_0041ac69(1)`,
/// in the calculation's case 0): the kept countries' places from their
/// winners, the played ones' by their clubs' honours, the lists by the
/// ranking as it stands, no Intertoto.
pub fn qualify_new_game(records: &mut Records, winners: &Winners, random: &mut Random) {
    enter(records, random, Some(winners));
}

fn enter(records: &mut Records, random: &mut Random, winners: Option<&Winners>) {
    let Some(block) = records.block(ENTRANTS).map(<[u8]>::to_vec) else { return };
    let mut e = Entrants { block, records };
    // The lists start empty, the holders' and the opponent's fields, the
    // Intertoto's tail and every country's places cleared
    // (`FUN_00419956`).
    for (at, len) in CLEARED {
        if let Some(b) = e.block.get_mut(at..at + len) {
            b.fill(0);
        }
    }
    world_opponent(&mut e, random);
    for at in COUNTS {
        put_word(&mut e.block, at, 0);
    }
    if let Some(b) = e.block.get_mut(PLACES..PLACES + PLACE_COUNTRIES * PLACE_ROW) {
        b.fill(0xff);
    }
    places(&mut e, random, winners);
    fill_lists(&mut e, winners.is_some());
    let block = e.block;
    if let Some(b) = records.block_mut(ENTRANTS) {
        b.copy_from_slice(&block);
    }
    books(records);
}

/// The lists filled from the countries' places by the ranking, with the
/// holders kept beside them. A new game's (`new_game`) take the ranking's
/// rows as they stand, unsorted, its year 1999 also the second holder
/// (`DAT_00ae6dd8`), and leave the Intertoto empty.
fn fill_lists(e: &mut Entrants, new_game: bool) {
    let holders = e.records.block(HOLDERS).map(<[u8]>::to_vec).unwrap_or_else(|| vec![0; 12]);
    let main = e.records.globals.main_country() as u8;
    let year = e.records.globals.start_year();
    // The holders kept beside the lists: a missing one's country stands
    // in as the main country's (the Champions League's) or 6 (the UEFA
    // cup's), its club 0. A new game of 1999 keeps the second holder as
    // the UEFA cup's.
    let uefa_kept = if new_game && year == 1999 { 4 } else { 8 };
    let mut kept = [holders[0], holders[1], holders[2], holders[3], 0, 0, 0, 0];
    kept[4..].copy_from_slice(&holders[uefa_kept..uefa_kept + 4]);
    if kept[0] == 0 {
        kept[..4].copy_from_slice(&[main, holders[1], 0, 0]);
    }
    if kept[4] == 0 {
        kept[4..].copy_from_slice(&[UEFA_DEFAULT, holders[uefa_kept + 1], 0, 0]);
    }
    if let Some(b) = e.block.get_mut(HOLDERS_KEPT..HOLDERS_KEPT + 8) {
        b.copy_from_slice(&kept);
    }
    let rank = if new_game {
        let g = &e.records.globals;
        (0..RANKED).map(|k| g.get::<i16>(RANKING_AT + k * RANKING_ROW) as u8).collect()
    } else {
        ranked(e.records)
    };
    let c = |k: usize| rank.get(k).copied().unwrap_or(0);
    let holder = (holders[0], i16::from_le_bytes([holders[2], holders[3]]));
    if holder.0 != 0 {
        e.add(SEEDS, holder.0, holder.1);
    }
    for k in 0..6 {
        e.add(SEEDS, c(k), e.place(c(k), 1));
    }
    let mut champions = 0;
    while champions < RANKED && e.count(SEEDS) != SEEDS.most {
        e.add(SEEDS, c(champions), e.place(c(champions), 0));
        champions += 1;
    }
    let mut thirds = 0;
    while thirds < 6 {
        e.add(QUALIFIERS, c(thirds), e.place(c(thirds), 2));
        thirds += 1;
    }
    let mut fourths = 0;
    while fourths < 3 {
        e.add(QUALIFIERS, c(fourths), e.place(c(fourths), 3));
        fourths += 1;
    }
    let mut runners_up = 6;
    while runners_up < 15 {
        e.add(QUALIFIERS, c(runners_up), e.place(c(runners_up), 1));
        runners_up += 1;
    }
    while champions < RANKED && e.count(QUALIFIERS) != QUALIFIERS.most {
        e.add(QUALIFIERS, c(champions), e.place(c(champions), 0));
        champions += 1;
    }
    let limit = if e.records.globals.seasons() == 1 { UEFA_DIRECT_FIRST } else { UEFA_DIRECT };
    put_word(&mut e.block, UEFA_LIMIT, limit);
    // A new game up to 1999 enters both holders it knows, the second one
    // first.
    if new_game && year <= 1999 {
        e.add(UEFA, holders[4], i16::from_le_bytes([holders[6], holders[7]]));
    }
    e.add(UEFA, holders[8], i16::from_le_bytes([holders[10], holders[11]]));
    let mut sixths = 0;
    while sixths < 3 {
        e.add(UEFA, c(sixths), e.place(c(sixths), 5));
        sixths += 1;
    }
    let mut fifths = 0;
    while fifths < 8 {
        e.add(UEFA, c(fifths), e.place(c(fifths), 4));
        fifths += 1;
    }
    for _ in 0..4 {
        e.add(UEFA, c(fourths), e.place(c(fourths), 3));
        fourths += 1;
    }
    for _ in 0..3 {
        e.add(UEFA, c(thirds), e.place(c(thirds), 2));
        thirds += 1;
    }
    let mut cups = 0;
    while cups < RANKED && e.count(UEFA) != limit {
        if e.add(UEFA, c(cups), e.place(c(cups), WINNER)) != 0 {
            e.add(UEFA, c(cups), e.place(c(cups), FINALIST));
        }
        cups += 1;
    }
    while cups < RANKED {
        if e.add(UEFA_QUALIFIERS, c(cups), e.place(c(cups), WINNER)) != 0 {
            e.add(UEFA_QUALIFIERS, c(cups), e.place(c(cups), FINALIST));
        }
        cups += 1;
    }
    while champions < RANKED {
        e.add(UEFA_QUALIFIERS, c(champions), e.place(c(champions), 0));
        champions += 1;
    }
    while runners_up < RANKED {
        e.add(UEFA_QUALIFIERS, c(runners_up), e.place(c(runners_up), 1));
        runners_up += 1;
    }
    while thirds < RANKED && e.add(UEFA_QUALIFIERS, c(thirds), e.place(c(thirds), 2)) != 1 {
        thirds += 1;
    }
    while fourths < RANKED && e.add(UEFA_QUALIFIERS, c(fourths), e.place(c(fourths), 3)) != 1 {
        fourths += 1;
    }
    if new_game {
        return;
    }
    // The Intertoto takes the places left, country by country, each list
    // from the highest place it has not reached there.
    let (mut sevenths, mut eighths) = (0usize, 0usize);
    let mut k = 0usize;
    let mut steps = 0;
    while e.count(INTERTOTO_B) < INTERTOTO_B_FILLED && steps < 4 * RANKED {
        intertoto_step(e, &c, k, INTERTOTO_B, [&mut fourths, &mut fifths, &mut sixths, &mut sevenths], None);
        k += 1;
        steps += 1;
    }
    k = 0;
    while e.count(INTERTOTO_A) < INTERTOTO_A_FILLED && k < RANKED {
        intertoto_step(e, &c, k, INTERTOTO_A, [&mut fourths, &mut fifths, &mut sixths, &mut sevenths], Some(&mut eighths));
        k += 1;
    }
    k = 0;
    steps = 0;
    while e.count(INTERTOTO_A) < INTERTOTO_A_FILLED && steps < 4 * RANKED {
        intertoto_step(e, &c, k, INTERTOTO_A, [&mut fourths, &mut fifths, &mut sixths, &mut sevenths], Some(&mut eighths));
        k += 1;
        steps += 1;
    }
}

/// One country's turn at an Intertoto list: the fourth if its fourths are
/// not past it, else the fifth, the sixth, the seventh (and for the second
/// list the eighth), the mark of the place taken moving past it.
fn intertoto_step(
    e: &mut Entrants,
    c: &dyn Fn(usize) -> u8,
    k: usize,
    list: List,
    marks: [&mut usize; 4],
    eighths: Option<&mut usize>,
) {
    let [fourths, fifths, sixths, sevenths] = marks;
    let country = c(k);
    if k < *fourths {
        if k < *fifths {
            if k < *sixths {
                match eighths {
                    None => {
                        if *sevenths <= k {
                            e.add(list, country, e.place(country, 6));
                            *sevenths = k + 1;
                        }
                    }
                    Some(eighths) => {
                        if k < *sevenths {
                            if *eighths <= k {
                                e.add(list, country, e.place(country, 7));
                                *eighths = k + 1;
                            }
                        } else {
                            e.add(list, country, e.place(country, 6));
                            *sevenths = k + 1;
                        }
                    }
                }
            } else {
                e.add(list, country, e.place(country, 5));
                *sixths = k + 1;
            }
        } else {
            e.add(list, country, e.place(country, 4));
            *fifths = k + 1;
        }
    } else {
        e.add(list, country, e.place(country, 3));
        *fourths = k + 1;
    }
}

/// The world cup's opponent (`FUN_0063f804`): the champion of its country
/// if that keeps teams, else one of South America's clubs abroad, drawn.
fn world_opponent(e: &mut Entrants, random: &mut Random) {
    let records = e.records;
    let country = records.countries.get::<i16>(WORLD_COUNTRY);
    if country > 0 && WORLD_COUNTRIES_WITH_TEAMS.contains(&country) {
        let n = records.countries.team_count(country as usize).max(0) as u16;
        if let Some(t) = (0..n).find(|&t| records.team(country as u16, t).is_some_and(|t| t.get::<u16>(0x110) & TITLE != 0)) {
            e.block[WORLD_OPPONENT] = country as u8;
            put_word(&mut e.block, WORLD_OPPONENT + 2, t as i16);
            return;
        }
    }
    let clubs: Vec<(u8, u8)> = (0..ABROAD)
        .filter_map(|k| records.block(&format!("0x1a28dd8[{k}]")))
        .map(|b| (b.get(ABROAD_COUNTRY).copied().unwrap_or(0), b.get(ABROAD_COUNTRY + 1).copied().unwrap_or(0)))
        .filter(|(c, _)| SOUTH_AMERICA.contains(c))
        .collect();
    if clubs.is_empty() {
        e.block[WORLD_OPPONENT] = WORLD_DEFAULT;
        put_word(&mut e.block, WORLD_OPPONENT + 2, 0);
    } else {
        let (country, team) = clubs[random.below(clubs.len() as u32) as usize];
        e.block[WORLD_OPPONENT] = country;
        put_word(&mut e.block, WORLD_OPPONENT + 2, i16::from(team));
    }
}

/// Every country's places (`FUN_00422b88`; a new game's with its
/// `winners`).
fn places(e: &mut Entrants, random: &mut Random, winners: Option<&Winners>) {
    for country in 1..PLACE_COUNTRIES {
        let records = e.records;
        if records.countries.kind(country) != 2 || !records.countries.has_teams(country) {
            continue;
        }
        if let Some(winners) = winners {
            new_kept_places(e, country, winners[country]);
            continue;
        }
        let table = crate::statistics::other_table(records, country as u16);
        if table.len() < 8 {
            continue;
        }
        for (slot, row) in table.iter().enumerate() {
            e.set_place(country, slot, row.0);
        }
        let drawn = random.below(6) as usize;
        e.set_place(country, WINNER, table[drawn].0);
        e.set_place(country, FINALIST, table[6].0);
    }
    for country in crate::opponent::played_nations(e.records) {
        played_places(e, country, winners.is_some());
    }
}

/// A kept country's places in a new game (`FUN_00422b88(1)`, no draw): its
/// champion first and its cup winner, its table's clubs that are neither
/// for the next five and the finalist; then a cup winner who is the
/// champion gives way to club 1 (or 0 when the champion is club 0), and
/// the five after the champion are its first clubs that are neither.
fn new_kept_places(e: &mut Entrants, country: usize, [champion, cup]: [u8; 2]) {
    let count = e.records.countries.team_count(country);
    e.set_place(country, 0, i16::from(champion));
    e.set_place(country, WINNER, i16::from(cup));
    // `FUN_0068161f` holds for every kept country; `FUN_00681520` its
    // table of eight.
    let table = crate::statistics::other_table(e.records, country as u16);
    let mut row = 0;
    for slot in [1, 2, 3, 4, 5, FINALIST] {
        while row < 8 {
            let club = table.get(row).map_or(-1, |r| r.0);
            row += 1;
            if club != i16::from(champion) && club != i16::from(cup) {
                e.set_place(country, slot, club);
                break;
            }
        }
    }
    // LAB_00422fc1: the five over again, by number.
    let place = |e: &Entrants, slot: usize| e.place(country as u8, slot);
    if place(e, 0) == place(e, WINNER) {
        e.set_place(country, WINNER, if place(e, 0) == 0 { 1 } else { 0 });
    }
    let mut club = 0;
    for slot in 1..6 {
        // The first two searches start from club 0, the others go on from
        // where the last one stopped.
        if slot <= 2 {
            club = 0;
        }
        let taken: Vec<usize> = [0, WINNER].into_iter().chain(1..slot).collect();
        while club < count {
            if taken.iter().all(|&s| place(e, s) != club) {
                e.set_place(country, slot, club);
                break;
            }
            club += 1;
        }
    }
}

/// A played country's places (`FUN_00423559(country, new_game)`): at the
/// season's end its closed first league's eight from its archive, in a new
/// game its champion (honours bit 1), runner-up (bit 2) and its first four
/// for the UEFA cup (bit 0x10) in its clubs' order; its cup's winner and
/// finalist by their flags, the gaps from its first league's list.
fn played_places(e: &mut Entrants, country: u16, new_game: bool) {
    let records = e.records;
    let c = usize::from(country);
    let slot = records.countries.slot(c);
    let Some(block) = records.block(&format!("0x19f7fd0[{slot}]")) else { return };
    let clubs = word(block, COUNTRY_CLUBS).max(0) as u16;
    if !new_game {
        let archived: Vec<u8> = block.get(COUNTRY_PLACES..COUNTRY_PLACES + 8).map_or_else(|| vec![0xff; 8], <[u8]>::to_vec);
        for (k, &t) in archived.iter().enumerate() {
            e.set_place(c, k, i16::from(t as i8));
        }
    }
    let mut for_uefa = 0;
    for t in 0..clubs {
        let flags = records.team(country, t).map_or(0, |t| t.get::<u16>(0x110));
        if flags & CUP_WINNER != 0 {
            e.set_place(c, WINNER, t as i16);
        }
        if flags & CUP_FINALIST != 0 {
            e.set_place(c, FINALIST, t as i16);
        }
        if !new_game {
            continue;
        }
        if flags & TITLE != 0 {
            e.set_place(c, 0, t as i16);
        } else if flags & RUNNER_UP != 0 {
            e.set_place(c, 1, t as i16);
        } else if flags & FOR_UEFA != 0 {
            if for_uefa < 4 {
                e.set_place(c, 2 + for_uefa, t as i16);
            }
            for_uefa += 1;
        }
    }
    let list = crate::opponent::League::of(records, country, 0)
        .map(|l| (0..l.teams()).map(|p| l.team(p)).collect::<Vec<i16>>())
        .unwrap_or_default();
    let place = |e: &Entrants, k: usize| e.place(country as u8, k);
    if (0..6).any(|k| place(e, k) == -1) {
        for &t in &list {
            if (0..6).any(|k| place(e, k) == t) {
                continue;
            }
            if let Some(k) = (0..6).find(|&k| place(e, k) == -1) {
                e.set_place(c, k, t);
            }
        }
    }
    if place(e, WINNER) == -1 || place(e, FINALIST) == -1 {
        for &t in &list {
            if place(e, WINNER) == t || place(e, FINALIST) == t {
                continue;
            }
            if place(e, WINNER) == -1 {
                e.set_place(c, WINNER, t);
            } else if place(e, FINALIST) == -1 {
                e.set_place(c, FINALIST, t);
            }
        }
    }
}

/// A country's European clubs as its block books them, the club numbers
/// of the Champions League's, the UEFA cup's and the Intertoto's — as
/// many as their counts say, as many as each list holds at most
/// (`FUN_0068099d` copies them with the block's object for
/// `CEuropapokalteilnehmer::FUN_00499677`).
pub fn booked(records: &Records, country: u16) -> [Vec<i16>; 3] {
    const MOST: [usize; 3] = [6, 5, 4];
    let slot = records.countries.slot(usize::from(country));
    let Some(block) = records.block(&format!("0x19f7fd0[{slot}]")) else { return Default::default() };
    let lists = [(BOOK_COUNTS[0], BOOK_CHAMPIONS), (BOOK_COUNTS[2], BOOK_UEFA), (BOOK_COUNTS[3], BOOK_INTERTOTO)];
    std::array::from_fn(|k| {
        let (count, at) = lists[k];
        let n = usize::try_from(word(block, count)).unwrap_or(0).min(MOST[k]);
        (0..n).map(|i| word(block, at + 2 * i)).collect()
    })
}

/// Each played country's books of its European clubs (`FUN_006b3ca4`,
/// `FUN_006b3b92`): every club in the Champions League's lists, then those
/// of the UEFA cup's not booked already, and the Intertoto's.
fn books(records: &mut Records) {
    let Some(entrants) = records.block(ENTRANTS).map(<[u8]>::to_vec) else { return };
    let listed = |list: List, country: u8, team: i16| {
        (0..word(&entrants, list.count).max(0) as usize)
            .any(|k| entrants[list.at + 4 * k] == country && word(&entrants, list.at + 4 * k + 2) == team)
    };
    for country in crate::opponent::played_nations(records) {
        let slot = records.countries.slot(usize::from(country));
        let Some(block) = records.block_mut(&format!("0x19f7fd0[{slot}]")) else { continue };
        for at in BOOK_COUNTS {
            put_word(block, at, 0);
        }
        let clubs = word(block, COUNTRY_CLUBS).max(0);
        let c = country as u8;
        let booked = |b: &[u8], count: usize, at: usize, t: i16| (0..word(b, count).max(0) as usize).any(|k| word(b, at + 2 * k) == t);
        for t in 0..clubs {
            if (listed(SEEDS, c, t) || listed(QUALIFIERS, c, t))
                && !booked(block, BOOK_COUNTS[0], BOOK_CHAMPIONS, t)
            {
                let n = word(block, BOOK_COUNTS[0]);
                put_word(block, BOOK_CHAMPIONS + 2 * n as usize, t);
                put_word(block, BOOK_COUNTS[0], n + 1);
            }
            if (listed(UEFA, c, t) || listed(UEFA_QUALIFIERS, c, t))
                && !booked(block, BOOK_COUNTS[0], BOOK_CHAMPIONS, t)
                && !booked(block, BOOK_COUNTS[2], BOOK_UEFA, t)
            {
                let n = word(block, BOOK_COUNTS[2]);
                put_word(block, BOOK_UEFA + 2 * n as usize, t);
                put_word(block, BOOK_COUNTS[2], n + 1);
            }
            if listed(INTERTOTO_A, c, t) || listed(INTERTOTO_B, c, t) {
                let n = word(block, BOOK_COUNTS[3]);
                put_word(block, BOOK_INTERTOTO + 2 * n as usize, t);
                put_word(block, BOOK_COUNTS[3], n + 1);
            }
        }
    }
}

/// The Champions League's object (`0x8e91e0`, from +0x20): its pairings
/// and groups cleared in five stretches, its round's fields and its
/// rounds' first pairings, the main country's first league's points for a
/// win at home and away and the word behind them.
pub(crate) const CHAMPIONS: &str = "0x8e91e0";
const CHAMPIONS_CLEARED: [(usize, usize); 5] = [(0, 0x922), (0x922, 0x180), (0xaa2, 0xc0), (0xb62, 0x280), (0xde2, 0x140)];
const CHAMPIONS_FIELDS: [(usize, u32); 8] =
    [(0xf28, 0x10), (0xf2c, 0x70), (0xf30, 0xa0), (0xf34, 0xa4), (0xf38, 0xa6), (0xf24, 1), (0xf3c, 4), (0xf40, 4)];
const CHAMPIONS_POINTS: usize = 0xf44;
const CHAMPIONS_QUALIFIER_TIES: usize = 16;
const PAIRING: usize = 0xe;
/// The UEFA cup's object (`0x8e8940`): its rounds' first pairings.
pub(crate) const UEFA_CUP: &str = "0x8e8940";
/// Where its first tie stands — the round's run counted from one round's
/// first to the next one's (`year::uefa_tie` and `FUN_004205a4`).
pub(crate) const UEFA_TIES: usize = 0x20;
const UEFA_STARTS: [u32; 8] = [0, 50, 98, 122, 138, 146, 150, 152];
/// Each country's count of clubs in the two cups (`DAT_00b5cca6`).
const COUNTRY_ENTRIES: usize = 0xb5cca6;
/// The Intertoto's first list paired in twelve ties (the entrants' +0x4ea).
pub(crate) const INTERTOTO_TIES: usize = 0x4ca;
/// The season flags the cups give a club (team +0x110): in Europe, and
/// the Champions League's seed, the UEFA cup, the Intertoto.
pub(crate) const IN_EUROPE: u16 = 0x4000;
const SEEDED: u16 = 0x40;
const IN_UEFA: u16 = 0x10;
const IN_INTERTOTO: u16 = 0x20;

/// The new season's European cups (`FUN_0041bb6c`): the Champions League
/// cleared and set for its qualifiers (`FUN_0041bd39`), the UEFA cup
/// cleared with its rounds' starts (`FUN_0041f9b1`), every entrant's club flagged and its country
/// counted (`FUN_0041a3ef`), from the second season the Intertoto's first
/// list drawn into twelve ties, and the Champions League's qualifiers
/// paired: each of the first sixteen away to one of the other sixteen in
/// a drawn order (`FUN_0041bef4`). (The favourites' lists, `FUN_0077f5d9`
/// at 0x1c67758, live outside the save; `season_odds::european_odds`
/// builds them.)
pub fn open_season(records: &mut Records, random: &mut Random) {
    let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
    let rules: Option<[u8; 8]> = crate::opponent::League::block_name(records, main, 0)
        .and_then(|n| records.block(&n))
        .and_then(|b| b.get(crate::opponent::LEAGUE_FIELDS + 8..crate::opponent::LEAGUE_FIELDS + 0x10))
        .map(|w| w.try_into().unwrap());
    if let Some(b) = records.block_mut(CHAMPIONS) {
        // The whole object first (`FUN_007cff4b`), then its stretches.
        b.fill(0);
        for (at, len) in CHAMPIONS_CLEARED {
            if let Some(r) = b.get_mut(at..at + len) {
                r.fill(0);
            }
        }
        for (at, v) in CHAMPIONS_FIELDS {
            if let Some(r) = b.get_mut(at..at + 4) {
                r.copy_from_slice(&v.to_le_bytes());
            }
        }
        if let (Some(r), Some(rules)) = (b.get_mut(CHAMPIONS_POINTS..CHAMPIONS_POINTS + 8), rules) {
            r.copy_from_slice(&rules);
        }
    }
    if let Some(b) = records.block_mut(UEFA_CUP) {
        b.fill(0);
        for (k, v) in UEFA_STARTS.iter().enumerate() {
            if let Some(r) = b.get_mut(4 * k..4 * k + 4) {
                r.copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    for k in 0..PLACE_COUNTRIES {
        records.globals.put::<u8>(COUNTRY_ENTRIES + k, 0);
    }
    let Some(entrants) = records.block(ENTRANTS).map(<[u8]>::to_vec) else { return };
    let entries = |list: List| -> Vec<(u8, i16)> {
        (0..word(&entrants, list.count).max(0) as usize)
            .map(|k| (entrants[list.at + 4 * k], word(&entrants, list.at + 4 * k + 2)))
            .collect()
    };
    for (list, flags, counted) in [
        (SEEDS, IN_EUROPE | SEEDED, true),
        (QUALIFIERS, IN_EUROPE, true),
        (UEFA, IN_EUROPE | IN_UEFA, true),
        (UEFA_QUALIFIERS, IN_EUROPE | IN_UEFA, true),
        (INTERTOTO_A, IN_EUROPE | IN_INTERTOTO, false),
        (INTERTOTO_B, IN_EUROPE | IN_INTERTOTO, false),
    ] {
        for (country, team) in entries(list) {
            flag_club(records, country, team, flags);
            if counted {
                let at = COUNTRY_ENTRIES + usize::from(country);
                records.globals.put::<u8>(at, records.globals.get::<u8>(at).wrapping_add(1));
            }
        }
    }
    let mut entrants = entrants;
    if records.globals.seasons() > 1 {
        let order = crate::cup_draw::order(INTERTOTO_A_FILLED as usize, random);
        for k in (0..order.len()).step_by(2) {
            let at = INTERTOTO_TIES + (k / 2) * PAIRING;
            let (a, b) = (INTERTOTO_A.at + 4 * order[k], INTERTOTO_A.at + 4 * order[k + 1]);
            let (first, second) = (entrants[a..a + 4].to_vec(), entrants[b..b + 4].to_vec());
            entrants[at..at + 4].copy_from_slice(&first);
            entrants[at + 4..at + 8].copy_from_slice(&second);
        }
        if let Some(b) = records.block_mut(ENTRANTS) {
            b.copy_from_slice(&entrants);
        }
    }
    let order = crate::cup_draw::order(CHAMPIONS_QUALIFIER_TIES, random);
    if let Some(b) = records.block_mut(CHAMPIONS) {
        for (k, &o) in order.iter().enumerate() {
            let at = k * PAIRING;
            let home = QUALIFIERS.at + 4 * (CHAMPIONS_QUALIFIER_TIES + o);
            let away = QUALIFIERS.at + 4 * k;
            b[at..at + 4].copy_from_slice(&entrants[home..home + 4]);
            b[at + 4..at + 8].copy_from_slice(&entrants[away..away + 4]);
        }
    }
    records.globals.set_europe_stage(0);
}

/// The half week the UEFA cup's qualifiers are drawn on (`FUN_006da3a9`,
/// `DAT_00b5cbd2 == 0xc`).
pub const UEFA_DRAW_HALF_WEEK: u16 = 12;
/// The qualifiers' ties, and the three the Intertoto's winners add.
const UEFA_QUALIFIER_TIES: usize = 41;
const INTERTOTO_WINNER_TIES: usize = 3;
/// The Intertoto's last round, its first tie (the entrants' +0x4ca).
const INTERTOTO_LAST: usize = 0x18;
/// The countries whose drawn clubs have their +0x744 put to nought
/// (`FUN_0063f74a`).
const DRAW_CLEARED: [u8; 5] = [0xe, 0x10, 0x14, 0x1c, 0x3f];
const DRAW_CLEARED_AT: usize = 0x744;

/// The UEFA cup's qualifiers drawn (`FUN_0041fa24`, the twelfth half week):
/// the 82 qualifier entrants paired in a drawn order into the first 41
/// ties, then every side moved to a drawn place among them
/// (`FUN_00411217(.., 1)` → `FUN_0041198e`: its two lists split by
/// `FUN_0063f428`, which says 0 for every club, so the one list shuffled
/// 82 times and swapped 256 times more, and `FUN_00411fc0` without the
/// home rule). From the second season the Intertoto's last round's three
/// winners make ties 41 to 43 (`FUN_00422a7c`), its losers leave Europe
/// (`FUN_00422b35`, 0x4000 off), a human's winning club gains with the
/// public, the fans, the media and the board (`FUN_0041fd02`), and the
/// winners' countries count them. The UEFA round drawn last is then 0.
/// (The losers' squads the original unloads, `FUN_00630044`, the replica
/// never builds; the stadium flag every played club's stadium drops after
/// the draw, `FUN_0067516a`, and the results' notice, `FUN_0062df2a`, are
/// left out.)
/// A drawn club of the countries `FUN_0063f74a` names has its +0x744 put
/// to nought.
pub(crate) fn clear_drawn(records: &mut Records, country: u8, number: i16) {
    if DRAW_CLEARED.contains(&country) && (0..records.countries.team_count(usize::from(country))).contains(&number) {
        if let Some(t) = records.team_mut(u16::from(country), number as u16) {
            t.put::<i32>(DRAW_CLEARED_AT, 0);
        }
    }
}

/// A country's points of the running season in the ranking (its row's
/// +0x20, `FUN_00423f47`): `points` shared among its clubs in the two
/// cups; a country without a row or without such clubs takes none. The
/// share and the sum are reckoned on the FPU (`fidivl`, `fadds`) and
/// rounded once into the float.
pub(crate) fn country_points(records: &mut Records, country: u8, points: i16) {
    let g = &mut records.globals;
    let Some(row) = (0..RANKED).map(|k| RANKING_AT + k * RANKING_ROW).find(|&at| g.get::<i16>(at) == i16::from(country)) else {
        return;
    };
    let entries = g.get::<u8>(COUNTRY_ENTRIES + usize::from(country));
    if entries == 0 {
        return;
    }
    let at = row + RANKING_SEASON;
    let sum = f64::from(points) / f64::from(entries) + f64::from(f32::from_bits(g.get::<u32>(at)));
    g.put::<u32>(at, (sum as f32).to_bits());
}

/// A European game's points to its clubs' countries (`FUN_00423ad2`,
/// from `FUN_00421d45` behind the game's money, in both cups and their
/// qualifiers): a first leg's or a single game's winner by +8/+9 two, a
/// draw one to each, the first side's country first; a second leg's by
/// +0xa/+0xb, the pairing's way round (the match record the original
/// reads holds them the other way, its sides at +0 and +4 too).
pub(crate) fn game_country_points(records: &mut Records, code: u32, tie: &[u8]) {
    const SECOND_LEG: u32 = 0x8000_0000;
    let (first, second) = (tie[0], tie[4]);
    let (a, b) = if code & SECOND_LEG == 0 { (tie[8], tie[9]) } else { (tie[0xa], tie[0xb]) };
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => country_points(records, first, 2),
        std::cmp::Ordering::Less => country_points(records, second, 2),
        std::cmp::Ordering::Equal => {
            country_points(records, first, 1);
            country_points(records, second, 1);
        }
    }
}

pub fn draw_uefa_qualifiers(records: &mut Records, random: &mut Random) {
    let Some(entrants) = records.block(ENTRANTS).map(<[u8]>::to_vec) else { return };
    let sides = 2 * UEFA_QUALIFIER_TIES;
    let order = crate::cup_draw::order(sides, random);
    let mut ties = vec![[0u8; 4]; sides];
    for (k, side) in ties.iter_mut().enumerate() {
        let at = UEFA_QUALIFIERS.at + 4 * order[k];
        side.copy_from_slice(&entrants[at..at + 4]);
    }
    let perm = spread(sides, random);
    if let Some(b) = records.block_mut(UEFA_CUP) {
        for (k, side) in ties.iter().enumerate() {
            let at = UEFA_TIES + (k / 2) * PAIRING + 4 * (k % 2);
            if let Some(s) = b.get_mut(at..at + 4) {
                s.copy_from_slice(side);
            }
        }
        shuffle_sides(b, UEFA_TIES, sides, perm);
    }
    if records.globals.seasons() > 1 {
        let tie = |k: usize| -> [u8; PAIRING] {
            let at = INTERTOTO_TIES + (INTERTOTO_LAST + k) * PAIRING;
            entrants[at..at + PAIRING].try_into().unwrap()
        };
        for t in 0..INTERTOTO_WINNER_TIES {
            let at = UEFA_TIES + (UEFA_QUALIFIER_TIES + t) * PAIRING;
            for side in 0..2 {
                let from = tie(2 * t + side);
                let (winner, loser) = if from[0xd] == 0 { (0, 4) } else { (4, 0) };
                let id: [u8; 4] = from[winner..winner + 4].try_into().unwrap();
                if let Some(s) = records.block_mut(UEFA_CUP).and_then(|b| b.get_mut(at + 4 * side..at + 4 * side + 4)) {
                    s.copy_from_slice(&id);
                }
                let team = |s: usize| (from[s], i16::from_le_bytes([from[s + 2], from[s + 3]]));
                let (country, number) = team(winner);
                if DRAW_CLEARED.contains(&country) && (0..records.countries.team_count(usize::from(country))).contains(&number) {
                    if let Some(t) = records.team_mut(u16::from(country), number as u16) {
                        t.put::<i32>(DRAW_CLEARED_AT, 0);
                    }
                }
                let (country, number) = team(loser);
                set_club_flags(records, country, number, 0, IN_EUROPE);
            }
            for side in 0..2 {
                let from = tie(2 * t + side);
                let s = if from[0xd] == 0 { 0 } else { 4 };
                let (country, number) = (from[s], i16::from_le_bytes([from[s + 2], from[s + 3]]));
                if crate::statistics::is_human(records, country, number) {
                    crate::exhibition::move_standing(records, (country, number), [3, 6, 2], 5);
                }
            }
            for side in 0..2 {
                let from = tie(2 * t + side);
                let country = if from[0xd] == 0 { from[0] } else { from[4] };
                let at = COUNTRY_ENTRIES + usize::from(country);
                records.globals.put::<u8>(at, records.globals.get::<u8>(at).wrapping_add(1));
            }
        }
    }
    records.globals.set_uefa_round(0);
}

/// The drawn places of `sides` sides (`FUN_0041198e`'s, its two lists
/// split by `FUN_0063f428`, which says 0 for every club: the one list
/// shuffled `sides` times and swapped 256 times more).
pub(crate) fn spread(sides: usize, random: &mut Random) -> Vec<usize> {
    let mut perm: Vec<usize> = (0..sides).collect();
    for k in 0..sides {
        let j = random.below(sides as u32) as usize;
        perm.swap(k, j);
    }
    for _ in 0..0x100 {
        // The other list's two draws, of none (`FUN_0078a810(0)`).
        let _ = (random.below(0), random.below(0));
        let (a, b) = (random.below(sides as u32) as usize, random.below(sides as u32) as usize);
        perm.swap(a, b);
    }
    perm
}

/// The `sides` sides of the ties from `at` on moved to their drawn places
/// (`FUN_00411fc0` without the home rule): side e swapped with side
/// `perm[e]`, the one that pointed at e then pointing where e did.
pub(crate) fn shuffle_sides(b: &mut [u8], at: usize, sides: usize, mut perm: Vec<usize>) {
    let side = |s: usize| at + (s / 2) * PAIRING + 4 * (s % 2);
    for e in 0..sides.saturating_sub(1) {
        let p = perm[e];
        let (x, y) = (side(e), side(p));
        if x != y && y + 4 <= b.len() && x + 4 <= b.len() {
            let tmp: [u8; 4] = b[x..x + 4].try_into().unwrap();
            b.copy_within(y..y + 4, x);
            b[y..y + 4].copy_from_slice(&tmp);
        }
        if let Some(j) = (e..sides).find(|&j| perm[j] == e) {
            perm[j] = p;
        }
    }
}

/// A played country's club's season flags, `clear` off and `set` on
/// (`FUN_0063e0d1`).
pub(crate) fn set_club_flags(records: &mut Records, country: u8, team: i16, set: u16, clear: u16) {
    if team == 200 || records.countries.kind(usize::from(country)) != 1 || team >= records.countries.team_count(usize::from(country)) {
        return;
    }
    let Ok(number) = u16::try_from(team) else { return };
    if let Some(t) = records.team_mut(u16::from(country), number) {
        t.put::<u16>(0x110, (t.get::<u16>(0x110) & !clear) | set);
    }
}

/// A played country's club takes a cup's flags (`FUN_0063e0d1`).
fn flag_club(records: &mut Records, country: u8, team: i16, flags: u16) {
    if team == 200 || records.countries.kind(usize::from(country)) != 1 {
        return;
    }
    let Ok(number) = u16::try_from(team) else { return };
    if let Some(t) = records.team_mut(u16::from(country), number) {
        t.put::<u16>(0x110, t.get::<u16>(0x110) | flags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Records, Records, Records) {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let load = |name: &str| Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        (load("SeasonEnd364.an3"), load("NewSeason000.an3"), load("SeasonEnd364.an3"))
    }

    /// Over the original's pair: the season end's steps before it run by the
    /// replica, every country's places stand as NewSeason000 keeps them but
    /// the drawn cup winners of the countries kept in short; with the
    /// original's own places the lists come out byte for byte as its —
    /// every club, its list and its order, the holders kept beside them —
    /// and so do the played countries' books.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_season_end_enters_the_european_cups_as_the_original() {
        let (mut ours, theirs, _) = pair();
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").unwrap());
        let data = crate::data::Data::load(&dir).unwrap();
        let mut random = Random::new(3);
        let _ = crate::promotion::draw(&mut ours, &mut random);
        crate::promotion::count(&mut ours);
        crate::statistics::archive_leagues(&mut ours);
        crate::promotion::flag(&mut ours, &data.rules.forecast.tickets);
        let staged = ours.block(ENTRANTS).unwrap().to_vec();
        qualify(&mut ours, &mut random);
        let (x, y) = (ours.block(ENTRANTS).unwrap(), theirs.block(ENTRANTS).unwrap());
        for country in 0..PLACE_COUNTRIES {
            let at = PLACES + country * PLACE_ROW;
            for slot in 0..PLACE_ROW {
                if slot == WINNER && ours.countries.kind(country) == 2 {
                    continue;
                }
                assert_eq!(x[at + slot], y[at + slot], "country {country}'s place {slot}");
            }
        }
        // The lists from the original's places.
        let mut block = staged;
        block[PLACES..PLACES + PLACE_COUNTRIES * PLACE_ROW]
            .copy_from_slice(&y[PLACES..PLACES + PLACE_COUNTRIES * PLACE_ROW]);
        for at in COUNTS {
            put_word(&mut block, at, 0);
        }
        let mut e = Entrants { block, records: &ours };
        fill_lists(&mut e, false);
        for list in LISTS {
            let (mine, theirs_list): (Vec<_>, Vec<_>) = (e.entries(list).collect(), {
                let t = Entrants { block: y.to_vec(), records: &theirs };
                t.entries(list).collect()
            });
            assert_eq!(mine, theirs_list, "the list at {:#x}", list.at);
        }
        assert_eq!(e.block[UEFA_LIMIT..UEFA_LIMIT + 2], y[UEFA_LIMIT..UEFA_LIMIT + 2]);
        assert_eq!(e.block[HOLDERS_KEPT..HOLDERS_KEPT + 8], y[HOLDERS_KEPT..HOLDERS_KEPT + 8]);
        // The books from the original's lists.
        let lists = y.to_vec();
        ours.block_mut(ENTRANTS).unwrap().copy_from_slice(&lists);
        books(&mut ours);
        for country in crate::opponent::played_nations(&ours) {
            let slot = ours.countries.slot(usize::from(country));
            let name = format!("0x19f7fd0[{slot}]");
            let (b, t) = (ours.block(&name).unwrap(), theirs.block(&name).unwrap());
            for (count, list) in [(0, BOOK_CHAMPIONS), (2, BOOK_UEFA), (3, BOOK_INTERTOTO)] {
                let n = word(t, BOOK_COUNTS[count]);
                assert_eq!(word(b, BOOK_COUNTS[count]), n, "country {country}'s book {count}");
                for k in 0..n.max(0) as usize {
                    assert_eq!(word(b, list + 2 * k), word(t, list + 2 * k), "country {country}'s book {count}");
                }
            }
        }
    }

    /// NewSeason000's books as the European entrants' page reads them:
    /// Germany's Champions League clubs in the order the original booked
    /// them, each at most as many as its list holds.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_countrys_european_books_read_as_the_block_keeps_them() {
        let (_, theirs, _) = pair();
        let [champions, uefa, intertoto] = booked(&theirs, 0xe);
        let slot = theirs.countries.slot(0xe);
        let block = theirs.block(&format!("0x19f7fd0[{slot}]")).unwrap();
        assert!(!champions.is_empty() && champions.len() <= 6);
        assert_eq!(champions.len(), word(block, BOOK_COUNTS[0]) as usize);
        assert_eq!(champions[0], word(block, BOOK_CHAMPIONS));
        assert!(uefa.len() <= 5 && intertoto.len() <= 4);
        assert!(champions.iter().all(|t| !uefa.contains(t)), "{champions:?} {uefa:?}");
    }

    /// The new season's cups over the original's pair, opened by the
    /// replica from the original's lists: every played club's European
    /// flags, every country's count of entrants, the UEFA cup's object and
    /// the Champions League's as NewSeason000 keeps them — its
    /// qualifiers' ties with the first sixteen away, their opponents the
    /// other sixteen in a drawn order.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_new_season_opens_the_european_cups_as_the_original() {
        let (mut ours, theirs, _) = pair();
        let lists = theirs.block(ENTRANTS).unwrap().to_vec();
        ours.block_mut(ENTRANTS).unwrap().copy_from_slice(&lists);
        let played = crate::opponent::played_nations(&ours);
        for &c in &played {
            for t in 0..ours.countries.team_count(usize::from(c)).max(0) as u16 {
                let team = ours.team_mut(c, t).unwrap();
                team.put::<u16>(0x110, team.get::<u16>(0x110) & !(IN_EUROPE | SEEDED | IN_UEFA | IN_INTERTOTO));
            }
        }
        ours.globals.set_seasons(2);
        open_season(&mut ours, &mut Random::new(3));
        let europe = IN_EUROPE | SEEDED | IN_UEFA | IN_INTERTOTO;
        for &c in &played {
            for t in 0..ours.countries.team_count(usize::from(c)).max(0) as u16 {
                let flags = |r: &Records| r.team(c, t).unwrap().get::<u16>(0x110) & europe;
                assert_eq!(flags(&ours), flags(&theirs), "club {c}/{t}");
            }
        }
        for k in 0..PLACE_COUNTRIES {
            assert_eq!(ours.globals.get::<u8>(COUNTRY_ENTRIES + k), theirs.globals.get::<u8>(COUNTRY_ENTRIES + k), "country {k}");
        }
        assert_eq!(ours.block(UEFA_CUP), theirs.block(UEFA_CUP), "the UEFA cup's object");
        let (x, y) = (ours.block(CHAMPIONS).unwrap(), theirs.block(CHAMPIONS).unwrap());
        let home = |k: usize| k < CHAMPIONS_QUALIFIER_TIES * PAIRING && k % PAIRING < 4;
        assert!((0..x.len()).filter(|&k| !home(k)).all(|k| x[k] == y[k]), "the Champions League's object");
        let homes = |b: &[u8]| {
            let mut h: Vec<Vec<u8>> = (0..CHAMPIONS_QUALIFIER_TIES).map(|k| b[k * PAIRING..k * PAIRING + 4].to_vec()).collect();
            h.sort();
            h
        };
        assert_eq!(homes(x), homes(y), "the qualifiers' hosts");
    }

    /// A new game's European cups and the season's grounds as the
    /// original's (the oracle's new game, its first-turn dump): the
    /// generator as the original's stood before `FUN_0078fc80` in the
    /// calculation (`FUN_006da3a9` case 0, trace index 775427), the
    /// grounds taken back to none, the season's grounds are drawn in 7
    /// draws and the European cups opened (`FUN_0041bb6c`) in 34 more,
    /// both as the original's, the generator then where it stood before
    /// the cups' draw (`FUN_006cc3ff`).
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_new_game_opens_its_european_cups_and_grounds_as_the_original() {
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle dump of a new game's first turn among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/new-game/first-turn.an3");
        if !path.exists() {
            eprintln!("no oracle dump of a new game's first turn among the saves");
            return;
        }
        let dump = a3_files::an3::Save::read(&path).unwrap();
        let (mut ours, theirs) = (Records::from_save(dump.clone()).unwrap(), Records::from_save(dump).unwrap());
        // The grounds of `DAT_00b21a90`..`DAT_00b21adc` taken back to none.
        let grounds = 0xb21a90 - 0xb1f860..0xb21adc - 0xb1f860;
        assert!(theirs.block("0xb1f860").unwrap()[grounds.clone()].iter().any(|&b| b != 0));
        ours.block_mut("0xb1f860").unwrap()[grounds.clone()].fill(0);
        let count = |from: &Random, to: &Random| {
            let mut c = from.clone();
            (0..1000).position(|_| {
                if &c == to {
                    return true;
                }
                c.below(2);
                false
            })
        };
        let start = Random::from_state(760_019_800, 1_295_414_131);
        let mut random = start.clone();
        crate::year::draw_grounds(&mut ours, &mut random);
        assert_eq!(random, Random::from_state(318_451_302, 723_977_052));
        assert_eq!(count(&start, &random), Some(7));
        assert_eq!(ours.block("0xb1f860").unwrap()[grounds.clone()], theirs.block("0xb1f860").unwrap()[grounds], "the season's grounds");
        let between = random.clone();
        open_season(&mut ours, &mut random);
        assert_eq!(count(&between, &random), Some(34));
        assert_eq!(random, Random::from_state(1_916_268_493, 272_537_466));
        for name in [CHAMPIONS, UEFA_CUP, ENTRANTS] {
            assert_eq!(ours.block(name), theirs.block(name), "{name}");
        }
        for k in 0..PLACE_COUNTRIES {
            assert_eq!(ours.globals.get::<u8>(COUNTRY_ENTRIES + k), theirs.globals.get::<u8>(COUNTRY_ENTRIES + k), "country {k}'s entries");
        }
    }

    /// A new game's European entry and its managers' year as the
    /// original's (the oracle's new game, its first-turn dump): the
    /// season's European flags taken off the played clubs again and the
    /// entrants' block emptied, the generator as the original's stood
    /// before `FUN_0041ac69(1)` (trace index 775208), the entry draws its
    /// one draw and writes the block — places, lists, holders, the world
    /// cup's opponent — and the played country's books as the original's;
    /// then, from where the original's stood before `FUN_00775219` (775425),
    /// the managers' year draws the two humans' nerves as it did.
    #[test]
    #[ignore = "reads the oracle's dumps from $ANSTOSS3_ORACLE"]
    fn a_new_game_enters_the_european_cups_as_the_original() {
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle dump of a new game's first turn among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let path = std::path::PathBuf::from(oracle).join("runs/new-game/first-turn.an3");
        if !path.exists() {
            eprintln!("no oracle dump of a new game's first turn among the saves");
            return;
        }
        let dump = a3_files::an3::Save::read(&path).unwrap();
        let (mut ours, theirs) = (Records::from_save(dump.clone()).unwrap(), Records::from_save(dump).unwrap());
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR")).join("Data.a3");
        let winners = read_winners(&dir, &ours).unwrap();
        assert_eq!((winners[6], winners[13]), ([3, 0], [1, 1]));
        let europe = IN_EUROPE | SEEDED | IN_UEFA | IN_INTERTOTO;
        let played = crate::opponent::played_nations(&ours);
        for &c in &played {
            for t in 0..ours.countries.team_count(usize::from(c)).max(0) as u16 {
                let team = ours.team_mut(c, t).unwrap();
                team.put::<u16>(0x110, team.get::<u16>(0x110) & !europe);
            }
            let slot = ours.countries.slot(usize::from(c));
            let block = ours.block_mut(&format!("0x19f7fd0[{slot}]")).unwrap();
            block[BOOK_COUNTS[0]..BOOK_INTERTOTO + 2 * 10].fill(0);
        }
        ours.block_mut(ENTRANTS).unwrap().fill(0);
        let count = |from: &Random, to: &Random| {
            let mut c = from.clone();
            (0..1000).position(|_| {
                if &c == to {
                    return true;
                }
                c.below(2);
                false
            })
        };
        let start = Random::from_state(2_847_276, 1_767_428_961);
        let mut random = start.clone();
        qualify_new_game(&mut ours, &winners, &mut random);
        assert_eq!(count(&start, &random), Some(1));
        assert_eq!(random, Random::from_state(114_273_025, 1_000_248_502));
        let (x, y) = (ours.block(ENTRANTS).unwrap(), theirs.block(ENTRANTS).unwrap());
        for country in 0..PLACE_COUNTRIES {
            let at = PLACES + country * PLACE_ROW;
            assert_eq!(x[at..at + PLACE_ROW], y[at..at + PLACE_ROW], "country {country}'s places");
        }
        for list in LISTS {
            let entries = |r: &Records, b: &[u8]| Entrants { block: b.to_vec(), records: r }.entries(list).collect::<Vec<_>>();
            assert_eq!(entries(&ours, x), entries(&theirs, y), "the list at {:#x}", list.at);
        }
        assert_eq!(x, y, "the entrants' block");
        for &c in &played {
            let slot = ours.countries.slot(usize::from(c));
            let name = format!("0x19f7fd0[{slot}]");
            let (b, t) = (ours.block(&name).unwrap(), theirs.block(&name).unwrap());
            for (count, list) in [(0, BOOK_CHAMPIONS), (2, BOOK_UEFA), (3, BOOK_INTERTOTO)] {
                let n = word(t, BOOK_COUNTS[count]);
                assert_eq!(word(b, BOOK_COUNTS[count]), n, "country {c}'s book {count}");
                for k in 0..n.max(0) as usize {
                    assert_eq!(word(b, list + 2 * k), word(t, list + 2 * k), "country {c}'s book {count}");
                }
            }
        }
        // The managers' year: a new game's managers start at nerves 100.
        for n in 0..usize::from(ours.globals.humans()) {
            ours.managers[n].put::<i16>(0x11e, 100);
        }
        let start = Random::from_state(1_176_319_081, 871_609_509);
        let mut random = start.clone();
        crate::settlement::open_managers(&mut ours, &mut random);
        assert_eq!(count(&start, &random), Some(2));
        assert_eq!(random, Random::from_state(760_019_800, 1_295_414_131));
        for n in 0..usize::from(ours.globals.humans()) {
            assert_eq!(ours.managers[n].get::<i16>(0x11e), theirs.managers[n].get::<i16>(0x11e), "manager {n}'s nerves");
        }
    }

    /// The UEFA cup's qualifiers over the kept saves past their twelfth
    /// half week, drawn again by the replica: the first 41 ties hold the 82
    /// qualifier entrants as the original's, from the second season ties
    /// 41 to 43 the Intertoto's last round's winners as the original's,
    /// its losers out of Europe, every country's count of entrants as the
    /// original's, and the UEFA round drawn last 0.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_uefa_cups_qualifiers_are_drawn_as_the_original() {
        use a3_files::an3::Save;
        let keeps = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"))
            .parent()
            .unwrap()
            .join("saves-kept");
        let mut later = 0;
        for name in ["A", "A2", "Toni", "S2", "S2c", "S2late", "S2late3"] {
            let load = || Records::from_save(Save::read(&keeps.join(format!("{name}.an3"))).unwrap()).unwrap();
            let (mut ours, theirs) = (load(), load());
            if theirs.globals.half_weeks() < UEFA_DRAW_HALF_WEEK || theirs.globals.uefa_round() < 0 {
                continue;
            }
            let ties = UEFA_QUALIFIER_TIES + INTERTOTO_WINNER_TIES;
            ours.block_mut(UEFA_CUP).unwrap()[UEFA_TIES..UEFA_TIES + ties * PAIRING].fill(0);
            ours.globals.set_uefa_round(-1);
            let entrants = theirs.block(ENTRANTS).unwrap().to_vec();
            let second = theirs.globals.seasons() > 1;
            let mut losers = Vec::new();
            if second {
                later += 1;
                for k in 0..2 * INTERTOTO_WINNER_TIES {
                    let at = INTERTOTO_TIES + (INTERTOTO_LAST + k) * PAIRING;
                    let (w, l) = if entrants[at + 0xd] == 0 { (at, at + 4) } else { (at + 4, at) };
                    let c = COUNTRY_ENTRIES + usize::from(entrants[w]);
                    ours.globals.put::<u8>(c, ours.globals.get::<u8>(c) - 1);
                    let (country, number) = (entrants[l], i16::from_le_bytes([entrants[l + 2], entrants[l + 3]]));
                    set_club_flags(&mut ours, country, number, IN_EUROPE, 0);
                    losers.push((country, number));
                }
            }
            draw_uefa_qualifiers(&mut ours, &mut Random::new(7));
            let (x, y) = (ours.block(UEFA_CUP).unwrap(), theirs.block(UEFA_CUP).unwrap());
            let sides = |b: &[u8], from: usize, to: usize| {
                let mut s: Vec<[u8; 4]> = (from..to)
                    .flat_map(|k| [0, 4].map(|o| b[UEFA_TIES + k * PAIRING + o..][..4].try_into().unwrap()))
                    .collect();
                s.sort();
                s
            };
            let mut listed: Vec<[u8; 4]> =
                (0..2 * UEFA_QUALIFIER_TIES).map(|k| entrants[UEFA_QUALIFIERS.at + 4 * k..][..4].try_into().unwrap()).collect();
            listed.sort();
            assert_eq!(sides(x, 0, UEFA_QUALIFIER_TIES), listed, "{name}: the qualifiers' sides");
            assert_eq!(sides(y, 0, UEFA_QUALIFIER_TIES), listed, "{name}: the original's qualifiers' sides");
            assert_ne!(x[UEFA_TIES..UEFA_TIES + 8], y[UEFA_TIES..UEFA_TIES + 8], "{name}: a drawn order");
            for k in UEFA_QUALIFIER_TIES..UEFA_QUALIFIER_TIES + INTERTOTO_WINNER_TIES {
                let at = UEFA_TIES + k * PAIRING;
                assert_eq!(x[at..at + 8], y[at..at + 8], "{name}: tie {k}");
            }
            if second {
                assert!(x[UEFA_TIES + UEFA_QUALIFIER_TIES * PAIRING] != 0, "{name}: the Intertoto's winners");
            }
            for (country, number) in losers {
                if let Ok(n) = u16::try_from(number) {
                    if let Some(t) = ours.team(u16::from(country), n) {
                        assert_eq!(t.get::<u16>(0x110) & IN_EUROPE, 0, "{name}: loser {country}/{number}");
                    }
                }
            }
            for k in 0..PLACE_COUNTRIES {
                assert_eq!(ours.globals.get::<u8>(COUNTRY_ENTRIES + k), theirs.globals.get::<u8>(COUNTRY_ENTRIES + k), "{name}: country {k}'s entries");
            }
            assert_eq!(ours.globals.uefa_round(), 0, "{name}");
        }
        assert!(later > 0, "no second season's save past the draw among the saves");
    }

    /// A European game's points to its countries (`FUN_00423ad2`): the
    /// winner's country two, shared among its clubs in Europe and summed
    /// on the FPU, a draw one to each; a second leg by the pairing's
    /// +0xa/+0xb, the first side's goals first.
    #[test]
    fn a_european_game_scores_its_countries_ranking_points() {
        let mut r = Records::blank();
        let (spain, italy) = (63u8, 28u8);
        for (k, (country, entries)) in [(spain, 3u8), (italy, 4)].into_iter().enumerate() {
            r.globals.put::<i16>(RANKING_AT + k * RANKING_ROW, i16::from(country));
            r.globals.put::<u8>(COUNTRY_ENTRIES + usize::from(country), entries);
        }
        r.globals.put::<f32>(RANKING_AT + RANKING_SEASON, 11.75);
        let season = |r: &Records, k: usize| r.globals.get::<f32>(RANKING_AT + k * RANKING_ROW + RANKING_SEASON);
        let mut tie = [0u8; crate::opponent::PAIRING];
        (tie[0], tie[4], tie[8], tie[9]) = (spain, italy, 2, 1);
        game_country_points(&mut r, 0x100, &tie);
        assert_eq!(season(&r, 0), (2.0f64 / 3.0 + 11.75) as f32);
        assert_eq!(season(&r, 1), 0.0);
        // A second leg the first side wins away, 1:3 at the second's.
        (tie[0xa], tie[0xb]) = (3, 1);
        game_country_points(&mut r, 0x8000_0100, &tie);
        assert_eq!(season(&r, 1), 0.0);
        (tie[0xa], tie[0xb]) = (1, 1);
        game_country_points(&mut r, 0x8000_0100, &tie);
        assert_eq!(season(&r, 1), 0.25);
    }
}
