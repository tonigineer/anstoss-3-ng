//! The club's tactics, the menu bar's third symbol (dialog 271, `CTaktik`;
//! TAKTIK.md in the RE repo): how the team plays, its hardness and effort,
//! time-wasting and dirty tricks, stepped through on their pictures; the
//! players to spare and to collect a yellow card, the opponent's to foul and
//! to provoke; a special tactic, the offside trap, pressing, the keeper
//! coming out, easing off three goals up, the sides to attack over, the
//! passing and how the team keeps its positions; and a special win bonus.
//! The title names the next match, a line its referee. What the screen sets
//! is the club's at once; the stepping buttons' states when it is left.
//! In a national coach's turn the screen works on his national team under
//! the national bar (`FUN_0068458b`, request +0x28): its players kept in
//! his record, no win bonus.

use std::borrow::Cow;
use std::collections::HashMap;

use a3_core::calendar::Calendar;
use a3_core::cards;
use a3_core::records::{Records, Team};
use a3_core::season::{ClubState, NATIONAL_SLOT, Rules};
use a3_core::tactics::{
    self, EASE_OFF, KEEPER_UP, OFFSIDE_TRAP, PASSING, PICKS, PRESSING, Pick, SIDES, Tactics,
};
use a3_core::world::Player;
use a3_files::rch::{Dialog, Kind};

use super::calendar::FIXTURE_AHEAD;
use super::duties::short_name;
use super::hub::{self, TACTICS, TACTICS_SYMBOL};
use super::playerinfo::money;
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::controls::bitmap::Picture;
use crate::controls::options::NONE;
use crate::pointer::{Grip, Target};
use crate::view::View;

/// Controls by their ids in the dialog file: the title and the referee.
const TITLE: u16 = 3735;
const REFEREE: u16 = 3736;
/// The stepping buttons — "Spielweise", "Härte", "Einsatz", "Zeitspiel",
/// "Miese Tricks" — in the order [`Tactics::keep_buttons`] takes them, and
/// the labels the first four name their state in.
pub(crate) const BUTTONS: [u16; 5] = [3737, 3738, 3739, 3756, 3757];
const LABELS: [u16; 4] = [6278, 6277, 6276, 3754];
/// The combo boxes of the players to spare, to collect a yellow card, and
/// the opponent's to foul and to provoke.
pub(crate) const PLAYERS: [u16; PICKS] = [3767, 5525, 3769, 5524];
pub(crate) const SPECIAL: u16 = 3762;
/// "Ja" or "Nein": the offside trap, pressing, the keeper playing up,
/// easing off three goals up.
pub(crate) const YES_NO: [(u16, u16); 4] =
    [(3742, OFFSIDE_TRAP), (3745, PRESSING), (3751, KEEPER_UP), (5523, EASE_OFF)];
pub(crate) const YES: usize = 0;
const NO: usize = 1;
/// The attack over the right, the middle, the left: each on or off.
pub(crate) const SIDE_OPTIONS: [u16; 3] = [5517, 6293, 6294];
pub(crate) const PASSING_SLIDERS: [u16; 3] = [5520, 5521, 5522];
const BONUS: u16 = 5518;
const BONUS_SPIN: u16 = 5519;
/// What the bonus reads for a national team, whose spin is shut.
const NO_BONUS: &str = "-";
const STRENGTH: u16 = 3741;
/// A picture of how the club fares against the opponent.
const RECORD: u16 = 3770;
/// The OK, whose place the bar takes but from the office or the text
/// menu.
const OK: u16 = 1;

/// Texts of the game.
const NOBODY: u16 = 1091;
const REFEREE_TEXT: u16 = 1510;
const STRENGTH_TEXT: u16 = 1595;
const HOME: u16 = 3664;
const AWAY: u16 = 3665;
const HOME_PLACE: u16 = 4242;
const AWAY_PLACE: u16 = 4243;
const LABEL_SEPARATOR: &str = ": ";
/// The record against the opponent, wins less defeats at either's home:
/// this much better shows the one picture, this much worse the other.
const GOOD_RECORD: u16 = 1807;
const BAD_RECORD: u16 = 1810;
const RECORD_MARGIN: i32 = 3;
/// Kinds of the next match whose title names both clubs plainly, and the
/// league's, which gives their places.
const PLAIN_KINDS: [u8; 2] = [0xa, 0xe];
const LEAGUE: u8 = 2;

