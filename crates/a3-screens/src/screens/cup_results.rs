//! The cup results after the matchday (dialog 161, `CPokalNachSpieltag`):
//! the day's national cup rounds, then on OK the rounds drawn behind them
//! (`OnClicked_IDC_POKAL_NACH_OK`; it opens on the draw where no result
//! stands, `FUN_0052c679`). The page lists its cups (`FUN_0052c84e`), "Nat.
//! Pokal" with the country's letters each, and the bar below steps
//! through them (`OnHScroll`, `FUN_00531b69`), the cup's name beside it.
//! A cup's round (`FUN_0052eb17`) names itself in the caption — the
//! page's title, the round, "Nationaler Pokal" and the country, the
//! final's title cut to "ANSTOSS 3 -" — and lists its pairings: a blue
//! line "%s gegen %s" of the two sides' leagues wherever their classes
//! change (the table at `0x876ed0`), an empty one between, and each tie
//! with both clubs, their leagues ("%s Liga", "Amat."), the legs played
//! and "n.V." or "n.E." (`FUN_0052e430`), red where a human's club plays
//! (`FUN_0052c252`). The day's cups are [`a3_core::cup_results`].
//!
//! The European cups come first on the list: the Champions League by its
//! name — twice, "(1)" and "(2)", in the first group stage, its groups
//! A–D and E–H —, the UEFA cup by its name, then "UI-Cup". A cup's page
//! (`FUN_0052de26`, `FUN_0052e719`, `FUN_0052e958`) names the title, the
//! round and the cup in the caption and lists its ties as the national
//! cup's with the clubs' countries' letters for their leagues, red with a
//! human's club, blue with one of a played country's (`FUN_0052c2a6`); a
//! group stage (`FUN_0052d806`) lists each group under "Gruppe %i:" in
//! blue, its games played, and below them its table, rank, club,
//! games, points, goal difference and goals. With any European round on
//! it the dialog takes the European picture (`FUN_0052c679`).
//!
//! The draw page opens the draw's window over a national cup's round the
//! first time it shows the cup (dialog 338, [`super::cup_draw`]), where
//! [`a3_core::cup_results::opens_draw`] says so.
//!
//! Not built: the other competitions the original lists after the
//! national cups, and the European supercup's and club world cup's pages.

use std::collections::HashMap;

use a3_core::cup_results::{self as cups, CupDay, FINAL_ROUND, Group, SLOTS};
use a3_core::records::Records;
use a3_core::statistics::{self, CupPairing};
use a3_files::rch::{Align, Dialog};

use super::discipline::CAPTION_ID;
use super::youth_tables::set_columns;
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::controls::bitmap::Picture;
use crate::controls::slider;
use crate::game::Game;
use crate::pointer::Target;
use crate::view::View;

pub const CUP_RESULTS: u16 = a3_core::cycle::dialogs::CUP_RESULTS;
use a3_core::cycle::dialogs::CUP_DRAW;
const OK: u16 = 2762;
const LIST: u16 = 2763;
const BAR: u16 = 4778;
const CUP_NAME: u16 = 5656;
/// IDS_POKAL_NACH_ERGEBNISSE, _AUSLOSUNG, and the final's
/// IDS_POKAL_NACH_ANSTOSS2.
const RESULTS_TITLE: u16 = 0xb4c;
const DRAW_TITLE: u16 = 0xb43;
const FINAL_TITLE: u16 = 0xe52;
/// IDS_POKAL_NACH_NATPOKAL in the caption, IDS_POKALNACH_NATPOKAL beside
/// the bar with the country's letters ("%s %s", the table at `0xae5768`).
const NATIONAL_CUP: u16 = 0xb52;
const CUP_LABEL: u16 = 0x616;
/// The rounds' names by their number (`0x886198`): Runde 1 for 0 and 1,
/// Runde 2, Achtelfinale, Viertelfinale, Halbfinale, Finale.
pub(super) const ROUND_NAMES: [u16; 8] = [0xb45, 0xb45, 0xb46, 0xb47, 0xb48, 0xb49, 0xb4a, 0xb4a];
/// "%s Liga" with the class's ordinal, "Amat." from class 10 on.
const WHICH_LEAGUE: u16 = 0xc45;
const AMATEURS: u16 = 0xb41;
const AMATEUR_CLASS: i32 = 10;
/// "%s gegen %s", the lower league's name first (`0xae636e`).
const LEAGUE_AGAINST: u16 = 0x1048;
const EXTRA_TIME: u16 = 0x761;
const PENALTIES: u16 = 0x762;
/// Which pair of classes a line of ties belongs to, by the two sides'
/// classes up to 4 (`0x876ed0`).
const PAIRS: [[u8; 5]; 5] =
    [[0, 1, 2, 3, 4], [1, 5, 6, 7, 8], [2, 6, 9, 10, 11], [3, 7, 10, 12, 13], [4, 8, 11, 13, 14]];
