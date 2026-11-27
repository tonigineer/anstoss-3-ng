//! The duel's text blocks: the tree of them in `texte/textmodus.bin`
//! ([`a3_files::textmodus`]), the blocks found by their ids
//! (`FUN_00739613`, `FUN_00737061`), the block each state past the open
//! attack's opens with (`FUN_0073ae43`'s switch over the pass's state
//! `local_218`), and the descent through a block's children
//! (`FUN_00739635`, [`descend`]): one throw among their weights
//! ([`weights::weight`]), the chosen child's length, the way it puts its
//! text, its copy, its effects on the match ([`effects`]), its men going
//! to their cells and the foul that may end the pass, then on into its
//! own children.

use a3_files::textmodus::Block;

use super::steps::Attack;
use super::{effects, weights, Cell, Duel, CELLS, COUNTED, PLACES, SCENE_LENGTH};
use crate::random::Random;
use crate::sim::{shot_quality, Match};

/// The blocks of the states past the open attack's, by the ids
/// `FUN_0073ae43` looks up.
/// State 9, the ball into the box: low (`0x177a`) or, after a block of
/// the high ball, high (`0x1784`).
const INTO_BOX: (u16, u16) = (6010, 6020);
/// State 0xb, the counter: the man who runs and shoots (`0x1f4a`), or
/// with six throws of ten the passing among two or more defenders
/// (`0x1f54`).
const COUNTER: (u16, u16) = (8010, 8020);
const COUNTER_ODDS: (u32, u32) = (10, 6);
const COUNTER_MEN: usize = 2;
/// State 0xd, the penalty: told (10000), then taken (11000).
const PENALTY: u16 = 10000;
/// State 0xe, the corner (12000), booked to the attacker.
const CORNER: u16 = 12000;
/// State 0xf, the throw-in.
const THROW_IN: u16 = 13000;
/// State 0x10, the free kick shot: from beyond nine metres (`0x36ba`)
/// or from nine or nearer (`0x36c4`), by the duel's length.
const SHOT_FREE_KICK: (u16, u16) = (14010, 14020);
const NEAR: i16 = 10;
/// State 0x11 and 0x12, the free kicks: direct (`0x3aac`, `0x3e94`) or
/// indirect (`0x3aa2`, `0x3e8a`) — the variant (+0x3c8) the 0x11's
/// indirect and the 0x12's direct.
const FREE_KICK: (u16, u16) = (15020, 15010);
const FAR_FREE_KICK: (u16, u16) = (16010, 16020);
/// State 0x16, what happens without meaning; it tells the chance.
const NOTHING: u16 = 20000;
/// State 0x17, the man against the keeper.
const AGAINST_KEEPER: u16 = 8030;
/// States 0x18 and 0x19, the referee's decision against the attacker
/// (`0x468c`) or the defender (`0x4682`): the decision or, by a throw of
/// three that one or two lifts to two, its yellow card.
const AGAINST_ATTACKER: u16 = 18060;
const AGAINST_DEFENDER: u16 = 18050;
const DECISION: (u32, u16) = (3, 2);
/// State 10, the shot (`FUN_00736cd1`): fifteen blocks (`DAT_008a9d9c`)
/// by one throw of a hundred under the weights of how good the shot is
/// (+0x3b0, `DAT_008a9dd8`), the last block standing past them — or
/// past the fourteen first, for the best shot after a block of the flag
/// 0x200. The scenes 6 to 8 shoot worst (2); elsewhere the shooting side's
/// quality ([`shot_quality`], `FUN_0040b8c9`) less one, two at most, and
/// after a block of the flag 0x100 the worst again.
const SHOTS: [u16; 15] = [7010, 7020, 7030, 7040, 7050, 7060, 7070, 7080, 7090, 7100, 7110, 7120, 7130, 7140, 7150];
const SHOT_WEIGHTS: [[i16; 15]; 3] = [
    [50, 8, 4, 6, 4, 6, 3, 1, 1, 3, 3, 3, 3, 3, 2],
    [34, 8, 9, 5, 3, 2, 2, 1, 1, 1, 2, 2, 2, 15, 16],
    [14, 10, 17, 0, 4, 3, 2, 1, 1, 1, 2, 0, 0, 24, 21],
];
const SHOT_ODDS: u32 = 100;
const FAR_SCENES: [i16; 3] = [6, 7, 8];
const WORST_SHOT: i16 = 2;
const WORST_AFTER: u32 = 0x100;
const FEWER_AFTER: u32 = 0x200;
/// The moves a run is, whose next state 9 marks one (+0x3be).
const RUNS: [i16; 2] = [2, 3];
/// The last chosen block's kind of ball (`FUN_0073fad0`, its flags' bits
/// 2 and 3): two the high ball.
const BALL: (u32, u32) = (0xc, 2);
const HIGH: u32 = 2;

