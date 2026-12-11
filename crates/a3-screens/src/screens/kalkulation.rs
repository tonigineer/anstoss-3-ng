//! The calculations behind the finances' rows (KALKULATION.md in the RE
//! repo): a dialog for each row, paged through in the rows' order by an
//! arrow bar at the bottom of every one; opened from the finances, they
//! show the season's plan beside what is booked, their plan sliders
//! hidden. Opened from the season preparation's calculation they plan:
//! their sliders and spinners show and set the plan's figures, and OK or
//! the arrow bar write them; the tickets' row opens the plan's gate
//! (133) instead, the sponsors' without a main sponsor the sponsor search
//! (124).

use std::collections::HashMap;

use a3_core::finances::{Accounts, PlanScale};
use a3_files::rch::Dialog;

use super::playerinfo::money;
use super::squad::{own_team, own_team_mut};
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

const CAPTION_ID: u16 = 9935;
/// Each row's dialog, in the rows' order (the table at 0x881090 gives
/// their kinds): tickets, TV, prizes, sponsors, merchandise, other income,
/// transfers, staff, players, the running costs, the stadium, other costs,
/// the shares.
pub(crate) const ROW_DIALOGS: [u16; 13] =
    [137, 448, 450, 125, 115, 451, 458, 447, 454, 459, 457, 122, 446];
/// The six that show a figure or two per item, with a slider each for the
/// plan.
const TV: u16 = 448;
const PRIZES: u16 = 450;
const OTHER_INCOME: u16 = 451;
const TRANSFERS: u16 = 458;
const STADIUM: u16 = 457;
const SHARES: u16 = 446;
const FIGURE_DIALOGS: [u16; 6] = [TV, PRIZES, OTHER_INCOME, TRANSFERS, STADIUM, SHARES];
const STAFF: u16 = 447;
const PLAYERS: u16 = 454;
const AMATEUR_PLAYERS: u16 = 453;
const RUNNING: u16 = 459;
const OTHER_COSTS: u16 = 122;
/// The dialogs built so far, which the carousel stops at.
pub(crate) const BUILT: [u16; 13] = [
    TICKETS,
    TV,
    PRIZES,
    SPONSORS,
    MERCHANDISE,
    OTHER_INCOME,
    TRANSFERS,
    STADIUM,
    SHARES,
    STAFF,
    PLAYERS,
    RUNNING,
    OTHER_COSTS,
];
/// The rows whose dialogs plan: all of them.
const PLAN_ROWS: [usize; 13] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
/// The merchandise's row.
const MERCHANDISE_ROW: usize = 4;
/// The arrow bar: back gives 7, on gives 6 (`FUN_004a43cb`).
const CAROUSEL: u16 = 5671;
pub(crate) const NEXT: usize = 6;
pub(crate) const PREVIOUS: usize = 7;
const CAROUSEL_RANGE: (i32, i32) = (0, 2);
const CANCEL: u16 = 2;
/// Club offsets c from 0x120 to 0x5f7 lie at c + 0x278 in the team record.
const CLUB_TO_TEAM: usize = 0x278;

/// Their captions: the ticket office's, the sponsors', the agency's and
/// the contract's the file's.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let more =
        [STAFF, PLAYERS, AMATEUR_PLAYERS, RUNNING, OTHER_COSTS, MERCHANDISE, PLAN_TICKETS, SPONSOR_SEARCH, AGENCY_TALKS];
    let titled = [
        TICKETS,
        SPONSORS,
        AGENCY_ENGAGED,
        SPONSOR_CONTRACT,
        AGENCY_SIGNED,
        BOARDS_CALC,
        OUTFITTER_CALC,
        SPONSOR_COMPARISON,
        SPONSOR_TALKS,
        BONUS_CALC,
    ];
    for id in FIGURE_DIALOGS.into_iter().chain(more).chain(titled) {
        if let Some(dialog) = dialogs.get_mut(&id) {
            let text = if titled.contains(&id) { dialog.title.clone() } else { String::new() };
            dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, text));
        }
    }
}

/// The dialog of a row: the tickets' for the plan is 133
/// (`CKalkulationZuschauer`); the players' of an amateur department is 453
/// (team +0x872 set); the merchandise, with an agency engaged, tells so;
/// the sponsors' for the plan without a main sponsor is the search (124,
/// `FUN_004a43cb` 0x4a4831: club +0x509 nought).
pub(crate) fn row_dialog(cx: &Cx, row: usize, plan: bool) -> u16 {
    let dialog = ROW_DIALOGS[row];
    if plan && dialog == TICKETS {
        PLAN_TICKETS
    } else if plan
        && dialog == SPONSORS
        && own_team(cx).is_some_and(|t| t.get::<u8>(CONTRACT_YEARS + CLUB_TO_TEAM) == 0)
    {
        SPONSOR_SEARCH
    } else if dialog == PLAYERS && own_team(cx).is_some_and(|t| t.linked()[0] >= 0) {
        AMATEUR_PLAYERS
    } else if row == MERCHANDISE_ROW && agency_engaged(cx) {
        AGENCY_ENGAGED
    } else {
        dialog
    }
}

/// Whether a row's dialog is built, for the plan or to view.
pub(crate) fn built(row: usize, plan: bool) -> bool {
    if plan { PLAN_ROWS.contains(&row) } else { BUILT.contains(&ROW_DIALOGS[row]) }
}

/// The next row's dialog that is built, on or back from a row, if any;
/// the merchandise is stepped past while an agency has it.
pub(crate) fn step(cx: &Cx, row: usize, choice: usize, plan: bool) -> Option<usize> {
    let rows = ROW_DIALOGS.len();
    let engaged = agency_engaged(cx);
    (1..=rows)
        .map(|k| if choice == NEXT { (row + k) % rows } else { (row + rows - k) % rows })
        .filter(|&r| !(engaged && r == MERCHANDISE_ROW))
        .find(|&r| built(r, plan))
}

/// The caption: the file's, the manager's names and the club, no date
/// (`"%s %s %s (%s)"`).
fn caption(cx: &Cx) -> String {
    let (game, dialog) = (cx.game, cx.dialog);
    let Some(season) = cx.state.season.as_ref() else { return dialog.title.clone() };
    let Some(manager) = season.manager() else { return dialog.title.clone() };
    let club = manager.club.and_then(|(slot, c)| game.world.country(slot)?.clubs.get(c));
    let name = club.map_or_else(String::new, |c| c.name.clone());
    format!("{} {} {} ({name})", dialog.title, manager.first_name, manager.last_name)
}

/// What every calculation does at its opening: the caption, the arrow bar
/// in its middle, the plan's sliders hidden.
fn open_calculation(cx: &Cx, view: &mut View, sliders: &[u16]) {
    let dialog = cx.dialog;
    set(view, dialog, CAPTION_ID, caption(cx));
    carousel(view, dialog);
    for &id in sliders {
        if let Some(c) = control(dialog, id) {
            view.controls[c].hidden = true;
        }
    }
}

/// How a calculation is left: by OK or the arrow bar, which write what it
/// changed, or by cancel, which drops it.
fn closing(cx: &Cx, view: &View, target: Target) -> Option<(Outcome, bool)> {
    let outcome = carousel_input(cx, view, target)?;
    Some((outcome, outcome != Outcome::Close(Reply::Cancel)))
}

/// The arrow bar, OK and cancel, as every calculation answers them.
fn carousel_input(cx: &Cx, view: &View, target: Target) -> Option<Outcome> {
    let dialog = cx.dialog;
    let id = |c: usize| dialog.controls[c].id;
    match target {
        Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => {
            Some(Outcome::Close(Reply::Ok))
        }
        Target::Button(c) if id(c) == Some(CANCEL) => Some(Outcome::Close(Reply::Cancel)),
        Target::SliderStep { control: c, up } if id(c) == Some(CAROUSEL) => {
            Some(Outcome::Close(Reply::Choice(if up { NEXT } else { PREVIOUS })))
        }
        // A press on the track goes the way of the handle's side.
        Target::SliderAt { control: c, .. } if id(c) == Some(CAROUSEL) => {
            let on = view.value(c).is_some_and(|v| v.value > 1);
            Some(Outcome::Close(Reply::Choice(if on { NEXT } else { PREVIOUS })))
        }
        _ => None,
    }
}

/// A figure: the plan's, the booked one's, a club's field, or nothing.
#[derive(Clone, Copy)]
enum Figure {
    Plan(usize),
    Plan64(usize),
    Booked(usize),
    Booked64(usize),
    /// A field of the club, i64 (the transfers' sums).
    Club64(usize),
    /// The difference of two i64 fields of the club.
    ClubDifference(usize, usize),
    /// Last season's stadium costs, read live.
    LastStadium,
    Nothing,
}

/// TV, prizes, other income, transfers, the stadium and the shares
/// (§2): the plan's figure and the booked one per item, the sliders
/// hidden; for the plan the sliders show and set the plan's figures,
/// which OK and the arrow bar write and cancel drops.
#[derive(Default)]
pub struct Figures {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The plan's figures as the sliders set them, each with its slider
    /// (the class's copy of the plan, written back on OK or a step).
    planned: Vec<(PlanSlider, i64)>,
}

/// A plan slider (§2.1): its id, the "Betrag" it rewrites, the plan's
/// field, whether that is of 64 bits, and how it runs.
#[derive(Clone, Copy)]
struct PlanSlider {
    id: u16,
    figure: u16,
    at: usize,
    wide: bool,
    scale: PlanScale,
}

const fn slider(id: u16, figure: u16, at: usize, most: i64) -> PlanSlider {
    PlanSlider { id, figure, at, wide: false, scale: PlanScale::Upto(most) }
}

const fn wide(id: u16, figure: u16, at: usize, most: i64) -> PlanSlider {
    PlanSlider { id, figure, at, wide: true, scale: PlanScale::Upto(most) }
}

const MIO: i64 = 1_000_000;
/// Prizes' international slider, shown for a club in Europe alone
/// (`FUN_0069a2e5`).
const INTERNATIONAL_SLIDER: u16 = 5717;

/// Each dialog's statics and what they show, and its sliders.
fn figures(id: u16) -> (&'static [(u16, Figure)], &'static [PlanSlider]) {
    use Figure::*;
    match id {
        TV => (
            &[(5706, Plan(0x18)), (5707, Booked(0x18)), (5156, Plan(0x1c)), (5710, Booked(0x1c))],
            const { &[slider(5708, 5706, 0x18, 100 * MIO), slider(5709, 5156, 0x1c, 100 * MIO)] },
        ),
        PRIZES => (
            &[
                (5711, Plan(0x20)),
                (5714, Nothing),
                (5712, Booked(0x20)),
                (5715, Plan(0x24)),
                (5718, Nothing),
                (5716, Booked(0x24)),
                (5719, Plan(0x28)),
                (5720, Booked(0x28)),
            ],
            const { &[
                slider(5713, 5711, 0x20, 10 * MIO),
                slider(INTERNATIONAL_SLIDER, 5715, 0x24, 20 * MIO),
                slider(5721, 5719, 0x28, 5 * MIO),
            ] },
        ),
        OTHER_INCOME => (
            &[
                (5722, Plan(0x2c)),
                (5723, Booked(0x2c)),
                (6177, Booked(0xa4)),
                (6178, Booked(0xec)),
                (6179, Booked(0x70)),
            ],
            const { &[slider(5724, 5722, 0x2c, 2 * MIO)] },
        ),
        TRANSFERS => (
            &[
                (5749, Plan(0x30)),
                (5750, Club64(0x470)),
                (5753, Club64(0x478)),
                (5755, ClubDifference(0x470, 0x478)),
                (5751, Club64(0x480)),
                (5754, Club64(0x488)),
                (5756, ClubDifference(0x480, 0x488)),
            ],
            const { &[PlanSlider { id: 5752, figure: 5749, at: 0x30, wide: false, scale: PlanScale::Transfers }] },
        ),
        STADIUM => (
            &[
                (5739, Plan64(0xb0)),
                (5740, Booked64(0xb0)),
                (5742, Plan64(0xc0)),
                (5744, Booked64(0xc0)),
                (5745, Plan(0xc8)),
                (5746, Booked(0xc8)),
                (5748, LastStadium),
            ],
            const { &[wide(5741, 5739, 0xb0, 100 * MIO), wide(5743, 5742, 0xc0, 100 * MIO), slider(5747, 5745, 0xc8, 5 * MIO)] },
        ),
        SHARES => (
            &[(5669, Plan(0xa8)), (5670, Booked(0xa8)), (5673, Plan(0xac)), (5675, Booked(0xac))],
            const { &[slider(5672, 5669, 0xa8, 100 * MIO), slider(5674, 5673, 0xac, 100 * MIO)] },
        ),
        _ => (&[], &[]),
    }
}

impl Screen for Figures {
    fn ids(&self) -> &[u16] {
        &FIGURE_DIALOGS
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (statics, sliders) = figures(view.id);
        let ids: Vec<u16> = sliders.iter().map(|s| s.id).collect();
        open_calculation(cx, view, &ids);
        self.plan = args == Args::Plan;
        self.planned.clear();
        let Some(team) = super::squad::own_team(cx) else { return };
        let plan = Accounts::plan(team);
        let booked = Accounts::booked(team);
        let last = super::finances::own_extra(game, cx).map(|(_, e)| Accounts::last_season_kept(e));
        let club64 = |c: usize| team.get::<i64>(c + CLUB_TO_TEAM);
        let money64 = |v: i64| super::finances::money64(game, v);
        for &(id, figure) in statics {
            let text = match figure {
                Figure::Plan(o) => money(game, plan.i32_(o).into()),
                Figure::Plan64(o) => money64(plan.i64_(o)),
                Figure::Booked(o) => money(game, booked.i32_(o).into()),
                Figure::Booked64(o) => money64(booked.i64_(o)),
                Figure::Club64(c) => money64(club64(c)),
                Figure::ClubDifference(a, b) => money64(club64(a).wrapping_sub(club64(b))),
                Figure::LastStadium => money64(last.as_ref().map_or(0, Accounts::stadium)),
                Figure::Nothing => money(game, 0),
            };
            set(view, dialog, id, text);
        }
        // For the plan each slider shows, from nought to its most, at its
        // figure's step (`FUN_007ad9f3`, `FUN_007ad818`); prizes'
        // international only for a club in Europe.
        if self.plan {
            let europe = a3_core::finances::in_europe(team);
            for &s in sliders {
                let v = if s.wide { plan.i64_(s.at) } else { i64::from(plan.i32_(s.at)) };
                self.planned.push((s, v));
                let Some(c) = control(dialog, s.id) else { continue };
                if s.id == INTERNATIONAL_SLIDER && !europe {
                    continue;
                }
                view.controls[c].hidden = false;
                if let Some(bar) = view.value_mut(c) {
                    bar.range = (0, s.scale.last());
                    bar.set(s.scale.position(v));
                }
            }
        }
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        // A slider moved: its figure at its step, its "Betrag" anew
        // (the handlers' `FUN_004ea44a` with 1).
        if let Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c) =
            target
            && let Some(k) = self.planned.iter().position(|(s, _)| control(cx.dialog, s.id) == Some(c))
        {
            let s = self.planned[k].0;
            let v = s.scale.value(view.value(c).map_or(0, |v| v.value));
            self.planned[k].1 = v;
            let text = if s.wide { super::finances::money64(cx.game, v) } else { money(cx.game, v) };
            set(view, cx.dialog, s.figure, text);
            return Outcome::Stay;
        }
        let Some((outcome, write)) = closing(cx, view, target) else { return Outcome::Stay };
        // OK and the arrow bar copy the plan back (`0x4e806a`, `0x4e8158`).
        if write && self.plan {
            let planned = self.planned.clone();
            if let Some(team) = own_team_mut(cx) {
                for (s, v) in planned {
                    let at = 0x120 + s.at + CLUB_TO_TEAM;
                    if s.wide {
                        team.put::<i64>(at, v);
                    } else {
                        team.put::<i32>(at, v as i32);
                    }
                }
            }
        }
        outcome
    }
}

/// The booked accounts (club +0x228) and the plan (club +0x120), by their
/// field, in the team record.
fn booked_at(o: usize) -> usize {
    0x228 + o + CLUB_TO_TEAM
}

fn plan_at(o: usize) -> usize {
    0x120 + o + CLUB_TO_TEAM
}

/// A spinner or slider of the plan's, hidden from the finances: shown,
/// over its range, at its figure's place.
fn plan_control(view: &mut View, dialog: &Dialog, id: u16, range: (i32, i32), at: i32) {
    let Some(c) = control(dialog, id) else { return };
    view.controls[c].hidden = false;
    if let Some(bar) = view.value_mut(c) {
        bar.range = range;
        bar.set(at);
    }
}

fn set_picture(view: &mut View, dialog: &Dialog, id: u16, graphic: u16) {
    if let Some(bitmap) = control(dialog, id).and_then(|c| view.bitmap_mut(c)) {
        bitmap.picture = Some(Picture::graphic(graphic));
    }
}

/// The staff's wages (dialog 447, §6): booked beside planned per post;
/// from the finances only the groundsman can be raised, by his spinner or
/// his picture; for the plan every post's spinner sets its wage, the
/// fitness coaches' two their count, the groundsman's his level.
#[derive(Default)]
pub struct Staff {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The groundsman's level and wage as changed (the plan's for the
    /// plan), the level he had (nought for the plan), the plan's level.
    level: u8,
    wage: i32,
    floor: u8,
    planned_level: u8,
    /// The plan's posts' wages and its fitness coaches, as the spinners
    /// set them (the class's copy of the plan).
    posts: [i32; STAFF_POSTS.len()],
    coaches: u8,
}

/// The posts: booked figure, planned figure, their field, the plan's
/// spinner and its most (`FUN_004e54ac`).
const STAFF_POSTS: [(u16, u16, usize, u16, i64); 7] = [
    (5676, 5677, 0x38, 5696, 10 * MIO),
    (5678, 5679, 0x3c, 5697, 3 * MIO),
    (5680, 5681, 0x40, 5698, MIO),
    (5686, 5687, 0x54, 5700, MIO),
    (5688, 5689, 0x44, 5701, 2 * MIO),
    (5694, 5695, 0x48, 5702, MIO),
    (5690, 5691, 0x4c, 5703, MIO),
];
/// The fitness coaches: their count's field, wage each, the most, the
/// figures and the two spinners, which do not follow each other.
const COACHES: usize = 0xd8;
const COACH_WAGE: i32 = 80_000;
const COACHES_MOST: i32 = 2;
const COACH_FIGURES: (u16, u16, u16) = (5682, 5683, 5684);
const COACH_SPINS: [u16; 2] = [5699, 5705];
/// The team record's count of fitness coaches, which the plan's OK sets
/// (`FUN_006994eb`, save 0x94).
const TEAM_COACHES: usize = 0xb4;
/// The groundsman: level and wage fields, the figures, his spinner and
/// picture, the wages and pictures by level.
const GROUNDSMAN: usize = 0xd9;
const GROUNDSMAN_WAGE: usize = 0x50;
const GROUNDSMAN_FIGURES: (u16, u16) = (5692, 5693);
const GROUNDSMAN_SPIN: u16 = 5704;
const GROUNDSMAN_PICTURE: u16 = 5685;
const GROUNDSMAN_WAGES: [i32; 3] = [12_000, 24_000, 72_000];
const GROUNDSMAN_PICTURES: [u16; 3] = [2940, 2941, 2942];
/// The plan's spinners, hidden from the finances.
const STAFF_SPINS: [u16; 9] = [5696, 5697, 5698, 5699, 5700, 5701, 5702, 5703, 5705];
/// The staff's sum the posts add up to (B+0x58), from the first post on.
const STAFF_SUM: usize = 0x58;
const STAFF_FIRST: usize = 0x34;

impl Screen for Staff {
    fn ids(&self) -> &[u16] {
        &[STAFF]
    }

    /// `FUN_004e54ac`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        open_calculation(cx, view, &STAFF_SPINS);
        self.plan = args == Args::Plan;
        let Some(team) = own_team(cx) else { return };
        let (plan, booked) = (Accounts::plan(team), Accounts::booked(team));
        for (k, (ist, kalk, o, spin, most)) in STAFF_POSTS.into_iter().enumerate() {
            self.posts[k] = plan.i32_(o);
            set(view, dialog, ist, money(game, booked.i32_(o).into()));
            set(view, dialog, kalk, money(game, self.posts[k].into()));
            if self.plan {
                let scale = PlanScale::Upto(most);
                plan_control(view, dialog, spin, (0, scale.last()), scale.position(self.posts[k].into()));
            }
        }
        self.coaches = plan.i32_(COACHES) as u8;
        let count = |a: &Accounts| i32::from(a.i32_(COACHES) as u8);
        set(view, dialog, COACH_FIGURES.0, money(game, (count(&booked) * COACH_WAGE).into()));
        set(view, dialog, COACH_FIGURES.1, money(game, (count(&plan) * COACH_WAGE).into()));
        set(view, dialog, COACH_FIGURES.2, count(&plan).to_string());
        if self.plan {
            for spin in COACH_SPINS {
                plan_control(view, dialog, spin, (0, COACHES_MOST), self.coaches.into());
            }
        }
        // From the finances the groundsman as booked, never below; for the
        // plan the plan's, from nought.
        let accounts = if self.plan { &plan } else { &booked };
        self.level = (accounts.i32_(GROUNDSMAN) as u8).min(2);
        self.floor = if self.plan { 0 } else { self.level };
        self.planned_level = (plan.i32_(GROUNDSMAN) as u8).min(2);
        self.wage = accounts.i32_(GROUNDSMAN_WAGE);
        set(view, dialog, GROUNDSMAN_FIGURES.0, money(game, booked.i32_(GROUNDSMAN_WAGE).into()));
        if let Some(spin) = control(dialog, GROUNDSMAN_SPIN).and_then(|c| view.value_mut(c)) {
            spin.range = (i32::from(self.floor), 2);
            spin.set(self.level.into());
        }
        if let Some(c) = control(dialog, GROUNDSMAN_PICTURE) {
            view.set_clickable(c, true);
        }
        self.show(cx, view);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some((outcome, write)) = closing(cx, view, target) {
            if write {
                if self.plan { self.write_plan(cx) } else { self.write(cx) }
            }
            return outcome;
        }
        let id = |c: usize| dialog.controls[c].id;
        let at = |view: &View, c: usize| view.value(c).map_or(0, |v| v.value);
        match target {
            // A post's spinner, for the plan: its wage at the step
            // (`FUN_004ea44a` with 1).
            Target::Spin { control: c, .. }
                if let Some(k) = STAFF_POSTS.iter().position(|p| Some(p.3) == id(c)) =>
            {
                let (_, kalk, _, _, most) = STAFF_POSTS[k];
                self.posts[k] = PlanScale::Upto(most).value(at(view, c)) as i32;
                set(view, dialog, kalk, money(cx.game, self.posts[k].into()));
            }
            // Either coaches' spinner sets their count (`0x4e609c`,
            // `0x4e6100`); the other stays where it was.
            Target::Spin { control: c, .. } if id(c).is_some_and(|i| COACH_SPINS.contains(&i)) => {
                self.coaches = at(view, c) as u8;
                set(view, dialog, COACH_FIGURES.2, self.coaches.to_string());
                let wages = i32::from(self.coaches) * COACH_WAGE;
                set(view, dialog, COACH_FIGURES.1, money(cx.game, wages.into()));
            }
            Target::Spin { control: c, .. } if id(c) == Some(GROUNDSMAN_SPIN) => {
                let v = at(view, c).max(self.floor.into()) as u8;
                self.level = v;
                self.wage = GROUNDSMAN_WAGES[usize::from(v)];
                self.show(cx, view);
            }
            // A click on him raises him, round to where he was; his wage
            // the plan's level's — from the finances the game's slip.
            Target::Control(c) if id(c) == Some(GROUNDSMAN_PICTURE) => {
                self.level = if self.level + 1 >= 3 { self.floor } else { self.level + 1 };
                if self.plan {
                    self.planned_level = self.level;
                }
                self.wage = GROUNDSMAN_WAGES[usize::from(self.planned_level)];
                if let Some(spin) = control(dialog, GROUNDSMAN_SPIN).and_then(|s| view.value_mut(s))
                {
                    spin.set(self.level.into());
                }
                self.show(cx, view);
            }
            _ => {}
        }
        Outcome::Stay
    }
}

