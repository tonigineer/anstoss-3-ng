//! A human club's shoot-out takers before the round's first kick
//! (dialog 48, `CElferlisteSpiel`), which the start dialog opens on the
//! match thread's message 0xc000 (`CMyStartDialog::FUN_005de7ab`) once
//! `FUN_005de952` has listed the club's men on the pitch. Its caption is
//! text 1145 with the club's name (`FUN_00493a8c`); the list (1425,
//! `FUN_00493ca3`, rows by `FUN_004940df`) holds every listed man found
//! in the squad: his place, short name, position, abilities, strength or
//! "?" where it is unknown, and his penalties this season taken and
//! scored; the line below (1426) the club's penalties awarded, scored,
//! missed and the share scored. A click on a man puts him first, those
//! above him one down (`OnSelChange_IDC_ELFERLISTE_LISTEREIHENFOLGE`).
//!
//! The original wrote the order back into the shoot-out's list on OK
//! (`FUN_00493ffc`), and the kicks followed it. The replica walks the day
//! whole before the match screen opens, so its kicks keep the order the
//! saved penalty list gave, which is the order the dialog opens with.

use std::collections::HashMap;

use a3_core::season::ClubState;
use a3_files::rch::Dialog;

use super::{Args, Cx, Outcome, Reply, Screen, control, ok_or_cancel};
use crate::pointer::Target;
use crate::view::View;

pub(crate) const SHOOTOUT_TAKERS: u16 = 48;
const LIST: u16 = 1425;
const CLUB_LINE: u16 = 1426;
const CAPTION_ID: u16 = 9935;
/// "ANSTOSS 3 - Elfmeterliste %s".
const CAPTION: u16 = 1145;
/// Where a row shows the man's abilities, the dialog file's icon slots.
const ICON_COLUMNS: [f32; 3] = [180.0, 200.0, 220.0];

/// Puts the dialog's caption in its frame.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&SHOOTOUT_TAKERS) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, String::new());
    dialog.controls.insert(0, caption);
}

#[derive(Default)]
pub struct ShootoutTakersScreen {
    /// The club, by its country's slot and number, and its listed men as
    /// the dialog shows them, by their place in the squad.
    club: (usize, usize),
    list: Vec<usize>,
}

impl Screen for ShootoutTakersScreen {
    fn ids(&self) -> &[u16] {
        &[SHOOTOUT_TAKERS]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        *self = Self::default();
        let Args::ShootoutTakers { club: (nation, number), takers } = args else { return };
        let game = cx.game;
        let name = game.club_name(cx.state.records.as_ref(), nation, number);
        let caption = super::finances::printf(game.text(CAPTION), &[&name]);
        super::set(view, cx.dialog, CAPTION_ID, caption);
        let slot = game.world.slot_of(u16::from(nation)).unwrap_or(0);
        self.club = (slot, usize::try_from(number).unwrap_or(0));
        // a listed man the squad no longer holds gets no row
        if let Some(club) = self.state(cx) {
            self.list = takers
                .iter()
                .filter(|&&id| id != 0)
                .filter_map(|&id| club.status.iter().position(|s| s.id == id))
                .collect();
        }
        self.show(cx, view);
        self.club_line(cx, view, nation, number, &name);
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        if ok_or_cancel(cx.dialog, target).0 {
            return Outcome::Close(Reply::Ok);
        }
        match target {
            Target::Row { control: c, row } if cx.dialog.controls[c].id == Some(LIST) => {
                let scroll = view.list(c).map_or(0, |l| l.scroll);
                if scroll + row < self.list.len() {
                    let player = self.list.remove(scroll + row);
                    self.list.insert(0, player);
                }
                self.show(cx, view);
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }
}

impl ShootoutTakersScreen {
    fn state<'a>(&self, cx: &'a Cx) -> Option<&'a ClubState> {
        cx.state.season.as_ref()?.clubs.get(&self.club)
    }

    /// The rows: place, name, position, abilities, strength, and the
    /// man's penalties taken and scored.
    fn show(&self, cx: &Cx, view: &mut View) {
        let Some(club) = self.state(cx) else { return };
        let game = cx.game;
        let pitch = &game.rules.pitch;
        let records = cx.state.records.as_ref();
        let mut rows = Vec::new();
        let mut icons = Vec::new();
        for (rank, &p) in self.list.iter().enumerate() {
            let player = &club.players[p];
            let status = club.status.get(p).copied().unwrap_or_default();
            let kind = pitch.abbreviations.get(usize::from(player.positions[0])).copied();
            let strength = if status.strength_unknown {
                "?".to_owned()
            } else {
                let fitness = a3_core::lineup::fitness_of(&club.fitness, p);
                format!("{:.1}", pitch.strength(player, fitness, status.doping) as f32 / 10.0)
            };
            let [taken, scored] = records
                .and_then(|r| r.player(status.id))
                .map(|r| r.penalties())
                .unwrap_or_default()
                .map(|n| n.to_string());
            let name = super::duties::short_name(cx, player, status.id);
            let position = game.text(kind.unwrap_or(0) as u16).to_owned();
            rows.push([(rank + 1).to_string(), name, position, strength, taken, scored].join("\t"));
            icons.push(ICON_COLUMNS.into_iter().zip(pitch.ability_icons(player)).collect());
        }
        if let Some(list) = control(cx.dialog, LIST).and_then(|c| view.list_mut(c)) {
            list.inks = vec![None; rows.len()];
            list.rows = rows;
            list.row_icons = icons;
            list.selected = None;
        }
    }

    /// The club's penalties this season: awarded, scored, missed and the
    /// share scored, noughts where none was awarded.
    fn club_line(&self, cx: &Cx, view: &mut View, nation: u8, number: i16, name: &str) {
        let records = cx.state.records.as_ref();
        let team = records.and_then(|r| r.team(u16::from(nation), u16::try_from(number).ok()?));
        let [awarded, scored] = team.map(|t| t.penalties().map(u32::from)).unwrap_or_default();
        let line = if awarded == 0 {
            format!("{name}\t0\t0\t0\t0.0\t")
        } else {
            let share = f64::from(scored) * 100.0 / f64::from(awarded);
            let missed = awarded.saturating_sub(scored);
            format!("{name}\t{awarded}\t{scored}\t{missed}\t{share:.1}%\t")
        };
        if let Some(list) = control(cx.dialog, CLUB_LINE).and_then(|c| view.list_mut(c)) {
            list.inks = vec![None];
            list.rows = vec![line];
            list.row_icons = Vec::new();
            list.selected = None;
        }
    }
}
