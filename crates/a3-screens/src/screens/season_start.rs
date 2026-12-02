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
//! ends the talks. The preparation shows the club's fortune, the
//! season's reckoned profit and what it can invest, the four investments
//! and the fitness coaches on their spinners, the trainers proposed for
//! the empty posts, the shirt numbers' and the captain's ways, the
//! departments and the journeys in their combos and the prices of the
//! computer department and the insurance in their boxes
//! ([`a3_core::preparation`]); spinners, combos and the two ways set the
//! plan, and OK asks its questions, hires the trainers proposed, gives
//! out the shirt numbers and writes the plan. Its button to the
//! calculation writes the plan and opens the season's plan (dialog 417
//! as `CKalkulationGuV`), and the preparation's figures anew behind it;
//! "Rückennummern verteilen" opens their giving out by hand (dialog 170,
//! [`super::shirts`]) and turns their way to "selbst bestimmt" behind
//! it; "Trikots" opens the kit editor (dialog 495, [`super::kits`]), and
//! the home kit stands drawn beside it; its button to the staff and its
//! two boxes are inert.
//! The overviews' six items open their page and fall back unchosen: the
//! European cups' entrants open their page (dialog 55,
//! [`super::euro_participants`]); the national cups, the Intertoto
//! (dimmed in the first season) and the Champions League's qualifiers
//! open the cup results' draw page at their first round
//! ([`a3_core::cup_results::season_start`]); the league and supercups
//! and the European championship's qualifying groups are inert. The summary
//! names the seven lines the original fills: its sponsor with the
//! Grundbetrag, the outfitter, the fan article agency, the co-trainer,
//! the goalkeeping trainer and the captain, each as the contract or hire
//! standing for the new season says — a trainer the preparation hired
//! with his salary, the captain elected or named as it left him —, and
//! says so when one of them is not there; the youth trainer's line the
//! original always leaves empty.

use std::collections::HashMap;

use a3_core::cup_results::{SeasonDraw, season_start};
use a3_core::cycle::dialogs;
use a3_core::duties::Duty;
use a3_core::finances::{CLUB_TO_TEAM, season_talks};
use a3_core::preparation::{self, Done, Preparation};
use a3_core::records::Records;
use a3_core::settlement::{TV_PATIENCE, TvBid, sign_tv_bid, tv_bargain, tv_bids, tv_terms};
use a3_files::rch::{Align, Control, Dialog, Kind};
use bevy_math::{Rect, Vec2};
use image::{RgbaImage, imageops};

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
/// The overviews' six items (`OnClicked_IDC_SAISONS_AUSL_AUSWAHL`):
/// the European cups' entrants, the national cups, the league and
/// supercups, the Intertoto, the Champions League's qualifiers, the
/// European championship's qualifying groups; the three that open the
/// cup results' draw page by the round they note.
const OVERVIEW_ITEMS: u16 = 0x1404;
const OVERVIEW_DRAWS: [(usize, SeasonDraw); 3] =
    [(1, SeasonDraw::National), (3, SeasonDraw::Intertoto), (4, SeasonDraw::Champions)];
