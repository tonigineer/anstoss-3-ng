//! The humans judged on their standing, once a week (`FUN_00752812`, from
//! `FUN_006da3a9`'s block on the even half weeks and its state 0xb).
//!
//! A human last judged more than eight half weeks ago keeps his standing
//! of the moment (`FUN_006a6327`) and loses one thing first: two slips of
//! the first pair, one of it with two of the second, three of the second,
//! or one of the four slip bits (codes 1 to 7, a level down). Else, once
//! his club has played eleven matchdays and he has been there five months
//! (or he has no club), the level's bonus bits (+0x19c9, the object's
//! +0x17d9) follow his club's place against its goal (`FUN_00775fd7`):
//! three places short of it sets bit 2 (code 8); a place over it no more,
//! or the fourth place lost, takes 0x80 (code 9) and 0x40 (code 10). The
//! marks behind 0x20, 0x10, 8 and 4 gone take those bits (codes 11 to
//! 14). Only one thing changes per judging. A human that lost nothing
//! may gain: bit 2 goes once his club stands no more than two places
//! short, 0x80 comes at six places over the goal and 0x40 at one, and
//! the marks set their bits. A standing changed by it dates the judging
//! and goes into his level's history (`FUN_006a60aa`).
//!
//! The news of a standing the gain half raised goes out as event 0x106
//! (`auStack_14[]`), and [`week`] returns those men so the cycle can ask
//! for their dialog ([`crate::skills_raised`]).
//!
//! Not built: the level's tasks that raise him a level (the switch on
//! his level behind `FUN_00775fa0`, `FUN_0075469f`, `FUN_007546fe`), the
//! news of a standing lost (`FUN_00650669` with 0x107 and the reason in
//! `DAT_00a321f4`), and the career report `FUN_004f5ff9` wraps around
//! both events.

use crate::records::{Manager, Records};

/// His standing as the judging found it (`FUN_006a6327`, record +0x24).
const STANDING_AT: usize = 0x24;
/// The half week and the season of his last judging that changed his
/// standing (the object's +0xb6, +0xb8).
const JUDGED_HALF_WEEK_AT: usize = 0x1ec;
const JUDGED_SEASON_AT: usize = 0x1ee;
/// He is judged again once these half weeks have passed since.
const JUDGED_EVERY: i32 = 8;
/// The four slip bits (the object's +0x17ca) and the two pairs of slip
/// counts behind them (+0x17cb … +0x17ce).
const SLIPS_AT: usize = 0x19ba;
const SLIP_COUNTS_AT: usize = 0x19bb;
/// The marks behind the bits 0x20, 0x10 and 8 (the object's +0x17d0,
/// +0x17d2, +0x17d4, each `& 3`: `FUN_006a67ae`, `FUN_006a67c3`,
/// `FUN_006a67d8`) and behind 4 (+0x17d8 `& 7`, `FUN_006a67ed`).
const MARKS_AT: [usize; 3] = [0x19c0, 0x19c2, 0x19c4];
const LAST_MARK_AT: usize = 0x19c8;
/// The level's bonus bits (the object's +0x17d9), one byte.
const BITS_AT: usize = 0x19c9;
/// His level's history: a count and up to thirty points of six bytes,
/// day, month, the year's low byte as a word and the standing.
const HISTORY_COUNT_AT: usize = 0x230;
const HISTORY_AT: usize = 0x232;
const HISTORY_POINTS: i16 = 30;
const HISTORY_POINT: usize = 6;
/// The matchdays his club's league must have played past this, and the
/// months he must have been at the club, before his club's place counts.
const MATCHDAYS_PAST: usize = 10;
const MONTHS_TO_LOSE: i32 = 5;
const MONTHS_TO_GAIN: i32 = 2;
/// The highest level.
const TOP_LEVEL: u8 = 15;

/// What one judging changed: nothing, a level down, or a bit alone
/// (`local_8a2`, `local_8a6`).
const LEVEL: u8 = 1;
const BIT: u8 = 2;

