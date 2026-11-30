//! The line-ups the game makes itself: "Auto." fills the bench
//! (`FUN_0042a828`), and the line-up's special variants (`CMannaufSpezial`,
//! dialog 386) put up a whole eleven by one measure — fewest matches,
//! condition, freshness, morale, age or strength — then the bench as "Auto."
//! does. A variant fills each spot with the best player left whose main
//! position is the kind of position the spot makes, and leaves it empty
//! when there is none. Players the manager marked "never" stay out; those
//! marked "always" come first.

use chrono::{Datelike, NaiveDate};

use crate::lineup::{BENCH, FIELD, Tables};
use crate::season::{ClubState, Status};
use crate::world::GOALKEEPER;

/// A player injured for this many days or more cannot sit on the bench.
const INJURED_DAYS: i32 = 7;
/// An absence marked so keeps him off the bench too.
const MARKED_AWAY: u8 = 0x10;

/// The variants, in the order the dialog offers them.
pub const FEWEST_MATCHES: usize = 0;
pub const FITTEST: usize = 1;
pub const FRESHEST: usize = 2;
pub const MOST_MOTIVATED: usize = 3;
pub const LEAST_MOTIVATED: usize = 4;
pub const YOUNG: usize = 5;
pub const EXPERIENCED: usize = 6;
pub const SAFE: usize = 7;
/// Three by the co-trainer, with the current formation, a free one, or
/// filling the gaps.
pub const CO_TRAINER: [usize; 3] = [8, 9, 10];
pub const CLEAR: usize = 11;

/// The bench, as "Auto." fills it: the best keeper, then field players —
/// by their strength on their main position and what their abilities and
/// character add — and keepers again for what is left, which leaves the
/// last place empty (the game's loop stops one short). Whoever is injured
/// for a week, suspended, away, at the end of his contract, marked "never"
/// or in the eleven does not sit there.
pub fn bench(tables: &Tables, club: &mut ClubState) {
    club.lineup.bench = [None; BENCH];
    let status = |p: usize| club.status.get(p).copied().unwrap_or_default();
    let fitness = |p: usize| crate::lineup::fitness_of(&club.fitness, p);
    let mut used: Vec<bool> =
        (0..club.players.len()).map(|p| !benchable(&status(p)) || club.lineup.playing(p)).collect();
    let ranked = |used: &[bool], keepers: bool| -> Vec<usize> {
        let mut found: Vec<(usize, i32)> = (0..club.players.len())
            .filter(|&p| !used[p] && (club.players[p].positions[0] == GOALKEEPER) == keepers)
            .map(|p| {
                let player = &club.players[p];
                let position = if keepers { GOALKEEPER } else { player.positions[0] };
                (p, tables.rank(player, fitness(p), position))
            })
            .collect();
        // Best first; a tie keeps the squad's order.
        found.sort_by_key(|&(_, rank)| std::cmp::Reverse(rank));
        found.into_iter().map(|(p, _)| p).collect()
    };
    let mut place = 0;
    if let Some(&keeper) = ranked(&used, true).first() {
        club.lineup.bench[0] = Some(keeper);
        used[keeper] = true;
        place = 1;
    }
    for p in ranked(&used, false) {
        club.lineup.bench[place] = Some(p);
        used[p] = true;
        place += 1;
        if place == BENCH {
            return;
        }
    }
    for p in ranked(&used, true) {
        if place >= BENCH - 1 {
            return;
        }
        club.lineup.bench[place] = Some(p);
        place += 1;
    }
}

fn benchable(s: &Status) -> bool {
    s.injured < INJURED_DAYS
        && s.suspended == 0
        && s.away == 0
        && s.long == 0
        && s.away_kind & MARKED_AWAY == 0
        && s.contract.is_none_or(|years| years > 0)
        && !s.never
}

/// Puts up the variant chosen in the special dialog, and the bench after it
/// — the co-trainer's with the formation as it stands, in a system of his
/// choosing, or only filling the gaps (no bench then); whether there was
/// such a variant to put up.
pub fn variant(tables: &Tables, club: &mut ClubState, variant: usize, today: NaiveDate) -> bool {
    let status = |p: usize| club.status.get(p).copied().unwrap_or_default();
    let fitness = |p: usize| crate::lineup::fitness_of(&club.fitness, p);
    // Who may play: everyone but those marked "never" (`FUN_005129e3` …;
    // before a match the game also leaves out who is out).
    let squad: Vec<usize> = (0..club.players.len()).filter(|&p| !status(p).never).collect();
    let main = |p: usize| club.players[p].positions[0];
    let field = match variant {
        FEWEST_MATCHES => {
            // Fewest matches first, those marked "always" before the rest.
            let key = |p: usize| {
                let mark = if status(p).always { 0 } else { 0x2000 };
                i32::from(status(p).matches) | mark
            };
            by_buckets(tables, club, &squad, key, false)
        }
        SAFE => {
            // The strongest first, those marked "always" before the rest.
            let key = |p: usize| {
                let mark = if status(p).always { 0x3000 } else { 0x2000 };
                i32::from(club.players[p].strength) | mark
            };
            by_buckets(tables, club, &squad, key, true)
        }
        FITTEST | FRESHEST | MOST_MOTIVATED | LEAST_MOTIVATED | YOUNG | EXPERIENCED => {
            let key = |p: usize| -> i32 {
                let f = fitness(p);
                match variant {
                    FITTEST => {
                        let condition = f.condition / 100;
                        if f.smoker { (condition - 5).max(0) } else { condition }
                    }
                    FRESHEST => {
                        let fresh: i32 = f.freshness.iter().sum();
                        if fresh < 0 {
                            0
                        } else if fresh <= 10_000 {
                            fresh / 100
                        } else {
                            100
                        }
                    }
                    MOST_MOTIVATED => f.morale,
                    LEAST_MOTIVATED => -f.morale,
                    YOUNG => -age(club.players[p].birthday, today),
                    _ => age(club.players[p].birthday, today),
                }
            };
            // By main position, those marked "always" first, then the best
            // (`FUN_00512195`), every spot from its position's run
            // (`FUN_0051259d`).
            let mut rows: Vec<(u8, bool, i32, usize)> =
                squad.iter().map(|&p| (main(p), status(p).always, key(p), p)).collect();
            let better = |a: &(u8, bool, i32, usize), b: &(u8, bool, i32, usize)| {
                a.0 < b.0 || a.0 == b.0 && (a.1 && !b.1 || a.1 == b.1 && a.2 > b.2)
            };
            exchange_sort(&mut rows, better);
            fill(tables, club, |kind| rows.iter().filter(move |r| r.0 == kind).map(|r| r.3))
        }
        CLEAR => {
            club.lineup.field = [None; FIELD];
            club.lineup.bench = [None; BENCH];
            return true;
        }
        v if CO_TRAINER.contains(&v) => {
            let mode = match v {
                8 => FOREIGNERS,
                9 => FREE | FOREIGNERS,
                _ => KEEP | FOREIGNERS,
            };
            co_trainer(tables, club, mode);
            if v != 10 {
                bench(tables, club);
            }
            return true;
        }
        _ => return false,
    };
    club.lineup.field = field;
    bench(tables, club);
    true
}

