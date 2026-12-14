//! The match screen (dialog 203, `CSpielBildschirm`) in text mode or with
//! the goal boxes: the day's human matches as the minutes pass
//! ([`a3_core::live`]). Its left side is a page for their number, one
//! match on dialog 478 (`CSpiel1`, filled by `FUN_00542270`): the
//! matchday, the crowd, both clubs and the score, each side's way of
//! playing — a computer side's without its spinner, its label a dash —
//! and both elevens with their grades and goals. Two matches share
//! dialog 479 (`CSpiel2`, each half filled by `FUN_00544ee7`) alike,
//! without the commentary. Three share dialog 481
//! (`CSpiel3`, each third filled by `FUN_00547b89`) likewise, the
//! elevens kept where they were scrolled to, and four dialog 482
//! (`CSpiel4`, each quarter filled by `FUN_0054b020`) as three do. Each
//! part of these has a text mode (dialog 480, `CSpielTextmodus`): its
//! button (`OnClicked_IDC_SPIEL2_BUT_TEXTMODUS1`, `FUN_00548be8`,
//! `FUN_0054c024`) shows it over the part's elevens, their headers on the
//! page of two, and hides it again; it starts hidden. Its commentary
//! takes the part's match's posts as the page of one's does
//! ([`super::commentary`]), eight rows kept on the page of two, four on
//! those of three and four, cut to its window. On the page of two a
//! hidden text mode writes them all the same, on the pages of three and
//! four it drops them (`FUN_005495fa`). On
//! its right the competition the sidebar shows (6114) with the scroller
//! through the day's competitions under it (6068, [`entries`]), the clock
//! (3012) and the display's sliders: the text speed, the share of the
//! chances told, their length and the speed of play, each the first
//! human's setting ([`a3_core::live::SLIDERS`]); the speed of play holds
//! from the next minute on, the text speed from the next piece; the
//! other two the walk has already read. The pause (6141) holds the walk
//! before a minute's wait once its pieces are out (`FUN_00412aa5`).
//! Under these the sidebar of a league
//! (dialog 485, `CSpielRechtsLiga`, filled by `FUN_0056d32f` each time
//! the screen is drawn anew): the league's games of the day with their
//! scores so far, and its table as they would leave it, the human clubs
//! red. For a cup the cup's sidebar instead (dialog 486,
//! `CSpielRechtsPokal`, filled by `FUN_0056de4e`): the day's games of
//! its country, or of its kind, with their scores so far.
//!
//! Under the elevens its commentary (6066, [`super::commentary`]): what
//! the walk posted as the minutes pass — the kick-offs, half time and the
//! end called out, each minute, each goal with its scorer. The elevens
//! show each man's grade and goals as the walk last laid them, the
//! plain chances under the score (6482).
//!
//! The screen stands from the kick-off to the 45th minute, where the
//! breaks at half time come up, and is asked for again for the second
//! half, to the 90th. Each minute's posts come piece by piece at the
//! human's text speed ([`super::commentary::Step`]), the walk waiting
//! until they are out (`FUN_00733717`); then the minute stands as long
//! as the human's speed of play has it (`FUN_006f46bd`), the last of the
//! half too; on the pages of two, three and four, the pieces of all
//! their matches at their text modes' waits, which are few while they
//! stand hidden. The replay's switch and the options wait; so does the
//! choice a text mode's button keeps for its manager (`FUN_006fb811`,
//! +0x10). The scorers button opens the entry's last scorer over the
//! screen (`super::last_scorer`).

use std::collections::HashMap;

use a3_core::live::{LastScorer, LiveDay, Lined, LiveMatch, Post, SLIDERS, Sidebar};
use a3_core::matches::Fixture;
use a3_core::opponent::League;
use a3_files::rch::{Align, Control, Dialog, Kind};
use bevy_math::{Rect, Vec2};

use super::announcement::{MATCHDAY_TEXT, ROUNDS, ordinal};
use super::commentary::{Commentary, Step};
use super::finances::count;
use super::chance_box::{CHANCE_BOX, NO_GOAL_BOX};
use super::goal_box::GOAL_BOX;
use super::last_scorer::LAST_SCORER;
use super::penalty_box::PENALTY_BOX;
use super::shootout_takers::SHOOTOUT_TAKERS;
use super::card_box::CARD_BOX;
use super::{Args, Cx, Outcome, Reply, Request, Screen, control, mark_inert, set};
use crate::controls::options::NONE;
use crate::controls::bitmap::Picture;
use crate::pointer::Target;
use crate::view::View;

pub const MATCH_SCREEN: u16 = a3_core::cycle::dialogs::MATCH_SCREEN;
/// The page of one match, where the screen puts it (`FUN_005558ff`:
/// 0, 0, 0x17e × 0x1e0), on its own picture.
const PAGE: u16 = 478;
const PAGE_AT: Vec2 = Vec2::ZERO;
const PAGE_PICTURE: u16 = 3012;
const PAGE_BACKDROP: u16 = 9949;
/// The page of two matches in the same place, on its picture
/// (`FUN_005558ff` with +0x1994 at 2).
const PAGE_TWO: u16 = 479;
const PAGE_TWO_PICTURE: u16 = 3013;
const PAGE_TWO_BACKDROP: u16 = 9946;
/// The page of three, on its picture (+0x1994 at 3).
const PAGE_THREE: u16 = 481;
const PAGE_THREE_PICTURE: u16 = 3015;
const PAGE_THREE_BACKDROP: u16 = 9945;
/// The page of four, on its picture (+0x1994 at 4).
const PAGE_FOUR: u16 = 482;
const PAGE_FOUR_PICTURE: u16 = 3016;
const PAGE_FOUR_BACKDROP: u16 = 9944;
/// The pages by the number of matches they show: the dialog, its
/// picture's control and the picture.
const PAGES: [(u16, u16, u16); 4] = [
    (PAGE, PAGE_BACKDROP, PAGE_PICTURE),
    (PAGE_TWO, PAGE_TWO_BACKDROP, PAGE_TWO_PICTURE),
    (PAGE_THREE, PAGE_THREE_BACKDROP, PAGE_THREE_PICTURE),
    (PAGE_FOUR, PAGE_FOUR_BACKDROP, PAGE_FOUR_PICTURE),
];

