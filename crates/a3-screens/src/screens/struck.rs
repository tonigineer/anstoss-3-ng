//! The men struck from the transfer list since the day's last start
//! (dialog 321 `CVonTransferlisteGestrichen`, event 0x84 →
//! `CMyStartDialog::FUN_005c71bf`, run modally by `FUN_007a0bfd`): the
//! day's start copied the list ([`a3_core::transfer_week::Struck`]) and
//! the init (`FUN_005c736c`) reads it back (`FUN_0075a07e`), a row for
//! each man, "%s\t%s\t%d\t%d\t%s\t%s": his names (`FUN_00637cbb`), his
//! position's name (`FUN_007312e4`), strength and age, then his club
//! (`FUN_0063e52f`). A man who moved goes into the transfers' list (4158)
//! with the club he went to; the rest into the other reasons' list
//! (4159) with the reason: no year left (0xc9d), sent away abroad
//! (0xc9c), or none. OK (`OnClicked_IDOK`) closes.

use std::collections::HashMap;

use a3_core::cycle::dialogs::STRUCK;
use a3_core::transfer_week::{STRUCK_ABROAD, STRUCK_LEFT, STRUCK_MOVED, Struck as Row};
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// The lists (`FUN_005c7304`) and OK.
const TRANSFERS: u16 = 4158;
const OTHERS: u16 = 4159;
const OK: u16 = 1;
/// The reasons: no year left, a club abroad sent him away.
const LEFT_TEXT: u16 = 0xc9d;
const ABROAD_TEXT: u16 = 0xc9c;

/// The caption bar takes the dialog's title, as the original writes it
/// there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&STRUCK) else { return };
    let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct Struck;

/// Both names, or the one he has (`FUN_00637cbb`).
fn name(records: &a3_core::records::Records, [first, last]: [u16; 2]) -> String {
    match (first, last) {
        (0, 0) => String::new(),
        (0, one) | (one, 0) => records.name(one).to_owned(),
        _ => format!("{} {}", records.name(first), records.name(last)),
    }
}

/// A row as `FUN_005c736c` writes it, and whether it goes into the
/// transfers' list.
fn row(cx: &Cx, records: &a3_core::records::Records, s: &Row) -> (bool, String) {
    let game = cx.game;
    let position = super::poaching::POSITIONS.get(usize::from(s.position)).map_or("", |&t| game.text(t));
    let club = |(country, number): (u8, i16)| game.club_name(Some(records), country, number);
    let last = match s.kind {
        STRUCK_MOVED => club(s.to),
        STRUCK_LEFT => game.text(LEFT_TEXT).to_owned(),
        STRUCK_ABROAD => game.text(ABROAD_TEXT).to_owned(),
        _ => String::new(),
    };
    let text = format!(
        "{}\t{position}\t{}\t{}\t{}\t{last}",
        name(records, s.names),
        s.strength,
        s.age,
        club(s.from),
    );
    (s.kind == STRUCK_MOVED, text)
}

impl Screen for Struck {
    fn ids(&self) -> &[u16] {
        &[STRUCK]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Some(records) = cx.state.records.as_ref() else { return };
        let struck = cx.state.season.as_ref().map(|s| s.struck.clone()).unwrap_or_default();
        let (mut moved, mut others) = (Vec::new(), Vec::new());
        for s in &struck {
            match row(cx, records, s) {
                (true, text) => moved.push(text),
                (false, text) => others.push(text),
            }
        }
        for (id, rows) in [(TRANSFERS, moved), (OTHERS, others)] {
            if let Some(list) = control(dialog, id).and_then(|c| view.list_mut(c)) {
                list.keys = (0..rows.len()).collect();
                list.rows = rows;
                list.inks.clear();
                list.row_icons.clear();
                list.selected = None;
                list.scroll = 0;
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
