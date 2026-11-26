//! The season start's screens at the season's turn: the event 0x82 each
//! human club's manager gets (`FUN_00671c60`, run by
//! `CMyStartDialog::FUN_00671d57`) — the negotiations he leads himself
//! (dialog 422, `CSaisonstartVerhandlungen`), the European television's
//! talks behind them (dialog 475, `CDiVerhandlungenUefa`), the season's
//! preparation (dialog 419, `CVorbereitung`) and the summary of the
//! calculation behind its OK (dialog 421,
//! `CSaisonvorbereitungAuswirkungen`) — and the event 0x130 behind them
//! (`FUN_0062def0`, run by `CMyStartDialog::FUN_0062de93`): the overviews
//! of the season's start (dialog 420, `CSaisonstartAuslosungen`).
//!
//! The negotiations' boxes show the talks the manager may lead, ticked or
//! off as the original sets them ([`a3_core::finances::season_talks`]),
//! and tick and untick; OK hands their ticks to the cycle, which has the
//! computer sign the talks left unticked
//! ([`a3_core::settlement::sign_left_talks`]) and opens the European
//! television's talks for a kept box. There three of the country's
//! stations bid ([`a3_core::settlement::tv_bids`]); "Verhandeln" raises a
//! station's bid until its patience runs out and it breaks off
//! ([`a3_core::settlement::tv_bargain`]), "Unterschreiben" signs it and
//! ends the talks. The preparation's figures and choices and the
//! overviews are not built, so the value fields the original fills stay
//! empty and every other control is inert. The summary names the seven
//! lines the original fills: its sponsor with the Grundbetrag, the
//! outfitter, the fan article agency, the co-trainer, the goalkeeping
//! trainer and the captain, each as the contract or hire standing for
//! the new season says, and says so when one of them is not there; the
//! youth trainer's line the original always leaves empty.

use std::collections::HashMap;

use a3_core::cycle::dialogs;
use a3_core::duties::Duty;
use a3_core::finances::{CLUB_TO_TEAM, season_talks};
use a3_core::records::Records;
use a3_core::settlement::{TV_PATIENCE, TvBid, sign_tv_bid, tv_bargain, tv_bids, tv_terms};
use a3_files::rch::Dialog;

use super::discipline::CAPTION_ID;
use super::squad::{own_team, own_team_mut};
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::controls::ControlState;
use crate::controls::bitmap::{BitmapState, Picture, PictureSource};
use crate::controls::options::NONE;
use crate::pointer::Target;
use crate::view::View;

pub const TALKS: u16 = dialogs::SEASON_START_TALKS;
pub const PREPARATION: u16 = dialogs::SEASON_PREPARATION;
pub const OVERVIEWS: u16 = dialogs::SEASON_OVERVIEWS;
pub const EURO_TV: u16 = dialogs::EURO_TV_TALKS;
const OK: u16 = 1;
/// The European television's three offers, a station's name and its sum
/// each, which the file holds samples in ("RTL plus", "6.000.000 DM
/// fest").
const EURO_TV_OFFERS: [u16; 6] = [6051, 6052, 6053, 6054, 6055, 6056];
/// The question the European television's OK asks.
const EURO_TV_LEAVE: u16 = 0x1251;
/// The three stations, left to right: their names, their offers, their
/// faces and their groups of "Verhandeln" and "Unterschreiben"
/// (`CDiVerhandlungenUefa::FUN_005ba38d`, `FUN_005ba500`).
const TV_NAMES: [u16; 3] = [6051, 6055, 6053];
const TV_OFFERS: [u16; 3] = [6052, 6056, 6054];
const TV_FACES: [u16; 3] = [5780, 5781, 6057];
const TV_GROUPS: [u16; 3] = [6058, 6059, 6060];
const BARGAIN: usize = 0;
/// An offer's words (`FUN_005b9db0`): a fixed sum alone, both, a sum per
/// home match alone; "---" for a station that broke off (`DAT_0088c644`),
/// which its group's labels turn to as well (`DAT_0088c648`, `0x88c64c`).
const FIXED_ALONE: u16 = 0x11df;
const FIXED_AND_PER_HOME: u16 = 0x11e0;
const PER_HOME_ALONE: u16 = 0x11e1;
const BROKEN_OFF: &str = "---";
/// The notice before a signed bid closes the talks (`FUN_005ba88c`).
const SIGNED: u16 = 0x11e2;
/// The faces' frame by the station's strain (`DAT_0088c600`), the last one
/// for a station that broke off (`DAT_0088c61e`).
const FACE_BY_STRAIN: [usize; 16] = [0, 3, 7, 11, 15, 19, 23, 24, 31, 35, 39, 43, 47, 51, 55, 59];
/// The left station's face is the graphics' sixty frames from 1620
/// (`DAT_0089f6d8`); the others' are the morph pictures of the
/// television and of the career (`FUN_00795ba7` with kinds 2 and 6:
/// "morph/%s%02d.jpg", counted from one).
const FIRST_FACE: u16 = 1620;
const FACE_COUNT: u16 = 60;
const MORPH_FACES: [&str; 3] = ["", "Karriere/Krfr", "Fernsehen/Tvrt"];

