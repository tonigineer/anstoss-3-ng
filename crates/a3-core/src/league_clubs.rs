//! What a league result does to its two clubs before their fans hear of
//! it (`FUN_007108d3`'s league branch between the gate and
//! `FUN_00717388`): the winner's and the loser's runs, form and series
//! (`FUN_00712b16`, `FUN_00712ee3`; a draw `FUN_00712c87`, a goalless
//! one `FUN_00712d3f`), the trainers' streaks and the moods of the men
//! who run the clubs (`FUN_00713054`, `FUN_007133d3`, `FUN_00712df7`),
//! a human trainer's season marks (`FUN_006dd640`, `FUN_006dd710`), the
//! premiums for the points (`FUN_007137cb`), the league's ranking points
//! (`FUN_0069e453`), the winner's bonuses (`FUN_00713b8f`), the special
//! bonus spent (club +0xb0), and each squad's appearance and goal bonuses
//! (`FUN_00713a45`, `FUN_00713996`). After the fans, the sides' chances
//! (`FUN_007108d3` from the match record's +0x95 and +0x289).
//!
//! The club object's fields stand in the team record (`FUN_0063b75a`):
//! +0xda … +0xdd at +0xf8, +0xd8 at +0xfc, +0x116 at +0x140, +0x107 at
//! +0x130, +0x109 at +0x132, +0xf5 at +0x123, +0xd8c at +0x2c8, those
//! from +0x210 at [`CLUB_TO_TEAM`] further; the series at +0xfe … +0x107
//! the original writes into the team record itself (`FUN_0069dad1`,
//! `FUN_0069dca8`, `FUN_0069dc21`).

use crate::finances::CLUB_TO_TEAM;
use crate::opponent::{League, PAIRING};
use crate::random::Random;
use crate::records::Records;
use crate::sim;

/// The club's runs (club +0xda … +0xdd): unbeaten, a win three and a draw
/// one; draws since the last defeat; without a win, a defeat three and a
/// draw one; draws since the last win.
const RUNS: usize = 0xf8;
/// Its last results, three bits each, the newest lowest (club +0xd8): a
/// win 0, a defeat 2, a draw 4, a goalless one 6, one more away.
const FORM: usize = 0xfc;
const WON_CODE: i16 = 0;
const LOST_CODE: i16 = 2;
const DRAWN_CODE: i16 = 4;
const GOALLESS_CODE: i16 = 6;
/// Its series: won (above nought) or lost (below) in a row; draws since
/// the last defeat and since the last win; the points of the series'
/// wins; the numbers last beaten and last lost to.
const SERIES: usize = 0xfe;
const DRAWS_SINCE_LOST: usize = 0x100;
const DRAWS_SINCE_WON: usize = 0x102;
const SERIES_POINTS: usize = 0x104;
const LAST_BEATEN: usize = 0x106;
const LAST_LOST_TO: usize = 0x107;
/// Two up for a win, two down for a defeat (club +0x116).
const BALANCE: usize = 0x140;
const BALANCE_STEP: i16 = 2;
/// The squad's rank and the table's place (club +0x107, +0x109).
const SQUAD_RANK: usize = 0x130;
/// The league chances of its season (club +0xd8c), and a human club's of
/// each matchday, its own and the other side's (club +0xd8e, +0xdbc; its
/// extra block's +0x8b8 and +0x8e6).
const CHANCES: usize = 0x2c8;
pub(crate) const OWN_CHANCES: usize = 0x8b8;
pub(crate) const THEIR_CHANCES: usize = 0x8e6;
pub(crate) const MATCHDAYS: usize = 0x2e;
/// The club's books: the manager's and the trainer's wages, the staff's,
/// the bonuses paid (club +0x25c, +0x260, +0x280, +0x288).
const MANAGER_WAGES: usize = 0x25c + CLUB_TO_TEAM;
const TRAINER_WAGES: usize = 0x260 + CLUB_TO_TEAM;
const STAFF_WAGES: usize = 0x280 + CLUB_TO_TEAM;
const BONUSES_PAID: usize = 0x288 + CLUB_TO_TEAM;
/// The team bonuses: paid whole, halved (1) or not (2); the five rows by
/// the table's place; the percent an away win raises them (club +0x5b8,
/// +0x5ba, +0x5c4).
const BONUS_MODE: usize = 0x5b8 + CLUB_TO_TEAM;
const BONUS_ROWS: usize = 0x5ba + CLUB_TO_TEAM;
const AWAY_RAISE: usize = 0x5c4 + CLUB_TO_TEAM;
/// What a national cup's tie won pays each man of the squad on the day
/// that decides it (club +0x4c8).
const CUP_BONUS: usize = 0x4c8 + CLUB_TO_TEAM;
/// A cup tie's code bits (the match record's +0x20): the day decides the
/// tie, and the game is its second leg.
const TIE_DECIDES: u32 = 0x0008_0000;
const TIE_SECOND_LEG: u32 = 0x8000_0000;
/// The places that bound the bonus rows, five a league from the
/// country's first (`DAT_008a7a30`, `FUN_00713e4c`): Germany's own from
/// its first, every other country's three earlier.
const BONUS_PLACES: [[i16; 5]; 10] = [
    [1, 6, 10, 15, 18],
    [3, 6, 10, 14, 18],
    [1, 5, 10, 14, 18],
    [1, 6, 10, 16, 20],
    [4, 8, 12, 20, 24],
    [4, 8, 12, 20, 24],
    [1, 6, 10, 17, 20],
    [3, 8, 12, 18, 22],
    [1, 6, 10, 16, 20],
    [1, 6, 10, 16, 20],
];
const GERMANY: u16 = 0xe;
const BONUS_ROW_SHIFT: i32 = 3;
const LAST_BONUS_ROW: usize = 4;
/// The countries whose trainers' premiums count more besides the ones
/// played (`DAT_0089e1a8`).
const PREMIUM_COUNTRIES: [u16; 5] = [4, 7, 8, 0x21, 0x46];
/// A computer trainer's premium for a win (`FUN_007137cb`): by his kind
/// (`FUN_0040a1ec`), under six, under eleven, else (`DAT_00a3b3d4`,
/// `DAT_00a3b3c0`, `DAT_00a3b3b0`); more in the first league and the
/// second (`DAT_00a3b3cc`, `DAT_00a3b3dc`) and in a country of
/// [`PREMIUM_COUNTRIES`] or played (`DAT_00a3b3bc`).
const PREMIUMS: [(i16, i32); 2] = [(6, 3_000), (11, 8_000)];
const PREMIUM_TOP: i32 = 15_000;
const PREMIUM_LEVELS: [i32; 2] = [5_000, 2_000];
const PREMIUM_COUNTRY: i32 = 10_000;
/// The kind a club without a trainer counts (`FUN_0040a1ec`).
const NO_TRAINER_KIND: i16 = 2;
/// The bonuses' unit (`DAT_00a3b3fc`) and a substitute's appearance
/// bonus's (`DAT_00a3b408`).
const BONUS_UNIT: i32 = 100;
const SUBSTITUTE_UNIT: i32 = 50;
/// The players standing for the human managers: ids above 17000, their
/// money the manager's (`FUN_00713ede`).
const MANAGER_PLAYERS: u16 = 17_000;
/// A person's copy (`FUN_006317c6`): his kind (+6), his streak (+0x16),
/// the board's confidence (+0x1a), and three moods (+0x1c … +0x1e) — the
/// record's +0x24, +0x36, +0x3a and +0x4a.
const PERSON_KIND: usize = 0x24;
const PERSON_STREAK: usize = 0x36;
const PERSON_CONFIDENCE: usize = 0x3a;
const PERSON_MOODS: usize = 0x4a;
/// A human's streak (the manager object's +0xc0), his wins' doubles and
/// his results without a defeat (+0x17bc, +0x17c0); his season's pay
/// slots (+0x1758, +0x175c).
const HUMAN_STREAK: usize = 0x1f6;
const HUMAN_WINS: usize = 0x19ac;
const HUMAN_UNBEATEN: usize = 0x19b0;
const PAY_SEASONS: usize = 0x18a8;
const PAY_SLOTS: usize = 0x18ac;
/// The streak past which a human trainer's marks take one more, and his
/// public and fans like him more on a win drawn so.
const STREAK_MARKED: i16 = 8;
/// The match bits (R+0x25b, the handle's +0x57).
const PLAYED: u8 = 1;
const CAME_ON: u8 = 2;

