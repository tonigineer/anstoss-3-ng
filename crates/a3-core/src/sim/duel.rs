//! The duel engine a marked match's chances run through, `FUN_0073ae43`:
//! the live text's chance object, its fields named by meaning with their
//! offsets in the comments. Open play (`FUN_006f562b`) hands it the match,
//! the attacking club, the defending club, the clock and the chance's
//! kind out of the throw of 201 ([`kind_of`]).
//!
//! Ported so far: the duel's opening and its pass's head — whether the
//! live text tells the chance, the kinds 0x11/0x12's variant, the
//! defender's offside trap, the lane the attack takes, the scene that
//! lane leads to and the duel's length — and the scene's men taking
//! their places (`FUN_00734c9b`): the set pieces' takers, the attackers
//! and the defenders; and the open attack's steps picking their moves
//! ([`steps`]), the set pieces' states naming their blocks ([`texts`])
//! from the tree of text blocks (`texte/textmodus.bin`), and the descent
//! through a block's children (`FUN_00739635`) up to the first step that
//! chooses one, with the chosen blocks' effects on the match
//! (`FUN_00739a37`, [`effects`]), and the turn to the state and scene
//! the chosen block names ([`turn`]), step after step; the shot's block
//! by its quality (`FUN_0040b8c9`, `FUN_00736cd1`) and the goal a chosen
//! block books ([`goal`], `FUN_00659311`, `FUN_006590c8`); the pass's
//! tail — its hurt men's injuries and their going off — and the new pass
//! the turn's set piece opens, pass after pass, and the live display's
//! names at the end ([`tail`]); the foul's decision (`FUN_00737f96`,
//! [`texts::decision`]) and the set piece it awards.

mod effects;
mod goal;
mod steps;
mod tail;
mod texts;
mod told;
mod turn;
mod weights;

use a3_files::textmodus::Tree;

use super::{Clock, Match};
use crate::duties::Duty;
use crate::random::Random;
use crate::records::{Player, Records, Team};

/// The kinds open play hands over, by its throw of 201 (`FUN_006f562b`):
/// below 147 the open attack, whose lane picks its own state, then 0xe,
/// 0xf, 0x11 and 0xd; 200 hands nothing over.
const KIND_BANDS: [(u32, u16); 5] = [(0x93, OPEN), (0xad, 0xe), (0xb9, 0xf), (0xc6, 0x11), (200, 0xd)];
/// The open attack's kind (`0xffffffff` passed, kept as a short).
pub const OPEN: u16 = 0xffff;

/// The scene each state opens (`DAT_008a8e78`, a short per state): -2,
/// -3 and -4 pick their scene by the lane, -1 none.
const SCENE_OF: [i16; 23] = [-1, 6, 8, 7, 1, 2, 3, 5, 4, 0, 0, 9, 0, 0, -4, -4, 0, -3, -3, 0, 0, 0, 0];
/// The lane each scene shows the attack on (`DAT_008a8e30`).
const SCENE_LANE: [i16; 10] = [2, 3, 1, 3, 2, 1, 3, 2, 1, 2];
/// Each scene's length: a base and the range of a throw on top
/// (`DAT_008a8f0c`, `DAT_008a8f0e`).
const SCENE_LENGTH: [(i16, i16); 10] =
    [(5, 15), (20, 10), (20, 10), (20, 5), (17, 11), (20, 5), (38, 12), (29, 9), (38, 12), (40, 10)];
/// The three lanes' base weights (`DAT_008acc5c`), and under the special
/// tactic 2 (`DAT_008acc64`).
const LANE_BASE: [[i16; 3]; 2] = [[30, 40, 30], [35, 30, 35]];
/// The least a lane weighs.
const LANE_LEAST: i16 = 2;
/// The special tactic whose lanes weigh [`LANE_BASE`]'s second row.
pub(super) const SPECIAL_WIDE: u16 = 2;
/// The special tactic: the tactic flags' bits 7 to 9 (the club object's
/// +0xac).
const SPECIAL: (u16, u16) = (0x380, 7);
/// The pace a step starts with (+0x422).
const STEP_PACE: i16 = 6;

