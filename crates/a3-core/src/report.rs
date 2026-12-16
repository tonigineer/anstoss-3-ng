//! The report a human's club keeps of its last match (`0xa53e38[human-1]`,
//! 0x634 a slot, the report's 0x614 bytes at its start), which the
//! Spielbericht after the match (dialog 332) and the statistics' page show.
//!
//! Before the match the pre-match walk empties it and draws the TV
//! station that shows it (`FUN_006ef296`'s fourth loop with
//! `FUN_006fc45a`, `FUN_006fc8c6`); the engine books goals and events into
//! its tail; at the matchday's end `FUN_00550f29` copies the match record
//! over its head and reckons the match's marks — the ball's share, the
//! referee's verdict, the rating, the playing time, the TV's share. A
//! match the walk played lays its record as the day's row holds it
//! ([`crate::sim::Match::record`]); for one it did not, the record
//! carries what the stand-in knows: the sides, the score and the half's,
//! the first leg, the competition, the ground, the crowd and the gate,
//! and the referee the schedule gave it, its counters at nought, and its
//! scorers listed without a minute. The walked match's goals stand as the
//! engine listed them while they fell (`FUN_006fc478`). Either way the
//! marks are reckoned over the record as the original does. The pre-match walk empties
//! the human clubs' men of the match as well, and the scorers name
//! themselves to the other side's ([`crate::interview::foe_scored`]).

use crate::random::Random;
use crate::records::Records;

const REPORTS: u32 = 0xa53e38;
/// The report within its slot (`FUN_006fc45a`'s memset).
pub const REPORT_SIZE: usize = 0x614;
/// The other side's figures stand this far behind the first side's.
const SIDE: usize = 0x1f4;
/// The record's flag byte (+0x1d) after a match played to its end:
/// its minute up and over (`sim::MINUTE_UP | sim::OVER`, as every kept
/// report reads); bit 0 a match that was not played, every mark blank.
const PLAYED: u8 = crate::sim::MINUTE_UP | crate::sim::OVER;
const NOT_PLAYED: u8 = crate::sim::FINISHED;
/// A national side's number.
const NATIONAL: i16 = 200;
/// A goal of the report: ten bytes from +0x49c, their count at +0x498 —
/// the scorer, the man who laid it on, the side (1 the home side), the
/// score after it, its minute and its kind (5 an own goal, 0 a penalty,
/// 100 a penalty missed; above 100 the list shows no minute).
const GOALS: usize = 0x498;
const GOAL_AT: usize = 0x49c;
const GOAL: usize = 10;
const GOALS_MOST: usize = 30;
/// The stand-in's goals have no minute.
pub const NO_MINUTE: u8 = 0xff;
/// The events' count (+0x49a) and the marks: the ball's share (+0x604),
/// the verdict (+0x608), the rating (+0x60a), the playing time (+0x60c),
/// the TV's share (+0x60e) and its station (+0x60f: the country's slot
/// times eight and the station).
const EVENTS: usize = 0x49a;
const EVENT_AT: usize = 0x5c8;
const EVENT: usize = 6;
const SHARE: usize = 0x604;
const VERDICT: usize = 0x608;
const RATING: usize = 0x60a;
const MINUTES: usize = 0x60c;
const TV_SHARE: usize = 0x60e;
const STATION: usize = 0x60f;
/// The match's best man (`FUN_006fce12`).
const BEST: usize = 0x610;
/// A station not drawn yet (`FUN_006ef296`'s `local_8c9`).
const NO_STATION: u8 = 99;