/// The European cups' entrants' item (`FUN_004991a0`).
const ENTRANTS_ITEM: usize = 0;
/// The Intertoto's item, dimmed in the first season (`FUN_0053ac75`).
const INTERTOTO_ITEM: usize = 3;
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
/// The club's fortune, the season's reckoned profit and what the club can
/// invest (`FUN_005c85b2`, `FUN_005c97ef`).
const FORTUNE: u16 = 5048;
const PROFIT: u16 = 5049;
const INVESTABLE: u16 = 5050;
/// The four investments' figures and spinners, the fitness coaches'
/// count and spinner (`FUN_005c9264`, `OnVScroll_005c9a8c`).
const INVESTMENT_FIGURES: [u16; 4] = [5106, 5107, 5108, 5109];
const INVESTMENT_SPINS: [u16; 4] = [5044, 5045, 5046, 5047];
const HANDS_FIGURE: u16 = 5111;
const HANDS_SPIN: u16 = 5110;
/// The co-trainer and the goalkeeping trainer, "%s (%d)" with his
/// competence or "-" (`DAT_0088cd88`, `DAT_0088cd90`), and their labels,
/// which say "derzeitig:" (text 0x10d7) where the club has one.
const TRAINERS: [u16; 2] = [5120, 5121];
const TRAINER_LABELS: [u16; 2] = [5812, 5813];
const CURRENT: u16 = 0x10d7;
const NOBODY: &str = "-";
/// The shirt numbers' way and the captain's, clicked round
/// (`DAT_0088cd1c`, `DAT_0088cd24`).
const SHIRTS: u16 = 5815;
const SHIRT_WAYS: [u16; 4] = [4085, 4080, 4081, 4082];
/// "Rückennummern verteilen" (`OnClicked_IDC_SAISONS_EINST_RUECKENNR`),
/// and the way it leaves behind: as given out by hand (+0x2a72 nought).
const GIVE_SHIRTS: u16 = 5119;
/// "Trikots" (`OnClicked_IDC_SAISONS_EINST_TRIKOTS`): the kit editor.
const KITS: u16 = 5051;
/// The home kit beside it, a bitmap of the replica's own: drawn as the
/// editor draws it into a picture 320 by 300 (`FUN_0075b90e`), its 300
/// by 300 at the left shrunk to 142 by 145 at (224, 50) of the client
/// area (`FUN_005c8bcc`).
const KIT_PICTURE: u16 = 0xfe96;
const KIT_CANVAS: (u32, u32) = (320, 300);
const KIT_SHOWN: (u32, u32) = (300, 300);
const KIT_AT: Rect = Rect { min: Vec2::new(224.0, 50.0), max: Vec2::new(224.0 + 142.0, 50.0 + 145.0) };
const BY_HAND: u8 = 0;
const CAPTAIN: u16 = 5816;
const CAPTAIN_WAYS: [u16; 2] = [4083, 4084];
/// The statistics department's combo and the journeys' (`DAT_0088cd28`,
/// `DAT_0088cd30`).
const STATISTICS_COMBO: u16 = 5113;
const STATISTICS_ITEMS: [u16; 4] = [4267, 4265, 4266, 4358];
const JOURNEYS_COMBO: u16 = 5114;
const JOURNEY_ITEMS: [u16; 3] = [4276, 4277, 4278];
/// The computer department's box, NORACSA for two hundred thousand
/// (`DAT_0089e45a` times `DAT_00a3b37c`), and the insurance's, their
/// labels' "%s" the price.
const COMPUTERS_BOX: u16 = 5043;
const COMPUTERS_PRICE: i64 = 200_000;
const INSURANCE_BOX: u16 = 5112;
/// The button to the season's plan (`OnClicked_IDC_SAISONS_EINST_KALK`),
/// and the insurance's state behind which its box keeps its label.
const CALCULATION: u16 = 5052;
const INSURANCE_KEPT: u8 = 3;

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
const CO_HIRED: u16 = 4221;
const CO_WORKING: u16 = 4222;
const NO_CO: u16 = 4223;
const KEEPER_HIRED: u16 = 4224;
const KEEPER_WORKING: u16 = 4225;
const NO_KEEPER: u16 = 4226;
/// The team elected its captain, as the preparation leaves it unless the
/// manager names him (`FUN_005c8c22` sets the flag `FUN_0053b73f` reads
/// for 4219), or the manager named him (4220).
const CAPTAIN_ELECTED: u16 = 4219;
const CAPTAIN_NAMED: u16 = 4220;
const AGENCY_NAMES: u16 = 1627;
const AGENCIES: u8 = 10;
/// The goalkeeping trainers' persons, one block each (`FUN_00631a0e`,
/// ids 1 to 100).
const KEEPER_POOL: u32 = 0xbe17f8;

