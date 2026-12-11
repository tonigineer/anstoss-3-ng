//! The cup results after the matchday (dialog 161, `CPokalNachSpieltag`):
//! which national cups played a round today, and which drew the next one.
//!
//! At the matchday's end (`FUN_007108d3`) `FUN_0062eac3` empties the day's
//! cup block at `0xa3b488` (`FUN_0062dd51`) and walks the main country,
//! then each further played country, by the code its first league row
//! holds for the day (`FUN_00698f51`): a national cup's day (0x40 in the
//! top bits, either leg) notes its round (the low six bits) under the
//! country's slot on the results page (`0xa3b490`) — a further country's
//! only from its cup's first round on (the cup's +0x26). Once every
//! pairing of the round stands decided (0x08, `FUN_006d130a`; a round
//! before the first counts as done), a round below the final draws the
//! next (`FUN_006cdfb7`, the replica's [`crate::matches::round_after_day`]
//! calling it from here) and notes it on the draw page (`0xa3b4c4`, one
//! up). With anything noted, event 0xc9 follows from the season's 42nd
//! day, or before it with the preparation normal (`DAT_00b5d152`, 5);
//! `FUN_0052b2bf` copies the block into the dialog (`FUN_0062e6c5`) and
//! opens it with "Pokalergebnisse" on (byte 9 of the options,
//! `DAT_00b5d145`).
//!
//! Before it `FUN_0062dfa3` does the same for the European cups
//! ([`europe`]), from the first calendar row's code: it empties the
//! block, notes the rounds a European day played and drew, and posts the
//! event itself, so their page opens on its own, before the national
//! cups'.
//!
//! Left out — but for the league cup's next round drawn by its deciding
//! day (`0x80000` on the code, `FUN_006ceedc`, likewise drawn from
//! [`day`]) —: the league cup's own round notes (0x01, held apart at
//! `0xa3b49a`), the supercup (0x30) and the
//! relegation games (0x10, `FUN_0062e9b7`; the set-up `FUN_0062e8fb`
//! they share the row with stands for country 0x18 in [`crate::promotion`])
//! on the same row, the European supercup's and the club world cup's days
//! (0x60000000 and 0x70000000 on the first row, `0xa3b4ae` and
//! `0xa3b4b0`), the internationals (`FUN_0062f34f`), which fill the other
//! parts of the block and open the dialog by the same event. Behind the
//! results, the entries at `0xa3b4f8` open each human's club's prize
//! dialogs (120 and 341, [`crate::cycle::dialogs::CUP_PRIZES`] and
//! [`crate::cycle::dialogs::CUP_BONUS`], `FUN_0052b2bf`).
//!
//! The draw page opens the draw's window (dialog 338, `CDiAuslosung`) over
//! a national cup's round the first time it shows it ([`opens_draw`]),
//! which draws the order its ties come up in ([`draw_order`]).

use crate::calendar::Calendar;
use crate::europe_entry::{CHAMPIONS, ENTRANTS, INTERTOTO_TIES, UEFA_CUP, UEFA_TIES};
use crate::opponent::{CUPS_AT, PAIRING, PAIRINGS, cup_pairings};
use crate::records::Records;
use crate::statistics::{self, CupPairing, pairing};

/// The block's slots: one a played country, by its slot.
pub const SLOTS: usize = 5;
/// The final, the last round: no round is drawn behind it.
pub const FINAL_ROUND: i16 = 6;
/// A national cup's day on the country's first league row.
const CUP_CODE: u32 = 0x4000_0000;
const KIND: u32 = 0x7f00_0000;
const ROUND: u32 = 0x3f;
/// A pairing decided (`FUN_004197ea`).
const DECIDED: u8 = 0x08;
/// England's league cup day on its first row (0x01 in the top bits).
const LEAGUE_CUP: u32 = crate::matches::LEAGUE_CUP_CODE;
/// The cup's first round (+0x26 of the cup object).
const FIRST_ROUND: usize = 0x26 - 0x20;
const MODE: usize = 0x24 - 0x20;
/// From this day on the event follows every cup day (`0x29 <
/// DAT_00b5cbd4`); before it only with the preparation normal.
const SHOWN_FROM: usize = 42;
const NORMAL_PREPARATION: u8 = 5;
/// "Pokalergebnisse": the dialog's switch among the options at
/// `0xb5d13c` (`DAT_00b5d145`).
const SWITCH: usize = 0x09;

