//! The day's paper (dialog 331 `IDD_ZEITUNG`, "ANSTOSS 3 - Die Schlagzeile
//! des Tages", class `CZeitung`): the headline dump posts it
//! (`FUN_0078a0f5`'s `FUN_006505fb(0x100, 1, 1)` — hence it is posted only
//! when the queue held one) and the start dialog opens it on that post
//! (`FUN_005d83ef`) while the options' paper byte (`DAT_00b5d148`) stands
//! on. The init (`FUN_005d856c`) writes today's date (`FUN_00676008`) into
//! 6295 and the published item's headline and body into 4304 and 5333; the
//! pair for an empty queue (`DAT_00a2dfe8`, `DAT_00a2dfe9`) is out of
//! reach, the dump clears only after the close. OK (`FUN_005d86ff`) is the
//! one control that works.

use a3_core::cycle::dialogs::NEWSPAPER;

use super::{Args, Cx, Outcome, Reply, Screen, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

/// The date line, the headline and its body (`CZeitung::FUN_005d84e9`).
const DATE: u16 = 6295;
const HEADLINE: u16 = 4304;
const BODY: u16 = 5333;
/// `IDC_ZEITUNG_OK`.
const OK: u16 = 4303;
/// Today's date (text 1776 "%1, %2.%3.%4", the weekdays from text 1779
/// by the day modulo seven, `FUN_00676008`).
const DATE_TEXT: u16 = 1776;
const WEEKDAY_TEXTS: u16 = 1779;

#[derive(Default)]
pub struct Newspaper;

impl Screen for Newspaper {
    fn ids(&self) -> &[u16] {
        &[NEWSPAPER]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Some(records) = cx.state.records.as_ref() else { return };
        let Some(season) = cx.state.season.as_ref() else { return };
        let day = season.day;
        let date = records.globals.date_of(day as i16).map_or_else(String::new, |d| {
            use chrono::Datelike;
            cx.game.text(DATE_TEXT)
                .replace("%1", cx.game.text(WEEKDAY_TEXTS + (day % 7) as u16))
                .replace("%2", &d.day().to_string())
                .replace("%3", &d.month().to_string())
                .replace("%4", &d.year().to_string())
        });
        set(view, dialog, DATE, date);
        if let Some(item) = season.newspaper.as_ref() {
            set(view, dialog, HEADLINE, item.headline.clone());
            set(view, dialog, BODY, item.body.clone());
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