type Club = (u16, u16);

/// The league's slot of the ranking points, and what a win and a draw
/// score (`FUN_0069e453(0, 3.0 | 1.0, 1)`).
const LEAGUE_SLOT: usize = 0;
const WIN_RANK: f32 = 3.0;
const DRAW_RANK: f32 = 1.0;

/// Both clubs' books of a league result, home first, before its fans
/// (`FUN_007108d3` from 0x710f85 to 0x711488). `walked` is the match the
/// engine played, whose men's bits and kick-off eleven the bonuses go by.
pub(crate) fn book(
    records: &mut Records,
    (nation, level): (u16, u8),
    (home, away): Club,
    [hg, ag]: [u8; 2],
    walked: Option<&sim::Match>,
    random: &mut Random,
) {
    let (h, a) = ((nation, home), (nation, away));
    let d = i16::from(hg) - i16::from(ag);
    // The points a win brings at home and away, one more for three goals
    // where the league says so (the league object's +0xa, +0xc and +0x10).
    let (home_win, away_win, bonus) = League::of(records, nation, level).map_or((3, 3, false), |l| {
        let (home, away) = l.win_points();
        (home as i16, away as i16, l.flags() & 0x80 != 0)
    });
    let home_points = home_win + i16::from(bonus && hg >= 3);
    let away_points = away_win + i16::from(bonus && ag >= 3);
    let side = |which: usize| walked.map(|m| (m, which));
    if d > 0 {
        won(records, h, a, d, false, home_points, random);
        lost(records, a, h, -d, true, home_points, random);
        premium(records, h, 3);
        premium(records, a, 0);
        winners_marks(records, h, d, 0);
        losers_marks(records, a, -d, 1);
        crate::europe_day::rank(records, side_of(h), LEAGUE_SLOT, WIN_RANK, 1);
        let special = special_bonus(records, h);
        win_bonus(records, h, side(0), 0, special);
    } else if d == 0 {
        drawn(records, h, a, false, hg == 0, random);
        drawn(records, a, h, true, hg == 0, random);
        crate::europe_day::rank(records, side_of(h), LEAGUE_SLOT, DRAW_RANK, 1);
        crate::europe_day::rank(records, side_of(a), LEAGUE_SLOT, DRAW_RANK, 1);
        premium(records, h, 1);
        premium(records, a, 1);
    } else {
        lost(records, h, a, d, false, away_points, random);
        won(records, a, h, -d, true, away_points, random);
        premium(records, h, 0);
        premium(records, a, 3);
        losers_marks(records, h, d, 0);
        winners_marks(records, a, -d, 1);
        crate::europe_day::rank(records, side_of(a), LEAGUE_SLOT, WIN_RANK, 1);
        let special = special_bonus(records, a);
        let raise = records.team(nation, away).map_or(0, |t| t.get::<i16>(AWAY_RAISE));
        win_bonus(records, a, side(1), raise, special);
    }
    // The special bonus served its match (club +0xb0 nought, a human
    // club's extra +0x394 with it).
    for club in [h, a] {
        if let Some(x) = extra_slot(records, club).and_then(|s| records.extras.get_mut(s)) {
            x.set_special_bonus(0);
        }
    }
    // The men's bits are the walk's: a match the replica did not walk
    // has none to pay by.
    if walked.is_some() {
        appearances(records, h);
        appearances(records, a);
    }
}

