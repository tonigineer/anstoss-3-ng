//! The match screen (dialog 203, `CSpielBildschirm`): while the day's
//! matches walk their minutes, the human clubs' matches show live, up to
//! four, each on its page.
//!
//! The original runs the screen beside the walk in text mode or with the
//! goal boxes (the game option "Spieldarstellung", byte 0x10 of the
//! switches at `0xb5d13c`, at 0x1b or 0x22) with the switch 0x13 on, once
//! the day's row holds a human's match (`FUN_006f3b7a`: `DAT_01bad05c`);
//! the 3D modes take their own way and "Aus" none. Both play the minutes
//! alike (`FUN_006f352e` with its third parameter one), so the replica
//! walks the day as before and the screen replays what the walk logged,
//! a minute at a time: the clubs, the crowd, both sides' tactics and
//! elevens, the score as it stood.
//!
//! Its league sidebar (dialog 485, `CSpielRechtsLiga`) lists the league's
//! games of the day with their scores so far and its table as they would
//! leave it ([`LiveDay`]).
//!
//! The walk also posts to the page's commentary (`CStaticKommentar`): the
//! original writes each post into one buffer (`DAT_01bae6ea`) and hands it
//! to the human's page (`FUN_00733717`); the replica logs the posts of a
//! marked match ([`Post`]) while the day's walk runs ([`recording`]) and
//! the screen writes them out as the minutes pass.

use std::cell::RefCell;

use crate::matches::Fixture;
use crate::records::{Records, Team};
use crate::sim;

/// The game option "Spieldarstellung" and the switch the live display
/// needs on (bytes 0x10 and 0x13 of the switches at `0xb5d13c`).
const DISPLAY: usize = 0x10;
const DISPLAY_ON: usize = 0x13;
/// Text mode and the goal boxes run the match screen (`FUN_006f3b7a`).
const TEXT_MODE: u8 = 0x1b;
const GOAL_BOXES: u8 = 0x22;
/// The display that hands a watched day's marked matches to the 3D
/// engine's simulation (`FUN_006f1900`, "Ake startet Simu", dialog 0xd4),
/// the new game's setting in the campaign the oracle recorded.
const SIMULATION: u8 = 0x1a;
/// The switches that run the screen on any day the flag is up (bytes 0
/// and 1 at `0xb5d13c`): the national sides' row's (its first match's
/// club 200) and the clubs'.
const NATIONAL: u16 = 200;
const NATIONAL_SWITCH: usize = 0;
const CLUB_SWITCH: usize = 1;
/// The pages the screen has, one to four matches (`CSpiel1` to `CSpiel4`,
/// the screen's +0x1994).
pub const MOST: usize = 4;
/// A human's settings of the live display (the four objects at
/// `0x1bdd618`, 0x28 apart, the save keeping their bytes from +0x20):
/// the text speed at +0x20 (`DAT_01bdd638`), the speed of play at +0x23
/// on a day with a human's match (+0x24 without), which the screen's
/// sliders set (`OnClicked_IDC_SPIEL_SCHIEBER_SPIELGESCHWINDIGKEIT`).
const SETTINGS: &str = "0x1bdd618";
const SETTINGS_FROM: usize = 0x20;
const TEXT_SPEED: usize = 0x20;
const SPEED: usize = 0x23;
/// The match screen's sliders over these settings, each from nought to
/// its most (`FUN_005558ff`'s `FUN_007abda0`): the text speed (6144,
/// `OnClicked_IDC_SPIEL_SCHIEBER_SPIELGESCHWINDIGKEIT`), the share of
/// chances told in tenths (6147, `..._WAHR`, +0x21), how long a chance is
/// told (6146, `..._CHANCENLAENGE`, +0x22) and the speed of play (6279,
/// `..._ABLAUFGESCHWINDIGKEIT`, which `DAT_01be0a24` takes at once).
/// Outside a network game the screen's manager (+0x4bdc) is the first.
pub const SLIDERS: [(u16, usize, u8); 4] = [(6144, TEXT_SPEED, 10), (6147, 0x21, 10), (6146, 0x22, 4), (6279, SPEED, 40)];
/// A minute of the walk waits `1200 - 30·speed` milliseconds, five at
/// least (`FUN_006f46bd`).
const MINUTE_MS: (i32, i32, i32) = (1200, 30, 5);

/// Whether the day's human matches show on the match screen: the display
/// in text mode or with the goal boxes, its switch on.
pub fn shown(records: &Records) -> bool {
    let options = records.globals.game_options();
    matches!(options[DISPLAY], TEXT_MODE | GOAL_BOXES) && options[DISPLAY_ON] == 1
}

/// Whether a marked match's goals pop up in their box (dialog 279,
/// `CTorboxTor`): the display with the goal boxes on the screen's day
/// (`DAT_00b5d19c` at 0x22, which `FUN_0065c446` asks).
pub fn goal_boxes(records: &Records) -> bool {
    shown(records) && records.globals.game_options()[DISPLAY] == GOAL_BOXES
}

/// A goal as its box shows it (`FUN_0065c446` from `FUN_00659311` into
/// `DAT_00b62184`..`DAT_00b6219a`): both clubs, which of them scored
/// (`DAT_00b6218e`, nought the second), the score after it (the record's
/// +0x0e/+0x10), the clock's minute (+0x0e), the scorer, his goals this
/// season in the competition and the man who laid it on. The duel's
/// goals are never of the kind 5, whose box names "(Eigentor)" (0x798)
/// for the count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalBox {
    pub sides: [(u8, i16); 2],
    pub scoring: usize,
    pub score: [i16; 2],
    pub minute: i16,
    pub scorer: u16,
    pub count: Option<u8>,
    pub assist: u16,
}

