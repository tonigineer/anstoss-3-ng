//! Half time of a human club's match: the break (dialog 93,
//! `CHalbzeitpause`) and the talk to the team behind it (dialog 499,
//! `CHalbzeitAnsprache`), one pair for each human side
//! ([`a3_core::halftime`]).
//!
//! The break is the line-up as the match stands at the 45th minute
//! (`FUN_004b9244`, `FUN_004b98ad`, `FUN_004bace2`): the caption with both
//! clubs, the half's score and chances, the referee and the minute; the
//! eleven on their spots and the bench (the boxes 1916 and 1927 on, placed
//! as the line-up's), the squad below, the comparison with the opponent;
//! how many have come on (`FUN_004bbf97`); and the bar of the
//! manager's breaks, a club and its score each (6269). OK (1943) is done
//! (`OnClicked_IDC_HALBZEIT_OK`); a right click on a man on the pitch or
//! the bench opens his menu, its one entry his info, paging through the
//! eleven and then the bench (`OnRButtonUp_004be6bb`). Its bar's tactics
//! (6267's third item, `OnClicked_IDC_HALBZEIT_LEISTE_004bf78e`) end it
//! with 200 for the break's tactics ([`super::halftime_tactics`]), from
//! which the talk with one man opens. A man of the bench dragged onto a
//! place of the pitch comes on for its man, three at most, and two men
//! of the pitch swap places ([`a3_core::substitution`]); the man taken
//! off may ask why, and a man of the bench taken hold of with none more
//! allowed brings the notice ([`super::halftime_subs`]). The statistics,
//! duties and comparison of its bar wait.
//!
//! The talk lists twelve lines (`FUN_004b7e8c`, `DAT_00881a14`); OK, or a
//! double click, keeps the chosen one (`OnClicked_IDOK` at 0x4b8125), its
//! sound left out; Cancel keeps none.

use std::collections::HashMap;

use a3_core::halftime::{Break, Lineup, TALKS, TO_TACTICS};
use a3_core::season::ClubState;
use a3_files::rch::Dialog;

use super::announcement::ordinal;
use super::hub::{self, Command};
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, playerinfo, set};
use crate::game::Game;
use crate::pointer::{Grip, Target};
use crate::view::View;

pub const HALFTIME: u16 = a3_core::cycle::dialogs::HALFTIME;
pub const TALK: u16 = a3_core::cycle::dialogs::HALFTIME_TALK;
pub(super) const CAPTION_ID: u16 = 9947;
/// The break's controls (`FUN_004b8e1e`).
const FIELD_BOXES: u16 = 1916;
const BENCH_BOXES: u16 = 1927;
/// The menu of a man on the pitch or the bench: his info alone
/// (`DAT_008a4508`, its first entry).
const MENU: [Command; 1] = [Command::Info];
/// "Auswechslungen: %d", the substitutions made (`FUN_004bbf97`).
const STILL_ON: u16 = 1942;
const SUBSTITUTED: u16 = 1876;
const DONE: u16 = 1943;
const MATCHES: u16 = 6269;
/// The break's bar: the statistics, the duties, the tactics, the
/// comparison.
const BAR: u16 = 6267;
const TACTICS_ITEM: usize = 2;
const TITLES: u16 = 5514;
const SECOND_TITLES: u16 = 5515;
/// The picture under the second row of titles (`FUN_007a743a`).
const SECOND_TITLES_PICTURE: u16 = 2259;
/// "%s - %s %d : %d Chancen (%d:%d)", ", %s Minute" and the referee's
/// "%s (K. %d, H. %d)" (`FUN_004b98ad`).
const CAPTION_TEXT: u16 = 2627;
const MINUTE_TEXT: u16 = 2626;
const REFEREE_TEXT: u16 = 2625;
/// The break comes at the 45th minute (`DAT_01bad052`).
const MINUTE: u8 = 45;
/// The talk's list.
const LINES: u16 = 4767;
/// The eleven's average age beside the comparison's average form, the
/// club's and the opponent's ("DA", `FUN_004bb7f1` over `FUN_0067582a`).
const AGES: [u16; 2] = [2554, 2566];

/// The break's boxes are the line-up's, and its second row of titles lies
/// over the first (`FUN_004b9244`); both dialogs get a caption.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>, rules: &a3_core::season::Rules) {
    if let Some(dialog) = dialogs.get_mut(&HALFTIME) {
        super::hub::place_boxes(dialog, rules, FIELD_BOXES, BENCH_BOXES);
        dialog.controls.push(hub::menu_control());
        let first = dialog.controls.iter().find(|c| c.id == Some(TITLES)).map(|c| c.rect);
        if let Some(rect) = first
            && let Some(second) = dialog.controls.iter_mut().find(|c| c.id == Some(SECOND_TITLES))
        {
            second.rect = rect;
        }
    }
    for id in [
        HALFTIME,
        TALK,
        super::halftime_tactics::TACTICS,
        super::halftime_one::ONE_TO_ONE,
        super::halftime_subs::NO_MORE,
        super::halftime_subs::WHY,
    ] {
        if let Some(dialog) = dialogs.get_mut(&id) {
            let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
            dialog.controls.insert(0, caption);
        }
    }
}

