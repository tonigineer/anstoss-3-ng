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
//! red.
//!
//! The screen stands from the kick-off to the 45th minute, where the
//! breaks at half time come up, and is asked for again for the second
//! half, to the 90th; each minute stands as long as the human's speed of
//! play has it (`FUN_006f46bd`). The text of the minutes, the cup's
//! sidebar and the choice of another competition, the pages for two to
//! four matches, the sliders and buttons wait.

use std::collections::HashMap;

use a3_core::live::LiveMatch;
use a3_core::matches::Fixture;
use a3_core::opponent::League;
use a3_files::rch::{Align, Control, Dialog, Kind};
use bevy_math::{Rect, Vec2};

use super::announcement::{MATCHDAY_TEXT, ROUNDS, ordinal};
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
/// picture under it, and the league's sidebar likewise.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(page) = dialogs.get(&PAGE).cloned() else { return };
    let sidebar = dialogs.get(&SIDEBAR).cloned();
    let Some(dialog) = dialogs.get_mut(&MATCH_SCREEN) else { return };
    if let Some(sidebar) = sidebar {
        let shift = SIDEBAR_AT - sidebar.frame.map_or(Vec2::ZERO, |frame| frame.min);
        dialog.controls.insert(0, backdrop(SIDEBAR_BACKDROP, Rect::from_corners(SIDEBAR_AT, SIDEBAR_AT + SIDEBAR_SIZE)));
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

/// The league the sidebar shows: the human's match's (`FUN_005558ff`
/// picks the competition entry of the human club's league), none on a
/// cup's day.
fn league(m: &LiveMatch) -> Option<(u16, u8)> {
    match m.fixture {
        Some(Fixture::League { level, .. }) => Some((u16::from(m.sides[0].0), level)),
        _ => None,
    }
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
    /// The minute played, and the time since.
    minute: i16,
    timer: f32,
    /// How long a minute stands.
    minute_secs: f32,
}

impl MatchScreen {
    /// What changes as the minutes pass: the score and the clock.
    fn show_minute(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        let Some(m) = cx.state.season.as_ref().and_then(|s| s.live.first()) else { return };
        let [home, away] = m.score_at(self.minute);
        set(view, dialog, SCORE, format!("{home}:{away}"));
        set(view, dialog, CLOCK, ordinal(self.minute.max(1)));
        Self::sidebar(cx, view, m, self.minute);
    }

    /// The league's sidebar once the minute is played (`FUN_0056d32f`):
    /// each game "home - away  h : a" (`FUN_0056d091`, the list from its
    /// top), each club of the table with its points, difference and
    /// goals (`FUN_0056cdc2`, kept where it was scrolled to).
    fn sidebar(cx: &Cx, view: &mut View, m: &LiveMatch, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else { return };
        let league = league(m);
        for id in [SIDEBAR_BACKDROP, GAMES, TABLE] {
            if let Some(c) = control(dialog, id) {
                view.controls[c].hidden = league.is_none();
            }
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
        self.minute_secs = cx
            .state
            .records
            .as_ref()
            .map_or(1.2, |r| a3_core::live::minute_secs(r, season.current + 1));
        if let Some(c) = control(dialog, PAGE_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(PAGE_PICTURE)));
        }
        if let Some(c) = control(dialog, SIDEBAR_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(SIDEBAR_PICTURE)));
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
        let end = if self.minute < HALF { HALF } else { FULL };
        let before = self.minute;
        while self.timer >= self.minute_secs && self.minute < end {
            self.timer -= self.minute_secs;
            self.minute += 1;
        }
        if self.minute != before {
            self.show_minute(cx, view);
        }
        if self.minute < end {
            return Outcome::Stay;
        }
        if let Some(season) = cx.state.season.as_mut() {
            season.live_minute = self.minute;
        }
        Outcome::Close(Reply::Ok)
    }
}
