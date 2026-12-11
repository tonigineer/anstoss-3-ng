//! A competition's last scorer in its dialog (505 `IDD_LTS`,
//! `CDiLetzterTorschuetze`), which the match screen's button opens over
//! itself (`OnClicked_IDC_SPIEL_LTS_00557446`; the original keeps it
//! modeless and re-answers an entry switch, `FUN_005575e3`, while the
//! replica pops it like the match's boxes). Its statics
//! (`FUN_0050027c`, `FUN_00500363` over the entry's record): the man
//! with his club (6356, "noch kein Tor gefallen…" 0x129b where none),
//! and 0x129a's "(%s Minute) zum %d:%d gegen %s" line (6357). The
//! caption (6360) is 0x137b "Torschützenliste", with the entry's name
//! behind it for a league entry (`FUN_00500631`'s mode flag, nought for
//! the cup sidebars' entries). The list (6359) takes up to three of the
//! league's season top scorers ("%s\t%s\t%d", from the table the
//! original only ever filled over NetCom); a cup entry's stands on
//! 0x137c "nicht vorhanden". OK closes (`FUN_0050082b`).

use a3_core::live::Sidebar;

use super::announcement::ordinal;
use super::finances::printf;
use super::match_screen::entry_name;
use super::{Args, Cx, Outcome, Reply, Screen, control, ok_or_cancel, set};
use crate::pointer::Target;
use crate::view::View;

pub(crate) const LAST_SCORER: u16 = 505;
/// The caption, the man, his goal's line and the list (`FUN_005002a0`).
const CAPTION: u16 = 6360;
const MAN: u16 = 6356;
const LINE: u16 = 6357;
const LIST: u16 = 6359;
/// "noch kein Tor gefallen…", the goal's line, "Torschützenliste" and
/// "nicht vorhanden".
const NONE: u16 = 0x129b;
const GOAL: u16 = 0x129a;
const TOP: u16 = 0x137b;
const MISSING: u16 = 0x137c;

#[derive(Default)]
pub struct LastScorerScreen;

impl Screen for LastScorerScreen {
    fn ids(&self) -> &[u16] {
        &[LAST_SCORER]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::LastScorer(last) = args else { return };
        let game = cx.game;
        let caption = match last.entry {
            Sidebar::League(..) => format!("{} {}", game.text(TOP), entry_name(cx, last.entry)),
            Sidebar::Cup { .. } => game.text(TOP).to_owned(),
        };
        set(view, dialog, CAPTION, caption);
        let records = cx.state.records.as_ref();
        let club = |(country, number): (u8, i16)| game.club_name(records, country, number);
        if last.man == 0 {
            set(view, dialog, MAN, game.text(NONE).to_owned());
            set(view, dialog, LINE, String::new());
        } else {
            let name = records.and_then(|r| r.known_as(last.man)).unwrap_or_default();
            set(view, dialog, MAN, format!("{name} ({})", club(last.club)));
            let line = printf(
                game.text(GOAL),
                &[&ordinal(last.minute), &last.score[0], &last.score[1], &club(last.opponent)],
            );
            set(view, dialog, LINE, line);
        }
        // Up to three of the league's season top scorers, the list the
        // walk books goal by goal; a cup entry's competition has none.
        let rows: Vec<String> = match (records, last.entry) {
            (Some(records), Sidebar::League(country, level)) => a3_core::statistics::torjaeger(records, country, level)
                .into_iter()
                .take(3)
                .map(|row| {
                    let man = format!("{} {}", records.name(row.first), records.name(row.last));
                    let club = club((country as u8, row.team));
                    format!("{man}\t{club}\t{}", row.values[0])
                })
                .collect(),
            (Some(_), Sidebar::Cup { .. }) => vec![game.text(MISSING).to_owned()],
            (None, _) => Vec::new(),
        };
        if let Some(list) = control(dialog, LIST).and_then(|c| view.list_mut(c)) {
            list.keys = (0..rows.len()).collect();
            list.rows = rows;
            list.selected = None;
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        if ok_or_cancel(cx.dialog, target).0 {
            return Outcome::Close(Reply::Ok);
        }
        Outcome::Stay
    }
}
