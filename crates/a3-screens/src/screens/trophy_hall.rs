//! The trophy hall (dialog 370 `CTrophaeenhalleDlg`, from the board's cup
//! 5388; VEREINSFUEHRUNG.md §5), filled by `FUN_005abb59` from the club's
//! record of the object `0xa6d348` ([`a3_core::trophies`]): every title's
//! count and up to five of its years ("%d," between them,
//! `FUN_005ad2fd`), the European cups taken part in with the last one's
//! year (text 4446), the record holder of each with his count ("%s
//! (%d)", none below 1), and the league's, the cup's and the European
//! games won, drawn and lost with their shares ("%d%%", `FUN_005aaf70`),
//! the league's points and goals. A club outside Germany calls its
//! league cup the Supercup (1693); the two European cups take the names
//! the new game gave them. OK closes; the board fills nothing anew.

use std::collections::HashMap;

use a3_core::trophies::{self, History};
use a3_files::rch::Dialog;

use super::squad::own_team;
use super::{Args, Cx, Outcome, Reply, Screen, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

pub const TROPHY_HALL: u16 = a3_core::cycle::dialogs::TROPHY_HALL;
const CAPTION_ID: u16 = 9935;
const OK: u16 = 1;
/// The league cup's label, the Supercup's outside Germany.
const LEAGUE_CUP_LABEL: u16 = 4610;
const SUPERCUP_TEXT: u16 = 1693;
const GERMANY: u8 = 0x0e;
/// The European cups' labels, named as the new game named them.
const CUP_NAMES: [u16; 2] = [6300, 6301];
/// "zuletzt %d", the year of the last European cup taken part in.
const LAST_ENTRY_TEXT: u16 = 4446;
/// Where a team keeps the year it was founded (`FUN_0069d6e2`).
const FOUNDED_AT: usize = 0x922;

/// Each count's field and its control.
const COUNTS: [(usize, u16); 10] = [
    (trophies::CHAMPION, 4611),
    (trophies::UP_FIRST, 4612),
    (trophies::UP_SECOND, 4613),
    (trophies::CUP, 4614),
    (trophies::LEAGUE_CUP, 4615),
    (trophies::UEFA_CUP, 4616),
    (trophies::CHAMPIONS_LEAGUE, 4618),
    (trophies::SUPERCUP, 4619),
    (trophies::CLUB_WORLD_CUP, 4620),
    (trophies::EUROPEAN_ENTRIES, 4650),
];
const YEARS: [(usize, u16); 7] = [
    (trophies::CHAMPION, 4632),
    (trophies::CUP, 4633),
    (trophies::LEAGUE_CUP, 4634),
    (trophies::UEFA_CUP, 4635),
    (trophies::CHAMPIONS_LEAGUE, 4637),
    (trophies::SUPERCUP, 4638),
    (trophies::CLUB_WORLD_CUP, 4639),
];
const LAST_ENTRY: u16 = 4651;
/// The record holders: the national ones' controls in the order of
/// [`trophies::NATIONAL_RECORDS`], the European ones' of
/// [`trophies::EUROPEAN_RECORDS`].
const NATIONAL_RECORDS: [u16; 5] = [4641, 4642, 4643, 4668, 4644];
const EUROPEAN_RECORDS: [u16; 5] = [4645, 4647, 4648, 4649, 4652];
/// The games' blocks: where they stand, the counts' controls and the
/// shares'.
const GAMES: [(usize, [u16; 3], [u16; 3]); 3] = [
    (trophies::LEAGUE_GAMES, [4621, 4622, 4623], [4659, 4660, 4661]),
    (trophies::CUP_GAMES, [4626, 4627, 4628], [4662, 4663, 4664]),
    (trophies::EUROPEAN_GAMES, [4629, 4630, 4631], [4665, 4666, 4667]),
];
const POINTS: u16 = 4624;
const GOALS: u16 = 4625;

/// The dialog's own title is the caption's template; the bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&TROPHY_HALL) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct TrophyHall;

impl Screen for TrophyHall {
    fn ids(&self) -> &[u16] {
        &[TROPHY_HALL]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        mark_inert(view, dialog, |t| matches!(t, Target::Button(c) if dialog.controls[c].id == Some(OK)));
        let (Some(records), Some(team)) = (cx.state.records.as_ref(), own_team(cx)) else { return };
        let (country, number) = (team.country(), u16::from(team.number()));
        let h = trophies::history(records, country.into(), number);
        if country != GERMANY {
            set(view, dialog, LEAGUE_CUP_LABEL, game.text(SUPERCUP_TEXT).to_owned());
        }
        for (at, id) in COUNTS {
            set(view, dialog, id, h.get(at).to_string());
        }
        for (at, block, shares) in GAMES {
            let games = h.games(at);
            for (id, g) in block.into_iter().zip(games) {
                set(view, dialog, id, g.to_string());
            }
            let shown = trophies::shares(games).map_or_else(Default::default, |p| p.map(|p| format!("{p}%")));
            for (id, text) in shares.into_iter().zip(shown) {
                set(view, dialog, id, text);
            }
        }
        set(view, dialog, POINTS, h.get(trophies::LEAGUE_POINTS).to_string());
        let goals = format!("{}:{}", h.get(trophies::LEAGUE_GOALS), h.get(trophies::LEAGUE_GOALS + 2));
        set(view, dialog, GOALS, goals);
        let last = if h.get(trophies::EUROPEAN_ENTRIES) < 1 {
            String::new()
        } else {
            super::finances::printf(game.text(LAST_ENTRY_TEXT), &[&h.get(trophies::LAST_ENTRY)])
        };
        set(view, dialog, LAST_ENTRY, last);
        for (at, id) in YEARS {
            set(view, dialog, id, years(&h, at));
        }
        let holder = |at, within| {
            trophies::record(records, at, within).map_or_else(String::new, |(c, n, v)| {
                format!("{} ({v})", game.club_name(Some(records), c as u8, n as i16))
            })
        };
        for (at, id) in trophies::NATIONAL_RECORDS.into_iter().zip(NATIONAL_RECORDS) {
            set(view, dialog, id, holder(at, Some(country.into())));
        }
        for (at, id) in trophies::EUROPEAN_RECORDS.into_iter().zip(EUROPEAN_RECORDS) {
            set(view, dialog, id, holder(at, None));
        }
        for (id, name) in CUP_NAMES.into_iter().zip(records.countries.cup_names()) {
            set(view, dialog, id, name);
        }
        let founded: i16 = team.get(FOUNDED_AT);
        let caption = super::finances::printf(&dialog.title, &[&team.name(), &founded]);
        set(view, dialog, CAPTION_ID, caption);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

/// A title's years, "%d," before each but the last.
fn years(h: &History, at: usize) -> String {
    h.years(at).iter().map(i16::to_string).collect::<Vec<_>>().join(",")
}