/// Judges every human in order whose last judging lies more than eight
/// half weeks back (`FUN_00752812`). Nothing is drawn.  Returns the
/// record slots of the men whose standing the gain half raised — the
/// original's `auStack_14[]`, each told as event 0x106, where the start
/// dialog opens his abilities dialog for the points it left him
/// ([`crate::skills_raised`]).
pub fn week(records: &mut Records, data: &crate::data::Data) -> Vec<usize> {
    let now = i32::from(records.globals.half_weeks()) + i32::from(records.globals.seasons()) * 100;
    let mut raised = Vec::new();
    let order = records.globals.order();
    let humans = usize::from(records.globals.humans()).min(order.len());
    for &human in &order[..humans] {
        let Some(slot) = usize::try_from(human - 1).ok() else { continue };
        let Some(m) = records.managers.get(slot) else { continue };
        let judged = i32::from(m.get::<i16>(JUDGED_HALF_WEEK_AT)) + i32::from(m.get::<i16>(JUDGED_SEASON_AT)) * 100;
        if judged + JUDGED_EVERY >= now {
            continue;
        }
        // His club's matchdays (`FUN_00692744`), its place against its
        // goal (`FUN_00775fd7`) and its table place (club +0x109).
        let club = m.country() != 0;
        let (matchdays, verdict, place) = match records.team(m.country(), m.team()).filter(|_| club) {
            Some(team) => (
                crate::league::matchdays(records, team),
                crate::season::club_verdict(records, &data.rules, team),
                i32::from(team.table_place()),
            ),
            None => (0, 0, 0),
        };
        // His months at the club (`FUN_006a5ae5` → `FUN_006758f3`).
        let [_, month, year] = records.globals.date();
        let months = (i32::from(year) - i32::from(m.signed_year())) * 12 + i32::from(month)
            - i32::from(m.signed_month())
            + 1;
        let date = records.globals.date();
        let Some(m) = records.managers.get_mut(slot) else { continue };
        if judge(
            m,
            Judged { club, matchdays, verdict, place, months, now: (records.globals.half_weeks(), records.globals.seasons()), date },
        ) {
            raised.push(slot);
        }
    }
    raised
}

/// What the judging reads of a human's club and of the day.
#[derive(Clone, Copy)]
struct Judged {
    club: bool,
    matchdays: usize,
    verdict: i32,
    place: i32,
    months: i32,
    now: (u16, u16),
    date: [u16; 3],
}

/// One man's judging, as `FUN_00752812`'s body per human.  Whether the
/// standing changed by the gain half — the one half whose news is event
/// 0x106 (`auStack_14[]`); the loss half's stands in `auStack_88c[]`.
fn judge(m: &mut Manager, j: Judged) -> bool {
    let before = m.standing();
    m.put::<u8>(STANDING_AT, before as u8);
    let mut slips = m.get::<u8>(SLIPS_AT);
    let mut counts = m.get::<[u8; 4]>(SLIP_COUNTS_AT);
    let first = u32::from(counts[0]) + u32::from(counts[1]);
    let second = u32::from(counts[2]) + u32::from(counts[3]);
    let mut lost = LEVEL;
    if first >= 2 {
        if counts[0] != 0 {
            counts[0] = 0;
        } else if counts[1] != 0 {
            counts[1] = 0;
        }
    } else if first != 0 && second >= 2 {
        // The original clears the second pair's last count twice and
        // keeps its first.
        counts[0] = 0;
        counts[1] = 0;
        counts[3] = 0;
    } else if second >= 3 {
        counts[2] = 0;
        counts[3] = 0;
    } else if let Some(bit) = [1u8, 2, 4, 8].into_iter().find(|&b| slips & b != 0) {
        slips &= !bit;
    } else {
        lost = 0;
    }
    m.put(SLIPS_AT, slips);
    m.put(SLIP_COUNTS_AT, counts);
    let mut bits = m.get::<u8>(BITS_AT);
    if (j.matchdays > MATCHDAYS_PAST && j.months >= MONTHS_TO_LOSE) || !j.club {
        if j.verdict < -2 && bits & 2 == 0 && lost == 0 {
            lost = BIT;
            bits |= 2;
        }
        if bits & 0x80 != 0 && ((j.verdict < 6 && j.place > 3) || !j.club) && lost == 0 {
            lost = BIT;
            bits &= !0x80;
        }
        if bits & 0x40 != 0 && ((j.verdict < 1 && j.place > 3) || !j.club) && lost == 0 {
            lost = BIT;
            bits &= !0x40;
        }
    }
    let marks = [
        m.get::<u16>(MARKS_AT[0]) & 3 != 0,
        m.get::<u16>(MARKS_AT[1]) & 3 != 0,
        m.get::<u16>(MARKS_AT[2]) & 3 != 0,
        m.get::<u8>(LAST_MARK_AT) & 7 != 0,
    ];
    for (bit, marked) in [0x20u8, 0x10, 8, 4].into_iter().zip(marks) {
        if bits & bit != 0 && !marked && lost == 0 {
            lost = BIT;
            bits &= !bit;
        }
    }
    let mut changed = lost;
    if lost == 0 {
        if !j.club {
            set_bits(m, bits);
            return false;
        }
        // The level's tasks (the switch on +0x23) are not built: they
        // would raise him a level here and leave the bits as they are.
        if j.matchdays > MATCHDAYS_PAST && j.months > MONTHS_TO_GAIN {
            if bits & 2 != 0 && j.verdict > -3 && changed == 0 {
                changed = BIT;
                bits &= !2;
            }
            if j.verdict > 5 && bits & 0x80 == 0 && changed == 0 {
                changed = BIT;
                bits = (bits | 0x80) & 0xbd;
            }
            if changed == 0 && j.verdict > 0 && bits & 0xc0 == 0 {
                changed = BIT;
                bits = (bits | 0x40) & 0xfe;
            }
        }
        for (bit, marked) in [0x20u8, 0x10, 8, 4].into_iter().zip(marks) {
            if marked && bits & bit == 0 && changed == 0 {
                bits |= bit;
                changed = BIT;
            }
        }
    } else if lost & LEVEL != 0 {
        // A level down costs a point of nerves (`FUN_006be884`).
        m.set_nerves((m.nerves() - 1).clamp(0, 100));
        m.set_level(m.level().saturating_sub(1));
    }
    set_bits(m, bits);
    let mut raised = false;
    if changed != 0 {
        let after = m.standing();
        if after != before {
            m.put::<u16>(JUDGED_HALF_WEEK_AT, j.now.0);
            m.put::<u16>(JUDGED_SEASON_AT, j.now.1);
            history(m, after as u8, j.date);
            // Only a standing the gain half (`lost == 0` there) raised
            // stands in `auStack_14[]`; the slips' and gone marks' goes
            // into `auStack_88c[]` for 0x107.
            raised = lost == 0;
        }
    }
    if m.level() > TOP_LEVEL {
        m.set_level(TOP_LEVEL);
    }
    raised
}

