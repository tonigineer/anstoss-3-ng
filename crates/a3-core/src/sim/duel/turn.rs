//! The duel's turn (`FUN_0073ae43` from 0x73c9ea, past its switch over
//! the pass's state `local_218`): a step whose descent chose a block
//! (its key +0x328 moved on from `local_22c`) goes on in the state and
//! the scene the block names, and the step's tail reads the block's
//! flags for what ends the steps.

use a3_files::textmodus::Block;

use super::steps::Attack;
use super::{goal, Cell, Duel, CELLS, COUNTED, SCENE_LANE};
use crate::random::Random;
use crate::sim::MINUTE_UP;

/// The state a whistled foul (+0x3b4) goes on in: the referee's
/// decision (`FUN_00737f96`, [`super::texts::decision`]).
pub(super) const DECISION: u16 = 0x13;
/// The states that end the pass for a new one of their own
/// (`DAT_008a8dd4`): the penalty, the corner, the throw-in and the free
/// kicks, 0xd to 0x12.
const NEW_PASS: [bool; 26] = {
    let mut t = [false; 26];
    let mut s = 0xd;
    while s <= 0x12 {
        t[s] = true;
        s += 1;
    }
    t
};
/// The states the attack's turn mirrors (`DAT_008a8eac`, the others
/// standing): the wings swap.
const TURNED: [u16; 9] = [0, 2, 1, 3, 5, 4, 7, 6, 8];
/// The states that go on in the cell the step's pass or run played to
/// (`DAT_008a8e44`): the open attack's 1 to 8, the ball into the box (9)
/// and the counter (0xb).
const BY_CELL: [bool; 26] = {
    let mut t = [false; 26];
    let mut s = 1;
    while s <= 0xb {
        t[s] = s != 10;
        s += 1;
    }
    t
};
/// The state each cell goes on in (`DAT_008a8e08`).
const STATE_AT: [u16; CELLS] = [9, 4, 5, 6, 8, 7, 1, 3, 2, 11];
/// The scene each state goes on in when not by the cell (`DAT_008a8da0`),
/// -1 keeping the scene.
const SCENE_AFTER: [i16; 26] =
    [-1, 6, 8, 7, 1, 2, 3, 5, 4, 0, -1, 9, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1];
/// The cells whose men gather in the box (`DAT_008aa02c`).
const GATHER: [usize; 8] = [2, 1, 5, 4, 3, 8, 7, 6];

/// The chosen block's flags the step's tail reads past the goal
/// ([`goal::books`]): the top bit ends the pass (`FUN_007404b0`),
/// 0x40000000 the half's minute (`FUN_0073fcc0`); its second flags' 0x200
/// a chance the live view shows (`FUN_00740330`).
const PASS_OVER: u32 = 0x8000_0000;
const TIME_UP: u32 = 0x4000_0000;
const SHOWN: u16 = 0x200;
/// The shown chance's throw, always under it (`FUN_0073ae43` at
/// 0x73d43c); the chance itself (`FUN_0065c772`) goes to the boxes
/// (0x22) only.
const SHOWN_ODDS: u32 = 100;
/// The chance box's line by a throw of a hundred (`FUN_0065c772`): under
/// 20 the kind 0, under 50 the kind 1, under 80 the kind 2, else 3.
const CHANCE_KINDS: [u32; 3] = [20, 50, 80];