/// A chance in its box (dialog 368, `CTorboxChance`) as the pass's end
/// posts it (`FUN_0065c3fd`): both clubs, the one the title names
/// (`DAT_00b6218e`, nought the second), the man (`DAT_00b62194`) and the
/// one who laid it on (`DAT_00b62196`), the line's kind (`DAT_00b621a8`:
/// 0xe66, 0xe60, 0xe61, 0xe62); a goal's box follows it (0xb9,
/// `FUN_00590f69`), else the no-goal box (dialog 369, `CTorboxKeinTor`,
/// 0xc4 `FUN_0058f9c9`), whose "Kein Tor!" gives way to 0xe65 where
/// `said`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChanceBox {
    pub sides: [(u8, i16); 2],
    pub named: usize,
    pub man: u16,
    pub assist: u16,
    pub kind: u8,
    pub goal: bool,
    pub said: bool,
}

/// A shootout's kick in its box (dialog 340, `CTorboxElfer`) as the
/// detailed roll posts it (`FUN_0065c545` from `FUN_0073e017`, a marked
/// match's kick with a taker): both clubs, whether the first side kicks
/// (`DAT_00b6218e`), the shootout's score after the kick in the sides'
/// order (`DAT_00b62190`, `DAT_00b62192`), the taker (`DAT_00b62194`) and
/// whether he missed (`DAT_00b621a0`, the post's sixth param).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PenaltyBox {
    pub sides: [(u8, i16); 2],
    pub first_kicks: bool,
    pub score: [i16; 2],
    pub taker: u16,
    pub missed: bool,
}

/// A card in its box (dialog 136, `CKarteImSpiel`) as a marked match's
/// card posts it on a day with the goal boxes (`FUN_0073e712` the yellow,
/// `FUN_0073e963` the second yellow, `FUN_0073ebb6` the red: at
/// `DAT_00b5d19c` 0x22 the message 0xba where the text settings tell the
/// card): his side's club (`DAT_00b62154`, `DAT_00b62156`), the card
/// (`DAT_00b62150`: 8, 0x10, 0x20), the man (`DAT_00b62152`), the reason's
/// text of the foul's kind (`DAT_00b6215a` through `DAT_008aa040`, nought
/// none) and which of the season's cards it is in the match's competition
/// (`DAT_00b62158`, `FUN_00657d5a`; [`crate::sim`] counts it as the walk
/// posts it), none where the box leaves that line empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardBox {
    pub club: (u8, i16),
    pub card: Card,
    pub man: u16,
    pub reason: u16,
    pub count: Option<u16>,
}

/// A competition's last scorer as dialog 505 keeps one for each of the
/// match screen's entries (`CDatenLetztenTorschuetzen`, `FUN_0065e300`
/// asking NetCom kind 0x7fc): the entry the record belongs to (the
/// match screen keeps its index at +0x4bf8), the man (the record's name
/// at +0, empty for none), his club and the opponent (the record's
/// +0x36/+0x38, whose name the record's +0x3e text names), the clock's
/// minute and the score after his goal. The original filled these
/// buffers from a network game's data alone — no single player's walk
/// wrote them, so its dialog stayed on "noch kein Tor gefallen…"; the
/// replica feeds the entry its own marked matches' posted goals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastScorer {
    pub entry: Sidebar,
    pub man: u16,
    pub club: (u8, i16),
    pub opponent: (u8, i16),
    pub minute: i16,
    pub score: [i16; 2],
}

/// Whether the day's walk tells its chances in the live text
/// (`DAT_00b5d19c` at 0x1b, which every duel of the day reads, marked
/// or not): the display in text mode with its switch on, on a day the
/// screen runs (`DAT_01bad05c`, `FUN_006f38b0` at 0x6f38b0) — a row of
/// national sides (club 200) with the switch 0, any other on a day whose
/// human matches raise the live flag ([`crate::prematch::live`]) with the
/// switch 1 or a marked match in the row ([`sim::Match::nat_bits`]). The
/// option at 0x23 asks the day's mode (dialog 0x74), which waits.
pub(crate) fn told(records: &Records, row: &[sim::Match]) -> bool {
    let options = records.globals.game_options();
    options[DISPLAY] == TEXT_MODE && options[DISPLAY_ON] == 1 && watched(records, row)
}

/// Whether the day's duels hand their chances and goals to the boxes
/// (`DAT_00b5d19c` at 0x22, which `FUN_0065c772` and `FUN_0065c446`
/// ask): the display with the goal boxes on a day the screen runs, as
/// [`told`] asks it.
pub(crate) fn boxed(records: &Records, row: &[sim::Match]) -> bool {
    goal_boxes(records) && watched(records, row)
}

/// Whether the day's marked matches leave the row's minutes to the 3D
/// engine's simulation (`FUN_006f38b0`): on a day the screen runs, the
/// display (`DAT_00b5d14c`, which dialog 0x74 hands back as it found it)
/// at [`SIMULATION`] walks the row with `FUN_006f352e(count, row, 0)` and
/// then simulates each marked match on its own (`FUN_006f3884`). On a day
/// the screen stays dark the mode falls to nought and the row walks whole.
pub(crate) fn simulated(records: &Records, row: &[sim::Match]) -> bool {
    records.globals.game_options()[DISPLAY] == SIMULATION && watched(records, row)
}

/// Whether the screen runs on the day of the row (`DAT_01bad05c`).
fn watched(records: &Records, row: &[sim::Match]) -> bool {
    let options = records.globals.game_options();
    let live = crate::prematch::live(records, usize::from(records.globals.day()));
    let national = row.first().is_some_and(|m| m.ids[1] == NATIONAL);
    let switch = if national { options[NATIONAL_SWITCH] == 1 } else { live && options[CLUB_SWITCH] == 1 };
    switch || live && row.iter().any(|m| m.nat_bits != 0)
}