/// The day's block: the national cups' part by slot, the round played
/// today (`0xa3b490`, the results page) and the round drawn behind it
/// (`0xa3b4c4`, the draw page); and the European cups', each its round
/// played and drawn: the Champions League (`0xa3b488`, `0xa3b4bc`), the
/// UEFA cup (`0xa3b48c`, `0xa3b4c0`) and the Intertoto (`0xa3b48e`,
/// `0xa3b4c2`). −1 where none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CupDay {
    pub results: [i16; SLOTS],
    pub draws: [i16; SLOTS],
    pub champions: [i16; 2],
    pub uefa: [i16; 2],
    pub intertoto: [i16; 2],
}

impl Default for CupDay {
    fn default() -> Self {
        Self { results: [-1; SLOTS], draws: [-1; SLOTS], champions: [-1; 2], uefa: [-1; 2], intertoto: [-1; 2] }
    }
}

impl CupDay {
    /// Whether the page holds a round (`FUN_0052c679`'s and OK's tests).
    pub fn any(&self, draw: bool) -> bool {
        let page = if draw { &self.draws } else { &self.results };
        page.iter().any(|&r| r >= 0) || self.european(draw)
    }

    /// Whether the page holds a European round: then the dialog takes
    /// its European picture (`FUN_0052c679`).
    pub fn european(&self, draw: bool) -> bool {
        let at = usize::from(draw);
        [self.champions, self.uefa, self.intertoto].iter().any(|p| p[at] >= 0)
    }
}

/// The first row's European day (either leg) and the return leg's bit
/// with it, the Intertoto's day (`FUN_0062dfa3`).
const EUROPEAN: u32 = 0x5000_0000;
const EUROPEAN_RETURN: u32 = 0xd000_0000;
const LEG_KIND: u32 = 0xff00_0000;
const INTERTOTO: u32 = 0x2000_0000;
/// The Intertoto plays from the second season on (`DAT_00b5cbc8`).
const INTERTOTO_FROM: u16 = 2;

/// The European cups' part of the day's block as `FUN_0062dfa3` notes
/// it, once the day's games are played and drawn
/// ([`crate::europe_day::play_day`]); `None` where the dialog does not
/// open. A European day's code (the low six bits) names the round each
/// cup played: the Champions League's qualifiers on 0–1, its first group
/// stage on 2–7 with the UEFA cup's qualifiers, first and second rounds
/// two days each, the second stage on 8–13 with the UEFA cup's third
/// round and last sixteen, both cups' quarter- and semi-finals on 14–17,
/// the UEFA final on 0x16, the Champions League's on 0x18. A return day
/// notes the rounds it drew behind it; the Intertoto's days 1–6 its
/// rounds, two days each, the return days 2 and 4 the next drawn.
pub fn europe(records: &Records, calendar: &Calendar, day: usize) -> Option<CupDay> {
    let code = calendar.entry(0, day);
    let round = (code & ROUND) as i16;
    let mut noted = CupDay::default();
    let intertoto = records.globals.seasons() >= INTERTOTO_FROM;
    if code & KIND == EUROPEAN {
        let (champions, uefa) = match round {
            0 | 1 => (0, -1),
            2..=7 => (1, round / 2 - 1),
            8 | 9 => (2, 3),
            10 | 11 => (2, -1),
            12 | 13 => (2, 4),
            14 | 15 => (5, 5),
            16 | 17 => (6, 6),
            0x16 => (-1, 7),
            0x18 => (7, -1),
            _ => (-1, -1),
        };
        noted.champions[0] = champions;
        noted.uefa[0] = uefa;
    } else if code & KIND == INTERTOTO && (1..7).contains(&round) && intertoto {
        noted.intertoto[0] = (round - 1) / 2;
    }
    if code & LEG_KIND == EUROPEAN_RETURN {
        let (champions, uefa) = match round {
            1 => (1, -1),
            3 => (-1, 1),
            5 => (-1, 2),
            7 => (2, 3),
            9 => (-1, 4),
            0xd | 0xf => (round / 2 - 1, round / 2 - 1),
            0x11 => (7, 7),
            _ => (-1, -1),
        };
        noted.champions[1] = champions;
        noted.uefa[1] = uefa;
    } else if code & KIND == INTERTOTO && intertoto && (round == 2 || round == 4) {
        noted.intertoto[1] = round / 2;
    }
    let globals = &records.globals;
    let shown = day >= SHOWN_FROM || globals.preparation() == NORMAL_PREPARATION;
    ((noted.any(false) || noted.any(true)) && shown && globals.game_options()[SWITCH] == 1).then_some(noted)
}