/// The scene's cells, the stretches of the pitch its men stand in
/// (+0x84, 0x40 bytes each).
pub const CELLS: usize = 10;
/// The places a cell holds men in, of a side.
const PLACES: usize = 6;
/// The shorts past a cell's two rows: its mask (+0x18) and its count
/// (+0x1a), which a row overrunning its six places writes.
const PAST_FOES: usize = 2 * PLACES;
const COUNT_AT: usize = PAST_FOES + 1;
/// The places a cell's count reads (`FUN_0073f5da`, `FUN_007384d3`).
const COUNTED: usize = 5;
/// The kinds of position (`DAT_0089e23c`'s values).
const KINDS: usize = 11;
/// The pitch's grid (`DAT_008a4e40`, `DAT_008a4e68`): its lines across
/// every 22 pitch pixels, down every 18, an area reaching 21 and 17
/// beyond its last lines.
const GRID: (i16, i16) = (22, 18);
const REACH: (i16, i16) = (21, 17);
/// The areas of the pitch (`DAT_008a4dc8`): first and last line across,
/// first and last line down, and the position they make; a spot in none
/// is the goal's ([`KEEPER`]). Checked in order, as `FUN_00696c00` does.
const AREAS: [[u8; 5]; 20] = [
    [0, 2, 6, 2, 18],
    [6, 2, 12, 2, 17],
    [12, 2, 18, 2, 19],
    [0, 0, 4, 2, 12],
    [5, 0, 13, 2, 10],
    [14, 0, 18, 2, 11],
    [0, 3, 4, 6, 7],
    [5, 5, 13, 5, 14],
    [5, 3, 13, 5, 9],
    [14, 3, 18, 6, 6],
    [5, 6, 13, 7, 8],
    [8, 10, 10, 11, 20],
    [8, 8, 10, 8, 13],
    [8, 9, 10, 9, 2],
    [2, 8, 16, 11, 3],
    [0, 7, 4, 7, 15],
    [0, 7, 4, 11, 4],
    [14, 7, 18, 7, 16],
    [14, 7, 18, 11, 5],
    [0, 12, 18, 12, 1],
];
/// The goal's position, whose man stays out of the scene.
const KEEPER: usize = 1;
/// The kind of each position (`DAT_0089e23c`).
const KIND_OF: [u8; 21] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 2, 9, 4, 5, 10, 10, 10, 2];
/// Where the open attack sends a man of each position from 2 on
/// (`DAT_008a9258`, four bytes a position): his first cell, the cell he
/// goes to instead, and the share of a hundred under which he tries the
/// first.
const ATTACK_ROWS: [[u8; 3]; 19] = [
    [9, 0, 100],
    [9, 0, 100],
    [6, 0, 100],
    [8, 0, 100],
    [5, 8, 80],
    [3, 6, 80],
    [7, 3, 90],
    [4, 7, 80],
    [0, 0, 100],
    [2, 0, 75],
    [1, 0, 75],
    [9, 4, 75],
    [4, 0, 100],
    [6, 0, 100],
    [8, 0, 100],
    [4, 0, 80],
    [3, 4, 70],
    [5, 4, 70],
    [9, 0, 100],
];
/// Where a corner (0xe) and a crossed free kick (0x11) send a man of
/// each position from 2 on (`DAT_008a92a8`, as [`ATTACK_ROWS`]).
const SET_PIECE_ROWS: [[u8; 3]; 19] = [
    [9, 0, 100],
    [9, 0, 60],
    [6, 0, 95],
    [8, 0, 95],
    [5, 0, 95],
    [3, 0, 95],
    [7, 0, 95],
    [4, 0, 95],
    [0, 0, 100],
    [0, 0, 100],
    [0, 0, 100],
    [9, 0, 100],
    [4, 0, 100],
    [6, 0, 95],
    [8, 0, 95],
    [0, 0, 100],
    [0, 0, 100],
    [0, 0, 100],
    [9, 0, 100],
];
/// The cells a set piece draws men from into cell 0, in a drawn order
/// (`DAT_008a9380`), and how many cell 0 wants by the state: three for
/// the shot free kicks 0x10 and 0x12, five for the crossed 0x11, two
/// for 0xf, none else.
const MOVE_UP: [u8; 5] = [1, 2, 6, 7, 8];
/// The set piece's takers count as the cell's kind 10 (its +0x26).
const TAKER_KIND: usize = 10;
/// The scene whose set piece sends the man who goes forward at set
/// pieces into cell 0, as the crossed free kick always does.
const FORWARD_SCENE: i16 = 99;
/// The most a taker's list names (`FUN_00734b5f` reads 35), and the
/// most the free kick 0xf's list holds (`FUN_007348ad`).
const LIST_MOST: usize = 35;
const FREE_KICK_MOST: usize = 30;
/// The good and bad words' bits the takers' ratings read: the cross
/// (corners, crossed free kicks: twenty-five either way; its name waits
/// with the screen that hands out abilities), the free kick (shot free
/// kicks) and the big chance's (penalties: a hundred better, and any bad
/// bit leaves the man twice his strength).
const CROSS_BIT: u16 = 0x40;
const SHOT_BIT: u16 = 0x20;
const PENALTY_BIT: u16 = 0x10;
const LEANING: i16 = 25;
const PENALTY_LEANING: i16 = 100;
/// The position each of the pitch's areas makes for the free kick 0xf's
/// order (`DAT_008a4e2c`, read by `FUN_00696cc5`; the goal's 1 off the
/// areas), and the positions it sends first by its lane — the third,
/// else the first.
const AREA_ZONE: [u8; 20] = [10, 10, 10, 10, 10, 10, 7, 9, 9, 6, 8, 2, 2, 2, 3, 4, 4, 5, 5, 1];
const FREE_KICK_FIRST: [[u8; 3]; 2] = [[7, 4, 8], [6, 5, 8]];
/// How many men of a position's kind a cell takes, by position from 1
/// and cell (`DAT_008a90a8`).
const ATTACK_CAPS: [[u8; CELLS]; 20] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 2],
    [1, 0, 0, 0, 0, 0, 2, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 0, 2, 0],
    [1, 0, 0, 0, 0, 2, 0, 0, 0, 0],
    [1, 0, 0, 2, 0, 0, 0, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 2, 0, 0],
    [1, 0, 0, 0, 2, 0, 0, 0, 0, 0],
    [6, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, 0, 2, 0, 0, 0, 0, 0, 0, 0],
    [4, 2, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 1, 0, 1],
    [1, 0, 0, 0, 2, 0, 0, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 2, 0, 0],
    [1, 0, 0, 0, 0, 2, 0, 0, 0, 0],
    [6, 0, 0, 0, 4, 0, 0, 0, 0, 0],
    [1, 0, 0, 4, 0, 4, 0, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 1],
];
/// Each cell's neighbours a man may trade places with (`DAT_008a9344`:
/// their count, then the cells).
const NEIGHBOURS: [[u8; 6]; CELLS] = [
    [5, 6, 3, 4, 5, 2],
    [3, 0, 3, 8, 0, 0],
    [3, 0, 5, 8, 0, 0],
    [3, 1, 4, 6, 0, 0],
    [4, 0, 3, 5, 7, 0],
    [3, 2, 4, 8, 0, 0],
    [3, 1, 3, 7, 0, 0],
    [3, 4, 6, 8, 0, 0],
    [3, 2, 5, 7, 0, 0],
    [3, 6, 7, 8, 0, 0],
];
/// The cells an empty scene's cell takes its man from, by scene below 9
/// (`DAT_008a8fa0`).
const FILL_FROM: [[u8; CELLS]; 9] = [
    [0, 1, 1, 1, 1, 1, 0, 0, 0, 0],
    [1, 0, 0, 1, 1, 0, 1, 0, 0, 0],
    [1, 0, 0, 0, 1, 1, 0, 0, 1, 0],
    [1, 1, 0, 0, 1, 0, 1, 1, 0, 0],
    [1, 1, 1, 1, 0, 1, 1, 1, 1, 0],
    [1, 0, 1, 0, 1, 0, 0, 1, 1, 0],
    [0, 1, 0, 1, 1, 0, 0, 0, 1, 1],
    [0, 0, 0, 1, 1, 1, 0, 0, 1, 1],
    [0, 0, 1, 0, 1, 1, 1, 1, 0, 1],
];
/// Where the defence sends a man of each position from 2 on
/// (`DAT_008a92f0`, four bytes a position): his first cell, the other,
/// and the shares of a hundred under which he tries each.
const DEFENCE_ROWS: [[u8; 4]; 19] = [
    [0, 0, 100, 0],
    [0, 0, 100, 0],
    [2, 0, 100, 0],
    [1, 0, 100, 0],
    [3, 0, 100, 0],
    [5, 0, 100, 0],
    [4, 0, 100, 0],
    [7, 0, 100, 0],
    [9, 0, 50, 50],
    [6, 0, 100, 0],
    [8, 0, 100, 0],
    [0, 0, 100, 0],
    [7, 0, 100, 0],
    [2, 0, 100, 0],
    [1, 0, 100, 0],
    [7, 0, 50, 50],
    [8, 0, 50, 50],
    [6, 0, 50, 50],
    [0, 0, 100, 0],
];
/// How many defenders of a position's kind a cell takes, by position
/// from 1 and cell (`DAT_008a9180`).
const DEFENCE_CAPS: [[u8; CELLS]; 20] = [
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [2, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 2, 0, 0, 0, 0, 0, 0, 0],
    [0, 2, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 2, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 2, 0, 0, 0, 0],
    [0, 0, 0, 0, 2, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 2, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 2],
    [0, 0, 0, 0, 0, 0, 2, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 2, 0],
    [2, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 2, 0, 0],
    [0, 0, 2, 0, 0, 0, 0, 0, 0, 0],
    [0, 2, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 3, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 3, 0],
    [0, 0, 0, 0, 0, 0, 3, 0, 0, 0],
    [1, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];
/// A spare defender leaves a neighbour's cell for one with more
/// attackers than defenders under a throw of a hundred below fifteen and
/// five for each the passing keeps position.
const SPARE: (i32, i32) = (15, 5);
/// The cell a pressing defence's midfield (cell 4) falls back to while
/// the scene's cell holds fewer than four defenders: the original names
/// the cell its last loop left, the last (`FUN_00734c9b` at 0x735df6).
const PRESS_FROM: usize = 4;
const PRESS_TO: usize = 9;
const PRESS_FEWER: usize = 4;
/// The passing word's field of keeping position (bits 6 to 8): as many
/// cells trade a man with a neighbour (`FUN_0069bd21`).
const KEEPING: (u16, u16) = (0x1c0, 6);

/// The live text's settings of a human (the four objects at `0x1bdd618`,
/// 0x28 apart, their bytes from +0x20): the first goes to the duel's
/// +0x20, the second is the share of chances told in tenths, the third
/// under 3 tells them short.
const TEXT_SETTINGS: &str = "0x1bdd618";

/// A duel as `FUN_0073ae43` keeps it on its object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Duel {
    /// +0x31c: the attacker is the match's first side (`FUN_006782aa`).
    pub first: bool,
    /// +0x54c: the live text tells the chance in full.
    pub told: bool,
    /// +0x550: it tells it short.
    pub short: bool,
    /// +0x3c8: the kinds 0x11 and 0x12 open on their second text (two
    /// throws of three).
    pub variant: bool,
    /// +0x424: the second block the foul's decision names
    /// (`FUN_00737f96`), by its id, nought for none.
    pub follow: u16,
    /// `local_216`: the scene the pass a decision awards opens in, the
    /// foul's own kept; none, the state's.
    pub next_scene: Option<i16>,
    /// `local_220`: a foul whose award does not stand ends the steps
    /// after the decision's turn, and with them the duel.
    pub called_off: bool,
    /// +0x41c: the defender's offside trap stands (`FUN_00658cb2`).
    pub offside: bool,
    /// +0x20: the settings' first byte (`FUN_0073fa05`).
    pub setting: u16,
    /// +0x410: the lane the attack takes, 1 to 3 (`FUN_0077e7c5`).
    pub lane: i16,
    /// +0x414: the attack turned (the state's second half).
    pub turned: bool,
    /// +0x418: the lane the scene shows.
    pub shown: i16,
    /// +0x320, +0x322: the scene and the one before.
    pub scene: i16,
    pub last_scene: i16,
    /// +0x420: the duel's length, thrown on its first pass.
    pub length: i16,
    /// +0x422: the step's pace.
    pub pace: i16,
    /// The pass's state (`local_218`), the kind to begin with.
    pub state: u16,
    /// +0x84: the scene's cells.
    pub cells: [Cell; CELLS],
    /// +0x3a4, +0x3a6: the step's move and the one before it, none (-1)
    /// as the pass begins.
    pub moved: i16,
    pub last_move: i16,
    /// +0x3be: what the step's move marks after a run, for the texts.
    pub marks: u16,
    /// The pass's steps so far (`local_224`).
    pub steps: i16,
    /// +0x3a8: the defenders won the ball and go the other way — the
    /// counter (state 0xb) and the man against the keeper (0x17) — so
    /// the blocks read the sides the other way round.
    pub countered: bool,
    /// +0x39c: the flags of the block the texts chose last (their copy
    /// at +0x324, the block's +0x78), nought until they choose one.
    pub block_flags: u32,
    /// +0x324: the block the texts chose last, by its place in the tree
    /// (`FUN_0073fff0` copies it whole; its key +0x328 tells one choice
    /// from the next), none — the copy at nought — until they choose one
    /// in the pass.
    pub chosen: Option<usize>,
    /// +0x554: the live text has begun telling the pass.
    pub begun: bool,
    /// +0x55a: the pass's text as the live text told it so far
    /// ([`told`]), C's nought and all.
    pub text: String,
    /// +0x53c, +0x540: the lamps' marks the text lit, in turn; +0x544,
    /// +0x548: the first side's lamp lit, the second's.
    pub lamps: Vec<char>,
    pub lit: [bool; 2],
    /// +0x155a: the goal's line, posted behind the pass's text, and the
    /// minute it shows at.
    pub goal_line: Option<(i16, crate::live::Post)>,
    /// +0x3b4: the block chosen last ends the pass in a foul
    /// (`FUN_00737e57`).
    pub ends: bool,
    /// +0x3c0, +0x3c2: a foul's kind (its block's +0x27) and the set
    /// piece it awards (+0x29).
    pub foul: u8,
    pub award: u16,
    /// +0x430: the referee whistles the foul's award (`DAT_008a9040`).
    pub whistled: bool,
    /// The text block the last step hands the texts, by its id in
    /// `texte/textmodus.bin` (`FUN_00737061`), and the cell it plays in.
    pub handed: Option<(u16, i16)>,
    /// `local_214`: the turn's state ends the pass for a new one of its
    /// own ([`turn::turn`]).
    pub next_pass: bool,
    /// +0x3bc: the kind the chosen blocks name (their +0x27, standing
    /// while a block names none), the red card's.
    pub incident: u16,
    /// +0x3c4: a chosen block's duel won by an attacker of the scene,
    /// the tackle's cue (`FUN_00736b4f` returns it).
    pub cue: bool,
    /// +0x400, +0x402: the man on the ball and the one before him.
    pub holder: u16,
    pub last_holder: u16,
    /// +0x404..+0x408: the attackers — their keeper too — who had the
    /// ball, the latest first; +0x40a..+0x40e the others who had it.
    pub carriers: [u16; 3],
    pub others: [u16; 3],
    /// +0x3cc: a chosen block puts the ball in the net (the second
    /// flags' 0x2000).
    pub goal: bool,
    /// With the goal boxes on, the pass's chance for its box
    /// (`DAT_00b62180`.., `FUN_0065c772`) and whether a goal filled it
    /// (`DAT_00b62182`, `FUN_0065c446`), until the pass's end posts it
    /// ([`tail::boxes`]).
    pub chance: Option<crate::live::ChanceBox>,
    /// +0x428, +0x42c: the man who fouls and the man fouled, the
    /// blocks' player objects (`FUN_0073ab1b`, `FUN_0073abe6`), nought
    /// for none.
    pub fouler: u16,
    pub fouled: u16,
    /// +0x3d0: the men hurt, each with his hurt's kind (+0x3d4, +0x3da),
    /// at most three.
    pub hurt: Vec<(u16, u8)>,
    /// +0x3e0: the men a card sent off, each with the foul's kind
    /// (+0x3e8, +0x3ee), at most three.
    pub carded_off: Vec<(u16, u8)>,
    /// +0x3e4: the men shown red, each with the blocks' kind (+0x3f4,
    /// +0x3fa), at most three.
    pub shown_red: Vec<(u16, u16)>,
    /// The month's goal a goal of the duel became (`FUN_007415b1`): its
    /// scorer and the match's goals after it, kept by the original in
    /// the month's row of the country's table (`DAT_01c44390`, not read
    /// from the save) — waits.
    pub month_goal: Option<(u16, [i16; 2])>,
    /// The injuries the passes' hurt men drew (`FUN_0076704f`), each man
    /// and his kind, nought for none: the original writes them to the
    /// records at once (`FUN_00766b92`), the replica once the duel is
    /// done, as nothing of the duel reads them.
    pub injuries: Vec<(u16, u8)>,
    /// The passes the duel opened, a set piece's new pass counting on.
    pub passes: u8,
}

