//! The duel engine a marked match's chances run through, `FUN_0073ae43`:
//! the live text's chance object, its fields named by meaning with their
//! offsets in the comments. Open play (`FUN_006f562b`) hands it the match,
//! the attacking club, the defending club, the clock and the chance's
//! kind out of the throw of 201 ([`kind_of`]).
//!
//! Ported so far: the duel's opening and its pass's head — whether the
//! live text tells the chance, the kinds 0x11/0x12's variant, the
//! defender's offside trap, the lane the attack takes, the scene that
//! lane leads to and the duel's length — and for the open attack the
//! scene's men taking their places (`FUN_00734c9b`), the attackers and
//! the defenders. Where the pass goes on, the set pieces' takers, the
//! steps (`FUN_00736dab`), the text
//! blocks (`FUN_00739635`), the shot and its goal (`FUN_0040b8c9`,
//! `FUN_00659311`) and the pass's tail (`FUN_0073ebb6`, `FUN_0076704f`,
//! `FUN_0070c334`) wait: the duel stops there and books nothing.

use super::{Clock, Match};
use crate::random::Random;
use crate::records::Records;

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
/// The special tactic whose lanes weigh [`LANE_BASE`]'s second row: the
/// tactic flags' bits 7 to 9 (the club object's +0xac).
const SPECIAL_WIDE: u16 = 2;
/// The pace a step starts with (+0x422).
const STEP_PACE: i16 = 6;