/// The sample figures go, and the labels the original completes with a
/// name or a sum keep their words without the gap; the European
/// television's talks, the preparation and the overviews get their
/// caption. The summary's three contract
/// lines keep their file text with its gaps — the original sprintfs
/// that very text with name and sum.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    if let Some(dialog) = dialogs.get_mut(&EURO_TV) {
        dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, dialog.title.clone()));
    }
    for id in [PREPARATION, OVERVIEWS] {
        if let Some(dialog) = dialogs.get_mut(&id) {
            dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, dialog.title.clone()));
        }
    }
    if let Some(dialog) = dialogs.get_mut(&PREPARATION) {
        let origin = dialog.frame.map_or(Vec2::ZERO, |f| f.min);
        dialog.controls.push(Control {
            kind: Kind::Bitmap,
            rect: Rect::from_corners(KIT_AT.min + origin, KIT_AT.max + origin),
            align: Align::Left,
            text: String::new(),
            id: Some(KIT_PICTURE),
            font: a3_files::rch::PLAIN_FONT,
            ink: [0; 3],
        });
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
            } else if id == PREPARATION && matches!(c.id, Some(COMPUTERS_BOX | INSURANCE_BOX)) {
                // The two boxes keep their "%s" for the price.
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
    /// The preparation as it stands, and the questions its OK has still
    /// to ask.
    preparation: Preparation,
    questions: Vec<u16>,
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
    /// One of the preparation's questions before its OK.
    Question,
    /// An overview's page.
    Overview,
    /// The season's plan.
    Calculation,
    /// The shirt numbers given out by hand.
    Shirts,
    /// The kit editor.
    Kits,
}

