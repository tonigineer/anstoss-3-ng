//! A human seller tops up a failed fee talk himself (dialog 4,
//! `CAbloeseverhandlungGescheitert`, "Gehaltsaufstockung"): the winning
//! bidder's frame as it stood refused ("Grundgehalt" …, the bidder's name
//! over it, `FUN_0043a073`), beside what he pays the man at his own club
//! ("Bei Ihrem Club"), which his three spins and his two clickable cells
//! move on the game's step tables (`OnVScroll_…`, `OnClicked_
//! IDC_ABL_GES_ALT_STAMM_…` — only his own column refreshes). "OK"
//! (`OnClicked_IDC_ABL_GES_OK_0043a743`) weighs the refused offer against
//! the edited terms at his own club and shifts his patience, his face
//! with it, and leaves the talk's mood as the notice of its band; the
//! terms go back to the man only for that OK, and only where the pump
//! takes them (`FUN_00769c6c`). "Spielerinfo" shows the man alone
//! (`FUN_0043aaa3`).

use a3_core::cycle::dialogs::{NOTICE, SALARY_RAISE};

use super::poaching::{BONUS_STEPS, FACE_BY_PATIENCE, MONEY_STEPS, amount_at, step_of};

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

/// "OK" (`OnClicked_IDC_ABL_GES_OK_0043a743`); the dialog's only closer.
const OK: u16 = 1176;
/// The crest, the seller's club and its league (`this+0x1698`, `+0xe50`,
/// `+0xf14`).
const CREST: u16 = 1177;
const CLUB: u16 = 1193;
const LEAGUE: u16 = 1194;
/// The refused offer's column and the bidder's name over it (`+0xa7c`,
/// `+0xb40`, `+0xc04`, `+0x9b8`; the ids `DAT_00878be0` fills).
const BIDDER: u16 = 1181;
const OFFERED: [u16; 5] = [1178, 1179, 1180, 1189, 1191];
/// His own column and its clickable cells (`DAT_00878bf4`); "Bei Ihrem
/// Club" (1182) stands as the map has it.
const OWNED: [u16; 5] = [1183, 1184, 1185, 1190, 1192];
const STAMM: u16 = 1190;
const OPTION_CELL: u16 = 1192;
/// His column's spins (`OnVScroll_…` 0..2) on the same step tables and
/// maxima as the loan dialog, each with where in his terms.
const SPINS: [(u16, &[(i32, i32)], i32, usize); 3] = [
    (1186, &MONEY_STEPS, 20_000, 0),
    (1187, &BONUS_STEPS, 2_000, 2),
    (1188, &BONUS_STEPS, 2_000, 4),
];
/// "Gehaltsaufstockung für %s?" and his name in it.
const WORDS: u16 = 1195;
/// "Spielerinfo" (`OnClicked_IDC_ABL_GES_SPIELERINFO_0043aaa3`).
const INFO: u16 = 1196;
/// The face (`+0x176c`, frames `DAT_0089f7d0`).
const FACE: u16 = 1197;
/// The notice by the patience the OK leaves: pleased, staying short,
/// offended.
const PLEASED: u16 = 2915;
const SHORT: u16 = 3655;
const OFFENDED: u16 = 3656;
/// "ja" / "nein" (0x404, 0x405).
const YES: u16 = 1028;
const NO: u16 = 1029;
/// The salary in thousands, the bonuses in hundreds (`DAT_00a3b3e4`,
/// `DAT_00a3b3fc`).
const THOUSAND: i64 = 1000;
const HUNDRED: i64 = 100;
/// The Stammplatz and player-option flags in the terms' flags (+0xe).
const REGULAR: u16 = 0x4000;
const OPTION: u16 = 0x1000;

#[derive(Default)]
pub struct SalaryRaise {
    /// Whether the OK is standing under the notice it raised: the dialog
    /// closes once that is taken in.
    ending: Option<Reply>,
}

impl Screen for SalaryRaise {
    fn ids(&self) -> &[u16] {
        &[SALARY_RAISE]
    }