/// A cell of the scene (+0x84 + cell × 0x40).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    /// +0x00: the attackers in it, by id; past the sixth place a man
    /// spills into the defenders' places, as the original's row does.
    pub men: [u16; PLACES],
    /// +0x0c: the defenders in it.
    pub foes: [u16; PLACES],
    /// +0x18: the defenders marking a man, a bit by place.
    pub marking: u16,
    /// +0x1a: the attackers' count.
    pub count: i16,
    /// +0x1c: the attackers by kind of position.
    pub kinds: [u8; KINDS],
    /// +0x27: the defenders by kind of position.
    pub foe_kinds: [u8; KINDS],
}

impl Cell {
    /// The man in the attackers' row at `at`, read on into the
    /// defenders', the mask and the count, as the original's row runs.
    fn man(&self, at: usize) -> u16 {
        match at {
            0..PLACES => self.men[at],
            PLACES..PAST_FOES => self.foes[at - PLACES],
            PAST_FOES => self.marking,
            COUNT_AT => self.count as u16,
            _ => 0,
        }
    }

    fn set_man(&mut self, at: usize, id: u16) {
        match at {
            0..PLACES => self.men[at] = id,
            PLACES..PAST_FOES => self.foes[at - PLACES] = id,
            PAST_FOES => self.marking = id,
            COUNT_AT => self.count = id as i16,
            _ => {}
        }
    }

    /// The last attacker by the count, none for an empty cell.
    fn last(&self) -> Option<usize> {
        usize::try_from(self.count).ok().filter(|&c| c > 0).map(|c| c - 1)
    }

    /// A man joins the cell's attackers, counted by his kind.
    fn take(&mut self, id: u16, kind: usize) {
        self.set_man(self.count.max(0) as usize, id);
        self.count += 1;
        self.kinds[kind] = self.kinds[kind].wrapping_add(1);
    }

    /// The attackers the first five places hold (`FUN_0073f5da`).
    pub fn present(&self) -> usize {
        self.men[..COUNTED].iter().filter(|&&id| id as i16 > 0).count()
    }

    /// The defenders the first five places hold (`FUN_0073f622`).
    pub fn guards(&self) -> usize {
        self.foes[..COUNTED].iter().filter(|&&id| id as i16 > 0).count()
    }

    /// Whether the defender at `place` marks a man.
    fn marks(&self, place: usize) -> bool {
        i32::from(self.marking as i16) & 1 << place != 0
    }

    /// A marker takes the defenders' place `at` if it is free
    /// (`FUN_0073f66b`).
    fn mark_at(&mut self, id: u16, at: usize) {
        if let Some(foe) = self.foes.get_mut(at).filter(|foe| **foe == 0) {
            *foe = id;
            self.marking |= 1 << at;
        }
    }

    /// A marker takes the last free place, if any (`FUN_0073f6b0`).
    fn mark_last(&mut self, id: u16) -> bool {
        let Some(at) = (0..PLACES).rev().find(|&at| self.foes[at] == 0) else { return false };
        self.foes[at] = id;
        self.marking |= 1 << at;
        true
    }

    /// A defender joins the first free place, counted by his kind
    /// (`FUN_0073f71a`); a full cell turns him away.
    fn join(&mut self, id: u16, kind: usize) {
        if let Some(at) = (0..PLACES).find(|&at| self.foes[at] == 0) {
            self.foes[at] = id;
            self.foe_kinds[kind] = self.foe_kinds[kind].wrapping_add(1);
        }
    }

    /// Closes up both rows over their first five places, counting the
    /// attackers anew (`FUN_007384d3`).
    fn close_up(&mut self) {
        let close = |row: &mut [u16; PLACES]| {
            let kept: Vec<u16> = row[..COUNTED].iter().copied().filter(|&id| id as i16 > 0).collect();
            *row = [0; PLACES];
            row[..kept.len()].copy_from_slice(&kept);
            kept.len()
        };
        self.count = close(&mut self.men) as i16;
        close(&mut self.foes);
    }
}

/// The kind open play's throw of 201 hands over, none at 200.
pub fn kind_of(roll: u32) -> Option<u16> {
    KIND_BANDS.iter().find(|&&(below, _)| roll < below).map(|&(_, kind)| kind)
}

