//! A poaching talk on its day (dialog 319, `CVerhandlungAbwerbeversuch`,
//! `IDD_VERTRAGSVERLAENGERUNG_SPIELER_STANDARD`): another club's player and
//! the manager's club, his contract as it stands and the manager's offer
//! beside it, which starts as the same terms (`FUN_0076ad3b`). The offer's
//! spins and toggles change it; "Verhandeln" weighs it against his will to
//! leave, his face growing angrier as his patience runs out, till he agrees
//! or breaks the talk off. Still to come: the fill disabling "ab sofort"
//! (6004) when he may not come at once (L+0x98 0).
//!
//! It is also the extension talk with one of the manager's own,
//! booked with his board (`CVertragverlSpielerStd`, `FUN_0076b2ba`): his
//! contract beside fresh terms at his club's league, floored at his salary
//! and appearance bonus, the years by his age. Its fill writes a bare "-"
//! where the other talks name the start of the contract (`FUN_005c4e92`),
//! and "Zeitpunkt", "Spielerinfo" and "Gehälter" have no handler there.
//! Its "Verhandeln" (`FUN_005c54f4`) weighs the offer against his demand
//! till his patience runs out and the Flop dialog breaks the talk off;
//! agreed, the offer becomes his contract (`FUN_006fe7c8`), the club
//! books his signing fee and he earns it (`FUN_007062ad`), the Erfolg
//! dialog 317 names the man and his years, and its OK ends the talk
//! with OK.
//!
//! The same template is a human frame's turn in a purchase talk's rounds
//! (`CVertragsverhandlungMitSpieler`, message 0x9a code 3 by
//! `FUN_0076a19b`): the player's contract beside the terms his frame
//! stands on. Its "Abbrechen" (`FUN_005c23a3`) puts the frame out of the
//! rounds; its own "Verhandeln" (`FUN_005c1f8c`) and the offer's spins
//! are not built. The bidders' news (`FUN_005c05aa`) is: while a talk
//! stands in the state, the host dialog splashes it over itself, one at
//! a time (`super::talk_news`).

use a3_core::cycle::dialogs::POACHING_TALK;
use a3_core::transfers::TERMS;

use super::popups::{EXTENSION_EFOLG, EXTENSION_FLOP, NOTICE};
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::controls::ControlState;
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

/// The header (`0x1037`), the club, its league, the crest, the label the
/// dialog writes "Laufzeit" into (`0x102b`).
const HEADER: u16 = 4151;
const CLUB: u16 = 4149;
const LEAGUE: u16 = 4150;
const CREST: u16 = 4125;
const YEARS_LABEL: u16 = 4139;
/// "Abbrechen" (`OnClicked_IDC_VVERL_STD_ABBRECHEN`).
const CANCEL: u16 = 4153;
/// The group "Verhandeln" / "Spielerinfo" (`OnClicked_IDC_VVERL_STD_
/// VERHANDELN_005b8ae8`, by its chosen item `FUN_007a71f7`), the face
/// (`0x1038`, +0x17a0) and its frames (`DAT_0089f7d0`), the frame for each
/// patience left (`DAT_0088c56c`, the last also his agreement's).
const CHOICE: u16 = 4154;
const HAGGLE: usize = 0;
const INFO: usize = 1;
const FACE: u16 = 4152;
pub(crate) const FACE_FRAMES: std::ops::RangeInclusive<u16> = 1680..=1739;
pub(crate) const FACE_BY_PATIENCE: [usize; 8] = [59, 50, 41, 33, 25, 17, 8, 0];
/// The notices' title ("ANSTOSS 3 - Spielerwechsel"), his breaking off
/// (`FUN_005b7469`), his agreement to come at once or next season.
const MOVE_TITLE: u16 = 0x1049;
const BROKEN_OFF: u16 = 0x104a;
const AGREED_AT_ONCE: u16 = 0x104f;
const AGREED_NEXT_SEASON: u16 = 0x1050;
/// The reason his breaking off gives him (`FUN_004b7a57` →
/// `FUN_00770800(0x2000)`) while he has a contract, and the one his
/// agreement gives him (`FUN_00770800(0x100000)`).
const BROKE_OFF_REASON: u32 = 0x2000;
const AGREED_REASON: u32 = 0x100000;
/// The offer's spins (`OnVScroll_005b8fb4`): the signing fee, salary,
/// appearance and goal bonus, release clause, with the step tables
/// (`DAT_0088ca10` …) and maxima (`DAT_008913a8` …) they run on; and the
/// years, 1 to 10.
const FEE_SPIN: u16 = 6008;
const SALARY_SPIN: u16 = 4133;
const APPEARANCE_SPIN: u16 = 4134;
const GOAL_SPIN: u16 = 4135;
const CLAUSE_SPIN: u16 = 4137;
const YEARS_SPIN: u16 = 4142;
pub(crate) const MONEY_STEPS: [(i32, i32); 8] =
    [(50, 1), (100, 2), (300, 5), (1000, 10), (3000, 20), (6000, 50), (10000, 100), (-1, 200)];
