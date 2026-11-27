//! The duel's steps (`FUN_0073ae43`'s inner loop over the pass's state
//! `local_218`): a step of the open attack's states 1 to 8 picks its move
//! by the state's weights and the scene's cell ([`pick_move`],
//! `FUN_00736dab`), the move the cell it plays to, and hands the text
//! block of the scene, the move and that cell to the texts
//! (`FUN_00739635`), which choose the block's turn and the state it
//! leads to (+0x34a, `FUN_0073fc60`). A move that finds no cell to play
//! to runs no block: the move goes back (+0x3a6) and the step is drawn
//! again, at most [`MOST_STEPS`] and one.
//!
//! A block the tree lacks (`FUN_00739599` finds none), or whose descent
//! ([`texts::descend`]) chooses nothing, leaves the chosen block's key
//! (+0x328) as the last step left it (`local_22c`), and the step is drawn
//! again too. The states from 9 on open with a block of their own
//! ([`texts::state`]) and step again the same way. A step whose descent
//! chooses a block turns the duel to the state and scene the block names
//! ([`turn::turn`]), and its tail ([`turn::tail`]) goes on to the next
//! step or ends the steps. A whistled foul's step is the referee's
//! decision ([`texts::decision`]): a set piece it awards ends the steps
//! for that set piece's pass.

use a3_files::textmodus::Tree;

use super::{texts, turn, Cell, Duel, CELLS, COUNTED, PLACES, SCENE_LANE};
use crate::random::Random;
use crate::records::{Records, Team};
use crate::sim::{Clock, Match};

/// The steps a pass takes past its first (`local_224` past 0x14 ends it
/// after the step).
const MOST_STEPS: i16 = 20;

/// The moves a step picks (+0x3a4), as the texts name their blocks: the
/// pass to another cell ("Paß zu …"), the run that passes on ("Läuft zu
/// S und paßt …"), the run ("Läuft zu …") and the run with a man beside
/// ("… mit Begleitung"), the shot ("Torschuß"), the three headers after a
/// high ball ("Kopfballduell"), the tackle ("Zweikampf").
const PASS: i16 = 0;
const RUN_PASS: i16 = 1;
const RUN: i16 = 2;
const RUN_WITH: i16 = 3;
const SHOT: i16 = 4;
const HEADERS: (i16, i16) = (5, 7);
const TACKLE: i16 = 8;
const MOVES: usize = 9;

/// The moves' weights (`FUN_00736dab`'s tables at 0x8a9e38, 0x8a9e80,
/// 0x8a9ec8, 0x8a9f10 and 0x8a9f58, 4 shorts a move of which three are
/// read), a column by the defenders the scene's cell holds — none, one,
/// two or more. A weight with the top bit counts its share of the man
/// `FUN_0073f317` names, a hundred for the step's nought. The headers
/// count only after a high ball, and with men to head: one and a defender
/// the first, one and two the second, two and one the third.
const MOVE_WEIGHTS: [[[u16; 3]; MOVES]; 5] = [
    [[40, 60, 40], [0, 0, 0], [0x8037, 0x800f, 0], [0, 0x800f, 0x8005], [1, 1, 1], [0, 0, 0], [0, 40, 0], [0, 0, 60], [0, 35, 55]],
    [[40, 60, 40], [0, 0, 0], [0x8037, 0x800f, 0], [0, 0, 0], [1, 1, 1], [0, 0, 0], [0, 40, 0], [0, 0, 60], [0, 35, 55]],
    [[50, 70, 50], [0, 0, 0], [0x8037, 0, 0], [0, 0x800f, 0], [1, 1, 1], [0, 0, 0], [0, 40, 0], [0, 0, 60], [0, 35, 55]],
    [[40, 60, 40], [0, 0x800f, 0x8005], [0x8037, 0x800f, 0], [0, 0, 0], [15, 10, 5], [0, 0, 0], [0, 40, 0], [0, 0, 60], [0, 35, 55]],
    [[40, 60, 40], [0, 0x800f, 0x8005], [0x8037, 0x800f, 0], [0, 0, 0], [48, 32, 16], [0, 0, 0], [0, 40, 0], [0, 0, 60], [0, 35, 55]],
];
/// The weights each state 1 to 8 picks by.
const STATE_WEIGHTS: [usize; 8] = [0, 0, 1, 2, 2, 3, 3, 4];
const SHARED: u16 = 0x8000;
const SHARE: i32 = 100;
/// The last chosen block's kind of ball a header needs: its flags' bits
/// 2 and 3 at two (`FUN_0073fad0` on the block's copy at +0x324).
const HIGH_BALL: (u32, u32, u32) = (0xc, 2, 2);

