//! The severance question of a dismissed manager (`CAbfindungDialog`,
//! dialog 1), which the press conference [`super::dismissal`] opens when
//! the notice offered a severance: its static holds the former board's
//! words, the template's first `%s` the man's two names and the second
//! the money in the game's money (`FUN_004daf8f`), the picture 1003 a
//! ball (its frames every 200 ms, `FUN_007957a4`), and the control 1002
//! his two rows. Their words are painted into the window's bitmap 2597
//! and stand nowhere else, so the rows themselves stay empty. Pointing
//! at one answers it (`FUN_007a71f7` read by the click): the second row
//! takes the severance (`FUN_006225c1`), the first has the club go on
//! paying his salary (`FUN_00622639`); there is no other way out.

use std::collections::HashMap;

use a3_core::cycle::dialogs::SEVERANCE;
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

/// The words, the ball and the two rows.
const WORDS: u16 = 1000;
const BALL: u16 = 1003;
const ROWS: u16 = 1002;
/// The two rows' words stand in the bitmap behind them, not in their
/// labels.
const ROWS_SHOWN: usize = 2;

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&SEVERANCE) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct Severance;

impl Screen for Severance {
    fn ids(&self) -> &[u16] {
        &[SEVERANCE]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        mark_inert(view, dialog, |t| matches!(t, Target::Option { control: c, .. } if dialog.controls[c].id == Some(ROWS)));
        let Args::Severance(notice) = args else { return };
        let Some(records) = cx.state.records.as_ref() else { return };
        let name = usize::try_from(notice.manager - 1)
            .ok()
            .and_then(|i| records.managers.get(i))
            .map_or_else(String::new, |m| format!("{} {}", m.first_name(), m.last_name()));
        let money = super::playerinfo::money(game, i64::from(notice.extra));
        let words = control(dialog, WORDS).map_or_else(String::new, |c| dialog.controls[c].text.clone());
        set(view, dialog, WORDS, super::finances::printf(&words, &[&name, &money]));
        if let Some(ball) = control(dialog, BALL).and_then(|b| view.anim_mut(b)) {
            ball.frames = (1745u16..=1753).chain((1746..=1752).rev()).collect();
            ball.playing = true;
        }
        if let Some(rows) = control(dialog, ROWS).and_then(|c| view.options_mut(c)) {
            // Answers, not a choice: none stands chosen, the one pointed
            // at lights up. The template's items carry their words; rows
            // past the two that answer stay dark.
            rows.actions = true;
            rows.chosen = crate::controls::options::NONE;
            for row in 0..rows.labels.len() {
                if let Some(off) = rows.off.get_mut(row) {
                    *off = row >= ROWS_SHOWN;
                }
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Option { control: c, item } if cx.dialog.controls[c].id == Some(ROWS) => {
                // The chosen row answers it and closes (`FUN_007a0d0e`
                // after the money or the flag); only its two rows lead
                // out, so any other close applies nothing, as the
                // original's nought chosen does.
                Outcome::Close(Reply::Choice(item))
            }
            _ => Outcome::Stay,
        }
    }
}
