//! What a chosen text block does to the match (`FUN_00739a37`, called
//! between the block's copy at +0x324 and its men moving): the kind it
//! names, its five men's conditions — the duels won and lost, the card,
//! the red card —, the ball going from man to man, the shot and how it
//! is taken, the goal, the post and the bar, the keeper holding it, the
//! man who fouls and the one fouled and the men hurt. The blocks read
//! the man of a slot as the scene's cell holds him before the block's
//! men move ([`weights::man`]). The conditions shift the men's grades
//! (`FUN_00657ef8`, [`shift_grades`]): the duel won a tenth better, the
//! duel lost a tenth worse, the conditions 0x20..0x3d by [`SHIFTS`]. No
//! effect throws.

use a3_files::textmodus::Block;

use super::steps::Attack;
use super::{weights, Duel, CELLS};
use crate::sim::{
    book_card, book_event, book_in, book_keeper, book_red_kind, book_shot, mark_place_off, mark_sent_off, pitch_eleven, reckon_after_red, shift_grades, tally, Match, DUELS_LOST,
    DUELS_WON, FOULS_MADE, LEDGER_SHOT, SHOTS, STRAIGHT_RED, TOUCHES,
};

/// The conditions of a block's five men (+0x2f on, `FUN_0073fc40`):
/// 0x20 to 0x3d shift the man's grade alone, 0x1e he wins his duel —
/// an attacker of the scene cues the tackle —, 0x1f he loses it, 0x43
/// the card, 0x44 the red card.
const GRADES: (u8, u8) = (0x20, 0x3d);
/// What those conditions take off the man's grade, in tenths
/// (`DAT_008a9fa0` from 0x20 on): 0x20 two grades worse, 0x3d two
/// better; the duel won takes one, the duel lost gives one.
const SHIFTS: [i16; 30] =
    [-20, -18, -16, -14, -12, -10, -9, -8, -7, -6, -5, -4, -3, -2, -1, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 14, 16, 18, 20];
const WON_SHIFT: i16 = 1;
const WINS: u8 = 0x1e;
const LOSES: u8 = 0x1f;
const CARD: u8 = 0x43;
const RED: u8 = 0x44;
/// The slots of the scene's attackers (`FUN_0073aa86`), and the
/// attacker's keeper, whose touches count with theirs.
const ATTACKERS: (u8, u8) = (1, 5);
const KEEPER: u8 = 11;
/// The lists of the men sent off, shown red and hurt hold three.
const LISTED: usize = 3;
/// A block of the flag 0x8000 or the second flags' 0x100 is a shot:
/// 0x100 one under pressure (the pace two); else 0x400 the free kick's
/// (pace one, `FUN_00740a07`), 0x800 the one taken from the spot (pace
/// nought, `FUN_00740996`), and any other on a duel longer than
/// nineteen the pace three. The second flags' 0x200 aim it at goal
/// (`FUN_00740a66`, `FUN_00658677`), 0x2000 score.
const SHOT: u32 = 0x8000;
const PRESSED: u16 = 0x100;
const AT_GOAL: u16 = 0x200;
const FREE_KICK: u16 = 0x400;
const SPOT: u16 = 0x800;
const GOAL: u16 = 0x2000;
const LONG: i16 = 0x13;
const PACES: (i16, i16, i16, i16) = (0, 1, 2, 3);
/// The flags 0x10000 and 0x20000 the post and the bar, 0x400000 the
/// keeper holding the ball (`FUN_00741038`, on the pace nought).
const POST: u32 = 0x10000;
const BAR: u32 = 0x20000;
const HELD: u32 = 0x400000;
/// The foul kinds (+0x27) whose fouler's tally lifts
/// (`DAT_008a901c`).
const COUNTED_FOULS: [bool; 36] = {
    let lifts = [1, 8, 13, 14, 15, 16, 21, 22, 23, 24, 25, 26, 27, 28];
    let mut t = [false; 36];
    let mut i = 0;
    while i < lifts.len() {
        t[lifts[i]] = true;
        i += 1;
    }
    t
};