/// The Champions League's rounds' first pairings (`FUN_0041e4f4`, the
/// object's +0xf48 … +0xf58): the qualifiers from 0, the group stages',
/// the quarter-finals', the semi-finals' and the final's; behind the
/// final its own number and one.
fn champions_start(cl: &[u8], round: i16) -> usize {
    let at = |field: usize| long(cl, field - 0x20);
    match round {
        0 => 0,
        1 => at(0xf48),
        2 | 4 => at(0xf4c),
        5 => at(0xf50),
        6 => at(0xf54),
        8 => at(0xf58) + 1,
        _ => at(0xf58),
    }
}

fn long(b: &[u8], at: usize) -> usize {
    b.get(at..at + 4).map_or(0, |w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize)
}

fn pairings_in(b: Option<&[u8]>, first: usize, from: usize, to: usize) -> Vec<CupPairing> {
    let Some(b) = b else { return Vec::new() };
    (from..to).filter_map(|q| b.get(first + q * PAIRING..first + (q + 1) * PAIRING)).map(pairing).collect()
}

/// A knock-out round of the Champions League as its page lists it
/// (`FUN_0052de26`): its pairings from the round's first to the next's.
pub fn champions_round(records: &Records, round: i16) -> Vec<CupPairing> {
    let cl = records.block(CHAMPIONS);
    let Some(b) = cl else { return Vec::new() };
    pairings_in(cl, 0, champions_start(b, round), champions_start(b, round + 1))
}

/// A row of a group's table (0x14 bytes, [`crate::europe_groups`]): the
/// club, its games, points, goals for and against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupRow {
    pub country: u8,
    pub number: i16,
    pub games: i16,
    pub points: i16,
    pub goals: (i16, i16),
}

/// A group as its page shows it (`FUN_0052d806`): its games, each match
/// day's two in order, and its table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub games: Vec<CupPairing>,
    pub table: [GroupRow; 4],
}

/// The groups `groups` of a group stage (1 or 2: eight groups or four):
/// a group's games on match day d at the stage's first game + 2·g +
/// 2·d·(groups), two a day over six days; its table at 0xb62 or 0xde2,
/// 0x50 a group.
pub fn champions_groups(records: &Records, stage: i16, groups: std::ops::Range<usize>) -> Vec<Group> {
    let Some(b) = records.block(CHAMPIONS) else { return Vec::new() };
    let (count, tables, first) = if stage == 1 { (8, 0xb62, 0xf48) } else { (4, 0xde2, 0xf4c) };
    let first = long(b, first - 0x20);
    let word = |at: usize| b.get(at..at + 2).map_or(0, |w| i16::from_le_bytes([w[0], w[1]]));
    groups
        .map(|g| {
            let games = (0..6)
                .flat_map(|d| (0..2).map(move |k| first + g * 2 + d * count * 2 + k))
                .filter_map(|q| b.get(q * PAIRING..(q + 1) * PAIRING))
                .map(pairing)
                .collect();
            let mut table = [GroupRow::default(); 4];
            for (slot, row) in table.iter_mut().enumerate() {
                let at = tables + g * 0x50 + slot * 0x14;
                *row = GroupRow {
                    number: word(at),
                    country: word(at + 2) as u8,
                    games: word(at + 6),
                    points: word(at + 8),
                    goals: (word(at + 0xa), word(at + 0xc)),
                };
            }
            Group { games, table }
        })
        .collect()
}