/// How long a minute of the walk stands for the human `number` (1 to 4),
/// in seconds.
pub fn minute_secs(records: &Records, number: usize) -> f32 {
    let speed = setting(records, number, SPEED).map_or(0, i32::from);
    (MINUTE_MS.0 - MINUTE_MS.1 * speed).max(MINUTE_MS.2) as f32 / 1000.0
}

/// The text speed the commentary writes the duels' posts at: the
/// duel's +0x20 (`DAT_01bae6e8`) as `FUN_0073fa05` sets it, outside a
/// network game (`FUN_006c0e76`) the first human's.
pub fn text_speed(records: &Records) -> u8 {
    setting(records, 1, TEXT_SPEED).unwrap_or(0)
}

/// A slider's setting of the first human ([`SLIDERS`]).
pub fn slider(records: &Records, at: usize) -> u8 {
    setting(records, 1, at).unwrap_or(0)
}

/// Sets it, as the slider is moved (`FUN_007abd8c` into
/// `DAT_01bdd638 + 0x28·manager`).
pub fn set_slider(records: &mut Records, at: usize, value: u8) {
    if let Some(byte) = records.block_mut(&format!("{SETTINGS}[0]")).and_then(|b| b.get_mut(at - SETTINGS_FROM)) {
        *byte = value;
    }
}

/// A byte of the human `number`'s settings (1 to 4).
fn setting(records: &Records, number: usize, at: usize) -> Option<u8> {
    records.block(&format!("{SETTINGS}[{}]", number.clamp(1, MOST) - 1))?.get(at - SETTINGS_FROM).copied()
}

/// The texts of the game's table the walk calls out (`FUN_0073f1a6`): the
/// kick-offs, half time, the end, extra time, the penalties and their end.
pub const KICK_OFF: u16 = 0x1337;
pub const SECOND_HALF: u16 = 0x1338;
pub const FULL_TIME: u16 = 0x133b;
pub const EXTRA_TIME: u16 = 0x133c;
pub const PENALTIES: u16 = 0x133e;
pub const DECIDED: u16 = 0x133f;
pub const HALF_TIME: u16 = 0x1340;

/// What the walk posts to a marked match's commentary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Post {
    /// A text of the game's table, bold and green (`FUN_0073f1a6`: "%c%c%c%s%c%c"
    /// with 7, 5, 8 and 7, 1, at the speed 100).
    Called(u16),
    /// The minute, each one the match plays (`FUN_0073f237` at the head of
    /// `FUN_006f543f`, at the speed 0x65).
    Minute(i16),
    /// The duel's goal (`FUN_00738ef9`): the score after it, the scorer,
    /// the clock's minute, his goals this season in the competition — the
    /// league's, the cup's or the European cups' (the live man's +0x3e,
    /// +0x3f, +0x40 by `FUN_00657d5a`), none in any other — and the man
    /// who laid it on (+0x406, `FUN_0073a9ae`).
    Goal { score: [i16; 2], scorer: u16, minute: i16, count: Option<u8>, assist: u16 },
    /// The goal off a man not of the scoring club (`FUN_0073944d`).
    OwnGoal { score: [i16; 2], man: u16, minute: i16 },
    /// The pass's text as the duel told it (+0x55a, posted at the pass's
    /// end, 0x73d5f0): its chosen blocks' texts with the men, clubs and
    /// words put in, each on its line, the lamps' marks (2, 3) and the
    /// goal's "}" among them — or, the chance not told in full, the lamps
    /// alone, each with its pause (0xb).
    Pass(String),
    /// A card's notice (`FUN_0073e712`, `FUN_0073e963`, `FUN_0073ebb6`:
    /// the post cleared, `FUN_007cff4b`, and at the duels' text speed):
    /// the card's text with the man's names ("%c%s\x06", `FUN_006feb4d`)
    /// in his side's colour, red or blue, and the reason the kind names
    /// ([`reason`]), on a line of its own.
    Card { card: Card, man: u16, red: bool, reason: u16 },
    /// A note from the bench on a man (`FUN_0065d044`, `FUN_0065d771`:
    /// the post cleared, at the text speed): the text with his names
    /// ("%c%s\x06") in his side's colour, red or blue, no new line
    /// behind it.
    Note { text: u16, man: u16, red: bool },
}

/// The cards the commentary tells, by their text (0x1114 to 0x1116) and
/// the bit of the text settings that lets it tell them (`DAT_00b5d178`:
/// 0x40 the yellow, 0x80 the second yellow and the red).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Yellow,
    YellowRed,
    Red,
}

impl Card {
    /// "Gelbe Karte für %s (%s)!", "Gelb-Rote …", "Rote …".
    pub fn text(self) -> u16 {
        match self {
            Card::Yellow => 0x1114,
            Card::YellowRed => 0x1115,
            Card::Red => 0x1116,
        }
    }

    pub(crate) fn told_bit(self) -> u16 {
        if self == Card::Yellow { 0x40 } else { 0x80 }
    }
}

/// The reasons a card's kind names (`DAT_008aa040`, a text each, nought
/// none): 4 "wegen Foulspiels", 0x21 "wegen Zeitspiels" and so on.
pub(crate) const REASONS: [u16; 34] = [
    0, 0x7a5, 0x7ad, 0, 0x7a2, 0, 0, 0x1113, 0x7b6, 0x7b7, 0x7b8, 0x7b9, 0x7a3, 0x7bb, 0x7bc, 0x7bd, 0x7be, 0x7bf,
    0x7bf, 0x7c0, 0x7ad, 0x7c1, 0x7c2, 0x7c3, 0x7c3, 0x7c4, 0x7af, 0x7b0, 0x7b1, 0x7b2, 0x7b3, 0x7b4, 0x7b5, 0x1138,
];

/// The reason's text of a card's kind.
pub fn reason(kind: i16) -> u16 {
    usize::try_from(kind).ok().and_then(|k| REASONS.get(k)).copied().unwrap_or(0)
}