/// The turn after a step whose descent chose `b` (the copy at +0x324): a
/// whistled foul goes on to its decision, else the block's next state
/// (+0x34a, `FUN_0073fc60`; nought stays) — mirrored once the attack
/// turned — in the `target` cell its pass or run played to (`local_242`,
/// -1 for none) when the state goes by the cell, the state then the
/// cell's, else in the state's own scene, the one before kept (+0x322);
/// the scene's lane shown (+0x418). In the box (scene 0) the men of the
/// cells about it gather ([`gather`]). A state of its own pass
/// ([`NEW_PASS`]) ends this one (`local_214`, [`Duel::next_pass`]).
pub(super) fn turn(d: &mut Duel, b: &Block, target: i16) {
    if d.ends {
        d.state = DECISION;
        d.ends = false;
        return;
    }
    let next = u16::from(b.next_state());
    if next == 0 {
        return;
    }
    d.next_pass = NEW_PASS[usize::from(next)];
    let mut state = next;
    if d.turned {
        state = TURNED.get(usize::from(state)).copied().unwrap_or(state);
    }
    let at = usize::from(state);
    match usize::try_from(target).ok().filter(|&t| t < CELLS) {
        Some(t) if BY_CELL.get(at) == Some(&true) => {
            d.scene = target;
            state = STATE_AT[t];
            d.shown = SCENE_LANE[t];
        }
        _ => {
            if let Some(&scene) = SCENE_AFTER.get(at).filter(|&&s| s >= 0) {
                d.last_scene = d.scene;
                d.scene = scene;
                d.shown = SCENE_LANE[scene as usize];
            }
        }
    }
    d.state = state;
    if d.scene == 0 {
        gather(&mut d.cells, d.last_scene);
    }
}

/// The step's tail after the turn: a goal books ([`goal::book`]), else a
/// shown chance throws its hundred; then the pass over or a foul called
/// off ([`Duel::called_off`]), the half's minute up (the match's
/// [`MINUTE_UP`], the pass ending without a new one) or the turn's new
/// pass end the steps. Returns whether they go on.
pub(super) fn tail(d: &mut Duel, a: &mut Attack, b: &Block, random: &mut Random) -> bool {
    let flags = b.flags();
    if goal::books(b) {
        goal::book(d, a, b, random);
    } else if b.second_flags() & SHOWN != 0 && random.below(SHOWN_ODDS) < SHOWN_ODDS {
        chance(d, a, random);
    }
    if flags & PASS_OVER != 0 || d.called_off {
        return false;
    }
    if flags & TIME_UP != 0 {
        d.next_pass = false;
        a.m.flags |= MINUTE_UP;
        return false;
    }
    !d.next_pass
}

/// The shown chance into its box (`FUN_0065c772`), with the goal boxes
/// on and in a marked match (+0x474): the scoring side's latest who had
/// the ball (+0x404, the others' +0x40a once the ball went the other
/// way, +0x3a8) where his club's squad holds him (`FUN_006968c4`), the
/// one before him laying it on (`FUN_0073a9ae`, `FUN_0073a9c3`); the
/// title names the attacker's club (+0x31c) either way. Its line's kind
/// throws a hundred ([`CHANCE_KINDS`]).
fn chance(d: &mut Duel, a: &Attack, random: &mut Random) {
    if !a.clock.boxed || a.m.nat_bits == 0 {
        return;
    }
    let (men, club) = if d.countered { (d.others, a.foe) } else { (d.carriers, a.team) };
    if men[0] == 0 || !super::effects::in_squad(club, men[0]) {
        return;
    }
    let throw = random.below(SHOWN_ODDS);
    let kind = CHANCE_KINDS.iter().position(|&k| throw < k).unwrap_or(CHANCE_KINDS.len()) as u8;
    let sides = crate::live::Walked::of_sides(a.m);
    d.chance = Some(crate::live::ChanceBox { sides, named: usize::from(!d.first), man: men[0], assist: men[1], kind, ..Default::default() });
}

