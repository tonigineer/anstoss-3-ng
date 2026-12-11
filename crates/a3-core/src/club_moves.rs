//! What a competitive match moves in its clubs: their will to win (team
//! +0x95a), their mood (club +0x9e) and their respect (club +0x92).
//!
//! At the end of the walk (`FUN_006f0efd`) every match of the row books
//! its result on both clubs ([`result`], `FUN_00714236`) and then grades
//! its sides, each grading stepping its club's will a point nearer a
//! hundred ([`will_step`], the head of `FUN_006f86e1`). A national cup's
//! tie decided moves its winner and its loser once more ([`tie`],
//! `FUN_006ce00e`).

use crate::mood::MoodTables;
use crate::records::Records;

/// The will to win within ±200 (`FUN_0069efe8`).
const WILL_MOST: i32 = 200;
/// The mood and the respect within 0 and 200 (`FUN_007147ce`,
/// `FUN_00714849`).
const MOST: i32 = 200;
/// The will to win (`FUN_0069ee6d`, base and will) [`will_step`] draws a
/// club's towards.
const WILL_LEVEL: i16 = 100;
/// The club number of a national side.
const NATIONAL_SIDE: u16 = 200;

/// Whether the club's word carries 0xe000 — an amateur club's or a
/// national side's —, whose will `FUN_0069efe8` never moves.
fn fixed_will(records: &Records, (country, number): (u16, u16)) -> bool {
    number == NATIONAL_SIDE || crate::amateur_club::view_at(records, country, number).is_some()
}

/// The club's will to win moved (`FUN_0069efe8`), within ±200.
fn will(records: &mut Records, club: (u16, u16), by: i32) {
    if fixed_will(records, club) {
        return;
    }
    if let Some(t) = records.team_mut(club.0, club.1) {
        t.set_will_to_win((i32::from(t.will_to_win()) + by).clamp(-WILL_MOST, WILL_MOST) as i16);
    }
}

/// The club's mood moved within 0 and 200 (`FUN_007147ce`); a human's
/// club tells its squad (`FUN_00771701`, [`crate::interview::team_mood`]).
pub(crate) fn mood(records: &mut Records, tables: Option<&MoodTables>, club: (u16, u16), by: i32) {
    let Some(t) = records.team_mut(club.0, club.1) else { return };
    match tables {
        Some(tables) if t.humans() != [0, 0] => {
            crate::interview::team_mood(records, tables, (club.0 as u8, club.1 as i16), by);
        }
        _ => t.set_mood((i32::from(t.mood()) + by).clamp(0, MOST) as u8),
    }
}

/// The club's respect moved within 0 and 200 (`FUN_00714849`).
fn respect(records: &mut Records, club: (u16, u16), by: i32) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        t.set_respect((i32::from(t.respect()) + by).clamp(0, MOST) as i16);
    }
}

/// One move of will, mood and respect, in that order.
fn moves(records: &mut Records, tables: Option<&MoodTables>, club: (u16, u16), [w, m, r]: [i32; 3]) {
    will(records, club, w);
    mood(records, tables, club, m);
    respect(records, club, r);
}

/// A match's result on both clubs (`FUN_00714236`), by its goals (+0xe,
/// +0x10) and both clubs' strengths on the day (club +0xdf2, the
/// kick-off's [`crate::sim::Side::day`]): the winner's mood a point up
/// (`FUN_0071436c`), more and its will and respect with it against a
/// side stronger by more than four, and a win by more than four goals
/// over a side not more than six weaker lifts all three a point; the
/// loser (`FUN_0071440a`) to a side not ten stronger loses a point of
/// will and four of mood, by more than four goals another point and two.
/// A draw lifts the weaker side's mood and respect and lowers the
/// stronger's where they stand more than five apart.
pub(crate) fn result(records: &mut Records, tables: Option<&MoodTables>, m: &crate::sim::Match) {
    let (home, away) = ((m.ids[0], m.ids[1]), (m.ids[2], m.ids[3]));
    let (sh, sa) = (i32::from(m.sides[0].day[0]), i32::from(m.sides[1].day[0]));
    let d = i32::from(m.goals[0]) - i32::from(m.goals[1]);
    let won = |records: &mut Records, club: (u16, u16), (own, other): (i32, i32), by: i32| {
        mood(records, tables, club, 1);
        if own < other - 4 {
            moves(records, tables, club, [2, 2, 3]);
        }
        if by > 4 && own <= other + 6 {
            moves(records, tables, club, [1, 1, 1]);
        }
    };
    let lost = |records: &mut Records, club: (u16, u16), (own, other): (i32, i32), by: i32| {
        if other - 10 < own {
            will(records, club, -1);
            mood(records, tables, club, -4);
        }
        if by < -4 {
            will(records, club, -1);
            mood(records, tables, club, -2);
        }
    };
    if d > 0 {
        won(records, home, (sh, sa), d);
        lost(records, away, (sa, sh), -d);
    } else if d < 0 {
        lost(records, home, (sh, sa), d);
        won(records, away, (sa, sh), -d);
    } else if sa + 5 < sh {
        moves(records, tables, home, [0, -1, -1]);
        moves(records, tables, away, [0, 2, 2]);
    } else if sh < sa - 5 {
        moves(records, tables, home, [0, 1, 1]);
        moves(records, tables, away, [0, -1, -1]);
    }
}

