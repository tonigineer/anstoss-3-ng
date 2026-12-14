//! A network game: the player's name and difficulty, birthday, and the list
//! of games to host or join.

use a3_core::cycle::dialogs::{
    LOAD_SELECT, NET_DETAILS, NET_GAMES, NET_NAME, QUESTION, TEAMMATES,
};
use a3_core::newgame::{Mode, Player};
use a3_files::rch::{Dialog, Kind};

use super::setup::{BIRTHDAY_SPINS, show_birthday, valid_date};
use super::{chosen, fill_in, fill_list, line_up_headers, set_chosen};
use crate::pointer::Target;
use crate::screens::{Args, Cx, Outcome, Reply, Request, Screen, control, indices, ok_or_cancel};
use crate::view::View;

const GAME_LIST: u16 = 4979;
const GAME_TABS: [f32; 3] = [0.0, 150.0, 205.0];
/// 425's two lists, and what its alert asks when nothing is picked:
/// `CAlertOkAbbruch` with text 0x13b9.
const SLOT_LIST: u16 = 5146;
const PLAYER_LIST: u16 = 6477;
const SLOT_TABS: [f32; 2] = [0.0, 120.0];
const NONE_PICKED: u16 = 5049;
/// 382's list of the players found over the network.
const TEAM_LIST: u16 = 4955;

/// The player's name and difficulty.
pub struct Name;

impl Screen for Name {
    fn ids(&self) -> &[u16] {
        &[NET_NAME]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let state = &cx.state;
        fill_in(view, cx.dialog, state.setup.current + 1, &state.player.name());
        let edits = edits(cx.dialog);
        if let [first, last, ..] = edits[..] {
            view.set_text(first, state.player.first_name.clone());
            view.set_text(last, state.player.last_name.clone());
            view.focus = Some(first);
        }
        set_chosen(view, cx.dialog, state.player.difficulty);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let (ok, cancel) = ok_or_cancel(cx.dialog, target);
        if ok {
            let state = &mut cx.state;
            if let [first, last, ..] = edits(cx.dialog)[..] {
                state.player.first_name = view.text(first).trim().to_owned();
                state.player.last_name = view.text(last).trim().to_owned();
            }
            remember_difficulty(view, cx.dialog, &mut state.player);
            return Outcome::Close(Reply::Ok);
        }
        if cancel { Outcome::Close(Reply::Cancel) } else { Outcome::Stay }
    }
}

/// The player's difficulty and birthday, for hosting a game.
pub struct Details;