const CLASSES: i32 = 4;
/// The list's eight columns (`FUN_007a941f` with `0x886230` and
/// `0x886250`): the home side, the away side, each leg's goals right in
/// twenty pixels before their ":", the note.
const COLUMNS: [(u16, u16); 8] =
    [(50, 0), (220, 0), (0x8190, 20), (420, 0), (0x81c2, 20), (470, 0), (490, 0), (550, 0)];
/// The classes' line is one column of its own from the first column's
/// start (`FUN_007a94db` with one tab of `0x886270`).
const PAIR_LEFT: f32 = 50.0;
/// A human's tie red (0xff), the classes' line blue (0xff0000).
pub(super) const OWN_INK: [u8; 3] = [255, 0, 0];
const PAIR_INK: [u8; 3] = [0, 0, 255];

/// The European cups' rounds by their number on the Champions League's
/// page (`0x8862c0`, the draw's `0x8862ec` the same) and the UEFA cup's
/// (`0x88631c`, its third round "Runde 2" as well); the Intertoto's page
/// names only "UI-Cup".
const CHAMPIONS_ROUNDS: [u16; 8] = [0xb44, 0xb4b, 0xb4b, 0xb4b, 0xb4b, 0xb48, 0xb49, 0xb4a];
const UEFA_ROUNDS: [u16; 8] = [0xb44, 0xb45, 0xb46, 0xb46, 0xb47, 0xb48, 0xb49, 0xb4a];
const INTERTOTO: u16 = 0xb55;
const INTERTOTO_LABEL: u16 = 0x610;
/// "Gruppe %i:", a group's line over its games.
const GROUP: u16 = 0xc44;
/// A group's table rows' own columns (`0x8861f8`): the rank centred in
/// twenty pixels, the club, games and points right in thirty, the goal
/// difference and the goals for right in twenty, the goals against.
const TABLE_COLUMNS: [(u16, u16); 7] =
    [(0x402d, 0x14), (0x46, 0), (0x80dc, 0x1e), (0x80fa, 0x1e), (0x8118, 0x14), (0x812c, 0x14), (0x140, 0)];
/// A played country's club blue.
const PLAYED_INK: [u8; 3] = [0, 0, 255];
/// The dialog's picture with a European round on it (`FUN_007a12fc(0xa8b)`),
/// over the whole screen.
const EUROPEAN_PICTURE: u16 = 0xa8b;
const BACKDROP: u16 = 9949;

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&CUP_RESULTS) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
    let whole = a3_files::rch::Control {
        kind: a3_files::rch::Kind::Bitmap,
        rect: bevy_math::Rect::new(0.0, 0.0, 640.0, 480.0),
        align: Align::Left,
        text: String::new(),
        id: Some(BACKDROP),
        font: a3_files::rch::PLAIN_FONT,
        ink: [0; 3],
    };
    dialog.controls.insert(0, whole);
}

/// A cup on the page's list (+0x101c): the Champions League (kind 1)
/// with which half of its first stage's groups, the UEFA cup (3), the
/// Intertoto (4), a national cup by its slot (100 on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Champions(usize),
    Uefa,
    Intertoto,
    National(usize),
}

/// The list holds five cups at most.
const ENTRIES: usize = 5;

#[derive(Default)]
pub struct CupResults {
    day: CupDay,
    /// The draw's page (+0xf94), else the results'.
    draw: bool,
    /// The page's cups (+0x101c).
    cups: Vec<Entry>,
    /// The page's title (+0x1010), which a final overwrites.
    title: u16,
    /// The national cups the draw page has shown, by slot (+0x1006).
    drawn: [bool; SLOTS],
    /// The draw's window to open over the page as it opens.
    pending: Option<Request>,
}