/// A club's last match as its team record keeps it (team +0x312 to
/// +0x321, `FUN_0063fa32`; the demand's [`crate::presale`] and the
/// private news read it): its side plus twice `league` (+0x312: a league
/// match's home side 2 and visitor 3, a European game's 1 and 0), the
/// match's referee (+0x313) and the record's first 0xe bytes — both
/// sides, the goals at +0x08/+0x09 and +0x0a/+0x0b, the flags and the
/// winner. Only a team of a played country keeps one, no amateur club.
const LAST_MATCH: usize = 0x312;
pub(crate) fn last_match(records: &mut Records, (country, number): Club, side: u8, game: &[u8; 0xe], league: bool, referee: u8) {
    let c = usize::from(country);
    if !records.globals.played(country as i16) || i32::from(number) >= i32::from(records.countries.team_count(c)) {
        return;
    }
    let Some(team) = records.team_mut(country, number) else { return };
    team.put::<u8>(LAST_MATCH, side + 2 * u8::from(league));
    team.put::<u8>(LAST_MATCH + 1, referee);
    for (i, &b) in game.iter().enumerate() {
        team.put::<u8>(LAST_MATCH + 2 + i, b);
    }
}

/// The sides' chances of the match on their clubs (`FUN_007108d3` after
/// `FUN_00717388`): each club's season's count up by its own, and a human
/// club's matchday rows (`at`, the matchday from nought) its own and the
/// other side's.
pub(crate) fn book_chances(records: &mut Records, nation: u16, (home, away): Club, chances: [u8; 2], at: usize) {
    for (club, own, theirs) in [(home, chances[0], chances[1]), (away, chances[1], chances[0])] {
        if let Some(t) = records.team_mut(nation, club) {
            t.put::<u16>(CHANCES, t.get::<u16>(CHANCES).wrapping_add(u16::from(own)));
        }
        if at < MATCHDAYS
            && let Some(x) = extra_slot(records, (nation, club)).and_then(|s| records.extras.get_mut(s))
        {
            x.put::<u8>(OWN_CHANCES + at, own);
            x.put::<u8>(THEIR_CHANCES + at, theirs);
        }
    }
}

/// The goals of a league match by the quarter hour on its clubs, a byte
/// each (team +0x88c scored, +0x892 let in; the club tables' slices read
/// them): each goal of the match's log, at the minute the match screen
/// shows (the clock's +0x1c, held at 45 and 90 through the added time),
/// on the scoring side's first row and the other's second. The original
/// books them as the goal falls (`FUN_0069e224`, `FUN_0069e2b9` behind
/// every goal write of a league match not of the day's own list, the
/// minute kept within one and ninety).
pub(crate) fn book_goal_minutes(records: &mut Records, nation: u16, (home, away): Club, log: &[(u8, u8)]) {
    for &(minute, side) in log.iter().take_while(|g| g.1 != 0) {
        let slice = quarter_hour(minute);
        let (scoring, beaten) = if side == 1 { (home, away) } else { (away, home) };
        for (club, row) in [(scoring, SCORED_SLICES), (beaten, CONCEDED_SLICES)] {
            if let Some(t) = records.team_mut(nation, club) {
                t.put::<u8>(row + slice, t.get::<u8>(row + slice).wrapping_add(1));
            }
        }
    }
}
const SCORED_SLICES: usize = 0x88c;
const CONCEDED_SLICES: usize = 0x892;
const LAST_MINUTE: u8 = 90;
const QUARTER_HOUR: usize = 15;

fn quarter_hour(minute: u8) -> usize {
    usize::from(minute.clamp(1, LAST_MINUTE) - 1) / QUARTER_HOUR
}

fn side_of((nation, number): Club) -> (u8, Option<u16>) {
    (u8::try_from(nation).unwrap_or(0), Some(number))
}

fn extra_slot(records: &Records, (nation, number): Club) -> Option<usize> {
    let human = records.team(nation, number)?.human();
    usize::from(human).checked_sub(1)
}

/// The special bonus a club plays for (club +0xb0): a human club's from
/// its extra block (+0x394), a computer club's none.
fn special_bonus(records: &Records, club: Club) -> i32 {
    extra_slot(records, club).and_then(|s| records.extras.get(s)).map_or(0, |x| x.special_bonus())
}

/// The teams' standing apart, half of the place and the squad's rank
/// against the other's (`FUN_00712b16`'s head).
fn apart(records: &Records, club: Club, other: Club) -> i32 {
    let of = |c: Club| {
        records.team(c.0, c.1).map_or(0, |t| i32::from(t.table_place()) + i32::from(t.get::<u8>(SQUAD_RANK)))
    };
    (of(club) - of(other)) / 2
}

fn number(club: Club) -> u8 {
    u8::try_from(club.1).unwrap_or(0)
}