/// The bars beside the OK, the club's and the national team's; the
/// screen shows one of them, or the OK.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>, rules: &Rules) {
    let Some(dialog) = dialogs.get_mut(&TACTICS) else { return };
    hub::add_bar(dialog, rules);
    hub::add_national_bar(dialog, rules);
}

#[derive(Default)]
pub struct TacticsScreen {
    /// The players each combo box lists after "keiner", in its rows.
    rows: [Vec<Pick>; PICKS],
    /// Whether the whistle asks.
    whistle: bool,
    /// Whether the screen came from the office or the text menu, without
    /// the bar and with its OK (request byte 0 nought).
    with_ok: bool,
}

/// The club's next match: its opponent, whether at home, its kind and
/// its referee.
pub(crate) struct Next {
    pub opponent: (usize, usize),
    pub home: bool,
    pub kind: u8,
    pub referee: i16,
}

impl Screen for TacticsScreen {
    fn ids(&self) -> &[u16] {
        &[TACTICS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        hub::open_bar(cx, view, TACTICS_SYMBOL);
        hub::open_turn_bar(cx, view, TACTICS_SYMBOL);
        // The bar along the bottom, its OK hidden; from the office or the
        // text menu no bar, and the OK in the season's look
        // (`FUN_0058b2c2` step 3, `FUN_0043ff5f` at 0x58b78e).
        self.with_ok = args == Args::FromMenu;
        if self.with_ok {
            hub::hide_bar(view, dialog);
            if let Some(c) = control(dialog, hub::NATIONAL_BAR_ID) {
                view.controls[c].hidden = true;
            }
            super::seasonal_buttons(cx, view);
        } else if let Some(c) = control(dialog, OK) {
            view.controls[c].hidden = true;
        }
        let Some(club) = own(cx) else { return };
        let tactics = club.tactics;
        show(cx, view, &tactics, &tactics);
        // A national team (club +0x103 = 200) pays none: the spin shut, a
        // dash for the sum.
        if let Some(value) = control(dialog, BONUS_SPIN).and_then(|c| view.value_mut(c)) {
            let tables = &game.rules.tactics;
            value.range = (0, tables.bonus_position(tactics::MOST_BONUS));
            value.value = tables.bonus_position(tactics.bonus);
        }
        match national(cx) {
            true => set(view, dialog, BONUS, NO_BONUS.to_owned()),
            false => set(view, dialog, BONUS, money(game, tactics.bonus.into())),
        }

        let next = next_match(cx);
        set(view, dialog, TITLE, title(cx, next.as_ref()));
        let referee = next.as_ref().and_then(|n| {
            let (name, competence, hardness) = cx.state.records.as_ref()?.referee(n.referee)?;
            Some(
                game.text(REFEREE_TEXT)
                    .replacen("%s", name, 1)
                    .replacen("%d", &competence.to_string(), 1)
                    .replacen("%d", &hardness.to_string(), 1),
            )
        });
        set(view, dialog, REFEREE, referee.unwrap_or_default());
        if let Some(key) = own_key(cx) {
            self.rows = fill_picks(cx, view, key, next.as_ref());
        }
        show_record(cx, view, next.as_ref());

        mark_inert(view, dialog, |target| hub::bars_work(cx, target));
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id.unwrap_or(0);
        if let Some(outcome) = hub::bars_click(cx, view, target, TACTICS_SYMBOL) {
            if matches!(outcome, Outcome::Close(_)) {
                keep_buttons(cx, view);
            }
            self.whistle = matches!(outcome, Outcome::Popup(_));
            return outcome;
        }
        // The OK keeps the stepping buttons and leaves with code 1
        // (`FUN_0058c6cd`), back to the menu it came from.
        if let Target::Button(c) = target
            && id(c) == OK
            && self.with_ok
        {
            keep_buttons(cx, view);
            return Outcome::Close(Reply::Ok);
        }
        if step(cx, view, target) {
            return Outcome::Stay;
        }
        let Some(key) = own_key(cx) else { return Outcome::Stay };
        if pick_or_pass(cx, view, target, key, &self.rows) {
            return Outcome::Stay;
        }
        match target {
            Target::Option { control: c, item } if id(c) == SPECIAL => {
                change(cx, |t| t.set_special(item));
            }
            Target::Option { control: c, item } => {
                if let Some(&(_, flag)) = YES_NO.iter().find(|&&(o, _)| o == id(c)) {
                    change(cx, |t| t.set(flag, item == YES));
                } else if let Some(i) = SIDE_OPTIONS.iter().position(|&o| o == id(c)) {
                    let on = view.options(c).is_some_and(|o| o.selected().is_some());
                    change(cx, |t| t.set(SIDES[i], on));
                }
            }
            Target::Spin { control: c, .. } if id(c) == BONUS_SPIN && !national(cx) => {
                let position = view.value(c).map_or(0, |v| v.value);
                let bonus = cx.game.rules.tactics.bonus_at(position);
                change(cx, |t| t.bonus = bonus);
                set(view, dialog, BONUS, money(cx.game, bonus.into()));
            }
            _ => {}
        }
        Outcome::Stay
    }

    /// The whistle's question: a yes ends the turn.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        if std::mem::take(&mut self.whistle) && reply == Reply::Ok {
            keep_buttons(cx, view);
            return Outcome::Close(Reply::Ok);
        }
        Outcome::Stay
    }
}

