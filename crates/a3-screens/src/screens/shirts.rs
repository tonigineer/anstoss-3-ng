//! The shirt numbers given out by hand ([`a3_core::shirts`]).
//!
//! "Vergabe der Rückennummern" (dialog 170, `CRueckennummernZuweisen`),
//! behind the season's preparation's "Rückennummern verteilen"
//! (`CVorbereitung::OnClicked_IDC_SAISONS_EINST_RUECKENNR`): the squad in
//! its order, "%s\t%s\t%s\t%d\t%d" — "Name, F." or the nickname
//! (`FUN_006fec36`), his position's abbreviation (`FUN_00731356`), his
//! strength or "?" (`FUN_006ff294`), his age (`FUN_006ff01b`) and his
//! number —, a row red where another wears his number (`FUN_0053887a`).
//! The squad's first man stands at the right, his name, his number and
//! the slider from 1 to 99 at it (`FUN_0053867f`); a click on a row takes
//! its man there (`OnSelChange_IDC_RUECKEN_ZUT_LISTE`), the slider gives
//! him its number (`FUN_00538b4e`), and each fills the list anew with no
//! row chosen. OK closes only when every man wears a number of his own
//! (`FUN_00538c86`), else alerts with text 0xacd. The preparation then
//! turns its way of the numbers to "selbst bestimmt", which its own OK
//! leaves as they are.
//!
//! "Rückennummer Neuverpflichtung" (dialog 168,
//! `CRueckennummerNeuerSpieler`), which a club manager's turn opens for
//! each man of his squad without a number (`FUN_00650b84`): the question
//! with the manager's names and the man's, the numbers nobody of the
//! squad wears on the slider, the first of them his at once
//! (`FUN_00537e73`); the slider gives him another (`FUN_00538147`), OK
//! closes. The ball plays the frames at `DAT_0089f2b0` every 200 ms.

use std::collections::HashMap;

use a3_core::shirts;
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::squad::own_team;
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

pub const SHIRT_NUMBERS: u16 = a3_core::cycle::dialogs::SHIRT_NUMBERS;
pub const NEW_SHIRT: u16 = a3_core::cycle::dialogs::NEW_SHIRT;

/// Dialog 170's controls: OK, the man's name and number, the slider and
/// the list.
const NUMBERS_OK: u16 = 2815;
const NAME: u16 = 2816;
const NUMBER: u16 = 2817;
const SLIDER: u16 = 2818;
const LIST: u16 = 2819;
/// "Bitte jede Rückennummer nur einmal vergeben!"
const ONCE_EACH: u16 = 0xacd;
/// A row whose number another wears (`FUN_007a90c1` with 0xff).
const SHARED_INK: [u8; 3] = [255, 0, 0];

/// Dialog 168's controls: the question, the number, the slider, OK and
/// the ball.
const QUESTION: u16 = 2808;
const NEW_NUMBER: u16 = 2809;
const NEW_SLIDER: u16 = 2810;
const NEW_OK: u16 = 2811;
const BALL: u16 = 1336;

/// The two keep their titles to themselves; the caption bar takes them.
/// The sample name and figures go; the question keeps its format.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [SHIRT_NUMBERS, NEW_SHIRT] {
        let Some(dialog) = dialogs.get_mut(&id) else { continue };
        for c in &mut dialog.controls {
            if matches!(c.id, Some(NAME | NUMBER | NEW_NUMBER)) {
                c.text.clear();
            }
        }
        dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, dialog.title.clone()));
    }
}

fn squad(cx: &Cx) -> Vec<u16> {
    own_team(cx).map(|t| t.players()).unwrap_or_default()
}

fn number_of(cx: &Cx, id: u16) -> u8 {
    cx.state.records.as_ref().and_then(|r| r.player(id)).map_or(0, |r| r.shirt())
}

/// The preparation's dialog: the man at the slider (+0x1534).
#[derive(Default)]
pub struct ShirtNumbers {
    player: Option<u16>,
}

impl ShirtNumbers {
    /// The squad's rows anew, none chosen (`FUN_005387e8`).
    fn fill(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let squad = squad(cx);
        let [day, month, year] = records.globals.date();
        let today = chrono::NaiveDate::from_ymd_opt(i32::from(year), u32::from(month), u32::from(day));
        let (mut rows, mut inks, mut keys) = (Vec::new(), Vec::new(), Vec::new());
        for &id in &squad {
            let (Some(r), Some((player, _, _))) =
                (records.player(id), a3_core::load::any_player(records, &game.data, id))
            else {
                continue;
            };
            let strength = if r.picks() & STRENGTH_HIDDEN != 0 { "?".to_owned() } else { r.strength().to_string() };
            let age = today.map_or(0, |d| a3_core::statistics::age_on(r, d));
            rows.push(format!(
                "{}\t{}\t{strength}\t{age}\t{}",
                super::duties::short_name(cx, &player, id),
                super::hub::abbreviation(game, r.positions()[0]),
                r.shirt(),
            ));
            inks.push(shirts::shared(records, &squad, id).then_some(SHARED_INK));
            keys.push(usize::from(id));
        }
        if let Some(list) = control(dialog, LIST).and_then(|c| view.list_mut(c)) {
            list.scroll = list.scroll.min(rows.len().saturating_sub(1));
            list.rows = rows;
            list.inks = inks;
            list.keys = keys;
            list.row_icons.clear();
            list.selected = None;
        }
    }

