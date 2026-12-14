//! The European cups' entrants and the promoted and relegated clubs
//! (dialog 55, `CEuropapokalteilnehmer`), the first of the season
//! start's overviews (`CSaisonstartAuslosungen::FUN_004991a0`; the start
//! dialog's event 0xcc opens it as well, `CMyStartDialog::FUN_0049913f`).
//!
//! It shows one played country at a time (+0x41ac), the main one first
//! (`FUN_004995a2`): the two cups' names over their columns as the new
//! game set them, and the bar below through the main country and the
//! more countries (`DAT_00b5cbb0`, `DAT_00b5cbb2[i]`; range 0 to
//! `DAT_00b5cbae`, disabled with none). Each country (`FUN_00499677`)
//! lists its block's books ([`a3_core::europe_entry::booked`],
//! [`a3_core::promotion::moves`]): the Champions League's clubs in its
//! list, the UEFA cup's in five boxes and the Intertoto's — at most two
//! of them — in four, the boxes left over empty; the first three levels'
//! relegated and promoted clubs in their six lists, every club by its
//! name (`FUN_0063e52f`). The box beside the bar names the country; the
//! window text the original sets with it (IDS_EUROPAPOKALTEILNEHMER_LAND)
//! shows nowhere, the dialog drawing no caption. OK closes.

use a3_core::europe_entry::booked;
use a3_core::promotion::moves;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::controls::slider;
use crate::pointer::Target;
use crate::view::View;

pub const EURO_PARTICIPANTS: u16 = a3_core::cycle::dialogs::EURO_PARTICIPANTS;
const OK: u16 = 1;
/// The two cups' names over their columns (`DAT_00ae668e`,
/// `DAT_00ae66ce`).
const CUP_LABELS: [u16; 2] = [1486, 1488];
/// The Champions League's list.
const CHAMPIONS: u16 = 1454;
/// The UEFA cup's five boxes and the Intertoto's four (`DAT_00880b04`,
/// `DAT_00880b18`); the Intertoto shows two clubs at most.
const UEFA: [u16; 5] = [1460, 1461, 1462, 1463, 1464];
const INTERTOTO: [u16; 4] = [1465, 1466, 1467, 1468];
const INTERTOTO_SHOWN: usize = 2;
/// The first three levels' relegated and promoted clubs' lists.
const DOWN: [u16; 3] = [5126, 5128, 5130];
const UP: [u16; 3] = [5125, 5127, 5129];
const BAR: u16 = 6292;
const COUNTRY: u16 = 5131;

#[derive(Default)]
pub struct EuroParticipants {
    /// The played countries the bar steps through, the main one first.
    countries: Vec<u16>,
}

impl EuroParticipants {
    /// A country's page (`FUN_00499677`).
    fn show(&self, cx: &Cx, view: &mut View, country: u16) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let name = |team: i16| game.club_name(Some(records), country as u8, team);
        let [champions, uefa, intertoto] = booked(records, country);
        let books = moves(records, country);
        let mut fill = |id: u16, teams: &[i16]| {
            if let Some(list) = control(dialog, id).and_then(|c| view.list_mut(c)) {
                list.rows = teams.iter().map(|&t| name(t)).collect();
                list.keys = (0..list.rows.len()).collect();
                list.inks.clear();
                list.row_icons.clear();
                list.selected = None;
                list.scroll = 0;
            }
        };
        fill(CHAMPIONS, &champions);
        for level in 0..3 {
            fill(DOWN[level], &books.down[level]);
            fill(UP[level], &books.up[level]);
        }
        for (k, id) in UEFA.into_iter().enumerate() {
            set(view, dialog, id, uefa.get(k).map_or_else(String::new, |&t| name(t)));
        }
        for (k, id) in INTERTOTO.into_iter().enumerate() {
            let team = intertoto.get(k).filter(|_| k < INTERTOTO_SHOWN);
            set(view, dialog, id, team.map_or_else(String::new, |&t| name(t)));
        }
        set(view, dialog, COUNTRY, game.world.nation(country).to_owned());
    }
}

impl Screen for EuroParticipants {
    fn ids(&self) -> &[u16] {
        &[EURO_PARTICIPANTS]
    }

    /// The cups' names, the bar at the main country, its page
    /// (`FUN_004995a2`).
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let Some(records) = cx.state.records.as_ref() else { return };
        let globals = &records.globals;
        let more = usize::try_from(globals.more_count()).unwrap_or(0).min(globals.more_countries().len());
        self.countries = std::iter::once(globals.main_country())
            .chain(globals.more_countries()[..more].iter().copied())
            .map(|c| u16::try_from(c).unwrap_or(0))
            .collect();
        for (id, name) in CUP_LABELS.into_iter().zip(records.countries.cup_names()) {
            set(view, dialog, id, name);
        }
        if let Some(c) = control(dialog, BAR) {
            let handle = slider::handle_for(&dialog.controls[c], more as i32 + 1);
            if let Some(value) = view.value_mut(c) {
                value.range = (0, more as i32);
                value.value = 0;
                value.handle = Some(handle);
            }
        }
        self.show(cx, view, self.countries[0]);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            Target::Button(c) if control(dialog, OK) == Some(c) => Outcome::Close(Reply::Ok),
            // The bar's country (`OnHScroll_00499d93`, `FUN_00499dca`).
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. }
                if control(dialog, BAR) == Some(c) =>
            {
                let at = view.value(c).map_or(0, |v| usize::try_from(v.value).unwrap_or(0));
                if let Some(&country) = self.countries.get(at) {
                    self.show(cx, view, country);
                }
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }
}
