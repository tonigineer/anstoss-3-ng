//! The match screen (dialog 203, `CSpielBildschirm`) in text mode or with
//! the goal boxes: the day's human matches as the minutes pass
//! ([`a3_core::live`]). Its left side is a page for their number, one
//! match on dialog 478 (`CSpiel1`, filled by `FUN_00542270`): the
//! matchday, the crowd, both clubs and the score, each side's way of
//! playing — a computer side's without its spinner, its label a dash —
//! and both elevens with their grades and goals. On its right the
//! competition the sidebar shows (6114), the clock (3012) and the
//! display's sliders and buttons. Under these the sidebar of a league
//! (dialog 485, `CSpielRechtsLiga`, filled by `FUN_0056d32f` each time
//! the screen is drawn anew): the league's games of the day with their
//! scores so far, and its table as they would leave it, the human clubs
//! red. On a cup's day the cup's sidebar instead (dialog 486,
//! `CSpielRechtsPokal`, filled by `FUN_0056de4e`): the day's games of
//! its country, or of its kind, with their scores so far.
//!
//! Under the elevens its commentary (6066, [`super::commentary`]): what
//! the walk posted as the minutes pass — the kick-offs, half time and the
//! end called out, each minute, each goal with its scorer. The elevens
//! show each man's grade and goals as the walk last laid them, the
//! plain chances under the score (6482).
//!
//! The screen stands from the kick-off to the 45th minute, where the
//! breaks at half time come up, and is asked for again for the second
//! half, to the 90th. Each minute's posts come piece by piece at the
//! human's text speed ([`super::commentary::Step`]), the walk waiting
//! until they are out (`FUN_00733717`); then the minute stands as long
//! as the human's speed of play has it (`FUN_006f46bd`), the last of the
//! half too. The choice of another competition, the pages for two to
//! four matches, the sliders and buttons wait.

use std::collections::HashMap;

use a3_core::live::{Lined, LiveMatch, Sidebar};
use a3_core::matches::Fixture;
use a3_core::opponent::League;
use a3_files::rch::{Align, Control, Dialog, Kind};
use bevy_math::{Rect, Vec2};

use super::announcement::{MATCHDAY_TEXT, ROUNDS, ordinal};
use super::commentary::{Commentary, Step};
use super::finances::count;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

pub const MATCH_SCREEN: u16 = a3_core::cycle::dialogs::MATCH_SCREEN;
/// The page of one match, where the screen puts it (`FUN_005558ff`:
/// 0, 0, 0x17e × 0x1e0), on its own picture.
const PAGE: u16 = 478;
const PAGE_AT: Vec2 = Vec2::ZERO;
const PAGE_PICTURE: u16 = 3012;
const PAGE_BACKDROP: u16 = 9949;
/// The page's controls (`FUN_00542270`).
const MATCHDAY: u16 = 6402;
const CROWD: u16 = 6407;
const NAMES: [u16; 2] = [6049, 6062];
const SCORE: u16 = 6063;
const SECOND_SCORE: u16 = 6482;
const BRACKETED: u16 = 6265;
const TACTIC_LABELS: [u16; 2] = [6088, 6089];
const TACTICS: [u16; 2] = [6090, 6091];
const SPINS: [u16; 2] = [6094, 6092];
const ELEVENS: [u16; 2] = [6064, 6065];
const TEXT: u16 = 6066;
/// The frame's: the competition's name, the clock, "Bitte warten!".
const COMPETITION: u16 = 6114;
const CLOCK: u16 = 3012;
const WAIT: u16 = 6266;
/// The league's sidebar, where the screen puts it (`FUN_005558ff`:
/// 0x17e, 0x15, 0x102 × 0x153), on its own picture; its games and its
/// table (`FUN_0056d091`, `FUN_0056cdc2`).
const SIDEBAR: u16 = 485;
const SIDEBAR_AT: Vec2 = Vec2::new(382.0, 21.0);
const SIDEBAR_SIZE: Vec2 = Vec2::new(258.0, 339.0);
const SIDEBAR_BACKDROP: u16 = 9948;
const SIDEBAR_PICTURE: u16 = 3091;
const GAMES: u16 = 6067;
const TABLE: u16 = 2996;
/// The cup's sidebar, in the league's place (`FUN_005558ff`), on its own
/// picture: its games (`FUN_0056d6f4`, `FUN_0056d9e6`), in the list that
/// shares the league's table's id.
const CUP_SIDEBAR: u16 = 486;
const CUP_BACKDROP: u16 = 9947;
const CUP_PICTURE: u16 = 3090;
/// The cup's games' columns (`FUN_007a941f` with 0x88947c and 0x889494),
/// narrower from 29 games on, where the scrollbar comes (0x88944c and
/// 0x889464): home, "-", away, the home goals right in twelve pixels,
/// ":", the away goals.
const CUP_COLUMNS: [[(u16, u16); 6]; 2] = [
    [(0, 0), (110, 0), (113, 0), (0x80df, 12), (236, 0), (239, 0)],
    [(0, 0), (100, 0), (103, 0), (0x80cb, 12), (216, 0), (218, 0)],
];
const CUP_NARROW: usize = 0x1d;
/// A human club's row in the table (`FUN_007a90c1` with 0xff).
const RED: [u8; 3] = [255, 0, 0];
/// A computer side's label and a man's grade before he has one (the
/// strings at 0x887dc4 and 0x887dd8 the page sets), the score's start.
const DASH: &str = "-";
const NIL: &str = "0:0";
/// A man who goes by his nickname (`FUN_006feb4d`'s bit).
const NICKNAME: u32 = 0x8000_0000;
/// The breaks come at the 45th minute, the match ends at the 90th.
const HALF: i16 = 45;
const FULL: i16 = 90;