pub(crate) const BONUS_STEPS: [(i32, i32); 4] = [(10, 1), (100, 5), (400, 10), (-1, 50)];
const CLAUSE_STEPS: [(i32, i32); 8] =
    [(50, 1), (100, 2), (500, 5), (1000, 10), (5000, 50), (10000, 100), (50000, 500), (-1, 1000)];
/// Each money spin: its id, its table, its most, where in the terms.
const MONEY_SPINS: [(u16, &[(i32, i32)], i32, usize); 5] = [
    (FEE_SPIN, &MONEY_STEPS, 25000, 8),
    (SALARY_SPIN, &MONEY_STEPS, 20000, 0),
    (APPEARANCE_SPIN, &BONUS_STEPS, 2000, 2),
    (GOAL_SPIN, &BONUS_STEPS, 2000, 4),
    (CLAUSE_SPIN, &CLAUSE_STEPS, 20000, 6),
];
/// The offer's toggles and the flag each flips (`OnClicked_IDC_VVERL_STD_
/// AN_STAMM`, `_AN_OPTVEREIN`, `_OPTSPIELER`, `_AN_ERGAENZUNG`, `_AN_20`);
/// "ab wann" (6004) and the league (6010) have their own rules.
const TOGGLES: [(u16, u16); 5] =
    [(4144, REGULAR), (4147, CLUB_OPTION), (4148, PLAYER_OPTION), (6013, SQUAD_PLAYER), (6014, TWENTY_GAMES)];
const WHEN: u16 = 6004;
const LEAGUE_TOGGLE: u16 = 6010;
/// "ab sofort" refused: too late in the season, past day 0xd8 (`0x10d0`),
/// else not before day 0xd2 (`0x10cf`).
const TOO_LATE: u16 = 0x10d0;
const NOT_AT_ONCE: u16 = 0x10cf;
const LAST_DAY: u16 = 0xd8;
/// Each column's thirteen controls in the order the fill walks them
/// (`DAT_0088cba0` the contract, `DAT_0088cbd4` the offer).
const NOW: [u16; 13] = [4126, 4127, 4128, 4136, 4140, 4143, 4145, 4146, 6005, 6006, 6009, 6011, 6012];
const OFFER: [u16; 13] = [4130, 4131, 4132, 4138, 4141, 4144, 4147, 4148, 6004, 6007, 6010, 6013, 6014];

/// Texts of the game. The extension's header names him in full and puts
/// the position before the strength (`IDS_VVERL_STD_NAME` 2175, joined to
/// the contract's length by the "," literal of `FUN_005c4049`).
const HEADER_TEXT: u16 = 3221;
const NAME_LINE: u16 = 2175;
const YES: u16 = 1028;
const NO: u16 = 1029;
const AT_ONCE: u16 = 1030;
const NEXT_SEASON: u16 = 1031;
const LEAGUES: u16 = 4086;
const RUNS: u16 = 2434;
const YEARS: u16 = 1081;
const MANY_YEARS: u16 = 1587;
const NO_CONTRACT: u16 = 1591;
const ONE_YEAR: u16 = 1592;
const EXPIRING: u16 = 1593;
const YEARS_LEFT: u16 = 1594;
const UNTIL: u16 = 1596;
const NEXT_SEASON_END: u16 = 3266;
/// The positions' names by main position (`DAT_008a8490`, `FUN_007312e4`).
pub(crate) const POSITIONS: [u16; 6] = [1090, 1134, 1135, 1138, 1136, 1137];