/// The text mode (dialog 480, `CSpielTextmodus::FUN_00570509`): its
/// commentary (6069, `FUN_0057063a`) on its own picture.
const TEXT_MODE: u16 = 480;
const TEXT_MODE_TEXT: u16 = 6069;
const TEXT_MODE_BACKDROP: u16 = 9943;
const TEXT_MODE_PICTURE: u16 = 3014;
/// Where the pages of two, three and four move their parts' text modes
/// (`FUN_00544a93`, `FUN_00547599`, `FUN_0054a847`: left, top, width,
/// height), and the rows their commentary keeps above the one written
/// (`FUN_005706a0`).
const TEXT_MODES: [(&[[f32; 4]], usize); 3] = [
    (&[[0.0, 70.0, 382.0, 172.0], [0.0, 306.0, 382.0, 172.0]], 8),
    (&[[0.0, 70.0, 382.0, 86.0], [0.0, 224.0, 382.0, 86.0], [0.0, 383.0, 382.0, 88.0]], 4),
    (&[[0.0, 55.0, 382.0, 65.0], [0.0, 174.0, 382.0, 65.0], [0.0, 293.0, 382.0, 65.0], [0.0, 412.0, 382.0, 65.0]], 4),
];

/// A match's controls on its page: `CSpiel1`'s (`FUN_00542270`),
/// `CSpiel2`'s for each half as its `OnInitDialog` (`FUN_00544a93`) lays
/// their pointers from +0x54f0, 0x48 apart, `CSpiel3`'s for each
/// third as `FUN_00547599` lays them from +0x6448, and `CSpiel4`'s for
/// each quarter as `FUN_0054a847` lays them from +0x8400.
#[derive(Clone, Copy)]
struct Ids {
    matchday: u16,
    crowd: u16,
    names: [u16; 2],
    score: u16,
    /// The plain chances beside the score.
    chances: u16,
    /// The half's score once it is over.
    bracketed: u16,
    labels: [u16; 2],
    tactics: [u16; 2],
    spins: [u16; 2],
    elevens: [u16; 2],
    /// The commentary, on the page of one match only.
    text: Option<u16>,
    /// Whether the minute's elevens stay where they were scrolled to
    /// (`FUN_00548589` keeping `FUN_007aa0ba`'s top row through
    /// `FUN_007aa0ce`) rather than at their top (`FUN_005429b2`,
    /// `FUN_005458d6`).
    kept: bool,
    /// The button of the part's text mode (its pointers' first), and the
    /// elevens' headers it hides with them (the page of two's 15th and
    /// 16th).
    toggle: Option<u16>,
    headers: Option<[u16; 2]>,
}

const ONE: Ids = Ids {
    matchday: 6402,
    crowd: 6407,
    names: [6049, 6062],
    score: 6063,
    chances: 6482,
    bracketed: 6265,
    labels: [6088, 6089],
    tactics: [6090, 6091],
    spins: [6094, 6092],
    elevens: [6064, 6065],
    text: Some(6066),
    kept: false,
    toggle: None,
    headers: None,
};
const TWO: [Ids; 2] = [
    Ids {
        matchday: 6403,
        crowd: 6407,
        names: [6072, 6073],
        score: 6076,
        chances: 6482,
        bracketed: 6263,
        labels: [6088, 6089],
        tactics: [6090, 6091],
        spins: [6094, 6092],
        elevens: [6078, 6079],
        text: None,
        kept: false,
        toggle: Some(6070),
        headers: Some([6425, 6427]),
    },
    Ids {
        matchday: 6404,
        crowd: 6408,
        names: [6074, 6075],
        score: 6077,
        chances: 6483,
        bracketed: 6264,
        labels: [6095, 6096],
        tactics: [6099, 6098],
        spins: [6097, 6093],
        elevens: [6080, 6081],
        text: None,
        kept: false,
        toggle: Some(6071),
        headers: Some([6426, 6428]),
    },
];
/// The first two thirds have the halves' ids.
const THREE: [Ids; 3] = [
    Ids { kept: true, headers: None, ..TWO[0] },
    Ids { kept: true, headers: None, ..TWO[1] },
    Ids {
        matchday: 6405,
        crowd: 6409,
        names: [6082, 6083],
        score: 6084,
        chances: 6484,
        bracketed: 6270,
        labels: [6104, 6105],
        tactics: [6100, 6101],
        spins: [6102, 6103],
        elevens: [6272, 6273],
        text: None,
        kept: true,
        toggle: Some(6112),
        headers: None,
    },
];
/// The first three quarters have the thirds' ids; their elevens stay
/// where they were scrolled to as well (`FUN_0054b9c5`).
const FOUR: [Ids; 4] = [
    THREE[0],
    THREE[1],
    THREE[2],
    Ids {
        matchday: 6406,
        crowd: 6410,
        names: [6087, 6086],
        score: 6085,
        chances: 6485,
        bracketed: 6271,
        labels: [6110, 6111],
        tactics: [6106, 6107],
        spins: [6108, 6109],
        elevens: [6274, 6275],
        text: None,
        kept: true,
        toggle: Some(6113),
        headers: None,
    },
];
/// The frame's: the competition's name, the clock, "Bitte warten!".
const COMPETITION: u16 = 6114;
const CLOCK: u16 = 3012;
const WAIT: u16 = 6266;
/// The scroller through the competitions (`CMyScrBar` at +0x520); the
/// pause (+0xd88), the replay's switch (+0x1380), the last scorers
/// (+0x1084) and the options (+0x167c), each a button that stays down.
const SCROLLER: u16 = 6068;
const PAUSE: u16 = 6141;
const REPLAY: u16 = 6142;
const SCORERS: u16 = 6143;
const OPTIONS: u16 = 6140;
/// The competitions' names (`FUN_005552be`): a nation's cup, supercup,
/// relegation and league cup with the nation's name ("%s %s"), the
/// supercup Germany's league cup; the club world cup, the European
/// supercup, the Intertoto; the World Cup's qualifiers and finals in its
/// years (`FUN_0067bb89`), else the European Championship's; a game of
/// the day's own list and anything else.
const NATIONAL_CUP: u16 = 2477;
const SUPERCUP: u16 = 2478;
const RELEGATION: u16 = 2479;
const LEAGUE_CUP: u16 = 3611;
const CLUB_WORLD_CUP: u16 = 2483;
const EUROPEAN_SUPERCUP: u16 = 2484;
const INTERTOTO: u16 = 2485;
const FRIENDLY: u16 = 2486;
const QUALIFIERS: [u16; 2] = [3538, 3537];
const FINALS: [u16; 2] = [3541, 3540];
const GERMANY: u8 = 14;
/// The league's sidebar, where the screen puts it (`FUN_005558ff`:
/// 0x17e, 0x15, 0x102 × 0x153), on its own picture; its games and its
/// table (`FUN_0056d091`, `FUN_0056cdc2`).
const SIDEBAR: u16 = 485;
const SIDEBAR_AT: Vec2 = Vec2::new(382.0, 21.0);
const SIDEBAR_SIZE: Vec2 = Vec2::new(258.0, 339.0);
const SIDEBAR_BACKDROP: u16 = 9948;
const SIDEBAR_PICTURE: u16 = 3091;
const GAMES: u16 = 6067;
const TABLE: u16 = 2996;
/// The cup's sidebar, in the league's place (`FUN_005558ff`), on its own
/// picture: its games (`FUN_0056d6f4`, `FUN_0056d9e6`), in the list that
/// shares the league's table's id.
const CUP_SIDEBAR: u16 = 486;
const CUP_BACKDROP: u16 = 9947;
const CUP_PICTURE: u16 = 3090;
/// The cup's games' columns (`FUN_007a941f` with 0x88947c and 0x889494),
/// narrower from 29 games on, where the scrollbar comes (0x88944c and
/// 0x889464): home, "-", away, the home goals right in twelve pixels,
/// ":", the away goals.
const CUP_COLUMNS: [[(u16, u16); 6]; 2] = [
    [(0, 0), (110, 0), (113, 0), (0x80df, 12), (236, 0), (239, 0)],
    [(0, 0), (100, 0), (103, 0), (0x80cb, 12), (216, 0), (218, 0)],
];
const CUP_NARROW: usize = 0x1d;
/// A human club's row in the table (`FUN_007a90c1` with 0xff).
const RED: [u8; 3] = [255, 0, 0];
/// A computer side's label and a man's grade before he has one (the
/// strings at 0x887dc4 and 0x887dd8 the page sets), the score's start.
const DASH: &str = "-";
const NIL: &str = "0:0";
/// A man who goes by his nickname (`FUN_006feb4d`'s bit).
const NICKNAME: u32 = 0x8000_0000;
/// The breaks come at the 45th minute, the match ends at the 90th.
const HALF: i16 = 45;
const FULL: i16 = 90;