/// A match the replica scored, as its record would hold it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Played {
    /// Home side first, by country and number.
    pub sides: [(u8, i16); 2],
    pub goals: [u8; 2],
    pub half: [u8; 2],
    /// +0x20: a league's matchday from 0, else the cup's calendar code.
    pub kind: u32,
    /// +0x0c: 0x10 a second leg, 0x80 extra time, 0x40 penalties.
    pub flags: u8,
    /// +0x08, +0x09: a second leg's first leg, the away side's goals
    /// first.
    pub leg: [u8; 2],
    pub attendance: i32,
    pub gate: i32,
    /// Each side's scorers, a man once for every goal.
    pub scorers: [Vec<u16>; 2],
    /// The reports' stations (+0x60f) the pre-match walk drew for a
    /// match it walked ([`stations`]), which also emptied the clubs' men
    /// of the match; none for a match it did not, whose stations are
    /// drawn as the report is written.
    pub stations: Option<[u8; 2]>,
    /// The referee the human side's club noted for the match (club
    /// +0xb4e, the match record's +0x44e), taken before the match's end
    /// notes the next one; none reads the club's as it stands.
    pub referee: Option<i16>,
    /// What the walk counted of a match it walked, on the record's own
    /// offsets ([`Counts`]); none for a match it did not.
    pub counts: Option<Counts>,
    /// The TV money each side's club took (+0x140, +0x334) and the share
    /// the TV took (+0x60e), both laid by the walk before the match
    /// (`FUN_006fb1d1`); nought for a match it did not walk.
    pub tv: [i32; 2],
    pub tv_share: u8,
    /// The walked match's record as the day's row holds it
    /// ([`crate::sim::Match::record`]), which the report's head copies
    /// whole; none for a match the walk did not play.
    pub record: Option<Vec<u8>>,
    /// The match's best man ([`crate::sim::Match::best_man`]).
    pub best: u16,
    /// The goals the walk listed as they fell ([`crate::sim::Match::goal_rows`]);
    /// none for a match it did not play, whose scorers stand listed instead.
    pub goal_rows: Option<Vec<crate::sim::GoalRow>>,
    /// The events the walk listed ([`crate::sim::Match::events`]); none
    /// for a match it did not play.
    pub events: Vec<crate::sim::Event>,
}

/// A walked match's figures the marks read off its record, each side's
/// at its offset and [`SIDE`] behind (the side's +0x39, +0x3d, +0x44,
/// +0xd4, +0xdc, +0xde): its plain chances (+0x95), the byte at +0x99
/// the verdict weighs, the men hurt off (+0xa0), its first cards
/// (+0x130), sendings-off (+0x138) and straight reds (+0x13a); and the
/// match's bookings (+0x45a). Besides, what the interview's facts read
/// of the engine's record (`FUN_0066177d`): the score at the clock's
/// marks (+0x14..+0x1b: 90, 10, 75 and 85 minutes, a byte each side),
/// and each side's style (+0x2e), talks (+0x34), bookings for the hard
/// fouls (+0x43), forwards hurt off (+0x45), own goals (+0x49), shots off
/// the post and the bar (+0x4c, +0x4d), foul marks (+0x4e), the eleven it
/// kicked off with (+0x54, a short each) and the kind each of them plays
/// (+0x78, a short each).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub chances: [u8; 2],
    pub fouls: [u8; 2],
    pub hurt: [u8; 2],
    pub cautions: [i16; 2],
    pub reds: [i16; 2],
    pub straight_reds: [i16; 2],
    pub bookings: i16,
    pub at_marks: [[u8; 2]; 4],
    pub styles: [u16; 2],
    pub talks: [u8; 2],
    pub hard_fouls: [u8; 2],
    pub forwards_hurt: [u8; 2],
    pub own_goals: [u8; 2],
    pub woodwork: [[u8; 2]; 2],
    pub foul_marks: [u16; 2],
    pub elevens: [[u16; 11]; 2],
    pub kinds: [[u8; 11]; 2],
}