/// The squad by main position, each bucket in the order of `key` — the
/// highest first, or the lowest — and every spot from its kind's bucket
/// (`FUN_00511674`, `FUN_00511d01`).
fn by_buckets(
    tables: &Tables,
    club: &ClubState,
    squad: &[usize],
    key: impl Fn(usize) -> i32,
    highest: bool,
) -> [Option<usize>; FIELD] {
    let mut rows: Vec<(u8, i32, usize)> =
        squad.iter().map(|&p| (club.players[p].positions[0], key(p), p)).collect();
    exchange_sort(&mut rows, |a, b| {
        a.0 < b.0 || a.0 == b.0 && if highest { a.1 > b.1 } else { a.1 < b.1 }
    });
    fill(tables, club, |kind| rows.iter().filter(move |r| r.0 == kind).map(|r| r.2))
}

/// Every spot of the eleven from the players of its kind of position, in
/// their order, each taken once; a spot without one stays empty.
fn fill<'a, I: Iterator<Item = usize> + 'a>(
    tables: &Tables,
    club: &ClubState,
    of_kind: impl Fn(u8) -> I,
) -> [Option<usize>; FIELD] {
    let mut taken: Vec<usize> = Vec::new();
    let mut field = [None; FIELD];
    for (place, &spot) in field.iter_mut().zip(&club.lineup.spots) {
        let kind = tables.kind_under(spot);
        *place = of_kind(kind).find(|p| !taken.contains(p));
        taken.extend(*place);
    }
    field
}

/// The game's sort: every later row swapped in front that comes before it.
fn exchange_sort<T>(rows: &mut [T], before: impl Fn(&T, &T) -> bool) {
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if before(&rows[j], &rows[i]) {
                rows.swap(i, j);
            }
        }
    }
}

/// How old a player is on a day, as the game counts it (`FUN_0067582a`).
pub(crate) fn age(birthday: Option<NaiveDate>, today: NaiveDate) -> i32 {
    let Some(born) = birthday else { return 0 };
    let (day, month) = (born.day(), born.month());
    let had_birthday = month < today.month() || month == today.month() && day <= today.day();
    (today.year() - born.year() - 1 + i32::from(had_birthday)).max(0)
}

/// The co-trainer's line-ups (`FUN_0042c802`), by these bits: keep the
/// eleven and only fill its gaps; no more than three foreigners; choose the
/// system too, rather than keep the formation's spots.
pub const KEEP: u8 = 1;
pub const FOREIGNERS: u8 = 2;
pub const FREE: u8 = 4;
/// What the line-up's special settings ask of him before a match: a free
/// system, or the formation as it stands (the club's line-up flags).
pub const AUTO_FREE: u16 = 2;
pub const AUTO_OLD: u16 = 4;
/// How a system is liked: strikers at most, midfielders at most,
/// defenders and strikers at least (a table of five shorts, the second
/// unread).
#[derive(Clone, Copy)]
struct Likes {
    most_strikers: i32,
    most_midfield: i32,
    least_defence: i32,
    least_strikers: i32,
}
/// The co-trainer's (`FUN_004300b0`: 3, 5, 6, 3, 2).
const CO_TRAINER_LIKES: Likes = Likes { most_strikers: 3, most_midfield: 6, least_defence: 3, least_strikers: 2 };
/// The formation stood anew in a match (`FUN_004306e0` with 3, 5, 1, 4
/// into 4, 5, 6, 3, 1).
const RESTAND_LIKES: Likes = Likes { most_strikers: 4, most_midfield: 6, least_defence: 3, least_strikers: 1 };
/// The strikers the closing count tops up to.
const FILLED_STRIKERS: i32 = 3;
const MOST_FOREIGNERS: i32 = 3;
/// The keeper's spot in a system he chooses.
const KEEPER_SPOT: (i16, i16) = (198, 216);
/// Where his tables are: the most of each kind, the defences of three to
/// five, the midfields of two to six, the attacks of one to three.
const MOST_AT: u32 = 0x8784f0;
const DEFENCES_AT: [u32; 3] = [0x8776b8, 0x8777a8, 0x877840];
const DEFENCE_ROW: u32 = 0x1e;
const MIDFIELDS_AT: [u32; 5] = [0x877890, 0x877a88, 0x877c80, 0x877ff8, 0x8782c8];
const MIDFIELD_ROW: u32 = 0x2a;
const ATTACKS_AT: u32 = 0x8774e8;
const ATTACK_ROW: u32 = 0x12;
const ATTACKS: usize = 3;
/// A table ends with the row whose first count is -1, the one taken when
/// none fits.
const LAST_ROW: i16 = -1;
const MOST_ROWS: usize = 40;
/// How he sorts players: those marked "always" first, then the rest, those
/// marked "never" last.
const ALWAYS_KEY: i32 = 0x3000;
const NORMAL_KEY: i32 = 0x2000;
const NEVER_KEY: i32 = 0x1000;

