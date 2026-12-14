//! The game's end at the season's turn, in its three windows: the
//! doctor's word for the human manager grown past his age (dialog 20,
//! `CArztBeendetSpiel`, init `FUN_004778cd` — its banner takes "Karriereende"
//! with his two names, `sprintf` "%s %s %s" of game text 2903, and OK
//! with 1301 opens 342 over it), the ask what becomes of a game whose
//! fixed length has run out (dialog 303 `CUnendlicherSpielmodus`, init
//! `FUN_005b17cc`), and the same ask of a career (dialog 342
//! `CSpielendeKarriere`, init `FUN_00557820`) — both with the question
//! taking the manager's two names for their "%s %s", the ball turning
//! like the question's, and the picture's options answering at once.
//! What opens them and what their choices do is the game end in
//! [`a3_core::cycle`].

use std::collections::HashMap;

use a3_core::cycle::dialogs::{CAREER_OVER, DOCTOR, GAME_OVER};
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

/// The doctor's OK and his banner naming the career's end.
const DOCTOR_OK: u16 = 1301;
const DOCTOR_BANNER: u16 = 6463;
/// "Karriereende" (`FUN_00730300` with 0xb57).
const CAREER_END: u16 = 2903;
/// The question, the turning ball and the picture's options of both asks.
const QUESTION: u16 = 4044;
const BALL: u16 = 4048;
const OPTIONS: u16 = 4045;

/// The two asks take a caption bar; the doctor's window stands without a
/// frame of its own, as in the templates.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [GAME_OVER, CAREER_OVER] {
        let Some(dialog) = dialogs.get_mut(&id) else { continue };
        let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
        dialog.controls.insert(0, caption);
    }
}

/// The manager whose game ends, by his record's `slot`, as "first last".
fn name(cx: &Cx, slot: usize) -> String {
    cx.state
        .records
        .as_ref()
        .and_then(|records| records.managers.get(slot))
        .map_or_else(String::new, |m| format!("{} {}", m.first_name(), m.last_name()))
}

/// Fills what both asks share: the question's names and the turning ball
/// (`FUN_005b187f` and `FUN_005578d5` take the manager for their "%s
/// %s"; the ball plays the frames of the question).
fn open_ask(cx: &mut Cx, view: &mut View, slot: usize) {
    let dialog = cx.dialog;
    let template = control(dialog, QUESTION).map_or_else(String::new, |c| dialog.controls[c].text.clone());
    set(view, dialog, QUESTION, template.replacen("%s %s", &name(cx, slot), 1));
    if let Some(ani) = control(dialog, BALL).and_then(|c| view.anim_mut(c)) {
        ani.frames = super::popups::question_frames();
        ani.playing = true;
    }
    mark_inert(view, dialog, |t| matches!(t, Target::Option { .. }));
}

/// The ask's answer: the option chosen closes the window at once
/// (`OnClicked` of the picture, which the window keeps to answer with);
/// a window closed without one is the ask's Cancel.
fn ask_input(cx: &mut Cx, target: Target) -> Outcome {
    if let Target::Option { control: c, item } = target {
        if cx.dialog.controls[c].id == Some(OPTIONS) {
            return Outcome::Close(Reply::Choice(item));
        }
    }
    let (_, cancel) = super::ok_or_cancel(cx.dialog, target);
    if cancel {
        return Outcome::Close(Reply::Cancel);
    }
    Outcome::Stay
}

/// The doctor ending his game (`CArztBeendetSpiel`).
#[derive(Default)]
pub struct Doctor;

impl Screen for Doctor {
    fn ids(&self) -> &[u16] {
        &[DOCTOR]
    }

    /// `FUN_004778cd`: the banner's "Karriereende" with the man's two
    /// names; the doctor's long words and the OK stay as the template
    /// has them.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(DOCTOR_OK),
            _ => false,
        });
        let Args::GameEnd(slot) = args else { return };
        set(view, dialog, DOCTOR_BANNER, format!("{} {}", cx.game.text(CAREER_END), name(cx, slot)));
    }

    /// OK (`FUN_007a0d0e`); the cycle opens 342 over it.
    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let (ok, cancel) = super::ok_or_cancel(cx.dialog, target);
        if ok {
            return Outcome::Close(Reply::Ok);
        }
        if cancel {
            return Outcome::Close(Reply::Cancel);
        }
        Outcome::Stay
    }
}

/// The ask what becomes of a game whose fixed length is through
/// (`CUnendlicherSpielmodus`).
#[derive(Default)]
pub struct GameOver;

impl Screen for GameOver {
    fn ids(&self) -> &[u16] {
        &[GAME_OVER]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let Args::GameEnd(slot) = args else { return };
        open_ask(cx, view, slot);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        ask_input(cx, target)
    }
}

/// The same ask of a career, over the doctor's OK
/// (`CSpielendeKarriere`).
#[derive(Default)]
pub struct CareerOver;

impl Screen for CareerOver {
    fn ids(&self) -> &[u16] {
        &[CAREER_OVER]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let Args::GameEnd(slot) = args else { return };
        open_ask(cx, view, slot);
    }

    /// Its picture holds only two options; the first, not playing on any
    /// more, is the cycle's choice 1 (`FUN_00557a73`).
    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        ask_input(cx, target)
    }
}