/// The average age of a club's eleven, "%2.1f"; blank without one.
fn average_age(state: &ClubState, today: chrono::NaiveDate) -> String {
    let ages: Vec<u32> = state.lineup.on_field().map(|(_, p)| state.players[p].age(today)).collect();
    if ages.is_empty() {
        return String::new();
    }
    format!("{:.1}", f64::from(ages.iter().sum::<u32>()) / ages.len() as f64)
}

/// The break the dialogs show.
pub(super) fn current(cx: &Cx) -> Option<Break> {
    let season = cx.state.season.as_ref()?;
    season.halftime.get(season.halftime_at).cloned()
}

/// The club the break is for, as the season has it.
fn break_club<'a>(cx: &'a Cx, b: &Break) -> Option<&'a ClubState> {
    cx.state.season.as_ref()?.clubs.get(&key_of(cx, b.club)?)
}

/// A club's key in the season, by its country and number.
pub(super) fn key_of(cx: &Cx, (country, number): (u8, i16)) -> Option<(usize, usize)> {
    Some((cx.game.world.slot_of(country.into())?, usize::try_from(number).ok()?))
}

/// The bar of the manager's breaks: the club and its score, its goals
/// first ("%s %d:%d"); the places behind them off.
pub(super) fn show_matches(cx: &Cx, view: &mut View, b: &Break) {
    let Some(options) = control(cx.dialog, MATCHES).and_then(|c| view.options_mut(c)) else { return };
    let [own, other] = b.own_goals();
    let label = format!("{} {own}:{other}", club_name(cx, b.club));
    for (k, l) in options.labels.iter_mut().enumerate() {
        *l = if k == 0 { label.clone() } else { String::new() };
    }
    options.off = (0..options.labels.len()).map(|k| k > 0).collect();
    options.chosen = 0;
}

/// A place of the break's line-up by its box: the pitch's or the
/// bench's, counted from the first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spot {
    Field(usize),
    Bench(usize),
}

fn spot_of(id: u16) -> Option<Spot> {
    if (FIELD_BOXES..BENCH_BOXES).contains(&id) {
        Some(Spot::Field(usize::from(id - FIELD_BOXES)))
    } else {
        let k = usize::from(id.checked_sub(BENCH_BOXES)?);
        (k < a3_core::lineup::BENCH).then_some(Spot::Bench(k))
    }
}

/// The break's own line-up: the club's until a drag moves it.
fn break_lineup(b: &Break, club: &ClubState) -> Lineup {
    b.lineup.unwrap_or(Lineup { field: club.lineup.field, bench: club.lineup.bench })
}

/// The man in a box of the pitch or the bench, by his id.
fn boxed(cx: &Cx, id: u16) -> Option<u16> {
    let b = current(cx)?;
    let club = break_club(cx, &b)?;
    let lineup = break_lineup(&b, club);
    let place = match spot_of(id)? {
        Spot::Field(k) => *lineup.field.get(k)?,
        Spot::Bench(k) => *lineup.bench.get(k)?,
    };
    club.status.get(place?).map(|s| s.id).filter(|&id| id != 0)
}

/// The eleven, then the bench, by their ids: the men the info pages
/// through (`OnRButtonUp_004be6bb` over +0x3400).
fn lined_up(cx: &Cx) -> Vec<u16> {
    let Some(b) = current(cx) else { return Vec::new() };
    let Some(club) = break_club(cx, &b) else { return Vec::new() };
    let lineup = break_lineup(&b, club);
    let places = lineup.field.iter().chain(&lineup.bench).flatten();
    places.filter_map(|&p| club.status.get(p)).map(|s| s.id).filter(|&id| id != 0).collect()
}

/// Changes the break the dialogs show.
fn change_break<T>(cx: &mut Cx, change: impl FnOnce(&mut Break, &mut a3_core::random::Random) -> T) -> Option<T> {
    let season = cx.state.season.as_mut()?;
    let at = season.halftime_at;
    let b = season.halftime.get_mut(at)?;
    Some(change(b, &mut season.random))
}

