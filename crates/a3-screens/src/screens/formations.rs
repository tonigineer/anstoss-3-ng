//! The formations a manager chooses from (dialog 244, the game's
//! `CSpielsystemeEditieren`): his nine on buttons, the chosen one's spots on
//! a pitch, each named by the position it makes, and OK to stand the
//! line-up in it — every player on the spot of his place in the new one.
//! A right click on one renames it (dialog 240, `CNeuerNameSpielsystem`).

use std::collections::HashMap;

use bevy_math::{Rect, Vec2};
use tracing::info;

use a3_core::lineup::FIELD;
use a3_core::season::Rules;
use a3_files::rch::{Align, Control, Dialog, Kind};

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, ok_or_cancel, set};
use crate::controls::player_box::PlayerBox;
use crate::pointer::{Grip, Target};
use crate::view::View;

pub const FORMATIONS: u16 = 244;
const IDOK: u16 = 1;
const IDCANCEL: u16 = 2;
/// The nine formations, and the buttons to restore, save and load them.
const CHOICES: u16 = 3386;
const FILES: u16 = 3387;
/// The caption, in the frame: "ANSTOSS 3 - %s %s %s (%s). %s" with
/// "Spielsysteme", the manager's names and his club.
const CAPTION_ID: u16 = 9921;
const CAPTION_KIND: u16 = 4361;
/// The boxes on the pitch, and where its spots start, in the dialog.
const BOXES: u16 = 9940;
const PITCH: Vec2 = Vec2::new(11.0, 22.0);
const BOX_SIZE: Vec2 = Vec2::new(99.0, 24.0);

pub const FORMATION_NAME: u16 = 240;
/// The rename dialog's field for the name.
const NAME_FIELD: u16 = 3371;
/// A name keeps this many letters (`FUN_0056e8c1`'s `strncpy(…, 9)`).
const NAME_MOST: usize = 9;

/// Puts the dialog together: its caption and a box for every spot.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>, rules: &Rules) {
    let Some(dialog) = dialogs.get_mut(&FORMATIONS) else { return };
    let origin = dialog.frame.map_or(Vec2::ZERO, |f| f.min);
    dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, String::new()));
    let spots = rules.pitch.formations.first().map_or([(0, 0); FIELD], |f| f.1);
    for (i, (x, y)) in spots.into_iter().enumerate() {
        let at = origin + PITCH + Vec2::new(f32::from(x), f32::from(y));
        dialog.controls.push(Control {
            kind: Kind::Player,
            rect: Rect::from_corners(at, at + BOX_SIZE),
            align: Align::Left,
            text: String::new(),
            id: Some(BOXES + i as u16),
            font: a3_files::rch::PLAIN_FONT,
            ink: [0; 3],
        });
    }
    // The rename dialog's window title, which its OnInitDialog prints the
    // name into (`FUN_00523987`); its text has no `%s` for it.
    if let Some(dialog) = dialogs.get_mut(&FORMATION_NAME) {
        let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
        dialog.controls.insert(0, caption);
    }
}

/// The formations dialog, on the formation it was opened with.
#[derive(Default)]
pub struct Formations {
    chosen: usize,
    /// The names as the dialog has them, kept by its OK only (its copy of
    /// the manager's formations, +0xbc8).
    names: Vec<String>,
    /// The formation the rename dialog is open for.
    renaming: Option<usize>,
}

