//! The jobs at risk the week found (dialog 77 `CGefaehrdeteJobs`, event
//! 0xaf → `CMyStartDialog`, opened where [`a3_core::jobs_at_risk`] said
//! so): the init (`FUN_004aacc1` beside `FUN_004aae97`) fills the three
//! lists the week kept — the endangered staff (`FUN_005df411`,
//! `FUN_005df335`), the dismissed managers (`FUN_005df644`,
//! `FUN_005df566`) and the ticker of jobs, of which it reads only the
//! already-told entries. A staff row is "%s\t%s\t%d\t%s\t%s\t%d": the
//! man's names (his person, or a human by his number negated,
//! `FUN_006a537d`), the post's name (1103 the trainer, 1104 the manager,
//! 1105 the boss), his figure, his club (`FUN_0063e52f`), its league
//! (`FUN_0063e2df`) and its place in the table. A ticker row is
//! "%s\t%s\t%s\t%s": both names (`FUN_004ab250`), the post, the club.
//! OK closes.

use std::collections::HashMap;

use a3_core::career::JobNote;
use a3_core::cycle::dialogs::JOBS_AT_RISK;
use a3_core::jobs_at_risk::JobRisk;
use a3_core::records::Records;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// The three lists (`FUN_004aa8df`'s dialog) and OK.
const ENDANGERED: u16 = 1694;
const DISMISSED: u16 = 1695;
const TICKER: u16 = 1696;
const OK: u16 = 1;
/// The posts' names: the trainer, the manager, the boss.
const TRAINER_TEXT: u16 = 1103;
const MANAGER_TEXT: u16 = 1104;
const BOSS_TEXT: u16 = 1105;
/// The name when a human's number is not in play (`FUN_006a537d`).
const NOBODY: u16 = 0x7cc;

/// The caption bar takes the dialog's title, as the original writes it
/// there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&JOBS_AT_RISK) else { return };
    let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct JobsAtRisk;

/// The name `FUN_006a537d` writes: a human by his number, the number not
/// in play standing for the "niemand" text.
fn human_name(cx: &Cx, records: &Records, number: u8) -> String {
    let Some(slot) = usize::from(number).checked_sub(1) else {
        return cx.game.text(NOBODY).to_owned();
    };
    if records.globals.slots().get(slot).copied().unwrap_or(0) == 0 {
        return cx.game.text(NOBODY).to_owned();
    }
    match records.managers.get(slot) {
        Some(m) => format!("{} {}", m.first_name(), m.last_name()),
        None => cx.game.text(NOBODY).to_owned(),
    }
}

/// Who a row or a ticker entry names (`FUN_006a537d`, `FUN_004ab250`):
/// a person by id, a human manager by his number negated.
fn name_of(cx: &Cx, records: &Records, id: i16) -> String {
    if id >= 1 {
        records.person_name(id as u16)
    } else {
        human_name(cx, records, id.unsigned_abs() as u8)
    }
}

/// A staff row as `FUN_004aae97` writes it.
fn risk_row(cx: &Cx, records: &Records, r: &JobRisk) -> String {
    let game = cx.game;
    let post = match r.kind {
        4 => game.text(BOSS_TEXT),
        1 => game.text(TRAINER_TEXT),
        _ => game.text(MANAGER_TEXT),
    };
    let figure = match r.kind {
        4 => r.first.max(r.second),
        1 => r.first,
        _ => r.second,
    };
    let club = (r.club.0, i16::try_from(r.club.1).unwrap_or(0));
    format!(
        "{}\t{post}\t{figure}\t{}\t{}\t{}",
        name_of(cx, records, r.id),
        game.club_name(Some(records), club.0, club.1),
        super::tournament::league(game, records, club),
        r.place,
    )
}

/// A ticker row as `FUN_004aacc1` writes it.
fn note_row(cx: &Cx, records: &Records, n: &JobNote) -> String {
    let game = cx.game;
    let post = match n.kind {
        3 => game.text(BOSS_TEXT),
        1 => game.text(TRAINER_TEXT),
        _ => game.text(MANAGER_TEXT),
    };
    format!(
        "{}\t{}\t{post}\t{}",
        name_of(cx, records, n.first),
        name_of(cx, records, n.second),
        game.club_name(Some(records), n.club.0, i16::try_from(n.club.1).unwrap_or(0)),
    )
}

impl Screen for JobsAtRisk {
    fn ids(&self) -> &[u16] {
        &[JOBS_AT_RISK]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Some(records) = cx.state.records.as_ref() else { return };
        let report = cx.state.season.as_ref().and_then(|s| s.jobs_report.clone()).unwrap_or_default();
        let endangered: Vec<String> = report.endangered.iter().map(|r| risk_row(cx, records, r)).collect();
        let dismissed: Vec<String> = report.dismissed.iter().map(|r| risk_row(cx, records, r)).collect();
        let ticker: Vec<String> = report.ticker.iter().filter(|n| n.told).map(|n| note_row(cx, records, n)).collect();
        for (id, rows) in [(ENDANGERED, endangered), (DISMISSED, dismissed), (TICKER, ticker)] {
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