/// The page of one match follows the frame's controls in its place, its
/// picture under it, and the league's sidebar likewise, then the cup's;
/// the text modes of the pages of two, three and four, each on its
/// picture and cut to its window; the pages of two, three and four last,
/// over the page of one.
pub(crate) fn compose(dialogs: &mut HashMap<u16, Dialog>) {
    let Some(pages) = PAGES.iter().map(|&(id, under, _)| Some((dialogs.get(&id).cloned()?, under))).collect::<Option<Vec<_>>>() else {
        return;
    };
    let sidebars = [(SIDEBAR, SIDEBAR_BACKDROP), (CUP_SIDEBAR, CUP_BACKDROP)].map(|(id, under)| (dialogs.get(&id).cloned(), under));
    let text_mode = dialogs.get(&TEXT_MODE).cloned();
    let Some(dialog) = dialogs.get_mut(&MATCH_SCREEN) else { return };
    for (sidebar, under) in sidebars {
        let Some(sidebar) = sidebar else { continue };
        let shift = SIDEBAR_AT - sidebar.frame.map_or(Vec2::ZERO, |frame| frame.min);
        dialog.controls.insert(0, backdrop(under, Rect::from_corners(SIDEBAR_AT, SIDEBAR_AT + SIDEBAR_SIZE)));
        dialog.controls.extend(sidebar.controls.iter().cloned().map(|mut c| {
            c.rect = Rect::from_corners(c.rect.min + shift, c.rect.max + shift);
            c
        }));
    }
    if let Some(text_mode) = text_mode {
        let origin = text_mode.frame.map_or(Vec2::ZERO, |frame| frame.min);
        for &[x, y, w, h] in TEXT_MODES.iter().flat_map(|(at, _)| at.iter()) {
            let window = Rect::new(x, y, x + w, y + h);
            dialog.controls.push(backdrop(TEXT_MODE_BACKDROP, window));
            dialog.controls.extend(text_mode.controls.iter().cloned().map(|mut c| {
                let shift = window.min - origin;
                c.rect = Rect::from_corners(c.rect.min + shift, c.rect.max + shift).intersect(window);
                c
            }));
        }
    }
    for (page, under) in pages {
        let origin = page.frame.map_or(Vec2::ZERO, |frame| frame.min);
        let shift = PAGE_AT - origin;
        let size = page.frame.map_or(Vec2::new(382.0, 480.0), |frame| frame.size());
        dialog.controls.insert(0, backdrop(under, Rect::from_corners(PAGE_AT, PAGE_AT + size)));
        dialog.controls.extend(page.controls.iter().cloned().map(|mut c| {
            c.rect = Rect::from_corners(c.rect.min + shift, c.rect.max + shift);
            c
        }));
    }
}

/// Where each page's controls lie in the screen's: the page of one
/// before the pages of two, three and four, all at the end.
fn pages(cx: &Cx) -> [std::ops::Range<usize>; 4] {
    let count = |id: u16| cx.game.dialogs.get(&id).map_or(0, |d| d.controls.len());
    let mut end = cx.dialog.controls.len();
    let mut ranges = [0..0, 0..0, 0..0, 0..0];
    for k in (0..PAGES.len()).rev() {
        let start = end.saturating_sub(count(PAGES[k].0));
        ranges[k] = start..end;
        end = start;
    }
    ranges
}

/// Where the text modes' controls lie in the screen's, each a picture
/// and its commentary: before the pages, those of the page of two first.
fn text_modes(cx: &Cx, pages: &[std::ops::Range<usize>; 4]) -> Vec<(usize, Option<usize>)> {
    let Some(text_mode) = cx.game.dialogs.get(&TEXT_MODE) else { return Vec::new() };
    let each = text_mode.controls.len() + 1;
    let count: usize = TEXT_MODES.iter().map(|(at, _)| at.len()).sum();
    let start = pages[0].start.saturating_sub(each * count);
    (0..count)
        .map(|k| {
            let under = start + k * each;
            (under, (under + 1..under + each).find(|&c| cx.dialog.controls[c].id == Some(TEXT_MODE_TEXT)))
        })
        .collect()
}

/// A match's controls on its page, by their place in the screen's.
#[derive(Clone, Debug, Default)]
struct Slots {
    matchday: Option<usize>,
    crowd: Option<usize>,
    names: [Option<usize>; 2],
    score: Option<usize>,
    chances: Option<usize>,
    bracketed: Option<usize>,
    labels: [Option<usize>; 2],
    tactics: [Option<usize>; 2],
    spins: [Option<usize>; 2],
    elevens: [Option<usize>; 2],
    text: Option<usize>,
    kept: bool,
    toggle: Option<usize>,
    headers: [Option<usize>; 2],
    /// The text mode's picture and commentary.
    mode: Option<(usize, Option<usize>)>,
}