/// The terms' units (`DAT_00a3b3e4`, `DAT_00a3b3fc`, `DAT_00a3b3bc`).
const THOUSAND: i64 = 1000;
const HUNDRED: i64 = 100;
const RELEASE_UNIT: i64 = 50_000;
/// A signing fee above this many times the release clause is refused
/// straight away in the extension talk (`DAT_00a3b3bc`, `FUN_005c54f4`).
const CLAUSE_UNIT: i64 = 10_000;
/// The man's pay floor: +0x99 in the player, in the record at `0x160`
/// where `Signee::of` reads it.
const FLOOR_AT: usize = 0x160;
/// The signing fee does not go with the clause (`FUN_005c54f4`). And a
/// talk agreed though its record signed on for no years tells the club
/// that instead of opening the Erfolg dialog (`0xcec`).
const FEE_ABOVE_CLAUSE: u16 = 0xe6c;
const NO_YEARS: u16 = 0xcec;
/// The terms' flags (+0xe).
const REGULAR: u16 = 0x4000;
const CLUB_OPTION: u16 = 0x2000;
const PLAYER_OPTION: u16 = 0x1000;
const AT_ONCE_FLAG: u16 = 0x20;
const SQUAD_PLAYER: u16 = 0x8000;
const TWENTY_GAMES: u16 = 0x80;
/// Before this day of the season a player may still come at once
/// (`FUN_00758296`).
const LAST_DAY_AT_ONCE: i16 = 0xd2;

#[derive(Default)]
pub struct PoachingTalk {
    /// The manager's offer as the player changes it (+0x1dc0).
    pub offer: [u8; TERMS],
    /// The manager's club's league (+0x1db8 → +0x105).
    level: u8,
    /// The player, his patience left (+0x1dac), and how the talk ends once
    /// its notice is taken in.
    player: u16,
    patience: i16,
    ending: Option<Reply>,
    /// A purchase talk's turn rather than a poaching talk.
    purchase: bool,
    /// An extension talk rather than a poaching talk.
    extension: bool,
}

impl Screen for PoachingTalk {
    fn ids(&self) -> &[u16] {
        &[POACHING_TALK]
    }