/// A win (`FUN_00712b16`): the run unbeaten three up, those without a win
/// ended, the form's newest a win, the series one more won with the win's
/// points, the trainers' streaks two up, the moods by how far apart the
/// teams stood and by the goals over three — half again away — and the
/// balance two up.
fn won(records: &mut Records, club: Club, other: Club, d: i16, away: bool, points: i16, random: &mut Random) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        let mut runs = t.get::<[u8; 4]>(RUNS);
        runs[0] = runs[0].wrapping_add(3);
        runs[3] = 0;
        runs[2] = 0;
        t.put(RUNS, runs);
        t.put::<i16>(FORM, (t.get::<i16>(FORM) << 3).wrapping_add(WON_CODE + i16::from(away)));
        // `FUN_0069dad1`: a series of defeats ends in one won.
        let series = t.get::<i16>(SERIES);
        if series < 0 {
            t.put::<i16>(SERIES, 1);
            t.put::<i16>(SERIES_POINTS, points);
        } else {
            t.put::<i16>(SERIES, series.wrapping_add(1));
            t.put::<i16>(SERIES_POINTS, t.get::<i16>(SERIES_POINTS).wrapping_add(points));
        }
        t.put::<i16>(DRAWS_SINCE_WON, 0);
        t.put::<u8>(LAST_BEATEN, number(other));
    }
    streak(records, club, 2, random);
    let mut by = match apart(records, club, other) {
        r if r < -10 => 375,
        r if r < -5 => 275,
        r if r < 5 => 200,
        r if r < 10 => 125,
        _ => 75,
    };
    if d > 3 {
        by += i32::from(d - 3) * 50;
    }
    let raw = by;
    if away {
        by = by * 3 / 2;
    }
    moods(records, club, by, raw, true, random);
    if let Some(t) = records.team_mut(club.0, club.1) {
        t.put::<i16>(BALANCE, t.get::<i16>(BALANCE).wrapping_add(BALANCE_STEP));
    }
}

/// A defeat (`FUN_00712ee3`), the win's other side: the run without a win
/// three up, the unbeaten ones ended, the series one more lost.
fn lost(records: &mut Records, club: Club, other: Club, d: i16, away: bool, points: i16, random: &mut Random) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        let mut runs = t.get::<[u8; 4]>(RUNS);
        runs[2] = runs[2].wrapping_add(3);
        runs[1] = 0;
        runs[0] = 0;
        t.put(RUNS, runs);
        t.put::<i16>(FORM, (t.get::<i16>(FORM) << 3).wrapping_add(LOST_CODE + i16::from(away)));
        // `FUN_0069dca8`: a series of wins ends in one lost.
        let series = t.get::<i16>(SERIES);
        if series < 1 {
            t.put::<i16>(SERIES, series.wrapping_sub(1));
            t.put::<i16>(SERIES_POINTS, t.get::<i16>(SERIES_POINTS).wrapping_add(points));
            t.put::<i16>(DRAWS_SINCE_LOST, 0);
        } else {
            t.put::<i16>(SERIES, -1);
            t.put::<i16>(SERIES_POINTS, points);
            t.put::<i16>(DRAWS_SINCE_LOST, 0);
        }
        t.put::<u8>(LAST_LOST_TO, number(other));
    }
    streak(records, club, -2, random);
    let mut by = match apart(records, club, other) {
        r if r < -10 => -125,
        r if r < -5 => -175,
        r if r < 5 => -250,
        r if r < 10 => -325,
        _ => -450,
    };
    if d < -3 {
        by += i32::from(d + 3) * 50;
    }
    let raw = by;
    if away {
        by = by * 3 / 2;
    }
    moods(records, club, by, raw, false, random);
    if let Some(t) = records.team_mut(club.0, club.1) {
        t.put::<i16>(BALANCE, t.get::<i16>(BALANCE).wrapping_sub(BALANCE_STEP));
    }
}

/// A draw (`FUN_00712c87`, goalless `FUN_00712d3f`): every run one up, the
/// form's newest a draw, the draws since a win and a defeat one up
/// (`FUN_0069dc21`), the streaks one up, and the moods by how far apart
/// the teams stood, a draw away the better (`FUN_00712df7`).
fn drawn(records: &mut Records, club: Club, other: Club, away: bool, goalless: bool, random: &mut Random) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        let runs = t.get::<[u8; 4]>(RUNS).map(|r| r.wrapping_add(1));
        t.put(RUNS, runs);
        let code = if goalless { GOALLESS_CODE } else { DRAWN_CODE };
        t.put::<i16>(FORM, (t.get::<i16>(FORM) << 3).wrapping_add(code + i16::from(away)));
        t.put::<i16>(DRAWS_SINCE_LOST, t.get::<i16>(DRAWS_SINCE_LOST).wrapping_add(1));
        t.put::<i16>(DRAWS_SINCE_WON, t.get::<i16>(DRAWS_SINCE_WON).wrapping_add(1));
    }
    streak(records, club, 1, random);
    let r = apart(records, club, other);
    let by = match (away, r) {
        (false, r) if r < -10 => 75,
        (false, r) if r < -5 => 0,
        (false, r) if r < 5 => -100,
        (false, r) if r < 10 => -225,
        (false, _) => -325,
        (true, r) if r < -10 => 225,
        (true, r) if r < -5 => 125,
        (true, r) if r < 5 => 50,
        (true, r) if r < 10 => -25,
        (true, _) => -225,
    };
    moods(records, club, by, by, false, random);
}

/// A streak of results by `by`, two a win, one a draw, minus two a
/// defeat: one that turns starts over at it.
fn turned(streak: i16, by: i16) -> i16 {
    if by < 1 {
        if streak < 1 { streak.wrapping_add(by) } else { by }
    } else if streak < 0 {
        by
    } else {
        streak.wrapping_add(by)
    }
}

