//! The goal a chosen text block books (`FUN_0073ae43` from 0x73cbc3,
//! after the step's turn): a block of the flag 0x40 is a goal, of 0x80 an
//! own goal (`FUN_00740490`, `FUN_00740470` on the copy at +0x324). The
//! side that scores is the attacker's, the defender's once the ball went
//! the other way (+0x3a8). Its man is the latest who had the ball of the
//! scoring side for a goal (+0x404, +0x40a once countered), of the other
//! for an own goal, the man on the ball (`FUN_0073a984`) when none did.
//! A goal shifts the beaten keeper's grade (`FUN_00657ef8`, the club's
//! +0xa9a) half a grade worse. A man of the scoring club's squad
//! (`FUN_006968c4`) scores ([`scored`], `FUN_00659311`), a grade better;
//! any other the ball went in off books an own goal ([`own_goal`],
//! `FUN_006590c8`). The goal's line waits at +0x155a for the pass's end,
//! behind its text, to go to the commentary ([`crate::live::Post::Goal`],
//! `FUN_00738ef9`; an own goal's [`crate::live::Post::OwnGoal`],
//! `FUN_0073944d`); the pass's text takes the goal's "}" first
//! ([`told::goal_mark`]). The live view's goal
//! (`FUN_0065c446`), the post-goal talk (`FUN_0065e118`), the network
//! game's message (`FUN_006fc9dc`), the crowd's shout (`FUN_0069e224`,
//! `FUN_0069e2b9`, `FUN_004fc297`) and the clubs' goal counters
//! (`FUN_00714e27`, `FUN_007410ca`'s club half) draw nothing and wait.

use a3_files::textmodus::Block;

use super::steps::Attack;
use super::{told, Duel};
use crate::random::Random;
use crate::live::Post;
use crate::sim::{book_event, book_goal, book_in, list_goal, score, shift_grades, shown_at, Match, LEDGER_OWN};

/// The flags of a goal and an own goal (the block's +0x78).
const GOAL: u32 = 0x40;
const OWN: u32 = 0x80;
/// What the goal takes off the beaten keeper's grade and gives the
/// scorer, in tenths (`FUN_00657ef8`'s -5 and 10).
const BEATEN: i16 = -5;
const SCORER: i16 = 10;
/// The kind `FUN_00659311` books as an own goal; the duel hands its pace
/// (+0x422) as the goal's kind.
const OWN_KIND: i16 = 5;
/// The month's goal (`FUN_007415b1`): a goal of a club of a country the
/// game plays, from the second month on, by a throw of a hundred under
/// ten.
const MONTH_ODDS: (u32, u32) = (100, 10);
const FIRST_MONTH: u16 = 1;

/// Whether the chosen block `b` books a goal.
pub(super) fn books(b: &Block) -> bool {
    b.flags() & (GOAL | OWN) != 0
}

/// The goal the chosen block `b` books, a block of the flag 0x40 or 0x80
/// ([`books`]).
pub(super) fn book(d: &mut Duel, a: &mut Attack, b: &Block, random: &mut Random) {
    told::goal_mark(d, a.m.goals);
    let own = b.flags() & OWN != 0;
    let us = usize::from(!d.first);
    let scoring = if d.countered { 1 - us } else { us };
    let (scorers, others) = if d.countered { (d.others, d.carriers) } else { (d.carriers, d.others) };
    let mut man = if own { others[0] } else { scorers[0] };
    if man == 0 {
        man = d.holder;
    }
    let (club, beaten) = if d.countered { (a.foe, a.team) } else { (a.team, a.foe) };
    if !own {
        shift_grades(a.m, beaten.map_or(0, |t| t.lineup()[0]), BEATEN);
    }
    if !club.is_some_and(|t| t.players().contains(&man)) {
        own_goal(a.m, scoring, man);
        if man != 0 {
            let post = Post::OwnGoal { score: a.m.goals, man, minute: a.clock.minute };
            d.goal_line = Some((shown_at(&a.clock), post));
        }
        return;
    }
    shift_grades(a.m, man, SCORER);
    // FUN_0073a9ae: the scoring side's carrier before the scorer, +0x406
    scored(a.m, scoring, man, d.carriers[1], d.pace);
    let count = count(a.m, a.records, scoring, man);
    let post = Post::Goal { score: a.m.goals, scorer: man, minute: a.clock.minute, count, assist: d.carriers[1] };
    d.goal_line = Some((shown_at(&a.clock), post));
    // FUN_0065c446: the goal fills the boxes' chance, a goal's.
    if a.clock.boxed && a.m.nat_bits != 0 {
        let sides = crate::live::Walked::of_sides(a.m);
        d.chance = Some(crate::live::ChanceBox { sides, named: scoring, man, assist: d.carriers[1], goal: true, ..Default::default() });
    }
    if d.goal {
        let month = a.records.map_or(0, |r| r.globals.date()[1]);
        let played = club.zip(a.records).is_some_and(|(t, r)| r.globals.played(i16::from(t.country())));
        if played && month > FIRST_MONTH && random.below(MONTH_ODDS.0) < MONTH_ODDS.1 {
            d.month_goal = Some((man, a.m.goals));
        }
    }
}

