//! The break's two dialogs around a substitution
//! ([`a3_core::substitution`]), both opened by the break
//! ([`super::halftime`]).
//!
//! Dialog 23 (`CAuswechslungNichtMoeglich`, its fill `FUN_0047c1a2`)
//! says the manager has made his substitutions: its text's "%s" the
//! break's manager ("%s %s"), its "%d" how many are allowed (the side's
//! +0xc2); its ball plays (`FUN_00795a23` over `DAT_0089f2f4`), and its
//! button closes it (`OnClicked_IDC_AUSWECHSLUNG_NICHT_MOEGLICH_OK`).
//!
//! Dialog 496 (`CDiEinzelgespraechNachAuswechslung`, its fill
//! `FUN_00492da5`) is the man taken off asking why: his name in 6229
//! (`FUN_006feb4d`), his face, his form today (`FUN_006ff037`) and last
//! week's, his grade at the break (`FUN_006580b2`), how content he is
//! with trainer, team and club together (`FUN_006ff14d`), and his
//! contentment with the trainer before (`FUN_007008b9`), "???" after,
//! and as a bar rising from the bottom over 120 (6235, the picture
//! `DAT_00888854` of its level: below 80, below 100, above). OK stays
//! hidden till a reason is chosen (6238, `OnClicked_IDC_ART_00493228`):
//! the reason moves his contentment, the bar and the after show it, the
//! reasons shut, their labels unchanged, and OK shows. Its caption puts
//! the manager's names and the club's behind the title ("%s %s %s
//! (%s)"). "Spielerinfo" opens his info alone
//! (`OnClicked_IDC_INFO_00493765`).

use a3_core::substitution;

use super::{Args, Cx, Outcome, Reply, Request, Screen, control, playerinfo, set};
use crate::controls::ControlState;
use crate::controls::bitmap::{Picture, PictureSource};
use crate::pointer::Target;
use crate::view::View;

pub const NO_MORE: u16 = 23;
pub const WHY: u16 = 496;

/// Dialog 23's text, button and ball.
const NO_MORE_TEXT: u16 = 1309;
const NO_MORE_OK: u16 = 1310;
const NO_MORE_BALL: u16 = 1311;

/// Dialog 496's controls (`FUN_00492c35`).
const ASKS: u16 = 6229;
const PORTRAIT: u16 = 1256;
const FORM: u16 = 6231;
const LAST_FORM: u16 = 6233;
const GRADE: u16 = 6234;
const CONTENT: u16 = 6232;
const BAR: u16 = 6235;
const BEFORE: u16 = 6236;
const AFTER: u16 = 6237;
const REASONS: u16 = 6238;
const INFO: u16 = 5971;
const OK: u16 = 1;
/// What the after says till a reason is given (`DAT_00880534`).
const NOT_YET: &str = "???";
/// The bar's pictures by the contentment they stand from
/// (`DAT_00888854`), and the most it shows.
const BAR_PICTURES: [(i32, u16); 3] = [(80, 2654), (100, 2653), (i32::MAX, 2655)];
const BAR_MOST: i32 = 120;

/// The notice that no more may come on.
#[derive(Default)]
pub struct NoMore;

impl Screen for NoMore {
    fn ids(&self) -> &[u16] {
        &[NO_MORE]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let manager = cx
            .state
            .records
            .as_ref()
            .zip(super::halftime::current(cx))
            .map(|(records, b)| super::friendly::manager_name(cx, records, b.club))
            .unwrap_or_default();
        if let Some(c) = control(dialog, NO_MORE_TEXT) {
            let text = dialog.controls[c].text.replacen("%s", &manager, 1).replacen("%d", &substitution::ALLOWED.to_string(), 1);
            view.set_text(c, text);
        }
        if let Some(ball) = control(dialog, NO_MORE_BALL).and_then(|c| view.anim_mut(c)) {
            ball.frames = super::popups::BALL_FRAMES.collect();
            ball.playing = true;
        }
    }

