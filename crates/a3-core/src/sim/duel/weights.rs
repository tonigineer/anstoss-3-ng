//! How heavily a text block weighs among its siblings against the scene
//! (`FUN_007370e6`: the block on ECX, the scene's cell, the duel). The
//! block names up to five men of the scene by their slots and asks each
//! a condition, three more whose abilities triple its weight, one whose
//! strong foot must not be both, and two whose part in the match bends
//! it; its flags ask the weather, the sides' tactics, the offside trap,
//! the score, the minute and the block chosen last. A block that fails
//! weighs nought, any other its plain weight (+0x16) by the factors —
//! twice over to begin with — cut to a whole number. The descent that
//! throws among a block's children by these weights (`FUN_00739635`)
//! waits.

use a3_files::textmodus::Block;

use super::steps::Attack;
use super::{Cell, Duel, COUNTED};
use crate::random::Random;
use crate::records::Player;
use crate::tactics::{FOUL, OFFSIDE_TRAP, PROVOKE, TIME_WASTING, TRICKS};

/// The language whose text the weights read (`DAT_01c6bf94`'s, the
/// replica's German).
const LANGUAGE: usize = 0;
/// A block whose text begins so keeps its plain weight
/// (`s_KEIN_T_008aa1bc`, compared over six bytes).
const NO_TEXT: &str = "KEIN T";
/// The weight's factor before the scene bends it (`local_c`).
const START: f32 = 2.0;

/// The flags (+0x78) of the block chosen last (its copy at +0x324, the
/// duel's +0x39c): its kind of ball (`FUN_0073fad0`, bits 2 and 3) and
/// bit 0x400 (`FUN_0073fce0`). Without a ball or after the 0x400 a block
/// of the kind two (`FUN_0073fd00`, the low two bits) weighs nought, and
/// after the 0x400 a block of the second flags' 0x1000 (`FUN_0073fee0`).
const BALL: (u32, u32) = (0xc, 2);
const AFTER: u32 = 0x400;
const KIND: (u32, u32) = (3, 2);
const NOT_AFTER: u16 = 0x1000;
/// The weather (match +0x466) a block of the flag 0x40000
/// (`FUN_0073fd20`) or 0x80000 (`FUN_0073fd40`) wants.
const WEATHERS: [(u32, &[u8]); 2] = [(0x40000, &[1, 8, 11]), (0x80000, &[3, 9])];
/// Flag 0x800000 (`FUN_0073fd80`): the factor by the attacking club's
/// hardness (club +0xaa, the cell's club at +0x34; `DAT_008a9fa0`).
const HARD: u32 = 0x80_0000;
const HARDNESS: [f32; 5] = [1.0, 1.2, 1.6, 1.8, 2.0];
/// Flag 0x2000000 (`FUN_0073fda0`): the defender plays the offside trap
/// (its side's +0x2e); 0x4000000 (`FUN_0073fdc0`): the trap stands
/// (+0x41c).
const FOE_TRAP: u32 = 0x200_0000;
const TRAPPED: u32 = 0x400_0000;
/// The second flags' 2 (`FUN_0073fe60`): a throw of a hundred below 30
/// and six for each of the referee's added-time byte (match +0x451)
/// weighs the block nought.
const STRICT: u16 = 2;
const STRICT_ODDS: (u32, i32, i32) = (100, 30, 6);
/// The tactics the flags want of a side (+0x2e) after the referee's
/// throw, in their order: the attacker's tricks (0x20, `FUN_0073fc80`),
/// the defender's (0x10, `FUN_0073fca0`), the defender wasting time
/// (0x8000000, `FUN_0073fde0`) and the attacker (0x10000000,
/// `FUN_0073fe00`); `true` the defender.
const STYLES: [(u32, bool, u16); 4] =
    [(0x20, false, TRICKS), (0x10, true, TRICKS), (0x800_0000, true, TIME_WASTING), (0x1000_0000, false, TIME_WASTING)];