/// Whether the man of the side `side` (0 the first) stands in red: the
/// colour functions (`FUN_0073ad9b` for a man of the first side,
/// `FUN_0073adef` for the second's, the first side as the attacker)
/// paint the first side red where a human coaches it, the second red
/// where none coaches the first.
pub(crate) fn in_red(side: usize, first_human: bool) -> bool {
    (side == 0) == first_human
}

/// The game's texts the live text puts into its blocks
/// (`FUN_00733f1e`, `FUN_0073ae43`'s +0x434, +0x438 and phrase 0x13).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// The words of the left (0x12b0 to 0x12b6) and the right (0x12b7 to
    /// 0x12bd): the blocks name the left (`DAT_01c44314`), their
    /// mirror the right (`DAT_01c442f8`).
    pub left: [String; WORDS],
    pub right: [String; WORDS],
    /// "dieser" (0x120f) and "und" (0x1210), which stand for the first
    /// attacker once the pass is told.
    pub this_one: String,
    pub and: String,
    /// The club's phrase 0x13 by the name's article ("den %c1%c"), empty
    /// where the table names none.
    pub club: [String; crate::season::ARTICLES],
    /// "Elfmeter für " (0x1335), which opens the penalty's text.
    pub penalty: String,
}

/// The words of either side the blocks name.
pub const WORDS: usize = 7;
const LEFT: u16 = 0x12b0;
const RIGHT: u16 = 0x12b7;
const THIS_ONE: u16 = 0x120f;
const AND: u16 = 0x1210;
const CLUB_PHRASE: usize = 0x13;
const PENALTY: u16 = 0x1335;

impl Words {
    /// The words out of the game's texts and its table of club phrases.
    pub fn of(texts: &std::collections::HashMap<u16, String>, club_phrases: &[u32]) -> Self {
        let text = |id: u16| texts.get(&id).cloned().unwrap_or_default();
        let at = (CLUB_PHRASE - 1) * crate::season::ARTICLES;
        Words {
            left: std::array::from_fn(|i| text(LEFT + i as u16)),
            right: std::array::from_fn(|i| text(RIGHT + i as u16)),
            this_one: text(THIS_ONE),
            and: text(AND),
            club: std::array::from_fn(|k| club_phrases.get(at + k).map_or(String::new(), |&id| if id == 0 { String::new() } else { text(id as u16) })),
            penalty: text(PENALTY),
        }
    }
}

/// A post and the minute the screen shows it at: the clock's, a half's
/// added time at its last (45, 90) as the goals' log keeps it; the second
/// half's kick-off at the 46th, behind the break.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posted {
    pub at: i16,
    pub post: Post,
}

type Sides = [(u8, i16); 2];

/// A place of a side's eleven as the live display shows it (the live
/// block's +0x34 name, +0x110 grade, +0x11b goals and +0x126 bits a
/// place, `FUN_0070c334`): the man, his grade as it stands
/// (`FUN_006581cd`, its marks kept), his goals of the match (his live
/// +0xc3) and his live +0x57 bits under 0x38; a place left empty none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub id: u16,
    pub grade: u8,
    pub goals: u8,
    pub bits: u8,
}

/// The grade's mark that shows it (0x80), its tenths, the bits the
/// display keeps (0x38) and a cautioned man's (8), whose row takes the
/// ink 0xaad2 (`FUN_005429b2`).
const GRADE_SHOWN: u8 = 0x80;
const GRADE_TENTHS: u8 = 0x3f;
pub(crate) const SHOWN_BITS: u8 = 0x38;
const CAUTIONED: u8 = 8;
const CAUTIONED_INK: [u8; 3] = [0xd2, 0xaa, 0];

impl Shown {
    /// "-" until the grade bears its mark, then its half steps as "%.1f"
    /// (`FUN_005429b2`: the tenths over five, over the float 2.0).
    pub fn grade_text(self) -> String {
        if self.grade & GRADE_SHOWN == 0 {
            return "-".to_owned();
        }
        format!("{:.1}", f32::from((self.grade & GRADE_TENTHS) / 5) / 2.0)
    }

    /// A cautioned man's row ink, the list's own for the rest.
    pub fn ink(self) -> Option<[u8; 3]> {
        (self.bits & CAUTIONED != 0).then_some(CAUTIONED_INK)
    }
}

/// Both elevens as the live display took them at a minute: the walk
/// lays them at the kick-off, behind each duel, card and pass-on of the
/// marks and at half time (`FUN_0070c334`); the screen shows the last
/// laid by its minute.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lined {
    pub at: i16,
    pub elevens: [[Shown; 11]; 2],
}

/// What a walk logged of its marked matches, by the matches' sides: the
/// posts, the elevens laid, and each minute's chances.
#[derive(Default)]
pub(crate) struct Log {
    pub posts: Vec<(Sides, Posted)>,
    pub lined: Vec<(Sides, Lined)>,
    pub chances: Vec<(Sides, i16, [u8; 2])>,
    pub boxes: Vec<(Sides, i16, ChanceBox)>,
    pub penalties: Vec<(Sides, i16, PenaltyBox)>,
    pub takers: Vec<(Sides, i16, [Vec<u16>; 2])>,
    pub cards: Vec<(Sides, i16, CardBox)>,
}

thread_local! {
    /// The log of the walk running: none while no day records one.
    static LOG: RefCell<Option<Log>> = const { RefCell::new(None) };
}

/// Into the running log, a marked match's only (the record's +0x474, as
/// `FUN_0073f1a6`, `FUN_0073f237` and `FUN_0070c334`'s callers ask).
fn log(m: &sim::Match, write: impl FnOnce(&mut Log, Sides)) {
    if m.nat_bits == 0 {
        return;
    }
    let sides = Walked::of_sides(m);
    LOG.with(|l| {
        if let Some(log) = l.borrow_mut().as_mut() {
            write(log, sides);
        }
    });
}

