//! The rows of jobs at risk that the week's look and sackings put beside
//! the ticker of jobs ([`crate::cycle::dialogs::JOBS_AT_RISK`], dialog 77
//! `CGefaehrdeteJobs`): the staff whose posts the look found endangered
//! (the list at `DAT_00a2e948`, added by `FUN_005df411` and `FUN_005df335`
//! and zeroed by `FUN_007580f0` behind the dialog's post `FUN_004aa8df`)
//! and the managers the sackings dismissed (the list at `DAT_00a2e440`,
//! `FUN_005df644` and `FUN_005df566`). A row is the list's seven shorts
//! without its count: who it names — a person by id, or a human manager
//! by his number negated (`FUN_006a537d`) —, his two figures (for a
//! person his competence at +0x24 and his danger at +0x25 out of the
//! buffer `FUN_006317c6` copies, for a human manager the standing his
//! level and his flags make, `FUN_006a61e5`, twice), what the post is
//! (1 the trainer, 2 the manager, 3 his two posts), the club by its
//! country and number (club +0x103, +0x104) and its place in the table
//! (club +0x109). The dialog opens where one of the three lists stands
//! full (`FUN_004aa8df`) and a human manager stands without a club
//! (`FUN_007575c5`) or the "Übersicht" option (byte 3 of the options,
//! `DAT_00b5d13f`) is on.

use crate::career::JobNote;
use crate::records::{Manager, Records};

/// One row of the two lists (`FUN_004aae97` reads it back).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JobRisk {
    /// The person's id, or the human's number negated.
    pub id: i16,
    /// His competence, or the standing of the manager's level.
    pub first: i16,
    /// His job's danger, or the same standing again.
    pub second: i16,
    /// The post: 1 the trainer, 2 the manager, 3 both, 4 the boss.
    pub kind: i16,
    /// The club: its country and its number there.
    pub club: (u8, u16),
    /// Its place in the table (club +0x109).
    pub place: u8,
}

/// The most rows the dismissed list holds (`FUN_005df566`'s 0x14).
pub const DISMISSED_MOST: usize = 0x14;
/// The most rows the endangered list holds (`FUN_005df411`'s 0x32).
pub const ENDANGERED_MOST: usize = 0x32;

/// The three lists the dialog reads, as its post copied them.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct JobsReport {
    pub endangered: Vec<JobRisk>,
    pub dismissed: Vec<JobRisk>,
    pub ticker: Vec<JobNote>,
}

/// A person's row (`FUN_005df644`, `FUN_005df411`): his id, his
/// competence and his danger out of `FUN_006317c6`'s buffer, the post.
pub fn add_person(list: &mut Vec<JobRisk>, most: usize, id: u16, competence: u8, danger: u8, kind: i16, club: (u8, u16), place: u8) {
    if list.len() >= most {
        return;
    }
    list.push(JobRisk { id: id as i16, first: i16::from(competence), second: i16::from(danger), kind, club, place });
}

/// A human manager's row (`FUN_005df566`, `FUN_005df335`): his number
/// negated (his record's +0x1a), his level's standing twice, the post.
pub fn add_manager(list: &mut Vec<JobRisk>, most: usize, manager: &Manager, kind: i16, club: (u8, u16), place: u8) {
    if list.len() >= most {
        return;
    }
    let standing = job_level(manager);
    list.push(JobRisk { id: -(manager.human() as i16), first: standing, second: standing, kind, club, place });
}

/// The standing a manager's level and his flags make (`FUN_006a61e5`):
/// below twelve the flags of his record at +0x17d9 move it — abroad and
/// at the national team up two, a licence and a youth up one, the
/// ultimatum and a row of sackings up three, ill down one —, held at
/// twelve there and at fifteen everywhere, never below nought.
pub fn job_level(m: &Manager) -> i16 {
    let flags = m.get::<u8>(0x17d9);
    let mut standing = i16::from(m.level());
    if standing < 12 {
        if flags & 0x40 != 0 {
            standing += 1;
        }
        if flags & 0x80 != 0 {
            standing += 2;
        }
        if flags & 0x20 != 0 {
            standing += 2;
        }
        if flags & 0x10 != 0 {
            standing += 1;
        }
        if flags & 8 != 0 {
            standing += 3;
        }
        if flags & 4 != 0 {
            standing += 3;
        }
        if flags & 2 != 0 {
            standing -= 1;
        }
        if standing > 12 {
            standing = 12;
        }
    } else if flags & 2 != 0 {
        standing -= 1;
    }
    if standing >= 16 {
        15
    } else {
        standing.max(0)
    }
}

/// Byte 3 of the game options: "Übersicht gefährdete Jobs" on shows the
/// dialog whatever the managers' clubs (`FUN_004aa8df`'s `DAT_00b5d13f`).
pub const OPTIONS_AT: usize = 3;
/// The option's on value (`'\t'`).
pub const OPTION_ON: u8 = 9;

/// Whether the dialog may open at all (`FUN_004aa8df`'s second guard): a
/// human manager without a club (`FUN_007575c5` walks the humans and
/// looks at their record's country at +0x1e), or the option.
pub fn worth_telling(records: &Records) -> bool {
    let clubless = records.humans().any(|m| m.country() == 0);
    clubless || records.globals.game_options().get(OPTIONS_AT).copied().unwrap_or(0) == OPTION_ON
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flags_move_a_level_under_twelve() {
        let mut m = Manager::new(&vec![0; Manager::SIZE]).unwrap();
        m.set_level(10);
        assert_eq!(job_level(&m), 10);
        m.put::<u8>(0x17d9, 0x40 | 0x80 | 0x20 | 0x10 | 8 | 4 | 2);
        assert_eq!(job_level(&m), 12);
        m.put::<u8>(0x17d9, 2);
        assert_eq!(job_level(&m), 9);
        m.set_level(12);
        m.put::<u8>(0x17d9, 0);
        assert_eq!(job_level(&m), 12);
        m.put::<u8>(0x17d9, 2);
        assert_eq!(job_level(&m), 11);
        m.set_level(16);
        assert_eq!(job_level(&m), 15);
        m.set_level(0);
        m.put::<u8>(0x17d9, 2);
        assert_eq!(job_level(&m), 0);
    }
}
