//! The line-ups behind the match report's button (dialog 202
//! `IDD_SPIELBERICHT_AUFSTELLUNGEN`, `CSpielberichtAufstellung`), which
//! `IDC_SPB_STD_AUFSTELLUNGEN` opens over the report shown, for that
//! report's club (`OnClicked_IDC_SPB_STD_AUFSTELLUNGEN`). The report
//! stands behind the lists (`FUN_0063f430`): the two club names (2990 and
//! 2992, from the report's sides) above the home side's list (2988, its
//! eleven at +0xb0 and reserves at +0xc6) and the away side's (2989, at
//! +0x2a4 and +0x2ba); its two column headers are the template's. A man
//! of the lists stands only where his match bits say he played
//! (`FUN_00550a19`): his name, whether he came on and went off ("Ja"
//! 0x404, "Nein" 0x405), his goals of the match, his two grades in
//! halves; a sent-off man red, a cautioned one yellow. OK closes
//! (`OnClicked_IDC_SPIELB_AUF_OK`).

use std::collections::HashMap;

use a3_core::cycle::dialogs::MATCH_LINEUPS;
use a3_files::rch::Dialog;

use super::match_report::report_of;
use super::match_screen::man;
use super::{Args, Cx, Outcome, Reply, Screen, control, ok_or_cancel, set};
use crate::pointer::Target;
use crate::view::View;

/// The lists and the clubs' names (`CSpielberichtAufstellung::FUN_005505e2`),
/// home's first.
const LISTS: [u16; 2] = [2988, 2989];
const CLUBS: [u16; 2] = [2990, 2992];
/// The caption this popup draws at its top, its title.
pub(crate) const CAPTION_ID: u16 = 9935;

/// Puts the line-ups window's title into its caption band.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    if let Some(dialog) = dialogs.get_mut(&MATCH_LINEUPS) {
        let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
        dialog.controls.insert(0, caption);
    }
}
/// "Ja" and "Nein".
const YES: u16 = 0x404;
const NO: u16 = 0x405;
/// The match bits (R+0x25b, L+0x57): he played, came on, went off, was
/// cautioned, was sent off — for a second yellow or straight over the
/// two bits.
const PLAYED: u8 = 1;
const CAME_ON: u8 = 2;
const WENT_OFF: u8 = 4;
const CAUTIONED: u8 = 8;
const SENT_OFF: u8 = 0x30;
/// The inks of the two (`FUN_00550a19`'s COLORREFs 0xff and 0xaad2).
const SENT_INK: [u8; 3] = [255, 0, 0];
const CAUTION_INK: [u8; 3] = [0xd2, 0xaa, 0];

/// One side's men who played, each as the original's row builder makes
/// it (`FUN_00550a19`): name, coming on and going off, the man's goals
/// of the match and his grades — the match's low nibble of +0x273 plain,
/// his form the high nibble in brackets, both halves.
fn rows(cx: &Cx, ids: impl IntoIterator<Item = i16>, yes: &str, no: &str) -> Vec<(String, Option<[u8; 3]>)> {
    let Some(records) = cx.state.records.as_ref() else { return Vec::new() };
    let mut men = Vec::new();
    for id in ids {
        if id == 0 {
            continue;
        }
        let Some(p) = records.player(id as u16) else { continue };
        let bits = p.match_bits();
        if bits & PLAYED == 0 {
            continue;
        }
        let match_grade = p.grade();
        let half = |nibble: u8| format!("{:.1}", f32::from(nibble) / 2.0);
        let plain = |nibble: u8| if nibble == 0 { "-".to_owned() } else { half(nibble) };
        let form = |nibble: u8| if nibble == 0 { "(-)".to_owned() } else { format!("({})", half(nibble)) };
        let goals = if p.scorer_marks() == 0 { "-".to_owned() } else { p.scorer_marks().to_string() };
        let came = if bits & CAME_ON != 0 { yes } else { no };
        let went = if bits & WENT_OFF != 0 { yes } else { no };
        let row = format!(
            "{}\t{came}\t{went}\t{goals}\t{}\t{}",
            man(cx, id as u16),
            plain(match_grade & 0xf),
            form(match_grade >> 4)
        );
        let ink = if bits & SENT_OFF != 0 {
            Some(SENT_INK)
        } else if bits & CAUTIONED != 0 {
            Some(CAUTION_INK)
        } else {
            None
        };
        men.push((row, ink));
    }
    men
}

#[derive(Default)]
pub struct ReportLineups;

impl Screen for ReportLineups {
    fn ids(&self) -> &[u16] {
        &[MATCH_LINEUPS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::ReportLineups(country, number) = args else { return };
        let Some(records) = cx.state.records.as_ref() else { return };
        let (game, yes, no) = (cx.game, cx.game.text(YES), cx.game.text(NO));
        let Some(report) = report_of(records, (country, number)) else { return };
        set(view, dialog, CAPTION_ID, cx.dialog.title.clone());
        for (k, side) in report.sides().into_iter().enumerate() {
            set(view, dialog, CLUBS[k], game.club_name(Some(records), side.0, side.1));
        }
        for (k, away) in [false, true].into_iter().enumerate() {
            let (eleven, reserves) = report.line_up(away);
            let men = rows(cx, eleven.into_iter().chain(reserves), &yes, &no);
            if let Some(list) = control(dialog, LISTS[k]).and_then(|c| view.list_mut(c)) {
                list.keys = (0..men.len()).collect();
                list.rows = men.iter().map(|m| m.0.clone()).collect();
                list.inks = men.iter().map(|m| m.1).collect();
                list.spans = vec![false; men.len()];
                list.scroll = 0;
                list.selected = None;
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        if ok_or_cancel(cx.dialog, target).0 {
            return Outcome::Close(Reply::Ok);
        }
        Outcome::Stay
    }
}