impl CupResults {
    /// The page (`FUN_0052c84e`): its cups, the European ones first, the
    /// bar over them, the first shown; the draw's window it opens over it.
    fn fill(&mut self, cx: &Cx, view: &mut View) -> Option<Request> {
        let dialog = cx.dialog;
        self.title = if self.draw { DRAW_TITLE } else { RESULTS_TITLE };
        let at = usize::from(self.draw);
        let rounds = if self.draw { &self.day.draws } else { &self.day.results };
        self.cups.clear();
        match self.day.champions[at] {
            1 => self.cups.extend([Entry::Champions(1), Entry::Champions(2)]),
            r if r >= 0 => self.cups.push(Entry::Champions(1)),
            _ => {}
        }
        if self.day.uefa[at] >= 0 {
            self.cups.push(Entry::Uefa);
        }
        if self.cups.len() < ENTRIES && self.day.intertoto[at] >= 0 {
            self.cups.push(Entry::Intertoto);
        }
        for s in 0..SLOTS {
            if self.cups.len() < ENTRIES && rounds[s] >= 0 {
                self.cups.push(Entry::National(s));
            }
        }
        if let Some(c) = control(dialog, BAR) {
            let n = self.cups.len() as i32;
            let handle = slider::handle_for(&dialog.controls[c], n);
            if let Some(value) = view.value_mut(c) {
                value.range = if n < 1 { (5, 5) } else { (0, n - 1) };
                value.value = value.range.0;
                value.handle = Some(handle);
            }
            view.controls[c].hidden = n < 1;
        }
        self.show(cx, view, 0)
    }

    /// The bar's cup: its name beside the bar, its round in the list; on
    /// the draw page, a national cup's first time, the draw's window it
    /// opens over the page (`FUN_0052eb17`).
    fn show(&mut self, cx: &Cx, view: &mut View, at: usize) -> Option<Request> {
        let &entry = self.cups.get(at)?;
        let Entry::National(slot) = entry else {
            self.show_european(cx, view, entry);
            return None;
        };
        let (game, dialog) = (cx.game, cx.dialog);
        let records = cx.state.records.as_ref()?;
        // The slot's country (`DAT_00ae5d8e`, from the main one's).
        let country = usize::try_from(records.countries.slot_country(slot + 1)).unwrap_or(0);
        let letters = game.world.nation_codes.get(country).cloned().unwrap_or_default();
        set(view, dialog, CUP_NAME, format!("{} {letters}", game.text(CUP_LABEL)));
        let rounds = if self.draw { &self.day.draws } else { &self.day.results };
        let round = rounds[slot];
        if round >= FINAL_ROUND {
            self.title = FINAL_TITLE;
        }
        let mut draw = None;
        if self.draw && !self.drawn[slot] && round != FINAL_ROUND {
            self.drawn[slot] = true;
            let ties = statistics::cup_pairings(records, slot, round).len();
            if cups::opens_draw(records, round, ties) {
                draw = Some(Request::with(CUP_DRAW, Args::CupDraw { slot: slot as u8, round }));
            }
        }
        let name = ROUND_NAMES.get(usize::try_from(round).unwrap_or(0)).map_or("", |&t| game.text(t));
        let caption = format!(
            "{} {name} {} {}",
            game.text(self.title),
            game.text(NATIONAL_CUP),
            game.world.nation(country as u16)
        );
        set(view, dialog, CAPTION_ID, caption);
        let Some(c) = control(dialog, LIST) else { return draw };
        set_columns(view, c, &COLUMNS);
        let (rows, inks, spans) = rows(game, records, slot, country, round);
        if let Some(list) = view.list_mut(c) {
            list.span_left = spans.iter().map(|&s| if s { PAIR_LEFT } else { 0.0 }).collect();
            list.row_columns.clear();
            list.rows = rows;
            list.inks = inks;
            list.spans = spans;
            list.selected = None;
            list.scroll = 0;
        }
        draw
    }
}