/// The negotiations' boxes (`FUN_0053af88`): main sponsor, boards, kit,
/// player bonuses, souvenirs, European television.
const TALK_BOXES: [u16; 6] = [0x889, 0x88a, 0x88b, 0x88c, 0x179b, 0x179c];
/// The television's box, its "%s" filled with nothing (`DAT_00ae66ce`).
const EURO_TV_BOX: u16 = 0x179c;

/// The preparation's value fields, which the file holds sample figures in
/// (`CVorbereitung::FUN_005c79c5`'s): the two coaches proposed, the
/// fitness coaches' count, the four departments' investments, the
/// proposals for the trips and the shirts, the club's money, its
/// reckoned profit and its credit limit.
const PREPARATION_VALUES: [u16; 12] = [5120, 5121, 5111, 5106, 5107, 5108, 5109, 5816, 5815, 5048, 5049, 5050];

pub const SUMMARY: u16 = dialogs::SEASON_SUMMARY;
/// The summary's lines (`CSaisonvorbereitungAuswirkungen::FUN_0053b73f`):
/// sponsor, outfitter and fan article agency with their sums, the
/// co-trainer, the goalkeeping trainer and the captain.
const SUMMARY_SPONSOR: u16 = 5817;
const SUMMARY_OUTFITTER: u16 = 5818;
const SUMMARY_FANS: u16 = 5819;
const SUMMARY_CO: u16 = 5820;
const SUMMARY_YOUTH: u16 = 5821;
const SUMMARY_KEEPER: u16 = 5822;
const SUMMARY_CAPTAIN: u16 = 5823;
/// The lines the fill replaces whole; the three contract lines keep
/// their file text, which the original sprintfs with name and sum. The
/// youth trainer's line the original always clears (`DAT_008eefbc`).
const SUMMARY_SAMPLES: [u16; 4] = [SUMMARY_CO, SUMMARY_YOUTH, SUMMARY_KEEPER, SUMMARY_CAPTAIN];
/// The words of the lines, and of the trainers and the captain as they
/// stand; a trainer hired by the preparation and a captain elected by
/// the team speak from texts 4221, 4224 and 4219, which come with the
/// preparation's OK. The ten agencies' names are texts 1627..1636
/// (`FUN_00732d1c`'s table `0x8a8ac8`).
const NO_OUTFITTER: u16 = 4279;
const NO_AGENCY: u16 = 4218;
const CO_WORKING: u16 = 4222;
const NO_CO: u16 = 4223;
const KEEPER_WORKING: u16 = 4225;
const NO_KEEPER: u16 = 4226;
/// The team elected its captain itself, as the preparation's OK has it
/// do whenever its election box went unused (`FUN_005c8c22` sets the
/// flag `FUN_0053b73f` reads for 4219).
const CAPTAIN_ELECTED: u16 = 4219;
const AGENCY_NAMES: u16 = 1627;
const AGENCIES: u8 = 10;
/// The goalkeeping trainers' persons, one block each (`FUN_00631a0e`,
/// ids 1 to 100).
const KEEPER_POOL: u32 = 0xbe17f8;

/// The sample figures go, and the labels the original completes with a
/// name or a sum keep their words without the gap; the European
/// television's talks get their caption. The summary's three contract
/// lines keep their file text with its gaps — the original sprintfs
/// that very text with name and sum.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    if let Some(dialog) = dialogs.get_mut(&EURO_TV) {
        dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, dialog.title.clone()));
    }
    for id in [TALKS, PREPARATION, SUMMARY, OVERVIEWS, EURO_TV] {
        let Some(dialog) = dialogs.get_mut(&id) else { continue };
        for c in &mut dialog.controls {
            let samples: &[u16] = match id {
                PREPARATION => &PREPARATION_VALUES,
                SUMMARY => &SUMMARY_SAMPLES,
                EURO_TV => &EURO_TV_OFFERS,
                _ => &[],
            };
            if c.id.is_some_and(|i| samples.contains(&i)) {
                c.text.clear();
            } else if c.id == Some(EURO_TV_BOX) {
                c.text = c.text.replace("%s", "");
            } else if id != SUMMARY && c.id.is_some() && c.text.contains("%s") {
                c.text = c.text.replace(" %s", "").replace("%s", "");
            }
        }
    }
}