/// A post to the match's commentary.
pub(crate) fn post(m: &sim::Match, at: i16, post: Post) {
    log(m, |log, sides| log.posts.push((sides, Posted { at, post })));
}

/// A chance's box at the pass's end, the minute the screen shows it.
pub(crate) fn chance_box(m: &sim::Match, at: i16, c: ChanceBox) {
    log(m, |log, sides| log.boxes.push((sides, at, c)));
}

/// A shootout's kick's box at the shootout's minute.
pub(crate) fn penalty_box(m: &sim::Match, at: i16, b: PenaltyBox) {
    log(m, |log, sides| log.penalties.push((sides, at, PenaltyBox { sides, ..b })));
}

/// A shootout's listed takers at its minute, a human club's side's
/// alone: the walk runs before any screen opens, so it hands the order
/// it used over to the "Elfmeterschützen" dialog the original opened
/// before the round (dialog 48).
pub(crate) fn shootout_takers(m: &sim::Match, at: i16, takers: [Vec<u16>; 2]) {
    if takers.iter().any(|t| !t.is_empty()) {
        log(m, move |log, sides| log.takers.push((sides, at, takers)));
    }
}

/// A card's box at the minute shown, the man of the side `which`.
pub(crate) fn card_box(m: &sim::Match, at: i16, which: usize, b: CardBox) {
    log(m, |log, sides| log.cards.push((sides, at, CardBox { club: sides[which], ..b })));
}

/// Whether the walk running logs this match.
pub(crate) fn logs(m: &sim::Match) -> bool {
    m.nat_bits != 0 && LOG.with(|l| l.borrow().is_some())
}

/// Both elevens as the live display lays them at the minute.
pub(crate) fn line_up(m: &sim::Match, at: i16, elevens: [[Shown; 11]; 2]) {
    log(m, |log, sides| log.lined.push((sides, Lined { at, elevens })));
}

/// Both sides' plain chances once the minute is played, which the page
/// shows under the score (the live block's +0x2a and +0x2c, the record's
/// +0x95 and +0x289 as `FUN_006fa448` copies them each minute).
pub(crate) fn chances(m: &sim::Match, at: i16) {
    let chances = [m.sides[0].chances, m.sides[1].chances];
    log(m, |log, sides| log.chances.push((sides, at, chances)));
}

/// What `walk` returns and what it logged.
pub(crate) fn recording<T>(walk: impl FnOnce() -> T) -> (T, Log) {
    let outer = LOG.with(|l| l.replace(Some(Log::default())));
    let out = walk();
    let log = LOG.with(|l| l.replace(outer)).unwrap_or_default();
    (out, log)
}

/// A human's match as the screen shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveMatch {
    /// Home side first, by country and number.
    pub sides: [(u8, i16); 2],
    pub fixture: Option<Fixture>,
    /// The crowd the walk reckoned.
    pub attendance: i32,
    /// Which sides a human coaches: only theirs may change the tactic
    /// (`FUN_00542270` over the record's +0x24/+0x25).
    pub humans: [bool; 2],
    /// Each side's way of playing as each half kicks off, by the names of
    /// "Spielweise" (the live block's +0x26/+0x28, the record's side
    /// +0x30).
    pub tilts: [[u8; 2]; 2],
    /// Each side's eleven as it kicked off, by id.
    pub elevens: [[u16; 11]; 2],
    /// Each goal's minute and side (1 home, 2 away), in order.
    pub goals: Vec<(u8, u8)>,
    /// What the walk posted to its commentary, in order.
    pub posts: Vec<Posted>,
    /// Both elevens as the walk laid them for the display, in order.
    pub lined: Vec<Lined>,
    /// Both sides' plain chances at the end of each minute, in order.
    pub chances: Vec<(i16, [u8; 2])>,
    /// With the goal boxes on, the chances' boxes by the minute posted.
    pub chance_boxes: Vec<(i16, ChanceBox)>,
    /// With the goal boxes on, the shootout's kicks' boxes.
    pub penalty_boxes: Vec<(i16, PenaltyBox)>,
    /// The shoot-out's minute and each side's takers in the order the
    /// walk listed them, a human club's own list alone: empty where the
    /// picker drew, so the screen opens no "Elfmeterschützen" dialog
    /// for that side.
    pub takers: Option<(i16, [Vec<u16>; 2])>,
    /// With the goal boxes on, the cards' boxes by the minute posted.
    pub card_boxes: Vec<(i16, CardBox)>,
}

impl LiveMatch {
    /// The boxes of its goals by the minute posted, in order: each a
    /// scorer's goal (`FUN_00659311`; an own goal, `FUN_006590c8`, opens
    /// none), the side whose count the goal raised the scoring one.
    pub fn goal_boxes(&self) -> Vec<(i16, GoalBox)> {
        let mut before = [0i16; 2];
        let mut boxes = Vec::new();
        for p in &self.posts {
            match p.post {
                Post::Goal { score, scorer, minute, count, assist } => {
                    let scoring = usize::from(score[0] <= before[0]);
                    boxes.push((p.at, GoalBox { sides: self.sides, scoring, score, minute, scorer, count, assist }));
                    before = score;
                }
                Post::OwnGoal { score, .. } => before = score,
                _ => {}
            }
        }
        boxes
    }

    /// The score once the minute is played.
    pub fn score_at(&self, minute: i16) -> [u8; 2] {
        score_at(&self.goals, minute)
    }

    /// The elevens the display shows once the minute is played: the last
    /// laid by then.
    pub fn lined_at(&self, minute: i16) -> Option<&Lined> {
        self.lined.iter().rev().find(|l| l.at <= minute)
    }

    /// Both sides' plain chances once the minute is played.
    pub fn chances_at(&self, minute: i16) -> [u8; 2] {
        self.chances.iter().rev().find(|c| c.0 <= minute).map_or([0, 0], |c| c.1)
    }
}