    /// `FUN_0076ad3b` and the dialog's fill `FUN_005b7add`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        // A purchase talk's turn: the talk the rounds wait on, and the
        // terms the human's frame stands on.
        let turn = cx.state.season.as_ref().and_then(|s| s.purchase_talk.as_ref()).and_then(|t| {
            let frame = t.frame(t.rounds.turn?)?;
            Some((t.player, frame.terms))
        });
        let (id, standing, extension) = match args {
            Args::Record(id) => (id, None, false),
            Args::Extension(id) => (id, None, true),
            Args::None => match turn {
                Some((id, terms)) => (id, Some(terms), false),
                None => return,
            },
            _ => return,
        };
        let (game, dialog) = (cx.game, cx.dialog);
        self.player = id;
        self.purchase = standing.is_some();
        self.extension = extension;
        self.patience = a3_core::contract::POACHING_PATIENCE;
        self.ending = None;
        if let Some(face) = control(dialog, FACE).and_then(|f| view.anim_mut(f)) {
            face.frames = FACE_FRAMES.collect();
            face.frame = FACE_BY_PATIENCE[usize::try_from(self.patience).unwrap_or(0).min(7)];
        }
        let purchase = self.purchase;
        let works = |id: u16| {
            if extension {
                // "CVertragverlSpielerStd" answers clicks on the cancel
                // and on every toggle; "Gehälter" and the group stand
                // plain there even without a handler of their own.
                true
            } else {
                id == CANCEL
                    || (!purchase && (id == WHEN || id == LEAGUE_TOGGLE || TOGGLES.iter().any(|t| t.0 == id)))
            }
        };
        // The purchase's own "Verhandeln" is not built; its "Spielerinfo"
        // is (`FUN_005c23f9`). The extension's "Verhandeln" walks into the
        // haggle, and nothing else in its group has a handler there.
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => dialog.controls[c].id.is_some_and(works),
            Target::Option { control: c, item } => {
                extension || (dialog.controls[c].id == Some(CHOICE) && (item == INFO || !purchase))
            }
            _ => false,
        });
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_mut()) else {
            return;
        };
        let now = a3_core::transfers::terms(records, id);
        // The manager's club: its name, league and crest.
        let club = records
            .human_slot(season.current)
            .and_then(|slot| records.managers.get(slot))
            .map(|m| (m.country() as u8, m.team() as i16));
        // The opening offer: the frame's terms in a purchase, his
        // contract's in a poaching, and in the extension the fresh ones
        // floored on what he has (`FUN_0076b2ba`).
        let offer = match standing {
            Some(terms) => terms,
            None if extension => {
                let level = club
                    .and_then(|(country, number)| records.team(country.into(), number as u16))
                    .map_or(0, |t| t.level());
                a3_core::contract::extension_offer(
                    records,
                    id,
                    level,
                    (&cx.game.rules.contract, &cx.game.rules.value),
                    &mut season.random,
                )
                .unwrap_or(now)
            }
            None => offer(now, records.globals.day() as i16),
        };
        self.offer = offer;
        let today = season.date();
        if let Some((country, number)) = club {
            set(view, dialog, CLUB, game.club_name(Some(records), country, number));
            if let Some(team) = records.team(country.into(), number as u16) {
                self.level = team.level();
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
        // Both columns (`FUN_005b8492` → `FUN_005b84d5`, and the
        // extension's own `FUN_005c4e92`): all thirteen controls, the
        // extension naming no start of its contract.
        fill_column(cx, view, &NOW, &now, extension);
        fill_column(cx, view, &OFFER, &offer, extension);
        // The spins on the offer (`FUN_005b7add`, `FUN_005c690b`).
        for (id, steps, most, at) in MONEY_SPINS {
            let v = if at == 8 {
                u32::from_le_bytes([offer[8], offer[9], offer[10], offer[11]]) as i32
            } else {
                i32::from(u16::from_le_bytes([offer[at], offer[at + 1]]))
            };
            if let Some(spin) = control(dialog, id).and_then(|c| view.value_mut(c)) {
                spin.range = (0, step_of(steps, most));
                spin.set(step_of(steps, v));
            }
        }
        if let Some(spin) = control(dialog, YEARS_SPIN).and_then(|c| view.value_mut(c)) {
            spin.range = (1, 10);
            spin.set(i32::from((offer[12] as i8).max(1)));
        }
        if !extension {
            set(view, dialog, YEARS_LABEL, game.text(RUNS).to_owned());
        }
        // A group of the template stores no chosen option; the poaching's
        // init chooses "Verhandeln" and the extension's leaves it plain,
        // as the original draws all three of its buttons the same.
        if extension {
            if let Some(c) = control(dialog, CHOICE) {
                view.set_chosen(c, crate::controls::options::NONE);
            }
        }
        let Some((player, _, _)) = a3_core::load::any_player(records, &game.data, id) else { return };
        let picks = records.player(id).map_or(0, |r| r.picks());
        let strength =
            if matches!((picks & 0xc0) >> 6, 1 | 3) { "?".to_owned() } else { player.strength.to_string() };
        let position = POSITIONS.get(usize::from(player.positions[0])).map_or("", |&p| game.text(p));
        // "Name, F., contract, Alter: n, Stärke: n, Hpt: position"; the
        // extension's "Vorname Nachname, Pos. P, Stärke S, Alter A,"
        // followed by the years his contract runs.
        let header = if extension {
            super::finances::printf(
                game.text(NAME_LINE),
                &[
                    &format!("{} {}", player.first_name, player.last_name),
                    &position,
                    &strength,
                    &player.age(today),
                ],
            ) + "," + &contract_text(cx, now[12] as i8, today)
        } else {
            super::finances::printf(
                game.text(HEADER_TEXT),
                &[
                    &super::duties::short_name(cx, &player, id),
                    &contract_text(cx, now[12] as i8, today),
                    &player.age(today),
                    &strength,
                    &position,
                ],
            )
        };
        set(view, dialog, HEADER, header);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _double: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id.unwrap_or(0);
        let flags = u16::from_le_bytes([self.offer[14], self.offer[15]]);
        let put = |offer: &mut [u8; TERMS], f: u16| offer[14..16].copy_from_slice(&f.to_le_bytes());
        match target {
            Target::Button(c) if id(c) == CANCEL => return Outcome::Close(Reply::Cancel),
            // `FUN_005b8a36`, `FUN_005c23f9`: the info on him alone.
            Target::Option { control: c, item: INFO } if id(c) == CHOICE && !self.extension => {
                return super::playerinfo::alone(self.player);
            }
            _ if self.purchase => return Outcome::Stay,
            // In the extension only "Verhandeln" answers; its
            // "Spielerinfo" has no handler there (`FUN_005c5dd7`).
            Target::Option { control: c, item } if self.extension => {
                let talks = id(c) == CHOICE && item == HAGGLE;
                return if talks { self.haggle_extension(cx, view) } else { Outcome::Stay };
            }
            Target::Option { control: c, item: HAGGLE } if id(c) == CHOICE => return self.haggle(cx, view),
            // `FUN_005b90a3` … `FUN_005b926e`: the spin's position to its
            // amount (`FUN_005c69c9`).
            Target::Spin { control: c, .. } => {
                let Some(p) = view.value(c).map(|v| v.value) else { return Outcome::Stay };
                if id(c) == YEARS_SPIN {
                    self.offer[12] = p as u8;
                } else if let Some(&(_, steps, _, at)) = MONEY_SPINS.iter().find(|s| s.0 == id(c)) {
                    let v = amount_at(steps, p);
                    if at == 8 {
                        self.offer[8..12].copy_from_slice(&((v as u32) & 0xffff).to_le_bytes());
                    } else {
                        self.offer[at..at + 2].copy_from_slice(&(v as u16).to_le_bytes());
                    }
                } else {
                    return Outcome::Stay;
                }
            }
            Target::Button(c) | Target::Check(c) | Target::Control(c) => {
                let id = id(c);
                if let Some(&(_, flag)) = TOGGLES.iter().find(|t| t.0 == id) {
                    put(&mut self.offer, flags ^ flag);
                } else if id == WHEN && !self.extension {
                    // `OnClicked_IDC_VVERL_STD_AN_ABWANN` (+0x1dbc 0 in a
                    // poaching talk).
                    let day = cx.state.records.as_ref().map_or(0, |r| r.globals.day());
                    if day > LAST_DAY {
                        return Outcome::Popup(Request::with(NOTICE, Args::Text(TOO_LATE)));
                    }
                    if day >= LAST_DAY_AT_ONCE as u16 {
                        return Outcome::Popup(Request::with(NOTICE, Args::Text(NOT_AT_ONCE)));
                    }
                    put(&mut self.offer, flags ^ AT_ONCE_FLAG);
                } else if id == LEAGUE_TOGGLE {
                    // `OnClicked_IDC_VVERL_STD_AN_LIGA`: none, or the club's
                    // league (at most the third) and above.
                    let league = if flags & 3 == 0 { u16::from(self.level.min(2)) + 1 } else { 0 };
                    put(&mut self.offer, flags & !3 | league);
                } else {
                    return Outcome::Stay;
                }
            }
            _ => return Outcome::Stay,
        }
        let offer = self.offer;
        fill_column(cx, view, &OFFER, &offer, self.extension);
        Outcome::Stay
    }

    /// As it opens and stands, and as each splash over it closes: in a
    /// purchase talk's turn, the next club news of the talk splashed
    /// over the dialog (`super::talk_news`).
    fn shown(&mut self, cx: &mut Cx, _: &mut View) -> Outcome {
        super::talk_news::next(cx).map_or(Outcome::Stay, Outcome::Popup)
    }

    /// The agreement's or the breaking off's notice taken in: the dialog
    /// ends, with OK on an agreement (`FUN_007a0d0e`, else `FUN_007a0d23`);
    /// a splash taken in only asks for the talk's next news.
    fn answer(&mut self, cx: &mut Cx, _: &mut View, _: Reply) -> Outcome {
        if self.purchase {
            if let Some(request) = super::talk_news::next(cx) {
                return Outcome::Popup(request);
            }
        }
        self.ending.take().map_or(Outcome::Stay, Outcome::Close)
    }
}