impl Slots {
    fn of(dialog: &Dialog, page: std::ops::Range<usize>, ids: &Ids) -> Self {
        let at = |id: u16| page.clone().find(|&c| dialog.controls[c].id == Some(id));
        Slots {
            matchday: at(ids.matchday),
            crowd: at(ids.crowd),
            names: ids.names.map(at),
            score: at(ids.score),
            chances: at(ids.chances),
            bracketed: at(ids.bracketed),
            labels: ids.labels.map(at),
            tactics: ids.tactics.map(at),
            spins: ids.spins.map(at),
            elevens: ids.elevens.map(at),
            text: ids.text.and_then(at),
            kept: ids.kept,
            toggle: ids.toggle.and_then(at),
            headers: ids.headers.map_or([None; 2], |h| h.map(at)),
            mode: None,
        }
    }

    /// Shows the text mode over the elevens and their headers, or them
    /// again (`OnClicked_IDC_SPIEL2_BUT_TEXTMODUS1`, `FUN_00548be8`).
    fn show_text_mode(&self, view: &mut View, on: bool) {
        let Some((under, text)) = self.mode else { return };
        for c in [Some(under), text].into_iter().flatten() {
            view.controls[c].hidden = !on;
        }
        for c in self.elevens.iter().chain(&self.headers).flatten() {
            view.controls[*c].hidden = on;
        }
    }
}

/// Sets a control's text, if it is there.
fn put(view: &mut View, c: Option<usize>, text: String) {
    if let Some(c) = c {
        view.set_text(c, text);
    }
}

/// A picture under a child dialog's controls.
fn backdrop(id: u16, rect: Rect) -> Control {
    Control {
        kind: Kind::Bitmap,
        rect,
        align: Align::Left,
        text: String::new(),
        id: Some(id),
        font: a3_files::rch::PLAIN_FONT,
        ink: [0; 3],
    }
}

/// The competitions the scroller steps through (`FUN_005558ff` calling
/// `FUN_005552be` for each human match, then for each other match of the
/// walk's row): one entry for each sidebar ([`Sidebar::of`]), in the
/// order they first come, and its name. `FUN_00555141` takes a league's
/// once for its country and level, a nation's cup, supercup or league
/// cup once for a country no entry yet has, any other once for its code.
/// The screen opens on the first (the network game's choice, +0x14 of
/// the manager's record, is nought alone).
fn entries(cx: &Cx, live: &[LiveMatch], day: &LiveDay) -> Vec<(Sidebar, String)> {
    let humans = live.iter().filter_map(|m| entry_of(day, m));
    let rest = day.row.iter().filter(|w| !w.marked).filter_map(|w| {
        Sidebar::of(w.kind, w.exhibition, w.sides[0].0, w.league.map_or(0, |l| l.1))
    });
    let mut entries: Vec<(Sidebar, String)> = Vec::new();
    for sidebar in humans.chain(rest) {
        let country_of = |s: &Sidebar| match *s {
            Sidebar::League(country, _) => country as u8,
            Sidebar::Cup { country, .. } => country,
        };
        let taken = entries.iter().any(|(s, _)| match sidebar {
            Sidebar::League(..) => *s == sidebar,
            Sidebar::Cup { code: 0x4000_0000 | 0x3000_0000 | 0x0100_0000, country } => country_of(s) == country,
            Sidebar::Cup { code, .. } => matches!(*s, Sidebar::Cup { code: c, .. } if c == code),
        });
        if !taken {
            entries.push((sidebar, entry_name(cx, sidebar)));
        }
    }
    entries
}

/// The entry a human match's games stand in, as `entries` takes it: the
/// walk's row of its sides, its fixture else.
fn entry_of(day: &LiveDay, m: &LiveMatch) -> Option<Sidebar> {
    let (kind, exhibition, country, level) = day.row.iter().find(|w| w.sides == m.sides).map_or_else(
        || match m.fixture {
            Some(Fixture::League { level, .. }) => (0, false, m.sides[0].0, level),
            Some(Fixture::Cup { code }) => (code, false, m.sides[0].0, 0),
            None => (0x0400_0000, false, 0, 0),
        },
        |w| (w.kind, w.exhibition, w.sides[0].0, w.league.map_or(0, |l| l.1)),
    );
    Sidebar::of(kind, exhibition, country, level)
}

/// The entry's last scorer up to the minute shown (dialog 505's record
/// `CDatenLetztenTorschuetzen`): the original had one per entry by its
/// kind (`FUN_00555141`'s last param, kept at +0x4bf8) and filled it
/// from a network game's data alone, so a single player saw "noch kein
/// Tor gefallen…"; the replica takes the last goal posted by its own
/// match of the entry, the scoring side as the goal's box takes it
/// (`LiveMatch::goal_boxes`), an own goal only moving the score.
fn last_scorer(live: &[LiveMatch], day: &LiveDay, entry: Sidebar, minute: i16) -> LastScorer {
    let mut last = LastScorer { entry, man: 0, club: (0, 0), opponent: (0, 0), minute: 0, score: [0, 0] };
    for m in live.iter().filter(|m| entry_of(day, m) == Some(entry)) {
        let mut before = [0i16; 2];
        for p in &m.posts {
            match p.post {
                Post::Goal { score, scorer, minute: at, .. } => {
                    if p.at <= minute {
                        let scoring = usize::from(score[0] <= before[0]);
                        last = LastScorer {
                            entry,
                            man: scorer,
                            club: m.sides[scoring],
                            opponent: m.sides[1 - scoring],
                            minute: at,
                            score,
                        };
                    }
                    before = score;
                }
                Post::OwnGoal { score, .. } => before = score,
                _ => {}
            }
        }
    }
    last
}

/// An entry's name (`FUN_005552be`): a league's own, "Pokal Deutschland"
/// for a nation's cup.
pub(crate) fn entry_name(cx: &Cx, sidebar: Sidebar) -> String {
    let game = cx.game;
    let Some(records) = cx.state.records.as_ref() else { return String::new() };
    let titled = |id: u16, country: u8| format!("{} {}", game.text(id), game.world.nation(u16::from(country)));
    let world_cup = usize::from(matches!(records.globals.start_year() % 4, 0 | 1));
    match sidebar {
        Sidebar::League(country, level) => League::of(records, country, level).map(|l| l.name()).unwrap_or_default(),
        Sidebar::Cup { code, country } => match code {
            0x4000_0000 => titled(NATIONAL_CUP, country),
            0x3000_0000 if country == GERMANY => titled(LEAGUE_CUP, country),
            0x3000_0000 => titled(SUPERCUP, country),
            0x1000_0000 => titled(RELEGATION, country),
            0x0100_0000 => titled(LEAGUE_CUP, country),
            0x5000_0400 => records.countries.cup_names()[0].clone(),
            0x5000_0100 => records.countries.cup_names()[1].clone(),
            0x7000_0000 => game.text(CLUB_WORLD_CUP).to_owned(),
            0x6000_0000 => game.text(EUROPEAN_SUPERCUP).to_owned(),
            0x2000_0000 => game.text(INTERTOTO).to_owned(),
            0x0800_0000 => game.text(QUALIFIERS[world_cup]).to_owned(),
            0x0200_0000 => game.text(FINALS[world_cup]).to_owned(),
            _ => game.text(FRIENDLY).to_owned(),
        },
    }
}