/// The score of a goals' log once the minute is played.
fn score_at(goals: &[(u8, u8)], minute: i16) -> [u8; 2] {
    let mut score = [0u8; 2];
    for &(at, side) in goals {
        if i16::from(at) <= minute && (1..=2).contains(&side) {
            score[usize::from(side - 1)] += 1;
        }
    }
    score
}

/// The day's human matches before the walk, up to four: the sides, the
/// competition, who coaches them and how they mean to play.
pub fn before(records: &Records, fixtures: &[([(u8, i16); 2], Fixture)]) -> Vec<LiveMatch> {
    let team = |(country, number): (u8, i16)| records.team(country.into(), u16::try_from(number).ok()?);
    fixtures
        .iter()
        .take(MOST)
        .map(|&(sides, fixture)| LiveMatch {
            sides,
            fixture: Some(fixture),
            humans: sides.map(|(country, number)| crate::statistics::is_human(records, country, number)),
            tilts: [sides.map(|side| team(side).map_or(0, Team::style)); 2],
            ..LiveMatch::default()
        })
        .collect()
}

/// What the walk left of a match: its sides, the goals' log and the
/// elevens it kicked off with; the league whose matchday it is, and
/// whether a human's side plays it (the record's +0x474); its kind
/// (+0x20) and whether it is a game of the day's own list (+0x24), which
/// the live block keeps at +0x18 and +0x1c (`FUN_006fa448`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Walked {
    pub league: Option<(u16, u8)>,
    pub marked: bool,
    pub kind: u32,
    pub exhibition: bool,
    pub sides: [(u8, i16); 2],
    pub goals: Vec<(u8, u8)>,
    pub elevens: [[u16; 11]; 2],
    pub tilts: [[u8; 2]; 2],
    pub posts: Vec<Posted>,
    pub lined: Vec<Lined>,
    pub chances: Vec<(i16, [u8; 2])>,
    pub boxes: Vec<(i16, ChanceBox)>,
    pub penalties: Vec<(i16, PenaltyBox)>,
    pub takers: Option<(i16, [Vec<u16>; 2])>,
    pub cards: Vec<(i16, CardBox)>,
}

impl Walked {
    pub fn of(m: &sim::Match) -> Self {
        Self {
            league: None,
            marked: m.nat_bits != 0,
            kind: m.kind,
            exhibition: m.exhibition,
            sides: Self::of_sides(m),
            goals: m.goal_log.iter().copied().take_while(|g| g.1 != 0).collect(),
            elevens: [m.sides[0].started, m.sides[1].started],
            tilts: m.tilts,
            posts: Vec::new(),
            lined: Vec::new(),
            chances: Vec::new(),
            boxes: Vec::new(),
            penalties: Vec::new(),
            takers: None,
            cards: Vec::new(),
        }
    }

    pub(crate) fn of_sides(m: &sim::Match) -> Sides {
        [(m.ids[0] as u8, m.ids[1] as i16), (m.ids[2] as u8, m.ids[3] as i16)]
    }

    /// The score once the minute is played.
    pub fn score_at(&self, minute: i16) -> [u8; 2] {
        score_at(&self.goals, minute)
    }
}

/// The competition a sidebar shows, as the match screen keys the choice
/// of one (`FUN_005552be` laying `FUN_00555141`'s entry: its code at +0,
/// country at +4, level at +6): a league's sidebar or a cup's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sidebar {
    League(u16, u8),
    /// The entry's code, and the country whose matches it lists, none for
    /// a competition across countries.
    Cup { code: u32, country: u8 },
}

impl Sidebar {
    /// The entry of a match of this kind whose home side is of this
    /// country and level: a game of the day's own list one of its own, a
    /// league's matchday the league's; a nation's cup, league cup or
    /// amateurs' cup the country's; the European ties one entry for the
    /// group stages (0x400) and one for the first round (0x100), none for
    /// the others; any other competition by its kind, the rest one entry.
    pub fn of(kind: u32, exhibition: bool, country: u8, level: u8) -> Option<Self> {
        const EUROPEAN: u32 = 0x5000_0000;
        if exhibition {
            return Some(Self::Cup { code: 1, country: 0 });
        }
        let code = kind & 0x7f00_0000;
        Some(match code {
            0 => Self::League(u16::from(country), level),
            0x4000_0000 | 0x3000_0000 | 0x1000_0000 | 0x0100_0000 => Self::Cup { code, country },
            EUROPEAN if kind & 0x400 != 0 => Self::Cup { code: EUROPEAN | 0x400, country: 0 },
            EUROPEAN if kind & 0x700 == 0x100 => Self::Cup { code: EUROPEAN | 0x100, country: 0 },
            EUROPEAN => return None,
            0x7000_0000 | 0x6000_0000 | 0x2000_0000 | 0x0800_0000 | 0x0200_0000 => Self::Cup { code, country: 0 },
            _ => Self::Cup { code: 0x0400_0000, country: 0 },
        })
    }

    /// Whether the cup's sidebar lists the match (`FUN_0056de4e`): a
    /// country's, each match whose home side is of it (`FUN_0056d6f4`);
    /// else each game of the day's own list and each match of the
    /// entry's kind, of a European one by the same stage
    /// (`FUN_0056d9e6`).
    fn lists(code: u32, country: u8, w: &Walked) -> bool {
        if country != 0 {
            return w.sides[0].0 == country;
        }
        if w.exhibition {
            return true;
        }
        match w.kind & 0x7f00_0000 {
            0x5000_0000 if w.kind & 0x400 != 0 => code & 0x400 != 0,
            0x5000_0000 => w.kind & 0x700 == code & 0x700,
            kind => kind == code,
        }
    }
}