/// The scorer's goals this season in the match's competition, this one
/// counted (`FUN_00738ef9` reading the live man's +0x3e, +0x3f or +0x40
/// by `FUN_00657d5a`): the record's league, cup or European goals and
/// those the match booked him so far; none for the day's own list or a
/// competition of another kind.
fn count(m: &Match, records: Option<&crate::records::Records>, scoring: usize, man: u16) -> Option<u8> {
    if m.exhibition {
        return None;
    }
    let k = match m.kind & 0x7f00_0000 {
        0 => 0,
        0x4000_0000 => 1,
        0x5000_0000 => 2,
        _ => return None,
    };
    let before = records.and_then(|r| r.player(man)).map_or(0, |p| p.goals()[k]);
    let booked = m.sides[scoring].goal_book.iter().filter(|g| g.0 == man).count() as u8;
    Some(before.wrapping_add(booked))
}

/// The goal the man `man` of the side `scoring` scores
/// (`FUN_00659311`), the man `assist` laying it on, of the `kind` the
/// duel's pace names: the man's goal (`FUN_00740aad`) and his assist's
/// (`FUN_00740dc4`) wait in the side's lists, and the side scores
/// (`FUN_007410ca`, `FUN_007411ea`). The kind of an own goal books it as
/// [`own_goal`] does.
fn scored(m: &mut Match, scoring: usize, man: u16, assist: u16, kind: i16) {
    if kind == OWN_KIND {
        own_goal(m, scoring, man);
        return;
    }
    book_goal(m, scoring, man, kind);
    if assist != 0 {
        book_in(&mut m.sides[scoring].assist_book, assist);
    }
    score(m, scoring);
    list_goal(m, scoring, man, assist, kind);
}

/// The own goal off the man `man` for the side `scoring`
/// (`FUN_006590c8`), nothing without a man: his ledger's own goal and
/// his own goals' byte (`FUN_00740d68`), the side's goal, and the other
/// side's own goals (+0x49).
fn own_goal(m: &mut Match, scoring: usize, man: u16) {
    if man == 0 {
        return;
    }
    book_event(m, man, LEDGER_OWN);
    book_in(&mut m.sides[1 - scoring].own_book, man);
    score(m, scoring);
    list_goal(m, scoring, man, 0, -1);
    let side = &mut m.sides[1 - scoring];
    side.own_goals = side.own_goals.wrapping_add(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(flags: u32) -> Block {
        Block::with("x", &[(0x78, &flags.to_le_bytes())])
    }

    fn attack(m: &mut Match) -> Attack<'_> {
        Attack { m, clock: Default::default(), team: None, foe: None, records: None, data: None, texts: None, special: 0 }
    }

    /// Without the clubs' squads the man the ball went in off is no
    /// scorer: the goal books an own goal for the scoring side — the
    /// defender's once countered — off the latest of the others who had
    /// the ball, or the man on it; without a man nothing.
    #[test]
    fn the_goal_books_the_man_who_had_the_ball() {
        let mut m = Match::default();
        m.sides[0].entries[3] = 7;
        let mut d = Duel { first: true, carriers: [7, 4, 0], others: [9, 0, 0], ..Duel::default() };
        book(&mut d, &mut attack(&mut m), &block(GOAL), &mut Random::new(1));
        assert_eq!(m.goals, [1, 0]);
        assert_eq!((m.sides[0].ledger[3], m.sides[1].own_book[0], m.sides[1].own_goals), (LEDGER_OWN, 7, 1));
        let mut d = Duel { first: true, countered: true, holder: 5, ..Duel::default() };
        book(&mut d, &mut attack(&mut m), &block(OWN), &mut Random::new(1));
        assert_eq!((m.goals, m.sides[0].own_book[0], m.sides[0].own_goals), ([1, 1], 5, 1));
        let mut d = Duel { first: false, ..Duel::default() };
        book(&mut d, &mut attack(&mut m), &block(GOAL), &mut Random::new(1));
        assert_eq!(m.goals, [1, 1]);
    }

    /// The scorer's goal waits in his side's list under the pace's kind
    /// with his assist; the pace of an own goal books one.
    #[test]
    fn the_scorer_books_his_goal_and_assist() {
        let mut m = Match::default();
        scored(&mut m, 1, 8, 6, 2);
        assert_eq!((m.goals, m.sides[1].goal_book[0], m.sides[1].assist_book[0]), ([0, 1], (8, 2), 6));
        scored(&mut m, 1, 3, 0, OWN_KIND);
        assert_eq!((m.goals, m.sides[0].own_book[0], m.sides[1].goal_book[1]), ([0, 2], 3, (0, 0)));
    }
}
