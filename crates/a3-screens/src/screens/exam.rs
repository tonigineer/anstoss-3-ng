//! The trainer's and manager's further training on day 210 (dialog 65,
//! `CFortbildungTrainerManager`, `IDD_FORTBILDUNG_TRAINER_UND_MANAGER`):
//! the candidate's name, the fault points he may gather and has, the
//! question's number and text, its three answers to click — the text or the
//! bullet before it (`OnClicked_IDC_FORTB_ANTW1` … 3, the message map
//! sending 6316 … 6318 to the same handlers). An answer's verdict stands
//! 2.5 s, clicks dropped meanwhile (`OnUser7E7`); after the sixth the
//! sitting's verdict takes the question's place, the bullets go and the
//! OK button, hidden till then, ends it (`FUN_004a7eeb`). The rules are
//! [`a3_core::exam`]'s.

use std::collections::HashMap;

use a3_core::cycle::dialogs::EXAM;
use a3_core::exam::{self, Asked, Sitting};
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, set};
use crate::controls::ControlState;
use crate::pointer::Target;
use crate::view::View;

const NAME: u16 = 1640;
const ALLOWED: u16 = 1643;
const POINTS: u16 = 1644;
const QUESTION: u16 = 1645;
const SAID: u16 = 1646;
const OK: u16 = 1650;
/// "Frage %d von 6", the format the dialog's own text holds (+0x215c).
const NUMBER: u16 = 1651;
const ROWS: [u16; 3] = [1647, 1648, 1649];
const BULLETS: [u16; 3] = [6316, 6317, 6318];
/// The bullets' ball, standing on its first frame (`DAT_0088115c` given
/// to `FUN_00795a23` without playing).
const BULLET_FRAMES: [u16; 6] = [1856, 1861, 1857, 1858, 1859, 1860];
/// The right answer's row while its verdict stands (`FUN_007aea17(0xff)`,
/// the colour reference of red; nought again at the next question).
const RIGHT_INK: [u8; 3] = [255, 0, 0];

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&EXAM) else { return };
    let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct ExamScreen {
    /// How long the answer's verdict has stood.
    shown: f32,
}

fn sitting<'a>(cx: &'a mut Cx) -> Option<&'a mut Sitting> {
    cx.state.season.as_mut()?.exam.as_mut()?.sitting.as_mut()
}

impl ExamScreen {
    fn show(&mut self, cx: &mut Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(s) = sitting(cx).cloned() else { return };
        set(view, dialog, NAME, s.name.clone());
        set(view, dialog, ALLOWED, s.allowed.to_string());
        set(view, dialog, POINTS, s.points.to_string());
        let done = s.passed.is_some();
        let question = match (&s.asked, s.passed) {
            (_, Some(passed)) => game.text(if passed { exam::PASSED_TEXT } else { exam::FAILED_TEXT }).to_owned(),
            (Asked::Club(text), None) => game.text(*text).to_owned(),
            (Asked::File(text), None) => text.clone(),
        };
        set(view, dialog, QUESTION, question);
        let number = match control(dialog, NUMBER) {
            _ if done => game.text(exam::RESULT_TEXT).to_owned(),
            Some(c) => dialog.controls[c].text.replacen("%d", &s.number.to_string(), 1),
            None => String::new(),
        };
        set(view, dialog, NUMBER, number);
        let said = match s.said {
            Some(true) => game.text(exam::RIGHT_TEXT).to_owned(),
            Some(false) => format!("{} {}", game.text(exam::WRONG_TEXT), s.right),
            None => String::new(),
        };
        set(view, dialog, SAID, said);
        for (k, (id, row)) in ROWS.into_iter().zip(&s.rows).enumerate() {
            set(view, dialog, id, row.clone());
            if let Some(ControlState::Static(st)) = control(dialog, id).map(|c| &mut view.controls[c].state) {
                st.ink = (s.said.is_some() && k == s.right_row).then_some(RIGHT_INK);
            }
        }
        for id in BULLETS {
            if let Some(c) = control(dialog, id) {
                view.controls[c].hidden = done;
            }
        }
        if let Some(c) = control(dialog, OK) {
            view.controls[c].hidden = !done;
        }
    }
}

impl Screen for ExamScreen {
    fn ids(&self) -> &[u16] {
        &[EXAM]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        for id in ROWS.into_iter().chain(BULLETS) {
            if let Some(c) = control(dialog, id) {
                view.set_clickable(c, true);
            }
        }
        for id in BULLETS {
            if let Some(ball) = control(dialog, id).and_then(|c| view.anim_mut(c)) {
                ball.frames = BULLET_FRAMES.to_vec();
                ball.frame = 0;
                ball.playing = false;
            }
        }
        self.shown = 0.0;
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            Target::Control(c) => {
                let Some(row) = dialog.controls[c].id.and_then(|id| {
                    ROWS.iter().position(|&r| r == id).or_else(|| BULLETS.iter().position(|&b| b == id))
                }) else {
                    return Outcome::Stay;
                };
                // The row's ball turns, whether the answer is taken or not
                // (`FUN_007957a4` before `FUN_004a7b4f`).
                if let Some(ball) = control(dialog, BULLETS[row]).and_then(|c| view.anim_mut(c)) {
                    ball.playing = true;
                }
                let Some(season) = cx.state.season.as_mut() else { return Outcome::Stay };
                let random = &mut season.random;
                let Some(s) = season.exam.as_mut().and_then(|e| e.sitting.as_mut()) else { return Outcome::Stay };
                if s.answer(row, random) {
                    self.shown = 0.0;
                    self.show(cx, view);
                }
                Outcome::Stay
            }
            Target::Button(c) if dialog.controls[c].id == Some(OK) => {
                if sitting(cx).is_some_and(|s| s.passed.is_some()) {
                    Outcome::Close(Reply::Ok)
                } else {
                    Outcome::Stay
                }
            }
            _ => Outcome::Stay,
        }
    }

    fn tick(&mut self, cx: &mut Cx, view: &mut View, seconds: f32) -> Outcome {
        if !sitting(cx).is_some_and(|s| s.waiting()) {
            return Outcome::Stay;
        }
        self.shown += seconds;
        if self.shown < exam::ANSWER_SECONDS {
            return Outcome::Stay;
        }
        self.shown = 0.0;
        // The balls stop (`OnUser7E7`'s three `FUN_007958ee`).
        for id in BULLETS {
            if let Some(ball) = control(cx.dialog, id).and_then(|c| view.anim_mut(c)) {
                ball.playing = false;
            }
        }
        if let Some(season) = cx.state.season.as_mut() {
            let random = &mut season.random;
            if let Some(s) = season.exam.as_mut().and_then(|e| e.sitting.as_mut()) {
                s.go_on(random);
            }
        }
        self.show(cx, view);
        Outcome::Stay
    }
}