    /// `OnInitDialog` (`FUN_0043a073`) on the pump's copy
    /// (`FUN_00769c6c`): his club, its league and crest, the refusing
    /// bidder's name, both columns, the spins at his terms and the face
    /// at the talk's patience.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        self.ending = None;
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => matches!(dialog.controls[c].id, Some(OK) | Some(INFO)),
            _ => false,
        });
        if let Some(face) = control(dialog, FACE).and_then(|f| view.anim_mut(f)) {
            face.frames = super::poaching::FACE_FRAMES.collect();
            face.frame = 0;
        }
        let Some(records) = cx.state.records.as_ref() else { return };
        let Some(raise) = cx.state.season.as_ref().and_then(|s| s.salary_raise.as_ref()).copied() else {
            return;
        };
        let name = records.known_as(raise.player).unwrap_or_default();
        let words = control(dialog, WORDS).map_or_else(String::new, |c| dialog.controls[c].text.clone());
        set(view, dialog, WORDS, super::finances::printf(&words, &[&name]));
        set(view, dialog, BIDDER, game.club_name(Some(records), raise.bidder.0, raise.bidder.1));
        set(view, dialog, CLUB, game.club_name(Some(records), raise.seller.0, raise.seller.1));
        if let Some(team) = records.team(u16::from(raise.seller.0), raise.seller.1 as u16) {
            let place = super::search::league_place(records, team);
            set(view, dialog, LEAGUE, records.countries.league_name(raise.seller.0.into(), place));
        }
        let crest = game.world.slot_of(raise.seller.0.into()).and_then(|slot| {
            game.rules.crest(&game.world, Some(records), (slot, usize::try_from(raise.seller.1).ok()?))
        });
        if let Some(c) = control(dialog, CREST) {
            view.set_picture(c, crest.map(Picture::file));
        }
        if let Some(face) = control(dialog, FACE).and_then(|f| view.anim_mut(f)) {
            face.frame = FACE_BY_PATIENCE[usize::try_from(raise.patience).unwrap_or(0).min(7)];
        }
        fill_column(cx, view, &OFFERED, &raise.offered);
        fill_column(cx, view, &OWNED, &raise.terms);
        for &(id, steps, most, at) in &SPINS {
            let v = i32::from(u16::from_le_bytes([raise.terms[at], raise.terms[at + 1]]));
            if let Some(spin) = control(dialog, id).and_then(|c| view.value_mut(c)) {
                spin.range = (0, step_of(steps, most));
                spin.set(step_of(steps, v));
            }
        }
        for id in [STAMM, OPTION_CELL] {
            if let Some(c) = control(dialog, id) {
                view.set_clickable(c, true);
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _double: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id.unwrap_or(0);
        match target {
            Target::Button(c) if id(c) == INFO => {
                let player = cx.state.season.as_ref().and_then(|s| s.salary_raise.as_ref()).map(|r| r.player);
                player.map_or(Outcome::Stay, super::playerinfo::alone)
            }
            // `OnClicked_IDC_ABL_GES_OK_0043a743`: the patience band's
            // notice over the dialog, his face moved there first (where
            // the original sleeps two seconds); the terms go back with
            // the OK, in the pump.
            Target::Button(c) if id(c) == OK => self.confirm(cx, view),
            // The spin's place to its amount (`FUN_005c69c9`) at its
            // place in his terms; only his own column refreshes.
            Target::Spin { control: c, .. } => {
                let Some(&(_, steps, _, at)) = SPINS.iter().find(|s| s.0 == id(c)) else {
                    return Outcome::Stay;
                };
                let Some(p) = view.value(c).map(|v| v.value) else { return Outcome::Stay };
                edit(cx, view, |terms| {
                    let v = amount_at(steps, p);
                    terms[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
                });
                Outcome::Stay
            }
            // The two cells of his column flip their flags at terms
            // +0xe, as in the loan dialog's Stammplatz cell.
            Target::Button(c) | Target::Control(c) if id(c) == STAMM => {
                toggle(cx, view, REGULAR);
                Outcome::Stay
            }
            Target::Button(c) | Target::Control(c) if id(c) == OPTION_CELL => {
                toggle(cx, view, OPTION);
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    /// The notice over it taken in: the OK that raised it ends the
    /// dialog.
    fn answer(&mut self, _: &mut Cx, _: &mut View, _: Reply) -> Outcome {
        self.ending.take().map_or(Outcome::Stay, Outcome::Close)
    }
}

impl SalaryRaise {
    /// "OK": the patience the edited terms leave the seller with, the
    /// face there, and the band's notice.
    fn confirm(&mut self, cx: &mut Cx, view: &mut View) -> Outcome {
        let (Some(records), Some(raise)) = (
            cx.state.records.as_ref(),
            cx.state.season.as_ref().and_then(|s| s.salary_raise.as_ref()).copied(),
        ) else {
            return Outcome::Stay;
        };
        let tables = (&cx.game.rules.contract, &cx.game.rules.value);
        let new = a3_core::fee_talk::raise_patience(records, tables, &raise);
        if let Some(face) = control(cx.dialog, FACE).and_then(|f| view.anim_mut(f)) {
            face.frame = FACE_BY_PATIENCE[usize::try_from(new).unwrap_or(0).min(7)];
        }
        self.ending = Some(Reply::Ok);
        let text = if new >= 6 { PLEASED } else if new >= 4 { SHORT } else { OFFENDED };
        Outcome::Popup(Request::with(NOTICE, Args::Texts(0, text)))
    }
}

/// One edit of the pump's copy, and the refreshed "Bei Ihrem Club"
/// (`FUN_0043a54f` on `DAT_00878bf4` only).
fn edit(cx: &mut Cx, view: &mut View, f: impl FnOnce(&mut [u8])) {
    let Some(raise) = cx.state.season.as_mut().and_then(|s| s.salary_raise.as_mut()) else {
        return;
    };
    f(&mut raise.terms);
    let terms = raise.terms;
    fill_column(cx, view, &OWNED, &terms);
}

/// A cell's flag at terms +0xe flipped, and the column after it.
fn toggle(cx: &mut Cx, view: &mut View, flag: u16) {
    edit(cx, view, |terms| {
        let at = 14;
        let flags = u16::from_le_bytes([terms[at], terms[at + 1]]) ^ flag;
        terms[at..at + 2].copy_from_slice(&flags.to_le_bytes());
    });
}

/// A column from one frame's terms (`FUN_0043a54f` 0..4): the money in
/// thousands and hundreds, the two guarantees as ja/nein.
fn fill_column(cx: &Cx, view: &mut View, ids: &[u16; 5], terms: &[u8]) {
    let game = cx.game;
    let money = |v: i64| super::playerinfo::money(game, v);
    let word = |at: usize| u16::from_le_bytes([terms[at], terms[at + 1]]);
    let flags = word(14);
    let texts = [
        money(i64::from(word(0)) * THOUSAND),
        money(i64::from(word(2)) * HUNDRED),
        money(i64::from(word(4)) * HUNDRED),
        game.text(if flags & REGULAR != 0 { YES } else { NO }).to_owned(),
        game.text(if flags & OPTION != 0 { YES } else { NO }).to_owned(),
    ];
    for (&id, text) in ids.iter().zip(texts) {
        set(view, cx.dialog, id, text);
    }
}