/// The head of a side's grading (`FUN_006f86e1`): its club's will to win
/// (`FUN_0069ee6d`) a point nearer a hundred; an amateur club or a
/// national side wills 150 and moves nothing.
pub(crate) fn will_step(records: &mut Records, club: (u16, u16)) {
    if fixed_will(records, club) {
        return;
    }
    let Some(t) = records.team(club.0, club.1) else { return };
    match t.will().cmp(&WILL_LEVEL) {
        std::cmp::Ordering::Greater => will(records, club, -1),
        std::cmp::Ordering::Less => will(records, club, 1),
        std::cmp::Ordering::Equal => {}
    }
}

/// A national cup's tie won before the final (`FUN_0071448e`): will,
/// mood and respect two up; the tie's loser (`FUN_007144b9`) three of
/// will and of mood down and two of respect; the final's winner
/// (`FUN_00714463`) five of will down, two of mood and five of respect
/// up, its loser nothing.
pub(crate) const TIE_WON: [i32; 3] = [2, 2, 2];
pub(crate) const TIE_LOST: [i32; 3] = [-3, -3, -2];
pub(crate) const FINAL_WON: [i32; 3] = [-5, 2, 5];

/// A national cup's tie decided (`FUN_006ce00e`'s round): the move
/// [`TIE_WON`], [`TIE_LOST`] or [`FINAL_WON`] on the club.
pub(crate) fn tie(records: &mut Records, tables: Option<&MoodTables>, club: (u16, u16), by: [i32; 3]) {
    moves(records, tables, club, by);
}

#[cfg(test)]
mod tests {
    use super::*;
    use a3_files::an3::Save;

    fn records() -> Option<Records> {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR")?);
        let kept = dir.parent()?.join("saves-kept").join("A.an3");
        Some(Records::from_save(Save::read(&kept).ok()?).unwrap())
    }

    /// Two computer clubs of save A: a win over a much stronger side lifts
    /// the winner's will two and its mood three, the loser's will a point
    /// down and its mood four; the grading then steps both nearer a
    /// hundred, and a club at a hundred stays.
    #[test]
    #[ignore = "reads save A from the oracle's saves-kept beside $ANSTOSS3_DIR"]
    fn a_result_and_the_grading_move_the_clubs_will() {
        let Some(mut records) = records() else {
            eprintln!("no save A among the saves: ANSTOSS3_DIR is not set");
            return;
        };
        let (home, away) = ((63u16, 8u16), (63u16, 11u16));
        for (club, w) in [(home, 3i16), (away, 0)] {
            records.team_mut(club.0, club.1).unwrap().set_will_to_win(w);
        }
        let before = |r: &Records, c: (u16, u16)| {
            let t = r.team(c.0, c.1).unwrap();
            (t.will_to_win(), i32::from(t.mood()), t.respect())
        };
        let (h0, a0) = (before(&records, home), before(&records, away));
        let mut m = crate::sim::Match { ids: [home.0, home.1, away.0, away.1], goals: [1, 0], ..Default::default() };
        m.sides[0].day = [100, 0, 0, 0];
        m.sides[1].day = [110, 0, 0, 0];
        result(&mut records, None, &m);
        let (h1, a1) = (before(&records, home), before(&records, away));
        assert_eq!((h1.0, h1.1, h1.2), (h0.0 + 2, (h0.1 + 3).min(200), (h0.2 + 3).min(200)));
        assert_eq!((a1.0, a1.1, a1.2), (a0.0 - 1, (a0.1 - 4).max(0), a0.2));
        will_step(&mut records, home);
        will_step(&mut records, away);
        assert_eq!(before(&records, home).0, h1.0 - 1);
        assert_eq!(before(&records, away).0, a1.0 + 1);
        records.team_mut(away.0, away.1).unwrap().set_will_to_win(0);
        will_step(&mut records, away);
        assert_eq!(before(&records, away).0, 0);
    }
}