impl Screen for SeasonStart {
    fn ids(&self) -> &[u16] {
        &[TALKS, PREPARATION, SUMMARY, OVERVIEWS, EURO_TV]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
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
            let done = if let Args::Summary(done) = args { done } else { Done::default() };
            self.open_summary(cx, view, done);
        }
        if view.id == PREPARATION {
            self.open_preparation(cx, view);
        }
        // Nothing chosen, the Intertoto dimmed before the second season
        // (`FUN_0053ac75`).
        if let Some(items) = control(dialog, OVERVIEW_ITEMS).and_then(|c| view.options_mut(c)) {
            let first = cx.state.records.as_ref().is_none_or(|r| r.globals.seasons() < 2);
            items.dimmed = (0..items.labels.len()).map(|k| k == INTERTOTO_ITEM && first).collect();
            items.chosen = NONE;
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
        let id = |c: usize| dialog.controls[c].id.unwrap_or(0);
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => matches!(id(c), OK | CALCULATION | GIVE_SHIRTS | KITS),
            Target::Check(c) => TALK_BOXES.contains(&id(c)),
            Target::Option { control: c, item } if id(c) == OVERVIEW_ITEMS => {
                item == ENTRANTS_ITEM || OVERVIEW_DRAWS.iter().any(|&(k, _)| k == item)
            }
            Target::Option { control: c, .. } => TV_GROUPS.contains(&id(c)),
            Target::Spin { control: c, .. } => INVESTMENT_SPINS.contains(&id(c)) || id(c) == HANDS_SPIN,
            Target::Combo(c) | Target::Row { control: c, .. } => matches!(id(c), STATISTICS_COMBO | JOURNEYS_COMBO),
            Target::Control(c) => matches!(id(c), SHIRTS | CAPTAIN),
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
            // The preparation's OK asks its questions first
            // (`FUN_005c8c22`).
            Target::Button(c) if control(cx.dialog, OK) == Some(c) && view.id == PREPARATION => {
                let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else {
                    return Outcome::Stay;
                };
                self.questions = preparation::questions(records, team);
                self.questions.reverse();
                self.next_question(cx)
            }
            Target::Button(c) if control(cx.dialog, OK) == Some(c) => Outcome::Close(Reply::Ok),
            // The calculation: the plan written, then the season's plan
            // (`OnClicked_IDC_SAISONS_EINST_KALK_005c9958`, `FUN_005c841e`).
            Target::Button(c) if control(cx.dialog, CALCULATION) == Some(c) && view.id == PREPARATION => {
                let p = self.preparation.clone();
                if let Some(team) = own_team_mut(cx) {
                    p.write_plan(team);
                }
                self.pending = Pending::Calculation;
                Outcome::Popup(Request::with(dialogs::FINANCES, Args::Plan))
            }
            // The shirt numbers by hand: their dialog on the club as it
            // stands; one with nobody to number ends at once.
            Target::Button(c) if control(cx.dialog, GIVE_SHIRTS) == Some(c) && view.id == PREPARATION => {
                self.pending = Pending::Shirts;
                Outcome::Popup(Request::new(dialogs::SHIRT_NUMBERS))
            }
            // The kits: their editor on the club as it stands.
            Target::Button(c) if control(cx.dialog, KITS) == Some(c) && view.id == PREPARATION => {
                self.pending = Pending::Kits;
                Outcome::Popup(Request::new(dialogs::KIT_EDITOR))
            }
            _ if view.id == PREPARATION => {
                self.preparation_input(cx, view, target);
                Outcome::Stay
            }
            // The overviews' item falls back unchosen and opens its page
            // (`FUN_007a71d7`, then the item's own).
            Target::Option { control: c, item } if view.id == OVERVIEWS => {
                if let Some(items) = view.options_mut(c) {
                    items.chosen = NONE;
                }
                if item == ENTRANTS_ITEM {
                    self.pending = Pending::Overview;
                    return Outcome::Popup(Request::new(dialogs::EURO_PARTICIPANTS));
                }
                let draw = OVERVIEW_DRAWS.iter().find(|&&(k, _)| k == item).map(|&(_, d)| d);
                let Some(day) = draw.zip(cx.state.records.as_ref()).and_then(|(d, r)| season_start(r, d)) else {
                    return Outcome::Stay;
                };
                self.pending = Pending::Overview;
                Outcome::Popup(Request::with(dialogs::CUP_RESULTS, Args::CupResults(day)))
            }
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
            Pending::Question if reply == Reply::Ok => self.next_question(cx),
            Pending::Question | Pending::Overview => Outcome::Stay,
            // Back from the plan, the investments read anew and every
            // figure (`FUN_005c8276`, `FUN_005c9264`), the insurance's
            // price too unless it is kept (club +0x1fb 3).
            Pending::Calculation => {
                if let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) {
                    self.preparation.reread(records, team);
                    if team.get::<u8>(preparation::INSURED + CLUB_TO_TEAM) != INSURANCE_KEPT {
                        label_insurance(cx, view);
                    }
                }
                self.show_preparation(cx, view);
                Outcome::Stay
            }
            // Back from them, whatever the dialog answered, the way is the
            // manager's own and the figures show anew
            // (`OnClicked_IDC_SAISONS_EINST_RUECKENNR`, `FUN_005c9264`).
            Pending::Shirts => {
                self.preparation.shirts = BY_HAND;
                self.show_preparation(cx, view);
                Outcome::Stay
            }
            // Its OK wrote the kits; the preparation draws the home kit
            // anew (`FUN_005c84d2`).
            Pending::Kits => {
                if reply == Reply::Ok {
                    show_kit(cx, view);
                }
                Outcome::Stay
            }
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

