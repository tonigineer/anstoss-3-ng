//! The transfer list (dialog 287, `CTransferlisteDialog`; TRANSFERLISTE.md
//! in the RE repo): every player listed for sale or loan, by position and
//! strength, narrowed by league or country, by new or own players and by
//! a least strength; the club's own players to take off the list, any
//! player to watch.

use std::collections::HashMap;

use a3_core::cycle::dialogs::{
    APPOINTMENTS, CURRENT_SQUAD, JOIN_TALKS, NO_DATE, NOTICE, QUESTION, TRANSFER_LIST, WATCH_LIST, WATCHED_PLAYER,
    WORLDS_BEST,
};
use a3_core::cycle::{Negotiation, Request};
use a3_core::finances::Balance as Figures;
use a3_core::records::Records;
use a3_core::transfers::{self, FREE_TRANSFER, LOAN, LOAN_WITH_OPTION, Listing, SALE, Watch};
use a3_files::rch::Dialog;

use super::finances::money64;
use super::hub::{self, Command};
use super::playerinfo::money;
use super::popups::{NO_INTEREST, WILL_NOT_TALK};
use super::{Args, Cx, Outcome, Reply, Screen, control, mark_inert, set};
use crate::pointer::{Grip, Target};
use crate::view::View;

const CAPTION_ID: u16 = 9936;
/// The list, the leagues' combo, all/new/own, the squad's button, the
/// least strength's spinner and figure, the count, the most to invest.
const LIST: u16 = 3937;
const LEAGUES: u16 = 3939;
const SHOW: u16 = 5658;
const SQUAD_BUTTON: u16 = 3940;
const STRENGTH_SPIN: u16 = 5660;
const STRENGTH: u16 = 5659;
const COUNT: u16 = 3936;
const INVESTABLE: u16 = 3941;
/// What the combo offers, by its values: all, the three leagues, the five
/// countries played, the rest abroad (the table at 0x88bd50).
const ALL_TEXT: u16 = 2345;
const LEAGUE_TEXTS: [u16; 3] = [2346, 2347, 2348];
const ABROAD_TEXT: u16 = 2349;
const ALL: i16 = 0;
const FIRST_COUNTRY: i16 = 4;
const COUNTRIES: i16 = 5;
const ABROAD: i16 = 9;
/// All, new, own.
const NEW: i16 = 1;
const OWN: i16 = 2;
/// A listing is new for six days.
const NEW_DAYS: i16 = 6;
/// The least strength's range.
const STRENGTHS: (i32, i32) = (1, 13);
/// The count line: none, one, and the dialog file's format for more.
const NONE_LISTED: u16 = 2392;
const ONE_LISTED: u16 = 2393;
/// "neu", the kinds of listing, "Kauf", "Frei", "ablösefrei", "Nein", the
/// weekdays from Sunday.
const NEW_TEXT: u16 = 2178;
const SALE_TEXT: u16 = 2217;
const LOAN_TEXT: u16 = 2218;
const OPTION_TEXT: u16 = 2219;
const FREE_TEXT: u16 = 3311;
const FREE_TRANSFER_TEXT: u16 = 4806;
const NO: u16 = 1029;
const WEEKDAYS: u16 = 1779;
/// After this day of the season a contract's last year counts as over.
const LATE: u16 = 216;
/// The rows' inks: the club's own players, the watched, the rest.
const OWN_INK: [u8; 3] = [255, 0, 0];
const WATCHED_INK: [u8; 3] = [0, 160, 0];
const OTHER_INK: [u8; 3] = [0, 0, 0];
/// An own player's refusals and the question to take him off.
const HAS_TALK: u16 = 3217;
const STAYS_LISTED: u16 = 3190;
const TAKE_OFF: u16 = 4072;
/// The watch list's: an own player, full, there already; and what
/// watching him again costs (`FUN_00418ab2`).
const IN_SQUAD: u16 = 3053;
const WATCH_FULL: u16 = 2436;
const WATCHED_ALREADY: u16 = 3052;
const WATCH_COST: i32 = 10_000;
/// The team record's observation cost (the club object's +0x27c).
const OBSERVATION_COST: usize = 0x4f4;
/// The row menu: info and the watch list.
const ROW_MENU: [Command; 2] = [Command::Info, Command::Watch];

/// The caption; the row menu.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    if let Some(dialog) = dialogs.get_mut(&TRANSFER_LIST) {
        dialog.controls.insert(0, super::caption(dialog.frame, CAPTION_ID, String::new()));
        dialog.controls.push(hub::menu_control());
    }
}

/// The transfer list.
#[derive(Default)]
pub struct TransferList {
    /// The filters: the combo's value, all/new/own, the least strength;
    /// the combo's values by its items.
    leagues: i16,
    show: i16,
    least: i16,
    values: Vec<i16>,
    /// The player whose menu is open, and the one asked about; whether
    /// another club's player is being dealt for, after which the list
    /// fills anew.
    menu_player: Option<u16>,
    asking: Option<u16>,
    dealing: bool,
    /// The player whose loan's terms are shown.
    loan: Option<u16>,
}

impl Screen for TransferList {
    fn ids(&self) -> &[u16] {
        &[TRANSFER_LIST]
    }

    /// The filters as the manager left them (`FUN_005a6616`).
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        self.menu_player = None;
        self.asking = None;
        let Some(records) = cx.state.records.as_ref() else { return };
        let manager = own_manager(cx, records);
        self.least = manager.map_or(records.globals.least_strength(), |m| m.least_strength());
        self.leagues = manager.map_or(ALL, |m| m.market_filter());
        self.show = manager.map_or(0, |m| m.market_show());
        let today = season_date(cx);
        let title = dialog.title.replacen("%s", &hub::date_text(game, today), 1);
        set(view, dialog, CAPTION_ID, title);
        if let Some(spin) = control(dialog, STRENGTH_SPIN).and_then(|c| view.value_mut(c)) {
            spin.range = STRENGTHS;
            spin.set(self.least.into());
        }
        set(view, dialog, STRENGTH, self.least.to_string());
        if let Some(c) = control(dialog, SHOW) {
            view.set_chosen(c, usize::try_from(self.show).unwrap_or(0));
        }
        if let Some(options) = control(dialog, SQUAD_BUTTON).and_then(|c| view.options_mut(c)) {
            options.actions = true;
        }
        self.fill(cx, view);
        self.fill_leagues(cx, view);
        if let Some((records, team)) = own_team(cx) {
            let figures = Figures::of(team, records.globals.fund_prices(), &records.agreed());
            set(view, dialog, INVESTABLE, money64(game, figures.investable()));
        }
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some(id) = self.menu_player.take() {
            return match hub::close_menu(cx, view, target).and_then(|i| ROW_MENU.get(i)) {
                Some(Command::Info) => {
                    // The info pages through the rows backwards (`AddHead`).
                    let rows = control(dialog, LIST).and_then(|l| view.list(l));
                    cx.state.paging_ids =
                        rows.map(|l| l.keys.iter().rev().map(|&k| k as u16).collect());
                    Outcome::Popup(Request::with(super::playerinfo::CURRENT, Args::Record(id)))
                }
                Some(Command::Watch) => watch_player(cx, id),
                _ => Outcome::Stay,
            };
        }
        let id = |c: usize| dialog.controls[c].id;
        match target {
            Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => {
                // The least strength is kept as the list is left.
                let least = self.least;
                let Some(records) = cx.state.records.as_mut() else {
                    return Outcome::Close(Reply::Ok);
                };
                records.globals.set_least_strength(least);
                if let Some(m) = own_manager_mut(cx) {
                    m.set_least_strength(least);
                }
                Outcome::Close(Reply::Ok)
            }
            Target::Option { control: c, item } if id(c) == Some(SHOW) => {
                // "Neuzugänge" refills even when it is lit.
                let show = item as i16;
                if show != self.show || show == NEW {
                    self.show = show;
                    self.fill(cx, view);
                    if let Some(m) = own_manager_mut(cx) {
                        m.set_market_show(show);
                    }
                }
                Outcome::Stay
            }
            Target::Option { control: c, .. } if id(c) == Some(SQUAD_BUTTON) => {
                Outcome::Popup(Request::new(CURRENT_SQUAD))
            }
            Target::Row { control: c, .. } if id(c) == Some(LEAGUES) => {
                let chosen = view.combo(c).and_then(|combo| combo.selected);
                let value = chosen.and_then(|i| self.values.get(i).copied());
                if let Some(value) = value.filter(|&v| v != self.leagues) {
                    self.leagues = value;
                    self.fill(cx, view);
                    if let Some(m) = own_manager_mut(cx) {
                        m.set_market_filter(value);
                    }
                }
                Outcome::Stay
            }
            Target::Spin { control: c, .. } if id(c) == Some(STRENGTH_SPIN) => {
                self.least = view.value(c).map_or(self.least, |v| v.value as i16);
                set(view, dialog, STRENGTH, self.least.to_string());
                self.fill(cx, view);
                Outcome::Stay
            }
            Target::Menu(grip @ Grip::Row { control: c, row }) if id(c) == Some(LIST) => {
                let player = view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied());
                if let Some(player) = player
                    && hub::show_menu(cx, view, grip, &ROW_MENU).is_some()
                {
                    self.menu_player = Some(player as u16);
                }
                Outcome::Stay
            }
            Target::Row { control: c, row } if id(c) == Some(LIST) => {
                let player = view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied());
                let Some(player) = player else { return Outcome::Stay };
                let outcome = self.click(cx, player as u16);
                if outcome == Outcome::Stay && std::mem::take(&mut self.dealing) {
                    self.fill(cx, view);
                }
                outcome
            }
            _ => Outcome::Stay,
        }
    }

    /// The question to take an own player off: a yes does, and the list
    /// is filled anew.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        if let Some(id) = self.asking.take()
            && reply == Reply::Ok
        {
            if let Some(records) = cx.state.records.as_mut() {
                transfers::take_off(records, id);
            }
            self.fill(cx, view);
        }
        // The loan's terms OKed: its credit, then its appointment.
        if let Some(id) = self.loan.take()
            && reply == Reply::Ok
            && let Some(outcome) = loan_accepted(cx, id)
        {
            return outcome;
        }
        if std::mem::take(&mut self.dealing) {
            self.fill(cx, view);
        }
        Outcome::Stay
    }
}