impl Staff {
    fn show(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        set(view, dialog, GROUNDSMAN_FIGURES.1, money(cx.game, self.wage.into()));
        set_picture(view, dialog, GROUNDSMAN_PICTURE, GROUNDSMAN_PICTURES[usize::from(self.level)]);
    }

    /// OK and the arrow bar (`0x4e6638`): the groundsman's level and wage,
    /// the staff's sum anew (`FUN_00674568`).
    fn write(&self, cx: &mut Cx) {
        let (level, wage) = (self.level, self.wage);
        let Some(team) = own_team_mut(cx) else { return };
        team.put(booked_at(GROUNDSMAN), level);
        team.put(booked_at(GROUNDSMAN_WAGE), wage);
        let posts = (STAFF_FIRST..=0x54)
            .step_by(4)
            .fold(0i32, |s, o| s.wrapping_add(team.get::<i32>(booked_at(o))));
        let coaches = i32::from(team.get::<u8>(booked_at(COACHES))) * COACH_WAGE;
        team.put(booked_at(STAFF_SUM), posts.wrapping_add(coaches));
    }

    /// OK and the arrow bar for the plan (`0x4e6638`): the posts, the
    /// coaches and the groundsman into the plan, its staff's sum anew
    /// (`FUN_00674568` on the copy), the coaches' count into the team
    /// record (`FUN_006994eb`).
    fn write_plan(&self, cx: &mut Cx) {
        let (posts, coaches, level, wage) = (self.posts, self.coaches, self.level, self.wage);
        let Some(team) = own_team_mut(cx) else { return };
        for (k, (_, _, o, _, _)) in STAFF_POSTS.into_iter().enumerate() {
            team.put(plan_at(o), posts[k]);
        }
        team.put(plan_at(COACHES), coaches);
        team.put(plan_at(GROUNDSMAN), level);
        team.put(plan_at(GROUNDSMAN_WAGE), wage);
        let sum = (STAFF_FIRST..=0x54).step_by(4).fold(0i32, |s, o| s.wrapping_add(team.get::<i32>(plan_at(o))));
        team.put(plan_at(STAFF_SUM), sum.wrapping_add(i32::from(coaches) * COACH_WAGE));
        team.put(TEAM_COACHES, coaches);
    }
}

/// The players' costs (dialogs 454 and 453, §7): wages, fines, team
/// bonuses, pre-contracts and, for a club of its own, its support of its
/// amateurs and its youth, which the finances can raise; for the plan
/// every slider shows and sets its figure.
#[derive(Default)]
pub struct Players {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The supports as raised (the plan's for the plan), and the salary
    /// cap the plan takes.
    amateurs: i32,
    youth: i32,
    cap: Option<i32>,
    /// The plan's wages, fines and pre-contracts as the sliders set them,
    /// and the wages' slider's ends.
    wages: i32,
    fines: i32,
    pre_contracts: i32,
    wage_span: (i32, i32),
    /// The team bonuses and the plan's bonuses as the dialog found them:
    /// the team bonuses' calculation (118) writes into the club, which a
    /// cancel here takes back, as the original's copies drop it.
    bonuses: Option<(BonusSettings, i32)>,
}

const WAGES_FIGURES: (u16, u16) = (5729, 5731);
const FINES_FIGURES: (u16, u16) = (5726, 5728);
const BONUSES_FIGURES: (u16, u16) = (2941, 5725);
const PRE_CONTRACT_FIGURES: (u16, u16) = (5733, 5735);
const AMATEUR_FIGURES: (u16, u16) = (5736, 5738);
const YOUTH_FIGURES: (u16, u16) = (6180, 6181);
const AMATEUR_SLIDER: u16 = 5737;
const YOUTH_SLIDER: u16 = 6182;
const WAGES_SLIDER: u16 = 5730;
const FINES_SLIDER: u16 = 5727;
const PRE_CONTRACT_SLIDER: u16 = 5734;
const PLAYER_SLIDERS: [u16; 3] = [WAGES_SLIDER, FINES_SLIDER, PRE_CONTRACT_SLIDER];
/// The wages' slider runs over a hundred steps from three quarters of the
/// wage bill to five quarters, each in whole thousands
/// (`FUN_0067575a`, `DAT_00a3b3e4`).
const WAGE_STEPS: i32 = 100;
const WAGE_ROUND: i32 = 1000;
const FINES_MOST: i64 = 1_000_000;
/// The team bonuses' calculation (118, `0x4eeb34`, `0x4ed5a2`).
const DETAILS: u16 = 5732;
const PLANNED_WAGES: usize = 0x5c;
const FINES: usize = 0x64;
const TEAM_BONUSES: usize = 0x60;
const PRE_CONTRACTS: usize = 0x68;
const AMATEUR_SUPPORT: usize = 0x6c;
const YOUTH_SUPPORT: usize = 0x88;
const SUPPORT_MOST: i64 = 5_000_000;
/// A salary cap: the club's flag (team +0x12b bit 0x40) and its amount in
/// 100,000s (club +0x5da).
const CAP_FLAGS: usize = 0x12b;
const CAPPED: u8 = 0x40;
const CAP_AT: usize = 0x5da;
const CAP_UNIT: i32 = 100_000;

impl Screen for Players {
    fn ids(&self) -> &[u16] {
        &[PLAYERS, AMATEUR_PLAYERS]
    }

    /// `FUN_004ede84` (453: `FUN_004ece48`).
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        *self = Self { plan: args == Args::Plan, ..Self::default() };
        open_calculation(cx, view, &PLAYER_SLIDERS);
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let (plan, booked) = (Accounts::plan(team), Accounts::booked(team));
        self.bonuses = Some((BonusSettings::of(team), plan.i32_(TEAM_BONUSES)));
        let teams = i32::from(a3_core::tickets::league_teams(records, team));
        let mut bill = a3_core::finances::wage_bill(records, team, teams);
        let capped = team.get::<u8>(CAP_FLAGS) & CAPPED != 0;
        let cap =
            if capped { i32::from(team.get::<u16>(CAP_AT + CLUB_TO_TEAM)) * CAP_UNIT } else { 0 };
        let mut planned = plan.i32_(PLANNED_WAGES);
        if cap != 0 && cap < bill {
            bill = cap;
            planned = cap;
            self.cap = Some(cap);
        }
        let round = |v: i32| v / WAGE_ROUND * WAGE_ROUND;
        let lo = round(bill.wrapping_mul(3) / 4);
        let mut hi = round(bill.wrapping_mul(5) / 4);
        if cap != 0 && cap < hi {
            hi = cap;
        }
        self.wage_span = (lo, hi);
        self.wages = planned;
        self.fines = plan.i32_(FINES);
        self.pre_contracts = plan.i32_(PRE_CONTRACTS);
        let m = |v: i32| money(game, v.into());
        set(view, dialog, WAGES_FIGURES.0, m(planned));
        set(view, dialog, WAGES_FIGURES.1, m(bill));
        set(view, dialog, FINES_FIGURES.0, m(plan.i32_(FINES)));
        set(view, dialog, FINES_FIGURES.1, m(booked.i32_(FINES)));
        // For the plan the wages' slider at the plan's share of its span,
        // nought if the span is under a hundred; the fines' at its step.
        if self.plan {
            let span = hi.wrapping_sub(lo);
            let at = if span / WAGE_STEPS < 1 { 0 } else { planned.wrapping_sub(lo).wrapping_mul(WAGE_STEPS) / span };
            plan_control(view, dialog, WAGES_SLIDER, (0, WAGE_STEPS), at);
            let fines = PlanScale::Upto(FINES_MOST);
            plan_control(view, dialog, FINES_SLIDER, (0, fines.last()), fines.position(self.fines.into()));
        }
        set(
            view,
            dialog,
            BONUSES_FIGURES.0,
            m(a3_core::finances::planned_bonuses(records, team, teams)),
        );
        set(view, dialog, BONUSES_FIGURES.1, m(booked.i32_(TEAM_BONUSES)));
        if view.id == PLAYERS {
            set(view, dialog, PRE_CONTRACT_FIGURES.0, m(plan.i32_(PRE_CONTRACTS)));
            set(view, dialog, PRE_CONTRACT_FIGURES.1, m(booked.i32_(PRE_CONTRACTS)));
            // From the finances the supports as booked, only to be
            // raised; for the plan the plan's, from nought.
            let accounts = if self.plan { &plan } else { &booked };
            self.amateurs = accounts.i32_(AMATEUR_SUPPORT);
            self.youth = accounts.i32_(YOUTH_SUPPORT);
            let support = PlanScale::Upto(SUPPORT_MOST);
            for (slider, v) in [(AMATEUR_SLIDER, self.amateurs), (YOUTH_SLIDER, self.youth)] {
                if let Some(bar) = control(dialog, slider).and_then(|c| view.value_mut(c)) {
                    let at = support.position(v.into());
                    bar.range = (if self.plan { 0 } else { at }, support.last());
                    bar.set(at);
                }
            }
            if self.plan {
                let at = support.position(self.pre_contracts.into());
                plan_control(view, dialog, PRE_CONTRACT_SLIDER, (0, support.last()), at);
            }
            set(view, dialog, AMATEUR_FIGURES.1, m(booked.i32_(AMATEUR_SUPPORT)));
            set(view, dialog, YOUTH_FIGURES.1, m(booked.i32_(YOUTH_SUPPORT)));
            self.show(cx, view);
        }
        mark_inert(view, dialog, |t| !is_button(dialog, t, DETAILS));
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some((outcome, write)) = closing(cx, view, target) {
            // 453 writes for the plan alone, 454 either way (`FUN_004eec19`,
            // `0x4ed52f`).
            if write && self.plan {
                self.write_plan(cx, view.id);
            } else if write && view.id == PLAYERS {
                self.write(cx);
            } else if !write && let (Some((settings, planned)), Some(team)) = (self.bonuses, own_team_mut(cx)) {
                settings.put(team);
                team.put(plan_at(TEAM_BONUSES), planned);
            }
            return outcome;
        }
        if is_button(dialog, target, DETAILS) {
            let args = if self.plan { Args::Plan } else { Args::None };
            return Outcome::Popup(a3_core::cycle::Request::with(BONUS_CALC, args));
        }
        let id = |c: usize| dialog.controls[c].id;
        let (Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c)) =
            target
        else {
            return Outcome::Stay;
        };
        let p = view.value(c).map_or(0, |v| v.value);
        let support = PlanScale::Upto(SUPPORT_MOST);
        let m = |v: i32| money(cx.game, v.into());
        match id(c) {
            Some(AMATEUR_SLIDER) => self.amateurs = support.value(p) as i32,
            Some(YOUTH_SLIDER) => self.youth = support.value(p) as i32,
            // The wages by the slider's share of the span: 454 a hundredth
            // of it a step, 453 the share of it (`0x4eea4c`, `0x4ed3ef`).
            Some(WAGES_SLIDER) if self.plan => {
                let (lo, hi) = self.wage_span;
                let span = hi.wrapping_sub(lo);
                self.wages = if view.id == PLAYERS {
                    p.wrapping_mul(span / WAGE_STEPS).wrapping_add(lo)
                } else {
                    p.wrapping_mul(span) / WAGE_STEPS + lo
                };
                set(view, dialog, WAGES_FIGURES.0, m(self.wages));
            }
            Some(FINES_SLIDER) if self.plan => {
                self.fines = PlanScale::Upto(FINES_MOST).value(p) as i32;
                set(view, dialog, FINES_FIGURES.0, m(self.fines));
            }
            Some(PRE_CONTRACT_SLIDER) if self.plan => {
                self.pre_contracts = support.value(p) as i32;
                set(view, dialog, PRE_CONTRACT_FIGURES.0, m(self.pre_contracts));
            }
            _ => return Outcome::Stay,
        }
        self.show(cx, view);
        Outcome::Stay
    }

    fn answer(&mut self, cx: &mut Cx, view: &mut View, _: Reply) -> Outcome {
        self.show_bonuses(cx, view);
        Outcome::Stay
    }
}

impl Players {
    /// Back from the team bonuses: 2941 anew (`FUN_0061f64f`).
    fn show_bonuses(&self, cx: &Cx, view: &mut View) {
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let teams = i32::from(a3_core::tickets::league_teams(records, team));
        let v = a3_core::finances::planned_bonuses(records, team, teams);
        set(view, cx.dialog, BONUSES_FIGURES.0, money(cx.game, v.into()));
    }

    fn show(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        set(view, dialog, AMATEUR_FIGURES.0, money(cx.game, self.amateurs.into()));
        set(view, dialog, YOUTH_FIGURES.0, money(cx.game, self.youth.into()));
    }

    /// OK and the arrow bar (`FUN_004eec19`): the supports booked at once,
    /// a salary cap into the plan.
    fn write(&self, cx: &mut Cx) {
        let (amateurs, youth, cap) = (self.amateurs, self.youth, self.cap);
        let Some(team) = own_team_mut(cx) else { return };
        team.put(booked_at(AMATEUR_SUPPORT), amateurs);
        team.put(booked_at(YOUTH_SUPPORT), youth);
        if let Some(cap) = cap {
            team.put(plan_at(PLANNED_WAGES), cap);
        }
    }

    /// OK and the arrow bar for the plan: the class's copy of the plan
    /// back, its wages, fines and — 454's — pre-contracts and supports.
    fn write_plan(&self, cx: &mut Cx, dialog: u16) {
        let Some(team) = own_team_mut(cx) else { return };
        team.put(plan_at(PLANNED_WAGES), self.wages);
        team.put(plan_at(FINES), self.fines);
        if dialog == PLAYERS {
            team.put(plan_at(PRE_CONTRACTS), self.pre_contracts);
            team.put(plan_at(AMATEUR_SUPPORT), self.amateurs);
            team.put(plan_at(YOUTH_SUPPORT), self.youth);
        }
    }
}

/// The running costs (dialog 459, §8): the squad's insurance, extra
/// insurance, travel and the medical department; from the finances a
/// click insures a player or takes his extra insurance off at once, and
/// the medical budget can be raised; for the plan the three sliders set
/// the extra insurance, the travel and the medical department, the
/// picture the way of travel, and the all-round package can be taken.
#[derive(Default)]
pub struct Running {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The medical budget as raised (the plan's for the plan).
    medical: i32,
    /// The plan's extra insurance, travel, way of travel, package and
    /// compulsory insurance (the class's copy of the plan).
    extra: i32,
    travel: [i32; 2],
    mode: u8,
    package: u8,
    compulsory: i32,
    /// The package's price while its question is asked.
    asking: Option<i32>,
}

const INSURANCE_LIST: u16 = 2387;
const COMPULSORY: u16 = 2388;
const EXTRA_SUM: u16 = 2389;
const EXTRA_FIGURES: (u16, u16) = (5757, 5758);
const TRAVEL_FIGURES: (u16, u16) = (5760, 5762);
const MEDICAL_FIGURES: (u16, u16) = (5763, 5764);
const MEDICAL_SLIDER: u16 = 5765;
const MEDICAL_MOST: i64 = 2_000_000;
const EXTRA_SLIDER: u16 = 5759;
const TRAVEL_SLIDER: u16 = 5761;
const RUNNING_SLIDERS: [u16; 2] = [EXTRA_SLIDER, TRAVEL_SLIDER];
const EXTRA_MOST: i64 = 10_000_000;
const TRAVEL_MOST: i64 = 5_000_000;
const TRAVEL_PICTURE: u16 = 5685;
const TRAVEL_PICTURES: [u16; 3] = [2943, 2944, 2945];
const PACKAGE: u16 = 5766;
const EXTRA: usize = 0x78;
const TRAVEL: [usize; 2] = [0x7c, 0x80];
/// The medical department's budget (B+0x84, club +0x2ac).
const MEDICAL_BUDGET: usize = 0x84;
const TRAVEL_MODE: usize = 0xda;
const PACKAGE_TAKEN: usize = 0xdb;
/// The package as taken (`0x4f30b0`), and its question: "Sind Sie
/// sicher, … Die Kosten pro Saison belaufen sich auf %s."
const PACKAGE_TAKES: u8 = 3;
const PACKAGE_QUESTION: u16 = 4622;
/// The plan's compulsory insurance, which the package's price joins.
const PLAN_COMPULSORY: usize = 0x74;
/// R+0x1f4: a player's extra insurance a year, in thousands.
const EXTRA_INSURANCE: usize = 0x1f4;
/// The risk icon, drawn on its dark square; the knocks that make a
/// player a risk (R+0x218 & 0xc).
const RISK_ICON: u16 = 1275;
const RISKY: u16 = 0xc;
const NOT_INSURED: u16 = 3127;
/// The compulsory insurance of a player: 120 for each thousand of salary,
/// in hundreds.
const INSURANCE_RATE: i64 = 120;

impl Screen for Running {
    fn ids(&self) -> &[u16] {
        &[RUNNING]
    }

    /// `FUN_004f2119`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        open_calculation(cx, view, &RUNNING_SLIDERS);
        self.plan = args == Args::Plan;
        self.asking = None;
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let (plan, booked) = (Accounts::plan(team), Accounts::booked(team));
        let m = |v: i32| money(game, v.into());
        set(view, dialog, COMPULSORY, m(a3_core::finances::compulsory_insurance(records, team)));
        self.extra = plan.i32_(EXTRA);
        set(view, dialog, EXTRA_FIGURES.0, m(self.extra));
        set(view, dialog, EXTRA_FIGURES.1, m(booked.i32_(EXTRA)));
        let travel = |a: &Accounts| a.i32_(TRAVEL[0]).wrapping_add(a.i32_(TRAVEL[1]));
        self.travel = TRAVEL.map(|o| plan.i32_(o));
        set(view, dialog, TRAVEL_FIGURES.0, m(travel(&plan)));
        set(view, dialog, TRAVEL_FIGURES.1, m(travel(&booked)));
        // From the finances the medical budget as booked, only to be
        // raised; for the plan the plan's, from nought.
        self.medical = if self.plan { plan.i32_(MEDICAL_BUDGET) } else { booked.i32_(MEDICAL_BUDGET) };
        set(view, dialog, MEDICAL_FIGURES.1, m(booked.i32_(MEDICAL_BUDGET)));
        let medical = PlanScale::Upto(MEDICAL_MOST);
        if let Some(bar) = control(dialog, MEDICAL_SLIDER).and_then(|c| view.value_mut(c)) {
            let at = medical.position(self.medical.into());
            bar.range = (if self.plan { 0 } else { at }, medical.last());
            bar.set(at);
        }
        set(view, dialog, MEDICAL_FIGURES.0, m(self.medical));
        if self.plan {
            let (extra, travel) = (PlanScale::Upto(EXTRA_MOST), PlanScale::Upto(TRAVEL_MOST));
            plan_control(view, dialog, EXTRA_SLIDER, (0, extra.last()), extra.position(self.extra.into()));
            let sum = self.travel[0].wrapping_add(self.travel[1]);
            plan_control(view, dialog, TRAVEL_SLIDER, (0, travel.last()), travel.position(sum.into()));
        }
        self.mode = (plan.i32_(TRAVEL_MODE) as u8).min(2);
        self.package = plan.i32_(PACKAGE_TAKEN) as u8;
        self.compulsory = plan.i32_(PLAN_COMPULSORY);
        set_picture(view, dialog, TRAVEL_PICTURE, TRAVEL_PICTURES[usize::from(self.mode)]);
        if self.plan
            && let Some(c) = control(dialog, TRAVEL_PICTURE)
        {
            view.set_clickable(c, true);
        }
        // The package chosen once taken, and then shut for the plan.
        if let Some(c) = control(dialog, PACKAGE) {
            let taken = self.package != 0;
            view.set_chosen(c, if taken { 0 } else { crate::controls::options::NONE });
            if let Some(options) = view.options_mut(c).filter(|_| self.plan) {
                options.dimmed = vec![taken];
            }
        }
        fill_insurance(cx, view);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some((outcome, write)) = closing(cx, view, target) {
            if write {
                self.write(cx);
            }
            return outcome;
        }
        let id = |c: usize| dialog.controls[c].id;
        let m = |v: i32| money(cx.game, v.into());
        match target {
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. }
                if id(c) == Some(MEDICAL_SLIDER) =>
            {
                self.medical = PlanScale::Upto(MEDICAL_MOST).value(view.value(c).map_or(0, |v| v.value)) as i32;
                set(view, dialog, MEDICAL_FIGURES.0, m(self.medical));
            }
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. }
                if self.plan && id(c) == Some(EXTRA_SLIDER) =>
            {
                self.extra = PlanScale::Upto(EXTRA_MOST).value(view.value(c).map_or(0, |v| v.value)) as i32;
                set(view, dialog, EXTRA_FIGURES.0, m(self.extra));
            }
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. }
                if self.plan && id(c) == Some(TRAVEL_SLIDER) =>
            {
                // Half of it to the away matches, the rest to the camps.
                let v = PlanScale::Upto(TRAVEL_MOST).value(view.value(c).map_or(0, |v| v.value)) as i32;
                self.travel = [v - v / 2, v / 2];
                set(view, dialog, TRAVEL_FIGURES.0, m(v));
            }
            // The way of travel, round the three (`0x4f3052`).
            Target::Control(c) if self.plan && id(c) == Some(TRAVEL_PICTURE) => {
                self.mode = (self.mode + 1) % 3;
                set_picture(view, dialog, TRAVEL_PICTURE, TRAVEL_PICTURES[usize::from(self.mode)]);
            }
            // For the plan the package is offered at its price
            // (`0x4f30b0`); from the finances it stays as it was.
            Target::Option { control: c, .. } if id(c) == Some(PACKAGE) => {
                if self.plan && self.package == 0 {
                    let (Some(records), Some(team)) = (cx.state.records.as_ref(), own_team(cx)) else {
                        return Outcome::Stay;
                    };
                    let price = a3_core::finances::full_insurance(records, team);
                    self.asking = Some(price);
                    let args = Args::TextForMoney(PACKAGE_QUESTION, price.into());
                    return Outcome::Popup(a3_core::cycle::Request::with(a3_core::cycle::dialogs::QUESTION, args));
                }
                view.set_chosen(c, if self.package != 0 { 0 } else { crate::controls::options::NONE });
            }
            // A click insures him or takes his extra insurance off, at once
            // and for good (`0x4f2a12`), unless the package is taken; the
            // injured are refused.
            Target::Row { control: c, row } if id(c) == Some(INSURANCE_LIST) => {
                let Some(player) = view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied())
                else {
                    return Outcome::Stay;
                };
                if self.package != 0 {
                    return Outcome::Stay;
                }
                let injured = own_club(cx).is_some_and(|club| {
                    club.status.iter().any(|s| usize::from(s.id) == player && s.injured > 0)
                });
                if injured {
                    return Outcome::Popup(a3_core::cycle::Request::with(
                        a3_core::cycle::dialogs::NOTICE,
                        Args::Text(NOT_INSURED),
                    ));
                }
                if let Some(r) = cx.state.records.as_mut().and_then(|r| r.players.get_mut(player)) {
                    let premium = if r.get::<i16>(EXTRA_INSURANCE) == 0 {
                        a3_core::finances::insurance_premium(r.salary(), r.knocks())
                    } else {
                        0
                    };
                    r.put(EXTRA_INSURANCE, premium);
                }
                fill_insurance(cx, view);
            }
            _ => {}
        }
        Outcome::Stay
    }

    /// The package's question answered: a yes insures every player
    /// without an extra insurance at once (`FUN_004f1d72`), takes the
    /// package into the plan with its price beside the compulsory
    /// insurance (`FUN_0061fa79`) and shuts it; a no leaves it unchosen.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        let Some(price) = self.asking.take() else { return Outcome::Stay };
        let Some(c) = control(cx.dialog, PACKAGE) else { return Outcome::Stay };
        if reply != Reply::Ok {
            view.set_chosen(c, crate::controls::options::NONE);
            return Outcome::Stay;
        }
        let Some(players) = own_team(cx).map(a3_core::records::Team::players) else { return Outcome::Stay };
        let Some(records) = cx.state.records.as_mut() else { return Outcome::Stay };
        a3_core::finances::insure_squad(records, &players);
        let compulsory = own_team(cx).zip(cx.state.records.as_ref()).map_or(0, |(team, records)| {
            a3_core::finances::compulsory_insurance(records, team)
        });
        self.package = PACKAGE_TAKES;
        self.compulsory = compulsory.wrapping_add(price);
        view.set_chosen(c, 0);
        if let Some(options) = view.options_mut(c) {
            options.dimmed = vec![true];
        }
        fill_insurance(cx, view);
        Outcome::Stay
    }
}

