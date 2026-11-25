//! The duel engine a marked match's chances run through, `FUN_0073ae43`:
//! the live text's chance object, its fields named by meaning with their
//! offsets in the comments. Open play (`FUN_006f562b`) hands it the match,
//! the attacking club, the defending club, the clock and the chance's
//! kind out of the throw of 201 ([`kind_of`]).
//!
//! Ported so far: the duel's opening and its pass's head — whether the
//! live text tells the chance, the kinds 0x11/0x12's variant, the
//! defender's offside trap, the lane the attack takes, the scene that
//! lane leads to and the duel's length. Where the pass goes on, the scene
//! setting its men (`FUN_00734c9b`), the steps (`FUN_00736dab`), the text
//! blocks (`FUN_00739635`), the shot and its goal (`FUN_0040b8c9`,
//! `FUN_00659311`) and the pass's tail (`FUN_0073ebb6`, `FUN_0076704f`,
//! `FUN_0070c334`) wait: the duel stops there and books nothing.

use super::Match;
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
}

/// The kind open play's throw of 201 hands over, none at 200.
pub fn kind_of(roll: u32) -> Option<u16> {
    KIND_BANDS.iter().find(|&&(below, _)| roll < below).map(|&(_, kind)| kind)
}

/// `FUN_0073ae43`: the duel of the chance `kind` the attacker — the
/// match's `first` side or the second — has. Returns the duel as its
/// pass's head leaves it.
pub(super) fn duel(m: &mut Match, first: bool, kind: u16, records: Option<&Records>, random: &mut Random) -> Duel {
    let mut d = open(first, kind, records, random);
    pass_head(&mut d, m, records, random);
    // FUN_00734c9b sets the scene's men; FUN_0073f5da's count of them
    // ends the duel when nought, else the steps run — they wait.
    d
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
            let d = duel(&mut m, true, kind, None, &mut Random::new(seed));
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
            assert_eq!(ranges, want, "kind {kind:#x}");
            assert!((base..base + range).contains(&d.length));
            assert_eq!(d.pace, STEP_PACE);
            match kind {
                OPEN => assert_eq!((d.state, d.scene), [(2, 8), (3, 7), (1, 6)][d.lane as usize - 1]),
                0x11 => assert!(matches!((d.state, d.scene), (0x11, 5) | (0x11, 3) | (0x12, 4))),
                _ => assert_eq!(d.scene, 0),
            }
        }
    }
}
