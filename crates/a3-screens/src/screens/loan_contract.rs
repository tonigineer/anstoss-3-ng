//! A human bidder's turn in a loan talk (dialog 206, `CSpielerVertragLeihe`,
//! "Vertragsverhandlung"): the player's header, the terms the player took
//! last ("Bisher", none yet: empty) beside the manager's own frame ("Ihr
//! Angebot") with his club, its league and crest (`FUN_0056a236`).
//! "Abbrechen" takes him out of the talk (`FUN_0056b1e6`: slot +2) and
//! writes it back (`FUN_0076fddd`). His three spins step his own frame's
//! salary and bonuses on the game's tables (`OnVScroll_0056aa8b`) and his
//! column's own Stammplatz cell flips his promise of a place (`OnClicked_
//! IDC_SP_VER_LEIHE_INT_STAMM_0056ac22`); both refresh "Ihr Angebot".
//! "Verhandeln" (3042) weighs his terms against the player's patience
//! with him: taken, or too low (dialog 316), or broken off; its
//! "Spielerinfo" shows him alone (`FUN_0056b5c6`).

use a3_core::cycle::dialogs::{LOAN_CONTRACT, NOTICE};
use a3_core::transfers::{Asking, LoanHaggle, LoanTalk};

use super::poaching::{BONUS_STEPS, FACE_BY_PATIENCE, MONEY_STEPS, amount_at, step_of};
use super::popups::OFFER_TOO_LOW;

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

/// The crest, the club, its league and the header (`this+0x520`,
/// `+0x5f4`, `+0x6b8`, `+0x77c`).
const CREST: u16 = 3025;
const CLUB: u16 = 3037;
const LEAGUE: u16 = 3038;
const HEADER: u16 = 3039;
/// The face (`+0x1328`, frames `DAT_0089f7d0`).
const FACE: u16 = 3040;
/// "Abbrechen" (`OnClicked_IDC_SP_VER_LEIHE_ABBRECHEN_0056ac9f`).
const CANCEL: u16 = 3043;
/// The group "Verhandeln" / "Spielerinfo" (+0x1914, read by its chosen
/// item, `FUN_007a71f7`).
const CHOICE: u16 = 3042;
const BARGAIN: usize = 0;
const INFO: usize = 1;
/// The notices' title ("ANSTOSS 3 - Spielerwechsel") and his breaking
/// off (`FUN_005b7469`).
const MOVE_TITLE: u16 = 0x1049;
const BROKEN_OFF: u16 = 0x104a;
/// The columns' salary, appearance bonus, goal bonus and Stammplatz
/// (`DAT_00889198` "Bisher", `DAT_008891a8` "Ihr Angebot").
const BEFORE: [u16; 4] = [3026, 3027, 3028, 3035];
const OFFER: [u16; 4] = [3029, 3030, 3031, 3036];
/// The offer's spins (`OnVScroll_0056aa8b`) on their step tables
/// (`DAT_0088ca10`, `DAT_0088ca60`, `DAT_0088cab0`) and maxima
/// (`DAT_008913ac`, `13b4`, `13b0`), each with where in the terms; and
/// the Stammplatz toggle (`OnClicked_IDC_SP_VER_LEIHE_INT_STAMM_0056ac22`).
const SPINS: [(u16, &[(i32, i32)], i32, usize); 3] = [
    (3032, &MONEY_STEPS, 20_000, 0),
    (3033, &BONUS_STEPS, 2_000, 2),
    (3034, &BONUS_STEPS, 2_000, 4),
];
/// The Stammplatz cell is its own toggle (the map's `BN_CLICKED` on 3036,
/// the same id `OFFER` writes its ja/nein into).
const STAMM: u16 = 3036;
/// "Leihverhandlung %s %s, Stärke %d, Liga %d, Hpt: %s, %s" (0xc74).
const HEADER_TEXT: u16 = 3188;
/// "ja" / "nein" (0x404, 0x405).
const YES: u16 = 1028;
const NO: u16 = 1029;
/// The salary in thousands, the bonuses in hundreds (`DAT_00a3b3e4`,
/// `DAT_00a3b3fc`).
const THOUSAND: i64 = 1000;
const HUNDRED: i64 = 100;
/// The Stammplatz flag in the terms' flags (+0xe).
const REGULAR: u16 = 0x4000;

#[derive(Default)]
pub struct LoanContract {
    /// How the dialog ends once the popup over it is taken in: his
    /// breaking off closes it, a "too low" leaves it open.
    ending: Option<Reply>,
}

impl Screen for LoanContract {
    fn ids(&self) -> &[u16] {
        &[LOAN_CONTRACT]
    }