/// The chosen block's effects on the match and the duel (`FUN_00739a37`).
pub(super) fn effects(d: &mut Duel, a: &mut Attack, b: &Block) {
    let Some(scene) = usize::try_from(d.scene).ok().filter(|&s| s < CELLS) else { return };
    let man = |d: &Duel, a: &Attack, slot: u8| weights::man(&d.cells[scene], a, slot) as u16;
    // FUN_0073ff10: the block's kind
    if b.byte(0x27) != 0 {
        d.incident = u16::from(b.byte(0x27));
    }
    for i in 0..5 {
        // FUN_0073fbd0: four nibbles of +0x2c, the fifth +0x2e's low one
        let slot = if i < 4 { weights::nibble(b.short(0x2c) as u16, i) } else { b.byte(0x2e) & 0xf };
        let id = if slot > 0 { man(d, a, slot) } else { 0 };
        if id == 0 {
            continue;
        }
        match b.byte(0x2f + i) {
            c if (GRADES.0..=GRADES.1).contains(&c) => shift_grades(a.m, id, SHIFTS[usize::from(c - GRADES.0)]),
            WINS => {
                shift_grades(a.m, id, WON_SHIFT);
                tally(a.m, id, DUELS_WON);
                if (ATTACKERS.0..=ATTACKERS.1).contains(&slot) {
                    d.cue = true;
                }
            }
            LOSES => {
                shift_grades(a.m, id, -WON_SHIFT);
                tally(a.m, id, DUELS_LOST);
            }
            CARD => card(d, a, id),
            RED => red(d, a, id),
            _ => {}
        }
    }
    for i in 0..3 {
        // FUN_0073fb30: the ball's three slots, +0x1a's nibbles
        let slot = weights::nibble(b.short(0x1a) as u16, i);
        if slot == 0 {
            continue;
        }
        let (was, before) = (d.holder, d.last_holder);
        d.last_holder = d.holder;
        d.holder = man(d, a, slot);
        if d.last_holder == d.holder {
            d.last_holder = before;
        } else {
            // +0x3ac stays nought through the duel
            tally(a.m, d.holder, TOUCHES);
        }
        if d.holder != was {
            let ours = (ATTACKERS.0..=ATTACKERS.1).contains(&slot) || slot == KEEPER;
            let list = if ours { &mut d.carriers } else { &mut d.others };
            if list[0] != d.holder {
                list.copy_within(0..2, 1);
                list[0] = d.holder;
            }
        }
    }
    let (flags, second) = (b.flags(), b.second_flags());
    // the attacker's side, and the side the block reads as attacking
    let us = usize::from(!d.first);
    let shooting = if d.countered { 1 - us } else { us };
    if flags & SHOT != 0 || second & PRESSED != 0 {
        if d.holder != 0 {
            tally(a.m, d.holder, SHOTS);
        }
        if second & AT_GOAL != 0 {
            // FUN_00740a66: the taker's chances, his own club's man
            let squad = if d.countered { a.foe } else { a.team };
            if in_squad(squad, d.holder) {
                book_in(&mut a.m.sides[shooting].chance_book, d.holder);
            }
        }
        let taker = d.holder != 0 && in_squad(a.team, d.holder);
        if second & PRESSED != 0 {
            d.pace = PACES.2;
        } else if second & FREE_KICK != 0 {
            d.pace = PACES.1;
            if taker {
                book_shot(a.m, us, d.holder, false);
            }
        } else if second & SPOT != 0 {
            d.pace = PACES.0;
            if taker {
                book_event(a.m, d.holder, LEDGER_SHOT);
                book_shot(a.m, us, d.holder, true);
            }
        } else if d.length > LONG {
            d.pace = PACES.3;
        }
    }
    if second & GOAL != 0 {
        d.goal = true;
    }
    if second & AT_GOAL != 0 {
        let side = &mut a.m.sides[shooting];
        side.chances = side.chances.wrapping_add(1);
        side.goal_shots = side.goal_shots.wrapping_add(1);
        side.goal_shot_bits |= 1;
    }
    if flags & POST != 0 {
        a.m.sides[shooting].posts = a.m.sides[shooting].posts.wrapping_add(1);
    }
    if flags & BAR != 0 {
        a.m.sides[shooting].bars = a.m.sides[shooting].bars.wrapping_add(1);
    }
    if flags & HELD != 0 && d.pace == PACES.0 {
        // FUN_00741038: the defender's keeper, his formation's first
        let keeper = a.foe.map_or(0, |t| t.lineup()[0]);
        if keeper != 0 && in_squad(a.foe, keeper) {
            book_keeper(a.m, us, keeper, true);
        }
    }
    // FUN_00740250, FUN_00740220: +0x2a's high nibble the man who
    // fouls, its low one the man fouled
    let fouler = b.byte(0x2a) >> 4;
    if fouler != 0 {
        let id = man(d, a, fouler);
        if id != 0 && COUNTED_FOULS.get(usize::from(b.byte(0x27))).copied().unwrap_or(false) {
            tally(a.m, id, FOULS_MADE);
        }
        d.fouler = player(d, a, scene, fouler, false);
    }
    let fouled = b.byte(0x2a) & 0xf;
    if fouled != 0 {
        d.fouled = player(d, a, scene, fouled, true);
    }
    // FUN_007401f0: +0x22's top nibble the man hurt, +0x21 less one his
    // hurt's kind
    let hurt = (b.short(0x22) as u16 >> 12) as u8;
    if hurt != 0 && d.hurt.len() < LISTED {
        let id = man(d, a, hurt);
        if (id as i16) > 0 {
            d.hurt.push((id, b.byte(0x21).wrapping_sub(1)));
        }
    }
}