impl Screen for Details {
    fn ids(&self) -> &[u16] {
        &[NET_DETAILS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let state = &cx.state;
        fill_in(view, cx.dialog, state.setup.current + 1, &state.player.name());
        set_chosen(view, cx.dialog, state.player.difficulty);
        show_birthday(view, cx.dialog, state.player.birthday, cx.game.world.start_year);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let (ok, _) = ok_or_cancel(cx.dialog, target);
        let player = &mut cx.state.player;
        match target {
            Target::Spin { control, up } => {
                let id = cx.dialog.controls[control].id.unwrap_or(0);
                if let Some(part) = BIRTHDAY_SPINS.iter().position(|&s| s == id) {
                    player.birthday[part] += if up { 1 } else { -1 };
                    player.birthday = valid_date(player.birthday);
                    show_birthday(view, cx.dialog, player.birthday, cx.game.world.start_year);
                }
                Outcome::Stay
            }
            _ if ok => {
                remember_difficulty(view, cx.dialog, player);
                Outcome::Close(Reply::Ok)
            }
            _ => Outcome::Stay,
        }
    }
}

/// The games on the network: the player's own when hosting, none found when
/// joining.
pub struct Games;

impl Screen for Games {
    fn ids(&self) -> &[u16] {
        &[NET_GAMES]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let state = &cx.state;
        let rows = if state.mode == Mode::Client {
            Vec::new()
        } else {
            let host = format!("{} {}", state.player.first_name, state.player.last_name);
            let host = if host.trim().is_empty() { "Trainer" } else { host.trim() };
            vec![format!("{host}\t1/4\toffen")]
        };
        fill_list(view, cx.dialog, GAME_LIST, rows, &GAME_TABS);
        line_up_headers(view, cx.dialog);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match ok_or_cancel(cx.dialog, target) {
            (true, _) => Outcome::Close(Reply::Ok),
            (_, true) => Outcome::Close(Reply::Cancel),
            _ => Outcome::Stay,
        }
    }
}

/// Which of a hosted or joined game's players to take over (`CDiLoadSelect`,
/// ctor `FUN_0050131c`, step 0x27 of the start dialog).
pub struct LoadSelect;

impl Screen for LoadSelect {
    fn ids(&self) -> &[u16] {
        &[LOAD_SELECT]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        // The dialog's refresh thread (`FUN_00501816`) fills both lists from
        // the session's players (`FUN_00501983`): 5146 gets each name and
        // four fields of its DirectPlay slot behind "%s\t%s\t%s\t%s\t%s",
        // 6477 the name and two of them behind "%s\t%s\t%s\t%s" — four slots
        // for the three the original hands it. Those fields live only in the
        // session's own blob; the replica's session holds just itself, so
        // both lists show its name alone, and nothing stands picked as long
        // as the thread has not run (`this`+0x1560 stays −1).
        let state = &cx.state;
        let host = format!("{} {}", state.player.first_name, state.player.last_name);
        let host = if host.trim().is_empty() { "Trainer".to_owned() } else { host.trim().to_owned() };
        fill_list(view, cx.dialog, SLOT_LIST, vec![host.clone()], &SLOT_TABS);
        fill_list(view, cx.dialog, PLAYER_LIST, vec![host], &SLOT_TABS);
        for id in [SLOT_LIST, PLAYER_LIST] {
            if let Some(list) = control(cx.dialog, id).and_then(|l| view.list_mut(l)) {
                list.selected = None;
            }
        }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        // Picking in either list picks in both: they hold the same players,
        // and one picked row (`this`+0x1560) counts for both.
        if let Target::Row { control: picked, row } = target {
            let id = cx.dialog.controls[picked].id;
            if id == Some(SLOT_LIST) || id == Some(PLAYER_LIST) {
                let other = if id == Some(SLOT_LIST) { PLAYER_LIST } else { SLOT_LIST };
                if let Some(list) = control(cx.dialog, other).and_then(|l| view.list_mut(l)) {
                    list.selected = Some(row);
                }
                return Outcome::Stay;
            }
        }
        // OK (`FUN_00501536`), its one button: with a player picked the
        // result record goes +2 and +4 and the dialog closes for him to be
        // taken over; with none it asks first. There is no cancel button.
        if ok_or_cancel(cx.dialog, target).0 {
            let picked = control(cx.dialog, SLOT_LIST)
                .and_then(|l| view.list(l))
                .and_then(|l| l.selected)
                .or_else(|| {
                    control(cx.dialog, PLAYER_LIST)
                        .and_then(|l| view.list(l))
                        .and_then(|l| l.selected)
                });
            return match picked {
                Some(_) => Outcome::Close(Reply::Ok),
                None => Outcome::Popup(Request::with(QUESTION, Args::Text(NONE_PICKED))),
            };
        }
        Outcome::Stay
    }

    fn answer(&mut self, _: &mut Cx, _: &mut View, reply: Reply) -> Outcome {
        // The alert's OK starts the refresh again and keeps the dialog
        // standing (`FUN_007a0bfd() == 2`); its cancel closes the dialog
        // as if cancelled (`CMyDialog::FUN_007a0d0e`).
        match reply {
            Reply::Ok => Outcome::Stay,
            _ => Outcome::Close(Reply::Cancel),
        }
    }
}

/// The teammates to look for in a network game (`CMitspielerAussuchen`, ctor
/// `FUN_006a3647`, step 0x24): the start dialog's switch has the step, but
/// nothing in the program ever sends it, so no road leads here.
pub struct Teammates;

impl Screen for Teammates {
    fn ids(&self) -> &[u16] {
        &[TEAMMATES]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        // The list fills as players are found over the network
        // (`FUN_007cb388`, their names by `FUN_007cb411`); the replica
        // looks none up.
        fill_list(view, cx.dialog, TEAM_LIST, Vec::new(), &[0.0]);
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        // The button with an id closes with the result taken (`FUN_006a39b1`:
        // record +2 and +4 to 1), the other one — pictures 2061 and 2062,
        // id-less — with it given up (`FUN_006a3a11`: +2 to 0).
        match target {
            Target::Button(c)
                if matches!(cx.dialog.controls[c].kind, Kind::Button { normal: 2061, .. }) =>
            {
                Outcome::Close(Reply::Cancel)
            }
            _ if ok_or_cancel(cx.dialog, target).0 => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

fn edits(dialog: &Dialog) -> Vec<usize> {
    indices(dialog, |k| matches!(k, Kind::Edit { .. }))
}

fn remember_difficulty(view: &View, dialog: &Dialog, player: &mut Player) {
    if let Some(difficulty) = chosen(view, dialog) {
        player.difficulty = difficulty;
    }
}