impl CupResults {
    /// A European cup's round (`FUN_0052de26`, `FUN_0052e719`,
    /// `FUN_0052e958`): its name beside the bar, the title, the round and
    /// the cup in the caption, its ties or groups in the list.
    fn show_european(&self, cx: &Cx, view: &mut View, entry: Entry) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let at = usize::from(self.draw);
        let [champions, uefa] = records.countries.cup_names();
        let round_name = |names: &[u16; 8], round: i16| {
            usize::try_from(round).ok().and_then(|r| names.get(r)).map_or("", |&t| game.text(t))
        };
        let title = game.text(self.title);
        let (label, caption, lines) = match entry {
            Entry::Champions(half) => {
                let round = self.day.champions[at];
                let label = if round == 1 { format!("{champions} ({half})") } else { champions.clone() };
                let caption = format!("{title} {} {champions}", round_name(&CHAMPIONS_ROUNDS, round));
                let lines = match round {
                    1 => groups(game, records, &cups::champions_groups(records, 1, (half - 1) * 4..half * 4), (half - 1) * 4),
                    2 => groups(game, records, &cups::champions_groups(records, 2, 0..4), 0),
                    _ => ties(game, records, &cups::champions_round(records, round)),
                };
                (label, caption, lines)
            }
            Entry::Uefa => {
                let round = self.day.uefa[at];
                let caption = format!("{title} {} {uefa}", round_name(&UEFA_ROUNDS, round));
                (uefa.clone(), caption, ties(game, records, &cups::uefa_round(records, round)))
            }
            _ => {
                let round = self.day.intertoto[at];
                let caption = format!("{title} {}", game.text(INTERTOTO));
                let label = game.text(INTERTOTO_LABEL).to_owned();
                (label, caption, ties(game, records, &cups::intertoto_round(records, round)))
            }
        };
        set(view, dialog, CUP_NAME, label);
        set(view, dialog, CAPTION_ID, caption);
        let Some(c) = control(dialog, LIST) else { return };
        set_columns(view, c, &COLUMNS);
        if let Some(list) = view.list_mut(c) {
            list.span_left = lines.iter().map(|_| 0.0).collect();
            list.spans = lines.iter().map(|l| l.kind == Line::Span).collect();
            list.row_columns = lines.iter().map(|l| (l.kind == Line::Table).then(table_columns)).collect();
            list.inks = lines.iter().map(|l| l.ink).collect();
            list.rows = lines.into_iter().map(|l| l.text).collect();
            list.selected = None;
            list.scroll = 0;
        }
    }
}

/// How a European page's line is set: in the list's columns, as one
/// across the row from its left edge (a group's name, `0x886278`), or
/// in a table row's own (`0x8861f8`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    Columns,
    Span,
    Table,
}

struct Shown {
    text: String,
    ink: Option<[u8; 3]>,
    kind: Line,
}

fn table_columns() -> (Vec<f32>, Vec<Option<(Align, f32)>>) {
    let tabs = TABLE_COLUMNS.iter().map(|&(x, _)| f32::from(x & 0x3fff)).collect();
    let aligns = TABLE_COLUMNS
        .iter()
        .map(|&(x, w)| match x & 0xc000 {
            0x4000 => Some((Align::Centre, f32::from(w))),
            0x8000 => Some((Align::Right, f32::from(w))),
            _ => None,
        })
        .collect();
    (tabs, aligns)
}

/// A club's ink: red a human's (`FUN_00677428`), blue a played
/// country's (`FUN_00676c03`), else the list's.
fn ink(records: &Records, sides: &[(u8, i16)]) -> Option<[u8; 3]> {
    let human = |&(c, n): &(u8, i16)| {
        u16::try_from(n).ok().and_then(|n| records.team(c.into(), n)).is_some_and(|t| t.human() > 0)
    };
    let globals = &records.globals;
    let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
    let played = |&(c, _): &(u8, i16)| {
        let c = i16::from(c);
        globals.main_country() == c || globals.more_countries()[..more].contains(&c)
    };
    if sides.iter().any(human) {
        Some(OWN_INK)
    } else if sides.iter().any(played) {
        Some(PLAYED_INK)
    } else {
        None
    }
}

fn letters(game: &Game, country: u8) -> String {
    game.world.nation_codes.get(usize::from(country)).cloned().unwrap_or_default()
}