/// Whether the man stands in the club's squad (`FUN_006968c4`, its
/// +0xb50); no club, no man.
pub(super) fn in_squad(team: Option<&crate::records::Team>, id: u16) -> bool {
    id != 0 && team.is_some_and(|t| t.players().contains(&id))
}

/// The player object of a block's slot, looked for in the attacker's
/// squad, then the defender's: the scene's attacker or defender, and for
/// the man fouled (`FUN_0073abe6`, +0x42c) the keepers' slots too — the
/// attacker's or the defender's formation's first place, as
/// [`weights::man`] reads them —, so a keeper fouled stands in the
/// scene's first place after the decision. The man who fouls
/// (`FUN_0073ab1b`, +0x428) leaves the keepers' slots unread, here none.
fn player(d: &Duel, a: &Attack, scene: usize, slot: u8, keepers: bool) -> u16 {
    let read = (1..=10).contains(&slot) || keepers;
    let id = if read { weights::man(&d.cells[scene], a, slot) as u16 } else { 0 };
    if in_squad(a.team, id) || in_squad(a.foe, id) { id } else { 0 }
}

/// The card (`FUN_0065a6b0`, side two's `FUN_0065ab3a`, the sixth
/// parameter nought), of the kind the pass's last foul named (+0x3c0):
/// each side books it if the man stands in its eleven. A man it sends
/// off joins the duel's list.
fn card(d: &mut Duel, a: &mut Attack, id: u16) {
    let Some(records) = a.records else { return };
    for which in 0..2 {
        let eleven = pitch_eleven(a.m, which, records);
        let booked = a.m.sides[which].booked.contains(&id);
        book_card(a.m, which, id, &eleven, i16::from(d.foul), booked, a.clock.minute);
    }
    if a.m.sides.iter().any(|s| s.sent_off.contains(&id)) && d.carded_off.len() < LISTED {
        d.carded_off.push((id, d.foul));
    }
}