/// The cup's list: the second control of the table's id, after the
/// league's sidebar.
fn cup_list(dialog: &Dialog) -> Option<usize> {
    (0..dialog.controls.len()).filter(|&c| dialog.controls[c].id == Some(TABLE)).nth(1)
}

/// The cup's games' columns for so many games: where each starts and how
/// it sits.
fn cup_columns(games: usize) -> (Vec<f32>, Vec<Option<(Align, f32)>>) {
    let columns = &CUP_COLUMNS[usize::from(games >= CUP_NARROW)];
    let tabs = columns.iter().map(|&(x, _)| f32::from(x & 0x3fff)).collect();
    let aligns = columns
        .iter()
        .map(|&(x, w)| match x & 0xc000 {
            0x4000 => Some((Align::Centre, f32::from(w))),
            0x8000 => Some((Align::Right, f32::from(w))),
            _ => None,
        })
        .collect();
    (tabs, aligns)
}

/// "4. Spieltag " for a league's match, "DFB-Pokal 1. Runde" for a cup's
/// (`FUN_0054d7fc`, its two parts as "%s %s").
fn matchday(cx: &Cx, m: &LiveMatch) -> String {
    let game = cx.game;
    match m.fixture {
        Some(Fixture::League { matchday, .. }) => {
            let day = game.text(MATCHDAY_TEXT).replacen("%d", &matchday.to_string(), 1).replacen("%s", ".", 1);
            format!("{day} ")
        }
        Some(Fixture::Cup { code }) => {
            let cup = cx.state.records.as_ref().and_then(|r| r.national_cup_name(m.sides[0].0)).unwrap_or_default();
            let round = ROUNDS.get((code & 0x3f) as usize).map(|&id| game.text(id)).unwrap_or_default();
            format!("{cup} {round}")
        }
        None => String::new(),
    }
}

/// A man as the elevens name him: "Rönnow, F.", the one name he has, or
/// the nickname he goes by ("Rômulo") — `FUN_006fec36`.
pub(crate) fn man(cx: &Cx, id: u16) -> String {
    let Some(records) = cx.state.records.as_ref() else { return String::new() };
    let Some(player) = records.player(id) else { return String::new() };
    if player.shown() & NICKNAME != 0 {
        return records.name(player.nickname()).to_owned();
    }
    let last = records.name(player.last_name());
    match records.name(player.first_name()).chars().next() {
        Some(initial) if !last.is_empty() => format!("{last}, {initial}."),
        Some(_) => records.name(player.first_name()).to_owned(),
        None => last.to_owned(),
    }
}

#[derive(Default)]
pub struct MatchScreen {
    /// The minute played, and the time since the last step; the half's
    /// last.
    minute: i16,
    timer: f32,
    end: i16,
    /// How long a minute stands.
    minute_secs: f32,
    /// The commentary's steps with their match's place, those shown, the
    /// wait behind the last one, and whether the minute's own wait came.
    steps: Vec<(usize, Step)>,
    shown: usize,
    wait: f32,
    rested: bool,
    /// Each shown match's controls, in the order of the day's matches.
    slots: Vec<Slots>,
    /// The page shown (0 for one match to 3 for four), each part's text
    /// mode shown, the steps its commentary wrote, the rows it keeps.
    page: usize,
    modes: Vec<bool>,
    written: Vec<Vec<usize>>,
    rows: usize,
    /// The day's competitions and the one the sidebar shows (+0x4bec,
    /// +0x4d2c); whether the pause is down.
    entries: Vec<(Sidebar, String)>,
    entry: usize,
    paused: bool,
    /// With the goal boxes on, the shown matches' chances' and goals'
    /// boxes by their minute, each dialog with its args, and those opened.
    boxes: Vec<(i16, u16, Args)>,
    boxed: usize,
}

/// A match's boxes by their minute: its chances' (dialog 368, a missed
/// one's no-goal box 369 behind it), then its goals' (279), then a human
/// side's shootout takers (48), then its shootout's kicks' (340), then
/// its cards' (136). The takers' list opens with the goal boxes off as
/// well: the match thread asks for it whatever the boxes are set to
/// (`FUN_005de952`'s message 0x132).
fn boxes(m: &LiveMatch, boxed: bool) -> Vec<(i16, u16, Args)> {
    let mut boxes = Vec::new();
    let takers = m.takers.iter().flat_map(|(at, takers)| {
        (0..2).filter(|&side| !takers[side].is_empty()).map(move |side| {
            let mut listed = [0u16; 11];
            for (slot, &id) in listed.iter_mut().zip(&takers[side]) {
                *slot = id;
            }
            (*at, SHOOTOUT_TAKERS, Args::ShootoutTakers { club: m.sides[side], takers: listed })
        })
    });
    if !boxed {
        return takers.collect();
    }
    for &(at, c) in &m.chance_boxes {
        boxes.push((at, CHANCE_BOX, Args::ChanceBox(c)));
        if !c.goal {
            boxes.push((at, NO_GOAL_BOX, Args::ChanceBox(c)));
        }
    }
    boxes.extend(m.goal_boxes().into_iter().map(|(at, b)| (at, GOAL_BOX, Args::GoalBox(b))));
    boxes.extend(takers);
    boxes.extend(m.penalty_boxes.iter().map(|&(at, b)| (at, PENALTY_BOX, Args::PenaltyBox(b))));
    boxes.extend(m.card_boxes.iter().map(|&(at, b)| (at, CARD_BOX, Args::CardBox(b))));
    boxes
}

impl MatchScreen {
    /// The commentary's steps of every match shown, minute by minute in
    /// their order, at the text speed as it stands: the pieces' number
    /// and order stay, their waits follow the slider.
    fn restep(&mut self, cx: &Cx) {
        let records = cx.state.records.as_ref();
        let Some(season) = cx.state.season.as_ref() else { return };
        self.steps = season
            .live
            .iter()
            .take(self.slots.len())
            .enumerate()
            .flat_map(|(k, m)| super::commentary::steps(cx.game, records, &m.posts).into_iter().map(move |s| (k, s)))
            .collect();
        self.steps.sort_by_key(|(_, s)| s.at);
    }