/// The page of one match follows the frame's controls in its place, its
/// picture under it, and the league's sidebar likewise, then the cup's.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(page) = dialogs.get(&PAGE).cloned() else { return };
    let sidebars = [(SIDEBAR, SIDEBAR_BACKDROP), (CUP_SIDEBAR, CUP_BACKDROP)].map(|(id, under)| (dialogs.get(&id).cloned(), under));
    let Some(dialog) = dialogs.get_mut(&MATCH_SCREEN) else { return };
    for (sidebar, under) in sidebars {
        let Some(sidebar) = sidebar else { continue };
        let shift = SIDEBAR_AT - sidebar.frame.map_or(Vec2::ZERO, |frame| frame.min);
        dialog.controls.insert(0, backdrop(under, Rect::from_corners(SIDEBAR_AT, SIDEBAR_AT + SIDEBAR_SIZE)));
        dialog.controls.extend(sidebar.controls.iter().cloned().map(|mut c| {
            c.rect = Rect::from_corners(c.rect.min + shift, c.rect.max + shift);
            c
        }));
    }
    let origin = page.frame.map_or(Vec2::ZERO, |frame| frame.min);
    let shift = PAGE_AT - origin;
    let size = page.frame.map_or(Vec2::new(382.0, 480.0), |frame| frame.size());
    dialog.controls.insert(0, backdrop(PAGE_BACKDROP, Rect::from_corners(PAGE_AT, PAGE_AT + size)));
    dialog.controls.extend(page.controls.iter().cloned().map(|mut c| {
        c.rect = Rect::from_corners(c.rect.min + shift, c.rect.max + shift);
        c
    }));
}

/// A picture under a child dialog's controls.
fn backdrop(id: u16, rect: Rect) -> Control {
    Control {
        kind: Kind::Bitmap,
        rect,
        align: Align::Left,
        text: String::new(),
        id: Some(id),
        font: a3_files::rch::PLAIN_FONT,
        ink: [0; 3],
    }
}

/// The competition the sidebar shows: the human's match's
/// (`FUN_005558ff` picks its entry, `FUN_00556e8b` shows the league's
/// sidebar for an entry of the code nought, else the cup's).
fn shown(m: &LiveMatch) -> Option<Sidebar> {
    let home = m.sides[0].0;
    match m.fixture? {
        Fixture::League { level, .. } => Some(Sidebar::League(u16::from(home), level)),
        Fixture::Cup { code } => Sidebar::of(code, false, home, 0),
    }
}

/// The cup's list: the second control of the table's id, after the
/// league's sidebar.
fn cup_list(dialog: &Dialog) -> Option<usize> {
    (0..dialog.controls.len()).filter(|&c| dialog.controls[c].id == Some(TABLE)).nth(1)
}