/// Flag 0x20000000 (`FUN_0073fe20`): the last of the three men at +0x1a
/// must not be strong with both feet (`FUN_00706303`: the record's
/// +0x282, bits 2 and 3, at three).
const FOOT: u32 = 0x2000_0000;
const FEET: (u8, u8, u8) = (0xc, 2, 3);
/// The second flags' 1 (`FUN_0073fe40`): the side with the ball trails
/// (`FUN_00414e9f`).
const TRAILING: u16 = 1;
/// Flag 0x40000000 (`FUN_0073fcc0`): the clock has reached the half's
/// minute (`DAT_008a9fd8`: 45 and 90, in extra time 105 and 120).
const LATE: u32 = 0x4000_0000;
const LATE_FROM: [i16; 4] = [45, 90, 105, 120];
/// The two men at +0x34 whose part in the match (`FUN_006587d9`, a
/// hundredfold) bends the weight by a quarter of it in thousands and
/// 0.65, and one more with a throw of a hundred below the factor's
/// excess in hundredths; the second must stand past the id one.
const PART: (f64, f64, f32) = (0.25, 1000.0, 0.65);
/// After the block, the state the counter (0xb) weighs it by the
/// attacker's tilt (+0x30, `DAT_008a904c`) unless the defenders won the
/// ball.
const COUNTER: u8 = 0xb;
const TILT: [f32; 7] = [0.4, 0.6, 0.8, 1.0, 1.5, 2.0, 3.0];
/// The morale (the live man's +0xca, record +0x296) the conditions 11 to
/// 27 want him below (`DAT_008a9fb4`, read as `DAT_008a9f9e` by the
/// condition).
const MORALE: [u8; 17] = [0, 10, 20, 30, 40, 50, 60, 70, 80, 85, 90, 95, 98, 99, 100, 105, 110];
/// The conditions on a man's age (`FUN_006ff01b`): 0x3f twenty-two at
/// most, 0x3e thirty-two at least.
const YOUNG: (u8, i32) = (0x3f, 22);
const OLD: (u8, i32) = (0x3e, 32);
/// The conditions on the attacking manager's picks: the man to provoke
/// (0x1c, `FUN_0069c313`), the man to foul (0x1d, `FUN_0069c1a2`); and
/// the man the attacker's side bribed (0x42, its +0x1ee).
const PICKED: [(u8, usize); 2] = [(0x1c, PROVOKE), (0x1d, FOUL)];
const BRIBED: u8 = 0x42;
/// The slots of the first attacker and the first defender, whose sides'
/// hardness and effort the conditions 1 to 10 ask.
const FIRST_MAN: u8 = 1;
const FIRST_FOE: u8 = 6;
/// The ability slots' ranges (`FUN_0073fbb0`): a field man's words 1 to
/// 32, a keeper's 33 to 50 (odd the good word +0xc, even the bad +0xe,
/// a bit every two), the second traits' bits 51 to 66 (+0x12).
const FIELD: (u8, u8) = (1, 32);
const KEEPER: (u8, u8) = (33, 50);
const TRAITS: (u8, u8) = (51, 66);
const TRIPLE: f32 = 3.0;

/// A nibble of a block's field (`DAT_008a906c`, `DAT_008a9074`).
fn nibble(field: u16, i: usize) -> u8 {
    (field >> (4 * i) & 0xf) as u8
}

/// The man in a slot of the scene (`FUN_0073aa86`): 1 to 5 the cell's
/// attackers, 6 to 10 its defenders, 11 and 12 the attacker's and the
/// defender's keeper (their formation's first place, club +0xa9a).
fn man(cell: &Cell, a: &Attack, slot: u8) -> i16 {
    let keeper = |t: Option<&crate::records::Team>| t.map_or(0, |t| t.lineup()[0] as i16);
    match slot {
        1..=5 => cell.men[usize::from(slot) - 1] as i16,
        6..=10 => cell.foes[usize::from(slot) - 6] as i16,
        11 => keeper(a.team),
        12 => keeper(a.foe),
        _ => 0,
    }
}