    /// `OnInitDialog` (`FUN_0056a106`) and the turn's fill
    /// (`FUN_0056a236`) on the talk's copy.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        self.ending = None;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(CANCEL),
            Target::Option { control: c, .. } => dialog.controls[c].id == Some(CHOICE),
            _ => false,
        });
        if let Some(face) = control(dialog, FACE).and_then(|f| view.anim_mut(f)) {
            face.frames = super::poaching::FACE_FRAMES.collect();
            face.frame = 0;
        }
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else { return };
        let Some(talk) = season.loan_talk.as_ref() else { return };
        // The header: his name, his strength, his club's league (1 to 3),
        // his main position and his contract (`FUN_00732b5c`).
        if let Some(r) = records.player(talk.player) {
            let club = r.club();
            let league = records
                .team(u16::from(club[0]), u16::from(club[1]))
                .map_or(1, |t| i32::from(t.level()) + 1)
                .clamp(1, 3);
            let position = super::poaching::POSITIONS.get(usize::from(r.positions()[0])).map_or("", |&p| game.text(p));
            let years = a3_core::transfers::terms(records, talk.player)[12] as i8;
            let contract = super::poaching::contract_text(cx, years, season.date());
            let name = records.known_as(talk.player).unwrap_or_default();
            let header = super::finances::printf(
                game.text(HEADER_TEXT),
                &[&name, &"", &i32::from(r.strength()), &league, &position, &contract],
            );
            set(view, dialog, HEADER, header);
        }
        // "Bisher": the frame the player took last, else empty
        // (`FUN_0056a86f`).
        let before = talk.rounds.taken.and_then(|k| talk.offers.get(k));
        match before {
            Some(frame) => fill_column(cx, view, &BEFORE, frame),
            None => BEFORE.iter().for_each(|&id| set(view, dialog, id, String::new())),
        }
        // His own frame, his club's name, league and crest; and the spins
        // at his frame's terms (the ranges `FUN_0056a106` sets, the places
        // `FUN_0056a236` fills).
        let Some(k) = talk.rounds.turn else { return };
        if let Some(frame) = talk.offers.get(k) {
            fill_column(cx, view, &OFFER, frame);
            for &(id, steps, most, at) in &SPINS {
                let v = i32::from(u16::from_le_bytes([frame.terms[at], frame.terms[at + 1]]));
                if let Some(spin) = control(dialog, id).and_then(|c| view.value_mut(c)) {
                    spin.range = (0, step_of(steps, most));
                    spin.set(step_of(steps, v));
                }
            }
            if let Some(c) = control(dialog, STAMM) {
                view.set_clickable(c, true);
            }
        }
        let Some(&(country, number)) = talk.bidders.get(k) else { return };
        set(view, dialog, CLUB, game.club_name(Some(records), country, number));
        if let Some(team) = records.team(country.into(), number as u16) {
            let place = super::search::league_place(records, team);
            set(view, dialog, LEAGUE, records.countries.league_name(country.into(), place));
        }
        let crest = game.world.slot_of(country.into()).and_then(|slot| {
            game.rules.crest(&game.world, Some(records), (slot, usize::try_from(number).ok()?))
        });
        if let Some(c) = control(dialog, CREST) {
            view.set_picture(c, crest.map(Picture::file));
        }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _double: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id.unwrap_or(0);
        match target {
            Target::Button(c) if id(c) == CANCEL => {
                if let Some(talk) = cx.state.season.as_mut().and_then(|s| s.loan_talk.as_mut()) {
                    leave(talk);
                }
                Outcome::Close(Reply::Cancel)
            }
            // `FUN_0056ab09` … `FUN_0056abc4`: the spin's place to its
            // amount (`FUN_005c69c9`) at its place in the terms.
            Target::Spin { control: c, .. } => {
                let Some(&(_, steps, _, at)) = SPINS.iter().find(|s| s.0 == id(c)) else {
                    return Outcome::Stay;
                };
                let Some(p) = view.value(c).map(|v| v.value) else { return Outcome::Stay };
                edit(cx, view, |frame| {
                    let v = amount_at(steps, p);
                    frame.terms[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
                });
                Outcome::Stay
            }
            // `OnClicked_IDC_SP_VER_LEIHE_INT_STAMM_0056ac22`: the flag
            // at terms +0xe, and the column after it; the cell is a
            // static the flow made clickable.
            Target::Button(c) | Target::Control(c) if id(c) == STAMM => {
                edit(cx, view, |frame| {
                    let flags = frame.flags() ^ REGULAR;
                    frame.terms[14..16].copy_from_slice(&flags.to_le_bytes());
                });
                Outcome::Stay
            }
            Target::Option { control: c, item: BARGAIN } if id(c) == CHOICE => self.haggle(cx, view),
            // `FUN_0056b5c6`: the info on him, paging through him alone.
            Target::Option { control: c, item: INFO } if id(c) == CHOICE => {
                let player = cx.state.season.as_ref().and_then(|s| s.loan_talk.as_ref()).map(|t| t.player);
                player.map_or(Outcome::Stay, super::playerinfo::alone)
            }
            _ => Outcome::Stay,
        }
    }

    /// As it opens and stands, and as each splash over it closes, the
    /// talk's next club news: the interested clubs (307), a club that
    /// left (309), a club that bid better (310).
    fn shown(&mut self, cx: &mut Cx, _: &mut View) -> Outcome {
        super::talk_news::next(cx).map_or(Outcome::Stay, Outcome::Popup)
    }

    /// The popup over the dialog taken in: the talk's next news splash,
    /// else his breaking off ends it.
    fn answer(&mut self, cx: &mut Cx, _: &mut View, _: Reply) -> Outcome {
        match super::talk_news::next(cx) {
            Some(request) => Outcome::Popup(request),
            None => self.ending.take().map_or(Outcome::Stay, Outcome::Close),
        }
    }
}

