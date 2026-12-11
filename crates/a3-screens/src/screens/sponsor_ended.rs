//! A moved human club's main sponsor contract, dissolved by the new
//! season's clubs' walk ([`a3_core::settlement::SponsorEnded`], message
//! 0x10c): the start dialog runs the club's trainer dialog 21
//! `CAufloesungSponsorenvertrag` modally (`CMyStartDialog::FUN_00717a8e`,
//! `FUN_007a0bfd`; a club naming no trainer posts to nobody, and the
//! dialog only opens where the man's record names a club — his record's
//! club (+0x1e, +0x20), which is the one shown). The init
//! (`FUN_00479116`) puts his two names behind the title in the caption
//! (`sprintf` " %s %s", 0x87f540), draws the sponsor's logo as
//! `FUN_006960ed` has it, and where the club went down (team +0x110 bit
//! 8, `FUN_0069a221`) says game text 2618 in the static instead of the
//! resource's ascent words; the static's second line and the header
//! stand from the resource. OK (`FUN_004792dc`) closes, and nothing
//! further happens.

use std::collections::HashMap;

use a3_core::cycle::dialogs::SPONSOR_CONTRACT_END;
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

/// The logo, the dissolution's words and OK (`FUN_004790ae`'s map).
const LOGO: u16 = 1302;
const TEXT: u16 = 1303;
const OK: u16 = 1304;
/// The team's season flags and the relegation's bit (`FUN_0069a221`).
const FLAGS: usize = 0x110;
const RELEGATED: u16 = 8;
/// The static's words when the club went down.
const DOWN: u16 = 2618;

/// The dialog keeps its title to itself; the caption bar takes it, as the
/// original writes it there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&SPONSOR_CONTRACT_END) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct SponsorEnded;

impl Screen for SponsorEnded {
    fn ids(&self) -> &[u16] {
        &[SPONSOR_CONTRACT_END]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Args::SponsorEnded(ended) = args else { return };
        let Some(records) = cx.state.records.as_ref() else { return };
        // The post's man by his number (`FUN_006a426b`); his record's
        // club (+0x1e, +0x20) is the one the dialog shows.
        let Some(m) = usize::from(ended.manager).checked_sub(1).and_then(|i| records.managers.get(i)) else {
            return;
        };
        set(view, dialog, CAPTION_ID, format!("{} {} {}", dialog.title, m.first_name(), m.last_name()));
        if let Some(team) = records.team(m.country(), m.team()) {
            super::kalkulation::sponsor_logo(view, dialog, LOGO, super::kalkulation::club_sponsor(team));
            if team.get::<u16>(FLAGS) & RELEGATED != 0 {
                let words = cx.game.text(DOWN).to_owned();
                set(view, dialog, TEXT, words);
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