/// The bonus bits' byte, the record's word around it kept.
fn set_bits(m: &mut Manager, bits: u8) {
    m.put::<u8>(BITS_AT, bits);
}

/// A point of his level's history (`FUN_006a60aa`): past thirty the
/// oldest goes.
fn history(m: &mut Manager, standing: u8, [day, month, year]: [u16; 3]) {
    let mut count = m.get::<i16>(HISTORY_COUNT_AT);
    if count >= HISTORY_POINTS {
        let tail = (HISTORY_POINTS as usize - 1) * HISTORY_POINT;
        let points = HISTORY_AT + HISTORY_POINT;
        let kept: Vec<u8> = (0..tail).map(|k| m.get::<u8>(points + k)).collect();
        for (k, b) in kept.into_iter().enumerate() {
            m.put::<u8>(HISTORY_AT + k, b);
        }
        count = HISTORY_POINTS - 1;
    }
    let at = HISTORY_AT + usize::try_from(count).unwrap_or(0) * HISTORY_POINT;
    m.put::<u8>(at, day as u8);
    m.put::<u8>(at + 1, month as u8);
    m.put::<u16>(at + 2, year & 0xff);
    m.put::<u8>(at + 4, standing);
    m.put(HISTORY_COUNT_AT, count + 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn human() -> Manager {
        Manager::new(&vec![0; Manager::SIZE]).unwrap()
    }

    fn judged(verdict: i32) -> Judged {
        Judged { club: true, matchdays: 15, verdict, place: 12, months: 8, now: (34, 2), date: [17, 11, 2026] }
    }

    #[test]
    fn a_club_three_places_short_of_its_goal_sets_bit_two() {
        let mut m = human();
        m.set_level(9);
        assert_eq!(m.standing(), 9);
        judge(&mut m, judged(-3));
        assert_eq!(m.get::<u8>(BITS_AT), 2);
        assert_eq!(m.standing(), 8);
        assert_eq!(m.get::<u8>(STANDING_AT), 9);
        assert_eq!(m.get::<u16>(JUDGED_HALF_WEEK_AT), 34);
        assert_eq!(m.get::<i16>(HISTORY_COUNT_AT), 1);
        assert_eq!(m.get::<u8>(HISTORY_AT + 4), 8);
        // Two places short keeps it; a slip comes first and costs a level.
        judge(&mut m, judged(-2));
        assert_eq!(m.get::<u8>(BITS_AT), 0);
        let mut m = human();
        m.set_level(9);
        m.put::<u8>(SLIPS_AT, 4);
        judge(&mut m, judged(-3));
        assert_eq!((m.get::<u8>(BITS_AT), m.level(), m.get::<u8>(SLIPS_AT)), (0, 8, 0));
    }

    /// A man whose marks came back gains his bit in the gain half and is
    /// the one `judge` names for event 0x106; a man whose gone mark
    /// costs him a bit in the loss half is not named.
    #[test]
    fn only_the_gain_half_names_a_raised_man() {
        let mut m = human();
        m.set_level(3);
        m.put::<u16>(MARKS_AT[0], 1);
        assert!(judge(&mut m, judged(0)));
        assert_eq!((m.get::<u8>(BITS_AT), m.standing()), (0x20, 5));
        let mut m = human();
        m.set_level(3);
        m.put::<u8>(BITS_AT, 0x20);
        assert!(!judge(&mut m, judged(0)));
        assert_eq!((m.get::<u8>(BITS_AT), m.standing()), (0, 3));
    }
}