    fn input(&mut self, cx: &mut Cx, _: &mut View, target: Target, _: bool) -> Outcome {
        match target {
            Target::Button(c) if cx.dialog.controls[c].id == Some(NO_MORE_OK) => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}

/// The man taken off asking why.
#[derive(Default)]
pub struct Why {
    /// The man taken off, by his id.
    man: u16,
    /// The reason given, once it is.
    told: Option<usize>,
}

/// His contentment with the trainer as the bar shows it: rising from the
/// bottom, one pixel more than its height less one is of 120
/// (`FUN_007b4a36` over the bar's rectangle).
fn show_bar(cx: &Cx, view: &mut View, trainer: i32) {
    let Some(c) = control(cx.dialog, BAR) else { return };
    let rect = cx.dialog.controls[c].rect;
    let shown = trainer.clamp(0, BAR_MOST);
    let height = (rect.height() as i32 - 1) * shown / BAR_MOST + 1;
    let graphic = BAR_PICTURES.iter().find(|&&(below, _)| trainer < below).map_or(0, |&(_, g)| g);
    if let ControlState::Bitmap(b) = &mut view.controls[c].state {
        b.picture = Some(Picture {
            source: PictureSource::Graphic(graphic),
            part: Some([0, 0, rect.width() as u32, height.max(1) as u32]),
            black_clear: false,
        });
        b.bottom = true;
    }
}

impl Screen for Why {
    fn ids(&self) -> &[u16] {
        &[WHY]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, args: Args) {
        let dialog = cx.dialog;
        self.man = match args {
            Args::Record(id) => id,
            _ => 0,
        };
        self.told = None;
        let b = super::halftime::current(cx).unwrap_or_default();
        let records = cx.state.records.as_ref();
        // "ANSTOSS 3 - Auswechslung Toni Lubiniecki (1.FC Union Berlin)":
        // the manager's names and the club's ("%s %s %s (%s)").
        if let Some(records) = records {
            let manager = super::friendly::manager_name(cx, records, b.club);
            let club = super::halftime::club_name(cx, b.club);
            set(view, dialog, super::halftime::CAPTION_ID, format!("{} {manager} ({club})", dialog.title));
        }
        let record = records.and_then(|r| r.player(self.man));
        let name = records.and_then(|r| r.known_as(self.man)).unwrap_or_default();
        if let Some(c) = control(dialog, ASKS) {
            view.set_text(c, dialog.controls[c].text.replacen("%s", &name, 1));
        }
        let portrait = record.and_then(|p| cx.game.rules.words.portrait(p.face()));
        if let Some(c) = control(dialog, PORTRAIT) {
            view.set_picture(c, portrait.map(Picture::graphic));
        }
        let number = |of: fn(&a3_core::records::Player) -> i32| record.map_or_else(String::new, |p| of(p).to_string());
        set(view, dialog, FORM, number(a3_core::statistics::form_today));
        set(view, dialog, LAST_FORM, number(|p| i32::from(p.last_form())));
        set(view, dialog, GRADE, format!("{:.1}", f32::from(substitution::grade(&b, self.man)) / 10.0));
        set(view, dialog, CONTENT, number(a3_core::one_to_one::content));
        let trainer = record.map_or(0, |p| a3_core::mood::parts(p)[0]);
        set(view, dialog, BEFORE, trainer.to_string());
        set(view, dialog, AFTER, NOT_YET.to_owned());
        show_bar(cx, view, trainer);
        if let Some(reasons) = control(dialog, REASONS).and_then(|c| view.options_mut(c)) {
            reasons.chosen = crate::controls::options::NONE;
        }
        if let Some(c) = control(dialog, OK) {
            view.controls[c].hidden = true;
        }
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        let id = |c: usize| dialog.controls[c].id;
        match target {
            Target::Option { control: c, item } if id(c) == Some(REASONS) => {
                // The shut group keeps its reason, its labels as they were.
                if let Some(told) = self.told {
                    if let Some(reasons) = view.options_mut(c) {
                        reasons.chosen = told;
                    }
                    return Outcome::Stay;
                }
                let state = &mut *cx.state;
                let b = state.season.as_ref().and_then(|s| s.halftime.get(s.halftime_at)).cloned().unwrap_or_default();
                let Some(trainer) = state.records.as_mut().and_then(|r| substitution::answer(r, &b, self.man, item)) else {
                    return Outcome::Stay;
                };
                self.told = Some(item);
                set(view, dialog, AFTER, trainer.to_string());
                show_bar(cx, view, trainer);
                if let Some(ok) = control(dialog, OK) {
                    view.controls[ok].hidden = false;
                }
                Outcome::Stay
            }
            Target::Button(c) if id(c) == Some(INFO) && self.man != 0 => {
                cx.state.paging_ids = Some(vec![self.man]);
                Outcome::Popup(Request::with(playerinfo::CURRENT, Args::Record(self.man)))
            }
            Target::Button(c) if id(c) == Some(OK) && !view.controls[c].hidden => Outcome::Close(Reply::Ok),
            _ => Outcome::Stay,
        }
    }
}