impl TransferList {
    /// The rows (`FUN_005a6b26`): the list sorted, then narrowed by the
    /// combo, by all/new/own and by the least strength as it is now; the
    /// scroll kept, no row selected; the count of all listed below.
    fn fill(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let Some(season) = cx.state.season.as_ref() else { return };
        let today = records.globals.day() as i16;
        let late = records.globals.day() > LATE;
        let year = i32::from(records.globals.start_year());
        let own = own_team(cx).map(|(_, t)| (t.country(), u16::from(t.number())));
        let watched = own_team(cx)
            .and_then(|(_, t)| usize::from(t.human()).checked_sub(1))
            .map_or_else(Vec::new, |slot| transfers::watched(records, slot));
        let listed = transfers::sorted(transfers::listings(records));
        let mut rows = Vec::new();
        let mut keys = Vec::new();
        let mut inks = Vec::new();
        for e in &listed {
            if e.id == 0 || !self.reads(records, e) {
                continue;
            }
            let shown = match self.show {
                NEW => e.day + NEW_DAYS >= today,
                OWN => own == Some((e.country, e.number)),
                _ => true,
            };
            if !shown {
                continue;
            }
            let Some((player, _, status)) = a3_core::load::any_player(records, &game.data, e.id)
            else {
                continue;
            };
            if i16::from(player.strength) < self.least {
                continue;
            }
            let record = records.player(e.id);
            let weeks = if e.day + NEW_DAYS < today {
                ((today - e.day + NEW_DAYS) / 7).to_string()
            } else {
                game.text(NEW_TEXT).to_owned()
            };
            let [main, second, third] = player.positions;
            let sides = match (second, third) {
                (0, _) => " ".to_owned(),
                (s, 0) => hub::abbreviation(game, s),
                (s, t) => format!("{}/{}", hub::abbreviation(game, s), hub::abbreviation(game, t)),
            };
            let nation = game.world.nation_codes.get(usize::from(status.nations[0])).cloned();
            let club = game.club_name(Some(records), e.country, e.number as i16);
            let years = status.contract.unwrap_or(0).clamp(0, i32::from(i8::MAX)) as i8;
            let kind = if years == 0 || (years == 1 && late) {
                game.text(FREE_TEXT).to_owned()
            } else {
                match e.kind {
                    LOAN => game.text(LOAN_TEXT).replacen("%s", &money(game, e.fee.into()), 1),
                    LOAN_WITH_OPTION => {
                        game.text(OPTION_TEXT).replacen("%s", &money(game, e.fee.into()), 1)
                    }
                    _ if e.terms == transfers::FREE_TRANSFER => {
                        game.text(FREE_TRANSFER_TEXT).to_owned()
                    }
                    _ => format!("{} ({})", game.text(SALE_TEXT), year + i32::from(years)),
                }
            };
            let talk = match transfers::talk_day(records, e.id) {
                Some(day) => game.text(WEEKDAYS + day.rem_euclid(7) as u16).to_owned(),
                None => game.text(NO).to_owned(),
            };
            rows.push(
                [
                    super::duties::short_name(cx, &player, e.id),
                    weeks,
                    hub::abbreviation(game, main),
                    sides,
                    player.strength.to_string(),
                    player.age(season.date()).to_string(),
                    nation.unwrap_or_default(),
                    club,
                    kind,
                    talk,
                ]
                .join("\t"),
            );
            let at_own = record.is_some_and(|r| {
                let [country, number] = r.club();
                own == Some((country, u16::from(number)))
            });
            let ink = if at_own {
                OWN_INK
            } else if watched.contains(&e.id) {
                WATCHED_INK
            } else {
                OTHER_INK
            };
            inks.push(Some(ink));
            keys.push(usize::from(e.id));
        }
        if let Some(c) = control(dialog, LIST) {
            let visible = crate::controls::list::visible_rows(&dialog.controls[c]);
            if let Some(list) = view.list_mut(c) {
                list.scroll = list.scroll.min(rows.len().saturating_sub(visible));
                list.selected = None;
                list.rows = rows;
                list.keys = keys;
                list.inks = inks;
            }
        }
        let line = match listed.len() {
            0 => game.text(NONE_LISTED).to_owned(),
            1 => game.text(ONE_LISTED).to_owned(),
            n => control(dialog, COUNT)
                .map(|c| dialog.controls[c].text.replacen("%d", &n.to_string(), 1))
                .unwrap_or_default(),
        };
        set(view, dialog, COUNT, line);
    }

    /// Whether the combo's choice takes a listing in: its club's league,
    /// a country played, the rest (`FUN_0075988a`).
    fn reads(&self, records: &Records, e: &Listing) -> bool {
        let globals = &records.globals;
        let played = globals.played(e.country.into());
        match self.leagues {
            1..=3 => {
                played
                    && league_level(records, e.country, e.number).min(2)
                        == i32::from(self.leagues - 1)
            }
            FIRST_COUNTRY => i16::from(e.country) == globals.main_country(),
            5..=8 => {
                let k = usize::try_from(self.leagues - 5).unwrap_or(0);
                globals.more_count() >= self.leagues - 4
                    && i16::from(e.country) == globals.more_countries()[k]
            }
            ABROAD => !played,
            _ => true,
        }
    }

    /// The combo's items: all, the leagues, the countries played, abroad;
    /// the filter's chosen (`FUN_005a7b12`).
    fn fill_leagues(&mut self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let mut items = vec![(ALL, game.text(ALL_TEXT).to_owned())];
        for (i, &text) in LEAGUE_TEXTS.iter().enumerate() {
            items.push((i as i16 + 1, game.text(text).to_owned()));
        }
        let more = records.globals.more_count();
        for slot in 1..=COUNTRIES {
            if slot <= more + 1 {
                let country = records.countries.slot_country(usize::try_from(slot).unwrap_or(0));
                let name = game.world.nation(u16::try_from(country).unwrap_or(0)).to_owned();
                items.push((FIRST_COUNTRY + slot - 1, name));
            }
        }
        items.push((ABROAD, game.text(ABROAD_TEXT).to_owned()));
        self.values = items.iter().map(|&(v, _)| v).collect();
        let chosen = self.values.iter().position(|&v| v == self.leagues);
        if let Some(combo) = control(dialog, LEAGUES).and_then(|c| view.combo_mut(c)) {
            combo.items = items.into_iter().map(|(_, t)| t).collect();
            combo.selected = chosen;
        }
    }

    /// A row clicked (`OnSelChange_IDC_TRANSFERLISTE_LISTE`): an own
    /// player has an appointment, will not come off, or is asked about;
    /// another club's player is bought.
    fn click(&mut self, cx: &Cx, id: u16) -> Outcome {
        let Some(records) = cx.state.records.as_ref() else { return Outcome::Stay };
        let own = own_team(cx).map(|(_, t)| (t.country(), u16::from(t.number())));
        let at_own = records.player(id).is_some_and(|r| {
            let [country, number] = r.club();
            own == Some((country, u16::from(number)))
        });
        if !at_own {
            // Another club's player: the checks without flags, then the
            // purchase; the list fills anew whatever comes of it.
            let Some(listing) = transfers::listings(records).into_iter().find(|e| e.id == id)
            else {
                return Outcome::Stay;
            };
            self.dealing = true;
            if let Some(outcome) = refusal(cx, id, Checks::None) {
                return outcome;
            }
            let outcome = purchase(cx, id, &listing).unwrap_or(Outcome::Stay);
            self.loan = to_terms(outcome).then_some(id);
            return outcome;
        }
        let notice = |text: u16| Outcome::Popup(Request::with(NOTICE, Args::Text(text)));
        if transfers::talk_day(records, id).is_some() {
            return notice(HAS_TALK);
        }
        let listing = transfers::listings(records).into_iter().find(|e| e.id == id);
        if listing.is_some_and(|e| e.terms != 1) {
            return notice(STAYS_LISTED);
        }
        let years = records.player(id).map_or(0, |r| {
            i32::from(r.contract() & 0xfff) - i32::from(records.globals.start_year())
        });
        if years > 1 || (years == 1 && records.globals.day() <= LATE) {
            self.asking = Some(id);
            return Outcome::Popup(Request::with(QUESTION, Args::TextFor(TAKE_OFF, id)));
        }
        Outcome::Stay
    }
}