/// The combo boxes: "keiner", then the club's players in its order —
/// for a yellow card only those one more suspends —, the chosen one
/// selected; the opponent's two empty and shut without an opponent. The
/// players each lists after "keiner", in its rows.
pub(crate) fn fill_picks(
    cx: &Cx,
    view: &mut View,
    key: (usize, usize),
    next: Option<&Next>,
) -> [Vec<Pick>; PICKS] {
    let mut rows: [Vec<Pick>; PICKS] = Default::default();
    let Some(club) = cx.state.season.as_ref().and_then(|s| s.clubs.get(&key)) else { return rows };
    let records = cx.state.records.as_ref();
    let own_team = records.and_then(|r| team(cx, r, key));
    // A national team's warning stands in its man's record
    // (`FUN_0062fc1a` for club +0x103 = 200).
    let warned = |player: usize| {
        let (Some(records), Some(team), Some(next)) = (records, own_team.as_deref(), next) else {
            return false;
        };
        let id = club.status.get(player).map_or(0, |s| s.id);
        records.player(id).is_some_and(|r| match key.0 {
            NATIONAL_SLOT => cards::national(next.kind, r),
            _ => cards::before_match(records, team.country().into(), team.level(), next.kind, r),
        })
    };
    let theirs = next.map(|n| (n.opponent, squad(cx, n.opponent)));
    for (i, id) in PLAYERS.into_iter().enumerate() {
        let Some(c) = control(cx.dialog, id) else { continue };
        let (club_key, players): (_, Vec<(Player, u16)>) = if i < tactics::FOUL {
            (key, squad(cx, key))
        } else {
            match &theirs {
                Some((opponent, players)) => (*opponent, players.clone()),
                None => {
                    if let Some(combo) = view.combo_mut(c) {
                        *combo = Default::default();
                        combo.disabled = true;
                    }
                    continue;
                }
            }
        };
        let places: Vec<usize> =
            (0..players.len()).filter(|&p| i != tactics::CARD || warned(p)).collect();
        rows[i] = places.iter().map(|&place| Pick { club: club_key, place }).collect();
        let chosen = club.tactics.picks[i];
        let mut items = vec![cx.game.text(NOBODY).to_owned()];
        items.extend(places.iter().map(|&p| short_name(cx, &players[p].0, players[p].1)));
        let selected = chosen.and_then(|pick| rows[i].iter().position(|&r| r == pick));
        if let Some(combo) = view.combo_mut(c) {
            combo.items = items;
            combo.selected = Some(selected.map_or(0, |row| row + 1));
            combo.disabled = false;
        }
    }
    rows
}