/// The scene's cells, the stretches of the pitch its men stand in
/// (+0x84, 0x40 bytes each).
pub const CELLS: usize = 10;
/// The places a cell holds men in, of a side.
const PLACES: usize = 6;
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
    /// defenders'.
    fn man(&self, at: usize) -> u16 {
        if at < PLACES { self.men[at] } else { self.foes.get(at - PLACES).copied().unwrap_or(0) }
    }

    fn set_man(&mut self, at: usize, id: u16) {
        if at < PLACES {
            self.men[at] = id;
        } else if let Some(foe) = self.foes.get_mut(at - PLACES) {
            *foe = id;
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
/// Returns the duel as its first scene leaves it.
pub(super) fn duel(
    m: &mut Match,
    clock: &Clock,
    first: bool,
    kind: u16,
    records: Option<&Records>,
    random: &mut Random,
) -> Duel {
    let mut d = open(first, kind, records, random);
    pass_head(&mut d, m, records, random);
    if kind == OPEN {
        let (us, them) = (usize::from(!first), usize::from(first));
        let team = |which: usize| records.and_then(|r| r.team(m.ids[which * 2], m.ids[which * 2 + 1]));
        let keeping = |t: Option<&crate::records::Team>| t.map_or(0, |t| (t.passing() & KEEPING.0) >> KEEPING.1);
        let (eleven, spots) = team(us).map_or(([0; 11], [[0; 2]; 11]), |t| (t.lineup(), t.spots()));
        attackers(&mut d, eleven, spots, keeping(team(us)), random);
        let foe = team(them);
        let (eleven, spots) = foe.map_or(([0; 11], [[0; 2]; 11]), |t| (t.lineup(), t.spots()));
        // the club object's +0xad2, read for eleven men: the eleventh
        // short is the first spot's across (+0xae6)
        let mut marked = [0; 11];
        if let Some(t) = foe {
            marked[..10].copy_from_slice(&t.marked());
            marked[10] = spots[0][0] as u16;
        }
        defenders(&mut d, eleven, marked, spots, keeping(foe), random);
        // FUN_007336b9: the defender's side, the match's first or second
        if super::presses(&m.sides[them], clock) {
            fall_back(&mut d);
        }
    }
    // the set pieces' takers (FUN_006dcb62 …, FUN_00734b5f) wait, and
    // with them FUN_0073f5da's count of the scene's cell, which ends the
    // duel when nought, and the steps
    d
}

/// The position a spot on the pitch makes (`FUN_00696c00`): the first
/// area that holds it, the goal's when none.
pub fn position([x, y]: [i16; 2]) -> usize {
    let line = |at: u8, grid: i16| i16::from(at) * grid;
    AREAS
        .iter()
        .find(|&&[x0, y0, x1, y1, _]| {
            (line(x0, GRID.0)..=line(x1, GRID.0) + REACH.0).contains(&x)
                && (line(y0, GRID.1)..=line(y1, GRID.1) + REACH.1).contains(&y)
        })
        .map_or(KEEPER, |a| usize::from(a[4]))
}

/// The open attack's men take their places in the scene (`FUN_00734c9b`
/// up to the defenders): the attacker's eleven in a drawn order
/// (`FUN_00675630`), each but the man in goal — by his spot's position —
/// throwing a hundred: under his position's share he goes to its first
/// cell while it holds fewer of his kind than the position allows, else
/// to the other cell, while that holds fewer. A drawn order of five
/// follows, whose cells give the set pieces' cell its men up to their
/// number (nought for the open attack). The first nine cells close up
/// (`FUN_007384d3`); then as many of the cells, in a drawn order of ten
/// (`FUN_00675698`), as the passing keeps position less throw for a
/// neighbour and trade their last men with it, both standing. Last, a
/// scene's cell below 9 left empty takes the last man of a cell its row
/// names, thrown among those holding men — or among all of them.
fn attackers(d: &mut Duel, eleven: [u16; 11], spots: [[i16; 2]; 11], keeping: u16, random: &mut Random) {
    let cells = &mut d.cells;
    for i in random.shuffle(eleven.len()) {
        let i = i as usize;
        if eleven[i] == 0 {
            continue;
        }
        let zone = position(spots[i]);
        if zone == KEEPER {
            continue;
        }
        let roll = random.below(100);
        let kind = usize::from(KIND_OF[zone]);
        let [first, second, share] = ATTACK_ROWS[zone - 2].map(usize::from);
        let caps = ATTACK_CAPS[zone - 1];
        let room = |cells: &[Cell; CELLS], cell: usize| cells[cell].kinds[kind] < caps[cell];
        if (roll as usize) < share && room(cells, first) {
            cells[first].take(eleven[i], kind);
        } else if room(cells, second) {
            cells[second].take(eleven[i], kind);
        }
    }
    // FUN_0073f789 moves men of the cells 0x8a9380 names into cell 0
    // while it holds fewer than the set piece's number — none for the
    // open attack, whose number is nought; the order is drawn all the same
    random.shuffle(5);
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
    // FUN_007cff4b clears the pass's object — silent
    d.setting = u16::from(
        records
            .and_then(|r| r.block(&format!("{TEXT_SETTINGS}[0]")))
            .and_then(|b| b.first().copied())
            .unwrap_or(0),
    );
    let flags = team(us).map_or(m.sides[us].style, |t| t.tactic_flags());
    d.lane = pick_lane(lane_weights(m, d.first, (flags & 0x380) >> 7 == SPECIAL_WIDE), random);
    if d.state == OPEN {
        d.state = match d.lane {
            1 => 2,
            2 => 3,
            _ => 1,
        };
    }
    d.last_scene = 0;
    d.scene = SCENE_OF.get(usize::from(d.state)).copied().unwrap_or(-1);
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
fn lane_weights(m: &Match, first: bool, wide: bool) -> [i16; 3] {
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
            let d = duel(&mut m, &Clock::default(), true, kind, None, &mut Random::new(seed));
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
            // the open attack's scene: an empty eleven's orders of eleven,
            // five and ten, and the defender's of eleven
            let rest = &ranges[want.len()..];
            if kind == OPEN {
                let runs: Vec<u32> = rest.chunk_by(|a, b| a == b).map(|run| run[0]).collect();
                assert_eq!(runs, [11, 5, 10, 11]);
                assert!(rest.len() >= 26);
            } else {
                assert!(rest.is_empty(), "kind {kind:#x}");
            }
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
            attackers(&mut d, eleven, spots, 0, &mut Random::new(seed));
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