impl Counts {
    pub fn of(m: &crate::sim::Match) -> Self {
        let [a, b] = &m.sides;
        Counts {
            chances: [a.chances, b.chances],
            fouls: [a.other_reds, b.other_reds],
            hurt: [a.hurt, b.hurt],
            cautions: [a.cautions[0], b.cautions[0]],
            reds: [a.reds, b.reds],
            straight_reds: [a.straight_reds, b.straight_reds],
            bookings: m.bookings,
            at_marks: [m.score90, m.score10, m.score75, m.score85],
            styles: [a.style, b.style],
            talks: [a.talks, b.talks],
            hard_fouls: [a.hard_fouls, b.hard_fouls],
            forwards_hurt: [a.forwards_hurt, b.forwards_hurt],
            own_goals: [a.own_goals, b.own_goals],
            woodwork: [[a.posts, a.bars], [b.posts, b.bars]],
            foul_marks: [a.foul_marks, b.foul_marks],
            elevens: [a.started, b.started],
            kinds: [a.started_kinds, b.started_kinds],
        }
    }
}

/// The human manager whose report a side's club keeps (`FUN_0063f525`:
/// the club's +0xb5 between 1 and 4).
fn keeper(records: &Records, (country, number): (u8, i16)) -> Option<u8> {
    let team = records.team(country.into(), u16::try_from(number).ok()?)?;
    (1..=4).contains(&team.human()).then(|| team.human())
}

/// The TV station a report names by its +0x60f (`FUN_006810fc`): the slot
/// of the country it broadcasts in, times eight, and its place among the
/// country's stations — the name at the head of its 0x32 bytes in the
/// country's block (`DAT_019fab6a`), none for a country the game does not
/// follow.
pub fn station_name(records: &Records, station: u8) -> Option<String> {
    let slot = usize::from(station >> 3);
    let country = records.countries.slot_country(slot + 1);
    if !records.globals.played(country) {
        return None;
    }
    station_in_slot(records, slot, usize::from(station & 3))
}

/// A country's station by its place among them (`FUN_006810fc` for the
/// country and the place), none for a country the game does not follow.
pub fn country_station(records: &Records, country: u8, place: usize) -> Option<String> {
    if !records.globals.played(i16::from(country)) {
        return None;
    }
    station_in_slot(records, usize::from(records.countries.slot(usize::from(country))), place)
}

fn station_in_slot(records: &Records, slot: usize, place: usize) -> Option<String> {
    const STATIONS_AT: usize = 0x2b9a - 0x20;
    const STATION_SIZE: usize = 0x32;
    const NAME: usize = 0x1c;
    let at = STATIONS_AT + place * STATION_SIZE;
    let block = records.block(&format!("0x19f7fd0[{slot}]"))?;
    Some(crate::records::text(block.get(at..at + NAME)?, NAME))
}

/// The human club of a match (the pre-match walk's +0x474, `FUN_00677428`
/// over both sides): the home side where it is a human's, else the away
/// side where that is (`FUN_00551818`); none for the computer's matches.
pub fn human_side(records: &Records, sides: [(u8, i16); 2]) -> Option<(u8, i16)> {
    sides.into_iter().find(|&(c, n)| crate::statistics::is_human(records, c, n))
}

/// The stations the reports of a match's human sides name, drawn before
/// the match (`FUN_006ef296`'s sixth loop, `FUN_006fc8c6` on each side
/// it marked, the home side first): a country the game follows — the
/// home side's for the home report, the away side's for the away one, the
/// other's where it is not followed (`FUN_00676c03`) — its slot times
/// eight and a throw of three; a second report of one country shares the
/// first's. A side not drawn for keeps 99.
pub fn stations(records: &Records, sides: [(u8, i16); 2], drawn: [bool; 2], random: &mut Random) -> [u8; 2] {
    let [(home, _), (away, _)] = sides;
    let slot = |c: u8| records.countries.slot(usize::from(c));
    let followed = |c: u8| records.globals.played(i16::from(c));
    let mut stations = [NO_STATION; 2];
    if drawn[0] {
        let from = if followed(home) { home } else { away };
        stations[0] = (random.below(3) as u8).wrapping_add(slot(from).wrapping_mul(8));
    }
    if drawn[1] {
        stations[1] = if home == away && stations[0] < NO_STATION {
            stations[0]
        } else {
            let from = if followed(away) { away } else { home };
            (random.below(3) as u8).wrapping_add(slot(from).wrapping_mul(8))
        };
    }
    stations
}

