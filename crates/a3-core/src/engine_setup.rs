//! The 3D engine's set-up of a watched match, `CMyStartDialog::FUN_006e5c06`,
//! reached from `FUN_006f3884` through `FUN_006eadff` and `FUN_006e87ee`
//! once the row has walked without the marked matches. The engine itself
//! stays unported; only the set-up's roll and its picks of texts are
//! kept, so that the match's minutes and everything after draw where the
//! original's do.

use crate::random::Random;

/// The roll is out of a hundred, against a limit from `DAT_00833d18`
/// indexed by a byte of the engine's match record (+0x28) not yet
/// decoded. Only four of the table's entries are above nought, and none
/// reaches 94, the campaign's day-49 roll.
const ROLL: u32 = 100;
/// The engine's commentary, ten of the club's forty texts
/// (`DAT_00ae5d0c[club] * 40`, through `FUN_00696134`). Only the engine
/// shows them, so the picks matter here for their draws alone.
const TEXTS: usize = 40;
const PICKED: usize = 10;

/// The set-up's draws: the 100-roll that, under its limit, sets the
/// engine's flag +0xfe (straight on a first-league home club, else when a
/// draw below its level's `+0x105 * 2 + 1` comes up nought), then the ten
/// texts drawn apart (`FUN_00675698(10, 40)`). The limit's index is
/// undecoded, so the roll is taken as never under it and the level's draw
/// never follows; the texts' other branches (`FUN_006782e4` against the
/// two names at 0x8909e4 and 0x8909b8, and the pool from +0x530) are left
/// for the day a trace takes them. Returns the texts picked.
pub fn set_up(random: &mut Random) -> Vec<usize> {
    random.below(ROLL);
    crate::cup_draw::choose(PICKED, TEXTS, random)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_set_up_rolls_a_hundred_then_picks_ten_texts_apart() {
        let mut ours = Random::new(49);
        let picked = set_up(&mut ours);
        let mut theirs = Random::new(49);
        theirs.below(100);
        assert_eq!(picked, crate::cup_draw::choose(10, 40, &mut theirs));
        assert_eq!(ours.below(1000), theirs.below(1000), "both stand at the same draw");
        let mut sorted = picked.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 10);
        assert!(picked.iter().all(|&t| t < 40));
    }
}