/// The penalty's taking, after its telling (11000), and the flag of the
/// block the telling chose that leaves it out (`FUN_007404b0`, the top
/// bit).
const TAKING: u16 = 11000;
const NOT_TAKEN: u32 = 0x8000_0000;
/// Whether the day is watched in the live text (`DAT_00b5d19c` at 0x1b,
/// dialog 0x74's choice): the replica's watched days take the mode the
/// oracle's runs take, whose trace holds no throw of `FUN_007385c7`.
const LIVE_TEXT: bool = false;
/// The scenes a short telling leaves untold until the live text has
/// begun the pass (`FUN_007385c7`).
const UNTOLD_SHORT: [i16; 3] = [6, 7, 8];
/// The length a block with a length of its own (+0x18) spreads by: its
/// +0x19 times a throw of three less one.
const SPREAD: (u32, i16) = (3, 1);
/// The cell a block's man goes to by its +0x25's nibble
/// (`DAT_008a8ee0`, twelve shorts, the last four read on into the next
/// table), and its mirror once the attack turned (`DAT_008a8ef8`).
const GOES_TO: [i16; 16] = [6, 6, 8, 7, 1, 2, 3, 5, 4, 0, 9, 0, 0, 2, 1, 5];
const MIRROR: [i16; CELLS] = [0, 2, 1, 5, 4, 3, 8, 7, 6, 9];
/// The block's men who go (its +0x24's nibbles): the slots 1 to 5 the
/// cell's attackers; the defenders' 6 to 10 go nowhere (`FUN_0073f97b`
/// is empty).
const GOERS: usize = 2;
const ATTACKERS: (u8, u8) = (1, 5);
/// A block of the flag 0x1000 is a foul (`FUN_0073ff50`): its kind
/// (+0x27) and its award (+0x29) go to the duel, and the referee
/// whistles it with the second flags' 0x20 (`FUN_0073ff70`), else under
/// a throw of a hundred — the man who goes down holding his head (the
/// kind 7) below 22 less twice the referee's byte (match +0x451), any
/// other below 78 and twice it.
const FOUL: u32 = 0x1000;
const WHISTLED: u16 = 0x20;
const HEAD: u8 = 7;
const WHISTLE_ODDS: (u32, [(i32, i32); 2]) = (100, [(22, -2), (78, 2)]);
/// The decision (`FUN_00737f96`): the chosen block's severity byte, the
/// match's +0x450 against five with a throw of five a step, the first
/// traits' bit that makes a man rough, the rare one of the worst fouls
/// of a throw of 500, the second blocks from 18000 on.
const SEVERITY: usize = 0x28;
const STRICT: i16 = 5;
const STRICT_ODDS: u32 = 5;
const ROUGH: u16 = 0x400;
const RARE_ODDS: u32 = 500;
const FOLLOWS: u16 = 18000;
/// The set piece a decision that stands opens (`DAT_008a9004`, by the
/// award): 1 the penalty or the free kick, 2 the indirect free kick, 3
/// the free-kick shot; the 5 and 6 of the awards that never stand open
/// nothing. The penalty only below a length of 17 (+0x420), in the scene
/// `DAT_008a8dba` names.
const AWARDED: [u16; 12] = [0, 5, 1, 6, 2, 3, 1, 0, 0, 0, 0, 0];
const LONG: i16 = 0x11;
const PENALTY_SCENE: i16 = -1;
/// The awards whose whistle stands (`DAT_008a9040`, by the block's
/// +0x29).
const STANDS: [bool; 12] = [true, false, true, false, true, true, true, true, true, true, false, true];