    /// The man at the slider: his name, his number, the slider at it.
    fn show_player(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        let Some(id) = self.player else { return };
        let name = cx.state.records.as_ref().and_then(|r| r.known_as(id)).unwrap_or_default();
        set(view, dialog, NAME, name);
        let number = number_of(cx, id);
        set(view, dialog, NUMBER, number.to_string());
        if let Some(slider) = control(dialog, SLIDER).and_then(|c| view.value_mut(c)) {
            slider.set(i32::from(number));
        }
    }
}

/// R+0x271 bit 6: his strength shows as "?" (`FUN_006ff294`).
const STRENGTH_HIDDEN: u8 = 0x40;

impl Screen for ShirtNumbers {
    fn ids(&self) -> &[u16] {
        &[SHIRT_NUMBERS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        self.player = squad(cx).first().copied();
        if let Some(slider) = control(dialog, SLIDER).and_then(|c| view.value_mut(c)) {
            slider.range = (i32::from(*shirts::NUMBERS.start()), i32::from(*shirts::NUMBERS.end()));
            slider.set(1);
        }
        self.show_player(cx, view);
        self.fill(cx, view);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(NUMBERS_OK),
            Target::Row { control: c, .. } => dialog.controls[c].id == Some(LIST),
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c) => {
                dialog.controls[c].id == Some(SLIDER)
            }
            _ => false,
        });
    }

    /// An empty squad has nothing to give out: the dialog ends at once
    /// (`FUN_007a0d38(1)`).
    fn shown(&mut self, _: &mut Cx, _: &mut View) -> Outcome {
        if self.player.is_none() { Outcome::Close(Reply::Ok) } else { Outcome::Stay }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id;
        match target {
            Target::Row { control: c, row } if id(c) == Some(LIST) => {
                let key = view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied());
                let Some(player) = key.and_then(|k| u16::try_from(k).ok()) else { return Outcome::Stay };
                if squad(cx).contains(&player) {
                    self.player = Some(player);
                    self.show_player(cx, view);
                }
                self.fill(cx, view);
                Outcome::Stay
            }
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c)
                if id(c) == Some(SLIDER) =>
            {
                let Some(player) = self.player else { return Outcome::Stay };
                let value = view.value(c).map_or(0, |v| v.value);
                let number = u8::try_from(value).unwrap_or(0);
                if let Some(records) = cx.state.records.as_mut() {
                    shirts::give(records, player, number);
                }
                set(view, cx.dialog, NUMBER, number.to_string());
                self.fill(cx, view);
                Outcome::Stay
            }
            Target::Button(c) if id(c) == Some(NUMBERS_OK) => {
                let given = cx.state.records.as_ref().is_some_and(|r| shirts::all_given(r, &squad(cx)));
                if given {
                    Outcome::Close(Reply::Ok)
                } else {
                    Outcome::Popup(Request::with(super::popups::NOTICE, Args::Text(ONCE_EACH)))
                }
            }
            _ => Outcome::Stay,
        }
    }
}

/// The new signing's dialog: the numbers free for him (+0xef4).
#[derive(Default)]
pub struct NewShirt {
    player: u16,
    free: Vec<u8>,
}

impl NewShirt {
    /// He takes the slider's number (`FUN_00538147`).
    fn take(&self, cx: &mut Cx, view: &mut View, at: usize) {
        let Some(&number) = self.free.get(at) else { return };
        if let Some(records) = cx.state.records.as_mut() {
            shirts::give(records, self.player, number);
        }
        set(view, cx.dialog, NEW_NUMBER, number.to_string());
    }
}

impl Screen for NewShirt {
    fn ids(&self) -> &[u16] {
        &[NEW_SHIRT]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::Record(player) = args else { return };
        self.player = player;
        self.free = cx.state.records.as_ref().map(|r| shirts::free(r, &squad(cx))).unwrap_or_default();
        let manager = cx.state.season.as_ref().and_then(|s| s.manager());
        let (first, last) = manager.map_or_else(Default::default, |m| (m.first_name.clone(), m.last_name.clone()));
        let name = cx.state.records.as_ref().and_then(|r| r.known_as(player)).unwrap_or_default();
        // The question's own text is the format (`FUN_00537e73` reads it
        // back from the static).
        let template = control(dialog, QUESTION).map(|c| dialog.controls[c].text.clone()).unwrap_or_default();
        let question = [first, last, name].iter().fold(template, |q, s| q.replacen("%s", s, 1));
        set(view, dialog, QUESTION, question);
        if let Some(slider) = control(dialog, NEW_SLIDER).and_then(|c| view.value_mut(c)) {
            slider.range = (0, i32::try_from(self.free.len()).unwrap_or(1) - 1);
            slider.set(0);
        }
        self.take(cx, view, 0);
        if let Some(ball) = control(dialog, BALL).and_then(|b| view.anim_mut(b)) {
            ball.frames = super::popups::question_frames();
            ball.playing = true;
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(NEW_OK),
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c) => {
                dialog.controls[c].id == Some(NEW_SLIDER)
            }
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id;
        match target {
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c)
                if id(c) == Some(NEW_SLIDER) =>
            {
                let at = view.value(c).map_or(0, |v| v.value);
                self.take(cx, view, usize::try_from(at).unwrap_or(0));
                Outcome::Stay
            }
            Target::Button(c) if id(c) == Some(NEW_OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