/// The UEFA cup's qualifiers, 41 pairings — 44 from the second season,
/// with the Intertoto's winners —, its final one, every other round its
/// pairings to the next round's first (`FUN_0052e719`, the starts at the
/// object's +0x20).
pub fn uefa_round(records: &Records, round: i16) -> Vec<CupPairing> {
    let cup = records.block(UEFA_CUP);
    let Some(b) = cup else { return Vec::new() };
    let Ok(r) = usize::try_from(round) else { return Vec::new() };
    let from = long(b, 4 * r);
    let count = match r {
        0 if records.globals.seasons() >= INTERTOTO_FROM => 44,
        0 => 41,
        7 => 1,
        _ => long(b, 4 * (r + 1)).saturating_sub(from),
    };
    pairings_in(cup, UEFA_TIES, from, from + count)
}

/// The Intertoto's rounds' pairings (`0x87724c`: 12, 12 and 6, from
/// 0x8e8172 on, `FUN_0052e958`).
const INTERTOTO_STARTS: [usize; 4] = [0, 12, 24, 30];

pub fn intertoto_round(records: &Records, round: i16) -> Vec<CupPairing> {
    let Some(r) = usize::try_from(round).ok().filter(|&r| r + 1 < INTERTOTO_STARTS.len()) else { return Vec::new() };
    pairings_in(records.block(ENTRANTS), INTERTOTO_TIES, INTERTOTO_STARTS[r], INTERTOTO_STARTS[r + 1])
}

/// The day's national cups as `FUN_0062eac3` notes them, once the day's
/// games are played — and once through, the round's next drawn at the
/// matchday's very end ([`crate::matches::round_after_day`], the league
/// cup's deciding day likewise); `None` where the dialog does not open.
pub fn day(
    records: &mut Records,
    calendar: &Calendar,
    day: usize,
    random: &mut crate::random::Random,
) -> Option<CupDay> {
    let mut noted = CupDay::default();
    let main = records.globals.main_country();
    let further = records.globals.more_countries();
    let more = usize::try_from(records.globals.more_count()).unwrap_or(0).min(further.len());
    let countries: Vec<i16> = std::iter::once(main).chain(further[..more].iter().copied()).collect();
    let shown = day >= SHOWN_FROM || records.globals.preparation() == NORMAL_PREPARATION;
    let open = records.globals.game_options()[SWITCH] == 1;
    for country in countries {
        let Ok(nation) = u16::try_from(country) else { continue };
        let Some(row) = calendar.row(nation, 0) else { continue };
        let code = calendar.entry(row, day);
        let kind = code & KIND;
        if kind != CUP_CODE && kind != LEAGUE_CUP {
            continue;
        }
        let slot = usize::from(records.countries.slot(usize::from(nation)));
        if slot >= SLOTS {
            continue;
        }
        let round = (code & ROUND) as i16;
        if kind == CUP_CODE {
            let Some(cup) = records.block(&format!("{CUPS_AT:#x}[{slot}]")) else { continue };
            let first = cup.get(FIRST_ROUND..FIRST_ROUND + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
            if country != main && round < first {
                continue;
            }
            noted.results[slot] = round;
            if decided(cup, round, first) && round < FINAL_ROUND {
                noted.draws[slot] = round + 1;
            }
        }
        // The next round drawn, the national cup's round through or the
        // league cup's code deciding (`FUN_006cdfb7` and `FUN_006ceedc`,
        // both `FUN_006d0ed0`); its own tests inside.
        crate::matches::round_after_day(records, calendar, nation, code, random);
    }
    ((noted.any(false) || noted.any(true)) && shown && open).then_some(noted)
}

/// A draw the season start's overviews show (dialog 420,
/// `CSaisonstartAuslosungen`, `OnClicked_IDC_SAISONS_AUSL_AUSWAHL`): its
/// items open the cup results' draw page with one round noted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeasonDraw {
    /// "Nationale Pokale" (`FUN_0052bdf7`): each played country's cup,
    /// slot by slot up to `DAT_00b5cbae`, at its first round (the cup's
    /// +0x26) where that is 0, 1 or 2.
    National,
    /// "UI-Cup" (`FUN_0052c10b`): the Intertoto's first round, from the
    /// second season on.
    Intertoto,
    /// "CL-Quali" (`FUN_0052c181`): the Champions League's qualifiers.
    Champions,
}