/// Write the reports of a match's human sides: emptied, the station
/// drawn (the walk's, for a match it walked), the match laid over the head, the scorers listed, the marks
/// reckoned. Whether a side kept one.
pub fn write(records: &mut Records, played: &Played, random: &mut Random) -> bool {
    let keepers = played.sides.map(|side| keeper(records, side));
    if keepers.iter().all(Option::is_none) {
        return false;
    }
    let walked = played.stations;
    let stations = walked.unwrap_or_else(|| stations(records, played.sides, keepers.map(|k| k.is_some()), random));
    let mut report = vec![0u8; REPORT_SIZE];
    match &played.record {
        Some(record) => {
            report[..record.len()].copy_from_slice(record);
            // The tie's second leg and its extra time, which the row's
            // record of a cup game carries beside the walk's.
            report[0xc] |= played.flags;
            // The TV's share stands in the report behind the record,
            // laid by the walk before the match (`FUN_006fb1d1`).
            report[TV_SHARE] = played.tv_share;
        }
        None => lay_record(&mut report, played),
    }
    lay_referee(&mut report, records, played.sides, played.referee);
    lay_goals(&mut report, played);
    // Before the match the walk empties the human clubs' men of the match
    // (`FUN_006faba0`), here for a match it did not walk; each goal names
    // its scorer to the other side's (`FUN_00740aad`'s `FUN_006fac42`).
    if walked.is_none() {
        for side in played.sides {
            crate::interview::clear_men(records, side);
        }
    }
    for (side, scorers) in played.scorers.iter().enumerate() {
        for &id in scorers {
            crate::interview::foe_scored(records, played.sides[1 - side], id);
        }
    }
    let marks = marks(&report, random);
    for (side, keeper) in keepers.into_iter().enumerate() {
        let Some(human) = keeper else { continue };
        let mut own = report.clone();
        own[STATION] = stations[side];
        own[SHARE..SHARE + 2].copy_from_slice(&marks.share.to_le_bytes());
        own[VERDICT..VERDICT + 2].copy_from_slice(&marks.verdict.to_le_bytes());
        own[RATING..RATING + 2].copy_from_slice(&marks.rating.to_le_bytes());
        own[MINUTES..MINUTES + 2].copy_from_slice(&marks.minutes.to_le_bytes());
        own[TV_SHARE] = marks.tv_share;
        own[BEST..BEST + 2].copy_from_slice(&played.best.to_le_bytes());
        if let Some(b) = records.block_mut(&format!("{REPORTS:#x}[{}]", human - 1))
            && let Some(slot) = b.get_mut(..REPORT_SIZE)
        {
            slot.copy_from_slice(&own);
        }
    }
    true
}