/// The day's matches as the sidebar shows them: the walk's whole row,
/// and the tables of the human clubs' leagues as the day found them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveDay {
    pub row: Vec<Walked>,
    pub tables: Vec<((u16, u8), Vec<crate::statistics::Row>)>,
}

impl LiveDay {
    /// The tables of the leagues the matches are played in, before any
    /// is (`FUN_006f9908`'s `FUN_007293ea(0, played, 0)` on the league's
    /// copy): the human matches' and those of the leagues the walk plays
    /// (`FUN_006fa2d1`), whose sidebar the screen's scroller can show.
    pub fn before(records: &Records, live: &[LiveMatch], walked: &[(u16, u8)]) -> Self {
        let mut tables: Vec<((u16, u8), Vec<crate::statistics::Row>)> = Vec::new();
        let humans = live.iter().filter_map(|m| match m.fixture {
            Some(Fixture::League { level, .. }) => Some((u16::from(m.sides[0].0), level)),
            _ => None,
        });
        let walked = walked.iter().copied().filter(|_| !live.is_empty());
        for league in humans.chain(walked) {
            let level = league.1;
            if tables.iter().any(|(l, _)| *l == league) {
                continue;
            }
            if let Some(l) = crate::opponent::League::of(records, league.0, level) {
                tables.push((league, crate::statistics::unpenalised_table(records, &l, crate::statistics::ALL)));
            }
        }
        Self { row: Vec::new(), tables }
    }

    /// The league's games of the day and their scores once the minute is
    /// played, as the sidebar lists them (`FUN_0056d091`): the human
    /// clubs' first (the live block's +0x20), then the rest (+0x900),
    /// each in the row's order.
    pub fn games(&self, league: (u16, u8), minute: i16) -> Vec<([(u8, i16); 2], [u8; 2])> {
        let of = |marked: bool| {
            self.row
                .iter()
                .filter(move |w| w.league == Some(league) && w.marked == marked)
                .map(|w| (w.sides, w.score_at(minute)))
        };
        of(true).chain(of(false)).collect()
    }

    /// A cup's games of the day and their scores once the minute is
    /// played, as its sidebar lists them ([`Sidebar::lists`]): the human
    /// clubs' first, then the rest, each in the row's order.
    pub fn cup_games(&self, code: u32, country: u8, minute: i16) -> Vec<([(u8, i16); 2], [u8; 2])> {
        let of = |marked: bool| {
            self.row
                .iter()
                .filter(move |w| w.marked == marked && Sidebar::lists(code, country, w))
                .map(|w| (w.sides, w.score_at(minute)))
        };
        of(true).chain(of(false)).collect()
    }

    /// The league's table once the minute is played (`FUN_006f9908`),
    /// none for a league the day did not keep.
    pub fn table(&self, records: &Records, league: (u16, u8), minute: i16) -> Vec<crate::statistics::Row> {
        let Some((_, before)) = self.tables.iter().find(|(l, _)| *l == league) else { return Vec::new() };
        let Some(l) = crate::opponent::League::of(records, league.0, league.1) else { return Vec::new() };
        let games: Vec<(i16, i16, [u8; 2])> =
            self.row.iter().filter(|w| w.league == Some(league)).map(|w| (w.sides[0].1, w.sides[1].1, w.score_at(minute))).collect();
        crate::statistics::live_table(&l, before, &games)
    }
}