impl PoachingTalk {
    /// One "Verhandeln" (`FUN_005b8ae8`): the offer's value
    /// (`FUN_00709c52`) against his will; agreed, the notice and the
    /// dialog's OK; else his patience shrinks, and run out, he breaks the
    /// talk off (`FUN_005b9708`).
    fn haggle(&mut self, cx: &mut Cx, view: &mut View) -> Outcome {
        let Some((will, floor, value)) = reckon(cx, self.player, &self.offer, false) else { return Outcome::Stay };
        let face = |view: &mut View, frame: usize| {
            if let Some(face) = control(cx.dialog, FACE).and_then(|f| view.anim_mut(f)) {
                face.frame = frame;
            }
        };
        let player = self.player;
        let Some(patience) = a3_core::contract::haggle(value, will, floor, self.patience) else {
            face(view, FACE_BY_PATIENCE[7]);
            let flags = u16::from_le_bytes([self.offer[14], self.offer[15]]);
            let day = cx.state.records.as_ref().map_or(0, |r| r.globals.day() as i16);
            let at_once = flags & AT_ONCE_FLAG != 0 && day < LAST_DAY_AT_ONCE;
            let text = if at_once { AGREED_AT_ONCE } else { AGREED_NEXT_SEASON };
            // The offer is the talk's contract from now on: the dialog
            // edits the day's talk in place (+0x1dc0), which the cycle
            // writes agreed and `after_poaching` books the fee talk on.
            write_offer(cx, self.offer);
            self.ending = Some(Reply::Ok);
            return Outcome::Popup(Request::with(NOTICE, Args::PlayerMove { title: MOVE_TITLE, text, player }));
        };
        self.patience = patience;
        face(view, FACE_BY_PATIENCE[usize::try_from(patience).unwrap_or(0).min(7)]);
        if patience >= 1 {
            return Outcome::Stay;
        }
        // `FUN_004b7a57`: with a contract left he holds it against the
        // club. (Its marks at +0xba, 0x100 early in a last year, else
        // 0x200, are not ported.)
        let mood = &cx.game.rules.discipline.mood;
        if let Some(records) = cx.state.records.as_mut() {
            let start = i32::from(records.globals.start_year());
            if let Some(r) = records.player_mut(player)
                && i32::from(r.contract() & 0xfff) > start
            {
                mood.set_reasons(r, BROKE_OFF_REASON);
            }
        }
        self.ending = Some(Reply::Cancel);
        Outcome::Popup(Request::with(NOTICE, Args::PlayerMove { title: MOVE_TITLE, text: BROKEN_OFF, player }))
    }