/// A player put on the club's watch list (`FUN_00418ab2`): not one of
/// its own; when full, told; when there already, told and charged.
pub(crate) fn watch_player(cx: &mut Cx, id: u16) -> Outcome {
    let notice = |text: u16| Outcome::Popup(Request::with(NOTICE, Args::Text(text)));
    let Some(season) = cx.state.season.as_ref() else { return Outcome::Stay };
    let in_squad = season
        .manager()
        .and_then(|m| m.club)
        .and_then(|k| season.clubs.get(&k))
        .is_some_and(|c| c.status.iter().any(|s| s.id == id));
    if in_squad {
        return notice(IN_SQUAD);
    }
    let Some(index) = own_index(cx) else { return Outcome::Stay };
    let Some(records) = cx.state.records.as_mut() else { return Outcome::Stay };
    let Some(slot) = usize::from(records.teams[index].human()).checked_sub(1) else {
        return Outcome::Stay;
    };
    match transfers::watch(records, slot, id) {
        Watch::Added => Outcome::Stay,
        Watch::Full => notice(WATCH_FULL),
        Watch::Already => {
            let team = &mut records.teams[index];
            let cost = team.observation_cost().wrapping_add(WATCH_COST);
            team.put(OBSERVATION_COST, cost);
            notice(WATCHED_ALREADY)
        }
    }
}

/// How high a club plays: its league for a country with leagues, ten for
/// its amateur clubs, none abroad (`FUN_0063e2df`).
pub(crate) fn league_level(records: &Records, country: u8, number: u16) -> i32 {
    const AMATEURS: i32 = 10;
    let countries = &records.countries;
    let c = usize::from(country);
    match countries.kind(c) {
        1 | 2 if (number as i16) < countries.team_count(c) => {
            records.team(country.into(), number).map_or(AMATEURS, |t| i32::from(t.level()))
        }
        1 | 2 => AMATEURS,
        _ => 0,
    }
}

fn season_date(cx: &Cx) -> chrono::NaiveDate {
    cx.state.season.as_ref().map_or_else(|| a3_core::calendar::season_start(2025), |s| s.date())
}

/// The manager's club's team's index.
fn own_index(cx: &Cx) -> Option<usize> {
    let (slot, number) = cx.state.season.as_ref()?.manager()?.club?;
    let nation = cx.game.world.country(slot)?.nation;
    cx.state.records.as_ref()?.team_index(nation, u16::try_from(number).ok()?)
}

fn own_team<'a>(cx: &'a Cx) -> Option<(&'a Records, &'a a3_core::records::Team)> {
    let records = cx.state.records.as_ref()?;
    Some((records, records.teams.get(own_index(cx)?)?))
}

fn own_manager<'a>(cx: &Cx, records: &'a Records) -> Option<&'a a3_core::records::Manager> {
    let current = cx.state.season.as_ref()?.current;
    records.managers.get(records.human_slot(current)?)
}

fn own_manager_mut<'a>(cx: &'a mut Cx) -> Option<&'a mut a3_core::records::Manager> {
    let current = cx.state.season.as_ref()?.current;
    let records = cx.state.records.as_mut()?;
    let slot = records.human_slot(current)?;
    records.managers.get_mut(slot)
}

/// The world's best players (dialog 462, `CWeltbestenSpieler`): the best
/// of every position, with up to three of his abilities, and of every
/// ability, the keepers' last.
#[derive(Default)]
pub struct WorldsBest;

const BY_POSITION: u16 = 6016;
const BY_ABILITY: u16 = 6017;
const BEST_CAPTION: u16 = 9937;
const POSITIONS: u8 = 10;

pub(crate) fn compose_best(dialogs: &mut HashMap<u16, Dialog>) {
    if let Some(dialog) = dialogs.get_mut(&WORLDS_BEST) {
        dialog.controls.insert(0, super::caption(dialog.frame, BEST_CAPTION, dialog.title.clone()));
    }
}

impl Screen for WorldsBest {
    fn ids(&self) -> &[u16] {
        &[WORLDS_BEST]
    }

    /// Both lists (`FUN_005cbac5`).
    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        set(view, dialog, BEST_CAPTION, dialog.title.clone());
        let Some(records) = cx.state.records.as_ref() else { return };
        let Some(season) = cx.state.season.as_ref() else { return };
        let pitch = &game.rules.pitch;
        let today = season.date();
        let year = i32::from(records.globals.start_year());
        let stars = records.globals.stars();
        // A best player's figures after his position or ability: name,
        // age, his position (the ability list's), nation, club, value,
        // the contract's end.
        let row = |id: u16, position: bool| -> Option<(String, a3_core::world::Player)> {
            let (player, _, status) = a3_core::load::any_player(records, &game.data, id)?;
            let r = records.player(id)?;
            let years = status.contract.unwrap_or(0).max(0);
            let (value, until) = if years >= 1 {
                let value = super::playerinfo::market_value(game, &player, r, stars, years, today);
                (money(game, value), (year + years).to_string())
            } else {
                ("-".to_owned(), "-".to_owned())
            };
            let [country, number] = r.club();
            let fields = [
                records.known_as(id).unwrap_or_default(),
                player.age(today).to_string(),
                if position { hub::abbreviation(game, player.positions[0]) } else { String::new() },
                game.world
                    .nation_codes
                    .get(usize::from(status.nations[0]))
                    .cloned()
                    .unwrap_or_default(),
                game.club_name(Some(records), country, number.into()),
                value,
                until,
            ];
            Some((fields.join("\t"), player))
        };
        let mut rows = Vec::new();
        let mut icons = Vec::new();
        let mut keys = Vec::new();
        for position in 1..=POSITIONS {
            let id = stars[usize::from(position)];
            if id == 0 {
                continue;
            }
            let Some((text, player)) = row(id, false) else { continue };
            // Position, name, age, nation, club, value, contract.
            let mut fields: Vec<&str> = text.split('\t').collect();
            fields.remove(2);
            let abbreviation = hub::abbreviation(game, position);
            rows.push(format!("{abbreviation}\t{}", fields.join("\t")));
            icons.push(pitch.ability_icons(&player));
            keys.push(usize::from(id));
        }
        fill_list(view, dialog, BY_POSITION, rows, icons, keys);
        let (mut rows, mut icons, mut keys) = (Vec::new(), Vec::new(), Vec::new());
        let field = records.globals.best_by_ability().map(|id| (id, false));
        let keepers = records.globals.best_keepers_by_ability().map(|id| (id, true));
        for (ability, (id, keeper)) in field
            .iter()
            .enumerate()
            .chain(keepers.iter().enumerate())
            .map(|(a, &(id, keeper))| (a, (id, keeper)))
        {
            let Some(id) = u16::try_from(id).ok().filter(|&id| id != 0) else { continue };
            let Some((text, _)) = row(id, true) else { continue };
            rows.push(format!("\t{text}"));
            icons.push(pitch.ability_icon(keeper, true, ability).into_iter().collect());
            keys.push(usize::from(id));
        }
        fill_list(view, dialog, BY_ABILITY, rows, icons, keys);
        mark_inert(view, dialog, |_| true);
    }

    /// A row clicked: a poaching talk to book, asking for the wished day,
    /// the abilities' list with the contract's terms; the row does not stay
    /// chosen (`0x5cc740`, `0x5cc342`).
    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => {
                Outcome::Close(Reply::Ok)
            }
            Target::Row { control: c, row } if view.list(c).is_some() => {
                let player = view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied());
                if let Some(list) = view.list_mut(c) {
                    list.selected = None;
                }
                let terms = dialog.controls[c].id == Some(BY_ABILITY);
                player.map_or(Outcome::Stay, |p| negotiate(cx, p as u16, terms, true))
            }
            _ => Outcome::Stay,
        }
    }
}

/// A list's rows, each with its icons in the list's icon slots.
fn fill_list(
    view: &mut View,
    dialog: &Dialog,
    id: u16,
    rows: Vec<String>,
    icons: Vec<Vec<u16>>,
    keys: Vec<usize>,
) {
    let Some(c) = control(dialog, id) else { return };
    let slots = crate::controls::list::icon_slots(&dialog.controls[c]);
    if let Some(list) = view.list_mut(c) {
        list.inks = vec![None; rows.len()];
        list.rows = rows;
        list.row_icons =
            icons.into_iter().map(|row| slots.iter().copied().zip(row).collect()).collect();
        list.keys = keys;
        list.selected = None;
    }
}

/// The clubs human managers have, as (country, number).
fn human_clubs(records: &Records) -> Vec<(u8, i16)> {
    records.humans().map(|m| (m.country() as u8, m.team() as i16)).collect()
}

/// The club of a player's record, now.
fn present_club(records: &Records, id: u16) -> (u8, i16) {
    records.player(id).map_or((0, 0), |r| {
        let [country, number] = r.club();
        (country, i16::from(number))
    })
}