/// The walk's logs and crowds into the matches.
pub fn after(live: &mut [LiveMatch], walked: &[Walked], faced: &[crate::matches::Faced]) {
    for m in live {
        if let Some(w) = walked.iter().find(|w| w.sides == m.sides) {
            m.goals = w.goals.clone();
            m.elevens = w.elevens;
            m.tilts = w.tilts;
            m.posts = w.posts.clone();
            m.lined = w.lined.clone();
            m.chances = w.chances.clone();
            m.chance_boxes = w.boxes.clone();
            m.penalty_boxes = w.penalties.clone();
            m.takers = w.takers.clone();
            m.card_boxes = w.cards.clone();
        }
        if let Some(f) = faced.iter().find(|f| f.sides == m.sides) {
            m.attendance = f.attendance;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_score_stands_as_the_minute_has_it() {
        let m = LiveMatch { goals: vec![(12, 2), (45, 1), (88, 1)], ..LiveMatch::default() };
        assert_eq!(m.score_at(0), [0, 0]);
        assert_eq!(m.score_at(12), [0, 1]);
        assert_eq!(m.score_at(45), [1, 1]);
        assert_eq!(m.score_at(90), [2, 1]);
    }

    /// Each scorer's goal opens its box with the side whose count it
    /// raised; an own goal opens none but counts.
    #[test]
    fn the_goals_open_their_boxes_by_the_side_that_scored() {
        let goal = |at, score, scorer| Posted { at, post: Post::Goal { score, scorer, minute: at, count: Some(3), assist: 0 } };
        let posts = vec![
            goal(12, [0, 1], 7),
            Posted { at: 30, post: Post::OwnGoal { score: [1, 1], man: 4, minute: 30 } },
            goal(45, [2, 1], 9),
            Posted { at: 50, post: Post::Minute(50) },
            goal(88, [2, 2], 8),
        ];
        let m = LiveMatch { sides: [(14, 84), (14, 8)], posts, ..LiveMatch::default() };
        let boxes = m.goal_boxes();
        let got: Vec<(i16, usize, [i16; 2], u16)> = boxes.iter().map(|(at, b)| (*at, b.scoring, b.score, b.scorer)).collect();
        assert_eq!(got, [(12, 1, [0, 1], 7), (45, 0, [2, 1], 9), (88, 1, [2, 2], 8)]);
        assert_eq!(boxes[0].1.sides, [(14, 84), (14, 8)]);
    }

    /// The campaign's first league day (49) parted where ours played the
    /// human's match among the row's minutes: its display 0x1a leaves
    /// the marked matches out of them on a watched day, and only there.
    #[test]
    fn the_simulation_display_leaves_a_watched_days_marked_matches_out() {
        let mut records = Records::blank();
        let mut options = records.globals.game_options();
        options[DISPLAY] = SIMULATION;
        records.globals.set_game_options(options);
        let marked = sim::Match { nat_bits: 0x100a, ..sim::Match::default() };
        let row = [sim::Match::default(), marked];
        records.globals.set_day(48);
        assert!(simulated(&records, &row));
        assert!(!simulated(&records, &row[..1]), "a row of computer clubs walks whole");
        records.globals.set_day(30);
        assert!(!simulated(&records, &row), "before day 42 the screen stays dark");
        records.globals.set_day(48);
        options[DISPLAY] = 0;
        records.globals.set_game_options(options);
        assert!(!simulated(&records, &row));
    }

    #[test]
    fn the_sidebar_lists_the_human_clubs_games_first() {
        let walked = |league: (u16, u8), marked: bool, number: i16, goals: Vec<(u8, u8)>| Walked {
            league: Some(league),
            marked,
            sides: [(14, number), (14, number + 1)],
            goals,
            ..Walked::default()
        };
        let day = LiveDay {
            row: vec![
                walked((14, 0), false, 1, vec![(30, 1)]),
                walked((14, 1), true, 40, vec![]),
                walked((14, 0), true, 84, vec![(10, 2), (50, 1)]),
                walked((14, 0), false, 3, vec![]),
            ],
            tables: Vec::new(),
        };
        let games = day.games((14, 0), 45);
        let numbers: Vec<i16> = games.iter().map(|(sides, _)| sides[0].1).collect();
        assert_eq!(numbers, [84, 1, 3]);
        assert_eq!(games[0].1, [0, 1]);
        assert_eq!(games[1].1, [1, 0]);
    }

    #[test]
    fn a_cup_sidebar_lists_its_countrys_or_its_kinds_games() {
        let walked = |country: u8, kind: u32, marked: bool, exhibition: bool| Walked {
            marked,
            kind,
            exhibition,
            sides: [(country, 1), (country, 2)],
            ..Walked::default()
        };
        let day = LiveDay {
            row: vec![
                walked(14, 0x4000_0001, false, false),
                walked(9, 0x4000_0001, false, false),
                walked(14, 0x4000_0001, true, false),
                walked(3, 0x5000_0402, false, false),
                walked(3, 0x5000_0102, false, false),
                walked(3, 0x7000_0002, false, true),
            ],
            tables: Vec::new(),
        };
        let countries = |games: Vec<([(u8, i16); 2], [u8; 2])>| games.iter().map(|(s, _)| s[0].0).collect::<Vec<_>>();
        let Some(Sidebar::Cup { code, country }) = Sidebar::of(0x4000_0001, false, 14, 0) else { panic!() };
        assert_eq!((code, country), (0x4000_0000, 14));
        assert_eq!(countries(day.cup_games(code, country, 0)), [14, 14]);
        let Some(Sidebar::Cup { code, country }) = Sidebar::of(0x5000_0402, false, 3, 0) else { panic!() };
        assert_eq!(day.cup_games(code, country, 0).len(), 2, "the group's tie and the day's own game");
        assert_eq!(Sidebar::of(0, false, 14, 1), Some(Sidebar::League(14, 1)));
        assert_eq!(Sidebar::of(0x5000_0202, false, 3, 0), None);
    }

    #[test]
    fn only_a_recorded_walk_keeps_a_marked_matchs_posts() {
        let mut m = sim::Match { ids: [14, 84, 14, 8], nat_bits: 1, ..sim::Match::default() };
        post(&m, 0, Post::Called(KICK_OFF));
        let ((), log) = recording(|| {
            post(&m, 0, Post::Called(KICK_OFF));
            m.nat_bits = 0;
            post(&m, 1, Post::Minute(1));
        });
        assert_eq!(log.posts, vec![([(14, 84), (14, 8)], Posted { at: 0, post: Post::Called(KICK_OFF) })]);
    }

    /// A man's grade shows from its mark on in half steps, a cautioned
    /// man's row in its ink; the display keeps the last elevens laid by
    /// the minute and the chances counted by then.
    #[test]
    fn the_elevens_show_the_grades_laid_by_the_minute() {
        let shown = |grade: u8, bits: u8| Shown { id: 7, grade, goals: 0, bits };
        assert_eq!(shown(0x23, 0).grade_text(), "-");
        assert_eq!(shown(0x80 | 34, 0).grade_text(), "3.0");
        assert_eq!(shown(0x80 | 35, 0).grade_text(), "3.5");
        assert_eq!(shown(0xc0 | 10, 0).grade_text(), "1.0");
        assert_eq!(shown(0x80 | 60, 8).ink(), Some([0xd2, 0xaa, 0]));
        assert_eq!(shown(0x80 | 60, 0x10).ink(), None);
        let lined = |at: i16, grade: u8| Lined { at, elevens: [[shown(grade, 0); 11]; 2] };
        let m = LiveMatch { lined: vec![lined(0, 0x23), lined(30, 0xa3)], chances: vec![(1, [0, 0]), (12, [1, 0]), (40, [1, 2])], ..LiveMatch::default() };
        assert_eq!(m.lined_at(29).unwrap().at, 0);
        assert_eq!(m.lined_at(30).unwrap().elevens[1][4].grade_text(), "3.5");
        assert_eq!((m.chances_at(0), m.chances_at(39), m.chances_at(45)), ([0, 0], [1, 0], [1, 2]));
    }

    #[test]
    fn the_walk_logs_each_goal_with_its_minute() {
        let mut m = sim::Match::default();
        m.goal_log[0] = (7, 1);
        m.goal_log[1] = (60, 2);
        assert_eq!(Walked::of(&m).goals, vec![(7, 1), (60, 2)]);
    }
}