    /// One "Verhandeln" in the extension talk (`FUN_005c54f4`): the
    /// offer is weighed with its years grown by those the contract still
    /// holds — one less once past day `LAST_DAY` — yet its own years
    /// stand again once the value is in, so they never grow across
    /// clicks, and a signing fee that far tops the clause is turned down
    /// at once. Else the offer is weighed against his demand as in
    /// [`a3_core::contract::extension_haggle`], his face growing angrier
    /// as his patience runs out; run out, the Flop dialog tells the club,
    /// and its OK cancels the talk. Agreed, the offer becomes his
    /// contract, the Erfolg dialog 317 tells the club, and its OK ends
    /// the talk with OK.
    fn haggle_extension(&mut self, cx: &mut Cx, view: &mut View) -> Outcome {
        // The grown years feed the offer's value alone: the dialog puts
        // its record's byte back before the talk goes on (0x5c553f …
        // 0x5c5639), and neither the spin nor the column moves.
        let day = cx.state.records.as_ref().map_or(0, |r| r.globals.day());
        let left = cx
            .state
            .records
            .as_ref()
            .map_or(0, |r| i32::from(a3_core::transfers::terms(r, self.player)[12] as i8));
        let mut offer = self.offer;
        if (self.offer[12] as i8) > 0 {
            let grown = (self.offer[12] as i8).wrapping_add((left - i32::from(day > LAST_DAY)) as i8);
            offer[12] = grown as u8;
        }
        let clause = u16::from_le_bytes([self.offer[6], self.offer[7]]);
        let fee = u32::from_le_bytes([self.offer[8], self.offer[9], self.offer[10], self.offer[11]]);
        if clause != 0 && i64::from(fee) > i64::from(clause) * CLAUSE_UNIT {
            return Outcome::Popup(Request::with(NOTICE, Args::Text(FEE_ABOVE_CLAUSE)));
        }
        let player = self.player;
        // The years below one the contract still holds lead the original
        // into a fresh terms test (`FUN_00708836`, `FUN_0070a534`) that
        // stands for men without one; an extension talk is only booked
        // for men under contract, so their years never fall below one.
        let Some(((will, slack), floor, value)) = reckon(cx, player, &offer, true) else {
            return Outcome::Stay;
        };
        let face = |view: &mut View, frame: usize| {
            if let Some(face) = control(cx.dialog, FACE).and_then(|f| view.anim_mut(f)) {
                face.frame = frame;
            }
        };
        let Some(patience) = a3_core::contract::extension_haggle(value, (will, slack), floor, self.patience)
        else {
            // Agreed: his agreed face, and the offer becomes his
            // contract — its money, years and bits, its value as his new
            // pay floor, and the fee the club books while he earns it.
            // `FUN_00770942`'s marks, the byte cleared at +0xb3 and
            // `FUN_0075a71f`'s taking him off the men seeking a fresh
            // contract stand in no replica state, as the marks at a
            // poaching talk's end. He holds the deal with his club
            // (`FUN_00770800`).
            face(view, FACE_BY_PATIENCE[7]);
            if let (Some(records), Some(season)) = (cx.state.records.as_mut(), cx.state.season.as_ref()) {
                let club = records
                    .human_slot(season.current)
                    .and_then(|slot| records.managers.get(slot))
                    .map(|m| (m.country() as u8, m.team() as i16));
                if let Some(club) = club {
                    a3_core::contract::apply_extension(records, player, club, &self.offer, value);
                }
                let mood = &cx.game.rules.discipline.mood;
                if let Some(r) = records.player_mut(player) {
                    mood.set_reasons(r, AGREED_REASON);
                }
            }
            self.ending = Some(Reply::Ok);
            // A talk that signed on for no years says just that; its
            // spin starts at one and never lets it come that far.
            let years = self.offer[12] as i8;
            if years == 0 {
                return Outcome::Popup(Request::with(NOTICE, Args::Text(NO_YEARS)));
            }
            return Outcome::Popup(Request::with(EXTENSION_EFOLG, Args::ExtensionAgreed { player, years }));
        };
        self.patience = patience;
        face(view, FACE_BY_PATIENCE[usize::try_from(patience).unwrap_or(0).min(7)]);
        if patience >= 1 {
            return Outcome::Stay;
        }
        // Run out, the talk is the Flop's, and its OK (`FUN_005c63cc`)
        // takes five off his floor while it stands above eighty and has
        // him hold the broken talk against the club (`FUN_004b7a57`, as
        // at a poaching talk's end; its marks at +0xba are not ported).
        // The alerts 2902 and 2463, and the patience an opener's flag at
        // +0x23d0 zeroes with its sound, stand behind flags this booked
        // day walk never sets.
        let mood = &cx.game.rules.discipline.mood;
        if let Some(records) = cx.state.records.as_mut() {
            let start = i32::from(records.globals.start_year());
            if let Some(r) = records.player_mut(player) {
                let floor = r.get::<u8>(FLOOR_AT);
                if floor > 0x50 {
                    r.put::<u8>(FLOOR_AT, floor - 5);
                }
                if i32::from(r.contract() & 0xfff) > start {
                    mood.set_reasons(r, BROKE_OFF_REASON);
                }
            }
        }
        self.ending = Some(Reply::Cancel);
        Outcome::Popup(Request::with(EXTENSION_FLOP, Args::Record(player)))
    }
}

