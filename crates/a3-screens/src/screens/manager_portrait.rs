//! The manager's own face: the one shown on his picture, stepping through
//! the game's `portrait/` folder while he clicks it. OK writes the file
//! name of the face shown into his record, cancel leaves the old one — the
//! way the job offers' picture leads here
//! (`CJobsucheAngebot::OnClicked_IDC_TRAINER_004d38ab` runs
//! `CManagerportraitWaehlen` on its stack, seeds its buffer from the record
//! (`FUN_006a6423`) and copies it back after OK (`FUN_006a6475`)).

use std::collections::HashMap;

use a3_core::cycle::dialogs::MANAGER_PORTRAIT;
use a3_core::records::Manager;

use super::{Args, Cx, Dialog, Outcome, Reply, Screen, control, ok_or_cancel};
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

/// The picture which steps to the next face (`IDC_BILD`).
const PICTURE: u16 = 1256;
/// The face shown, fitted to the picture control (`CMyBitmap`).
const FITTED: u64 = 0x443_0000;
/// The title, which the full-screen window still writes in its band.
const CAPTION_ID: u16 = 9935;

/// The full-screen window writes its title in the band of its background
/// (`CMyDialog`, `FUN_007a0330`); the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    if let Some(dialog) = dialogs.get_mut(&MANAGER_PORTRAIT) {
        dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, dialog.title.clone()));
    }
}

#[derive(Default)]
pub struct ManagerPortrait {
    /// The folder's faces, as the original's scan collected them.
    faces: Vec<String>,
    /// The one shown.
    shown: usize,
}

impl Screen for ManagerPortrait {
    fn ids(&self) -> &[u16] {
        &[MANAGER_PORTRAIT]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        self.faces = cx.game.portraits();
        // The scan walks the faces until one equals the record's name
        // (`FUN_00402e70`'s `strcmp`); if none does, the first shows.
        let current = own_manager(cx).map_or_else(String::new, |manager| manager.portrait());
        self.shown =
            self.faces.iter().position(|face| face.eq_ignore_ascii_case(&current)).unwrap_or(0);
        if let Some(picture) = control(cx.dialog, PICTURE) {
            view.set_clickable(picture, true);
        }
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        if let Target::Control(picture) = target {
            if cx.dialog.controls[picture].id == Some(PICTURE) && !self.faces.is_empty() {
                // The click steps to the next face, from the last one
                // back to the first (`OnClicked_IDC_BILD_00501efe`).
                self.shown = (self.shown + 1) % self.faces.len();
                self.show(cx, view);
            }
            return Outcome::Stay;
        }
        let (ok, cancel) = ok_or_cancel(cx.dialog, target);
        if ok {
            if let (Some(manager), Some(face)) = (own_manager_mut(cx), self.faces.get(self.shown)) {
                manager.set_portrait(face);
            }
            return Outcome::Close(Reply::Ok);
        }
        if cancel { Outcome::Close(Reply::Cancel) } else { Outcome::Stay }
    }
}

impl ManagerPortrait {
    /// The face shown, stretched into the control as its `CMyBitmap`
    /// draws it.
    fn show(&self, cx: &Cx, view: &mut View) {
        let Some(picture) = control(cx.dialog, PICTURE) else { return };
        let image = self
            .faces
            .get(self.shown)
            .and_then(|face| {
                Picture { black_clear: false, ..Picture::file(format!("portrait/{face}")) }
                    .load(cx.game)
                    .ok()
            })
            .map(|image| {
                let r = cx.dialog.controls[picture].rect;
                super::illegal::stretch(&image, r.width() as u32, r.height() as u32)
            });
        let face = u64::try_from(self.shown).unwrap_or(0);
        view.set_picture(picture, image.map(|image| Picture::drawn(FITTED + face, image)));
    }
}

/// The manager whose turn it is, his record.
fn own_manager<'a>(cx: &'a Cx) -> Option<&'a Manager> {
    let season = cx.state.season.as_ref()?;
    let records = cx.state.records.as_ref()?;
    records.managers.get(records.human_slot(season.current)?)
}

fn own_manager_mut<'a>(cx: &'a mut Cx) -> Option<&'a mut Manager> {
    let current = cx.state.season.as_ref()?.current;
    let records = cx.state.records.as_mut()?;
    let slot = records.human_slot(current)?;
    records.managers.get_mut(slot)
}
