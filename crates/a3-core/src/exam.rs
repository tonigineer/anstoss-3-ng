//! The trainer's and manager's further training (`FUN_004a5e9c`, from
//! `FUN_006da3a9`'s state 4 as the half weeks reach 0x3c, day 210, right
//! behind the betting shop's redraw): where the game's switch for it
//! stands (`DAT_00b5d154`), every human sits the exam of dialog 65
//! (`CFortbildungTrainerManager`) — the start dialog's message 0xd2
//! (`FUN_004a5fc7`) first draws each his six questions from
//! `texte/fort.saq`, two of each grade; with the switch off, every human
//! passes as he stands (+0x17cf one).

use crate::random::Random;
use crate::records::{MANAGERS, Records};

/// The half week of the exam (`DAT_00b5cbd2 == 0x3c`).
pub const HALF_WEEK: u16 = 0x3c;
/// The game's switch for the exam among the options (`DAT_00b5d154`,
/// one at a new game, `FUN_006c6290`; cleared by `FUN_00787d4c`'s start).
const SWITCH: usize = 0x18;
/// The grade of each of the six questions (`DAT_00881144`).
const GRADES: [usize; 6] = [0, 0, 1, 1, 2, 2];
/// The exam's verdict in the manager (the object's +0x17cf, the record's
/// +0x19bf): nought failed, 1 passed, 2 without a fault.
const VERDICT: usize = 0x19bf;
const PASSED: u8 = 1;

/// The questions each human sits, by his number (`DAT_00b5cb90`'s order).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exam {
    pub questions: Vec<(i16, [i16; 6])>,
}

/// The half week's exam. `counts` are the questions of each grade the
/// file holds, none where it is missing, and nobody sits it then.
pub fn half_week(records: &mut Records, counts: Option<[i32; 3]>, random: &mut Random) -> Option<Exam> {
    let order = records.globals.order();
    let humans = &order[..usize::from(records.globals.humans()).min(order.len())];
    if records.globals.game_options()[SWITCH] != 1 {
        for &human in humans {
            if let Some(m) = usize::try_from(human - 1).ok().and_then(|i| records.managers.get_mut(i)) {
                m.put::<u8>(VERDICT, PASSED);
            }
        }
        return None;
    }
    let counts = counts?;
    // The questions of every human, cleared before (`FUN_007cff4b` on
    // `DAT_008ec4b8`): six slots by his number, none twice among them all
    // — a nought still standing in a slot to come keeps the first question
    // out (`FUN_004a64f4`).
    let mut drawn = [[0i16; 6]; MANAGERS + 1];
    for &human in humans {
        let Some(at) = usize::try_from(human).ok().filter(|&h| h <= MANAGERS) else { continue };
        for (slot, &grade) in GRADES.iter().enumerate() {
            // `FUN_004a6479`: past the grades before it.
            let before: i32 = counts[..grade].iter().sum();
            let pick = loop {
                let pick = random.below(u32::try_from(counts[grade]).unwrap_or(0)) as i32 + before;
                let taken = humans
                    .iter()
                    .filter_map(|&h| drawn.get(usize::try_from(h).ok()?))
                    .any(|row| row.contains(&(pick as i16)));
                if !taken {
                    break pick;
                }
            };
            drawn[at][slot] = pick as i16;
        }
    }
    Some(Exam {
        questions: humans
            .iter()
            .filter_map(|&h| Some((h, *drawn.get(usize::try_from(h).ok()?)?)))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One human draws two questions of each grade, none twice and never
    /// the first; with the switch off he passes without one.
    #[test]
    fn a_human_draws_two_questions_of_each_grade() {
        let mut records = Records::blank();
        records.globals.set_humans(1);
        records.globals.set_order([1, -1, -1, -1]);
        let mut options = records.globals.game_options();
        options[SWITCH] = 1;
        records.globals.set_game_options(options);
        let mut random = Random::from_state(12345, 67890);
        let exam = half_week(&mut records, Some([3, 4, 2]), &mut random).unwrap();
        let [(human, picks)] = exam.questions[..] else { panic!("{exam:?}") };
        assert_eq!(human, 1);
        assert!(picks[..2].iter().all(|&q| (1..3).contains(&q)) && picks[0] != picks[1], "{picks:?}");
        assert!(picks[2..4].iter().all(|&q| (3..7).contains(&q)) && picks[2] != picks[3], "{picks:?}");
        assert!(picks[4..].iter().all(|&q| (7..9).contains(&q)) && picks[4] != picks[5], "{picks:?}");
        assert_eq!(half_week(&mut records, None, &mut random), None);

        options[SWITCH] = 0;
        records.globals.set_game_options(options);
        assert_eq!(half_week(&mut records, Some([3, 4, 2]), &mut random), None);
        assert_eq!(records.managers[0].get::<u8>(VERDICT), PASSED);
    }
}