/// Puts the offer into the current manager's talk of the day.
fn write_offer(cx: &mut Cx, offer: [u8; TERMS]) {
    let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_mut()) else { return };
    if let Some(talk) = records.human_slot(season.current).and_then(|slot| season.day_talks.get_mut(slot)) {
        talk.terms = offer;
    }
}

/// What the talk weighs: his will and contentment — in the extension at
/// its own lower demand and floored at his pay floor, in a poaching talk
/// at his will to leave and the terms' floor byte — and the offer's
/// value at the manager's club (`FUN_00709c52`, `FUN_005c4049`).
fn reckon(cx: &Cx, player: u16, offer: &[u8; TERMS], extension: bool) -> Option<((i32, i32), u8, i32)> {
    use a3_core::contract::{Club, Signee, Terms};
    let records = cx.state.records.as_ref()?;
    let season = cx.state.season.as_ref()?;
    let r = records.player(player)?;
    let [day, month, year] = records.globals.date();
    let today = chrono::NaiveDate::from_ymd_opt(i32::from(year), u32::from(month), u32::from(day))?;
    let position = r.positions()[0];
    let star = records.globals.stars().get(usize::from(position)) == Some(&player);
    let p = Signee::of(
        r,
        a3_core::statistics::age_on(r, today),
        a3_core::statistics::form_today(r),
        &cx.game.rules.value,
        star,
        records.globals.start_year(),
    );
    let m = records.managers.get(records.human_slot(season.current)?)?;
    let team = records.team(m.country(), m.team())?;
    let squad: Vec<_> = team
        .players()
        .into_iter()
        .filter_map(|id| records.player(id).map(|q| (id, q.positions()[0], q.strength())))
        .collect();
    let (matchdays, played) = a3_core::tickets::league_days(records, team);
    let club = Club { level: team.level(), squad: &squad, matchdays, played, month: usize::from(month) };
    let word = |at: usize| u16::from_le_bytes([offer[at], offer[at + 1]]);
    let terms = Terms {
        salary: word(0),
        appearance: word(2),
        goal: word(4),
        fee: word(6),
        years: offer[12] as i8,
        flags: word(14),
    };
    let signing = u32::from_le_bytes([offer[8], offer[9], offer[10], offer[11]]) as i32;
    let value = cx.game.rules.contract.offer_value(&p, &club, &terms, signing);
    let (will, floor) = if extension {
        (a3_core::contract::extension_will(&p, &club), p.floor)
    } else {
        (a3_core::contract::poaching_will(&p, &club), offer[17])
    };
    Some((will, floor, value))
}