/// The block a state past the open attack's opens with, by its id, the
/// tree holding it (`FUN_00739613`; none, no block of the state): the
/// ball into the box (9), the counter (0xb), the penalty (0xd), the
/// corner (0xe, which books the attacker a corner), the throw-in (0xf),
/// the free kicks (0x10 to 0x12, the variant spent), what happens
/// without meaning (0x16, which tells the chance), the man against the
/// keeper (0x17) and the referee's decisions (0x18, 0x19: the first man
/// of the scene's cell standing in the attacker's squad, or the cell's
/// first defender taking the attacker's first place and standing in the
/// defender's), and the shot (10, [`shot`]); the foul's decision (0x13)
/// is [`decision`]'s. The penalty's second block, its
/// taking (11000), follows the first's descent unless the block it
/// chose (+0x324) bears the flags' top bit.
pub(super) fn opening(d: &mut Duel, a: &mut Attack, random: &mut Random) -> Option<u16> {
    let scene = usize::try_from(d.scene).ok().filter(|&s| s < CELLS);
    let id = match d.state {
        9 => {
            if RUNS.contains(&d.moved) {
                d.marks = 1;
            }
            if (d.block_flags & BALL.0) >> BALL.1 == HIGH { INTO_BOX.1 } else { INTO_BOX.0 }
        }
        10 => {
            // +0x3b0, read by the pick alone
            let quality = if FAR_SCENES.contains(&d.scene) {
                WORST_SHOT
            } else {
                let us = usize::from(!d.first);
                let shooting = if d.countered { 1 - us } else { us };
                (i16::from(shot_quality(a.m, shooting, random)) - 1).min(WORST_SHOT)
            };
            shot(d, quality, random)
        }
        0xb => {
            d.countered = true;
            // FUN_0073f622: the defenders of the cell's counted places
            let guards = scene.map_or(0, |s| d.cells[s].foes[..COUNTED].iter().filter(|&&id| id as i16 > 0).count());
            if random.below(COUNTER_ODDS.0) < COUNTER_ODDS.1 && guards >= COUNTER_MEN {
                COUNTER.1
            } else {
                COUNTER.0
            }
        }
        0xd => {
            d.pace = 0;
            PENALTY
        }
        0xe => CORNER,
        0xf => THROW_IN,
        0x10 => {
            if d.length < NEAR { SHOT_FREE_KICK.1 } else { SHOT_FREE_KICK.0 }
        }
        0x11 | 0x12 => {
            let (plain, variant) = if d.state == 0x11 { FREE_KICK } else { FAR_FREE_KICK };
            let id = if d.variant { variant } else { plain };
            d.variant = false;
            id
        }
        0x16 => NOTHING,
        0x17 => {
            d.countered = true;
            AGAINST_KEEPER
        }
        0x18 | 0x19 => {
            let against = d.state == 0x18;
            let cell = &mut d.cells[scene?];
            if !against {
                cell.men[0] = cell.foes[0];
            }
            let mut card = random.below(DECISION.0) as u16;
            if card == 1 {
                card = DECISION.1;
            }
            // FUN_006968c4: the man in the club's squad (+0xb50)
            let squad = if against { a.team } else { a.foe };
            let man = cell.men[0];
            if man == 0 || !squad.is_some_and(|t| t.players().contains(&man)) {
                return None;
            }
            (if against { AGAINST_ATTACKER } else { AGAINST_DEFENDER }) + card
        }
        _ => return None,
    };
    if !a.holds(id) {
        return None;
    }
    match d.state {
        // FUN_0065879c: the attacker's corners, +0x136 the first side's
        0xe => a.m.sides[usize::from(!d.first)].corners += 1,
        0x16 => d.told = true,
        _ => {}
    }
    Some(id)
}

/// The shot's block (`FUN_00736cd1`) of the `quality` its state threw
/// (+0x3b0), the copy of the block chosen last (+0x324) bending it.
fn shot(d: &Duel, quality: i16, random: &mut Random) -> u16 {
    let mut roll = random.below(SHOT_ODDS) as i16;
    let quality = if d.block_flags & WORST_AFTER != 0 { WORST_SHOT } else { quality };
    let most = if quality == 0 && d.block_flags & FEWER_AFTER != 0 { SHOTS.len() - 1 } else { SHOTS.len() };
    let weights = &SHOT_WEIGHTS[quality.clamp(0, WORST_SHOT) as usize];
    for (i, &w) in weights[..most - 1].iter().enumerate() {
        if roll < w {
            return SHOTS[i];
        }
        roll -= w;
    }
    SHOTS[most - 1]
}

/// A state's block and its descent: the block it opens with
/// ([`opening`]) and, for the penalty unless the block its telling chose
/// bears [`NOT_TAKEN`], its taking after; the id of the last block it
/// descends from. Without a tree the id stands and nothing descends.
pub(super) fn state(d: &mut Duel, a: &mut Attack, random: &mut Random) -> Option<u16> {
    let id = opening(d, a, random)?;
    let Some(tree) = a.texts else { return Some(id) };
    descend(d, a, tree.find(id)?, d.scene, random);
    match tree.find(TAKING) {
        Some(at) if d.state == 0xd && d.block_flags & NOT_TAKEN == 0 => {
            descend(d, a, at, d.scene, random);
            Some(TAKING)
        }
        _ => Some(id),
    }
}