/// A player's name to nation, as the market's lists write them.
fn short_columns(cx: &Cx, id: u16) -> Option<(Vec<String>, a3_core::world::Player)> {
    let (game, records) = (cx.game, cx.state.records.as_ref()?);
    let (player, fitness, status) = a3_core::load::any_player(records, &game.data, id)?;
    let today = season_date(cx);
    let [main, second, third] = player.positions;
    let sides = match (second, third) {
        (0, _) => " ".to_owned(),
        (a, 0) => hub::abbreviation(game, a),
        (a, b) => format!("{}/{}", hub::abbreviation(game, a), hub::abbreviation(game, b)),
    };
    let picks = records.player(id).map_or(0, |r| r.picks());
    let unknown = matches!((picks & 0xc0) >> 6, 1 | 3);
    let strength = if unknown { "?".to_owned() } else { player.strength.to_string() };
    let pitch = &game.rules.pitch;
    let columns = vec![
        super::duties::short_name(cx, &player, id),
        hub::abbreviation(game, main),
        sides,
        strength,
        a3_core::lineup::form(fitness).to_string(),
        hub::tenths(pitch.strength(&player, fitness, status.doping)),
        player.age(today).to_string(),
        game.world.nation_codes.get(usize::from(status.nations[0])).cloned().unwrap_or_default(),
    ];
    Some((columns, player))
}

/// The row menu with the player's info alone.
const INFO_ONLY: [Command; 1] = [Command::Info];

/// The week's appointments (dialog 25, `CBekannteTermine`;
/// TERMINE-BEOBACHTUNG.md §2): every public negotiation of the week, by
/// the player's main position; red where the club's player is talked
/// about or a human club takes part.
#[derive(Default)]
pub struct Appointments {
    menu_player: Option<u16>,
    /// The player whose loan's terms are shown.
    loan: Option<u16>,
    /// The week-start form for all humans (+0xd94): no club of its own.
    week_start: bool,
    /// The talk 376 is asked about: the player and his listing.
    asked: Option<(u16, Listing)>,
    /// The clubs ticked in 376, going through `FUN_0047cffd` in turn.
    joining: Option<Joining>,
}

/// A talk joined from the week-start form: the player, his listing, the
/// day of his appointment, the ticked clubs still to go, and the club
/// whose loan terms are shown.
struct Joining {
    player: u16,
    listing: Listing,
    day: i16,
    clubs: std::collections::VecDeque<transfers::Side>,
    loan_for: Option<transfers::Side>,
}

/// The week-start form's notices when nobody may join: two humans or
/// more, the one human's day taken, no human with a club among one
/// manager or several.
const NOBODY_FREE: u16 = 3854;
const YOU_NOT_FREE: u16 = 3855;
const YOU_NO_CLUB: u16 = 3856;
const NOBODY_CLUB: u16 = 3857;

const TALKS_LIST: u16 = 1313;
const TALKS_CAPTION: u16 = 9938;
const RELEASE_FEE_TEXT: u16 = 2609;
const PURCHASE_TEXT: u16 = 3069;
const LOAN_KIND_TEXT: u16 = 3070;
const ALREADY_IN: u16 = 2350;
const GERMANY: u8 = 14;

pub(crate) fn compose_talks(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [APPOINTMENTS, WATCH_LIST, WATCHED_PLAYER] {
        if let Some(dialog) = dialogs.get_mut(&id) {
            let caption = super::caption(dialog.frame, TALKS_CAPTION, dialog.title.clone());
            dialog.controls.insert(0, caption);
            if id != WATCHED_PLAYER {
                dialog.controls.push(hub::menu_control());
            }
        }
    }
}

/// An exchange sort as the appointments' (`FUN_00762ba3`): every later row
/// that goes before swaps places.
pub(crate) fn swap_sort<T>(rows: &mut [T], before: impl Fn(&T, &T) -> bool) {
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            if before(&rows[j], &rows[i]) {
                rows.swap(i, j);
            }
        }
    }
}

impl Appointments {
    /// The rows (`FUN_0047c6f7`): scroll and selection reset. Red where
    /// the club's player is talked about (not in the week-start form), a
    /// human club takes part, or — in the week-start form — the player is
    /// a human club's.
    fn fill(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let late = records.globals.day() > LATE;
        let year = i32::from(records.globals.start_year());
        let own = own_team(cx)
            .filter(|_| !self.week_start)
            .map(|(_, t)| (t.country(), i16::from(t.number())));
        let humans = human_clubs(records);
        let position = |id: u16| records.player(id).map_or(0, |r| r.positions()[0]);
        let mut talks = transfers::appointments(records);
        swap_sort(&mut talks, |a, b| position(a.player) < position(b.player));
        let mut rows = Vec::new();
        let mut inks = Vec::new();
        let mut keys = Vec::new();
        for talk in talks.iter().filter(|t| t.kind != transfers::POACHING) {
            let Some((player_columns, _)) = short_columns(cx, talk.player) else { continue };
            let (country, number) = present_club(records, talk.player);
            let level = league_level(records, country, number as u16).min(2);
            let r = records.player(talk.player);
            let years = r.map_or(0, |r| i32::from(r.contract() & 0xfff) - year);
            let kind = match talk.kind {
                transfers::RELEASE_FEE_TALK if country == GERMANY && level >= 2 => {
                    game.text(RELEASE_FEE_TEXT).to_owned()
                }
                transfers::RELEASE_FEE_TALK => {
                    money(game, i64::from(r.map_or(0, |r| r.fixed_fee())) * 10_000)
                }
                transfers::PURCHASE if years <= 0 || (years == 1 && late) => {
                    game.text(FREE_TEXT).to_owned()
                }
                transfers::PURCHASE => format!("{} ({})", game.text(PURCHASE_TEXT), year + years),
                transfers::LOAN_TALK => game.text(LOAN_KIND_TEXT).to_owned(),
                _ => "-".to_owned(),
            };
            let day = if talk.day >= 0 {
                game.text(WEEKDAYS + talk.day.rem_euclid(7) as u16).to_owned()
            } else {
                game.text(NO).to_owned()
            };
            // Name to strength, then the league, the age, the club, the
            // kind and the day.
            let mut columns = player_columns[..4].to_vec();
            columns.extend([
                (level + 1).to_string(),
                player_columns[6].clone(),
                game.club_name(Some(records), country, number),
                kind,
                day,
            ]);
            rows.push(columns.join("\t"));
            let ours = own == Some((country, number))
                || (self.week_start && humans.contains(&(country, number)));
            let human = talk.clubs.iter().any(|c| humans.contains(c));
            inks.push(Some(if ours || human { OWN_INK } else { OTHER_INK }));
            keys.push(usize::from(talk.player));
        }
        if let Some(list) = control(dialog, TALKS_LIST).and_then(|c| view.list_mut(c)) {
            list.rows = rows;
            list.inks = inks;
            list.keys = keys;
            list.scroll = 0;
            list.selected = None;
        }
    }
}

impl Appointments {
    /// A row clicked in the week-start form (`FUN_0047d95b`): the human
    /// clubs that may join, none → why not; a player with no appointment
    /// → nothing; else 376 to tick them.
    fn ask_who(&mut self, cx: &Cx, listing: Listing) -> Outcome {
        let Some(records) = cx.state.records.as_ref() else { return Outcome::Stay };
        let id = listing.id;
        let clubs = joinable(records, id);
        if clubs.is_empty() {
            let humans = a3_core::statistics::human_clubs(records);
            let text = match humans.as_slice() {
                [_, _, ..] => NOBODY_FREE,
                // `FUN_005a897f`: in the player's first appointment.
                [one] => {
                    let talks = transfers::appointments(records);
                    let first = talks.iter().find(|t| t.player == id);
                    if first.is_some_and(|t| t.clubs.contains(one)) {
                        ALREADY_IN
                    } else {
                        YOU_NOT_FREE
                    }
                }
                [] if records.globals.humans() == 1 => YOU_NO_CLUB,
                [] => NOBODY_CLUB,
            };
            return Outcome::Popup(Request::with(NOTICE, Args::Text(text)));
        }
        if transfers::talk_day(records, id).is_none() {
            return Outcome::Stay;
        }
        let mut list = [(0, 0); 4];
        for (slot, &club) in list.iter_mut().zip(&clubs) {
            *slot = club;
        }
        self.asked = Some((id, listing));
        let args = Args::JoinClubs { clubs: list, count: clubs.len().min(4) as u8 };
        Outcome::Popup(Request::with(JOIN_TALKS, args))
    }

    /// The ticked clubs in turn (`FUN_0047cffd`), each stopping at its
    /// popup; after the last 25 fills again.
    fn go_on(&mut self, cx: &mut Cx, view: &mut View) -> Outcome {
        while let Some(joining) = self.joining.as_mut() {
            let Some(club) = joining.clubs.pop_front() else {
                self.joining = None;
                self.fill(cx, view);
                break;
            };
            let (player, listing, day) = (joining.player, joining.listing, joining.day);
            match join_one(cx, player, &listing, club, day) {
                Joined::Done => {}
                Joined::Popup(outcome) => return outcome,
                Joined::Terms(outcome) => {
                    joining.loan_for = Some(club);
                    return outcome;
                }
            }
        }
        Outcome::Stay
    }
}

/// What one ticked club's join came to.
enum Joined {
    Done,
    Popup(Outcome),
    Terms(Outcome),
}

/// The human clubs that may join a player's appointment
/// (`FUN_0047dd6a`), in the globals' order: fewer than three talks this
/// week and, when he has a day, their planner free on it. The test of the
/// player's own club sets a flag nothing reads, so it is listed too.
fn joinable(records: &Records, id: u16) -> Vec<transfers::Side> {
    let day = transfers::talk_day(records, id);
    a3_core::statistics::human_clubs(records)
        .into_iter()
        .filter(|&club| transfers::talks_in_week(records, club) < TALKS_A_WEEK)
        .filter(|&club| {
            let Some(day) = day.and_then(|d| usize::try_from(d).ok()) else { return true };
            let slot = records
                .team(u16::from(club.0), club.1 as u16)
                .and_then(|t| usize::from(t.human()).checked_sub(1));
            slot.and_then(|s| records.planners.get(s)).is_some_and(|p| p.day(day).kind == 0)
        })
        .take(4)
        .collect()
}