/// The stepping buttons, the special tactic, the yes-or-no options and
/// the sides as `side` has them; the passing sliders and the offside
/// trap's strength as `club` has them.
pub(crate) fn show(cx: &Cx, view: &mut View, side: &Tactics, club: &Tactics) {
    let (game, dialog) = (cx.game, cx.dialog);
    let tables = &game.rules.tactics;
    let states = [
        usize::from(side.style),
        usize::from(side.hardness),
        side.effort_state(tables),
        side.time_wasting(),
        usize::from(side.has(tactics::TRICKS)),
    ];
    for (&id, state) in BUTTONS.iter().zip(states) {
        if let Some(button) = control(dialog, id).and_then(|c| view.controls[c].state.as_button_mut()) {
            button.step = state;
        }
    }
    for i in 0..LABELS.len() {
        label(cx, view, i);
    }
    if let Some(c) = control(dialog, SPECIAL) {
        view.set_chosen(c, side.special());
    }
    for (id, flag) in YES_NO {
        if let Some(c) = control(dialog, id) {
            view.set_chosen(c, if side.has(flag) { YES } else { NO });
        }
    }
    for (id, flag) in SIDE_OPTIONS.into_iter().zip(SIDES) {
        if let Some(c) = control(dialog, id) {
            view.set_chosen(c, if side.has(flag) { 0 } else { NONE });
        }
    }
    for (field, id) in PASSING_SLIDERS.into_iter().enumerate() {
        if let Some(value) = control(dialog, id).and_then(|c| view.value_mut(c)) {
            value.range = (0, PASSING[field].1);
            value.value = club.passing(field);
        }
    }
    let strength = (club.offside / 10).to_string();
    set(view, dialog, STRENGTH, game.text(STRENGTH_TEXT).replacen("%s", &strength, 1));
}

/// A stepping button: on with the left button, back with the right; its
/// label names the state. Whether the target was one.
pub(crate) fn step(cx: &Cx, view: &mut View, target: Target) -> bool {
    let dialog = cx.dialog;
    let (Target::Button(c) | Target::Menu(Grip::Control(c))) = target else { return false };
    let Some(id) = dialog.controls[c].id.filter(|id| BUTTONS.contains(id)) else { return false };
    let back = matches!(target, Target::Menu(_));
    let count = match &dialog.controls[c].kind {
        Kind::States { pictures, .. } => pictures.len(),
        _ => 0,
    };
    if let Some(button) = view.controls[c].state.as_button_mut() {
        button.step_on(count, back);
    }
    if let Some(i) = BUTTONS.iter().position(|&b| b == id).filter(|&i| i < LABELS.len()) {
        label(cx, view, i);
    }
    true
}

/// A pick from a combo box or a passing slider moved: into the club's
/// tactics (`FUN_0069bf78`, `FUN_0069ba78` and theirs). Whether the
/// target was one.
pub(crate) fn pick_or_pass(
    cx: &mut Cx,
    view: &View,
    target: Target,
    key: (usize, usize),
    rows: &[Vec<Pick>; PICKS],
) -> bool {
    let id = |c: usize| cx.dialog.controls[c].id.unwrap_or(0);
    match target {
        Target::Row { control: c, .. } => {
            let Some(i) = PLAYERS.iter().position(|&p| p == id(c)) else { return false };
            let row = view.combo(c).and_then(|combo| combo.selected).unwrap_or(0);
            let pick = row.checked_sub(1).and_then(|r| rows[i].get(r)).copied();
            change_of(cx, key, |t| t.picks[i] = pick);
            true
        }
        Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } => {
            let Some(field) = PASSING_SLIDERS.iter().position(|&s| s == id(c)) else { return false };
            let value = view.value(c).map_or(0, |v| v.value);
            change_of(cx, key, |t| t.set_passing(field, value));
            true
        }
        _ => false,
    }
}

/// The manager's club, as the season follows it, and its key; in a
/// national turn his national team.
fn own<'a>(cx: &'a Cx) -> Option<&'a ClubState> {
    let season = cx.state.season.as_ref()?;
    season.clubs.get(&season.lined_up()?)
}

fn own_key(cx: &Cx) -> Option<(usize, usize)> {
    cx.state.season.as_ref()?.lined_up()
}

/// Whether the screen works on a national team.
fn national(cx: &Cx) -> bool {
    own_key(cx).is_some_and(|(slot, _)| slot == NATIONAL_SLOT)
}

/// A team's record by its key.
fn team<'a>(cx: &Cx, records: &'a Records, key: (usize, usize)) -> Option<Cow<'a, Team>> {
    super::squad::team_of(cx, records, key)
}