    /// The preparation's opening (`CVorbereitung::FUN_005c85b2`): its
    /// title with the manager and his club, the proposals and the
    /// investments ([`Preparation::open`]), the spinners' ranges, the two
    /// combos' items, the boxes' prices — the computer department's, and
    /// the squad's insurance ([`a3_core::finances::full_insurance`]) —
    /// and the figures; the two ways' labels clickable.
    fn open_preparation(&mut self, cx: &mut Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        self.pending = Pending::Leave;
        self.questions.clear();
        if let Some(season) = cx.state.season.as_ref() {
            set(view, dialog, CAPTION_ID, super::hub::manager_title_of(game, season, &dialog.title));
        }
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        self.preparation = Preparation::open(records, team);
        for (k, id) in INVESTMENT_SPINS.into_iter().enumerate() {
            if let Some(spin) = control(dialog, id).and_then(|c| view.value_mut(c)) {
                spin.range = (0, preparation::MOST[k] / preparation::STEP);
            }
        }
        if let Some(spin) = control(dialog, HANDS_SPIN).and_then(|c| view.value_mut(c)) {
            spin.range = (0, preparation::HANDS_MOST);
        }
        for (id, items) in [(STATISTICS_COMBO, &STATISTICS_ITEMS[..]), (JOURNEYS_COMBO, &JOURNEY_ITEMS[..])] {
            if let Some(combo) = control(dialog, id).and_then(|c| view.combo_mut(c)) {
                combo.items = items.iter().map(|&t| game.text(t).to_owned()).collect();
            }
        }
        box_label(cx, view, COMPUTERS_BOX, COMPUTERS_PRICE);
        label_insurance(cx, view);
        show_kit(cx, view);
        for id in [SHIRTS, CAPTAIN] {
            if let Some(c) = control(dialog, id) {
                view.set_clickable(c, true);
            }
        }
        self.show_preparation(cx, view);
    }

    /// The preparation's figures (`FUN_005c9264`, with the fortune and the
    /// investable sum of `FUN_005c85b2`): the investments by their
    /// spinners, the fitness coaches, each trainer — the club's own
    /// labelled as standing, or the one proposed, or "-" —, the two
    /// ways, the combos as the club's departments and journeys stand,
    /// the insurance's box ticked and shut once taken, the computer
    /// department's ticked with one, and the profit.
    fn show_preparation(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let p = &self.preparation;
        let club = |at: usize| at + CLUB_TO_TEAM;
        let money64 = |v: i64| super::finances::money64(game, v);
        set(view, dialog, FORTUNE, money64(team.get::<i64>(club(0x210))));
        let figures = a3_core::finances::Balance::of(team, records.globals.fund_prices(), &records.agreed());
        set(view, dialog, INVESTABLE, money64(figures.investable()));
        for k in 0..4 {
            set(view, dialog, INVESTMENT_FIGURES[k], super::playerinfo::money(game, i64::from(p.investments[k])));
            if let Some(spin) = control(dialog, INVESTMENT_SPINS[k]).and_then(|c| view.value_mut(c)) {
                spin.set(p.investments[k] / preparation::STEP);
            }
        }
        let hands = team.get::<u8>(club(preparation::HANDS));
        set(view, dialog, HANDS_FIGURE, hands.to_string());
        if let Some(spin) = control(dialog, HANDS_SPIN).and_then(|c| view.value_mut(c)) {
            spin.set(i32::from(hands));
        }
        let held = [team.co_trainer(), team.second_coach()];
        for post in 0..2 {
            let id = if held[post] != 0 { held[post] } else { p.proposals[post] };
            let line = if id == 0 {
                NOBODY.to_owned()
            } else {
                let name = if post == 0 { records.person_name(id as u16) } else { keeper_name(records, id) };
                format!("{name} ({})", a3_core::staff_market::competence(records, post, id))
            };
            set(view, dialog, TRAINERS[post], line);
            if held[post] != 0 {
                set(view, dialog, TRAINER_LABELS[post], game.text(CURRENT).to_owned());
            }
        }
        set(view, dialog, SHIRTS, game.text(SHIRT_WAYS[usize::from(p.shirts.min(3))]).to_owned());
        set(view, dialog, CAPTAIN, game.text(CAPTAIN_WAYS[usize::from(!p.elected)]).to_owned());
        for (id, at, count) in [(STATISTICS_COMBO, preparation::STATISTICS, 4), (JOURNEYS_COMBO, preparation::JOURNEYS, 3)] {
            let v = team.get::<i8>(club(at));
            if let Some(combo) = control(dialog, id).and_then(|c| view.combo_mut(c)) {
                combo.selected = usize::try_from(v).ok().filter(|&v| v < count);
            }
        }
        if team.get::<u8>(club(preparation::INSURED)) != 0
            && let Some(check) = control(dialog, INSURANCE_BOX).and_then(|c| view.check_mut(c))
        {
            (check.checked, check.disabled) = (true, true);
        }
        if let Some(check) = control(dialog, COMPUTERS_BOX).and_then(|c| view.check_mut(c)) {
            check.checked = team.get::<i8>(club(preparation::COMPUTERS)) > 0;
        }
        self.show_profit(cx, view);
    }