/// One ticked club joins (`FUN_0047cffd`), as far as the replica can tell
/// the checks (not 267 nor 263): a fixed release fee beyond its credit
/// till the late days → 3071, captioned with the club; three talks this
/// week → 262; already at the table → 2350, captioned; a sale's fee
/// beyond what it can invest → 4073; else the join within the fortnight,
/// with no 412. A loan shows its terms first.
fn join_one(cx: &mut Cx, id: u16, listing: &Listing, club: transfers::Side, day: i16) -> Joined {
    let popup = |args| Joined::Popup(Outcome::Popup(Request::with(NOTICE, args)));
    let Some(records) = cx.state.records.as_ref() else { return Joined::Done };
    let Some(r) = records.player(id) else { return Joined::Done };
    let money = investable_of(records, club);
    if r.fixed_fee() != 0
        && records.globals.day() <= LATE
        && i64::from(r.fixed_fee()) * FEE_UNIT > money
    {
        return popup(Args::TextAtClub(NO_CREDIT, club.0, club.1));
    }
    if transfers::talks_in_week(records, club) >= TALKS_A_WEEK {
        let args = Args::RecordAt(id, club.0, club.1);
        return Joined::Popup(Outcome::Popup(Request::with(NO_DATE, args)));
    }
    let talks = transfers::appointments(records);
    if talks.iter().any(|t| t.player == id && t.clubs.contains(&club)) {
        return popup(Args::TextAtClub(ALREADY_IN, club.0, club.1));
    }
    match listing.kind {
        SALE => {
            let fee = if listing.terms == FREE_TRANSFER { 0 } else { transfer_fee(cx, id) };
            if fee > money {
                return popup(Args::Text(CREDIT_REFUSED));
            }
            let start = records.globals.week_start();
            if (0..FORTNIGHT).contains(&(day - start))
                && let Some(records) = cx.state.records.as_mut()
            {
                transfers::join_from_week_start(records, id, club, day);
            }
            Joined::Done
        }
        LOAN | LOAN_WITH_OPTION => match loan_terms(cx, id, listing, Some(club)) {
            Some((terms, _)) => Joined::Terms(terms),
            None => Joined::Done,
        },
        _ => Joined::Done,
    }
}

impl Screen for Appointments {
    fn ids(&self) -> &[u16] {
        &[APPOINTMENTS]
    }

    /// The rows (`FUN_0047c6f7`); the dialog file's caption.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        self.menu_player = None;
        self.week_start = args == Args::WeekStart;
        (self.asked, self.joining) = (None, None);
        set(view, cx.dialog, TALKS_CAPTION, cx.dialog.title.clone());
        self.fill(cx, view);
        mark_inert(view, cx.dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some(id) = self.menu_player.take() {
            return info_menu(cx, view, target, TALKS_LIST, id);
        }
        match target {
            Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => {
                Outcome::Close(Reply::Ok)
            }
            Target::Menu(grip @ Grip::Row { control: c, row })
                if dialog.controls[c].id == Some(TALKS_LIST) =>
            {
                self.menu_player = open_info_menu(cx, view, grip, c, row);
                Outcome::Stay
            }
            // The transfer list's request (`OnSelChange_IDC_BEKANNTE_LISTE`)
            // for a listed player: the checks with a fixed fee's credit,
            // then the purchase, which joins his appointment; no refill.
            Target::Row { control: c, row } if dialog.controls[c].id == Some(TALKS_LIST) => {
                let Some(records) = cx.state.records.as_ref() else { return Outcome::Stay };
                let Some(id) = view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied())
                else {
                    return Outcome::Stay;
                };
                let id = id as u16;
                let Some(listing) = transfers::listings(records).into_iter().find(|e| e.id == id)
                else {
                    return Outcome::Stay;
                };
                if self.week_start {
                    return self.ask_who(cx, listing);
                }
                if let Some(outcome) = refusal(cx, id, Checks::Credit) {
                    return outcome;
                }
                let outcome = purchase(cx, id, &listing).unwrap_or(Outcome::Stay);
                self.loan = to_terms(outcome).then_some(id);
                outcome
            }
            _ => Outcome::Stay,
        }
    }

    /// A loan's terms OKed: its credit, then its appointment; the list
    /// stays as it is. In the week-start form 376's ticks, and each club's
    /// popup answered, go on to the next club.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        if let Some((player, listing)) = self.asked.take() {
            let Reply::Choice(ticks) = reply else { return Outcome::Stay };
            let (Some(records), Some(day)) =
                (cx.state.records.as_ref(), cx.state.records.as_ref().and_then(|r| transfers::talk_day(r, player)))
            else {
                return Outcome::Stay;
            };
            let clubs = joinable(records, player)
                .into_iter()
                .enumerate()
                .filter(|(k, _)| ticks & 1 << k != 0)
                .map(|(_, c)| c)
                .collect();
            self.joining = Some(Joining { player, listing, day, clubs, loan_for: None });
            return self.go_on(cx, view);
        }
        if let Some(joining) = self.joining.as_mut() {
            if let Some(club) = joining.loan_for.take()
                && reply == Reply::Ok
            {
                let (player, listing, day) = (joining.player, joining.listing, joining.day);
                if let Some(outcome) = loan_joined(cx, player, &listing, club, day) {
                    return outcome;
                }
                self.fill(cx, view);
            }
            return self.go_on(cx, view);
        }
        if let Some(id) = self.loan.take()
            && reply == Reply::Ok
            && let Some(outcome) = loan_accepted(cx, id)
        {
            return outcome;
        }
        Outcome::Stay
    }
}

/// A right click on a list's row: the player's menu with his info.
fn open_info_menu(cx: &Cx, view: &mut View, grip: Grip, list: usize, row: usize) -> Option<u16> {
    let player = view.list(list).and_then(|l| l.keys.get(l.scroll + row).copied())?;
    hub::show_menu(cx, view, grip, &INFO_ONLY)?;
    Some(player as u16)
}

/// The menu's choice: the info, paging through the list's rows backwards.
fn info_menu(cx: &mut Cx, view: &mut View, target: Target, list: u16, id: u16) -> Outcome {
    if hub::close_menu(cx, view, target).and_then(|i| INFO_ONLY.get(i)).is_none() {
        return Outcome::Stay;
    }
    let rows = control(cx.dialog, list).and_then(|l| view.list(l));
    cx.state.paging_ids = rows.map(|l| l.keys.iter().rev().map(|&k| k as u16).collect());
    Outcome::Popup(Request::with(super::playerinfo::CURRENT, Args::Record(id)))
}

