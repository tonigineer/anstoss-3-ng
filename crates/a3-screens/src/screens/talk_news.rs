//! A talk's club news, splashed over the talk's own dialog (206 or 319)
//! as its dialogs (`FUN_005c05aa`): the clubs still interested in the
//! player (307, `CVerhandlungListeTeilnehmer`, "ANSTOSS 3 - Interessiert
//! sind…" with their list, standing three seconds), a club that bid past
//! its own limit and left (309, `CVerhandlungVereinSteigtAus`, "ANSTOSS
//! 3 - Schmerzgrenze erreicht", a second and a half) and a club that bid
//! better (310, `CVerhandlungVereinVerbessertesAngebot`, "ANSTOSS 3 -
//! Verbessertes Angebot"). Each closes on a click over it (`OnUserC000`)
//! or when its time is up; the talk's news queue, oldest first, is what
//! the host dialog shows one splash at a time over itself.

use std::collections::HashMap;

use a3_core::cycle::dialogs::{TALK_BIDDERS, TALK_DROPPED, TALK_IMPROVED};
use a3_core::transfers::TalkNews;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, set};
use crate::pointer::Target;
use crate::view::View;

/// 307: the header ("Folgende Vereine haben Interesse an %s") and the
/// clubs' list.
const HEAD: u16 = 4067;
const LIST: u16 = 4068;
/// 309: "<club> steigt aus den Verhandlungen aus…".
const LEFT: u16 = 4098;
/// 310: "<club> gibt ein verbessertes Angebot ab…".
const BETTER: u16 = 4100;
/// The ball each splash plays beside its words: 307's 4069, 309's 4099,
/// 310's 4101 — the frames at `DAT_0089f2f4` a fifth of a second each
/// (`FUN_00795a23` and `FUN_007957a4(200)` in each dialog's init).
const BIDDERS_BALL: u16 = 4069;
const DROPPED_BALL: u16 = 4099;
const RAISED_BALL: u16 = 4101;
/// The splash's own time, in seconds (`+0xbd0` in its ctor: 3000 ms
/// over the bidders' list, 1500 ms over a club's news).
const BIDDERS_SECS: f32 = 3.0;
const CLUB_SECS: f32 = 1.5;

/// The dialogs keep their titles to themselves; the caption bar takes
/// them, as the original writes them there (`CMyDialog`).
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [TALK_BIDDERS, TALK_DROPPED, TALK_IMPROVED] {
        if let Some(dialog) = dialogs.get_mut(&id) {
            let text = dialog.title.clone();
            let caption = super::caption(dialog.frame, super::discipline::CAPTION_ID, text);
            dialog.controls.insert(0, caption);
        }
    }
}

#[derive(Default)]
pub struct Splash {
    /// The seconds it has stood.
    left: f32,
    /// The seconds it stands.
    delay: f32,
}

impl Screen for Splash {
    fn ids(&self) -> &[u16] {
        &[TALK_BIDDERS, TALK_DROPPED, TALK_IMPROVED]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        self.left = 0.0;
        self.delay = if view.id == TALK_BIDDERS { BIDDERS_SECS } else { CLUB_SECS };
        // A click anywhere on it closes it.
        for c in 0..dialog.controls.len() {
            view.set_clickable(c, true);
        }
        let ball = match view.id {
            TALK_BIDDERS => BIDDERS_BALL,
            TALK_DROPPED => DROPPED_BALL,
            _ => RAISED_BALL,
        };
        if let Some(anim) = control(dialog, ball).and_then(|c| view.anim_mut(c)) {
            anim.frames = super::popups::BALL_FRAMES.collect();
            anim.playing = true;
        }
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else {
            return;
        };
        let loan = season.loan_talk.as_ref();
        let purchase = season.purchase_talk.as_ref();
        let player = match (loan, purchase) {
            (Some(t), _) => t.player,
            (_, Some(t)) => t.player,
            _ => return,
        };
        match view.id {
            // Its header names the player; its list the clubs in the talk,
            // the lending or selling club at their head.
            TALK_BIDDERS => {
                if let Some(c) = control(dialog, HEAD) {
                    let name = records.known_as(player).unwrap_or_default();
                    let text = super::finances::printf(&dialog.controls[c].text, &[&name]);
                    set(view, dialog, HEAD, text);
                }
                let clubs: Vec<String> = match (loan, purchase) {
                    (Some(t), _) => std::iter::once(t.lender).chain(t.bidders.iter().copied()),
                    (_, Some(t)) => std::iter::once(t.seller).chain(t.bidders.iter().copied()),
                    _ => return,
                }
                .map(|club| game.club_name(Some(records), club.0, club.1))
                .collect();
                if let Some(list) = control(dialog, LIST).and_then(|c| view.list_mut(c)) {
                    list.rows = clubs;
                }
            }
            // The club's news names it in its sentence (`Game::with_club`
            // fills the template's club phrase); the picture beside is
            // the dialog's own background.
            id => {
                let Args::TalkFrame(k) = args else { return };
                let side = match (loan, purchase) {
                    (Some(t), _) => t.bidders.get(k).copied(),
                    (_, Some(t)) => if k == 0 { Some(t.seller) } else { t.bidders.get(k - 1).copied() },
                    _ => None,
                };
                let Some(side) = side else { return };
                let text_id = if id == TALK_DROPPED { LEFT } else { BETTER };
                if let Some(c) = control(dialog, text_id) {
                    let text = game.with_club_side(&dialog.controls[c].text, records, side);
                    set(view, dialog, text_id, text);
                }
            }
        }
    }

    /// A click over it closes it, wherever it lands.
    fn input(&mut self, _: &mut Cx, _: &mut View, _: Target, _: bool) -> Outcome {
        Outcome::Close(Reply::Ok)
    }

    /// Or its time being up: three seconds over the bidders' list, a
    /// second and a half over a club's news.
    fn tick(&mut self, _: &mut Cx, _: &mut View, seconds: f32) -> Outcome {
        self.left += seconds;
        if self.left >= self.delay {
            return Outcome::Close(Reply::Ok);
        }
        Outcome::Stay
    }
}

/// The talk's next club news, oldest first, as the popup its host dialog
/// splashes over itself; the news goes with the talk's copy in the state,
/// so the cycle sees it shown and does not ask again.
pub(crate) fn next(cx: &mut Cx) -> Option<Request> {
    let Some(season) = cx.state.season.as_mut() else { return None };
    let news = season
        .loan_talk
        .as_mut()
        .and_then(|t| pop(&mut t.news))
        .or_else(|| season.purchase_talk.as_mut().and_then(|t| pop(&mut t.news)))?;
    match news {
        TalkNews::Bidders => Some(Request::new(TALK_BIDDERS)),
        TalkNews::Dropped(k) => Some(Request::with(TALK_DROPPED, Args::TalkFrame(k))),
        TalkNews::Raised(k) => Some(Request::with(TALK_IMPROVED, Args::TalkFrame(k))),
    }
}

fn pop(news: &mut Vec<TalkNews>) -> Option<TalkNews> {
    (!news.is_empty()).then(|| news.remove(0))
}