/// A European tie as `FUN_0052e26e` writes it: "%s (%s)\t- %s (%s)\t%s\t%s\t%s",
/// each club with its country's letters, each leg "%d\t:%d" where it
/// stands, else a tab, and "n.E." or "n.V." (`FUN_00531906`).
fn ties(game: &Game, records: &Records, pairings: &[CupPairing]) -> Vec<Shown> {
    let leg = |leg: Option<(u8, u8)>| leg.map_or_else(|| "\t".to_owned(), |(a, b)| format!("{a}\t:{b}"));
    pairings
        .iter()
        .map(|p| {
            let note = if p.penalties {
                game.text(PENALTIES)
            } else if p.extra_time {
                game.text(EXTRA_TIME)
            } else {
                ""
            };
            let text = format!(
                "{} ({})\t- {} ({})\t{}\t{}\t{note}",
                game.club_name(Some(records), p.home_country, p.home),
                letters(game, p.home_country),
                game.club_name(Some(records), p.away_country, p.away),
                letters(game, p.away_country),
                leg(p.first),
                leg(p.second)
            );
            let ink = ink(records, &[(p.home_country, p.home), (p.away_country, p.away)]);
            Shown { text, ink, kind: Line::Columns }
        })
        .collect()
}

/// A group stage's groups as `FUN_0052d806` lists them: "Gruppe %i:" in
/// blue, the games played ("%s (%s)\t- %s (%s)\t%d\t:%d\t"), an empty
/// line, the table ("%d.\t%s (%s)\t%d\t%d\t%d\t%d\t:%d\t"), another.
fn groups(game: &Game, records: &Records, groups: &[Group], first: usize) -> Vec<Shown> {
    let mut lines = Vec::new();
    let line = |text: String, ink: Option<[u8; 3]>, kind: Line| Shown { text, ink, kind };
    let name = |c: u8, n: i16| format!("{} ({})", game.club_name(Some(records), c, n), letters(game, c));
    for (g, group) in groups.iter().enumerate() {
        let number = format!("{}", first + g + 1);
        lines.push(line(game.text(GROUP).replacen("%i", &number, 1), Some(PAIR_INK), Line::Span));
        for p in &group.games {
            let Some((a, b)) = p.first else { continue };
            let text = format!("{}\t- {}\t{a}\t:{b}\t", name(p.home_country, p.home), name(p.away_country, p.away));
            let ink = ink(records, &[(p.home_country, p.home), (p.away_country, p.away)]);
            lines.push(line(text, ink, Line::Columns));
        }
        lines.push(line(String::new(), None, Line::Columns));
        for (rank, row) in group.table.iter().enumerate() {
            let (scored, conceded) = row.goals;
            let text = format!(
                "{}.\t{}\t{}\t{}\t{}\t{scored}\t:{conceded}\t",
                rank + 1,
                name(row.country, row.number),
                row.games,
                row.points,
                scored - conceded
            );
            lines.push(line(text, ink(records, &[(row.country, row.number)]), Line::Table));
        }
        lines.push(line(String::new(), None, Line::Columns));
    }
    lines
}

/// The round's lines (`FUN_0052eb17`): the ties in their order, a line of
/// their classes before each new pair of them, an empty one between.
fn rows(
    game: &Game,
    records: &Records,
    slot: usize,
    country: usize,
    round: i16,
) -> (Vec<String>, Vec<Option<[u8; 3]>>, Vec<bool>) {
    let (mut rows, mut inks, mut spans) = (Vec::new(), Vec::new(), Vec::new());
    let mut pair = None;
    for p in statistics::cup_pairings(records, slot, round) {
        let [home, away] = [(p.home_country, p.home), (p.away_country, p.away)]
            .map(|(c, n)| class(records, c, n).min(CLASSES) as usize);
        let now = PAIRS[home][away];
        if pair != Some(now) {
            if pair.is_some() {
                rows.push(String::new());
                inks.push(None);
                spans.push(false);
            }
            let name = |place: usize| records.countries.league_name(country, place);
            let line = game
                .text(LEAGUE_AGAINST)
                .replacen("%s", &name(home.min(away)), 1)
                .replacen("%s", &name(home.max(away)), 1);
            rows.push(line);
            inks.push(Some(PAIR_INK));
            spans.push(true);
            pair = Some(now);
        }
        rows.push(tie(game, records, &p));
        let own = human(records, p.home_country, p.home) || human(records, p.away_country, p.away);
        inks.push(own.then_some(OWN_INK));
        spans.push(false);
    }
    (rows, inks, spans)
}

