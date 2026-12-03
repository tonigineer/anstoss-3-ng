//! The points the week's judging left a man on his abilities (dialog 375
//! `CEigenschaftenSteig` "Steigerung der Fähigkeiten", `IDD_EIGENSCHAFTEN_STEIG`,
//! the start dialog's handling of event 0x106,
//! `CMyStartDialog::FUN_004f5ff9`, run modally): the judging raised his
//! standing ([`a3_core::judging`]), and the new standing is worth more
//! ability points than the old ([`a3_core::skills_raised`]). Seven
//! scrollbars carry his abilities — the seven of the told standing's row
//! in his table open under them, and each only climbs to 15 from there
//! (`FUN_007ad9f3`); the figure by each counts along (`FUN_0048d205`), the
//! status line counts what is spread too little or too much (`FUN_0048d5d1`'s
//! texts 3817 to 3821, the trainer setup's), and OK — the one button —
//! only takes when all of them are spread, carrying them into his
//! standing's row and rebuilding the rows under it
//! ([`a3_core::skills_raised::commit`], `FUN_0048d2a0`).

use std::collections::HashMap;

use a3_core::cycle::dialogs::SKILLS_RAISED;
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

/// The seven scrollbars and the figures by them, in the table's order
/// (`IDC_EIGEN_AUSW_SCR*`, `IDC_EIGEN_BEF_ANZAHL*`; authority, the
/// seventh, has its own pair at 6033 and 6195).
const SLIDERS: [u16; 7] = [4702, 4703, 4704, 4705, 4706, 4707, 6033];
const FIGURES: [u16; 7] = [4708, 4709, 4710, 4711, 4712, 4713, 6195];
/// The manager's name, the points his standing raised him, the status
/// line and OK (`IDC_EIGENSCHAFTEN_AUSWAEHLEN_TEXT`, `..._LIGEN`,
/// `IDC_EIGEN_BEF_TEXT_VIELE`, `IDC_EIGEN_BEF_OK`).
const NAME: u16 = 4691;
const POINTS: u16 = 4692;
const STATUS: u16 = 4714;
const OK: u16 = 4715;
/// The status texts of `ListeDerTexte.rh`, the trainer setup's own.
const ONE_POINT_OVER: u16 = 3817;
const POINTS_OVER: u16 = 3818;
const ONE_POINT_LEFT: u16 = 3819;
const POINTS_LEFT: u16 = 3820;
const ALL_POINTS_SPENT: u16 = 3821;
/// An ability reaches to 15 (`FUN_007ad9f3`'s second end).
const TOP: i32 = 15;

/// The dialog keeps its title to itself; the caption bar takes it, as the
/// original writes it there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&SKILLS_RAISED) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct SkillsRaised {
    /// The seven values as they stand, and the sum they must add to.
    values: [i16; 7],
    allowed: i32,
}

impl Screen for SkillsRaised {
    fn ids(&self) -> &[u16] {
        &[SKILLS_RAISED]
    }

    /// `FUN_0048ca5c`: the told standing's row opens under the scrollbars,
    /// their least; his name, the points between the standings, the
    /// figures and the status line go up with them.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        *self = Self::default();
        set(view, dialog, CAPTION_ID, dialog.title.clone());
        mark_inert(view, dialog, |target| match target {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Some(manager) = crate::screens::kalkulation::own_manager(cx) else { return };
        let (allowed, told) = a3_core::skills_raised::points_of(manager);
        self.values = a3_core::skills_raised::open_row(manager);
        self.allowed = allowed;
        set(view, dialog, NAME, format!("{} {}", manager.first_name(), manager.last_name()));
        set(view, dialog, POINTS, (allowed - told).to_string());
        for n in 0..7 {
            if let Some(value) = control(dialog, SLIDERS[n]).and_then(|c| view.value_mut(c)) {
                // The bar's least is the value it opens at: the abilities
                // only ever climb (`FUN_007ad9f3(older, 0xf)`).
                value.range = (i32::from(self.values[n]), TOP);
                value.set(i32::from(self.values[n]));
            }
            set(view, dialog, FIGURES[n], self.values[n].to_string());
        }
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id.unwrap_or(0);
        match target {
            // A bar's step, its handle dragged or clicked up to: the
            // figure by it counts along, the status line with it
            // (`OnVScroll_IDC_EIGEN_AUSW_SCR` → `FUN_0048d205`).
            Target::Spin { control: c, .. }
            | Target::SliderStep { control: c, .. }
            | Target::SliderAt { control: c, .. }
            | Target::SliderTrack(c)
                if SLIDERS.contains(&id(c)) =>
            {
                let n = SLIDERS.iter().position(|&s| s == id(c)).unwrap_or(0);
                let value = view.value(c).map_or(0, |v| v.value);
                self.values[n] = i16::try_from(value).unwrap_or(0);
                set(view, dialog, FIGURES[n], self.values[n].to_string());
                self.show(cx, view);
            }
            // OK (`OnClicked_IDC_EIGEN_BEF_OK_0048d2a0`): the values into
            // his standing's row, the rows under it rebuilt; the record
            // goes back to the save as the start dialog closes it.
            Target::Button(c) if id(c) == OK => {
                let current = cx.state.season.as_ref().map(|s| s.current);
                if let (Some(current), Some(records)) = (current, cx.state.records.as_mut())
                    && let Some(slot) = records.human_slot(current)
                    && let Some(manager) = records.managers.get_mut(slot)
                {
                    a3_core::skills_raised::commit(manager, self.values);
                }
                return Outcome::Close(Reply::Ok);
            }
            _ => {}
        }
        Outcome::Stay
    }
}

impl SkillsRaised {
    /// The status line and OK (`FUN_0048d5d1`): what stands under or over
    /// the sum, named when more than a point of it is; OK stands enabled
    /// only where all is spread — or where there was nought to spread.
    fn show(&self, cx: &Cx, view: &mut View) {
        let game = cx.game;
        let sum: i32 = self.values.iter().map(|&v| i32::from(v)).sum();
        let whole = sum == self.allowed || (sum == 0 && self.allowed < 1);
        let status = if whole {
            game.text(ALL_POINTS_SPENT).to_owned()
        } else if sum == self.allowed - 1 {
            game.text(ONE_POINT_LEFT).to_owned()
        } else if self.allowed < sum {
            if sum == self.allowed + 1 {
                game.text(ONE_POINT_OVER).to_owned()
            } else {
                game.text(POINTS_OVER).replace("%d", &(sum - self.allowed).to_string())
            }
        } else {
            game.text(POINTS_LEFT).replace("%d", &(self.allowed - sum).to_string())
        };
        set(view, cx.dialog, STATUS, status);
        if let Some(c) = control(cx.dialog, OK) {
            view.set_disabled(c, !whole);
        }
    }
}