/// The watch list (dialog 27, `CBeobachtungslisteHaupt`;
/// TERMINE-BEOBACHTUNG.md §4): every watched player with his marks and
/// form; a click asks what to do with him; five scouts to send.
#[derive(Default)]
pub struct WatchList {
    menu_player: Option<u16>,
    /// The scouts' questions: the cost, then where to.
    asking: Option<(Scout, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Scout {
    Cost,
    Sent,
}

const WATCH_ROWS: u16 = 1330;
const WATCH_COUNT: u16 = 1329;
const REGIONS: u16 = 5843;
const NONE_WATCHED: u16 = 2611;
const ONE_WATCHED: u16 = 2612;
/// The marks: substituted, came on, banned, injured; a grade's half.
const MARK_TEXTS: [(u8, u16); 4] = [(0x20, 2171), (0x10, 2172), (0x80, 2174), (0x08, 2173)];
const PLAYED: u8 = 0x40;
const GRADE: u8 = 0x0f;
/// The scouts: busy there, busy elsewhere, the cost and where to.
const SCOUT_THERE: u16 = 4232;
const SCOUT_OUT: u16 = 4627;
const SCOUT_COST: u16 = 4626;
const SCOUT_SENT: u16 = 4133;
const REGION_NAMES: u16 = 4134;
const SCOUT_PRICE: i32 = 50_000;
/// The team's staff costs (the club object's +0x280).
const STAFF_COSTS: usize = 0x4f8;

impl Screen for WatchList {
    fn ids(&self) -> &[u16] {
        &[WATCH_LIST]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        self.menu_player = None;
        self.asking = None;
        if let Some(season) = cx.state.season.as_ref() {
            set(view, dialog, TALKS_CAPTION, hub::manager_title_of(game, season, &dialog.title));
        }
        if let Some(c) = control(dialog, REGIONS) {
            view.set_chosen(c, crate::controls::options::NONE);
        }
        self.fill(cx, view);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        if let Some(id) = self.menu_player.take() {
            return info_menu(cx, view, target, WATCH_ROWS, id);
        }
        let id = |c: usize| dialog.controls[c].id;
        match target {
            Target::Button(c) if crate::controls::button::is_ok(&dialog.controls[c]) => {
                Outcome::Close(Reply::Ok)
            }
            Target::Menu(grip @ Grip::Row { control: c, row }) if id(c) == Some(WATCH_ROWS) => {
                self.menu_player = open_info_menu(cx, view, grip, c, row);
                Outcome::Stay
            }
            Target::Row { control: c, row } if id(c) == Some(WATCH_ROWS) => {
                match view.list(c).and_then(|l| l.keys.get(l.scroll + row).copied()) {
                    Some(player) => {
                        Outcome::Popup(Request::with(WATCHED_PLAYER, Args::Record(player as u16)))
                    }
                    None => Outcome::Stay,
                }
            }
            // A scout sent: not where one is, nor while one is out
            // (`0x48067a`).
            Target::Option { control: c, item } if id(c) == Some(REGIONS) => {
                let Some(slot) = own_slot(cx) else { return Outcome::Stay };
                let Some(records) = cx.state.records.as_ref() else { return Outcome::Stay };
                let scouts = transfers::scouts(records, slot);
                let notice = |text| Outcome::Popup(Request::with(NOTICE, Args::Text(text)));
                if scouts.get(item).is_some_and(|&d| d > 0) {
                    return notice(SCOUT_THERE);
                }
                if scouts.iter().any(|&d| d > 0) {
                    return notice(SCOUT_OUT);
                }
                self.asking = Some((Scout::Cost, item));
                let args = Args::TextForMoney(SCOUT_COST, SCOUT_PRICE.into());
                Outcome::Popup(Request::with(QUESTION, args))
            }
            _ => Outcome::Stay,
        }
    }

    /// The scout's questions; back from a watched player, the list anew if
    /// he was dealt with.
    fn answer(&mut self, cx: &mut Cx, view: &mut View, reply: Reply) -> Outcome {
        match self.asking.take() {
            Some((Scout::Cost, region)) if reply == Reply::Ok => {
                self.asking = Some((Scout::Sent, region));
                let args = Args::TextForText(SCOUT_SENT, REGION_NAMES + region as u16);
                Outcome::Popup(Request::with(QUESTION, args))
            }
            Some((Scout::Sent, region)) => {
                let today = cx.state.records.as_ref().map_or(0, |r| r.globals.day() as i16);
                let (Some(slot), Some(index)) = (own_slot(cx), own_index(cx)) else {
                    return Outcome::Stay;
                };
                if let Some(records) = cx.state.records.as_mut() {
                    transfers::send_scout(records, slot, region, today);
                    let team = &mut records.teams[index];
                    let cost = team.observation_cost().wrapping_add(SCOUT_PRICE);
                    team.put(OBSERVATION_COST, cost);
                    let staff = team.get::<i32>(STAFF_COSTS).wrapping_add(SCOUT_PRICE);
                    team.put(STAFF_COSTS, staff);
                }
                Outcome::Stay
            }
            Some(_) => Outcome::Stay,
            None => {
                if reply == Reply::Ok {
                    self.fill(cx, view);
                }
                Outcome::Stay
            }
        }
    }
}

impl WatchList {
    /// The rows (`FUN_0047fdee`): every place with a player, in order;
    /// the list at its top; the count of rows below.
    fn fill(&self, cx: &Cx, view: &mut View) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Some(records) = cx.state.records.as_ref() else { return };
        let Some(slot) = own_slot(cx) else { return };
        let year = i32::from(records.globals.start_year());
        let mut rows = Vec::new();
        let mut keys = Vec::new();
        for w in transfers::watch_list(records, slot) {
            let Some((mut columns, _)) = short_columns(cx, w.id) else { continue };
            let Some((_, fitness, status)) = a3_core::load::any_player(records, &game.data, w.id)
            else {
                continue;
            };
            let form = a3_core::lineup::form(fitness);
            let average = if w.matches != 0 {
                (f64::from(w.form_sum) / f64::from(w.matches)) as f32
            } else {
                form as f32
            };
            let marks: String = w
                .marks
                .iter()
                .take_while(|&&b| b != 0)
                .map(|&b| match MARK_TEXTS.iter().find(|&&(bit, _)| b & bit != 0) {
                    Some(&(_, text)) => game.text(text).to_owned(),
                    None if b & PLAYED != 0 && b & GRADE == 0 => "-".to_owned(),
                    None if b & PLAYED != 0 => ((b & GRADE) / 2).to_string(),
                    None => String::new(),
                })
                .collect();
            let trend = match (form as f32).partial_cmp(&average) {
                Some(std::cmp::Ordering::Greater) => "+",
                Some(std::cmp::Ordering::Less) => "-",
                _ => " ",
            };
            let years = status.contract.unwrap_or(0);
            let until = if years >= 1 { (year + years).to_string() } else { "-".to_owned() };
            columns.extend([
                super::playerinfo::one_decimal(f64::from(average)),
                marks,
                trend.to_owned(),
                until,
            ]);
            rows.push(columns.join("\t"));
            keys.push(usize::from(w.id));
        }
        let count = rows.len();
        if let Some(list) = control(dialog, WATCH_ROWS).and_then(|c| view.list_mut(c)) {
            list.inks = vec![Some(OTHER_INK); count];
            list.rows = rows;
            list.keys = keys;
            list.scroll = 0;
            list.selected = None;
        }
        let line = match count {
            0 => game.text(NONE_WATCHED).to_owned(),
            1 => game.text(ONE_WATCHED).to_owned(),
            n => control(dialog, WATCH_COUNT)
                .map(|c| dialog.controls[c].text.replacen("%d", &n.to_string(), 1))
                .unwrap_or_default(),
        };
        set(view, dialog, WATCH_COUNT, line);
    }
}

/// The club's human slot, which its watch list is kept by.
fn own_slot(cx: &Cx) -> Option<usize> {
    own_team(cx).and_then(|(_, t)| usize::from(t.human()).checked_sub(1))
}

/// A watched player's choices (dialog 28, `CBeobachtungAngeklickt`):
/// negotiations, off the list, nothing.
#[derive(Default)]
pub struct WatchedPlayer {
    id: u16,
    /// Whether the planner is open to book a talk.
    booking: bool,
}

const CHOICES: u16 = 1333;
const NEGOTIATE: usize = 0;
const UNWATCH: usize = 1;
const QUESTION_FRAMES: std::ops::RangeInclusive<u16> = 1745..=1753;
const BALL: u16 = 1336;
/// The refusals the replica can tell, in the game's order
/// (`FUN_005a5ac2` with the flags 0x0dd00000).
const ON_LIST: u16 = 2360;
const RETIRING_TEXT: u16 = 3135;
const SIGNED_ELSEWHERE: u16 = 3077;
const TALK_THIS_WEEK: u16 = 2512;
const IN_OWN_TEAM: u16 = 4307;
/// A club books three negotiations a week at most.
const TALKS_A_WEEK: usize = 3;
const THREE_TALKS: u16 = 4237;
/// What a purchase or a joined day may meet: no credit for the fixed
/// release fee or the fee, the day taken, the seller's three talks.
const NO_CREDIT: u16 = 3071;
const CREDIT_REFUSED: u16 = 4073;
const DAY_TAKEN: u16 = 2503;
const SELLER_FULL: u16 = 4963;
const NO_TIME: u16 = 4181;
/// R+0x161: how often he may still move this season (L+0x98), and the
/// notice when none is left.
const MOVES_LEFT: usize = 0x161;
const NO_MOVE_LEFT: u16 = 2361;
/// A release fee's unit.
const FEE_UNIT: i64 = 10_000;
/// The week planner, and what it books for a poaching talk and for the
/// transfer list's; a fixed day joined within a fortnight.
const PLANNER: u16 = super::planner::PLANNER;
const POACHING_DAY: u8 = 0x0d;
const PURCHASE_DAY: u8 = 0x0e;
const FORTNIGHT: i16 = 14;

impl Screen for WatchedPlayer {
    fn ids(&self) -> &[u16] {
        &[WATCHED_PLAYER]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        set(view, dialog, TALKS_CAPTION, dialog.title.clone());
        if let Args::Record(id) = args {
            self.id = id;
        }
        if let Some(c) = control(dialog, CHOICES) {
            view.set_chosen(c, crate::controls::options::NONE);
        }
        question_ball(view, dialog);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Option { control: c, item } = target else { return Outcome::Stay };
        if cx.dialog.controls[c].id != Some(CHOICES) {
            return Outcome::Stay;
        }
        match item {
            // 28 closes once the planner has booked (`0x47f6a2`).
            NEGOTIATE => {
                let outcome = negotiate(cx, self.id, true, false);
                self.booking = to_planner(outcome);
                outcome
            }
            UNWATCH => {
                if let Some(slot) = own_slot(cx)
                    && let Some(records) = cx.state.records.as_mut()
                {
                    transfers::unwatch(records, slot, self.id);
                }
                Outcome::Close(Reply::Ok)
            }
            _ => Outcome::Close(Reply::Cancel),
        }
    }

    /// The planner booked: 28 closes, the watch list fills anew.
    fn answer(&mut self, _: &mut Cx, _: &mut View, reply: Reply) -> Outcome {
        if std::mem::take(&mut self.booking) && reply == Reply::Ok {
            return Outcome::Close(Reply::Ok);
        }
        Outcome::Stay
    }
}

/// Whether an outcome opens the week planner.
fn to_planner(outcome: Outcome) -> bool {
    matches!(outcome, Outcome::Popup(Request { screen: PLANNER, .. }))
}

/// A question popup's ball, back and forth.
pub(crate) fn question_ball(view: &mut View, dialog: &Dialog) {
    if let Some(ball) = control(dialog, BALL).and_then(|b| view.anim_mut(b)) {
        ball.frames = QUESTION_FRAMES.chain(QUESTION_FRAMES.rev().skip(1)).collect();
        ball.frames.pop();
        ball.playing = true;
    }
}

/// Which checks an opener asks for (`FUN_005a5ac2`'s flags): the
/// poaching talks' (28, 306 and 155 0x0dd00000, 462 0x07c00000 — they
/// differ only in what the replica cannot tell) add 2512, 4307 and 2360;
/// 25's (0x200000) a fixed release fee's credit; 287's none.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Checks {
    Poaching,
    Credit,
    None,
}