/// The men of the cells about the box gathering in it (`FUN_0073a823`),
/// but those of the scene the ball came from (`from`): each cell's
/// attackers from its fifth place to its first take the box's first free
/// place of five, and while one of the box's first five defenders' places
/// is free the defender beside each takes it, none too. The men stay in
/// their own cells.
fn gather(cells: &mut [Cell; CELLS], from: i16) {
    for &c in GATHER.iter().filter(|&&c| c as i16 != from) {
        let cell = cells[c];
        let free = |row: &[u16]| row[..COUNTED].iter().position(|&id| id == 0).unwrap_or(COUNTED);
        let (mut man, mut foe) = (free(&cells[0].men), free(&cells[0].foes));
        for at in (0..COUNTED).rev() {
            if cell.men[at] as i16 > 0 {
                if man < COUNTED {
                    cells[0].men[man] = cell.men[at];
                    man += 1;
                }
                if cells[0].foes[foe] == 0 && foe < COUNTED {
                    cells[0].foes[foe] = cell.foes[at];
                    foe += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Match;

    fn block(next: u8, flags: u32, second: u16) -> Block {
        let (f, s) = (flags.to_le_bytes(), second.to_le_bytes());
        Block::with("x", &[(0x26, &[next]), (0x78, &f), (0x7c, &s)])
    }

    /// A pass to cell 3 whose block goes on in a state of the open attack
    /// goes on in cell 3's state 6 there; a run that passes on (no
    /// target) in the state's own scene, mirrored once the attack turned;
    /// the ball into the box gathers the men about it but the scene's; a
    /// corner ends the pass for its own; a whistled foul goes to its
    /// decision; nought stays.
    #[test]
    fn the_chosen_block_turns_the_duel() {
        let mut d = Duel { state: 2, scene: 8, ..Duel::default() };
        turn(&mut d, &block(1, 0, 0), 3);
        assert_eq!((d.state, d.scene, d.shown, d.next_pass), (6, 3, 3, false));
        let mut d = Duel { state: 2, scene: 8, turned: true, ..Duel::default() };
        turn(&mut d, &block(4, 0, 0), -1);
        assert_eq!((d.state, d.scene, d.last_scene, d.shown), (5, 2, 8, 1));
        let mut d = Duel { state: 4, scene: 1, ..Duel::default() };
        d.cells[1].take(5, 2);
        d.cells[2].take(6, 2);
        d.cells[2].join(7, 3);
        d.cells[3].take(8, 2);
        d.cells[3].take(9, 2);
        turn(&mut d, &block(9, 0, 0), -1);
        assert_eq!((d.state, d.scene, d.last_scene), (9, 0, 1));
        assert_eq!((d.cells[0].men, d.cells[0].foes), ([6, 9, 8, 0, 0, 0], [7, 0, 0, 0, 0, 0]));
        assert_eq!(d.cells[2].men[0], 6);
        let mut d = Duel { state: 3, scene: 7, ..Duel::default() };
        turn(&mut d, &block(0xe, 0, 0), 4);
        assert_eq!((d.state, d.scene, d.next_pass), (0xe, 7, true));
        let mut d = Duel { state: 3, scene: 7, ends: true, ..Duel::default() };
        turn(&mut d, &block(1, 0, 0), 4);
        assert_eq!((d.state, d.scene, d.ends), (DECISION, 7, false));
        let mut d = Duel { state: 3, scene: 7, ..Duel::default() };
        turn(&mut d, &block(0, 0, 0), 4);
        assert_eq!((d.state, d.scene), (3, 7));
    }

    /// The tail books a goal without the shown chance's throw and goes
    /// on, throws the shown chance's hundred and goes on, and ends at the
    /// pass over, the minute up (no new pass) and a new pass.
    #[test]
    fn the_steps_tail_reads_the_blocks_flags() {
        let mut m = Match::default();
        let run = |d: &mut Duel, m: &mut Match, b: &Block| {
            crate::random::record(true);
            let mut a = Attack { m, clock: Default::default(), team: None, foe: None, records: None, data: None, texts: None, special: 0 };
            let on = tail(d, &mut a, b, &mut Random::new(1));
            let n = crate::random::recorded().len();
            crate::random::record(false);
            (on, n)
        };
        let mut d = Duel { first: true, holder: 4, ..Duel::default() };
        assert_eq!(run(&mut d, &mut m, &block(0, 0x40, SHOWN)), (true, 0));
        assert_eq!(m.goals, [1, 0]);
        assert_eq!(run(&mut Duel::default(), &mut m, &block(0, 0, SHOWN)), (true, 1));
        assert_eq!(run(&mut Duel::default(), &mut m, &block(0, PASS_OVER, 0)), (false, 0));
        let mut d = Duel { next_pass: true, ..Duel::default() };
        assert_eq!(run(&mut d, &mut m, &block(0, TIME_UP, 0)), (false, 0));
        assert!(!d.next_pass && m.flags & MINUTE_UP != 0);
        assert_eq!(run(&mut Duel { next_pass: true, ..Duel::default() }, &mut m, &block(0, 0, 0)), (false, 0));
    }
}