    /// The season's reckoned profit as the plan now stands (`FUN_005c97ef`).
    fn show_profit(&self, cx: &Cx, view: &mut View) {
        let Some((records, index)) = super::finances::own_index(cx.game, cx) else { return };
        let forecast = a3_core::forecast::Forecast::new(records, index, &cx.game.rules.forecast, &cx.game.calendar);
        let profit = forecast.map_or(0, |f| f.preparation_profit());
        set(view, cx.dialog, PROFIT, super::finances::money64(cx.game, profit));
    }

    /// A spinner, a combo or a way of the preparation: an investment
    /// stepped by ten thousand, or the fitness coaches, each written into
    /// the plan at once (`OnVScroll_005c9a8c`); the statistics department
    /// chosen, every figure anew (`OnSelChange_IDC_SAISONS_EINST_COMBO_STAT`);
    /// the journeys chosen (`OnSelChange_IDC_SAISONS_EINST_COMBO_ANREISE`);
    /// the shirt numbers' way round, the captain's turned over
    /// (`OnClicked_IDC_SAISONS_EINST_TEXT_RUECKENNR`, `…_TEXT_KAPITAEN`).
    fn preparation_input(&mut self, cx: &mut Cx, view: &mut View, target: Target) {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id.unwrap_or(0);
        let club = |at: usize| at + CLUB_TO_TEAM;
        match target {
            Target::Spin { control: c, .. } if INVESTMENT_SPINS.contains(&id(c)) || id(c) == HANDS_SPIN => {
                let v = view.value(c).map_or(0, |v| v.value);
                if let Some(k) = INVESTMENT_SPINS.iter().position(|&s| s == id(c)) {
                    self.preparation.investments[k] = v * preparation::STEP;
                    set(view, dialog, INVESTMENT_FIGURES[k], super::playerinfo::money(cx.game, i64::from(v * preparation::STEP)));
                } else {
                    if let Some(team) = own_team_mut(cx) {
                        team.put::<u8>(club(preparation::HANDS), v as u8);
                    }
                    set(view, dialog, HANDS_FIGURE, v.to_string());
                }
                let p = self.preparation.clone();
                if let Some(team) = own_team_mut(cx) {
                    p.write_plan(team);
                }
                self.show_profit(cx, view);
            }
            Target::Row { control: c, .. } if matches!(id(c), STATISTICS_COMBO | JOURNEYS_COMBO) => {
                let Some(row) = view.combo(c).and_then(|combo| combo.selected) else { return };
                let at = if id(c) == STATISTICS_COMBO { preparation::STATISTICS } else { preparation::JOURNEYS };
                if let Some(team) = own_team_mut(cx) {
                    team.put::<u8>(club(at), row as u8);
                }
                if id(c) == STATISTICS_COMBO {
                    self.show_preparation(cx, view);
                }
            }
            Target::Control(c) if id(c) == SHIRTS => {
                self.preparation.next_shirts();
                self.show_preparation(cx, view);
            }
            Target::Control(c) if id(c) == CAPTAIN => {
                self.preparation.elected = !self.preparation.elected;
                self.show_preparation(cx, view);
            }
            _ => {}
        }
    }