/// A refusal the notices give.
fn notice(text: u16) -> Outcome {
    Outcome::Popup(Request::with(NOTICE, Args::Text(text)))
}

/// The checks before a negotiation, as far as the replica can tell them,
/// in the game's order: the outcome to show — a notice, or the man's own
/// no opening a dialog of its own. Of `FUN_005a5ac2`'s four codes the
/// replica cannot tell only the last, 4804.
fn refusal(cx: &Cx, id: u16, checks: Checks) -> Option<Outcome> {
    let records = cx.state.records.as_ref()?;
    let own = own_side(cx)?;
    let talks = transfers::appointments(records);
    if talks.iter().any(|t| t.player == id && t.clubs.contains(&own)) {
        return Some(notice(ALREADY_IN));
    }
    let r = records.player(id)?;
    if let Some(no) = own_no(cx, records, id) {
        return Some(no);
    }
    if r.retiring() & 0x80 != 0 {
        return Some(notice(RETIRING_TEXT));
    }
    if r.get::<u8>(0x14c) != 0 {
        return Some(notice(SIGNED_ELSEWHERE));
    }
    if checks == Checks::Poaching {
        if talks.iter().any(|t| t.player == id) {
            return Some(notice(TALK_THIS_WEEK));
        }
        if present_club(records, id) == own {
            return Some(notice(IN_OWN_TEAM));
        }
        if transfers::listings(records).iter().any(|e| e.id == id) {
            return Some(notice(ON_LIST));
        }
    }
    // A fixed release fee must be within credit until the season's late
    // days (`FUN_00767b6a`).
    let listing = transfers::listings(records).into_iter().find(|e| e.id == id);
    if checks == Checks::Credit
        && listing.is_some_and(|e| e.terms != FREE_TRANSFER)
        && r.fixed_fee() != 0
        && records.globals.day() <= LATE
        && investable(cx) < i64::from(r.fixed_fee()) * FEE_UNIT
    {
        return Some(notice(NO_CREDIT));
    }
    if transfers::talks_in_week(records, own) >= TALKS_A_WEEK {
        return Some(notice(THREE_TALKS));
    }
    None
}

/// The man's own nos, `FUN_005a5ac2`'s codes 2 and 3. The selling club
/// refuses talks for him once its Team record byte at +0x30c carries the
/// buying manager's bit (`FUN_007583e1`): the day-ratio routine
/// `FUN_0076e9c1` sets it, and it shares that byte with the shirt sums the
/// settlement writes — the original reads the same aliased byte, so the
/// replica carries it with the record unchanged. And a man has no interest
/// in a club his strength is wanted no further up than (`FUN_00758468`'s
/// no, [`a3_core::bids::suits`]).
fn own_no(cx: &Cx, records: &Records, id: u16) -> Option<Outcome> {
    let r = records.player(id)?;
    let bit = own_manager(cx, records).map_or(0, |m| u32::from(m.human())) & 0x1f;
    let [country, number] = r.club();
    if country != 0
        && records
            .team(u16::from(country), u16::from(number))
            .is_some_and(|club| club.get::<u8>(0x30c) & (1u8 << bit) != 0)
    {
        return Some(Outcome::Popup(Request::with(WILL_NOT_TALK, Args::Record(id))));
    }
    if own_team(cx).is_some_and(|(_, club)| !a3_core::bids::suits(records, &r, club)) {
        return Some(Outcome::Popup(Request::with(NO_INTEREST, Args::Record(id))));
    }
    None
}

/// NORACSA's hit's talk (157's "Verhandlungstermin ausmachen",
/// `FUN_007a71f7` item 0): its own checks in its order — signed
/// elsewhere, no move left this season (L+0x98, `FUN_007588bc`, 2361),
/// the man's own nos, on the transfer list, a talk of his already
/// running (`FUN_007647b4`, 4181) — then the week planner books a
/// poaching talk. `FUN_007647b4` looks him up in three lists
/// (`FUN_00763471`, `FUN_00763087`, `FUN_00761bca`), not decoded: the
/// replica asks the appointments alone.
pub(crate) fn negotiate_found(cx: &Cx, id: u16) -> Outcome {
    let refusal = || -> Option<Outcome> {
        let records = cx.state.records.as_ref()?;
        let r = records.player(id)?;
        if r.get::<u8>(0x14c) != 0 {
            return Some(notice(SIGNED_ELSEWHERE));
        }
        if r.get::<u8>(MOVES_LEFT) == 0 {
            return Some(notice(NO_MOVE_LEFT));
        }
        if let Some(no) = own_no(cx, records, id) {
            return Some(no);
        }
        if transfers::listings(records).iter().any(|e| e.id == id) {
            return Some(notice(ON_LIST));
        }
        if transfers::appointments(records).iter().any(|t| t.player == id) {
            return Some(notice(NO_TIME));
        }
        None
    };
    if let Some(outcome) = refusal() {
        return outcome;
    }
    let n = Negotiation {
        player: id,
        kind: transfers::POACHING,
        planner: POACHING_DAY,
        terms: false,
        chosen: false,
        join: None,
    };
    Outcome::Popup(Request::with(PLANNER, Args::Negotiation(n)))
}

/// A poaching talk (28, 306, 155, 462): past the checks, the week
/// planner to book it in, with the contract's terms or without; whether
/// it asks for the wished day.
pub(crate) fn negotiate(cx: &Cx, id: u16, terms: bool, chosen: bool) -> Outcome {
    if let Some(outcome) = refusal(cx, id, Checks::Poaching) {
        return outcome;
    }
    let n = Negotiation {
        player: id,
        kind: transfers::POACHING,
        planner: POACHING_DAY,
        terms,
        chosen,
        join: None,
    };
    Outcome::Popup(Request::with(PLANNER, Args::Negotiation(n)))
}

/// A listed player bought (`FUN_005a5da3` with a sale): the fee within
/// what can be invested; with no appointment for him the planner to book
/// one in, unless his club sits at three this week; with one this
/// fortnight, the planner to join it, unless the day is taken. Loans are
/// not built; nothing to do is none.
fn purchase(cx: &Cx, id: u16, listing: &Listing) -> Option<Outcome> {
    let notice = |text: u16| Some(Outcome::Popup(Request::with(NOTICE, Args::Text(text))));
    if listing.kind != SALE {
        return loan_terms(cx, id, listing, None).map(|(terms, _)| terms);
    }
    let fee = if listing.terms == FREE_TRANSFER { 0 } else { transfer_fee(cx, id) };
    if fee > investable(cx) {
        return notice(CREDIT_REFUSED);
    }
    talk(cx, id, transfers::PURCHASE)
}

/// The appointment of a purchase or a loan (`FUN_005a5673`,
/// `FUN_005a58cb`): with no appointment for the player the planner to book
/// one in, unless his club sits at three talks this week; with one this
/// fortnight, the planner to join it, unless the day is taken. A purchase
/// asks for the wished day and needs a seller to join; a loan neither.
fn talk(cx: &Cx, id: u16, kind: i16) -> Option<Outcome> {
    let notice = |text: u16| Some(Outcome::Popup(Request::with(NOTICE, Args::Text(text))));
    let records = cx.state.records.as_ref()?;
    let purchase = kind == transfers::PURCHASE;
    let seller = records.player(id).map(|r| r.club()).filter(|&[country, _]| country != 0);
    let seller = seller.map(|[country, number]| (country, i16::from(number)));
    let mut n = Negotiation {
        player: id,
        kind,
        planner: PURCHASE_DAY,
        terms: false,
        chosen: purchase,
        join: None,
    };
    match transfers::talk_day(records, id) {
        None => {
            let full = |s| transfers::talks_in_week(records, s) >= TALKS_A_WEEK;
            if purchase && seller.is_some_and(full) {
                return notice(SELLER_FULL);
            }
            if !purchase && full(seller.unwrap_or((0, 0))) {
                return notice(if seller.is_some() { SELLER_FULL } else { NO_TIME });
            }
        }
        Some(day) => {
            if purchase {
                seller?;
            }
            let start = records.globals.week_start();
            if !(start..start + FORTNIGHT).contains(&day) {
                return None;
            }
            let own = own_side(cx)?;
            let slot = own_slot(cx)?;
            let taken = records.planners.get(slot).is_some_and(|p| p.day(day as usize).kind != 0);
            if taken || transfers::talks_on(records, own, day) {
                return notice(DAY_TAKEN);
            }
            n.join = Some(day);
        }
    }
    Some(Outcome::Popup(Request::with(PLANNER, Args::Negotiation(n))))
}