    /// What changes as the minutes pass: the score and the chances, the
    /// elevens, the clock and the commentary.
    fn show_minute(&self, cx: &Cx, view: &mut View) {
        let dialog = cx.dialog;
        let Some(live) = cx.state.season.as_ref().map(|s| &s.live) else { return };
        for (m, slots) in live.iter().zip(&self.slots) {
            let [home, away] = m.score_at(self.minute);
            put(view, slots.score, format!("{home}:{away}"));
            let [home, away] = m.chances_at(self.minute);
            put(view, slots.chances, format!("{home}:{away}"));
            if let Some(lined) = m.lined_at(self.minute) {
                Self::elevens(cx, view, slots, lined);
            }
        }
        for (slots, written) in self.slots.iter().zip(&self.written) {
            let steps = written.iter().map(|&s| &self.steps[s].1);
            if let Some(text) = slots.text.and_then(|c| view.static_mut(c)) {
                text.runs = Commentary::of(steps.clone()).runs;
            }
            if let Some(text) = slots.mode.and_then(|(_, text)| text).and_then(|c| view.static_mut(c)) {
                text.runs = Commentary::in_text_mode(steps, self.rows).runs;
            }
        }
        set(view, dialog, CLOCK, ordinal(self.minute.max(1)));
        Self::sidebar(cx, view, self.entries.get(self.entry).map(|e| e.0), self.minute);
    }

    /// Both elevens as the walk last laid them (`FUN_005429b2`): each
    /// man standing "name\tgrade\tgoals", his grade "-" until it bears
    /// its mark, a cautioned man's row in its ink; the lists filled anew,
    /// from their top or, on the pages of three and four, from the row
    /// they were scrolled to as far as the rows reach (`FUN_00548589`,
    /// `FUN_0054b9c5`).
    fn elevens(cx: &Cx, view: &mut View, slots: &Slots, lined: &Lined) {
        for (k, eleven) in lined.elevens.iter().enumerate() {
            let Some(c) = slots.elevens[k] else { continue };
            let visible = crate::controls::list::visible_rows(&cx.dialog.controls[c]);
            let Some(list) = view.list_mut(c) else { continue };
            let men: Vec<_> = eleven.iter().filter(|s| s.id != 0).collect();
            list.rows = men.iter().map(|s| format!("{}\t{}\t{}", man(cx, s.id), s.grade_text(), s.goals)).collect();
            list.inks = men.iter().map(|s| s.ink()).collect();
            list.selected = None;
            list.scroll = if slots.kept { list.scroll.min(list.rows.len().saturating_sub(visible)) } else { 0 };
        }
    }

    /// The league's sidebar once the minute is played (`FUN_0056d32f`):
    /// each game "home - away  h : a" (`FUN_0056d091`, the list from its
    /// top), each club of the table with its points, difference and
    /// goals (`FUN_0056cdc2`, kept where it was scrolled to); or the
    /// cup's (`FUN_00556e8b` shows one and hides the other).
    fn sidebar(cx: &Cx, view: &mut View, shown: Option<Sidebar>, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else { return };
        let league = match shown {
            Some(Sidebar::League(country, level)) => Some((country, level)),
            _ => None,
        };
        for id in [SIDEBAR_BACKDROP, GAMES, TABLE] {
            if let Some(c) = control(dialog, id) {
                view.controls[c].hidden = league.is_none();
            }
        }
        let cup = match shown {
            Some(Sidebar::Cup { code, country }) => Some((code, country)),
            _ => None,
        };
        for c in [control(dialog, CUP_BACKDROP), cup_list(dialog)].into_iter().flatten() {
            view.controls[c].hidden = cup.is_none();
        }
        if let Some((code, country)) = cup {
            Self::cup(cx, view, code, country, minute);
        }
        let Some(league) = league else { return };
        let country = league.0 as u8;
        let name = |(country, number): (u8, i16)| game.club_name(Some(records), country, number);
        if let Some(list) = control(dialog, GAMES).and_then(|c| view.list_mut(c)) {
            list.rows = season
                .live_day
                .games(league, minute)
                .into_iter()
                .map(|(sides, [home, away])| format!("{}\t-\t{}\t{home}\t:\t{away}", name(sides[0]), name(sides[1])))
                .collect();
            list.selected = None;
            list.scroll = 0;
        }
        let table = season.live_day.table(records, league, minute);
        if let Some(list) = control(dialog, TABLE).and_then(|c| view.list_mut(c)) {
            list.rows = table
                .iter()
                .map(|r| {
                    let diff = r.goals_for - r.goals_against;
                    format!("{}\t{}\t{diff}\t{}\t:\t{}", name((country, r.team)), r.points, r.goals_for, r.goals_against)
                })
                .collect();
            list.inks = table
                .iter()
                .map(|r| a3_core::statistics::is_human(records, country, r.team).then_some(RED))
                .collect();
            list.scroll = list.scroll.min(list.rows.len().saturating_sub(1));
        }
    }

    /// The cup's sidebar once the minute is played (`FUN_0056de4e`): each
    /// game "home - away  h : a", the human clubs' first, kept where it
    /// was scrolled to (`FUN_007aa0ba`, `FUN_007aa0ce`).
    fn cup(cx: &Cx, view: &mut View, code: u32, country: u8, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        let (Some(records), Some(season)) = (cx.state.records.as_ref(), cx.state.season.as_ref()) else { return };
        let Some(c) = cup_list(dialog) else { return };
        let visible = crate::controls::list::visible_rows(&dialog.controls[c]);
        let name = |(country, number): (u8, i16)| game.club_name(Some(records), country, number);
        let Some(list) = view.list_mut(c) else { return };
        list.rows = season
            .live_day
            .cup_games(code, country, minute)
            .into_iter()
            .map(|(sides, [home, away])| format!("{}\t-\t{}\t{home}\t:\t{away}", name(sides[0]), name(sides[1])))
            .collect();
        (list.tabs, list.aligns) = cup_columns(list.rows.len());
        list.selected = None;
        list.scroll = list.scroll.min(list.rows.len().saturating_sub(visible));
    }

    /// A match on its page (`FUN_00542270` on the page of one,
    /// `FUN_00544ee7` for each half of the page of two, `FUN_00547b89`
    /// for each third, `FUN_0054b020` for each quarter).
    fn fill(cx: &Cx, view: &mut View, slots: &Slots, m: &LiveMatch, minute: i16) {
        let (game, dialog) = (cx.game, cx.dialog);
        put(view, slots.matchday, matchday(cx, m));
        let label = slots.crowd.map(|c| dialog.controls[c].text.clone()).unwrap_or_default();
        put(view, slots.crowd, format!("{label} {}", count(m.attendance)));
        for k in 0..2 {
            let (country, number) = m.sides[k];
            put(view, slots.names[k], game.club_name(cx.state.records.as_ref(), country, number));
            let half = usize::from(minute >= HALF);
            let style = game.rules.tactics.style_texts.get(usize::from(m.tilts[half][k])).copied();
            put(view, slots.tactics[k], style.map(|id| game.text(id).to_owned()).unwrap_or_default());
            if !m.humans[k] {
                if let Some(button) = slots.labels[k].and_then(|c| view.controls[c].state.as_button_mut()) {
                    button.text = Some(DASH.to_owned());
                    button.disabled = true;
                }
                if let Some(c) = slots.spins[k] {
                    view.controls[c].hidden = true;
                }
            }
            if let Some(list) = slots.elevens[k].and_then(|c| view.list_mut(c)) {
                list.rows = m.elevens[k]
                    .iter()
                    .filter(|&&id| id != 0)
                    .map(|&id| format!("{}\t{DASH}\t0", man(cx, id)))
                    .collect();
                list.selected = None;
                list.scroll = 0;
            }
        }
        put(view, slots.chances, NIL.to_owned());
        // The half's score in brackets once it is over ("(%d:%d)").
        let [home, away] = m.score_at(HALF);
        put(view, slots.bracketed, if minute >= HALF { format!("({home}:{away})") } else { String::new() });
        put(view, slots.text, String::new());
    }
}