/// The referee's decision on a whistled foul (`FUN_00737f96`): the
/// chosen block's severity (its +0x28, `FUN_0073ff90`) — one throw of
/// five for each step the match's +0x450 lies below five lowering it on
/// nought, each step above raising it, the fouler of the first traits'
/// 0x400 (the handle's +0x10) raising and such a man fouled lowering it —
/// names its block (`DECISIONS`, and past them a throw of 500 among two),
/// a caution standing on the man fouled (the live +0x57 bit 8) telling
/// some apart; three name a second block (+0x424). The man fouled takes
/// the scene's first place, the fouler its first defender's, and the
/// block descends, then the second (`FUN_0073ae43` case 0x13). A foul
/// whose award does not stand is called off (`local_220`); one that
/// stands opens the set piece's pass (`DAT_008a9004`): the penalty — or,
/// the duel 17 long or longer, the free kick in the foul's scene — the
/// indirect free kick, the free-kick shot. Returns the decision's block.
pub(super) fn decision(d: &mut Duel, a: &mut Attack, random: &mut Random) -> Option<u16> {
    let base = d.chosen.and_then(|at| a.texts?.get(at)).map_or(0, |b| b.byte(SEVERITY)) as i16;
    let mut severity = base;
    let slot = i16::from(a.m.chance_slot);
    for _ in slot.min(STRICT)..STRICT {
        if random.below(STRICT_ODDS) == 0 {
            severity -= 1;
        }
    }
    for _ in STRICT..slot.max(STRICT) {
        if random.below(STRICT_ODDS) == 0 {
            severity += 1;
        }
    }
    let records = a.records;
    let rough = |id: u16| id != 0 && records.and_then(|r| r.player(id)).is_some_and(|p| p.traits()[0] & ROUGH != 0);
    if rough(d.fouler) {
        severity += 1;
    }
    if rough(d.fouled) {
        severity -= 1;
    }
    let cautioned = (d.fouled != 0).then(|| a.m.sides.iter().any(|s| s.booked.contains(&d.fouled)));
    let (s, b) = (severity, base);
    let mid = (6..=8).contains(&b);
    let (id, follow) = match () {
        _ if (7..=8).contains(&s) && mid && cautioned == Some(false) => (17030, 0),
        _ if (7..=8).contains(&s) && mid && cautioned == Some(true) => (17040, 0),
        _ if s == 6 && mid && cautioned == Some(false) => (17050, 0),
        _ if s == 6 && mid && cautioned == Some(true) => (17060, 0),
        _ if s < 9 && b > 8 => (17070, 18040),
        _ if s < 6 && mid => (17080, 0),
        _ if s < 6 && b > 8 => (17090, 0),
        _ if (6..=8).contains(&s) && b <= 8 => (17100, 18010),
        _ if s >= 9 && b <= 5 => (17110, 18020),
        _ if s >= 9 && mid => (17120, 18020),
        _ if s >= 9 => (if random.below(RARE_ODDS) == 0 { 17150 } else { 17130 }, 0),
        _ if (4..=5).contains(&s) && b <= 5 => (17140, 0),
        _ => (17020, 0),
    };
    d.follow = follow;
    let tree = a.texts;
    let found = tree.map(|t| t.find(id));
    if let Some(at) = found.flatten() {
        if let Some(cell) = usize::try_from(d.scene).ok().and_then(|s| d.cells.get_mut(s)) {
            if d.fouled != 0 {
                cell.men[0] = d.fouled;
            }
            if d.fouler != 0 {
                cell.foes[0] = d.fouler;
            }
        }
        descend(d, a, at, d.scene, random);
    }
    if let Some(at) = tree.filter(|_| d.follow >= FOLLOWS).and_then(|t| t.find(d.follow)) {
        descend(d, a, at, d.scene, random);
    }
    if !d.whistled {
        d.called_off = true;
    } else {
        match AWARDED.get(usize::from(d.award)).copied().unwrap_or(0) {
            1 if d.length < LONG => {
                d.state = 0xd;
                d.last_scene = d.scene;
                d.scene = PENALTY_SCENE;
                d.next_pass = true;
            }
            1 => {
                d.variant = false;
                d.next_scene = Some(d.scene);
                d.state = 0x11;
                d.next_pass = true;
            }
            2 => {
                d.variant = true;
                d.state = 0x11;
                d.next_pass = true;
            }
            3 => {
                d.variant = true;
                d.state = 0x10;
                d.next_pass = true;
            }
            _ => {}
        }
    }
    match found {
        Some(None) => None,
        _ => Some(id),
    }
}

/// The key of the block chosen last (+0x328), nought before any.
pub(super) fn key(d: &Duel, a: &Attack) -> u32 {
    d.chosen.and_then(|at| a.texts?.get(at)).map_or(0, Block::key)
}

/// The descent from the tree's block `from` (`FUN_00739635`), `cell` the
/// cell a run's men go to: the block's children weighed and one throw
/// under the sum of their weights (a short); the child it falls in —
/// none past them, nor below a block without children — sets the duel's
/// length ([`length`]), throws for the way it puts its text ([`tell`]),
/// is copied to the duel (+0x324, `FUN_0073fff0`), books its effects
/// ([`effects::effects`]), sends its men to their
/// cells ([`go`]) and, a foul the referee whistles ([`foul`]), ends the
/// pass (+0x3b4); else the descent goes on below it. Returns the block
/// chosen last.
pub(super) fn descend(d: &mut Duel, a: &mut Attack, from: usize, cell: i16, random: &mut Random) -> Option<usize> {
    let tree = a.texts?;
    let mut chosen = None;
    let mut at = from;
    loop {
        let children = &tree.get(at)?.children;
        if children.is_empty() {
            return chosen;
        }
        let weights: Vec<i16> = children.iter().map(|&c| weights::weight(&tree.blocks[c], d, a, random)).collect();
        let sum = weights.iter().fold(0i16, |s, &w| s.wrapping_add(w));
        let mut roll = random.below(i32::from(sum) as u32) as i16;
        let hit = weights.iter().position(|&w| {
            let hit = roll < w;
            roll = roll.wrapping_sub(w);
            hit
        });
        let Some(&child) = hit.map(|i| &children[i]) else { return chosen };
        let b = &tree.blocks[child];
        length(d, b, random);
        tell(d, b, random);
        chosen = Some(child);
        // FUN_00739a03: the copy, the effects (FUN_00739a37), the men
        d.chosen = chosen;
        d.block_flags = b.flags();
        effects::effects(d, a, b);
        go(d, b, cell);
        if foul(d, a.m, b, random) {
            d.ends = true;
            return chosen;
        }
        at = child;
    }
}

