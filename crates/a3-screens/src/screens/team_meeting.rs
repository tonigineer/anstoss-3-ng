//! The team meeting before a human club's match (dialog 390,
//! `CMannschaftsbesprechung`, event 0xc5, [`a3_core::team_meeting`]).
//!
//! The init (`FUN_0051360f`) writes the manager's name into the question
//! (4762), the club behind the title ("%s - %s"), shows the first kind's
//! speeches and sets the sound button (4768) by the game's sounds
//! (`DAT_01bac566`: its second picture with them off); "Gegnerinfo"
//! (4770) is hidden against a national side. The bar (6238,
//! `OnClicked_IDC_ART`) lists another kind's speeches (`FUN_00513839`);
//! a row picked keeps its speech (`OnSelChange…`), which a later kind's
//! list leaves standing. OK keeps the picked speech, a double click
//! picks and keeps it (`OnClicked_IDOK` 0x513abc); with none picked OK
//! just closes, as cancel does. The sound button switches the sound; its
//! speech is not played. "Gegnerinfo" opens the opponent's info
//! (`FUN_004b1eea`), "Spielankündigung" the match's announcement (358 for
//! a league match, else 201).

use std::collections::HashMap;

use a3_core::team_meeting::{KINDS, Meeting, SPEECHES, Words};
use a3_files::rch::Dialog;
use a3_files::saq::EventTexts;

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::pointer::Target;
use crate::view::View;

pub const TEAM_MEETING: u16 = a3_core::cycle::dialogs::TEAM_MEETING;
const CAPTION_ID: u16 = super::halftime::CAPTION_ID;
const QUESTION: u16 = 4762;
const SPEECH_LIST: u16 = 4767;
const KIND_BAR: u16 = 6238;
const SOUND: u16 = 4768;
const ANNOUNCEMENT: u16 = 4769;
const OPPONENT_INFO: u16 = 4770;
/// The national side's number.
const NATIONAL: i16 = 200;

/// The dialog keeps its title to itself; the caption bar takes it.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(dialog) = dialogs.get_mut(&TEAM_MEETING) else { return };
    let caption = super::caption(dialog.frame, CAPTION_ID, dialog.title.clone());
    dialog.controls.insert(0, caption);
}

fn meeting(cx: &Cx) -> Option<Meeting> {
    cx.state.season.as_ref()?.meeting.clone()
}

#[derive(Default)]
pub struct TeamMeeting {
    /// The speeches the list shows, row by row.
    listed: Vec<u8>,
    /// The speech picked (+0x17d6).
    picked: Option<u8>,
    /// Whether the sound is on (+0x17fa).
    sound: bool,
}

impl TeamMeeting {
    /// The speeches of a kind into the list, none picked in it
    /// (`FUN_00513839`).
    fn show_kind(&mut self, cx: &Cx, view: &mut View, kind: usize) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(m), Some(records)) = (meeting(cx), cx.state.records.as_ref()) else { return };
        self.listed = a3_core::team_meeting::listed(records, &game.calendar, &m, kind);
        let texts = EventTexts::load(&game.dir);
        let words = |speech: u8| match SPEECHES[usize::from(speech) - 1].0 {
            Words::Text(id) => game.text(id).to_owned(),
            Words::Event(id) => texts.as_ref().and_then(|t| t.get(usize::from(id))).unwrap_or_default().to_owned(),
        };
        if let Some(list) = control(dialog, SPEECH_LIST).and_then(|c| view.list_mut(c)) {
            list.rows = self.listed.iter().map(|&s| words(s)).collect();
            list.selected = None;
            list.scroll = 0;
        }
    }

    fn show_sound(&self, cx: &Cx, view: &mut View) {
        if let Some(c) = control(cx.dialog, SOUND)
            && let Some(button) = view.controls[c].state.as_button_mut()
        {
            button.step = usize::from(!self.sound);
        }
    }

    /// The speech of the list's picked row, kept.
    fn pick(&mut self, cx: &Cx, view: &View) {
        let row = control(cx.dialog, SPEECH_LIST).and_then(|c| view.list(c)).and_then(|l| l.selected);
        if let Some(&speech) = row.and_then(|r| self.listed.get(r)) {
            self.picked = Some(speech);
        }
    }

    fn done(&self) -> Outcome {
        Outcome::Close(self.picked.map_or(Reply::Ok, |s| Reply::Choice(usize::from(s))))
    }
}

impl Screen for TeamMeeting {
    fn ids(&self) -> &[u16] {
        &[TEAM_MEETING]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        *self = Self::default();
        let Some(m) = meeting(cx) else { return };
        let name = cx.state.season.as_ref().and_then(|s| s.managers.get(m.manager)).map_or_else(String::new, |m| {
            format!("{} {}", m.first_name, m.last_name)
        });
        if let Some(c) = control(dialog, QUESTION) {
            let question = dialog.controls[c].text.replacen("%s", &name, 1);
            view.set_text(c, question);
        }
        let club = super::halftime::club_name(cx, m.club);
        set(view, dialog, CAPTION_ID, format!("{} - {club}", dialog.title));
        self.show_kind(cx, view, 0);
        self.sound = super::musik::sounds_on(cx);
        self.show_sound(cx, view);
        if let Some(c) = control(dialog, OPPONENT_INFO) {
            view.controls[c].hidden = m.opponent.1 == NATIONAL;
        }
        let announces = super::announcement::button_works(cx) && super::announcement::dialog_for(cx).is_some();
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => match dialog.controls[c].id {
                Some(ANNOUNCEMENT) => announces,
                Some(1 | 2 | SOUND | OPPONENT_INFO) => true,
                _ => false,
            },
            Target::Option { control: c, .. } => dialog.controls[c].id == Some(KIND_BAR),
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, double: bool) -> Outcome {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id;
        match target {
            Target::Option { control: c, item } if id(c) == Some(KIND_BAR) => {
                if item < KINDS.len() {
                    self.show_kind(cx, view, item);
                }
                Outcome::Stay
            }
            Target::Row { control: c, .. } if id(c) == Some(SPEECH_LIST) => {
                self.pick(cx, view);
                if double && self.picked.is_some() { self.done() } else { Outcome::Stay }
            }
            Target::Button(c) => match id(c) {
                Some(1) => self.done(),
                Some(2) => Outcome::Close(Reply::Cancel),
                Some(SOUND) => {
                    self.sound = !self.sound;
                    self.show_sound(cx, view);
                    Outcome::Stay
                }
                Some(OPPONENT_INFO) => {
                    let Some(m) = meeting(cx) else { return Outcome::Stay };
                    let records = cx.state.records.as_ref();
                    let team = records.and_then(|r| r.team(m.opponent.0.into(), u16::try_from(m.opponent.1).ok()?));
                    let Some(slot) = cx.game.world.slot_of(m.opponent.0.into()) else { return Outcome::Stay };
                    let dialog = super::opponent::dialog_for(records, team);
                    Outcome::Popup(Request::with(dialog, Args::Club(slot, m.opponent.1 as usize)))
                }
                Some(ANNOUNCEMENT) if super::announcement::button_works(cx) => {
                    super::announcement::dialog_for(cx).map_or(Outcome::Stay, |d| Outcome::Popup(Request::new(d)))
                }
                _ => Outcome::Stay,
            },
            _ => Outcome::Stay,
        }
    }
}