/// The red card (`FUN_0065b2bf`, side two's `FUN_0065b59e`), of the
/// blocks' kind (+0x3bc): a man standing in the side's eleven goes off —
/// his place empties, the side's men drop by one and its straight reds
/// rise — and the side's mood rises by a twentieth of itself, either
/// way of nought, and his club stands marked (`FUN_004131b0`,
/// [`super::super::CARD_MARK`]). The side is reckoned anew over the ten
/// left as after a straight red (`FUN_006f794a` twice, `FUN_006f6c20`,
/// `FUN_006f6c35`: [`reckon_after_red`]). The man joins the duel's list,
/// standing or not. The kind stands beside the man sent off for his
/// ban's length, which the settlement reckons (`FUN_00674e74`,
/// [`crate::sim::Side::red_kinds`]). Seams: the news (`FUN_006fcc39`,
/// `FUN_006fabf0`), the sending-off's own calls (`FUN_0070497d`,
/// `FUN_00414b25`, `FUN_004fc3c8`), as at [`book_card`]'s sending-off.
fn red(d: &mut Duel, a: &mut Attack, id: u16) {
    if let Some(records) = a.records {
        for which in 0..2 {
            let eleven = pitch_eleven(a.m, which, records);
            if send_off(a.m, which, id, &eleven, a.clock.minute) {
                book_red_kind(&mut a.m.sides[which], id, d.incident as i16);
                if let Some(data) = a.data {
                    reckon_after_red(a.m, which, records, data);
                }
            }
        }
    }
    if d.shown_red.len() < LISTED {
        d.shown_red.push((id, d.incident));
    }
}