/// The duel's length (+0x420) by a chosen block: below a length of its
/// own (+0x18) the scene's base and a throw on top, else that length
/// spread by +0x19 ([`SPREAD`]) — both throws signed bytes widened.
fn length(d: &mut Duel, b: &Block, random: &mut Random) {
    let own = b.byte(0x18) as i8;
    d.length = if own < 1 {
        let (base, range) = usize::try_from(d.scene).ok().and_then(|s| SCENE_LENGTH.get(s)).copied().unwrap_or((0, 0));
        base.wrapping_add(random.below(i32::from(range) as u32) as i16)
    } else {
        let spread = random.below(i32::from(b.byte(0x19) as i8) as u32) as i16;
        let side = random.below(SPREAD.0) as i16 - SPREAD.1;
        i16::from(own).wrapping_add(spread.wrapping_mul(side))
    };
}

/// The way a chosen block puts its text (`FUN_007385c7`): one throw among
/// its texts in the language (+0x36), unless it tells nothing
/// ([`weights::NO_TEXT`]) or, the live text not yet begun on the pass,
/// the chance goes untold or told short in the scenes 6 to 8 — and only
/// on a day watched in the live text ([`LIVE_TEXT`]). The text itself is
/// display.
fn tell(d: &mut Duel, b: &Block, random: &mut Random) {
    if b.text(weights::LANGUAGE).starts_with(weights::NO_TEXT) || !LIVE_TEXT {
        return;
    }
    if !d.begun && (!d.told || d.short && UNTOLD_SHORT.contains(&d.scene)) {
        return;
    }
    let ways = b.texts.get(weights::LANGUAGE).map_or(0, Vec::len);
    random.below(ways as u32);
    d.begun = true;
}

/// A chosen block's men going to their cells (`FUN_0073a69c`): each of
/// its two goers of the scene's attackers to the cell its +0x25 names
/// ([`GOES_TO`], mirrored once the attack turned) — on a run to the
/// run's own `cell`.
fn go(d: &mut Duel, b: &Block, cell: i16) {
    let mut to = cell;
    for i in 0..GOERS {
        let slot = weights::nibble(u16::from(b.byte(0x24)), i);
        if slot == 0 {
            continue;
        }
        if !RUNS.contains(&d.moved) {
            to = GOES_TO[usize::from(weights::nibble(u16::from(b.byte(0x25)), i))];
            if d.turned {
                to = MIRROR.get(to as usize).copied().unwrap_or(to);
            }
        }
        if (ATTACKERS.0..=ATTACKERS.1).contains(&slot) {
            let from = usize::try_from(d.scene).ok().filter(|&s| s < CELLS);
            if let (Some(from), Some(to)) = (from, usize::try_from(to).ok().filter(|&t| t < CELLS)) {
                step_over(&mut d.cells, from, to, usize::from(slot - ATTACKERS.0));
            }
        }
    }
}

/// An attacker going from a cell to another's front (`FUN_0073f789`, on
/// the cells' rows of shorts as the original lays them, so a cell may
/// send a man to itself): the place `at`'s attacker and the defender
/// beside him — and the defenders' mark of the place `at`, not the
/// first's — lead the other cell, its rows moving back one; the cell
/// closes up behind them over its first five places, and its counted
/// place takes the men the other cell's sixth places lost and their
/// mark. Neither count moves.
fn step_over(cells: &mut [Cell; CELLS], from: usize, to: usize, at: usize) {
    let (man, foe, mark) = (cells[to].man(PLACES - 1), cells[to].man(2 * PLACES - 1), cells[to].marking);
    for k in (1..PLACES).rev() {
        let v = cells[to].man(k - 1);
        cells[to].set_man(k, v);
        let v = cells[to].man(PLACES + k - 1);
        cells[to].set_man(PLACES + k, v);
    }
    cells[to].marking <<= 1;
    let (v, w) = (cells[from].man(at), cells[from].man(PLACES + at));
    cells[to].set_man(0, v);
    cells[to].set_man(PLACES, w);
    let bit = cells[from].marking & 1 << at;
    cells[to].marking |= bit;
    let c = &mut cells[from];
    for k in at..COUNTED {
        let (v, w) = (c.man(k + 1), c.man(PLACES + k + 1));
        c.set_man(k, v);
        c.set_man(PLACES + k, w);
        if c.marks(k + 1) {
            c.marking |= 1 << k;
        } else {
            c.marking &= !(1 << k);
        }
    }
    if c.count > 0 {
        let n = c.count as usize;
        c.set_man(n, man);
        c.set_man(PLACES + n, foe);
        let bit = 1u32.checked_shl((c.count as u32).wrapping_sub(1) & 0x1f).unwrap_or(0) as u16;
        if mark & 1 << (PLACES - 1) == 0 {
            c.marking &= !bit;
        } else {
            c.marking |= bit;
        }
    }
}