/// The match record's fields the stand-in knows, at their places.
fn lay_record(r: &mut [u8], p: &Played) {
    let [(hc, hn), (ac, an)] = p.sides;
    r[0] = hc;
    r[2..4].copy_from_slice(&hn.to_le_bytes());
    r[4] = ac;
    r[6..8].copy_from_slice(&an.to_le_bytes());
    r[8] = p.leg[0];
    r[9] = p.leg[1];
    r[0xc] = p.flags;
    r[0xe..0x10].copy_from_slice(&i16::from(p.goals[0]).to_le_bytes());
    r[0x10..0x12].copy_from_slice(&i16::from(p.goals[1]).to_le_bytes());
    r[0x12] = p.half[0];
    r[0x13] = p.half[1];
    r[0x1c] = (p.half[0].min(15) << 4) | p.half[1].min(15);
    // The flag byte carries the extra time and the penalties as well,
    // which the dialog's score names (`FUN_00554583`).
    r[0x1d] = PLAYED | (p.flags & (crate::sim::EXTRA | crate::sim::PENS));
    r[0x20..0x24].copy_from_slice(&p.kind.to_le_bytes());
    r[0x28..0x2a].copy_from_slice(&u16::from(hc).to_le_bytes());
    r[0x2a..0x2c].copy_from_slice(&hn.to_le_bytes());
    r[0x34..0x38].copy_from_slice(&p.attendance.to_le_bytes());
    r[0x3c..0x40].copy_from_slice(&p.gate.to_le_bytes());
    r[0x140..0x144].copy_from_slice(&p.tv[0].to_le_bytes());
    r[0x140 + SIDE..0x144 + SIDE].copy_from_slice(&p.tv[1].to_le_bytes());
    r[TV_SHARE] = p.tv_share;
    if let Some(c) = p.counts {
        for side in 0..2 {
            let at = side * SIDE;
            r[0x95 + at] = c.chances[side];
            r[0x99 + at] = c.fouls[side];
            r[0xa0 + at] = c.hurt[side];
            r[0x130 + at..0x132 + at].copy_from_slice(&c.cautions[side].to_le_bytes());
            r[0x138 + at..0x13a + at].copy_from_slice(&c.reds[side].to_le_bytes());
            r[0x13a + at..0x13c + at].copy_from_slice(&c.straight_reds[side].to_le_bytes());
            r[0x8a + at..0x8c + at].copy_from_slice(&c.styles[side].to_le_bytes());
            r[0x90 + at] = c.talks[side];
            r[0x9f + at] = c.hard_fouls[side];
            r[0xa1 + at] = c.forwards_hurt[side];
            r[0xa5 + at] = c.own_goals[side];
            r[0xa8 + at..0xaa + at].copy_from_slice(&c.woodwork[side]);
            r[0xaa + at..0xac + at].copy_from_slice(&c.foul_marks[side].to_le_bytes());
            for k in 0..11 {
                r[0xb0 + at + k * 2..0xb2 + at + k * 2].copy_from_slice(&c.elevens[side][k].to_le_bytes());
                r[0xd4 + at + k * 2..0xd6 + at + k * 2].copy_from_slice(&u16::from(c.kinds[side][k]).to_le_bytes());
            }
        }
        for (k, mark) in c.at_marks.iter().enumerate() {
            r[0x14 + k * 2..0x16 + k * 2].copy_from_slice(mark);
        }
        r[0x45a..0x45c].copy_from_slice(&c.bookings.to_le_bytes());
    }
}

/// The referees' records (`DAT_019f4ef8` + id × 0x34, saved from
/// `0x19f4ed8[id]`), 240 of them.
const REFEREES_AT: u32 = 0x19f4ed8;
const REFEREES: i16 = 240;
const REFEREE: usize = 0x44e;

/// The referee the schedule gave the match (`FUN_006cdbb9`): the one a
/// human side's club holds for its match (team +0x25a, as the page before
/// the match shows him), at +0x44e, his record unpacked around him as
/// `FUN_0063161e` hands it over — his first and last name (+0x44a,
/// +0x44c), his bytes 6 and 5 (+0x450, +0x451), his long at 0x10
/// (+0x454) and his byte 7 widened (+0x458).
fn lay_referee(r: &mut [u8], records: &Records, sides: [(u8, i16); 2], referee: Option<i16>) {
    let Some(team) = human_side(records, sides).and_then(|(c, n)| records.team(c.into(), u16::try_from(n).ok()?)) else {
        return;
    };
    let id = referee.unwrap_or_else(|| team.referee());
    r[REFEREE..REFEREE + 2].copy_from_slice(&id.to_le_bytes());
    let Some(b) = (1..=REFEREES)
        .contains(&id)
        .then(|| records.block(&format!("{REFEREES_AT:#x}[{id}]")))
        .flatten()
        .filter(|b| b.len() >= 0x14)
    else {
        return;
    };
    r[0x44a..0x44e].copy_from_slice(&b[0..4]);
    r[0x450] = b[6];
    r[0x451] = b[5];
    r[0x454..0x458].copy_from_slice(&b[0x10..0x14]);
    r[0x458..0x45a].copy_from_slice(&i16::from(b[7] as i8).to_le_bytes());
}