/// The trainers' streaks (`FUN_00713054`): a computer trainer's — the
/// manager-trainer's, else the trainer's — or the human trainer's, whose
/// good run past eight may please his public and fans once a throw of
/// five comes up nought, and always his fans (drawn before the run moves
/// on, whenever it does not turn); his wins' doubles and results without
/// a defeat with it. The manager's person's streak beside.
fn streak(records: &mut Records, club: Club, by: i16, random: &mut Random) {
    let Some(t) = records.team(club.0, club.1) else { return };
    let ([trainer, _], [manager_trainer, coach, manager]) = (t.humans(), t.staff());
    if trainer == 0 {
        if manager_trainer != 0 {
            person_streak(records, manager_trainer, by);
        } else if coach != 0 {
            person_streak(records, coach, by);
        }
    } else if let Some(m) = usize::from(trainer).checked_sub(1).and_then(|i| records.managers.get_mut(i)) {
        let s = m.get::<i16>(HUMAN_STREAK);
        if by < 1 {
            m.put::<i16>(HUMAN_STREAK, if s < 1 { s.wrapping_add(by) } else { by });
            m.put::<i16>(HUMAN_UNBEATEN, 0);
            m.put::<i16>(HUMAN_WINS, 0);
        } else {
            if s < 0 {
                m.put::<i16>(HUMAN_STREAK, by);
            } else {
                let r = random.below(5);
                let s = s.wrapping_add(by);
                m.put::<i16>(HUMAN_STREAK, s);
                if s > STREAK_MARKED {
                    let up = i8::from(r == 0);
                    m.set_popularity(liked(m.popularity(), [up, up, 1]));
                }
            }
            let wins = m.get::<i16>(HUMAN_WINS);
            m.put::<i16>(HUMAN_WINS, if by == 2 { wins.wrapping_add(2) } else { 0 });
            m.put::<i16>(HUMAN_UNBEATEN, m.get::<i16>(HUMAN_UNBEATEN).wrapping_add(1));
        }
    }
    if manager != 0 {
        person_streak(records, manager, by);
    }
}

fn person_streak(records: &mut Records, id: u16, by: i16) {
    if let Some(p) = records.persons.get_mut(usize::from(id)) {
        p.put::<i16>(PERSON_STREAK, turned(p.get::<i16>(PERSON_STREAK), by));
    }
}

/// Three moods moved within nought and a hundred as signed bytes
/// (`FUN_004184d4`).
fn liked(moods: [u8; 3], by: [i8; 3]) -> [u8; 3] {
    std::array::from_fn(|k| (moods[k] as i8).wrapping_add(by[k]).clamp(0, 100) as u8)
}

fn thirds(raw: i32) -> [i8; 3] {
    [(raw / 200) as i8, (raw / 50) as i8, (raw / 200) as i8]
}

/// How a result moves the men who run the club (`FUN_007133d3`): `by`
/// sevenfold when good, when bad by the board's make-up (five less it,
/// five times, and 825, times twelve thousandths); the moods by the
/// result's own `raw`. A human manager's board's confidence by a
/// thousandth, a win one more at the difficulty nought and on a throw of
/// two at one; a human trainer's club without one moves none; a computer
/// manager-trainer's moods alone (the confidence his copy should take
/// goes to a word aside); else the manager's and the trainer's moods, the
/// raw within 5000, and their board's confidence, the trainer's by a
/// thousandth, the manager's by a two-thousandth.
fn moods(records: &mut Records, club: Club, by: i32, raw: i32, won: bool, random: &mut Random) {
    let Some(t) = records.team(club.0, club.1) else { return };
    let ([trainer, human], [manager_trainer, coach, manager]) = (t.humans(), t.staff());
    let by = if by < 1 {
        ((5 - i32::from(t.board())) * 5 + 825).wrapping_mul(by.wrapping_mul(12)) / 1000
    } else {
        by.wrapping_mul(7)
    };
    if human != 0 {
        let Some(slot) = usize::from(human).checked_sub(1) else { return };
        let difficulty = records
            .managers
            .get(slot)
            .and_then(|m| usize::from(m.human()).checked_sub(1))
            .and_then(|h| records.managers.get(h))
            .map_or(0, |m| m.difficulty() & 0x7f);
        let Some(m) = records.managers.get_mut(slot) else { return };
        let mut c = m.confidence().wrapping_add((by / 1000) as i16);
        if won {
            if difficulty == 0 {
                c = c.wrapping_add(1);
            } else if difficulty == 1 && random.below(2) != 0 {
                c = c.wrapping_add(1);
            }
        }
        m.set_confidence(c.clamp(0, 100));
        m.set_popularity(liked(m.popularity(), thirds(raw)));
        return;
    }
    if trainer != 0 {
        return;
    }
    let moved = |records: &mut Records, id: u16, raw: i32| {
        if let Some(p) = records.persons.get_mut(usize::from(id)) {
            p.put::<[u8; 3]>(PERSON_MOODS, liked(p.get::<[u8; 3]>(PERSON_MOODS), thirds(raw)));
        }
    };
    if manager_trainer != 0 {
        moved(records, manager_trainer, raw);
        return;
    }
    let raw = raw.clamp(-5000, 5000);
    let confide = |records: &mut Records, id: u16, by: i32| {
        if let Some(p) = records.persons.get_mut(usize::from(id)) {
            let c = p.get::<i16>(PERSON_CONFIDENCE).wrapping_add(by as i16);
            p.put::<i16>(PERSON_CONFIDENCE, c.clamp(0, 100));
        }
    };
    if manager != 0 {
        moved(records, manager, raw);
    }
    if coach != 0 {
        moved(records, coach, raw);
        confide(records, coach, by / 1000);
    }
    if manager != 0 {
        confide(records, manager, by.wrapping_mul(5) / 10_000);
    }
}