/// A listed loan's terms (`FUN_00622f7d`, then 290 or 289): the fees asked
/// beside the fair ones; and what its credit is tested against, the fair
/// fee.
fn loan_terms(
    cx: &Cx,
    id: u16,
    listing: &Listing,
    club: Option<transfers::Side>,
) -> Option<(Outcome, i32)> {
    let game = cx.game;
    let records = cx.state.records.as_ref()?;
    let today = cx.state.season.as_ref()?.date();
    let (player, _, status) = a3_core::load::any_player(records, &game.data, id)?;
    let r = records.player(id)?;
    let worth = super::playerinfo::worth(&player, r, records.globals.stars(), today);
    let years = status.contract.unwrap_or(0);
    use chrono::Datelike;
    let prices = game.rules.value.loan_prices(&worth, years, today.month());
    let (screen, args, cost) = if listing.kind == LOAN {
        let args = Args::LoanTerms {
            player: id,
            fee: listing.fee,
            fair_fee: prices.fee,
            option: 0,
            fair_option: 0,
            club,
        };
        (LOAN_TERMS, args, prices.fee)
    } else {
        let args = Args::LoanTerms {
            player: id,
            fee: listing.fee,
            fair_fee: prices.with_option,
            option: listing.option,
            fair_option: prices.option,
            club,
        };
        (OPTION_TERMS, args, prices.with_option)
    };
    Some((Outcome::Popup(Request::with(screen, args)), cost))
}

/// The terms OKed (`FUN_00622eb9`): the fair fee within what can be
/// invested, then the appointment, a loan's.
fn loan_accepted(cx: &Cx, id: u16) -> Option<Outcome> {
    let records = cx.state.records.as_ref()?;
    let listing = transfers::listings(records).into_iter().find(|e| e.id == id)?;
    let (_, cost) = loan_terms(cx, id, &listing, None)?;
    if cost > 0 && investable(cx) <= i64::from(cost) {
        return Some(Outcome::Popup(Request::with(NOTICE, Args::Text(CREDIT_REFUSED))));
    }
    talk(cx, id, transfers::LOAN_TALK)
}

/// A loan's terms OKed in the week-start form for a club
/// (`FUN_00622eb9`): beyond its credit → 4073; else the join within the
/// fortnight, kind 4. None when the list is to fill again.
fn loan_joined(
    cx: &mut Cx,
    id: u16,
    listing: &Listing,
    club: transfers::Side,
    day: i16,
) -> Option<Outcome> {
    let (_, cost) = loan_terms(cx, id, listing, Some(club))?;
    let records = cx.state.records.as_mut()?;
    if cost > 0 && investable_of(records, club) <= i64::from(cost) {
        return Some(Outcome::Popup(Request::with(NOTICE, Args::Text(CREDIT_REFUSED))));
    }
    if (0..FORTNIGHT).contains(&(day - records.globals.week_start())) {
        transfers::join_from_week_start(records, id, club, day);
    }
    None
}

/// Whether an outcome opens a loan's terms.
fn to_terms(outcome: Outcome) -> bool {
    matches!(outcome, Outcome::Popup(Request { screen: LOAN_TERMS | OPTION_TERMS, .. }))
}

/// A loan's terms (dialogs 290 `CTransferlisteLeiheOhneKaufoption` and 289
/// `…MitKaufoption`; LEIHE-TEILNAHME.md §1.3–1.4): the player's name, the
/// fee asked beside the fair one, the option's likewise; OK accepts.
#[derive(Default)]
pub struct LoanTerms;

const LOAN_TERMS: u16 = 290;
const OPTION_TERMS: u16 = 289;
/// Each dialog's name line, fee label, fee, option label and option.
const TERMS_LINES: [(u16, [u16; 5]); 2] =
    [(LOAN_TERMS, [3957, 3955, 3956, 0, 0]), (OPTION_TERMS, [3951, 3948, 3949, 3950, 3952])];

pub(crate) fn compose_loans(dialogs: &mut HashMap<u16, Dialog>) {
    for id in [LOAN_TERMS, OPTION_TERMS] {
        if let Some(dialog) = dialogs.get_mut(&id) {
            let caption = super::caption(dialog.frame, TALKS_CAPTION, dialog.title.clone());
            dialog.controls.insert(0, caption);
        }
    }
}

impl Screen for LoanTerms {
    fn ids(&self) -> &[u16] {
        &[LOAN_TERMS, OPTION_TERMS]
    }

    /// `0x5a9f70`, `0x5a9a9d`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let (game, dialog) = (cx.game, cx.dialog);
        let Args::LoanTerms { player, fee, fair_fee, option, fair_option, club } = args else {
            return;
        };
        // From the week-start form the caption names the club
        // (`FUN_0043e49f`, "%s - %s").
        if let Some((country, number)) = club {
            let name = game.club_name(cx.state.records.as_ref(), country, number);
            set(view, dialog, TALKS_CAPTION, format!("{} - {name}", dialog.title));
        }
        let Some(&(_, [name, fee_label, fee_figure, option_label, option_figure])) =
            TERMS_LINES.iter().find(|(id, _)| *id == view.id)
        else {
            return;
        };
        let name_of =
            cx.state.records.as_ref().and_then(|r| r.known_as(player)).unwrap_or_default();
        let m = |v: i32| money(game, v.into());
        let own = |id: u16| control(dialog, id).map(|c| dialog.controls[c].text.clone());
        let lines = [
            (name, own(name).map(|t| super::finances::printf(&t, &[&name_of]))),
            (fee_label, own(fee_label).map(|t| super::finances::printf(&t, &[&m(fair_fee)]))),
            (fee_figure, Some(m(fee))),
            (
                option_label,
                own(option_label).map(|t| super::finances::printf(&t, &[&m(fair_option)])),
            ),
            (option_figure, Some(m(option))),
        ];
        for (id, text) in lines {
            if let (true, Some(text)) = (id != 0, text) {
                set(view, dialog, id, text);
            }
        }
        question_ball(view, dialog);
        mark_inert(view, dialog, |_| true);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        let Target::Button(c) = target else { return Outcome::Stay };
        let button = &cx.dialog.controls[c];
        if crate::controls::button::is_ok(button) {
            Outcome::Close(Reply::Ok)
        } else if crate::controls::button::is_cancel(button) {
            Outcome::Close(Reply::Cancel)
        } else {
            Outcome::Stay
        }
    }
}

/// Who joins a talk from the week-start form (dialog 376
/// `CAnVerhandlungenTeilnehmen`; LEIHE-TEILNAHME.md §2.5): a box for
/// each club that may, labelled with its name, the rest hidden; a single
/// club's ticked. Only its OK closes it, answering the ticks.
#[derive(Default)]
pub struct JoinTalks;

const JOIN_BOXES: [u16; 4] = [4716, 4717, 4718, 4719];
const JOIN_OK: u16 = 4721;

impl Screen for JoinTalks {
    fn ids(&self) -> &[u16] {
        &[JOIN_TALKS]
    }

    /// `0x44482f`.
    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        let Args::JoinClubs { clubs, count } = args else { return };
        let records = cx.state.records.as_ref();
        for (k, &id) in JOIN_BOXES.iter().enumerate() {
            let Some(c) = control(dialog, id) else { continue };
            if k >= usize::from(count) {
                view.controls[c].hidden = true;
                continue;
            }
            let (country, number) = clubs[k];
            let name = cx.game.club_name(records, country, number);
            if let Some(check) = view.check_mut(c) {
                check.text = name;
                check.checked = count == 1;
            }
        }
        mark_inert(view, dialog, |_| true);
    }

    /// `0x444a45`: the boxes' states, as bits from the first.
    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let Target::Button(b) = target else { return Outcome::Stay };
        if dialog.controls[b].id != Some(JOIN_OK) {
            return Outcome::Stay;
        }
        let ticks = JOIN_BOXES
            .iter()
            .enumerate()
            .filter(|&(_, &id)| {
                control(dialog, id).and_then(|c| view.check(c)).is_some_and(|c| c.checked)
            })
            .fold(0, |bits, (k, _)| bits | 1 << k);
        Outcome::Close(Reply::Choice(ticks))
    }
}

/// What a listed player costs (`FUN_0070a393`): nothing with no contract
/// left, or one ending this season once its late days have come; else the
/// fixed release fee or his market value.
fn transfer_fee(cx: &Cx, id: u16) -> i64 {
    let game = cx.game;
    let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref())
    else {
        return 0;
    };
    let Some((player, _, status)) = a3_core::load::any_player(records, &game.data, id) else {
        return 0;
    };
    let Some(r) = records.player(id) else { return 0 };
    let years = status.contract.unwrap_or(0);
    if years < 1 || (years == 1 && records.globals.day() > LATE) {
        return 0;
    }
    if r.fixed_fee() != 0 {
        return i64::from(r.fixed_fee()) * FEE_UNIT;
    }
    let stars = records.globals.stars();
    super::playerinfo::market_value(game, &player, r, stars, years, season.date())
}

/// What the club can invest (`FUN_00622bd9`).
fn investable(cx: &Cx) -> i64 {
    own_team(cx).map_or(0, |(records, team)| {
        Figures::of(team, records.globals.fund_prices(), &records.agreed()).investable()
    })
}

/// What a club, by country and number, can invest (`FUN_00622bd9`).
fn investable_of(records: &Records, (country, number): transfers::Side) -> i64 {
    records.team(u16::from(country), number as u16).map_or(0, |team| {
        Figures::of(team, records.globals.fund_prices(), &records.agreed()).investable()
    })
}

/// The club as the appointments name it.
fn own_side(cx: &Cx) -> Option<transfers::Side> {
    own_team(cx).map(|(_, t)| (t.country(), i16::from(t.number())))
}