/// Whether the man stood in the side's eleven and went off.
fn send_off(m: &mut Match, which: usize, id: u16, eleven: &[u16], minute: i16) -> bool {
    if !eleven.iter().take(11).any(|&x| x == id) {
        return false;
    }
    mark_place_off(m, which, eleven, id);
    let side = &mut m.sides[which];
    book_in(&mut side.sent_off, id);
    mark_sent_off(side, id, STRAIGHT_RED, minute);
    side.men = side.men.wrapping_sub(1);
    side.straight_reds += 1;
    side.morale = if side.morale < 1 { side.morale - side.morale / 20 } else { side.morale + side.morale / 20 };
    m.cards[which] = super::super::CARD_MARK;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attack(m: &mut Match) -> Attack<'_> {
        Attack { m, clock: Default::default(), team: None, foe: None, records: None, data: None, texts: None, special: 0 }
    }

    /// A block's men win and lose their duels, the ball goes from the
    /// scene's first attacker to its first defender, and the shot at
    /// goal is the side's chance, off the post.
    #[test]
    fn the_blocks_book_their_duels_and_the_ball() {
        let mut m = Match::default();
        m.sides[0].entries[..3].copy_from_slice(&[7, 8, 0]);
        m.sides[1].entries[..2].copy_from_slice(&[9, 10]);
        let mut d = Duel { first: true, scene: 2, length: 25, ..Duel::default() };
        d.cells[2].men[..2].copy_from_slice(&[7, 8]);
        d.cells[2].foes[0] = 9;
        // slots 1 and 6 win and lose, the ball 1 then 6, the kind 4
        let b = Block::with(
            "x",
            &[
                (0x2c, &[0x61]),
                (0x2f, &[WINS, LOSES]),
                (0x1a, &[0x61]),
                (0x27, &[4]),
                (0x78, &(SHOT | POST).to_le_bytes()),
                (0x7c, &AT_GOAL.to_le_bytes()),
            ],
        );
        effects(&mut d, &mut attack(&mut m), &b);
        assert_eq!((d.incident, d.cue), (4, true));
        assert_eq!((m.sides[0].tallies[DUELS_WON][0], m.sides[1].tallies[DUELS_LOST][0]), (1, 1));
        assert_eq!((d.holder, d.last_holder, d.carriers[0], d.others[0]), (9, 7, 7, 9));
        assert_eq!((m.sides[0].tallies[TOUCHES][0], m.sides[1].tallies[TOUCHES][0]), (1, 1));
        assert_eq!(m.sides[1].tallies[SHOTS][0], 1);
        assert_eq!(d.pace, PACES.3);
        assert_eq!((m.sides[0].chances, m.sides[0].goal_shots, m.sides[0].posts), (1, 1, 1));
    }

    /// The conditions shift the men's grades, held to a one and a six,
    /// and a marked match grades the men by them once they stood twenty
    /// minutes.
    #[test]
    fn the_conditions_shift_the_mens_grades() {
        use crate::sim::{marked_grade, GRADE_ENTERED, GRADE_STOOD};
        let mut m = Match::default();
        m.sides[0].entries[..2].copy_from_slice(&[7, 8]);
        m.sides[1].entries[0] = 9;
        for side in &mut m.sides {
            side.grades = [GRADE_ENTERED; 18];
        }
        let mut d = Duel { first: true, scene: 2, ..Duel::default() };
        d.cells[2].men[..2].copy_from_slice(&[7, 8]);
        d.cells[2].foes[0] = 9;
        // slot 1 two grades worse, slot 2 two better, slot 6 wins, and
        // slot 1 again two worse, held to the six
        let b = Block::with("x", &[(0x2c, &[0x21, 0x16]), (0x2f, &[0x20, 0x3d, WINS, 0x20])]);
        effects(&mut d, &mut attack(&mut m), &b);
        assert_eq!(&m.sides[0].grades[..2], &[60, 15]);
        assert_eq!(m.sides[1].grades[0], 34);
        assert_eq!(marked_grade(&m.sides[0], 7), 0, "unmarked");
        m.sides[0].grades[0] |= GRADE_STOOD;
        m.sides[1].grades[0] |= GRADE_STOOD;
        assert_eq!((marked_grade(&m.sides[0], 7), marked_grade(&m.sides[1], 9)), (12, 6));
        assert_eq!(marked_grade(&m.sides[1], 3), 0, "not entered");
    }

    /// The man fouled may be a keeper: the block's slots 11 and 12 read
    /// the attacker's and the defender's formation's first place
    /// (`FUN_0073abe6`), the man who fouls's never (`FUN_0073ab1b`).
    #[test]
    fn a_keeper_may_be_the_man_fouled() {
        use crate::records::Team;
        let side = |keeper: u16| {
            let mut t = Team::new(&vec![0u8; Team::SIZE]).unwrap();
            let eleven: [u16; 11] = std::array::from_fn(|k| keeper + k as u16);
            t.set_lineup(eleven);
            t.set_players(&eleven);
            t
        };
        let (ours, theirs) = (side(20), side(40));
        let mut m = Match::default();
        let mut d = Duel { first: true, scene: 9, ..Duel::default() };
        d.cells[9].men[0] = 21;
        d.cells[9].foes[0] = 41;
        let mut a = attack(&mut m);
        (a.team, a.foe) = (Some(&ours), Some(&theirs));
        // the defender's keeper fouls the attacker's
        effects(&mut d, &mut a, &Block::with("x", &[(0x2a, &[0xcb])]));
        assert_eq!((d.fouler, d.fouled), (0, 20));
        // the first defender fouls the defender's keeper
        effects(&mut d, &mut a, &Block::with("x", &[(0x2a, &[0x6c])]));
        assert_eq!((d.fouler, d.fouled), (41, 40));
    }

    /// The red card sends the man in the eleven off and lifts his
    /// side's mood by a twentieth.
    #[test]
    fn the_red_card_sends_the_man_off() {
        let mut m = Match::default();
        m.sides[1].men = 11;
        m.sides[1].morale = -40;
        send_off(&mut m, 1, 9, &[1, 9], 10);
        send_off(&mut m, 0, 9, &[1, 2], 10);
        assert_eq!((m.sides[1].men, m.sides[1].straight_reds, m.sides[1].morale), (10, 1, -38));
        assert_eq!(m.sides[1].sent_off[0], 9);
        assert_eq!(m.sides[0].straight_reds, 0);
    }
}