/// A human trainer's season marks for a win (`FUN_006dd640`): two, three
/// from three goals ahead, four from five, one more away and one more
/// past a streak of eight. Only with a human in the club, and only the
/// trainer's.
fn winners_marks(records: &mut Records, club: Club, d: i16, away: i32) {
    let by = away + if d < 3 { 2 } else if d < 5 { 3 } else { 4 };
    human_marks(records, club, by, |s| s > STREAK_MARKED, 1);
}

/// A defeat's (`FUN_006dd710`): two less, three from two goals behind, one
/// back away, and one more off past a streak of minus eight.
fn losers_marks(records: &mut Records, club: Club, d: i16, away: i32) {
    let by = away + if d < -1 { -3 } else { -2 };
    human_marks(records, club, by, |s| s < -STREAK_MARKED, -1);
}

fn human_marks(records: &mut Records, club: Club, by: i32, past: impl Fn(i16) -> bool, more: i32) {
    let Some(trainer) = records.team(club.0, club.1).map(|t| t.humans()[0]) else { return };
    if let Some(m) = usize::from(trainer).checked_sub(1).and_then(|i| records.managers.get_mut(i)) {
        let mut marks = m.season_marks().wrapping_add(by);
        if past(m.get::<i16>(HUMAN_STREAK)) {
            marks = marks.wrapping_add(more);
        }
        m.set_season_marks(marks);
    }
}

/// The premiums of a result's points (`FUN_007137cb`, three a win, one a
/// draw, none a defeat): a human manager's contract's pay a point into
/// his money and his season's slot, and on the manager's wages; a
/// computer trainer's by his kind, his league and his country, half for
/// a draw, on the trainer's wages; both on the staff's.
fn premium(records: &mut Records, club: Club, points: i32) {
    let Some(t) = records.team(club.0, club.1) else { return };
    let ([trainer, human], [manager_trainer, coach, _]) = (t.humans(), t.staff());
    let level = t.level();
    let book = |records: &mut Records, at: usize, v: i32| {
        if let Some(t) = records.team_mut(club.0, club.1) {
            t.put::<i32>(at, t.get::<i32>(at).wrapping_add(v));
            t.put::<i32>(STAFF_WAGES, t.get::<i32>(STAFF_WAGES).wrapping_add(v));
        }
    };
    if let Some(m) = usize::from(human).checked_sub(1).and_then(|i| records.managers.get_mut(i)) {
        let v = points.wrapping_mul(m.pay_point());
        m.set_cash(m.cash().wrapping_add(v));
        if let Ok(season) = usize::try_from(m.get::<i16>(PAY_SEASONS)) {
            let slot = PAY_SLOTS + 4 * season;
            m.put::<i32>(slot, m.get::<i32>(slot).wrapping_add(v));
        }
        book(records, MANAGER_WAGES, v);
    }
    if coach != 0 || manager_trainer != 0 {
        // `FUN_0040a1ec`: the human trainer's standing, else the
        // manager-trainer's kind or the trainer's.
        let kind = if trainer != 0 {
            usize::from(trainer).checked_sub(1).and_then(|i| records.managers.get(i)).map_or(0, |m| m.standing() as i16)
        } else {
            let id = if manager_trainer != 0 { manager_trainer } else { coach };
            records.persons.get(usize::from(id)).map_or(NO_TRAINER_KIND, |p| i16::from(p.get::<i8>(PERSON_KIND)))
        };
        let mut c = PREMIUMS.iter().find(|&&(under, _)| kind < under).map_or(PREMIUM_TOP, |&(_, c)| c);
        if let Some(&more) = PREMIUM_LEVELS.get(usize::from(level)) {
            c += more;
        }
        let country = club.0 as i16;
        let g = &records.globals;
        let more = usize::try_from(g.more_count()).unwrap_or(0);
        if g.more_countries().iter().take(more).any(|&k| k == country) || PREMIUM_COUNTRIES.contains(&club.0) {
            c += PREMIUM_COUNTRY;
        }
        let c = match points {
            0 => 0,
            p if p < 3 => c / 2,
            _ => c,
        };
        book(records, TRAINER_WAGES, c);
    }
}

/// The bonus row a club's place in the table picks (`FUN_00713e4c`).
fn bonus_row(records: &Records, club: Club) -> usize {
    let Some(t) = records.team(club.0, club.1) else { return LAST_BONUS_ROW };
    let first = i32::from(records.countries.first_league(usize::from(club.0)));
    let row = first + i32::from(t.level()) - if club.0 == GERMANY { 0 } else { BONUS_ROW_SHIFT };
    let place = i16::from(t.table_place());
    usize::try_from(row)
        .ok()
        .and_then(|r| BONUS_PLACES.get(r))
        .and_then(|bounds| bounds[..LAST_BONUS_ROW].iter().position(|&b| place <= b))
        .unwrap_or(LAST_BONUS_ROW)
}

/// A bonus on a man and on the club's bonuses paid: a player's into what
/// he earned, a human's own player's into the manager's money.
fn pay(records: &mut Records, club: Club, id: u16, v: i32) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        t.put::<i32>(BONUSES_PAID, t.get::<i32>(BONUSES_PAID).wrapping_add(v));
    }
    if id <= MANAGER_PLAYERS {
        if let Some(p) = records.player_mut(id) {
            p.set_earned(p.earned().wrapping_add(v));
        }
    } else if let Some(m) = usize::from(id - MANAGER_PLAYERS).checked_sub(1).and_then(|i| records.managers.get_mut(i)) {
        m.set_cash(m.cash().wrapping_add(v));
    }
}