/// The cup's games' columns for so many games: where each starts and how
/// it sits.
fn cup_columns(games: usize) -> (Vec<f32>, Vec<Option<(Align, f32)>>) {
    let columns = &CUP_COLUMNS[usize::from(games >= CUP_NARROW)];
    let tabs = columns.iter().map(|&(x, _)| f32::from(x & 0x3fff)).collect();
    let aligns = columns
        .iter()
        .map(|&(x, w)| match x & 0xc000 {
            0x4000 => Some((Align::Centre, f32::from(w))),
            0x8000 => Some((Align::Right, f32::from(w))),
            _ => None,
        })
        .collect();
    (tabs, aligns)
}

/// "4. Spieltag " for a league's match, "DFB-Pokal 1. Runde" for a cup's
/// (`FUN_0054d7fc`, its two parts as "%s %s").
fn matchday(cx: &Cx, m: &LiveMatch) -> String {
    let game = cx.game;
    match m.fixture {
        Some(Fixture::League { matchday, .. }) => {
            let day = game.text(MATCHDAY_TEXT).replacen("%d", &matchday.to_string(), 1).replacen("%s", ".", 1);
            format!("{day} ")
        }
        Some(Fixture::Cup { code }) => {
            let cup = cx.state.records.as_ref().and_then(|r| r.national_cup_name(m.sides[0].0)).unwrap_or_default();
            let round = ROUNDS.get((code & 0x3f) as usize).map(|&id| game.text(id)).unwrap_or_default();
            format!("{cup} {round}")
        }
        None => String::new(),
    }
}

/// The competition the sidebar opens on (`FUN_005552be`'s first entry):
/// the league's name, or the national cup's.
fn competition(cx: &Cx, m: &LiveMatch) -> String {
    let Some(records) = cx.state.records.as_ref() else { return String::new() };
    match m.fixture {
        Some(Fixture::League { level, .. }) => {
            League::of(records, m.sides[0].0.into(), level).map(|l| l.name()).unwrap_or_default()
        }
        Some(Fixture::Cup { .. }) => records.national_cup_name(m.sides[0].0).unwrap_or_default(),
        None => String::new(),
    }
}

/// A man as the elevens name him: "Rönnow, F.", the one name he has, or
/// the nickname he goes by ("Rômulo").
fn man(cx: &Cx, id: u16) -> String {
    let Some(records) = cx.state.records.as_ref() else { return String::new() };
    let Some(player) = records.player(id) else { return String::new() };
    if player.shown() & NICKNAME != 0 {
        return records.name(player.nickname()).to_owned();
    }
    let last = records.name(player.last_name());
    match records.name(player.first_name()).chars().next() {
        Some(initial) if !last.is_empty() => format!("{last}, {initial}."),
        Some(_) => records.name(player.first_name()).to_owned(),
        None => last.to_owned(),
    }
}

#[derive(Default)]
pub struct MatchScreen {
    /// The minute played, and the time since the last step; the half's
    /// last.
    minute: i16,
    timer: f32,
    end: i16,
    /// How long a minute stands.
    minute_secs: f32,
    /// The commentary's steps, those shown, the wait behind the last one,
    /// and whether the minute's own wait came.
    steps: Vec<Step>,
    shown: usize,
    wait: f32,
    rested: bool,
}

impl MatchScreen {
    /// What changes as the minutes pass: the score and the chances, the
    /// elevens, the clock and the commentary.
    fn show_minute(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        let Some(m) = cx.state.season.as_ref().and_then(|s| s.live.first()) else { return };
        let [home, away] = m.score_at(self.minute);
        set(view, dialog, SCORE, format!("{home}:{away}"));
        let [home, away] = m.chances_at(self.minute);
        set(view, dialog, SECOND_SCORE, format!("{home}:{away}"));
        if let Some(lined) = m.lined_at(self.minute) {
            Self::elevens(cx, view, lined);
        }
        set(view, dialog, CLOCK, ordinal(self.minute.max(1)));
        let commentary = Commentary::of(&self.steps[..self.shown]);
        if let Some(text) = control(dialog, TEXT).and_then(|c| view.static_mut(c)) {
            text.runs = commentary.runs;
        }
        Self::sidebar(cx, view, m, self.minute);
    }