/// `FUN_0073ae43`: the duel of the chance `kind` the attacker — the
/// match's `first` side or the second — has at the `clock`'s minute.
/// Each pass places its scene's men: a scene whose cell holds no
/// attacker ends the duel (`FUN_0073f5da`), else the steps run from
/// block to block of `texts`, the tree of text blocks, turning to the
/// states they name, to their end — a foul called off ends the duel —
/// where the pass's tail books its hurt men ([`tail::tail`]), the
/// marks the pass left its clubs pass on (`FUN_00413115` at 0x73d8c4,
/// [`super::pass_on_marks`]: a man sent or hurt off replaced, the
/// formation stood anew), and a set piece the turn named opens the next
/// pass (`local_214`). The live display's names close the duel
/// ([`tail::names`]). Without a tree the first block a step hands stands
/// unchecked.
#[allow(clippy::too_many_arguments)]
pub(super) fn duel(
    m: &mut Match,
    clock: &Clock,
    first: bool,
    kind: u16,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    texts: Option<&Tree>,
    random: &mut Random,
) -> Duel {
    let mut d = open(first, kind, records.as_deref(), random);
    loop {
        d.passes += 1;
        place(&mut d, m, clock, records.as_deref(), random);
        if usize::try_from(d.scene).ok().and_then(|s| d.cells.get(s)).is_some_and(|c| c.present() == 0) {
            break;
        }
        let (us, them) = (usize::from(!first), usize::from(first));
        let read = records.as_deref();
        let team = |which: usize| read.and_then(|r| r.team(m.ids[which * 2], m.ids[which * 2 + 1]));
        let (ours, foe) = (team(us), team(them));
        let flags = ours.map_or(m.sides[us].style, |t| t.tactic_flags());
        let mut attack = steps::Attack { m: &mut *m, clock: *clock, team: ours, foe, records: read, data, texts, special: special(flags) };
        if !steps::steps(&mut d, &mut attack, random) {
            return d;
        }
        tail::tail(&mut d, &mut attack, random);
        super::pass_on_marks(m, clock, records.as_deref_mut(), data, random);
        if !d.next_pass {
            break;
        }
    }
    tail::names(m, records.as_deref());
    super::show_line_up(m, clock, records.as_deref());
    d
}

/// The duel's opening and its first pass's head and scene, the men in
/// their places — all [`duel`] draws before the steps.
#[cfg(test)]
pub(super) fn scene(
    m: &mut Match,
    clock: &Clock,
    first: bool,
    kind: u16,
    records: Option<&Records>,
    random: &mut Random,
) -> Duel {
    let mut d = open(first, kind, records, random);
    place(&mut d, m, clock, records, random);
    d
}

/// A pass's head and scene, its men in their places: the attackers,
/// then the defenders, who fall back when the defender presses.
fn place(d: &mut Duel, m: &mut Match, clock: &Clock, records: Option<&Records>, random: &mut Random) {
    pass_head(d, m, records, random);
    let (us, them) = (usize::from(!d.first), usize::from(d.first));
    let team = |which: usize| records.and_then(|r| r.team(m.ids[which * 2], m.ids[which * 2 + 1]));
    let keeping = |t: Option<&Team>| t.map_or(0, |t| (t.passing() & KEEPING.0) >> KEEPING.1);
    let ours = team(us);
    let head = set_piece_head(d, ours, records, random);
    let (eleven, spots) = ours.map_or(([0; 11], [[0; 2]; 11]), |t| (standing(m, us, t.lineup()), t.spots()));
    attackers(d, eleven, spots, keeping(ours), &head, random);
    let foe = team(them);
    let (eleven, spots) = foe.map_or(([0; 11], [[0; 2]; 11]), |t| (standing(m, them, t.lineup()), t.spots()));
    // the club object's +0xad2, read for eleven men: the eleventh
    // short is the first spot's across (+0xae6); the pairs the match
    // cleared (`FUN_006f794a`'s `FUN_00698404`) stand empty
    let mut marked = [0; 11];
    if let Some(t) = foe {
        marked[..10].copy_from_slice(&t.marked());
        marked[10] = spots[0][0] as u16;
        for (i, man) in marked[..10].iter_mut().enumerate() {
            if m.sides[them].unpaired & 1 << i != 0 {
                *man = 0;
            }
        }
    }
    defenders(d, eleven, marked, spots, keeping(foe), random);
    // FUN_007336b9: the defender's side, the match's first or second
    if super::presses(&m.sides[them], clock) {
        fall_back(d);
    }
}

/// A club's eleven as the pass places it, the places a sending-off or an
/// injury cleared in its formation (`FUN_0065a6b0`, `FUN_0065c8b1`)
/// standing empty.
fn standing(m: &Match, which: usize, mut eleven: [u16; 11]) -> [u16; 11] {
    let side = &m.sides[which];
    for id in eleven.iter_mut().filter(|id| side.sent_off.contains(id) || side.injured.contains(id)) {
        *id = 0;
    }
    eleven
}

/// What a scene's head hands the attackers' placing: who of the eleven
/// already stands, the rows they go by and how many men cell 0 draws
/// from [`MOVE_UP`].
struct Head {
    placed: [bool; 11],
    rows: &'static [[u8; 3]; 19],
    wanted: usize,
}

/// The open attack's head: nobody placed, nobody drawn into cell 0.
const OPEN_HEAD: Head = Head { placed: [false; 11], rows: &ATTACK_ROWS, wanted: 0 };