impl Running {
    /// OK and the arrow bar (`FUN_004f2c4d`): the class's copies back,
    /// in both modes — from the finances the raised medical budget
    /// booked, for the plan its figures.
    fn write(&self, cx: &mut Cx) {
        let plan = self.plan;
        let Some(team) = own_team_mut(cx) else { return };
        if !plan {
            team.put(booked_at(MEDICAL_BUDGET), self.medical);
            return;
        }
        team.put(plan_at(EXTRA), self.extra);
        for (o, v) in TRAVEL.into_iter().zip(self.travel) {
            team.put(plan_at(o), v);
        }
        team.put(plan_at(MEDICAL_BUDGET), self.medical);
        team.put(plan_at(TRAVEL_MODE), self.mode);
        team.put(plan_at(PACKAGE_TAKEN), self.package);
        team.put(plan_at(PLAN_COMPULSORY), self.compulsory);
    }
}

/// The manager's club's state.
fn own_club<'a>(cx: &'a Cx) -> Option<&'a a3_core::season::ClubState> {
    let season = cx.state.season.as_ref()?;
    season.clubs.get(&season.manager()?.club?)
}

/// The insurance list (`FUN_004f28d5`): the fit players, then the
/// injured, in the squad's order; their compulsory and extra insurance;
/// the risk icon; the extra insurance's sum.
fn fill_insurance(cx: &Cx, view: &mut View) {
    let (game, dialog) = (cx.game, cx.dialog);
    let (Some(records), Some(club), Some(season)) =
        (cx.state.records.as_ref(), own_club(cx), cx.state.season.as_ref())
    else {
        return;
    };
    let Some(c) = control(dialog, INSURANCE_LIST) else { return };
    let slots = crate::controls::list::icon_slots(&dialog.controls[c]);
    let (fit, injured): (Vec<_>, Vec<_>) =
        club.players.iter().zip(&club.status).partition(|(_, s)| s.injured == 0);
    let (mut rows, mut icons, mut keys) = (Vec::new(), Vec::new(), Vec::new());
    let mut extra_sum = 0i64;
    for (player, status) in fit.into_iter().chain(injured) {
        let Some(r) = records.player(status.id) else { continue };
        let extra = i64::from(r.get::<i16>(EXTRA_INSURANCE)) * 1000;
        extra_sum += extra;
        let strength = if matches!(r.picks() >> 6, 1 | 3) {
            "?".to_owned()
        } else {
            player.strength.to_string()
        };
        let compulsory = i64::from(r.salary()) * INSURANCE_RATE / 100 * 100;
        rows.push(
            [
                super::duties::short_name(cx, player, status.id),
                super::hub::abbreviation(game, player.positions[0]),
                strength,
                player.age(season.date()).to_string(),
                money(game, compulsory),
                if extra != 0 { money(game, extra) } else { " ".to_owned() },
            ]
            .join("\t"),
        );
        let risky = r.knocks() & RISKY != 0;
        icons.push(if risky {
            slots.first().map(|&x| vec![(x, RISK_ICON)]).unwrap_or_default()
        } else {
            Vec::new()
        });
        keys.push(usize::from(status.id));
    }
    if let Some(list) = view.list_mut(c) {
        list.inks = vec![Some([0, 0, 0]); rows.len()];
        list.rows = rows;
        list.row_icons = icons;
        list.keys = keys;
        list.selected = None;
    }
    set(view, dialog, EXTRA_SUM, money(game, extra_sum));
}

/// Other costs (dialog 122, §9): lawyers, the statistics and computer
/// departments, administration and special expenses; from the finances a
/// better lawyer or a bigger department can be taken, its yearly price
/// booked at once; for the plan any can, and the spinners set the
/// hearings expected, the administration and the special expenses.
#[derive(Default)]
pub struct OtherCosts {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    lawyer: u8,
    statistics: u8,
    computers: u8,
    hearings: (u16, u16),
    /// The administration and the special expenses as the spinners set
    /// them (+0x3d50, +0x3d54).
    administration: i32,
    special: i32,
}

pub(crate) const LAWYERS: [u16; 5] = [2314, 2315, 2316, 2317, 2318];
const STATISTICS: [u16; 4] = [2319, 2320, 2321, 6217];
const COMPUTER_OPTIONS: [u16; 2] = [2322, 2323];
const HEARINGS_FIGURES: (u16, u16) = (2297, 2299);
const LAWYER_COSTS: u16 = 2301;
const STATISTICS_COSTS: u16 = 2303;
const COMPUTER_COSTS: u16 = 2305;
const ADMINISTRATION: u16 = 2307;
const SPECIAL: u16 = 2309;
const INTEREST: u16 = 6191;
const TAXES: u16 = 6192;
const RED_SPIN: u16 = 2310;
const OTHER_SPIN: u16 = 2311;
const ADMINISTRATION_SPIN: u16 = 2312;
const SPECIAL_SPIN: u16 = 2313;
const OTHER_SPINS: [u16; 4] = [RED_SPIN, OTHER_SPIN, ADMINISTRATION_SPIN, SPECIAL_SPIN];
/// The hearings' spinners run to ten, the administration's to a hundred
/// steps of 20.000, the special expenses' to ten of 100.000.
const HEARINGS_MOST: i32 = 10;
const ADMINISTRATION_STEPS: (i32, i32) = (100, 20_000);
const SPECIAL_STEPS: i32 = 10;
/// The lawyers' tariffs a hearing, in thousands: for a red card, for
/// anything else (0x89e45c); the departments' yearly prices (0x89e450,
/// 0x89e458).
pub(crate) const TARIFFS: [(i32, i32); 5] = [(10, 30), (15, 50), (20, 80), (30, 120), (50, 200)];
const STATISTICS_PRICES: [i32; 4] = [0, 20_000, 200_000, 1_000_000];
const COMPUTER_PRICES: [i32; 2] = [0, 200_000];
/// The levels (club +0x5e0…), the plan's departments (P+0x94), its
/// administration and special expenses, the booked departments
/// (B+0x94), interest and taxes.
pub(crate) const LAWYER_AT: usize = 0x5e0;
const STATISTICS_AT: usize = 0x5e1;
const COMPUTERS_AT: usize = 0x5e2;
const PLAN_DEPARTMENTS: usize = 0x94;
const PLAN_LAWYERS: usize = 0x8c;
const PLAN_ADMINISTRATION: usize = 0x90;
const PLAN_SPECIAL: usize = 0x98;
const SPECIAL_UNIT: i32 = 100_000;
const BOOKED_DEPARTMENTS: usize = 0x94;
const BOOKED_INTEREST: usize = 0xa0;
const BOOKED_TAXES: usize = 0xe8;
/// The manager record's estimated hearings: red cards, others.
pub(crate) const HEARINGS_AT: (usize, usize) = (0x1f68, 0x1f6a);
const LOWER: &str = "---";

impl Screen for OtherCosts {
    fn ids(&self) -> &[u16] {
        &[OTHER_COSTS]
    }

    /// `FUN_004ebab8`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        open_calculation(cx, view, &OTHER_SPINS);
        self.plan = args == Args::Plan;
        // This one's caption has the date, as the finances'.
        if let Some(season) = cx.state.season.as_ref() {
            set(
                view,
                dialog,
                CAPTION_ID,
                super::hub::manager_title_of(game, season, &dialog.title),
            );
        }
        let Some(team) = own_team(cx) else { return };
        let level = |c: usize, most: usize| {
            (team.get::<i8>(c + CLUB_TO_TEAM).max(0) as usize).min(most) as u8
        };
        self.lawyer = level(LAWYER_AT, LAWYERS.len() - 1);
        self.statistics = level(STATISTICS_AT, STATISTICS.len() - 1);
        self.computers = level(COMPUTERS_AT, COMPUTER_OPTIONS.len() - 1);
        self.hearings = own_manager(cx)
            .map_or((0, 0), |m| (m.get::<u16>(HEARINGS_AT.0), m.get::<u16>(HEARINGS_AT.1)));
        let (plan, booked) = (Accounts::plan(team), Accounts::booked(team));
        let m = |v: i32| money(game, v.into());
        self.administration = plan.i32_(PLAN_ADMINISTRATION);
        self.special = plan.i32_(PLAN_SPECIAL) / SPECIAL_UNIT * SPECIAL_UNIT;
        set(view, dialog, ADMINISTRATION, m(self.administration));
        set(view, dialog, SPECIAL, m(self.special));
        set(view, dialog, INTEREST, m(booked.i32_(BOOKED_INTEREST)));
        set(view, dialog, TAXES, m(booked.i32_(BOOKED_TAXES)));
        set(view, dialog, HEARINGS_FIGURES.0, self.hearings.0.to_string());
        set(view, dialog, HEARINGS_FIGURES.1, self.hearings.1.to_string());
        // For the plan the spinners show and every choice is open; from
        // the finances the choices below the club's own are out of reach.
        if self.plan {
            let spins = [
                (RED_SPIN, HEARINGS_MOST, i32::from(self.hearings.0)),
                (OTHER_SPIN, HEARINGS_MOST, i32::from(self.hearings.1)),
                (ADMINISTRATION_SPIN, ADMINISTRATION_STEPS.0, self.administration / ADMINISTRATION_STEPS.1),
                (SPECIAL_SPIN, SPECIAL_STEPS, self.special / SPECIAL_UNIT),
            ];
            for (id, most, at) in spins {
                plan_control(view, dialog, id, (0, most), at);
            }
        }
        for (ids, level) in [
            (&LAWYERS[..], self.lawyer),
            (&STATISTICS[..], self.statistics),
            (&COMPUTER_OPTIONS[..], self.computers),
        ] {
            let below = if self.plan { 0 } else { usize::from(level) };
            for &id in &ids[..below] {
                if let Some(options) = control(dialog, id).and_then(|c| view.options_mut(c)) {
                    options.off = vec![true];
                    if let Some(label) = options.labels.first_mut() {
                        *label = LOWER.to_owned();
                    }
                }
            }
        }
        self.show(cx, view);
        self.departments(cx);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some((outcome, write)) = closing(cx, view, target) {
            if write {
                if self.plan { self.write_plan(cx) } else { self.write(cx) }
                self.write_hearings(cx);
            }
            return outcome;
        }
        // The plan's spinners (`0x4ec6bb`…): the hearings with the
        // lawyers' costs, the administration, the special expenses.
        if let Target::Spin { control: c, .. } = target {
            let at = view.value(c).map_or(0, |v| v.value);
            let m = |v: i32| money(cx.game, v.into());
            match dialog.controls[c].id {
                Some(RED_SPIN) => {
                    self.hearings.0 = at as u16;
                    set(view, dialog, HEARINGS_FIGURES.0, at.to_string());
                }
                Some(OTHER_SPIN) => {
                    self.hearings.1 = at as u16;
                    set(view, dialog, HEARINGS_FIGURES.1, at.to_string());
                }
                Some(ADMINISTRATION_SPIN) => {
                    self.administration = at * ADMINISTRATION_STEPS.1;
                    set(view, dialog, ADMINISTRATION, m(self.administration));
                }
                Some(SPECIAL_SPIN) => {
                    self.special = at * SPECIAL_UNIT;
                    set(view, dialog, SPECIAL, m(self.special));
                }
                _ => {}
            }
            self.show(cx, view);
            return Outcome::Stay;
        }
        let Target::Option { control: c, .. } = target else { return Outcome::Stay };
        let Some(id) = dialog.controls[c].id else { return Outcome::Stay };
        if let Some(k) = LAWYERS.iter().position(|&i| i == id) {
            self.lawyer = k as u8;
        } else if let Some(k) = STATISTICS.iter().position(|&i| i == id) {
            self.statistics = k as u8;
            self.departments(cx);
        } else if let Some(k) = COMPUTER_OPTIONS.iter().position(|&i| i == id) {
            self.computers = k as u8;
            self.departments(cx);
        }
        self.show(cx, view);
        Outcome::Stay
    }
}

impl OtherCosts {
    fn statistics_price(&self) -> i32 {
        STATISTICS_PRICES[usize::from(self.statistics)]
    }

    fn computers_price(&self) -> i32 {
        COMPUTER_PRICES[usize::from(self.computers)]
    }

    /// The lawyer's tariffs for the hearings expected
    /// (`FUN_006231e0`).
    fn lawyers(&self) -> i32 {
        let (red, other) = TARIFFS[usize::from(self.lawyer)];
        (i32::from(self.hearings.0) * red + i32::from(self.hearings.1) * other) * 1000
    }

    /// Each group's choice lit, the costs (`FUN_004ec755`, `…9cb`, `…8d2`).
    fn show(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        for (ids, level) in [
            (&LAWYERS[..], self.lawyer),
            (&STATISTICS[..], self.statistics),
            (&COMPUTER_OPTIONS[..], self.computers),
        ] {
            for (k, &id) in ids.iter().enumerate() {
                if let Some(c) = control(dialog, id) {
                    let chosen =
                        if k == usize::from(level) { 0 } else { crate::controls::options::NONE };
                    view.set_chosen(c, chosen);
                }
            }
        }
        set(view, dialog, LAWYER_COSTS, money(game, self.lawyers().into()));
        set(view, dialog, STATISTICS_COSTS, money(game, self.statistics_price().into()));
        set(view, dialog, COMPUTER_COSTS, money(game, self.computers_price().into()));
    }

    /// The plan's departments, written at once: at the opening and at
    /// every department's choice.
    fn departments(&self, cx: &mut Cx) {
        let sum = self.statistics_price() + self.computers_price();
        if let Some(team) = own_team_mut(cx) {
            team.put(0x120 + PLAN_DEPARTMENTS + CLUB_TO_TEAM, sum);
        }
    }

    /// OK and the arrow bar in view mode (`FUN_004ec312`): the lawyer, and
    /// a bigger department booked at its yearly price.
    fn write(&self, cx: &mut Cx) {
        let (lawyer, statistics, computers) = (self.lawyer, self.statistics, self.computers);
        let (s, c) = (self.statistics_price(), self.computers_price());
        let Some(team) = own_team_mut(cx) else { return };
        team.put(LAWYER_AT + CLUB_TO_TEAM, lawyer);
        let mut booked = team.get::<i32>(booked_at(BOOKED_DEPARTMENTS));
        if statistics > team.get::<u8>(STATISTICS_AT + CLUB_TO_TEAM) {
            team.put(STATISTICS_AT + CLUB_TO_TEAM, statistics);
            booked = booked.wrapping_add(s);
        }
        if computers > team.get::<u8>(COMPUTERS_AT + CLUB_TO_TEAM) {
            team.put(COMPUTERS_AT + CLUB_TO_TEAM, computers);
            booked = booked.wrapping_add(c);
        }
        team.put(booked_at(BOOKED_DEPARTMENTS), booked);
    }

    /// OK and the arrow bar for the plan (`FUN_004ec312`): the three
    /// levels, up or down, and the plan's lawyers, administration,
    /// special expenses and departments.
    fn write_plan(&self, cx: &mut Cx) {
        let (lawyers, departments) = (self.lawyers(), self.statistics_price() + self.computers_price());
        let Some(team) = own_team_mut(cx) else { return };
        team.put(STATISTICS_AT + CLUB_TO_TEAM, self.statistics);
        team.put(COMPUTERS_AT + CLUB_TO_TEAM, self.computers);
        team.put(LAWYER_AT + CLUB_TO_TEAM, self.lawyer);
        team.put(plan_at(PLAN_LAWYERS), lawyers);
        team.put(plan_at(PLAN_ADMINISTRATION), self.administration);
        team.put(plan_at(PLAN_SPECIAL), self.special);
        team.put(plan_at(PLAN_DEPARTMENTS), departments);
    }

    /// Unless cancelled, the hearings expected go back to the manager
    /// (the carousel, `0x4a47c2`).
    fn write_hearings(&self, cx: &mut Cx) {
        let hearings = self.hearings;
        let Some(manager) = own_manager_mut(cx) else { return };
        manager.put(HEARINGS_AT.0, hearings.0);
        manager.put(HEARINGS_AT.1, hearings.1);
    }
}

/// The manager's record.
pub(crate) fn own_manager<'a>(cx: &'a Cx) -> Option<&'a a3_core::records::Manager> {
    let current = cx.state.season.as_ref()?.current;
    let records = cx.state.records.as_ref()?;
    records.managers.get(records.human_slot(current)?)
}

fn own_manager_mut<'a>(cx: &'a mut Cx) -> Option<&'a mut a3_core::records::Manager> {
    let current = cx.state.season.as_ref()?.current;
    let records = cx.state.records.as_mut()?;
    let slot = records.human_slot(current)?;
    records.managers.get_mut(slot)
}

/// A club field past the team record's end, in the club's extra data.
const CLUB_TO_EXTRA: usize = 0x148;

/// Whether a target is the button with `id`.
fn is_button(dialog: &Dialog, target: Target, id: u16) -> bool {
    matches!(target, Target::Button(c) if dialog.controls[c].id == Some(id))
}

/// A push button that cannot be pressed: "---", disabled.
fn lower_button(view: &mut View, dialog: &Dialog, id: u16) {
    if let Some(b) = control(dialog, id).and_then(|c| view.controls[c].state.as_button_mut()) {
        b.disabled = true;
        b.text = Some(LOWER.to_owned());
    }
}

/// A term in years: "ein Jahr" … "zehn Jahre", else "%d Jahre"
/// (`FUN_00730bdc`).
fn years_text(cx: &Cx, years: u8) -> String {
    match years {
        1..=10 => cx.game.text(YEARS + u16::from(years) - 1).to_owned(),
        _ => super::finances::printf(cx.game.text(MANY_YEARS), &[&years]),
    }
}

const YEARS: u16 = 1081;
const MANY_YEARS: u16 = 1587;

/// The ticket office (dialog 137, §3.1): this season's gates by
/// competition, the season tickets, the league's prices, which the
/// spinners change at once and for good, and the advance sales of the home
/// matches ahead.
#[derive(Default)]
pub struct Tickets;

const TICKETS: u16 = 137;
const GATES_HEADING: u16 = 2439;
const AVERAGE_GATE: u16 = 3668;
const PRICE_FIGURES: [u16; 4] = [2402, 2403, 5790, 5793];
const PRICE_SPINS: [u16; 4] = [2423, 2424, 5791, 5794];
/// The league's prices of standing, the seats behind the goal and along
/// the side, the boxes: the first of five each; the cups' side and
/// standing prices the second.
const LEAGUE_PRICES: [usize; 4] = [0x49c, 0x4a6, 0x4b0, 0x4ba];
const CUP_PRICES: (usize, usize) = (0x4b2, 0x49e);
/// The gates booked by competition: league, Europe, cup, friendlies.
const GATE_FIGURES: [(u16, usize); 4] = [(2440, 0x8), (2441, 0x10), (2446, 0xc), (2442, 0x14)];
const SEASON_TICKETS_FIGURE: u16 = 2444;
const SEASON_TICKETS: usize = 0x498;
const SALES_HEADING: u16 = 2445;
const SALES_AVERAGE: u16 = 3312;
const SALES_LIST: u16 = 2437;
const MATCH_DATE: u16 = 1777;
const LEAGUE_MATCH: u16 = 1692;
const CUP_MATCH: u16 = 1694;
/// The marks' texts: normal, +50%, +25%, halved (0x883f2c).
const MARK_TEXTS: [u16; 4] = [1005, 1003, 1002, 1004];

/// A row of the advance sales: the day, the kind, the opponent, the
/// tickets sold, the league's mark or the cup's prices.
struct SaleRow {
    day: i16,
    kind: u16,
    opponent: (u8, i16),
    sold: i32,
    mark: Option<usize>,
    prices: (i16, i16),
}