    /// The preparation's next question, or, all of them taken with OK,
    /// what its OK does ([`Preparation::finish`]); the summary follows
    /// with what it did.
    fn next_question(&mut self, cx: &mut Cx) -> Outcome {
        if let Some(text) = self.questions.pop() {
            self.pending = Pending::Question;
            return Outcome::Popup(Request::with(dialogs::QUESTION, Args::Text(text)));
        }
        let Some(index) = super::finances::own_index(cx.game, cx).map(|(_, i)| i) else {
            return Outcome::Close(Reply::Ok);
        };
        let state = &mut *cx.state;
        let (Some(records), Some(season)) = (state.records.as_mut(), state.season.as_mut()) else {
            return Outcome::Close(Reply::Ok);
        };
        let done = self.preparation.finish(records, index, &mut season.random);
        // The squad the season follows wears the numbers given out.
        let key = season.manager().and_then(|m| m.club);
        if let Some(club) = key.and_then(|k| season.clubs.get_mut(&k)) {
            for (player, status) in club.players.iter_mut().zip(&club.status) {
                if let Some(p) = records.player(status.id) {
                    player.shirt = p.shirt();
                }
            }
        }
        Outcome::Close(Reply::Choice(done.bits()))
    }

    /// The summary's opening (`CSaisonvorbereitungAuswirkungen::FUN_0053b73f`):
    /// the three contract lines sprintfed with their partner and sum as
    /// the club's contracts for the new season stand, then the co-trainer
    /// and the goalkeeping trainer as the club's staff stands — hired by
    /// the preparation with his salary —, the youth trainer's line left
    /// empty as the original's empty string leaves it
    /// (`SetText(&DAT_008eefbc)`), and the captain as the first name of
    /// his list that is still in the squad, elected or named as the
    /// preparation left it.
    fn open_summary(&self, cx: &Cx, view: &mut View, done: Done) {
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
        // A trainer the preparation hired comes with his yearly salary
        // (the copy's +0x10).
        let co = team.co_trainer();
        set(
            view,
            cx.dialog,
            SUMMARY_CO,
            if co == 0 {
                cx.game.text(NO_CO).to_owned()
            } else if done.co_hired {
                let pay = money(a3_core::settlement::person_salary(records, co));
                cx.game.text(CO_HIRED).replacen("%s", &records.person_name(co as u16), 1).replacen("%s", &pay, 1)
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
            } else if done.keeper_hired {
                let pay = money(a3_core::settlement::other_person_salary(records, keeper));
                cx.game.text(KEEPER_HIRED).replacen("%s", &keeper_name(records, keeper), 1).replacen("%s", &pay, 1)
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
                let words = if done.elected { CAPTAIN_ELECTED } else { CAPTAIN_NAMED };
                cx.game.text(words).replacen("%s", &records.known_as(id).unwrap_or_default(), 1)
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

/// A box's label with its price for the "%s".
fn box_label(cx: &Cx, view: &mut View, id: u16, price: i64) {
    let Some(c) = control(cx.dialog, id) else { return };
    let label = cx.dialog.controls[c].text.replacen("%s", &super::playerinfo::money(cx.game, price), 1);
    if let Some(check) = view.check_mut(c) {
        check.text = label;
    }
}

/// The insurance's box with the price of the squad's insurance
/// ([`a3_core::finances::full_insurance`], `FUN_004f1c6c`).
fn label_insurance(cx: &Cx, view: &mut View) {
    let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
    let price = i64::from(a3_core::finances::full_insurance(records, team));
    box_label(cx, view, INSURANCE_BOX, price);
}

/// The club's home kit beside the "Trikots" button (`FUN_005c84d2`).
fn show_kit(cx: &Cx, view: &mut View) {
    let Some(team) = own_team(cx) else { return };
    let kit = a3_core::kits::kits(team)[0];
    let mut canvas = RgbaImage::new(KIT_CANVAS.0, KIT_CANVAS.1);
    super::kits::paint_kit(cx.game, &mut canvas, kit, super::kits::HOME_AT);
    let part = imageops::crop_imm(&canvas, 0, 0, KIT_SHOWN.0, KIT_SHOWN.1).to_image();
    let (w, h) = (KIT_AT.width() as u32, KIT_AT.height() as u32);
    let shrunk = imageops::resize(&part, w, h, imageops::FilterType::Nearest);
    let picture = Picture::drawn(super::kits::picture_id("preparation", &[kit]), shrunk);
    if let Some(c) = control(cx.dialog, KIT_PICTURE) {
        view.controls[c].state = ControlState::Bitmap(BitmapState { picture: Some(picture), ..BitmapState::default() });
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