#[derive(Default)]
pub struct SeasonStart {
    /// The European television's three bids.
    bids: [TvBid; 3],
    /// What the open popup's answer leads to.
    pending: Pending,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Pending {
    /// The question before the talks close.
    #[default]
    Leave,
    /// A station broke off.
    BrokenOff(usize),
    /// A station's bid is signed.
    Signed(usize),
}

impl Screen for SeasonStart {
    fn ids(&self) -> &[u16] {
        &[TALKS, PREPARATION, SUMMARY, OVERVIEWS, EURO_TV]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        // The European television's talks name the manager and his club
        // after their title.
        if view.id == EURO_TV {
            let manager = cx.state.season.as_ref().and_then(|s| s.manager());
            let who = manager.map_or_else(String::new, |m| format!("{} {}", m.first_name, m.last_name));
            let club = manager
                .and_then(|m| m.club)
                .and_then(|(slot, c)| cx.game.world.country(slot)?.clubs.get(c))
                .map_or_else(String::new, |c| c.name.clone());
            set(view, dialog, CAPTION_ID, format!("{} {who} ({club})", dialog.title));
            self.open_tv_talks(cx, view);
        }
        // The summary reads the contracts and hires standing for the
        // new season.
        if view.id == SUMMARY {
            self.open_summary(cx, view);
        }
        // Only the negotiations hold the boxes.
        let talks = control(dialog, TALK_BOXES[0])
            .and(own_team(cx).zip(cx.state.records.as_ref()))
            .map(|(team, records)| season_talks(team, records.globals.preparation()));
        if let Some(talks) = talks {
            for (id, talk) in TALK_BOXES.into_iter().zip(talks) {
                let Some(c) = control(dialog, id) else { continue };
                if let Some(check) = view.check_mut(c) {
                    (check.checked, check.disabled) = (talk.ticked, !talk.open);
                }
            }
        }
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id == Some(OK),
            Target::Check(c) => dialog.controls[c].id.is_some_and(|i| TALK_BOXES.contains(&i)),
            Target::Option { control: c, .. } => dialog.controls[c].id.is_some_and(|i| TV_GROUPS.contains(&i)),
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            // The negotiations' ticks go back one bit each, in the boxes'
            // order (`FUN_0053b3ed` keeps them at +0xa08 … +0xa1c).
            Target::Button(c) if control(cx.dialog, OK) == Some(c) && view.id == TALKS => {
                let ticks = TALK_BOXES.iter().enumerate().fold(0, |mask, (k, &id)| {
                    let ticked = control(cx.dialog, id).and_then(|b| view.check(b)).is_some_and(|b| b.checked);
                    mask | usize::from(ticked) << k
                });
                Outcome::Close(Reply::Choice(ticks))
            }
            // The European television's talks ask before they close
            // (`OnClicked_IDOK_005ba6d2`: `CAlertOkAbbruch` with text 0x1251).
            Target::Button(c) if control(cx.dialog, OK) == Some(c) && view.id == EURO_TV => {
                self.pending = Pending::Leave;
                Outcome::Popup(Request::with(dialogs::QUESTION, Args::Text(EURO_TV_LEAVE)))
            }
            Target::Button(c) if control(cx.dialog, OK) == Some(c) => Outcome::Close(Reply::Ok),
            Target::Option { control: c, item } if view.id == EURO_TV => {
                let Some(k) = TV_GROUPS.iter().position(|&id| control(cx.dialog, id) == Some(c)) else {
                    return Outcome::Stay;
                };
                self.tv_choice(cx, view, k, item)
            }
            _ => Outcome::Stay,
        }
    }

    /// The question's OK closes the European television's talks, its
    /// cancel keeps them; a station's breaking off taken in, its offer and
    /// group go dead (`FUN_005ba04d`); the signing's notice taken in, the
    /// bid is the club's and the talks close with OK (`FUN_005ba88c`).
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        match std::mem::take(&mut self.pending) {
            Pending::Leave if reply == Reply::Ok => Outcome::Close(Reply::Ok),
            Pending::Leave => Outcome::Stay,
            Pending::BrokenOff(k) => {
                if let Some(group) = control(cx.dialog, TV_GROUPS[k]).and_then(|c| view.options_mut(c)) {
                    group.labels.iter_mut().for_each(|l| *l = BROKEN_OFF.to_owned());
                    group.dimmed = vec![true; group.labels.len()];
                    group.chosen = NONE;
                }
                self.show_bid(cx, view, k);
                Outcome::Stay
            }
            Pending::Signed(k) => {
                if let Some(team) = own_team_mut(cx) {
                    sign_tv_bid(team, &self.bids[k], k as u8);
                }
                Outcome::Close(Reply::Ok)
            }
        }
    }
}