/// A tie as `FUN_0052e430` writes it: "%s (%s)\t- %s (%s)\t%s\t%s\t%s",
/// each leg "%d\t:%d" where it stands, else a tab.
fn tie(game: &Game, records: &Records, p: &CupPairing) -> String {
    let league = |c: u8, n: i16| league(game, records, c, n);
    let leg = |leg: Option<(u8, u8)>| leg.map_or_else(|| "\t".to_owned(), |(a, b)| format!("{a}\t:{b}"));
    let note = if p.penalties {
        game.text(PENALTIES)
    } else if p.extra_time {
        game.text(EXTRA_TIME)
    } else {
        ""
    };
    format!(
        "{} ({})\t- {} ({})\t{}\t{}\t{note}",
        game.club_name(Some(records), p.home_country, p.home),
        league(p.home_country, p.home),
        game.club_name(Some(records), p.away_country, p.away),
        league(p.away_country, p.away),
        leg(p.first),
        leg(p.second)
    )
}

/// Whether a human runs the club (`FUN_00677428`).
pub(super) fn human(records: &Records, country: u8, number: i16) -> bool {
    u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)).is_some_and(|t| t.human() > 0)
}

/// A club's league as a tie names it: "%s Liga" with its class's
/// ordinal, "Amat." from class 10 on.
pub(super) fn league(game: &Game, records: &Records, country: u8, number: i16) -> String {
    let class = class(records, country, number);
    if class < AMATEUR_CLASS {
        game.text(WHICH_LEAGUE).replacen("%s", &format!("{}.", class + 1), 1)
    } else {
        game.text(AMATEURS).to_owned()
    }
}

/// A club's class (`FUN_0063e388`): in a country of the first kind by its
/// level as `FUN_006755b8` counts it — the main country's to the third
/// (England's the fourth), every other's the first, no league one deeper
/// —, an amateur club after the teams 10; in one of the second kind its
/// level; else 0.
fn class(records: &Records, country: u8, number: i16) -> i32 {
    let c = usize::from(country);
    let teams = records.countries.team_count(c);
    let level = || {
        u16::try_from(number).ok().and_then(|n| records.team(country.into(), n)).map_or(AMATEUR_CLASS, |t| i32::from(t.level()))
    };
    let by_level = |level: i32| {
        let main = records.globals.main_country();
        if i16::from(country) == main {
            level.min(if main == 0x10 { 3 } else { 2 })
        } else if level > 0 {
            0
        } else {
            level
        }
    };
    match records.countries.kind(c) {
        1 if number < 0 || number >= teams => AMATEUR_CLASS,
        1 => match level() {
            AMATEUR_CLASS => by_level(AMATEUR_CLASS) + 1,
            level => by_level(level),
        },
        2 if number < teams => level(),
        2 => AMATEUR_CLASS,
        _ => 0,
    }
}

impl Screen for CupResults {
    fn ids(&self) -> &[u16] {
        &[CUP_RESULTS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::CupResults(day) = args else { return };
        self.day = day;
        self.draw = !day.any(false);
        self.drawn = [false; SLOTS];
        if let Some(c) = control(dialog, BACKDROP) {
            let european = day.european(false) || day.european(true);
            view.controls[c].hidden = !european;
            view.set_picture(c, european.then(|| Picture::graphic(EUROPEAN_PICTURE)));
        }
        self.pending = self.fill(cx, view);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            // OK turns from the results to the draw where one stands.
            Target::Button(c) if control(dialog, OK) == Some(c) => {
                if !self.draw && self.day.any(true) {
                    self.draw = true;
                    self.fill(cx, view).map_or(Outcome::Stay, Outcome::Popup)
                } else {
                    Outcome::Close(Reply::Ok)
                }
            }
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. }
                if control(dialog, BAR) == Some(c) =>
            {
                let at = view.value(c).map_or(0, |v| v.value);
                self.show(cx, view, usize::try_from(at).unwrap_or(0)).map_or(Outcome::Stay, Outcome::Popup)
            }
            _ => Outcome::Stay,
        }
    }

    fn shown(&mut self, _: &mut Cx, _: &mut View) -> Outcome {
        self.pending.take().map_or(Outcome::Stay, Outcome::Popup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classes_pair_up_as_the_table_has_them() {
        // Symmetric, every pair once, from 0 to 14.
        let mut seen = [false; 15];
        for a in 0..5 {
            for b in 0..5 {
                assert_eq!(PAIRS[a][b], PAIRS[b][a]);
                seen[usize::from(PAIRS[a][b])] = true;
            }
        }
        assert!(seen.iter().all(|&s| s));
    }
}
