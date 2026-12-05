//! The quick start with a name, a birthday, a league and a club of one's
//! own (`CDiQuickstart`).

use a3_core::cycle::dialogs::QUICKSTART;

use super::setup::{BIRTHDAY_SPINS, days_in_month, show_date};
use crate::pointer::Target;
use crate::screens::{Args, Cx, Outcome, Reply, Screen, control, ok_or_cancel};
use crate::view::View;

/// The two names and the league, by their ids in the dialog file.
const FIRST_NAME: u16 = 3121;
const LAST_NAME: u16 = 3122;
const LEAGUE: u16 = 6492;

/// The quick start, dead in the program: its constructor `FUN_0053387b` is
/// called only from the start dialog's step switch `FUN_006aad98`, which has
/// its step 0x2f, but nothing ever posts that step, so no road leads here.
pub struct Quickstart;

impl Screen for Quickstart {
    fn ids(&self) -> &[u16] {
        &[QUICKSTART]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        // OnInit (`FUN_00533b96`) starts the 1st of January 1970; both
        // names come from globals `DAT_008ee504` and `DAT_008ee505`, which
        // nothing ever writes, so the edits stand empty. The league combo
        // gets five entries and the club one follows it
        // (`FUN_00533e91`); both look those up in code the decompile lost,
        // and with no pick in the league combo OK stays shut — as in the
        // original for anyone whose look-up came up empty.
        show_date(view, cx.dialog, [1, 1, 1970], year_range(cx.game.world.start_year));
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let (ok, cancel) = ok_or_cancel(cx.dialog, target);
        match target {
            Target::Spin { control: spun, .. } => {
                let id = cx.dialog.controls[spun].id.unwrap_or(0);
                if BIRTHDAY_SPINS.contains(&id) {
                    let mut date = [0; 3];
                    for (part, spin) in BIRTHDAY_SPINS.iter().enumerate() {
                        if let Some(i) = control(cx.dialog, *spin) {
                            date[part] = view.value(i).map_or(0, |v| v.value);
                        }
                    }
                    let start_year = cx.game.world.start_year;
                    show_date(view, cx.dialog, quick_date(date, start_year), year_range(start_year));
                }
                Outcome::Stay
            }
            // OK (`FUN_005342c7`): both names must stand, two letters at
            // least once the blanks are trimmed — short of that the dialog
            // only points at the edit that lacks them and stays. It also
            // stays while no league is picked. Only then are the date
            // clamps applied and the dialog closes with the start taken.
            _ if ok => {
                let too_short = |id| {
                    control(cx.dialog, id)
                        .map_or(true, |i| view.text(i).trim().chars().count() < 2)
                };
                let league = control(cx.dialog, LEAGUE)
                    .and_then(|i| view.combo(i))
                    .is_some_and(|c| c.selected.is_some());
                if too_short(FIRST_NAME) || too_short(LAST_NAME) || !league {
                    Outcome::Stay
                } else {
                    Outcome::Close(Reply::Ok)
                }
            }
            // Cancel (`OnClicked_IDCANCEL`): the record goes 2, the start
            // given up.
            _ if cancel => Outcome::Close(Reply::Cancel),
            _ => Outcome::Stay,
        }
    }
}

/// The year runs from 1900 to the year the game is in — `DAT_00b5cbca` —
/// less one, which `OnClicked_IDOK` also cuts at 2100.
fn year_range(start_year: i32) -> (i32, i32) {
    (1900, (start_year - 1).min(2100))
}

/// Wraps day and month around and keeps the year within its range.
fn quick_date([day, month, year]: [i32; 3], start_year: i32) -> [i32; 3] {
    let (first, last) = year_range(start_year);
    let year = year.clamp(first, last);
    let month = (month - 1).rem_euclid(12) + 1;
    [(day - 1).rem_euclid(days_in_month(month, year)) + 1, month, year]
}