impl SeasonStart {
    /// The talks' opening (`FUN_005ba500`): the stations' bids drawn, and
    /// each station's name, face and offer shown, nothing chosen in its
    /// group (`FUN_005b9b1d`).
    fn open_tv_talks(&mut self, cx: &mut Cx, view: &mut View) {
        self.pending = Pending::Leave;
        let country = own_team(cx).map(|t| t.country());
        let names: Vec<Option<String>> = (0..3)
            .map(|k| Some(a3_core::report::country_station(cx.state.records.as_ref()?, country?, k)?))
            .collect();
        self.bids = cx.state.season.as_mut().map_or_else(Default::default, |s| tv_bids(&mut s.random));
        for (k, name) in names.into_iter().enumerate() {
            set(view, cx.dialog, TV_NAMES[k], name.unwrap_or_default());
            if let Some(group) = control(cx.dialog, TV_GROUPS[k]).and_then(|c| view.options_mut(c)) {
                group.chosen = NONE;
            }
            self.show_bid(cx, view, k);
        }
    }

    /// A click in a station's group, which the original reads by its
    /// chosen item (`FUN_007a71f7`): "Verhandeln" bargains, the station
    /// raising its bid or breaking off before the notice of it
    /// (`CVerhandlGescheitert`, dialog 102), and lets the item go again
    /// (`FUN_007a71d7`); "Unterschreiben" signs after its notice.
    fn tv_choice(&mut self, cx: &mut Cx, view: &mut View, k: usize, item: usize) -> Outcome {
        if item != BARGAIN {
            self.pending = Pending::Signed(k);
            return Outcome::Popup(Request::with(dialogs::NOTICE, Args::Text(SIGNED)));
        }
        let Some(season) = cx.state.season.as_mut() else { return Outcome::Stay };
        let stays = tv_bargain(&mut self.bids[k], &mut season.random);
        face(cx.dialog, view, k, self.bids[k].strain);
        if !stays {
            self.pending = Pending::BrokenOff(k);
            return Outcome::Popup(Request::new(dialogs::FAILED));
        }
        self.show_bid(cx, view, k);
        if let Some(group) = control(cx.dialog, TV_GROUPS[k]).and_then(|c| view.options_mut(c)) {
            group.chosen = NONE;
        }
        Outcome::Stay
    }