/// A column's texts and checks from its terms (`FUN_005b84d5`); the
/// extension writes a bare "-" as the start of its contract instead
/// (`FUN_005c4e92`, the literal at `DAT_0088cc42`).
fn fill_column(cx: &Cx, view: &mut View, ids: &[u16], t: &[u8; TERMS], extension: bool) {
    let (game, dialog) = (cx.game, cx.dialog);
    let yes_no = |on: bool| game.text(if on { YES } else { NO }).to_owned();
    let word = |at: usize| i64::from(u16::from_le_bytes([t[at], t[at + 1]]));
    let f = u16::from_le_bytes([t[14], t[15]]);
    let money = |v: i64| super::playerinfo::money(game, v);
    let texts = [
        money(word(0) * THOUSAND),
        money(word(2) * HUNDRED),
        money(word(4) * HUNDRED),
        if word(6) == 0 { game.text(NO).to_owned() } else { money(word(6) * RELEASE_UNIT) },
        years_text(cx, t[12] as i8),
        yes_no(f & REGULAR != 0),
        yes_no(f & CLUB_OPTION != 0),
        yes_no(f & PLAYER_OPTION != 0),
        if extension {
            "-".to_owned()
        } else {
            game.text(if f & AT_ONCE_FLAG != 0 { AT_ONCE } else { NEXT_SEASON }).to_owned()
        },
        money(i64::from(u32::from_le_bytes([t[8], t[9], t[10], t[11]])) * THOUSAND),
        game.text(LEAGUES + (f & 3)).to_owned(),
    ];
    for (&id, text) in ids.iter().zip(texts) {
        set(view, dialog, id, text);
    }
    for (&id, on) in ids.iter().skip(11).zip([f & SQUAD_PLAYER != 0, f & TWENTY_GAMES != 0]) {
        if let Some(ControlState::Check(check)) = control(dialog, id).map(|c| &mut view.controls[c].state) {
            check.checked = on;
        }
    }
}

/// A position on a spin's steps, rounded down (`FUN_005c690b`); the
/// table ends at −1 with the step beyond.
pub(crate) fn step_of(steps: &[(i32, i32)], v: i32) -> i32 {
    let (mut position, mut from) = (0, 0);
    for &(to, step) in steps {
        if to == -1 || v <= to {
            return (v - from) / step + position;
        }
        position += (to - from) / step;
        from = to;
    }
    position
}

/// The amount at a spin's position (`FUN_005c69c9`).
pub(crate) fn amount_at(steps: &[(i32, i32)], mut p: i32) -> i32 {
    let mut from = 0;
    for &(to, step) in steps {
        if to == -1 {
            return p * step + from;
        }
        let n = (to - from) / step;
        if p <= n {
            return p * step + from;
        }
        from = to;
        p -= n;
    }
    from
}

/// The manager's offer as the talk opens (`FUN_0076ad3b`): his contract's
/// terms without the signing fee, "ab sofort" while the season is young
/// enough and he may come at once at all (L+0x98, `FUN_007588bc`).
pub fn offer(now: [u8; TERMS], day: i16) -> [u8; TERMS] {
    let mut t = now;
    let mut flags = u16::from_le_bytes([t[14], t[15]]);
    if day < LAST_DAY_AT_ONCE {
        flags |= AT_ONCE_FLAG;
    }
    if t[16] == 0 {
        flags &= !AT_ONCE_FLAG;
    }
    t[14..16].copy_from_slice(&flags.to_le_bytes());
    t[8..12].fill(0);
    t
}

/// A term in years: "ein Jahr" … "zehn Jahre", else "%d Jahre"
/// (`FUN_00730bdc`).
pub(crate) fn years_text(cx: &Cx, years: i8) -> String {
    match years {
        1..=10 => cx.game.text(YEARS + years as u16 - 1).to_owned(),
        _ => super::finances::printf(cx.game.text(MANY_YEARS), &[&years]),
    }
}

/// How long his contract runs (`FUN_00732b5c`): none, expiring before
/// July, the years left; and then the season it ends.
pub(crate) fn contract_text(cx: &Cx, years: i8, today: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let game = cx.game;
    let spring = today.month() < 7;
    let mut text = match years {
        ..=0 => return game.text(NO_CONTRACT).to_owned(),
        1 => game.text(if spring { EXPIRING } else { ONE_YEAR }).to_owned(),
        2 if spring => game.text(NEXT_SEASON_END).to_owned(),
        _ => super::finances::printf(game.text(YEARS_LEFT), &[&years]),
    };
    let start = cx.state.records.as_ref().map_or(0, |r| i32::from(r.globals.start_year()));
    text.push(' ');
    text.push_str(&super::finances::printf(game.text(UNTIL), &[&(start + i32::from(years))]));
    text
}