/// The cells a move plays to from each scene's, ended by 99 ('c'): the
/// pass's (`DAT_008a9b88`, `FUN_00735ef1`), the headers' (`DAT_008a9d30`,
/// `FUN_0073679f`), the run that passes on (`DAT_008a9ccc`) and the runs'
/// (`DAT_008a9c68`, both `FUN_007363a7`).
const END: u8 = 99;
const PASS_TO: [[u8; CELLS]; CELLS] = [
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 2, 3, 4, 99, 0, 0, 0, 0, 0],
    [0, 1, 4, 5, 99, 0, 0, 0, 0, 0],
    [0, 1, 4, 6, 7, 99, 0, 0, 0, 0],
    [0, 1, 2, 3, 5, 6, 7, 8, 99, 0],
    [0, 2, 4, 7, 8, 99, 0, 0, 0, 0],
    [0, 1, 2, 3, 4, 5, 7, 8, 99, 0],
    [1, 2, 4, 6, 8, 99, 0, 0, 0, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 99, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];
const HEAD_TO: [[u8; CELLS]; CELLS] = [
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 3, 6, 99, 0, 0, 0, 0, 0, 0],
    [0, 8, 5, 99, 0, 0, 0, 0, 0, 0],
    [0, 1, 6, 4, 99, 0, 0, 0, 0, 0],
    [0, 3, 5, 6, 8, 7, 99, 0, 0, 0],
    [0, 2, 8, 4, 99, 0, 0, 0, 0, 0],
    [1, 7, 3, 99, 0, 0, 0, 0, 0, 0],
    [6, 8, 4, 3, 5, 99, 0, 0, 0, 0],
    [2, 7, 5, 99, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];
const RUN_PASS_TO: [[u8; CELLS]; CELLS] = [
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 6, 99, 0, 0, 0, 0, 0, 0, 0],
    [2, 1, 99, 0, 0, 0, 0, 0, 0, 0],
    [2, 8, 99, 0, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];
const RUN_TO: [[u8; CELLS]; CELLS] = [
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 3, 99, 0, 0, 0, 0, 0, 0, 0],
    [0, 5, 99, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 4, 6, 7, 99, 0, 0, 0, 0],
    [0, 3, 5, 7, 99, 0, 0, 0, 0, 0],
    [0, 2, 4, 7, 8, 99, 0, 0, 0, 0],
    [1, 3, 4, 7, 99, 0, 0, 0, 0, 0],
    [4, 6, 8, 99, 0, 0, 0, 0, 0, 0],
    [2, 5, 4, 7, 99, 0, 0, 0, 0, 0],
    [99, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];

