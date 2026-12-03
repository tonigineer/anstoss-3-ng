//! A dismissed human manager's farewell from his club (`CEntlassung`,
//! dialog 49, the message 0x108 the start dialog `FUN_00494339` answers):
//! his club's press conference over letting him go. Its init
//! (`FUN_00494624`) puts his two names behind the title in the caption
//! (game text 2309 "ANSTOSS 3 - Entlassung %s" filled with "%s %s",
//! 0x8807ac), puts the club's name behind the header's resource words
//! ("Pressekonferenz", `sprintf` "%s %s"), and says its words in the
//! static: the man's contract expiry — game text 3104 with its club
//! words expanded (`FUN_00733401`) — for reasons 1 and 2 with his names
//! above it (`sprintf` "%s\n\n%s"), else the greeting (3105) over the
//! speech picked for the notice, game text 3083 + the tone
//! ([`a3_core::goodbye::dismissal_tone`]). The speech's wav
//! ("entlassung/en<tone+1>.wav") stays silent as in the other dialogs.
//! OK (`FUN_00494339` again) closes it; the severance dialog 1
//! `CAbfindungDialog` the original opens after it when the notice's
//! severance stands is not built (dlg-contract-dissolution).

use std::collections::HashMap;

use a3_core::cycle::dialogs::DISMISSAL;
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

/// OK, the words and the press conference header.
const OK: u16 = 1443;
const MESSAGE: u16 = 1444;
const HEADER: u16 = 6416;
/// The twenty-one speeches, the greeting and the expiry's words.
const SPEECHES: u16 = 3083;
const INTRO: u16 = 3105;
const EXPIRY: u16 = 3104;

/// The dialog keeps its title to itself; the caption bar takes it, as the
/// original writes it into the window text (`FUN_00494624`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&DISMISSAL) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct Dismissal;

impl Screen for Dismissal {
    fn ids(&self) -> &[u16] {
        &[DISMISSAL]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Args::Dismissal { notice, tone } = args else { return };
        let Some(records) = cx.state.records.as_ref() else { return };
        // The notice's man by his number (its word 1).
        let Some(m) = usize::try_from(notice.manager - 1).ok().and_then(|i| records.managers.get(i)) else {
            return;
        };
        set(view, dialog, CAPTION_ID, format!("{} {} {}", dialog.title, m.first_name(), m.last_name()));
        // "Pressekonferenz <club>", over the resource's words.
        let header = control(dialog, HEADER).map_or_else(String::new, |c| dialog.controls[c].text.clone());
        let club = cx.game.club_name(Some(records), notice.country, notice.number as i16);
        set(view, dialog, HEADER, format!("{header} {club}"));
        let (first, last) = (m.first_name(), m.last_name());
        let message = if matches!(notice.reason, 1 | 2) {
            let words = cx.game.with_club_side(cx.game.text(EXPIRY), records, (notice.country, notice.number as i16));
            format!("{first} {last}\n\n{words}")
        } else {
            format!("{}\n\n{}", cx.game.text(INTRO), cx.game.text(SPEECHES + tone as u16))
        };
        set(view, dialog, MESSAGE, message);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