impl Screen for Tickets {
    fn ids(&self) -> &[u16] {
        &[TICKETS]
    }

    /// `0x4f7432`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        carousel(view, dialog);
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let booked = Accounts::booked(team);
        for (id, o) in GATE_FIGURES {
            set(view, dialog, id, money(game, booked.i32_(o).into()));
        }
        let season_tickets = team.get::<i32>(SEASON_TICKETS + CLUB_TO_TEAM);
        set(view, dialog, SEASON_TICKETS_FIGURE, super::finances::count(season_tickets));
        let games = team.home_games();
        if games > 0
            && let Some(c) = control(dialog, GATES_HEADING)
        {
            let sum =
                team.gates().iter().take(usize::from(games)).fold(0i32, |s, &g| s.wrapping_add(g));
            let text = super::finances::printf(
                game.text(AVERAGE_GATE),
                &[&dialog.controls[c].text, &(sum / i32::from(games))],
            );
            view.set_text(c, text);
        }
        for (k, (&figure, &spin)) in PRICE_FIGURES.iter().zip(&PRICE_SPINS).enumerate() {
            let price = team.get::<i16>(LEAGUE_PRICES[k] + CLUB_TO_TEAM);
            let table = a3_core::tickets::price_table(k);
            if let Some(value) = control(dialog, spin).and_then(|c| view.value_mut(c)) {
                value.range = (0, table.len() as i32 - 1);
                value.set(a3_core::tickets::price_step(&table, price) as i32);
            }
            set(view, dialog, figure, money(game, price.into()));
        }
        super::seasonal_buttons(cx, view);
        let (rows, average) = sales(cx, records, team);
        if let Some(average) = average {
            set(
                view,
                dialog,
                SALES_HEADING,
                super::finances::printf(game.text(SALES_AVERAGE), &[&average.to_string()]),
            );
        }
        let texts = rows
            .iter()
            .map(|r| {
                let date =
                    records.globals.date_of(r.day).map_or_else(String::new, |d| match_date(cx, d));
                let price = match r.mark {
                    Some(m) => game.text(MARK_TEXTS[m]).to_owned(),
                    None => format!("{}/{}", r.prices.0, money(game, r.prices.1.into())),
                };
                [
                    date,
                    game.text(r.kind).to_owned(),
                    game.club_name(Some(records), r.opponent.0, r.opponent.1),
                    super::finances::count(r.sold),
                    price,
                ]
                .join("\t")
            })
            .collect::<Vec<_>>();
        if let Some(list) = control(dialog, SALES_LIST).and_then(|c| view.list_mut(c)) {
            list.inks = vec![None; texts.len()];
            list.rows = texts;
            list.selected = None;
        }
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some(outcome) = carousel_input(cx, view, target) {
            return outcome;
        }
        // A price written at once into the club (`0x4f8798`).
        let Target::Spin { control: c, .. } = target else { return Outcome::Stay };
        let Some(k) = PRICE_SPINS.iter().position(|&id| dialog.controls[c].id == Some(id)) else {
            return Outcome::Stay;
        };
        let table = a3_core::tickets::price_table(k);
        let at = view.value(c).map_or(0, |v| v.value) as usize;
        let price = table[at.min(table.len() - 1)];
        if let Some(team) = own_team_mut(cx) {
            team.put(LEAGUE_PRICES[k] + CLUB_TO_TEAM, price);
        }
        set(view, dialog, PRICE_FIGURES[k], money(cx.game, price.into()));
        Outcome::Stay
    }
}

/// The plan's gate (dialog 133, §3.2), the tickets' row of the season
/// preparation's calculation: the plan's crowd and season tickets by
/// sliders that hold each other within the stadium, the league's prices,
/// the stewards' share and the season tickets' discount by spinners, the
/// cup's, European and friendlies' gates by sliders, and the home
/// matches' marks, a click on a row turning its mark on. Every change goes
/// at once into the club, the league's gate anew; cancel puts the plan
/// and the fields after it back as they were at the opening.
#[derive(Default)]
pub struct PlanTickets {
    /// The club from its plan (+0x120, 0xf0 bytes) to +0x5f8 (+0x210,
    /// 1000 bytes) as at the opening (`0x4f3ef1`'s copies).
    kept: Vec<u8>,
    /// The list's matchdays by row, and the row selected.
    matchdays: Vec<i32>,
    selected: Option<usize>,
}

const PLAN_TICKETS: u16 = 133;
const LEAGUE_HEADING: u16 = 2427;
const LAST_SEASON_AVERAGE: u16 = 3667;
const CROWD_FIGURE: u16 = 2401;
const CROWD_SLIDER: u16 = 2413;
/// The classes' labels: standing, behind the goals, along the sides,
/// the boxes, each with its places.
const CLASS_LABELS: [u16; 4] = [5786, 5787, 5789, 5792];
const STEWARDS_FIGURE: u16 = 2404;
const STEWARDS_SPIN: u16 = 2425;
const STEWARDS_RANGE: (i32, i32) = (1, 5);
const LEAGUE_GATE: u16 = 2405;
const MARKS_LIST: u16 = 2412;
const DERBY: u16 = 4597;
const SEASON_TICKETS_COUNT: u16 = 2410;
const SEASON_TICKETS_SLIDER: u16 = 2417;
const MOST_SALE_FIGURE: u16 = 2419;
const MOST_SALE_SLIDER: u16 = 2420;
const DISCOUNT_FIGURE: u16 = 2411;
const DISCOUNT_SPIN: u16 = 2426;
/// The plan's fields: crowd, season tickets; the club's season tickets'
/// discount, their most as percent of the places, the stewards' share
/// (`FUN_00719181`: fifty at most).
const PLAN_CROWD: usize = 0x120;
const PLAN_SEASON_TICKETS: usize = 0x124;
const DISCOUNT: usize = 0x490;
const MOST_SALE: usize = 0x492;
const STEWARDS: usize = 0x494;
const PERCENT_MOST: i16 = 50;
/// The cup's, European and friendlies' gates: the figure, its slider, the
/// booked figure, the plan's field, the slider's step and most.
struct GateSlider {
    figure: u16,
    slider: u16,
    booked: u16,
    at: usize,
    step: i32,
}

const CUP_GATE: GateSlider = GateSlider { figure: 2406, slider: 2414, booked: 5795, at: 0x12c, step: 10_000 };
const EUROPE_GATE: GateSlider = GateSlider { figure: 2407, slider: 2415, booked: 5796, at: 0x130, step: 25_000 };
const FRIENDLIES_GATE: GateSlider = GateSlider { figure: 2408, slider: 5788, booked: 5797, at: 0x134, step: 10_000 };
const GATE_SLIDERS: [&GateSlider; 3] = [&CUP_GATE, &EUROPE_GATE, &FRIENDLIES_GATE];
const CUP_MOST: i32 = 2_000_000;
const EUROPE_MOST: i32 = 5_000_000;
const EUROPE_LOWER_MOST: i32 = 1_000_000;
const FRIENDLIES_MOST: i32 = 5_000_000;
/// The team's flags: in the cup (`FUN_0069a327`), in Europe
/// (`FUN_0069a2e5`), Europe's lower most (`FUN_0069a121`).
const TEAM_FLAGS: usize = 0x110;
const IN_CUP: u16 = 0x8000;
const IN_EUROPE: u16 = 0x4000;
const LOWER_EUROPE: u16 = 0x20;
/// The kept span: the club's +0x120 to +0x5f8.
const KEPT: std::ops::Range<usize> = 0x120 + CLUB_TO_TEAM..0x5f8 + CLUB_TO_TEAM;

/// The steps of the crowd and of the season tickets by the club's league
/// (`0x4f3ef1`): 1000 and 500 in the first, 500 and 200 in the second,
/// 250 and 100 below.
fn plan_steps(level: u8) -> (i32, i32) {
    match level {
        0 => (1000, 500),
        1 => (500, 200),
        _ => (250, 100),
    }
}

/// A number with its thousands' points and no sign (`FUN_004f366a`).
fn points(n: i32) -> String {
    super::calendar::thousands(i64::from(n)).replace("- ", "-")
}

fn percent(n: i16) -> String {
    format!("{n} %")
}

impl Screen for PlanTickets {
    fn ids(&self) -> &[u16] {
        &[PLAN_TICKETS]
    }

    /// `0x4f3ef1` and its fill `FUN_004f4402`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        set(view, dialog, CAPTION_ID, caption(cx));
        carousel(view, dialog);
        *self = Self::default();
        let Some(team) = own_team(cx) else { return };
        self.kept = KEPT.map(|at| team.get::<u8>(at)).collect();
        let Some(records) = cx.state.records.as_ref() else { return };
        // Last season's average crowd beside the league's heading.
        if records.globals.seasons() > 1
            && let average = a3_core::settlement::home_average(team)
            && average > 0
            && let Some(c) = control(dialog, LEAGUE_HEADING)
        {
            let text = super::finances::printf(game.text(LAST_SEASON_AVERAGE), &[&dialog.controls[c].text, &average]);
            view.set_text(c, text);
        }
        let places = a3_core::tickets::class_places(records, team);
        for (&id, places) in CLASS_LABELS.iter().zip(places) {
            if let Some(c) = control(dialog, id) {
                let text = format!("{} ({places})", dialog.controls[c].text);
                view.set_text(c, text);
            }
        }
        let plan = Accounts::plan(team);
        let booked = Accounts::booked(team);
        let flags = team.get::<u16>(TEAM_FLAGS);
        let europe_most = if flags & LOWER_EUROPE != 0 { EUROPE_LOWER_MOST } else { EUROPE_MOST };
        for (g, most, shown) in [
            (&CUP_GATE, CUP_MOST, flags & IN_CUP != 0),
            (&EUROPE_GATE, europe_most, flags & IN_EUROPE != 0),
            (&FRIENDLIES_GATE, FRIENDLIES_MOST, true),
        ] {
            let v = plan.i32_(g.at - 0x120);
            set(view, dialog, g.figure, money(game, v.into()));
            set(view, dialog, g.booked, money(game, booked.i32_(g.at - 0x120).into()));
            if shown {
                plan_control(view, dialog, g.slider, (0, most / g.step), v / g.step);
            } else {
                for id in [g.slider, g.figure, g.booked] {
                    if let Some(c) = control(dialog, id) {
                        view.controls[c].hidden = true;
                    }
                }
            }
        }
        for (k, (&figure, &spin)) in PRICE_FIGURES.iter().zip(&PRICE_SPINS).enumerate() {
            let price = team.get::<i16>(LEAGUE_PRICES[k] + CLUB_TO_TEAM);
            let table = a3_core::tickets::price_table(k);
            plan_control(view, dialog, spin, (0, table.len() as i32 - 1), a3_core::tickets::price_step(&table, price) as i32);
            set(view, dialog, figure, money(game, price.into()));
        }
        let discount = team.get::<i16>(DISCOUNT + CLUB_TO_TEAM);
        plan_control(view, dialog, DISCOUNT_SPIN, (0, PERCENT_MOST.into()), discount.into());
        set(view, dialog, DISCOUNT_FIGURE, percent(discount));
        let stewards = team.get::<i16>(STEWARDS + CLUB_TO_TEAM).max(1);
        if let Some(team) = own_team_mut(cx) {
            team.put::<i16>(STEWARDS + CLUB_TO_TEAM, stewards);
        }
        plan_control(view, dialog, STEWARDS_SPIN, STEWARDS_RANGE, stewards.into());
        set(view, dialog, STEWARDS_FIGURE, percent(stewards));
        self.group(cx, view);
        self.fill_list(cx, view);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some(outcome) = carousel_input(cx, view, target) {
            // Cancel puts the plan and the fields after it back
            // (`0x4f5e68`); OK and the arrow bar keep what is in the club.
            if outcome == Outcome::Close(Reply::Cancel)
                && let Some(team) = own_team_mut(cx)
            {
                for (k, &b) in self.kept.iter().enumerate() {
                    team.put::<u8>(KEPT.start + k, b);
                }
            }
            return outcome;
        }
        let id = |c: usize| dialog.controls[c].id;
        let value = |c: usize| view.value(c).map_or((0, (0, 0)), |v| (v.value, v.range));
        match target {
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c) => {
                let (at, (_, last)) = value(c);
                let Some(team) = own_team(cx) else { return Outcome::Stay };
                let (crowd_step, season_step) = plan_steps(team.level());
                let records = cx.state.records.as_ref();
                match id(c) {
                    // The crowd, the plan's places at the top (`FUN_00719120`).
                    Some(CROWD_SLIDER) => {
                        let most = records.map_or(0, |r| a3_core::tickets::plan_crowd_most(r, team));
                        let v = if at >= last { most } else { at * crowd_step };
                        self.write::<i32>(cx, PLAN_CROWD, v);
                        self.group(cx, view);
                    }
                    // The season tickets, their most at the top.
                    Some(SEASON_TICKETS_SLIDER) => {
                        let (share, crowd) = (team.get::<i16>(MOST_SALE + CLUB_TO_TEAM), team.get::<i32>(PLAN_CROWD + CLUB_TO_TEAM));
                        let most = records.map_or(0, |r| season_tickets_most(r, team, share, crowd));
                        let v = if at >= last { most } else { at * season_step };
                        self.write::<i32>(cx, PLAN_SEASON_TICKETS, v);
                        self.group(cx, view);
                    }
                    Some(MOST_SALE_SLIDER) => {
                        self.write::<i16>(cx, MOST_SALE, at as i16);
                        self.group(cx, view);
                    }
                    Some(slider) => {
                        let Some(g) = GATE_SLIDERS.iter().find(|g| g.slider == slider) else { return Outcome::Stay };
                        let v = at * g.step;
                        self.write::<i32>(cx, g.at, v);
                        set(view, dialog, g.figure, money(cx.game, v.into()));
                        self.league_gate(cx, view);
                    }
                    None => {}
                }
            }
            Target::Spin { control: c, .. } => {
                let (at, _) = value(c);
                if let Some(k) = PRICE_SPINS.iter().position(|&s| id(c) == Some(s)) {
                    // A price as 137's (`0x4f8798`).
                    let table = a3_core::tickets::price_table(k);
                    let price = table[(at.max(0) as usize).min(table.len() - 1)];
                    self.write::<i16>(cx, LEAGUE_PRICES[k], price);
                    set(view, dialog, PRICE_FIGURES[k], money(cx.game, price.into()));
                } else if id(c) == Some(STEWARDS_SPIN) {
                    self.write::<i16>(cx, STEWARDS, at as i16);
                    set(view, dialog, STEWARDS_FIGURE, percent(at as i16));
                } else if id(c) == Some(DISCOUNT_SPIN) {
                    self.write::<i16>(cx, DISCOUNT, at as i16);
                    set(view, dialog, DISCOUNT_FIGURE, percent(at as i16));
                } else {
                    return Outcome::Stay;
                }
                self.league_gate(cx, view);
            }
            // A row chosen anew turns its match's mark on: normal, a
            // quarter more, a half more, halved (`0x4f5d54`).
            Target::Row { control: c, .. } if id(c) == Some(MARKS_LIST) => {
                let selected = view.list(c).and_then(|l| l.selected);
                if selected == self.selected {
                    return Outcome::Stay;
                }
                self.selected = selected;
                let Some(&matchday) = selected.and_then(|r| self.matchdays.get(r)) else { return Outcome::Stay };
                if let Some(team) = own_team_mut(cx) {
                    let mark = a3_core::tickets::matchday_mark(team, matchday);
                    a3_core::tickets::set_matchday_mark(team, matchday, (mark + 1) % MARK_TEXTS.len());
                }
                self.fill_list(cx, view);
                self.league_gate(cx, view);
            }
            _ => {}
        }
        Outcome::Stay
    }
}

/// The most season tickets (`FUN_0071918b`): their share of the
/// stadium's places, no more than the plan's crowd.
fn season_tickets_most(records: &a3_core::records::Records, team: &a3_core::records::Team, share: i16, crowd: i32) -> i32 {
    (a3_core::tickets::stadium_places(records, team) * i32::from(share) / 100).min(crowd)
}

impl PlanTickets {
    /// A field of the club, written at once.
    fn write<T: a3_core::records::Field>(&self, cx: &mut Cx, at: usize, v: T) {
        if let Some(team) = own_team_mut(cx) {
            team.put::<T>(at + CLUB_TO_TEAM, v);
        }
    }

    /// The crowd, the season tickets and their most sale, each within the
    /// other (`FUN_004f52e0`): the crowd no more than the stadium holds,
    /// the most sale fifty percent, the season tickets no more than their
    /// share of the places or the crowd; then the league's gate.
    fn group(&self, cx: &mut Cx, view: &mut View) {
        let dialog = cx.dialog;
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let (crowd_step, season_step) = plan_steps(team.level());
        let most = a3_core::tickets::plan_crowd_most(records, team);
        let crowd = team.get::<i32>(PLAN_CROWD + CLUB_TO_TEAM).min(most);
        let share = team.get::<i16>(MOST_SALE + CLUB_TO_TEAM).min(PERCENT_MOST);
        let season_most = season_tickets_most(records, team, share, crowd);
        let k = (season_most - 1 + season_step) / season_step;
        let season = team.get::<i32>(PLAN_SEASON_TICKETS + CLUB_TO_TEAM).min(season_most);
        plan_control(view, dialog, CROWD_SLIDER, (0, most / crowd_step), crowd / crowd_step);
        set(view, dialog, CROWD_FIGURE, points(crowd));
        plan_control(view, dialog, MOST_SALE_SLIDER, (0, PERCENT_MOST.into()), share.into());
        set(view, dialog, MOST_SALE_FIGURE, percent(share));
        let at = if season == season_most { k } else { season / season_step };
        plan_control(view, dialog, SEASON_TICKETS_SLIDER, (0, k), at);
        set(view, dialog, SEASON_TICKETS_COUNT, points(season));
        self.write::<i32>(cx, PLAN_CROWD, crowd);
        self.write::<i16>(cx, MOST_SALE, share);
        self.write::<i32>(cx, PLAN_SEASON_TICKETS, season);
        self.league_gate(cx, view);
    }

    /// "Einnahmen aus Ligaspielen" (`FUN_004f5620`).
    fn league_gate(&self, cx: &Cx, view: &mut View) {
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let gate = a3_core::tickets::planned_league_gate(records, team, &cx.game.rules.forecast.tickets);
        set(view, cx.dialog, LEAGUE_GATE, money(cx.game, gate.into()));
    }

    /// The "Topzuschläge" (`FUN_004f5a68`): every home league match of the
    /// season, its opponent, the opponent's tip, the mark and whether a
    /// derby; the first row shown and the one selected kept.
    fn fill_list(&mut self, cx: &Cx, view: &mut View) {
        let game = cx.game;
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let own = (team.country(), i16::from(team.number()));
        let fixtures = a3_core::opponent::fixture_days(records, &game.calendar, team);
        self.matchdays.clear();
        let mut rows = Vec::new();
        for (i, f) in fixtures.iter().enumerate().filter(|(_, f)| f.home) {
            let matchday = i as i32 + 1;
            self.matchdays.push(matchday);
            let mark = a3_core::tickets::matchday_mark(team, matchday);
            let derby = if a3_core::tickets::derby(records, own, (own.0, f.opponent)) { game.text(DERBY) } else { " " };
            rows.push(format!(
                "{}\t{}.\t{}\t{derby}",
                game.club_name(Some(records), own.0, f.opponent),
                a3_core::tickets::tip(records, own.0, f.opponent) + 1,
                game.text(MARK_TEXTS[mark]),
            ));
        }
        if let Some(list) = control(cx.dialog, MARKS_LIST).and_then(|c| view.list_mut(c)) {
            list.inks = vec![None; rows.len()];
            list.scroll = list.scroll.min(rows.len().saturating_sub(1));
            list.rows = rows;
            list.selected = self.selected;
        }
    }
}

/// The date of a match: "14.9.2025" (text 1777).
fn match_date(cx: &Cx, date: chrono::NaiveDate) -> String {
    cx.game
        .text(MATCH_DATE)
        .replace("%1", &date.format("%-d").to_string())
        .replace("%2", &date.format("%-m").to_string())
        .replace("%3", &date.format("%Y").to_string())
}

/// The advance sales (`FUN_004f794f`): the home league matches from today
/// on, then the home cup ties, sorted by day; and the mean sold of the
/// league matches with a record. The European ties' lookup
/// (`FUN_0062bd73`) is not traced: none are listed.
fn sales(
    cx: &Cx,
    records: &a3_core::records::Records,
    team: &a3_core::records::Team,
) -> (Vec<SaleRow>, Option<i32>) {
    let game = cx.game;
    let today = records.globals.day();
    let own = (team.country(), i16::from(team.number()));
    let mut rows = Vec::new();
    let (mut sold, mut counted) = (0i32, 0i32);
    let fixtures = a3_core::opponent::fixture_days(records, &game.calendar, team);
    for (i, f) in fixtures.iter().enumerate() {
        let day = f.day as i16;
        if !f.home || f.day < usize::from(today) {
            continue;
        }
        let opponent = (own.0, f.opponent);
        let sale = a3_core::tickets::sale(records, own, opponent, day);
        if let Some(s) = sale {
            sold = sold.wrapping_add(s.sold);
            counted += 1;
        }
        rows.push(SaleRow {
            day,
            kind: LEAGUE_MATCH,
            opponent,
            sold: sale.map_or(0, |s| s.sold),
            mark: Some(a3_core::tickets::matchday_mark(team, i as i32 + 1)),
            prices: (0, 0),
        });
    }
    let ties = a3_core::tickets::cup_ties(
        records,
        team,
        &game.rules.forecast.tickets,
        &game.calendar,
        usize::from(today),
    );
    for t in ties.iter().filter(|t| t.home && !t.final_tie) {
        let (day, opponent) = (t.day as i16, (own.0, t.number as i16));
        let sale = a3_core::tickets::sale(records, own, opponent, day);
        let price = |o: usize| team.get::<i16>(o + CLUB_TO_TEAM);
        rows.push(SaleRow {
            day,
            kind: CUP_MATCH,
            opponent: (t.country, t.number as i16),
            sold: sale.map_or(0, |s| s.sold),
            mark: None,
            prices: sale
                .map_or((price(CUP_PRICES.0), price(CUP_PRICES.1)), |s| (s.prices[2], s.prices[0])),
        });
    }
    // The game's exchange sort.
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if rows[i].day > rows[j].day {
                rows.swap(i, j);
            }
        }
    }
    (rows, (counted > 0).then(|| sold / counted))
}

/// The arrow bar in its middle.
fn carousel(view: &mut View, dialog: &Dialog) {
    if let Some(bar) = control(dialog, CAROUSEL).and_then(|c| view.value_mut(c)) {
        bar.range = CAROUSEL_RANGE;
        bar.set(1);
    }
}

