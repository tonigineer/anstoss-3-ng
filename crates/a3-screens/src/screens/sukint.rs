//! The trainer's interview on his club's league match (dialog 444,
//! `IDD_SUKINTERVIEW`, "ANSTOSS3 - Trainerinterview"): the question at
//! the top, the three answers below to click, the same places as the
//! reporter's interview (383) takes. The day's settlement drew which
//! two questions the man answers ([`a3_core::sukint`]); each click
//! stands one answer and brings the next question up, the last closes
//! (`FUN_00728f20` stores the section and question asked, nothing
//! reads the answer back). The words are `texte/sukint.txt`, four
//! sections of six, five, six and seven question-and-answer blocks,
//! each section followed by a line of its own; `%1` names the man
//! asked, `%2` his opposing manager.

use a3_core::cycle::dialogs::SUKINTERVIEW;

use super::{Args, Cx, Outcome, Reply, Screen, control, set};
use crate::pointer::Target;
use crate::view::View;

/// The question, the answers, OK — the places 383 has too.
const WORDS: u16 = 3610;
const ANSWERS: [u16; 3] = [4735, 4736, 4737];
const OK: u16 = 1;
/// The sections' question counts, as `FUN_0072868d` rolls them.
const COUNTS: [usize; 4] = [6, 5, 6, 7];

#[derive(Default)]
pub struct SukintScreen {
    /// The file's lines, read once.
    lines: Option<Vec<String>>,
}

impl SukintScreen {
    /// The line of a section's question or one of its answers: every
    /// block is four lines, every section followed by one of its own.
    fn line(&self, section: usize, question: usize, which: usize) -> String {
        let base = COUNTS
            .iter()
            .take(section)
            .map(|&count| count * 4 + 1)
            .sum::<usize>()
            + question * 4
            + which;
        self.lines.as_ref().and_then(|lines| lines.get(base)).cloned().unwrap_or_default()
    }

    fn show(&mut self, cx: &mut Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(interview) = cx.state.season.as_ref().and_then(|s| s.sukint.as_ref()) else { return };
        let Some((section, question)) = interview.page() else { return };
        let said = |which: usize| {
            self.line(section, question, which)
                .replacen("%1", &interview.first, 1)
                .replacen("%2", &interview.second, 1)
        };
        set(view, dialog, WORDS, said(0));
        for (id, which) in ANSWERS.into_iter().zip(1..=3) {
            set(view, dialog, id, said(which));
        }
    }
}

impl Screen for SukintScreen {
    fn ids(&self) -> &[u16] {
        &[SUKINTERVIEW]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        if self.lines.is_none() {
            self.lines = cx.game.file("texte/sukint.txt").ok().map(|bytes| {
                bytes
                    .split(|&b| b == b'\r')
                    .map(|line| {
                        let line = line.strip_suffix(&[b'\n'][..]).unwrap_or(line);
                        a3_files::sav::cp1252(line)
                    })
                    .collect()
            });
        }
        let dialog = cx.dialog;
        for id in ANSWERS {
            if let Some(c) = control(dialog, id) {
                view.set_clickable(c, true);
            }
        }
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let clicked = match target {
            Target::Control(c) => ANSWERS.iter().any(|&id| dialog.controls[c].id == Some(id)),
            Target::Button(c) if dialog.controls[c].id == Some(OK) => {
                return Outcome::Close(Reply::Ok);
            }
            _ => false,
        };
        if !clicked {
            return Outcome::Stay;
        }
        let more = cx
            .state
            .season
            .as_mut()
            .and_then(|s| s.sukint.as_mut())
            .is_some_and(|interview| interview.go_on());
        if more {
            self.show(cx, view);
            Outcome::Stay
        } else {
            Outcome::Close(Reply::Ok)
        }
    }
}