/// The winner's bonuses (`FUN_00713b8f`): the row its place picks, raised
/// away by its percent, halved or none as the club pays them, and the
/// special bonus on top — whole for each of the kick-off's eleven still
/// in the squad, three quarters for each man of the squad who played or
/// came on, half for each man on the bench.
///
/// The bench is the club object's as the walk left it, each man who came
/// on taken off it (`come_on`), while the record the replica reads at the
/// close holds the bench as the walk found it. And the original pays a
/// bench man's half, unless he stands for a human manager, into whatever
/// man its last loop held (the handle in ebp-4 at 0x713e3b): the last of
/// the squad who played, else the kick-off's eleventh. The club's books
/// count every half alike.
fn win_bonus(records: &mut Records, club: Club, walked: Option<(&sim::Match, usize)>, raise: i16, special: i32) {
    let row = bonus_row(records, club);
    let Some(t) = records.team(club.0, club.1) else { return };
    let rate = i32::from(raise.wrapping_add(100).wrapping_mul(3));
    let mut v = i32::from(t.get::<u16>(BONUS_ROWS + 2 * row)) * rate / 300;
    match t.get::<i16>(BONUS_MODE) {
        2 => v = 0,
        1 => v /= 2,
        _ => {}
    }
    let v = v.wrapping_add(special);
    let squad = t.players();
    let mut bench = t.bench();
    let eleven = match walked {
        Some((m, which)) => {
            for id in bench.iter_mut().filter(|id| m.sides[which].came_on.contains(id)) {
                *id = 0;
            }
            sim::kick_off_eleven(m, which, records)
        }
        None => t.lineup().to_vec(),
    };
    let mut held = None;
    for id in eleven {
        held = (id != 0 && squad.contains(&id)).then_some(id);
        if let Some(id) = held {
            pay(records, club, id, v);
        }
    }
    for &id in squad.iter().filter(|_| walked.is_some()) {
        if records.player(id).is_some_and(|p| p.match_bits() & (PLAYED | CAME_ON) != 0) {
            held = Some(id);
            pay(records, club, id, v.wrapping_mul(3) / 4);
        }
    }
    for id in bench.into_iter().filter(|&id| id != 0) {
        let half = v / 2;
        if id > MANAGER_PLAYERS {
            pay(records, club, id, half);
            continue;
        }
        if let Some(t) = records.team_mut(club.0, club.1) {
            t.put::<i32>(BONUSES_PAID, t.get::<i32>(BONUSES_PAID).wrapping_add(half));
        }
        if let Some(p) = held.and_then(|id| records.player_mut(id)) {
            p.set_earned(p.earned().wrapping_add(half));
        }
    }
}

/// Each man of the squad who played (`FUN_00713a45`): his appearance
/// bonus a hundred times, a substitute's fifty, and then the goal bonuses
/// ([`goal_bonuses`]).
fn appearances(records: &mut Records, club: Club) {
    let Some(squad) = records.team(club.0, club.1).map(|t| t.players()) else { return };
    for &id in &squad {
        let Some((bits, appearance)) = records
            .player(id)
            .filter(|p| p.match_bits() & PLAYED != 0)
            .map(|p| (p.match_bits(), i32::from(p.appearance_bonus())))
        else {
            continue;
        };
        let unit = if bits & CAME_ON == 0 { BONUS_UNIT } else { SUBSTITUTE_UNIT };
        paid_in(records, club, id, appearance.wrapping_mul(unit));
    }
    goal_bonuses(records, club);
}

/// Each man of the squad who played his goal bonus a hundred times for
/// each of his marks (`FUN_00713996`), after a league match and after
/// both sides of a cup tie (`FUN_006ce00e`).
pub(crate) fn goal_bonuses(records: &mut Records, club: Club) {
    let Some(squad) = records.team(club.0, club.1).map(|t| t.players()) else { return };
    for id in squad {
        let goals = records
            .player(id)
            .filter(|p| p.match_bits() & PLAYED != 0)
            .map(|p| i32::from(p.scorer_marks()) * i32::from(p.goal_bonus()));
        if let Some(goals) = goals {
            paid_in(records, club, id, goals.wrapping_mul(BONUS_UNIT));
        }
    }
}

/// A national or league cup tie's bonuses (`FUN_006ce00e` from
/// `FUN_007108d3`): both sides' goal bonuses. Only the national cup's
/// call (its fourth argument nought; England's league cup passes one)
/// then pays the winner's squad (`FUN_00713f1c`, club +0xe2 men into the
/// books alone) the special bonus — on a day whose code decides the tie
/// (0x80000) the cup bonus too (club +0x4c8), and the special bonus then
/// stays set. The decided winner is the first side when the second
/// scored fewer in a first game, and in a second leg the first (the
/// pairing's second) only when the two legs give it to that side
/// (`FUN_00677ed4` 2), any other second leg the visitor's.
pub(crate) fn tie_bonuses(records: &mut Records, sides: [Club; 2], goals: [i16; 2], (code, national): (u32, bool), tie: &[u8; PAIRING]) {
    for club in sides {
        goal_bonuses(records, club);
    }
    if !national {
        return;
    }
    if code & TIE_DECIDES == 0 {
        let winner = match goals[0].cmp(&goals[1]) {
            std::cmp::Ordering::Greater => Some(sides[0]),
            std::cmp::Ordering::Less => Some(sides[1]),
            std::cmp::Ordering::Equal => None,
        };
        if let Some(club) = winner {
            let v = special_bonus(records, club);
            pay_squad(records, club, v);
        }
        for club in sides {
            if let Some(x) = extra_slot(records, club).and_then(|s| records.extras.get_mut(s)) {
                x.set_special_bonus(0);
            }
        }
        return;
    }
    let first = if code & TIE_SECOND_LEG == 0 { tie[9] < tie[8] } else { crate::europe_day::decided(tie) == 2 };
    let club = sides[usize::from(!first)];
    let cup = records.team(club.0, club.1).map_or(0, |t| t.get::<i32>(CUP_BONUS));
    let v = special_bonus(records, club).wrapping_add(cup);
    pay_squad(records, club, v);
}