/// The sponsors (dialog 125, §4.1): the main sponsor's contract, the
/// sponsor pool, the boards and the outfitter. From the finances every
/// input is disabled; only the contract's details, the arrow bar, OK and
/// cancel answer. For the plan the pool's spinners set its fee and its
/// members, which OK and the arrow bar write and cancel drops; the boards'
/// and the outfitter's details (111, 490) open where no agency or
/// outfitter has them, both figures anew once they shut.
#[derive(Default)]
pub struct Sponsors {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The pool's members and fee as the spinners set them (+0x1b88,
    /// +0x1b8c).
    members: u16,
    fee: i32,
}

const SPONSORS: u16 = 125;
const SPONSOR_NAME: u16 = 2349;
const SPONSOR_LOGO: u16 = 2348;
const SPONSOR_TERM: u16 = 2350;
const CONTRACT_DETAILS: u16 = 2351;
const LAST_FEE_FIGURE: u16 = 2361;
const FEE_FIGURE: u16 = 2360;
const LAST_MEMBERS_FIGURE: u16 = 2359;
const MEMBERS_FIGURE: u16 = 2358;
const POOL_FIGURE: u16 = 2357;
const BOARDS_FIGURE: u16 = 5784;
const BOARDS_DETAILS: u16 = 5732;
const OUTFITTER_FIGURE: u16 = 6193;
const OUTFITTER_DETAILS: u16 = 6194;
/// The pool's fee and its planned members, the members booked; last
/// season's fee (in the extra data).
const FEE: usize = 0x504;
const PLANNED_MEMBERS: usize = 0x1fc;
const BOOKED_MEMBERS: usize = 0x304;
const LAST_FEE: usize = 0x8ec;
/// The main sponsor: the years its contract runs, its number.
const CONTRACT_YEARS: usize = 0x509;
const SPONSOR: usize = 0x4ea;
/// A logo for each sponsor; numbers past the last have the blank one.
const LOGO: &str = "Banden/Kom";
const LAST_LOGO: i16 = 480;
const NO_LOGO: i16 = 999;
/// The boards: let to an agency for a sum, or one by one (fourteen of
/// eight bytes: let, how many, the price); the outfitter and its sum.
const BOARDS_AGENCY: usize = 0x5a1;
const BOARDS_SUM: usize = 0x5a4;
const BOARDS: usize = 0x530;
const BOARD_COUNT: usize = 14;
const OUTFITTER: usize = 0x5b1;
const OUTFITTER_SUM: usize = 0x5b4;
/// Last season's members (L+0xdc), in the extra data.
const LAST_MEMBERS: usize = 0x6ec;
/// The pool's spinners: the fee from 5,000 in steps of 500 to 50,000
/// (`DAT_00a3b3cc`, `DAT_00a3b3ec`), the members to 500.
const FEE_SPIN: u16 = 2364;
const MEMBERS_SPIN: u16 = 2365;
const FEE_LEAST: i32 = 5_000;
const FEE_MOST: i32 = 50_000;
const FEE_STEP: i32 = 500;
const MEMBERS_MOST: i32 = 500;

/// The pool's fee at a spinner's place, and the place of a fee (C's
/// division).
fn fee_at(p: i32) -> i32 {
    p * FEE_STEP + FEE_LEAST
}

fn fee_place(fee: i32) -> i32 {
    (fee - FEE_LEAST) / FEE_STEP
}

/// The boards' (111) or the outfitter's (490) calculation, for the plan
/// (`0x572fe7`, `0x573068`, `0x4f0119`, `0x4f019a`), while no agency or
/// outfitter has them.
fn calculation_of(cx: &Cx, target: Target, plan: bool) -> Option<Outcome> {
    let team = own_team(cx)?;
    let years = |at: usize| team.get::<u8>(at + CLUB_TO_TEAM);
    let id = if is_button(cx.dialog, target, BOARDS_DETAILS) && years(BOARDS_AGENCY) == 0 {
        BOARDS_CALC
    } else if is_button(cx.dialog, target, OUTFITTER_DETAILS) && years(OUTFITTER) == 0 {
        OUTFITTER_CALC
    } else {
        return None;
    };
    plan.then(|| Outcome::Popup(a3_core::cycle::Request::with(id, Args::Plan)))
}

/// What the boards and the outfitter bring, and whether their details
/// open (`FUN_005730e5`): the agency's sum or the let boards' prices
/// (summed only from the finances where `summed`), the outfitter's sum.
fn boards_and_outfitter(cx: &Cx, view: &mut View, plan: bool, summed: bool) {
    let (game, dialog) = (cx.game, cx.dialog);
    let Some(team) = own_team(cx) else { return };
    let club = |o: usize| o + CLUB_TO_TEAM;
    let agency = team.get::<u8>(club(BOARDS_AGENCY)) != 0;
    let boards = if agency {
        team.get::<i32>(club(BOARDS_SUM))
    } else if summed {
        (0..BOARD_COUNT).fold(0i32, |sum, i| {
            let at = club(BOARDS + 8 * i);
            if team.get::<u8>(at + 1) == 0 {
                return sum;
            }
            let count = i32::from(team.get::<u8>(at + 2));
            sum.wrapping_add(count.wrapping_mul(team.get::<i32>(at + 4)))
        })
    } else {
        0
    };
    set(view, dialog, BOARDS_FIGURE, money(game, boards.into()));
    let outfitter = team.get::<u8>(club(OUTFITTER)) != 0;
    let sum = if outfitter { team.get::<i32>(club(OUTFITTER_SUM)) } else { 0 };
    set(view, dialog, OUTFITTER_FIGURE, money(game, sum.into()));
    for (id, taken) in [(BOARDS_DETAILS, agency), (OUTFITTER_DETAILS, outfitter)] {
        if !plan || taken {
            lower_button(view, dialog, id);
        }
    }
}

impl Screen for Sponsors {
    fn ids(&self) -> &[u16] {
        &[SPONSORS]
    }

    /// `0x5728e4`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        carousel(view, dialog);
        self.plan = args == Args::Plan;
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let club = |o: usize| o + CLUB_TO_TEAM;
        let extra = super::finances::own_extra(game, cx);
        let last_fee = extra.as_ref().map_or(0, |(_, e)| e.get::<i32>(LAST_FEE - CLUB_TO_EXTRA));
        set(view, dialog, LAST_FEE_FIGURE, money(game, last_fee.into()));
        // The members booked, for the plan last season's.
        let so_far = if self.plan {
            extra.as_ref().map_or(0, |(_, e)| e.get::<i16>(LAST_MEMBERS - CLUB_TO_EXTRA))
        } else {
            team.get::<i16>(club(BOOKED_MEMBERS))
        };
        set(view, dialog, LAST_MEMBERS_FIGURE, so_far.to_string());
        (self.members, self.fee) = (team.get::<u16>(club(PLANNED_MEMBERS)), team.get::<i32>(club(FEE)));
        self.show(cx, view);
        if self.plan {
            plan_control(view, dialog, FEE_SPIN, (0, fee_place(FEE_MOST)), fee_place(self.fee));
            plan_control(view, dialog, MEMBERS_SPIN, (0, MEMBERS_MOST), self.members.into());
        }
        let years = team.get::<u8>(club(CONTRACT_YEARS));
        if years != 0 {
            let number = team.get::<i16>(club(SPONSOR));
            sponsor_logo(view, dialog, SPONSOR_LOGO, number);
            set(view, dialog, SPONSOR_NAME, records.sponsor_name(number).unwrap_or_default());
            if let Some(c) = control(dialog, SPONSOR_TERM) {
                let text =
                    super::finances::printf(&dialog.controls[c].text, &[&years_text(cx, years)]);
                view.set_text(c, text);
            }
        } else {
            set(view, dialog, SPONSOR_NAME, LOWER.to_owned());
            set(view, dialog, SPONSOR_TERM, LOWER.to_owned());
            lower_button(view, dialog, CONTRACT_DETAILS);
        }
        boards_and_outfitter(cx, view, self.plan, true);
    }

    /// The boards' or the outfitter's calculation shut: both anew
    /// (`FUN_005730e5`).
    fn answer(&mut self, cx: &mut Cx, view: &mut View, _: Reply) -> Outcome {
        boards_and_outfitter(cx, view, self.plan, true);
        Outcome::Stay
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if is_button(dialog, target, CONTRACT_DETAILS) {
            return Outcome::Popup(a3_core::cycle::Request::new(SPONSOR_CONTRACT));
        }
        if let Some(open) = calculation_of(cx, target, self.plan) {
            return open;
        }
        // The spinners, for the plan (`0x572ce5`): the fee or the members,
        // the pool's income anew.
        if let Target::Spin { control: c, .. } = target
            && self.plan
        {
            let at = view.value(c).map_or(0, |v| v.value);
            match dialog.controls[c].id {
                Some(FEE_SPIN) => self.fee = fee_at(at),
                Some(MEMBERS_SPIN) => self.members = at as u16,
                _ => return Outcome::Stay,
            }
            self.show(cx, view);
            return Outcome::Stay;
        }
        let Some((outcome, write)) = closing(cx, view, target) else { return Outcome::Stay };
        // OK and the arrow bar write the copies back (`FUN_00572faa`).
        if write
            && self.plan
            && let Some(team) = own_team_mut(cx)
        {
            team.put::<i32>(FEE + CLUB_TO_TEAM, self.fee);
            team.put::<u16>(PLANNED_MEMBERS + CLUB_TO_TEAM, self.members);
        }
        outcome
    }
}

impl Sponsors {
    /// The pool's members, fee and income.
    fn show(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        set(view, dialog, MEMBERS_FIGURE, self.members.to_string());
        set(view, dialog, FEE_FIGURE, money(game, self.fee.into()));
        let pool = i32::from(self.members).wrapping_mul(self.fee);
        set(view, dialog, POOL_FIGURE, money(game, pool.into()));
    }
}

/// The sponsor search (dialog 124, `CKalkulationSponsoren`, §4.2), for
/// the plan without a main sponsor: the sponsors' offers, made at the
/// season's start and not kept in a save (0x1be10b8,
/// [`a3_core::start_offers`]), those with years closed up each by its
/// logo (`FUN_004efed4`, `FUN_006960ed`), the sponsor pool, whose
/// spinners set the club's fee and members at once, the boards and the
/// outfitter, whose details open their calculations (111, 490), and
/// comparing the offers (247). An open offer's logo opens its talks
/// (248): agreed, the contract is signed and the carousel opens 125
/// (ends with 100); the sponsor gone, his logo shuts, and with the last
/// of those counted at the opening gone the club falls back on sponsor
/// 500 ([`a3_core::start_offers::fall_back`]).
#[derive(Default)]
pub struct SponsorSearch {
    /// The offers with years, closed up, by their place in the list.
    slots: Vec<usize>,
    /// The offers counted at the opening, less those gone since (+0x1a0c).
    count: usize,
    /// The logo whose talks are open.
    talking: Option<usize>,
}

pub(crate) const SPONSOR_SEARCH: u16 = 124;
const OFFER_LOGOS: [u16; 4] = [2328, 2329, 2330, 2331];
/// What 124 ends with for the carousel to look again (`EndDialog(100)`):
/// a contract signed, 125 opens.
pub(crate) const AGAIN: usize = 100;
const COMPARE_OFFERS: u16 = 2332;
/// The pool: last season's fee, the fee, last season's members, the
/// members planned, the income; the spinners.
const SEARCH_FIGURES: [u16; 5] = [2345, 2344, 2343, 2342, 2341];
const SEARCH_FEE_SPIN: u16 = 2346;
const SEARCH_MEMBERS_SPIN: u16 = 2347;

impl Screen for SponsorSearch {
    fn ids(&self) -> &[u16] {
        &[SPONSOR_SEARCH]
    }

    /// `0x4ef22b` (plan mode alone).
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        open_calculation(cx, view, &[]);
        // The offers with years, closed up, each its sponsor's logo, one
        // open while his annoyance is below his limit (`FUN_004ef6f8`);
        // the bitmaps past them hidden.
        let offers: Vec<(usize, i16, bool)> = cx
            .state
            .records
            .as_ref()
            .map(|r| {
                let sponsors = r.start_offers.sponsors.iter().enumerate();
                sponsors.filter(|(_, o)| o.years != 0).map(|(i, o)| (i, o.number, o.annoyance < o.talks)).collect()
            })
            .unwrap_or_default();
        self.slots = offers.iter().map(|o| o.0).collect();
        self.count = offers.len();
        self.talking = None;
        for (k, id) in OFFER_LOGOS.into_iter().enumerate() {
            let Some(c) = control(dialog, id) else { continue };
            match offers.get(k) {
                Some(&(_, number, open)) => {
                    sponsor_logo(view, dialog, id, number);
                    view.set_clickable(c, open);
                }
                None => view.controls[c].hidden = true,
            }
        }
        // The fee kept within its bounds, in the club.
        let Some(team) = own_team_mut(cx) else { return };
        let fee = team.get::<i32>(FEE + CLUB_TO_TEAM).clamp(FEE_LEAST, FEE_MOST);
        team.put::<i32>(FEE + CLUB_TO_TEAM, fee);
        let members = team.get::<u16>(PLANNED_MEMBERS + CLUB_TO_TEAM);
        plan_control(view, dialog, SEARCH_FEE_SPIN, (0, fee_place(FEE_MOST)), fee_place(fee));
        plan_control(view, dialog, SEARCH_MEMBERS_SPIN, (0, MEMBERS_MOST), members.into());
        self.show(cx, view);
        boards_and_outfitter(cx, view, true, false);
        // The comparison's cup rounds start at three with each search
        // (the constructor 0x4eed7f's +0x1a18).
        cx.state.sponsor_comparison.get_or_insert_default().rounds = 3;
    }

    /// The talks over (`FUN_004efc80`): agreed (0x67), the contract
    /// signed and the carousel told to look again; the sponsor gone
    /// (0x65), his logo shut, and with none of those counted left the
    /// fallback sponsor and the same; a pause nothing. The boards' or the
    /// outfitter's calculation shut: both anew.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        if let Some(k) = self.talking.take() {
            let amateurs = own_team(cx).is_some_and(|t| t.linked()[0] >= 0);
            let (Some(i), Some(&slot)) = (own_at(cx), self.slots.get(k)) else { return Outcome::Stay };
            let Some(records) = cx.state.records.as_mut() else { return Outcome::Stay };
            match reply {
                Reply::Choice(TALKS_AGREED) => {
                    let offer = records.start_offers.sponsors[slot];
                    a3_core::start_offers::sign(&mut records.teams[i], &offer, amateurs);
                    return Outcome::Close(Reply::Choice(AGAIN));
                }
                Reply::Choice(TALKS_GONE) => {
                    if let Some(c) = control(cx.dialog, OFFER_LOGOS[k]) {
                        view.set_clickable(c, false);
                    }
                    self.count = self.count.saturating_sub(1);
                    if self.count == 0 {
                        a3_core::start_offers::fall_back(records, i);
                        return Outcome::Close(Reply::Choice(AGAIN));
                    }
                }
                _ => {}
            }
            return Outcome::Stay;
        }
        boards_and_outfitter(cx, view, true, false);
        Outcome::Stay
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some(open) = calculation_of(cx, target, true) {
            return open;
        }
        // An open offer's logo (`0x4efb60`…): its talks.
        if let Target::Control(c) = target
            && let Some(k) = OFFER_LOGOS.iter().position(|&id| dialog.controls[c].id == Some(id))
            && let Some(&slot) = self.slots.get(k)
        {
            self.talking = Some(k);
            return Outcome::Popup(a3_core::cycle::Request::with(SPONSOR_TALKS, Args::Offer(slot)));
        }
        // `0x4effdb`: the comparison, handed what it counts and handing
        // it back.
        if is_button(dialog, target, COMPARE_OFFERS) {
            return Outcome::Popup(a3_core::cycle::Request::new(SPONSOR_COMPARISON));
        }
        // The spinners write the club at once (`0x4efa25`, `0x4efad2`).
        if let Target::Spin { control: c, .. } = target {
            let at = view.value(c).map_or(0, |v| v.value);
            let id = dialog.controls[c].id;
            let Some(team) = own_team_mut(cx) else { return Outcome::Stay };
            match id {
                Some(SEARCH_FEE_SPIN) => team.put::<i32>(FEE + CLUB_TO_TEAM, fee_at(at)),
                Some(SEARCH_MEMBERS_SPIN) => team.put::<u16>(PLANNED_MEMBERS + CLUB_TO_TEAM, at as u16),
                _ => return Outcome::Stay,
            }
            self.show(cx, view);
            return Outcome::Stay;
        }
        // Nothing to write on leaving: all is live (`0x4f01fa`).
        carousel_input(cx, view, target).unwrap_or(Outcome::Stay)
    }
}

impl SponsorSearch {
    /// The pool's figures (`0x4ef22b`'s tail).
    fn show(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(team) = own_team(cx) else { return };
        let last = super::finances::own_extra(game, cx).map(|(_, e)| {
            (e.get::<i32>(LAST_FEE - CLUB_TO_EXTRA), e.get::<i16>(LAST_MEMBERS - CLUB_TO_EXTRA))
        });
        let (last_fee, last_members) = last.unwrap_or_default();
        let fee = team.get::<i32>(FEE + CLUB_TO_TEAM);
        let members = team.get::<i16>(PLANNED_MEMBERS + CLUB_TO_TEAM);
        let pool = i32::from(members).wrapping_mul(fee);
        let texts = [
            money(game, last_fee.into()),
            money(game, fee.into()),
            last_members.to_string(),
            members.to_string(),
            money(game, pool.into()),
        ];
        for (id, text) in SEARCH_FIGURES.into_iter().zip(texts) {
            set(view, dialog, id, text);
        }
    }
}

/// The talks with a main sponsor (dialog 248 `IDD_SPONSOREN_VERHANDLUNG`,
/// `CSponsorVerhandlung`, ctor `0x574840(mgr, club)` handed the offer's
/// four rows; OnInitDialog `0x575385`): the sponsor's name in the
/// heading and over his column, the club's contract so far, the offer
/// rounded onto the steps and the manager's demand (`DAT_01be1018`, itself
/// rounded at the opening), each row's most, the sponsor's face by his
/// annoyance. The demand's spinners (`0x57690a`) set its sums, cut and
/// years; Verhandeln is a round of talks
/// ([`a3_core::start_offers::talk`]), shut while the offer meets the
/// demand, the sponsor gone at his limit after the failed talks' notice
/// (102, ends with 0x65); Annehmen takes the offer rounded (0x67), the
/// corner button pauses (0x66). An amateur side has neither the title
/// nor a European place: "---" and no spinner.
#[derive(Default)]
pub struct SponsorTalks {
    /// The offer's place in the season start's list.
    slot: usize,
    /// The club an amateur side (+0x3f7c, `FUN_0063e793`).
    amateurs: bool,
    /// The last round's demand pointed at the demand itself (+0x3f88).
    aliased: bool,
    /// The reply once the failed talks' notice is shut.
    ending: Option<Reply>,
}

pub(crate) const SPONSOR_TALKS: u16 = 248;
const TALKS_HEADING: u16 = 3530;
const TALKS_SPONSOR: u16 = 3504;
const TALKS_GATE_LABEL: u16 = 3484;
/// The columns (0x889930, 0x889958, 0x889980): the seven sums, the cut,
/// the years, the most.
const CONTRACT_COLUMN: [u16; 10] = [3494, 3496, 3497, 3500, 3499, 3501, 3495, 3498, 3502, 3503];
const OFFER_COLUMN: [u16; 10] = [3507, 3511, 3513, 3519, 3517, 3521, 3509, 3515, 3523, 3525];
const DEMAND_COLUMN: [u16; 10] = [3508, 3512, 3514, 3520, 3518, 3522, 3510, 3516, 3524, 3526];
/// The demand's spinners: the seven sums', the cut's, the years'.
const DEMAND_SPINS: [u16; 9] = [3531, 3533, 3534, 3537, 3536, 3538, 3532, 3535, 3539];
const TALKS_ROUND: u16 = 3527;
const TALKS_PAUSE: u16 = 3528;
const TALKS_TAKE: u16 = 3529;
const TALKS_FACE: u16 = 3506;
const TALKS_FACE_FRAMES: std::ops::RangeInclusive<u16> = 1620..=1679;
/// The face's frame by the annoyance, from 21 on the last (0x8899a8).
const FACE_BY_ANNOYANCE: [usize; 22] = [0, 3, 6, 9, 12, 15, 18, 20, 23, 25, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 59, 59];
/// An amateur side's title and European place (0x889a28…).
const TALKS_NOT_HAD: [u16; 6] = [3496, 3511, 3512, 3497, 3513, 3514];
const TALKS_NOT_HAD_SPINS: [u16; 2] = [3533, 3534];
const TALKS_GONE: usize = 0x65;
const TALKS_PAUSED: usize = 0x66;
const TALKS_AGREED: usize = 0x67;
const CUT_ROW: usize = 7;
const YEARS_ROW: usize = 8;
const MOST_ROW: usize = 9;

impl SponsorTalks {
    fn offer<'a>(&self, cx: &'a Cx) -> Option<&'a a3_core::start_offers::SponsorOffer> {
        cx.state.records.as_ref()?.start_offers.sponsors.get(self.slot)
    }

    /// A column (`FUN_00575797`, `FUN_0057593a`): the sums (an amateur
    /// side's two aside), "%d %%" of the cut, "%d" of the years, the most.
    fn column(&self, cx: &Cx, view: &mut View, ids: &[u16; 10], sums: &[i32; 7], cut: u8, years: u8) {
        let (game, dialog) = (cx.game, cx.dialog);
        for (k, &v) in sums.iter().enumerate() {
            if !(self.amateurs && (k == a3_core::start_offers::TITLE_SUM || k == a3_core::start_offers::EUROPEAN_PLACE_SUM)) {
                set(view, dialog, ids[k], money(game, v.into()));
            }
        }
        set(view, dialog, ids[CUT_ROW], format!("{cut} %"));
        set(view, dialog, ids[YEARS_ROW], years.to_string());
        let most = a3_core::start_offers::talks_most(sums, self.amateurs);
        set(view, dialog, ids[MOST_ROW], money(game, most.into()));
    }

    /// The offer's column rounded, the face, and Verhandeln shut while
    /// the offer meets the demand (`FUN_005767d8`).
    fn show_offer(&self, cx: &Cx, view: &mut View) {
        let Some(offer) = self.offer(cx).copied() else { return };
        let dialog = cx.dialog;
        self.column(cx, view, &OFFER_COLUMN, &a3_core::start_offers::stepped(&offer.sums), offer.cut, offer.years);
        if let Some(face) = control(dialog, TALKS_FACE).and_then(|c| view.anim_mut(c)) {
            face.frame = FACE_BY_ANNOYANCE[usize::from(offer.annoyance).min(21)];
        }
        let meets = a3_core::start_offers::meets(&offer, self.amateurs);
        if let Some(b) = control(dialog, TALKS_ROUND).and_then(|c| view.controls[c].state.as_button_mut()) {
            b.disabled = meets;
        }
    }
}