/// The day the overviews' item hands the cup results (+0xfb0, +0xfa4
/// and +0xf98 of `CPokalNachSpieltag`, the rest −1 as its constructor
/// `FUN_0052c31b` leaves them); `None` for the Intertoto in the first
/// season, whose item stays dimmed (`FUN_0053ac75`).
pub fn season_start(records: &Records, draw: SeasonDraw) -> Option<CupDay> {
    let mut noted = CupDay::default();
    match draw {
        SeasonDraw::National => {
            let played = usize::try_from(records.globals.more_count()).unwrap_or(0) + 1;
            for slot in 0..played.min(SLOTS) {
                let Some(cup) = records.block(&format!("{CUPS_AT:#x}[{slot}]")) else { continue };
                let first = cup.get(FIRST_ROUND..FIRST_ROUND + 2).map_or(-1, |b| i16::from_le_bytes([b[0], b[1]]));
                if (0..=2).contains(&first) {
                    noted.draws[slot] = first;
                }
            }
        }
        SeasonDraw::Intertoto if records.globals.seasons() < INTERTOTO_FROM => return None,
        SeasonDraw::Intertoto => noted.intertoto[1] = 0,
        SeasonDraw::Champions => noted.champions[1] = 0,
    }
    Some(noted)
}

/// Whether every pairing of the round stands decided (`FUN_006d130a`):
/// a round before the cup's first is.
fn decided(cup: &[u8], round: i16, first: i16) -> bool {
    if round < first {
        return true;
    }
    let mode = usize::from(cup.get(MODE).copied().unwrap_or(0)).min(5);
    let Some((start, count)) = usize::try_from(round).ok().and_then(|r| cup_pairings(mode, r)) else {
        return true;
    };
    (start..start + count).all(|q| cup.get(PAIRINGS + q * PAIRING + 0xc).is_some_and(|&f| f & DECIDED != 0))
}

/// Whether the draw page opens the draw's window over a national cup's
/// round, the first time it shows the cup (`FUN_0052eb17`, 0x52ee02 to
/// 0x52ef4c, the page's flag by slot at +0x1006 set either way): never for
/// the final, only for more than one tie and with the 3D graphics on
/// (`DAT_00b5d149`).
pub fn opens_draw(records: &Records, round: i16, ties: usize) -> bool {
    round != FINAL_ROUND && ties > 1 && crate::render::graphics(records)
}

/// The order the draw's window brings a round's ties up in, by their
/// place in the round (`FUN_0047b3de` at 0x47b63a, `FUN_00675630` into
/// +0xf40): none for fewer than two ties or more than 32, where the
/// window closes before it draws.
pub fn draw_order(ties: usize, random: &mut crate::random::Random) -> Option<Vec<usize>> {
    (2..=32).contains(&ties).then(|| crate::cup_draw::order(ties, random))
}

/// The final's pairing in the record, its 62nd at +0x390 — the init of
/// the way into the final reads both sides from it, +0x392 and +0x396,
/// wherever the mode's last row puts the final (`FUN_005cb3fb` before
/// it asks the rounds table).
const FINAL_PAIRING: usize = PAIRINGS + crate::opponent::HIGHEST_PAIRING * PAIRING;

/// The two clubs of the final, home and away side as the record's fixed
/// final pairing keeps them (`FUN_005cb3fb`, +0x392 and +0x396): the
/// finalists the way-into-the-final dialog names at its top.
pub fn final_couple(records: &Records, slot: usize) -> Option<CupPairing> {
    let cup = records.block(&format!("{CUPS_AT:#x}[{slot}]"))?;
    Some(pairing(cup.get(FINAL_PAIRING..FINAL_PAIRING + PAIRING)?))
}

