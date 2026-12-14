//! The celebrity's tip (dialog 97, `CInfoseiteProminententip`, filled by
//! `FUN_004cc3ba`), opened from the last information's button 2018
//! (`CInfoseiteHaupt::OnClicked_IDC_INFOSEITE_PROMITIP`): the title's own
//! words "Saison %s/%s" with the season's start year and the next one's
//! last two digits as plain numbers ("%d", the whole year where it ends in
//! 00) — the competition's name `FUN_0054d473` makes goes in as a third
//! argument the words leave unread —, the celebrity's name ("%s %s",
//! `FUN_004cbed9`) and, for each match tipped, a row
//! "%s\t-\t%s\t%d\t:\t%d" of both clubs (`FUN_0063e52f`) and the goals
//! tipped. OK closes (`OnClicked_IDOK`). The tip itself is
//! [`a3_core::sim::celebrity_tip`], drawn in the pre-match walk.

use std::collections::HashMap;

use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

pub const CELEBRITY_TIP: u16 = 97;
const OK: u16 = 1;
const CAPTION_ID: u16 = 9949;
const TITLE: u16 = 2020;
const CELEBRITY: u16 = 2021;
const LIST: u16 = 2023;

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&CELEBRITY_TIP) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct CelebrityTip;

impl Screen for CelebrityTip {
    fn ids(&self) -> &[u16] {
        &[CELEBRITY_TIP]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        set(view, dialog, CAPTION_ID, dialog.title.clone());
        let Some(records) = cx.state.records.as_ref() else { return };
        let year = i32::from(records.globals.start_year());
        let next = if (year + 1) % 100 == 0 { year + 1 } else { (year + 1) % 100 };
        if let Some(c) = control(dialog, TITLE) {
            let title = dialog.controls[c].text.replacen("%s", &year.to_string(), 1).replacen("%s", &next.to_string(), 1);
            view.set_text(c, title);
        }
        let tip = &records.celebrity_tip;
        set(view, dialog, CELEBRITY, tip.name(records).unwrap_or_default());
        let rows = tip
            .tips
            .iter()
            .map(|&([hc, hn, ac, an], [home, away])| {
                let club = |country: u16, number: u16| game.club_name(Some(records), country as u8, number as i16);
                format!("{}\t-\t{}\t{home}\t:\t{away}", club(hc, hn), club(ac, an))
            })
            .collect();
        if let Some(list) = control(dialog, LIST).and_then(|c| view.list_mut(c)) {
            list.rows = rows;
            list.selected = None;
            list.scroll = 0;
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            // A row is chosen as in any list.
            Target::Row { .. } => true,
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if control(cx.dialog, OK) == Some(c) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