/// A club's players in its order, with their ids in the save (0 in a new
/// game).
fn squad(cx: &Cx, key: (usize, usize)) -> Vec<(Player, u16)> {
    let with_ids = |club: &ClubState| {
        let ids = club.status.iter().map(|s| s.id).chain(std::iter::repeat(0));
        club.players.iter().cloned().zip(ids).collect()
    };
    if let Some(club) = cx.state.season.as_ref().and_then(|s| s.clubs.get(&key)) {
        return with_ids(club);
    }
    let records = cx.state.records.as_ref();
    if let Some(club) = records.and_then(|r| super::squad::club_of(cx, r, key)) {
        return with_ids(&club);
    }
    let world = cx.game.world.country(key.0).and_then(|c| c.clubs.get(key.1));
    world.map_or_else(Vec::new, |c| c.players.iter().cloned().map(|p| (p, 0)).collect())
}

/// The club's next match as the save has it; in a new game its next league
/// match ahead.
fn next_match(cx: &Cx) -> Option<Next> {
    next_match_of(cx, own_key(cx)?)
}

/// A club's next match, by its key.
pub(crate) fn next_match_of(cx: &Cx, key: (usize, usize)) -> Option<Next> {
    if let Some(records) = cx.state.records.as_ref() {
        let own = team(cx, records, key)?;
        return Some(Next {
            opponent: super::squad::opponent_key(cx, &own)?,
            home: own.next_venue() <= 0,
            kind: own.next_kind(),
            referee: own.referee(),
        });
    }
    let (game, season) = (cx.game, cx.state.season.as_ref()?);
    let m = season
        .next_match(&game.world, &game.calendar, key)
        .filter(|m| m.day < season.day + FIXTURE_AHEAD)?;
    let home = m.home == key;
    Some(Next { opponent: if home { m.away } else { m.home }, home, kind: LEAGUE, referee: 0 })
}

/// The title: the club, or both clubs, which plays at home and, in the
/// league, their places.
fn title(cx: &Cx, next: Option<&Next>) -> String {
    let (game, records) = (cx.game, cx.state.records.as_ref());
    let Some(key) = own_key(cx) else { return String::new() };
    let name = |key: (usize, usize)| -> (String, u8) {
        let team = records.and_then(|r| team(cx, r, key));
        let place = team.as_ref().map_or(0, |t| t.table_place());
        (super::squad::name_of(cx, team.as_deref(), key), place)
    };
    let (own_name, own_place) = name(key);
    let Some(next) = next else { return own_name };
    let (their_name, their_place) = name(next.opponent);
    if PLAIN_KINDS.contains(&next.kind) {
        return format!("{own_name} - {their_name}");
    }
    let side = |name: &str, place: u8, home: bool| {
        if next.kind == LEAGUE && own_place != 0 {
            let text = game.text(if home { HOME_PLACE } else { AWAY_PLACE });
            text.replacen("%s", name, 1).replacen("%d", &place.to_string(), 1)
        } else {
            game.text(if home { HOME } else { AWAY }).replacen("%s", name, 1)
        }
    };
    format!(
        "{} - {}",
        side(&own_name, own_place, next.home),
        side(&their_name, their_place, !next.home)
    )
}

/// How the club fares against the opponent at either's home over the
/// seasons kept and this one (`FUN_0040dc10`): a picture if clearly better
/// or worse.
fn show_record(cx: &Cx, view: &mut View, next: Option<&Next>) {
    let Some(c) = control(cx.dialog, RECORD) else { return };
    let picture = (|| {
        let records = cx.state.records.as_ref()?;
        let next = next?;
        let ours = team(cx, records, own_key(cx)?)?;
        let theirs = team(cx, records, next.opponent)?;
        let calendar: &Calendar = &cx.game.calendar;
        let at_ours = a3_core::opponent::home_record(records, calendar, &ours, &theirs);
        let at_theirs = a3_core::opponent::home_record(records, calendar, &theirs, &ours);
        let balance =
            at_ours[0] as i32 + at_theirs[2] as i32 - at_ours[2] as i32 - at_theirs[0] as i32;
        if balance >= RECORD_MARGIN {
            Some(GOOD_RECORD)
        } else if balance <= -RECORD_MARGIN {
            Some(BAD_RECORD)
        } else {
            None
        }
    })();
    view.controls[c].hidden = picture.is_none();
    view.set_picture(c, picture.map(Picture::graphic));
}