/// The break's line-up on the pitch and the bench, the squad below and
/// the comparison (`FUN_004bace2`): the club's with the break's own
/// eleven and bench, which it takes over the first time; how many have
/// come on (`FUN_004bbf97`: text 1876 over the side's +0x44); the
/// eleven's ages.
fn show_lineup(cx: &mut Cx, view: &mut View) {
    let Some(b) = current(cx) else { return };
    let Some(club) = break_club(cx, &b) else { return };
    let lineup = break_lineup(&b, club);
    if b.lineup.is_none() {
        change_break(cx, |b, _| b.lineup = Some(lineup));
    }
    let (game, dialog) = (cx.game, cx.dialog);
    let Some(key) = key_of(cx, b.club) else { return };
    // The club's own eleven and bench stand aside while the break's are
    // shown, and come back after.
    let swap = |cx: &mut Cx, lineup: Lineup| {
        let club = cx.state.season.as_mut()?.clubs.get_mut(&key)?;
        let own = Lineup { field: club.lineup.field, bench: club.lineup.bench };
        (club.lineup.field, club.lineup.bench) = (lineup.field, lineup.bench);
        Some(own)
    };
    let Some(own) = swap(cx, lineup) else { return };
    if let Some(season) = cx.state.season.as_ref()
        && let Some(state) = season.clubs.get(&key)
    {
        super::hub::show_break_lineup(view, dialog, game, season, state, cx.state.records.as_ref(), FIELD_BOXES, BENCH_BOXES);
        let made = a3_core::substitution::made(&b);
        set(view, dialog, STILL_ON, game.text(SUBSTITUTED).replacen("%d", &made.to_string(), 1));
        let today = season.date();
        let theirs = b.sides.into_iter().find(|&side| side != b.club).and_then(|(country, number)| {
            let key = (game.world.slot_of(country.into())?, usize::try_from(number).ok()?);
            a3_core::load::club(cx.state.records.as_ref()?, &game.data, key)
        });
        set(view, dialog, AGES[0], average_age(state, today));
        set(view, dialog, AGES[1], theirs.map_or_else(String::new, |t| average_age(&t, today)));
    }
    swap(cx, own);
}

/// A man of the bench taken hold of with as many come on as allowed:
/// dialog 23 (`FUN_004bd440`).
fn none_more(cx: &Cx) -> Option<Outcome> {
    let b = current(cx)?;
    (!a3_core::substitution::may_bring_on(&b)).then(|| Outcome::Popup(Request::new(super::halftime_subs::NO_MORE)))
}

/// A man dragged on the break and let go of (`FUN_004bd5ca`): a man of
/// the bench on a place of the pitch comes on for its man, who may ask
/// why (dialog 496); two men of the pitch swap.
fn drop_man(cx: &mut Cx, view: &mut View, from: Spot, to: Option<Spot>) -> Outcome {
    if let Spot::Bench(_) = from
        && let Some(notice) = none_more(cx)
    {
        return notice;
    }
    let Some(b) = current(cx) else { return Outcome::Stay };
    let Some(club) = break_club(cx, &b) else { return Outcome::Stay };
    let ids: Vec<u16> = club.status.iter().map(|s| s.id).collect();
    let id = |p: usize| ids.get(p).copied().unwrap_or(0);
    let off = match (from, to) {
        (Spot::Bench(bench), Some(Spot::Field(field))) => {
            change_break(cx, |b, _| a3_core::substitution::bring_on(b, bench, field, id)).flatten().map(|(off, _)| off)
        }
        (Spot::Field(a), Some(Spot::Field(z))) => {
            change_break(cx, |b, _| a3_core::substitution::swap(b, a, z));
            None
        }
        _ => return Outcome::Stay,
    };
    show_lineup(cx, view);
    let Some(off) = off.filter(|&off| off != 0) else { return Outcome::Stay };
    let state = &mut *cx.state;
    let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_ref()) else { return Outcome::Stay };
    if a3_core::substitution::asks_why(records, off, &mut season.random) {
        return Outcome::Popup(Request::with(super::halftime_subs::WHY, Args::Record(off)));
    }
    Outcome::Stay
}

/// A club's name by its country and number.
pub(super) fn club_name(cx: &Cx, (country, number): (u8, i16)) -> String {
    cx.game.club_name(cx.state.records.as_ref(), country, number)
}