impl Screen for SponsorTalks {
    fn ids(&self) -> &[u16] {
        &[SPONSOR_TALKS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        self.slot = if let Args::Offer(k) = args { k } else { 0 };
        (self.aliased, self.ending) = (false, None);
        self.amateurs = own_team(cx).is_some_and(|t| t.linked()[0] >= 0);
        if let Some(face) = control(dialog, TALKS_FACE).and_then(|c| view.anim_mut(c)) {
            face.frames = TALKS_FACE_FRAMES.collect();
        }
        let Some(offer) = self.offer(cx).copied() else { return };
        // The spinners (`FUN_00576bba`): each sum up to its top, the cut
        // to 40, the years one to five.
        for (k, id) in DEMAND_SPINS.into_iter().enumerate() {
            let (range, at) = match k {
                CUT_ROW => ((0, a3_core::start_offers::MOST_CUT), i32::from(offer.demand_cut)),
                YEARS_ROW => (a3_core::start_offers::YEARS_RANGE, i32::from(offer.demand_years)),
                _ => {
                    let top = a3_core::start_offers::demand_place(k, offer.twice[k]);
                    ((0, top), a3_core::start_offers::demand_place(k, offer.demand[k]))
                }
            };
            plan_control(view, dialog, id, range, at);
        }
        let name = cx.state.records.as_ref().and_then(|r| r.sponsor_name(offer.number)).unwrap_or_default();
        for (id, value) in [(TALKS_HEADING, &name as &dyn std::fmt::Display), (TALKS_GATE_LABEL, &offer.gate)] {
            if let Some(c) = control(dialog, id) {
                view.set_text(c, super::finances::printf(&dialog.controls[c].text, &[value]));
            }
        }
        set(view, dialog, TALKS_SPONSOR, name);
        // The contract so far, blank without a sponsor's number.
        let contract = own_team(cx).map(|t| {
            let club = |o: usize| o + CLUB_TO_TEAM;
            let sums: [i32; 7] = std::array::from_fn(|k| t.get::<i32>(club(0x510 + 4 * k)));
            (t.get::<i16>(club(SPONSOR)), sums, t.get::<u8>(club(0x50a)), t.get::<u8>(club(CONTRACT_YEARS)))
        });
        match contract {
            Some((number, sums, cut, years)) if number != 0 => self.column(cx, view, &CONTRACT_COLUMN, &sums, cut, years),
            _ => {
                for id in CONTRACT_COLUMN {
                    set(view, dialog, id, String::new());
                }
            }
        }
        // The demand rounded onto the steps (`FUN_00575711`).
        let Some(records) = cx.state.records.as_mut() else { return };
        let Some(offer) = records.start_offers.sponsors.get_mut(self.slot) else { return };
        offer.demand = a3_core::start_offers::stepped(&offer.demand);
        let offer = *offer;
        self.show_offer(cx, view);
        self.column(cx, view, &DEMAND_COLUMN, &offer.demand, offer.demand_cut, offer.demand_years);
        if self.amateurs {
            for id in TALKS_NOT_HAD {
                set(view, dialog, id, NOT_HAD.to_owned());
            }
            for id in TALKS_NOT_HAD_SPINS {
                if let Some(c) = control(dialog, id) {
                    view.controls[c].hidden = true;
                }
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let (game, dialog) = (cx.game, cx.dialog);
        // A spinner (`FUN_00576a7b`, `FUN_00576b0b`, `FUN_00576b6f`):
        // the demand's sum on its steps and the demand's most
        // (`FUN_00575b00`), the cut or the years.
        if let Target::Spin { control: c, .. } = target
            && let Some(k) = DEMAND_SPINS.iter().position(|&id| dialog.controls[c].id == Some(id))
        {
            let at = view.value(c).map_or(0, |v| v.value);
            let amateurs = self.amateurs;
            let Some(offer) = cx.state.records.as_mut().and_then(|r| r.start_offers.sponsors.get_mut(self.slot)) else {
                return Outcome::Stay;
            };
            match k {
                CUT_ROW => {
                    offer.demand_cut = at as u8;
                    set(view, dialog, DEMAND_COLUMN[k], format!("{at} %"));
                }
                YEARS_ROW => {
                    offer.demand_years = at as u8;
                    set(view, dialog, DEMAND_COLUMN[k], at.to_string());
                }
                _ => {
                    offer.demand[k] = a3_core::start_offers::demand_at(k, at);
                    let (sum, most) = (offer.demand[k], a3_core::start_offers::talks_most(&offer.demand, amateurs));
                    set(view, dialog, DEMAND_COLUMN[k], money(game, sum.into()));
                    set(view, dialog, DEMAND_COLUMN[MOST_ROW], money(game, most.into()));
                }
            }
            return Outcome::Stay;
        }
        let Target::Button(c) = target else { return Outcome::Stay };
        match dialog.controls[c].id {
            // `0x575c24`.
            Some(TALKS_PAUSE) => Outcome::Close(Reply::Choice(TALKS_PAUSED)),
            // `0x5767a7`: the offer rounded onto the steps, agreed.
            Some(TALKS_TAKE) => {
                if let Some(offer) = cx.state.records.as_mut().and_then(|r| r.start_offers.sponsors.get_mut(self.slot)) {
                    offer.sums = a3_core::start_offers::stepped(&offer.sums);
                }
                Outcome::Close(Reply::Choice(TALKS_AGREED))
            }
            // `0x575c39`: a round; the sponsor at his limit gone after the
            // failed talks' notice.
            Some(TALKS_ROUND) => {
                if view.controls[c].state.as_button_mut().is_some_and(|b| b.disabled) {
                    return Outcome::Stay;
                }
                let skill = own_manager(cx).map_or(0, |m| {
                    let level = usize::try_from(m.standing()).unwrap_or(0).min(15);
                    i32::from(m.abilities()[level][0])
                });
                let (amateurs, aliased) = (self.amateurs, &mut self.aliased);
                let state = &mut *cx.state;
                let (Some(records), Some(season)) = (state.records.as_mut(), state.season.as_mut()) else {
                    return Outcome::Stay;
                };
                let Some(offer) = records.start_offers.sponsors.get_mut(self.slot) else { return Outcome::Stay };
                a3_core::start_offers::talk(offer, amateurs, aliased, skill, &mut season.random);
                let gone = offer.annoyance >= offer.talks;
                self.show_offer(cx, view);
                if gone {
                    self.ending = Some(Reply::Choice(TALKS_GONE));
                    return Outcome::Popup(a3_core::cycle::Request::new(a3_core::cycle::dialogs::FAILED));
                }
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    fn answer(&mut self, _: &mut Cx, _: &mut View, _: Reply) -> Outcome {
        self.ending.take().map_or(Outcome::Stay, Outcome::Close)
    }
}

/// The comparison of the main sponsors' offers (dialog 247,
/// `CSponsorVergleich`, from the search's 2332; OnInitDialog `0x573e40`):
/// the offers with years side by side under their sponsors' names, each
/// sum rounded onto the comparison's steps, the cut, the years and the
/// most a year. The seven sums' buttons count a sum or not (its figures
/// black or grey), the spinner the cup rounds won; the most follows
/// ([`a3_core::start_offers::compared_most`]). The attendance's button
/// names the first offer's gate. An amateur side has neither the title
/// nor a European place. It writes nothing but what it counts.
#[derive(Default)]
pub struct SponsorComparison {
    /// The offers as shown (+0x4074, `FUN_00574212`), empty slots last.
    offers: [Option<a3_core::start_offers::SponsorOffer>; 4],
    /// The club an amateur side (+0x406e, `FUN_0063e793`).
    amateurs: bool,
}

pub(crate) const SPONSOR_COMPARISON: u16 = 247;
const COMPARED_NAMES: [u16; 4] = [3435, 3436, 3437, 3438];
/// The seven sums' buttons (0x889838): the money, the title, a European
/// place, the cup won, a cup round, the European cup won, the
/// attendance bonus.
const COMPARED_BUTTONS: [u16; 7] = [3426, 3428, 3429, 3432, 3430, 3433, 3427];
/// Each offer's column (0x889854, 0x88987c, 0x8898a4, 0x8898cc): the
/// seven sums, the cut, the years, the most.
const COMPARED_COLUMNS: [[u16; 10]; 4] = [
    [3439, 3447, 3451, 3462, 3459, 3465, 3443, 3455, 3469, 3473],
    [3440, 3448, 3452, 3463, 3460, 3466, 3444, 3456, 3470, 3474],
    [3441, 3449, 3453, 3464, 3461, 3467, 3445, 3457, 3471, 3475],
    [3442, 3450, 3454, 3478, 3477, 3468, 3446, 3458, 3472, 3476],
];
const ATTENDANCE_BUTTON: u16 = 3427;
/// The cup rounds won and their spinner, 0 to 5 (`FUN_007ad9f3`).
const ROUNDS_FIGURE: u16 = 3431;
const ROUNDS_SPIN: u16 = 3480;
const ROUNDS_MOST: i32 = 5;
/// A sum counted in black, else grey (0x505050); one an amateur side
/// has not (0x8898fc).
const COUNTED_INK: [u8; 3] = [0, 0, 0];
const UNCOUNTED_INK: [u8; 3] = [0x50, 0x50, 0x50];
const NOT_HAD: &str = "---";

impl Screen for SponsorComparison {
    fn ids(&self) -> &[u16] {
        &[SPONSOR_COMPARISON]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        // The offers closed up as the search left them (`FUN_004efed4`).
        let offers: Vec<_> = cx
            .state
            .records
            .as_ref()
            .map(|r| r.start_offers.sponsors.iter().filter(|o| o.years != 0).copied().collect())
            .unwrap_or_default();
        self.offers = std::array::from_fn(|k| {
            offers.get(k).map(|o| a3_core::start_offers::SponsorOffer { sums: a3_core::start_offers::compared_sums(o), ..*o })
        });
        self.amateurs = own_team(cx).is_some_and(|t| t.linked()[0] >= 0);
        let names: Vec<String> = self
            .offers
            .iter()
            .map(|o| {
                let name = o.and_then(|o| cx.state.records.as_ref()?.sponsor_name(o.number));
                name.unwrap_or_default()
            })
            .collect();
        for (id, name) in COMPARED_NAMES.into_iter().zip(names) {
            set(view, dialog, id, name);
        }
        // The attendance's label names the first slot's gate.
        let gate = self.offers[0].map_or(0, |o| o.gate);
        if let Some(c) = control(dialog, ATTENDANCE_BUTTON)
            && let a3_files::rch::Kind::Options { items, .. } = &dialog.controls[c].kind
            && let Some(item) = items.first()
        {
            let label = super::finances::printf(&item.text.replace("\\n", "\n"), &[&gate]);
            if let Some(options) = view.options_mut(c) {
                options.labels[0] = label;
            }
        }
        let comparison = *cx.state.sponsor_comparison.get_or_insert_default();
        set(view, dialog, ROUNDS_FIGURE, comparison.rounds.to_string());
        plan_control(view, dialog, ROUNDS_SPIN, (0, ROUNDS_MOST), comparison.rounds.into());
        for (k, id) in COMPARED_BUTTONS.into_iter().enumerate() {
            if let Some(c) = control(dialog, id) {
                view.set_chosen(c, if comparison.counted[k] { 0 } else { crate::controls::options::NONE });
            }
        }
        // An amateur side's title and European place: "---", disabled.
        if self.amateurs {
            for id in [COMPARED_BUTTONS[1], COMPARED_BUTTONS[2]] {
                if let Some(options) = control(dialog, id).and_then(|c| view.options_mut(c)) {
                    options.labels[0] = NOT_HAD.to_owned();
                    options.dimmed = vec![true];
                }
            }
        }
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            // `OnClicked_IDC_SPON_VGL_BUT_*`: counted while its option is
            // chosen.
            Target::Option { control: c, .. } => {
                let Some(k) = COMPARED_BUTTONS.iter().position(|&id| dialog.controls[c].id == Some(id)) else {
                    return Outcome::Stay;
                };
                let chosen = view.chosen(c) == 0;
                cx.state.sponsor_comparison.get_or_insert_default().counted[k] = chosen;
                self.show(cx, view);
                Outcome::Stay
            }
            // `FUN_005747af`: the rounds won.
            Target::Spin { control: c, .. } if dialog.controls[c].id == Some(ROUNDS_SPIN) => {
                let at = view.value(c).map_or(0, |v| v.value);
                cx.state.sponsor_comparison.get_or_insert_default().rounds = at as i16;
                set(view, dialog, ROUNDS_FIGURE, at.to_string());
                self.show(cx, view);
                Outcome::Stay
            }
            Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

impl SponsorComparison {
    /// The four columns (`FUN_00574298`, `FUN_00574326`).
    fn show(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let comparison = cx.state.sponsor_comparison.unwrap_or_default();
        for (offer, ids) in self.offers.iter().zip(COMPARED_COLUMNS) {
            let Some(offer) = offer else {
                for id in ids {
                    set(view, dialog, id, String::new());
                }
                continue;
            };
            for (k, &id) in ids[..7].iter().enumerate() {
                let title_or_place = k == a3_core::start_offers::TITLE_SUM || k == a3_core::start_offers::EUROPEAN_PLACE_SUM;
                if self.amateurs && title_or_place {
                    set(view, dialog, id, NOT_HAD.to_owned());
                    continue;
                }
                set(view, dialog, id, money(game, offer.sums[k].into()));
                if let Some(text) = control(dialog, id).and_then(|c| view.static_mut(c)) {
                    text.ink = Some(if comparison.counted[k] { COUNTED_INK } else { UNCOUNTED_INK });
                }
            }
            let most = a3_core::start_offers::compared_most(&offer.sums, &comparison, self.amateurs);
            set(view, dialog, ids[7], format!("{} %", offer.cut));
            set(view, dialog, ids[8], offer.years.to_string());
            set(view, dialog, ids[9], money(game, most.into()));
        }
    }
}

/// A club's main sponsor number (club +0x4ea), whose logo `FUN_006960ed`
/// draws.
pub(crate) fn club_sponsor(team: &a3_core::records::Team) -> i16 {
    team.get::<i16>(SPONSOR + CLUB_TO_TEAM)
}

/// A sponsor's logo (`FUN_006960ed`), drawn as it is.
pub(crate) fn sponsor_logo(view: &mut View, dialog: &Dialog, id: u16, number: i16) {
    let logo = if number > LAST_LOGO { NO_LOGO } else { number };
    if let Some(bitmap) = control(dialog, id).and_then(|c| view.bitmap_mut(c)) {
        bitmap.picture =
            Some(Picture { black_clear: false, ..Picture::file(format!("{LOGO}{logo}.bmp")) });
    }
}

/// The main sponsor's contract (dialog 246, `CSponsorAktuellerVertrag`;
/// KALKULATION.md §4.1): its amounts, the relegation cut, the term, the
/// most it can pay and the sponsor pool; it writes nothing.
#[derive(Default)]
pub struct SponsorContract;

const SPONSOR_CONTRACT: u16 = 246;
/// The contract's amounts (club +0x510 …) and their figures (0x889778):
/// the base, title or promotion, international, the cup won, each cup
/// round, the European cup won, the attendance bonus.
const CONTRACT_FIGURES: [(usize, u16); 7] = [
    (0x510, 3412),
    (0x514, 3414),
    (0x518, 3415),
    (0x51c, 3418),
    (0x520, 3417),
    (0x524, 3419),
    (0x528, 3413),
];
const TITLE: usize = 0x514;
const INTERNATIONAL: usize = 0x518;
const CUP_ROUND: usize = 0x520;
/// The most counts five cup rounds.
const CUP_ROUNDS: i32 = 5;
/// The relegation cut in percent, the term, the most it pays.
const RELEGATION_CUT: (usize, u16) = (0x50a, 3416);
const TERM_FIGURE: u16 = 3420;
const MOST_FIGURE: u16 = 3421;
/// The attendance the bonus asks for, in its label.
const ATTENDANCE_LABEL: u16 = 3403;
const ATTENDANCE: usize = 0x52c;
const POOL_LABEL: u16 = 3424;
const CONTRACT_POOL_FIGURE: u16 = 3425;
const CONTRACT_LOGO: u16 = 3423;
/// The title row, hidden for a club with a professional club above it.
const TITLE_ROW: [u16; 2] = [3404, 3414];

impl Screen for SponsorContract {
    fn ids(&self) -> &[u16] {
        &[SPONSOR_CONTRACT]
    }

    /// `0x571911`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let club = |o: usize| team.get::<i32>(o + CLUB_TO_TEAM);
        let mut most = 0i32;
        for (o, id) in CONTRACT_FIGURES {
            set(view, dialog, id, money(game, club(o).into()));
            let counted = match o {
                TITLE if club(INTERNATIONAL) >= club(TITLE) => 0,
                INTERNATIONAL if club(TITLE) > club(INTERNATIONAL) => 0,
                CUP_ROUND => club(o).wrapping_mul(CUP_ROUNDS),
                _ => club(o),
            };
            most = most.wrapping_add(counted);
        }
        let cut = team.get::<u8>(RELEGATION_CUT.0 + CLUB_TO_TEAM);
        set(view, dialog, RELEGATION_CUT.1, format!("{cut} %"));
        set(
            view,
            dialog,
            TERM_FIGURE,
            years_text(cx, team.get::<u8>(CONTRACT_YEARS + CLUB_TO_TEAM)),
        );
        set(view, dialog, MOST_FIGURE, money(game, most.into()));
        let printf = super::finances::printf;
        for (id, arg) in [
            (ATTENDANCE_LABEL, club(ATTENDANCE)),
            (POOL_LABEL, i32::from(team.get::<i16>(PLANNED_MEMBERS + CLUB_TO_TEAM))),
        ] {
            if let Some(c) = control(dialog, id) {
                let own = &dialog.controls[c].text;
                let text =
                    if id == POOL_LABEL { format!("{own} ({arg}):") } else { printf(own, &[&arg]) };
                view.set_text(c, text);
            }
        }
        let members = i32::from(team.get::<i16>(PLANNED_MEMBERS + CLUB_TO_TEAM));
        set(
            view,
            dialog,
            CONTRACT_POOL_FIGURE,
            money(game, members.wrapping_mul(club(FEE)).into()),
        );
        sponsor_logo(view, dialog, CONTRACT_LOGO, team.get::<i16>(SPONSOR + CLUB_TO_TEAM));
        // `FUN_0063e7cf`: a club of a country played, below a professional
        // one (team +0x873).
        if records.globals.played(i16::from(team.country())) && team.linked()[1] >= 0 {
            for id in TITLE_ROW {
                if let Some(c) = control(dialog, id) {
                    view.controls[c].hidden = true;
                }
            }
        }
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if crate::controls::button::is_ok(&cx.dialog.controls[c]) => {
                Outcome::Close(Reply::Ok)
            }
            _ => Outcome::Stay,
        }
    }
}

/// The merchandise (dialog 115, §5.1): the planned and the actual income,
/// the agencies' offers the season start made (for the plan only) and
/// one's own range. For the plan the slider sets the plan's merchandise
/// income at once, and an offer's Details open its talks (112).
#[derive(Default)]
pub struct Merchandise {
    planning: bool,
}

const MERCHANDISE: u16 = 115;
const AGENCY_HEADING: u16 = 2213;
const AGENCY_NAMES_AT: [u16; 2] = [2205, 2206];
const AGENCY_TERMS: [u16; 2] = [2207, 2208];
const AGENCY_DETAILS: [u16; 2] = [6020, 6021];
const PLANNED_FIGURE: u16 = 2216;
const ACTUAL_FIGURE: u16 = 6019;
const MERCHANDISE_SLIDER: u16 = 2203;
const RANGE_DETAILS: u16 = 2204;
const MERCHANDISE_OK: u16 = 2214;
const CONTRACT_RUNS: u16 = 4621;
/// An offer's term: "%1 Jahre, je %2", "1 Jahr, %1".
const TERM_YEARS: u16 = 1008;
const TERM_YEAR: u16 = 1009;
/// The merchandise in the plan and as booked; an agency's: which one
/// (from 1), its years, its sum.
const MERCHANDISE_INCOME: usize = 0xe4;
const AGENCY: usize = 0x5a8;
const AGENCY_YEARS: usize = 0x5a9;
const AGENCY_SUM: usize = 0x5ac;
/// The slider's steps in thousands (0x883598, `FUN_005c690b`,
/// `FUN_005c69c9`), to 50 Mio.
const MERCHANDISE_STEPS: [(i32, i32); 7] =
    [(10, 1), (50, 5), (100, 10), (1000, 20), (5000, 100), (50_000, 500), (-1, 1000)];
const MERCHANDISE_MOST: i32 = 50_000;
const THOUSAND: u32 = 1000;

/// An agency's term and sum a year (`0x4e2886`, `FUN_004e713c`).
fn term_text(cx: &Cx, years: u8, sum: i32) -> String {
    let sum = money(cx.game, sum.into());
    if years < 2 {
        cx.game.text(TERM_YEAR).replace("%1", &sum)
    } else {
        cx.game.text(TERM_YEARS).replace("%1", &years.to_string()).replace("%2", &sum)
    }
}

fn agency_name(cx: &Cx, agency: u8) -> Option<String> {
    agency.checked_sub(1).map(|k| cx.game.text(AGENCY_NAMES + u16::from(k)).to_owned())
}

impl Merchandise {
    /// The agencies (`FUN_004e713c`): from the finances none; for the
    /// plan the season start's two offers, an agency's name when drawn,
    /// its term and sum (shown rounded) while it stands, else "---" and
    /// its Details shut; with an agency signed in here its contract
    /// alone, the range's Details and the slider gone. Then the actual
    /// income (`FUN_004e79c9`): the agency's sum, else the booked.
    fn fill(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(team) = own_team(cx) else { return };
        let years = team.get::<u8>(AGENCY_YEARS + CLUB_TO_TEAM);
        if years != 0 {
            set(view, dialog, AGENCY_HEADING, game.text(CONTRACT_RUNS).to_owned());
            if let Some(name) = agency_name(cx, team.get::<u8>(AGENCY + CLUB_TO_TEAM)) {
                set(view, dialog, AGENCY_NAMES_AT[0], name);
            }
            let sum = team.get::<i32>(AGENCY_SUM + CLUB_TO_TEAM);
            set(view, dialog, AGENCY_TERMS[0], term_text(cx, years, sum));
            set(view, dialog, AGENCY_NAMES_AT[1], LOWER.to_owned());
            set(view, dialog, AGENCY_TERMS[1], LOWER.to_owned());
            for id in AGENCY_DETAILS.into_iter().chain([RANGE_DETAILS]) {
                lower_button(view, dialog, id);
            }
            if let Some(c) = control(dialog, MERCHANDISE_SLIDER) {
                view.controls[c].hidden = true;
            }
        } else if !self.planning {
            for id in AGENCY_NAMES_AT.into_iter().chain(AGENCY_TERMS) {
                set(view, dialog, id, LOWER.to_owned());
            }
            for id in AGENCY_DETAILS {
                lower_button(view, dialog, id);
            }
        } else {
            let offers = cx.state.records.as_ref().map(|r| r.agency_offers).unwrap_or_default();
            for (k, offer) in offers.iter().enumerate() {
                if let Some(name) = agency_name(cx, offer.agency) {
                    set(view, dialog, AGENCY_NAMES_AT[k], name);
                }
                if offer.years != 0 {
                    let sum = a3_core::agencies::shown_sum(offer);
                    set(view, dialog, AGENCY_TERMS[k], term_text(cx, offer.years, sum));
                } else {
                    set(view, dialog, AGENCY_TERMS[k], LOWER.to_owned());
                    lower_button(view, dialog, AGENCY_DETAILS[k]);
                }
            }
        }
        let actual = if years != 0 {
            team.get::<i32>(AGENCY_SUM + CLUB_TO_TEAM)
        } else {
            Accounts::booked(team).i32_(MERCHANDISE_INCOME)
        };
        set(view, dialog, ACTUAL_FIGURE, money(game, actual.into()));
    }
}

impl Screen for Merchandise {
    fn ids(&self) -> &[u16] {
        &[MERCHANDISE]
    }

    /// `0x4e6d3c`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        open_calculation(cx, view, &[MERCHANDISE_SLIDER]);
        let Some(team) = own_team(cx) else { return };
        let planned = Accounts::plan(team).i32_(MERCHANDISE_INCOME);
        set(view, dialog, PLANNED_FIGURE, money(game, planned.into()));
        // For the plan the slider at the planned income's step (an
        // unsigned division).
        self.planning = args == Args::Plan;
        if self.planning {
            let most = super::poaching::step_of(&MERCHANDISE_STEPS, MERCHANDISE_MOST);
            let at = super::poaching::step_of(&MERCHANDISE_STEPS, (planned as u32 / THOUSAND) as i32);
            plan_control(view, dialog, MERCHANDISE_SLIDER, (0, most), at);
        }
        self.fill(cx, view);
        mark_inert(view, dialog, |_| true);
    }

    /// An offer's talks over (`0x4e7821`, `0x4e78c9`): signed, the plan's
    /// merchandise income nought; either way the agencies anew.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        if reply == Reply::Ok
            && let Some(team) = own_team_mut(cx)
        {
            team.put::<i32>(plan_at(MERCHANDISE_INCOME), 0);
        }
        self.fill(cx, view);
        Outcome::Stay
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        // The slider (`0x4e70bd`): the plan's merchandise income at its
        // step, into the club at once.
        if let Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c) =
            target
            && cx.dialog.controls[c].id == Some(MERCHANDISE_SLIDER)
        {
            let at = view.value(c).map_or(0, |v| v.value);
            let income = super::poaching::amount_at(&MERCHANDISE_STEPS, at).wrapping_mul(THOUSAND as i32);
            if let Some(team) = own_team_mut(cx) {
                team.put::<i32>(plan_at(MERCHANDISE_INCOME), income);
            }
            set(view, cx.dialog, PLANNED_FIGURE, money(cx.game, income.into()));
            return Outcome::Stay;
        }
        if let Target::Button(c) = target {
            match cx.dialog.controls[c].id {
                Some(MERCHANDISE_OK) => return Outcome::Close(Reply::Ok),
                // An offer's Details, for the plan while it stands.
                Some(id) if self.planning && !agency_engaged(cx) && AGENCY_DETAILS.contains(&id) => {
                    let k = usize::from(id == AGENCY_DETAILS[1]);
                    if cx.state.records.as_ref().is_some_and(|r| r.agency_offers[k].years != 0) {
                        return Outcome::Popup(a3_core::cycle::Request::with(AGENCY_TALKS, Args::Offer(k)));
                    }
                }
                // The own range (`0x4e6f98`), while no agency has it.
                Some(RANGE_DETAILS) if !agency_engaged(cx) => {
                    return Outcome::Popup(a3_core::cycle::Request::new(
                        super::merchandise::MERCHANDISE_RANGE,
                    ));
                }
                _ => {}
            }
        }
        carousel_input(cx, view, target).unwrap_or(Outcome::Stay)
    }
}

/// An agency has taken the merchandise on (dialog 130, §5.2): which, and
/// for how long — the sum the game passes along has no place in the text.
#[derive(Default)]
pub struct AgencyEngaged;

pub(crate) const AGENCY_ENGAGED: u16 = 130;
const ENGAGED_AGENCY: u16 = 2384;
const ENGAGED_TERM: u16 = 2385;
const AGENCY_NAMES: u16 = 1627;

impl Screen for AgencyEngaged {
    fn ids(&self) -> &[u16] {
        &[AGENCY_ENGAGED]
    }

    /// `0x4e2384`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let Some(team) = own_team(cx) else { return };
        let agency = team.get::<u8>(AGENCY + CLUB_TO_TEAM);
        let years = team.get::<u8>(AGENCY_YEARS + CLUB_TO_TEAM);
        if let Some(k) = agency.checked_sub(1) {
            set(view, dialog, ENGAGED_AGENCY, cx.game.text(AGENCY_NAMES + u16::from(k)).to_owned());
        }
        if let Some(c) = control(dialog, ENGAGED_TERM) {
            let text = super::finances::printf(&dialog.controls[c].text, &[&years_text(cx, years)]);
            view.set_text(c, text);
        }
        super::popups::ball(view, cx);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if crate::controls::button::is_ok(&cx.dialog.controls[c]) => {
                Outcome::Close(Reply::Ok)
            }
            _ => Outcome::Stay,
        }
    }
}

/// Whether an agency has the merchandise: its row then shows 130 when
/// opened and is stepped past when paged to.
fn agency_engaged(cx: &Cx) -> bool {
    own_team(cx).is_some_and(|t| t.get::<i8>(AGENCY_YEARS + CLUB_TO_TEAM) > 0)
}

/// The talks with an agency about its offer (dialog 112,
/// `CKalkFanagenturVerhandeln`, ctor `0x4e25ea(club, offer, 0)`): its name,
/// term and sum; Verhandeln a round of talks, Annehmen the contract, the
/// button below them leaves. A firm's offer for boards is talked over in
/// it too (`CKalkBandenVerhandeln`, ctor `0x4e024a`, from 111's list):
/// its name, how many boards, the term and the sum, the caption left
/// blank; Annehmen closes with 1, a firm leaving with 10.
#[derive(Default)]
pub struct AgencyTalks {
    offer: usize,
    /// Whether the offer is a firm's for boards.
    board: bool,
    /// The reply the talks close with once the popup over them is shut.
    ending: Option<Reply>,
}

pub(crate) const AGENCY_TALKS: u16 = 112;
const TALKS_CAPTION: u16 = 4620;
const TALKS_AGENCY: u16 = 2180;
const TALKS_TERM: u16 = 2182;
const TALKS_BLANKS: [u16; 2] = [2181, 2183];
const TALKS_NEGOTIATE: u16 = 2177;
const TALKS_ACCEPT: u16 = 2178;
const TALKS_LEAVE: u16 = 2179;
const NO_MORE_TALKS: u16 = 3126;
/// A firm's words: "%d Banden", "1 Bande", "%1 Jahre", "1 Jahr", "pro
/// Jahr %s".
const BOARDS_TEXT: u16 = 2787;
const ONE_BOARD: u16 = 2788;
const YEARS_TEXT: u16 = 1006;
const ONE_YEAR: u16 = 1007;
const PER_YEAR: u16 = 3125;

impl AgencyTalks {
    /// `0x4e2886`: the name and the term, the sum rounded; a firm's
    /// (`FUN_004e0614`): its name, "%d Banden" or "1 Bande", "%1 Jahre"
    /// or "1 Jahr", the sum rounded, "pro Jahr %s" beyond a year.
    fn fill(&self, cx: &Cx, view: &mut View) {
        if self.board {
            let (game, dialog) = (cx.game, cx.dialog);
            let Some(records) = cx.state.records.as_ref() else { return };
            let Some(b) = records.start_offers.boards.get(self.offer) else { return };
            set(view, dialog, TALKS_AGENCY, records.sponsor_name(i16::from(b.number)).unwrap_or_default());
            let count = if b.count > 1 {
                super::finances::printf(game.text(BOARDS_TEXT), &[&b.count])
            } else {
                game.text(ONE_BOARD).to_owned()
            };
            set(view, dialog, TALKS_BLANKS[0], count);
            let years = if b.years > 1 {
                game.text(YEARS_TEXT).replace("%1", &b.years.to_string())
            } else {
                game.text(ONE_YEAR).replace("%1", " ")
            };
            set(view, dialog, TALKS_TERM, years);
            let sum = money(game, a3_core::agencies::shown(b.sum).into());
            let sum = if b.years > 1 { super::finances::printf(game.text(PER_YEAR), &[&sum]) } else { sum };
            set(view, dialog, TALKS_BLANKS[1], sum);
            return;
        }
        let Some(offer) = cx.state.records.as_ref().map(|r| r.agency_offers[self.offer]) else { return };
        if let Some(name) = agency_name(cx, offer.agency) {
            set(view, cx.dialog, TALKS_AGENCY, name);
        }
        let term = term_text(cx, offer.years, a3_core::agencies::shown_sum(&offer));
        set(view, cx.dialog, TALKS_TERM, term);
    }
}

impl Screen for AgencyTalks {
    fn ids(&self) -> &[u16] {
        &[AGENCY_TALKS]
    }