/// A stepping button's label: its text, and the name of its state.
fn label(cx: &Cx, view: &mut View, i: usize) {
    let (game, dialog) = (cx.game, cx.dialog);
    let tables = &game.rules.tactics;
    let texts =
        [&tables.style_texts, &tables.hardness_texts, &tables.effort_texts, &tables.time_texts];
    let Some(button) = control(dialog, BUTTONS[i]) else { return };
    let state = view.controls[button].state.as_button().map_or(0, |b| b.step);
    let Some(c) = control(dialog, LABELS[i]) else { return };
    let name = texts[i].get(state).map_or("", |&t| game.text(t));
    view.set_text(c, format!("{}{LABEL_SEPARATOR}{name}", dialog.controls[c].text));
}

/// The stepping buttons' states into the club's tactics, as the screen is
/// left (`FUN_0058c6f5`).
fn keep_buttons(cx: &mut Cx, view: &View) {
    let states = button_states(cx, view);
    let tables = &cx.game.rules.tactics;
    change(cx, |t| t.keep_buttons(tables, states));
}

/// The stepping buttons' states, in the order of [`BUTTONS`].
pub(crate) fn button_states(cx: &Cx, view: &View) -> [usize; 5] {
    let dialog = cx.dialog;
    BUTTONS.map(|id| {
        control(dialog, id).and_then(|c| view.controls[c].state.as_button()).map_or(0, |b| b.step)
    })
}

/// Changes the club's tactics, and its records with them; a national
/// team's players into its coach's record, the rest as his turn ends.
fn change(cx: &mut Cx, change: impl FnOnce(&mut Tactics)) {
    let Some(key) = own_key(cx) else { return };
    change_of(cx, key, change);
}

/// Changes a club's tactics, by its key, as [`change`].
pub(crate) fn change_of(cx: &mut Cx, key: (usize, usize), change: impl FnOnce(&mut Tactics)) {
    let game = cx.game;
    let state = &mut *cx.state;
    let Some(season) = state.season.as_mut() else { return };
    let Some(club) = season.clubs.get_mut(&key) else { return };
    let before = club.tactics.picks;
    change(&mut club.tactics);
    let tactics = club.tactics;
    let own_ids: Vec<u16> = club.status.iter().map(|s| s.id).collect();
    let Some(records) = state.records.as_mut() else { return };
    let nation = |slot: usize| game.world.country(slot).map(|c| c.nation);
    // The players by their ids: the own in the squad, the opponent's in
    // his, a national team's as its loaded club lists them.
    let id = |records: &Records, pick: Option<Pick>| -> u16 {
        let Some(pick) = pick else { return 0 };
        if pick.club == key {
            return own_ids.get(pick.place).copied().unwrap_or(0);
        }
        let theirs: Vec<u16> = match pick.club {
            (NATIONAL_SLOT, land) => a3_core::national::team(records, land as i16)
                .map(|t| t.players().into_iter().filter(|&id| records.player(id).is_some()).collect())
                .unwrap_or_default(),
            (slot, number) => nation(slot)
                .zip(u16::try_from(number).ok())
                .and_then(|(n, c)| records.team(n, c))
                .map(Team::players)
                .unwrap_or_default(),
        };
        theirs.get(pick.place).copied().unwrap_or(0)
    };
    let ids = tactics.picks.map(|pick| id(records, pick));
    if key.0 == NATIONAL_SLOT {
        for which in (0..PICKS).filter(|&k| before[k] != tactics.picks[k]) {
            a3_core::national::set_pick(records, key.1 as i16, which, ids[which]);
        }
        return;
    }
    let Some(nation) = nation(key.0) else { return };
    let Some(team) = u16::try_from(key.1).ok().and_then(|n| records.team_mut(nation, n)) else {
        return;
    };
    tactics.write(team);
    let human = usize::from(team.human()).checked_sub(1);
    if let Some(extra) = human.and_then(|slot| records.extras.get_mut(slot)) {
        tactics.write_extra(extra, ids);
    }
}
