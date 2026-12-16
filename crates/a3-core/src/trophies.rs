//! The trophy hall's records (`CDatenTrophaeenhalle`, the object
//! `0xa6d348`: 0x80 bytes a kept club, by its team index), as dialog 370
//! (`CTrophaeenhalleDlg`, its fill `FUN_005abb59`) reads them: a club's
//! titles with up to five of their years, its games of the league, the cup
//! and the European cups, and the records the clubs of the countries played
//! hold. The titles are written where they are won ([`crate::honours`],
//! [`crate::promotion`], [`crate::europe_day`]).

use crate::records::Records;

pub const BLOCK: &str = "0xa6d348";
const CLUB: usize = 0x80;

/// Where a count stands in a club's record; the titles' years follow
/// their count, five words.
pub const CHAMPION: usize = 0;
pub const UP_FIRST: usize = 0xc;
pub const UP_SECOND: usize = 0xe;
pub const CUP: usize = 0x10;
/// The German league cup, the national supercup elsewhere.
pub const LEAGUE_CUP: usize = 0x1c;
/// The European cups taken part in, and the last season's year (+0x2a).
pub const EUROPEAN_ENTRIES: usize = 0x28;
pub const LAST_ENTRY: usize = 0x2a;
pub const UEFA_CUP: usize = 0x2c;
pub const CHAMPIONS_LEAGUE: usize = 0x44;
pub const SUPERCUP: usize = 0x50;
pub const CLUB_WORLD_CUP: usize = 0x5c;
/// Won, drawn and lost, three words each.
pub const LEAGUE_GAMES: usize = 0x68;
pub const CUP_GAMES: usize = 0x6e;
pub const EUROPEAN_GAMES: usize = 0x74;
pub const LEAGUE_POINTS: usize = 0x7a;
/// Goals scored and conceded.
pub const LEAGUE_GOALS: usize = 0x7c;

/// The national records, held among the clubs of the hall's own country,
/// and the European ones, among those of every country played.
pub const NATIONAL_RECORDS: [usize; 5] = [CHAMPION, UP_FIRST, UP_SECOND, CUP, LEAGUE_CUP];
pub const EUROPEAN_RECORDS: [usize; 5] = [UEFA_CUP, CHAMPIONS_LEAGUE, SUPERCUP, CLUB_WORLD_CUP, EUROPEAN_ENTRIES];

/// How many years a title keeps.
const YEARS: i16 = 5;

/// One club's record.
pub struct History([u8; CLUB]);

impl History {
    pub(crate) fn bytes(&self) -> &[u8; CLUB] {
        &self.0
    }

    pub fn get(&self, at: usize) -> i16 {
        i16::from_le_bytes([self.0[at], self.0[at + 1]])
    }

    /// The years after a title's count (`FUN_005ad2fd`): as many as it
    /// counts, five at most, those above 0.
    pub fn years(&self, at: usize) -> Vec<i16> {
        (0..self.get(at).min(YEARS).max(0) as usize).map(|k| self.get(at + 2 + 2 * k)).filter(|&y| y > 0).collect()
    }

    /// Won, drawn and lost from `at`.
    pub fn games(&self, at: usize) -> [i16; 3] {
        [0, 1, 2].map(|k| self.get(at + 2 * k))
    }
}

/// A club's record (`FUN_0064059d`, `FUN_00640c83` → `FUN_00640cff`):
/// all naught for a country the game does not follow or a number past
/// its teams.
pub fn history(records: &Records, country: u16, number: u16) -> History {
    let mut h = [0; CLUB];
    let kept = records.globals.played(country as i16)
        && i32::from(number) < i32::from(records.countries.team_count(country.into()));
    let at = records.team_index(country, number).map(|i| i * CLUB);
    if let Some(from) = at.filter(|_| kept).and_then(|at| records.block(BLOCK)?.get(at..at + CLUB)) {
        h.copy_from_slice(from);
    }
    History(h)
}

/// The shares of won, drawn and lost in percent, cut down, the missing
/// ones to 100 given to the first that is at least 1 (`FUN_005aaf70`);
/// none without a game.
pub fn shares(games: [i16; 3]) -> Option<[i32; 3]> {
    let total: i32 = games.iter().map(|&g| i32::from(g)).sum();
    if total < 1 {
        return None;
    }
    let mut p = games.map(|g| i32::from(g) * 100 / total);
    while p.iter().sum::<i32>() < 100 {
        let k = if p[0] >= 1 {
            0
        } else if p[1] >= 1 {
            1
        } else {
            2
        };
        p[k] += 1;
    }
    Some(p)
}

/// The club holding the record of a count at `at`, and the count: among
/// the clubs of `country` alone, or among those of every country played
/// (`DAT_00ae5d8e[0..=DAT_00b5cbae]`); the first with the most, and none
/// below 1.
pub fn record(records: &Records, at: usize, country: Option<u16>) -> Option<(u16, u16, i16)> {
    let more = usize::try_from(records.globals.more_count()).unwrap_or(0);
    let mut best: Option<(u16, u16, i16)> = None;
    for slot in 1..=more + 1 {
        let c = records.countries.slot_country(slot) as u16;
        if country.is_some_and(|own| own != c) {
            continue;
        }
        for number in 0..records.countries.team_count(c.into()).max(0) as u16 {
            let v = history(records, c, number).get(at);
            if v > best.map_or(0, |b| b.2) {
                best = Some((c, number, v));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shares_make_a_hundred_on_the_first_that_has_any() {
        assert_eq!(shares([1, 0, 2]), Some([34, 0, 66]));
        assert_eq!(shares([0, 1, 2]), Some([0, 34, 66]));
        assert_eq!(shares([0, 0, 3]), Some([0, 0, 100]));
        assert_eq!(shares([1, 1, 1]), Some([34, 33, 33]));
        assert_eq!(shares([0, 0, 0]), None);
    }

    #[test]
    fn the_years_are_those_counted_and_set() {
        let mut h = [0; CLUB];
        let put = |h: &mut [u8; CLUB], at: usize, v: i16| h[at..at + 2].copy_from_slice(&v.to_le_bytes());
        put(&mut h, CUP, 7);
        for (k, y) in [1998, 0, 2001, 2002, 2003].into_iter().enumerate() {
            put(&mut h, CUP + 2 + 2 * k, y);
        }
        put(&mut h, CHAMPION, 2);
        put(&mut h, CHAMPION + 2, 1990);
        put(&mut h, CHAMPION + 4, 1991);
        put(&mut h, CHAMPION + 6, 1992);
        let h = History(h);
        assert_eq!(h.years(CUP), [1998, 2001, 2002, 2003]);
        assert_eq!(h.years(CHAMPION), [1990, 1991]);
        assert!(h.years(UP_FIRST).is_empty());
    }
}
