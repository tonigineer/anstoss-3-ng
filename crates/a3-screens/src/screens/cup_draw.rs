//! The draw's window (dialog 338, `CDiAuslosung`), which the cup results'
//! draw page opens over a national cup's round the first time it shows
//! the cup ([`a3_core::cup_results::opens_draw`]). Its OnInitDialog
//! (`FUN_0047b3de`) closes at once for fewer than two ties or more than
//! 32; else it names the round in the caption ("%s" of text 0xbfc with
//! the round's name, `0x886198`), the country beside it (static 1856, the
//! names at `DAT_00ae5940`), and draws the order its ties come up in
//! ([`a3_core::cup_results::draw_order`], into +0xf40). The video behind
//! it (`videos/PokAusK.sks`, a drum turning) is left out, but its frames
//! still step the list on (`OnUser7E7_0047be83`): each time the frames
//! played since the last step pass the video's count of them (the info's
//! +0x10, 46 in the file's header, played at 15 a second), one step
//! (`FUN_0047b73a`) shows the ties up so far, then the next one's home
//! side alone ("%s (%s)", `0x87f6e4`) and on the step after the whole
//! tie ("%s (%s)\t- %s (%s)", `0x87f6ec`), the list one row further down
//! each step (+0x564 up by one, `FUN_007aa0ce`); a line red where a
//! human's club stands in it (`FUN_0047b909`, the home side alone for
//! the half line). OK (`FUN_0047bc84`) first brings up
//! the ties still hidden at once, the list where it stood, and closes
//! only once all stand.

use std::collections::HashMap;

use a3_core::cup_results as cups;
use a3_core::cycle::dialogs::CUP_DRAW;
use a3_core::records::Records;
use a3_core::statistics::{self, CupPairing};
use a3_files::rch::Dialog;

use super::cup_results::{OWN_INK, ROUND_NAMES, human, league};
use super::discipline::CAPTION_ID;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::controls::list::visible_rows;
use crate::game::Game;
use crate::pointer::Target;
use crate::view::View;

const OK: u16 = 1;
const LIST: u16 = 5261;
const COUNTRY: u16 = 1856;
/// "%s" with the round's name (`IDS_ANSTOSS_AUSLOSUNG`).
const CAPTION: u16 = 0xbfc;
/// The video's frames, and how many it plays a second (its header's +0x10
/// and +0xc): a step each time more than its frames have played since
/// the last.
const FRAMES: f32 = 46.0;
const FRAMES_A_SECOND: f32 = 15.0;

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&CUP_DRAW) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

/// A tie as the window shows it: whole, and its home side alone; each
/// red where a human's club stands in it.
struct Tie {
    whole: (String, Option<[u8; 3]>),
    home: (String, Option<[u8; 3]>),
}

#[derive(Default)]
pub struct CupDraw {
    /// The round's ties in the order drawn.
    ties: Vec<Tie>,
    /// The next step (+0xfc0) and the ties up so far (+0xf38).
    step: usize,
    shown: usize,
    /// The thread stopped (+0xfd8): every tie up, or OK pressed.
    done: bool,
    /// The frames played since the last step (+0xfc4).
    played: f32,
    /// Nothing to draw: the window closes as it opens.
    closes: bool,
}

impl CupDraw {
    /// The list with the ties up so far and `half` the next one's home
    /// side, the first row shown `scroll`, kept within the list.
    fn list(&self, cx: &Cx, view: &mut View, half: Option<usize>, scroll: usize) {
        let Some(c) = control(cx.dialog, LIST) else { return };
        let lines: Vec<&(String, Option<[u8; 3]>)> = self.ties[..self.shown]
            .iter()
            .map(|t| &t.whole)
            .chain(half.and_then(|k| self.ties.get(k)).map(|t| &t.home))
            .collect();
        let most = lines.len().saturating_sub(visible_rows(&cx.dialog.controls[c]));
        if let Some(list) = view.list_mut(c) {
            list.inks = lines.iter().map(|l| l.1).collect();
            list.rows = lines.into_iter().map(|l| l.0.clone()).collect();
            list.selected = None;
            list.scroll = scroll.min(most);
        }
    }

    /// One step of the draw (`FUN_0047b73a`).
    fn advance(&mut self, cx: &Cx, view: &mut View) {
        let step = self.step;
        self.step += 1;
        if step >= self.ties.len() * 2 {
            self.done = true;
            return;
        }
        let scroll = control(cx.dialog, LIST).and_then(|c| view.list_mut(c)).map_or(0, |l| l.scroll) + 1;
        if step % 2 == 0 {
            self.list(cx, view, Some(self.shown), scroll);
        } else {
            self.shown += 1;
            self.list(cx, view, None, scroll);
            if self.shown > self.ties.len() {
                self.done = true;
            }
        }
    }
}

/// A tie's lines (`FUN_0047b909`).
fn tie(game: &Game, records: &Records, p: &CupPairing) -> Tie {
    let side = |c: u8, n: i16| format!("{} ({})", game.club_name(Some(records), c, n), league(game, records, c, n));
    let (home, away) = (human(records, p.home_country, p.home), human(records, p.away_country, p.away));
    let ink = |red: bool| red.then_some(OWN_INK);
    Tie {
        whole: (format!("{}\t- {}", side(p.home_country, p.home), side(p.away_country, p.away)), ink(home || away)),
        home: (side(p.home_country, p.home), ink(home)),
    }
}

impl Screen for CupDraw {
    fn ids(&self) -> &[u16] {
        &[CUP_DRAW]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        *self = Self::default();
        let (game, dialog) = (cx.game, cx.dialog);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            _ => false,
        });
        let Args::CupDraw { slot, round } = args else {
            self.closes = true;
            return;
        };
        let state = &mut *cx.state;
        let (Some(records), Some(season)) = (state.records.as_ref(), state.season.as_mut()) else {
            self.closes = true;
            return;
        };
        let pairings = statistics::cup_pairings(records, usize::from(slot), round);
        let Some(order) = cups::draw_order(pairings.len(), &mut season.random) else {
            self.closes = true;
            return;
        };
        let name = ROUND_NAMES.get(usize::try_from(round).unwrap_or(0)).map_or("", |&t| game.text(t));
        set(view, dialog, CAPTION_ID, game.text(CAPTION).replacen("%s", name, 1));
        let country = records.countries.slot_country(usize::from(slot) + 1);
        set(view, dialog, COUNTRY, game.world.nation(u16::try_from(country).unwrap_or(0)).to_owned());
        self.ties = order.into_iter().filter_map(|k| pairings.get(k)).map(|p| tie(game, records, p)).collect();
        self.list(cx, view, None, 0);
    }

    fn shown(&mut self, _: &mut Cx, _: &mut View) -> Outcome {
        if self.closes { Outcome::Close(Reply::Ok) } else { Outcome::Stay }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if control(cx.dialog, OK) == Some(c) => {
                self.done = true;
                if self.shown < self.ties.len() {
                    self.shown = self.ties.len();
                    let scroll = control(cx.dialog, LIST).and_then(|c| view.list_mut(c)).map_or(0, |l| l.scroll);
                    self.list(cx, view, None, scroll);
                    Outcome::Stay
                } else {
                    Outcome::Close(Reply::Ok)
                }
            }
            _ => Outcome::Stay,
        }
    }

    fn tick(&mut self, cx: &mut Cx, view: &mut View, seconds: f32) -> Outcome {
        self.played += seconds * FRAMES_A_SECOND;
        while !self.done && self.played > FRAMES {
            self.played -= FRAMES;
            self.advance(cx, view);
        }
        Outcome::Stay
    }
}