    /// Both elevens as the walk last laid them (`FUN_005429b2`): each
    /// man standing "name\tgrade\tgoals", his grade "-" until it bears
    /// its mark, a cautioned man's row in its ink; the lists filled anew.
    fn elevens(cx: &Cx, view: &mut View, lined: &Lined) {
        for (k, eleven) in lined.elevens.iter().enumerate() {
            let Some(list) = control(cx.dialog, ELEVENS[k]).and_then(|c| view.list_mut(c)) else { continue };
            let men: Vec<_> = eleven.iter().filter(|s| s.id != 0).collect();
            list.rows = men.iter().map(|s| format!("{}\t{}\t{}", man(cx, s.id), s.grade_text(), s.goals)).collect();
            list.inks = men.iter().map(|s| s.ink()).collect();
            list.selected = None;
            list.scroll = 0;
        }
    }

    /// The league's sidebar once the minute is played (`FUN_0056d32f`):
    /// each game "home - away  h : a" (`FUN_0056d091`, the list from its
    /// top), each club of the table with its points, difference and
    /// goals (`FUN_0056cdc2`, kept where it was scrolled to); or the
    /// cup's.
    fn sidebar(cx: &Cx, view: &mut View, m: &LiveMatch, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else { return };
        let shown = shown(m);
        let league = match shown {
            Some(Sidebar::League(country, level)) => Some((country, level)),
            _ => None,
        };
        for id in [SIDEBAR_BACKDROP, GAMES, TABLE] {
            if let Some(c) = control(dialog, id) {
                view.controls[c].hidden = league.is_none();
            }
        }
        let cup = match shown {
            Some(Sidebar::Cup { code, country }) => Some((code, country)),
            _ => None,
        };
        for c in [control(dialog, CUP_BACKDROP), cup_list(dialog)].into_iter().flatten() {
            view.controls[c].hidden = cup.is_none();
        }
        if let Some((code, country)) = cup {
            Self::cup(cx, view, code, country, minute);
        }
        let Some(league) = league else { return };
        let country = league.0 as u8;
        let name = |(country, number): (u8, i16)| game.club_name(Some(records), country, number);
        if let Some(list) = control(dialog, GAMES).and_then(|c| view.list_mut(c)) {
            list.rows = season
                .live_day
                .games(league, minute)
                .into_iter()
                .map(|(sides, [home, away])| format!("{}\t-\t{}\t{home}\t:\t{away}", name(sides[0]), name(sides[1])))
                .collect();
            list.selected = None;
            list.scroll = 0;
        }
        let table = season.live_day.table(records, league, minute);
        if let Some(list) = control(dialog, TABLE).and_then(|c| view.list_mut(c)) {
            list.rows = table
                .iter()
                .map(|r| {
                    let diff = r.goals_for - r.goals_against;
                    format!("{}\t{}\t{diff}\t{}\t:\t{}", name((country, r.team)), r.points, r.goals_for, r.goals_against)
                })
                .collect();
            list.inks = table
                .iter()
                .map(|r| a3_core::statistics::is_human(records, country, r.team).then_some(RED))
                .collect();
            list.scroll = list.scroll.min(list.rows.len().saturating_sub(1));
        }
    }

    /// The cup's sidebar once the minute is played (`FUN_0056de4e`): each
    /// game "home - away  h : a", the human clubs' first, kept where it
    /// was scrolled to (`FUN_007aa0ba`, `FUN_007aa0ce`).
    fn cup(cx: &Cx, view: &mut View, code: u32, country: u8, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else { return };
        let Some(c) = cup_list(dialog) else { return };
        let visible = crate::controls::list::visible_rows(&dialog.controls[c]);
        let name = |(country, number): (u8, i16)| game.club_name(Some(records), country, number);
        let Some(list) = view.list_mut(c) else { return };
        list.rows = season
            .live_day
            .cup_games(code, country, minute)
            .into_iter()
            .map(|(sides, [home, away])| format!("{}\t-\t{}\t{home}\t:\t{away}", name(sides[0]), name(sides[1])))
            .collect();
        (list.tabs, list.aligns) = cup_columns(list.rows.len());
        list.selected = None;
        list.scroll = list.scroll.min(list.rows.len().saturating_sub(visible));
    }

