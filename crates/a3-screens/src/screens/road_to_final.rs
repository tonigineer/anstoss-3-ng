//! How the national cup's two finalists got into its final (dialog 408
//! `CWegInsFinale`, `FUN_005cb3fb`): the final day's laid row opens it
//! over a human club's cup ([`a3_core::cup_results::road_to_final`],
//! `FUN_006e37b4`), named for the cup's country (`DAT_00a321f8`).
//!
//! Its init names both finalists from the record's fixed final pairing
//! (+0x392 and +0x396) with the dialog's country for both, whatever the
//! pairing's own; then each side's five rounds ask the cup record for the
//! club's tie of the round (`FUN_006d153f`, none before the cup's first
//! round, the club found by its number alone): the label the opponent's
//! name, the value the games — the first leg "%d:%d (H)" (4937) seen from
//! the club's own ground, "(A)" (4936) from the other's, the return leg
//! (" " + the other text, its goals the stored pair the other way round)
//! behind once played — " n.E." (1890) on penalties, " n.V." (1889) on
//! extra time without them. A round the club came through unopposed
//! stands nameless and empty ([`FUN_005cb886`], its global never filled).
//! The named round texts and the "Endspiel" caption stand as the dialog
//! template brings them; OK closes.

use a3_core::cup_results;
use a3_core::cycle::dialogs::ROAD_TO_FINAL;
use a3_core::statistics::CupPairing;

use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert};
use crate::pointer::Target;
use crate::view::View;

/// The rounds' game texts and the endings (`FUN_005cb5c0`'s LoadStrings
/// 0x1349, 0x1348, 0x761 and 0x762).
const AT_HOME: u16 = 4937;
const AWAY: u16 = 4936;
const EXTRA_TIME: u16 = 1889;
const PENALTIES: u16 = 1890;

/// The two finalists' names, the home side's first (statics 6384 and
/// 6383, read from the cup record's +0x392 and +0x396).
const NAMES: [u16; 2] = [6384, 6383];

/// The five rounds' label and game statics, round by round, the left
/// column the home finalist's and the right the away one's (the tables
/// at `0x88ce3c` and `0x88ce54`).
const LEFT: [(u16, u16); 5] =
    [(6372, 6385), (6374, 6386), (6375, 6387), (6376, 6389), (6377, 6388)];
const RIGHT: [(u16, u16); 5] =
    [(6378, 6390), (6379, 6391), (6380, 6392), (6381, 6393), (6382, 6394)];

#[derive(Default)]
pub struct RoadToFinal;

impl Screen for RoadToFinal {
    fn ids(&self) -> &[u16] {
        &[ROAD_TO_FINAL]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        mark_inert(view, dialog, |t| matches!(t, Target::Button(c) if dialog.controls[c].id == Some(1)));
        let Args::RoadToFinal(country) = args else { return };
        let Some(records) = cx.state.records.as_ref() else { return };
        let slot = usize::from(records.countries.slot(usize::from(country)));
        let Some(finalists) = cup_results::final_couple(records, slot) else { return };
        // Both names with the dialog's own country, home first
        // (`FUN_005cb3fb`'s `FUN_0063e52f` of +0x392 and +0x396).
        for (&id, number) in NAMES.iter().zip([finalists.home, finalists.away]) {
            if let Some(c) = control(dialog, id) {
                view.set_text(c, super::halftime::club_name(cx, (country, number)));
            }
        }
        // The five rounds of each side, round by round, the left column
        // the home finalist's and the right the away one's.
        for (own, columns) in [(finalists.home, LEFT), (finalists.away, RIGHT)] {
            for (round, (label, value)) in (1..=5i16).zip(columns) {
                let tie = cup_results::finalist_tie(records, slot, round, own);
                let name = match &tie {
                    Some(tie) if tie.home == own => (tie.away_country, tie.away),
                    Some(tie) => (tie.home_country, tie.home),
                    // A bye stands nameless and empty.
                    None => (0, 0),
                };
                if let Some(c) = control(dialog, label) {
                    let name = if tie.is_some() { super::halftime::club_name(cx, name) } else { String::new() };
                    view.set_text(c, name);
                }
                if let Some(c) = control(dialog, value) {
                    view.set_text(c, tie.as_ref().map_or_else(String::new, |tie| games(cx, tie, own)));
                }
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Button(c) = target else { return Outcome::Stay };
        match cx.dialog.controls[c].id {
            Some(1) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

/// The tie's games as seen from the club's side (`FUN_005cb5c0`): the
/// first leg from its own ground "(H)", from the other's "(A)", the
/// return leg behind once played with its goals the other way round, and
/// the penalty or extra-time ending last.
fn games(cx: &Cx, tie: &CupPairing, own: i16) -> String {
    let (first, second) = if tie.home == own { (AT_HOME, AWAY) } else { (AWAY, AT_HOME) };
    let (home, away) = tie.first.unwrap_or((0, 0));
    let mut text = fill(cx.game.text(first), home, away);
    if let Some((home, away)) = tie.second {
        text += " ";
        text += &fill(cx.game.text(second), away, home);
    }
    let ending = if tie.penalties {
        cx.game.text(PENALTIES)
    } else if tie.extra_time {
        cx.game.text(EXTRA_TIME)
    } else {
        return text;
    };
    text += " ";
    text += ending;
    text
}

/// The two goals into the text's `%d`s, home first as the record keeps
/// them (`sprintf`).
fn fill(text: &str, home: u8, away: u8) -> String {
    text.replacen("%d", &home.to_string(), 1).replacen("%d", &away.to_string(), 1)
}