    /// The summary's opening (`CSaisonvorbereitungAuswirkungen::FUN_0053b73f`):
    /// the three contract lines sprintfed with their partner and sum as
    /// the club's contracts for the new season stand, then the co-trainer
    /// and the goalkeeping trainer as the club's staff stands, the youth
    /// trainer's line left empty as the original's empty string leaves it
    /// (`SetText(&DAT_008eefbc)`), and the captain as the first name of
    /// his list that is still in the squad.
    fn open_summary(&self, cx: &Cx, view: &mut View) {
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let club = |offset: usize| offset + CLUB_TO_TEAM;
        let money = |v: i32| super::playerinfo::money(cx.game, i64::from(v));
        let contract = |view: &mut View, id: u16, name: String, sum: i32| {
            if let Some(c) = control(cx.dialog, id) {
                let line = view.text(c).to_owned();
                set(view, cx.dialog, id, line.replacen("%s", &name, 1).replacen("%s", &money(sum), 1));
            }
        };
        contract(
            view,
            SUMMARY_SPONSOR,
            records.sponsor_name(team.get::<i16>(club(0x4ea))).unwrap_or_default(),
            team.get::<i32>(club(0x510)),
        );
        if team.get::<u8>(club(0x5b1)) > 0 {
            contract(
                view,
                SUMMARY_OUTFITTER,
                records.outfitter_name(i16::from(team.get::<u8>(club(0x5b0)))).unwrap_or_default(),
                team.get::<i32>(club(0x5b4)),
            );
        } else {
            set(view, cx.dialog, SUMMARY_OUTFITTER, cx.game.text(NO_OUTFITTER).to_owned());
        }
        let agency = team.get::<u8>(club(0x5a8));
        if team.get::<u8>(club(0x5a9)) > 0 {
            let name = matches!(agency, 1..=AGENCIES)
                .then(|| cx.game.text(AGENCY_NAMES + u16::from(agency) - 1).to_owned())
                .unwrap_or_default();
            contract(view, SUMMARY_FANS, name, team.get::<i32>(club(0x5ac)));
        } else {
            set(view, cx.dialog, SUMMARY_FANS, cx.game.text(NO_AGENCY).to_owned());
        }
        let co = team.co_trainer();
        set(
            view,
            cx.dialog,
            SUMMARY_CO,
            if co == 0 {
                cx.game.text(NO_CO).to_owned()
            } else {
                cx.game.text(CO_WORKING).replacen("%s", &records.person_name(co as u16), 1)
            },
        );
        set(view, cx.dialog, SUMMARY_YOUTH, String::new());
        let keeper = team.second_coach();
        set(
            view,
            cx.dialog,
            SUMMARY_KEEPER,
            if keeper == 0 {
                cx.game.text(NO_KEEPER).to_owned()
            } else {
                cx.game.text(KEEPER_WORKING).replacen("%s", &keeper_name(records, keeper), 1)
            },
        );
        let squad = team.players();
        let captain = usize::from(team.human())
            .checked_sub(1)
            .and_then(|slot| records.extras.get(slot))
            .and_then(|extra| {
                let lists = extra.duty_lists();
                lists[Duty::Captain.stored()].iter().copied().find(|&id| squad.contains(&id))
            });
        set(
            view,
            cx.dialog,
            SUMMARY_CAPTAIN,
            captain.map_or_else(String::new, |id| {
                cx.game.text(CAPTAIN_ELECTED).replacen("%s", &records.known_as(id).unwrap_or_default(), 1)
            }),
        );
    }

    /// A station's face and offer as its bid stands (`FUN_005b9db0`).
    fn show_bid(&self, cx: &Cx, view: &mut View, k: usize) {
        let bid = &self.bids[k];
        face(cx.dialog, view, k, bid.strain);
        let (fixed, per_home) = tv_terms(bid);
        let money = |v: i32| super::playerinfo::money(cx.game, i64::from(v));
        let text = if bid.strain >= TV_PATIENCE {
            BROKEN_OFF.to_owned()
        } else if bid.per_home == 0 {
            cx.game.text(FIXED_ALONE).replacen("%s", &money(fixed), 1)
        } else if bid.fixed == 0 {
            cx.game.text(PER_HOME_ALONE).replacen("%s", &money(per_home), 1)
        } else {
            cx.game.text(FIXED_AND_PER_HOME).replacen("%s", &money(fixed), 1).replacen("%s", &money(per_home), 1)
        };
        set(view, cx.dialog, TV_OFFERS[k], text);
    }
}

/// A station's face at the frame its strain puts it on: the left one an
/// animation of graphics, the others a morph's picture each.
fn face(dialog: &Dialog, view: &mut View, k: usize, strain: i32) {
    let Some(c) = control(dialog, TV_FACES[k]) else { return };
    let frame = FACE_BY_STRAIN[usize::try_from(strain).unwrap_or(0).min(FACE_BY_STRAIN.len() - 1)];
    if k == 0 {
        if let Some(anim) = view.anim_mut(c) {
            anim.frames = (FIRST_FACE..FIRST_FACE + FACE_COUNT).collect();
            anim.frame = frame;
        }
        return;
    }
    let path = format!("morph/{}{:02}.jpg", MORPH_FACES[k], frame + 1);
    let picture = Picture { source: PictureSource::Archive(path), part: None, black_clear: false };
    view.controls[c].state = ControlState::Bitmap(BitmapState { picture: Some(picture), ..BitmapState::default() });
}

/// A goalkeeping trainer's names: one of the hundred persons in the
/// `0xbe17f8` blocks, whose two name indices stand at the head of his
/// record (`FUN_00631a0e`, `FUN_00408c62`).
fn keeper_name(records: &Records, id: i16) -> String {
    let Some(block) = records.block(&format!("{KEEPER_POOL:#x}[{id}]")) else {
        return String::new();
    };
    let index = |k: usize| block.get(k..k + 2).map_or(0, |b| u16::from_le_bytes(b.try_into().unwrap()));
    match (index(0), index(2)) {
        (0, 0) => String::new(),
        (0, one) | (one, 0) => records.name(one).to_owned(),
        (first, last) => format!("{} {}", records.name(first), records.name(last)),
    }
}
