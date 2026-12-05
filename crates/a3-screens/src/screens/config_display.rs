//! The match display's two settings pages: the 3D one (dialog 159,
//! `CKonfig3DSpiel`) and the text-mode one (dialog 160,
//! `CKonfigTextmodus`). The match screen's "Optionen" queues the page of
//! the display the match runs on: its click sets the screen's pending
//! flag (+0x4d40, `OnClicked_IDC_SPIEL_OPTIONEN`) and the next page's
//! setup (`FUN_005558ff` → `FUN_0055638b`) runs the text page while the
//! screen's display short at +0x4d3e is 0 and the 3D page else, then
//! clears the flag and redraws; the replica opens it at once and takes
//! the display from the game's own setting, since it has no 3D window.
//!
//! Each page is checks only, its own in its globals: the eight 3D ones
//! over `DAT_00b5d176`, the twelve text ones over `DAT_00b5d178`. The
//! page opens on the bits (`OnInitDialog`), OK rewrites the whole global
//! from its checks (`FUN_004f962a`, `FUN_004f9cc2`) and cancel keeps it;
//! the page's end saves nothing of its own.

use std::collections::HashMap;

use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, ok_or_cancel};
use crate::pointer::Target;
use crate::view::View;

pub const CONFIG_3D: u16 = 159;
pub const CONFIG_TEXT: u16 = 160;

/// The 3D page's eight checks and each one's bit in the global, in the
/// page's order of them (`CKonfig3DSpiel::FUN_004f940f` binds 0x191d to
/// 0x1924, `FUN_004f9517` and `FUN_004f962a` take the bits 8, 0x10, 0x20,
/// 0x40, 0x80, 1, 2 and 4 with them).
const CHECKS_3D: [(u16, u16); 8] = [
    (6429, 0x08),
    (6430, 0x10),
    (6431, 0x20),
    (6432, 0x40),
    (6433, 0x80),
    (6434, 0x01),
    (6435, 0x02),
    (6436, 0x04),
];

/// The text page's twelve checks, each its own bit from 1 up
/// (`CKonfigTextmodus` binds 0x1925 to 0x1930, its init and OK the bits
/// in that order).
const CHECKS_TEXT: [(u16, u16); 12] = [
    (6437, 0x001),
    (6438, 0x002),
    (6439, 0x004),
    (6440, 0x008),
    (6441, 0x010),
    (6442, 0x020),
    (6443, 0x040),
    (6444, 0x080),
    (6445, 0x100),
    (6446, 0x200),
    (6447, 0x400),
    (6448, 0x800),
];

/// The pages keep their titles to themselves; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [CONFIG_3D, CONFIG_TEXT] {
        let Some(dialog) = dialogs.get_mut(&id) else { continue };
        let caption =
            super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
        dialog.controls.insert(0, caption);
    }
}

#[derive(Default)]
pub struct ConfigDisplay;

impl Screen for ConfigDisplay {
    fn ids(&self) -> &[u16] {
        &[CONFIG_3D, CONFIG_TEXT]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let three_d = view.id == CONFIG_3D;
        let mask = match cx.state.records.as_ref() {
            Some(records) if three_d => records.globals.settings_3d(),
            Some(records) => records.globals.told_scenes(),
            None => 0,
        };
        for &(id, bit) in checks(view.id) {
            if let Some(check) = control(cx.dialog, id).and_then(|c| view.check_mut(c)) {
                check.checked = mask & bit != 0;
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let (ok, cancel) = ok_or_cancel(dialog, target);
        if cancel {
            return Outcome::Close(Reply::Cancel);
        }
        if ok {
            let mut mask = 0;
            for &(id, bit) in checks(view.id) {
                if let Some(check) = control(dialog, id).and_then(|c| view.check(c)) {
                    if check.checked {
                        mask |= bit;
                    }
                }
            }
            if let Some(records) = cx.state.records.as_mut() {
                if view.id == CONFIG_3D {
                    records.globals.set_settings_3d(mask);
                } else {
                    records.globals.set_told_scenes(mask);
                }
            }
            return Outcome::Close(Reply::Ok);
        }
        Outcome::Stay
    }
}

fn checks(id: u16) -> &'static [(u16, u16)] {
    if id == CONFIG_3D {
        &CHECKS_3D
    } else {
        &CHECKS_TEXT
    }
}