/// The pairing a finalist played in a round (`CWegInsFinale::FUN_006d153f`
/// over the cup record): none before the cup's first round (+0x26), else
/// among the round's pairings — its place and count by the mode's row of
/// the table at `0x8a5e10` — the one holding the club on either side,
/// the club by its number alone.
pub fn finalist_tie(records: &Records, slot: usize, round: i16, club: i16) -> Option<CupPairing> {
    let cup = records.block(&format!("{CUPS_AT:#x}[{slot}]"))?;
    let first = cup.get(FIRST_ROUND..FIRST_ROUND + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    (round >= first)
        .then(|| statistics::cup_pairings(records, slot, round))?
        .into_iter()
        .find(|p| p.home == club || p.away == club)
}

/// Whether the day's walk opens the way into the final's dialog, and for
/// which country (`FUN_006e37b4` in the day's step `FUN_00710839`): over
/// the laid row in its order, the first national cup tie whose cup slot
/// is one of the human clubs' and whose pairing's place `kind & 0x3f` is
/// the mode's final row start ends the scan — one dialog for the day,
/// named for the cup's country (`DAT_00a321f8` = `DAT_00ae5d8e[slot]`).
/// The mask is what leaves modes whose final row starts beyond 0x3f —
/// the two-pairing systems — forever unshown.
pub fn road_to_final(records: &Records, calendar: &Calendar, day: usize) -> Option<u8> {
    let humans: Vec<usize> = statistics::human_clubs(records)
        .into_iter()
        .map(|(country, _)| usize::from(records.countries.slot(usize::from(country))))
        .collect();
    crate::matches::cup_kinds(records, calendar, day).into_iter().find(|&kind| {
        let slot = usize::try_from((kind & 0xf00) >> 8).unwrap_or_default();
        humans.contains(&slot)
            && records.block(&format!("{CUPS_AT:#x}[{slot}]")).is_some_and(|cup| {
                let mode = cup.get(MODE..MODE + 2).map_or(0, |b| usize::try_from(i16::from_le_bytes([b[0], b[1]])).unwrap_or(0));
                cup_pairings(mode, FINAL_ROUND as usize)
                    .is_some_and(|(start, _)| usize::try_from(kind & ROUND).unwrap_or_default() == start)
            })
    }).map(|kind| {
        let slot = usize::try_from((kind & 0xf00) >> 8).unwrap_or_default();
        u8::try_from(records.countries.slot_country(slot + 1)).unwrap_or_default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_draw_window_orders_two_to_thirty_two_ties() {
        let mut random = crate::random::Random::from_state(12345, 67890);
        assert_eq!(draw_order(1, &mut random), None);
        assert_eq!(draw_order(33, &mut random), None);
        let mut order = draw_order(16, &mut random).unwrap();
        order.sort_unstable();
        assert_eq!(order, (0..16).collect::<Vec<_>>());
    }

    #[test]
    fn a_page_holds_a_round_where_a_slot_names_one() {
        let mut day = CupDay::default();
        assert!(!day.any(false) && !day.any(true));
        day.results[3] = 1;
        assert!(day.any(false) && !day.any(true));
        day.draws[0] = 2;
        assert!(day.any(true));
        // A European round alone holds a page too, and takes the picture.
        let mut day = CupDay::default();
        day.uefa[1] = 1;
        assert!(day.any(true) && day.european(true) && !day.any(false) && !day.european(false));
    }

    #[test]
    fn a_round_stands_decided_once_each_pairing_is() {
        let mut cup = vec![0u8; PAIRINGS + 64 * PAIRING];
        cup[MODE] = 0;
        let (start, count) = cup_pairings(0, 1).unwrap();
        for q in start..start + count {
            cup[PAIRINGS + q * PAIRING + 0xc] = 0x28;
        }
        assert!(decided(&cup, 1, 1));
        cup[PAIRINGS + start * PAIRING + 0xc] = 0x20;
        assert!(!decided(&cup, 1, 1));
        // A round before the cup's first counts as done.
        assert!(decided(&cup, 1, 2));
    }
}
