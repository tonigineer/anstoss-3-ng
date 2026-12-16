//! The European club ranking (`DAT_00b080d8`, thirty rows of 0x14 the
//! archive's Vereinsrangliste reads, [`crate::statistics::club_ranking`]),
//! which the matchday's end rebuilds whole (`FUN_007108d3` →
//! `FUN_007255ec`) on a day it settled a league match, a national or
//! league cup tie or a European cup game.
//!
//! Every first-league club of a country the program's table counts
//! (`DAT_0089e0b8`) is offered to the list (`FUN_007268d0`) with its
//! points: its league points a game weighed by its country's last five
//! seasons of the European ranking, its cup points, and its European
//! points a game, a UEFA cup club's at 20 and a Champions League club's
//! at 25. The x87 reckons at the 53 bits the process sets, so `f64` here
//! rounds as it does.

use crate::records::{Records, Team};

const LIST: &str = "0xb080d8";
const ROW: usize = 0x14;
/// The countries the rebuild walks.
const COUNTRIES: std::ops::Range<usize> = 1..0x75;
/// The European ranking (`DAT_00b5d1a8`): 0x25 rows of 0x24, the country
/// a word at +0, its seasons' points floats from +8; `FUN_00423fce` sums
/// a row's first five.
const RANKING_AT: usize = 0xb5d1a8;
const RANKING_ROW: usize = 0x24;
const RANKING_ROWS: usize = 0x25;
const SEASONS_AT: usize = 8;
const SEASONS: usize = 5;
/// A team's ranking points (+0x930, floats) and games (+0x940, words) by
/// competition: the league, the cup, the Champions League, the UEFA cup
/// (`FUN_0069e4f4`).
const POINTS: usize = 0x930;
const GAMES: usize = 0x940;
const LEAGUE: usize = 0;
const CUP: usize = 1;
const CHAMPIONS: usize = 2;
const UEFA: usize = 3;
/// The European points' weight a game (0x41a00000, 0x41c80000).
const UEFA_WEIGHT: f64 = 20.0;
const CHAMPIONS_WEIGHT: f64 = 25.0;

/// `FUN_007255ec`: the rows' country and total cleared (`FUN_007269f2`,
/// which leaves the rest of each row standing), then each club offered
/// in the countries' order, its own number's order within, to the
/// list's insert ([`crate::statistics::offer`] on the vftable
/// `0x80fc62`, beating by the total, `FUN_00726881`). A club of a second
/// league or lower (club object +0x105, the team's level) is passed by.
/// Only countries of the first two kinds count teams
/// (`DAT_00ae5e06`); one kept abroad would load each club afresh
/// (`FUN_0063d5fa`, a draw) and offer nought, which no row takes.
pub fn rebuild(records: &mut Records) {
    let mut offered = Vec::new();
    for country in COUNTRIES {
        if !crate::land_clubs::keeps_teams(country) || !matches!(records.countries.kind(country), 1 | 2) {
            continue;
        }
        let weight = coefficient(records, country);
        for number in 0..records.countries.team_count(country).max(0) {
            let Some(team) = records.team(country as u16, number as u16) else { continue };
            if team.level() == 0 {
                offered.push(row(team, weight));
            }
        }
    }
    let Some(list) = records.block_mut(LIST) else { return };
    for r in list.chunks_exact_mut(ROW) {
        r[0..2].fill(0);
        r[4..8].fill(0);
    }
    let total = |r: &[u8]| f32::from_le_bytes([r[4], r[5], r[6], r[7]]);
    for r in offered {
        crate::statistics::offer(list, &r, |new, old| total(new) > total(old));
    }
}

/// A country's last five seasons of the European ranking summed
/// (`FUN_00423fce`), nought for a country it has no row of.
fn coefficient(records: &Records, country: usize) -> f32 {
    let g = &records.globals;
    (0..RANKING_ROWS)
        .map(|k| RANKING_AT + k * RANKING_ROW)
        .find(|&at| i32::from(g.get::<i16>(at)) == country as i32)
        .map_or(0.0, |at| (0..SEASONS).fold(0.0f32, |sum, k| sum + g.get::<f32>(at + SEASONS_AT + 4 * k)))
}

/// A club's row (`FUN_007268d0`): its country and number, its total,
/// the league's part, the cup's and the European cups'.
fn row(team: &Team, coefficient: f32) -> [u8; ROW] {
    let points = |k: usize| f64::from(team.get::<f32>(POINTS + 4 * k));
    let games = |k: usize| i32::from(team.get::<i16>(GAMES + 2 * k));
    let league = if games(LEAGUE) > 0 {
        (points(LEAGUE) * f64::from(coefficient) / f64::from(games(LEAGUE))) as f32
    } else {
        0.0
    };
    let cup = team.get::<f32>(POINTS + 4 * CUP);
    let weight = if games(UEFA) > 0 { UEFA_WEIGHT } else { CHAMPIONS_WEIGHT };
    let european_games = games(UEFA) + games(CHAMPIONS);
    let european = if european_games != 0 {
        ((points(CHAMPIONS) + points(UEFA)) * weight / f64::from(european_games)) as f32
    } else {
        0.0
    };
    let total = (f64::from(league) + f64::from(european) + f64::from(cup)) as f32;
    let mut r = [0u8; ROW];
    r[0..2].copy_from_slice(&u16::from(team.country()).to_le_bytes());
    r[2..4].copy_from_slice(&u16::from(team.number()).to_le_bytes());
    for (k, value) in [total, league, cup, european].into_iter().enumerate() {
        r[4 + 4 * k..8 + 4 * k].copy_from_slice(&value.to_le_bytes());
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The original's saves of the first and second season, from the
    /// Probe's day 35 to the season's last, hold the ranking their last
    /// matchday's end left: rebuilt from their own clubs into an emptied
    /// list, every byte of it comes back. The new season's first day
    /// keeps the old season's ranking over the cleared points, so it
    /// stands apart until a match is played.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_kept_saves_ranking_rebuilds_from_their_clubs() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        for name in ["Probe1", "Four049", "A", "S2c", "S2late", "SeasonEnd364", "NewSeason000"] {
            let path = keeps.join(format!("{name}.an3"));
            if !path.exists() {
                eprintln!("no {name}.an3 among the kept saves");
                continue;
            }
            let mut records = Records::from_save(Save::read(&path).unwrap()).unwrap();
            let saved = records.block(LIST).unwrap().to_vec();
            records.block_mut(LIST).unwrap().fill(0);
            rebuild(&mut records);
            let rebuilt = records.block(LIST).unwrap();
            assert_eq!(rebuilt == saved.as_slice(), name != "NewSeason000", "{name}");
        }
    }
}
