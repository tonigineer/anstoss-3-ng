//! The duel's text blocks: the tree of them in `texte/textmodus.bin`
//! ([`a3_files::textmodus`]), the blocks found by their ids
//! (`FUN_00739613`, `FUN_00737061`), and the block each state past the
//! open attack's opens with (`FUN_0073ae43`'s switch over the pass's
//! state `local_218`). The descent through a block's children
//! (`FUN_00739635`) waits, so a state hands its first block and the duel
//! stops there.

use super::steps::Attack;
use super::{Duel, CELLS, COUNTED};
use crate::random::Random;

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
/// The moves a run is, whose next state 9 marks one (+0x3be).
const RUNS: [i16; 2] = [2, 3];
/// The last chosen block's kind of ball (`FUN_0073fad0`, its flags' bits
/// 2 and 3): two the high ball.
const BALL: (u32, u32) = (0xc, 2);
const HIGH: u32 = 2;

/// The block a state past the open attack's opens with, by its id, the
/// tree holding it (`FUN_00739613`; none, no block of the state): the
/// ball into the box (9), the counter (0xb), the penalty (0xd), the
/// corner (0xe, which books the attacker a corner), the throw-in (0xf),
/// the free kicks (0x10 to 0x12, the variant spent), what happens
/// without meaning (0x16, which tells the chance), the man against the
/// keeper (0x17) and the referee's decisions (0x18, 0x19: the first man
/// of the scene's cell standing in the attacker's squad, or the cell's
/// first defender taking the attacker's first place and standing in the
/// defender's). The shot (10) and the penalty's outcome (0x13) name
/// theirs from the shot, which waits. The penalty's second block, its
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Match;

    fn attack(m: &mut Match) -> Attack<'_> {
        Attack { m, clock: Default::default(), team: None, foe: None, records: None, texts: None, special: 0 }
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