impl Screen for Formations {
    fn ids(&self) -> &[u16] {
        &[FORMATIONS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let Some(season) = &cx.state.season else { return };
        let Some(manager) = season.manager() else { return };
        set(view, cx.dialog, CAPTION_ID, super::hub::club_title(cx.game, season, CAPTION_KIND));
        self.chosen = manager.club.and_then(|c| season.clubs.get(&c)).map_or(0, |s| s.formation);
        self.names = manager.formations.iter().map(|(name, _)| name.clone()).collect();
        self.renaming = None;
        if let Some(choices) = control(cx.dialog, CHOICES).and_then(|c| view.options_mut(c)) {
            for (label, (name, _)) in choices.labels.iter_mut().zip(&manager.formations) {
                label.clone_from(name);
            }
            choices.actions = false;
            choices.chosen = self.chosen;
        }
        if let Some(files) = control(cx.dialog, FILES).and_then(|c| view.options_mut(c)) {
            files.actions = true;
        }
        // Loading, saving and the original formations are not built yet.
        let dialog = cx.dialog;
        super::mark_inert(
            view,
            dialog,
            |t| !matches!(t, Target::Option { control: c, .. } if dialog.controls[c].id == Some(FILES)),
        );
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        // Its OK is a mascot of its own, so the buttons go by their ids.
        if let Target::Button(b) = target {
            return match cx.dialog.controls[b].id {
                Some(IDOK) => {
                    self.keep_names(cx);
                    Outcome::Close(Reply::Choice(self.chosen))
                }
                Some(IDCANCEL) => Outcome::Close(Reply::Cancel),
                _ => Outcome::Stay,
            };
        }
        // A right click on one of the nine renames it (`OnRButtonDown_0056e818`).
        if let Target::Menu(Grip::Option { control: c, item }) = target {
            if cx.dialog.controls[c].id == Some(CHOICES) && item < self.names.len() {
                self.renaming = Some(item);
                cx.state.formation_name = Some(self.names[item].clone());
                return Outcome::Popup(Request::new(FORMATION_NAME));
            }
            return Outcome::Stay;
        }
        let Target::Option { control: c, item } = target else { return Outcome::Stay };
        match cx.dialog.controls[c].id {
            Some(CHOICES) => {
                self.chosen = item;
                self.show(cx, view);
            }
            Some(FILES) => {
                let label = view.options(c).and_then(|o| o.labels.get(item)).cloned();
                info!("{}: not built yet", label.unwrap_or_default());
            }
            _ => {}
        }
        Outcome::Stay
    }

    /// The rename dialog's OK: the name, at most nine letters, on the
    /// formation's button (`FUN_0056e8c1`).
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        let name = cx.state.formation_name.take();
        let (Some(item), Reply::Ok, Some(name)) = (self.renaming.take(), reply, name) else {
            return Outcome::Stay;
        };
        let name: String = name.chars().take(NAME_MOST).collect();
        if let Some(choices) = control(cx.dialog, CHOICES).and_then(|c| view.options_mut(c))
            && let Some(label) = choices.labels.get_mut(item)
        {
            label.clone_from(&name);
        }
        if let Some(kept) = self.names.get_mut(item) {
            *kept = name;
        }
        Outcome::Stay
    }
}

impl Formations {
    /// The names into the manager's formations and his record, as OK copies
    /// the dialog's formations back whole (`OnClicked_IDOK_0056e77a`).
    fn keep_names(&self, cx: &mut Cx) {
        let state = &mut *cx.state;
        let Some(season) = state.season.as_mut() else { return };
        let current = season.current;
        let Some(manager) = season.managers.get_mut(current) else { return };
        for (kept, name) in manager.formations.iter_mut().zip(&self.names) {
            kept.0.clone_from(name);
        }
        if let Some(records) = state.records.as_mut()
            && let Some(slot) = records.human_slot(current)
            && let Some(record) = records.managers.get_mut(slot)
        {
            for (f, name) in self.names.iter().enumerate() {
                record.set_formation_name(f, name);
            }
        }
    }

    /// The chosen formation's spots, each box named by the position it
    /// makes.
    fn show(&self, cx: &mut Cx, view: &mut View) {
        let Some(manager) = cx.state.season.as_ref().and_then(|s| s.manager()) else { return };
        let Some((_, spots)) = manager.formations.get(self.chosen) else { return };
        let pitch = &cx.game.rules.pitch;
        let origin = cx.dialog.frame.map_or(Vec2::ZERO, |f| f.min) + PITCH;
        for (i, &(x, y)) in spots.iter().enumerate() {
            let Some(c) = control(cx.dialog, BOXES + i as u16) else { continue };
            let position = pitch.position((x, y));
            let name = pitch.position_names.get(usize::from(position)).copied().unwrap_or(0);
            view.set_player(
                c,
                PlayerBox {
                    name: cx.game.text(name as u16).to_owned(),
                    at: Some(origin + Vec2::new(f32::from(x), f32::from(y))),
                    ..PlayerBox::default()
                },
            );
        }
    }
}

/// The rename of a formation (dialog 240, `CNeuerNameSpielsystem`): the
/// field opens on its name; OK hands the field's text back, the other
/// button leaves it be.
#[derive(Default)]
pub struct FormationName;

impl Screen for FormationName {
    fn ids(&self) -> &[u16] {
        &[FORMATION_NAME]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let name = cx.state.formation_name.clone().unwrap_or_default();
        set(view, cx.dialog, NAME_FIELD, name);
        view.focus = control(cx.dialog, NAME_FIELD);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let (ok, cancel) = ok_or_cancel(cx.dialog, target);
        if ok {
            let name = control(cx.dialog, NAME_FIELD).map(|c| view.text(c).to_owned());
            cx.state.formation_name = name;
            return Outcome::Close(Reply::Ok);
        }
        if cancel {
            return Outcome::Close(Reply::Cancel);
        }
        Outcome::Stay
    }
}