/// The goals: a walked match's as the engine listed them, else the
/// scorers, the home side's goals before the away side's, each with the
/// score after it.
fn lay_goals(r: &mut [u8], p: &Played) {
    let mut score = [0u8; 2];
    let mut count = 0;
    for g in p.goal_rows.iter().flatten().take(GOALS_MOST) {
        let at = GOAL_AT + count * GOAL;
        r[at..at + 2].copy_from_slice(&g.scorer.to_le_bytes());
        r[at + 2..at + 4].copy_from_slice(&g.assist.to_le_bytes());
        r[at + 4] = u8::from(g.first);
        r[at + 5] = g.score[0];
        r[at + 6] = g.score[1];
        r[at + 7] = g.minute;
        r[at + 8] = g.kind;
        count += 1;
    }
    for side in (0..2).filter(|_| p.goal_rows.is_none()) {
        for &id in &p.scorers[side] {
            if count == GOALS_MOST {
                break;
            }
            score[side] = score[side].saturating_add(1);
            let at = GOAL_AT + count * GOAL;
            r[at..at + 2].copy_from_slice(&id.to_le_bytes());
            r[at + 4] = u8::from(side == 0);
            r[at + 5] = score[0];
            r[at + 6] = score[1];
            r[at + 8] = NO_MINUTE;
            count += 1;
        }
    }
    r[GOALS..GOALS + 2].copy_from_slice(&(count as i16).to_le_bytes());
    let events = &p.events[..p.events.len().min(crate::sim::EVENTS)];
    for (k, e) in events.iter().enumerate() {
        let at = EVENT_AT + k * EVENT;
        r[at] = e.kind;
        r[at + 1] = e.minute;
        r[at + 2..at + 4].copy_from_slice(&e.man.to_le_bytes());
        r[at + 4..at + 6].copy_from_slice(&e.value.to_le_bytes());
    }
    r[EVENTS..EVENTS + 2].copy_from_slice(&(events.len() as i16).to_le_bytes());
}

/// The marks `FUN_00550f29` reckons, the same in both sides' reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub share: i16,
    pub verdict: i16,
    pub rating: i16,
    pub minutes: i16,
    pub tv_share: u8,
}