/// The set piece's takers (`FUN_00734c9b`'s head, by the pass's state):
/// a list of the attacker's men — a corner's (0xe, by the lane: the
/// first the corners from the right), a shot free kick's (0x10, 0x12),
/// a crossed free kick's (0x11), a penalty's (0xd), each at a human club
/// the manager's duty list in every reader's order and at a computer
/// club the men rated ([`rated`]); the free kick 0xf's by the men's
/// spots ([`free_kick_list`]) — whose first one, or two for the free
/// kicks 0x10 to 0x12, standing in the eleven go to the scene's cell
/// (`FUN_00734b5f`, an empty list first put in order). The crossed free
/// kick, or the scene 99, sends the man who goes forward at set pieces
/// (the club object's +0xb3e) into cell 0 while it has room.
fn set_piece_head(d: &mut Duel, team: Option<&Team>, records: Option<&Records>, random: &mut Random) -> Head {
    let mut head = OPEN_HEAD;
    let eleven = team.map_or([0; 11], |t| t.lineup());
    let human = team.is_some_and(|t| t.human() != 0);
    let list = |duty: Duty, rate: &dyn Fn(&Player) -> i16, from: usize| {
        if human { duty_list(records, team, duty) } else { rated(records, eleven, from, rate) }
    };
    let (list, takers, forward) = match d.state {
        0xe => {
            head.rows = &SET_PIECE_ROWS;
            let duty = if d.lane == 1 { Duty::CornerRight } else { Duty::CornerLeft };
            (list(duty, &|p| leaning(p, worth(p), CROSS_BIT), 1), 1, false)
        }
        0x10 | 0x12 => {
            head.wanted = 3;
            let rate = |p: &Player| if keeper(p) { i16::from(p.strength()) } else { leaning(p, worth(p), SHOT_BIT) };
            (list(Duty::ShotFreeKick, &rate, 1), 2, false)
        }
        0x11 => {
            (head.rows, head.wanted) = (&SET_PIECE_ROWS, 5);
            (list(Duty::CrossFreeKick, &|p| leaning(p, worth(p), CROSS_BIT), 1), 2, true)
        }
        0xd => {
            // FUN_0069b268 copies a human's ordered list back into the
            // runtime record alone
            let rate = |p: &Player| match () {
                _ if keeper(p) => worth(p) / 2,
                _ if p.good() & PENALTY_BIT != 0 => worth(p).wrapping_add(PENALTY_LEANING),
                _ if p.bad() != 0 => i16::from(p.strength()) << 1,
                _ => worth(p),
            };
            (list(Duty::Penalty, &rate, 0), 1, false)
        }
        0xf => {
            head.wanted = 2;
            (team.map_or_else(Vec::new, |t| free_kick_list(t, d.lane, random)), 1, false)
        }
        _ => (Vec::new(), 0, false),
    };
    if takers > 0 {
        let list = if list.first().is_some_and(|&id| id != 0) {
            list
        } else {
            team.map_or_else(Vec::new, |t| records.map_or_else(Vec::new, |r| super::duty_order(r, &t.players(), &[])))
        };
        let mut left = takers;
        if let Some(cell) = usize::try_from(d.scene).ok().and_then(|s| d.cells.get_mut(s)) {
            for &id in list.iter().take(LIST_MOST).take_while(|&&id| id != 0) {
                let Some(k) = eleven.iter().position(|&man| man == id) else { continue };
                cell.take(id, TAKER_KIND);
                head.placed[k] = true;
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
    }
    let ahead = team.map_or(0, |t| t.set_piece());
    if (d.scene == FORWARD_SCENE || forward) && ahead != 0 {
        if let Some(k) = (0..eleven.len()).find(|&k| !head.placed[k] && eleven[k] == ahead) {
            let cell = &mut d.cells[0];
            if (cell.count as i32) < PLACES as i32 {
                cell.take(ahead, TAKER_KIND);
                head.placed[k] = true;
            }
        }
    }
    head
}

/// A human club's duty list in every reader's order (`FUN_0069afc5`,
/// `FUN_0069ae0f`, `FUN_0069ac7d`, `FUN_0069aac7`, `FUN_0069b17b` copy
/// the manager's — none for a slot past four — and `FUN_006dc332` puts
/// it in order).
fn duty_list(records: Option<&Records>, team: Option<&Team>, duty: Duty) -> Vec<u16> {
    let (Some(r), Some(t)) = (records, team) else { return Vec::new() };
    let ids = usize::from(t.human())
        .checked_sub(1)
        .and_then(|slot| r.extras.get(slot))
        .map_or([0; LIST_MOST], |e| e.duty_lists()[duty.stored()]);
    super::duty_order(r, &t.players(), &ids)
}

/// A computer club's takers (`FUN_006dcb62`, `FUN_006dccf4`,
/// `FUN_006dce7d` from the eleven's second man, `FUN_005debb5` from the
/// first): the men by their rating, highest first, on a tie in the
/// eleven's order.
fn rated(records: Option<&Records>, eleven: [u16; 11], from: usize, rate: &dyn Fn(&Player) -> i16) -> Vec<u16> {
    let mut list: Vec<(u16, i16)> = Vec::new();
    for &id in &eleven[from..] {
        let Some(p) = records.and_then(|r| r.player(id)).filter(|_| id != 0) else { continue };
        let rating = rate(p);
        let at = list.iter().position(|&(_, r)| r < rating).unwrap_or(list.len());
        list.insert(at, (id, rating));
    }
    list.into_iter().map(|(id, _)| id).collect()
}

/// A man's worth to a set piece: ten times his strength and his form
/// today (`FUN_006ff037`), as the original's short.
fn worth(p: &Player) -> i16 {
    (i16::from(p.strength()) * 10).wrapping_add(crate::statistics::form_today(p) as i16)
}

fn keeper(p: &Player) -> bool {
    p.positions()[0] == crate::world::GOALKEEPER
}

/// A field player's rating by an ability: [`LEANING`] better for his
/// good word's bit, else worse for his bad word's; a keeper's as it is.
fn leaning(p: &Player, worth: i16, bit: u16) -> i16 {
    match () {
        _ if keeper(p) => worth,
        _ if p.good() & bit != 0 => worth.wrapping_add(LEANING),
        _ if p.bad() & bit != 0 => worth.wrapping_sub(LEANING),
        _ => worth,
    }
}

/// The free kick 0xf's list (`FUN_007348ad`): the eleven behind the
/// keeper's slot who are in the squad, those whose position
/// (`FUN_00696cc5` over the first spot's across — the original reads
/// +0xae6 for every man — and his own spot's down) is one of the lane's
/// [`FREE_KICK_FIRST`] in a drawn order, then the others in one, then
/// the squad as it is listed, up to [`FREE_KICK_MOST`].
fn free_kick_list(team: &Team, lane: i16, random: &mut Random) -> Vec<u16> {
    let (eleven, spots, squad) = (team.lineup(), team.spots(), team.players());
    let first = FREE_KICK_FIRST[usize::from(lane != 3)];
    let (mut ahead, mut rest) = (Vec::new(), Vec::new());
    for k in 1..eleven.len() {
        if eleven[k] == 0 || !squad.contains(&eleven[k]) {
            continue;
        }
        let zone = area([spots[0][0], spots[k][1]]).map_or(KEEPER as u8, |a| AREA_ZONE[a]);
        if first.contains(&zone) { ahead.push(eleven[k]) } else { rest.push(eleven[k]) }
    }
    let mut list = Vec::new();
    for group in [ahead, rest] {
        if !group.is_empty() {
            list.extend(random.shuffle(group.len()).into_iter().map(|i| group[i as usize]));
        }
    }
    for id in squad {
        if list.len() < FREE_KICK_MOST {
            list.push(id);
        }
    }
    list
}

/// The kind of position under a spot (`FUN_00696cc5`): its area's
/// [`AREA_ZONE`], the goal's 1 off the areas.
pub(super) fn zone(spot: [i16; 2]) -> u8 {
    area(spot).map_or(KEEPER as u8, |a| AREA_ZONE[a])
}

/// The position a spot on the pitch makes (`FUN_00696c00`): the first
/// area that holds it, the goal's when none.
pub fn position(spot: [i16; 2]) -> usize {
    area(spot).map_or(KEEPER, |a| usize::from(AREAS[a][4]))
}

/// The first area of the pitch that holds a spot.
fn area([x, y]: [i16; 2]) -> Option<usize> {
    let line = |at: u8, grid: i16| i16::from(at) * grid;
    AREAS.iter().position(|&[x0, y0, x1, y1, _]| {
        (line(x0, GRID.0)..=line(x1, GRID.0) + REACH.0).contains(&x)
            && (line(y0, GRID.1)..=line(y1, GRID.1) + REACH.1).contains(&y)
    })
}

/// The attackers take their places in the scene (`FUN_00734c9b` up to
/// the defenders): the attacker's eleven in a drawn order
/// (`FUN_00675630`), each but the set piece's men and the man in goal —
/// by his spot's position — throwing a hundred: under his position's
/// share of the head's rows he goes to its first cell while it holds
/// fewer of his kind than the position allows, else to the other cell,
/// while that holds fewer. In a drawn order of five, the [`MOVE_UP`]
/// cells but the scene's each send their last man to the front of cell
/// 0 (`FUN_0073f789`) while its five places hold fewer than the head
/// wants. The first nine cells close up
/// (`FUN_007384d3`); then as many of the cells, in a drawn order of ten
/// (`FUN_00675698`), as the passing keeps position less throw for a
/// neighbour and trade their last men with it, both standing. Last, a
/// scene's cell below 9 left empty takes the last man of a cell its row
/// names, thrown among those holding men — or among all of them.
fn attackers(d: &mut Duel, eleven: [u16; 11], spots: [[i16; 2]; 11], keeping: u16, head: &Head, random: &mut Random) {
    let cells = &mut d.cells;
    for i in random.shuffle(eleven.len()) {
        let i = i as usize;
        if head.placed[i] || eleven[i] == 0 {
            continue;
        }
        let zone = position(spots[i]);
        if zone == KEEPER {
            continue;
        }
        let roll = random.below(100);
        let kind = usize::from(KIND_OF[zone]);
        let [first, second, share] = head.rows[zone - 2].map(usize::from);
        let caps = ATTACK_CAPS[zone - 1];
        let room = |cells: &[Cell; CELLS], cell: usize| cells[cell].kinds[kind] < caps[cell];
        if (roll as usize) < share && room(cells, first) {
            cells[first].take(eleven[i], kind);
        } else if room(cells, second) {
            cells[second].take(eleven[i], kind);
        }
    }
    for o in random.shuffle(MOVE_UP.len()) {
        if cells[0].present() >= head.wanted {
            break;
        }
        let c = usize::from(MOVE_UP[o as usize]);
        if c as i16 == d.scene || cells[c].count <= 0 {
            continue;
        }
        if let Some(p) = (0..PLACES).rev().find(|&p| cells[c].men[p] as i16 > 0) {
            step_up(cells, c, p);
        }
    }
    for cell in &mut cells[..CELLS - 1] {
        cell.close_up();
    }
    let order = crate::cup_draw::choose(CELLS, 5, random);
    for &c in order.iter().take(usize::from(keeping)) {
        let [count, near @ ..] = NEIGHBOURS[c];
        let n = usize::from(near[random.below(u32::from(count)) as usize]);
        if let (Some(a), Some(b)) = (cells[c].last(), cells[n].last()) {
            let (x, y) = (cells[c].man(a), cells[n].man(b));
            if x != 0 && y != 0 {
                cells[c].set_man(a, y);
                cells[n].set_man(b, x);
            }
        }
    }
    let Some(scene) = usize::try_from(d.scene).ok().filter(|&s| s < FILL_FROM.len()) else { return };
    if cells[scene].present() != 0 {
        return;
    }
    let mut from: Vec<usize> = (0..CELLS).filter(|&c| FILL_FROM[scene][c] != 0 && cells[c].present() != 0).collect();
    if from.is_empty() {
        from = (0..CELLS).rev().filter(|&c| cells[c].present() != 0).collect();
    }
    if from.is_empty() {
        return;
    }
    let c = from[random.below(from.len() as u32) as usize];
    if let Some(last) = cells[c].last() {
        let man = cells[c].man(last);
        if man != 0 {
            cells[scene].men[0] = man;
            cells[c].set_man(last, 0);
        }
    }
}

/// A man steps from his cell's place `p` to the front of cell 0
/// (`FUN_0073f789`): cell 0's rows move back a place, his marker and
/// mark with him (the mark onto cell 0's bit `p`, as the original ORs
/// it), his cell's rows close over his place, and the man cell 0 pushed
/// out of its sixth place lands at his cell's count — its mark at the
/// bit below. Neither count changes; the cells' closing up counts them.
fn step_up(cells: &mut [Cell; CELLS], from: usize, p: usize) {
    let (front, rest) = cells.split_at_mut(1);
    let (to, src) = (&mut front[0], &mut rest[from - 1]);
    let (man, foe, marked) = (to.men[PLACES - 1], to.foes[PLACES - 1], to.marking & 1 << (PLACES - 1) != 0);
    to.men.copy_within(..PLACES - 1, 1);
    to.foes.copy_within(..PLACES - 1, 1);
    to.marking <<= 1;
    to.men[0] = src.men[p];
    to.foes[0] = src.foes[p];
    to.marking |= src.marking & 1 << p;
    for k in p..PLACES - 1 {
        src.men[k] = src.men[k + 1];
        src.foes[k] = src.foes[k + 1];
        let bit = 1 << k;
        src.marking = if src.marking & bit << 1 != 0 { src.marking | bit } else { src.marking & !bit };
    }
    if src.count > 0 {
        let at = src.count as usize;
        src.set_man(at, man);
        src.set_man(PLACES + at, foe);
        let bit = 1u32.checked_shl(at as u32 - 1).unwrap_or(0) as u16;
        src.marking = if marked { src.marking | bit } else { src.marking & !bit };
    }
}

/// The defenders take their places in the scene (`FUN_00734c9b` from
/// 0x73574e): cell by cell, each attacker a man of the defender's eleven
/// marks (the club object's +0xad2 against his +0xa9a, place by place)
/// draws his marker into the cell — the first into the place the cell's
/// attacker count names while its mark is unset (`FUN_0073f66b`), the
/// rest into the last free place (`FUN_0073f6b0`). The others in a drawn
/// order, each but the man in goal throwing a hundred against his
/// position's shares (`DAT_008a92f0`) for its two cells while they hold
/// fewer of his kind than it allows (`DAT_008a9180`). Then each cell
/// with more attackers than defenders asks its neighbours in turn, while
/// it still has, for an unmarked defender of one holding more defenders
/// than attackers: each throws a hundred until one under
/// [`SPARE`] comes over.
fn defenders(
    d: &mut Duel,
    eleven: [u16; 11],
    marked: [u16; 11],
    spots: [[i16; 2]; 11],
    keeping: u16,
    random: &mut Random,
) {
    let cells = &mut d.cells;
    let mut placed = [false; 11];
    let marker = |k: usize, man: u16| marked[k] as i16 > 0 && marked[k] == man;
    for cell in cells.iter_mut() {
        let count = cell.count.max(0) as usize;
        for f in 0..count {
            let man = cell.man(f);
            for k in 0..eleven.len() {
                if marker(k, man) && !cell.marks(count) {
                    cell.mark_at(eleven[k], count);
                    placed[k] = true;
                }
            }
        }
        for f in 0..count {
            let man = cell.man(f);
            for k in 0..eleven.len() {
                if !placed[k] && marker(k, man) && cell.mark_last(eleven[k]) {
                    placed[k] = true;
                }
            }
        }
    }
    for k in random.shuffle(eleven.len()) {
        let k = k as usize;
        if placed[k] || eleven[k] == 0 {
            continue;
        }
        let zone = position(spots[k]);
        if zone == KEEPER {
            continue;
        }
        let kind = usize::from(KIND_OF[zone]);
        let roll = random.below(100);
        let [first, second, share, other] = DEFENCE_ROWS[zone - 2];
        let caps = DEFENCE_CAPS[zone - 1];
        let room = |cells: &[Cell; CELLS], cell: u8| cells[usize::from(cell)].foe_kinds[kind] < caps[usize::from(cell)];
        if roll < u32::from(share) && room(cells, first) {
            cells[usize::from(first)].join(eleven[k], kind);
        } else if roll < u32::from(other) && room(cells, second) {
            cells[usize::from(second)].join(eleven[k], kind);
        }
    }
    for c in 0..CELLS {
        let [count, near @ ..] = NEIGHBOURS[c];
        let mut j = 0;
        while (cells[c].count as i32) > cells[c].guards() as i32 && j < usize::from(count) {
            let n = usize::from(near[j]);
            j += 1;
            if (cells[n].count as i32) >= cells[n].guards() as i32 {
                continue;
            }
            for place in 0..PLACES {
                let foe = cells[n].foes[place];
                if foe as i16 <= 0 || cells[n].marks(place) {
                    continue;
                }
                let roll = random.below(100) as i16;
                if i32::from(roll) < i32::from(keeping as i16) * SPARE.1 + SPARE.0 {
                    cells[c].join(foe, 0);
                    cells[n].foes[place] = 0;
                    break;
                }
            }
        }
    }
}

/// A pressing defence (`FUN_007336b9`, the side's press window at the
/// duel's minute) pulls its unmarked men out of the midfield's cell
/// while the scene's cell holds fewer than four defenders — into the
/// cell the original's last loop left behind, the last; a full cell
/// loses them.
fn fall_back(d: &mut Duel) {
    let cells = &mut d.cells;
    let Some(scene) = usize::try_from(d.scene).ok().filter(|&s| s < CELLS) else { return };
    if cells[scene].guards() >= PRESS_FEWER {
        return;
    }
    for place in 0..PLACES {
        let foe = cells[PRESS_FROM].foes[place];
        if foe as i16 > 0 && !cells[PRESS_FROM].marks(place) {
            cells[PRESS_TO].join(foe, 0);
            cells[PRESS_FROM].foes[place] = 0;
        }
    }
}

/// The duel's opening, before its passes: the attacker's side, the text
/// colours (`FUN_0073acef`) and names (`FUN_0073ad9b`, `FUN_0073adef`)
/// — display only — then the throw of a hundred against the human's
/// share of chances told, the text settings' kinds (`DAT_00b5d178`: bit 1
/// the open attack, 2 the kind 0xe, 4 0xf, 8 0x10 to 0x12, 0x10 0xd) and
/// for the kinds 0x11 and 0x12 their variant's throw of three.
fn open(first: bool, kind: u16, records: Option<&Records>, random: &mut Random) -> Duel {
    // FUN_006c0e76, the network game (DAT_01cb8be3), would take the
    // attacker's human's settings, or the defender's; alone it reads the
    // first.
    let settings = records.and_then(|r| r.block(&format!("{TEXT_SETTINGS}[0]"))).unwrap_or(&[]);
    let byte = |at: usize| settings.get(at).copied().unwrap_or(0);
    let mut told = (random.below(100) as i32) < i32::from(byte(1)) * 10;
    let scenes = records.map_or(0, |r| r.globals.told_scenes());
    let bit = match kind {
        OPEN => 1,
        0xe => 2,
        0xf => 4,
        0x10..=0x12 => 8,
        0xd => 0x10,
        _ => 0,
    };
    if bit != 0 && scenes & bit == 0 {
        told = false;
    }
    let variant = matches!(kind, 0x11 | 0x12) && random.below(3) != 0;
    Duel { first, told, short: byte(2) < 3, variant, state: kind, ..Duel::default() }
}

/// A pass's head (the outer loop of `FUN_0073ae43` up to `FUN_00734c9b`):
/// its slots and marks cleared, the offside trap's throw, the settings'
/// first byte, the lane's throw and, for the open attack, the state the
/// lane picks — the first lane the attack down the far wing (state 2),
/// the second the middle (3), the third the near wing (1). The state's
/// scene, its lane by [`SCENE_LANE`] for the scenes the lane picks, and
/// on the first pass the duel's length, its scene's base and a throw.
fn pass_head(d: &mut Duel, m: &Match, records: Option<&Records>, random: &mut Random) {
    let (us, them) = if d.first { (0, 1) } else { (1, 0) };
    let team = |which: usize| records.and_then(|r| r.team(m.ids[which * 2], m.ids[which * 2 + 1]));
    // the club objects' +0xa0 (the offside trap) and +0xa1 (beating it,
    // clamped to 0..5 by FUN_00698a4b); a national side's object
    // (FUN_0063a88f) waits
    let trap = team(them).map_or(0, |t| t.offside());
    let beat = team(us).map_or(0, |t| t.anti_offside().min(5));
    d.offside = offside_trap(trap, beat, random);
    // the scene's cells (+0x84, 0x280 bytes) and +0x3a8, cleared before
    d.cells = Default::default();
    d.countered = false;
    // +0x3a4 at 0xffff, +0x3be, the steps and the block's copy at +0x324;
    // +0x554, +0x3b4, +0x3c0 and +0x430
    (d.moved, d.marks, d.steps, d.block_flags, d.chosen) = (-1, 0, 0, 0, None);
    (d.begun, d.ends, d.foul, d.whistled, d.follow) = (false, false, 0, false, 0);
    // +0x55a, +0x155a, +0x53c to +0x548
    (d.text, d.goal_line, d.lamps, d.lit) = (String::new(), None, Vec::new(), [false; 2]);
    // +0x428, +0x42c, +0x3d0, +0x3cc, +0x3bc, +0x3e0, +0x3e4, +0x400 to
    // +0x40e
    (d.fouler, d.fouled, d.goal, d.incident) = (0, 0, false, 0);
    (d.hurt, d.carded_off, d.shown_red) = (Vec::new(), Vec::new(), Vec::new());
    (d.holder, d.last_holder, d.carriers, d.others) = (0, 0, [0; 3], [0; 3]);
    // FUN_007cff4b clears the pass's object — silent
    d.setting = u16::from(
        records
            .and_then(|r| r.block(&format!("{TEXT_SETTINGS}[0]")))
            .and_then(|b| b.first().copied())
            .unwrap_or(0),
    );
    let flags = team(us).map_or(m.sides[us].style, |t| t.tactic_flags());
    d.lane = pick_lane(lane_weights(m, d.first, special(flags) == SPECIAL_WIDE), random);
    if d.state == OPEN {
        d.state = match d.lane {
            1 => 2,
            2 => 3,
            _ => 1,
        };
    }
    d.last_scene = 0;
    d.scene = match d.next_scene.take() {
        Some(scene) => scene,
        None => SCENE_OF.get(usize::from(d.state)).copied().unwrap_or(-1),
    };
    match d.scene {
        -2 => {
            d.scene = if d.lane == 1 { 2 } else { 1 };
            d.shown = SCENE_LANE[d.scene as usize];
        }
        -3 => {
            (d.state, d.scene) = match d.lane {
                1 => (0x11, 5),
                3 => (0x11, 3),
                _ => (0x12, 4),
            };
            d.shown = SCENE_LANE[d.scene as usize];
        }
        -4 => {
            d.scene = 0;
            if d.lane == 1 || (d.lane == 2 && random.below(2) != 0) {
                d.lane = 1;
                d.turned = true;
            } else {
                d.lane = 3;
            }
            d.shown = d.lane;
        }
        _ => {}
    }
    if d.length == 0 {
        if let Some(&(base, range)) = usize::try_from(d.scene).ok().and_then(|s| SCENE_LENGTH.get(s)) {
            d.length = base + random.below(range as u32) as i16;
        }
    }
    d.pace = STEP_PACE;
}

/// A club's special tactic by its tactic flags ([`SPECIAL`]).
pub(super) fn special(flags: u16) -> u16 {
    (flags & SPECIAL.0) >> SPECIAL.1
}

/// Whether the defender's offside trap catches the attack
/// (`FUN_00658cb2`): a throw of a thousand under twice the trap's
/// strength less fifty for each step the attacker can of beating it.
fn offside_trap(trap: u8, beat: u8, random: &mut Random) -> bool {
    let bar = i32::from(trap) * 2 - i32::from(beat) * 50;
    (random.below(1000) as i32) < bar
}

/// The three lanes' weights (`FUN_0077e590`): the attacker's line shorts
/// against the defender's — his attack over the first wing against the
/// defence over the third, his attack in the middle against the
/// defender's attack in the middle, his attack over the third wing
/// against the defence over the first — each one's lead over their mean
/// times three, a hundredth of it bending the lane's base weight, the
/// third lane by the first pair, the first by the last; none under two.
pub(super) fn lane_weights(m: &Match, first: bool, wide: bool) -> [i16; 3] {
    let (a, b) = if first { (&m.sides[0], &m.sides[1]) } else { (&m.sides[1], &m.sides[0]) };
    let near = a.lines[1].wrapping_sub(b.lines[4]);
    let middle = a.lines[3].wrapping_sub(b.lines[3]);
    let far = a.lines[5].wrapping_sub(b.lines[0]);
    let mean = ((i32::from(near) + i32::from(middle) + i32::from(far)) / 3) as i16;
    let bend = |x: i16| x.wrapping_sub(mean).wrapping_mul(3) / 100;
    let base = LANE_BASE[usize::from(wide)];
    [base[0] + bend(far), base[1] + bend(middle), base[2] + bend(near)].map(|w| w.max(LANE_LEAST))
}

/// The lane by its weights (`FUN_0077e7c5`): one throw under their sum,
/// 1 under the first, 2 under the first two, else 3.
fn pick_lane(w: [i16; 3], random: &mut Random) -> i16 {
    let roll = random.below(w.iter().map(|&x| x as i32).sum::<i32>() as u32) as i16;
    if roll < w[0] {
        1
    } else if roll - w[0] < w[1] {
        2
    } else {
        3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_play_hands_over_its_five_kinds() {
        assert_eq!(kind_of(0), Some(OPEN));
        assert_eq!(kind_of(0x92), Some(OPEN));
        assert_eq!(kind_of(0x93), Some(0xe));
        assert_eq!(kind_of(0xb9), Some(0x11));
        assert_eq!(kind_of(0xc7), Some(0xd));
        assert_eq!(kind_of(200), None);
    }

    /// The open attack throws the text's hundred, the trap's thousand,
    /// the lanes' sum and its scene's length; the kind 0x11 its variant
    /// between the first two, and the kind 0xe its second lane's coin.
    #[test]
    fn the_duel_opens_with_its_throws_in_order() {
        let mut m = Match::default();
        m.sides[0].lines = [0, 500, 0, 300, 0, 100];
        let w = lane_weights(&m, true, false);
        assert_eq!(w, [30 - 6, 40, 30 + 6], "the near attack's lead lifts the third lane");
        assert_eq!(lane_weights(&m, false, true), [35 + 3, 30 - 6, 35 + 3]);
        for (kind, seed) in [(OPEN, 1), (0x11, 2), (0xe, 3), (0xe, 4), (0xd, 5)] {
            crate::random::record(true);
            let d = duel(&mut m, &Clock::default(), true, kind, None, None, None, &mut Random::new(seed));
            let drawn = crate::random::recorded();
            let ranges: Vec<u32> = drawn.iter().map(|d| d.range).collect();
            crate::random::record(false);
            let mut want = vec![100];
            if kind == 0x11 {
                want.push(3);
            }
            want.extend([1000, 100]);
            let lane = drawn[want.len() - 1].result as i16;
            if kind == 0xe && (w[0]..w[0] + w[1]).contains(&lane) {
                want.push(2);
            }
            let (base, range) = SCENE_LENGTH[d.scene as usize];
            want.push(range as u32);
            assert_eq!(ranges[..want.len()], want, "kind {kind:#x}");
            // the scene: an empty eleven's orders of eleven, five and
            // ten, and the defender's of eleven
            let rest = &ranges[want.len()..];
            let runs: Vec<u32> = rest.chunk_by(|a, b| a == b).map(|run| run[0]).collect();
            assert_eq!(runs, [11, 5, 10, 11], "kind {kind:#x}");
            assert!(rest.len() >= 26);
            assert!((base..base + range).contains(&d.length));
            assert_eq!(d.pace, STEP_PACE);
            match kind {
                OPEN => assert_eq!((d.state, d.scene), [(2, 8), (3, 7), (1, 6)][d.lane as usize - 1]),
                0x11 => assert!(matches!((d.state, d.scene), (0x11, 5) | (0x11, 3) | (0x12, 4))),
                _ => assert_eq!(d.scene, 0),
            }
        }
    }

    /// The open attack's men by their spots: the keeper stays out, the
    /// men whose position always takes its first cell stand there — the
    /// back three in cell 9, the wing backs in 6 and 8, the midfielder
    /// in 4, the four forwards in 0 — and the empty scene's cell 7 takes
    /// the last man of one of the cells its row names that hold men (4,
    /// 8, 9), the cells' counts as they were.
    #[test]
    fn the_open_attacks_men_take_their_cells() {
        let eleven = std::array::from_fn(|i| i as u16 + 1);
        let spots = [
            [198, 216],
            [198, 170],
            [80, 180],
            [316, 180],
            [0, 152],
            [396, 152],
            [198, 100],
            [150, 20],
            [250, 20],
            [198, 20],
            [180, 10],
        ];
        assert_eq!(spots.map(position), [1, 2, 3, 3, 4, 5, 14, 10, 10, 10, 10]);
        for seed in 0..20 {
            let mut d = Duel { scene: 7, ..Duel::default() };
            crate::random::record(true);
            attackers(&mut d, eleven, spots, 0, &OPEN_HEAD, &mut Random::new(seed));
            let ranges: Vec<u32> = crate::random::recorded().iter().map(|d| d.range).collect();
            crate::random::record(false);
            assert_eq!(ranges.iter().filter(|&&r| r == 100).count(), 10, "the keeper throws nothing");
            assert_eq!(ranges.last(), Some(&3), "cell 7 picks among three");
            let held = |c: usize| {
                let mut men: Vec<u16> = d.cells[c].men.iter().copied().filter(|&id| id != 0).collect();
                men.sort();
                men
            };
            assert_eq!(held(0), [8, 9, 10, 11]);
            assert_eq!(held(6), [5]);
            assert_eq!(d.cells[7].count, 0);
            let moved = d.cells[7].men[0];
            let mut rest: Vec<u16> = [4, 8, 9].into_iter().flat_map(held).collect();
            rest.push(moved);
            rest.sort();
            assert_eq!(rest, [2, 3, 4, 6, 7], "seed {seed}");
            assert_eq!(d.cells.iter().map(|c| c.count).collect::<Vec<_>>(), [4, 0, 0, 0, 1, 0, 1, 0, 1, 3]);
        }
    }

    /// The set pieces' takers at a computer club: the penalty's best by
    /// strength — a bad word leaves a man twice his strength, the keeper
    /// half his worth, the big chance's bit a hundred better — into the
    /// scene's cell as the kind 10; the crossed free kick's two best
    /// crossers there and the man who goes forward into cell 0; the free
    /// kick 0xf's first man of the lane's positions, taken by the down of
    /// his spot across the keeper's, in a drawn order.
    #[test]
    fn the_set_pieces_takers_go_forward() {
        let mut records = Records::blank();
        let eleven: [u16; 11] = std::array::from_fn(|i| i as u16 + 1);
        for (i, &id) in eleven.iter().enumerate() {
            let p = records.player_mut(id).unwrap();
            p.set_strength(50);
            p.set_positions([if i == 0 { crate::world::GOALKEEPER } else { 4 }, 0, 0]);
        }
        let set = |r: &mut Records, id: u16, strength: u8, good: u16, bad: u16| {
            let p = r.player_mut(id).unwrap();
            (p.set_strength(strength), p.set_good(good), p.set_bad(bad));
        };
        set(&mut records, 1, 90, 0, 0);
        set(&mut records, 2, 95, 0, PENALTY_BIT | CROSS_BIT);
        set(&mut records, 3, 50, CROSS_BIT, 0);
        set(&mut records, 4, 55, 0, 0);
        set(&mut records, 6, 50, PENALTY_BIT, 0);
        let mut spots = [[198, 20]; 11];
        (spots[0], spots[4], spots[7]) = ([198, 216], [0, 120], [396, 130]);
        let team = &mut records.teams[0];
        team.set_lineup(eleven);
        team.set_players(&eleven);
        team.set_spots(spots);
        team.set_set_piece(11);
        let (records, team) = (&records, &records.teams[0]);
        let mut d = Duel { state: 0xd, ..Duel::default() };
        let head = set_piece_head(&mut d, Some(team), Some(records), &mut Random::new(1));
        assert_eq!((d.cells[0].men, d.cells[0].count, d.cells[0].kinds[TAKER_KIND]), ([6, 0, 0, 0, 0, 0], 1, 1));
        assert_eq!((head.placed.map(u8::from), head.wanted, *head.rows == ATTACK_ROWS), ([0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0], 0, true));
        let mut d = Duel { state: 0x11, scene: 5, ..Duel::default() };
        let head = set_piece_head(&mut d, Some(team), Some(records), &mut Random::new(1));
        assert_eq!((d.cells[5].men, d.cells[5].kinds[TAKER_KIND]), ([2, 4, 0, 0, 0, 0], 2));
        assert_eq!((d.cells[0].men[0], d.cells[0].count), (11, 1), "the man forward");
        assert_eq!((head.placed.map(u8::from), head.wanted, *head.rows == SET_PIECE_ROWS), ([0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 1], 5, true));
        for seed in 0..8 {
            for lane in [1, 3] {
                let mut d = Duel { state: 0xf, lane, ..Duel::default() };
                crate::random::record(true);
                let head = set_piece_head(&mut d, Some(team), Some(records), &mut Random::new(seed));
                let ranges: Vec<u32> = crate::random::recorded().iter().map(|x| x.range).collect();
                crate::random::record(false);
                // 5 and 8 stand in position 8 by their downs, which both
                // lanes send first, the other eight after them
                let runs: Vec<u32> = ranges.chunk_by(|a, b| a == b).map(|run| run[0]).collect();
                assert_eq!(runs, [2, 8], "seed {seed}");
                let first = [5, 8][Random::new(seed).shuffle(2)[0] as usize];
                assert_eq!((d.cells[0].men[0], head.wanted), (first, 2));
            }
        }
    }

    /// A set piece's man steps up from his cell to cell 0's front, his
    /// marker with him; his cell closes over his place and keeps its
    /// count, the man pushed out of cell 0's sixth place landing there.
    #[test]
    fn a_man_steps_up_to_the_front() {
        let mut cells = [Cell::default(); CELLS];
        cells[0].men = [1, 2, 3, 4, 5, 6];
        cells[0].count = 6;
        cells[7].men = [7, 8, 9, 0, 0, 0];
        cells[7].foes = [0, 20, 0, 0, 0, 0];
        (cells[7].marking, cells[7].count) = (0b10, 3);
        step_up(&mut cells, 7, 1);
        assert_eq!((cells[0].men, cells[0].foes[0], cells[0].marking, cells[0].count), ([8, 1, 2, 3, 4, 5], 20, 0b10, 6));
        assert_eq!((cells[7].men, cells[7].foes, cells[7].marking, cells[7].count), ([7, 9, 0, 6, 0, 0], [0; 6], 0, 3));
    }

    /// The defenders by their marks and spots: of two marking men in
    /// cell 0, whose four attackers name its place 4, the first takes it
    /// and the second the last place; the man marking the attacker whose
    /// id is the keeper's spot across (the mark list's eleventh short)
    /// takes cell 4's place 1, its one attacker's count; the back man goes to cell 0's first free place,
    /// the wing backs to cells 2 and 1, the midfielder to 7, the forwards
    /// to 9 on a throw under fifty, at most two. Cell 0, with more
    /// attackers than its five places' defenders, draws the left back
    /// from its neighbour 2 on a throw under fifteen and five for each
    /// the passing keeps position, a cell 9 left bare the midfielder
    /// from its neighbour 7; a pressing defence pulls cell 4's
    /// unmarked men back to cell 9.
    #[test]
    fn the_defenders_mark_and_close_the_scenes_cells() {
        let spots = [
            [198, 216],
            [198, 170],
            [80, 180],
            [316, 180],
            [0, 152],
            [396, 152],
            [198, 100],
            [150, 20],
            [250, 20],
            [198, 20],
            [180, 10],
        ];
        let eleven: [u16; 11] = std::array::from_fn(|i| i as u16 + 101);
        let mut marked = [0; 11];
        (marked[1], marked[2], marked[10]) = (8, 9, spots[0][0] as u16);
        for seed in 0..40 {
            let mut d = Duel { scene: 7, ..Duel::default() };
            for id in [8, 9, 10, 11] {
                d.cells[0].take(id, 9);
            }
            d.cells[4].take(198, 6);
            d.cells[9].take(2, 2);
            crate::random::record(true);
            defenders(&mut d, eleven, marked, spots, 7, &mut Random::new(seed));
            let drawn = crate::random::recorded();
            crate::random::record(false);
            let c = &d.cells;
            assert_eq!((c[0].foes[4], c[0].foes[5], c[0].marking), (102, 103, 0x30));
            assert_eq!(c[0].foes[0], 104);
            assert_eq!((c[4].foes[1], c[4].marking), (111, 1 << 1), "the eleventh mark");
            assert_eq!(c[1].foes[0], 106);
            assert_eq!((c[0].foe_kinds[3], c[1].foe_kinds[5]), (1, 1), "markers count no kind");
            // 104 to 110 throw for their cells in the drawn order, then
            // cell 0 its one throw for cell 2's man, and cell 9, left
            // without a defender, one for cell 7's
            let rolls: Vec<u32> = drawn.iter().filter(|x| x.range == 100).map(|x| x.result).collect();
            let order = Random::new(seed).shuffle(11);
            let throwers = order.iter().map(|&k| k as usize).filter(|k| (3..10).contains(k));
            let ahead = throwers.zip(&rolls).filter(|&(k, &r)| k >= 7 && r < 50).count().min(2);
            let spare = rolls[7] < 50;
            assert_eq!(c[0].foes[1] == 105, spare);
            assert_eq!(c[2].foes[0] == 105, !spare);
            let held = c[9].foes.iter().filter(|&&id| id != 0).count();
            if ahead == 0 {
                assert_eq!(rolls.len(), 9, "seed {seed}");
                assert_eq!(held, usize::from(rolls[8] < 50));
                assert_eq!(c[7].foes[0] == 0, rolls[8] < 50);
            } else {
                assert_eq!((rolls.len(), held), (8, ahead), "seed {seed}");
            }
            assert!(c.iter().all(|c| !c.foes.contains(&101)), "the keeper stays out");
            let mut d2 = d.clone();
            d2.cells[4].foes[0] = 120;
            fall_back(&mut d2);
            assert_eq!(d2.cells[4].foes, [0, 111, 0, 0, 0, 0]);
            assert_eq!(d2.cells[9].foes.contains(&120), held < PLACES);
        }
    }
}
