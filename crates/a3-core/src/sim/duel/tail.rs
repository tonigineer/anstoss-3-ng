//! The pass's tail (`FUN_0073ae43` from 0x73d5dc, once its steps end)
//! and the duel's end. The live view's messages (`FUN_0065c3fd`: 0xb9,
//! 0xc4) are display. The hurt men's lines ("Der Spieler … hat sich
//! verletzt.", the diagnosis, the weeks out: 0x113a..0x113c, 0x102e,
//! 0x102f) go onto the pass's text behind its post, and the next pass's
//! head clears it before anything posts it again: no page shows them. What the
//! tail books is the hurt men's injuries and their going off; the marks
//! their clubs took pass on to the match-day state (`FUN_00413115`) but
//! in the network game (`FUN_006c0e76`).

use super::effects::in_squad;
use super::steps::Attack;
use super::{standing, told, Duel};
use crate::random::Random;
use crate::records::Records;
use crate::sim::{duel_injury_kind, hurt_off, twin_names, Match};

/// The pass's tail: its text posted ([`told::post_text`]) — not in
/// full, its cards behind it ([`told::notices`]); each man hurt (+0x3d0, his id at +0x3d4 and the
/// cause at +0x3da) draws his injury's kind ([`duel_injury_kind`]) and
/// goes off ([`hurt_off`]) — the attacker's man if the attacker's squad
/// holds him (`FUN_006968c4`), else the defender's —, booked on the
/// attacker's side either way, as the original's branch on +0x31c
/// does; the goal's line the pass kept posted ([`told::post_goal`]). The
/// marks they leave their clubs pass on after the tail ([`super::duel`]),
/// and the live display's names (`FUN_0070c1a9`) wait for the duel's
/// end.
pub(super) fn tail(d: &mut Duel, a: &mut Attack, random: &mut Random) {
    boxes(d, a, random);
    if !told::post_text(d, a) {
        told::notices(d, a);
    }
    let attacker = usize::from(!d.first);
    for (id, cause) in d.hurt.clone() {
        let club = if in_squad(a.team, id) { attacker } else { 1 - attacker };
        let kind = duel_injury_kind(cause, random);
        d.injuries.push((id, kind));
        if let Some(records) = a.records {
            hurt_off(a.m, attacker, club, id, kind, a.clock.minute, records);
        }
    }
    told::post_goal(d, a);
}

/// The throws of a hundred the boxes' messages draw while the walk
/// waits for them: before a goal's box (0xb9, `FUN_00590f69`) the chance
/// box shows under 0x50, its line's kind by a second throw
/// ([`GOAL_KINDS`]); the no-goal box (0xc4, `FUN_0058f9c9` into
/// `CTorboxKeinTor::FUN_00590c06`) says 0xe65 under 0x14.
const BOX_ODDS: u32 = 100;
const CHANCE_SHOWN: u32 = 0x50;
const GOAL_KINDS: [u32; 3] = [0x32, 0x50, 0x5f];
const SAID: u32 = 0x14;

/// The pass's end posting its chance to the boxes (`FUN_0065c3fd` at
/// 0x73d5dc, before the pass's text), the chance cleared behind it
/// (`FUN_007cff4b` on 0xb62160): a goal's 0xb9, any other's 0xc4. The
/// goal's own box goes by its post ([`crate::live::LiveMatch::goal_boxes`]);
/// a penalty's (`FUN_0065c545`, `FUN_0065c662`) waits.
pub(super) fn boxes(d: &mut Duel, a: &Attack, random: &mut Random) {
    let Some(mut c) = d.chance.take() else { return };
    if c.goal {
        if random.below(BOX_ODDS) >= CHANCE_SHOWN {
            return;
        }
        let throw = random.below(BOX_ODDS);
        c.kind = GOAL_KINDS.iter().position(|&k| throw < k).unwrap_or(GOAL_KINDS.len()) as u8;
    } else {
        c.said = random.below(BOX_ODDS) < SAID;
    }
    crate::live::chance_box(a.m, crate::sim::shown_at(&a.clock), c);
}

/// The duel's end (`FUN_0070c334`, the first side's club first): both
/// sides' places whose man's surname an earlier man of the eleven
/// carries, the places their men left standing empty; the live
/// display's names, bits and grades (0x1bdd80c on) follow
/// ([`crate::sim::show_line_up`]).
pub(super) fn names(m: &mut Match, records: Option<&Records>) {
    let Some(records) = records else { return };
    for which in 0..2 {
        let Some(team) = records.team(m.ids[which * 2], m.ids[which * 2 + 1]) else { continue };
        let eleven = standing(m, which, team.lineup());
        m.sides[which].twin_names = twin_names(records, &eleven);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A man hurt by a duel's cause draws his kind among those of the
    /// cause by their weights; the tail books the kinds and leaves the
    /// marks to pass on, and a cause no kind has draws nothing.
    #[test]
    fn the_hurt_men_draw_their_injuries() {
        // cause 1: the kinds 0x26..0x2d, weights 2, 4, 3, 4, 1, 1, 3, 4
        let kinds: Vec<u8> = (0..400).map(|s| duel_injury_kind(1, &mut Random::new(s))).collect();
        assert!(kinds.iter().all(|k| (0x26..=0x2d).contains(k)));
        let count = |k: u8| kinds.iter().filter(|&&x| x == k).count();
        assert!(count(0x2a) < count(0x27) && count(0x2b) < count(0x2d));
        crate::random::record(true);
        assert_eq!(duel_injury_kind(5, &mut Random::new(1)), 0);
        assert!(crate::random::recorded().is_empty());
        crate::random::record(false);
        let mut m = Match { cards: [0x81, 0], ..Match::default() };
        let mut d = Duel { first: true, hurt: vec![(7, 1), (8, 5)], ..Duel::default() };
        let mut a = Attack { m: &mut m, clock: Default::default(), team: None, foe: None, records: None, data: None, texts: None, special: 0 };
        tail(&mut d, &mut a, &mut Random::new(3));
        assert_eq!(d.injuries.len(), 2);
        assert!((0x26..=0x2d).contains(&d.injuries[0].1) && d.injuries[0].0 == 7);
        assert_eq!(d.injuries[1], (8, 0));
        assert_eq!(m.cards, [0x81, 0]);
    }

    /// A man going off closes his grade toward three by the minutes he
    /// stood, held to one to six in halves, marked closed and, past
    /// twenty minutes, stood; a man the ledger lacks is left be.
    #[test]
    fn a_man_going_off_closes_his_grade() {
        let mut side = crate::sim::Side::default();
        side.entries[..3].copy_from_slice(&[4, 5, 6]);
        side.grades[..3].copy_from_slice(&[0x23, 0x3c, 0x8c]);
        crate::sim::close_grade(&mut side, 4, 50);
        crate::sim::close_grade(&mut side, 5, 10);
        crate::sim::close_grade(&mut side, 6, 0);
        crate::sim::close_grade(&mut side, 7, 30);
        assert_eq!(side.grades[..4], [0xe3, 0x7c, 0x4a, 0]);
    }
}