/// Whether a chosen block is a foul the referee whistles
/// (`FUN_00737e57`, [`FOUL`]): the foul's kind and award go to the duel
/// either way, and a whistled one whether its award stands
/// ([`STANDS`]).
fn foul(d: &mut Duel, m: &Match, b: &Block, random: &mut Random) -> bool {
    if b.flags() & FOUL == 0 {
        return false;
    }
    d.foul = b.byte(0x27);
    d.award = u16::from(b.byte(0x29));
    if b.second_flags() & WHISTLED == 0 {
        let (base, per) = WHISTLE_ODDS.1[usize::from(d.foul != HEAD)];
        if random.below(WHISTLE_ODDS.0) as i32 >= base + per * i32::from(m.added_draw) {
            return false;
        }
    }
    d.whistled = STANDS.get(usize::from(b.byte(0x29))).copied().unwrap_or(false);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attack(m: &mut Match) -> Attack<'_> {
        Attack { m, clock: Default::default(), team: None, foe: None, records: None, data: None, texts: None, special: 0 }
    }

    /// The corner books the attacker's corner, the second side's when it
    /// attacks; the free kick spends its variant; the ball into the box
    /// goes high after a high ball and marks a run's step; the counter
    /// throws ten for the passing against two defenders.
    #[test]
    fn the_states_open_with_their_blocks() {
        let mut m = Match::default();
        let mut r = Random::new(3);
        let mut d = Duel { state: 0xe, first: false, ..Duel::default() };
        assert_eq!(opening(&mut d, &mut attack(&mut m), &mut r), Some(CORNER));
        assert_eq!((m.sides[0].corners, m.sides[1].corners), (0, 1));
        let mut d = Duel { state: 0x12, variant: true, ..Duel::default() };
        assert_eq!(opening(&mut d, &mut attack(&mut m), &mut r), Some(16020));
        assert!(!d.variant);
        let mut d = Duel { state: 9, moved: 3, block_flags: 0x8000_0009, ..Duel::default() };
        assert_eq!((opening(&mut d, &mut attack(&mut m), &mut r), d.marks), (Some(6020), 1));
        let mut d = Duel { state: 0x10, length: 9, ..Duel::default() };
        assert_eq!(opening(&mut d, &mut attack(&mut m), &mut r), Some(14020));
        for seed in 0..20 {
            let mut d = Duel { state: 0xb, scene: 4, ..Duel::default() };
            d.cells[4].join(7, 2);
            d.cells[4].join(8, 3);
            crate::random::record(true);
            let id = opening(&mut d, &mut attack(&mut m), &mut Random::new(seed));
            let drawn = crate::random::recorded();
            crate::random::record(false);
            assert_eq!(drawn.len(), 1);
            assert_eq!(id, Some(if drawn[0].result < 6 { 8020 } else { 8010 }), "seed {seed}");
            assert!(d.countered);
        }
    }

    /// The shot from the scenes 6 to 8 throws only its pick, by the
    /// worst shot's weights; from elsewhere the shooting side's quality
    /// first. The pick's hundred falls through the weights to the last
    /// block, the fourteenth for the best shot after a block of 0x200; a
    /// block of 0x100 makes any shot the worst.
    #[test]
    fn the_shot_picks_its_block_by_its_quality() {
        let mut m = Match::default();
        for seed in 0..30 {
            let mut d = Duel { state: 10, scene: 7, ..Duel::default() };
            crate::random::record(true);
            let id = opening(&mut d, &mut attack(&mut m), &mut Random::new(seed));
            let drawn = crate::random::recorded();
            crate::random::record(false);
            assert_eq!(drawn.len(), 1);
            let (mut roll, mut want) = (drawn[0].result as i16, SHOTS[14]);
            for (i, &w) in SHOT_WEIGHTS[2][..14].iter().enumerate() {
                if roll < w {
                    want = SHOTS[i];
                    break;
                }
                roll -= w;
            }
            assert_eq!(id, Some(want), "seed {seed}");
            let mut d = Duel { state: 10, scene: 3, ..Duel::default() };
            crate::random::record(true);
            opening(&mut d, &mut attack(&mut m), &mut Random::new(seed));
            let drawn = crate::random::recorded();
            crate::random::record(false);
            assert_eq!(drawn.last().map(|x| x.range), Some(SHOT_ODDS));
            assert!(drawn.len() >= 2, "seed {seed}");
        }
        let d = Duel { block_flags: FEWER_AFTER, ..Duel::default() };
        let pick = |d: &Duel, quality: i16| (0..200).map(|s| shot(d, quality, &mut Random::new(s))).collect::<Vec<_>>();
        assert!(!pick(&d, 0).contains(&SHOTS[14]) && pick(&d, 0).contains(&SHOTS[13]));
        assert!(pick(&Duel::default(), 0).contains(&SHOTS[14]));
        let d = Duel { block_flags: WORST_AFTER, ..Duel::default() };
        assert_eq!(pick(&d, 0), pick(&Duel::default(), 2));
    }

    /// The decision against the defender puts the cell's first defender
    /// in the attacker's first place and throws three, the defender's
    /// squad unknown handing nothing.
    #[test]
    fn the_decision_throws_for_its_card() {
        let mut m = Match::default();
        let mut d = Duel { state: 0x19, scene: 2, ..Duel::default() };
        d.cells[2].take(5, 1);
        d.cells[2].join(9, 1);
        crate::random::record(true);
        assert_eq!(opening(&mut d, &mut attack(&mut m), &mut Random::new(1)), None);
        assert_eq!(crate::random::recorded().iter().map(|x| x.range).collect::<Vec<_>>(), vec![3]);
        crate::random::record(false);
        assert_eq!(d.cells[2].men[0], 9);
    }

    /// A block of the weight and flags with fields at the game's offsets.
    fn block(weight: i16, flags: u32, second: u16, more: &[(usize, &[u8])]) -> Block {
        let (w, f, s) = (weight.to_le_bytes(), flags.to_le_bytes(), second.to_le_bytes());
        let mut fields: Vec<(usize, &[u8])> = vec![(0x16, &w), (0x78, &f), (0x7c, &s)];
        fields.extend_from_slice(more);
        Block::with("x", &fields)
    }

    /// The descent throws under its children's doubled weights, the hit
    /// child's own length spreads by two throws and the scene's by one,
    /// and the foul whistled always ends it with its award; children that
    /// weigh nothing choose nothing and draw nothing.
    #[test]
    fn the_descent_throws_down_to_the_foul() {
        let mut blocks = vec![block(0, 0, 0, &[]), block(0, 0, 0, &[]), block(3, 0, 0, &[(0x18, &[12]), (0x19, &[4])])];
        blocks.push(block(1, FOUL, WHISTLED, &[(0x27, &[1]), (0x29, &[2])]));
        blocks[0].children = vec![1, 2];
        blocks[2].children = vec![3];
        let tree = a3_files::textmodus::Tree { blocks };
        let mut m = Match::default();
        let mut a = Attack { texts: Some(&tree), ..attack(&mut m) };
        let mut d = Duel { scene: 4, ..Duel::default() };
        crate::random::record(true);
        let chosen = descend(&mut d, &mut a, 0, 4, &mut Random::new(5));
        let ranges: Vec<u32> = crate::random::recorded().iter().map(|x| x.range).collect();
        crate::random::record(false);
        assert_eq!(ranges, vec![6, 4, 3, 2, 11]);
        assert_eq!((chosen, d.chosen, d.block_flags), (Some(3), Some(3), FOUL));
        assert_eq!((d.ends, d.foul, d.award, d.whistled), (true, 1, 2, true));
        assert!((17..28).contains(&d.length));
        let mut d = Duel { scene: 4, ..Duel::default() };
        crate::random::record(true);
        assert_eq!(descend(&mut d, &mut a, 1, 4, &mut Random::new(5)), None);
        let mut blocks = vec![block(0, 0, 0, &[]), block(0, 0, 0, &[])];
        blocks[0].children = vec![1];
        let tree = a3_files::textmodus::Tree { blocks };
        let mut a = Attack { texts: Some(&tree), ..attack(&mut m) };
        assert_eq!(descend(&mut d, &mut a, 0, 4, &mut Random::new(5)), None);
        assert!(crate::random::recorded().is_empty());
        crate::random::record(false);
        assert_eq!(d.chosen, None);
    }

    /// The decision weighs the foul's severity: at the match's +0x450 of
    /// five nothing bends it and a middling foul (7) names 17100 and its
    /// second block 18010; below five each step throws five. A stood
    /// award of 2 opens the penalty below a length of 17, past it the
    /// free kick in the foul's scene; the award 4 the indirect free kick;
    /// a whistle that does not stand calls the foul off. The man fouled
    /// and the fouler take the scene's first places.
    #[test]
    fn the_referee_decides_the_foul() {
        let with = |id: u16| block(1, 0, 0, &[(0x14, &id.to_le_bytes())]);
        let mut blocks = vec![block(0, 0, 0, &[]), block(1, FOUL, 0, &[(SEVERITY, &[7])])];
        blocks.extend([17100, 18010, 17030, 17080].map(with));
        let tree = a3_files::textmodus::Tree { blocks };
        let mut m = Match { chance_slot: 5, ..Match::default() };
        let decide = |m: &mut Match, d: &mut Duel, seed: u64| {
            let mut a = Attack { texts: Some(&tree), ..attack(m) };
            crate::random::record(true);
            let id = decision(d, &mut a, &mut Random::new(seed));
            let drawn: Vec<(u32, u32)> = crate::random::recorded().iter().map(|x| (x.range, x.result)).collect();
            crate::random::record(false);
            (id, drawn)
        };
        let start = |award: u16, whistled: bool, length: i16, fouled: u16| Duel {
            state: super::super::turn::DECISION,
            chosen: Some(1),
            scene: 3,
            award,
            whistled,
            length,
            fouler: 9,
            fouled,
            ..Duel::default()
        };
        let mut d = start(2, true, 10, 0);
        assert_eq!(decide(&mut m, &mut d, 1), (Some(17100), vec![]));
        assert_eq!((d.follow, d.state, d.scene, d.last_scene, d.next_pass), (18010, 0xd, PENALTY_SCENE, 3, true));
        assert_eq!((d.cells[3].foes[0], d.called_off), (9, false));
        let mut d = start(2, true, 20, 0);
        decide(&mut m, &mut d, 1);
        assert_eq!((d.state, d.next_scene, d.variant, d.next_pass), (0x11, Some(3), false, true));
        let mut d = start(4, true, 20, 0);
        decide(&mut m, &mut d, 1);
        assert_eq!((d.state, d.variant, d.next_pass), (0x11, true, true));
        let mut d = start(1, false, 20, 7);
        assert_eq!(decide(&mut m, &mut d, 1).0, Some(17030));
        assert_eq!((d.cells[3].men[0], d.cells[3].foes[0], d.follow), (7, 9, 0));
        assert_eq!((d.state, d.next_pass, d.called_off), (super::super::turn::DECISION, false, true));
        m.chance_slot = 0;
        for seed in 0..20 {
            let (id, drawn) = decide(&mut m, &mut start(1, false, 20, 0), seed);
            assert_eq!(drawn.iter().map(|x| x.0).collect::<Vec<_>>(), vec![STRICT_ODDS; 5]);
            let lowered = drawn.iter().filter(|x| x.1 == 0).count();
            assert_eq!(id, Some(if lowered <= 1 { 17100 } else { 17080 }), "seed {seed}");
        }
    }

    /// A chosen block's goer takes his place's attacker and defender to
    /// the cell its nibble names — mirrored once the attack turned, the
    /// run's own on a run — and his cell closes up behind him.
    #[test]
    fn the_blocks_men_go_to_their_cells() {
        let b = block(1, 0, 0, &[(0x24, &[0x01]), (0x25, &[0x04])]);
        let start = || {
            let mut d = Duel { scene: 4, ..Duel::default() };
            d.cells[4].take(7, 2);
            d.cells[4].take(8, 3);
            d.cells[4].mark_at(9, 0);
            d
        };
        let mut d = start();
        go(&mut d, &b, 6);
        assert_eq!((d.cells[1].men[0], d.cells[1].foes[0], d.cells[1].marking), (7, 9, 1));
        assert_eq!((d.cells[4].men, d.cells[4].foes, d.cells[4].marking), ([8, 0, 0, 0, 0, 0], [0; PLACES], 0));
        let mut d = Duel { turned: true, ..start() };
        go(&mut d, &b, 6);
        assert_eq!(d.cells[2].men[0], 7);
        let mut d = Duel { moved: 2, ..start() };
        go(&mut d, &b, 6);
        assert_eq!(d.cells[6].men[0], 7);
    }

    /// The installation's tree holds every block a state opens with.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_tree_holds_the_states_blocks() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else { return };
        let tree = a3_files::textmodus::load(std::path::Path::new(&dir)).expect("textmodus.bin");
        let ids = [INTO_BOX.0, INTO_BOX.1, COUNTER.0, COUNTER.1, PENALTY, 11000, CORNER, THROW_IN, SHOT_FREE_KICK.0, SHOT_FREE_KICK.1];
        let more = [FREE_KICK.0, FREE_KICK.1, FAR_FREE_KICK.0, FAR_FREE_KICK.1, NOTHING, AGAINST_KEEPER];
        let decisions = [AGAINST_ATTACKER, AGAINST_ATTACKER + 2, AGAINST_DEFENDER, AGAINST_DEFENDER + 2];
        for id in ids.into_iter().chain(more).chain(decisions) {
            assert!(tree.find(id).is_some(), "{id}");
        }
    }
}