    /// The page of one match (`FUN_00542270`).
    fn fill(cx: &Cx, view: &mut View, m: &LiveMatch, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        set(view, dialog, MATCHDAY, matchday(cx, m));
        let label = control(dialog, CROWD).map(|c| dialog.controls[c].text.clone()).unwrap_or_default();
        set(view, dialog, CROWD, format!("{label} {}", count(m.attendance)));
        for k in 0..2 {
            let (country, number) = m.sides[k];
            set(view, dialog, NAMES[k], game.club_name(cx.state.records.as_ref(), country, number));
            let half = usize::from(minute >= HALF);
            let style = game.rules.tactics.style_texts.get(usize::from(m.tilts[half][k])).copied();
            set(view, dialog, TACTICS[k], style.map(|id| game.text(id).to_owned()).unwrap_or_default());
            if !m.humans[k] {
                if let Some(button) = control(dialog, TACTIC_LABELS[k]).and_then(|c| view.controls[c].state.as_button_mut()) {
                    button.text = Some(DASH.to_owned());
                    button.disabled = true;
                }
                if let Some(c) = control(dialog, SPINS[k]) {
                    view.controls[c].hidden = true;
                }
            }
            if let Some(list) = control(dialog, ELEVENS[k]).and_then(|c| view.list_mut(c)) {
                list.rows = m.elevens[k]
                    .iter()
                    .filter(|&&id| id != 0)
                    .map(|&id| format!("{}\t{DASH}\t0", man(cx, id)))
                    .collect();
                list.selected = None;
                list.scroll = 0;
            }
        }
        set(view, dialog, SECOND_SCORE, NIL.to_owned());
        // The half's score in brackets once it is over ("(%d:%d)").
        let [home, away] = m.score_at(HALF);
        set(view, dialog, BRACKETED, if minute >= HALF { format!("({home}:{away})") } else { String::new() });
        set(view, dialog, TEXT, String::new());
        set(view, dialog, COMPETITION, competition(cx, m));
    }
}

impl Screen for MatchScreen {
    fn ids(&self) -> &[u16] {
        &[MATCH_SCREEN]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let Some(season) = cx.state.season.as_ref() else { return };
        self.minute = season.live_minute;
        self.timer = 0.0;
        self.end = if self.minute < HALF { HALF } else { FULL };
        self.minute_secs = cx
            .state
            .records
            .as_ref()
            .map_or(1.2, |r| a3_core::live::minute_secs(r, season.current + 1));
        // What came up to the minute stands at once; then it waits.
        self.steps = season.live.first().map_or(Vec::new(), |m| super::commentary::steps(cx.game, cx.state.records.as_ref(), &m.posts));
        self.shown = self.steps.iter().take_while(|s| s.at <= self.minute).count();
        self.wait = self.minute_secs;
        self.rested = true;
        if let Some(c) = control(dialog, PAGE_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(PAGE_PICTURE)));
        }
        if let Some(c) = control(dialog, SIDEBAR_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(SIDEBAR_PICTURE)));
        }
        if let Some(c) = control(dialog, CUP_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(CUP_PICTURE)));
        }
        if let Some(c) = control(dialog, WAIT) {
            view.controls[c].hidden = true;
        }
        if let Some(m) = season.live.first().cloned() {
            Self::fill(cx, view, &m, self.minute);
        }
        self.show_minute(cx, view);
        // A computer side's tactic stands disabled, not idle.
        let shut: Vec<usize> = (0..dialog.controls.len())
            .filter(|&c| view.controls[c].state.as_button().is_some_and(|b| b.disabled))
            .collect();
        mark_inert(view, dialog, |t| matches!(t, Target::Button(c) if shut.contains(&c)));
    }

    fn input(&mut self, _: &mut Cx, _: &mut View, _: Target, _: bool) -> Outcome {
        Outcome::Stay
    }

    fn tick(&mut self, cx: &mut Cx, view: &mut View, seconds: f32) -> Outcome {
        self.timer += seconds;
        let before = (self.minute, self.shown);
        let mut over = false;
        while self.timer >= self.wait {
            self.timer -= self.wait;
            self.wait = 0.0;
            // The minute's pieces one by one, each with its wait.
            if let Some(step) = self.steps.get(self.shown).filter(|s| s.at <= self.minute) {
                self.wait = step.ms as f32 / 1000.0;
                self.shown += 1;
            } else if !self.rested {
                self.wait = self.minute_secs;
                self.rested = true;
            } else if self.minute < self.end {
                self.minute += 1;
                self.rested = false;
            } else {
                // The half's last minute stood its time as well.
                over = true;
                break;
            }
        }
        if (self.minute, self.shown) != before {
            self.show_minute(cx, view);
        }
        if !over {
            return Outcome::Stay;
        }
        if let Some(season) = cx.state.season.as_mut() {
            season.live_minute = self.minute;
        }
        Outcome::Close(Reply::Ok)
    }
}