    /// `0x4e2770`: the caption its own text, the boards' two lines blank.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        (self.offer, self.board) = match args {
            Args::Offer(k) => (k.min(1), false),
            Args::Record(k) => (usize::from(k), true),
            _ => (0, false),
        };
        self.ending = None;
        let dialog = cx.dialog;
        if !self.board {
            set(view, dialog, CAPTION_ID, cx.game.text(TALKS_CAPTION).to_owned());
            for id in TALKS_BLANKS {
                set(view, dialog, id, String::new());
            }
        }
        self.fill(cx, view);
        mark_inert(view, dialog, |t| {
            matches!(t, Target::Button(c) if matches!(dialog.controls[c].id,
                Some(TALKS_NEGOTIATE | TALKS_ACCEPT | TALKS_LEAVE)))
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Button(c) = target else { return Outcome::Stay };
        match cx.dialog.controls[c].id {
            Some(TALKS_LEAVE) => Outcome::Close(Reply::Cancel),
            Some(TALKS_ACCEPT) if self.board => Outcome::Close(Reply::Ok),
            // A round with a firm (`FUN_004e0415`); one leaving says so
            // and the talks close with 10.
            Some(TALKS_NEGOTIATE) if self.board => {
                let skill = own_skill(cx);
                let state = &mut *cx.state;
                let (Some(records), Some(season)) = (state.records.as_mut(), state.season.as_mut()) else {
                    return Outcome::Stay;
                };
                let Some(offer) = records.start_offers.boards.get_mut(self.offer) else { return Outcome::Stay };
                match a3_core::boards::talk(offer, skill, &mut season.random) {
                    a3_core::boards::Round::Left => {
                        self.ending = Some(Reply::Choice(TALKS_LEFT));
                        Outcome::Popup(a3_core::cycle::Request::with(
                            a3_core::cycle::dialogs::NOTICE,
                            Args::Text(NO_MORE_TALKS),
                        ))
                    }
                    a3_core::boards::Round::Raised => {
                        self.fill(cx, view);
                        Outcome::Stay
                    }
                    a3_core::boards::Round::None => Outcome::Stay,
                }
            }
            // `0x4e2854` → `0x4e29e8`: signed and told so (108), then
            // closed as taken.
            Some(TALKS_ACCEPT) => {
                let Some(offer) = cx.state.records.as_ref().map(|r| r.agency_offers[self.offer]) else {
                    return Outcome::Close(Reply::Ok);
                };
                if offer.years == 0 {
                    return Outcome::Close(Reply::Ok);
                }
                if let Some(team) = own_team_mut(cx) {
                    a3_core::agencies::sign(team, &offer);
                }
                self.ending = Some(Reply::Ok);
                Outcome::Popup(a3_core::cycle::Request::with(AGENCY_SIGNED, Args::Offer(self.offer)))
            }
            // `0x4e2871` → `0x4e2afc(2)`: a round; an agency gone says
            // so and the talks close.
            Some(TALKS_NEGOTIATE) => {
                let state = &mut *cx.state;
                let (Some(records), Some(season)) = (state.records.as_mut(), state.season.as_mut()) else {
                    return Outcome::Stay;
                };
                let offer = &mut records.agency_offers[self.offer];
                let standing = offer.years != 0;
                if !a3_core::agencies::negotiate(offer, &mut season.random) && standing {
                    self.ending = Some(Reply::Cancel);
                    self.fill(cx, view);
                    return Outcome::Popup(a3_core::cycle::Request::with(
                        a3_core::cycle::dialogs::NOTICE,
                        Args::Text(NO_MORE_TALKS),
                    ));
                }
                self.fill(cx, view);
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    fn answer(&mut self, _: &mut Cx, _: &mut View, _: Reply) -> Outcome {
        self.ending.take().map_or(Outcome::Stay, Outcome::Close)
    }
}

/// The agency's contract signed (dialog 108, `CKalkAgenturPerfekt`,
/// OnInitDialog `0x4de9bf` with +0xbd0 nought): its own text with the
/// agency's name — a fan article agency's offer's, or a boards agency's
/// by its number —, the ball turning; OK leaves. With +0xbd0 set, for an
/// outfitter, text 5070 with the outfitter's name (`FUN_00732da7`).
#[derive(Default)]
pub struct AgencySigned;

pub(crate) const AGENCY_SIGNED: u16 = 108;
const SIGNED_TEXT: u16 = 2126;

impl Screen for AgencySigned {
    fn ids(&self) -> &[u16] {
        &[AGENCY_SIGNED]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let records = cx.state.records.as_ref();
        let (format, name) = match args {
            Args::Record(number) => (None, agency_name(cx, number as u8)),
            Args::RecordAt(text, number, _) => {
                (Some(text), records.and_then(|r| r.outfitter_name(i16::from(number))))
            }
            Args::Offer(k) => (None, agency_name(cx, records.map_or(0, |r| r.agency_offers[k.min(1)].agency))),
            _ => (None, agency_name(cx, records.map_or(0, |r| r.agency_offers[0].agency))),
        };
        if let (Some(c), Some(name)) = (control(dialog, SIGNED_TEXT), name) {
            let format = format.map_or(dialog.controls[c].text.as_str(), |t| cx.game.text(t));
            let text = super::finances::printf(format, &[&name]);
            view.set_text(c, text);
        }
        super::popups::ball(view, cx);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id.is_some() => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

/// The boards' calculation (dialog 111, `CKalkBandenwerbung`, ctor
/// `0x4e0a0a`; §4.1's 5732), opened for the plan from the sponsors'
/// boards Details while no agency has them: the two boards agencies'
/// offers the season start made, each talked over (Verhandeln) or signed
/// (Annehmen, 108, the dialog then closed) in place while no board is
/// let one by one; the boards let one by one and, below a line, the
/// firms' offers, a firm's row opening its talks (112) — taken into a
/// free board, or gone once the firm leaves them; how many boards are
/// free, let and let beyond the season, what they bring, on average,
/// and what the scoreboard brings a season.
#[derive(Default)]
pub struct BoardsCalc {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The firm's offer whose talks are open.
    talking: Option<usize>,
    /// The reply the dialog closes with once the popup over it is shut.
    ending: Option<Reply>,
}

pub(crate) const BOARDS_CALC: u16 = 111;
const BOARD_AGENCY_TERMS: [u16; 2] = [2153, 2154];
const BOARD_AGENCY_NAMES: [u16; 2] = [2155, 2156];
const BOARD_NEGOTIATE: [u16; 2] = [2149, 2150];
const BOARD_ACCEPT: [u16; 2] = [2151, 2152];
const BOARD_LIST: u16 = 2172;
/// Free, let, let beyond the season; what they bring, on average, the
/// scoreboard a season.
const BOARD_COUNTS: [u16; 3] = [2166, 2167, 2168];
const BOARD_INCOME: u16 = 2169;
const BOARD_AVERAGE: u16 = 2170;
const BOARD_SCOREBOARD: u16 = 2171;
/// The line between the boards let and the offers (`0x883340`).
const BOARD_LINE: &str = "--------------------------------------------------------------------";
const MONTHS: i32 = 12;

/// A boards agency's name (`FUN_00732d1c`): the agencies' texts, nothing
/// past the ten.
fn ten_names(number: u8, name: impl Fn(u8) -> Option<String>) -> String {
    if (1..=10).contains(&number) { name(number).unwrap_or_default() } else { String::new() }
}

/// The human manager's skill (`FUN_0040a0c5` on a human club: his
/// standing, `FUN_006a61e5`).
fn own_skill(cx: &Cx) -> i64 {
    let (Some(season), Some(records)) = (cx.state.season.as_ref(), cx.state.records.as_ref()) else { return 0 };
    records.human_slot(season.current).and_then(|m| records.managers.get(m)).map_or(0, |m| i64::from(m.standing()))
}

/// The club's team index, to borrow it beside the season start's offers.
fn own_at(cx: &Cx) -> Option<usize> {
    super::finances::own_index(cx.game, cx).map(|(_, i)| i)
}

impl BoardsCalc {
    /// The list and the figures (`FUN_004e1178`: `FUN_004e12e9`,
    /// `FUN_004e11f1`), then the agencies (`FUN_004e162e`).
    fn refill(&self, cx: &Cx, view: &mut View, first: bool) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let agency = a3_core::boards::agency(team).years != 0;
        let tally = a3_core::boards::tally(team);
        let name = |n: u8| records.sponsor_name(i16::from(n)).unwrap_or_default();
        let mut rows = Vec::new();
        let mut keys = Vec::new();
        if !agency {
            for b in a3_core::boards::slots(team).iter().filter(|b| b.years != 0) {
                rows.push(format!("{}\t{}\t{}\t{}", name(b.number), b.count, b.years, money(game, b.sum.into())));
                keys.push(0);
            }
            if tally.sold != 0 {
                rows.push(BOARD_LINE.to_owned());
                keys.push(0);
            }
            for (k, b) in a3_core::boards::standing(&records.start_offers.boards).enumerate() {
                let sum = a3_core::agencies::shown(b.sum);
                rows.push(format!("{}\t{}\t{}\t{}", name(b.number), b.count, b.years, money(game, sum.into())));
                keys.push(k + 1);
            }
        }
        if let Some(list) = control(dialog, BOARD_LIST).and_then(|c| view.list_mut(c)) {
            list.rows = rows;
            list.keys = keys;
            list.selected = None;
            list.scroll = 0;
        }
        let counts = [a3_core::boards::SLOTS as i32 - tally.sold, tally.sold, tally.beyond];
        for (id, n) in BOARD_COUNTS.into_iter().zip(counts) {
            set(view, dialog, id, n.to_string());
        }
        set(view, dialog, BOARD_INCOME, money(game, tally.income.into()));
        let average =
            if tally.sold == 0 { "0".to_owned() } else { money(game, (tally.income / tally.sold).into()) };
        set(view, dialog, BOARD_AVERAGE, average);
        let month = super::finances::own_index(game, cx)
            .map_or(0, |(r, i)| a3_core::forecast::perimeter(r, i, &game.rules.forecast));
        set(view, dialog, BOARD_SCOREBOARD, money(game, month.wrapping_mul(MONTHS).into()));
        self.agencies(cx, view, first);
    }

    /// The agencies (`FUN_004e162e`): with an agency signed its contract
    /// alone; for the plan the two offers — on opening, or while no
    /// board is let one by one, the name and the term (one year's text
    /// below two years, even with none), "---" once a board is let; an
    /// offer without years or with a board let has its buttons shut.
    fn agencies(&self, cx: &Cx, view: &mut View, first: bool) {
        let dialog = cx.dialog;
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let agency = a3_core::boards::agency(team);
        let any = a3_core::boards::any_let(team);
        let name = |n: u8| ten_names(n, |n| agency_name(cx, n));
        if agency.years != 0 {
            set(view, dialog, BOARD_AGENCY_NAMES[0], name(agency.number));
            set(view, dialog, BOARD_AGENCY_TERMS[0], term_text(cx, agency.years, agency.sum));
            for id in BOARD_ACCEPT.into_iter().chain(BOARD_NEGOTIATE) {
                lower_button(view, dialog, id);
            }
            set(view, dialog, BOARD_AGENCY_TERMS[1], String::new());
            set(view, dialog, BOARD_AGENCY_NAMES[1], String::new());
        } else if !self.plan {
            for id in BOARD_AGENCY_NAMES {
                set(view, dialog, id, LOWER.to_owned());
            }
        } else {
            for (k, offer) in records.start_offers.board_agencies.iter().enumerate() {
                if first || !any {
                    set(view, dialog, BOARD_AGENCY_NAMES[k], name(offer.number));
                    let sum = a3_core::agencies::shown(offer.sum);
                    set(view, dialog, BOARD_AGENCY_TERMS[k], term_text(cx, offer.years, sum));
                }
                if any {
                    set(view, dialog, BOARD_AGENCY_NAMES[k], LOWER.to_owned());
                    set(view, dialog, BOARD_AGENCY_TERMS[k], LOWER.to_owned());
                }
                if offer.years == 0 || any {
                    lower_button(view, dialog, BOARD_ACCEPT[k]);
                    lower_button(view, dialog, BOARD_NEGOTIATE[k]);
                }
            }
        }
    }
}

impl Screen for BoardsCalc {
    fn ids(&self) -> &[u16] {
        &[BOARDS_CALC]
    }

    /// `0x4e1063`: from the finances the buttons shut.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        self.plan = args == Args::Plan;
        (self.talking, self.ending) = (None, None);
        if !self.plan {
            for id in BOARD_NEGOTIATE.into_iter().chain(BOARD_ACCEPT) {
                lower_button(view, cx.dialog, id);
            }
        }
        self.refill(cx, view, true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            // A firm's row, for the plan (`OnSelChange_IDC_KALK_BAND_LISTE`):
            // its talks.
            Target::Row { control: c, row } if dialog.controls[c].id == Some(BOARD_LIST) && self.plan => {
                let key = view.list(c).and_then(|l| l.keys.get(row)).copied().unwrap_or(0);
                if let Some(k) = key.checked_sub(1) {
                    self.talking = Some(k);
                    return Outcome::Popup(a3_core::cycle::Request::with(AGENCY_TALKS, Args::Record(k as u16)));
                }
                Outcome::Stay
            }
            Target::Button(c) => match dialog.controls[c].id {
                // A round with an agency (`FUN_004e1fd9(.., 2)`); one gone
                // says so (3126).
                Some(id) if BOARD_NEGOTIATE.contains(&id) => {
                    let k = usize::from(id == BOARD_NEGOTIATE[1]);
                    let state = &mut *cx.state;
                    let (Some(records), Some(season)) = (state.records.as_mut(), state.season.as_mut()) else {
                        return Outcome::Stay;
                    };
                    let offer = &mut records.start_offers.board_agencies[k];
                    let standing = offer.years != 0;
                    if !a3_core::boards::negotiate_agency(offer, &mut season.random) && standing {
                        return Outcome::Popup(a3_core::cycle::Request::with(
                            a3_core::cycle::dialogs::NOTICE,
                            Args::Text(NO_MORE_TALKS),
                        ));
                    }
                    if standing {
                        self.agencies(cx, view, false);
                    }
                    Outcome::Stay
                }
                // An agency signed (`FUN_004e217c`), told so (108), the
                // dialog closed.
                Some(id) if BOARD_ACCEPT.contains(&id) => {
                    let k = usize::from(id == BOARD_ACCEPT[1]);
                    let Some(i) = own_at(cx) else { return Outcome::Stay };
                    let Some(records) = cx.state.records.as_mut() else { return Outcome::Stay };
                    let offer = &mut records.start_offers.board_agencies[k];
                    if !a3_core::boards::sign_agency(&mut records.teams[i], offer) {
                        return Outcome::Stay;
                    }
                    self.ending = Some(Reply::Ok);
                    Outcome::Popup(a3_core::cycle::Request::with(AGENCY_SIGNED, Args::Record(offer.number.into())))
                }
                _ if crate::controls::button::is_ok(&dialog.controls[c]) => Outcome::Close(Reply::Ok),
                _ => Outcome::Stay,
            },
            _ => Outcome::Stay,
        }
    }

    /// A firm's talks over: signed (1) into a free board, left (10) its
    /// offer gone; or an agency's notice shut.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        if let Some(ending) = self.ending.take() {
            return Outcome::Close(ending);
        }
        let Some(k) = self.talking.take() else {
            self.agencies(cx, view, false);
            return Outcome::Stay;
        };
        if let (Some(i), true) = (own_at(cx), matches!(reply, Reply::Ok | Reply::Choice(TALKS_LEFT)))
            && let Some(records) = cx.state.records.as_mut()
        {
            let offers = &mut records.start_offers.boards;
            if reply == Reply::Ok {
                a3_core::boards::take(&mut records.teams[i], offers, k);
            } else {
                a3_core::boards::drop_offer(offers, k);
            }
        }
        self.refill(cx, view, false);
        Outcome::Stay
    }
}

/// What a firm's talks end with once it leaves them (`EndDialog(10)`).
const TALKS_LEFT: usize = 10;

/// The outfitter's calculation (dialog 490, `CKalkAusruester`, ctor
/// `0x4df53a`; §4.1's 6194), opened for the plan from the sponsors'
/// outfitter Details while the club has none: the two outfitters'
/// offers the season start made, each talked over (Verhandeln) or signed
/// (Annehmen, 108 in the outfitter's words, the dialog then closed);
/// an offer without years shows "-", its buttons shut.
#[derive(Default)]
pub struct OutfitterCalc {
    plan: bool,
    ending: Option<Reply>,
}

pub(crate) const OUTFITTER_CALC: u16 = 490;
const OUTFITTER_NEGOTIATE: [u16; 2] = [6183, 6184];
const OUTFITTER_ACCEPT: [u16; 2] = [6185, 6186];
const OUTFITTER_NAMES: [u16; 2] = [6187, 6188];
const OUTFITTER_TERMS: [u16; 2] = [6189, 6190];
/// "Der Vertrag mit dem Ausrüster %s ist damit perfekt." (108's
/// +0xbd0 set).
const OUTFITTER_SIGNED: u16 = 5070;
/// The term of an offer without years (`0x88327c`).
const NO_TERM: &str = "-";

impl OutfitterCalc {
    /// `FUN_004df961`.
    fn fill(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let name = |n: u8| ten_names(n, |n| records.outfitter_name(i16::from(n)));
        let signed = a3_core::boards::outfitter(team);
        if signed.years != 0 {
            set(view, dialog, OUTFITTER_NAMES[0], name(signed.number));
            set(view, dialog, OUTFITTER_TERMS[0], term_text(cx, signed.years, signed.sum));
            for id in OUTFITTER_ACCEPT.into_iter().chain(OUTFITTER_NEGOTIATE) {
                lower_button(view, dialog, id);
            }
            set(view, dialog, OUTFITTER_TERMS[1], String::new());
            set(view, dialog, OUTFITTER_NAMES[1], String::new());
        } else if !self.plan {
            for id in OUTFITTER_NAMES {
                set(view, dialog, id, LOWER.to_owned());
            }
        } else {
            for (k, offer) in records.start_offers.outfitters.iter().enumerate() {
                set(view, dialog, OUTFITTER_NAMES[k], name(offer.agency));
                let term = if offer.years == 0 {
                    lower_button(view, dialog, OUTFITTER_ACCEPT[k]);
                    lower_button(view, dialog, OUTFITTER_NEGOTIATE[k]);
                    NO_TERM.to_owned()
                } else {
                    term_text(cx, offer.years, a3_core::agencies::shown_sum(offer))
                };
                set(view, dialog, OUTFITTER_TERMS[k], term);
            }
        }
    }
}

impl Screen for OutfitterCalc {
    fn ids(&self) -> &[u16] {
        &[OUTFITTER_CALC]
    }

    /// `0x4df832`: from the finances the buttons shut.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        self.plan = args == Args::Plan;
        self.ending = None;
        if !self.plan {
            for id in OUTFITTER_NEGOTIATE.into_iter().chain(OUTFITTER_ACCEPT) {
                lower_button(view, cx.dialog, id);
            }
        }
        self.fill(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Button(c) = target else { return Outcome::Stay };
        match cx.dialog.controls[c].id {
            // A round (`FUN_004dff15(.., 2)`), as with a fan article agency.
            Some(id) if OUTFITTER_NEGOTIATE.contains(&id) => {
                let k = usize::from(id == OUTFITTER_NEGOTIATE[1]);
                let state = &mut *cx.state;
                let (Some(records), Some(season)) = (state.records.as_mut(), state.season.as_mut()) else {
                    return Outcome::Stay;
                };
                let offer = &mut records.start_offers.outfitters[k];
                let standing = offer.years != 0;
                if !a3_core::agencies::negotiate(offer, &mut season.random) && standing {
                    return Outcome::Popup(a3_core::cycle::Request::with(
                        a3_core::cycle::dialogs::NOTICE,
                        Args::Text(NO_MORE_TALKS),
                    ));
                }
                if standing {
                    self.fill(cx, view);
                }
                Outcome::Stay
            }
            // Signed (`FUN_004e00b8`), told so (108), the dialog closed.
            Some(id) if OUTFITTER_ACCEPT.contains(&id) => {
                let k = usize::from(id == OUTFITTER_ACCEPT[1]);
                let Some(i) = own_at(cx) else { return Outcome::Stay };
                let Some(records) = cx.state.records.as_mut() else { return Outcome::Stay };
                let offer = &mut records.start_offers.outfitters[k];
                if !a3_core::boards::sign_outfitter(&mut records.teams[i], offer) {
                    return Outcome::Stay;
                }
                self.ending = Some(Reply::Ok);
                Outcome::Popup(a3_core::cycle::Request::with(
                    AGENCY_SIGNED,
                    Args::RecordAt(OUTFITTER_SIGNED, offer.agency, 0),
                ))
            }
            Some(CANCEL) => Outcome::Close(Reply::Cancel),
            _ if crate::controls::button::is_ok(&cx.dialog.controls[c]) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }

    fn answer(&mut self, cx: &mut Cx, view: &mut View, _: Reply) -> Outcome {
        if let Some(ending) = self.ending.take() {
            return Outcome::Close(ending);
        }
        self.fill(cx, view);
        Outcome::Stay
    }
}

/// The team bonuses' calculation (dialog 118,
/// `CKalkulationMannschaftspraemie`), from the players' Details: the
/// points bonuses of the five place bands, the away surcharge, the sums
/// each man gets for the title (a promotion below the first league), a
/// European place and the last one, last season's beside the new
/// season's, the season's target and what the bonuses come to. For the
/// plan the spinners and the slider set them and OK writes them with the
/// plan's bonuses; from the finances they are hidden and OK writes
/// nothing.
#[derive(Default)]
pub struct TeamBonuses {
    /// Whether this is for the plan (`DAT_0089f034` set).
    plan: bool,
    /// The settings as the dialog's copy holds them (+0x2e78).
    settings: BonusSettings,
    /// The club below the first league (club +0x105 set).
    lower: bool,
    /// The club an amateur side (`FUN_0063e793`): the first two sums'
    /// spinners disabled.
    amateurs: bool,
}

pub(crate) const BONUS_CALC: u16 = 118;
/// The points bonuses' spinners (+0x520 to +0xb80), the new season's and
/// last season's figures and the bands' labels (`0x88387c`).
const ROW_SPINS: [u16; 5] = [2228, 2229, 2230, 2231, 2232];
const ROW_FIGURES: [u16; 5] = [2244, 2245, 2246, 2247, 2248];
const LAST_ROW_FIGURES: [u16; 5] = [2239, 2240, 2241, 2242, 2243];
const ROW_LABELS: [u16; 5] = [2249, 2250, 2251, 2252, 2253];
/// The three sums' spinners (+0xd18, +0xeb0, +0x1048), figures and last
/// season's; the first one's label.
const SUM_SPINS: [u16; 3] = [2233, 2234, 2235];
const SUM_FIGURES: [u16; 3] = [2260, 2261, 2262];
const LAST_SUM_FIGURES: [u16; 3] = [2257, 2258, 2259];
const TITLE_LABEL: u16 = 2254;
const SURCHARGE_SLIDER: u16 = 2269;
const SURCHARGE_FIGURE: u16 = 2270;
const GOAL_FIGURE: u16 = 2266;
const BONUS_TOTAL: u16 = 2268;
/// A points bonus counts in hundreds over a hundred steps
/// (`DAT_00a3b3fc`); the title's and the European place's in 5 000s, the
/// last one in thousands, over a hundred (`DAT_00a3b3cc`, `DAT_00a3b3e4`);
/// the surcharge in percent up to a hundred.
const ROW_UNIT: i32 = 100;
const ROW_STEPS: i32 = 99;
const SUM_UNITS: [i32; 3] = [5_000, 5_000, 1_000];
const SUM_STEPS: i32 = 100;
const SURCHARGE_MOST: i32 = 100;
/// "Platz %1 - %2", "Platz 1", "Aufstieg", the season targets' names.
const PLACES_TEXT: u16 = 1010;
const FIRST_PLACE_TEXT: u16 = 1011;
const PROMOTION_TEXT: u16 = 1096;
const GOAL_TEXTS: u16 = 1069;
const GOALS: i8 = 12;
/// The season's target (club +0x10c) in the team record.
const GOAL_AT: usize = 0x135;
/// Last season's block (club +0x5f8) holds the season block's fields
/// (club +0x210 on) this much further, in the club's extra data.
const LAST_BLOCK: usize = 0x5f8 - 0x210;
/// The place bands' first table row by the country's league system
/// (`DAT_0089dd50`), the level added (`DAT_00ae5d0c`, club +0x105).
const BAND_TABLE_ROWS: [usize; 12] = [0, 6, 10, 12, 14, 16, 17, 18, 19, 20, 21, 22];
/// Each row's five bands, first and last place (`DAT_008836b0`): -5 the
/// league's size, -4 and -3 two and three less, -2 and -1 past the
/// country's European places (`FUN_00424050`).
const PLACE_BANDS: [[(i16, i16); 5]; 23] = {
    const A: [(i16, i16); 5] = [(1, 1), (2, -1), (-2, 10), (11, 15), (16, 18)];
    const B: [(i16, i16); 5] = [(1, 3), (4, 6), (7, 10), (11, 14), (15, 18)];
    const C: [(i16, i16); 5] = [(1, 1), (2, 5), (6, 10), (11, 14), (15, 18)];
    const D: [(i16, i16); 5] = [(1, 2), (3, 6), (6, 12), (13, 21), (22, 24)];
    const E: [(i16, i16); 5] = [(1, 1), (2, -1), (-2, 10), (11, 14), (16, 18)];
    const F: [(i16, i16); 5] = [(1, 1), (2, -1), (-2, 12), (13, 19), (20, 22)];
    const G: [(i16, i16); 5] = [(1, 1), (2, -1), (-2, 8), (9, 10), (11, 12)];
    [
        A,
        B,
        C,
        C,
        C,
        C,
        [(1, 1), (2, -1), (-2, 11), (12, 17), (18, 20)],
        [(1, 2), (3, 6), (7, 12), (13, 21), (22, 24)],
        D,
        D,
        A,
        B,
        E,
        E,
        F,
        F,
        A,
        A,
        G,
        G,
        G,
        A,
        [(1, 1), (2, -1), (-2, 12), (13, -3), (-4, -5)],
    ]
};

/// The team bonuses' settings (club +0x5ba to +0x5d7): the five bands'
/// points bonuses, the away surcharge in percent, and the sums for the
/// title, a European place, a promotion and the last one.
#[derive(Clone, Copy, Default)]
pub(crate) struct BonusSettings {
    rows: [u16; 5],
    away: i16,
    sums: [i32; 4],
}

const BONUS_ROWS: usize = 0x5ba;
const AWAY_SURCHARGE: usize = 0x5c4;
const BONUS_SUMS: usize = 0x5c8;

impl BonusSettings {
    fn of(team: &a3_core::records::Team) -> Self {
        let at = |c: usize| c + CLUB_TO_TEAM;
        Self {
            rows: std::array::from_fn(|k| team.get::<u16>(at(BONUS_ROWS + 2 * k))),
            away: team.get::<i16>(at(AWAY_SURCHARGE)),
            sums: std::array::from_fn(|k| team.get::<i32>(at(BONUS_SUMS + 4 * k))),
        }
    }

    fn put(&self, team: &mut a3_core::records::Team) {
        let at = |c: usize| c + CLUB_TO_TEAM;
        for (k, &v) in self.rows.iter().enumerate() {
            team.put::<u16>(at(BONUS_ROWS + 2 * k), v);
        }
        team.put::<i16>(at(AWAY_SURCHARGE), self.away);
        for (k, &v) in self.sums.iter().enumerate() {
            team.put::<i32>(at(BONUS_SUMS + 4 * k), v);
        }
    }
}

impl TeamBonuses {
    /// The sum a spinner sets: the first the title's, below the first
    /// league the promotion's (+0x3230, +0x3238); a European place's; the
    /// last one (+0x323c).
    fn sum_at(&self, k: usize) -> usize {
        match k {
            0 if self.lower => 2,
            0 => 0,
            1 => 1,
            _ => 3,
        }
    }

    /// `FUN_004e9656` and `FUN_004e9afa`: the points bonuses, the three
    /// sums, the surcharge and what they come to (`FUN_0061f64f` on the
    /// dialog's copy).
    fn show(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let m = |v: i32| money(game, v.into());
        for (k, &id) in ROW_FIGURES.iter().enumerate() {
            set(view, dialog, id, m(self.settings.rows[k].into()));
        }
        for (k, &id) in SUM_FIGURES.iter().enumerate() {
            let v = if k == 1 && self.lower { 0 } else { self.settings.sums[self.sum_at(k)] };
            set(view, dialog, id, m(v));
        }
        set(view, dialog, SURCHARGE_FIGURE, format!("{}%", self.settings.away));
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        let mut copy = team.clone();
        self.settings.put(&mut copy);
        let teams = i32::from(a3_core::tickets::league_teams(records, team));
        set(view, dialog, BONUS_TOTAL, m(a3_core::finances::planned_bonuses(records, &copy, teams)));
    }

    /// A band's place as its label writes it (`0x4e8c65`).
    fn place(v: i16, size: i32, europe: i32) -> String {
        match v + 5 {
            0 => size.to_string(),
            1 => (size - 2).to_string(),
            2 => (size - 3).to_string(),
            3 | 4 => (europe - i32::from(v)).to_string(),
            _ => v.to_string(),
        }
    }
}

impl Screen for TeamBonuses {
    fn ids(&self) -> &[u16] {
        &[BONUS_CALC]
    }

    /// `FUN_004e8aaa`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        *self = Self { plan: args == Args::Plan, ..Self::default() };
        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else { return };
        self.settings = BonusSettings::of(team);
        self.lower = team.level() != 0;
        self.amateurs = team.linked()[0] >= 0;
        let m = |v: i32| money(game, v.into());
        // Last season's, from the block kept with the club (+0x5f8).
        let extra = super::finances::own_extra(game, cx).map(|(_, e)| e);
        let last16 = |c: usize| extra.map_or(0, |e| i32::from(e.get::<u16>(c + LAST_BLOCK - CLUB_TO_EXTRA)));
        let last32 = |c: usize| extra.map_or(0, |e| e.get::<i32>(c + LAST_BLOCK - CLUB_TO_EXTRA));
        for (k, &id) in LAST_ROW_FIGURES.iter().enumerate() {
            set(view, dialog, id, m(last16(BONUS_ROWS + 2 * k)));
        }
        // The bands by the country's league system and the level.
        let country = team.country();
        let system = usize::from(records.countries.cup_system(usize::from(country)));
        let row = BAND_TABLE_ROWS.get(system).map(|&r| r + usize::from(team.level()));
        let size = i32::from(a3_core::tickets::league_teams(records, team));
        let europe = a3_core::league::ranking(records, country);
        if let Some(bands) = row.and_then(|r| PLACE_BANDS.get(r)) {
            for (k, &(from, to)) in bands.iter().enumerate() {
                let text = if from == to {
                    game.text(FIRST_PLACE_TEXT).to_owned()
                } else {
                    game.text(PLACES_TEXT)
                        .replace("%1", &Self::place(from, size, europe))
                        .replace("%2", &Self::place(to, size, europe))
                };
                set(view, dialog, ROW_LABELS[k], text);
            }
        }
        let spin = |view: &mut View, id: u16, range: (i32, i32), at: i32| {
            let Some(c) = control(dialog, id) else { return };
            view.controls[c].hidden = !self.plan;
            if let Some(bar) = view.value_mut(c) {
                bar.range = range;
                bar.set(at);
            }
        };
        for (k, &id) in ROW_SPINS.iter().enumerate() {
            spin(view, id, (0, ROW_STEPS), i32::from(self.settings.rows[k]) / ROW_UNIT);
        }
        spin(view, SURCHARGE_SLIDER, (0, SURCHARGE_MOST), self.settings.away.into());
        // Below the first league the promotion's sum, no European place.
        let lasts = if self.lower {
            set(view, dialog, TITLE_LABEL, game.text(PROMOTION_TEXT).to_owned());
            [last32(0x5d0), 0, last32(0x5d4)]
        } else {
            [last32(0x5c8), last32(0x5cc), last32(0x5d4)]
        };
        for (k, &id) in LAST_SUM_FIGURES.iter().enumerate() {
            set(view, dialog, id, m(lasts[k]));
        }
        for (k, &id) in SUM_SPINS.iter().enumerate() {
            spin(view, id, (0, SUM_STEPS), self.settings.sums[self.sum_at(k)] / SUM_UNITS[k]);
        }
        if self.lower && let Some(c) = control(dialog, SUM_SPINS[1]) {
            view.controls[c].hidden = true;
        }
        let goal = team.get::<i8>(GOAL_AT);
        let name = if (0..GOALS).contains(&goal) {
            game.text(GOAL_TEXTS + goal as u16).to_owned()
        } else {
            goal.to_string()
        };
        set(view, dialog, GOAL_FIGURE, name);
        self.show(cx, view);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id;
        match target {
            // OK for the plan: the plan's bonuses (P +0x60) and the copy
            // back (`OnClicked_IDOK_004e9b42`).
            Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => {
                if self.plan {
                    let (settings, total) = (self.settings, {
                        let (Some(team), Some(records)) = (own_team(cx), cx.state.records.as_ref()) else {
                            return Outcome::Close(Reply::Ok);
                        };
                        let mut copy = team.clone();
                        self.settings.put(&mut copy);
                        let teams = i32::from(a3_core::tickets::league_teams(records, team));
                        a3_core::finances::planned_bonuses(records, &copy, teams)
                    });
                    if let Some(team) = own_team_mut(cx) {
                        settings.put(team);
                        team.put(plan_at(TEAM_BONUSES), total);
                    }
                }
                return Outcome::Close(Reply::Ok);
            }
            Target::Button(c) if id(c) == Some(CANCEL) => return Outcome::Close(Reply::Cancel),
            // A band's bonus in hundreds, no more than the band above's
            // and no less than the band below's (`FUN_004e9896`).
            Target::Spin { control: c, .. } if let Some(k) = ROW_SPINS.iter().position(|&s| id(c) == Some(s)) => {
                let rows = self.settings.rows;
                let mut v = view.value(c).map_or(0, |v| v.value) * ROW_UNIT;
                if k > 0 && i32::from(rows[k - 1]) < v {
                    v = rows[k - 1].into();
                }
                if k < 4 && v < i32::from(rows[k + 1]) {
                    v = rows[k + 1].into();
                }
                self.settings.rows[k] = v as u16;
                if let Some(bar) = view.value_mut(c) {
                    bar.set(v / ROW_UNIT);
                }
            }
            // A sum by its unit (`FUN_004e99ca`, `FUN_004e9a48`,
            // `FUN_004e9aa1`); an amateur side's first two disabled.
            Target::Spin { control: c, .. } if let Some(k) = SUM_SPINS.iter().position(|&s| id(c) == Some(s)) => {
                let at = self.sum_at(k);
                if self.amateurs && k < 2 {
                    if let Some(bar) = view.value_mut(c) {
                        bar.set(self.settings.sums[at] / SUM_UNITS[k]);
                    }
                    return Outcome::Stay;
                }
                self.settings.sums[at] = view.value(c).map_or(0, |v| v.value) * SUM_UNITS[k];
            }
            // The surcharge (`FUN_004e995c`).
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } | Target::SliderTrack(c)
                if id(c) == Some(SURCHARGE_SLIDER) =>
            {
                self.settings.away = view.value(c).map_or(0, |v| v.value) as i16;
            }
            _ => return Outcome::Stay,
        }
        self.show(cx, view);
        Outcome::Stay
    }
}