/// The break's caption (`FUN_004b98ad`): "Union - Hertha 1 : 0 Chancen
/// (0:0), Referee (K. 5, H. 7), 45. Minute".
fn caption(cx: &Cx, game: &Game, b: &Break) -> String {
    let mut text = game
        .text(CAPTION_TEXT)
        .replacen("%s", &club_name(cx, b.sides[0]), 1)
        .replacen("%s", &club_name(cx, b.sides[1]), 1);
    for n in [b.goals[0], b.goals[1], b.chances[0], b.chances[1]] {
        text = text.replacen("%d", &n.to_string(), 1);
    }
    let referee = cx.state.records.as_ref().filter(|_| b.referee > 0).and_then(|r| r.referee(b.referee));
    if let Some((name, competence, hardness)) = referee {
        text.push_str(", ");
        text.push_str(
            &game
                .text(REFEREE_TEXT)
                .replacen("%s", name, 1)
                .replacen("%d", &competence.to_string(), 1)
                .replacen("%d", &hardness.to_string(), 1),
        );
    }
    text + &game.text(MINUTE_TEXT).replacen("%s", &ordinal(MINUTE), 1)
}

#[derive(Default)]
pub struct Halftime {
    /// The man whose menu is open, by his id.
    menu_player: Option<u16>,
}

impl Screen for Halftime {
    fn ids(&self) -> &[u16] {
        &[HALFTIME, TALK]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(b) = current(cx) else { return };
        if view.id == TALK {
            // "ANSTOSS 3 - Halbzeitansprache - Union (1:0)", the club's
            // goals first.
            let [own, other] = b.own_goals();
            let title = format!("{} - {} ({own}:{other})", dialog.title, club_name(cx, b.club));
            set(view, dialog, CAPTION_ID, title);
            if let Some(list) = control(dialog, LINES).and_then(|c| view.list_mut(c)) {
                list.rows = TALKS.iter().map(|&id| game.text(id).to_owned()).collect();
                list.selected = None;
                list.scroll = 0;
            }
            mark_inert(view, dialog, |t| match t {
                Target::Button(c) => matches!(dialog.controls[c].id, Some(1 | 2)),
                _ => false,
            });
            return;
        }
        self.menu_player = None;
        set(view, dialog, CAPTION_ID, caption(cx, game, &b));
        show_matches(cx, view, &b);
        if let Some(second) = control(dialog, SECOND_TITLES) {
            view.controls[second].hidden = true;
            if let Some(titles) = view.options_mut(second) {
                titles.background = Some(SECOND_TITLES_PICTURE);
                titles.chosen = 0;
            }
        }
        show_lineup(cx, view);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(DONE),
            Target::Option { control: c, item } => match dialog.controls[c].id {
                Some(MATCHES) => item == 0,
                Some(BAR) => item == TACTICS_ITEM,
                _ => false,
            },
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, double: bool) -> Outcome {
        let dialog = cx.dialog;
        if view.id == TALK {
            let chosen = || {
                let list = control(dialog, LINES).and_then(|c| view.list(c))?;
                list.selected.map(|row| Reply::Choice(row + 1))
            };
            return match target {
                Target::Row { control: c, .. } if double && dialog.controls[c].id == Some(LINES) => {
                    Outcome::Close(chosen().unwrap_or(Reply::Ok))
                }
                Target::Button(c) if dialog.controls[c].id == Some(1) => Outcome::Close(chosen().unwrap_or(Reply::Ok)),
                Target::Button(c) if dialog.controls[c].id == Some(2) => Outcome::Close(Reply::Cancel),
                _ => Outcome::Stay,
            };
        }
        // An open menu takes the next click: its entry, or anywhere else
        // to close it.
        if let Some(id) = self.menu_player.take() {
            if hub::close_menu(cx, view, target).and_then(|i| MENU.get(i)) == Some(&Command::Info) {
                cx.state.paging_ids = Some(lined_up(cx));
                return Outcome::Popup(Request::with(playerinfo::CURRENT, Args::Record(id)));
            }
            return Outcome::Stay;
        }
        let spot = |grip: Grip| match grip {
            Grip::Control(c) => dialog.controls[c].id.and_then(spot_of),
            _ => None,
        };
        match target {
            Target::Drop { from, to, .. } => match spot(from) {
                Some(from) => drop_man(cx, view, from, to.and_then(spot)),
                None => Outcome::Stay,
            },
            Target::Control(c) if matches!(spot(Grip::Control(c)), Some(Spot::Bench(_))) => {
                none_more(cx).unwrap_or(Outcome::Stay)
            }
            Target::Button(c) if dialog.controls[c].id == Some(DONE) => Outcome::Close(Reply::Ok),
            Target::Option { control: c, item: TACTICS_ITEM } if dialog.controls[c].id == Some(BAR) => {
                Outcome::Close(Reply::Choice(TO_TACTICS))
            }
            Target::Menu(grip @ Grip::Control(c)) => {
                let player = dialog.controls[c].id.and_then(|id| boxed(cx, id));
                if let Some(player) = player
                    && hub::show_menu(cx, view, grip, &MENU).is_some()
                {
                    self.menu_player = Some(player);
                }
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }
}