/// `FUN_00713f1c`: a sum for each man of the squad into the club's
/// bonuses paid, none into the men.
fn pay_squad(records: &mut Records, club: Club, per_man: i32) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        let paid = i32::from(t.player_count() as i16).wrapping_mul(per_man);
        t.put::<i32>(BONUSES_PAID, t.get::<i32>(BONUSES_PAID).wrapping_add(paid));
    }
}

/// A bonus into what the man earned (`FUN_007062ad`), whoever he is.
fn paid_in(records: &mut Records, club: Club, id: u16, v: i32) {
    if let Some(t) = records.team_mut(club.0, club.1) {
        t.put::<i32>(BONUSES_PAID, t.get::<i32>(BONUSES_PAID).wrapping_add(v));
    }
    if let Some(p) = records.player_mut(id) {
        p.set_earned(p.earned().wrapping_add(v));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_streak_turns_and_runs_on() {
        assert_eq!(turned(3, 2), 5);
        assert_eq!(turned(-4, 2), 2);
        assert_eq!(turned(0, 1), 1);
        assert_eq!(turned(4, -2), -2);
        assert_eq!(turned(-2, -2), -4);
        assert_eq!(turned(0, -2), -2);
    }

    /// A goal in a half's added time stands at 45 or 90 on the log, so it
    /// counts in that half's last quarter hour.
    #[test]
    fn goals_fall_into_their_quarter_hour() {
        let slices: Vec<usize> = [0, 1, 15, 16, 45, 46, 75, 90, 95].map(quarter_hour).to_vec();
        assert_eq!(slices, [0, 0, 0, 1, 2, 3, 4, 5, 5]);
    }

    #[test]
    fn moods_move_within_bounds_as_signed_bytes() {
        assert_eq!(liked([99, 2, 50], [3, -5, 0]), [100, 0, 50]);
        assert_eq!(thirds(-450), [-2, -9, -2]);
    }

    /// Saves S2c and S2late are one season of one game, twelve matchdays
    /// of both German leagues apart. Booking those matchdays' results on
    /// S2c leaves every club's form, runs, series, last opponents and
    /// league ranking points as the original saved them, the second
    /// league's balance too (the first league's clubs play cup games
    /// that move it besides), and the streaks of the trainers and
    /// managers who stayed with their clubs, the human's with them.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn twelve_matchdays_leave_the_clubs_runs_form_and_series_as_the_original_saved() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let read = |name: &str| Records::from_save(Save::read(&keeps.join(format!("{name}.an3"))).unwrap()).unwrap();
        let (mut ours, theirs) = (read("S2c"), read("S2late"));
        let mut random = Random::new(1);
        let mut streaks = 0;
        for level in 0..2u8 {
            let start = League::of(&ours, 14, level).unwrap().played();
            let league = League::of(&theirs, 14, level).unwrap();
            assert_eq!((start, league.played()), (17, 29));
            let teams: Vec<u16> = (0..league.teams()).map(|p| league.team(p) as u16).collect();
            for md in start..league.played() {
                for (h, a, r) in league.games(md) {
                    let [gh, ga, _, _] = r.unwrap();
                    book(&mut ours, (14, level), (teams[h], teams[a]), [gh, ga], None, &mut random);
                }
            }
            for &n in &teams {
                let (o, t) = (ours.team(14, n).unwrap(), theirs.team(14, n).unwrap());
                let books = |x: &crate::records::Team| {
                    (x.get::<u16>(FORM), x.get::<[u8; 4]>(RUNS), x.get::<[i16; 4]>(SERIES), x.get::<[u8; 2]>(LAST_BEATEN), x.get::<f32>(0x930))
                };
                assert_eq!(books(o), books(t), "club {n} of level {level}");
                if level == 1 {
                    assert_eq!(o.get::<i16>(BALANCE), t.get::<i16>(BALANCE), "club {n}");
                }
                if o.staff() != t.staff() || o.humans() != t.humans() {
                    continue;
                }
                for id in o.staff().into_iter().filter(|&id| id != 0) {
                    let streak = |r: &Records| r.persons[usize::from(id)].get::<i16>(PERSON_STREAK);
                    assert_eq!(streak(&ours), streak(&theirs), "person {id} of club {n}");
                    streaks += 1;
                }
                for h in o.humans().into_iter().filter(|&h| h != 0) {
                    let run = |r: &Records| {
                        let m = &r.managers[usize::from(h) - 1];
                        (m.get::<i16>(HUMAN_STREAK), m.get::<i16>(HUMAN_WINS), m.get::<i16>(HUMAN_UNBEATEN))
                    };
                    assert_eq!(run(&ours), run(&theirs), "human {h}");
                    streaks += 1;
                }
            }
        }
        assert!(streaks > 50, "{streaks}");
    }
}