/// A cell's score when none of its first five attackers counts: the
/// cell is out of reach (`FUN_0073f4f6`'s 0xff9d).
const NO_SCORE: i16 = -99;
/// The parts a cell's score counts in (`FUN_0073f4f6`'s thousand).
const SCORE_UNIT: i32 = 1000;
/// The score the best cell lifts all to (the pickers' 3).
const SCORE_FLOOR: i16 = 3;
/// What a cell weighs to the pickers, by cell and the lane it shows
/// (`DAT_008a9b48`, four bytes a cell, read at [`SCENE_LANE`], which
/// `DAT_008a9bec` repeats), in tenths.
const REACH: [[u8; 4]; CELLS] = [
    [10, 10, 10, 10],
    [10, 10, 10, 30],
    [10, 30, 10, 10],
    [10, 10, 10, 20],
    [10, 10, 20, 10],
    [10, 20, 10, 10],
    [10, 10, 10, 15],
    [10, 10, 15, 10],
    [10, 15, 10, 10],
    [10, 10, 10, 10],
];
const TENTHS: f32 = 10.0;
/// The pass into cell 0, the box, by the scene it comes from
/// (`DAT_008a9c00`).
const INTO_BOX: [f32; CELLS] = [1.0, 3.0, 3.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0];
/// A cell whose men are good (1) or bad (2) at the ability 0x800
/// (`FUN_0073f361`, `DAT_008a9b70`), and an empty cell by the scene's men
/// at 0x2000 (`FUN_0073f3f2`, `DAT_008a9b7c`).
const GOOD_AT: (u16, [f32; 3]) = (0x800, [1.0, 2.0, 0.7]);
const FREE_AT: (u16, [f32; 3]) = (0x2000, [1.0, 1.5, 0.5]);
/// Whether a cell lies far from a scene's, by cell and scene
/// (`DAT_008a8f38`): the special tactic 5 lifts the far ones, 4 the near
/// ones, by half (`DAT_0080db2c`), and the passing's length bends the
/// near ones.
const FAR: [[u8; CELLS]; CELLS] = [
    [0, 1, 1, 1, 1, 1, 0, 0, 0, 0],
    [1, 0, 0, 1, 1, 0, 1, 0, 0, 0],
    [1, 0, 0, 0, 1, 1, 0, 0, 1, 0],
    [1, 1, 0, 0, 1, 0, 1, 1, 0, 0],
    [1, 1, 1, 1, 0, 1, 1, 1, 1, 0],
    [1, 0, 1, 0, 1, 0, 0, 1, 1, 0],
    [0, 1, 0, 1, 1, 0, 0, 0, 1, 0],
    [0, 0, 0, 1, 1, 1, 0, 0, 1, 0],
    [0, 0, 1, 0, 1, 1, 1, 1, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];
const SPECIAL_FAR: u16 = 5;
const SPECIAL_NEAR: u16 = 4;
const LIFT: f32 = 1.5;
/// The scenes whose pass into the box the passing's risk bends.
const RISKY_FROM: [usize; 3] = [3, 4, 5];
/// The passing word's length and risk (`FUN_0069ba03`, `FUN_0069bb8c`:
/// bits 0 to 2 and 3 to 5, three where no club stands); a field
/// bends its weight by a quarter a step from three (`DAT_0080db44`,
/// `DAT_0080dcb0`).
const LENGTH: (u16, u16) = (7, 0);
const RISK: (u16, u16) = (0x38, 3);
const MIDDLE: i32 = 3;
const BEND: f64 = 4.0;
/// The pickers' weights, a hundredfold before they are cut
/// (`DAT_0080db24`, `__ftol`).
const HUNDRED: f64 = 100.0;

/// The block a move hands the texts: by the scene's row
/// (`DAT_008a9af8`; the scenes 0 and 9 read the ninth row, all nought),
/// the move and the cell it plays to (`DAT_008a93ce` + row × 0xcc +
/// move × 0x14, `FUN_00739599`; its first id, by the move alone, goes
/// unread). An id of nought finds the tree's root (`FUN_00737061`).
const BLOCK_ROW: [usize; CELLS] = [8, 3, 4, 5, 7, 6, 0, 2, 1, 8];
/// The blocks by row, move (the tackle's past them) and cell
/// (`DAT_008a93ce`, the ninth row left out).
const BLOCKS: [[[u16; CELLS]; 8]; 8] = [
    [
        [1018, 1012, 1017, 1013, 1014, 1015, 0, 1011, 1016, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 1021, 0, 1022, 1023, 0, 0, 1024, 0, 0],
        [0, 1031, 0, 1032, 1033, 1032, 0, 1034, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 1051, 1051, 1053, 0, 1053, 0, 1052, 0, 0],
        [0, 1061, 1061, 1063, 0, 1063, 0, 1062, 0, 0],
        [0, 1071, 1071, 1073, 0, 1073, 0, 1072, 0, 0],
    ],
    [
        [1018, 1017, 1012, 1015, 1014, 1013, 1016, 1011, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 1021, 0, 1023, 1022, 0, 1024, 0, 0],
        [0, 0, 1031, 1032, 1033, 1032, 0, 1034, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 1051, 1051, 1053, 0, 1053, 0, 1052, 0, 0],
        [0, 1061, 1061, 1063, 0, 1063, 0, 1062, 0, 0],
        [0, 1071, 1071, 1073, 0, 1073, 0, 1072, 0, 0],
    ],
    [
        [0, 2013, 2013, 0, 2011, 0, 2012, 0, 2012, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 2021, 0, 2022, 0, 2022, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 2043, 2042, 2044, 2041, 0, 2042, 0],
        [0, 0, 0, 2053, 2052, 2053, 2051, 0, 2051, 0],
        [0, 0, 0, 2063, 2062, 2063, 2061, 0, 2061, 0],
    ],
    [
        [3011, 0, 3014, 3012, 3013, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [3021, 0, 0, 3022, 0, 0, 0, 0, 0, 0],
        [3032, 0, 0, 3033, 0, 0, 3031, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [3051, 0, 0, 3052, 0, 0, 3053, 0, 0, 0],
        [3061, 0, 0, 3062, 0, 0, 3063, 0, 0, 0],
        [3071, 0, 0, 3072, 0, 0, 3073, 0, 0, 0],
    ],
    [
        [3011, 3014, 0, 0, 3013, 3012, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [3021, 0, 0, 0, 0, 3022, 0, 0, 0, 0],
        [3032, 0, 0, 0, 0, 3033, 0, 0, 3031, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [3051, 0, 0, 0, 0, 3052, 0, 0, 3053, 0],
        [3061, 0, 0, 0, 0, 3062, 0, 0, 3063, 0],
        [3071, 0, 0, 0, 0, 3072, 0, 0, 3073, 0],
    ],
    [
        [4015, 4011, 4011, 0, 4014, 0, 4012, 4013, 4012, 0],
        [0, 4021, 4021, 0, 0, 0, 4022, 0, 4022, 0],
        [4031, 4032, 4032, 0, 4034, 0, 4033, 4035, 4033, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [4053, 4051, 4051, 0, 4054, 0, 4052, 0, 4052, 0],
        [4063, 4061, 4061, 0, 4064, 0, 4062, 0, 4062, 0],
        [4073, 4071, 4071, 0, 4074, 0, 4072, 0, 4072, 0],
    ],
    [
        [4015, 4011, 4011, 0, 4014, 0, 4012, 4013, 4012, 0],
        [0, 4021, 4021, 0, 0, 0, 4022, 0, 4022, 0],
        [4031, 4032, 4032, 0, 4034, 0, 4033, 4035, 4033, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [4053, 4051, 4051, 0, 4054, 0, 4052, 0, 4052, 0],
        [4063, 4061, 4061, 0, 4064, 0, 4062, 0, 4062, 0],
        [4073, 4071, 4071, 0, 4074, 0, 4072, 0, 4072, 0],
    ],
    [
        [5011, 5013, 5013, 5012, 0, 5012, 5014, 5015, 5014, 0],
        [0, 5021, 5021, 0, 0, 0, 0, 0, 0, 0],
        [5031, 0, 0, 5032, 0, 5032, 0, 5033, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [5051, 0, 0, 5052, 0, 5052, 5053, 5054, 5053, 0],
        [5061, 0, 0, 5062, 0, 5062, 5063, 5064, 5063, 0],
        [5071, 0, 0, 5072, 0, 5072, 5073, 5074, 5073, 0],
    ],
];

/// The shot's block by scene (`DAT_008a9ae4`, `FUN_00739613`): the ball
/// into the box from scene 0, the shot elsewhere.
const SHOT_BLOCKS: [u16; CELLS] = [6010, 3040, 3040, 4040, 5040, 4040, 1040, 2030, 1040, 0];
/// The tackle's blocks (`DAT_008a9d94`): one against one, the one who
/// faces two, two against one — read as `FUN_00736b4f` reads the cell.
const TACKLE_BLOCKS: [u16; 3] = [9010, 9020, 9030];

/// What the steps read of the attack: the match, the clock (+0x318),
/// the attacker's club and the defender's, the records, the tree of text
/// blocks (none: every id stands), and the attacker's special tactic (the
/// tactic flags' bits 7 to 9, the club object's +0xac).
pub(super) struct Attack<'a> {
    pub m: &'a mut Match,
    pub clock: Clock,
    pub team: Option<&'a Team>,
    pub foe: Option<&'a Team>,
    pub records: Option<&'a Records>,
    pub data: Option<&'a crate::data::Data>,
    pub texts: Option<&'a Tree>,
    pub special: u16,
}

impl Attack<'_> {
    /// Whether the tree holds a block of the id (`FUN_00737061`).
    pub fn holds(&self, id: u16) -> bool {
        self.texts.is_none_or(|t| t.find(id).is_some())
    }
}

/// The pass's steps, from its scene's men: each step's move by the
/// state's weights, the cell it plays to, the block it hands the texts
/// and their descent — the duel turning once it chose a block — or,
/// finding no cell, no block of the id or nothing to choose, the move
/// back and the step drawn again. A state past 8 hands its own block.
/// The tackle's block, found, takes the scene's first defender off
/// (`FUN_0073f988`) when the cell holds one. A run's next step marks
/// +0x3be: two for a pass or a shot, one for a run or a tackle; after
/// another move the tackle's cue (`local_234`, +0x3c4), which only its
/// texts' effects raise, marks one. Without a tree the first block
/// handed stands. Returns whether the steps ran to their end — not
/// stopped short by a scene off the cells or no tree.
pub(super) fn steps(d: &mut Duel, a: &mut Attack, random: &mut Random) -> bool {
    // local_230: the last move a header or tackle, which leaves the
    // first five moves to pick
    let mut five = false;
    // local_234: the tackle's cue, what the last step's tackle returned
    let mut cue = false;
    let mut over = false;
    // local_22c: the chosen block's key as the last turn left it
    let mut last = texts::key(d, a);
    while !over {
        d.steps += 1;
        over = d.steps > MOST_STEPS;
        // local_214: only this step's turn opens a new pass
        d.next_pass = false;
        d.turned = match d.state {
            2 | 5 | 7 => true,
            0xe => d.turned,
            _ => false,
        };
        d.marks = 0;
        // local_242: the cell the step's pass or run played to, -1 none
        let (handed, target) = match usize::from(d.state).checked_sub(1).and_then(|s| STATE_WEIGHTS.get(s)) {
            None if d.state == turn::DECISION => {
                let id = texts::decision(d, a, random);
                if d.next_pass {
                    return true;
                }
                (id.map(|id| (id, d.scene)), -1)
            }
            None => (texts::state(d, a, random).map(|id| (id, d.scene)), -1),
            Some(&table) => {
                let Some(scene) = usize::try_from(d.scene).ok().filter(|&s| s < CELLS) else { return false };
                step(d, a, table, scene, (&mut five, &mut cue), random)
            }
        };
        let key = texts::key(d, a);
        if handed.is_none() || a.texts.is_some() && key == last {
            d.moved = d.last_move;
            continue;
        }
        d.handed = handed;
        let Some(b) = a.texts.zip(d.chosen).and_then(|(t, at)| t.get(at)) else { return false };
        last = key;
        turn::turn(d, b, target);
        if !turn::tail(d, a, b, random) {
            return true;
        }
    }
    true
}

/// A step of the open attack's states 1 to 8 by the state's weights
/// `table` from the `scene`'s cell: its move, the block it hands (the
/// tree holding it) after its descent, and the cell a pass or run played
/// to; `five` and `cue` the moves' marks the next step reads.
fn step(d: &mut Duel, a: &mut Attack, table: usize, scene: usize, (five, cue): (&mut bool, &mut bool), random: &mut Random) -> (Option<(u16, i16)>, i16) {
    let wide = matches!(d.moved, RUN | RUN_WITH);
    d.last_move = d.moved;
    d.moved = pick_move(d, a.m, &MOVE_WEIGHTS[table], *five, random);
    if wide {
        d.marks = match d.moved {
            PASS | SHOT => 2,
            RUN_PASS | RUN | TACKLE => 1,
            _ => 0,
        };
    } else if *cue {
        d.marks = 1;
    }
    *cue = false;
    *five = d.moved >= HEADERS.0;
    let (handed, target) = match d.moved {
        PASS => pass(d, a, random).map_or((None, -1), |h| (Some(h), h.1)),
        SHOT => (Some((SHOT_BLOCKS[scene], d.scene)), -1),
        TACKLE => {
            let handed = tackle(&d.cells[scene]).map(|block| {
                d.cue = false;
                (block, d.scene)
            });
            (handed, -1)
        }
        mv if (HEADERS.0..=HEADERS.1).contains(&mv) => (header(d, a, mv, random), -1),
        mv => run(d, a.m, mv, random).map_or((None, -1), |(h, target)| (Some(h), target)),
    };
    let handed = handed.filter(|&(id, _)| a.holds(id));
    if let Some((id, cell)) = handed {
        if let Some(at) = a.texts.and_then(|t| t.find(id)) {
            texts::descend(d, a, at, cell, random);
        }
        if d.moved == TACKLE && d.cells[scene].guards() > 0 {
            drop_first_foe(&mut d.cells[scene]);
        }
        // FUN_00736b4f returns +0x3c4 once its descent chose a block
        *cue = d.moved == TACKLE && d.cue;
    }
    (handed, target)
}

/// The step's move (`FUN_00736dab`): every move's weight at the column
/// of the scene's defenders — the pass only while a cell it plays to is
/// in reach ([`score`]), the run not twice running, the headers by the
/// last block's ball and the men to head, after a header or tackle the
/// first five alone — and one throw under their sum; past them the pass.
fn pick_move(d: &Duel, m: &Match, weights: &[[u16; 3]; MOVES], five: bool, random: &mut Random) -> i16 {
    let Some(cell) = usize::try_from(d.scene).ok().and_then(|s| d.cells.get(s)) else { return PASS };
    let men = cell.present();
    let foes = cell.guards().min(2);
    let high = (d.block_flags & HIGH_BALL.0) >> HIGH_BALL.1 == HIGH_BALL.2;
    let mut w = [0i16; MOVES];
    for (i, row) in weights.iter().enumerate().take(if five { 5 } else { MOVES }) {
        if (i == 0 && !in_reach(d, m)) || (d.last_move == RUN && i == RUN as usize) {
            continue;
        }
        let v = row[foes];
        w[i] = if v & SHARED != 0 {
            (i32::from(v & !SHARED) * SHARE / 100) as i16
        } else {
            let heads = match i {
                5 => high && men > 0 && foes > 0,
                6 => high && men > 0 && foes > 1,
                7 => high && men > 1 && foes > 0,
                _ => true,
            };
            if heads { v as i16 } else { 0 }
        };
    }
    let sum = w.iter().fold(0i16, |s, &x| s.wrapping_add(x));
    let mut roll = random.below(i32::from(sum) as u32) as i16;
    for (i, &x) in w.iter().enumerate() {
        if roll < x {
            return i as i16;
        }
        roll -= x;
    }
    PASS
}

/// Whether a cell the pass plays to from the scene's is in reach
/// (`FUN_00735e1e`).
fn in_reach(d: &Duel, m: &Match) -> bool {
    targets(&PASS_TO, d.scene).iter().any(|&t| score(&d.cells[t], m) != NO_SCORE)
}

/// The cells a move's row names from a scene.
fn targets(rows: &[[u8; CELLS]; CELLS], scene: i16) -> Vec<usize> {
    let Some(row) = usize::try_from(scene).ok().and_then(|s| rows.get(s)) else { return Vec::new() };
    row.iter().take_while(|&&t| t != END).map(|&t| usize::from(t)).collect()
}

/// A cell's score (`FUN_0073f4f6`): the part in the match
/// ([`Match::part_of`], `FUN_006587d9`) of its first attacker who counts,
/// less its first defender's who does, in thousands; out of reach
/// ([`NO_SCORE`]) when no attacker counts.
fn score(cell: &Cell, m: &Match) -> i16 {
    let first = |row: &[u16]| row[..COUNTED].iter().filter(|&&id| id as i16 > 0).map(|&id| m.part_of(id)).find(|&p| p != 0);
    let Some(ours) = first(&cell.men).map(i32::from) else { return NO_SCORE };
    (first(&cell.foes).map_or(ours, |theirs| ours - i32::from(theirs)) / SCORE_UNIT) as i16
}

/// Whether a cell's attackers are good (1) or, none good, bad (2) at an
/// ability, by their words (the live man's +0xc and +0xe, record +0x1c4
/// and +0x1c6), over its six places.
fn word_mark(cell: &Cell, records: Option<&Records>, bit: u16) -> usize {
    let mut mark = 0;
    for &id in &cell.men {
        let Some(p) = (id as i16 > 0).then(|| records.and_then(|r| r.player(id))).flatten() else { continue };
        if p.good() & bit != 0 {
            return 1;
        }
        if p.bad() & bit != 0 {
            mark = 2;
        }
    }
    mark
}

/// Whether a cell's first five places hold no defender (`FUN_0073f483`).
fn unguarded(cell: &Cell) -> bool {
    cell.foes[..COUNTED].iter().all(|&id| id as i16 <= 0)
}

/// The scores of a row's cells and the lift that brings the best of
/// those in reach to [`SCORE_FLOOR`].
fn scores(d: &Duel, m: &Match, row: &[usize]) -> (Vec<i16>, i16) {
    let scores: Vec<i16> = row.iter().map(|&t| score(&d.cells[t], m)).collect();
    let best = scores.iter().copied().filter(|&s| s != NO_SCORE).fold(NO_SCORE, i16::max);
    (scores, if best < SCORE_FLOOR { SCORE_FLOOR - best } else { 0 })
}

/// A cell's base weight to the pickers: its lifted score, one at least,
/// times its [`REACH`] in tenths.
fn reach(t: usize, score: i16, lift: i16) -> f32 {
    let lifted = i32::from(score.wrapping_add(lift).max(1));
    (lifted * i32::from(REACH[t][lane(t) as usize])) as f32 / TENTHS
}

/// The lane a cell shows (`DAT_008a8e30`).
fn lane(t: usize) -> i16 {
    SCENE_LANE.get(t).copied().unwrap_or(0)
}

/// One throw under the weights' sum and the row's cell it falls in; past
/// them the row's end.
fn throw_for(row: &[usize], weights: &[i32], random: &mut Random) -> usize {
    let mut roll = random.below(weights.iter().sum::<i32>() as u32) as i32;
    for (&t, &w) in row.iter().zip(weights) {
        if roll < w {
            return t;
        }
        roll -= w;
    }
    usize::from(END)
}

/// The passing word's field bent about three, a quarter a step.
fn bend(team: Option<&Team>, (mask, shift): (u16, u16)) -> f64 {
    let field = team.map_or(MIDDLE, |t| i32::from((t.passing() & mask) >> shift));
    f64::from(field - MIDDLE) / BEND + 1.0
}

/// The pass (`FUN_007362e2`): its cell ([`pass_target`]) and the lane
/// it shows; none from the scenes 0 and 9.
fn pass(d: &mut Duel, a: &Attack, random: &mut Random) -> Option<(u16, i16)> {
    let scene = usize::try_from(d.scene).ok()?;
    let t = pass_target(d, a, random)?;
    d.shown = lane(t);
    Some((block(scene, PASS, t), t as i16))
}

/// The cell the pass plays to (`FUN_00735ef1`): each cell of its row in
/// reach weighs its [`reach`], three times into the box from the wings'
/// scenes ([`INTO_BOX`]), by its men's ability 0x800, an empty cell by
/// the scene's men's 0x2000, the special tactic's far or near lift, a
/// near cell the passing's length, the box from the scenes 3 to 5 its
/// risk — each step kept in single precision —, a hundredfold and cut.
fn pass_target(d: &Duel, a: &Attack, random: &mut Random) -> Option<usize> {
    let scene = usize::try_from(d.scene).ok()?;
    let row = targets(&PASS_TO, d.scene);
    if row.is_empty() {
        return None;
    }
    let (scores, lift) = scores(d, a.m, &row);
    let free = FREE_AT.1[word_mark(&d.cells[scene], a.records, FREE_AT.0)];
    let weights: Vec<i32> = row
        .iter()
        .zip(&scores)
        .map(|(&t, &s)| {
            if s == NO_SCORE {
                return 0;
            }
            let mut w = reach(t, s, lift);
            if t == 0 {
                w *= INTO_BOX[scene];
            }
            w *= GOOD_AT.1[word_mark(&d.cells[t], a.records, GOOD_AT.0)];
            if unguarded(&d.cells[t]) {
                w *= free;
            }
            let far = FAR[t][scene] != 0;
            if (a.special == SPECIAL_FAR && far) || (a.special == SPECIAL_NEAR && !far) {
                w *= LIFT;
            }
            if !far {
                w = (f64::from(w) * bend(a.team, LENGTH)) as f32;
            }
            if RISKY_FROM.contains(&scene) && t == 0 {
                w = (f64::from(w) * bend(a.team, RISK)) as f32;
            }
            (f64::from(w) * HUNDRED) as i32
        })
        .collect();
    Some(throw_for(&row, &weights, random))
}

/// A header (`FUN_00736aa5`): its cell ([`header_target`]) and the lane
/// it shows.
fn header(d: &mut Duel, a: &Attack, mv: i16, random: &mut Random) -> Option<(u16, i16)> {
    let scene = usize::try_from(d.scene).ok()?;
    let t = header_target(d, a, random)?;
    d.shown = lane(t);
    Some((block(scene, mv, t), t as i16))
}

/// The cell a header plays to (`FUN_0073679f`): as the pass's, every
/// cell of its row though — out of reach at one —, without the box's
/// lift, the near cells' and the passing's bends.
fn header_target(d: &Duel, a: &Attack, random: &mut Random) -> Option<usize> {
    let scene = usize::try_from(d.scene).ok()?;
    let row = targets(&HEAD_TO, d.scene);
    if row.is_empty() {
        return None;
    }
    let (scores, lift) = scores(d, a.m, &row);
    let free = FREE_AT.1[word_mark(&d.cells[scene], a.records, FREE_AT.0)];
    let weights: Vec<i32> = row
        .iter()
        .zip(&scores)
        .map(|(&t, &s)| {
            let mut w = reach(t, s, lift);
            w *= GOOD_AT.1[word_mark(&d.cells[t], a.records, GOOD_AT.0)];
            if unguarded(&d.cells[t]) {
                w *= free;
            }
            if a.special == SPECIAL_FAR && FAR[t][scene] != 0 {
                w *= LIFT;
            }
            (f64::from(w) * HUNDRED) as i32
        })
        .collect();
    Some(throw_for(&row, &weights, random))
}

/// A run (`FUN_0073661c`): the run that passes on to a cell of its row
/// ([`RUN_PASS_TO`]), else — none in it, or none to throw — a run to a
/// cell of the runs' row ([`RUN_TO`]); the cell and the lane it shows,
/// and the cell the duel turns to — the run's, none for the run that
/// passes on.
fn run(d: &mut Duel, m: &Match, mv: i16, random: &mut Random) -> Option<((u16, i16), i16)> {
    let scene = usize::try_from(d.scene).ok()?;
    let mut kind = mv;
    if kind == RUN_PASS && targets(&RUN_PASS_TO, d.scene).is_empty() {
        kind = RUN;
    }
    let mut t = None;
    if kind == RUN_PASS {
        t = run_target(d, m, &RUN_PASS_TO, random);
        if t.is_none() {
            kind = RUN;
        }
    }
    if kind != RUN_PASS {
        t = run_target(d, m, &RUN_TO, random);
    }
    let t = t.filter(|&t| t != usize::from(END))?;
    d.shown = lane(t);
    Some(((block(scene, kind, t), t as i16), if kind == RUN_PASS { -1 } else { t as i16 }))
}

/// The cell a run goes to (`FUN_007363a7`): each cell of the row in
/// reach weighs its lifted score and its [`REACH`] in tenths summed, a
/// hundredfold; none when nothing weighs.
fn run_target(d: &Duel, m: &Match, rows: &[[u8; CELLS]; CELLS], random: &mut Random) -> Option<usize> {
    let row = targets(rows, d.scene);
    if row.is_empty() {
        return None;
    }
    let (scores, lift) = scores(d, m, &row);
    let weights: Vec<i32> = row
        .iter()
        .zip(&scores)
        .map(|(&t, &s)| {
            if s == NO_SCORE {
                return 0;
            }
            let lifted = f64::from(s.wrapping_add(lift).max(1));
            ((lifted + f64::from(REACH[t][lane(t) as usize]) / f64::from(TENTHS)) * HUNDRED) as i32
        })
        .collect();
    if weights.iter().sum::<i32>() < 1 {
        return None;
    }
    Some(throw_for(&row, &weights, random))
}

/// The tackle's block (`FUN_00736b4f`) by the scene's first two places
/// of each side; none without an attacker and a defender in the first.
fn tackle(cell: &Cell) -> Option<u16> {
    if cell.men[0] == 0 || cell.foes[0] == 0 {
        return None;
    }
    let which = if cell.men[1] == 0 {
        usize::from(cell.foes[1] == 0)
    } else if cell.foes[1] == 0 {
        2
    } else {
        0
    };
    Some(TACKLE_BLOCKS[which])
}

/// The cell's first defender off, the others closing up over its six
/// places and the sixth left empty (`FUN_0073f988`); the marks stay.
fn drop_first_foe(cell: &mut Cell) {
    if let Some(at) = cell.foes.iter().position(|&id| id != 0) {
        cell.foes.copy_within(at + 1.., at);
        cell.foes[PLACES - 1] = 0;
    }
}

/// The block a move to a cell hands the texts from a scene ([`BLOCKS`]).
fn block(scene: usize, mv: i16, t: usize) -> u16 {
    let row = BLOCK_ROW.get(scene).and_then(|&r| BLOCKS.get(r));
    row.and_then(|r| r.get(mv as usize)).and_then(|r| r.get(t)).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// State 2's scene 8 with its man and one defender, a man alone in
    /// cell 4: the moves weigh the pass 60, both runs 15, the shot 1 and
    /// the tackle 35 — a throw under 126 —, the pass and the runs go to
    /// cell 4, the one in reach (1800 a pass, 1100 a run), the tackle
    /// faces the one defender (9020). With cell 4 empty nothing is in
    /// reach: the pass weighs nought and the runs find no cell, so the
    /// step is drawn again until the shot or the tackle.
    #[test]
    fn the_steps_pick_their_moves_and_cells() {
        let mut m = Match::default();
        m.sides[0].entries[..2].copy_from_slice(&[1, 2]);
        m.sides[0].parts[..2].copy_from_slice(&[10000, 9000]);
        (m.sides[1].entries[0], m.sides[1].parts[0]) = (3, 6000);
        for (alone, seed) in [true, false].into_iter().flat_map(|a| (0..40).map(move |s| (a, s))) {
            let mut d = Duel { state: 2, scene: 8, moved: -1, last_move: -1, ..Duel::default() };
            d.cells[8].take(1, 9);
            d.cells[8].join(3, 2);
            if alone {
                d.cells[4].take(2, 6);
            }
            crate::random::record(true);
            let mut a = Attack { m: &mut m, clock: Clock::default(), team: None, foe: None, records: None, data: None, texts: None, special: 0 };
            steps(&mut d, &mut a, &mut Random::new(seed));
            let drawn: Vec<(u32, u32)> = crate::random::recorded().iter().map(|x| (x.range, x.result)).collect();
            crate::random::record(false);
            assert!(d.turned);
            if alone {
                let want = match drawn[0] {
                    (126, 0..60) => (Some((1014, 4)), Some(1800)),
                    (126, 60..75) => (Some((1023, 4)), Some(1100)),
                    (126, 75..90) => (Some((1033, 4)), Some(1100)),
                    (126, 90) => (Some((1040, 8)), None),
                    (126, _) => (Some((9020, 8)), None),
                    x => panic!("seed {seed}: the move's throw {x:?}"),
                };
                assert_eq!((d.handed, drawn.get(1).map(|x| x.0)), want, "seed {seed}");
                assert_eq!((d.steps, drawn.len()), (1, if want.1.is_some() { 2 } else { 1 }));
                if want.1.is_some() {
                    assert_eq!(d.shown, 2);
                }
            } else {
                assert!(drawn.iter().all(|x| x.0 == 66), "seed {seed}: {drawn:?}");
                let last = drawn.last().unwrap().1;
                assert!(drawn[..drawn.len() - 1].iter().all(|x| x.1 < 30));
                assert_eq!(d.handed, Some((if last == 30 { 1040 } else { 9020 }, 8)));
                assert_eq!(d.steps as usize, drawn.len());
            }
        }
    }

    /// The installation's tree holds every block the steps' tables name
    /// but the second header from scene 7 to cell 5 (2044), which the
    /// step draws again.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_tree_lacks_one_of_the_steps_blocks() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else { return };
        let tree = a3_files::textmodus::load(std::path::Path::new(&dir)).expect("textmodus.bin");
        let named = BLOCKS.as_flattened().as_flattened().iter().chain(&SHOT_BLOCKS).chain(&TACKLE_BLOCKS);
        let mut missing: Vec<u16> = named.copied().filter(|&id| id != 0 && tree.find(id).is_none()).collect();
        missing.dedup();
        assert_eq!(missing, vec![2044]);
        assert_eq!(block(7, HEADERS.0, 5), 2044);
        let mut m = Match::default();
        let a = Attack { m: &mut m, clock: Clock::default(), team: None, foe: None, records: None, data: None, texts: Some(&tree), special: 0 };
        assert!(!a.holds(2044) && a.holds(2043) && a.holds(0));
    }
}