impl LoanContract {
    /// "Verhandeln" (`OnClicked_IDC_SP_VER_LEIHE_VERHANDELN_0056acf5`):
    /// his terms taken, the face pleased and the turn over; too low, the
    /// face by the patience left and "Angebot zu niedrig"
    /// (`CVerhandlungAngebotZuNiedrig`); out of patience, the player
    /// breaks off (`FUN_005b7469`) and the turn is over.
    fn haggle(&mut self, cx: &mut Cx, view: &mut View) -> Outcome {
        let tables = (&cx.game.rules.contract, &cx.game.rules.value);
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_mut()) else {
            return Outcome::Stay;
        };
        let Some(talk) = season.loan_talk.as_mut() else { return Outcome::Stay };
        let player = talk.player;
        let Some(haggle) = a3_core::transfers::loan_haggle(records, tables, talk) else { return Outcome::Stay };
        let left = match haggle {
            LoanHaggle::Taken => 7,
            LoanHaggle::TooLow(left) => left,
            LoanHaggle::BrokenOff => 0,
        };
        if let Some(face) = control(cx.dialog, FACE).and_then(|f| view.anim_mut(f)) {
            face.frame = FACE_BY_PATIENCE[usize::try_from(left).unwrap_or(0).min(7)];
        }
        match haggle {
            LoanHaggle::Taken => Outcome::Close(Reply::Ok),
            LoanHaggle::TooLow(_) => Outcome::Popup(Request::with(OFFER_TOO_LOW, Args::None)),
            LoanHaggle::BrokenOff => {
                self.ending = Some(Reply::Cancel);
                Outcome::Popup(Request::with(NOTICE, Args::PlayerMove { title: MOVE_TITLE, text: BROKEN_OFF, player }))
            }
        }
    }
}

/// One turn's edit of the frame the bidder in turn bids on, and the
/// refreshed "Ihr Angebot" (`FUN_0056a8f9` on `DAT_008891a8`).
fn edit(cx: &mut Cx, view: &mut View, f: impl FnOnce(&mut Asking)) {
    let frame = cx
        .state
        .season
        .as_mut()
        .and_then(|s| s.loan_talk.as_mut())
        .and_then(|talk| talk.rounds.turn.and_then(|k| talk.offers.get_mut(k)));
    let Some(frame) = frame else { return };
    f(frame);
    let frame = *frame;
    fill_column(cx, view, &OFFER, &frame);
}

/// "Abbrechen": the bidder in turn is out of the talk (`FUN_0056b1e6`).
fn leave(talk: &mut LoanTalk) {
    if let Some(frame) = talk.rounds.turn.and_then(|k| talk.offers.get_mut(k)) {
        frame.out = true;
    }
}

/// A column from a frame's terms (`FUN_0056a8f9` 0..3).
fn fill_column(cx: &Cx, view: &mut View, ids: &[u16; 4], frame: &Asking) {
    let game = cx.game;
    let money = |v: i64| super::playerinfo::money(game, v);
    let texts = [
        money(i64::from(frame.salary()) * THOUSAND),
        money(i64::from(frame.appearance()) * HUNDRED),
        money(i64::from(u16::from_le_bytes([frame.terms[4], frame.terms[5]])) * HUNDRED),
        game.text(if frame.flags() & REGULAR != 0 { YES } else { NO }).to_owned(),
    ];
    for (&id, text) in ids.iter().zip(texts) {
        set(view, cx.dialog, id, text);
    }
}
