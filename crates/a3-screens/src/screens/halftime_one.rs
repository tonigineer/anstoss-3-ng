//! The break's talk with one man (dialog 497, `CDiEinzelgespraechHalbzeit`),
//! opened by the break's tactics ([`super::halftime_tactics`]) once a
//! break ([`a3_core::one_to_one`]).
//!
//! Its fill (`FUN_00490936`) puts the break's manager's name behind the
//! caption ("%s %s"), blanks the man's fields and shows the
//! picture 0xd30, lists the men on the pitch as "name\tgrade", the grade
//! at the 45th minute "%.1f", and shuts the four talks once the break
//! has had its talk (`FUN_00492625`). Choosing a man
//! (`OnSelChange_IDC_LIST_004923f0`) shows his name (`FUN_006feb4d`),
//! his form today (`FUN_006ff037`), his grade, his morale (the handle's
//! +0xca) and his face (`DAT_00888870`). Each talk answers with the man's reaction in 6239 and shuts
//! the four; "Spielerinfo" (`OnClicked_IDC_INFO_0049232b`) opens his
//! info alone; OK closes (`OnClicked_IDOK_004923dd`).

use a3_core::live::Shown;
use a3_core::one_to_one::{self, Talk};
use a3_files::saq::EventTexts;

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, playerinfo, set};
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

pub const ONE_TO_ONE: u16 = 497;
/// The caption [`super::halftime::compose`] lays over the dialog.
const CAPTION_ID: u16 = 9947;
const NAME: u16 = 1866;
const PORTRAIT: u16 = 1256;
const FORM: u16 = 6231;
const GRADE: u16 = 6234;
const MORALE: u16 = 6232;
const ANSWER: u16 = 6239;
const LIST: u16 = 5248;
const TALKS: [(u16, Talk); 4] =
    [(6240, Talk::Praise), (6241, Talk::Criticise), (6242, Talk::BuildUp), (6243, Talk::WakeUp)];
const INFO: u16 = 5971;
const OK: u16 = 1;
/// The picture while nobody is chosen (`FUN_0079665d(0xd30)`).
const NOBODY_PICTURE: u16 = 0xd30;
/// What the fields show while nobody is chosen (`DAT_008804aa` and on).
const BLANK: &str = " ";

#[derive(Default)]
pub struct HalftimeOne {
    /// The men the list shows, in its rows.
    men: Vec<Shown>,
}

/// "%.1f" of a grade in tenths.
fn grade_text(s: &Shown) -> String {
    format!("{:.1}", f32::from(one_to_one::grade(s)) / 10.0)
}

fn name(cx: &Cx, id: u16) -> String {
    cx.state.records.as_ref().and_then(|r| r.known_as(id)).unwrap_or_default()
}

/// Shuts the four talks once the break has had its talk (`FUN_00492625`).
fn shut_talks(cx: &Cx, view: &mut View, spoken: bool) {
    for (id, _) in TALKS {
        if let Some(c) = control(cx.dialog, id) {
            view.set_disabled(c, spoken);
        }
    }
}

impl HalftimeOne {
    /// The man the list has chosen.
    fn chosen(&self, cx: &Cx, view: &View) -> Option<Shown> {
        let list = control(cx.dialog, LIST).and_then(|c| view.list(c))?;
        self.men.get(list.selected?).copied()
    }

    /// The chosen man's fields, blank with nobody.
    fn show_chosen(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        let Some(man) = self.chosen(cx, view) else {
            for id in [FORM, GRADE, MORALE, NAME] {
                set(view, dialog, id, BLANK.to_owned());
            }
            return;
        };
        let record = cx.state.records.as_ref().and_then(|r| r.player(man.id));
        set(view, dialog, NAME, name(cx, man.id));
        set(view, dialog, FORM, record.map_or_else(String::new, |p| a3_core::statistics::form_today(p).to_string()));
        set(view, dialog, GRADE, grade_text(&man));
        set(view, dialog, MORALE, record.map_or_else(String::new, |p| p.morale().to_string()));
        let portrait = record.and_then(|p| cx.game.rules.words.portrait(p.face()));
        if let Some(c) = control(dialog, PORTRAIT) {
            view.set_picture(c, portrait.map(Picture::graphic));
        }
    }

    /// Talks to the chosen man and shows his answer.
    fn talk(&self, cx: &mut Cx, view: &mut View, talk: Talk) {
        let Some(man) = self.chosen(cx, view) else { return };
        let state = &mut *cx.state;
        let (Some(season), Some(records)) = (state.season.as_mut(), state.records.as_mut()) else { return };
        let today = season.date();
        let at = season.halftime_at;
        let Some(b) = season.halftime.get_mut(at) else { return };
        let text = one_to_one::talk(records, b, man.id, talk, today, &mut season.random);
        let spoken = b.spoken;
        if let Some(text) = text {
            let texts = EventTexts::load(&cx.game.dir);
            let said = texts.as_ref().and_then(|t| t.get(usize::from(text))).unwrap_or_default();
            let said = said.replacen("%s", &name(cx, man.id), 1);
            set(view, cx.dialog, ANSWER, said);
        }
        shut_talks(cx, view, spoken);
    }
}

impl Screen for HalftimeOne {
    fn ids(&self) -> &[u16] {
        &[ONE_TO_ONE]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        for id in [FORM, GRADE, MORALE, NAME, ANSWER] {
            set(view, dialog, id, BLANK.to_owned());
        }
        if let Some(c) = control(dialog, PORTRAIT) {
            view.set_picture(c, Some(Picture::graphic(NOBODY_PICTURE)));
        }
        let b = super::halftime::current(cx);
        let manager = cx
            .state
            .records
            .as_ref()
            .zip(b.as_ref())
            .map(|(records, b)| super::friendly::manager_name(cx, records, b.club));
        if let Some(manager) = manager {
            set(view, dialog, CAPTION_ID, format!("{} {manager}", dialog.title));
        }
        self.men = b.as_ref().map_or_else(Vec::new, one_to_one::listed);
        let rows: Vec<String> = self.men.iter().map(|s| format!("{}\t{}", name(cx, s.id), grade_text(s))).collect();
        if let Some(list) = control(dialog, LIST).and_then(|c| view.list_mut(c)) {
            list.rows = rows;
            list.selected = None;
            list.scroll = 0;
        }
        shut_talks(cx, view, b.is_some_and(|b| b.spoken));
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let id = |c: usize| cx.dialog.controls[c].id;
        match target {
            Target::Row { control: c, .. } if id(c) == Some(LIST) => self.show_chosen(cx, view),
            Target::Button(c) if id(c) == Some(OK) => return Outcome::Close(Reply::Ok),
            Target::Button(c) if id(c) == Some(INFO) => {
                if let Some(man) = self.chosen(cx, view) {
                    cx.state.paging_ids = Some(vec![man.id]);
                    return Outcome::Popup(Request::with(playerinfo::CURRENT, Args::Record(man.id)));
                }
            }
            Target::Button(c) => {
                if let Some(&(_, talk)) = TALKS.iter().find(|&&(t, _)| id(c) == Some(t)) {
                    self.talk(cx, view, talk);
                }
            }
            _ => {}
        }
        Outcome::Stay
    }
}