/// The placeholders a text names (`%` and the number after it, as
/// `atol` reads it).
fn placeholders(text: &str) -> [bool; 2 * COUNTED + 1] {
    let mut used = [false; 2 * COUNTED + 1];
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let mut j = i + 1;
            while b.get(j).is_some_and(|c| c.is_ascii_whitespace()) {
                j += 1;
            }
            let minus = b.get(j) == Some(&b'-');
            if matches!(b.get(j), Some(b'-' | b'+')) {
                j += 1;
            }
            let digits = b[j.min(b.len())..].iter().take_while(|c| c.is_ascii_digit());
            let n = digits.fold(0i64, |n, &c| n.saturating_mul(10).saturating_add(i64::from(c - b'0')));
            if let Some(u) = usize::try_from(if minus { -n } else { n }).ok().and_then(|n| used.get_mut(n)) {
                *u = true;
            }
            i += 1;
        }
        i += 1;
    }
    used
}

/// Whether a man's word bit an ability slot names stands, counted from
/// its range's first: odd the good word, even the bad.
fn word_bit(p: &Player, k: u8) -> bool {
    let word = if k % 2 == 0 { p.good() } else { p.bad() };
    word >> (k / 2) & 1 != 0
}

/// The block's weight among its siblings in the duel's scene
/// (`FUN_007370e6`), the throws it draws by the duel's random: the
/// referee's (the second flags' 2) and the parts' (one each).
#[allow(dead_code)] // the descent (`FUN_00739635`) waits
pub(super) fn weight(b: &Block, d: &Duel, a: &Attack, random: &mut Random) -> i16 {
    let text = b.text(LANGUAGE);
    if text.starts_with(NO_TEXT) {
        return b.weight();
    }
    // +0x3ac (the second flags' 8 weighs nought) stands only in
    // FUN_0073e017's duel; FUN_0073ae43 clears it
    let after = d.block_flags & AFTER != 0;
    if ((d.block_flags & BALL.0) >> BALL.1 == 0 || after) && b.flags() & KIND.0 == KIND.1 {
        return 0;
    }
    if after && b.second_flags() & NOT_AFTER != 0 {
        return 0;
    }
    let empty = Cell::default();
    let cell = usize::try_from(d.scene).ok().and_then(|s| d.cells.get(s)).unwrap_or(&empty);
    let used = placeholders(text);
    for i in 0..COUNTED {
        if used[i + 1] && cell.men[i] == 0 || used[i + 1 + COUNTED] && cell.foes[i] == 0 {
            return 0;
        }
    }
    let m = &*a.m;
    if WEATHERS.iter().any(|&(flag, wanted)| b.flags() & flag != 0 && !wanted.contains(&m.weather)) {
        return 0;
    }
    let (us, them) = (usize::from(!d.first), usize::from(d.first));
    let player = |id: i16| a.records.and_then(|r| r.player(id as u16).map(|p| (r, p)));
    let mut c = START;
    for i in 0..COUNTED {
        // FUN_0073fbd0: four nibbles of +0x2c, the fifth +0x2e's low one
        let slot = if i < 4 { nibble(b.short(0x2c) as u16, i) } else { b.byte(0x2e) & 0xf };
        let man = man(cell, a, slot);
        if slot == 0 || man == 0 {
            continue;
        }
        // FUN_0073fc40: +0x2f on
        let cond = b.byte(0x2f + i);
        let side = match slot {
            FIRST_MAN => Some(&m.sides[us]),
            FIRST_FOE => Some(&m.sides[them]),
            _ => None,
        };
        let fails = match cond {
            // the side's hardness (+0x31) and effort (+0x32)
            1..=5 => side.is_some_and(|s| i32::from(s.tier) < i32::from(cond) - 1),
            6..=10 => side.is_some_and(|s| i32::from(s.stance) < i32::from(cond) - 6),
            11..=27 => player(man).is_some_and(|(_, p)| p.morale() >= MORALE[usize::from(cond) - 11]),
            BRIBED => m.sides[us].bribed as i16 != man,
            _ if cond == YOUNG.0 => player(man).is_some_and(|(r, p)| crate::free_agents::age(r, p) > YOUNG.1),
            _ if cond == OLD.0 => player(man).is_some_and(|(r, p)| crate::free_agents::age(r, p) < OLD.1),
            _ => match PICKED.iter().find(|&&(c, _)| c == cond) {
                Some(&(_, pick)) => a.records.map_or(0, |r| crate::sim::tactics_pick(m, us, r, pick)) as i16 != man,
                None => false,
            },
        };
        if fails {
            return 0;
        }
    }
    for i in 0..3 {
        // FUN_0073fb70 / FUN_0073fbb0: the nibbles of +0x1c, the bytes
        // from +0x1e
        let slot = nibble(b.short(0x1c) as u16, i);
        let man = man(cell, a, slot);
        if slot == 0 || man == 0 {
            continue;
        }
        let Some((_, p)) = player(man) else { continue };
        let ability = b.byte(0x1e + i);
        let keeper = p.positions()[0] == crate::world::GOALKEEPER;
        let stands = match ability {
            _ if (FIELD.0..=FIELD.1).contains(&ability) => !keeper && word_bit(p, ability - FIELD.0),
            _ if (KEEPER.0..=KEEPER.1).contains(&ability) => keeper && word_bit(p, ability - KEEPER.0),
            _ if (TRAITS.0..=TRAITS.1).contains(&ability) => p.traits()[1] >> (ability - TRAITS.0) & 1 != 0,
            _ => false,
        };
        if stands {
            c *= TRIPLE;
        }
    }
    if b.flags() & HARD != 0 {
        let hardness = a.team.map_or(m.sides[us].tier, |t| t.hardness());
        c *= HARDNESS.get(usize::from(hardness)).copied().unwrap_or(1.0);
    }
    if b.flags() & FOE_TRAP != 0 && m.sides[them].style & OFFSIDE_TRAP == 0 {
        return 0;
    }
    if b.flags() & TRAPPED != 0 && !d.offside {
        return 0;
    }
    if b.second_flags() & STRICT != 0
        && (random.below(STRICT_ODDS.0) as i32) < i32::from(m.added_draw) * STRICT_ODDS.2 + STRICT_ODDS.1
    {
        return 0;
    }
    for &(flag, foe, bits) in &STYLES {
        if b.flags() & flag != 0 && m.sides[if foe { them } else { us }].style & bits == 0 {
            return 0;
        }
    }
    if b.flags() & FOOT != 0 {
        // FUN_0073fb30: the nibbles of +0x1a, the last one set
        let slot = (0..3).rev().map(|i| nibble(b.short(0x1a) as u16, i)).find(|&s| s > 0).unwrap_or(0);
        let man = if slot > 0 { man(cell, a, slot) } else { 0 };
        if man > 0 && player(man).is_some_and(|(_, p)| (p.manner() & FEET.0) >> FEET.1 == FEET.2) {
            return 0;
        }
    }
    if b.second_flags() & TRAILING != 0 {
        let lead = crate::sim::lead(m) as i16;
        // the first side has the ball when it attacks and keeps it
        let trails = if d.first != d.countered { lead < 0 } else { lead > 0 };
        if !trails {
            return 0;
        }
    }
    if b.flags() & LATE != 0 {
        let at = usize::from(a.clock.extra != 0) * 2 + usize::from(a.clock.half2);
        if LATE_FROM.get(at).is_some_and(|&from| a.clock.minute < from) {
            return 0;
        }
    }
    for i in 0..2 {
        // FUN_0073fea0: the nibbles of the byte +0x34
        let slot = nibble(u16::from(b.byte(0x34)), i);
        if slot == 0 {
            continue;
        }
        let man = man(cell, a, slot);
        if man <= i as i16 {
            continue;
        }
        let part = f64::from(m.part_of(man as u16));
        let factor = (part * PART.0 / PART.1 + f64::from(PART.2)) as f32;
        c *= factor;
        let roll = random.below(100);
        // ftol of the excess in hundredths, compared unsigned
        if roll < ((f64::from(factor) - 1.0) * 100.0) as i32 as u32 {
            c += 1.0;
        }
    }
    if !d.countered && b.next_state() == COUNTER {
        c *= TILT.get(usize::from(m.sides[us].tilt)).copied().unwrap_or(1.0);
    }
    (f64::from(b.weight()) * f64::from(c)) as i32 as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Match;

    fn attack(m: &mut Match) -> Attack<'_> {
        Attack { m, clock: Default::default(), team: None, foe: None, records: None, texts: None, special: 0 }
    }

    /// A block of the plain weight, flags and second flags telling `text`.
    fn block(text: &str, weight: i16, flags: u32, second: u16, more: &[(usize, &[u8])]) -> Block {
        let (w, f, s) = (weight.to_le_bytes(), flags.to_le_bytes(), second.to_le_bytes());
        let mut fields: Vec<(usize, &[u8])> = vec![(0x16, &w), (0x78, &f), (0x7c, &s)];
        fields.extend_from_slice(more);
        Block::with(text, &fields)
    }

    /// "KEIN T" keeps the plain weight; a text naming the second
    /// defender weighs nought without him and twice its weight with him;
    /// the kind two weighs nought after a block without a ball.
    #[test]
    fn the_text_and_the_last_block_decide() {
        let mut m = Match::default();
        let mut r = Random::new(1);
        let mut d = Duel { scene: 3, block_flags: 0x4, ..Duel::default() };
        let a = attack(&mut m);
        assert_eq!(weight(&block("KEIN TEXT %7", 13, 2, 0, &[]), &d, &a, &mut r), 13);
        let named = block("%1 spielt auf %7", 13, 0, 0, &[]);
        d.cells[3].men[0] = 5;
        assert_eq!(weight(&named, &d, &a, &mut r), 0);
        d.cells[3].foes[1] = 9;
        assert_eq!(weight(&named, &d, &a, &mut r), 26);
        assert_eq!(weight(&block("x", 13, 2, 0, &[]), &d, &a, &mut r), 26);
        d.block_flags = 0;
        assert_eq!(weight(&block("x", 13, 2, 0, &[]), &d, &a, &mut r), 0);
        assert_eq!(placeholders("%10 und %%3 % 4")[..], [true, false, false, false, true, false, false, false, false, false, true]);
    }

    /// The weather, the hardness, the defender's trap, the score and the
    /// minute; the counter's block by the attacker's tilt.
    #[test]
    fn the_match_bends_the_weight() {
        let mut m = Match::default();
        m.sides[1].tier = 2;
        m.sides[1].tilt = 6;
        m.sides[0].style = OFFSIDE_TRAP;
        m.goals = [1, 0];
        let mut r = Random::new(1);
        let d = Duel { first: false, block_flags: 0x4, ..Duel::default() };
        let mut a = attack(&mut m);
        assert_eq!(weight(&block("x", 10, 0x40000, 0, &[]), &d, &a, &mut r), 0);
        a.m.weather = 8;
        assert_eq!(weight(&block("x", 10, 0x40000, 0, &[]), &d, &a, &mut r), 20);
        assert_eq!(weight(&block("x", 10, HARD, 0, &[]), &d, &a, &mut r), 32);
        assert_eq!(weight(&block("x", 10, FOE_TRAP, TRAILING, &[]), &d, &a, &mut r), 20);
        assert_eq!(weight(&block("x", 10, 0x10, 0, &[]), &d, &a, &mut r), 0);
        let counter = [COUNTER];
        assert_eq!(weight(&block("x", 10, 0, 0, &[(0x26, &counter)]), &d, &a, &mut r), 60);
        let turned = Duel { countered: true, ..d.clone() };
        assert_eq!(weight(&block("x", 10, 0, TRAILING, &[]), &turned, &a, &mut r), 0);
        assert_eq!(weight(&block("x", 10, LATE, 0, &[]), &d, &a, &mut r), 0);
        a.clock.minute = 45;
        assert_eq!(weight(&block("x", 10, LATE, 0, &[]), &d, &a, &mut r), 20);
        a.clock.half2 = 1;
        assert_eq!(weight(&block("x", 10, LATE, 0, &[]), &d, &a, &mut r), 0);
    }

    /// The referee's throw weighs the block nought below 30 and six for
    /// his byte; a man's part bends the factor and throws a hundred for
    /// one more, the second man past the id one alone.
    #[test]
    fn the_throws_bend_the_weight() {
        let mut m = Match::default();
        m.added_draw = 5;
        m.sides[0].entries[0] = 7;
        m.sides[0].parts[0] = 2400;
        let mut d = Duel { scene: 0, block_flags: 0x4, ..Duel::default() };
        d.cells[0].men[0] = 7;
        d.cells[0].men[1] = 1;
        let a = attack(&mut m);
        for seed in 0..12 {
            crate::random::record(true);
            let w = weight(&block("x", 10, 0, STRICT, &[]), &d, &a, &mut Random::new(seed));
            let drawn = crate::random::recorded();
            crate::random::record(false);
            assert_eq!(drawn.iter().map(|x| x.range).collect::<Vec<_>>(), vec![100]);
            assert_eq!(w, if drawn[0].result < 60 { 0 } else { 20 }, "seed {seed}");
            // 2400 hundredfold: 0.6 and 0.65, the excess 25 hundredths
            let slots = [0x21];
            crate::random::record(true);
            let w = weight(&block("x", 10, 0, 0, &[(0x34, &slots)]), &d, &a, &mut Random::new(seed));
            let drawn = crate::random::recorded();
            crate::random::record(false);
            assert_eq!(drawn.len(), 1);
            assert_eq!(w, if drawn[0].result < 25 { 35 } else { 25 }, "seed {seed}");
        }
    }

    /// The installation's blocks naming the first attacker weigh nought
    /// in an empty scene, and some of the pass's children weigh in a
    /// scene of one man a side.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_installations_blocks_weigh() {
        let Some(dir) = std::env::var_os("ANSTOSS3_DIR") else { return };
        let tree = a3_files::textmodus::load(std::path::Path::new(&dir)).expect("textmodus.bin");
        let mut m = Match::default();
        let a = attack(&mut m);
        let mut d = Duel { scene: 4, block_flags: 0x4, ..Duel::default() };
        let named: Vec<&Block> = tree.blocks.iter().filter(|b| placeholders(b.text(0))[1] && !b.text(0).starts_with(NO_TEXT)).collect();
        assert!(named.len() > 100, "{}", named.len());
        for b in &named {
            assert_eq!(weight(b, &d, &a, &mut Random::new(1)), 0, "{}", b.text(0));
        }
        d.cells[4].men[0] = 3;
        d.cells[4].foes[0] = 4;
        let pass = &tree.blocks[tree.find(1018).unwrap()];
        let weights: Vec<i16> = pass.children.iter().map(|&c| weight(&tree.blocks[c], &d, &a, &mut Random::new(1))).collect();
        assert!(weights.iter().any(|&w| w > 0), "{weights:?}");
    }
}