/// A system's part: how many of four kinds it has, and their spots.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    pub counts: [i16; 4],
    pub spots: Vec<(i16, i16)>,
}

#[derive(Clone, Debug, Default)]
pub struct CoTrainerTables {
    pub(crate) most: Vec<i16>,
    defences: Vec<Vec<Part>>,
    midfields: Vec<Vec<Part>>,
    pub(crate) attacks: Vec<Vec<(i16, i16)>>,
    /// Every size of defence, one to five, and of midfield, one to eight,
    /// as the list view's re-fit reads them (`crate::refit`).
    pub(crate) every_defence: Vec<Vec<Part>>,
    pub(crate) every_midfield: Vec<Vec<Part>>,
}

/// Where every size of defence and midfield is, from one.
const EVERY_DEFENCE_AT: [u32; 5] = [0x877530, 0x8775c8, 0x8776b8, 0x8777a8, 0x877840];
const EVERY_MIDFIELD_AT: [u32; 8] =
    [0x877860, 0x877890, 0x877a88, 0x877c80, 0x877ff8, 0x8782c8, 0x878498, 0x8784c4];

impl CoTrainerTables {
    pub fn load(exe: &a3_files::exe::Exe) -> std::io::Result<Self> {
        let shorts = |at: u32, n: usize| -> std::io::Result<Vec<i16>> {
            Ok(exe.u16s(at, n)?.into_iter().map(|v| v as i16).collect())
        };
        let parts = |at: u32, row: u32| -> std::io::Result<Vec<Part>> {
            let mut parts = Vec::new();
            for j in 0..MOST_ROWS as u32 {
                let e = shorts(at + j * row, row as usize / 2)?;
                let n = usize::try_from(e[0]).unwrap_or(0).min((e.len() - 5) / 2);
                let spots = (0..n).map(|i| (e[5 + 2 * i], e[6 + 2 * i])).collect();
                parts.push(Part { counts: [e[1], e[2], e[3], e[4]], spots });
                if e[1] == LAST_ROW {
                    break;
                }
            }
            Ok(parts)
        };
        let mut attacks = Vec::new();
        for k in 0..ATTACKS as u32 {
            let e = shorts(ATTACKS_AT + k * ATTACK_ROW, ATTACK_ROW as usize / 2)?;
            let n = usize::try_from(e[0]).unwrap_or(0).min((e.len() - 1) / 2);
            attacks.push((0..n).map(|i| (e[1 + 2 * i], e[2 + 2 * i])).collect());
        }
        Ok(Self {
            most: shorts(MOST_AT, FIELD)?,
            defences: DEFENCES_AT
                .iter()
                .map(|&at| parts(at, DEFENCE_ROW))
                .collect::<Result<_, _>>()?,
            midfields: MIDFIELDS_AT
                .iter()
                .map(|&at| parts(at, MIDFIELD_ROW))
                .collect::<Result<_, _>>()?,
            attacks,
            every_defence: EVERY_DEFENCE_AT
                .iter()
                .map(|&at| parts(at, DEFENCE_ROW))
                .collect::<Result<_, _>>()?,
            every_midfield: EVERY_MIDFIELD_AT
                .iter()
                .map(|&at| parts(at, MIDFIELD_ROW))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// Whether a player may play the next match (`FUN_0069692b` for a club):
/// not suspended, not injured for a week, not away, not marked away, his
/// contract not run out.
pub fn may_play(s: &Status) -> bool {
    s.suspended == 0
        && (s.injured < INJURED_DAYS || s.injected)
        && s.away == 0
        && s.away_kind & MARKED_AWAY == 0
        && s.long == 0
        && s.contract.is_none_or(|years| years > 0)
}

/// Whether a player counts as a foreigner: neither of his nations is of the
/// European Union (`FUN_00706f44`: the table `DAT_0089e0b8` at his first
/// nation, the record's +0x225, then at his second, +0x226, unless that is
/// 0). The first nation is looked up even at 0 — a man the save leaves
/// without one counts as a foreigner, as the original's line-ups have him.
fn foreigner(tables: &Tables, s: &Status) -> bool {
    let european = |n: u8| tables.european.get(usize::from(n)).copied().unwrap_or(false);
    let [first, second] = s.nations;
    !european(first) && (second == 0 || !european(second))
}

/// One player on one position, as the co-trainer weighs him.
struct Entry {
    player: usize,
    position: u8,
    key: i32,
    dropped: bool,
}

/// The co-trainer's line-up (`FUN_0042c802`): every player who may play
/// weighed on each position by his strength there — less when he is not
/// fresh — those marked "always" first, "never" last; in a free system the
/// keeper first, then as many of each kind as he likes, the system's spots
/// from his tables; then every spot from the best entry of its kind. The
/// bench he leaves empty; three foreigners play at most, where the club's
/// league counts them.
pub fn co_trainer(tables: &Tables, club: &mut ClubState, mode: u8) {
    let mut mode = if club.foreigner_rule { mode } else { mode & !FOREIGNERS };
    let count = club.players.len();
    if count < FIELD {
        mode &= !FREE;
    }
    if mode & KEEP == 0 {
        club.lineup.field = [None; FIELD];
    }
    club.lineup.bench = [None; BENCH];
    let status = |p: usize| club.status.get(p).copied().unwrap_or_default();
    let fitness = |p: usize| crate::lineup::fitness_of(&club.fitness, p);
    let mut spots = club.lineup.spots;
    spots[0] = KEEPER_SPOT;
    let mut used = vec![false; count];
    let mut foreigners = 0;
    for (p, taken) in used.iter_mut().enumerate() {
        if !may_play(&status(p)) {
            *taken = true;
            club.lineup.remove(p);
        } else if club.lineup.playing(p) {
            *taken = true;
            if foreigner(tables, &status(p)) {
                foreigners += 1;
            }
        }
    }
    // Every free player on every position, best first; a tie goes after
    // those already in.
    let mut list: Vec<Entry> = Vec::new();
    for position in 1..FIELD as u8 {
        for p in (0..count).filter(|&p| !used[p]) {
            let mut value = tables.strength_at(&club.players[p], fitness(p), position);
            let fresh = fresh_percent(fitness(p).freshness);
            if fresh == 0 {
                value /= 5;
            } else if fresh < 30 {
                value /= 2;
            }
            let s = status(p);
            let mark = if s.always {
                ALWAYS_KEY
            } else if s.never {
                NEVER_KEY
            } else {
                NORMAL_KEY
            };
            let key = value | mark;
            let at = list.iter().position(|e| e.key < key).unwrap_or(list.len());
            list.insert(at, Entry { player: p, position, key, dropped: false });
        }
    }
    let drop_player = |list: &mut [Entry], p: usize| {
        list.iter_mut().filter(|e| e.player == p).for_each(|e| e.dropped = true);
    };
    let drop_foreigners = |list: &mut [Entry]| {
        for e in list.iter_mut() {
            if foreigner(tables, &status(e.player)) {
                e.dropped = true;
            }
        }
    };
    // A foreigner taken counts; the third keeps the others out.
    let take_foreigner = |list: &mut [Entry], foreigners: &mut i32, p: usize| {
        if mode & FOREIGNERS != 0 && foreigner(tables, &status(p)) {
            *foreigners += 1;
            if *foreigners >= MOST_FOREIGNERS {
                drop_foreigners(list);
            }
        }
    };
    if mode & FREE != 0 {
        if mode & FOREIGNERS != 0 && foreigners >= MOST_FOREIGNERS {
            drop_foreigners(&mut list);
        }
        let mut c = [0i32; FIELD];
        let keeper = list
            .iter()
            .find(|e| !e.dropped && club.players[e.player].positions[0] == GOALKEEPER)
            .map(|e| e.player);
        if let Some(keeper) = keeper {
            drop_player(&mut list, keeper);
            c[1] = 1;
            take_foreigner(&mut list, &mut foreigners, keeper);
        }
        let mut n = pick_kinds(&mut list, &tables.co_trainer.most, CO_TRAINER_LIKES, &mut c, |list, p| {
            take_foreigner(list, &mut foreigners, p);
        });
        if c[1] == 0 {
            // No keeper: the best left keeps goal.
            if let Some(first) = list.iter().find(|e| !e.dropped).map(|e| e.player) {
                drop_player(&mut list, first);
                c[1] = 1;
            }
        }
        fill_kinds(&mut c, &mut n);
        // The system's spots, from slot 1 on: defence, midfield, attack.
        let mut slot = 1;
        let mut put = |part: &[(i16, i16)]| {
            for &spot in part {
                if slot < FIELD {
                    spots[slot] = spot;
                    slot += 1;
                }
            }
        };
        let pick = |rows: &[Part], wanted: [i32; 4]| -> Vec<(i16, i16)> {
            rows.iter()
                .find(|r| r.counts[0] == LAST_ROW || r.counts.map(i32::from) == wanted)
                .map_or_else(Vec::new, |r| r.spots.clone())
        };
        let defence = (c[2] + c[3] + c[4] + c[5]) as usize;
        if let Some(rows) = defence.checked_sub(3).and_then(|d| tables.co_trainer.defences.get(d)) {
            put(&pick(rows, [c[2], c[3], c[4], c[5]]));
        }
        let midfield = (c[6] + c[7] + c[8] + c[9]) as usize;
        if let Some(rows) = midfield.checked_sub(2).and_then(|m| tables.co_trainer.midfields.get(m))
        {
            put(&pick(rows, [c[6], c[7], c[8], c[9]]));
        }
        if let Some(attack) =
            (c[10] as usize).checked_sub(1).and_then(|a| tables.co_trainer.attacks.get(a))
        {
            put(attack);
        }
        list.iter_mut().for_each(|e| e.dropped = false);
    }
    // The spots are filled anew: only those kept count as foreigners.
    let kept = club.lineup.field.iter().flatten().filter(|&&p| foreigner(tables, &status(p)));
    foreigners = kept.count() as i32;
    club.lineup.spots = spots;
    // Every free spot from the best entry of its kind.
    let mut free: Vec<Vec<usize>> = vec![Vec::new(); FIELD];
    for (slot, &spot) in spots.iter().enumerate() {
        if club.lineup.field[slot].is_none()
            && let Some(group) = free.get_mut(usize::from(tables.kind_under(spot)))
        {
            group.push(slot);
        }
    }
    let mut filled = [0; FIELD];
    let mut i = 0;
    while i < list.len() {
        let (p, pos) = (list[i].player, usize::from(list[i].position));
        let dropped = list[i].dropped;
        i += 1;
        if dropped || filled[pos] >= free[pos].len() {
            continue;
        }
        club.lineup.field[free[pos][filled[pos]]] = Some(p);
        filled[pos] += 1;
        if filled[pos] >= free[pos].len() {
            list.iter_mut()
                .filter(|e| usize::from(e.position) == pos)
                .for_each(|e| e.dropped = true);
        }
        drop_player(&mut list, p);
        take_foreigner(&mut list, &mut foreigners, p);
    }
    club.strengths = None;
}

/// The walk over the sorted list that settles how many of each kind
/// play (`FUN_0042c802` at 0x42cc4e, `FUN_0042ef3b` at 0x42f17c): an
/// entry is taken while its kind has room in `most` (0x8784f0) and the
/// system can still close as `likes` asks — with `left` of the ten field
/// places open, defence D = c2..c5, midfield M = c6..c9, a left side
/// c4 + c7 and a right side c5 + c6:
/// - 2, 3: c10 + left > least strikers;
/// - 4 / 5: its side under two and as 2; a side above the other is put
///   off (pending), one below it after a put-off starts the walk anew;
/// - 7 / 6: as 4 / 5 but asking what 8 and 9 ask;
/// - 8, 9: M < most midfield, D + left > least defence, c10 + left at
///   least the least strikers and D + c10 + left > both leasts;
/// - 10: c10 < most strikers and D + left > least defence.
///
/// A taken entry drops its man's entries (`taken` sees him after) and
/// the walk ends at ten. Returns the count taken.
fn pick_kinds(list: &mut [Entry], most: &[i16], likes: Likes, c: &mut [i32; FIELD], mut taken: impl FnMut(&mut [Entry], usize)) -> i32 {
    let (mut n, mut pending) = (0i32, false);
    let mut i = 0;
    while i < list.len() {
        let (p, pos) = (list[i].player, usize::from(list[i].position));
        i += 1;
        if list[i - 1].dropped || c[pos] >= i32::from(most.get(pos).copied().unwrap_or(0)) {
            continue;
        }
        let left = 10 - n;
        let defence = c[2] + c[3] + c[4] + c[5];
        let midfield = c[6] + c[7] + c[8] + c[9];
        let (left_side, right_side) = (c[4] + c[7], c[5] + c[6]);
        let behind = midfield < likes.most_midfield
            && defence + left > likes.least_defence
            && c[10] + left >= likes.least_strikers
            && defence + c[10] + left > likes.least_defence + likes.least_strikers;
        let mut restart = false;
        // A back (4, 5) keeps a striker's place more than the
        // behind's test does (`param_3[4] < c10 + 10 - n` against its
        // `<=`); a wide midfielder (6, 7) asks the behind's alone.
        let strikers = c[10] + left > likes.least_strikers;
        let mut side = |mine: i32, other: i32, also: bool| -> bool {
            if mine < 2 && also {
                if mine > other {
                    pending = true;
                    return false;
                }
                restart = mine < other && pending;
                return true;
            }
            false
        };
        let ok = match pos {
            2 | 3 => strikers,
            4 => side(left_side, right_side, strikers),
            5 => side(right_side, left_side, strikers),
            7 => side(left_side, right_side, behind),
            6 => side(right_side, left_side, behind),
            8 | 9 => behind,
            10 => c[10] < likes.most_strikers && defence + left > likes.least_defence,
            _ => false,
        };
        if std::env::var_os("XP_TRACE").is_some() {
            eprintln!("   T i{} p{} pos{} key{} ok{} n{} c{:?} pending{}", i - 1, p, pos, list[i - 1].key & 0xfff, ok, n, c, pending);
        }
        if !ok {
            continue;
        }
        list.iter_mut().filter(|e| e.player == p).for_each(|e| e.dropped = true);
        n += 1;
        c[pos] += 1;
        taken(list, p);
        if n >= 10 {
            break;
        }
        if restart {
            pending = false;
            i = 0;
        }
    }
    n
}

/// The closing count: a centre back if none, a striker up to three, then
/// a man more on each of 9 down to 6 under two, while under ten.
fn fill_kinds(c: &mut [i32; FIELD], n: &mut i32) {
    if *n < 10 && c[2] == 0 {
        c[2] = 1;
        *n += 1;
    }
    if *n < 10 && c[10] < FILLED_STRIKERS {
        c[10] += 1;
        *n += 1;
    }
    for k in (6..=9).rev() {
        if *n < 10 && c[k] < 2 {
            c[k] += 1;
            *n += 1;
        }
    }
}

/// The formation stood anew in a match (`FUN_0042ef3b`, after a
/// computer's replacement `FUN_004145c7` and the coach's swaps
/// `FUN_004136f3`, `FUN_004138df`): the keeper's spot set; each man of
/// the places 1..10 weighed on the kinds 2..10 as the co-trainer weighs
/// (`FUN_006a144e`, a fifth when not fresh at all, half under 30 %, the
/// "always" and "never" marks but for a national side), sorted; the
/// kinds counted as [`pick_kinds`] does with 4, 6, 3, 1 and topped up
/// ([`fill_kinds`]); the defence (sum 1..5, 0x877530..) and the midfield
/// (2..6, 0x877890..) rows laid from place 1 on past the places in
/// `kept` (`FUN_00430730`, `FUN_004307b0`), the attack's straight after
/// (`FUN_00430130`); then the places 1..10 cleared and those not kept,
/// grouped by the kind under their spot (`FUN_00696cc5`) in place order,
/// filled from the list as the co-trainer fills.
pub(crate) fn restand(tables: &Tables, club: &mut ClubState, kept: u16, national: bool) {
    let status = |p: usize| club.status.get(p).copied().unwrap_or_default();
    let fitness = |p: usize| crate::lineup::fitness_of(&club.fitness, p);
    let mut spots = club.lineup.spots;
    spots[0] = KEEPER_SPOT;
    let mut list: Vec<Entry> = Vec::new();
    for place in 1..FIELD {
        let Some(p) = club.lineup.field[place] else { continue };
        let Some(player) = club.players.get(p) else { continue };
        for position in 2..FIELD as u8 {
            let mut value = tables.strength_at(player, fitness(p), position);
            let fresh = fresh_percent(fitness(p).freshness);
            if fresh == 0 {
                value /= 5;
            } else if fresh < 30 {
                value /= 2;
            }
            let s = status(p);
            let mark = if national {
                0
            } else if s.always {
                ALWAYS_KEY
            } else if s.never {
                NEVER_KEY
            } else {
                NORMAL_KEY
            };
            let key = i32::from((value | mark) as i16);
            let at = list.iter().position(|e| e.key < key).unwrap_or(list.len());
            list.insert(at, Entry { player: p, position, key, dropped: false });
        }
    }
    let mut c = [0i32; FIELD];
    let mut n = pick_kinds(&mut list, &tables.co_trainer.most, RESTAND_LIKES, &mut c, |_, _| {});
    fill_kinds(&mut c, &mut n);
    let pick = |rows: &[Part], wanted: [i32; 4]| -> Vec<(i16, i16)> {
        rows.iter()
            .find(|r| r.counts[0] == LAST_ROW || r.counts.map(i32::from) == wanted)
            .map_or_else(Vec::new, |r| r.spots.clone())
    };
    let mut slot = 1;
    let mut lay = |part: &[(i16, i16)], skip: u16| {
        let mut j = 0;
        while j < part.len() && slot < FIELD {
            if skip & (1 << slot) == 0 {
                spots[slot] = part[j];
                j += 1;
            }
            slot += 1;
        }
    };
    let defence = (c[2] + c[3] + c[4] + c[5]) as usize;
    if let Some(rows) = defence.checked_sub(1).and_then(|d| tables.co_trainer.every_defence.get(d)) {
        lay(&pick(rows, [c[2], c[3], c[4], c[5]]), kept);
    }
    let midfield = (c[6] + c[7] + c[8] + c[9]) as usize;
    if (2..=6).contains(&midfield)
        && let Some(rows) = tables.co_trainer.every_midfield.get(midfield - 1)
    {
        lay(&pick(rows, [c[6], c[7], c[8], c[9]]), kept);
    }
    // The attack's row ignores the kept places; past the tenth place the
    // original writes on beyond the spots.
    if let Some(attack) = (c[10] as usize).checked_sub(1).and_then(|a| tables.co_trainer.attacks.get(a)) {
        lay(attack, 0);
    }
    list.iter_mut().for_each(|e| e.dropped = false);
    club.lineup.spots = spots;
    let mut free: Vec<Vec<usize>> = vec![Vec::new(); FIELD];
    for place in 0..FIELD {
        if 0 < place {
            club.lineup.field[place] = None;
        }
        if kept & (1 << place) == 0
            && let Some(group) = free.get_mut(usize::from(tables.kind_under(spots[place])))
        {
            group.push(place);
        }
    }
    let mut filled = [0; FIELD];
    let mut i = 0;
    while i < list.len() {
        let (p, pos) = (list[i].player, usize::from(list[i].position));
        let dropped = list[i].dropped;
        i += 1;
        if dropped || filled[pos] >= free[pos].len() {
            continue;
        }
        club.lineup.field[free[pos][filled[pos]]] = Some(p);
        filled[pos] += 1;
        if filled[pos] >= free[pos].len() {
            list.iter_mut().filter(|e| usize::from(e.position) == pos).for_each(|e| e.dropped = true);
        }
        list.iter_mut().filter(|e| e.player == p).for_each(|e| e.dropped = true);
    }
    club.strengths = None;
}

/// Freshness in percent (`FUN_006ff649`).
fn fresh_percent(freshness: [i32; 3]) -> i32 {
    let fresh: i32 = freshness.iter().sum();
    if fresh < 0 {
        0
    } else if fresh <= 10_000 {
        fresh / 100
    } else {
        100
    }
}

/// Before a match, if the manager left it to his co-trainer: the line-up
/// the line-up's special settings ask for, and the bench as "Auto." fills
/// it; then whoever may not play leaves the eleven and the bench
/// (`FUN_00652a86`, `FUN_00696631`).
pub fn before_match(tables: &Tables, club: &mut ClubState) {
    if club.co_trainer && club.line_up_flags & (AUTO_FREE | AUTO_OLD) != 0 {
        let mode = if club.line_up_flags & AUTO_OLD != 0 { FOREIGNERS } else { FREE | FOREIGNERS };
        co_trainer(tables, club, mode);
        bench(tables, club);
    }
    for p in 0..club.players.len() {
        if !may_play(&club.status.get(p).copied().unwrap_or_default()) {
            club.lineup.remove(p);
        }
    }
}

/// What a squad of fewer than eleven counts for by its league
/// (`FUN_006a18c2`'s defaults at 0x8a52a8): the first league, the next five,
/// the rest.
const SHORT_STRENGTHS: [[i16; 4]; 3] = [[140, 500, 450, 450], [80, 200, 200, 250], [20, 50, 100, 80]];

/// The computer clubs of the countries played line up (`FUN_0042a76e` for
/// each club without a human trainer): the co-trainer's line-up in a system
/// of his choosing, three foreigners at most where the league counts them
/// (`FUN_0042c802` with 6), the bench ("Auto.", `FUN_0042a828`), and what
/// the eleven count for in goal, defence, midfield and attack into the
/// team's record (`FUN_006a18c2`), which the matches are scored by. The
/// original does it every week and before the match days.
pub fn computer_lineups(records: &mut crate::records::Records, data: &crate::data::Data) {
    for country in crate::opponent::played_nations(records) {
        for number in 0..records.countries.team_count(usize::from(country)).max(0) as u16 {
            line_up_computer(records, data, country, number);
        }
    }
}

/// One club without a human trainer lined up as [`computer_lineups`] has
/// it; the friendlies' and tournaments' walk does it for each such side
/// of its games (`FUN_0042a702`).
pub fn line_up_computer(records: &mut crate::records::Records, data: &crate::data::Data, country: u16, number: u16) {
    let tables = &data.rules.pitch;
    let Some(team) = records.team(country, number) else { return };
    if team.humans()[0] != 0 {
        return;
    }
    let mut club = crate::load::club_state_of(records, team, data);
    co_trainer(tables, &mut club, FOREIGNERS | FREE);
    bench(tables, &mut club);
    store_line_up(records, data, country, number, &club);
}

/// A human's club on the day of its match, in his turn before it
/// (`FUN_00652a86`, 0x652b5c..0x652c01): a club with a co-trainer whose
/// manager ticked one of the line-up's automatic settings (the human's
/// slot's flags 2 or 4) is lined up by him as [`before_match`] has it —
/// his eleven, the bench "Auto." fills and what the eleven count for
/// (`FUN_006a18c2`) — into the team's record, which the match then
/// plays. Any other human's club keeps the eleven he saved. He lines up
/// by the men's marks as they stood; only then are they marked for the
/// club's next match by its kind (`FUN_0062f609(club, −1)` at 0x652c0a,
/// [`crate::cards::mark_squad`] over team +0x258), and whoever may not
/// play by them comes off the eleven and the bench
/// ([`take_off_unavailable`], 0x652c16) — so a man a straight red banned
/// from this league match, whose mark a match of another kind had
/// cleared, leaves his place empty.
pub fn line_up_human(records: &mut crate::records::Records, data: &crate::data::Data, country: u16, number: u16) {
    let Some(team) = records.team(country, number) else { return };
    if team.humans()[0] == 0 {
        return;
    }
    let mut club = crate::load::club_state_of(records, team, data);
    if club.co_trainer && club.line_up_flags & (AUTO_FREE | AUTO_OLD) != 0 {
        before_match(&data.rules.pitch, &mut club);
        store_line_up(records, data, country, number, &club);
    }
    let kind = records.team(country, number).map_or(0, |t| t.next_kind());
    crate::cards::mark_squad(records, (country, number), kind);
    take_off_unavailable(records, data, country, number);
}

/// Whoever may not play the next match comes off the eleven and the bench
/// (`FUN_00696631`): a listed man the squad does not hold (`FUN_006968c4`)
/// or one [`may_play`] turns away (`FUN_0069692b`) leaves his place
/// empty. Nobody takes it, and what the eleven count for stays.
pub fn take_off_unavailable(records: &mut crate::records::Records, data: &crate::data::Data, country: u16, number: u16) {
    let Some(team) = records.team(country, number) else { return };
    let squad = team.players();
    let keep = |id: u16| -> u16 {
        let free = id != 0
            && squad.contains(&id)
            && records.player(id).is_some_and(|p| may_play(&crate::load::status(records, &data.rules.medical, p)));
        if free { id } else { 0 }
    };
    let (lineup, bench) = (team.lineup().map(keep), team.bench().map(keep));
    let Some(team) = records.team_mut(country, number) else { return };
    team.set_lineup(lineup);
    team.set_bench(bench);
}

/// A line-up the co-trainer laid written into the team's record: the
/// eleven, the bench, the spots, the system and what the eleven count
/// for in goal, defence, midfield and attack (`FUN_006a18c2`; a squad
/// short of eleven by its league's defaults).
fn store_line_up(records: &mut crate::records::Records, data: &crate::data::Data, country: u16, number: u16, club: &ClubState) {
    let Some(team) = records.team(country, number) else { return };
    let squad = team.players();
    let level = team.level();
    let strengths = if squad.len() < FIELD {
        SHORT_STRENGTHS[match level {
            0 => 0,
            1..6 => 1,
            _ => 2,
        }]
    } else {
        data.rules.pitch.parts(&club.lineup, &club.players, &club.fitness).map(|p| p as i16)
    };
    let id = |k: Option<usize>| -> u16 { k.and_then(|k| squad.get(k).copied()).unwrap_or(0) };
    let Some(team) = records.team_mut(country, number) else { return };
    team.set_lineup(club.lineup.field.map(id));
    team.set_bench(club.lineup.bench.map(id));
    team.set_spots(club.lineup.spots.map(|(x, y)| [x, y]));
    team.set_formation(club.formation as u8);
    team.set_strengths(strengths);
}

#[cfg(test)]
mod computer_tests {
    use super::*;

    /// The computer clubs' line-ups over the original's save A: lined up
    /// anew by the replica from the same squads, more than half of them
    /// field the eleven the original's last weekly line-up left in the
    /// save, and a quarter count for the very same strengths (the rest
    /// apart by the fitness the save has moved on since).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_computer_clubs_line_up_as_the_original() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let load = |name: &str| crate::records::Records::from_save(Save::read(&keeps.join(name)).unwrap()).unwrap();
        let (mut ours, theirs) = (load("A.an3"), load("A.an3"));
        let data = crate::data::Data::load(&dir).unwrap();
        computer_lineups(&mut ours, &data);
        let (mut clubs, mut elevens, mut strengths) = (0, 0, 0);
        for country in crate::opponent::played_nations(&theirs) {
            for number in 0..theirs.countries.team_count(usize::from(country)).max(0) as u16 {
                let (x, y) = (ours.team(country, number).unwrap(), theirs.team(country, number).unwrap());
                if y.humans()[0] != 0 || y.players().len() < FIELD {
                    continue;
                }
                clubs += 1;
                let sorted = |t: &crate::records::Team| {
                    let mut v = t.lineup().to_vec();
                    v.sort();
                    v
                };
                elevens += i32::from(sorted(x) == sorted(y));
                strengths += i32::from(x.strengths() == y.strengths());
            }
        }
        assert!(clubs > 200 && elevens * 2 > clubs && strengths * 4 > clubs, "{elevens} elevens, {strengths} strengths of {clubs}");
    }

    /// The human's club on day 279 of the oracle's season (14/84, the
    /// co-trainer free in his system): man 3280, banned for a game by a
    /// straight red whose mark a match of another kind had cleared, is
    /// lined up by the stale mark at the second striker's place, then
    /// marked for the league match and taken off it. The place stays
    /// empty and the bench is the co-trainer's, as the original's day-280
    /// save keeps them, and he is marked for the match.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season from $ANSTOSS3_ORACLE"]
    fn a_banned_man_the_co_trainer_picked_leaves_his_place_empty() {
        use a3_files::an3::Save;
        let (Some(dir), Some(oracle)) = (std::env::var_os("ANSTOSS3_DIR"), std::env::var_os("ANSTOSS3_ORACLE")) else {
            eprintln!("no day-279 save among the saves: ANSTOSS3_DIR or ANSTOSS3_ORACLE is not set");
            return;
        };
        let run = std::path::Path::new(&oracle).join("runs/season");
        let (Ok(before), Ok(after)) = (Save::read(&run.join("day-279.an3")), Save::read(&run.join("day-280.an3"))) else {
            eprintln!("no day-279 save among the saves");
            return;
        };
        let (mut records, theirs) = (crate::records::Records::from_save(before).unwrap(), crate::records::Records::from_save(after).unwrap());
        let data = crate::data::Data::load(std::path::Path::new(&dir)).unwrap();
        assert_eq!(records.player(3280).unwrap().suspension(), 0);
        line_up_human(&mut records, &data, 14, 84);
        let (ours, original) = (records.team(14, 84).unwrap(), theirs.team(14, 84).unwrap());
        assert_eq!(ours.lineup(), [3257, 3261, 3260, 3265, 3268, 9853, 8378, 17001, 3277, 3283, 0]);
        assert_eq!((ours.lineup(), ours.bench()), (original.lineup(), original.bench()));
        assert_eq!(records.player(3280).unwrap().suspension(), 1);
    }

    /// A formation stood anew in a match (`FUN_0042ef3b`) over the
    /// original's save A: each computer club of the first league as its
    /// co-trainer lines it up, its place 4 emptied as by a man hurt off
    /// with no substitution left, keeps its keeper, the keeper's spot and
    /// the empty place on its spot, and stands its nine others again in
    /// the places 1..10.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_formation_stood_anew_keeps_its_men() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut records = crate::records::Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&dir).unwrap();
        let tables = &data.rules.pitch;
        let mut stood = 0;
        for number in 0..18 {
            line_up_computer(&mut records, &data, 14, number);
            let Some(team) = records.team(14, number) else { continue };
            if team.humans()[0] != 0 || team.players().len() < FIELD {
                continue;
            }
            let mut club = crate::load::club_state_of(&records, team, &data);
            let hurt = 4;
            let spot = club.lineup.spots[hurt];
            club.lineup.field[hurt] = None;
            let mut men: Vec<usize> = club.lineup.field[1..].iter().flatten().copied().collect();
            let keeper = club.lineup.field[0];
            restand(tables, &mut club, 1 << hurt, false);
            let mut after: Vec<usize> = club.lineup.field[1..].iter().flatten().copied().collect();
            men.sort();
            after.sort();
            assert_eq!(after, men, "club {number} stands the same men");
            assert_eq!((club.lineup.field[0], club.lineup.spots[0]), (keeper, KEEPER_SPOT));
            assert_eq!((club.lineup.field[hurt], club.lineup.spots[hurt]), (None, spot));
            stood += 1;
        }
        assert!(stood > 10, "only {stood} clubs stood anew");
    }
}