/// The marks of a match from its record (`FUN_00550f29`): the rating by
/// the chances (+0x95, +0x289) and goals, a hard match's cards (yellows
/// +0x130, second yellows +0x138 thrice, reds +0x13a five times, both
/// sides) lowering it; the playing time sixty minutes less the cards, the
/// stoppages (+0xa7) and three for every injury (+0xa0), at least 45; the
/// ball's share 52 and the chances' difference and a draw below seven;
/// the verdict by the fouls (+0x99) and the whistles (+0x45a); the TV's
/// share drawn where it paid (+0x140) — a national side's by its stage
/// (+0x26). A match not played gets the blank marks.
pub fn marks(r: &[u8], random: &mut Random) -> Marks {
    let word = |at: usize| i16::from_le_bytes([r[at], r[at + 1]]);
    let byte = |at: usize| i16::from(r[at]);
    let below = |random: &mut Random, n: u32| random.below(n) as i16;
    let cards = word(0x130) + word(0x138) * 3 + word(0x13a) * 5 + word(0x130 + SIDE) + word(0x138 + SIDE) * 3 + word(0x13a + SIDE) * 5;
    let chances = byte(0x95) + byte(0x95 + SIDE);
    let [home, away] = [word(0xe), word(0x10)];
    let goals = home + away;
    let calm = cards < 0xb;
    let (class, rating) = if chances < 0x14 && (goals < 7 || home < 2 || away < 2) {
        if chances < 0x10 && goals < 6 {
            if chances < 0xc && goals < 4 {
                if chances < 8 && goals < 3 {
                    if chances < 5 && goals < 2 {
                        (6, if calm { below(random, 2) + 0xd } else { 0xc })
                    } else {
                        (5, if calm { 0xb } else { 10 })
                    }
                } else {
                    (4, if calm { below(random, 3) + 7 } else { 6 })
                }
            } else {
                (3, below(random, 3) + 3)
            }
        } else {
            (2, 2)
        }
    } else {
        (1, below(random, 2))
    };
    let stopped = word(0x130) + word(0x138) + word(0x13a) + word(0x130 + SIDE) + word(0x138 + SIDE) + word(0x13a + SIDE);
    let minutes = (0x3c - stopped - byte(0xa7) - byte(0xa7 + SIDE) - (byte(0xa0) + byte(0xa0 + SIDE)) * 3).max(0x2d);
    let share = below(random, 7) + 0x34 + byte(0x95) - byte(0x95 + SIDE);
    let whistles = word(0x45a).max(1);
    let (fouls, foe_fouls) = (byte(0x99), byte(0x99 + SIDE));
    let fouled = fouls + foe_fouls;
    let league = u32::from_le_bytes([r[0x20], r[0x21], r[0x22], r[0x23]]) & 0x7f00_0000 < 0x3f;
    let verdict = if fouls + 2 < foe_fouls && home == away + 1 && league {
        0
    } else if foe_fouls + 2 < fouls && away == home + 1 && league {
        1
    } else if fouls + 4 < foe_fouls {
        2
    } else if foe_fouls + 4 < fouls {
        3
    } else if class >= 5 && fouled == 0 {
        4
    } else if class == 1 && fouled > 3 && fouled * 10 / whistles > 6 {
        5
    } else if whistles < 5 {
        if fouled < 2 { below(random, 4) + 6 } else { below(random, 3) + 10 }
    } else if whistles < 10 {
        if fouled < 2 {
            below(random, 3) + 0xd
        } else if fouled < 5 {
            below(random, 3) + 0x10
        } else {
            below(random, 3) + 0x13
        }
    } else if fouled < 2 {
        below(random, 5) + 0x16
    } else if fouled < 6 {
        below(random, 4) + 0x1b
    } else {
        below(random, 4) + 0x1f
    };
    let paid = i32::from_le_bytes([r[0x140], r[0x141], r[0x142], r[0x143]]);
    let tv_share = if word(2) == NATIONAL {
        (below(random, 10) + 0x32 + word(0x26) * 5) as u8
    } else if paid > 0 && r[TV_SHARE] == 0 {
        (below(random, 10) + 0x32) as u8
    } else if paid == 0 {
        0
    } else {
        r[TV_SHARE]
    };
    if r[0x1d] & NOT_PLAYED != 0 {
        return Marks { share: 0, verdict: 6, rating: 0xe, minutes: 0, tv_share };
    }
    Marks { share, verdict, rating, minutes, tv_share }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Save A's report of Union's 2:0 at Hertha (matchday 3): its
    /// counters give the rating 11 — five chances and one, two goals, no
    /// cards — and the playing time 58 off its two stoppages; one foul
    /// and two whistles leave the verdict to a draw of four from six.
    #[test]
    fn the_marks_follow_the_record_counters() {
        let mut r = vec![0u8; REPORT_SIZE];
        r[0xe] = 2;
        r[0x20] = 2;
        r[0x95] = 5;
        r[0x95 + SIDE] = 1;
        r[0x99 + SIDE] = 1;
        r[0xa7] = 1;
        r[0xa7 + SIDE] = 1;
        r[0x45a] = 2;
        r[0x136] = 1;
        let mut random = Random::new(7);
        let m = marks(&r, &mut random);
        assert_eq!(m.rating, 0xb);
        assert_eq!(m.minutes, 58);
        assert!((6..10).contains(&m.verdict), "{m:?}");
        assert!((56..63).contains(&m.share), "{m:?}");
        assert_eq!(m.tv_share, 0);
    }

    /// A goalless match of no counters is the calmest class: a rating
    /// of 13 or 14, the full sixty minutes, and the verdict 4.
    #[test]
    fn a_match_without_counters_rates_by_its_goals() {
        let mut r = vec![0u8; REPORT_SIZE];
        let mut random = Random::new(3);
        let m = marks(&r, &mut random);
        assert!((13..15).contains(&m.rating), "{m:?}");
        assert_eq!((m.minutes, m.verdict), (60, 4));
        r[0xe] = 3;
        r[0x10] = 1;
        let m = marks(&r, &mut random);
        assert!((3..6).contains(&m.rating), "four goals are the third class: {m:?}");
        assert!((6..10).contains(&m.verdict), "{m:?}");
        r[0xe] = 5;
        let m = marks(&r, &mut random);
        assert_eq!(m.rating, 2, "six goals are the second class");
    }

    /// A walked match's record, which its report's head copies whole: a
    /// league game's goals copied to +0x08/+0x09 by the walk's end, a
    /// second leg's to +0x0a/+0x0b the other way round behind the first
    /// leg's, the stands' crowds, the men who played — the eleven, then
    /// those who came on — and the computer coach's talk at the break.
    #[test]
    fn a_walked_match_lays_its_whole_record() {
        let mut m = crate::sim::Match { ids: [14, 9, 14, 84], goals: [3, 1], kind: 5, ..Default::default() };
        m.stands = [10525, 7011, 10525, 10525];
        m.home_crowd = 37479;
        m.sides[0].started = [0x71a; 11];
        m.sides[0].came_on[0] = 0x731;
        m.sides[0].break_talk = 3;
        let r = m.record();
        assert_eq!(r.len(), crate::sim::RECORD);
        assert_eq!((r[8], r[9], r[0xa], r[0xb]), (3, 1, 0, 0));
        assert_eq!(i32::from_le_bytes(r[0x44..0x48].try_into().unwrap()), 7011);
        assert_eq!(i32::from_le_bytes(r[0x50..0x54].try_into().unwrap()), 37479);
        assert_eq!(u16::from_le_bytes([r[0xea + 22], r[0xeb + 22]]), 0x731);
        assert_eq!(r[0xa3], 3);
        let second = crate::sim::Match { kind: 0x8000_0000, leg: [2, 0], ..m };
        let r = second.record();
        assert_eq!((r[8], r[9], r[0xa], r[0xb]), (2, 0, 1, 3));
    }

    /// A walked match's goals stand in the order they fell, each with its
    /// assister, minute and kind, and its events behind them; the
    /// stand-in's scorers do not join them.
    #[test]
    fn a_walked_match_lists_its_goals_as_they_fell() {
        use crate::sim::{Event, GoalRow};
        let rows = vec![
            GoalRow { scorer: 0x71a, assist: 0x720, first: false, score: [0, 1], minute: 12, kind: 3 },
            GoalRow { scorer: 0x731, assist: 0, first: true, score: [1, 1], minute: 47, kind: 5 },
        ];
        let played = Played {
            scorers: [vec![0x731], vec![0x71a]],
            goal_rows: Some(rows),
            events: vec![Event { kind: 4, minute: 57, man: 0x730, value: 24 }],
            ..Default::default()
        };
        let mut r = vec![0u8; REPORT_SIZE];
        lay_goals(&mut r, &played);
        assert_eq!(i16::from_le_bytes([r[GOALS], r[GOALS + 1]]), 2);
        assert_eq!(&r[GOAL_AT..GOAL_AT + 9], &[0x1a, 7, 0x20, 7, 0, 0, 1, 12, 3]);
        assert_eq!(&r[GOAL_AT + GOAL..GOAL_AT + GOAL + 9], &[0x31, 7, 0, 0, 1, 1, 1, 47, 5]);
        assert_eq!(i16::from_le_bytes([r[EVENTS], r[EVENTS + 1]]), 1);
        assert_eq!(&r[EVENT_AT..EVENT_AT + EVENT], &[4, 57, 0x30, 7, 24, 0]);
    }
}