impl Screen for MatchScreen {
    fn ids(&self) -> &[u16] {
        &[MATCH_SCREEN]
    }

    fn open(&mut self, cx: &mut Cx, view: &mut View, _: Args) {
        let dialog = cx.dialog;
        let Some(season) = cx.state.season.as_ref() else { return };
        self.minute = season.live_minute;
        self.timer = 0.0;
        self.end = if self.minute < HALF { HALF } else { FULL };
        self.minute_secs = cx
            .state
            .records
            .as_ref()
            .map_or(1.2, |r| a3_core::live::minute_secs(r, 1));
        // The page for the matches' number (+0x1994, 1 to 4).
        let pages = pages(cx);
        let shown = season.live.len().clamp(1, PAGES.len()) - 1;
        let ids: &[Ids] = [std::slice::from_ref(&ONE), &TWO, &THREE, &FOUR][shown];
        self.slots = ids.iter().map(|ids| Slots::of(dialog, pages[shown].clone(), ids)).collect();
        for (k, &(_, under, _)) in PAGES.iter().enumerate().filter(|&(k, _)| k != shown) {
            for c in pages[k].clone().chain(control(dialog, under)) {
                view.controls[c].hidden = true;
            }
        }
        // The text modes: those of the page shown in its parts, all
        // hidden, each on its picture cut to its window.
        let modes = text_modes(cx, &pages);
        for &(under, text) in &modes {
            for c in [Some(under), text].into_iter().flatten() {
                view.controls[c].hidden = true;
            }
            let rect = dialog.controls[under].rect;
            let part = [0, 0, rect.width() as u32, rect.height() as u32];
            view.set_picture(under, Some(Picture { part: Some(part), ..Picture::graphic(TEXT_MODE_PICTURE) }));
        }
        self.page = shown;
        self.rows = if shown == 0 { 0 } else { TEXT_MODES[shown - 1].1 };
        let first: usize = TEXT_MODES[..shown.saturating_sub(1)].iter().map(|(at, _)| at.len()).sum();
        for (k, slots) in self.slots.iter_mut().enumerate().filter(|_| shown > 0) {
            slots.mode = modes.get(first + k).copied();
        }
        // Each part's button starts on its item, the text mode hidden
        // (`FUN_007a71f7` reading +0x2e8 nought); a click on it lets it go.
        self.modes = vec![false; self.slots.len()];
        for slots in &self.slots {
            if let Some(options) = slots.toggle.and_then(|c| view.options_mut(c)) {
                options.chosen = 0;
                options.toggle = true;
            }
            slots.show_text_mode(view, false);
        }
        // What came up to the minute stands at once, on the pages of
        // three and four dropped by the hidden text modes; then it waits:
        // the pieces of every match shown, minute by minute in their order.
        self.restep(cx);
        let Some(season) = cx.state.season.as_ref() else { return };
        self.shown = self.steps.iter().take_while(|(_, s)| s.at <= self.minute).count();
        self.written = vec![Vec::new(); self.slots.len()];
        for s in (0..self.shown).filter(|_| shown <= 1) {
            self.written[self.steps[s].0].push(s);
        }
        self.wait = self.minute_secs;
        self.rested = true;
        // The goals' boxes with the goal boxes on (`FUN_0065c446`), each
        // match's chances' first (a goal's chance box before its goal's,
        // a chance's no-goal box behind it), and the shootout takers on
        // any setting; those up to the minute opened before. The sort
        // must stay stable, so that this order holds within a minute and
        // the takers come before their shootout's kicks.
        let boxed = cx.state.records.as_ref().is_some_and(a3_core::live::goal_boxes);
        self.boxes = season.live.iter().take(self.slots.len()).flat_map(|m| boxes(m, boxed)).collect();
        self.boxes.sort_by_key(|b| b.0);
        self.boxed = self.boxes.iter().take_while(|b| b.0 <= self.minute).count();
        let (_, under, picture) = PAGES[shown];
        if let Some(c) = control(dialog, under) {
            view.set_picture(c, Some(Picture::graphic(picture)));
        }
        if let Some(c) = control(dialog, SIDEBAR_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(SIDEBAR_PICTURE)));
        }
        if let Some(c) = control(dialog, CUP_BACKDROP) {
            view.set_picture(c, Some(Picture::graphic(CUP_PICTURE)));
        }
        if let Some(c) = control(dialog, WAIT) {
            view.controls[c].hidden = true;
        }
        let live = season.live.clone();
        let entries = entries(cx, &live, &season.live_day);
        for (m, slots) in live.iter().zip(&self.slots) {
            Self::fill(cx, view, slots, m, self.minute);
        }
        // The competitions, the scroller on the first (`FUN_007ad9f3`,
        // `FUN_007ad818`), its name over it.
        self.entries = entries;
        self.entry = 0;
        if let Some(value) = control(dialog, SCROLLER).and_then(|c| view.value_mut(c)) {
            value.range = (0, self.entries.len().saturating_sub(1) as i32);
            value.value = 0;
        }
        set(view, dialog, COMPETITION, self.entries.first().map(|e| e.1.clone()).unwrap_or_default());
        // The sliders on the first human's settings (`FUN_007abda0`,
        // `FUN_007abbb9`).
        if let Some(records) = cx.state.records.as_ref() {
            for &(id, at, most) in &SLIDERS {
                if let Some(value) = control(dialog, id).and_then(|c| view.value_mut(c)) {
                    value.range = (0, i32::from(most));
                    value.set(i32::from(a3_core::live::slider(records, at)));
                }
            }
        }
        // The buttons up, the replay's switch down (`FUN_007a71d7`,
        // `FUN_007a718d(0)` outside the 3D match).
        self.paused = false;
        for (id, chosen) in [(PAUSE, NONE), (SCORERS, NONE), (REPLAY, 0), (OPTIONS, NONE)] {
            if let Some(options) = control(dialog, id).and_then(|c| view.options_mut(c)) {
                options.chosen = chosen;
                options.toggle = true;
            }
        }
        self.show_minute(cx, view);
        // A computer side's tactic stands disabled, not idle; the text
        // modes' buttons answer.
        let shut: Vec<usize> = (0..dialog.controls.len())
            .filter(|&c| view.controls[c].state.as_button().is_some_and(|b| b.disabled))
            .collect();
        let toggles: Vec<usize> = self.slots
            .iter()
            .filter_map(|s| s.toggle)
            .chain(control(dialog, PAUSE))
            .chain(control(dialog, SCORERS))
            .collect();
        mark_inert(view, dialog, |t| match t {
            Target::Button(c) => shut.contains(&c),
            Target::Option { control, .. } => toggles.contains(&control),
            _ => false,
        });
    }

    fn input(&mut self, cx: &mut Cx, view: &mut View, target: Target, _: bool) -> Outcome {
        let dialog = cx.dialog;
        match target {
            // A part's text mode shows while its button is let go.
            Target::Option { control: c, .. } if self.slots.iter().any(|s| s.toggle == Some(c)) => {
                let k = self.slots.iter().position(|s| s.toggle == Some(c)).unwrap_or(0);
                let on = view.options_mut(c).is_some_and(|o| o.chosen != 0);
                self.modes[k] = on;
                self.slots[k].show_text_mode(view, on);
            }
            // The pause holds while it is down (`OnClicked_IDC_SPIEL_PAUSE`:
            // the manager's +0xc, `FUN_006fb811`).
            Target::Option { control: c, .. } if control(dialog, PAUSE) == Some(c) => {
                self.paused = view.options_mut(c).is_some_and(|o| o.chosen != NONE);
            }
            // "Torschützenliste" (6143) opens the shown entry's last
            // scorer (dialog 505, `OnClicked_IDC_SPIEL_LTS_00557446` →
            // `FUN_00500631`, `FUN_00500363`); the replica pops it over
            // the screen like the match's boxes.
            Target::Option { control: c, .. } if control(dialog, SCORERS) == Some(c) => {
                if let Some(o) = view.options_mut(c) {
                    o.chosen = NONE;
                }
                let Some(season) = cx.state.season.as_ref() else { return Outcome::Stay };
                let Some(&(entry, _)) = self.entries.get(self.entry) else { return Outcome::Stay };
                let last = last_scorer(&season.live, &season.live_day, entry, self.minute);
                return Outcome::Popup(Request::with(LAST_SCORER, Args::LastScorer(last)));
            }
            // "Optionen" (6140) queues the settings page of the display
            // the match runs on: the original's click sets the pending
            // +0x4d40 and the next page's setup opens the text page
            // while the screen's +0x4d3e is 0 and the 3D page else; the
            // replica opens it at once and takes the display from the
            // game's setting, Grafikmodus and scenes only drawing the
            // 3D window (`FUN_005558ff` → `FUN_0055638b`).
            Target::Option { control: c, .. } if control(dialog, OPTIONS) == Some(c) => {
                if let Some(o) = view.options_mut(c) {
                    o.chosen = NONE;
                }
                let three_d = cx.state.records.as_ref().is_some_and(|r| {
                    matches!(r.globals.game_options()[0x10], 0x1a | 0x21)
                });
                let page = if three_d {
                    super::config_display::CONFIG_3D
                } else {
                    super::config_display::CONFIG_TEXT
                };
                return Outcome::Popup(Request::new(page));
            }
            // Another competition: its name, its sidebar (`OnHScroll_00556b97`).
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } if control(dialog, SCROLLER) == Some(c) => {
                let at = view.value(c).map_or(0, |v| v.value);
                self.entry = usize::try_from(at).unwrap_or(0).min(self.entries.len().saturating_sub(1));
                set(view, dialog, COMPETITION, self.entries.get(self.entry).map(|e| e.1.clone()).unwrap_or_default());
                Self::sidebar(cx, view, self.entries.get(self.entry).map(|e| e.0), self.minute);
            }
            // A slider sets its byte of the first human's settings.
            Target::SliderStep { control: c, .. } | Target::SliderAt { control: c, .. } => {
                let Some(&(_, at, _)) = SLIDERS.iter().find(|s| control(dialog, s.0) == Some(c)) else { return Outcome::Stay };
                let value = view.value(c).map_or(0, |v| v.value);
                let Some(records) = cx.state.records.as_mut() else { return Outcome::Stay };
                a3_core::live::set_slider(records, at, u8::try_from(value).unwrap_or(0));
                if at == SLIDERS[3].1 {
                    self.minute_secs = a3_core::live::minute_secs(records, 1);
                } else if at == SLIDERS[0].1 {
                    self.restep(cx);
                }
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn tick(&mut self, cx: &mut Cx, view: &mut View, seconds: f32) -> Outcome {
        self.timer += seconds;
        let before = (self.minute, self.shown);
        let mut over = false;
        while self.timer >= self.wait {
            self.timer -= self.wait;
            self.wait = 0.0;
            // The minute's pieces one by one, each with its wait: the
            // page of one's, or its part's text mode's as it stands; on
            // the pages of three and four a hidden one drops them.
            if let Some((k, step)) = self.steps.get(self.shown).filter(|(_, s)| s.at <= self.minute) {
                let (k, on) = (*k, self.modes.get(*k).copied().unwrap_or(false));
                let ms = match self.page {
                    0 => step.ms,
                    1 => step.mode_ms[usize::from(on)],
                    _ if on => step.mode_ms[1],
                    _ => 0,
                };
                if self.page <= 1 || on {
                    self.written[k].push(self.shown);
                }
                self.wait = ms as f32 / 1000.0;
                self.shown += 1;
            } else if !self.rested {
                // A goal of the minute opens its box once the minute's
                // pieces are out, and the walk waits for it
                // (`FUN_006505fb(0xb9, 1, 1)`).
                if let Some(&(_, id, args)) = self.boxes.get(self.boxed).filter(|b| b.0 <= self.minute) {
                    self.boxed += 1;
                    self.show_minute(cx, view);
                    return Outcome::Popup(Request::with(id, args));
                }
                // The pause holds the walk here, the minute's pieces out.
                if self.paused {
                    self.timer = 0.0;
                    break;
                }
                self.wait = self.minute_secs;
                self.rested = true;
            } else if self.minute < self.end {
                self.minute += 1;
                self.rested = false;
            } else {
                // The half's last minute stood its time as well.
                over = true;
                break;
            }
        }
        if (self.minute, self.shown) != before {
            self.show_minute(cx, view);
        }
        if !over {
            return Outcome::Stay;
        }
        if let Some(season) = cx.state.season.as_mut() {
            season.live_minute = self.minute;
        }
        Outcome::Close(Reply::Ok)
    }
}
