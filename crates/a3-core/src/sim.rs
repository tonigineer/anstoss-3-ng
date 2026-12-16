//! The original's match engine: the simulation behind a match, ported from
//! the decompile. It walks the day's matches minute by minute — the root is
//! `FUN_006f352e`, each minute runs `FUN_006f2d4f`, and `FUN_006f4744`
//! recomputes both sides' rated strengths from their sides' tactics, mood
//! and fatigue every minute. The match itself is a 0x498-byte record; its
//! two sides' blocks sit at +0x5c and +0x250, and this module's `Match` and
//! `Side` name the record's fields, keeping the original's offsets in the
//! comments.
//!
//! This is the engine's skeleton: the day's pre-match walk (`pre_match`,
//! a plain fixture at chance slot and added byte 5, no referee), the
//! minute walk, the added time, full time's extra-time and penalty
//! decisions, and the rated strengths. A
//! club minute then runs its chance frame (`FUN_006f6007`): the chooser of
//! the minute (`FUN_006f6857`), the two sides' chance rolls out of their
//! rated attack pair, the shot's quality (`FUN_0040b8c9`) and the coaches'
//! substitutions (`FUN_0041321d`, `FUN_004134d0`). From the frame's kinds the set
//! piece and the big chance already land: the taker is picked out of the
//! side's men (`FUN_005ded54`, `FUN_005def60`), and a goal moves the
//! score and the minute's mood as the original writes it (`FUN_007410ca`,
//! `FUN_007411ea`). A tie that extra time left level settles on penalties
//! too: the walk's penalty minute calls `penalty_shootout` (`FUN_005ddea7`
//! — the coin, the five takers a side draws out of its men, the sudden
//! death and the kick's roll) over the sides' men as the records keep
//! them, and draws nothing without the save. When the walk is over the
//! day's plain wear pass (`FUN_006f8f44` with the fifth parameter nought)
//! lands on the played men: `play_matches` runs `post_match_wear` over
//! each match the walk ran — and with it `post_match_books`, which writes
//! the assists and own goals the events left on the sides' waiting lists
//! — and neither draws a number. The chances'
//! rest lands as seams — the quality-one shot's own goal
//! (`FUN_00659d2b` and its eleven siblings, the scorer pick
//! `FUN_0077db3a`), the national-side path's set pieces (`FUN_006f543f`)
//! and open play (`FUN_006f562b`) — called from the places the original
//! calls them. The
//! original's presentation (the 3D match, its commentary and clock
//! displays: `FUN_0073f1a6` and the `DAT_01bad050`/`01bad060` displays) has
//! no replica and is left out.
//!
//! Before the minutes the kick-off (`kick_off_strengths`, the pre-match
//! walk's `FUN_006f6fc7`) reckons both sides' strengths from their
//! elevens; the clubs' tactics laid behind it wait. `matches::play_day`
//! walks the day's listed league matches through it.


use crate::duties::{self, Duty};
use crate::random::Random;
use crate::individual::IndividualTables;
use crate::records::{Player, Records};
use crate::training_day;
use crate::{marking, statistics, tactics, world};

mod duel;

/// The record's flag byte at +0x1d.
/// The match is over; its score stands and the minute walk passes it by.
pub const FINISHED: u8 = 1;
/// The minute has reached this match's end of half (`ends_at`).
pub const MINUTE_UP: u8 = 0x10;
/// Full time; no more play.
pub const OVER: u8 = 0x20;
/// The match goes to penalties.
pub const PENS: u8 = 0x40;
/// The match goes to (or is in) extra time.
pub const EXTRA: u8 = 0x80;

/// The record's kind at +0x20: this fixture must be won and can go to
/// extra time (`FUN_00414e2e`, `FUN_006f3343` test 0x80000; a
/// tournament's game carries it, `FUN_00625974`).
pub const MAY_EXTRA: u32 = 0x8_0000;
/// Two legs home and away; the tie is decided over both.
pub const TWO_LEGS: u32 = 0x8000_0000;

/// What the minute's strength is taken of, per the side's stance byte at
/// +0x8e/+0x282 (`DAT_008a6f90`) — also added to fatigue every minute, see
/// `minute_play`.
const MINUTE_PCT: [i32; 8] = [110, 107, 105, 103, 100, 95, 90, 105];
/// The side's tactic byte at +0x8c/+0x280 into the tilt of the rated
/// strengths (`DAT_008a6f58`): the share of strength 5 that comes forward,
/// and its mirror (`DAT_008a6f74`) on strength 2. A flat 0 sits at index 3.
const TILT_ON: [i32; 7] = [22, 14, 8, 0, -21, -36, -60];
const TILT_BACK: [i32; 7] = [-60, -36, -21, 0, 8, 14, 22];
/// The side's mental byte at +0x7a/+0x26e, a percent on attack and on
/// rated strength 5 (`DAT_008a6ee8`).
const MENTAL: [i32; 5] = [0, 2, 1, -2, -3];
/// The style bit at +0x8a/+0x27e whose minute window lifts attack and
/// support by a fifth (`FUN_006f9788`); its name stays tentative until the
/// screen that sets it is ported.
const PRESS_BIT: u16 = 0x10;
/// The good word's (record 0x1c4) bit worth a hundred to the big chance's
/// taker (`FUN_005ded54`); its meaning waits with the screen that hands
/// out abilities.
const BIG_WORD: u16 = 0x10;
/// The free-kick ability (`duties::FREE_KICKS`) worth the same to the set
/// piece's taker (`FUN_005def60`).
const FREE_KICKS: u16 = 0x20;
/// The words' bit of holding the line, read off the shootout keeper
/// (`FUN_005ddcc5`): a keeper whose bad word marks it lets in fifteen
/// more from the spot, whose good word fifteen less; its name waits with
/// the screen that hands out abilities, as `BIG_WORD`'s does.
const KEEPER_GIFT: u16 = 1;
/// The own-goal danger by position kind (`DAT_008acc6c`, the .data table
/// read from the exe, a short every four bytes): the unclassified at
/// nought, the keeper at two, the backs most at risk, the forwards least
/// (`FUN_0077e3e8`).
const OWN_GOAL_W: [i32; 11] = [0, 2, 5, 5, 4, 4, 2, 2, 3, 1, 1];
/// The record's ledger slots per side — the eighteen men it enters, eleven
/// on the pitch and seven at the reserve's place.
const LEDGER_SLOTS: usize = 0x12;
/// The ledger bits `book_event` (`FUN_0065847f`) keeps per entered man: a
/// shot (`FUN_00740996`) and an own goal (`FUN_00740d68`). The bench's
/// notes (`FUN_0065d044`, [`bench_notes`]) add bit 8 for a man they
/// noted; bits 0 and 1 its `FUN_00658583` reads as "entered, no shot
/// taken" have no writer found in the corpus.
const LEDGER_SHOT: u8 = 2;
/// The men's tallies the duel's blocks lift ([`Side::tallies`]): the
/// ball's touches (`FUN_006583b0`), the shots (`FUN_006583f5`), the
/// duels won and lost (`FUN_00658326`, `FUN_0065836b`) and the fouls
/// (`FUN_0065843a`).
pub const TALLIES: usize = 5;
pub const TOUCHES: usize = 0;
pub const SHOTS: usize = 1;
pub const DUELS_WON: usize = 2;
pub const DUELS_LOST: usize = 3;
pub const FOULS_MADE: usize = 4;
const LEDGER_OWN: u8 = 4;
/// A man's grade byte ([`Side::grades`]): its low six bits the grade in
/// tenths, held to a one (10) and a six (60) by every shift
/// (`FUN_00657e01`), entered at three and a half (`FUN_00658cfb`); its
/// top two the marks a graded man carries — 0x80 that he stood past
/// twenty minutes (`FUN_006f529d`).
const GRADE_BITS: u8 = 0x3f;
const GRADE_HELD: (i16, i16) = (10, 60);
const GRADE_ENTERED: u8 = 0x23;
const GRADE_MARKS: u8 = 0xc0;
const GRADE_STOOD: u8 = 0x80;
/// The mark of a grade closed as its man went off (`FUN_00658a38`).
const GRADE_CLOSED: u8 = 0x40;
/// The minutes a man stands past the minute he came on (+0x1d2) before
/// the formation's throw marks him graded.
const GRADE_AFTER: i16 = 0x14;
/// What the formation's throw of 75 takes off a man's grade
/// (`FUN_006f529d`'s switch): 0 to 5 one better, one worse, two better,
/// two worse, three better, three worse; any other throw leaves it.
const FORM_SHIFTS: [i16; 6] = [1, -1, 2, -2, 3, -3];
/// A marked match's grade in the graded pass (`FUN_006f7f6f` with
/// +0x474 set): the grade byte's tenths over five, the half steps 2 to
/// 12.
const MARKED_STEP: u8 = 5;
const MARKED_HELD: (u8, u8) = (2, 12);
/// The post-match wear multipliers (`DAT_008a6f4c`, peeked from the .bss
/// table block beside `MENTAL`), indexed by the side's pressure band.
const WEAR_MULT: [i32; 5] = [8, 9, 10, 11, 12];
/// What a played match writes per minute band, held times ten and scaled
/// by the multiplier over ten (`DAT_008a6efc`): the condition, then the
/// three freshness values — a full match lifts the man's condition a
/// little and drains his freshness well below it, the shorter bands lift
/// and drain less. `FUN_006f8b3f` takes the sibling
/// rows [`FRIENDLY_WEAR_ROWS`] when the record's short at +0x24 is not
/// nought, as the friendlies' and tournaments' walk (`FUN_006f3b7a`) has
/// it; the competitions' walks answer with these.
const WEAR_ROWS: [[i32; 4]; 5] = [
    [10, -30, -60, -25],
    [40, -90, -270, -135],
    [70, -162, -450, -225],
    [100, -225, -630, -315],
    [120, -340, -810, -405],
];
/// The rows a friendly or a tournament's game writes (`DAT_008a6f24`),
/// as [`WEAR_ROWS`]: the condition barely lifted, the freshness drained
/// about half as much.
const FRIENDLY_WEAR_ROWS: [[i32; 4]; 5] = [
    [0, -18, -36, -18],
    [20, -45, -135, -72],
    [40, -80, -225, -108],
    [50, -125, -315, -153],
    [60, -160, -670, -315],
];
/// A shootout's regulation round lists five takers a side
/// (`FUN_005ddea7`'s `FUN_005de669(club, list, 0, 5)` on each side).
const SHOOTOUT_TAKERS: usize = 5;
/// Its taker lists hold a slot per man on the pitch — eleven — the
/// sudden death adding one per round at the round's place wrapped round
/// the side's men (`Side::men`).
const SHOOTOUT_SLOTS: usize = 0xb;
/// Past twelve goals the sudden death stops rolling the dice — weighed
/// over the record's goals plus the side's shootout score, which counts
/// the shootout's own goals twice over, since its goals land in both
/// tallies; the original's own arithmetic, kept as it stands.
const SHOOTOUT_PAST: i32 = 0xc;

/// One side of a match: the record's side block at +0x5c (first side) or
/// +0x250 (second). The offsets in the comments are from the block's start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    /// +0x00,+0x02,+0x04,+0x06,+0x08: the five rated strengths, in tenths.
    /// The engine names them only by these offsets; strength 4 feeds attack
    /// and strength 3 support, and 1 and 5 trade under a tilted tactic.
    pub strengths: [i16; 5],
    /// +0x0a (+0x66/+0x25a): the standing a goal counts against the foe's,
    /// a sixth of the two apart added to the minute's mood (`FUN_007410ca`);
    /// the kick-off lays the club's will to win there, tenfold
    /// (`FUN_006f7b67`, [`kick_off_strengths`]).
    pub nerve: i16,
    /// +0x0c: the mood of the minute, `minute_play` sinks it when the side
    /// trails through the half.
    pub morale: i16,
    /// +0x0e..+0x16: recomputed every minute from strengths, morale,
    /// stance and tactic; the chances read these.
    pub rated: [i16; 5],
    /// +0x1c: what the stance's percentage is taken of — a hundred from
    /// the kick-off, less for a favourite taking the match lightly
    /// ([`kick_off_strengths`]).
    pub strength: i16,
    /// +0x1e: index into `MENTAL`.
    pub mental: i16,
    /// +0x2c: fatigue, the sum of the minutes' percentages.
    pub fatigue: i16,
    /// +0x2e: the side's style bits; bits 9+8 (0x300) and 7+9+8 (0x380)
    /// single out play against the foe's attack, `PRESS_BIT` opens a minute
    /// window.
    pub style: u16,
    /// +0x30: index into `TILT_ON`/`TILT_BACK`.
    pub tilt: u8,
    /// +0x32: index into `MINUTE_PCT`.
    pub stance: u8,
    /// +0x31 (record +0x8d/+0x281): the side's chance tier; its five cases
    /// trade class against chance in `chance_chooser`, and a byte past 4
    /// leaves the side no chance roll at all.
    pub tier: u8,
    /// +0x33 (+0x8f/+0x283): the side's class, a signed tally of the
    /// squad's carrying players the pre-match walk sums up; the tier's
    /// multiplier shrinks by it.
    pub aggr: i8,
    /// +0x34 (+0x90/+0x284): how often this side's trailing talk has run.
    pub talks: u8,
    /// +0x35 (+0x91/+0x285): the men standing on the side's pitch. The
    /// pre-match squad walk — its third loop, summing over the eleven
    /// formation slots — sets eleven, and the sending-off events take one
    /// away with the man's slot in the club's formation; those wait, so
    /// the count stands whole. The shootout wraps its sudden-death takers
    /// round it.
    pub men: u8,
    /// +0x39 (+0x95/+0x289): the count of the side's plain chances.
    pub chances: u8,
    /// +0x49 (+0xa5/+0x299): the own goals the side's men put in their
    /// own net (`FUN_006590c8`, `FUN_00659311` of the kind five).
    pub own_goals: u8,
    /// +0x47 (+0xa3/+0x297): the kind of the computer coach's talk at the
    /// break ([`half_talk`]), nought for none.
    pub break_talk: u8,
    /// +0x3d (+0x99/+0x28d): the straight reds whose kind came from the
    /// other table (`FUN_006748ea`, see `straight_red`), and side two's
    /// cards whose kind did (`FUN_00674794`, see `booking`).
    pub other_reds: u8,
    /// +0x3a (+0x96/+0x28a): the side's mean grade in tenths, as the
    /// graded pass leaves it ([`post_match_grades`], `FUN_006f86e1`).
    pub grade_mean: u8,
    /// Each straight red's man and the kind he was sent off for, the
    /// kind his ban is reckoned by (`FUN_00674e74` → `FUN_00674a06`,
    /// which the original runs on the live man at the sending-off and
    /// the settlement books here, [`crate::matches`]).
    pub red_kinds: [(u16, i16); LEDGER_SLOTS],
    /// +0x43 (+0x9f/+0x293): the side's bookings of the foul kinds 4 and
    /// 12, a first card lifting it (`FUN_0065a6b0`, `FUN_0065ab3a`).
    pub hard_fouls: u8,
    /// +0x4e (+0xaa/+0x29e): bit 0x10 stands once a man went off for a
    /// foul of the kinds 4 and 12.
    pub foul_marks: u16,
    /// +0x4c, +0x4d (+0xa8,+0xa9/+0x29c,+0x29d): the side's shots off the
    /// post and the bar, one for each duel block of the flags 0x10000
    /// and 0x20000 (`FUN_00658609`, `FUN_00658640`).
    pub posts: u8,
    pub bars: u8,
    /// +0xd4,+0xd6 (+0x130,+0x132/+0x324,+0x326): the side's first cards,
    /// both counters lifted together; a marked match ages the second out
    /// as it does the shots at goal ([`cool_down`]).
    pub cautions: [i16; 2],
    /// +0xd8 (+0x134/+0x328): bit 1 raised by the side's first card.
    pub caution_bits: u16,
    /// +0xda (+0x136/+0x32a): the side's corners, one for each the duel
    /// opens with its block (`FUN_0065879c`).
    pub corners: i16,
    /// +0xdc (+0x138/+0x32c): the side's sendings-off.
    pub reds: i16,
    /// +0xde (+0x13a/+0x32e): the side's straight reds, the chance
    /// frame's roll 699 (`straight_red`); the second card counts at +0xdc.
    pub straight_reds: i16,
    /// The side's cautioned men in order — the live player's +0x57 bit 8
    /// (record +0x25b) the booking raises at the moment; the replica
    /// keeps no live objects, so the names wait here.
    pub booked: [u16; LEDGER_SLOTS],
    /// The side's men sent off in order — the live +0x57 bit 0x10 (0x20
    /// for a straight red), and
    /// the man's place in the club's formation +0xa9a cleared; the
    /// eleven the events read (`pitch_eleven`) leaves these places
    /// empty.
    pub sent_off: [u16; LEDGER_SLOTS],
    /// The side's men a duel's injury took off in order — their places in
    /// the club's formation +0xa9a cleared (`FUN_0065c8b1`), which the
    /// eleven the events read (`pitch_eleven`) leaves empty too.
    pub injured: [u16; LEDGER_SLOTS],
    /// The side's men who came on in order — the live +0x57 bit 2 a
    /// substitution raises (`FUN_00414c0a`), which keeps a man from going
    /// off again ([`weakest_on_pitch`]).
    pub came_on: [u16; LEDGER_SLOTS],
    /// The live +0x57 bits, +0x58 minutes byte and +0x28 kind a man's
    /// coming on (`FUN_00414c0a`: 1|2, the minute and the kind he plays),
    /// going off (`FUN_00414b75`: 4 and the minutes he stood) and
    /// sending-off (0x10 or 0x20 and `FUN_00414b25`'s minutes) leave on
    /// him, one entry a man in the order of his first mark; the kick-off's
    /// eleven stand bit 1 by [`Side::started`]. The graded pass reads his
    /// minutes off them ([`stood_minutes`], `FUN_006f8dc7`).
    pub stood: [(u16, u8, u8, u8); LEDGER_SLOTS],
    /// +0x78.. (+0xd4/+0x2c8): the kind each kick-off place's man plays,
    /// his live +0x28 (`FUN_006f6fc7`, `FUN_00696cc5` under his spot).
    pub started_kinds: [u8; 11],
    /// The eleven the side kicked off with, as the walk found it in the
    /// record before any substitution moved the club's +0x148
    /// ([`kick_off_eleven`]).
    pub started: [u16; 11],
    /// +0x44 (+0xa0/+0x294): the men hurt off; +0x45 those of them a
    /// forward's place (kind 10) held.
    pub hurt: u8,
    pub forwards_hurt: u8,
    /// +0x50, +0x52 (+0xac,+0xae/+0x2a0,+0x2a2): the first man hurt off
    /// a place of the kind 9 whose good word holds 0x800, and of the
    /// kind 2.
    pub first_hurt: [u16; 2],
    /// +0xb6 (+0x112/+0x306): the formation's places a man was hurt off
    /// while the side's talks (+0x34) stood at its most (+0xb2), and in a
    /// marked match the places of the men sent off ([`mark_place_off`]).
    pub hurt_places: u16,
    /// The place whose man a marked match's keeper sent off put in goal
    /// ([`mark_place_off`]), his move into the club's formation waiting
    /// for the record to be written ([`stand_in`]); nought for none.
    pub stand_in: u8,
    /// +0xb2 (+0x10e/+0x302): how many talks the side has left.
    pub talk_max: i16,
    /// +0xb4 (+0x110/+0x304): the side's shooting strength, `shot_quality`.
    pub shot_pwr: i16,
    /// +0xf2 (+0x14e/+0x342): the side's attitude into the match; the
    /// distance of the two sides' attitudes sets `shot_quality`'s odds.
    pub attitude: i16,
    /// +0xf4 (+0x150/+0x344): whether the side's staff can answer a talk;
    /// the pre-match walk zeroes it when the club has no assistant.
    pub assistant: i16,
    /// +0x3b,+0x3c: the press's last and first minute, only read under
    /// `PRESS_BIT`.
    pub press_to: u8,
    pub press_from: u8,
    /// +0xf6 (record +0x152/+0x346): set while the press window is open.
    pub pressed: u16,
    /// +0xf8,+0xf9 (record +0x154/+0x155, side 1 +0x348/+0x349): the
    /// speech the club's team meeting chose, taken up by the side at the
    /// kick-off when it stands ([`crate::team_meeting::take_effect`]);
    /// the flag says one stands, the byte is the speech 1 to 54.
    pub meeting: bool,
    pub meeting_speech: i8,
    /// +0xfa (record +0x156/+0x34a): the side's entered men, short ids.
    /// The original copies these from its line-up (runtime +0x8e, the
    /// manager's or the co-trainer's eleven and bench, `line_up_row`);
    /// the walk enters the saved formation when the team record lists
    /// one and its own eleven otherwise (`fill_entries`), the reserve
    /// places nought with the stand-in.
    pub entries: [u16; LEDGER_SLOTS],
    /// +0x11e (record +0x17a/+0x36e): what each entered man counts for in
    /// the match, a hundredfold ([`enter_sides`]); the duel weighs its
    /// cells by them ([`Match::part_of`]).
    pub parts: [i16; LEDGER_SLOTS],
    /// +0x1c0 (record +0x21c/+0x410): one ledger byte per entered man,
    /// read together with `entries` by `book_event`, `own_goal_mark` and
    /// the halftime talk's dialog.
    pub ledger: [u8; LEDGER_SLOTS],
    /// +0x19c (record +0x1f8/+0x3ec): each entered man's condition as he
    /// was entered (`FUN_00457e00`), which the marked match's [`wear`]
    /// reads.
    pub conditions: [u8; LEDGER_SLOTS],
    /// +0x1d2 (record +0x22e/+0x422): the minute each entered man came on,
    /// nought for those who kicked off (`FUN_00658964`).
    pub came_at: [u8; LEDGER_SLOTS],
    /// The side's goal assisters in order — the men the original hands to
    /// `FUN_00740dc4`, which lifts their live player objects' two assist
    /// bytes +0x48 and +0x4b at the goal's moment. The replica keeps no
    /// live objects, so the ids wait in this list until
    /// `post_match_books` writes the records at the walk's end.
    pub assist_book: [u16; LEDGER_SLOTS],
    /// The side's men blamed for an own goal — `FUN_00740d68`'s man,
    /// whose live byte +0x47 takes the goal; the same men the ledger's
    /// own-goal bit marks.
    pub own_book: [u16; LEDGER_SLOTS],
    /// The side's takers of big chances and set pieces in order — every
    /// shot book (`FUN_00740996`, `FUN_00740a07`) the original follows
    /// with `FUN_00740a66`, which lifts the taker's live byte +0x52 at
    /// the chance's moment, the save's chances counter at +0x251; the
    /// replica waits these names for `post_match_books` as well.
    pub chance_book: [u16; LEDGER_SLOTS],
    /// The side's takers whose big chances went wide — the original's
    /// miss branch calls `FUN_00740f33` on the taker, lifting his byte
    /// +0x4c, the record's first penalties byte at +0x24b (the season
    /// screen reads the pair at +0x24b/+0x24c as "scored of taken");
    /// the replica waits these names for `post_match_books` as well —
    /// a second lift on top of the shot book below, so the wide
    /// penalty's taken byte stands moved twice.
    pub penalty_book: [u16; LEDGER_SLOTS],
    /// The side's shot takers in order, each with the shot's name:
    /// true the big chance's penalty, false the set piece's free kick.
    /// The original's shot books themselves lift counters:
    /// `FUN_00740996` at the big chance's open, before the outcome's
    /// roll, lifts the taker's taken penalty byte at live +0x4c — the
    /// record's first byte of the pair at +0x24b — and the attacking
    /// club's counter at live +0xdea; `FUN_00740a07` at the set
    /// piece's open his free-kick byte at live +0x4e, the record's
    /// +0x24d, and the club's +0xdec. The replica keeps no live man
    /// or club at that moment, so the pairs wait here for
    /// `post_match_books`; the big chance's ledger mark, the same
    /// book's `FUN_0065847f`, stands booked already.
    pub shot_book: [(u16, bool); LEDGER_SLOTS],
    /// The side's named scorers in order, each with his shot's kind as
    /// `FUN_00740aad`'s first place names it: 0 the big chance's penalty,
    /// 1 the set piece, 2 a headed goal, 3 a struck one, and -1 the
    /// quality-one shot that went wide or saved yet still named its man.
    /// The original lifts the man's goal bytes, kinds and marks at the
    /// moment; the replica keeps no live objects, so the pairs wait here
    /// for `post_match_books`.
    pub goal_book: [(u16, i16); LEDGER_SLOTS],
    /// The foe keepers of this side's big chances in order, each with
    /// the shot's outcome: true saved, false conceded. The original
    /// reads the defending club's line-up block — its first short, the
    /// keeper — and lifts his live saved byte +0x50 in the miss branch
    /// (`FUN_00741038`) or his conceded byte +0x51 in the goal branch
    /// (`FUN_00740fb6`); the replica keeps no live objects, so the
    /// pairs wait here for `post_match_books`.
    pub keeper_book: [(u16, bool); LEDGER_SLOTS],
    /// +0x40 (+0x9c/+0x290): the places of the side's eleven the foe's
    /// markers mark ([`marked_places`], `FUN_006f794a` at the kick-off).
    pub marked: u16,
    /// The marking pairs of this side's club (+0xabe/+0xad2, a bit by
    /// pair) the match cleared ([`marked_places`]'s `FUN_00698404`): the
    /// original clears them in its live club object, so the later
    /// reckonings and the duel's markers skip them; the grades clear
    /// every pair after the match ([`post_match_grades`]).
    pub unpaired: u16,
    /// The club object's formation at +0xa9a as the shot event's picks
    /// weigh it ([`Shooter`], laid at the kick-off).
    pub shooters: [Shooter; 11],
    /// +0x20..+0x2a: the six line shorts the scorer pick's factors read
    /// (`FUN_0077e590`): the defensive and the attacking midfield's parts
    /// on the three wings, pairwise (`FUN_006a1bcf`).
    pub lines: [i16; 6],
    /// +0xc6..+0xcc (+0x122../+0x316..): the side's strength on the day —
    /// the five strengths' sum, the club's +0xdf2 —, its attack, its
    /// midfield and its defence, each a tenth of the strengths it sums
    /// (`FUN_006f6fc7`).
    pub day: [i16; 4],
    /// +0xc0, +0xc2 (+0x11c../+0x310..): the freshness and the condition
    /// of the club's eleven and bench at the kick-off, each averaged
    /// ([`lay_fitness`]); +0xc4 a human trainer's board confidence, -1
    /// for a computer's.
    pub fitness: [i16; 2],
    pub confidence: i16,
    /// +0xd0 (+0x12c/+0x320): the side's shots at goal, one for each
    /// duel block of the second flags' 0x200 (`FUN_00658677` with its
    /// third parameter two, which leaves +0xce and +0xcf be), and +0xd2's
    /// bit 1 it raises. A marked match's minutes let each such bit age
    /// out ten minutes on ([`cool_down`]), so the count is the last ten
    /// minutes' at most.
    pub goal_shots: i16,
    pub goal_shot_bits: u16,
    /// +0x154, +0x166, +0x178, +0x18a, +0x1ae (+0x1b0../+0x3a4..): one
    /// byte per entered man for each of [`TALLIES`], beside `entries` as
    /// the ledger is — the duel's blocks lift them (`FUN_00657eaf`).
    pub tallies: [[u8; LEDGER_SLOTS]; TALLIES],
    /// +0x142 (+0x19e/+0x392): one grade byte per entered man, beside
    /// `entries` ([`GRADE_BITS`], [`GRADE_MARKS`]): entered at 0x23
    /// ([`enter_sides`]), shifted by the open play's formation throws
    /// ([`formation_throws`]) and by the duel's blocks ([`shift_grades`]),
    /// read by a marked match's graded pass ([`marked_grade`]). The byte
    /// at +0x1d2 beside it, the minute the man came on (`came_at`), stands
    /// nought for the eleven.
    pub grades: [u8; LEDGER_SLOTS],
    /// +0x1ee (+0x24a/+0x43e): the man of the other side the human
    /// manager bribed (his +0x1b2, with +0x1a8's bit 4), laid by the
    /// walk's sixth loop on a marked match.
    pub bribed: u16,
    /// +0x1f0 (+0x24c/+0x440): the places of the eleven whose surname an
    /// earlier man of the side carries (`FUN_0070c334`), so the live
    /// display names them in full.
    pub twin_names: u16,
    /// +0x1f2 (+0x24e/+0x442): the men promised a regular place who may
    /// play and stand outside the eleven (`FUN_006f6e86`).
    pub idle_regulars: i16,
}

/// The goals a match's log keeps, more than any match scores.
pub const GOAL_LOG: usize = 32;

/// A goal of a human club's report, ten bytes from its +0x49c
/// (`FUN_006fc478`): the scorer (+0), the man who laid it on (+2), the
/// side (+4, 1 the first), both sides' goals after it (+5, +6), the
/// clock's minute (+7) and the kind (+8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalRow {
    pub scorer: u16,
    pub assist: u16,
    pub first: bool,
    pub score: [u8; 2],
    pub minute: u8,
    /// 0 the big chance's penalty, 1 the set piece, 2 headed, 3 struck;
    /// `FUN_006fc478` writes 5 for every kind below nought, an own goal's
    /// and a shot whose draw named none.
    pub kind: u8,
}

/// The events a human club's report lists, `FUN_006fc51f` and its
/// siblings stopping at ten.
pub const EVENTS: usize = 10;

/// An event of a human club's report: its kind (+0), the clock's minute
/// (+1), the man (+2) and a short of the kind's own (+4). Kind 4 is a man
/// hurt off (`FUN_006fcd28` → `FUN_006fc67e`), its short his injury's
/// kind as his live object's +0x2e holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Event {
    pub kind: u8,
    pub minute: u8,
    pub man: u16,
    pub value: i16,
}

/// The event's kind for a man hurt off.
const EVENT_HURT: u8 = 4;

/// A match as the original keeps it: the 0x498-byte record, one of the
/// day's row. Offsets are from the record's start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Match {
    /// +0x00,+0x02 and +0x04,+0x06: the two sides' pair of ids;
    /// `FUN_00677428` reads them to tell national sides from clubs.
    pub ids: [u16; 4],
    /// +0x0e,+0x10: the goals so far.
    pub goals: [i16; 2],
    /// +0x08,+0x09: the first leg's goals — +0x09 counts with +0x0e, +0x08
    /// with +0x10.
    pub leg: [u8; 2],
    /// +0x12,+0x13: the score at half time, which the break copies from
    /// the goals (`FUN_0064987a`) and the settlement reads as the half's.
    pub half: [u8; 2],
    /// Each goal the walk's minutes scored: its minute and side, 1 the
    /// first and 2 the second, in the order they fell; the rest nought.
    /// The match screen replays them (it reads the engine's record as the
    /// minutes pass, `CSpielBildschirm`); the penalties' kicks log none.
    pub goal_log: [(u8, u8); GOAL_LOG],
    /// The goals as a human club's report lists them (`FUN_006fc9dc` behind
    /// each goal write), in the order they fell, and how many stand there.
    pub goal_rows: [GoalRow; GOAL_LOG],
    pub goal_rows_len: u8,
    /// +0x248, +0x43c: the clock's minute of each side's last named
    /// scorer in a league or relegation game outside the day's own list
    /// (`FUN_00740aad` → `FUN_00740959`), the quality-one shot that only
    /// named its man among them; nought for none.
    pub scored_at: [i16; 2],
    /// The match's events as a human club's report lists them, six bytes
    /// each from its +0x5c8, their count at +0x49a.
    pub events: [Event; EVENTS],
    pub events_len: u8,
    /// Both sides' way of playing (their +0x30) as each half kicks off,
    /// which the match screen's pages show (`FUN_006fa448` copying the
    /// record's +0x8c and +0x280 to the live block's +0x26 and +0x28).
    pub tilts: [[u8; 2]; 2],
    /// +0x14..+0x1b: the score at the clock's marks — 90, 10, 75, 85 —
    /// each kept in two bytes, one per side.
    pub score90: [u8; 2],
    pub score10: [u8; 2],
    pub score75: [u8; 2],
    pub score85: [u8; 2],
    /// +0x1c: the half's score packed, first side in the high nibble.
    pub half_score: i8,
    /// +0x1d: the flags above.
    pub flags: u8,
    /// +0x20: the kind bits above.
    pub kind: u32,
    /// +0x28,+0x2a: the ground's nation byte and owning id; the chance
    /// frame gives the first side's attack an eighth more when they match
    /// its own pair (`FUN_006782e4`), or its nation byte alone when the
    /// side's second id sits at 200.
    pub home_nation: u8,
    pub home_id: u16,
    /// The two sides, +0x5c and +0x250.
    pub sides: [Side; 2],
    /// +0x240,+0x434: what the last minute's booking left for the frame to
    /// pass on (`FUN_00413115`); both cleared after.
    pub cards: [u16; 2],
    /// +0x444: what side one leads by — at the kick-off twice its
    /// eleven's lead in condition, within 45 (`FUN_006f6c35`); its sign
    /// decides which side's mood sinks as the minutes of a lost half run
    /// on.
    pub advantage: i16,
    /// +0x446: a percent on the leading side's attack and hold, see
    /// `minute_play` — the crowd's lean the walk's third loop leaves
    /// ([`crowd_lean`]), below nought for the home side.
    pub form: i16,
    /// +0x448: the minute this match's half ends at; the walk's threshold,
    /// floored at 45, 90 and 120 by the half.
    pub ends_at: i16,
    /// +0x450: the chance slot the minute's chooser draws its step out of
    /// (`chance_chooser`); the pre-match walk leaves a plain fixture at 5.
    pub chance_slot: u8,
    /// +0x451: byte 6 down by two places selects the added time's draw.
    pub added_draw: u8,
    /// +0x44e: the referee the pre-match walk found a marked match
    /// (`FUN_006cdbb9`, `FUN_004244da`), nought for a plain fixture.
    pub referee_id: i16,
    /// +0x458: the referee record's byte +7, widened; the pre-match walk
    /// finds a referee only for a marked match and leaves a plain fixture
    /// at 0xffff.
    pub referee: i16,
    /// +0x454: the referee record's long at 0x10 (`FUN_0063161e`); its low
    /// two bits lean the national chooser's step five to the first side
    /// (1) or the second (2). A plain fixture carries nought.
    pub referee_lean: u32,
    /// +0x45a: the bookings both sides took in the match (`FUN_0065a6b0`).
    pub bookings: i16,
    /// +0x462/+0x463: each side's injury window in open play, the rolls
    /// 9000 to 9000 and this ([`injury_windows`], laid by the pre-match
    /// walk `FUN_006ef296`).
    pub injury_window: [u8; 2],
    /// +0x466: the match's weather, which the kick-off asks of the day
    /// (`FUN_006f6fc7`'s `FUN_00783b2a(0xe, 0)`, [`crate::presale::weather`]).
    pub weather: u8,
    /// +0x468: this match's place in the day's row, set by the pre-match
    /// walk.
    pub index: u16,
    /// +0x474: the humans' marker ([`human_marks`]) — a side standing in
    /// the humans' saved lists, the human's own club or a human's national
    /// team, raises bit 1 or 2 (`FUN_00677428`), its entry's +4 short bit
    /// 4 or 8 (`FUN_0067764c`); the entries' +6 shorts sit in the upper
    /// bytes (`FUN_00677574`, read three bits each), and the walk's sixth
    /// loop numbers the day's marked matches from bit 4 up (the live
    /// display's slot, [`ready_row`]). A plain fixture stays at nought; a
    /// marked one walks its minutes only on a watched day.
    pub nat_bits: u16,
    /// The stations the human sides' reports name (their +0x60f), drawn
    /// in the walk's sixth loop for a marked match
    /// ([`crate::report::stations`]); none for a plain fixture.
    pub stations: Option<[u8; 2]>,
    /// +0x478: the perimeter boards' sponsors the stadium shows
    /// (`FUN_006fa813`, [`boards`]), two rows of seven, each closed by
    /// 999; a plain fixture's stay nought.
    pub boards: [i16; BOARDS],
    /// +0x244,+0x438: the bonus each side plays for, the club's +0xb0,
    /// which the pre-match walk lays only after the kick-off strengths
    /// (its sixth loop); the row is cleared before (`FUN_0062a325`), so
    /// the kick-off reads nought here.
    pub bonus: [i32; 2],
    /// +0x460: the match the day's listing marked for the doping control
    /// (`FUN_00690a9e`'s throw of a league's pairs).
    pub doping: bool,
    /// The men the control picked on each side before the match
    /// (`FUN_005dad80`, which marks the live man's +0x57 bit 0x40, the
    /// replica the record's), kept for the settlement's test, none 0.
    pub picked: [[u16; 2]; 2],
    /// The crowd the walk's third loop reckons for a league fixture
    /// (`FUN_0078b26c`'s locals, before the stadium takes them): the home
    /// fans and the visitors.
    pub fans: [i32; 2],
    /// +0x26: the stage a European tie's listing lays (`FUN_00420e8d`'s
    /// fourth argument): 0 the qualifiers, 1 and 2 the Champions League's
    /// group stages, the UEFA cup's rounds by its table, 5 and 6 the
    /// quarter- and semi-finals, 7 a final. Its crowd reads it.
    pub stage: i16,
    /// +0x38: the gate the walk's crowd books for a European tie
    /// (`FUN_0078d3e0`), which the matchday's end adds to the home club's
    /// European gates (`FUN_00421d45`), or for a league fixture, which
    /// the walk books to the home club's league takings itself.
    pub gate: i32,
    /// +0x34, +0x3c and +0x54: a league fixture's crowd in the ground, its
    /// gate as if every place paid, and the visitors the ground took
    /// (`FUN_0078d3e0`), which the matchday's end books (`FUN_007108d3`).
    pub crowd: i32,
    pub gross: i32,
    pub visitors: i32,
    /// +0x40..+0x4c and +0x50: the crowd each of the ground's four
    /// stands took, and the home fans among it.
    pub stands: [i32; 4],
    pub home_crowd: i32,
    /// +0x24: a game of the day's own list — a friendly (`FUN_00625310`
    /// lays 1) or a tournament's (`FUN_00625974` lays 2). The plain pass then wears its men by
    /// the friendly rows ([`FRIENDLY_WEAR_ROWS`]), no graded pass follows
    /// and the scorers' books stand off ([`post_match_books`]).
    pub exhibition: bool,
    /// +0x140, +0x334: the TV money each side's club took for the game,
    /// and the share the TV took, which the human clubs' reports keep
    /// (+0x60e) — both laid by the walk ([`tv_money`]).
    pub tv: [i32; 2],
    pub tv_share: u8,
    /// The match's best man, the close's throw among both sides' best
    /// grades (`FUN_006f8f44`), which `FUN_006fce12` keeps at a human
    /// club's report's +0x610; nought for none.
    pub best_man: u16,
}

impl Match {
    /// A league or relegation game outside the day's own list, whose
    /// goals keep their minutes (`FUN_00740aad`'s gate).
    fn keeps_minutes(&self) -> bool {
        let kind = self.kind & 0x7f00_0000;
        (kind == 0 || kind == RELEGATION_KIND) && !self.exhibition
    }

    /// +0x45e: a league game's matchday, the kind's low six bits, -1 for
    /// a cup, a relegation or a European game or one of the day's own
    /// list (`FUN_006f6fc7`).
    fn matchday(&self) -> i16 {
        if self.kind & 0x7f00_0000 == 0 && !self.exhibition { (self.kind & 0x3f) as i16 } else { -1 }
    }

    /// An entered man's part in the match (`FUN_006587d9`): the first
    /// side's places first, nought for a man not entered.
    pub(crate) fn part_of(&self, id: u16) -> i16 {
        self.sides
            .iter()
            .find_map(|side| side.entries.iter().position(|&e| e as i16 == id as i16).map(|slot| side.parts[slot]))
            .unwrap_or(0)
    }

    /// The match's 0x498-byte record as the day's row holds it once the
    /// walk has ended (`DAT_01baf714` + 0x498 a match), which
    /// `FUN_00550f29` copies over the human sides' reports: every field
    /// the replica keeps at its offset, and the goals the walk's end
    /// copies (`FUN_006f0efd`) — a single game's or a first leg's to
    /// +0x08/+0x09, a second leg's to +0x0a/+0x0b the other way round.
    pub fn record(&self) -> Vec<u8> {
        let mut r = vec![0u8; RECORD];
        let put = |r: &mut [u8], at: usize, bytes: &[u8]| r[at..at + bytes.len()].copy_from_slice(bytes);
        for (k, id) in self.ids.iter().enumerate() {
            put(&mut r, k * 2, &id.to_le_bytes());
        }
        // +0x01 and +0x05 hold the sides' leagues the listing lays
        // (`FUN_0063e2df`), which the walk's row leaves nought.
        r[1] = 0;
        r[5] = 0;
        let [h, a] = self.goals.map(|g| g as u8);
        if self.kind & TWO_LEGS == 0 {
            (r[8], r[9]) = (h, a);
        } else {
            (r[8], r[9]) = (self.leg[0], self.leg[1]);
            (r[0xa], r[0xb]) = (a, h);
        }
        put(&mut r, 0xe, &self.goals[0].to_le_bytes());
        put(&mut r, 0x10, &self.goals[1].to_le_bytes());
        put(&mut r, 0x12, &self.half);
        put(&mut r, 0x14, &self.score90);
        put(&mut r, 0x16, &self.score10);
        put(&mut r, 0x18, &self.score75);
        put(&mut r, 0x1a, &self.score85);
        r[0x1c] = self.half_score as u8;
        r[0x1d] = self.flags;
        put(&mut r, 0x20, &self.kind.to_le_bytes());
        put(&mut r, 0x24, &u16::from(self.exhibition).to_le_bytes());
        put(&mut r, 0x26, &self.stage.to_le_bytes());
        put(&mut r, 0x28, &u16::from(self.home_nation).to_le_bytes());
        put(&mut r, 0x2a, &self.home_id.to_le_bytes());
        put(&mut r, 0x34, &self.crowd.to_le_bytes());
        put(&mut r, 0x38, &self.gate.to_le_bytes());
        put(&mut r, 0x3c, &self.gross.to_le_bytes());
        for (k, v) in self.stands.iter().enumerate() {
            put(&mut r, 0x40 + k * 4, &v.to_le_bytes());
        }
        put(&mut r, 0x50, &self.home_crowd.to_le_bytes());
        put(&mut r, 0x54, &self.visitors.to_le_bytes());
        for (which, s) in self.sides.iter().enumerate() {
            let b = SIDE_AT + which * SIDE_SIZE;
            for (k, v) in s.strengths.iter().enumerate() {
                put(&mut r, b + k * 2, &v.to_le_bytes());
            }
            put(&mut r, b + 0xa, &s.nerve.to_le_bytes());
            put(&mut r, b + 0xc, &s.morale.to_le_bytes());
            for (k, v) in s.rated.iter().enumerate() {
                put(&mut r, b + 0xe + k * 2, &v.to_le_bytes());
            }
            put(&mut r, b + 0x1c, &s.strength.to_le_bytes());
            put(&mut r, b + 0x1e, &s.mental.to_le_bytes());
            for (k, v) in s.lines.iter().enumerate() {
                put(&mut r, b + 0x20 + k * 2, &v.to_le_bytes());
            }
            put(&mut r, b + 0x2c, &s.fatigue.to_le_bytes());
            put(&mut r, b + 0x2e, &s.style.to_le_bytes());
            r[b + 0x30] = s.tilt;
            r[b + 0x31] = s.tier;
            r[b + 0x32] = s.stance;
            r[b + 0x33] = s.aggr as u8;
            r[b + 0x34] = s.talks;
            r[b + 0x35] = s.men;
            r[b + 0x39] = s.chances;
            r[b + 0x3a] = s.grade_mean;
            r[b + 0x3b] = s.press_to;
            r[b + 0x3c] = s.press_from;
            r[b + 0x3d] = s.other_reds;
            put(&mut r, b + 0x40, &s.marked.to_le_bytes());
            r[b + 0x43] = s.hard_fouls;
            r[b + 0x44] = s.hurt;
            r[b + 0x45] = s.forwards_hurt;
            r[b + 0x47] = s.break_talk;
            r[b + 0x49] = s.own_goals;
            r[b + 0x4c] = s.posts;
            r[b + 0x4d] = s.bars;
            put(&mut r, b + 0x4e, &s.foul_marks.to_le_bytes());
            put(&mut r, b + 0x50, &s.first_hurt[0].to_le_bytes());
            put(&mut r, b + 0x52, &s.first_hurt[1].to_le_bytes());
            for k in 0..11 {
                put(&mut r, b + 0x54 + k * 2, &s.started[k].to_le_bytes());
                put(&mut r, b + 0x78 + k * 2, &u16::from(s.started_kinds[k]).to_le_bytes());
            }
            for k in 11..LEDGER_SLOTS {
                put(&mut r, b + 0x54 + k * 2, &s.entries[k].to_le_bytes());
            }
            // +0x8e: the men who played, the eleven and then those who
            // came on.
            let played = s.started.iter().chain(s.came_on.iter().filter(|&&id| id != 0));
            for (k, id) in played.take(LEDGER_SLOTS).enumerate() {
                put(&mut r, b + 0x8e + k * 2, &id.to_le_bytes());
            }
            put(&mut r, b + 0xb2, &s.talk_max.to_le_bytes());
            put(&mut r, b + 0xb4, &s.shot_pwr.to_le_bytes());
            put(&mut r, b + 0xb6, &s.hurt_places.to_le_bytes());
            put(&mut r, b + 0xc0, &s.fitness[0].to_le_bytes());
            put(&mut r, b + 0xc2, &s.fitness[1].to_le_bytes());
            put(&mut r, b + 0xc4, &s.confidence.to_le_bytes());
            for (k, v) in s.day.iter().enumerate() {
                put(&mut r, b + 0xc6 + k * 2, &v.to_le_bytes());
            }
            put(&mut r, b + 0xd0, &s.goal_shots.to_le_bytes());
            put(&mut r, b + 0xd2, &s.goal_shot_bits.to_le_bytes());
            put(&mut r, b + 0xd4, &s.cautions[0].to_le_bytes());
            put(&mut r, b + 0xd6, &s.cautions[1].to_le_bytes());
            put(&mut r, b + 0xd8, &s.caution_bits.to_le_bytes());
            put(&mut r, b + 0xda, &s.corners.to_le_bytes());
            put(&mut r, b + 0xdc, &s.reds.to_le_bytes());
            put(&mut r, b + 0xde, &s.straight_reds.to_le_bytes());
            put(&mut r, b + 0xe4, &self.tv[which].to_le_bytes());
            put(&mut r, b + 0xf2, &s.attitude.to_le_bytes());
            put(&mut r, b + 0xf4, &s.assistant.to_le_bytes());
            put(&mut r, b + 0xf6, &s.pressed.to_le_bytes());
            r[b + 0xf8] = u8::from(s.meeting);
            r[b + 0xf9] = s.meeting_speech as u8;
            for k in 0..LEDGER_SLOTS {
                put(&mut r, b + 0xfa + k * 2, &s.entries[k].to_le_bytes());
                put(&mut r, b + 0x11e + k * 2, &s.parts[k].to_le_bytes());
            }
            put(&mut r, b + 0x142, &s.grades);
            for (k, at) in [0x154, 0x166, 0x178, 0x18a, 0x1ae].into_iter().enumerate() {
                put(&mut r, b + at, &s.tallies[k]);
            }
            put(&mut r, b + 0x19c, &s.conditions);
            put(&mut r, b + 0x1c0, &s.ledger);
            put(&mut r, b + 0x1d2, &s.came_at);
            put(&mut r, b + 0x1e4, &self.cards[which].to_le_bytes());
            put(&mut r, b + 0x1e8, &self.bonus[which].to_le_bytes());
            put(&mut r, b + 0x1ec, &self.scored_at[which].to_le_bytes());
            put(&mut r, b + 0x1ee, &s.bribed.to_le_bytes());
            put(&mut r, b + 0x1f0, &s.twin_names.to_le_bytes());
            put(&mut r, b + 0x1f2, &s.idle_regulars.to_le_bytes());
        }
        put(&mut r, 0x444, &self.advantage.to_le_bytes());
        put(&mut r, 0x446, &self.form.to_le_bytes());
        put(&mut r, 0x448, &self.ends_at.to_le_bytes());
        put(&mut r, 0x44e, &self.referee_id.to_le_bytes());
        r[0x450] = self.chance_slot;
        r[0x451] = self.added_draw;
        put(&mut r, 0x454, &self.referee_lean.to_le_bytes());
        put(&mut r, 0x458, &self.referee.to_le_bytes());
        put(&mut r, 0x45a, &self.bookings.to_le_bytes());
        // The kick-off (`FUN_006f6fc7`) names a league game's matchday,
        // which the graded pass's strips index by; -1 for any other.
        put(&mut r, 0x45e, &self.matchday().to_le_bytes());
        put(&mut r, 0x460, &u16::from(self.doping).to_le_bytes());
        put(&mut r, 0x462, &self.injury_window);
        r[0x466] = self.weather;
        put(&mut r, 0x468, &self.index.to_le_bytes());
        put(&mut r, 0x474, &self.nat_bits.to_le_bytes());
        for (k, v) in self.boards.iter().enumerate() {
            put(&mut r, 0x478 + k * 2, &v.to_le_bytes());
        }
        r
    }
}

/// A match's record in the day's row.
pub const RECORD: usize = 0x498;
/// The sides' blocks within the record: the first at +0x5c, the second
/// this far behind it.
const SIDE_AT: usize = 0x5c;
const SIDE_SIZE: usize = 0x1f4;

/// The day's clock, `DAT_01bad044` and its state globals: minute (+0xe),
/// extra-time state (+0x10: none, extra time, penalties) and second-half
/// flag (+0x12); and whether the day's chances are told in the live text
/// (`DAT_00b5d19c` at 0x1b, [`crate::live::told`]) or handed to the
/// boxes (at 0x22, [`crate::live::boxed`]).
#[derive(Clone, Copy, Default, PartialEq)]
struct Clock {
    minute: i16,
    extra: i16,
    half2: u16,
    live_text: bool,
    boxed: bool,
}

/// Play the day's matches minute by minute, as `FUN_006f352e` does: both
/// halves, added time, extra time and penalties when the tie needs them.
/// `live` is the original's third parameter to `FUN_006f352e`: a watched
/// day's walk, in which a marked match (`Match::nat_bits`, the human's
/// own) plays its minutes too; the league day passes it as
/// `FUN_006f38b0` does but for mode 0x21 of dialog 0x74, whose finisher
/// for the marked matches (`FUN_006f389a`) waits. Mode 0x1a walks the
/// row through [`walk_minutes`] and [`close_one`] instead, the marked
/// matches after it ([`crate::live::simulated`]).
///
/// All the day's matches walk together, one minute at a time, and the
/// added time is drawn for every match of the row — the original draws
/// from the one generator, so the order of these draws is part of the
/// port. `records` is the save's, so the set pieces and big chances can
/// find their takers among the sides' men and the penalty minute can
/// stand its kicks on them; without it those events come to nothing and
/// neither the pickers nor the kicks draw a number. With them the walk
/// also enters both sides' men in the record's slots before its first
/// minute, so the events' books find their places.
/// The records stand mutable for the wear pass the day loop runs over
/// each match of the row once the minutes have walked
/// (`FUN_006f8f44` with the fifth parameter nought), the competitive
/// ones each its result on both clubs first ([`crate::club_moves::result`],
/// `FUN_00714236`) and its graded pass; the clubs' ledgers in that loop
/// (`FUN_00744d02`) wait with the club objects. `lessons`, the individual training's tables,
/// lets the goals, assists and saved penalties teach the human clubs'
/// men their abilities as well ([`post_match_lessons`]).
pub fn play_matches(
    matches: &mut [Match],
    live: bool,
    mut records: Option<&mut Records>,
    lessons: Option<&IndividualTables>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    let walk = walk_minutes(matches, live, records.as_deref_mut(), data, random);
    if let Some(records) = records {
        for m in matches.iter_mut() {
            close_one(m, live, walk.minute, records, lessons, data, random);
        }
        walk.stand_back(records);
    }
}

/// A walk's minutes over, its close still to come: the clock's last
/// minute, and each side's formation as the walk found it.
pub(crate) struct Walk {
    pub(crate) minute: i16,
    restore: Vec<((u16, u16), ([u16; 11], [u16; 7], [[i16; 2]; 11]))>,
}

impl Walk {
    /// Stands the record's formations back as the walk found them, once
    /// the close has read them.
    pub(crate) fn stand_back(self, records: &mut Records) {
        for ((country, number), (lineup, bench, spots)) in self.restore {
            if let Some(team) = records.team_mut(country, number) {
                team.set_lineup(lineup);
                team.set_bench(bench);
                team.set_spots(spots);
            }
        }
    }
}

/// The minutes of [`play_matches`] without its close, for a day whose
/// close waits on the 3D engine's matches (`FUN_006f38b0`).
pub(crate) fn walk_minutes(
    matches: &mut [Match],
    live: bool,
    records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) -> Walk {
    walk_minutes_pumped(matches, live, false, records, data, random)
}

/// [`walk_minutes`] for the match the display hands over to the 3D
/// engine: its minutes are pumped, not walked — each minute runs the
/// engine pump's case-2 body ([`pump_minute`]), so the walk's duels,
/// grades and formation throws never fall on a watched match and the
/// pump still asks nothing of the generator but the coach's roll.
pub(crate) fn walk_engine_minutes(
    matches: &mut [Match],
    records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) -> Walk {
    walk_minutes_pumped(matches, true, true, records, data, random)
}

fn walk_minutes_pumped(
    matches: &mut [Match],
    live: bool,
    pump: bool,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) -> Walk {
    let mut clock = Clock {
        live_text: live && records.as_deref().is_some_and(|r| crate::live::told(r, matches)),
        boxed: live && records.as_deref().is_some_and(|r| crate::live::boxed(r, matches)),
        ..Clock::default()
    };
    // The walk's substitutions and its standings anew write the club
    // object's formation ([`restand_side`], `come_on`, `duel`), which the
    // day's close never copies back: the season's saves keep each side's
    // eleven exactly as its line-up pass stored it (the oracle's day-105
    // save of team 84 still reads the co-trainer's eleven, full bench and
    // spots, after the day-104 match took two men off). The caller
    // stands the record's formation back as the walk found it once the
    // close is done (`Walk::stand_back`); what the match leaves on the
    // men stands on them already, from the walk's own ledger.
    let mut restore: Vec<((u16, u16), ([u16; 11], [u16; 7], [[i16; 2]; 11]))> = Vec::new();
    if let Some(records) = records.as_deref() {
        for m in matches.iter() {
            for which in 0..2 {
                let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
                if let Some(team) = records.team(country, number) {
                    restore.push(((country, number), (team.lineup(), team.bench(), team.spots())));
                }
            }
        }
    }
    if let Some(records) = records.as_deref() {
        for m in matches.iter_mut() {
            for which in 0..2 {
                fill_entries(m, which, records);
                for (at, id) in saved_eleven(m, which, records).into_iter().take(11).enumerate() {
                    m.sides[which].started[at] = id;
                }
                if let Some(data) = data {
                    m.sides[which].started_kinds = eleven_kinds(m, which, records, data);
                }
            }
        }
    }
    for m in matches.iter_mut() {
        m.tilts[0] = [m.sides[0].tilt, m.sides[1].tilt];
        crate::live::post(m, 0, crate::live::Post::Called(crate::live::KICK_OFF));
        show_line_up(m, &clock, records.as_deref());
    }
    let mut minute = 1;
    while minute < 0x31 && tick(matches, live, pump, minute, &mut clock, records.as_deref_mut(), data, random)
    {
        minute += 1;
    }
    clock.minute = 45;
    for m in matches.iter() {
        crate::live::post(m, 45, crate::live::Post::Called(crate::live::HALF_TIME));
    }
    if let Some(records) = records.as_deref_mut() {
        for m in matches.iter() {
            half_time_grades(m, records);
        }
    }
    // Half time also records the scorers so far (FUN_0064987a) — not
    // ported but for the half's score, copied over the whole row
    // (+0x12/+0x13; the original skips the copy on a day `FUN_006ef262`
    // shows no break, whose half nothing reads).
    for m in matches.iter_mut() {
        m.half = [m.goals[0] as u8, m.goals[1] as u8];
    }
    if let (Some(records), Some(data)) = (records.as_deref_mut(), data) {
        for m in matches.iter_mut().filter(|m| live || m.nat_bits == 0) {
            half_time_break(m, records, data, random);
        }
    }
    // The break lays the human matches' elevens anew (`FUN_0064987a`).
    for m in matches.iter() {
        show_line_up(m, &clock, records.as_deref());
    }
    for m in matches.iter_mut() {
        m.ends_at = added_time(m, random) + 90;
        m.flags &= !MINUTE_UP;
        m.tilts[1] = [m.sides[0].tilt, m.sides[1].tilt];
        crate::live::post(m, 46, crate::live::Post::Called(crate::live::SECOND_HALF));
    }
    clock.half2 = 1;
    let mut minute = 46;
    while minute < 99 && tick(matches, live, pump, minute, &mut clock, records.as_deref_mut(), data, random) {
        minute += 1;
    }
    clock.minute = 90;
    if time_out(matches, live) {
        for m in matches.iter_mut() {
            m.ends_at = added_time(m, random) + 120;
        }
        clock.half2 = 0;
        clock.extra = 1;
        let mut minute = 90;
        while minute < 0x7e && tick(matches, live, pump, minute, &mut clock, records.as_deref_mut(), data, random) {
            minute += 1;
        }
        if after_extra_time(matches, live) {
            clock.extra = 2;
            tick(matches, live, pump, 0x78, &mut clock, records.as_deref_mut(), data, random);
        }
    }
    Walk { minute: clock.minute, restore }
}

/// One match's close after the walk, [`play_matches`]' last loop: the
/// day loop's per-match passes, what the ninety minutes leave on the men
/// who stood the pitch, and what their goals leave in the assist and
/// own-goal counters. They run on the walk's own matches, the way the
/// loop walks the row after `FUN_006f352e` ended it; the national ties
/// that the pre-match simulates in bulk wait, with their lists. A marked
/// match closes only after a `live` walk, the one that played its
/// minutes. Only the grades draw, one number a graded man.
pub(crate) fn close_one(
    m: &mut Match,
    live: bool,
    minute: i16,
    records: &mut Records,
    lessons: Option<&IndividualTables>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    if m.exhibition {
        // The friendlies' walk ends on the plain pass alone
        // (`FUN_006f3b7a`'s last loop, `FUN_006f8f44` with the
        // fifth parameter nought).
        exhibition_wear(m, records);
        exhibition_marks(m, records);
        match_bytes(m, records);
    } else if live || m.nat_bits == 0 {
        close_match(m, minute, records, lessons, data, random);
    }
}

/// One club match's close (`FUN_006f0efd`'s loop over the row, its
/// `FUN_00714236`, `FUN_006f8f44` and what follows): the squads' form as
/// the kick-off took it, both clubs loaded, the result on both, each
/// man's grade and the match's best man, then the wear, the moods, the
/// books, the lessons and the match's bytes. `minute` is the clock's
/// last.
fn close_match(
    m: &mut Match,
    minute: i16,
    records: &mut Records,
    lessons: Option<&IndividualTables>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    // The squad's form as the kick-off took it (runtime +0xb7,
    // `FUN_006f7af1` over every man at +0xb50).
    let kickoff: Vec<Vec<(u16, i32)>> = (0..2)
        .map(|w| {
            let squad = club_object(m, w, records).map(|t| t.players()).unwrap_or_default();
            squad.into_iter().filter_map(|id| records.player(id).map(|p| (id, statistics::form_today(p)))).collect()
        })
        .collect();
    // both clubs loaded for the close (FUN_006f0efd's
    // `FUN_0063dd1c` pair at 0x6f106c/0x6f10a7, given back by
    // `FUN_0063df96` at its loop's end): a club abroad draws
    // its +0x9e afresh
    load_sides(m, records, random);
    // the result on both clubs first (`FUN_00714236`), then
    // each man's grade before his wear (`FUN_006f86e1`
    // grades him, then `FUN_006f8b3f` wears him), so the form
    // it reads is the kick-off's
    crate::club_moves::result(records, data.map(|d| &d.rules.discipline.mood), m);
    let graded: Vec<(u8, Vec<u16>)> = kickoff
        .iter()
        .enumerate()
        .map(|(which, form)| {
            let (mean, best, men) = post_match_grades(m, which, form, records, random);
            m.sides[which].grade_mean = mean;
            (best, men)
        })
        .collect();
    // the match's best man, one throw among both sides' best
    // (`FUN_006f8f44`'s `FUN_0078a810` over the list
    // `FUN_006f86e1` fills, its best grade shared); his
    // news to a human's club (`FUN_006fce12`) waits
    let best = best_men(&graded);
    if !best.is_empty() {
        m.best_man = best[random.below(best.len() as u32) as usize];
    }
    post_match_droughts(m, records);
    post_match_wear(m, records);
    post_match_moods(m, minute, records, random);
    post_match_books(m, records);
    if let Some(tables) = lessons {
        post_match_lessons(m, records, tables);
    }
    match_bytes(m, records);
    matchday_strips(m, records);
}

/// The relegation play-off's kind, whose goals keep their minute as a
/// league game's do.
const RELEGATION_KIND: u32 = 0x1000_0000;
/// The most minutes a game adds to a run without a goal.
const GAME_MINUTES: i16 = 90;

/// The minutes each side's team went without a goal and without one
/// against (team +0x108, +0x10a; `FUN_006f8f44` after the best man, through
/// `FUN_0069e008` … `FUN_0069e12d`). The minute of a side's last goal is
/// only kept by the goal's booking in a league or relegation game outside
/// the day's own list (`FUN_00740aad` → `FUN_00740959`, match +0x248 and
/// +0x43c), and the home side's part only runs in a league game; the away
/// side's runs in every game and so reads the record's nought in a cup or
/// a European tie. A national side or an amateur club (club object +0
/// flagged 0xe000) keeps no runs.
fn post_match_droughts(m: &Match, records: &mut Records) {
    let kind = m.kind & 0x7f00_0000;
    let kept = m.keeps_minutes();
    let after = |which: usize| {
        let last = m.goal_log.iter().rev().find(|g| usize::from(g.1) == which + 1).filter(|_| kept);
        GAME_MINUTES - last.map_or(0, |g| i16::from(g.0)).min(GAME_MINUTES)
    };
    let mut team = |which: usize, f: &dyn Fn(&mut crate::records::Team)| {
        let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
        if is_national(m, which) || crate::amateur_club::view_at(records, country, number).is_some() {
            return;
        }
        if let Some(at) = records.team_index(country, number) {
            f(&mut records.teams[at]);
        }
    };
    for which in (if kind == 0 { 0 } else { 1 })..2 {
        if m.goals[which] == 0 {
            team(which, &|t| t.set_since_scored(t.since_scored().wrapping_add(GAME_MINUTES)));
            team(1 - which, &|t| t.set_since_conceded(t.since_conceded().wrapping_add(GAME_MINUTES)));
        } else {
            let minutes = after(which);
            team(which, &|t| t.set_since_scored(minutes));
            team(1 - which, &|t| t.set_since_conceded(minutes));
        }
    }
}

/// The id a national side stands at in a match's id pairs: club 200,
/// the club object's number the walk's loops ask (`team == 200`).
const NATIONAL_SIDE: u16 = 200;
/// The humans' saved lists the walk marks its sides by: the clubs'
/// (`DAT_00b5cbe2`, `FUN_006355f4`, its count at `DAT_00b5cc02`) and the
/// national teams' (`DAT_00b5d17a`, `FUN_006b990d`, always four), eight
/// bytes an entry — the country byte, the side's number, and two
/// shorts behind (+4, +6: the manager's number, [`crate::career::rebuild_human_clubs`]).
const HUMAN_CLUBS: usize = 0xb5cbe2;
const HUMAN_CLUB_COUNT: usize = 0xb5cc02;
const HUMAN_NATIONS: usize = 0xb5d17a;
const LIST_ENTRIES: usize = 4;
/// The game option at +0x1e of the row at `0xb5d13c` (`DAT_00b5d15a`):
/// without it a human's side plays without its assistant on a day the
/// matches are shown.
const ASSISTANT_OPTION: usize = 0x1e;

/// Whether a side's id is a national side's.
fn national_side(id: u16) -> bool {
    id == NATIONAL_SIDE
}

/// Whether a side is a club abroad (`FUN_0063dd1c` on a country with
/// clubs abroad, of neither of the kinds 1 and 2 that keep their teams),
/// as the world cup's South American champion.
fn abroad_side(records: &Records, country: u16, number: u16) -> bool {
    let c = usize::from(country);
    !national_side(number) && !matches!(records.countries.kind(c), 1 | 2) && records.countries.abroad(c) != 0
}

/// Both sides loaded for one of the walk's loops (`FUN_0063dd1c`, the
/// first side first, given back at the loop's end): a club abroad comes
/// into a fresh slot of the club cache every time and draws its +0x9e
/// there ([`crate::transfer_week::load_abroad`], `FUN_0063d5fa`); a club
/// with a team record or a national side draws nothing. What each club
/// abroad drew.
fn load_sides(m: &Match, records: &Records, random: &mut Random) -> [Option<u8>; 2] {
    [0, 1].map(|which| load_side(m, which, records, random))
}

/// Whether the side's club is a club abroad ([`abroad_side`]).
fn side_abroad(m: &Match, which: usize, records: &Records) -> bool {
    abroad_side(records, m.ids[which * 2], m.ids[which * 2 + 1])
}

/// One side's club loaded for a moment of the minute (`FUN_0063dd1c`,
/// given back after: `FUN_0063df96` or `FUN_0063a317`): a club abroad
/// draws its +0x9e afresh ([`crate::transfer_week::load_abroad`]), any
/// other club nothing. What it drew.
fn load_side(m: &Match, which: usize, records: &Records, random: &mut Random) -> Option<u8> {
    abroad_side(records, m.ids[which * 2], m.ids[which * 2 + 1]).then(|| crate::transfer_week::load_abroad(random))
}

/// The two clubs a chance event loads before its first throw: the
/// attacking side's, then its opponent's (`FUN_00659d2b`, `FUN_00659b85`,
/// `FUN_00659945`, side two's `FUN_0065a3e1`, `FUN_0065a23a`,
/// `FUN_00659ff9`).
fn load_event_sides(m: &Match, which: usize, records: Option<&Records>, random: &mut Random) {
    if let Some(records) = records {
        load_side(m, which, records, random);
        load_side(m, 1 - which, records, random);
    }
}

/// The club object `FUN_0063d5fa` fills for a club abroad (its record at
/// `0x1a28df8 + k·0x13c`, the save's block from its +0x20), as a team of
/// the records' shape: its name, country and number, place 0; level 0
/// and respect 0x82 (+0x105, +0x92), or 1 and 0x50 for a country marked
/// at 0x89dfc8; its line-up's 0xaa bytes (record +0x72) with the 5-3-2's
/// spots (`FUN_00696e3a(0)`), the formation 0, the cohesion -0x38, the
/// tactics 3, 3 and 3 (+0xa8 …), the +0x9e it drew (`mood`), the fans'
/// class 3, the offside trap and +0xa4 at -0x60, the pressing, the
/// anti-offside and +0xa5 at 4, the set pieces 0x5b6d (0x4924 marked),
/// its squad (record +0x16, +0x18) and the will of 150 a club word with
/// 0x4000 gives it (`FUN_0069ee6d`). Everything else is nought, as the
/// cache's blank slot.
fn abroad_object(records: &Records, data: &crate::data::Data, country: u16, number: u16, mood: u8) -> Option<crate::records::Team> {
    const TEAM_NAME: usize = 0x20;
    const NAME_LEN: usize = 0x40;
    const TEAM_A4: usize = 0xca;
    const TACTIC: u8 = 3;
    const FANS_CLASS: u8 = 3;
    const TRAP: u8 = 0xa0;
    const FOUR: u8 = 4;
    const WILL: i16 = 150;
    let c = u8::try_from(country).ok()?;
    let block = abroad_record(records, c, number)?;
    let mut team = crate::records::Team::new(&vec![0u8; crate::records::Team::SIZE]).ok()?;
    for (i, &b) in block.iter().take(NAME_LEN).take_while(|&&b| b != 0).enumerate() {
        team.put::<u8>(TEAM_NAME + i, b);
    }
    let marked = data.rules.contract.marked_country(c);
    team.set_country(c);
    team.set_number(number as u8);
    team.set_league_place(0);
    team.set_level(u8::from(marked));
    team.set_respect(if marked { 0x50 } else { 0x82 });
    lay_abroad_lineup(&mut team, block, &data.rules.pitch)?;
    team.set_style(TACTIC);
    team.set_effort(TACTIC);
    team.set_hardness(TACTIC);
    team.set_mood(mood);
    team.set_credit_class(FANS_CLASS);
    team.set_offside(TRAP);
    team.put::<u8>(TEAM_A4, TRAP);
    team.set_pressing(FOUR);
    team.set_anti_offside(FOUR);
    team.set_tactic_extra(FOUR);
    team.set_set_pieces(if marked { 0x4924 } else { 0x5b6d });
    team.set_will_base(WILL);
    team.set_players(&records.abroad_squad(c, number).unwrap_or_default());
    Some(team)
}

/// A club abroad's record (`0x1a28dd8[k]`, by its country's first).
fn abroad_record(records: &Records, country: u8, number: u16) -> Option<&[u8]> {
    let first = usize::from(records.countries.abroad(usize::from(country))).checked_sub(1)?;
    records.block(&format!("0x1a28dd8[{}]", first + usize::from(number)))
}

/// What the load lays in a club abroad's line-up bytes (`FUN_0063d5fa`):
/// the record's own (+0x72, 0xaa bytes), with the 5-3-2's spots
/// (`FUN_00696e3a(0)`), the formation 0 and the cohesion -0x38 over them.
fn lay_abroad_lineup(team: &mut crate::records::Team, record: &[u8], pitch: &crate::lineup::Tables) -> Option<()> {
    const LINEUP: usize = 0x72;
    const TEAM_LINEUP: usize = 0x148;
    const LINEUP_LEN: usize = 0xaa;
    const COHESION: u8 = 0xc8;
    for (i, &b) in record.get(LINEUP..LINEUP + LINEUP_LEN)?.iter().enumerate() {
        team.put::<u8>(TEAM_LINEUP + i, b);
    }
    if let Some((_, spots)) = pitch.formations.first() {
        team.set_spots(spots.map(|(x, y)| [x, y]));
    }
    team.set_formation(0);
    team.set_cohesion(COHESION);
    Some(())
}

/// A club abroad given back with nothing done to its line-up since its
/// load (`FUN_0063df96` → `FUN_0063d860`): the bytes the load laid stay
/// in its record, the spots and the cohesion among them, as the transfer
/// week's and the season end's passes over these clubs leave them.
pub(crate) fn give_back_abroad(records: &mut Records, pitch: &crate::lineup::Tables, (country, number): (u8, u16)) {
    let Some(mut team) = crate::records::Team::new(&vec![0u8; crate::records::Team::SIZE]).ok() else { return };
    if abroad_record(records, country, number).and_then(|b| lay_abroad_lineup(&mut team, b, pitch)).is_some() {
        records.set_abroad_lineup(country, number, &team);
    }
}

/// Where a side stands in the humans' lists: the list of the national
/// teams for id 200, of the clubs otherwise, the entry whose country
/// byte and number match. `FUN_00677428` asks only that it stands; for a
/// national side `FUN_0067764c` and `FUN_00677574` both hand back its
/// index plus one, for a club its entry's +4 and +6 shorts. None where
/// no entry holds it.
fn human_entry(records: &Records, country: u8, id: u16) -> Option<(i16, i16)> {
    let g = &records.globals;
    let (at, count) = if national_side(id) {
        (HUMAN_NATIONS, LIST_ENTRIES)
    } else {
        (HUMAN_CLUBS, usize::try_from(g.get::<i16>(HUMAN_CLUB_COUNT)).unwrap_or(0).min(LIST_ENTRIES))
    };
    (0..count).find_map(|k| {
        let e = at + 8 * k;
        (g.get::<u8>(e) == country && g.get::<i16>(e + 2) == id as i16).then(|| {
            if national_side(id) {
                (k as i16 + 1, k as i16 + 1)
            } else {
                (g.get::<i16>(e + 4), g.get::<i16>(e + 6))
            }
        })
    })
}

/// The marker a match carries at +0x474 (`FUN_006ef296`'s first loop):
/// nought unless a side stands in the humans' lists; then bit 1 or 2 for
/// the side that stands (`FUN_00677428`), 4 or 8 where its +4 short does
/// (`FUN_0067764c`), and the +6 shorts (`FUN_00677574`) times 0x100 for
/// the first side and 0x1000 for the second, added as the short adds.
fn human_marks(records: &Records, ids: [u16; 4]) -> u16 {
    let entries = [human_entry(records, ids[0] as u8, ids[1]), human_entry(records, ids[2] as u8, ids[3])];
    if entries.iter().all(Option::is_none) {
        return 0;
    }
    let shorts = |which: usize| entries[which].unwrap_or((0, 0));
    let bits = u16::from(entries[0].is_some())
        + 2 * u16::from(entries[1].is_some())
        + 4 * u16::from(shorts(0).0 != 0)
        + 8 * u16::from(shorts(1).0 != 0);
    bits.wrapping_add((shorts(0).1 as u16).wrapping_mul(0x100)).wrapping_add((shorts(1).1 as u16).wrapping_mul(0x1000))
}

/// The day's pre-match walk (`FUN_006ef296`), run once over the row
/// before the minutes. Its first loop numbers the row and marks each
/// match whose sides stand in the humans' saved lists ([`human_marks`],
/// +0x474) — the human's own club, or a human's national team. The
/// second loop hands both sides' staff the talk (+0x150/+0x344) and lays
/// the plain fixture's defaults: chance slot and added-time byte at 5 —
/// two places down that byte is `added_time`'s selector one, so a plain
/// fixture's stoppage sits a touch before the hour — and no referee, the
/// record's 0xffff. A marked match instead takes its referee: on a day
/// whose matches are shown (`FUN_006ef262`, [`crate::prematch::live`]) a
/// human's side (club +0x8a) plays without its assistant where the
/// option byte `DAT_00b5d15a` stands nought or the club keeps no
/// co-trainer (+0x84); then a league match, or one of the kinds
/// 0x40000000 and 0x30000000, asks the country's bookings for the day
/// (`FUN_006cdbb9`, [`crate::referee_booking::national`]), any other
/// the international ones (`FUN_004244da`,
/// [`crate::referee_booking::international`]) — the human's next match
/// was booked before, so its man comes back undrawn — and
/// `FUN_0063161e` unpacks his record: +5 into the added-time byte
/// (+0x451), +6 into the chance slot (+0x450), +7 widened into +0x458;
/// the record's other parts (+0x44a, +0x44c, +0x454) feed the live
/// display alone. Without the records nothing is marked. The walk's
/// third loop — the national call-ups, the crowd `FUN_0078b26c` reckons
/// ([`crowd_row`]), wait — works on the clubs and waits there; its
/// fourth, the sides' line-ups, is [`line_up_row`].
pub fn pre_match(row: &mut [Match], mut records: Option<&mut Records>, random: &mut Random) {
    for (index, m) in row.iter_mut().enumerate() {
        m.index = index as u16;
        m.nat_bits = records.as_deref().map_or(0, |r| human_marks(r, m.ids));
    }
    for m in row.iter_mut() {
        if let Some(records) = records.as_deref() {
            load_sides(m, records, random);
        }
        m.sides[0].assistant = 1;
        m.sides[1].assistant = 1;
        // the squad walk stood the eleven: each side's pitch holds eleven
        // men — the sending-offs that take one away with the formation
        // slot wait with those events
        m.sides[0].men = 11;
        m.sides[1].men = 11;
        match records.as_deref_mut() {
            Some(records) if m.nat_bits != 0 => marked_referee(m, records, random),
            _ => {
                m.added_draw = 5;
                m.chance_slot = 5;
                m.referee = -1;
                m.referee_lean = 0;
            }
        }
    }
}

/// The second loop's marked match: the assistants a shown day drops and
/// the referee unpacked into the record ([`pre_match`]).
fn marked_referee(m: &mut Match, records: &mut Records, random: &mut Random) {
    let today = records.globals.day();
    if crate::prematch::live(records, usize::from(today)) {
        let option = records.globals.game_options()[ASSISTANT_OPTION];
        for which in 0..2 {
            let Some(team) = records.team(m.ids[which * 2], m.ids[which * 2 + 1]) else { continue };
            if team.human() != 0 && (option == 0 || team.co_trainer() == 0) {
                m.sides[which].assistant = 0;
            }
        }
    }
    let home = (m.ids[0] as u8, m.ids[1] as i16);
    let away = (m.ids[2] as u8, m.ids[3] as i16);
    let kind = m.kind & 0x7f00_0000;
    let day = today as i16;
    let referee = if kind < 0x3f || kind == 0x4000_0000 || kind == 0x3000_0000 {
        crate::referee_booking::national(records, home.0, home.1, away.1, day, i32::from(today), false, random)
    } else {
        crate::referee_booking::international(records, home, away, day, i32::from(today), false, random)
    };
    m.referee_id = referee as i16;
    let record = records.referee_record(referee).filter(|r| r.len() > 7);
    let at = |k: usize| record.map_or(0, |r| r[k]);
    m.added_draw = at(5);
    m.chance_slot = at(6);
    m.referee = i16::from(at(7) as i8);
    m.referee_lean = record
        .and_then(|r| r.get(0x10..0x14))
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
}

/// The walk's third loop's crowd for each league fixture of the row
/// (`FUN_0078b26c` with the match, its home and its away club: a kind
/// whose top bits are nought), [`crate::presale::league_crowd`] on the
/// day, the gate the ground takes and books ([`crate::crowd::league_gate`]),
/// the pitch it wears (the tail's throw at 0x78c97a, the league
/// ground being the home club's own: [`crate::crowd::wear`]) and the
/// lean it leaves at +0x446 ([`crowd_lean`]). A European tie's or an
/// Intertoto game's or the European supercup's (the branch for the
/// kinds the others leave, 0x50000000, 0x20000000 and 0x60000000 among
/// them) takes the international tie's
/// demand ([`crate::presale::european_crowd`]) and books its crowd and
/// gate ([`crate::crowd::european_gate`]); its pitch wears at the
/// match's ground (+0x28), its lean as the league's. The world cup's
/// game (0x70000000, 0x78c5bd) fills its ground as a tournament's does,
/// half to each side whoever plays ([`crate::crowd::nations_fans`]),
/// its gate (`FUN_0078d100`) waiting with the tournament's. A national cup's
/// tie (0x40000000) or England's league cup's (0x01000000) takes the cup
/// tie's demand on its record
/// ([`crate::presale::cup_crowd`]) and its ground books the gate on the
/// clubs' cup takings ([`crate::crowd::cup_gate`]); its pitch wears at
/// the match's ground, its lean as the league's. A country's own supercup
/// tie (0x30000000) takes that demand but keeps the halves as they stand,
/// sharing the whole by neither side's part of it again
/// ([`crate::presale::supercup_crowd`]), and its ground fills the stands
/// without booking a penny on the clubs ([`crate::crowd::supercup_gate`]);
/// its pitch and lean as the cup's. The relegation's and the friendlies'
/// branches wait with their rows.
pub fn crowd_row(row: &mut [Match], records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    let today = records.globals.day() as i16;
    for m in row.iter_mut() {
        load_sides(m, records, random);
        let side = |which: usize| (m.ids[which * 2] as u8, m.ids[which * 2 + 1] as i16);
        let kind = m.kind & 0x7f00_0000;
        if NATIONS_KINDS.contains(&kind) || kind == WORLD_CUP_KIND {
            let ground = (m.home_nation, m.home_id as i16);
            let halves = kind == TOURNAMENT_KIND || kind == WORLD_CUP_KIND;
            m.fans = crate::crowd::nations_fans(records, ground, halves, random);
            m.form = crowd_lean(m.fans[0], m.fans[1]);
            crate::crowd::wear(records, side(0), ground, random);
            continue;
        }
        if national_side(m.ids[1]) || national_side(m.ids[3]) {
            continue;
        }
        if kind == EUROPEAN_KIND || kind == INTERTOTO_KIND || kind == SUPERCUP_KIND {
            let ground = (m.home_nation, m.home_id as i16);
            if let Some(((home, away), prices)) =
                crate::presale::european_crowd(records, side(0), side(1), ground, m.stage, today, &data.presale)
            {
                m.fans = [home, away];
                let taken = crate::crowd::european_gate(records, side(0), ground, m.fans, prices);
                (m.crowd, m.gate, m.gross, m.visitors) = (taken.crowd, taken.gate, taken.gross, taken.away);
                (m.home_crowd, m.stands) = (taken.home, taken.stands);
                m.form = crowd_lean(home, away);
            }
            crate::crowd::wear(records, side(0), ground, random);
            continue;
        }
        if kind == CUP_KIND || kind == LEAGUE_CUP_KIND {
            let ground = (m.home_nation, m.home_id as i16);
            let neutral = m.kind & 0x8008_0000 == MAY_EXTRA;
            if let Some(((home, away), prices, deduction)) =
                crate::presale::cup_crowd(records, side(0), side(1), ground, m.stage, neutral, today, &data.presale)
            {
                m.fans = [home, away];
                let taken = crate::crowd::cup_gate(records, side(0), side(1), ground, m.fans, prices, deduction, (m.kind, m.stage));
                (m.crowd, m.gate, m.gross, m.visitors) = (taken.crowd, taken.gate, taken.gross, taken.away);
                (m.home_crowd, m.stands) = (taken.home, taken.stands);
                m.form = crowd_lean(home, away);
            }
            crate::crowd::wear(records, side(0), ground, random);
            continue;
        }
        if kind == NATIONAL_SUPERCUP_KIND {
            let ground = (m.home_nation, m.home_id as i16);
            let decides = m.kind & 0x8008_0000 == MAY_EXTRA;
            if let Some(((home, away), prices, deduction)) =
                crate::presale::supercup_crowd(records, side(0), side(1), ground, m.stage, decides, today, &data.presale)
            {
                m.fans = [home, away];
                let taken = crate::crowd::supercup_gate(records, side(0), ground, m.fans, prices, deduction);
                (m.crowd, m.gate, m.gross, m.visitors) = (taken.crowd, taken.gate, taken.gross, taken.away);
                (m.home_crowd, m.stands) = (taken.home, taken.stands);
                m.form = crowd_lean(home, away);
            }
            crate::crowd::wear(records, side(0), ground, random);
            continue;
        }
        if kind != 0 {
            continue;
        }
        let matchday = (m.kind & 0x3f) as i32 + 1;
        if let Some(((home, away), prices)) =
            crate::presale::league_crowd(records, side(0), side(1), matchday, today, &data.presale)
        {
            m.fans = [home, away];
            let taken = crate::crowd::league_gate(records, side(0), side(1), m.fans, prices, matchday);
            (m.crowd, m.gate, m.gross, m.visitors) = (taken.crowd, taken.gate, taken.gross, taken.away);
            (m.home_crowd, m.stands) = (taken.home, taken.stands);
            m.form = crowd_lean(home, away);
        }
        crate::crowd::wear(records, side(0), side(0), random);
    }
}

/// The nations' kinds whose gate the walk reckons at their ground's
/// size (`FUN_0078b26c` at 0x78c660): the World Cup's qualifiers, the
/// nations' friendlies and the tournament's games.
const TOURNAMENT_KIND: u32 = 0x0200_0000;
const NATIONS_KINDS: [u32; 3] = [0x0800_0000, 0x0400_0000, TOURNAMENT_KIND];

/// The kinds of a European tie, of an Intertoto game and of a national
/// cup's tie (+0x20's top bits).
const EUROPEAN_KIND: u32 = 0x5000_0000;
const INTERTOTO_KIND: u32 = 0x2000_0000;
/// The European supercup's game (`FUN_004217fc`'s 0x60080000) and the
/// world cup's (`FUN_00421bb7`'s 0x70080000).
const SUPERCUP_KIND: u32 = 0x6000_0000;
const WORLD_CUP_KIND: u32 = 0x7000_0000;
pub const CUP_KIND: u32 = 0x4000_0000;
/// England's league cup's tie, whose crowd is the cup's.
const LEAGUE_CUP_KIND: u32 = 0x0100_0000;
/// A country's own supercup tie, whose demand is the cup's but whose gate
/// books no money ([`crate::presale::supercup_crowd`]).
const NATIONAL_SUPERCUP_KIND: u32 = 0x3000_0000;

/// The crowd's lean (`FUN_0078b26c`'s tail): the more fans' side against
/// the fewer, twice the more over the fewer under a root, times twice the
/// whole crowd, 40000 on, a sixty-thousandth of it — below nought for
/// the home side, at most three either way; an even crowd leans to the
/// visitors.
pub fn crowd_lean(home: i32, away: i32) -> i16 {
    let ahead = |more: i32, fewer: i32| {
        let more = f64::from(more) + f64::from(more);
        if fewer < 1 { more.sqrt() } else { (more / f64::from(fewer)).sqrt() }
    };
    let whole = f64::from(home.wrapping_add(away));
    let lean = |root: f64, sign: f64| ((whole + whole) * root + 40000.0) * sign / 6_000_000.0;
    if away < home {
        (lean(ahead(home, away), -100.0) as i32 as i16).max(-3)
    } else {
        (lean(ahead(away, home), 100.0) as i32 as i16).min(3)
    }
}

/// The pre-match walk's fourth loop (`FUN_006ef296` on a row it does not
/// resume, its third parameter nought), match by match, the first side
/// before the second: the camp booked before the match (`FUN_0059a2ea`,
/// [`training_day::camp_before_match`], which the day runs on the human
/// fixtures), then `FUN_0042a702` — a side whose club has no human
/// trainer (club +0x8a nought) is lined up by its co-trainer in a system
/// of his choosing with three foreigners at most (`FUN_0042c802` with 6,
/// its parameter block from `FUN_004300b0`; the competition flag
/// `FUN_0042a702` lays beside it at +0xc is read by nobody), the bench
/// "Auto." fills (`FUN_0042a828`) and the parts the eleven count for
/// (`FUN_006a18c2`): [`crate::autolineup::line_up_computer`], into the
/// team record the club object is loaded from. So every computer side —
/// a foreign club of a European tie, whose record the week's line-up
/// (`FUN_0042a76e`, the played nations only) never touches, or a club
/// whose listed man has left since — stands the co-trainer's eleven the
/// walk copies into the side's +0x8e. A national side takes its call-ups
/// first (`FUN_0062fdc9`, `FUN_0062f5d9` on club 200), which wait with
/// the national lists; and a human side, before day 42 unless the start
/// option `DAT_00b5d152` is 5 or 12 (`FUN_006ef262`), is lined up the
/// same way without his turn (`FUN_0042a7da`), else his turn opens
/// (events 0xb7, 0xc0): his co-trainer lines the club up when the
/// manager ticked an automatic line-up
/// ([`crate::autolineup::line_up_human`]), else the replica stands his
/// saved eleven, and his
/// club's turn (`FUN_00652a86`) ends on the tactics' marking against the
/// opponent's eleven as this left it
/// ([`crate::marking::lay_by_tactics`], `FUN_006971c7`). The co-trainer
/// draws nothing.
pub fn line_up_row(row: &[Match], records: &mut Records, data: &crate::data::Data) {
    for m in row {
        for which in 0..2 {
            let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
            if national_side(number) {
                continue;
            }
            crate::autolineup::line_up_computer(records, data, country, number);
        }
    }
    if !crate::prematch::live(records, usize::from(records.globals.day())) {
        return;
    }
    for m in row {
        for which in 0..2 {
            let (own, theirs) = ((m.ids[which * 2], m.ids[which * 2 + 1]), (m.ids[2 - which * 2], m.ids[3 - which * 2]));
            if national_side(own.1) || records.team(own.0, own.1).is_none_or(|t| t.human() == 0) {
                continue;
            }
            crate::autolineup::line_up_human(records, data, own.0, own.1);
            crate::marking::lay_by_tactics(records, &data.rules.pitch, own, theirs);
        }
    }
}

/// The game's switch for the interviews (byte 0x17 of the switches at
/// `0xb5d13c`, `DAT_00b5d153`), on at 1; a pre-match interview comes up
/// once in this many turns.
const INTERVIEW_SWITCH: usize = 0x17;
const INTERVIEW_ON: u8 = 1;
const INTERVIEW_ONE_IN: u32 = 100;

/// The end of each human club's turn before its match in the fourth
/// loop ([`line_up_row`], the turn opening only as it opens there): with
/// the interviews switched on, the start dialog's pre-match interview
/// (`CMyStartDialog::FUN_00666f50` from `FUN_00652a86` at 0x6532d4)
/// throws once in a hundred, the match by match, home side first. A
/// throw of nought would go on to the reporter's questions
/// (`CDiSpielerinterview`), which wait; the throws that come up are
/// whether one does.
pub fn interview_rolls(row: &[Match], records: &Records, random: &mut Random) -> usize {
    if !crate::prematch::live(records, usize::from(records.globals.day()))
        || records.globals.game_options()[INTERVIEW_SWITCH] != INTERVIEW_ON
    {
        return 0;
    }
    let mut due = 0;
    for m in row {
        for which in 0..2 {
            let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
            if national_side(number) || records.team(country, number).is_none_or(|t| t.human() == 0) {
                continue;
            }
            due += usize::from(random.below(INTERVIEW_ONE_IN) == 0);
        }
    }
    due
}

/// The pay a side plays for against a man's salary (live +0x88, the
/// record's +0x150), in the money unit `DAT_00a3b420` (ten:
/// `FUN_00627bd0`'s floats times one): a bonus past fifty units of his
/// salary lifts his part to 112 %, past twenty to 110, twelve 108, ten
/// 106, six 104, three 103; one under a unit leaves him at 96 %, under
/// two at 98, else whole (`FUN_006a1bcf`, `DAT_00a3b3ec` …
/// `DAT_00a3b418`).
const BONUS_STEPS: [(i32, i32); 6] = [(500, 112), (200, 110), (120, 108), (100, 106), (60, 104), (30, 103)];
const BONUS_SHORT: [(i32, i32); 2] = [(10, 96), (20, 98)];
/// The position whose ability word bit 0x800 lifts or sinks a man's part
/// by a point (`FUN_006a1bcf`'s `FUN_00696c00(…) == 0xe`).
const WORD_POSITION: u8 = 14;
const WORD_BIT: u16 = 0x800;
/// The live +0x57 bit a caution raises — the record's +0x25b keeps it
/// from the man's last match, and the kick-off's parts read it so before
/// `FUN_006f7b67` resets every man of the squad (`FUN_006f7af1`); the
/// parts laid anew mid-match see only this match's cautions — and the
/// trait bits that spare him its toll: the second word's bit 1, the
/// first's 1 and 8.
const CAUTIONED: u8 = 8;
/// The favourite's slack (`FUN_006f6fc7`): a side whose strength on the
/// day lies past the foe's by more than these may take the match lightly,
/// each step a throw under `(200 - will) * 3 / 80` of a hundred,
/// its base percent at +0x1c falling to the step's.
const FAVOURITE: [(i16, &[i16]); 2] = [(40, &[70, 90, 98]), (20, &[90, 98])];

/// What one man of a side counts for before its match, a hundredfold
/// (`FUN_006a1bcf`'s loop): his strength on the spot's kind as the
/// line-up reckons it (`FUN_006a144e`) and twenty more, a point either
/// way on position 14 by his good and bad word's bit 0x800, a cautioned
/// man less — four fifths for a defender (`FUN_00677c5f`), nine tenths
/// for any other — and the side's bonus against his salary.
fn man_part(pitch: &crate::lineup::Tables, spot: (i16, i16), strength: i32, p: &Player, cautioned: bool, bonus: i32) -> i32 {
    let mut v = strength + 20;
    if pitch.position(spot) == WORD_POSITION {
        if p.good() & WORD_BIT != 0 {
            v += 10;
        } else if p.bad() & WORD_BIT != 0 {
            v = (v - 10).max(0);
        }
    }
    let traits = p.traits();
    if cautioned && traits[1] & 1 == 0 && traits[0] & 9 == 0 {
        v = if (2..=5).contains(&p.positions()[0]) { (v << 2) / 5 } else { v * 9 / 10 };
    }
    v * bonus_percent(bonus, p.salary())
}

/// What the side's bonus makes of a man's part against his salary, in
/// percent ([`BONUS_STEPS`], [`BONUS_SHORT`]).
fn bonus_percent(bonus: i32, salary: u16) -> i32 {
    let salary = i32::from(salary);
    BONUS_STEPS
        .iter()
        .find(|&&(by, _)| bonus > salary * by)
        .or_else(|| BONUS_SHORT.iter().find(|&&(by, _)| bonus < salary * by))
        .map_or(100, |&(_, pct)| pct)
}

/// A side's five strengths and six line shorts before its match
/// (`FUN_006a1bcf`, which `FUN_006f7b67` reaches through `FUN_006f6c20`):
/// a squad under eleven takes the defaults at 0x8a52a8 — the second row
/// for a club of a country marked at 0x89dfc8, the third for one below
/// the tenth level, else the first —; any other sums its eleven, each
/// man's part ([`man_part`]) spread by the band down the pitch his spot
/// lies in over goal, defence, defensive and attacking midfield and
/// attack (the row's bytes 0, 1, 4, 5 and 3 at 0x8a5258), the two
/// midfields further over the wings by the spot across
/// ([`crate::lineup::Tables::wing`]); every sum a hundredth. The offside
/// byte the side keeps at +0x3e (`FUN_006f981c`) reads the men's kinds
/// at their live +0x28, which the record keeps nowhere: a seam. A man
/// stands cautioned by the record's bit at kick-off (`booked` none), by
/// the side's ledger after it ([`CAUTIONED`]).
fn side_parts(
    data: &crate::data::Data,
    records: &Records,
    team: &crate::records::Team,
    bonus: i32,
    booked: Option<&[u16]>,
) -> ([i16; 5], [i16; 6]) {
    let pitch = &data.rules.pitch;
    if team.players().len() < 11 {
        let row = if data.rules.contract.marked_country(team.country()) {
            1
        } else if team.level() > 9 {
            2
        } else {
            0
        };
        let r = pitch.short_side(row);
        return ([r[0], r[1], r[2], r[3], r[4]], [r[5], r[6], r[7], r[8], r[9], r[10]]);
    }
    let club = crate::load::club_state_as_it_stands(records, team, data);
    let squad = team.players();
    let (mut s, mut l) = ([0i32; 5], [0i32; 6]);
    for (spot, k) in club.lineup.on_field() {
        let (Some(man), Some(p)) = (club.players.get(k), squad.get(k).and_then(|&id| records.player(id))) else {
            continue;
        };
        let strength = pitch.strength_at(man, crate::lineup::fitness_of(&club.fitness, k), pitch.kind_under(spot));
        let cautioned = booked.map_or(p.match_bits() & CAUTIONED != 0, |b| b.contains(&p.id()));
        let v = man_part(pitch, spot, strength, p, cautioned, bonus);
        let row = pitch.side_row(pitch.down_band(spot.1));
        let part = |b: u8| (u32::from(b).wrapping_mul(v as u32)) as i32 / 100;
        s[0] += part(row[0]);
        s[1] += part(row[1]);
        s[4] += part(row[3]);
        let (a, b) = (part(row[4]), part(row[5]));
        s[2] += a;
        s[3] += b;
        let wing = pitch.wing(spot.0).map(i32::from);
        for (w, &share) in wing.iter().enumerate() {
            l[w * 2] += a * share / 100;
            l[w * 2 + 1] += b * share / 100;
        }
    }
    (s.map(|v| (v / 100) as i16), l.map(|v| (v / 100) as i16))
}

/// The class a man adds to his side (`FUN_006f6b7d`): the first trait
/// word's bit 8 one up, a field player's bit 0x10 one down.
fn class_of(p: &Player) -> i8 {
    let bits = p.traits()[0];
    if bits & 8 != 0 {
        1
    } else if p.positions()[0] != crate::world::GOALKEEPER && bits & 0x10 != 0 {
        -1
    } else {
        0
    }
}

/// The condition a side's eleven stand in on average, as the lists show
/// it (`FUN_006770a4` over `FUN_00457e00`): a side listing nobody takes
/// its squad's, an empty squad fifty.
fn eleven_condition(records: &Records, team: &crate::records::Team) -> i32 {
    let points = |ids: &[u16]| -> Vec<i32> {
        ids.iter()
            .filter(|&&id| id != 0)
            .map(|&id| records.player(id).map_or(0, |p| i32::from(crate::computer_training::cond_percent(p))))
            .collect()
    };
    let eleven = points(&team.lineup());
    if !eleven.is_empty() {
        return eleven.iter().sum::<i32>() / eleven.len() as i32;
    }
    let squad = points(&team.players());
    if squad.is_empty() { 50 } else { squad.iter().sum::<i32>() / squad.len() as i32 }
}

/// The kick-off of one match of the row (`FUN_006f6fc7`, the first call
/// of the pre-match walk's fifth loop), over the sides' records as
/// [`line_up_row`] left them: both sides' strengths and line shorts
/// ([`side_parts`]), each club's tactics copied in — its style word to
/// +0x2e, its tilt, stance and tier bytes (club +0xa8, +0xa9, +0xaa) —
/// and its will to win tenfold to +0x0a (`FUN_006f7b67`); the class the
/// eleven's men carry summed into +0x8f/+0x283 (`FUN_006f6b7d`); eleven
/// men a side; what the first side's eleven lead the second's by in
/// condition, twice over and within 45, at +0x444 (`FUN_006f6c35`); the
/// strength on the day and its parts at +0x122../+0x316.. (the club's
/// +0xdf2); both base percents at a hundred, and a side stronger on the
/// day by more than forty or twenty throws for its slack ([`FAVOURITE`]),
/// the first side first; each side's eleven as the shot event weighs
/// them ([`side_shooters`]) and the places the foe marks at +0x40
/// (`FUN_006f794a`, [`marked_places`]). The
/// forwards' percent at +0xb4 (`FUN_006fad6c`), the league table's
/// bits at +0x13c/+0x330 and the per-man match bytes the walk resets
/// (`FUN_006f7af1`) wait; none of them draws.
pub fn kick_off_strengths(m: &mut Match, records: &Records, data: &crate::data::Data, random: &mut Random) {
    let teams = [0, 1].map(|which| records.team(m.ids[which * 2], m.ids[which * 2 + 1]));
    kick_off_strengths_of(m, teams, records, data, random);
}

/// The country the kick-off asks the weather of, whatever the match's.
const GERMANY: u8 = 0xe;

/// [`kick_off_strengths`] over the two club objects the caller holds —
/// a national side's loaded from its block (`FUN_0063a88f`), whose will
/// to win stands at [`crate::national::WILL`].
fn kick_off_strengths_of(
    m: &mut Match,
    teams: [Option<&crate::records::Team>; 2],
    records: &Records,
    data: &crate::data::Data,
    random: &mut Random,
) {
    m.weather = crate::presale::weather(records, GERMANY, &data.presale);
    let mut wills = [0i16; 2];
    let mut conditions = [0i32; 2];
    for which in 0..2 {
        let Some(team) = teams[which] else { continue };
        let (strengths, lines) = side_parts(data, records, team, m.bonus[which], None);
        wills[which] = if is_national(m, which) { crate::national::WILL } else { team.will() };
        let side = &mut m.sides[which];
        side.strengths = strengths;
        side.lines = lines;
        side.style = team.tactic_flags();
        side.nerve = wills[which].wrapping_mul(10);
        side.tilt = team.style();
        side.stance = team.effort();
        side.tier = team.hardness();
        for id in team.lineup().into_iter().filter(|&id| id != 0) {
            if let Some(p) = records.player(id) {
                side.aggr = side.aggr.wrapping_add(class_of(p));
            }
        }
        side.men = 11;
        side.shot_pwr = shot_strength(data, records, team);
        side.shooters = side_shooters(data, records, team);
        side.marked = 0;
        side.unpaired = 0;
        conditions[which] = eleven_condition(records, team);
    }
    // each club's markers mark the other's places, the second side's
    // first (`FUN_006f794a`)
    if let [Some(a), Some(b)] = teams {
        let men = [m.sides[0].shooters, m.sides[1].shooters];
        m.sides[1].marked = marked_places(&a, &men[0], &b, &men[1], &mut m.sides[0].unpaired);
        m.sides[0].marked = marked_places(&b, &men[1], &a, &men[0], &mut m.sides[1].unpaired);
    }
    m.advantage = ((conditions[0] - conditions[1]) * 2).clamp(-45, 45) as i16;
    for side in m.sides.iter_mut() {
        let s = side.strengths.map(i32::from);
        side.day = [
            (s.iter().sum::<i32>() / 10) as i16,
            (s[4] / 10) as i16,
            ((s[2] + s[3]) / 10) as i16,
            (s[1] / 10) as i16,
        ];
        side.strength = 100;
    }
    for (us, them) in [(0usize, 1usize), (1, 0)] {
        let (ours, theirs) = (m.sides[us].day[0], m.sides[them].day[0]);
        let Some(&(_, steps)) = FAVOURITE.iter().find(|&&(by, _)| theirs.wrapping_add(by) < ours) else {
            continue;
        };
        let odds = (200 - i32::from(wills[us])) * 3 / 80;
        for &step in steps {
            if (random.below(100) as i32) < odds {
                m.sides[us].strength = step;
                break;
            }
        }
    }
}

/// The kick-off's loop over both elevens (`FUN_006f6fc7`, the club's
/// formation at +0xa9a): each man is loaded (`FUN_00636459`) and stored
/// back (`FUN_006364cf`), so an injury run out by the match's day heals
/// with it, the kind kept ([`training_day::store_back`]). Nothing the
/// kick-off reckons after the loop reads what it clears. A national
/// side's eleven is its club object's, the block's.
fn store_back_elevens(m: &Match, records: &mut Records, data: &crate::data::Data) {
    for which in 0..2 {
        let eleven = club_object(m, which, records).map(|t| t.lineup()).unwrap_or_default();
        let kinds = eleven_kinds(m, which, records, data);
        for (at, id) in eleven.into_iter().enumerate().filter(|&(_, id)| id != 0) {
            if let Some(p) = records.player_mut(id) {
                p.set_match_bits(p.match_bits() | STARTED);
                p.put::<u8>(PLAYED_KIND, kinds.get(at).copied().unwrap_or(0));
            }
            training_day::store_back(records, id);
        }
    }
}

/// What a man of the kick-off's eleven stands at in his +0x57 bits
/// (`FUN_006f6fc7`'s loop over the club's +0xa9a), and where the record
/// keeps his live +0x28 kind (`FUN_006364cf`).
const STARTED: u8 = 1;
const PLAYED_KIND: usize = 0x25d;
/// The record's bytes behind the live ones the kick-off clears: the
/// form it took (+0xb7) and the match's goals in the European cups and
/// the cup (+0xc5, +0xc4).
const KICK_OFF_FORM: usize = 0x272;
const CUP_GOALS: usize = 0x278;
const EUROPE_GOALS: usize = 0x279;
/// A second count of the season's cup goals (the live +0xc1), which the
/// season's close clears with the first.
const SEASON_CUP_GOALS: usize = 0x275;
/// The bit the reset lays on a man not suspended (his live +0x30, the
/// record's +0x229, nought: `FUN_00636638` loads the short at +0x18).
const UNSUSPENDED: u8 = 0x80;

/// The kick-off's reset of both squads (`FUN_006f7b67`'s loop over the
/// club's +0xb50, `FUN_006f7af1`), after their strengths read the
/// cautions of the men's last match: every man's +0x57 bits nought — or
/// [`UNSUSPENDED`] — his minutes, his kind, the match's goals and
/// assists, its scorer marks, cup and European goals and his grade, and
/// his form as it stands taken twice, the kick-off's (+0xb7) and, unless
/// the game is a friendly (+0x24 set), the one his trend is reckoned
/// against (+0x0a, the record's +0x34d). A national side's squad is its
/// club object's (`FUN_0063a88f`): an international clears the caution
/// a man brought from his club's last match.
fn kick_off_reset(m: &Match, records: &mut Records, friendly: bool) {
    for which in 0..2 {
        let squad = club_object(m, which, records).map(|t| t.players()).unwrap_or_default();
        for id in squad {
            let Some(p) = records.player_mut(id) else { continue };
            p.set_match_bits(if p.suspension() == 0 { UNSUSPENDED } else { 0 });
            p.set_minutes(0);
            p.put::<u8>(PLAYED_KIND, 0);
            p.set_last_goals(0);
            p.set_last_assists(0);
            p.set_scorer_marks(0);
            p.put::<u8>(CUP_GOALS, 0);
            p.put::<u8>(EUROPE_GOALS, 0);
            p.set_grade(0);
            let form = statistics::form_today(p).clamp(0, i32::from(u8::MAX)) as u8;
            p.put::<u8>(KICK_OFF_FORM, form);
            if !friendly {
                p.set_last_form(form);
            }
        }
    }
    for which in (0..2).filter(|&w| !is_national(m, w)) {
        keep_kick_off_lineup(records, m.ids[which * 2], m.ids[which * 2 + 1]);
    }
}

/// The club's line-up as it kicks off (+0xa9a), kept as its +0x9f0
/// (`FUN_006f7b67`), which the walk stores back into a human club's
/// extra block (`FUN_0063c908`, `DAT_00a5809a` + slot × 0x2940); the
/// team record's +0x148 holds the line-up the club object loads.
fn keep_kick_off_lineup(records: &mut Records, country: u16, number: u16) {
    const TEAM_LINEUP: usize = 0x148;
    const KEPT_LINEUP: usize = 0xa5809a - 0xa58078;
    const LINEUP_BYTES: usize = 0xaa;
    let Some(team) = records.team(country, number) else { return };
    let Some(slot) = usize::from(team.human()).checked_sub(1).filter(|&s| s < 4) else { return };
    let bytes: Vec<u8> = (0..LINEUP_BYTES).map(|k| team.get::<u8>(TEAM_LINEUP + k)).collect();
    if let Some(extra) = records.extras.get_mut(slot) {
        for (k, byte) in bytes.into_iter().enumerate() {
            extra.put::<u8>(KEPT_LINEUP + k, byte);
        }
    }
}

/// What the match leaves in each man's record of both squads as the
/// day's passes end it (`FUN_006f8e73`'s `FUN_006f8dc7` writing the
/// minutes he stood into +0x58, kept with the +0x57 bits and +0x28 kind
/// by `FUN_006364cf`): his bits as the walk's ledger has them, the
/// caution's 8 among them ([`Side::booked`]), the minutes and his kind;
/// a national side's over its club object's squad. A man sent off counts
/// it among his honours, a second yellow at [`YELLOW_RED_HONOUR`] and a
/// straight red at [`RED_HONOUR`]: the original counts at the card,
/// right behind the bit (`FUN_0070492e` in `FUN_0065a6b0`,
/// `FUN_0070497d` in `FUN_0065b2bf` and `FUN_0065b894`), whose card
/// helpers here hold the records only to read them, and nothing reads
/// the count before the match ends.
fn match_bytes(m: &Match, records: &mut Records) {
    let full = if m.flags & EXTRA != 0 { 120 } else { 90 };
    for which in 0..2 {
        let started = kick_off_eleven(m, which, records);
        let squad = club_object(m, which, records).map(|t| t.players()).unwrap_or_default();
        for id in squad {
            let (mut bits, kind, _) = live_man(m, which, &started, id, records);
            if m.sides[which].booked.contains(&id) {
                bits |= CAUTIONED;
            }
            let minutes = stood_minutes(&m.sides[which], &started, id, full);
            if let Some(p) = records.player_mut(id) {
                p.set_match_bits(bits);
                p.set_minutes(minutes);
                p.put::<u8>(PLAYED_KIND, kind);
                for (bit, at) in [(SECOND_YELLOW, YELLOW_RED_HONOUR), (STRAIGHT_RED, RED_HONOUR)] {
                    if bits & bit != 0 {
                        let mut honours = p.honours();
                        honours[at] = honours[at].wrapping_add(1);
                        p.set_honours(honours);
                    }
                }
            }
        }
    }
}

/// A man's sendings-off among his honours (R+0x2a4 and R+0x2a5).
const YELLOW_RED_HONOUR: usize = 11;
const RED_HONOUR: usize = 12;

/// The side's shooting strength the kick-off ends with (`FUN_006fad6c`
/// on +0x5c and +0x250, +0xb4): over the club's formation (+0xa9a, each
/// man's spot at +0xae6/+0xae8), a man in the striker's area (position
/// 10, `FUN_00696c00`) counts two and one on the wings or behind the
/// striker (9, 11, 12) one; under six the side shoots whole, up to eight
/// ten points less each from 150, and past that at 60.
fn shot_strength(data: &crate::data::Data, records: &Records, team: &crate::records::Team) -> i16 {
    let pitch = &data.rules.pitch;
    let club = crate::load::club_state_as_it_stands(records, team, data);
    let forward: i16 = club
        .lineup
        .on_field()
        .map(|(spot, _)| match pitch.position(spot) {
            10 => 2,
            9 | 11 | 12 => 1,
            _ => 0,
        })
        .sum();
    if forward < 6 {
        100
    } else if forward < 9 {
        forward * -10 + 0x96
    } else {
        0x3c
    }
}

/// The pre-match walk's fifth loop (`FUN_006ef296`), match by match: the
/// kick-off ([`kick_off_strengths`]), whose strength on the day and
/// cohesion each club keeps ([`kick_off_keeps`]); each side's press window, the
/// first side first ([`press_window`], `FUN_006f9656`); the computer
/// clubs' tactics against the other side by their strengths on the day
/// as the kick-off left them (club +0xdf2), the first side at home
/// (`FUN_0042c1aa` both ways, [`crate::exhibition::computer_tactics`],
/// three throws a computer side), into the team records the club objects
/// go back to; then the clubs' tactics laid over the sides — style word,
/// tilt, stance, tier (`FUN_006f7d4d`) — and three talks a side (+0x10e,
/// +0x302; a match of the kind at +0x24 takes `DAT_00b5d168`, which no
/// league match is). `FUN_0071511f` (a human club's ledger),
/// `FUN_006f94e4` and the club-object halves of `FUN_006f7d4d` — the formation copies the replica reads from
/// the record, the listed men's freshness and condition averaged into
/// +0xc0/+0xc2 — draw nothing and wait; so do the events 0xc5/0xc6 a
/// human's turn opens. A human club's tactics go to its trainer's entry
/// at `DAT_01bdd6d8` ([`keep_human_tactics`]).
pub fn kick_off_row(row: &mut [Match], records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    for m in row.iter_mut() {
        // a club abroad is the object its load fills ([`abroad_object`]),
        // lost when the loop gives it back
        let moods = load_sides(m, records, random);
        let mut abroad = [0, 1].map(|w| moods[w].and_then(|mood| abroad_object(records, data, m.ids[w * 2], m.ids[w * 2 + 1], mood)));
        let teams = [0, 1].map(|w| abroad[w].as_ref().or_else(|| records.team(m.ids[w * 2], m.ids[w * 2 + 1])));
        kick_off_strengths_of(m, teams, records, data, random);
        kick_off_reset(m, records, false);
        store_back_elevens(m, records, data);
        for which in 0..2 {
            if abroad[which].is_none() {
                kick_off_keeps(m, which, records, data);
            }
        }
        for which in 0..2 {
            press_window(m, which, records, KICK_OFF_PRESS_FROM, random);
        }
        let clubs = [0, 1].map(|w| (m.ids[w * 2] as u8, m.ids[w * 2 + 1] as i16));
        let ahead = i32::from(m.sides[0].day[0].wrapping_sub(m.sides[1].day[0]));
        let behind = i32::from(m.sides[1].day[0].wrapping_sub(m.sides[0].day[0]));
        for (which, ahead) in [(0usize, ahead), (1, behind)] {
            if abroad[which].is_some() {
                let other = records.team(m.ids[2 - which * 2], m.ids[3 - which * 2]).cloned();
                let own = abroad[which].as_mut().unwrap();
                if let Some(tactics) = crate::exhibition::computer_tactics_of(records, own, other.as_ref(), which == 0, ahead, random) {
                    tactics.lay(own);
                }
            } else {
                crate::exhibition::computer_tactics(records, clubs[which], clubs[1 - which], which == 0, ahead, random);
            }
        }
        for which in 0..2 {
            let side = &mut m.sides[which];
            if let Some(team) = abroad[which].as_ref().or_else(|| records.team(m.ids[which * 2], m.ids[which * 2 + 1])) {
                side.style = team.tactic_flags();
                side.tilt = team.style();
                side.stance = team.effort();
                side.tier = team.hardness();
                lay_fitness(side, team, records);
            }
            side.talk_max = TALKS;
            keep_human_tactics(records, m.ids[which * 2], m.ids[which * 2 + 1]);
        }
        // The loop's end gives a club abroad back (`FUN_0063df96` →
        // `FUN_0063d860`): its line-up bytes, with the 5-3-2's spots and
        // the cohesion its load laid there, stay in its record.
        for (which, team) in abroad.iter().enumerate() {
            if let Some(team) = team {
                records.set_abroad_lineup(m.ids[which * 2] as u8, m.ids[which * 2 + 1], team);
            }
        }
    }
}

/// What the fifth loop's kick-off leaves in a side's club object for its
/// store at the loop's end (`FUN_0063df96` → `FUN_0063c908`, or an
/// amateur's line-up bytes by `FUN_0063dc2d`): the strength on the day
/// (club +0xdf2, team +0x304) and the cohesion `FUN_00698006` reckons
/// after the elevens are stored back (club +0xb40, team +0x1ee). The
/// kick-off has just copied the formation to +0xa98 and set +0xa97, so
/// the twenty a changed formation costs never falls here. A national
/// side's goes to its block and waits; so does a club abroad's, whose
/// line-up bytes `FUN_0063d860` writes back.
fn kick_off_keeps(m: &Match, which: usize, records: &mut Records, data: &crate::data::Data) {
    let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
    if is_national(m, which) {
        return;
    }
    let Some(team) = records.team(country, number) else { return };
    let club = crate::load::club_state_as_it_stands(records, team, data);
    let day = records.globals.day();
    let today = records.globals.date_of(day as i16).unwrap_or_default();
    let pitch = &data.rules.pitch;
    let cohesion = if team.human() != 0 {
        crate::cohesion::of(pitch, &club, today)
    } else {
        crate::cohesion::computer(pitch, &club, today, i32::from(day))
    };
    if let Some(team) = records.team_mut(country, number) {
        team.set_day_strength(m.sides[which].day[0]);
        team.set_cohesion(cohesion as u8);
    }
}

/// The walk's fifth loop over a qualifiers' day's row (`FUN_0067d891`'s
/// matches, both sides club 200): each side is the national club the
/// original loads from its block (`FUN_0063a88f`, [`crate::national::team`]),
/// and its kick-off reads that — the strengths and the favourite's throws
/// ([`kick_off_strengths`], the will at [`crate::national::WILL`]), each
/// side's press window (`FUN_006f9656` on the block's style word,
/// pressing byte and eleven) and the computer's tactics with their three
/// throws a side (`FUN_0042c1aa`), laid over the side as
/// `FUN_006f7d4d` does. The loop's end releases both club objects into
/// their blocks (`FUN_0063df96` → `FUN_0063adba`, the tactics at club
/// +0xa8 to +0xac to the block's +0xcc to +0xd0; the passing the throws
/// set goes there at once, `FUN_0069ba78`): a nation the computer sent
/// out without its pressing word plays its next match without the press
/// window too. After the strengths the men of both squads are reset and the
/// elevens stored back as a club's are (`FUN_006f7b67`'s loop over the
/// club object's +0xb50, [`kick_off_reset`], not a friendly's; then
/// `FUN_006f6fc7`'s, [`store_back_elevens`]): a man the international
/// plays no longer stands cautioned from his club's last match.
pub fn kick_off_nations(row: &mut [Match], records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    for m in row.iter_mut() {
        let mut teams = [0, 1].map(|which| crate::national::team(records, m.ids[which * 2] as i16));
        kick_off_strengths_of(m, [teams[0].as_ref(), teams[1].as_ref()], records, data, random);
        kick_off_reset(m, records, false);
        store_back_elevens(m, records, data);
        for which in 0..2 {
            press_window_of(&mut m.sides[which], teams[which].as_ref(), records, KICK_OFF_PRESS_FROM, random);
        }
        let ahead = i32::from(m.sides[0].day[0].wrapping_sub(m.sides[1].day[0]));
        let behind = i32::from(m.sides[1].day[0].wrapping_sub(m.sides[0].day[0]));
        for (which, ahead) in [(0usize, ahead), (1, behind)] {
            let Some(own) = teams[which].as_ref() else { continue };
            let tactics = crate::exhibition::computer_tactics_of(records, own, teams[1 - which].as_ref(), which == 0, ahead, random);
            if let (Some(tactics), Some(own)) = (tactics, teams[which].as_mut()) {
                tactics.lay(own);
            }
        }
        for which in 0..2 {
            let side = &mut m.sides[which];
            if let Some(team) = &teams[which] {
                side.style = team.tactic_flags();
                side.tilt = team.style();
                side.stance = team.effort();
                side.tier = team.hardness();
                lay_fitness(side, team, records);
            }
            side.talk_max = TALKS;
            if let Some(team) = &teams[which] {
                crate::national::store_team(records, m.ids[which * 2] as i16, team);
            }
        }
    }
}

/// The club's fitness and its trainer's standing laid over the side at
/// the kick-off (`FUN_006f7d4d`): the freshness (`FUN_006ff649`) and the
/// condition (`FUN_00457e00`) of each man of its eleven and bench, summed
/// as shorts and averaged into +0xc0 and +0xc2, 50 each for a club of no
/// man; a human trainer's (club +0x8a, the team's first human) board
/// confidence (`FUN_006f7c57` → `FUN_007701b2`) at +0xc4, -1 for none.
fn lay_fitness(side: &mut Side, team: &crate::records::Team, records: &Records) {
    let men: Vec<&Player> =
        team.lineup().iter().chain(team.bench().iter()).filter(|&&id| id != 0).filter_map(|&id| records.player(id)).collect();
    side.fitness = if men.is_empty() {
        [50, 50]
    } else {
        let count = men.len() as i16;
        let sum = |of: fn(&Player) -> i16| men.iter().fold(0i16, |sum, &p| sum.wrapping_add(of(p)));
        [
            sum(crate::computer_training::fresh_percent) / count,
            sum(crate::computer_training::cond_percent) / count,
        ]
    };
    side.confidence = match usize::from(team.humans()[0]).checked_sub(1) {
        Some(slot) => crate::stock::confidence(records, slot) as i16,
        None => -1,
    };
}

/// Whether a side of the match is a national side (club 200).
fn is_national(m: &Match, which: usize) -> bool {
    m.ids[which * 2 + 1] == crate::national::TEAM as u16
}

/// The side's club object (`FUN_0063dd1c`): a national side's is its
/// block ([`crate::national::team`], loaded by `FUN_0063a88f` as a club's
/// record is), any other side's its club's record.
fn club_object(m: &Match, which: usize, records: &Records) -> Option<crate::records::Team> {
    let at = which * 2;
    if is_national(m, which) {
        return crate::national::team(records, m.ids[at] as i16);
    }
    records.team(m.ids[at], m.ids[at + 1]).cloned()
}

/// The side's club object changed and released (`FUN_0063df96`): a
/// national side's back into its block ([`crate::national::store_team`]),
/// any other side's record in place.
fn with_club_object(m: &Match, which: usize, records: &mut Records, f: impl FnOnce(&mut crate::records::Team)) {
    let at = which * 2;
    if is_national(m, which) {
        let nation = m.ids[at] as i16;
        if let Some(mut team) = crate::national::team(records, nation) {
            f(&mut team);
            crate::national::store_team(records, nation, &team);
        }
    } else if let Some(team) = records.team_mut(m.ids[at], m.ids[at + 1]) {
        f(team);
    }
}

/// A human club's tactics as `FUN_006f7d4d` leaves them for the minutes
/// (`FUN_006f7c57`, club +0x8a set): its trainer's entry among the four
/// saved objects at `DAT_01bdd6d8 + (number - 1)·0x38` takes the club's
/// tilt (+0xa8), stance (+0xa9), tier (+0xaa) and style word (+0xac),
/// and the marked match's minute lays that tilt back over the side
/// ([`national_tactic`]) — so the human plays the tactic he went in
/// with, not the one the save last kept. His standing (`FUN_007701b2`)
/// into the side's +0xc4 waits.
fn keep_human_tactics(records: &mut Records, country: u16, number: u16) {
    let Some(team) = records.team(country, number) else { return };
    let Some(slot) = team.humans()[0].checked_sub(1) else { return };
    let (tilt, stance, tier, style) = (team.style(), team.effort(), team.hardness(), team.tactic_flags());
    let Some(entry) = records.block_mut(&format!("{NATIONAL_TABLE}[{slot}]")).filter(|e| e.len() >= 6) else {
        return;
    };
    entry[0] = tilt;
    entry[1] = stance;
    entry[2] = tier;
    entry[4..6].copy_from_slice(&style.to_le_bytes());
}

/// The talks a side may hold in a match (+0x10e/+0x302).
const TALKS: i16 = 3;
/// The places of the formation whose men can carry the press
/// (`FUN_006f9656`: +0xa9a's shorts 5 to 10), the bits of the man's good
/// word that make him one (+0xc & 0x102) and the condition and freshness
/// he must stand past.
const PRESS_PLACES: std::ops::Range<usize> = 5..11;
const PRESS_WORD: u16 = 0x102;
const PRESS_FIT: i16 = 40;
/// The press window's first minute from the walk's start.
const KICK_OFF_PRESS_FROM: u8 = 5;

/// A side's press window (`FUN_006f9656`, the clock nought from the
/// walk's start): both bytes cleared; a club pressing (its style bit
/// 0x10) counts its pressing byte (club +0x9f, `FUN_00698b3d(-1)`) and
/// each man on the places 5 to 10 with the good word's 0x102 who stands
/// past forty in condition (`FUN_00457e00`) and in freshness
/// (`FUN_006ff649`); past two, +0x3b takes a throw of twenty from the
/// fifth minute (the 45th once the clock runs) and +0x3c five minutes
/// past it for each beyond two. The minute's test (`FUN_006f9788`) asks
/// for a minute at most +0x3b and at least +0x3c, so the window the walk
/// lays never opens.
fn press_window(m: &mut Match, which: usize, records: &Records, from: u8, random: &mut Random) {
    let team = records.team(m.ids[which * 2], m.ids[which * 2 + 1]);
    press_window_of(&mut m.sides[which], team, records, from, random);
}

/// [`press_window`] over a club object the caller holds.
fn press_window_of(side: &mut Side, team: Option<&crate::records::Team>, records: &Records, from: u8, random: &mut Random) {
    side.press_to = 0;
    side.press_from = 0;
    let Some(team) = team else { return };
    if team.tactic_flags() & PRESS_BIT == 0 {
        return;
    }
    let lineup = team.lineup();
    let mut count = i16::from(team.pressing());
    for &id in &lineup[PRESS_PLACES] {
        let Some(p) = (id != 0).then(|| records.player(id)).flatten() else { continue };
        if p.good() & PRESS_WORD != 0
            && crate::computer_training::cond_percent(p) > PRESS_FIT
            && crate::computer_training::fresh_percent(p) > PRESS_FIT
        {
            count += 1;
        }
    }
    if count > 2 {
        side.press_to = random.below(20) as u8 + from;
        side.press_from = side.press_to.wrapping_add(((count - 2) * 5) as u8);
    }
}

/// The building kind of an airfield, its record's first dword
/// (`DAT_01c8b498`, the 57th of the grounds' types).
const AIRFIELD: i16 = 57;

/// Whether a club's cached grounds hold a finished airfield of its own
/// (`FUN_007be73d` over the ten keys at `DAT_008ef358`, then
/// `FUN_007be6bd`: an entry in use, on its land, no week of building
/// left).
fn has_airfield(records: &Records, country: u16, number: u16) -> bool {
    let Some(grounds) = crate::grounds::Grounds::of(records, country as u8, number as i16) else {
        return false;
    };
    (0..crate::grounds::ENTRIES).rev().map(|k| grounds.entry(k)).any(|e| {
        e.used && e.owned && e.weeks == 0 && e.kind == AIRFIELD
    })
}

/// Whether the match is played on the side's own ground (`FUN_006782aa`
/// on the row's +0x28: nation byte and number).
fn at_home(m: &Match, which: usize) -> bool {
    m.home_nation == m.ids[which * 2] as u8 && m.home_id == m.ids[which * 2 + 1] & 0xff
}

/// Both sides' men entered for the match (`FUN_00658cfb`, the sixth
/// loop's first call): the formation's eighteen places — eleven and the
/// bench, club +0xa9a — copied into +0x156/+0x34a as listed, the first
/// side's place before the second's, and for each listed man his part at
/// +0x17a/+0x36e — his strength (`FUN_006a144e`) on the kind of his
/// spot (`FUN_00696cc5` over +0xae6/+0xae8), a reserve's on his own
/// position (live +3), a hundredfold — and a throw of a hundred whether
/// he has an off day: past his live +0x09 (record +0x27d) five times and
/// fifty the part is seventy times his strength, and a second side's man
/// with the first trait word's 0x800 (live +0x10) not on an off day
/// stands at eighty. Each place's grade byte enters at 0x23
/// ([`Side::grades`]), his condition at +0x1f8 ([`Side::conditions`]).
/// A national side's club object is its block ([`crate::national::team`]),
/// whose eleven and bench the qualifiers' fourth loop laid.
fn enter_sides(m: &mut Match, records: &Records, data: &crate::data::Data, random: &mut Random) {
    enter_men(m, records, data, &mut || random.below(100));
}

/// [`enter_sides`] over a run of throws, one a listed man.
fn enter_men(m: &mut Match, records: &Records, data: &crate::data::Data, throw: &mut dyn FnMut() -> u32) {
    let pitch = &data.rules.pitch;
    let nations = [0, 1].map(|which| {
        is_national(m, which).then(|| crate::national::team(records, m.ids[which * 2] as i16)).flatten()
    });
    let teams = [0, 1].map(|which| match &nations[which] {
        Some(team) => Some(team),
        None if is_national(m, which) => None,
        None => records.team(m.ids[which * 2], m.ids[which * 2 + 1]),
    });
    let listed = teams.map(|team| {
        let mut ids = [0u16; LEDGER_SLOTS];
        if let Some(team) = team {
            for (slot, id) in ids.iter_mut().zip(team.lineup().into_iter().chain(team.bench())) {
                *slot = id;
            }
        }
        ids
    });
    let spots = teams.map(|team| team.map_or([[0; 2]; 11], |t| t.spots()));
    for slot in 0..LEDGER_SLOTS {
        for which in 0..2 {
            let id = listed[which][slot];
            m.sides[which].entries[slot] = id;
            m.sides[which].grades[slot] = GRADE_ENTERED;
            m.sides[which].parts[slot] = 0;
            let Some(p) = (id != 0).then(|| records.player(id)).flatten() else { continue };
            let kind = match spots[which].get(slot) {
                Some(&[x, y]) => pitch.kind_under((x, y)),
                None => p.positions()[0],
            };
            let strength = pitch.strength_at(&crate::load::player(records, p), crate::load::fitness(p), kind) as i16;
            m.sides[which].conditions[slot] = crate::lineup::condition(crate::load::fitness(p)) as u8;
            let off = throw() as i32 > i32::from(p.get::<u8>(STEADINESS)) * 5 + 50;
            let percent = if off {
                OFF_DAY
            } else if which == 1 && p.traits()[0] & AWAY_TRAIT != 0 {
                AWAY_PART
            } else {
                100
            };
            m.sides[which].parts[slot] = strength.wrapping_mul(percent);
        }
    }
}

/// The record byte behind the live man's +0x09 the off day's throw
/// reads, 0 to 10 (`FUN_00636638` copies it), and the strength an off
/// day leaves, of a hundred; the first trait word's bit (live +0x10) that
/// sets a second side's man at eighty.
const STEADINESS: usize = 0x27d;
const OFF_DAY: i16 = 70;
const AWAY_TRAIT: u16 = 0x800;
const AWAY_PART: i16 = 80;

/// The base percent a side loses on a foe's record against it: a tally
/// from eight on takes the second side's to 96 of a hundred, from five
/// to 98; under minus five the first side's to 96, under minus two 98
/// (`FUN_006ef296` over `FUN_0040c5e0`).
const TALLY_STEPS: [(i16, usize, i16); 4] = [(8, 1, 96), (5, 1, 98), (-6, 0, 96), (-3, 0, 98)];
/// A side whose foe flew in on its own airfield plays at 95 of a hundred.
const FLOWN_IN: i16 = 95;

/// What an incited club plays at (`FUN_006ef296`: +0x78/+0x26c := 0x78).
const INCITED_STRENGTH: i16 = 120;
/// The most incited clubs the walk keeps (`auStack_74c`'s four).
const INCITED_MOST: usize = 4;

/// The clubs the humans incited from the black cash box, gathered before
/// the pre-match walk's sixth loop (`FUN_006ef296` walking the humans in
/// their order, `FUN_006a421a` up to `DAT_00b5cbce`): each whose flags
/// (object +0xf8, record +0x1a8) carry [`crate::illegal::INCITED_DONE`]
/// gives the club he named (object +0x106 its country's byte, +0x108 its
/// number; record +0x1b6), four at most, and has the bit cleared. The
/// original clears it on the manager object without writing it back
/// (`FUN_006a4f9e`), and the human's own league match clears every bit
/// (`FUN_006f94a2`).
fn incited_clubs(records: &mut Records) -> Vec<(u8, u16)> {
    let order = records.globals.order();
    let humans = usize::from(records.globals.humans()).min(order.len());
    let mut clubs = Vec::new();
    for &human in &order[..humans] {
        let Some(m) = usize::try_from(human - 1).ok().and_then(|i| records.managers.get_mut(i)) else { continue };
        let flags = m.illegal_closed();
        if flags & crate::illegal::INCITED_DONE == 0 {
            continue;
        }
        if clubs.len() < INCITED_MOST {
            let [country, number] = m.incited();
            clubs.push((country as u8, number));
        }
        m.set_illegal_closed(flags & !crate::illegal::INCITED_DONE);
    }
    clubs
}

/// The pre-match walk's sixth loop (`FUN_006ef296`), match by match:
/// a marked match (+0x474) first draws the stations its human sides'
/// reports name ([`crate::report::stations`], `FUN_006fc8c6`, the home
/// side first); the men entered ([`enter_sides`]); the base percents at
/// +0x78/+0x26c bent by the first club's record against the second
/// ([`crate::opponent::home_tally`], [`TALLY_STEPS`]) and by a visitor's
/// airfield ([`has_airfield`]: a side away from its ground that has one
/// takes the other side's to [`FLOWN_IN`]); on the match the listing
/// marked for the doping control (+0x460) both sides have their men
/// picked, the first side first ([`crate::doping_control::pick`],
/// `FUN_005dad80`); a marked match's extras ([`marked_extras`]); then
/// the first half's added time (`FUN_0040bc1b`) on the 45th minute as the
/// half's end, the minute-up flag cleared. Before the tally, a club a
/// human incited from the black cash box starts at 120 ([`incited_clubs`],
/// `FUN_006782aa`); the home club's gate (`FUN_00678021`), the human manager's man at
/// +0x74/+0x268 (`FUN_0069c1a2`), `FUN_006fb1d1` and a league match's
/// bonus at +0x244/+0x438 — club +0xb0, a word the team record does not
/// keep — draw nothing and wait; the sides' injury windows stand
/// ([`injury_windows`]); a European tie's and a national cup
/// tie's bonus and the sides' spirit by it stand ([`european_bonus`]). What the marked matches tell
/// the human clubs comes back.
pub fn ready_row(
    row: &mut [Match],
    records: &mut Records,
    data: &crate::data::Data,
    random: &mut Random,
) -> Vec<crate::event_text::Posted> {
    let mut posted = Vec::new();
    let incited = incited_clubs(records);
    // the marked matches so far (`local_108`)
    let mut ties = 0u16;
    for m in row.iter_mut() {
        load_sides(m, records, random);
        if m.nat_bits != 0 {
            let sides = [0, 1].map(|w| (m.ids[w * 2] as u8, m.ids[w * 2 + 1] as i16));
            let drawn = [m.nat_bits & 1 != 0, m.nat_bits & 2 != 0];
            m.stations = Some(crate::report::stations(records, sides, drawn, random));
        }
        enter_sides(m, records, data, random);
        for &(country, number) in &incited {
            for which in 0..2 {
                if m.ids[which * 2] as u8 == country && m.ids[which * 2 + 1] as u8 as u16 == number {
                    m.sides[which].strength = INCITED_STRENGTH;
                }
            }
        }
        let teams = [0, 1].map(|w| records.team(m.ids[w * 2], m.ids[w * 2 + 1]));
        let tally = match teams {
            [Some(a), Some(b)] => crate::opponent::home_tally(records, a, b),
            _ => 0,
        };
        let step = TALLY_STEPS
            .iter()
            .find(|&&(by, _, _)| if by > 0 { tally >= by } else { tally <= by });
        if let Some(&(_, which, pct)) = step {
            let s = &mut m.sides[which].strength;
            *s = (i32::from(*s) * i32::from(pct) / 100) as i16;
        }
        for (us, them) in [(0usize, 1usize), (1, 0)] {
            if !at_home(m, us) && has_airfield(records, m.ids[us * 2], m.ids[us * 2 + 1]) {
                let s = &mut m.sides[them].strength;
                *s = (i32::from(*s) * i32::from(FLOWN_IN) / 100) as i16;
            }
        }
        tv_money(m, records);
        if m.kind & 0x7f00_0000 == EUROPEAN_KIND {
            for which in 0..2 {
                european_bonus(m, which, records, false);
            }
        } else if m.kind & 0x7f00_0000 == CUP_KIND {
            for which in 0..2 {
                european_bonus(m, which, records, true);
            }
        }
        if m.doping {
            for which in 0..2 {
                let men = crate::doping_control::pick(records, m.ids[which * 2], m.ids[which * 2 + 1], random);
                for (slot, id) in m.picked[which].iter_mut().zip(men) {
                    *slot = id;
                }
            }
        }
        if m.nat_bits != 0 {
            m.nat_bits |= ties << 4;
            ties += 1;
            marked_extras(m, records, data, random, &mut posted);
        }
        injury_windows(m, records);
        m.ends_at = added_time(m, random) + 45;
        m.flags &= !MINUTE_UP;
    }
    posted
}

/// The clubs' TV money of the season (club +0x240), and what a game
/// brings: a league game of the first or the second level
/// (`DAT_00a3b350`, `DAT_00a3b380`), a national cup tie from its stage
/// four on by the row its clubs' levels pick (`DAT_008a6fc0`, thousands;
/// the row before the first is the table's head, never read).
const TELEVISION: usize = 0x240 + crate::finances::CLUB_TO_TEAM;
const TV_FIRST: i32 = 400_000;
const TV_SECOND: i32 = 80_000;
const CUP_TV: [[i16; 4]; 4] = [[125, 450, 750, 1250], [150, 500, 800, 1250], [175, 550, 850, 1250], [250, 650, 1000, 1250]];
const CUP_TV_FROM: i16 = 4;
/// The clubs' fans' class and table place (club +0xec, +0x109).
const FANS_CLASS: usize = 0x11c;
const TABLE_PLACE: usize = 0x132;
/// Below this sum of places a game counts as one at the table's head.
const TOP_PLACES: u32 = 7;
/// A league that played more matchdays than this is shown.
const TV_FROM_MATCHDAY: i16 = 5;
/// The share the TV takes (+0x60e of the human clubs' reports) is
/// capped here.
const TV_SHARE_MOST: i16 = 0x50;

/// The matchdays a league played (`FUN_006927b3`): the league object's
/// +0x66 below the sixth level of a country played, nought for one not
/// played, eighteen from the sixth level on.
fn league_matchdays(records: &Records, country: u16, level: u8) -> i16 {
    if level >= 6 {
        return 0x12;
    }
    if !records.globals.played(country as i16) {
        return 0;
    }
    crate::opponent::League::of(records, country, level).map_or(0, |l| l.played() as i16)
}

/// A game's TV money (`FUN_006fb1d1`, the walk's sixth loop after the
/// human managers' men), for a game not of the day's own list (+0x24).
/// For a league game, a European, national cup, supercup or club world
/// cup tie the share the TV takes: each side's eight less its fans'
/// class and its table place — three and three for a country not
/// played (`FUN_00675590`) —, the first two summed thrice and ten more,
/// the places' shortfall from forty halved on top, eighty at most. A
/// league game after the league's fifth matchday where the places sum
/// under seven brings both clubs the first level's or the second's sum
/// by the first club's level. A national cup tie at the table's head
/// brings both the first level's sum when the first club plays there;
/// from stage four the row of its levels (each at most two) decides
/// instead — two apart, or one apart with the first club at two, the
/// first row; level with each other the fourth, third or first by that
/// level; else the fourth. The sums stand on the match (+0x140, +0x334)
/// and the share in the human clubs' reports.
fn tv_money(m: &mut Match, records: &mut Records) {
    if m.exhibition {
        return;
    }
    let kind = m.kind & 0x7f00_0000;
    let (league, cup) = (kind == 0, kind == CUP_KIND);
    let mut paid = [0i32; 2];
    let mut share = 0i16;
    if league || cup || [EUROPEAN_KIND, 0x3000_0000, 0x6000_0000].contains(&kind) {
        let side = |w: usize| {
            let (country, number) = (m.ids[w * 2], m.ids[w * 2 + 1]);
            let team = records.team(country, number);
            let byte = |at: usize| team.map_or(0, |t| t.get::<u8>(at));
            let (level, place) = (team.map_or(0, |t| t.level()), byte(TABLE_PLACE));
            let shown = if records.globals.played(country as i16) {
                (8 - i16::from(byte(FANS_CLASS)), i16::from(place))
            } else {
                (3, 3)
            };
            (country, level, u32::from(place), shown)
        };
        let (home, away) = (side(0), side(1));
        share = ((home.3.0 + away.3.0) * 3 + 10 + (0x28 - home.3.1 - away.3.1) / 2).min(TV_SHARE_MOST);
        let top = home.2 + away.2 < TOP_PLACES;
        if league {
            if league_matchdays(records, home.0, home.1) > TV_FROM_MATCHDAY && top {
                let sum = match home.1 {
                    0 => TV_FIRST,
                    1 => TV_SECOND,
                    _ => 0,
                };
                paid = [sum; 2];
                book_tv(records, m, paid);
            }
        } else if cup {
            let (a, b) = (i16::from(home.1.min(2)), i16::from(away.1.min(2)));
            let mut row = 0;
            if top {
                if home.1 == 0 {
                    paid = [TV_FIRST; 2];
                }
            } else {
                row = match (a - b).abs() {
                    2 => 1,
                    1 if a == 2 => 1,
                    0 => [3, 2, 1][a as usize],
                    _ => 3,
                };
            }
            if m.stage >= CUP_TV_FROM {
                let sum = i32::from(CUP_TV[row][(m.stage - CUP_TV_FROM) as usize % 4]) * 1000;
                paid = [sum; 2];
            }
            book_tv(records, m, paid);
        }
    }
    m.tv = paid;
    m.tv_share = share as u8;
}

fn book_tv(records: &mut Records, m: &Match, paid: [i32; 2]) {
    for w in 0..2 {
        if let Some(t) = records.team_mut(m.ids[w * 2], m.ids[w * 2 + 1]) {
            t.put::<i32>(TELEVISION, t.get::<i32>(TELEVISION).wrapping_add(paid[w]));
        }
    }
}

/// The pitch wear (the stadium's +0x68, `FUN_00638335`'s copy) past
/// which the ground's owner is hurt more often.
const WORN_PITCH: u8 = 0x14;

/// Each side's injury window (+0x462/+0x463, `FUN_006ef296` after the
/// foul picks): its injury candidates ([`injury_candidates`],
/// `FUN_00767686`) in tens — eleven men unhurt stand 110, a window of
/// eleven —, the first side's a tenth wider when it owns the ground
/// (`FUN_006782aa` on +0x28) and its pitch is worn past twenty. A
/// foreign club's ground (`DAT_01a3af38`'s +0x88) is not read: no lift.
fn injury_windows(m: &mut Match, records: &Records) {
    for which in 0..2 {
        let candidates = injury_candidates(&pitch_eleven(m, which, records), records).len();
        m.injury_window[which] = (candidates / 10) as u8;
    }
    let (country, number) = (m.ids[0], m.ids[1]);
    let wear = crate::stadium::subs(records, country as u8, number).and_then(|subs| subs.first().map(|s| s.wear()));
    if at_home(m, 0) && wear.is_some_and(|w| w > WORN_PITCH) {
        m.injury_window[0] = (u32::from(m.injury_window[0]) * 11 / 10) as u8;
    }
}

/// A club's European cup bonus a man and game (club +0x4cc), its
/// national cup's (club +0x4c8), and the money unit their expectation is
/// reckoned in (`DAT_00a3b420`).
const CUP_BONUS: usize = 0x4cc + crate::finances::CLUB_TO_TEAM;
const NATIONAL_CUP_BONUS: usize = 0x4c8 + crate::finances::CLUB_TO_TEAM;
const MONEY_UNIT: i32 = 10;

/// A European tie's bonus and the side's spirit by it (`FUN_006faead`,
/// the walk's sixth loop for the kind 0x50000000): what the squad
/// expects, its men's appearance bonus (record +0x152) summed, times
/// ten and three more for each stage past the first (+0x26), in tens,
/// a man's share; a computer club (no human at +0x8a/+0x8b) offers just
/// that as its cup bonus (club +0x4cc). The side plays for the club's
/// special bonus (+0xb0, a human's) and the cup bonus (+0x244/+0x438),
/// and its mental byte (+0x7a/+0x26e) stands by how that meets the
/// expectation: twice it or more 1, at least it 2, under a half 3,
/// under a fifth 4, else nought. A squad of none plays for nothing, at
/// 3. A national cup's tie (`FUN_006fb03f`, `national`) reckons the
/// same on the club's cup bonus (club +0x4c8), only past twice the
/// expectation 1 and past it 2.
fn european_bonus(m: &mut Match, which: usize, records: &mut Records, national: bool) {
    let field = if national { NATIONAL_CUP_BONUS } else { CUP_BONUS };
    let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
    let Some(team) = records.team(country, number) else { return };
    let squad = team.players();
    if squad.is_empty() {
        m.bonus[which] = 0;
        m.sides[which].mental = 3;
        return;
    }
    let sum = squad.iter().filter_map(|&id| records.player(id)).fold(0i32, |a, p| a.wrapping_add(i32::from(p.appearance_bonus())));
    let stage = (i32::from(m.stage) - 1) * 3 + 10;
    let expected = (sum.wrapping_mul(stage).wrapping_mul(MONEY_UNIT) / squad.len() as i32).max(0);
    let computer = team.humans() == [0, 0];
    let special = usize::from(team.human()).checked_sub(1).and_then(|x| records.extras.get(x)).map_or(0, |x| x.special_bonus());
    let Some(team) = records.team_mut(country, number) else { return };
    if computer {
        team.put::<i32>(field, expected);
    }
    let bonus = special.wrapping_add(team.get::<i32>(field));
    m.bonus[which] = bonus;
    let side = &mut m.sides[which];
    side.mental = 0;
    if expected > 0 {
        let ratio = (f64::from(bonus) / f64::from(expected)) as f32;
        let past = |by: f32| if national { ratio > by } else { ratio >= by };
        side.mental = if past(2.0) {
            1
        } else if past(1.0) {
            2
        } else if f64::from(ratio) < 0.2 {
            4
        } else if f64::from(ratio) < 0.5 {
            3
        } else {
            0
        };
    }
}

/// The perimeter boards a match record keeps (+0x478), two rows of
/// eight whose last place closes the row.
const BOARDS: usize = 16;
const BOARD_ROW: usize = 8;
const BOARD_END: i16 = 999;
/// The sponsors who took a club's boards (club +0x530, fourteen entries
/// of eight bytes: the sponsor, whether he took any, how many).
const BOARD_SPONSORS: usize = 0x530 + crate::finances::CLUB_TO_TEAM;
const BOARD_SPONSOR: usize = 8;
const BOARD_SPONSOR_COUNT: usize = 14;
/// The sponsors of a country, a board drawn among them.
const SPONSORS: u32 = 40;

/// The perimeter boards the stadium shows (`FUN_006fa813` on +0x478 with
/// the home club): a club of a country the game does not follow
/// (`FUN_00676c03`) shows seven sponsors drawn from forty, the second row
/// the same; else its sponsors in their order, each as often as the
/// boards he took, stepping over the rows' ends, and every place of the
/// first fourteen still empty a sponsor of its country drawn (the
/// country's slot times forty, one on). Both rows end at 999.
fn boards(records: &Records, (country, number): (u16, u16), random: &mut Random) -> [i16; BOARDS] {
    let mut boards = [0i16; BOARDS];
    if !records.globals.played(country as i16) {
        for k in 0..BOARD_ROW - 1 {
            boards[k] = random.below(SPONSORS) as i16 + 1;
            boards[k + BOARD_ROW] = boards[k];
        }
    } else {
        let mut at = 0;
        if let Some(team) = records.team(country, number) {
            'sponsors: for e in 0..BOARD_SPONSOR_COUNT {
                let entry = BOARD_SPONSORS + e * BOARD_SPONSOR;
                if team.get::<u8>(entry + 1) == 0 {
                    continue;
                }
                for _ in 0..team.get::<u8>(entry + 2) {
                    boards[at] = i16::from(team.get::<u8>(entry));
                    at += if (at + 1) % BOARD_ROW == BOARD_ROW - 1 { 2 } else { 1 };
                    if at >= BOARDS {
                        break 'sponsors;
                    }
                }
            }
        }
        let first = i16::from(records.countries.slot(usize::from(country))) * SPONSORS as i16 + 1;
        for board in &mut boards[..BOARDS - 2] {
            if *board == 0 {
                *board = first + random.below(SPONSORS) as i16;
            }
        }
    }
    boards[BOARD_ROW - 1] = BOARD_END;
    boards[BOARDS - 1] = BOARD_END;
    boards
}

/// The attitude a computer club's side goes into a marked match with.
const COMPUTER_ATTITUDE: i16 = 2;
/// The low bits of a human's difficulty (`FUN_006a64c7`).
const DIFFICULTY: u16 = 0x7f;
/// The goals a forfeited match gives the full side, the popularity and
/// the board's confidence the short side's staff lose (`FUN_00418065`
/// with -10 four times).
const FORFEIT_GOALS: i16 = 3;
const FORFEIT_STANDING: i32 = -10;
/// The flags a forfeit raises beside its end: the home side short, the
/// away side short.
const SHORT_HOME: u8 = 4;
const SHORT_AWAY: u8 = 2;
/// Fewer men than this in a formation forfeit the match
/// (`FUN_006f6bd0`).
const FEWEST_MEN: usize = 7;
/// What a man promised a regular place costs his club each match he may
/// play and stands outside the eleven (`DAT_00a3b37c`), booked with the
/// players' salaries (club +0x284).
const IDLE_REGULAR_FEE: i32 = 100_000;
const PLAYER_SALARIES: usize = 0x284 + crate::finances::CLUB_TO_TEAM;
/// From this league matchday on a bench man who has not played a league
/// match yet may complain (`FUN_0060f6a0`, the kind above 10), one in
/// five hundred; a man with the second trait's bit 0x100 never does.
const BENCH_FROM: u32 = 10;
const BENCH_COMPLAINS: u32 = 500;
const BENCH_CONTENT: u16 = 0x100;
const BENCH_EVENT: u16 = 0x60;
const BENCH_TEXT: u16 = 0x39f;

/// A marked match's extras in the walk's sixth loop (`FUN_006ef296`
/// on +0x474 nonzero, after the doping control): its number among the
/// day's marked ones in +0x474's bits 4 to 7 ([`ready_row`]); both
/// sides' surnames for the live display ([`twin_names`],
/// `FUN_0070c334`); the regular places ([`idle_regulars`],
/// `FUN_006f6e86`, the first club then the second); both human clubs'
/// men of the match emptied ([`crate::interview::clear_men`],
/// `FUN_006faba0`, a club with a human trainer or manager); a side whose
/// formation stands fewer than seven men forfeits ([`forfeit`],
/// `FUN_006f6bd0`); the perimeter boards ([`boards`], `FUN_006fa813`,
/// the first club); each side's attitude — a computer club's two, a
/// human's his difficulty's low bits (`FUN_006a64c7`), and the man he
/// bribed of the other side where his flags hold the bribe
/// ([`crate::illegal::PLAYER_BRIBED`]); and after the bonus each marked
/// side's bench ([`bench_warmers`], `FUN_0060f6a0`). The national
/// call-ups of the walk's third loop (`FUN_0062fdc9`, which fills a
/// computer club's squad under sixteen, and `FUN_0062f5d9` for a club of
/// a country not followed) and the live display's names and marks
/// (0x1bdd7d8 on) wait.
fn marked_extras(
    m: &mut Match,
    records: &mut Records,
    data: &crate::data::Data,
    random: &mut Random,
    posted: &mut Vec<crate::event_text::Posted>,
) {
    let clubs = [0, 1].map(|w| (m.ids[w * 2], m.ids[w * 2 + 1]));
    for which in 0..2 {
        let eleven = records.team(clubs[which].0, clubs[which].1).map(|t| t.lineup());
        m.sides[which].twin_names = eleven.map_or(0, |e| twin_names(records, &e));
    }
    for which in 0..2 {
        idle_regulars(m, which, records, data);
    }
    for (country, number) in clubs {
        let humans = records.team(country, number).map_or([0; 2], |t| t.humans());
        if humans != [0; 2] {
            crate::interview::clear_men(records, (country as u8, number as i16));
        }
    }
    forfeit(m, records);
    m.boards = boards(records, clubs[0], random);
    for which in 0..2 {
        let trainer = records.team(clubs[which].0, clubs[which].1).map_or(0, |t| t.humans()[0]);
        let side = &mut m.sides[which];
        match usize::from(trainer).checked_sub(1).and_then(|i| records.managers.get(i)) {
            None => side.attitude = COMPUTER_ATTITUDE,
            Some(manager) => {
                side.attitude = (manager.difficulty() & DIFFICULTY) as i16;
                if manager.illegal_closed() & crate::illegal::PLAYER_BRIBED != 0 {
                    side.bribed = manager.bribe_target();
                }
            }
        }
    }
    for which in 0..2 {
        if m.nat_bits & (1 << which) != 0 {
            posted.extend(bench_warmers(m, records, clubs[which], random));
        }
    }
}

/// The places of a club's eleven whose man's surname an earlier man of
/// the eleven carries (`FUN_0070c334`, by the names' text).
fn twin_names(records: &Records, eleven: &[u16]) -> u16 {
    let mut seen: Vec<&str> = Vec::new();
    let mut twins = 0;
    for (place, &id) in eleven.iter().enumerate().take(11) {
        let Some(p) = (id != 0).then(|| records.player(id)).flatten() else { continue };
        let surname = records.name(p.last_name());
        if seen.contains(&surname) {
            twins |= 1 << place;
        }
        seen.push(surname);
    }
    twins
}

/// The men of a human club's squad promised a regular place
/// ([`crate::contract::REGULAR_PLACE`]) who stand outside the eleven and
/// may play ([`crate::autolineup::may_play`], `FUN_0069692b`): each costs
/// the club [`IDLE_REGULAR_FEE`] and counts at the side's +0x1f2
/// (`FUN_006f6e86`; a national side's, club +0x103 at 200, none).
fn idle_regulars(m: &mut Match, which: usize, records: &mut Records, data: &crate::data::Data) {
    let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
    let Some(team) = records.team(country, number) else { return };
    if team.humans()[0] == 0 || national_side(number) {
        return;
    }
    let eleven = team.lineup();
    let idle = team
        .players()
        .into_iter()
        .filter_map(|id| records.player(id))
        .filter(|p| {
            p.terms() & crate::contract::REGULAR_PLACE != 0
                && !eleven.contains(&p.id())
                && crate::autolineup::may_play(&crate::load::status(records, &data.rules.medical, p))
        })
        .count() as i32;
    if idle == 0 {
        return;
    }
    m.sides[which].idle_regulars += idle as i16;
    if let Some(team) = records.team_mut(country, number) {
        team.put::<i32>(PLAYER_SALARIES, team.get::<i32>(PLAYER_SALARIES).wrapping_add(idle * IDLE_REGULAR_FEE));
    }
}

/// A marked match a side's formation cannot stand (`FUN_006f6bd0`, fewer
/// than seven of the eleven's places filled) ends before its first
/// minute, three to nought for the other side — nought to nought when
/// both stand short —, its flags raising the end and the short sides,
/// and the short side's trainer and manager lose ten with the public,
/// the fans and the media and ten of the board's confidence
/// (`FUN_00418065`, [`crate::exhibition::move_standing`]).
fn forfeit(m: &mut Match, records: &mut Records) {
    let sides = [0, 1].map(|w| (m.ids[w * 2] as u8, m.ids[w * 2 + 1] as i16));
    let short = [0, 1].map(|w| {
        records
            .team(m.ids[w * 2], m.ids[w * 2 + 1])
            .map_or(0, |t| t.lineup().iter().filter(|&&id| id != 0).count())
            < FEWEST_MEN
    });
    let (flags, goals) = match short {
        [true, true] => (SHORT_HOME | SHORT_AWAY, [0, 0]),
        [true, false] => (SHORT_HOME, [0, FORFEIT_GOALS]),
        [false, true] => (SHORT_AWAY, [FORFEIT_GOALS, 0]),
        [false, false] => return,
    };
    m.flags |= FINISHED | flags;
    m.goals = goals;
    for (club, _) in sides.into_iter().zip(short).filter(|&(_, s)| s) {
        crate::exhibition::move_standing(records, club, [FORFEIT_STANDING; 3], FORFEIT_STANDING);
    }
}

/// A marked side's bench before a league match from the eleventh
/// matchday on (`FUN_0060f6a0`): each of its seven bench men in turn
/// (club +0xab0) who has played no league match this season (live +0x54,
/// record +0x253) and lacks the second trait's 0x100 throws five hundred;
/// the first to throw nought complains to his club, which ends the bench.
fn bench_warmers(
    m: &Match,
    records: &Records,
    (country, number): (u16, u16),
    random: &mut Random,
) -> Option<crate::event_text::Posted> {
    if m.kind & 0x7f00_0000 != 0 || m.kind <= BENCH_FROM {
        return None;
    }
    let team = records.team(country, number)?;
    for id in team.bench() {
        let Some(p) = (id != 0).then(|| records.player(id)).flatten() else { continue };
        if p.league_matches() == 0 && p.traits()[1] & BENCH_CONTENT == 0 && random.below(BENCH_COMPLAINS) == 0 {
            return Some(crate::event_text::Posted {
                club: (country, number),
                code: BENCH_EVENT,
                text: BENCH_TEXT,
                fill: crate::event_text::Fill::Named(id),
            });
        }
    }
    None
}

/// The day's whole pre-match walk (`FUN_006ef296`) over a row the day
/// lists: [`pre_match`]'s loops, the line-ups ([`line_up_row`]), the
/// kick-off and tactics ([`kick_off_row`]) and the men and added time
/// ([`ready_row`]), and what it told the human clubs.
pub fn pre_match_walk(
    row: &mut [Match],
    records: &mut Records,
    data: &crate::data::Data,
    random: &mut Random,
) -> Vec<crate::event_text::Posted> {
    pre_match(row, Some(records), random);
    crowd_row(row, records, data, random);
    line_up_row(row, records, data);
    interview_rolls(row, records, random);
    kick_off_row(row, records, data, random);
    let posted = ready_row(row, records, data, random);
    // the info page's tip reads it (`CInfoseiteProminententip`)
    records.celebrity_tip = celebrity_tip(row, records, random);
    posted
}

/// The celebrity's tip on the humans' matches, drawn as the walk's last
/// step once every match stands ready (`FUN_004cbf59` from
/// `FUN_006ef296` at 0x6f0ea8; `CInfoseiteProminententip` shows it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CelebrityTip {
    /// The celebrity's country (`DAT_008ec6ea`) and which of its twenty
    /// (`DAT_008ec6ec`).
    pub country: i16,
    pub celebrity: u32,
    /// Each tipped match's ids (`DAT_008ec6f0..`) and the goals tipped
    /// for its sides (`DAT_008ec710`, `DAT_008ec718`).
    pub tips: Vec<([u16; 4], [i16; 2])>,
}

/// Seven times in ten, or always without further countries, the main
/// country's celebrity (`DAT_00b5cbb0`), else one of a further country,
/// picked among `DAT_00b5cbae` by the countries' key (`DAT_00ae5d8e`);
/// then each match marked at +0x474 (a human's club, a national side)
/// gets ninety throws below a thousand: under 24 and twice the levels'
/// gap (club +0x105, at most 2, the away side's less the home side's) a
/// home goal, above 972 less that an away goal, and a one-leg tie that
/// must be won (+0x20 bit 0x80000 without the second leg) breaks a draw
/// for the home side.
pub fn celebrity_tip(row: &[Match], records: &Records, random: &mut Random) -> CelebrityTip {
    let globals = &records.globals;
    let more = globals.more_count();
    let country = if random.below(10) < 7 || more == 0 {
        globals.main_country()
    } else {
        records.countries.ranking_key(random.below(u32::try_from(more).unwrap_or(0)) as usize)
    };
    let celebrity = random.below(0x14);
    let level = |nation: u16, id: u16| records.team(nation, id).map_or(0, |t| i16::from(t.level().min(2)));
    let mut tips = Vec::new();
    for m in row.iter().filter(|m| m.nat_bits != 0) {
        let gap = level(m.ids[2], m.ids[3]) - level(m.ids[0], m.ids[1]);
        let (mut home, mut away) = (0, 0);
        for _ in 0..0x5a {
            let roll = random.below(1000) as i16;
            if roll < gap * 2 + 0x18 {
                home += 1;
            }
            if gap * -2 + 0x3cc < roll {
                away += 1;
            }
        }
        if m.kind & (TWO_LEGS | MAY_EXTRA) == MAY_EXTRA && home == away {
            home += 1;
        }
        tips.push((m.ids, [home, away]));
    }
    CelebrityTip { country, celebrity, tips }
}

/// The celebrities (`DAT_00bde1c8`, the save's object at `0xbde1a8`):
/// twenty a country, 0x1e bytes each — the first name in 12, the
/// surname in 16, a club number at +0x1c.
const CELEBRITIES: &str = "0xbde1a8";
const CELEBRITY_SIZE: usize = 0x1e;
const CELEBRITY_SURNAME: usize = 0xc;
const CELEBRITY_SURNAME_LEN: usize = 0x10;
const CELEBRITIES_A_COUNTRY: usize = 0x14;

impl CelebrityTip {
    /// "Boris Becker" (`FUN_004cbed9`, "%s %s"): the celebrity among a
    /// further country's twenty by its place among them (`DAT_00b5cbb4`,
    /// `DAT_00b5cbae` of them), else among the first twenty — so the
    /// first further country's are the main country's, as the original
    /// counts them.
    pub fn name(&self, records: &Records) -> Option<String> {
        let globals = &records.globals;
        let more = usize::try_from(globals.more_count()).unwrap_or(0).min(4);
        let place = globals.more_countries()[..more].iter().position(|&c| c == self.country).unwrap_or(0);
        let entry = self.celebrity as usize + place * CELEBRITIES_A_COUNTRY;
        let bytes = records.block(CELEBRITIES)?.get(entry * CELEBRITY_SIZE..(entry + 1) * CELEBRITY_SIZE)?;
        let first = crate::records::text(bytes, CELEBRITY_SURNAME);
        let surname = crate::records::text(&bytes[CELEBRITY_SURNAME..], CELEBRITY_SURNAME_LEN);
        Some(format!("{first} {surname}"))
    }
}

/// One minute of the day's matches, `FUN_006f2d4f` without its
/// presentation; true while some open match still runs before its end of
/// half. The display clocks (+0x1c, +0x0c) are left out. A `pump`ed
/// match is one the engine pump plays: its minute body is
/// [`pump_minute`], not [`minute_logged`].
fn tick(
    matches: &mut [Match],
    live: bool,
    pump: bool,
    minute: i16,
    clock: &mut Clock,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) -> bool {
    if clock.extra == 0 && clock.half2 == 0 && minute < 0x78 {
        clock.minute = minute;
        let mut run = false;
        for m in matches.iter_mut() {
            if m.flags & FINISHED == 0 && (live || m.nat_bits == 0) {
                if minute == 10 {
                    m.score10 = [m.goals[0] as u8, m.goals[1] as u8];
                }
                if pump {
                    pump_minute(m, clock, records.as_deref_mut(), data, random);
                } else {
                    minute_logged(m, clock, records.as_deref_mut(), data, random);
                }
                if minute < m.ends_at.max(45) {
                    run = true;
                } else {
                    m.flags |= MINUTE_UP;
                }
            }
        }
        run
    } else if clock.extra == 0 && clock.half2 == 1 {
        clock.minute = minute;
        let mut run = false;
        for m in matches.iter_mut() {
            if live || m.nat_bits == 0 {
                if m.flags & FINISHED == 0 {
                    if pump {
                        pump_minute(m, clock, records.as_deref_mut(), data, random);
                    } else {
                        minute_logged(m, clock, records.as_deref_mut(), data, random);
                    }
                    if minute < m.ends_at.max(90) {
                        run = true;
                    } else {
                        m.flags |= MINUTE_UP;
                    }
                }
                if minute == 75 {
                    m.score75 = [m.goals[0] as u8, m.goals[1] as u8];
                } else if minute == 85 {
                    m.score85 = [m.goals[0] as u8, m.goals[1] as u8];
                } else if minute == 90 {
                    m.score90 = [m.goals[0] as u8, m.goals[1] as u8];
                }
            }
        }
        run
    } else if clock.extra == 1 {
        clock.minute = minute;
        if minute == 106 {
            clock.half2 = 1;
        }
        let mut run = false;
        for m in matches.iter_mut() {
            if (live || m.nat_bits == 0) && m.flags & FINISHED == 0 && m.flags & EXTRA != 0 {
                if pump {
                    pump_minute(m, clock, records.as_deref_mut(), data, random);
                } else {
                    minute_logged(m, clock, records.as_deref_mut(), data, random);
                }
                if minute < m.ends_at.max(120) {
                    run = true;
                } else {
                    m.flags |= MINUTE_UP;
                }
            }
        }
        run
    } else {
        for m in matches.iter_mut() {
            if (live || m.nat_bits == 0) && m.flags & FINISHED == 0 && m.flags & PENS != 0 {
                let (boxes, takers) = penalties(m, records.as_deref(), random);
                for b in boxes {
                    crate::live::penalty_box(m, minute, b);
                }
                crate::live::shootout_takers(m, minute, takers);
                crate::live::post(m, minute, crate::live::Post::Called(crate::live::DECIDED));
            }
        }
        false
    }
}

/// One pumped minute of a match the display handed the 3D engine
/// (`FUN_006f1900`'s case-2 tail): the pump's other per-minute calls —
/// the line-up bits (`FUN_004123d1`) and the booking tail
/// (`FUN_00413115`) — ask the generator nothing, and the walk's minute
/// body ([`minute_play`]) is what the original never runs for such a
/// match: its engine thread settles it on generators the main record
/// never sees. The pump asks only [`substitutions`], and reads its
/// minute from the engine's display clock — which the engine thread had
/// already run past the 49th when the pump ticked (the campaign trace
/// rolls the coach in the goalless minutes 1 to 12), so every pumped
/// tick passes [`substitutions`]' first gate. The replica pumps its own
/// minute; what follows the trace's last recorded roll stands free.
fn pump_minute(
    m: &mut Match,
    clock: &Clock,
    records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    substitutions(m, clock, true, records, data, random);
}

/// One match's minute, `FUN_006f4744`: the moods sink on a lost cause,
/// both sides' rated strengths come out of their strengths, stance, tactic,
/// mood and the foe's form, fatigue accumulates — and what the minute is
/// worth in chances follows.
/// Whether the side's press window holds the clock's minute
/// (`FUN_006f9788`): under [`PRESS_BIT`], in the first half any window
/// counts, in the second its end must lie past the 44th minute.
fn presses(side: &Side, clock: &Clock) -> bool {
    let open = if clock.half2 == 0 { side.press_to != 0 } else { side.press_to > 44 };
    side.style & PRESS_BIT != 0
        && open
        && side.press_to as i16 >= clock.minute
        && side.press_from as i16 <= clock.minute
}

fn minute_play(
    m: &mut Match,
    clock: &Clock,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    if m.flags & (MINUTE_UP | OVER) != 0 {
        return;
    }
    national_tactics(m, records.as_deref());
    let extra = m.flags & EXTRA != 0;
    if m.advantage < 0 {
        if m.advantage as i32 + 90 < clock.minute as i32 {
            if extra {
                m.sides[0].morale += (m.advantage * 15) / 90;
            } else {
                m.sides[0].morale -= 15;
            }
        }
    } else if m.advantage > 0 && (90 - m.advantage as i32) < clock.minute as i32 {
        if extra {
            m.sides[1].morale -= (m.advantage * 15) / 90;
        } else {
            m.sides[1].morale -= 15;
        }
    }
    rate_side(m, 0, extra);
    rate_side(m, 1, extra);
    // The special styles play against the foe's attack: 0x380 keeps one's
    // own back and lets the foe's attack through, 0x300 opens both.
    for (us, them) in [(0usize, 1usize), (1, 0)] {
        match m.sides[us].style & 0x380 {
            0x380 => {
                m.sides[us].rated[3] = (m.sides[us].rated[3] as i32 * 8 / 10) as i16;
                m.sides[them].rated[3] = (m.sides[them].rated[3] as i32 * 85 / 100) as i16;
            }
            0x300 => {
                m.sides[us].rated[3] = (m.sides[us].rated[3] as i32 * 115 / 100) as i16;
                m.sides[them].rated[3] = (m.sides[them].rated[3] as i32 * 120 / 100) as i16;
            }
            _ => {}
        }
    }
    // The press's minute window lifts attack and support a fifth, and marks
    // the side as pressing.
    for side in m.sides.iter_mut() {
        if presses(side, clock) {
            side.rated[3] = (side.rated[3] as i32 * 12 / 10) as i16;
            side.rated[2] = (side.rated[2] as i32 * 12 / 10) as i16;
            side.pressed = 1;
        }
    }
    for side in m.sides.iter_mut() {
        if side.rated[3] < 10 {
            side.rated[3] = 10;
        }
    }
    // Fatigue: the minute's percentage, until the half's minute runs out —
    // 46 up to half time, 91 through the second half, 121 in extra time.
    let accrue = if !extra {
        if clock.half2 == 0 {
            clock.minute < 46
        } else {
            clock.minute < 91
        }
    } else {
        clock.minute < 121
    };
    if accrue {
        for side in m.sides.iter_mut() {
            side.fatigue += MINUTE_PCT[usize::from(side.stance)] as i16;
        }
    }
    for side in m.sides.iter_mut() {
        if side.rated[4] < 0 {
            side.rated[4] = 3;
        }
    }
    // The chances. `FUN_00677428` asks whether either side stands in the
    // humans' saved lists — the same answer that marks the match at
    // +0x474 (`m.nat_bits`); a plain fixture, nothing marked, runs the
    // plain chance frame and the trailing side's talk (`FUN_006f6007`,
    // `FUN_0041321d`). A marked match — the human's own club, or a
    // human's national team — instead runs through the clubs' match-day
    // state (`FUN_00658b30` twice), the set pieces (`FUN_006f543f`) and,
    // when those come to nothing, open play (`FUN_006f562b`), whose
    // chances all go to the duel engine (`FUN_0073ae43`) — the human's
    // match takes its goals from the duel alone ([`national_minute`]).
    if m.nat_bits & 3 == 0 {
        chance_minute(m, clock, records.as_deref_mut(), data, random);
        substitutions(m, clock, false, records, data, random);
    } else {
        national_minute(m, clock, records, data, random);
    }
}

/// One side's rated strengths of the minute, the middle of `FUN_006f4744`.
/// The stance scales the minute's base; the tilt trades strength 5 forward
/// into rated 2 and strength 2 back into rated 5; mood lifts rated 3 and 4;
/// the foe's form and the side's mental lift the attack pair; a side's own
/// form never feeds both sides, the original reads `form` once with its
/// sign for one side and the other.
fn rate_side(m: &mut Match, which: usize, _extra: bool) {
    let side = &mut m.sides[which];
    let foe_form = if which == 0 {
        if m.form < 0 { m.form } else { 0 }
    } else if m.form > 0 {
        m.form
    } else {
        0
    };
    let base = (side.strength as i32 * MINUTE_PCT[usize::from(side.stance)]) / 100;
    let s = side.strengths;
    let tilt_on = TILT_ON[usize::from(side.tilt)];
    let tilt_back = TILT_BACK[usize::from(side.tilt)];
    let mental = MENTAL[side.mental as usize];
    let r = &mut side.rated;
    r[0] = (s[0] as i32 * base / 100) as i16;
    r[1] = ((s[0] as i32 + s[1] as i32 + (s[4] as i32 * tilt_on) / 100) * base / 100) as i16;
    r[2] = ((s[2] as i32 + side.morale as i32 / 20) * base / 100) as i16;
    r[3] = ((s[3] as i32 + side.morale as i32 / 20) * base / 100) as i16;
    r[4] = ((s[4] as i32 + (s[1] as i32 * tilt_back) / 100) * base / 100) as i16;
    if foe_form != 0 {
        // The original subtracts the form product on the first side (whose
        // form is then negative, `+0x70 -= +0x70*form/100`) and adds it on
        // the second (`+0x264 += +0x264*form/100`); both lift the attack.
        let d = if which == 0 { -(foe_form as i32) } else { foe_form as i32 };
        r[3] = (r[3] as i32 + r[3] as i32 * d / 100) as i16;
        r[4] = (r[4] as i32 + r[4] as i32 * d / 100) as i16;
    }
    r[3] = (r[3] as i32 + r[3] as i32 * mental / 100) as i16;
    r[4] = (r[4] as i32 + r[4] as i32 * mental / 100) as i16;
}

/// A national side's own tactic, which the association's table sets for
/// the minute from the side's place in the list: the first side's place
/// in the marker's bits 8..10, the second's in bits 12..14.
fn national_tactics(m: &mut Match, records: Option<&Records>) {
    if m.nat_bits & 1 != 0 {
        national_tactic(&mut m.sides[0], (m.nat_bits as i16 >> 8) & 7, records);
    }
    if m.nat_bits & 2 != 0 {
        national_tactic(&mut m.sides[1], (m.nat_bits as i16 >> 12) & 7, records);
    }
}

/// The association's national-side table (`FUN_006fb8f5`) overwriting a
/// national side's tactic byte at +0x30 with the entry at its list place
/// less one: `DAT_01bdd6d8 + (place-1)·0x38`, the first data byte (+0x20)
/// of the four saved raw objects at 0x1bdd6b8, 24 bytes each. Places
/// outside 1..4 leave the tactic standing; it only ever runs for a tie
/// carrying that side. Without the save the tactic stands as well.
fn national_tactic(side: &mut Side, place: i16, records: Option<&Records>) {
    if !(1..=4).contains(&place) {
        return;
    }
    let Some(block) = records.and_then(|r| r.block(&format!("{NATIONAL_TABLE}[{}]", place - 1))) else {
        return;
    };
    if let Some(&tilt) = block.first() {
        side.tilt = tilt;
    }
}

/// The association's four national-side entries, saved raw (`0x1bdd6b8`
/// + i·0x38, the loader's 24-byte objects).
const NATIONAL_TABLE: &str = "0x1bdd6b8";

/// Which side has the minute's set moment, `FUN_006f6857`: the record's
/// chance slot at +0x450 (the pre-match walk leaves a plain fixture at 5)
/// gives the minute's step, `below(slot+1)·5+7`; each side then rolls
/// `below(multiplier·step) < 10` to claim it, its tier's multiplier
/// shrinking with its class. A tier byte past 4 skips the side's roll.
/// 1 is the first side, 2 the second, 0 nobody.
fn chance_chooser(m: &Match, random: &mut Random) -> u8 {
    let step = random.below(m.chance_slot as u32 + 1) as i32 * 5 + 7;
    for (which, side) in m.sides.iter().enumerate() {
        let Some(mult) = tier_mult(side) else { continue };
        if random.below((mult * step) as u32) < 10 {
            return which as u8 + 1;
        }
    }
    0
}

/// The tier's multiplier on the chooser's step, shrinking with the side's
/// class and its aggression; a tier byte past 4 leaves the side no roll.
fn tier_mult(side: &Side) -> Option<i32> {
    Some(match side.tier {
        0 => 24 - 2 * side.aggr as i32,
        1 => 38 - 2 * side.aggr as i32,
        2 => 56 - 3 * side.aggr as i32,
        3 => 100 - 4 * side.aggr as i32,
        4 => 180 - 5 * side.aggr as i32,
        _ => return None,
    })
}

/// The kinds a foul is drawn from (`FUN_006746aa`): one table by the
/// fouling man, walked with a throw of the table's width, each kind as
/// wide as its entry — `DAT_008a04e8` the plain man's (width 0x21),
/// `DAT_008a0530` a man of a club in the countries 0x10 and 0x39 (live
/// +6, record +0x220; 0x1b), `DAT_008a05c0` the second trait bit 0x20
/// (live +0x12, record +0x1ca; 0x1c), `DAT_008a0578` its bit 2 (0x24) —
/// and `DAT_008a0608` the other draw's (`FUN_00674794`, width 6). A walk
/// past 0x21 entries names 1 (0x20 for `FUN_00674794`).
const FOULS: [i16; 36] = [
    0, 8, 3, 0, 4, 0, 0, 1, 0, 1, 1, 1, 3, 0, 3, 3, 1, 0, 0, 0, 0, 1, 0, 1, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const FOULS_COUNTRY: [i16; 36] = [
    0, 8, 2, 0, 2, 0, 0, 1, 0, 0, 0, 0, 3, 0, 3, 3, 1, 0, 0, 0, 0, 1, 0, 1, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const FOULS_HARD: [i16; 36] = [
    0, 12, 3, 0, 6, 0, 0, 3, 0, 2, 1, 2, 3, 0, 3, 3, 2, 0, 0, 0, 0, 1, 0, 1, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const FOULS_TRAIT: [i16; 36] = [
    0, 6, 3, 0, 2, 0, 0, 0, 0, 1, 1, 1, 3, 0, 3, 3, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const FOULS_OTHER: [i16; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
];

/// The kind out of a table: the throw walks the entries, less each one
/// it passes, and stops at the first it falls under.
fn foul_kind(table: &[i16; 36], roll: u32, past: i16) -> i16 {
    let mut left = roll as i16;
    for (kind, &width) in table.iter().take(0x22).enumerate() {
        if left < width {
            return kind as i16;
        }
        left -= width;
    }
    past
}

/// The eleven the events read: the club's formation +0xa9a, a man sent
/// off leaving his place empty (`FUN_0065a6b0` clears it).
fn pitch_eleven(m: &Match, which: usize, records: &Records) -> Vec<u16> {
    let side = &m.sides[which];
    saved_eleven(m, which, records)
        .into_iter()
        .map(|id| if side.sent_off.contains(&id) || side.injured.contains(&id) { 0 } else { id })
        .collect()
}

/// Whether the man stands cautioned: the live +0x57 bit 8 this match's
/// first card raised. The record's +0x25b keeps the bit from the man's
/// last match — every kept save shows hundreds of men with bit 8 or 0x10
/// standing — and its clearing before the next one is not traced, so
/// the replica starts every man of the walk uncautioned.
fn cautioned(side: &Side, p: &Player) -> bool {
    side.booked.contains(&p.id())
}

/// The man the manager's tactics name at +0x390 of his club's extra data
/// (`FUN_0069c313` on the club object: a club's human slot +0x11de one to
/// four reads `DAT_00a58408`); a computer club names nobody, and a
/// national side's own block (`DAT_00a559f2`) the replica does not read.
fn foul_pick(m: &Match, which: usize, records: &Records) -> u16 {
    tactics_pick(m, which, records, tactics::PROVOKE)
}

/// The man the manager of the side `which` names in his tactics at
/// `pick` ([`tactics::PICKS`]: `FUN_0069c313` the man to provoke,
/// `FUN_0069c1a2` the one to foul), as [`foul_pick`] reads it.
fn tactics_pick(m: &Match, which: usize, records: &Records, pick: usize) -> u16 {
    let at = which * 2;
    if national_side(m.ids[at + 1]) {
        return 0;
    }
    records
        .team(m.ids[at], m.ids[at + 1])
        .and_then(|t| records.extras.get(usize::from(t.human()).checked_sub(1)?))
        .map_or(0, |extra| extra.picks()[pick])
}

/// The foul's candidates (`FUN_00674c12`): every man of the eleven by his
/// place, a keeper (type byte live +3 at one) once and always at place
/// nought; a back (2..5) weighs 140, a midfielder (6..9) 100, any other
/// 58, a cautioned man 60, 40 and 20; the first trait's bit 0x10 halves
/// it, else its bit 8 or the second's bit 2 add a half, and the named
/// man uncautioned another half; the man stands weight/10 + 1 times.
fn foul_candidates(m: &Match, which: usize, eleven: &[u16], records: &Records) -> Vec<u8> {
    let marked = foul_pick(m, which, records);
    let mut list = Vec::new();
    for (slot, &id) in eleven.iter().enumerate().take(11) {
        let Some(p) = (id != 0).then(|| records.player(id)).flatten() else {
            continue;
        };
        let position = p.positions()[0];
        if position == world::GOALKEEPER {
            list.push(0);
            continue;
        }
        let booked = cautioned(&m.sides[which], p);
        let mut weight: u16 = match (position, booked) {
            (2..=5, false) => 140,
            (2..=5, true) => 60,
            (6..=9, false) => 100,
            (6..=9, true) => 40,
            (_, false) => 58,
            (_, true) => 20,
        };
        let [first, second] = p.traits();
        if first & 0x10 == 0 {
            if first & 8 != 0 || second & 2 != 0 {
                weight += weight / 2;
            }
            if id == marked && !booked {
                weight += weight / 2;
            }
        } else {
            weight /= 2;
        }
        for _ in 0..=weight / 10 {
            list.push(slot as u8);
        }
    }
    list
}

/// The chooser's foul (`FUN_0065b0b5`, side two's `FUN_0065bd27`): only a
/// side with more than eight men on the pitch; one throw over the
/// candidates names the man, an empty place nobody; under
/// `35 - 2·added` of a hundred the kind comes from `FUN_00674794`'s
/// table, else from the man's own (`FUN_006746aa`), and the card books.
/// Only side two hands the card that the kind came from the other table
/// (`FUN_0065bd27` pushes its flag as `FUN_0065ab3a`'s sixth parameter,
/// which lifts +0x3d at +0x28d); side one sets the same flag but hands
/// `FUN_0065a6b0` nought, so its +0x99 stays. Both hand its seventh
/// parameter one: the card is told ([`card_notice`]). A second yellow
/// re-reckons the side over the ten left as a straight red does
/// ([`reckon_after_red`]).
fn booking(m: &mut Match, which: usize, records: &Records, data: Option<&crate::data::Data>, clock: &Clock, random: &mut Random) {
    let minute = clock.minute;
    if m.sides[which].men <= 8 {
        return;
    }
    let eleven = pitch_eleven(m, which, records);
    let list = foul_candidates(m, which, &eleven, records);
    if list.is_empty() {
        return;
    }
    let slot = list[random.below(list.len() as u32) as usize] as usize;
    let Some(p) = eleven.get(slot).filter(|&&id| id != 0).and_then(|&id| records.player(id)) else {
        return;
    };
    let other = (random.below(100) as i32) < 0x23 - 2 * m.added_draw as i32;
    let kind = if other {
        foul_kind(&FOULS_OTHER, random.below(6), 0x20)
    } else {
        let second = p.traits()[1];
        let (table, width) = if second & 2 != 0 {
            (&FOULS_HARD, 0x24)
        } else if second & 0x20 != 0 {
            (&FOULS_TRAIT, 0x1c)
        } else if matches!(p.club()[0], 0x10 | 0x39) {
            (&FOULS_COUNTRY, 0x1b)
        } else {
            (&FOULS, 0x21)
        };
        foul_kind(table, random.below(width), 1)
    };
    let booked = cautioned(&m.sides[which], p);
    // FUN_0065a6b0 (side two's FUN_0065ab3a) loads the other side's club
    // once the man stands among the formation's eleven.
    if eleven.iter().take(11).any(|&x| x == p.id()) {
        load_side(m, 1 - which, records, random);
    }
    book_card(m, which, p.id(), &eleven, kind, booked, minute);
    if eleven.iter().take(11).any(|&x| x == p.id()) {
        let card = if booked { crate::live::Card::YellowRed } else { crate::live::Card::Yellow };
        card_notice(m, clock, records, card, which, p.id(), kind);
    }
    if other && which == 1 && eleven.iter().take(11).any(|&x| x == p.id()) {
        m.sides[1].other_reds += 1;
    }
    // the sending-off's tail (FUN_0065a6b0's FUN_006f794a twice,
    // FUN_006f6c20 and FUN_006f6c35), as the straight red's
    if let (true, Some(data)) = (booked && m.sides[which].sent_off.contains(&p.id()), data) {
        reckon_after_red(m, which, records, data);
    }
}

/// The kinds a straight red is drawn from (`FUN_00674825`): the plain
/// man's `DAT_008a0728` (width 0x66), a man of the places 9 and 10 (live
/// +3) `DAT_008a0770` (0x52), the second trait bit 2 (live +0x12)
/// `DAT_008a07b8` (0x79); and `FUN_006748ea`'s `DAT_008a0800` (width 7).
/// A walk past 0x21 entries names 1.
const REDS: [i16; 36] = [
    0, 0, 2, 0, 4, 0, 0, 0, 20, 4, 6, 2, 1, 10, 8, 2, 1, 1, 1, 2, 6, 2, 1, 10, 10, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
];
const REDS_FRONT: [i16; 36] = [
    0, 0, 2, 0, 4, 0, 0, 0, 0, 4, 6, 2, 1, 10, 8, 2, 1, 1, 1, 2, 6, 2, 1, 10, 10, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
];
const REDS_HARD: [i16; 36] = [
    0, 0, 2, 0, 8, 0, 0, 0, 20, 10, 8, 6, 4, 10, 8, 2, 1, 1, 1, 2, 6, 2, 1, 10, 10, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
];
const REDS_OTHER: [i16; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0,
];

/// The chance frame's straight red, roll 699 (`FUN_0065b894`, side two's
/// `FUN_0065bf36`): only a side with more than nine men; the foul's
/// candidates (`FUN_00674c12`) and one throw name the man, an empty
/// place nobody. He lifts the match's bookings, and under
/// `100 - 6·added` of four hundred his kind comes from the other table
/// (`FUN_006748ea`, counted at +0x3d), else from his own
/// (`FUN_00674825`); his live +0x57 takes 0x20, his place empties, the
/// side's men drop by one and its straight reds rise, a mood above
/// nought takes 105 of a hundred, and before the 31st minute the foul
/// mark 0x20 stands. The kind stands beside him for his ban
/// ([`Side::red_kinds`], `FUN_00674e74`) and to the commentary of a
/// marked match ([`card_notice`], `FUN_0073ebb6`). His place in the club's formation
/// empties (+0xa9a), and the side is reckoned anew over the eleven left
/// ([`reckon_after_red`]) before the next minute rates it, and his club
/// stands marked as at [`book_card`]'s sending-off ([`CARD_MARK`]);
/// seams as there (`FUN_0070497d`, `FUN_00414b25`, `FUN_004fc3c8`) and
/// the national tie's +0x474 block with its keeper's stand-in at +0x112.
fn straight_red(
    m: &mut Match,
    which: usize,
    records: &Records,
    data: Option<&crate::data::Data>,
    clock: &Clock,
    random: &mut Random,
) -> Option<i16> {
    let minute = clock.minute;
    if m.sides[which].men <= 9 {
        return None;
    }
    let eleven = pitch_eleven(m, which, records);
    let list = foul_candidates(m, which, &eleven, records);
    if list.is_empty() {
        return None;
    }
    let slot = list[random.below(list.len() as u32) as usize] as usize;
    // The other side's club loads before the place is read (FUN_0065b894
    // at 0x65b926, side two's FUN_0065bf36 at 0x65bfc7).
    load_side(m, 1 - which, records, random);
    let p = eleven.get(slot).filter(|&&id| id != 0).and_then(|&id| records.player(id))?;
    m.bookings += 1;
    let other = (random.below(400) as i32) < 100 - 6 * m.added_draw as i32;
    let kind = if other {
        foul_kind(&REDS_OTHER, random.below(7), 1)
    } else if p.traits()[1] & 2 != 0 {
        foul_kind(&REDS_HARD, random.below(0x79), 1)
    } else if matches!(p.positions()[0], 9 | 10) {
        foul_kind(&REDS_FRONT, random.below(0x52), 1)
    } else {
        foul_kind(&REDS, random.below(0x66), 1)
    };
    card_notice(m, clock, records, crate::live::Card::Red, which, p.id(), kind);
    mark_place_off(m, which, &eleven, p.id());
    let side = &mut m.sides[which];
    book_in(&mut side.sent_off, p.id());
    book_red_kind(side, p.id(), kind);
    mark_sent_off(side, p.id(), STRAIGHT_RED, minute);
    side.men -= 1;
    side.straight_reds += 1;
    if 0 < side.morale {
        side.morale = (side.morale as i32 * 0x69 / 100) as i16;
    }
    if other {
        side.other_reds += 1;
    }
    if minute < 31 {
        side.foul_marks |= 0x20;
    }
    m.cards[which] = CARD_MARK;
    if let Some(data) = data {
        reckon_after_red(m, which, records, data);
    }
    Some(kind)
}

/// The club as it stands on the pitch: its record with the formation's
/// places of the men sent off and hurt off empty (+0xa9a, which the
/// sendings-off clear: `FUN_0065b894`, `FUN_0065a6b0` and side two's, and
/// a hurt man's going off: `FUN_0065c8b1`). The record itself keeps them
/// — the day's close reads its eleven, and a formation stood anew lays
/// its men gone off into the places it leaves empty — and the walk reads
/// the empty places through [`pitch_eleven`]; so the side's parts and
/// shooting after a swap or a stand anew (`FUN_006f6c20`, `FUN_006fae69`
/// over +0xa9a) count no man hurt off.
fn fielded(m: &Match, which: usize, records: &Records) -> Option<crate::records::Team> {
    let mut team = club_object(m, which, records)?;
    let side = &m.sides[which];
    team.set_lineup(team.lineup().map(|id| if side.sent_off.contains(&id) || side.injured.contains(&id) { 0 } else { id }));
    Some(team)
}

/// What a straight red re-reckons over the eleven left (the tail of
/// `FUN_0065b894`, side two's `FUN_0065bf36`): the places each side's
/// markers mark (`FUN_006f794a`, the second side's first), the side's
/// five strengths and line shorts (`FUN_006f6c20` → `FUN_006a1bcf`) and
/// the first eleven's lead in condition (`FUN_006f6c35`); its shooting
/// (`FUN_006fae69`) stands. The second yellow's (`FUN_0065a6b0`) runs
/// the same tail ([`booking`]).
pub(super) fn reckon_after_red(m: &mut Match, which: usize, records: &Records, data: &crate::data::Data) {
    let (Some(a), Some(b)) = (fielded(m, 0, records), fielded(m, 1, records)) else { return };
    let men = [m.sides[0].shooters, m.sides[1].shooters];
    m.sides[1].marked = marked_places(&a, &men[0], &b, &men[1], &mut m.sides[0].unpaired);
    m.sides[0].marked = marked_places(&b, &men[1], &a, &men[0], &mut m.sides[1].unpaired);
    let (strengths, lines) = side_parts(data, records, if which == 0 { &a } else { &b }, m.bonus[which], Some(&m.sides[which].booked));
    let side = &mut m.sides[which];
    side.strengths = strengths;
    side.lines = lines;
    m.advantage = ((eleven_condition(records, &a) - eleven_condition(records, &b)) * 2).clamp(-45, 45) as i16;
}

/// The injury kinds' rows as the match's injury reads them
/// (`DAT_008ac340`, ten bytes a kind, kinds 0 to 0x43): byte 0 whether a
/// lingering knock of the kind comes back — 1 as itself, 2 as the worse
/// kind `FUN_00766c1b` names —, byte 1 the base days, byte 5 the weight
/// of the draw.
const INJURY_RECURS: [u8; 0x44] = [
    0, 0, 0, 1, 1, 1, 1, 0, 1, 2, 0, 1, 1, 0, 2, 1, 0, 0, 1, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 1, 1, 1, 0, 0, 0,
    1, 1, 1, 1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const INJURY_DAYS: [u8; 0x44] = [
    56, 56, 182, 28, 14, 31, 21, 56, 21, 21, 35, 21, 7, 28, 28, 21, 56, 42, 10, 10, 28, 28, 140, 14, 84, 7, 3, 182, 7,
    49, 140, 3, 7, 21, 21, 42, 35, 112, 28, 21, 5, 7, 49, 7, 7, 14, 14, 3, 49, 21, 10, 84, 7, 28, 42, 49, 14, 14, 14,
    42, 42, 2, 28, 14, 21, 56, 42, 112,
];
const INJURY_WEIGHTS: [u8; 0x44] = [
    1, 1, 1, 2, 3, 2, 3, 1, 2, 2, 2, 3, 2, 2, 2, 2, 2, 1, 2, 2, 1, 1, 1, 1, 1, 3, 2, 0, 2, 1, 2, 1, 4, 4, 2, 1, 3, 1, 2,
    4, 3, 4, 1, 1, 3, 4, 1, 1, 1, 1, 0, 2, 1, 3, 0, 1, 2, 3, 1, 1, 1, 1, 2, 3, 2, 2, 2, 1,
];
/// The kinds a club with its flag bit 2 (club +0xfd, team +0x874) draws
/// only above 74 of a hundred.
const SPARED_KINDS: [u8; 6] = [6, 0xc, 0x21, 0x27, 0x2d, 0x39];
/// The ids of men (`FUN_00767686` skips the places above).
const MEN_BELOW: i16 = 0x4269;

/// A man's lingering knock as the live object holds it: his days out
/// (+0x2c, reckoned from the record's end) one to six and a kind
/// (+0x2e, the record's +0x228) under 0x3e — its row's byte 0, else
/// nought.
fn lingering(records: &Records, p: &Player) -> (u8, u8) {
    let days = crate::load::days_to(&records.globals, p.injured_to());
    let kind = p.injury_kind();
    if (1..7).contains(&days) && kind != 0 && kind < 0x3e {
        (kind, INJURY_RECURS[usize::from(kind)])
    } else {
        (kind, 0)
    }
}

/// The injury's candidates (`FUN_00767686`): each place of the eleven
/// with a man stands ten times, seventeen with a lingering knock; the
/// knock bit 2 (record +0x218, the live +0x14) halves that, else the
/// bit 4 adds two. The man at the side's +0x18 (+0x74 for the first,
/// +0x268 for the second — `FUN_006782aa` says which the club is) adds
/// twenty, the second side's fifty; no ported walk fills that field, so
/// nobody draws the extra.
fn injury_candidates(eleven: &[u16], records: &Records) -> Vec<u8> {
    let mut list = Vec::new();
    for (slot, &id) in eleven.iter().enumerate().take(11) {
        if id == 0 || MEN_BELOW <= id as i16 {
            continue;
        }
        let Some(p) = records.player(id) else { continue };
        let mut weight: u16 = if lingering(records, p).1 != 0 { 0x11 } else { 10 };
        if p.knocks() & 2 != 0 {
            weight /= 2;
        } else if p.knocks() & 4 != 0 {
            weight += 2;
        }
        list.extend(std::iter::repeat_n(slot as u8, usize::from(weight)));
    }
    list
}

/// The injury's kind (`FUN_00766c1b`): a lingering knock comes back on
/// one throw of two — its own kind, or for a row's byte 2 the kinds 9,
/// 14 and 29 as 10, 16 and 30 —, else a draw over the kinds 1 to 61 by
/// their weights, a club with its flag bit 2 throwing a hundred for each
/// of `SPARED_KINDS` and keeping it only above 74; the walk stops one
/// band late as `training_day`'s does. A torn muscle (0x25) of a man
/// under 35 fresh is the worse 0x43.
fn injury_kind(records: &Records, p: &Player, flags: u8, random: &mut Random) -> u8 {
    let (kind, recurs) = lingering(records, p);
    let mut drawn = 0;
    if recurs != 0 && random.below(2) != 0 {
        drawn = if recurs == 2 {
            match kind {
                9 => 10,
                0xe => 0x10,
                0x1d => 0x1e,
                _ => 0,
            }
        } else {
            kind
        };
    }
    if drawn == 0 {
        let mut kinds = Vec::new();
        let mut starts = Vec::new();
        let mut total = 0i32;
        for k in 1..0x3e_u8 {
            if flags & 2 != 0 && SPARED_KINDS.contains(&k) && random.below(100) <= 0x4a {
                continue;
            }
            kinds.push(k);
            starts.push(total);
            total += i32::from(INJURY_WEIGHTS[usize::from(k)]);
        }
        let roll = random.below(total as u32) as i32;
        let mut at = 0;
        while at + 1 < kinds.len() && starts[at] <= roll {
            at += 1;
        }
        drawn = kinds[at];
    }
    if drawn == 0x25 && crate::computer_training::fresh_percent(p) < 0x23 {
        drawn = 0x43;
    }
    drawn
}

/// The chance frame's injury, rolls 900 to 903 (`FUN_0065cd8a`, side
/// two's `FUN_0065ce98`): a throw over the candidates names the place,
/// and its man takes the kind `injury_kind` draws (`FUN_00766eb9`) for
/// the kind's base days as the club's doctors shorten them
/// (`training_day::cared_days`), from today (+0x2a, `DAT_00b5cbd4`);
/// kinds 0x1b and 0x1e may leave the knee knock (`FUN_007675c6`), and
/// the live object goes back to the record (`FUN_006364cf`). The
/// place's spot on the pitch (`FUN_00696cc5`, +0xae8/+0xae6) and the
/// match's news are seams. The second side is hurt only with more than
/// nine men on the pitch (`FUN_0065ce98` asks `FUN_006f6bd0`; the first
/// side's `FUN_0065cd8a` asks nothing); the hurt man goes off as a duel's
/// does ([`hurt_off`], `FUN_0065c8b1`, side two's `FUN_0065cb2c`),
/// booked on his own side. Returns the man and his kind. Both read the
/// match's club object (`param_2`): a national side's block
/// ([`club_object`]), its eleven, flags and doctors' spending.
fn injury(m: &mut Match, which: usize, minute: i16, records: &mut Records, random: &mut Random) -> Option<(u16, u8)> {
    let team = club_object(m, which, records)?;
    let (flags, spent) = (team.get::<u8>(training_day::CLUB_FLAGS), team.get::<i32>(MEDICAL_SPENT));
    let eleven = pitch_eleven(m, which, records);
    if which == 1 && eleven.iter().filter(|&&id| id != 0).count() <= 9 {
        return None;
    }
    let list = injury_candidates(&eleven, records);
    if list.is_empty() {
        return None;
    }
    let slot = usize::from(list[random.below(list.len() as u32) as usize]);
    let id = eleven[slot];
    let p = records.player(id)?;
    let kind = injury_kind(records, p, flags, random);
    if kind == 0 {
        return None;
    }
    let days = training_day::cared_days(spent, INJURY_DAYS[usize::from(kind)], random);
    let today = records.globals.day();
    training_day::injure(records, id, kind, days, i32::from(today));
    if let Some(date) = records.globals.date_of(today as i16) {
        training_day::knee_knock(records, id, kind, date, random);
    }
    hurt_off(m, which, which, id, kind, minute, records);
    Some((id, kind))
}
/// The club's medical spending (club +0x2ac, the team record's +0x524:
/// `FUN_0063b75a` loads club +0x210.. from the record's +0x488..).
const MEDICAL_SPENT: usize = 0x2ac + crate::finances::CLUB_TO_TEAM;

/// What each injury kind comes of (`DAT_008ac344`, the kinds' rows'
/// byte 4), which a duel's hurt man draws his kind by.
const INJURY_CAUSES: [u8; 0x3e] = [
    7, 7, 7, 7, 7, 7, 0, 0, 0, 0, 0, 3, 7, 8, 0, 0, 0, 4, 0, 3, 0, 3, 0, 0, 3, 3, 3, 0, 4, 0, 0, 4, 0, 7, 0, 0, 0, 8, 1,
    1, 1, 1, 1, 1, 1, 1, 7, 0, 2, 7, 4, 0, 6, 3, 2, 2, 2, 2, 6, 6, 6, 6,
];

/// The kind of a duel's injury (`FUN_0076704f`): a throw over the
/// weights of the kinds 1 to 61 that come of the hurt's `cause`, landing
/// on the first whose band ends past it; no such kind, nought (the
/// original reads a stale slot). The kind's own days stand
/// (`FUN_00766b92` with -1: none of these kinds is a knock).
pub(super) fn duel_injury_kind(cause: u8, random: &mut Random) -> u8 {
    let (mut kinds, mut ends, mut total) = (Vec::new(), Vec::new(), 0u32);
    for k in 1..0x3e_u8 {
        if INJURY_CAUSES[usize::from(k)] == cause {
            kinds.push(k);
            total += u32::from(INJURY_WEIGHTS[usize::from(k)]);
            ends.push(total);
        }
    }
    let roll = random.below(total);
    let at = ends.iter().position(|&end| roll < end).unwrap_or(0);
    kinds.get(at).copied().unwrap_or(0)
}

/// The duel's injuries written to the men's records (`FUN_00766b92`
/// with -1, `FUN_006364cf` writing the live object back): the kind for
/// its own days, from today.
fn book_duel_injuries(records: &mut Records, injuries: &[(u16, u8)]) {
    let today = i32::from(records.globals.day());
    for &(id, kind) in injuries.iter().filter(|x| x.1 != 0) {
        training_day::injure(records, id, kind, i32::from(INJURY_DAYS[usize::from(kind)]), today);
    }
}

/// A duel's hurt man going off (`FUN_0065c8b1`, side two's
/// `FUN_0065cb2c`, the fifth parameter nought). The duel books him on
/// its attacker's side (`booked`) whichever `club` — the side whose
/// formation holds him — he plays for. Found in that eleven, his place
/// empties; the booked side's ledger closes his grade for the minutes
/// he stood ([`close_grade`], `FUN_00414b75`; a man of the other club
/// stands in none of its entries); his place joins its `hurt_places`
/// while its talks stand at their most; it counts him hurt, a forward's
/// place apart, and keeps the first of the places 9 (his good word
/// holding 0x800, a keeper's read as none) and 2; his club marks its
/// substitution (`FUN_004131b0`, [`Match::cards`]); the human clubs'
/// reports list him with his injury's `kind` ([`Match::events`],
/// `FUN_006fcd28`). Seams: a national side's books (`FUN_004fc361`,
/// `FUN_004fc30b`), the
/// live +0x57 bit 4 and +0x58 minutes, and side one's news of a human's
/// club (`FUN_0073ee09`, display).
pub(super) fn hurt_off(m: &mut Match, booked: usize, club: usize, id: u16, kind: u8, minute: i16, records: &Records) {
    let eleven = pitch_eleven(m, club, records);
    let Some(slot) = eleven.iter().take(11).position(|&x| x == id) else { return };
    if let Some(event) = m.events.get_mut(usize::from(m.events_len)) {
        *event = Event { kind: EVENT_HURT, minute: u8::try_from(minute).unwrap_or(u8::MAX), man: id, value: i16::from(kind) };
        m.events_len += 1;
    }
    // the spot on the club object's +0xae6 (a national side's block)
    let spot = club_object(m, club, records).map_or([0; 2], |t| t.spots()[slot]);
    let zone = duel::zone(spot);
    let good = records.player(id).filter(|p| p.positions()[0] != world::GOALKEEPER).map_or(0, |p| p.good());
    close_grade(&mut m.sides[booked], id, minute);
    mark_off(&mut m.sides[club], id, minute);
    book_in(&mut m.sides[club].injured, id);
    m.cards[club] = CARD_MARK | CARD_RED;
    let side = &mut m.sides[booked];
    if side.talk_max <= i16::from(side.talks) {
        side.hurt_places |= 1 << slot;
    }
    side.hurt += 1;
    match zone {
        10 => side.forwards_hurt += 1,
        9 if side.first_hurt[0] == 0 && good & 0x800 != 0 => side.first_hurt[0] = id,
        2 if side.first_hurt[1] == 0 => side.first_hurt[1] = id,
        _ => {}
    }
}
/// The mark a man's going off leaves his club (`FUN_004131b0`), its
/// 0x80 a man off (the replica's `m.cards`). A man sent off marks it
/// without the 0x80 (`FUN_004131b0(0, ..)` in `FUN_0065a6b0`,
/// `FUN_0065b2bf`, `FUN_0065b894` and side two's), so the computer's
/// replacement brings nobody on but stands the formation anew over the
/// ten left (`FUN_004145c7`'s `FUN_0042ef3b`) and weighs its shooting
/// again (`FUN_006fae69`); the parts wait for the next lay, the half's.
const CARD_MARK: u16 = 1;
const CARD_RED: u16 = 0x80;

/// A man's grade closed as he goes off (`FUN_00658a38`): the minutes he
/// stood (the clock's minute less +0x1d2, nought for the eleven), which
/// +0x1d2 then keeps in place of the minute he came on, and his grade's
/// tenths drawn toward three by them —
/// over thirty and the minutes, at most ninety — held to one to six in
/// halves (`FUN_0065803c`), marked closed ([`GRADE_CLOSED`]) and, past
/// twenty minutes, stood.
fn close_grade(side: &mut Side, id: u16, minute: i16) {
    let Some(i) = side.entries.iter().position(|&e| e == id) else { return };
    let stood = (minute as u8).wrapping_sub(side.came_at[i]);
    side.came_at[i] = stood;
    let over = (i16::from(stood) + 30).clamp(30, 90);
    side.grades[i] = grade_over(side.grades[i], over) | GRADE_CLOSED;
    if GRADE_AFTER < i16::from(stood) {
        side.grades[i] |= GRADE_STOOD;
    }
}

/// The live +0x57 bits of a sending-off: 0x10 the second yellow
/// (`FUN_0065a6b0`), 0x20 the straight red (`FUN_0065b894`,
/// `FUN_0065b2bf`).
pub(super) const SECOND_YELLOW: u8 = 0x10;
pub(super) const STRAIGHT_RED: u8 = 0x20;

/// The man's entry in the side's [`Side::stood`], the first free one
/// taken for a man not yet marked.
fn stood_entry(side: &mut Side, id: u16) -> Option<&mut (u16, u8, u8, u8)> {
    let at = side.stood.iter().position(|e| e.0 == id).or_else(|| side.stood.iter().position(|e| e.0 == 0))?;
    side.stood[at].0 = id;
    Some(&mut side.stood[at])
}

/// A man coming on (`FUN_00414c0a`): bits 1 and 2, the minute at
/// +0x58 and the kind he plays at +0x28.
fn mark_on(side: &mut Side, id: u16, minute: i16, kind: u8) {
    if let Some(e) = stood_entry(side, id) {
        e.1 |= 3;
        e.2 = minute as u8;
        e.3 = kind;
    }
}

/// A man going off (`FUN_00414b75`): one who came on and stands stood
/// the minute less the one he came on in, nought at least, any other
/// the minute; bit 4.
fn mark_off(side: &mut Side, id: u16, minute: i16) {
    if let Some(e) = stood_entry(side, id) {
        e.2 = if e.1 & 6 == 2 { (minute - i16::from(e.2)).max(0) as u8 } else { minute as u8 };
        e.1 |= 4;
    }
}

/// A marked match's sending-off (+0x474 set: `FUN_0065a6b0`,
/// `FUN_0065b894`, `FUN_0065b2bf` and side two's) marks the place the man
/// leaves in the side's +0xb6, so the formation stood anew after
/// ([`restand_side`]) keeps it out. A keeper sent off there hands his
/// place to the eleven's last man standing, from the tenth place down,
/// whose own place empties and is marked instead, the keeper's staying
/// unmarked ([`stand_in`]): no bench keeper comes on for him, as the
/// keeper's place stands filled when the computer's replacement looks
/// (`FUN_004145c7`).
pub(super) fn mark_place_off(m: &mut Match, which: usize, eleven: &[u16], id: u16) {
    if m.nat_bits == 0 {
        return;
    }
    match eleven.iter().take(11).position(|&x| x == id) {
        Some(0) => {
            if let Some(place) = (1..eleven.len().min(11)).rev().find(|&k| eleven[k] != 0) {
                let side = &mut m.sides[which];
                side.hurt_places |= 1 << place;
                side.stand_in = place as u8;
            }
        }
        Some(place) => m.sides[which].hurt_places |= 1 << place,
        None => {}
    }
}

/// The keeper's stand-in a marked match's sending-off named
/// ([`mark_place_off`]) goes into the club's formation: he takes the
/// keeper's first place, the record keeping the gone keeper's name in
/// the place he left, which reads empty.
fn stand_in(m: &mut Match, which: usize, records: &mut Records) {
    let place = usize::from(std::mem::take(&mut m.sides[which].stand_in));
    if place == 0 {
        return;
    }
    with_club_object(m, which, records, |team| {
        let mut lineup = team.lineup();
        lineup.swap(0, place);
        team.set_lineup(lineup);
    });
}

/// A man sent off (the card's `bit`, then `FUN_00414b25`): one who came
/// on stood the minute less the one he came on in — one for nought —,
/// any other the minute.
pub(super) fn mark_sent_off(side: &mut Side, id: u16, bit: u8, minute: i16) {
    if let Some(e) = stood_entry(side, id) {
        e.1 |= bit;
        e.2 = if e.1 & 2 == 0 {
            minute as u8
        } else {
            let stood = minute - i16::from(e.2);
            (if stood == 0 { 1 } else { stood }) as u8
        };
    }
}

/// A man's minutes on the pitch as the graded pass weighs them
/// (`FUN_006f8dc7` over his live +0x57 and +0x58): one who played and
/// was not sent off stood the whole match (`full`, ninety or a hundred
/// and twenty) unless he went off, then what his going off wrote; one
/// who came on and stays the whole match less the minute he came on in;
/// a man sent off what his sending-off wrote, one who never played
/// nought.
pub(crate) fn stood_minutes(side: &Side, started: &[u16], id: u16, full: u8) -> u8 {
    let (mut bits, minute) = side.stood.iter().find(|e| e.0 == id && id != 0).map_or((0, 0), |e| (e.1, e.2));
    if id != 0 && started.contains(&id) {
        bits |= 1;
    }
    if bits & 1 == 0 || bits & 0x30 != 0 {
        minute
    } else if bits & 2 == 0 {
        if bits & 4 == 0 { full } else { minute }
    } else if bits & 0x34 == 0 {
        full.wrapping_sub(minute)
    } else {
        minute
    }
}

/// A card's notice to a marked match's commentary (`FUN_0073e712` the
/// yellow, `FUN_0073e963` the second yellow, `FUN_0073ebb6` the red), on a
/// day told in the live text (`DAT_00b5d19c` at 0x1b) whose text settings
/// tell the card ([`crate::live::Card`]): the man of the side `which` in
/// its colour ([`crate::live::in_red`]) and the reason of the foul's
/// `kind`. On a day with the goal boxes (0x22) the card goes to its box
/// instead ([`crate::live::CardBox`]), with the count [`card_count`] gives.
fn card_notice(m: &Match, clock: &Clock, records: &Records, card: crate::live::Card, which: usize, man: u16, kind: i16) {
    // The card lays the live display's elevens anew (`FUN_0070c0da`).
    show_line_up(m, clock, Some(records));
    if records.globals.told_scenes() & card.told_bit() == 0 {
        return;
    }
    let reason = crate::live::reason(kind);
    if clock.boxed {
        let count = card_count(m, records, card, man);
        let b = crate::live::CardBox { club: (0, 0), card, man, reason, count };
        crate::live::card_box(m, shown_at(clock), which, b);
        return;
    }
    if !clock.live_text {
        return;
    }
    let first_human = club_object(m, 0, records).is_some_and(|t| t.human() != 0);
    let red = crate::live::in_red(which, first_human);
    let post = crate::live::Post::Card { card, man, red, reason };
    crate::live::post(m, shown_at(clock), post);
}

/// Which of the man's cards of its colour this season the card is, as
/// its box counts it (`CKarteImSpiel::FUN_004f69aa` over the competition
/// `DAT_00b62158` the post took, `FUN_00657d5a`, 0xffff for a game of the
/// day's own list): in the league the live man's yellows (+0x32), second
/// yellows (+0x34) or reds (+0x33), in the cup (+0x37) and the European
/// cups (+0x39) the yellows alone, one added — the season's books take
/// the match's cards once the day is over. None in any other case.
fn card_count(m: &Match, records: &Records, card: crate::live::Card, man: u16) -> Option<u16> {
    use crate::live::Card;
    if m.exhibition {
        return None;
    }
    let p = records.player(man)?;
    let before = match (m.kind & 0x7f00_0000, card) {
        (0, Card::Yellow) => p.league_cards()[0],
        (0, Card::YellowRed) => p.league_cards()[2],
        (0, Card::Red) => p.league_cards()[1],
        (0x4000_0000, Card::Yellow) => p.cup_cards()[0],
        (0x5000_0000, Card::Yellow) => p.europe_cards()[0],
        _ => return None,
    };
    Some(u16::from(before) + 1)
}

/// The card (`FUN_0065a6b0`, side two's `FUN_0065ab3a`, here with the
/// sixth parameter nought and the seventh one): a man standing in the
/// eleven lifts the match's bookings at +0x45a. His first card cautions
/// him and lifts the side's counters, the kinds 4 and 12 its hard
/// fouls; a cautioned man goes off: his place empties, the side's men
/// drop by one, its reds rise, a mood above nought takes 105 of a
/// hundred (an x87 division the integer one matches), and his club
/// stands marked ([`CARD_MARK`]). Seams: the
/// national tie's news and books (`FUN_0073e712`, `FUN_0073e963`,
/// `FUN_006fcbba`, `FUN_006fabf0`, `FUN_00702eee`) and its keeper's
/// stand-in at +0x112, the sending-off's own calls (`FUN_0070492e`,
/// `FUN_00414b25`, `FUN_006fad22`, `FUN_004fc3c8`); the
/// two sides' strengths recomputed (`FUN_006f794a` twice,
/// `FUN_006f6c20`, `FUN_006f6c35`) [`booking`] runs after it.
fn book_card(m: &mut Match, which: usize, id: u16, eleven: &[u16], kind: i16, booked: bool, minute: i16) {
    if !eleven.iter().take(11).any(|&x| x == id) {
        return;
    }
    m.bookings += 1;
    let side = &mut m.sides[which];
    if !booked {
        book_in(&mut side.booked, id);
        side.cautions[0] += 1;
        side.caution_bits |= 1;
        side.cautions[1] += 1;
        if kind == 4 || kind == 12 {
            side.hard_fouls += 1;
        }
    } else {
        book_in(&mut side.sent_off, id);
        mark_sent_off(side, id, SECOND_YELLOW, minute);
        side.men -= 1;
        side.reds += 1;
        if 0 < side.morale {
            side.morale = (side.morale as i32 * 0x69 / 100) as i16;
        }
        if kind == 4 || kind == 12 {
            side.foul_marks |= 0x10;
        }
        m.cards[which] = CARD_MARK;
        mark_place_off(m, which, eleven, id);
    }
}

/// The minute's chance frame, `FUN_006f6007`: what the chooser picked runs
/// as a foul through the match's club (`FUN_0065b0b5`, `FUN_0065bd27`,
/// see `booking`); then both sides' chance comes out of their rated support and
/// attack, scaled to a common 92 together, the ground's owner lifting the
/// first side's attack an eighth. A roll under the side's share opens the
/// chance — its shape by the minute kind and the shot's quality — and the
/// frame closes with the bookings the last minute left.
fn chance_minute(
    m: &mut Match,
    clock: &Clock,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    // The chooser's set moment becomes a foul at the match's club:
    // FUN_0065b0b5 when it picked the first side, FUN_0065bd27 the second
    // (each through the club slot FUN_0063dd1c); without the save there
    // is no club to book.
    let picked = chance_chooser(m, random);
    if let (1 | 2, Some(records)) = (picked, records.as_deref()) {
        load_side(m, picked as usize - 1, records, random);
        booking(m, picked as usize - 1, records, data, clock, random);
    }
    // The four chance weights: support and attack per side, as floats.
    let mut w = [
        [m.sides[0].rated[3] as f32, m.sides[0].rated[2] as f32],
        [m.sides[1].rated[3] as f32, m.sides[1].rated[2] as f32],
    ];
    let total = w[0][0] + w[0][1] + w[1][0] + w[1][1];
    if 2.0 < total {
        let f = 92.0 / total;
        for pair in w.iter_mut() {
            for x in pair.iter_mut() {
                *x *= f;
            }
        }
    }
    let mut attack = w[0][0] + w[0][1];
    if m.ids[1] == 200 {
        if m.ids[0] as u8 == m.home_nation {
            attack *= 1.08;
        }
    } else if m.home_nation == m.ids[0] as u8 && m.home_id == m.ids[1] {
        attack *= 1.08;
    }
    let defend = w[1][0] + w[1][1];
    chance_for(m, 0, attack, clock, records.as_deref_mut(), data, random);
    chance_for(m, 1, defend, clock, records.as_deref_mut(), data, random);
    pass_on_marks(m, clock, records, data, random);
}

/// What the last minute's booking left (`FUN_00413115`): each side's
/// mark, the first side's first, passes on (`FUN_00412cf2`, its bit 0x80
/// saying a man went off) — a human's club without a co-trainer (side
/// +0xf4) opens his dialog, which waits; any other side takes the
/// computer's replacement ([`replace_gone`], `FUN_004145c7`) and its
/// shooting anew (`FUN_006fae69`). Then both marks clear and the live
/// display's elevens are laid anew (`FUN_0070c1a9`, [`show_line_up`]).
fn pass_on_marks(m: &mut Match, clock: &Clock, mut records: Option<&mut Records>, data: Option<&crate::data::Data>, random: &mut Random) {
    for which in 0..2 {
        let mark = m.cards[which];
        let (Some(records), Some(data)) = (records.as_deref_mut(), data) else { break };
        stand_in(m, which, records);
        if mark == 0 {
            continue;
        }
        let human = club_object(m, which, records).is_some_and(|t| t.human() != 0);
        if m.sides[which].assistant == 0 && human {
            continue;
        }
        replace_gone(m, which, mark & CARD_RED != 0, clock, records, data, random);
        if let Some(team) = fielded(m, which, records) {
            m.sides[which].shot_pwr = shot_strength(data, records, &team);
        }
    }
    m.cards = [0, 0];
    show_line_up(m, clock, records.as_deref());
}

/// The computer's replacement (`FUN_004145c7`): with substitutions left
/// (+0x34 under +0xb2) and a man gone off, the eleven's first empty
/// place but the keeper's takes the bench's man who counts most on the
/// kind under its spot (`FUN_00696cc5`, `FUN_006a144e`, the last of
/// equals, nought at least) and keeps the foreigners at three
/// ([`foreigners_fit`]); he comes on as a coach's swap's man does
/// ([`bring_on`], `FUN_00414c0a`) and the side counts the substitution.
/// The keeper's empty place takes the bench's keeper instead
/// ([`bench_keeper`]) and nobody else comes on; with no bench keeper or
/// no substitution left a man of the eleven goes into goal
/// ([`into_goal`]) and the place he leaves is filled as any other. A
/// keeper sent off (a mark without a man gone) brings the bench's keeper
/// on for the eleven's weakest field man ([`weakest_field`]), whose place
/// stays empty. Whatever came on or not, the formation stands anew after
/// ([`restand_side`], `FUN_0042ef3b`).
fn replace_gone(m: &mut Match, which: usize, gone: bool, clock: &Clock, records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    bring_on_gone(m, which, gone, clock, records, data, random);
    restand_side(m, which, records, data);
}

/// [`replace_gone`]'s man coming on, if any.
fn bring_on_gone(m: &mut Match, which: usize, gone: bool, clock: &Clock, records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    let (mut eleven, bench) = swap_lists(m, which, records);
    let side = &m.sides[which];
    let left = i16::from(side.talks) < side.talk_max;
    if eleven[0] == 0 {
        match left.then(|| bench_keeper(&bench, records)).flatten() {
            Some(at) if gone => {
                come_on(m, which, 0, at, world::GOALKEEPER, clock, records, random);
                return;
            }
            // no man gone (a keeper sent off): the weakest field man
            // goes off for the bench's keeper, a foreigner where the
            // keeper would make four (`FUN_00414cb2` with the flag,
            // `FUN_00414b75`), his place left empty, and nobody else
            // comes on
            Some(at) => {
                let foreigner = !foreigners_fit(m, which, &eleven, 0, bench[at], records, data);
                let place = weakest_field(m, which, &eleven, records, data, foreigner);
                if place != 0 {
                    mark_off(&mut m.sides[which], eleven[place], clock.minute);
                    with_club_object(m, which, records, |team| {
                        let mut lineup = team.lineup();
                        lineup[place] = 0;
                        team.set_lineup(lineup);
                    });
                }
                come_on(m, which, 0, at, world::GOALKEEPER, clock, records, random);
                return;
            }
            None => into_goal(m, which, &mut eleven, records, data),
        }
    }
    if !gone || !left {
        return;
    }
    let Some(place) = (1..11).find(|&k| eleven[k] == 0) else { return };
    let Some(team) = club_object(m, which, records) else { return };
    let kind = duel::zone(team.spots()[place]);
    let mut best = (None, 0);
    for (at, &id) in bench.iter().enumerate() {
        if id == 0 || !foreigners_fit(m, which, &eleven, place, id, records, data) {
            continue;
        }
        let Some((_, value)) = man_on(records, data, id, kind) else { continue };
        if best.1 <= value {
            best = (Some(at), value);
        }
    }
    let Some(at) = best.0 else { return };
    come_on(m, which, place, at, kind, clock, records, random);
}

/// The eleven's weakest field man (`FUN_00414cb2`): over the places
/// one to ten, by his strength on the kind under his spot
/// (`FUN_00696cc5`, `FUN_006a144e`, the first of equals), a midfielder's
/// kinds 6..9 (`FUN_00677ccf`) before the others; with `foreigner` only
/// the men the foreigners' rule counts (`FUN_007058c8`). Nought for none.
fn weakest_field(m: &Match, which: usize, eleven: &[u16; 11], records: &Records, data: &crate::data::Data, foreigner: bool) -> usize {
    let Some(team) = club_object(m, which, records) else { return 0 };
    let spots = team.spots();
    let (mut mid, mut other) = ((0, 9999), (0, 9999));
    for place in 1..11 {
        if eleven[place] == 0 || foreigner && !counts_foreign(records, data, eleven[place]) {
            continue;
        }
        let kind = duel::zone(spots[place]);
        let Some((_, value)) = man_on(records, data, eleven[place], kind) else { continue };
        let weakest = if (6..=9).contains(&kind) { &mut mid } else { &mut other };
        if value < weakest.1 {
            *weakest = (place, value);
        }
    }
    if mid.0 != 0 { mid.0 } else { other.0 }
}

/// A man of the eleven into the keeper's empty place (`FUN_004145c7`
/// with no bench keeper or no substitution left, `FUN_00414cb2`): the
/// weakest on the kind under his spot (`FUN_00696cc5`, `FUN_006a144e`,
/// the first of equals) among the midfield's kinds 6..9
/// (`FUN_00677ccf`), else among the others; his place stands empty, the
/// record keeping the gone keeper's name in it. Nobody standing moves
/// nobody.
fn into_goal(m: &Match, which: usize, eleven: &mut [u16; 11], records: &mut Records, data: &crate::data::Data) {
    let place = weakest_field(m, which, eleven, records, data, false);
    if place == 0 || club_object(m, which, records).is_none() {
        return;
    }
    with_club_object(m, which, records, |team| {
        let mut lineup = team.lineup();
        lineup.swap(0, place);
        team.set_lineup(lineup);
    });
    eleven[0] = eleven[place];
    eleven[place] = 0;
}

/// The side's formation stood anew on the pitch (`FUN_0042ef3b` over
/// the club object's +0xa9a, [`crate::autolineup::restand`]): the men
/// standing (a man sent or hurt off an empty place, [`swap_lists`]) laid
/// out afresh, the places a man was hurt off with no substitution left
/// (+0xb6, `hurt_places`) kept out; a national side (club +0x103 at
/// 200) weighs its men without their marks. The record keeps its men
/// gone off in the places left empty, theirs first, as the walk reads
/// them empty by name; then every place's man is weighed for the shot
/// event anew ([`stand_shooter`]).
fn restand_side(m: &mut Match, which: usize, records: &mut Records, data: &crate::data::Data) {
    let (eleven, _) = swap_lists(m, which, records);
    let number = m.ids[which * 2 + 1];
    let Some(team) = club_object(m, which, records) else { return };
    let mut standing = team.clone();
    standing.set_lineup(eleven);
    let mut club = crate::load::club_state_as_it_stands(records, &standing, data);
    crate::autolineup::restand(&data.rules.pitch, &mut club, m.sides[which].hurt_places, number == NATIONAL_SIDE);
    let squad = team.players();
    let mut lineup = club.lineup.field.map(|k| k.and_then(|k| squad.get(k).copied()).unwrap_or(0));
    let record = team.lineup();
    let mut gone: Vec<u16> = record.iter().copied().filter(|&id| id != 0 && !lineup.contains(&id)).collect();
    for place in 0..11 {
        if lineup[place] == 0 && gone.contains(&record[place]) {
            lineup[place] = record[place];
            gone.retain(|&id| id != record[place]);
        }
    }
    for place in 0..11 {
        if lineup[place] == 0 && !gone.is_empty() {
            lineup[place] = gone.remove(0);
        }
    }
    let spots = club.lineup.spots.map(|(x, y)| [x, y]);
    with_club_object(m, which, records, |team| {
        team.set_lineup(lineup);
        team.set_spots(spots);
    });
    for place in 0..11 {
        stand_shooter(m, which, place, records, data);
    }
}

/// The man come on into `place` as the shot event's picks weigh him
/// (`FUN_0077db3a` reads the formation's ids at +0xa9a and the men's
/// strengths `FUN_006a144e` live at the shot): his place in the side's
/// shooters takes him, his strength on its spot's kind and his good
/// word, as [`side_shooters`] reckons the kick-off's. A side the walk
/// fields without the kick-off keeps standing in by its eleven.
fn stand_shooter(m: &mut Match, which: usize, place: usize, records: &Records, data: &crate::data::Data) {
    if m.sides[which].shooters.iter().all(|s| s.id == 0) {
        return;
    }
    let Some(team) = club_object(m, which, records) else { return };
    m.sides[which].shooters[place] = side_shooters(data, records, &team)[place];
}

/// The bench's keeper (`FUN_00414529`, live +3 at one): the strongest
/// (record +0x21c), the first of equals — but the bench's first place,
/// once picked, gives way to any keeper after it.
fn bench_keeper(bench: &[u16; 7], records: &Records) -> Option<usize> {
    let (mut pick, mut best) = (None, -1i16);
    for (at, &id) in bench.iter().enumerate() {
        let Some(p) = (id != 0).then(|| records.player(id)).flatten() else { continue };
        if p.positions()[0] == world::GOALKEEPER && (pick == Some(0) || best < i16::from(p.strength())) {
            pick = Some(at);
            best = i16::from(p.strength());
        }
    }
    pick
}

/// The bench's man at `at` comes on into the eleven's `place`
/// ([`bring_on`]), the record's lists written, and the side counts the
/// substitution (+0x34).
fn come_on(m: &mut Match, which: usize, place: usize, at: usize, kind: u8, clock: &Clock, records: &mut Records, random: &mut Random) {
    let Some(team) = club_object(m, which, records) else { return };
    let (mut lineup, mut bench) = (team.lineup(), team.bench());
    let on = bench[at];
    bring_on(m, which, on, kind, clock, records, random);
    lineup[place] = on;
    bench[at] = 0;
    with_club_object(m, which, records, |team| {
        team.set_lineup(lineup);
        team.set_bench(bench);
    });
    m.sides[which].talks += 1;
}

/// One side's half of the frame: a thousand-wide roll against its share;
/// past it (or past fifteen goals for the side) no chance, though the
/// roll's own marks set events off: 699 the straight red (`straight_red`),
/// 900..903 the injury (`injury`). Inside, the
/// minute kind under 90 is a plain chance — the quality-one shot runs the
/// `FUN_00659d2b` event (side two's `FUN_0065a3e1`) and counts twice, once
/// in the event and once in the frame; every other imperfect shot counts
/// once — 90..97 sends the `FUN_00659b85` set piece and from 98 the big
/// chance `FUN_00659945` runs, each with its taker picked out of the
/// saved records.
fn chance_for(
    m: &mut Match,
    which: usize,
    weight: f32,
    clock: &Clock,
    records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    let minute = clock.minute;
    let roll = random.below(1000);
    if weight <= roll as f32 || 15 < m.goals[which] {
        // roll 699: FUN_0065b894 (side two's FUN_0065bf36), each through
        // the club slot FUN_0063dd1c — without the save no club to book;
        // 899 < roll < 904: FUN_0065cd8a / FUN_0065ce98, the injury.
        // Each through the side's own club, loaded first (0x6f62b6 …
        // 0x6f6488): a club abroad draws there.
        match (roll, records) {
            (699, Some(records)) => {
                load_side(m, which, records, random);
                straight_red(m, which, records, data, clock, random);
            }
            (900..=903, Some(records)) => {
                load_side(m, which, records, random);
                injury(m, which, minute, records, random);
            }
            _ => {}
        }
        return;
    }
    let kind = random.below(100);
    let quality = shot_quality(m, which, random);
    if kind < 90 {
        if quality == 1 {
            // The shot event raises the byte itself; the frame raises once
            // more, so a quality-one chance costs the side two counts.
            let men = records.as_deref().map(|r| (standing_shooters(m, which, r), standing_shooters(m, 1 - which, r)));
            load_event_sides(m, which, records.as_deref(), random);
            shot_event(
                m,
                which,
                men.as_ref().map(|(a, d)| (a.as_slice(), d.as_slice())),
                random,
            );
            m.sides[which].chances += 1;
        } else if quality < 4 {
            m.sides[which].chances += 1;
        }
    } else if kind < 98 {
        load_event_sides(m, which, records.as_deref(), random);
        set_piece(m, which, quality, records.and_then(|r| set_taker(m, which, r)));
    } else {
        load_event_sides(m, which, records.as_deref(), random);
        let keeper = foe_keeper(m, which, records.as_deref());
        big_chance(m, which, records.and_then(|r| big_taker(m, which, r)), keeper, random);
    }
}

/// The marked match's minute tail, the national half of `FUN_006f4744`:
/// the clubs' pair, each side's men worn ([`wear`], `FUN_00658b30`, the
/// first side first) and the block (`FUN_006fbc5e`) — nothing drawn —,
/// then the set pieces ([`set_pieces`]), the trailing side's talk
/// (`FUN_0041321d`), and open play ([`open_play`]) when the set piece
/// came to nothing.
fn national_minute(
    m: &mut Match,
    clock: &Clock,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    if let Some(records) = records.as_deref() {
        for which in 0..2 {
            wear(m, which, clock, records);
        }
    }
    let scored = set_pieces(m, clock, records.as_deref(), data, random);
    substitutions(m, clock, false, records.as_deref_mut(), data, random);
    // FUN_0063df96() pair the clubs again — silent.
    if !scored {
        open_play(m, clock, records, data, random);
    }
}

/// A marked match's men tiring (`FUN_00658b30`): each man of the club's
/// formation (+0xa9a, a man sent off or hurt off an empty place) whose
/// minutes since he came on (+0x1d2) pass his condition at entry
/// (+0x19c) by more than ten loses (200 less that condition) / 10 of his
/// part (+0x11e) a minute, down to nought.
fn wear(m: &mut Match, which: usize, clock: &Clock, records: &Records) {
    let eleven = pitch_eleven(m, which, records);
    let side = &mut m.sides[which];
    for id in eleven.into_iter().filter(|&id| id != 0) {
        let Some(at) = side.entries.iter().position(|&e| e == id) else { continue };
        let condition = i32::from(side.conditions[at]);
        if condition + 10 < i32::from(clock.minute) - i32::from(side.came_at[at]) {
            let by = ((200 - condition) / 10) as i16;
            side.parts[at] = if side.parts[at] < by { 0 } else { side.parts[at] - by };
        }
    }
}

/// A marked match's minute ages the side's shots at goal and first cards
/// (`FUN_006f51c0`): each count's bit word shifts up a place, and a bit
/// that reached 0x400, raised ten minutes before, takes one off its
/// count first. A minute's second shot raises no second bit, so it never
/// ages out.
fn cool_down(side: &mut Side) {
    const AGED: u16 = 0x400;
    for (count, bits) in [(&mut side.goal_shots, &mut side.goal_shot_bits), (&mut side.cautions[1], &mut side.caution_bits)] {
        if *bits & AGED != 0 && 0 < *count {
            *count -= 1;
        }
        *bits = (*bits & !AGED) << 1;
    }
}

/// Whether the set pieces (`FUN_006f543f`) settled the minute. The gates
/// `FUN_0065cf8d` ask whether a side's block carries its pressed marks at
/// +0x38 bits 0x40/0x80 — they stand clear, so the set piece goes on. Both
/// sides then ask for the minute's extra ([`ask_extra_minute`]), the
/// second's ask only when the first came to nothing. An ask granted runs
/// `FUN_0040be05`, whose scene, eleven throws and texts stand behind the
/// text settings' bit 0x100 (`DAT_00b5d178`, which only the text mode's
/// settings dialog `CKonfigTextmodus` sets; a new game's 0xff leaves it
/// clear, as every kept save has it): clear, it settles
/// the minute at once — no chooser, no keeper's roll, no open play, only
/// the minute's substitutions after. Past the tenth minute the national
/// chooser's moment runs as a foul (`FUN_0065b0b5`, `FUN_0065bd27` —
/// `booking`); past the 85th each keeper stands for the swap's roll
/// (`FUN_0065afe6`).
fn set_pieces(
    m: &mut Match,
    clock: &Clock,
    records: Option<&Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) -> bool {
    // FUN_0073f237's minute to the commentary; the block at DAT_00a35ea8
    // cleared — silent.
    crate::live::post(m, shown_at(clock), crate::live::Post::Minute(clock.minute));
    for side in &mut m.sides {
        cool_down(side);
    }
    if ask_extra_minute(m, 1, m.sides[0].style, m.nat_bits & 1 != 0, clock, random)
        || ask_extra_minute(m, 0, m.sides[1].style, m.nat_bits & 2 != 0, clock, random)
    {
        return true;
    }
    if clock.minute > 10 {
        let picked = national_chooser(m, records, random);
        if let (1 | 2, Some(records)) = (picked, records) {
            booking(m, picked as usize - 1, records, data, clock, random);
        }
    }
    if clock.minute > 0x55 {
        // A throw of three per side, the keeper's swap when zero; the scan
        // and the substitution it draws touch no generator.
        for _ in 0..2 {
            random.below(3);
        }
    }
    false
}

/// Whether a side asks for the minute's extra set piece (`FUN_0040bc96`):
/// `which` side the standing ([`standing`]) reads for, the side's style
/// byte's low two bits — its "Zeitspiel" setting — and whether the side
/// stands under the match's marker. The gate `DAT_00b5d14d` stands set in
/// a replay. Unmarked: from the 50th minute, a throw of 50 once the side
/// stands ahead. Marked: setting 1 throws below 10 in the 81..89 or
/// past-115 window and below 30 otherwise, 2 throws below 25 only from
/// ahead in 76..89, 3 throws below 30 when level and the kind word's high
/// byte under 63, and 0 throws nothing — the season's marked sides carried
/// 0, its marked sites drew nowhere.
fn ask_extra_minute(
    m: &Match,
    which: usize,
    style: u16,
    marked: bool,
    clock: &Clock,
    random: &mut Random,
) -> bool {
    if !marked {
        return clock.minute >= 0x32
            && standing(m, which) == 1
            && random.below(0x32) == 0;
    }
    match style & 3 {
        0 => false,
        1 => {
            let window = (clock.minute < 0x5a && 0x50 < clock.minute) || 0x73 < clock.minute;
            if window && random.below(10) == 0 {
                true
            } else {
                random.below(0x1e) == 0
            }
        }
        2 => {
            standing(m, which) == 1
                && 0x4b < clock.minute
                && clock.minute < 0x5a
                && random.below(0x19) == 0
        }
        _ => lead(m) == 0 && (m.kind & 0x7f00_0000) < 0x3f && random.below(0x1e) == 0,
    }
}

/// `FUN_00677f3c`'s standing over both legs (its `FUN_00677ed4`): each
/// side's first-leg byte summed with the foe's minute goals — 1 ahead, 2
/// behind, 0 level.
fn standing(m: &Match, which: usize) -> u8 {
    let (p1, p2, p3, p4) = if which == 0 {
        (m.leg[0] as i32, m.goals[1] as i32, m.leg[1] as i32, m.goals[0] as i32)
    } else {
        (m.leg[1] as i32, m.goals[0] as i32, m.leg[0] as i32, m.goals[1] as i32)
    };
    let a = p1 + p2;
    let b = p3 + p4;
    if b < a {
        1
    } else if a < b {
        2
    } else if p2 < p3 {
        2
    } else if p3 < p2 {
        1
    } else {
        0
    }
}

/// Which side has the national minute's set moment, `FUN_006f64c7`: the
/// chance slot at +0x450 gives the header, `below(11 - slot)·5+7` the step
/// both sides throw from. Where the record's kind word at +0x20 stands
/// under 63 each side's step moves before its throw ([`chooser_step`]):
/// ten up when the side's human manager bribed the referee, ten down when
/// the side's club number (+0x103) is the referee's byte at +0x458, never
/// under 7. The referee's lean at +0x454 ([`Match::referee_lean`], low two
/// bits) then lifts the first side's moved step five (1), or the second's
/// step five before it moves (2). The tier's multiplier times the step
/// then throws, under 9 claiming the moment — narrower than the plain
/// chooser's ten. 1 is the first side, 2 the second, 0 nobody.
fn national_chooser(m: &Match, records: Option<&Records>, random: &mut Random) -> u8 {
    let header = random.below(0xb - u32::from(m.chance_slot)) as i32 * 5;
    let moves = m.kind < 0x3f;
    // 0x6f6500..0x6f6553: the first side's step moved, 0x6f6553..0x6f658b
    // the lean's five on it or on the second's
    let mut first = header + 7;
    if moves {
        first = chooser_step(m, 0, first, records);
    }
    let mut second = header + 7;
    match m.referee_lean & 3 {
        1 => first += 5,
        2 => second += 5,
        _ => {}
    }
    if let Some(mult) = tier_mult(&m.sides[0]) {
        if random.below((mult * first) as u32) < 9 {
            return 1;
        }
    }
    // 0x6f66b3..: the second side's step moved after the first's throw
    if moves {
        second = chooser_step(m, 1, second, records);
    }
    if let Some(mult) = tier_mult(&m.sides[1]) {
        if random.below((mult * second) as u32) < 9 {
            return 2;
        }
    }
    0
}

/// A side's step moved for the national chooser ([`national_chooser`]):
/// ten up when its club's human (+0x8a) manager's flags (object +0xf8,
/// `FUN_0069c817`) carry the bribed referee ([`crate::illegal::REFEREE_BRIBED`]),
/// ten down when the club's number byte (+0x103, a national side's 200)
/// is the referee's byte 7 at +0x458 — a plain fixture's 0xffff matches
/// none — and floored at 7.
fn chooser_step(m: &Match, which: usize, step: i32, records: Option<&Records>) -> i32 {
    let bribed = records.is_some_and(|records| {
        club_object(m, which, records)
            .and_then(|team| usize::from(team.human()).checked_sub(1))
            .and_then(|slot| records.managers.get(slot))
            .is_some_and(|manager| manager.illegal_closed() & crate::illegal::REFEREE_BRIBED != 0)
    });
    let mut step = step;
    if bribed {
        step += 10;
    }
    if i32::from(m.ids[which * 2 + 1] as u8) == i32::from(m.referee) {
        step -= 10;
    }
    step.max(7)
}

/// Open play's minute, `FUN_006f562b`: the attack pairs scaled to 150
/// together against their own sum, the pair times ten a side as its
/// weight, the hold and the support pair summed whole in the minute's
/// totals, the ground's owner lifting the first side's weight a twelfth,
/// a side with fewer men on the pitch losing 1.15 a man, a side ahead of
/// the other's total by 60, 40 or 20 lifting its own weight 1.2, 1.15 or
/// 1.1, and the side of the lower attitude lifting its weight five percent
/// a step. Then both sides' formation men throw
/// ([`formation_throws`]), and each side's gate: a throw of ten thousand —
/// doubled past six goals for the side — against its weight. A miss runs
/// the red's window (6990..6994, `straight_red`) and the injury's
/// (9000 to 9000 and the side's [`Match::injury_window`], `injury`); a
/// hit draws the
/// chance's kind out of 201 and hands it to the duel engine
/// (`FUN_0073ae43`, [`duel::duel`]) with the side as the attacker.
fn open_play(
    m: &mut Match,
    clock: &Clock,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    let texts = data.and_then(|d| d.texts.as_ref());
    // FUN_0073f237's pack, the clubs' pair (`FUN_0063dd1c`) and their
    // formation counts (`FUN_006f6bd0`), `FUN_0070c23c` — nothing drawn.
    let mut w = [
        [m.sides[0].rated[3] as f32, m.sides[0].rated[2] as f32],
        [m.sides[1].rated[3] as f32, m.sides[1].rated[2] as f32],
    ];
    let pair = [w[0][0] + w[0][1], w[1][0] + w[1][1]];
    let sum = pair[0] + pair[1];
    if 2.0 < sum {
        let f = 150.0 / sum;
        for side in w.iter_mut() {
            for x in side.iter_mut() {
                *x *= f;
            }
        }
    }
    let t = [
        m.sides[0].rated[4] as f32
            + (m.sides[0].rated[0] as i32 + m.sides[0].rated[1] as i32) as f32
            + pair[0],
        m.sides[1].rated[4] as f32
            + (m.sides[1].rated[0] as i32 + m.sides[1].rated[1] as i32) as f32
            + pair[1],
    ];
    let mut weight = [
        (w[0][0] + w[0][1]) * 10.0,
        (w[1][0] + w[1][1]) * 10.0,
    ];
    if m.ids[1] == 200 {
        if m.home_nation == m.ids[0] as u8 {
            weight[0] += weight[0] / 12.5;
        }
    } else if m.home_nation == m.ids[0] as u8 && m.home_id == m.ids[1] {
        weight[0] += weight[0] / 12.5;
    }
    // `FUN_006f6bd0`'s counts of each side's men on the pitch (the club's
    // eleven at +0xa9a, a man sent off gone from it): the difference,
    // held to three, divides the short side's weight by 1.15 per man
    // (0x6f5807..0x6f5899).
    if let Some(records) = records.as_deref() {
        let men = [0, 1].map(|w| pitch_eleven(m, w, records).iter().filter(|&&id| id != 0).count() as i32);
        let short = (men[0] - men[1]).clamp(-3, 3);
        if short != 0 {
            let side = usize::from(short > 0);
            weight[side] = (f64::from(weight[side]) / 1.15f64.powi(short.abs())) as f32;
        }
    }
    if t[0] >= t[1] + 60.0 {
        weight[0] *= 1.2;
    } else if t[0] >= t[1] + 40.0 {
        weight[0] *= 1.15;
    } else if t[0] >= t[1] + 20.0 {
        weight[0] *= 1.1;
    } else if t[1] >= t[0] + 60.0 {
        weight[1] *= 1.2;
    } else if t[1] >= t[0] + 40.0 {
        weight[1] *= 1.15;
    } else if t[1] >= t[0] + 20.0 {
        weight[1] *= 1.1;
    }
    // 0x6f5966..0x6f5a0e: the sides' attitudes (+0x14e less +0x342, held
    // to four) lift the lower side's weight five percent a step — the
    // double 0.05 at 0x833f10
    let lean = (i32::from(m.sides[0].attitude) - i32::from(m.sides[1].attitude)).clamp(-4, 4);
    if lean < 0 {
        weight[0] = (f64::from(weight[0]) - f64::from(weight[0]) * 0.05 * f64::from(lean)) as f32;
    } else if lean > 0 {
        weight[1] = (f64::from(weight[1]) * 0.05 * f64::from(lean) + f64::from(weight[1])) as f32;
    }
    formation_throws(m, 0, clock.minute, records.as_deref(), random);
    formation_throws(m, 1, clock.minute, records.as_deref(), random);
    let limit: i16 = if clock.minute > 0x2d { 10 } else { 6 };
    // whether the first side's chance, hurt or red came (0x6f562b's
    // `bVar4`), which tells the minute again behind its notes
    let mut came = false;
    let mut roll = random.below(10000) as i16;
    if 6 < m.goals[0] {
        roll <<= 1;
    }
    if (roll as i32) < weight[0] as i32 && m.goals[0] < limit {
        // FUN_0065c3e0 silent
        if let Some(kind) = duel::kind_of(random.below(0xc9)) {
            came = true;
            let d = duel::duel(m, clock, true, kind, records.as_deref_mut(), data, texts, random);
            if let Some(records) = records.as_deref_mut() {
                book_duel_injuries(records, &d.injuries);
            }
        }
    } else if roll < 0x1b4e || 0x1b52 < roll {
        if (9000..=9000 + i32::from(m.injury_window[0])).contains(&i32::from(roll)) {
            came = true;
            if let Some(records) = records.as_deref_mut() {
                injury(m, 0, clock.minute, records, random);
            }
        }
    } else {
        came = true;
        if let Some(records) = records.as_deref() {
            straight_red(m, 0, records, data, clock, random);
        }
    }
    // What the side's events left (`m.cards`, `FUN_00413115` when a mark
    // stands), then the bench's notes on the first side's men.
    if m.cards != [0, 0] {
        pass_on_marks(m, clock, records.as_deref_mut(), data, random);
    }
    bench_notes(m, 0, clock, records.as_deref(), random);
    if came {
        crate::live::post(m, shown_at(clock), crate::live::Post::Minute(clock.minute));
    }
    let mut roll = random.below(10000) as i16;
    if 6 < m.goals[1] {
        roll <<= 1;
    }
    if weight[1] <= roll as f32 || limit <= m.goals[1] {
        if roll < 0x1b4e || 0x1b52 < roll {
            if (9000..=9000 + i32::from(m.injury_window[1])).contains(&i32::from(roll)) {
                if let Some(records) = records.as_deref_mut() {
                    injury(m, 1, clock.minute, records, random);
                }
            }
        } else if let Some(records) = records.as_deref() {
            straight_red(m, 1, records, data, clock, random);
        }
    } else if let Some(kind) = duel::kind_of(random.below(0xc9)) {
        let d = duel::duel(m, clock, false, kind, records.as_deref_mut(), data, texts, random);
        if let Some(records) = records.as_deref_mut() {
            book_duel_injuries(records, &d.injuries);
        }
    }
    if m.cards != [0, 0] {
        pass_on_marks(m, clock, records.as_deref_mut(), data, random);
    }
    bench_notes(m, 1, clock, records.as_deref(), random);
    // FUN_00614c82 and FUN_00614e69 (whose throw stands behind the same
    // gate) ask the text settings' bit 0x800, the pass of kind 0x16 their
    // bit 0x400, which only the text mode's settings dialog sets; the
    // clubs' pair closes — silent.
}

/// The texts of the bench's notes (`DAT_0089fd44`, `DAT_0089fd48`,
/// `DAT_0089fd50`, `DAT_0089fd56`), one drawn of each row: a man fouled
/// again and again wants to come off, the co-trainer finds a man off his
/// game, a man has cramp, a man is spent.
const FOULED_OFF: [u16; 2] = [0x1117, 0x1118];
const OFF_HIS_GAME: [u16; 4] = [0x1119, 0x111a, 0x111b, 0x111c];
const CRAMP: [u16; 3] = [0x111d, 0x111e, 0x111f];
const SPENT: [u16; 4] = [0x1120, 0x1121, 0x1122, 0x1123];
/// The foul tally ([`FOULS_MADE`]) that has a man ask to come off, the
/// tally every pass leaves, and the bit of the man's +0x14 (the record's
/// [`crate::records::Player::knocks`]) that lets him ask.
const FOULED_OFTEN: u8 = 3;
const FOULED_PAST: u8 = 4;
const FOULED_ASKS: u16 = 0x40;
/// The ledger bit of a man the bench noted ([`Side::ledger`]).
const LEDGER_NOTED: u8 = 8;
/// The bench's throws and bounds: one in 150 a man, spent under twenty
/// at entry, cramp under thirty past the 70th minute; the co-trainer's
/// throw of sixty less his competence past the 60th minute, his man more
/// than a grade worse than the next, and only while the side's talks
/// ([`Side::talks`]) stand under three.
const NOTE_ODDS: u32 = 0x96;
const SPENT_BELOW: u8 = 0x14;
const CRAMP_BELOW: u8 = 0x1e;
const CRAMP_AFTER: i16 = 0x46;
const COACH_ODDS: i32 = 0x3c;
const COACH_AFTER: i16 = 0x3c;
const COACH_GAP: i16 = 10;
const COACH_TALKS: u8 = 3;

/// The bench's notes on a side's men, behind the side's chance in open
/// play (`FUN_0065d044` the first side's, `FUN_0065d771` the second's).
/// Each man of places two to eleven of the club's formation (+0xa9a) in
/// its squad and entered: with his foul tally at three and his +0x14 bit
/// 0x40 his part sinks by ten — the second side's rises by ten, the
/// original's sign kept (`FUN_00658864`) — and on a day told in the live
/// text he asks to come off (a text of [`FOULED_OFF`]); his tally then
/// stands at four whatever it was. On such a day a human's club
/// (+0x8a) throws one in 150 for each man not yet noted (ledger bit 8):
/// one entered spent ([`SPENT`]), or past the 70th minute one nearly so
/// has cramp ([`CRAMP`]), and the man stands noted. Then its co-trainer
/// (+0x84) throws sixty less his competence; past the 60th minute the
/// man graded worst ([`grade_now`]) more than a grade below the next,
/// unnoted and without a goal today (live +0xc3), is off his game
/// ([`OFF_HIS_GAME`]). Each note goes to a marked match's commentary on
/// its own, the man in the colour `FUN_0073ad9b` gives his club.
fn bench_notes(m: &mut Match, which: usize, clock: &Clock, records: Option<&Records>, random: &mut Random) {
    let Some(records) = records else { return };
    let Some(team) = club_object(m, which, records) else { return };
    let coached = |w: usize| !side_abroad(m, w, records) && club_object(m, w, records).is_some_and(|t| t.humans()[0] != 0);
    let (ours, theirs) = (coached(which), coached(1 - which));
    // `FUN_0073ad9b` with the side's club first: red for a human's club
    // against a computer's, or the first side's where both are humans'
    let red = ours && (which == 0 || !theirs);
    let note = |m: &Match, texts: &[u16], man: u16, random: &mut Random| {
        let text = texts[random.below(texts.len() as u32) as usize];
        crate::live::post(m, shown_at(clock), crate::live::Post::Note { text, man, red });
    };
    let squad = team.players();
    let eleven = pitch_eleven(m, which, records);
    for &id in eleven.iter().take(11).skip(1) {
        if id == 0 || !squad.contains(&id) {
            continue;
        }
        let Some(i) = m.sides[which].entries.iter().position(|&e| e == id) else { continue };
        if m.sides[which].tallies[FOULS_MADE][i] == FOULED_OFTEN
            && records.player(id).is_some_and(|p| p.knocks() & FOULED_ASKS != 0)
        {
            part_less(m, id, if which == 0 { 10 } else { -10 });
            if clock.live_text {
                note(m, &FOULED_OFF, id, random);
            }
        }
        m.sides[which].tallies[FOULS_MADE][i] = FOULED_PAST;
        if clock.live_text && ours && random.below(NOTE_ODDS) == 0 && m.sides[which].ledger[i] & LEDGER_NOTED == 0 {
            let condition = m.sides[which].conditions[i];
            let texts: &[u16] = if condition < SPENT_BELOW {
                &SPENT
            } else if clock.minute > CRAMP_AFTER && condition < CRAMP_BELOW {
                &CRAMP
            } else {
                continue;
            };
            m.sides[which].ledger[i] |= LEDGER_NOTED;
            note(m, texts, id, random);
        }
    }
    let coach = team.co_trainer();
    if !(clock.live_text && ours && coach != 0 && m.sides[which].talks < COACH_TALKS) {
        return;
    }
    // `FUN_006317c6`: an id past the persons' reads a blank record
    let competence = u16::try_from(coach)
        .ok()
        .filter(|id| (1..PERSON_IDS).contains(id))
        .and_then(|id| records.persons.get(usize::from(id)))
        .map_or(0, |p| i32::from(p.competence()));
    if random.below((COACH_ODDS - competence) as u32) != 0 || clock.minute <= COACH_AFTER {
        return;
    }
    let (mut worst, mut next, mut at) = (0i16, 0i16, None);
    for (place, &id) in eleven.iter().enumerate().take(11).skip(1) {
        if id == 0 {
            continue;
        }
        let grade = i16::from(grade_now(m, id, clock.minute));
        if worst < grade {
            (next, worst, at) = (worst, grade, Some(place));
        } else if next < grade {
            next = grade;
        }
    }
    let Some(id) = at.map(|place| eleven[place]) else { return };
    if worst == 0 || next == 0 || worst - next <= COACH_GAP || !squad.contains(&id) {
        return;
    }
    let side = &m.sides[which];
    let Some(i) = side.entries.iter().position(|&e| e == id) else { return };
    if side.goal_book.iter().any(|g| g.0 == id) || side.ledger[i] & LEDGER_NOTED != 0 {
        return;
    }
    m.sides[which].ledger[i] |= LEDGER_NOTED;
    note(m, &OFF_HIS_GAME, id, random);
}

/// A man's part lowered by `by` (`FUN_00658864`), on the first entry
/// naming him — the first side's list first —, nought where it stands
/// under `by`.
fn part_less(m: &mut Match, id: u16, by: i16) {
    for side in &mut m.sides {
        if let Some(i) = side.entries.iter().position(|&e| e == id) {
            let part = &mut side.parts[i];
            *part = if *part < by { 0 } else { *part - by };
            return;
        }
    }
}

/// A man's grade as it stands at the minute (`FUN_006580b2`): the grade
/// byte of the first slot naming him, the sides' lists walked side by
/// side; a closed grade as it closed, any other drawn toward three over
/// the minute and thirty, at most ninety ([`grade_over`]); a man of
/// neither list the entry grade.
fn grade_now(m: &Match, id: u16, minute: i16) -> u8 {
    let over = (minute + 30).clamp(30, 90);
    for k in 0..LEDGER_SLOTS {
        for side in &m.sides {
            if side.entries[k] == id {
                let grade = side.grades[k];
                return if grade & GRADE_MARKS == GRADE_MARKS { grade & GRADE_BITS } else { grade_over(grade, over) };
            }
        }
    }
    GRADE_ENTERED
}

/// A man's grade as the live display takes it (`FUN_006581cd`): as
/// [`grade_now`] over the minutes he stood, its marks kept.
fn shown_grade(m: &Match, id: u16, stood: i16) -> u8 {
    let over = (stood + 30).clamp(30, 90);
    for k in 0..LEDGER_SLOTS {
        for side in &m.sides {
            if side.entries[k] == id {
                let grade = side.grades[k];
                return if grade & GRADE_MARKS == GRADE_MARKS { grade } else { grade_over(grade, over) | grade & GRADE_MARKS };
            }
        }
    }
    GRADE_ENTERED
}

/// The live display's elevens of a marked match (`FUN_0070c334`): each
/// place of the side's formation +0xa9a — a man sent or hurt off leaving
/// his empty ([`pitch_eleven`]) — with the man's grade as it stands over
/// the minutes he stood ([`shown_grade`] over `FUN_00705e67`: the
/// clock's minute less his +0x58, the minute he came on, nought for the
/// eleven), his goals of the match (his live +0xc3, one a goal of his
/// side's book) and his live +0x57 bits under 0x38, 8 the caution.
fn show_line_up(m: &Match, clock: &Clock, records: Option<&Records>) {
    let Some(records) = records else { return };
    if !crate::live::logs(m) {
        return;
    }
    let elevens = [0, 1].map(|which| {
        let side = &m.sides[which];
        let mut places = [crate::live::Shown::default(); 11];
        for (place, id) in places.iter_mut().zip(pitch_eleven(m, which, records)) {
            if id == 0 || records.player(id).is_none() {
                continue;
            }
            let entry = side.stood.iter().find(|e| e.0 == id);
            let stood = match entry {
                Some(e) if e.1 & SWAPPED_OFF != 0 => i16::from(e.2),
                Some(e) => clock.minute - i16::from(e.2),
                None => clock.minute,
            };
            let bits = entry.map_or(0, |e| e.1) | if side.booked.contains(&id) { CAUTIONED } else { 0 };
            *place = crate::live::Shown {
                id,
                grade: shown_grade(m, id, stood),
                goals: side.goal_book.iter().filter(|g| g.0 == id).count() as u8,
                bits: bits & crate::live::SHOWN_BITS,
            };
        }
        places
    });
    crate::live::line_up(m, shown_at(clock), elevens);
}

/// A grade's tenths drawn toward three over `over` minutes against
/// ninety, held to one to six in halves (`FUN_0065803c`).
fn grade_over(grade: u8, over: i16) -> u8 {
    let tenths = (i16::from(grade & GRADE_BITS) - 30) * 90 / over + 30;
    (if tenths < 10 { 10 } else if tenths < 61 { tenths / 5 * 5 } else { 60 }) as u8
}

/// The side's formation men, `FUN_006f529d`: each man on the pitch whom
/// the side's entered list names throws below 75, the throw shifting his
/// grade ([`FORM_SHIFTS`], [`shift_grade`]); a man not yet graded who
/// came on (+0x1d2, nought for the eleven) more than twenty minutes
/// before the clock's minute takes the mark 0x80.
fn formation_throws(m: &mut Match, which: usize, minute: i16, records: Option<&Records>, random: &mut Random) {
    let Some(records) = records else { return };
    for id in pitch_eleven(m, which, records) {
        if id == 0 {
            continue;
        }
        let side = &mut m.sides[which];
        let Some(i) = side.entries.iter().position(|&e| e == id) else { continue };
        if let Some(&by) = FORM_SHIFTS.get(random.below(0x4b) as usize) {
            shift_grade(&mut side.grades[i], by);
        }
        let came_on = i16::from(side.came_at[i]);
        if side.grades[i] & GRADE_MARKS == 0 && came_on + GRADE_AFTER < minute {
            side.grades[i] |= GRADE_STOOD;
        }
    }
}

/// A grade byte shifted (`FUN_00657e01`): its tenths less `by`, held to
/// [`GRADE_HELD`], its marks kept.
fn shift_grade(grade: &mut u8, by: i16) {
    let tenths = (i16::from(*grade & GRADE_BITS) - by).clamp(GRADE_HELD.0, GRADE_HELD.1);
    *grade = tenths as u8 | *grade & GRADE_MARKS;
}

/// A man's grade shifted on both sides (`FUN_00657ef8`): the first slot
/// of each side's entered list naming him (`FUN_00657e65`).
fn shift_grades(m: &mut Match, id: u16, by: i16) {
    for side in &mut m.sides {
        if let Some(i) = side.entries.iter().position(|&e| e == id) {
            shift_grade(&mut side.grades[i], by);
        }
    }
}

/// A marked match's grades at the break (`FUN_006f85b7` over the row,
/// `FUN_006f8540` over each club object's +0xb50, a finished match
/// passed by): each man who played so far (his +0x57 bit 1) takes his
/// first half's grade into the high four bits of his grade byte, the
/// low ones cleared; the close ors the match's grade in below them
/// ([`post_match_grades`]). The half's grade is the close's own reading
/// ([`marked_grade`]): `FUN_006f8256` with +0x474 set throws nothing,
/// and finds the man in the side whose club `FUN_006782aa` names first
/// or second.
fn half_time_grades(m: &Match, records: &mut Records) {
    if m.flags & FINISHED != 0 || m.nat_bits == 0 {
        return;
    }
    for which in 0..2 {
        let squad = club_object(m, which, records).map(|t| t.players()).unwrap_or_default();
        for id in squad {
            let Some(p) = records.player_mut(id) else { continue };
            if p.match_bits() & STARTED != 0 {
                p.set_grade(marked_grade(&m.sides[which], id) << HALF_GRADE_SHIFT);
            }
        }
    }
}

/// Where the grade byte keeps the first half's grade.
const HALF_GRADE_SHIFT: u8 = 4;

/// A marked match's grade of a man (`FUN_006f7f6f` with +0x474 set, no
/// throw): his side's grade byte over [`MARKED_STEP`], held to
/// [`MARKED_HELD`]; a man the side did not enter, or one unmarked, a
/// nought.
fn marked_grade(side: &Side, id: u16) -> u8 {
    match side.entries.iter().position(|&e| e == id) {
        Some(i) if side.grades[i] & GRADE_MARKS != 0 => {
            ((side.grades[i] & GRADE_BITS) / MARKED_STEP).clamp(MARKED_HELD.0, MARKED_HELD.1)
        }
        _ => 0,
    }
}

/// The set piece of a kind 90..97 chance (`FUN_00659b85`, and side two's
/// `FUN_0065a23a`): with its taker found the side's chance is counted, and
/// a perfect shot — quality 1, drawn back in the frame — is a goal; the
/// event itself draws nothing. The taker's chances counter follows his
/// shot book as `FUN_00740a66` follows `FUN_00740a07`, and a perfect
/// shot his own counters as `FUN_00740aad` behind it, under kind one —
/// the free kick — both waiting in the side's book lists; at the event's
/// open `FUN_00740a07` lifts the taker's free-kick byte at live +0x4e,
/// the record's +0x24d first byte, and the club's taken pair at live
/// +0xdec, the record's +0x334 — waiting in the side's shot list; the
/// post-goal talk
/// (`FUN_0065e118`) and the crowd's shout (`FUN_0069e224`, `FUN_0069e2b9`,
/// and `FUN_004fc297` for a national side) are seams; none draws either. A human side's
/// taker is the manager's designated man: his club's saved direct free
/// kick list, read by `FUN_0069ac7d` and put in every reader's order by
/// `FUN_006dc332` — see `set_taker` below.
fn set_piece(m: &mut Match, which: usize, quality: u8, taker: Option<u16>) {
    let Some(taker) = taker else {
        return;
    };
    // `FUN_00740a07` stands at the event's very open: the attempt lifts
    // the taker's taken free-kick byte and the club's taken pair, the
    // perfect shot's goal only the scored one beside them
    book_shot(m, which, taker, false);
    // `FUN_00740a66` follows the shot book before the shot is judged:
    // every found taker takes the chance, the goal or miss aside
    book_in(&mut m.sides[which].chance_book, taker);
    if quality == 1 {
        // `FUN_00740aad` kind one behind it: the perfect set-piece shot
        // is the scorer's free kick goal
        book_goal(m, which, taker, 1);
        score(m, which);
        list_goal(m, which, taker, 0, 1);
    }
    m.sides[which].chances += 1;
}

/// The big chance from kind 98 (`FUN_00659945`, side two's `FUN_00659ff9`):
/// with its taker found, one hundred-wide roll; under 0x50 the first
/// side's chance is a goal, under 0x46 only the second's — the visitor's
/// big chance lies more often. A chance is counted either way, and the
/// taker's shot stands in the record's ledger before the roll —
/// `FUN_00740996` marks him whichever way the ball goes; its counters —
/// the man's taken penalty byte at live +0x4c, the record's +0x24b first
/// byte, and the club's awarded pair at live +0xdea, the record's +0x332
/// — wait in the side's shot list;
/// the taker's chances counter (`FUN_00740a66` right behind the book)
/// waits in the side's book list; the goal is his own counters
/// (`FUN_00740aad`) under kind nought — the penalty — waiting in the
/// side's goal list, while the miss's book (`FUN_00740f33`,
/// lifting the taken penalty byte where the scored one would stand in the
/// scorer's own books) waits its name in the side's penalty list; the
/// defending line-up's first man — its keeper — takes the chance
/// himself: the miss branch lifts his saved byte, the goal branch the
/// conceded one (`FUN_00741038`, `FUN_00740fb6`), waiting in the side's
/// keeper list; his mood byte shifts with both, a live byte with no
/// save copy — as with `FUN_00740f33`. As in the set piece a human side's man comes from his
/// club's list — for the big chance the penalty list, read by
/// `FUN_0069b17b`; see `big_taker` below.
fn big_chance(m: &mut Match, which: usize, taker: Option<u16>, keeper: u16, random: &mut Random) {
    let Some(taker) = taker else {
        return;
    };
    book_event(m, taker, LEDGER_SHOT);
    // `FUN_00740996`'s counters ride with that ledger mark, before the
    // roll: the attempt lifts the taker's taken penalty byte and the
    // club's awarded pair — a wide chance lifts the taken byte once
    // more in the miss branch below, so the wide penalty's byte moves
    // twice, the scored one's once
    book_shot(m, which, taker, true);
    book_in(&mut m.sides[which].chance_book, taker);
    if (random.below(100) as i32) < if which == 0 { 0x50 } else { 0x46 } {
        // `FUN_00740aad` kind nought at the goal: the big chance stands
        // as the man's penalty in his own books
        book_goal(m, which, taker, 0);
        score(m, which);
        list_goal(m, which, taker, 0, 0);
        // right after the goal write, `FUN_00740fb6` gives the foe
        // keeper the conceded byte
        book_keeper(m, which, keeper, false);
    } else {
        // the original's miss branch lifts the taker's taken counter
        // (`FUN_00740f33`) and the foe keeper's saved one
        // (`FUN_00741038`); the scored one would stand in the scorer's
        // own books (`FUN_00740aad` kind nought) in the goal list
        book_in(&mut m.sides[which].penalty_book, taker);
        book_keeper(m, which, keeper, true);
    }
    m.sides[which].chances += 1;
}

/// One more name in a side's waiting book list, first free slot; ids
/// never stand at nought. Eighteen places serve one side's goals for a
/// whole walk, as the ledger's slots serve its men.
fn book_in(list: &mut [u16; LEDGER_SLOTS], id: u16) {
    if let Some(slot) = list.iter_mut().find(|s| **s == 0) {
        *slot = id;
    }
}

/// A straight red's kind beside its man ([`Side::red_kinds`]), first
/// free slot.
pub(super) fn book_red_kind(side: &mut Side, id: u16, kind: i16) {
    if let Some(slot) = side.red_kinds.iter_mut().find(|s| s.0 == 0) {
        *slot = (id, kind);
    }
}

/// The matchday's strips of each man who stood on a league match's pitch
/// (`FUN_006ff2f7` in the graded pass, for a match whose +0x45e holds a
/// matchday: a league kind, below 0x3f, of a game not of the day's own
/// list, its kind's low six bits the index): R+0x2eb his goals and
/// assists of the match, at most fifteen each, in the high and the low
/// nibble; R+0x319, held to the forty-sixth, 0x40 he started, 0x80 he
/// came on, 0xc0 he went off, his grade in bits 2 to 5 and his card in
/// the low two — 1 a yellow, 2 a second yellow, 3 a straight red. The
/// original writes them at the man's grade, from his live object's
/// match goals and assists (+0x4a, +0x4b), bits (+0x57) and grade
/// (+0xb8), all of which the record holds once the walk's books stand
/// ([`post_match_books`], [`match_bytes`], [`post_match_grades`]). A
/// man of no minutes keeps his strips as they were.
fn matchday_strips(m: &Match, records: &mut Records) {
    if m.kind & 0x7f00_0000 != 0 || m.exhibition {
        return;
    }
    let at = (m.kind & 0x3f) as usize;
    for which in 0..2 {
        for (id, _) in stood_men(m, which, records) {
            let Some(p) = records.player_mut(id) else { continue };
            let bits = p.match_bits();
            let card = if bits & STRAIGHT_RED != 0 {
                3
            } else if bits & SECOND_YELLOW != 0 {
                2
            } else {
                u8::from(bits & CAUTIONED != 0)
            };
            let played = if bits & 1 == 0 {
                0
            } else if bits & SWAPPED_OFF != 0 {
                0xc0
            } else if bits & (CAME_ON & !STARTED) != 0 {
                0x80
            } else {
                0x40
            };
            let mut goals = p.matchday_goals();
            if let Some(g) = goals.get_mut(at) {
                *g = p.last_goals().min(15) << 4 | p.last_assists().min(15);
                p.set_matchday_goals(goals);
            }
            let mut strip = p.matchdays();
            strip[at.min(0x2d)] = played | card | (p.grade() & 0xf) << 2;
            p.set_matchdays(strip);
        }
    }
}

/// One more scorer in a side's waiting goal list, with his shot's kind —
/// first free slot; as in `book_in` the id never stands at nought.
fn book_goal(m: &mut Match, which: usize, id: u16, kind: i16) {
    if let Some(slot) = m.sides[which].goal_book.iter_mut().find(|s| s.0 == 0) {
        *slot = (id, kind);
    }
}

/// The foe keeper of a big chance: the original reads the defending
/// club's line-up block, its first short naming the keeper, and lifts
/// him in both of the event's branches — `FUN_00741038` his saved byte
/// at the miss, `FUN_00740fb6` the conceded one at the goal, both
/// behind the usual kind gate and asking a club man by the player
/// object's type byte +0x3. The line-up's first short is read at the
/// chance ([`foe_keeper`]); its nought books nobody. A national tie's
/// keeper fails the type byte, and the replica stands national ties off
/// the books through `nat_bits` besides.
fn book_keeper(m: &mut Match, which: usize, id: u16, saved: bool) {
    if id == 0 {
        return;
    }
    if let Some(slot) = m.sides[which].keeper_book.iter_mut().find(|s| s.0 == 0) {
        *slot = (id, saved);
    }
}

/// The keeper facing side `which`'s big chance (`FUN_00659945`'s
/// `pCVar4->lineup`): the first place of the defending club's formation
/// as the walk has left it — a keeper swapped off has handed it to the
/// man who came on, one sent off has left it empty. With no club record
/// to hold the formation (a club abroad, or a walk without the save) the
/// side's first entered man stands for it, the keeper the walk entered
/// before its first minute (`fill_entries`).
fn foe_keeper(m: &Match, which: usize, records: Option<&Records>) -> u16 {
    let entered = m.sides[1 - which].entries[0];
    records.and_then(|r| pitch_eleven(m, 1 - which, r).first().copied()).unwrap_or(entered)
}

/// One more shot taker in a side's waiting shot list, first free slot,
/// with the shot's name — true the big chance's penalty, false the set
/// piece's free kick. `FUN_00740996` at the big chance's open and
/// `FUN_00740a07` at the set piece's both lift the taker's taken byte —
/// live +0x4c and +0x4e, the records' +0x24b and +0x24d first bytes —
/// and the attacking club's own counters at live +0xdea and +0xdec,
/// behind the usual kind gate. The club's scored byte beside them lifts
/// not with the attempt but at the goal — `FUN_007410ca`'s and
/// `FUN_007411ea`'s `+0xdeb` and `+0xdee`, standing in the side's goal
/// list behind kind nought and kind one — and a wide penalty lifts its
/// taken byte once more in the miss branch (`FUN_00740f33`).
fn book_shot(m: &mut Match, which: usize, id: u16, penalty: bool) {
    if let Some(slot) = m.sides[which].shot_book.iter_mut().find(|s| s.0 == 0) {
        *slot = (id, penalty);
    }
}

/// The quality-one shot's event (`FUN_00659d2b`, side two's `FUN_0065a3e1`):
/// one two-hundred-wide roll; on its very first throw the foe heads it into
/// his own keeper's net — the goal counts for the attacking side, and the
/// man is drawn out of the attacking eleven all the same: both events
/// hand `FUN_0077e3e8` the club `FUN_0077db3a` draws the scorer from,
/// and book him under the other (`FUN_00740d68`). Otherwise
/// the scorer and his assist come out of the attacking eleven
/// (`FUN_0077db3a`), the shot's outcome is drawn (`FUN_00740899`: under 30
/// a headed goal, under 50 a struck one, else wide or saved — the books'
/// concern alone) and the goal write (`FUN_007410ca`/`FUN_007411ea`) lands
/// unconditionally: a quality-one shot not turned into an own goal is a
/// goal, a scorer-less eleven's as well (the scorer's books then wait
/// for a man the pick did not name). The event's own
/// chance count closes it. A found own man is marked in the record's
/// ledger (`FUN_00740d68` before the goal write) — the first event to book
/// one; this event marks no shot: the shot's ledger bit comes from the big
/// chances and the plain event of qualities two and three (`FUN_00659311`,
/// not ported). The assist's and own-goal man's counters (`FUN_00740dc4`,
/// and `FUN_00740d68` beyond its ledger bit) stand booked through the
/// side's lists; a found scorer takes the chance counter too, as
/// `FUN_00740a66` gives the set pieces' and big chances' takers, and the
/// scorer's own counters (`FUN_00740aad`) follow right behind under the
/// outcome's kind — headed, struck, or the fifth when the draw names no
/// kind, the goal write standing either way — both waiting in the side's
/// book lists; the post-goal talk
/// (`FUN_0065e118`) and the crowd's shout (`FUN_0069e224`, `FUN_0069e2b9`,
/// `FUN_004fc297` for a national tie) draw nothing.
fn shot_event(
    m: &mut Match,
    which: usize,
    men: Option<(&[Shooter], &[Shooter])>,
    random: &mut Random,
) {
    if let Some((att, _)) = men {
        if random.below(200) == 0 {
            let own = own_goal_pick(att, random);
            if own != 0 {
                book_event(m, own, LEDGER_OWN);
                // `FUN_00740d68`'s other half: the blamed man takes the
                // own goal in his byte, booked under the defending side.
                book_in(&mut m.sides[1 - which].own_book, own);
                score(m, which);
                list_goal(m, which, own, 0, -1);
            }
        } else {
            // the attacking club's tactics flags (+0xac) pick the lanes'
            // base row, the side's marks (+0x40) the bands
            let side = &m.sides[which];
            let wide = duel::special(side.style) == duel::SPECIAL_WIDE;
            let lanes = duel::lane_weights(m, which == 0, wide);
            let (scorer, assist) = scorer_pick(att, lanes, side.marked, random);
            // FUN_00740899's outcome: under 30 headed, under 50 struck,
            // else no kind — the scorer's books and the goal write stand
            // either way
            let outcome = random.below(100) as i16;
            let kind = if outcome < 0x1e { 2 } else if outcome < 0x32 { 3 } else { -1 };
            if scorer != 0 {
                // `FUN_00740a66` first, then `FUN_00740aad`: the scorer
                // takes his chance count, and his books learn the kind
                book_in(&mut m.sides[which].chance_book, scorer);
                book_goal(m, which, scorer, kind);
                // `FUN_00740dc4` runs beside the scorer's books whenever
                // the pick named an assist.
                if assist != 0 {
                    book_in(&mut m.sides[which].assist_book, assist);
                }
            }
            // the goal write behind the scorer's books lands whether the
            // pick named a scorer or not: an amateur club's empty eleven
            // scores too
            score(m, which);
            list_goal(m, which, scorer, assist, kind);
        }
    }
    m.sides[which].chances += 1;
}

/// One place of a side's eleven as the shot event's picks weigh it (the
/// club object's formation at +0xa9a, the place's spot at +0xae6): the
/// man — nought for an empty place, or for one his club's squad does not
/// hold (`FUN_006968c4`) —, his spot, the kind of position the area under
/// it makes (`FUN_00696cc5`), his strength there as the line-up reckons
/// it (`FUN_006a144e`), his good word (the live +0x0c), whether his main
/// position is the keeper's (the live +0x03), and whether his manager's
/// tactics name him the man to spare (`FUN_0069bec0`: the human slot's
/// first tactics pick, `DAT_00a58402`; a computer club names nobody).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shooter {
    pub id: u16,
    pub spot: (i16, i16),
    pub kind: u8,
    pub rating: i16,
    pub good: u16,
    pub keeper: bool,
    pub spared: bool,
}

/// A side's eleven as the kick-off finds them, place by place
/// ([`Shooter`]): the spots and the men's strengths as [`side_parts`]
/// reads them, the formation's place order kept. The original reads the
/// live men at the moment of the shot; the replica's walk keeps no live
/// objects and changes none of what the strength reads within a match.
fn side_shooters(data: &crate::data::Data, records: &Records, team: &crate::records::Team) -> [Shooter; 11] {
    let pitch = &data.rules.pitch;
    let club = crate::load::club_state_as_it_stands(records, team, data);
    let squad = team.players();
    let mut men = [Shooter::default(); 11];
    for (slot, man) in men.iter_mut().enumerate() {
        man.spot = club.lineup.spots[slot];
        man.kind = pitch.kind_under(man.spot);
        let Some(k) = club.lineup.field[slot] else { continue };
        let (Some(live), Some(p)) = (club.players.get(k), squad.get(k).and_then(|&id| records.player(id))) else {
            continue;
        };
        man.id = p.id();
        man.rating = pitch.strength_at(live, crate::lineup::fitness_of(&club.fitness, k), man.kind) as i16;
        man.good = p.good();
        man.keeper = p.positions()[0] == world::GOALKEEPER;
    }
    men
}

/// The places of the attacking side's eleven its foe marks
/// (`FUN_006f794a` into the side's +0x40): each of the defender's markers
/// (the club object's +0xabe, read for eleven — the eleventh short is the
/// first marked man at +0xad2) that stands in his eleven, and whose man
/// (+0xad2, again eleven: the eleventh the first spot's across at +0xae6)
/// stands in the attacker's — an empty place answering a nought —, sets
/// that place's bit when the kinds under their spots let the one mark
/// the other ([`crate::marking::may_mark`]). A marker gone from his
/// eleven, or whose man is gone from the foe's, loses every pair he
/// stands in (`FUN_00698404` on the live club object, the pairs read
/// after it seeing them clear); `unpaired` gathers them, a bit by pair,
/// and the pairs a former reckoning cleared stand clear here. The record
/// keeps them until the grades clear every pair ([`post_match_grades`]).
fn marked_places(
    def: &crate::records::Team,
    def_men: &[Shooter; 11],
    att: &crate::records::Team,
    att_men: &[Shooter; 11],
    unpaired: &mut u16,
) -> u16 {
    let (mut markers, mut marked, spots) = (def.markers(), def.marked(), def.spots());
    for i in (0..marking::PAIRS).filter(|i| *unpaired & 1 << i != 0) {
        (markers[i], marked[i]) = (0, 0);
    }
    let (ours, theirs) = (def.lineup(), att.lineup());
    let mut bits = 0u16;
    for k in 0..11 {
        let marker = if k < marking::PAIRS { markers[k] } else { marked[0] };
        if marker == 0 {
            continue;
        }
        let man = if k < marking::PAIRS { marked[k] } else { spots[0][0] as u16 };
        let a = ours.iter().position(|&id| id == marker);
        match (a, a.and_then(|_| theirs.iter().position(|&id| id == man))) {
            (Some(a), Some(b)) => {
                if crate::marking::may_mark(def_men[a].kind, att_men[b].kind) {
                    bits |= 1 << b;
                }
            }
            _ => {
                for i in 0..marking::PAIRS {
                    if markers[i] == marker {
                        (markers[i], marked[i]) = (0, 0);
                        *unpaired |= 1 << i;
                    }
                }
            }
        }
    }
    bits
}

/// The side's places as the shot event weighs them: the kick-off's
/// ([`Side::shooters`]), a man sent off or hurt off leaving his place
/// empty as the original clears it in the formation, the man come on
/// standing in it ([`stand_shooter`]), and the man the
/// side's tactics spare marked so. A walk run without the kick-off has
/// none; its eleven stand in ([`shooter_of`]).
fn standing_shooters(m: &Match, which: usize, records: &Records) -> Vec<Shooter> {
    let side = &m.sides[which];
    let spared = tactics_pick(m, which, records, tactics::SPARE);
    let mut men: Vec<Shooter> = if side.shooters.iter().any(|s| s.id != 0) {
        side.shooters.to_vec()
    } else {
        side_men(m, which, records).into_iter().map(shooter_of).collect()
    };
    for man in men.iter_mut() {
        if side.sent_off.contains(&man.id) || side.injured.contains(&man.id) {
            man.id = 0;
        }
        man.spared = man.id != 0 && man.id == spared;
    }
    men
}

/// A man as the picks weigh him where no kick-off placed his side: his
/// main position for the spot's kind, no spot, and his strength there
/// with no position's toll, his morale whole and no knock —
/// `FUN_006a144e`'s reckoning on the save alone.
fn shooter_of(p: &Player) -> Shooter {
    Shooter {
        id: p.id(),
        kind: p.positions()[0],
        rating: ((i32::from(p.strength()) - 1) * 10 + statistics::form_today(p)).clamp(0, MOST_RATING) as i16,
        good: p.good(),
        keeper: p.positions()[0] == world::GOALKEEPER,
        ..Shooter::default()
    }
}

/// The most a man's strength on a spot counts (`FUN_006a144e`'s 0x8c).
const MOST_RATING: i32 = 140;

/// The shot's band of the kind of position under a man's spot
/// (`FUN_0077db3a`'s switch over `FUN_00696cc5`): the keeper takes no
/// shot at goal at all — the shot event asks with its seventh parameter
/// nought, so his tactics' trip forward (+0xac's 0x40) late in the match
/// never counts —, the back pair stands at one, the half pair at one, or
/// two on the eighth row down; the half-forward pair at three, the runner
/// at two, the forward at four, the spearhead at six, any other kind at
/// two. A place the foe marks ([`marked_places`]) drops the half-forward
/// to one, the forward to two and the spearhead to three.
fn shot_band(kind: u8, down: i16, marked: bool) -> i32 {
    match kind {
        1 => 0,
        2 | 3 => 1,
        4 | 5 if down == 8 => 2,
        4 | 5 => 1,
        6 | 7 if marked => 1,
        6 | 7 => 3,
        8 => 2,
        9 if marked => 2,
        9 => 4,
        10 if marked => 3,
        10 => 6,
        _ => 2,
    }
}

/// The power the scorer's list takes each lane's weight in hundredths to
/// (`FUN_0077db3a`'s 0.33 at 0x3fd51eb851eb851f); the assist's takes the
/// square root.
const SHOT_POW: f64 = 0.33;
/// What each of the good word's four low bits adds to a man's weight, and
/// what its 0x80 lifts the scorer's by.
const GOOD_BITS: [u16; 4] = [1, 2, 4, 8];
const GOOD_ADD: f64 = 2.0;
const GOOD_SHOT: u16 = 0x80;
const GOOD_LIFT: f64 = 1.2;
/// What the man the tactics spare keeps of his weights.
const SPARED: f64 = 0.7;

/// The lane's factor of a spot across (`FUN_0077db3a`): under the third
/// pixel the first lane's, under the eighth the first two's mean, under
/// the twelfth the second's, under the seventeenth the last two's mean,
/// else the third's.
fn lane_factor(across: i16, f: &[f64; 3]) -> f64 {
    if across < 3 {
        f[0]
    } else if across < 8 {
        (f[0] + f[1]) / 2.0
    } else if across < 0xc {
        f[1]
    } else if across < 0x11 {
        (f[1] + f[2]) / 2.0
    } else {
        f[2]
    }
}

/// Scorer and assist of the shot (`FUN_0077db3a`): every occupied place
/// of the attacking eleven ([`Shooter`]) with a band ([`shot_band`])
/// weighs `band × (strength + 5)`; a man whose main position is not the
/// keeper's takes two more for each of his good word's four low bits,
/// the scorer's weight then a fifth more for its 0x80; the man the
/// tactics spare keeps seven tenths of both; and both are bent by the
/// lane his spot's across falls in ([`lane_factor`]) — the three lanes'
/// weights of the attack (`FUN_0077e590`, [`duel::lane_weights`]), each
/// in hundredths to the power 0.33 for the scorer's list and its square
/// root for the assist's, nought for a lane under one. Each weight is cut
/// to a whole number and summed in a short. The scorer is drawn below
/// the first list's total — first cumulative above the draw, the head
/// when none; the assist below the second list's, the scorer lifted out
/// with the list rebased below his weight and the total with it. With no
/// listed man nothing is drawn at all.
fn scorer_pick(men: &[Shooter], lanes: [i16; 3], marked: u16, random: &mut Random) -> (u16, u16) {
    let factor = |x: i16, f: fn(f64) -> f64| if x < 1 { 0.0 } else { f(f64::from(x) / 100.0) };
    let shot_f = lanes.map(|x| factor(x, |v| v.powf(SHOT_POW)));
    let pass_f = lanes.map(|x| factor(x, f64::sqrt));
    let mut ids: Vec<u16> = Vec::new();
    let mut cums: Vec<i16> = Vec::new();
    let mut passes: Vec<i16> = Vec::new();
    let (mut cum, mut pass_cum) = (0i16, 0i16);
    for (slot, man) in men.iter().enumerate() {
        if man.id == 0 {
            continue;
        }
        let band = shot_band(man.kind, man.spot.1, slot < 16 && marked & (1 << slot) != 0);
        if band == 0 {
            continue;
        }
        let mut pass = f64::from(band * (i32::from(man.rating) + 5));
        let mut shot = pass;
        if !man.keeper {
            for bit in GOOD_BITS {
                if man.good & bit != 0 {
                    shot += GOOD_ADD;
                    pass += GOOD_ADD;
                }
            }
            if man.good & GOOD_SHOT != 0 {
                shot *= GOOD_LIFT;
            }
        }
        if man.spared {
            shot *= SPARED;
            pass *= SPARED;
        }
        shot *= lane_factor(man.spot.0, &shot_f);
        pass *= lane_factor(man.spot.0, &pass_f);
        cum = cum.wrapping_add(shot as i32 as i16);
        pass_cum = pass_cum.wrapping_add(pass as i32 as i16);
        ids.push(man.id);
        cums.push(cum);
        passes.push(pass_cum);
    }
    if ids.is_empty() {
        return (0, 0);
    }
    let draw = random.below(i32::from(cum).max(0) as u32) as i16;
    let j = cums.iter().position(|&c| c > draw).unwrap_or(0);
    let scorer = ids[j];
    if ids.len() == 1 {
        return (scorer, 0);
    }
    // lift the scorer out: the list above him shifts down by his weight
    let own = if j == 0 { passes[0] } else { passes[j].wrapping_sub(passes[j - 1]) };
    for c in passes.iter_mut().skip(j + 1) {
        *c = c.wrapping_sub(own);
    }
    ids.remove(j);
    passes.remove(j);
    let total = pass_cum.wrapping_sub(own);
    let draw = random.below(i32::from(total).max(0) as u32) as i16;
    (scorer, ids[passes.iter().position(|&c| c > draw).unwrap_or(0)])
}

/// The own-goal man out of the eleven it is handed (`FUN_0077e3e8`): each
/// occupied place weighed by the danger of the kind under its spot
/// (`OWN_GOAL_W`, the unclassified at nought) times
/// hundred less the man's strength there, summed in a short; one draw
/// below the total, first cumulative above it, the head when none;
/// nothing drawn when the weighted list stands empty. A total below
/// nought is drawn below sign-extended (0x77e513), so the draw falls
/// below its size and is set against the cumulatives as a short.
fn own_goal_pick(men: &[Shooter], random: &mut Random) -> u16 {
    let mut ids: Vec<u16> = Vec::new();
    let mut cums: Vec<i16> = Vec::new();
    let mut cum = 0i16;
    for man in men.iter().filter(|m| m.id != 0) {
        let danger = OWN_GOAL_W.get(usize::from(man.kind)).copied().unwrap_or(0);
        if danger == 0 {
            continue;
        }
        cum = cum.wrapping_add((danger * (100 - i32::from(man.rating))) as i16);
        cums.push(cum);
        ids.push(man.id);
    }
    if ids.is_empty() {
        return 0;
    }
    // a better man than hundred pulls his own-goal danger below nought;
    // the original still draws below the total taken unsigned
    let draw = random.below(i32::from(cum) as u32) as i16;
    ids[cums.iter().position(|&c| c > draw).unwrap_or(0)]
}

/// The goal as the match record takes it (`FUN_007410ca`, mirrored by
/// `FUN_007411ea`): the side's count at +0x0e/+0x10, and a sixth of the
/// two sides' standing at +0x66/+0x25a apart added to the minute's mood.
/// Who fills that standing is not ported, so it holds at nought and the
/// mood stands; the scorer's books and the clubs' counters wait.
fn score(m: &mut Match, which: usize) {
    let drift = (m.sides[which].nerve - m.sides[1 - which].nerve) / 6;
    m.sides[which].morale += drift as i16;
    m.goals[which] += 1;
}

/// The goal just scored, listed for the human clubs' reports
/// (`FUN_006fc9dc` right behind `FUN_007410ca`'s goal write, so the score
/// it notes counts the goal). Its minute waits for the minute's end
/// ([`minute_logged`]); the scorer may stand at nought, as a goal of an
/// unnamed man is listed all the same.
pub(crate) fn list_goal(m: &mut Match, which: usize, scorer: u16, assist: u16, kind: i16) {
    let Some(row) = m.goal_rows.get_mut(usize::from(m.goal_rows_len)) else {
        return;
    };
    *row = GoalRow {
        scorer,
        assist,
        first: which == 0,
        score: m.goals.map(|g| g as u8),
        minute: 0,
        kind: if kind < 0 { 5 } else { kind as u8 },
    };
    m.goal_rows_len += 1;
}

/// The goals a minute of the walk scored, booked with the clock's minute
/// on the match's log ([`Match::goal_log`]) in the order they fell.
fn log_goals(m: &mut Match, before: [i16; 2], minute: i16) {
    for which in 0..2 {
        for _ in before[which]..m.goals[which] {
            if let Some(slot) = m.goal_log.iter_mut().find(|g| g.1 == 0) {
                *slot = (u8::try_from(minute).unwrap_or(u8::MAX), which as u8 + 1);
            }
        }
    }
}

/// [`minute_play`] with the goals it scored logged at the clock's minute,
/// a half's added time at its last (45, 90).
fn minute_logged(
    m: &mut Match,
    clock: &Clock,
    records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    let before = m.goals;
    let listed = usize::from(m.goal_rows_len);
    let named = |m: &Match| m.sides.each_ref().map(|s| s.goal_book.iter().filter(|g| g.0 != 0).count());
    let named_before = named(m);
    minute_play(m, clock, records, data, random);
    log_goals(m, before, shown_at(clock));
    if m.keeps_minutes() {
        for (which, (now, was)) in named(m).into_iter().zip(named_before).enumerate() {
            if was < now {
                m.scored_at[which] = clock.minute;
            }
        }
    }
    // The report's row takes the clock's own minute (+0xe), past 45 or 90
    // in the added time, where the log above stops at the half's end.
    for row in &mut m.goal_rows[listed..usize::from(m.goal_rows_len)] {
        row.minute = u8::try_from(clock.minute).unwrap_or(u8::MAX);
    }
    // `FUN_006fa448` copies the chances into the live blocks each minute.
    crate::live::chances(m, shown_at(clock));
}

/// The minute the match screen shows what the clock's minute did: a
/// half's added time at its last (45, 90).
fn shown_at(clock: &Clock) -> i16 {
    match (clock.extra, clock.half2) {
        (0, 0) => clock.minute.min(45),
        (0, _) => clock.minute.min(90),
        _ => clock.minute,
    }
}

/// What a man did in the match, kept on the record beside his entry slot
/// (`FUN_0065847f`): the id is looked for in both sides' entered lists,
/// and the bits are set in the ledger byte of every slot that names him;
/// a man the record does not name books nothing. The events book him as
/// they happen — the big chances their taker's shot before the roll
/// (`FUN_00740996`, in both sides' events), the quality-one event the
/// own-goal man (`FUN_00740d68`); the plain event of qualities two and
/// three (`FUN_00659311`, not ported) books shots the same way.
/// A man's tally (`FUN_00657eaf`): the first slot of each side's
/// entered list naming him — nought too, an empty place — lifts its
/// byte.
fn tally(m: &mut Match, id: u16, which: usize) {
    for side in &mut m.sides {
        if let Some(i) = side.entries.iter().position(|&e| e == id) {
            side.tallies[which][i] = side.tallies[which][i].wrapping_add(1);
        }
    }
}

fn book_event(m: &mut Match, id: u16, bits: u8) {
    for i in 0..LEDGER_SLOTS {
        if m.sides[0].entries[i] == id {
            m.sides[0].ledger[i] |= bits;
        }
        if m.sides[1].entries[i] == id {
            m.sides[1].ledger[i] |= bits;
        }
    }
}

/// Whether the record names this man as the one who put the ball in his
/// own net (`FUN_0065850d`, what the halftime talk asks to pick its
/// subject): the two sides' lists are walked slot by slot together, and
/// the first list naming the man answers with bit 4 of its ledger byte.
pub fn own_goal_mark(m: &Match, id: u16) -> bool {
    for i in 0..LEDGER_SLOTS {
        if m.sides[0].entries[i] == id {
            return m.sides[0].ledger[i] & LEDGER_OWN != 0;
        }
        if m.sides[1].entries[i] == id {
            return m.sides[1].ledger[i] & LEDGER_OWN != 0;
        }
    }
    false
}

/// The side's team record's saved formation, when it lists anybody: the
/// manager's — or the co-trainer's, [`line_up_row`] — eleven at the
/// record's +0x148 and the bench at +0x15e
/// (`Player ids of the eleven and the bench, 0 an empty place`). The
/// save's club block carries the same eleven at +0xa9a: the loader
/// `FUN_0063b75a` copies the 0xaa bytes there from the record
/// (134811ff), the save-back copies them home (134954), and the walk
/// copies the eleven into the match's side block at +0x8e
/// (`memcpy(side + 0x8e, club + 0xa9a, 0x16)`, _global.c 221842), an
/// empty place copied as nought — a squad too short for the co-trainer's
/// system, or a human's listed man gone since, leaves the side a man
/// down there. A record listing nobody — a club the row's line-up did
/// not reach — stands none.
fn saved_formation(team: &crate::records::Team) -> Option<([u16; 11], [u16; 7])> {
    (team.lineup().iter().any(|&id| id != 0)).then(|| (team.lineup(), team.bench()))
}

/// The side's eleven on the pitch: the eleven its record lists, the
/// manager's or the co-trainer's of [`line_up_row`], an empty place
/// nought; the replica's strongest when it lists nobody (the stand-in
/// in `crate::matches::eleven`, for a walk run without the row's
/// line-up). The original keeps the formation's place order; the
/// list's first short is the keeper, and the taker fallbacks read
/// exactly that (`+0xa9a`'s first place). The line-up screen's
/// substitution helpers — they replace an injured or suspended listed
/// man — run when the manager visits, not in the walk; the replica
/// stands the listed man as saved.
pub(crate) fn saved_eleven(m: &Match, which: usize, records: &Records) -> Vec<u16> {
    let at = which * 2;
    // A national side's club object is its block (`FUN_0063dd1c` with
    // 200): the chooser's foul (`FUN_0065b0b5`, `FUN_0065bd27`) books
    // over the eleven the qualifiers' fourth loop laid there.
    let national = is_national(m, which).then(|| crate::national::team(records, m.ids[at] as i16)).flatten();
    let team = match national.as_ref().or_else(|| records.team(m.ids[at], m.ids[at + 1])) {
        Some(team) => team,
        None => return Vec::new(),
    };
    match saved_formation(team) {
        Some((lineup, _)) => lineup.to_vec(),
        None => crate::matches::eleven(&team.players(), records),
    }
}

/// The eleven the side kicked off with: the record's as the walk found
/// it ([`Side::started`]), a match not walked the record's as it stands.
/// The day's passes weigh each man's minutes by them and the walk's
/// ledger ([`stood_minutes`], `FUN_006f8dc7` over the played flags at
/// +0x57).
pub(crate) fn kick_off_eleven(m: &Match, which: usize, records: &Records) -> Vec<u16> {
    let started = m.sides[which].started;
    if started.iter().any(|&id| id != 0) {
        return started.to_vec();
    }
    saved_eleven(m, which, records)
}

/// The side's men on the pitch, as records: its eleven in the
/// formation's place order (or the stand-in's strongest), each looked
/// up in its record, an empty place left out.
fn side_men<'a>(m: &Match, which: usize, records: &'a Records) -> Vec<&'a Player> {
    pitch_eleven(m, which, records)
        .into_iter()
        .filter_map(|id| records.player(id))
        .collect()
}

/// Enter the side's men in the record's entered slots (the original's
/// +0xfa, filled from the line-up at runtime +0x8e — the saved eleven,
/// the manager's or the co-trainer's of [`line_up_row`]). The original
/// enters eighteen men, eleven on the pitch and seven at the reserve's
/// place: the saved formation's eleven and bench, the record's +0x148
/// and +0x15e, an empty place nought. A record listing nobody has the
/// replica's stand-in enter its eleven and the rest nought. The slots are
/// where `book_event` hangs its ledger bytes, and the halftime dialog
/// walks them. The walk's sixth loop enters them first, with its throws
/// ([`enter_sides`]); this fill, for a row walked without it, draws
/// nothing.
fn fill_entries(m: &mut Match, which: usize, records: &Records) {
    let at = which * 2;
    let ids = records
        .team(m.ids[at], m.ids[at + 1])
        .and_then(|t| saved_formation(&t))
        .map(|(lineup, bench)| {
            let mut ids: Vec<u16> = lineup.to_vec();
            ids.extend_from_slice(&bench);
            ids
        })
        .unwrap_or_else(|| saved_eleven(m, which, records));
    for (slot, id) in m.sides[which].entries.iter_mut().zip(ids) {
        *slot = id;
    }
    m.sides[which].grades = [GRADE_ENTERED; LEDGER_SLOTS];
}

/// The designated man for a duty, as the original picks him at a human
/// club: the manager's saved list (`FUN_0069ac7d`/`FUN_0069b17b`), put in
/// every reader's order (`FUN_006dc332`, here [`duties::from_ids`] and
/// [`duties::normalise`]), and the first listed man standing in the
/// eleven — the set piece scans only behind the keeper's slot, the big
/// chance from that slot itself. With no listed man on the pitch the
/// eleven's first man takes it, as the original's fallback at +0xa9a. The
/// ordered list's copy back into the club object (`FUN_0069ad46`/
/// `FUN_0069b268`) touches the runtime record alone, and a national
/// side's lists sit in the national block the replica does not read —
/// those ties and the computer clubs, which list nothing, fall to the
/// argmax. The pick draws no number.
fn designated_taker(m: &Match, which: usize, records: &Records, duty: Duty, from: usize) -> Option<u16> {
    let at = which * 2;
    if national_side(m.ids[at + 1]) {
        return None;
    }
    let team = records.team(m.ids[at], m.ids[at + 1])?;
    let extra = records.extras.get(usize::from(team.human()).checked_sub(1)?)?;
    let order = duty_order(records, &team.players(), &extra.duty_lists()[duty.stored()]);
    let eleven = pitch_eleven(m, which, records);
    let pitch = eleven.get(from..).unwrap_or(&[]);
    order.into_iter().find(|id| pitch.contains(id)).or_else(|| eleven.first().copied())
}

/// A duty list of ids put in every reader's order (`FUN_006dc332`):
/// the manager's men still in the squad, then the rest of the squad by
/// strength ([`duties::normalise`]).
pub(super) fn duty_order(records: &Records, squad: &[u16], ids: &[u16]) -> Vec<u16> {
    let list = duties::from_ids(squad, ids);
    // normalise orders a squad by strength and main position; it reads
    // nothing else of the men, whose names the save's record keeps.
    let men: Vec<world::Player> = squad
        .iter()
        .map(|&id| {
            let p = records.player(id);
            world::Player {
                last_name: String::new(),
                first_name: String::new(),
                strength: p.map_or(0, |p| p.strength() as u8),
                positions: p.map_or([0; 3], |p| p.positions()),
                abilities: [0, 0],
                traits: [0, 0],
                birthday: None,
                shirt: 0,
                feet: 0,
            }
        })
        .collect();
    duties::normalise(&men, &list).into_iter().filter_map(|p| squad.get(p).copied()).collect()
}

/// The big chance's man: at a human club the manager's penalty list, at
/// a computer club the argmax below — the original branches on the
/// manager's number at the club's +0x8a (`FUN_005ded54`).
fn big_taker(m: &Match, which: usize, records: &Records) -> Option<u16> {
    designated_taker(m, which, records, Duty::Penalty, 0)
        .or_else(|| ai_big_taker(&side_men(m, which, records)))
}

/// The big chance's man at a computer club (`FUN_005ded54`, +0x8a
/// nought): the highest rated of the eleven — strength ten times over
/// plus his form today
/// (`statistics::form_today`, the very `FUN_006ff037` the lists show) —
/// the keeper half so fit, the good word's bit 0x10 a hundred better, and
/// a marked weakness in the bad word leaving a man only his doubled
/// strength. Nobody above nought found means no taker at all; the
/// original scans the club's saved eleven at +0xa9a and its keeper byte.
fn ai_big_taker(men: &[&Player]) -> Option<u16> {
    let mut best = -1i32;
    let mut pick = 0;
    for &p in men {
        let worth = i32::from(p.strength()) * 10 + statistics::form_today(p);
        let rating = if p.positions()[0] == world::GOALKEEPER {
            worth / 2
        } else if p.good() & BIG_WORD != 0 {
            worth + 100
        } else if p.bad() != 0 {
            i32::from(p.strength()) << 1
        } else {
            worth
        };
        if best < rating {
            best = rating;
            pick = p.id();
        }
    }
    (pick != 0).then_some(pick)
}

/// The set piece's man: at a human club the manager's direct free kick
/// list, at a computer club the argmax below (`FUN_005def60`).
fn set_taker(m: &Match, which: usize, records: &Records) -> Option<u16> {
    designated_taker(m, which, records, Duty::ShotFreeKick, 1)
        .or_else(|| ai_set_taker(&side_men(m, which, records)))
}

/// The set piece's man at a computer club (`FUN_005def60`, +0x8a nought):
/// the same rating — free kicks, the good word's bit 0x20, a hundred
/// better — but the keeper stands unrated and is chosen only when nothing
/// else beats him. No weakness is marked down here.
fn ai_set_taker(men: &[&Player]) -> Option<u16> {
    let mut best = -1i32;
    let mut pick = 0;
    for &p in men {
        let rating = if p.positions()[0] == world::GOALKEEPER {
            0
        } else {
            let worth = i32::from(p.strength()) * 10 + statistics::form_today(p);
            if p.good() & FREE_KICKS != 0 {
                worth + 100
            } else {
                worth
            }
        };
        if best < rating {
            best = rating;
            pick = p.id();
        }
    }
    (pick != 0).then_some(pick)
}

/// How good the chance's shot is (`FUN_0040b8c9`): the sides' attitudes
/// apart set the odds, an attacker far behind the defender's hold shoots
/// worse. First the attacker's strength of the shot against the defender's
/// hold — under it, quality 1; then two hundred-wide rolls bent by the
/// margin give 2 or 3, else 4.
fn shot_quality(m: &Match, attacker: usize, random: &mut Random) -> u8 {
    let atk_side = &m.sides[attacker];
    let def_side = &m.sides[1 - attacker];
    let d = (atk_side.attitude as i32 - def_side.attitude as i32) * -3;
    let odds = if def_side.attitude == 4 && atk_side.attitude != 4 {
        d + 88
    } else if def_side.attitude == 0 && atk_side.attitude != 0 {
        d + 82
    } else {
        d + 85
    };
    let r4 = atk_side.rated[4] as i32;
    let r1 = def_side.rated[1] as i32;
    let margin = if r4 + 0xa0 < r1 {
        -8
    } else if r4 + 0x50 < r1 {
        -4
    } else if r4 - 0x50 < r1 {
        0
    } else if r4 - 0xa0 < r1 {
        4
    } else {
        8
    };
    let shot = (r4 * ((odds * atk_side.shot_pwr as i32) / 100)) / 100;
    let struck = random.below(shot.max(0) as u32);
    let hold = random.below(r1.max(0) as u32);
    if hold < struck {
        return 1;
    }
    if (random.below(100) as i32) < margin + 40 {
        return 2;
    }
    if (random.below(100) as i32) < margin / 2 + 40 {
        return 3;
    }
    4
}

/// Which side sits behind on rated strength (`FUN_00414f4e`), asked by the
/// trailing talk: the second side when its five rated numbers sum under the
/// first's, else the first.
fn trailing(m: &Match) -> usize {
    let sum = |s: &Side| -> i32 { s.rated.iter().map(|x| *x as i32).sum() };
    if sum(&m.sides[1]) < sum(&m.sides[0]) {
        1
    } else {
        0
    }
}

/// The minute's substitutions (`FUN_0041321d`): only a lead past one
/// goal or a minute past 49 lets the minute ask at all, and then one roll
/// in three. Each side with substitutions left (+0x34 under +0xb2) and a
/// staff to make them (+0xf4) asks its coach ([`coach_swap`],
/// `FUN_004134d0`, through the club slot `FUN_0063dd1c`) with its lead
/// and whether it is the side behind on rated strength, the second side
/// both mirrored; a swap counts and re-reckons the side's strengths and
/// line shorts (`FUN_006f6c20`), its shooting (`FUN_006fae69`) and the
/// eleven's lead in condition (`FUN_006f6c35`). A side whose
/// substitutions are spent instead sets its tilt and stance by the lead
/// itself ([`spent_tactics`], `FUN_0042c574`), unless the marker's bit 4
/// (8 for the second side) stands. The marked match's news
/// (`FUN_0070c6cf`, `FUN_0070c80a`) waits.
fn substitutions(
    m: &mut Match,
    clock: &Clock,
    pump: bool,
    mut records: Option<&mut Records>,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) {
    let l = lead(m);
    // A pumped minute stands open: the engine pump reads the display
    // clock the 3D engine thread had run ahead of it, past the 49th
    // ([`pump_minute`]).
    if !(pump || 1 < l.abs() || 0x31 < clock.minute) {
        return;
    }
    if random.below(3) != 0 {
        return;
    }
    let behind = trailing(m) as i32;
    for which in 0..2 {
        let (lead, behind) = if which == 0 { (l, behind) } else { (-l, 1 - behind) };
        if (m.sides[which].talks as i16) < m.sides[which].talk_max {
            // `FUN_0041321d` loads the side's club (`FUN_0063dd1c`) before
            // it tests the assistant (+0x150, +0x344) and gives it back
            // after (`FUN_0063df96`): a club abroad draws its +0x9e there
            // whether its coach asks or not. Its coach's question over the
            // fresh slot waits ([`club_object`] has no club abroad).
            if let Some(records) = records.as_deref() {
                load_side(m, which, records, random);
            }
            if m.sides[which].assistant == 0 {
                continue;
            }
            let Some(records) = records.as_deref_mut() else { continue };
            if coach_swap(m, which, lead, behind, clock, records, data, random) {
                m.sides[which].talks += 1;
                if let Some(data) = data {
                    reckon_after_swap(m, which, records, data, random);
                }
            }
        } else if m.nat_bits & (4 << which) == 0 {
            spent_tactics(m, which, lead, behind, clock);
        }
    }
}

/// What a swap re-reckons (`FUN_006f6c20` → `FUN_006a1bcf`, `FUN_006fae69`
/// → `FUN_006fad6c`, `FUN_006f6c35`) over the club's eleven as it now
/// stands: the side's five strengths and line shorts, its shooting
/// percent, and what the first side's eleven lead the second's by in
/// condition, twice over and within 45. `FUN_006f6c35` loads both clubs
/// for that (`FUN_0063dd1c` twice, the first side first, given back by
/// `FUN_0063a317`): a club abroad draws its +0x9e there and is weighed
/// over the fresh slot its load fills ([`abroad_object`]).
fn reckon_after_swap(m: &mut Match, which: usize, records: &Records, data: &crate::data::Data, random: &mut Random) {
    if let Some(team) = fielded(m, which, records) {
        let (strengths, lines) = side_parts(data, records, &team, m.bonus[which], Some(&m.sides[which].booked));
        let side = &mut m.sides[which];
        side.strengths = strengths;
        side.lines = lines;
        side.shot_pwr = shot_strength(data, records, &team);
    }
    let moods = load_sides(m, records, random);
    let [a, b] = [0, 1].map(|w| match moods[w] {
        Some(mood) => abroad_object(records, data, m.ids[w * 2], m.ids[w * 2 + 1], mood),
        None => fielded(m, w, records),
    });
    if let (Some(a), Some(b)) = (a, b) {
        m.advantage = ((eleven_condition(records, &a) - eleven_condition(records, &b)) * 2).clamp(-45, 45) as i16;
    }
}

/// A side whose substitutions are spent takes the lead itself
/// (`FUN_0042c574`): four or more down it goes all out (tilt 2, stance
/// 0); behind by fewer it first lifts its stance to 2, then its tilt a
/// step up to 5; two or more up, outside the matches of kind 0x50, the
/// side behind on rated strength drops a stance of 2 to 4 and the tilt
/// comes down to 3. In a match of kind 0x50 a lead past three after the
/// 79th minute sets the stance at 5.
fn spent_tactics(m: &mut Match, which: usize, lead: i32, behind: i32, clock: &Clock) {
    let kind = m.kind & 0x7f00_0000;
    let side = &mut m.sides[which];
    if lead < -3 {
        side.tilt = 2;
        side.stance = 0;
    } else if lead < 0 {
        if side.stance < 2 {
            side.stance = 2;
        } else if side.tilt < 5 {
            side.tilt += 1;
        }
    } else if 1 < lead && kind != SPENT_KIND {
        if behind != 0 && side.stance == 2 {
            side.stance = 4;
        }
        if 3 < side.tilt {
            side.tilt = 3;
        }
    }
    if kind == SPENT_KIND && 3 < lead && 0x4f < clock.minute {
        side.stance = 5;
    }
}

/// The match kind (+0x20's bits 24..30) whose spent side holds a big lead
/// late with stance 5 ([`spent_tactics`]).
const SPENT_KIND: u32 = 0x5000_0000;

/// The coach's question (`FUN_004134d0`) for the side `which` over its
/// club object ([`club_object`], a nation's block): a squad (club +0xe2)
/// under sixteen asks nothing; else his kind
/// (`FUN_0040a1ec`, [`crate::private_news::trainer_kind`]) and a throw
/// of a hundred pick the rules he tries in turn — a kind 2 or 3 the
/// defender for a forward when ahead ([`ahead_swap`]) and the fresh
/// defender ([`fresh_swap`]); a kind 4 to 15 those two with the rest
/// for a long lead or a big deficit ([`rest_swap`]) and the forward for
/// a defender when behind ([`chase_swap`]) between them; any other kind
/// none. Without the game's tables the throw falls and no man moves.
fn coach_swap(
    m: &mut Match,
    which: usize,
    lead: i32,
    behind: i32,
    clock: &Clock,
    records: &mut Records,
    data: Option<&crate::data::Data>,
    random: &mut Random,
) -> bool {
    let Some(mut team) = club_object(m, which, records) else { return false };
    if team.players().len() < SWAP_SQUAD {
        return false;
    }
    if is_national(m, which) {
        // `FUN_0063a88f` fills a zeroed slot (`FUN_00639e63`): the coach's
        // number at +0x8a, no staff at +0x7e/+0x80, so a nation no human
        // coaches asks a kind 2.
        team.set_staff([0; 3]);
    }
    let kind = crate::private_news::trainer_kind_of(records, &team);
    let roll = random.below(100) as i32;
    if !(2..=15).contains(&kind) {
        return false;
    }
    let Some(data) = data else { return false };
    let minute = clock.minute;
    let swap = if kind < 4 {
        ahead_swap(m, which, roll, lead, behind, minute, records, data)
            .or_else(|| fresh_swap(m, which, roll, lead, minute, records, data))
    } else {
        ahead_swap(m, which, roll, lead, behind, minute, records, data)
            .or_else(|| rest_swap(m, which, roll, lead, minute, records, data))
            .or_else(|| chase_swap(m, which, roll, lead, minute, records, data))
            .or_else(|| fresh_swap(m, which, roll, lead, minute, records, data))
    };
    let Some(Swap { out, bench, kind, restand }) = swap else { return false };
    make_swap(m, which, out, bench, kind, clock, records, random);
    if restand {
        restand_side(m, which, records, data);
    } else {
        stand_shooter(m, which, out, records, data);
    }
    true
}

/// The squad a club needs for its coach to swap at all (club +0xe2).
const SWAP_SQUAD: usize = 16;

/// A swap the coach settled on: the eleven's place going off, the
/// bench's place coming on, the kind the new man plays (live +0x28),
/// and whether the formation stands anew after (`FUN_0042ef3b`: the
/// defender for a forward and the forward for a defender).
struct Swap {
    out: usize,
    bench: usize,
    kind: u8,
    restand: bool,
}

/// One man of the club as the coach's rules weigh him: his main position
/// (live +3) and what he counts for on a kind (`FUN_006a144e`).
fn man_on(records: &Records, data: &crate::data::Data, id: u16, kind: u8) -> Option<(u8, i32)> {
    let p = records.player(id)?;
    let value = data.rules.pitch.strength_at(&crate::load::player(records, p), crate::load::fitness(p), kind);
    Some((p.positions()[0], value))
}

/// The club's eleven and bench as the minute stands them: the record's
/// +0x148 and +0x15e, a man sent off or hurt off an empty place.
fn swap_lists(m: &Match, which: usize, records: &Records) -> ([u16; 11], [u16; 7]) {
    let side = &m.sides[which];
    let Some(team) = club_object(m, which, records) else { return ([0; 11], [0; 7]) };
    let eleven = team.lineup().map(|id| if side.sent_off.contains(&id) || side.injured.contains(&id) { 0 } else { id });
    (eleven, team.bench())
}

/// The kinds the eleven's men play (live +0x28): the kind under each
/// place's spot as the kick-off set it (`FUN_006f6fc7`, `FUN_00696cc5`).
fn eleven_kinds(m: &Match, which: usize, records: &Records, data: &crate::data::Data) -> [u8; 11] {
    let Some(team) = club_object(m, which, records) else { return [0; 11] };
    let spots = crate::load::club_state_as_it_stands(records, &team, data).lineup.spots;
    spots.map(|spot| data.rules.pitch.kind_under(spot))
}

/// The kind each man of the eleven plays by his live +0x28, which only
/// the kick-off (`FUN_006f6fc7`: the kind under his place's spot,
/// [`Side::started_kinds`]) and his coming on (`FUN_00414c0a`: the kind
/// he came on for, [`Side::stood`]) write; a formation stood anew
/// (`FUN_0042ef3b`) moves men to other spots and leaves it. A match not
/// walked reads the kinds under the spots as they stand.
fn live_kinds(m: &Match, which: usize, eleven: &[u16; 11], records: &Records, data: &crate::data::Data) -> [u8; 11] {
    let side = &m.sides[which];
    if side.started.iter().all(|&id| id == 0) {
        return eleven_kinds(m, which, records, data);
    }
    eleven.map(|id| {
        if id == 0 {
            0
        } else if let Some(e) = side.stood.iter().find(|e| e.0 == id && e.1 & 2 != 0) {
            e.3
        } else {
            side.started.iter().position(|&x| x == id).map_or(0, |at| side.started_kinds[at])
        }
    })
}

/// The bench's best man whose main position lies in `from..=to`, on that
/// position (`FUN_004141ec`), the first of equals.
fn best_on_bench(bench: &[u16; 7], from: u8, to: u8, records: &Records, data: &crate::data::Data) -> Option<usize> {
    let mut best = (None, -10);
    for (at, &id) in bench.iter().enumerate() {
        let Some((main, _)) = (id != 0).then(|| man_on(records, data, id, 0)).flatten() else { continue };
        if (from..=to).contains(&main) {
            let (_, value) = man_on(records, data, id, main).unwrap();
            if best.1 < value {
                best = (Some(at), value);
            }
        }
    }
    best.0
}

/// The bench's man whose main position lies in `from..=to` with the
/// fewest league matches this season (`FUN_004142bb`, live +0x54, under
/// a hundred), the first of equals.
fn least_played_on_bench(bench: &[u16; 7], from: u8, to: u8, records: &Records) -> Option<usize> {
    let mut best = (None, 100u8);
    for (at, &id) in bench.iter().enumerate() {
        let Some(p) = (id != 0).then(|| records.player(id)).flatten() else { continue };
        if (from..=to).contains(&p.positions()[0]) && p.league_matches() < best.1 {
            best = (Some(at), p.league_matches());
        }
    }
    best.0
}

/// The eleven's weakest man on his kind among those playing a kind
/// `fits` allows, a man who came on aside (`FUN_00414379` for a range,
/// `FUN_0041445b` for one kind; live +0x57 bit 2), the first of equals.
/// The kind is each man's live +0x28 ([`live_kinds`]), not the one
/// under the spot a formation stood anew moved him to.
fn weakest_on_pitch(
    m: &Match,
    which: usize,
    eleven: &[u16; 11],
    fits: impl Fn(u8) -> bool,
    records: &Records,
    data: &crate::data::Data,
) -> Option<usize> {
    let kinds = live_kinds(m, which, eleven, records, data);
    let mut best = (None, 999);
    for (at, &id) in eleven.iter().enumerate() {
        if id == 0 || m.sides[which].came_on.contains(&id) || !fits(kinds[at]) {
            continue;
        }
        let Some((_, value)) = man_on(records, data, id, kinds[at]) else { continue };
        if value < best.1 {
            best = (Some(at), value);
        }
    }
    best.0
}

/// Whether the swap keeps the foreigners at three (`FUN_00413668`,
/// `FUN_007058c8`): where the club's league counts them
/// (`FUN_0069e7f9`), each man of the eleven but the one going off whose
/// nations are both outside the Union (`FUN_00706f44`) and who is not
/// one of the club's own (record +0x282 bit 0x10, `FUN_0070583d`), and
/// the man coming on counted the same in any league; four is too many.
fn foreigners_fit(m: &Match, which: usize, eleven: &[u16; 11], out: usize, on: u16, records: &Records, data: &crate::data::Data) -> bool {
    let european = |n: u8| data.rules.pitch.european.get(usize::from(n)).copied().unwrap_or(false);
    let foreign = |id: u16| counts_foreign(records, data, id);
    let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
    let counted = !national_side(number)
        && european(country as u8)
        && !(country == 0x0e && records.team(country, number).is_some_and(|t| t.level() > 1));
    let squad = records.team(country, number).map(|t| t.players()).unwrap_or_default();
    let mut count = 0;
    if counted {
        count += eleven
            .iter()
            .enumerate()
            .filter(|&(at, &id)| at != out && id != 0 && squad.contains(&id) && foreign(id))
            .count();
    }
    count += usize::from(foreign(on));
    count < 4
}

/// Whether the foreigners' rule counts the man (`FUN_007058c8`'s first
/// answer): both his nations outside the Union (`FUN_00706f44`) and he
/// not one of the club's own.
fn counts_foreign(records: &Records, data: &crate::data::Data, id: u16) -> bool {
    let european = |n: u8| data.rules.pitch.european.get(usize::from(n)).copied().unwrap_or(false);
    records.player(id).is_some_and(|p| {
        !european(p.nation()) && (p.second_nation() == 0 || !european(p.second_nation())) && p.manner() & HOME_GROWN == 0
    })
}

/// The record's +0x282 bit that makes a foreign man one of the club's
/// own (`FUN_0070583d`).
const HOME_GROWN: u8 = 0x10;

/// The defender for a forward (`FUN_004136f3`): from the 60th minute, a
/// side ahead and behind on rated strength, on a throw under 30, the
/// bench's best defender (2 to 5) for the eleven's weakest forward (9,
/// 10), who plays on as an 8; the formation then stands anew
/// ([`restand_side`], `FUN_0042ef3b`).
#[allow(clippy::too_many_arguments)]
fn ahead_swap(m: &Match, which: usize, roll: i32, lead: i32, behind: i32, minute: i16, records: &Records, data: &crate::data::Data) -> Option<Swap> {
    if minute < 0x3c || lead < 1 || behind != 0 || 30 <= roll {
        return None;
    }
    let (eleven, bench) = swap_lists(m, which, records);
    let on = best_on_bench(&bench, 2, 5, records, data)?;
    let out = weakest_on_pitch(m, which, &eleven, |k| (9..=10).contains(&k), records, data)?;
    foreigners_fit(m, which, &eleven, out, bench[on], records, data).then_some(Swap { out, bench: on, kind: 8, restand: true })
}

/// The rest (`FUN_00413c24`): from the 70th minute, three or more goals
/// apart, on a throw of 10 or more, in the months 4 to 6 or from 11, the
/// bench's man who played the fewest league matches — any field position
/// (1 to 10) when ahead, a midfielder or forward (6 to 10) when behind —
/// for the eleven's weakest man on his position, who plays the kind
/// under the spot he takes.
fn rest_swap(m: &Match, which: usize, roll: i32, lead: i32, minute: i16, records: &Records, data: &crate::data::Data) -> Option<Swap> {
    if minute < 0x46 || (-2..=2).contains(&lead) || roll < 10 {
        return None;
    }
    let month = records.globals.get::<i16>(MONTH_AT);
    if month < 11 && (6 < month || month < 4) {
        return None;
    }
    let (eleven, bench) = swap_lists(m, which, records);
    let on = if 2 < lead { least_played_on_bench(&bench, 1, 10, records)? } else { least_played_on_bench(&bench, 6, 10, records)? };
    let main = records.player(bench[on])?.positions()[0];
    let out = weakest_on_pitch(m, which, &eleven, |k| k == main, records, data)?;
    let kinds = eleven_kinds(m, which, records, data);
    foreigners_fit(m, which, &eleven, out, bench[on], records, data).then_some(Swap { out, bench: on, kind: kinds[out], restand: false })
}

/// The month the season stands in (`DAT_00b5cbdc`).
const MONTH_AT: usize = 0xb5cbdc;

/// The forward for a defender (`FUN_004138df`): from the 60th minute, a
/// side behind, on a throw under 40 — with fewer than four strikers (10)
/// and two of 9 among the field's ten, the bench's best 9 or 10; fewer
/// strikers only, its best 10; else, under two of 9, its best 9 — for
/// the eleven's weakest defender (2 to 5), as long as three defenders
/// stay; the new man plays as a 10. The eleven stands anew as at
/// [`ahead_swap`].
fn chase_swap(m: &Match, which: usize, roll: i32, lead: i32, minute: i16, records: &Records, data: &crate::data::Data) -> Option<Swap> {
    if minute < 0x3c || 0 <= lead || 40 <= roll {
        return None;
    }
    let (eleven, bench) = swap_lists(m, which, records);
    let main = |id: u16| (id != 0).then(|| records.player(id)).flatten().map(|p| p.positions()[0]);
    let (mut strikers, mut nines) = (0, 0);
    for &id in &eleven[1..] {
        match main(id) {
            Some(10) => strikers += 1,
            Some(9) => nines += 1,
            _ => {}
        }
    }
    let on = if strikers < 4 && nines < 2 {
        best_on_bench(&bench, 9, 10, records, data)
    } else if strikers < 4 {
        best_on_bench(&bench, 10, 10, records, data)
    } else if nines < 2 {
        best_on_bench(&bench, 9, 9, records, data)
    } else {
        None
    }?;
    let out = weakest_on_pitch(m, which, &eleven, |k| (2..=5).contains(&k), records, data)?;
    let defenders = (1..11).filter(|&at| at != out && main(eleven[at]).is_some_and(|k| (2..=5).contains(&k))).count();
    if defenders < 3 {
        return None;
    }
    foreigners_fit(m, which, &eleven, out, bench[on], records, data).then_some(Swap { out, bench: on, kind: 10, restand: true })
}

/// The fresh defender (`FUN_00414019`): from the 51st minute, a side not
/// behind, on a throw under 20, the bench's best defender (2 to 5) for
/// the eleven's weakest man playing that defender's position, who plays
/// on his own.
fn fresh_swap(m: &Match, which: usize, roll: i32, lead: i32, minute: i16, records: &Records, data: &crate::data::Data) -> Option<Swap> {
    if minute < 0x33 || 20 <= roll || lead < 0 {
        return None;
    }
    let (eleven, bench) = swap_lists(m, which, records);
    let on = best_on_bench(&bench, 2, 5, records, data)?;
    let main = records.player(bench[on])?.positions()[0];
    let out = weakest_on_pitch(m, which, &eleven, |k| k == main, records, data)?;
    foreigners_fit(m, which, &eleven, out, bench[on], records, data).then_some(Swap { out, bench: on, kind: main, restand: false })
}

/// The swap made: the man going off (`FUN_00414b75`) takes the live
/// +0x57 bit 4 and his grade closes ([`close_grade`], `FUN_00658a38`);
/// the man coming on (`FUN_00414c0a`) the bits 1 and 2 — kept in the
/// record's +0x25b as `FUN_006364cf` stores them — and his kind, and a
/// man with the first trait word's 0x2000 coming on after the 70th
/// minute throws five for a fifth more of his part (`FUN_00658964`);
/// the eleven's place takes him and his bench place empties. His minute
/// (+0x58, the entered +0x1d2), the list at +0x8e and a national club's
/// call-up books (`FUN_004fc361`, `FUN_004fc242`) wait.
#[allow(clippy::too_many_arguments)]
fn make_swap(m: &mut Match, which: usize, out: usize, bench: usize, kind: u8, clock: &Clock, records: &mut Records, random: &mut Random) {
    let Some(team) = club_object(m, which, records) else { return };
    let (mut eleven, mut benched) = (team.lineup(), team.bench());
    let (gone, on) = (eleven[out], benched[bench]);
    if let Some(p) = records.player_mut(gone) {
        p.set_match_bits(p.match_bits() | SWAPPED_OFF);
    }
    close_grade(&mut m.sides[which], gone, clock.minute);
    mark_off(&mut m.sides[which], gone, clock.minute);
    bring_on(m, which, on, kind, clock, records, random);
    eleven[out] = on;
    benched[bench] = 0;
    with_club_object(m, which, records, |team| {
        team.set_lineup(eleven);
        team.set_bench(benched);
    });
}

/// The man coming on (`FUN_00414c0a`): his live +0x57 bits, the side's
/// ledger of men who came on (+0x8e), and the late joker's lift
/// (`FUN_00658964`).
fn bring_on(m: &mut Match, which: usize, on: u16, kind: u8, clock: &Clock, records: &mut Records, random: &mut Random) {
    if let Some(p) = records.player_mut(on) {
        p.set_match_bits(p.match_bits() | CAME_ON);
    }
    let side = &mut m.sides[which];
    book_in(&mut side.came_on, on);
    mark_on(side, on, clock.minute, kind);
    if let Some(at) = side.entries.iter().position(|&e| e == on) {
        let lifts = records.player(on).is_some_and(|p| p.traits()[0] & JOKER_TRAIT != 0);
        if lifts && 0x46 < clock.minute && random.below(5) == 0 {
            side.parts[at] = side.parts[at].wrapping_add(side.parts[at] / 5);
        }
        side.came_at[at] = clock.minute as u8;
    }
}

/// The live +0x57 bits a swap sets: 4 on the man going off, 1 and 2 on
/// the man coming on (bit 2 keeps him from going off again).
const SWAPPED_OFF: u8 = 4;
const CAME_ON: u8 = 3;
/// The first trait word's bit that lifts a man coming on late
/// (`FUN_00658964`).
const JOKER_TRAIT: u16 = 0x2000;

/// The walk's penalty minute for a match flagged `PENS` (`FUN_005ddea7`
/// run right after the minute walk in the original's day loop): the tie
/// settles on penalties over the sides' men as the save's records keep
/// them. Without the records the minute comes to nothing and draws no
/// number, as the pickers' events do. Its kicks' boxes, a marked
/// match's, go to the log, and a human club's listed takers with them
/// for its takers' dialog (48).
fn penalties(m: &mut Match, records: Option<&Records>, random: &mut Random) -> (Vec<crate::live::PenaltyBox>, [Vec<u16>; 2]) {
    let Some(records) = records else {
        return (Vec::new(), [Vec::new(), Vec::new()]);
    };
    let att = side_men(m, 0, records);
    let def = side_men(m, 1, records);
    penalty_shootout(m, (&att, &def), Some(records), random)
}

/// The half's end for one match of the row (`FUN_0064987a`'s last loop,
/// for every match a watched walk plays and every unmarked one else):
/// each computer club (club +0x8a nought) takes the computer's break
/// ([`computer_break`]), the first side first; then both sides' parts
/// are laid anew over the club's formation as it stands, a man sent off
/// an empty place (+0xa9a, [`fielded`]; `FUN_006f6c20`, [`side_parts`]),
/// the first eleven's lead in condition again (`FUN_006f6c35`), and both
/// press windows from the 45th minute (`FUN_006f9656`). A human club's
/// break — the talk line its dialog kept (`FUN_006f7c57`, `FUN_0064ad03`
/// with the side's +0x47, `FUN_0064b84b`) — waits with the dialogs; so
/// does the computer's break on a day whose live flag (`FUN_006ef262`)
/// is down, which no traced league day is.
fn half_time_break(m: &mut Match, records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    // `FUN_0064987a`'s last loop loads both sides' clubs before their
    // breaks (`FUN_0063dd1c` at 0x64a0e7, then 0x64a111) and gives them
    // back after (`FUN_0063df96`): a club abroad draws its +0x9e there,
    // before the second half's stoppage.
    load_sides(m, records, random);
    for which in 0..2 {
        // club +0x8a of the side's club object (`FUN_0063dd1c`): a
        // nation's block, not the club 200 the country's records lack;
        // a club abroad's fresh cache slot (`FUN_0063d5fa`) leaves it
        // nought, so its coach takes the computer's break too
        let computer = side_abroad(m, which, records)
            || club_object(m, which, records).is_some_and(|t| t.humans()[0] == 0);
        if computer {
            computer_break(m, which, records);
        }
    }
    let mut conditions = [0i32; 2];
    for which in 0..2 {
        let Some(team) = fielded(m, which, records) else { continue };
        let (strengths, lines) = side_parts(data, records, &team, m.bonus[which], Some(&m.sides[which].booked));
        m.sides[which].strengths = strengths;
        m.sides[which].lines = lines;
        conditions[which] = eleven_condition(records, &team);
    }
    m.advantage = ((conditions[0] - conditions[1]) * 2).clamp(-45, 45) as i16;
    for which in 0..2 {
        press_window(m, which, records, HALF_PRESS_FROM, random);
    }
}

/// The computer's break for one side (`FUN_0064ab9b`): the coach's
/// tactics by what the side leads by (`FUN_0064b644`: tilt +0x30, stance
/// +0x32, tier +0x31) and his talk (`FUN_0064ad03`) — its kind by the
/// lead and by how safe the job of the club's first staff man is
/// (`FUN_006317c6`'s +0xd of club +0x7e, else +0x80): a safe one talks
/// the leading side down harder.
fn computer_break(m: &mut Match, which: usize, records: &mut Records) {
    // what the side leads by (`FUN_00414f22`)
    let d = if which == 0 { lead(m) } else { -lead(m) };
    let side = &mut m.sides[which];
    // `FUN_0064b644`; the minute it reads (the clock's +0xe) is the
    // 45th, under eighty
    match d {
        ..-3 => side.tilt = 1,
        -3..0 => {
            side.tilt = if which == 1 { 4 } else { 5 };
            side.stance = 2;
            side.tier = 1;
        }
        0..2 => (side.tilt, side.stance, side.tier) = (4, 4, 2),
        _ => (side.tilt, side.stance, side.tier) = (4, 5, 3),
    }
    // a nation's object holds no staff (`FUN_0063a88f` over the slot
    // `FUN_00639e63` zeroed), nor does a club abroad's (`FUN_0063d5fa`
    // over the cache's blank slot), so its coach's job reads nought
    let staff = if is_national(m, which) || side_abroad(m, which, records) {
        [0; 3]
    } else {
        let Some(team) = club_object(m, which, records) else { return };
        team.staff()
    };
    let boss = if staff[0] != 0 { staff[0] } else { staff[1] };
    let job = (1..PERSON_IDS)
        .contains(&boss)
        .then(|| records.persons.get(usize::from(boss)).map(|p| p.job()))
        .flatten()
        .unwrap_or(0);
    let kind = match (job < 3, d) {
        (true, ..-2) => 4,
        (true, -2..0) => 3,
        (true, 0..4) => 2,
        (true, _) => 1,
        (false, ..-2) => 5,
        (false, -2..0) => 4,
        (false, _) => 3,
    };
    half_talk(m, which, kind, records);
}

/// The person ids `FUN_006317c6` reads (1 to 0x5db).
const PERSON_IDS: u16 = 0x5dc;
/// The press window's first minute once the clock stands at the half.
const HALF_PRESS_FROM: u8 = 45;

/// A coach's talk at the break (`FUN_0064ad03`), the kinds the computer's
/// break gives (its kind kept at +0x47, which only the human sides'
/// reports read back): 1 sinks the side's mood by fifty
/// and lifts the club's by eight (four in a game of the day's own list,
/// +0x24), 2 by twenty and three (one), 3 lifts the mood by ten (and
/// sinks the club's by two in a game of the day's own list), 4 lifts a
/// side leading by more than one by a fiftieth, 5 sets a side's tier
/// below three to two once its first cards and sendings-off pass four.
fn half_talk(m: &mut Match, which: usize, kind: u8, records: &mut Records) {
    let other = m.goals[1 - which];
    let side = &mut m.sides[which];
    side.break_talk = kind;
    let club = match kind {
        1 => {
            side.morale = side.morale.wrapping_sub(50);
            if m.exhibition { 4 } else { 8 }
        }
        2 => {
            side.morale = side.morale.wrapping_sub(20);
            if m.exhibition { 1 } else { 3 }
        }
        3 => {
            side.morale = side.morale.wrapping_add(10);
            if m.exhibition { -2 } else { 0 }
        }
        4 => {
            if other + 1 < m.goals[which] {
                side.morale = side.morale.wrapping_add(side.morale / 50);
            }
            0
        }
        5 => {
            if 4 < i32::from(side.cautions[0]) + i32::from(side.reds) && side.tier < 3 {
                side.tier = 2;
            }
            0
        }
        _ => 0,
    };
    if club != 0 {
        if let Some(t) = records.team_mut(m.ids[which * 2], m.ids[which * 2 + 1]) {
            // `FUN_007147ce`: within 0 and 200
            t.set_mood((i32::from(t.mood()) + club).clamp(0, 200) as u8);
        }
    }
}

/// The stoppage the half gets (`FUN_0040bc1b`): the record's byte at +0x451
/// down two places picks the draw — a tight one of −1..1, one centred at 0,
/// at −1, at −2 or at −3.
fn added_time(m: &Match, random: &mut Random) -> i16 {
    match m.added_draw >> 2 {
        0 => random.below(3) as i16 - 1,
        1 => random.below(3) as i16 - 2,
        2 => random.below(4) as i16 - 3,
        _ => random.below(5) as i16 - 4,
    }
}

/// Whether the tie is level and so needs more play — `FUN_00414e2e` at nought:
/// no extra time allowed ends the match, a single leg is level on goals,
/// and over two legs the first leg's goals carry in (`FUN_00677ed4`).
fn level(m: &Match) -> bool {
    if m.kind & MAY_EXTRA == 0 {
        return false;
    }
    if m.kind & TWO_LEGS == 0 {
        return m.goals[0] == m.goals[1];
    }
    let a = m.leg[0] as i16 + m.goals[1];
    let c = m.leg[1] as i16 + m.goals[0];
    a == c && m.goals[1] == m.leg[1] as i16
}

/// What side one leads by over the tie, `FUN_00414e9f`.
pub fn lead(m: &Match) -> i32 {
    if m.kind & TWO_LEGS == 0 {
        m.goals[0] as i32 - m.goals[1] as i32
    } else {
        (m.leg[1] as i32 + m.goals[0] as i32) - m.leg[0] as i32 - m.goals[1] as i32
    }
}

/// Full time, `FUN_006f3343`: pack the half's score, end what may not go
/// on, mark what must, and call either out to the commentary (0x133b,
/// 0x133c); true when any match goes to extra time.
fn time_out(matches: &mut [Match], live: bool) -> bool {
    let mut extra = false;
    for m in matches.iter_mut() {
        if live || m.nat_bits == 0 {
            m.half_score = (((m.goals[0] as i32) << 4) as i8).wrapping_add(m.goals[1] as u16 as i8);
            if m.kind & MAY_EXTRA == 0 {
                m.flags |= OVER;
            } else if level(m) {
                m.flags &= !MINUTE_UP;
                m.flags |= EXTRA;
                extra = true;
            } else {
                m.flags |= OVER;
            }
            let called = if m.flags & EXTRA != 0 { crate::live::EXTRA_TIME } else { crate::live::FULL_TIME };
            crate::live::post(m, 90, crate::live::Post::Called(called));
        }
    }
    extra
}

/// After extra time, `FUN_006f345f`: end what the legs have settled, and
/// send the rest to penalties, calling either out (0x133b, 0x133e); true
/// when any match goes there.
fn after_extra_time(matches: &mut [Match], live: bool) -> bool {
    let mut pens = false;
    for m in matches.iter_mut() {
        if (live || m.nat_bits == 0) && m.flags & OVER == 0 {
            if level(m) {
                m.flags |= PENS;
                pens = true;
            } else {
                m.flags |= OVER;
            }
            let called = if m.flags & PENS != 0 { crate::live::PENALTIES } else { crate::live::FULL_TIME };
            crate::live::post(m, 120, crate::live::Post::Called(called));
        }
    }
    pens
}

/// The side's pressure band (`FUN_006f8e73`): its fatigue at +0x2c divided
/// by the ninety minutes — a hundred and twenty once the match went to
/// extra time — and whatever stands past ninety to the minute is banded in
/// fives, never past the top band.
fn wear_band(fatigue: i16, extra: bool) -> usize {
    let minutes = if extra { 120 } else { 90 };
    (((i32::from(fatigue) / minutes - 90) / 5).clamp(0, 4)) as usize
}

/// What the match leaves on one played man (`FUN_006f8b3f`): the row of
/// his minutes band scaled by ten through the side's multiplier lifts his
/// condition, kept at 0..10000 by `FUN_00654ff0`, and moves the three
/// freshness values, kept by `FUN_006fc330` at 0..10000 on the first and
/// −10000..10000 on the other two. The multiplier comes already halved
/// for the keeper and cut for the spared man ([`post_match_wear`]).
fn wear_man(p: &mut Player, minutes: i32, mult: i32) {
    wear_by_rows(p, minutes, mult, &WEAR_ROWS);
}

/// [`wear_man`] by the `rows` the match's kind takes.
fn wear_by_rows(p: &mut Player, minutes: i32, mult: i32, rows: &[[i32; 4]; 5]) {
    let band = if minutes < 30 {
        0
    } else if minutes < 60 {
        1
    } else if minutes < 80 {
        2
    } else if minutes < 100 {
        3
    } else {
        4
    };
    let row = rows[band];
    let scaled = |d: i32| d * mult / 10;
    let cond = i32::from(p.condition()) + scaled(row[0]);
    p.set_condition(cond.clamp(0, 10_000) as i16);
    let mut fresh = p.freshness();
    for i in 0..3 {
        let (low, high) = if i == 0 { (0, 10_000) } else { (-10_000, 10_000) };
        let moved = i32::from(fresh[i]) + scaled(row[i + 1]);
        fresh[i] = moved.clamp(low, high) as i16;
    }
    p.set_freshness(fresh);
}

/// What a played match leaves on the men who stood on its pitch: the plain
/// pass the day loop runs over every finished match before the graded one
/// (`FUN_006f8f44` with the fifth parameter nought, its `FUN_006f8e73`
/// walking each club's squad at +0xb50). Nothing is drawn here — the wear
/// is arithmetic on the save. Each man weighs the minutes `FUN_006f8dc7`
/// fills from the played flags at +0x57 ([`stood_men`]): the eleven stand
/// ninety minutes, a hundred and twenty with extra time, a substitute at
/// minute m ninety less m, a man taken or sent off what his leaving
/// wrote; one of none takes nothing. `FUN_006f8b3f` halves the side's
/// multiplier for the man who plays in goal (live +0x28 one) and takes
/// it down to eight tenths for the man the human club's tactics spare
/// (`FUN_0069bec0`: the club's human slot at +0x11de, its first tactics
/// pick at `DAT_00a58402`, [`tactics::SPARE`]); a national side's own
/// pick (`DAT_00a559ec`) answers nought here. Its closing
/// `FUN_0069faf8`, which lays the human's saved formation back over the
/// club, is the formation's business, not the men's.
///
/// A national side's men who did not stand take the graded pass's
/// sat-out step here (`FUN_006f86e1` over the club object's +0xb50, its
/// `FUN_006f8d88` on a man of no place, [`sat_out`]): the block's squad
/// is the club object's, which no day's settling walks after the row as
/// it walks a club's ([`sat_out_rest`]), so a nation's called-up man left
/// on its bench or at home loses a condition step for the qualifier.
pub fn post_match_wear(m: &Match, records: &mut Records) {
    let extra = m.flags & EXTRA != 0;
    for which in 0..2 {
        let band = WEAR_MULT[wear_band(m.sides[which].fatigue, extra)];
        let spared = tactics_pick(m, which, records, tactics::SPARE);
        let started = kick_off_eleven(m, which, records);
        let stood = stood_men(m, which, records);
        if is_national(m, which) {
            let (squad, human) = club_object(m, which, records).map_or((Vec::new(), 0), |t| (t.players(), t.human()));
            for id in squad.into_iter().filter(|&id| id != 0 && !stood.iter().any(|s| s.0 == id)) {
                sat_out_man(records, human, id);
            }
        }
        for (id, minutes) in stood {
            let (_, kind, _) = live_man(m, which, &started, id, records);
            let mut mult = band;
            if kind == world::GOALKEEPER {
                mult /= 2;
            }
            if spared == id {
                mult = (mult << 3) / 10;
            }
            if let Some(p) = records.player_mut(id) {
                wear_man(p, i32::from(minutes), mult);
            }
        }
    }
}

/// The side's men a walked match stood on its pitch, each with his minutes
/// ([`stood_minutes`], `FUN_006f8dc7`), in the club's squad order at
/// +0xb50 the day's passes walk; one of no minutes is left out — he is
/// the one the graded pass sets a sat-out step (`FUN_006f8d88`). A
/// national side's squad has no record here, so its men are the eleven
/// it kicked off with and those its ledger marks.
pub fn stood_men(m: &Match, which: usize, records: &Records) -> Vec<(u16, u8)> {
    let at = which * 2;
    let full = if m.flags & EXTRA != 0 { 120 } else { 90 };
    let started = kick_off_eleven(m, which, records);
    let squad: Vec<u16> = match records.team(m.ids[at], m.ids[at + 1]).filter(|_| !national_side(m.ids[at + 1])) {
        Some(team) => team.players(),
        None => {
            let mut men = started.clone();
            men.extend(m.sides[which].stood.iter().map(|e| e.0).filter(|id| !started.contains(id)));
            men
        }
    };
    squad
        .into_iter()
        .filter(|&id| id != 0)
        .map(|id| (id, stood_minutes(&m.sides[which], &started, id, full)))
        .filter(|&(_, minutes)| minutes != 0)
        .collect()
}

/// What the plain pass leaves on a walked game of the day's own list
/// (`FUN_006f8f44` with the fifth parameter nought on a record whose
/// +0x24 is set, `FUN_006f8e73` over both sides): each side's squad is
/// walked, but only the minutes its ledger names him by bring wear — a
/// man who played none takes no step at all, the plain pass knowing no
/// sat-out one; his come-on and his leaving stand on the ledger as on
/// the graded walk's ([`stood_minutes`], the original's `FUN_006f8dc7`
/// folding the record's minute byte into the minutes for the rows). The
/// friendly rows ([`FRIENDLY_WEAR_ROWS`, the record's +0x24]) fall by his
/// minutes band, the multiplier by the side's pressure band as its
/// minutes summed it (+0x2c), halved for the man at the keeper's spot.
/// The spared man's eight tenths waits with the graded pass's human
/// club: on a friendly record the original skips it. The scorers' marks
/// the pass reads beside stand in [`exhibition_marks`].
fn exhibition_wear(m: &Match, records: &mut Records) {
    let extra = m.flags & EXTRA != 0;
    for which in 0..2 {
        let band = WEAR_MULT[wear_band(m.sides[which].fatigue, extra)];
        let started = kick_off_eleven(m, which, records);
        for (id, minutes) in stood_men(m, which, records) {
            let (_, kind, _) = live_man(m, which, &started, id, records);
            let mut mult = band;
            if kind == world::GOALKEEPER {
                mult /= 2;
            }
            if let Some(p) = records.player_mut(id) {
                wear_by_rows(p, i32::from(minutes), mult, &FRIENDLY_WEAR_ROWS);
            }
        }
    }
}

/// What a friendly's close leaves on its scorers' morale and contentment
/// (`FUN_006244c3`'s pair, one per side, over the club's live squad at
/// +0xb50 — `FUN_0062445b`, which skips a man whose mark byte +0xc3
/// stands nought): a man of the kick-off places (his +0x28 kind one) or
/// of a kind the foul talks teach (`FUN_00677c87`, kinds two to five)
/// is marked when his mark stands one and his side's strength on the
/// day (the side's +0xc6, handed in as the match's shorts +0x122 and
/// +0x316) falls short of the foe's by less than seventeen, or when his
/// mark stands above one; a man of any other kind when his mark stands
/// two and the same holds, or when it stands above two. A marked man
/// takes one more contentment with the team and one more mood. His
/// mark is the count of his side's goal book for this match alone: the
/// original lifts the live byte at `FUN_00740aad` behind every booked
/// goal, and the kick-off's reset ([`kick_off_reset`], `FUN_006f7af1`)
/// stood it nought for every man of the squad. Nothing here draws a
/// number.
fn exhibition_marks(m: &Match, records: &mut Records) {
    for which in 0..2 {
        let started = kick_off_eleven(m, which, records);
        let squad = club_object(m, which, records).map(|t| t.players()).unwrap_or_default();
        let (own, other) = (i32::from(m.sides[which].day[0]), i32::from(m.sides[1 - which].day[0]));
        let short = own < other + 0x11;
        for id in squad {
            if id == 0 {
                continue;
            }
            let scored = m.sides[which].goal_book.iter().filter(|g| g.0 == id).count() as u8;
            if scored == 0 {
                continue;
            }
            let (_, kind, _) = live_man(m, which, &started, id, records);
            let taught = kind == 1 || (2..=5).contains(&kind);
            let at = if taught { 1 } else { 2 };
            if scored == at && short || scored > at {
                if let Some(p) = records.player_mut(id) {
                    content_by(p, 1);
                    mood_by(p, 1);
                }
            }
        }
    }
}

/// The talks a side may hold in a game of the day's own list
/// (`DAT_00b5d168`, laid on both sides by `FUN_006f3b7a`).
const EXHIBITION_TALKS: usize = 0xb5d168;

/// The friendlies' walk's second loop (`FUN_006f3b7a`), one game of the
/// day's own list: both sides' men entered with their throws
/// ([`enter_sides`], `FUN_00658cfb`), the kick-off
/// ([`kick_off_strengths`], `FUN_006f6fc7`) whose strength on the day
/// each club keeps (club +0xdf2, stored back to the team record's +0x304
/// by `FUN_0063df96`), each computer side's tactics against the other by
/// it (`FUN_0042c1aa`, the home side first) and the clubs' tactics laid
/// over the sides (`FUN_006f7d4d`); the talks are the option's. Unlike
/// the competitions' walk (`FUN_006ef296`) it lays no chance slot,
/// added-time byte, staff or referee slot (+0x450, +0x451, +0x150,
/// +0x458 keep the cleared record's nought), opens no press window,
/// weighs neither the record against the foe nor an airfield, and draws
/// no first half's added time: the half ends on the 45th minute.
pub fn exhibition_kick_off(m: &mut Match, records: &mut Records, data: &crate::data::Data, random: &mut Random) {
    enter_sides(m, records, data, random);
    kick_off_strengths(m, records, data, random);
    kick_off_reset(m, records, true);
    store_back_elevens(m, records, data);
    for which in 0..2 {
        if let Some(team) = records.team_mut(m.ids[which * 2], m.ids[which * 2 + 1]) {
            team.set_day_strength(m.sides[which].day[0]);
        }
    }
    let clubs = [0, 1].map(|w| (m.ids[w * 2] as u8, m.ids[w * 2 + 1] as i16));
    let ahead = i32::from(m.sides[0].day[0].wrapping_sub(m.sides[1].day[0]));
    let behind = i32::from(m.sides[1].day[0].wrapping_sub(m.sides[0].day[0]));
    crate::exhibition::computer_tactics(records, clubs[0], clubs[1], true, ahead, random);
    crate::exhibition::computer_tactics(records, clubs[1], clubs[0], false, behind, random);
    let talks = records.globals.get::<i16>(EXHIBITION_TALKS);
    for which in 0..2 {
        let side = &mut m.sides[which];
        if let Some(team) = records.team(m.ids[which * 2], m.ids[which * 2 + 1]) {
            side.style = team.tactic_flags();
            side.tilt = team.style();
            side.stance = team.effort();
            side.tier = team.hardness();
        }
        side.talk_max = talks;
        keep_human_tactics(records, m.ids[which * 2], m.ids[which * 2 + 1]);
    }
}

/// A man's grade for a club match, in half steps 2 (a one) to 12 (a
/// six) — `FUN_006f7f6f` with the match's national marker +0x474 nought:
/// six and a draw below four, twice what his form fell from the kick-off
/// (the runtime +0xb7 that `FUN_006f7af1`'s reset took from
/// `FUN_006ff037`) to now, one or two better for a win by one or two or
/// by more than two — worse by as much for such a loss —, one better at
/// the top form of twenty. The man's runtime mark at +0xc3 above two
/// (grade one) and the high nibble of his +0xb8 (the grade held to three
/// of it) have no writer in the replica's walk and stand nought.
pub fn match_grade(kickoff_form: i32, form_now: i32, own: i16, against: i16, random: &mut Random) -> u8 {
    let mut g = random.below(4) as i32 + 6 + (kickoff_form - form_now) * 2;
    g += if own > against + 2 {
        -2
    } else if own > against {
        -1
    } else if own < against - 2 {
        2
    } else if own < against {
        1
    } else {
        0
    };
    if form_now == 20 {
        g -= 1;
    }
    g.clamp(2, 12) as u8
}

/// The grading over a side's squad (`FUN_006f86e1` in the graded pass,
/// `FUN_006f8f44` with the fifth parameter one), in the club's squad
/// order at +0xb50, each man by the minutes he stood
/// ([`stood_minutes`], `FUN_006f8dc7`): a man of twenty minutes and
/// more takes his grade ([`match_grade`], ored into the record's +0x273
/// below the half's of a marked match, [`half_time_grades`]),
/// one of fewer a nought, one of none nothing; the side's mean in
/// tenths goes to the match side's +0x3a, and the best grade among the
/// men of more than forty-four minutes names the match's best men, all
/// its ties. A marked match (+0x474), whose minutes ran the duel
/// ([`national_minute`]), takes the grades its minutes left
/// ([`marked_grade`]) and throws nothing. First the club's will steps a
/// point nearer a hundred ([`crate::club_moves::will_step`]). The best
/// man's talks (`FUN_0069e008` and its kin) and the clubs' ledgers
/// (`FUN_00744d02`) wait with the club objects. Then the club's marking goes, every pair (`FUN_006982d9` on
/// the club object's +0xabe at 0x6f89c2, the record's +0x16c/+0x180), so
/// the next turn lays the tactics' marking against the next opponent
/// ([`crate::marking::lay_by_tactics`]). Returns the mean, the best grade
/// and its men.
pub fn post_match_grades(
    m: &Match,
    which: usize,
    kickoff: &[(u16, i32)],
    records: &mut Records,
    random: &mut Random,
) -> (u8, u8, Vec<u16>) {
    let at = which * 2;
    // its club's will a point nearer a hundred (the head of FUN_006f86e1)
    crate::club_moves::will_step(records, (m.ids[at], m.ids[at + 1]));
    let started = kick_off_eleven(m, which, records);
    let Some(team) = club_object(m, which, records) else { return (0, 0xff, Vec::new()) };
    let full = if m.flags & EXTRA != 0 { 120 } else { 90 };
    let (own, against) = (m.goals[which], m.goals[1 - which]);
    let (mut sum, mut count, mut best, mut men) = (0i32, 0i32, 0xffu8, Vec::new());
    for id in team.players() {
        let minutes = stood_minutes(&m.sides[which], &started, id, full);
        if minutes == 0 {
            continue;
        }
        statistics::field(records, (m.ids[at], m.ids[at + 1]), id);
        let Some(&(_, form)) = kickoff.iter().find(|(man, _)| *man == id && id != 0) else { continue };
        let Some(p) = records.player_mut(id) else { continue };
        if minutes < 0x14 {
            p.set_grade(0);
            continue;
        }
        let g = if m.nat_bits != 0 {
            marked_grade(&m.sides[which], id)
        } else {
            let g = match_grade(form, statistics::form_today(p), own, against, random);
            // more than two goals of his (+0xc3, `FUN_00740aad`'s lift)
            // make him a one
            let scored = m.sides[which].goal_book.iter().filter(|b| b.0 == id).count();
            if 2 < scored { 2 } else { g }
        };
        p.set_grade(p.grade() | g);
        sum += i32::from(g);
        count += 1;
        if minutes > 0x2c {
            if g < best {
                best = g;
                men.clear();
                men.push(id);
            } else if g == best {
                men.push(id);
            }
        }
    }
    let mean = if count < 1 { 0 } else { (sum * 10 / count) as u8 };
    with_club_object(m, which, records, |team| {
        team.set_markers([0; marking::PAIRS]);
        team.set_marked([0; marking::PAIRS]);
    });
    (mean, best, men)
}

/// What a man's live object holds at the match's end for the moods'
/// pass: his +0x57 bits (1 for the kick-off's eleven, the ledger's
/// [`Side::stood`] beside, 0x80 as the kick-off's reset `FUN_006f7af1`
/// lays it for a man whose live +0x30 — loaded from the record's
/// suspension, +0x229 (`FUN_00636638`) — stands nought; no card books a
/// suspension before the day's close; and the doping control's pick, which
/// the record keeps from the pre-match walk, [`crate::doping_control::PICKED`]),
/// his +0x28 kind (the
/// kick-off place's, else the one he came on for, else nought) and his
/// +0xc3 goals (`FUN_00740aad`'s lift, one a goal of his side's book).
fn live_man(m: &Match, which: usize, started: &[u16], id: u16, records: &Records) -> (u8, u8, u8) {
    let side = &m.sides[which];
    let mut bits = 0u8;
    let mut kind = 0u8;
    if let Some(at) = started.iter().position(|&x| x == id && id != 0) {
        bits |= 1;
        kind = side.started_kinds.get(at).copied().unwrap_or(0);
    }
    if let Some(e) = side.stood.iter().find(|e| e.0 == id && id != 0) {
        bits |= e.1;
        if e.1 & 2 != 0 {
            kind = e.3;
        }
    }
    if let Some(p) = records.player(id) {
        if p.suspension() == 0 {
            bits |= UNSUSPENDED;
        }
        bits |= p.match_bits() & crate::doping_control::PICKED;
    }
    let goals = side.goal_book.iter().filter(|g| g.0 == id && id != 0).count() as u8;
    (bits, kind, goals)
}

/// His contentment with the team moved without his morale
/// (`FUN_00700b12`): nought for what sinks below one, 120 at most, a
/// rise held at a hundred.
fn content_by(p: &mut Player, by: i32) {
    let mut parts = p.contentment();
    let moved = i32::from(parts[1]) + by;
    let mut v = if moved.min(120) < 1 { 0 } else { moved.min(120) };
    if 0 < by && 100 < v {
        v = 100;
    }
    parts[1] = v as u8;
    p.set_contentment(parts);
}

/// His mood (+0x353) moved, nought to twenty (`FUN_006ff0d0`).
pub(crate) fn mood_by(p: &mut Player, by: i32) {
    p.set_mood((i32::from(p.mood()) + by).clamp(0, 20) as i8);
}

/// What a match leaves on its men's mood and contentment with the team
/// (`FUN_00624262`, the graded pass's last step in `FUN_006f8f44`, each
/// side over its squad in the club's +0xb50 order): the midfield and the
/// forwards by the chances ([`chance_moods`], `FUN_00623926`), the keeper
/// and the defenders by the goals let in at ninety
/// ([`defence_mood`], `FUN_00623bb4`), then the winner's squad
/// (`FUN_00623fd5`) and the loser's (`FUN_00624164`). `minute` is the
/// day's clock as the walk leaves it (`DAT_01bad044`'s +0xe, handed down
/// as `FUN_006f8f44`'s fourth parameter): ninety after the second half,
/// past a hundred once any match of the row went into extra time.
fn post_match_moods(m: &Match, minute: i16, records: &mut Records, random: &mut Random) {
    let squads: Vec<Vec<u16>> =
        (0..2).map(|w| club_object(m, w, records).map(|t| t.players()).unwrap_or_default()).collect();
    let started: Vec<Vec<u16>> = (0..2).map(|w| kick_off_eleven(m, w, records)).collect();
    for w in 0..2 {
        chance_moods(m, w, minute, &squads[w], &started[w], records, random);
    }
    for w in 0..2 {
        let (own, conceded) = (i32::from(m.score90[w]), i32::from(m.score90[1 - w]));
        for &id in &squads[w] {
            let (bits, kind, _) = live_man(m, w, &started[w], id, records);
            if bits & 1 == 0 || !(kind == world::GOALKEEPER || (2..=5).contains(&kind)) {
                continue;
            }
            let v = defence_mood(&m.sides[w], &m.sides[1 - w], own, conceded, random);
            if let Some(p) = records.player_mut(id) {
                content_by(p, v);
                mood_by(p, v);
            }
        }
    }
    let form = |records: &Records, id: u16| records.player(id).map_or(0, statistics::form_today);
    let won = |w: usize, records: &mut Records, random: &mut Random| {
        let (mut sum, mut n) = (0i32, 0i32);
        for &id in &squads[w] {
            let (bits, ..) = live_man(m, w, &started[w], id, records);
            if let Some(p) = records.player_mut(id) {
                if bits & 1 == 0 {
                    match random.below(5) {
                        0 | 1 => content_by(p, 1),
                        2 => mood_by(p, 1),
                        _ => {}
                    }
                } else if random.below(5) == 0 {
                    mood_by(p, 1);
                } else {
                    content_by(p, 1);
                }
            }
            sum += form(records, id);
            n += 1;
        }
        if 0 < n && sum / n < 5 {
            for &id in &squads[w] {
                if form(records, id) < 20 && random.below(2) != 0 {
                    records.player_mut(id).map(|p| content_by(p, 1));
                }
                if form(records, id) < 20 && random.below(2) != 0 {
                    records.player_mut(id).map(|p| mood_by(p, 1));
                }
            }
        }
    };
    let lost = |w: usize, records: &mut Records, random: &mut Random| {
        let (mut sum, mut n) = (0i32, 0i32);
        for &id in &squads[w] {
            let (bits, ..) = live_man(m, w, &started[w], id, records);
            if bits != 0 {
                records.player_mut(id).map(|p| crate::mood::change(p, 1, -1));
            }
            sum += form(records, id);
            n += 1;
        }
        if 0 < n && 14 < sum / n {
            for &id in &squads[w] {
                if 0 < form(records, id) && random.below(2) != 0 {
                    records.player_mut(id).map(|p| crate::mood::change(p, 1, -1));
                }
            }
        }
    };
    if m.goals[1] < m.goals[0] {
        won(0, records, random);
        lost(1, records, random);
    } else if m.goals[0] < m.goals[1] {
        lost(0, records, random);
        won(1, records, random);
    }
}

/// The chances' word on one side's squad (`FUN_00623926`): the side's
/// chances against the foe's, those weighed by the two midfields
/// (+0xca), set a chance and a step — a hundred, fifty, twenty-five or
/// ten for one up, or as much for one down, else none; each man then
/// takes the midfield's word ([`midfield_mood`], `FUN_0062338a`) and,
/// by the kind he plays, a throw of a hundred (the midfield) or of two
/// hundred (a forward) under the chance for the step on his mood; a
/// forward one more on a throw of three under his goals, any other a
/// goal of his one more.
fn chance_moods(m: &Match, w: usize, minute: i16, squad: &[u16], started: &[u16], records: &mut Records, random: &mut Random) {
    let (own, other) = (&m.sides[w], &m.sides[1 - w]);
    let ratio = if own.day[2] < 1 || other.day[2] < 1 { 100 } else { i32::from(own.day[2]) * 100 / i32::from(other.day[2]) };
    let theirs = i32::from(other.chances) * ratio;
    let c = i32::from(own.chances);
    let (chance, step) = if theirs < c * 50 {
        (100, 1)
    } else if theirs < c * 0x42 {
        (50, 1)
    } else if theirs < c * 0x53 {
        (25, 1)
    } else if theirs < c * 100 {
        (10, 1)
    } else if c * 200 < theirs {
        (100, -1)
    } else if c * 0x96 < theirs {
        (50, -1)
    } else if c * 0x78 < theirs {
        (25, -1)
    } else if c * 100 < theirs {
        (10, -1)
    } else {
        (0, 0)
    };
    let (goals, against) = (i32::from(m.goals[w]), i32::from(m.goals[1 - w]));
    for &id in squad {
        let (bits, kind, scored) = live_man(m, w, started, id, records);
        if bits & 1 != 0 {
            let form = records.player(id).map_or(0, statistics::form_today);
            let v = midfield_mood(own, other, bits, kind, form, goals, against, minute, random);
            records.player_mut(id).map(|p| content_by(p, v));
        }
        let Some(p) = records.player_mut(id) else { continue };
        if (6..=9).contains(&kind) {
            if (random.below(100) as i32) < chance {
                mood_by(p, step);
            }
            if scored != 0 {
                mood_by(p, 1);
            }
        } else if kind == 10 {
            if (random.below(200) as i32) < chance {
                mood_by(p, step);
            }
            if (random.below(3) as u8) < scored {
                mood_by(p, 1);
            }
        } else if scored != 0 {
            mood_by(p, 1);
        }
    }
}

/// One man's word from the chances on his contentment with the team
/// (`FUN_0062338a`, a man who played): two down for a man who came on
/// and went off again; a midfielder by his side's chances and midfield
/// (+0x39, +0xca) and the foe's — twelve chances and more on a midfield
/// under 27 lift him two while the day's `minute` stands under a hundred,
/// one after extra time —, a forward by his side's chances against
/// its goals; then a side far the weaker on the day (+0xc6) that lost by
/// one or two halves a fall, one far the stronger that won by as much a
/// rise, and one the weaker by more than 21 that lost by one throws two
/// for a step back up.
#[allow(clippy::too_many_arguments)]
fn midfield_mood(own: &Side, other: &Side, bits: u8, kind: u8, form: i32, goals: i32, against: i32, minute: i16, random: &mut Random) -> i32 {
    let mut v = if bits & 6 == 6 { -2 } else { 0 };
    let (ch, mid) = (i32::from(own.chances), i32::from(own.day[2]));
    let (foe_ch, foe_mid) = (i32::from(other.chances), i32::from(other.day[2]));
    if (6..=9).contains(&kind) {
        if (ch < 4 && mid < 0x1b) || (ch < 5 && mid < 0x29) || (ch < 6 && 0x28 < mid) {
            v -= 1;
        }
        if ch == 0 {
            if mid < 0x29 {
                if 0 < form {
                    v -= 1;
                }
            } else {
                v -= 2;
            }
        }
        if (7 <= ch && mid <= 0x1a) || (9 <= ch && mid <= 0x28) || (10 < ch && 0x28 < mid) {
            v += 1;
        }
        if 12 <= ch && mid <= 0x1a {
            // two while the day's clock (+0xe of `FUN_0062338a`'s fifth
            // parameter) stands under a hundred, one after extra time
            v += if minute < 100 { 2 } else { 1 };
        } else if (13 <= ch && mid <= 0x28) || (13 < ch && 0x28 < mid) {
            v += 1;
        }
        if (foe_ch < 3 && foe_mid < 0x1b) || (foe_ch < 4 && foe_mid < 0x26) || (foe_ch < 5 && 0x25 < foe_mid) {
            v += 1;
        }
        if (9 <= foe_ch && 0x29 <= foe_mid)
            || (7 <= foe_ch && foe_mid <= 0x1a)
            || (7 < foe_ch && 0x1a < foe_mid && foe_mid < 0x29)
        {
            v -= 1;
        }
        if (12 <= foe_ch && 0x29 <= foe_mid)
            || (10 <= foe_ch && foe_mid <= 0x1e)
            || (10 < foe_ch && 0x1e < foe_mid && foe_mid < 0x29)
        {
            v -= 1;
        }
        if mid < foe_mid && foe_ch < ch {
            v += 1;
        } else if foe_mid < mid && ch < foe_ch {
            v -= 1;
        }
    }
    if kind == 10 {
        if ch != 0 && ch == goals {
            v += 1;
        } else if 3 < ch && goals == 0 {
            v -= 1;
        }
        if 7 < ch && goals == 1 {
            v -= 1;
        }
    }
    let (day, foe_day) = (i32::from(own.day[0]), i32::from(other.day[0]));
    if day + 0x1a < foe_day && goals < against && against < goals + 3 {
        if v < -1 {
            v /= 2;
        }
    } else if foe_day + 0x1a < day && against < goals && goals < against + 3 {
        if 1 < v {
            v /= 2;
        }
    } else if day + 0x15 < foe_day && against == goals + 1 && v < 0 {
        v += random.below(2) as i32;
    }
    v
}

/// The goals let in at ninety on a keeper's or defender's mood and
/// contentment with the team (`FUN_00623bb4`): none lifts him one or
/// two by the foe's chances, one may by the foe's attack (+0xc8) against
/// the side's defence (+0xcc) — two throws of ten under two take one
/// off a defence far the stronger —, two take one off (a throw of ten
/// under five on a defence no stronger, under ten chances), three or
/// four one or two under twelve chances, five or six two or three, more
/// four or five; one more off where the goals match the foe's chances
/// on a day not fourteen below; then the halving and the throw of two
/// as for the midfield ([`midfield_mood`]).
fn defence_mood(own: &Side, other: &Side, scored: i32, conceded: i32, random: &mut Random) -> i32 {
    let (attack, defence, foe_ch) = (i32::from(other.day[1]), i32::from(own.day[3]), i32::from(other.chances));
    let stronger = attack < defence;
    let mut v = match conceded {
        1 => {
            if attack < defence - 10 {
                if random.below(10) < 2 { -1 } else { 0 }
            } else if defence < attack {
                i32::from(3 < foe_ch)
            } else {
                i32::from(5 < foe_ch)
            }
        }
        0 => {
            if defence < attack {
                if foe_ch < 4 { 1 } else { 2 }
            } else if foe_ch < 6 {
                1
            } else {
                2
            }
        }
        2 => {
            if stronger {
                -1
            } else if random.below(10) < 5 && foe_ch < 10 {
                -1
            } else {
                0
            }
        }
        3 | 4 if foe_ch < 12 => {
            if stronger { -1 } else { -2 }
        }
        5 | 6 => {
            if stronger { -3 } else { -2 }
        }
        c if 6 < c => {
            if stronger { -5 } else { -4 }
        }
        _ => 0,
    };
    let (day, foe_day) = (i32::from(own.day[0]), i32::from(other.day[0]));
    if conceded == foe_ch && 0 < conceded && foe_day < day + 0xe {
        v -= 1;
    }
    if day + 0x1a < foe_day && scored < conceded && conceded < scored + 3 {
        if v < -1 {
            v /= 2;
        }
    } else if foe_day + 0x1a < day && conceded < scored && scored < conceded + 3 {
        if 1 < v {
            v /= 2;
        }
    } else if day + 0x15 < foe_day && conceded == scored + 1 && v < 0 {
        v += random.below(2) as i32;
    }
    v
}

/// The match's best men over both sides' graded lists
/// (`FUN_006f8f44`, whose two `FUN_006f86e1` share the best grade and
/// its list): the men of the lowest grade either side holds, the first
/// side's first.
pub(crate) fn best_men(graded: &[(u8, Vec<u16>)]) -> Vec<u16> {
    let best = graded.iter().filter(|g| !g.1.is_empty()).map(|g| g.0).min();
    graded.iter().filter(|g| Some(g.0) == best && !g.1.is_empty()).flat_map(|g| g.1.iter().copied()).collect()
}

/// The record bit of a smoker (player +0x1b4 bit 11): his condition
/// counts five steps less (`FUN_006fffd9` in `FUN_00457e00`).
const SMOKER: u32 = 0x800;

/// What a league or cup match leaves on a side's squad: the graded pass
/// (`FUN_006f8f44` with the fifth parameter one, as the day's matches
/// walk `FUN_006f0efd` calls it; `FUN_006f86e1` over the club's squad
/// at +0xb50, in its order). A man who stood on the pitch wears by the
/// competition rows ([`WEAR_ROWS`], the record's +0x24 nought) for the
/// minutes `played` names him, the multiplier by the side's pressure band
/// — its stance the club's effort (`FUN_006f7d4d`, club +0xa9 into side
/// +0x32), held the whole match — halved at the keeper's spot; a man who did not
/// (`position == 0`) loses one condition step ([`sat_out`]). The original's
/// eight tenths for the man its human club's tactics spare
/// (`FUN_0069bec0`, the human slot's first tactics pick at
/// `DAT_00a58402`, [`tactics::SPARE`]) waits; the computer clubs answer
/// nought.
pub fn competition_wear(records: &mut Records, (country, number): (u8, u16), played: &[(u16, i32)], extra: bool) {
    let Some(team) = records.team(country.into(), number) else { return };
    let (squad, human) = (team.players(), team.human());
    let full = if extra { 120 } else { 90 };
    let pct = MINUTE_PCT.get(usize::from(team.effort())).copied().unwrap_or(100);
    let mult = WEAR_MULT[wear_band((pct * full) as i16, extra)];
    for id in squad.into_iter().filter(|&id| id != 0) {
        let Some(&(_, minutes)) = played.iter().find(|(man, _)| *man == id) else {
            sat_out_man(records, human, id);
            continue;
        };
        let Some(p) = records.player_mut(id) else { continue };
        let mult = if p.positions()[0] == world::GOALKEEPER { mult / 2 } else { mult };
        wear_by_rows(p, minutes, mult, &WEAR_ROWS);
    }
}

/// The squad's men a walked match left off its pitch, each a sat-out
/// step ([`sat_out`]), the walk having worn those who stood
/// ([`post_match_wear`]).
pub fn sat_out_rest(records: &mut Records, (country, number): (u8, u16), stood: &[u16]) {
    let Some(team) = records.team(country.into(), number) else { return };
    let human = team.human();
    for id in team.players() {
        if id == 0 || stood.contains(&id) {
            continue;
        }
        sat_out_man(records, human, id);
    }
}

/// The intensity (R+0x34c, the runtime man's +0xb5) at which a man who
/// sat a match out keeps his condition step: he trains hard.
const STEP_KEPT: u8 = crate::individual::HARD as u8;

/// A man who sat a competition match out, of a club whose human slot
/// (club +0x11de, the team's +0xb5) is `human`: his condition step
/// ([`sat_out`]) unless `FUN_00747998` keeps it — he trains hard
/// ([`STEP_KEPT`]), or his human club's individual plan (`FUN_00746ddf`
/// on the slot's store, `DAT_00a50028`) holds his entry with the youth
/// round or the extra shift (+0x14, +0x16) set.
fn sat_out_man(records: &mut Records, human: u8, id: u16) {
    let Some(p) = records.player(id) else { return };
    let planned = || {
        let store = usize::from(human).checked_sub(1).filter(|&slot| slot < crate::human_day::HUMANS);
        let entry = store.and_then(|slot| records.individual.get(slot)?.entries().into_iter().find(|e| e.id == id));
        entry.is_some_and(|e| e.youth || e.extra)
    };
    if p.intensity() == STEP_KEPT || planned() {
        return;
    }
    if let Some(p) = records.player_mut(id) {
        sat_out(p);
    }
}

/// A competition match's man who sat it out (`FUN_006f8d88`, the record's
/// +0x24 nought): one condition step down (`FUN_00411130(-1)`, kept at
/// 0..10000) while his steps (`FUN_00457e00`, the condition by the
/// hundred, a smoker's five less) stand above nought, once
/// [`sat_out_man`] has let him take it (`FUN_00747998`).
fn sat_out(p: &mut Player) {
    let steps = i32::from(p.condition()) / 100;
    let steps = if p.shown() & SMOKER != 0 { if steps < 5 { 0 } else { steps - 5 } } else { steps };
    if steps > 0 {
        p.set_condition((i32::from(p.condition()) - 100).clamp(0, 10_000) as i16);
    }
}

/// What a walked match leaves in the players' counters — chances,
/// penalties taken, assists, own goals and the scorer's own books: the
/// names the shot event booked on the side's waiting lists, written into
/// the records once the walk is done — the replica keeps no live player
/// objects for the goal's moment, where the original lifts the man's
/// bytes. `FUN_00740dc4` sets an assist man's two bytes +0x48 and +0x4b
/// one higher, which the save keeps as the record's assist and
/// last-assist counters; `FUN_00740d68` beyond its ledger bit sets the
/// blamed man's byte +0x47, the record's own-goal counter; and
/// `FUN_00740a66`, right behind every set-piece and big-chance shot
/// book, sets the taker's byte +0x52, the record's chances counter at
/// +0x251; and `FUN_00740f33` in the big chance's miss branch sets the
/// taker's byte +0x4c, the record's penalties-taken byte at +0x24b —
/// its own lowering of the man's runtime mood byte +0x65 has no save
/// copy and stays a seam; and `FUN_00740aad`, right behind the found
/// scorer in the shot event and behind the goal of the set piece and the
/// big chance, lifts the scorer's own books: first the goal mark, the
/// record's byte at +0x277, before every gate — its meaning beyond the
/// counters not traced — then within the kind gate below the last match's
/// goal at +0x249, the season's league goal at +0x23c, the count the
/// strength upgrade weighs at +0x274, the home goal at +0x252 for a man
/// of the first side (the match's second short against the scoring
/// club's number byte at runtime +0x103), and the substitute's goal at
/// +0x248 when his match bits carry bit 2 — raised by the line-up's
/// substitution helpers, not ported, so the byte stands as the save has
/// it. The kind names his goal bucket at +0x241: penalty with the scored
/// penalty byte at +0x24c, free kick with the scored free kick at
/// +0x24e, headed, struck, and the fifth the lists never name for a shot
/// whose outcome draw named no kind. Beside the scorers the keeper list
/// books the big chances' foes: the defending side's first entered man
/// takes their chances, `FUN_00741038` lifting his saved byte at +0x24f
/// in the miss branch, `FUN_00740fb6` the conceded one at +0x250 in the
/// goal branch; both sit behind the same kind gate and ask a club man,
/// which every entered man of a club fixture is. The mood byte both
/// branches shift, live +0x65, has no save copy, and `FUN_006a784b`
/// beside the miss's mood lift teaches in [`post_match_lessons`]. Beside the keeper list
/// the shot list books both events' takers: the shot books' own counters
/// lift the taker's taken penalty or free-kick byte — the +0x24b and
/// +0x24d first bytes — and the club at the side's own id pair adds
/// every attempt to its season pair at +0x332 and +0x334, the awarded
/// penalty and the taken free kick, while the goal list's kind nought
/// and kind one add the scored byte standing beside them,
/// `FUN_007410ca`'s `+0xdeb` and `FUN_007411ea`'s `+0xdee` lifts at the
/// goal; a wide penalty's taken byte stands lifted twice, once by the
/// shot book and once by the miss branch above. The lessons behind those
/// buckets (`FUN_006a76df`, `FUN_006a7737`, `FUN_006a778f`) teach in
/// [`post_match_lessons`]; the club counters (`FUN_006facd8`,
/// `FUN_007408d1`) and the talks `FUN_00677c87` and
/// `FUN_00740959` stay seams; the tail that reads which side the man
/// stands in and marks him there (`FUN_006782aa`, `FUN_006fac42`) works
/// only for national sides — the id pair returns nought for clubs — so a
/// plain fixture passes it by. All these lifts run
/// only while the match's kind code sits below 0x3f or stands at 0x10 —
/// a national tie carries its counters in its own block instead — and
/// the match's short at +0x24 stands nought — [`play_matches`] passes a
/// game of the day's own list by (`Match::exhibition`); as with the
/// wear, the replica stands national ties off the books through the
/// tie's `nat_bits`. Outside the gate the scorer takes his mark alone
/// and, in a European tie (`FUN_00704e51`), his season's and career's
/// European goals (+0x23e, +0x240) and the match's (+0xc5, the record's
/// +0x279), in a national cup's tie (`FUN_00704d10`) his cup goals
/// (+0x23d, +0x275, the match's +0x278, the career's +0x23f); the
/// national sides' counters (`FUN_00704a1c`) wait with their walks.
/// Nothing here draws a number.
pub fn post_match_books(m: &Match, records: &mut Records) {
    let kind = m.kind & 0x7f00_0000;
    if kind >= 0x3f && kind != 0x1000_0000 {
        for side in &m.sides {
            for &(id, _) in side.goal_book.iter().take_while(|&&(id, _)| id != 0) {
                let Some(p) = records.player_mut(id) else { continue };
                p.set_scorer_marks(p.scorer_marks().wrapping_add(1));
                if kind == EUROPEAN_KIND {
                    let mut goals = p.goals();
                    goals[2] = goals[2].wrapping_add(1);
                    p.set_goals(goals);
                    p.set_career_europe_goals(p.career_europe_goals().wrapping_add(1));
                    p.put::<u8>(EUROPE_GOALS, p.get::<u8>(EUROPE_GOALS).wrapping_add(1));
                } else if kind == CUP_KIND {
                    // `FUN_00704d10`: the season's cup goals, the second
                    // count of them, the match's and the career's.
                    let mut goals = p.goals();
                    goals[1] = goals[1].wrapping_add(1);
                    p.set_goals(goals);
                    p.put::<u8>(SEASON_CUP_GOALS, p.get::<u8>(SEASON_CUP_GOALS).wrapping_add(1));
                    p.put::<u8>(CUP_GOALS, p.get::<u8>(CUP_GOALS).wrapping_add(1));
                    p.set_career_cup_goals(p.career_cup_goals().wrapping_add(1));
                }
            }
        }
        return;
    }
    for which in 0..2 {
        // the club's season pair counts the side's attempts and its
        // scored kinds; the club lift stands at the shot and at the
        // goal whether or not the man's own record answers
        let (mut awarded, mut pens_scored) = (0u8, 0u8);
        let (mut fks_taken, mut fks_scored) = (0u16, 0u16);
        for &id in m.sides[which].chance_book.iter().take_while(|&&id| id != 0) {
            if let Some(p) = records.player_mut(id) {
                p.set_chances(p.chances().wrapping_add(1));
            }
        }
        for &id in m.sides[which].penalty_book.iter().take_while(|&&id| id != 0) {
            if let Some(p) = records.player_mut(id) {
                let [taken, scored] = p.penalties();
                p.set_penalties([taken.wrapping_add(1), scored]);
            }
        }
        for &id in m.sides[which].assist_book.iter().take_while(|&&id| id != 0) {
            if let Some(p) = records.player_mut(id) {
                p.set_assists(p.assists().wrapping_add(1));
                p.set_last_assists(p.last_assists().wrapping_add(1));
            }
        }
        for &id in m.sides[which].own_book.iter().take_while(|&&id| id != 0) {
            if let Some(p) = records.player_mut(id) {
                p.set_own_goals(p.own_goals().wrapping_add(1));
            }
        }
        for &(id, kind) in m.sides[which].goal_book.iter().take_while(|&&(id, _)| id != 0) {
            // the club's scored byte counts the kind at the goal write,
            // `FUN_007410ca` and `FUN_007411ea`, whoever scored it
            if kind == 0 {
                pens_scored += 1;
            } else if kind == 1 {
                fks_scored += 1;
            }
            if let Some(p) = records.player_mut(id) {
                // `FUN_00740aad` lifts this mark before every gate, wide
                // or saved outcome aside
                p.set_scorer_marks(p.scorer_marks().wrapping_add(1));
                p.set_last_goals(p.last_goals().wrapping_add(1));
                let mut goals = p.goals();
                goals[0] = goals[0].wrapping_add(1);
                p.set_goals(goals);
                p.set_upgrade_count(p.upgrade_count().wrapping_add(1));
                // The first side's club counts its goals at home; the
                // original weighs the match's second short against the
                // scoring club's number byte — the replica reads the
                // man's own club pair, record +0x220
                if u16::from(p.club()[1]) == m.ids[1] {
                    p.set_home_goals(p.home_goals().wrapping_add(1));
                }
                if p.match_bits() & 2 != 0 {
                    p.set_joker_goals(p.joker_goals().wrapping_add(1));
                }
                // the kind's goal bucket, and the scored penalty or free
                // kick standing beside their kind
                let mut kinds = p.goal_kinds();
                match kind {
                    0 => {
                        kinds[0] = kinds[0].wrapping_add(1);
                        let [taken, scored] = p.penalties();
                        p.set_penalties([taken, scored.wrapping_add(1)]);
                    }
                    1 => {
                        kinds[1] = kinds[1].wrapping_add(1);
                        let [taken, scored] = p.free_kicks();
                        p.set_free_kicks([taken, scored.wrapping_add(1)]);
                    }
                    2 => kinds[3] = kinds[3].wrapping_add(1),
                    3 => kinds[2] = kinds[2].wrapping_add(1),
                    _ => kinds[4] = kinds[4].wrapping_add(1),
                }
                p.set_goal_kinds(kinds);
            }
        }
        for &(id, saved) in
            m.sides[which].keeper_book.iter().take_while(|&&(id, _)| id != 0)
        {
            if let Some(p) = records.player_mut(id) {
                if saved {
                    p.set_saves(p.saves().wrapping_add(1));
                } else {
                    p.set_conceded(p.conceded().wrapping_add(1));
                }
            }
        }
        for &(id, penalty) in
            m.sides[which].shot_book.iter().take_while(|&&(id, _)| id != 0)
        {
            if penalty {
                awarded += 1;
            } else {
                fks_taken += 1;
            }
            if let Some(p) = records.player_mut(id) {
                if penalty {
                    let [taken, scored] = p.penalties();
                    p.set_penalties([taken.wrapping_add(1), scored]);
                } else {
                    let [taken, scored] = p.free_kicks();
                    p.set_free_kicks([taken.wrapping_add(1), scored]);
                }
            }
        }
        // the attacking club's own season counters, the club at the
        // side's own id pair: attempts from the shot list, scored kinds
        // from the goal list
        if let Some(t) = records.team_mut(m.ids[which * 2], m.ids[which * 2 + 1]) {
            if awarded != 0 || pens_scored != 0 {
                let [att, scored] = t.penalties();
                t.set_penalties([att.wrapping_add(awarded), scored.wrapping_add(pens_scored)]);
            }
            if fks_taken != 0 || fks_scored != 0 {
                let [taken, scored] = t.free_kicks();
                t.set_free_kicks([
                    taken.wrapping_add(fks_taken),
                    scored.wrapping_add(fks_scored),
                ]);
            }
        }
    }
}

/// What a walked match teaches the human clubs' men, out of the same
/// waiting lists as [`post_match_books`]: the original teaches at the
/// event's moment, behind the same kind gate — the scorer by his goal's
/// kind (`FUN_00740aad`), the assist man (`FUN_00740dc4`) and the foe
/// keeper who saved the big chance (`FUN_00741038`), the club at the
/// keeper's own side. The lessons touch only the individual training's
/// store and the abilities, which the books leave alone, so their order
/// against the books does not matter. Nothing here draws a number.
pub fn post_match_lessons(m: &Match, records: &mut Records, tables: &IndividualTables) {
    for which in 0..2 {
        let club = (m.ids[which * 2], m.ids[which * 2 + 1]);
        let foe = (m.ids[(1 - which) * 2], m.ids[(1 - which) * 2 + 1]);
        let side = &m.sides[which];
        for &(id, kind) in side.goal_book.iter().take_while(|&&(id, _)| id != 0) {
            training_day::goal_lessons(records, tables, club, id, kind);
        }
        for &id in side.assist_book.iter().take_while(|&&id| id != 0) {
            training_day::assist_lesson(records, tables, club, id);
        }
        for &(id, saved) in side.keeper_book.iter().take_while(|&&(id, _)| id != 0) {
            if saved {
                training_day::save_lesson(records, tables, foe, id);
            }
        }
    }
}

/// Settle a tie that extra time left level, the way the day loop does for
/// every match its penalty decision leaves over (`FUN_005ddea7`, run with
/// the record and the day's clock right after the minute walk). Fewer than
/// seven men standing on either pitch and the tie is handed over whole:
/// three goals for the fuller one, one for the other — an equal count
/// gives them to the first side — and no kick is taken, no number drawn.
/// Else a coin drawn below two says which side steps up first (nought
/// the second, `FUN_005ddea7`'s `local_10`), both sides
/// list their five takers out of their own men (the first side's list
/// filled first, `FUN_005de669`), and the kicks alternate: every goal
/// lands in the record's count and in the shootout's own, and the round
/// is given up the moment the trailing side can no longer reach the
/// other's lead. Level after those ten, the sudden death adds a round at
/// a time, its taker listed at the round's place wrapped round the side's
/// men on the pitch, until one kick lands and the other does not; once a
/// side's goals — the record's plus its shootout score, so the shootout's
/// goals count twice over — stand past `SHOOTOUT_PAST`, the dice fall
/// away and the round's first kicker misses while its second scores, the
/// original's arithmetic kept as it stands. The shootout writes nothing
/// else: the morale stays, the ledger sees no shot, and the original's
/// two book calls (`FUN_006fca60`, `FUN_006fcada`) answer for national
/// clubs alone. A human club's side draws no taker
/// (`FUN_005de669`'s branch off the club's +0x8a, `FUN_005de952`): its
/// men standing on the pitch are listed whole in the order its manager's
/// saved penalty list puts them in ([`shootout_order`]), and the original
/// showed that list in its "Elfmeterschützen" dialog before the round,
/// where the manager's clicks set the kicks' order. It opened the dialog
/// again before each sudden-death kick while more than one man was left
/// from the round's place on. The replica walks the day whole before any
/// screen opens, so it hands the list out beside the boxes for the dialog
/// to show once, and the kicks follow the saved order. The detailed roll
/// (`FUN_0073e017`) that `FUN_005ddcc5` takes for a kick of a match with
/// its +0x474 set, outside the displays 0x1a and 0x21, waits. Each kick
/// with a taker gives its box (`FUN_0065c545`, which the detailed roll
/// posts for a marked match's kicks): the kicking side, the shootout's
/// score after it and whether he missed.
pub fn penalty_shootout(
    m: &mut Match,
    men: (&[&Player], &[&Player]),
    records: Option<&Records>,
    random: &mut Random,
) -> (Vec<crate::live::PenaltyBox>, [Vec<u16>; 2]) {
    let men = [men.0, men.1];
    let mut boxes = Vec::new();
    let kicked = |boxes: &mut Vec<crate::live::PenaltyBox>, side: usize, taker: Option<&Player>, scored: &[i32; 2], goal: bool| {
        if let Some(t) = taker {
            let score = [scored[0] as i16, scored[1] as i16];
            boxes.push(crate::live::PenaltyBox { sides: [(0, 0); 2], first_kicks: side == 0, score, taker: t.id(), missed: !goal });
        }
    };
    if men[0].len() < 7 || men[1].len() < 7 {
        // the original counts each club's eleven formation slots; the
        // replica counts its men lists, the same eleven once the line-up
        // has stood them
        if men[0].len() < men[1].len() {
            m.goals[0] += 1;
            m.goals[1] += 3;
        } else {
            m.goals[0] += 3;
            m.goals[1] += 1;
        }
        return (boxes, [Vec::new(), Vec::new()]);
    }
    let order = [shootout_order(m, 0, men[0], records), shootout_order(m, 1, men[1], records)];
    let mut first = usize::from(random.below(2) == 0);
    let mut list = [[0u16; SHOOTOUT_SLOTS]; 2];
    for side in 0..2 {
        match &order[side] {
            Some(order) => {
                for (slot, &id) in list[side].iter_mut().zip(order) {
                    *slot = id;
                }
            }
            None => fill_takers(men[side], &mut list[side], 0, SHOOTOUT_TAKERS, random),
        }
    }
    let mut kicks = [0usize; 2];
    let mut scored = [0i32; 2];
    let mut winner: Option<usize> = None;
    while winner.is_none() && kicks[0] + kicks[1] < 2 * SHOOTOUT_TAKERS {
        let taker = listed(men[first], list[first][kicks[first]]);
        let goal = penalty_kick(taker, men[1 - first].first().copied(), 0, random);
        if goal {
            m.goals[first] += 1;
            scored[first] += 1;
        }
        kicked(&mut boxes, first, taker, &scored, goal);
        kicks[first] += 1;
        for side in 0..2 {
            let left = scored[side] + SHOOTOUT_TAKERS as i32 - kicks[side] as i32;
            if left < scored[1 - side] {
                winner = Some(1 - side);
            }
        }
        first = 1 - first;
    }
    while winner.is_none() {
        let mut slot = [0usize; 2];
        for side in 0..2 {
            slot[side] = kicks[side] % usize::from(m.sides[side].men.max(1));
            // The original lists a human club again from the round's place
            // (`FUN_005de952`), which draws nothing and leaves a list that
            // already holds every man on its pitch as it is.
            if order[side].is_none() {
                fill_takers(men[side], &mut list[side], slot[side], 1, random);
            }
        }
        let past = i32::from(m.goals[0]) + scored[0] > SHOOTOUT_PAST
            || i32::from(m.goals[1]) + scored[1] > SHOOTOUT_PAST;
        let certain = i16::from(past);
        for _ in 0..2 {
            let taker = listed(men[first], list[first][slot[first]]);
            // the weight sits on each side by its place, not on the round
            // as a whole: the first kicker of the pair is lifted, its
            // second pressed down — over twelve the first side therefore
            // takes the round whichever way the coin fell
            let pressure = if first == 0 { certain } else { -certain };
            let goal = penalty_kick(taker, men[1 - first].first().copied(), pressure, random);
            if goal {
                m.goals[first] += 1;
                scored[first] += 1;
            }
            kicked(&mut boxes, first, taker, &scored, goal);
            kicks[first] += 1;
            first = 1 - first;
        }
        if scored[0] != scored[1] {
            winner = Some(if scored[0] > scored[1] { 0 } else { 1 });
        }
    }
    let handed = order.map(Option::unwrap_or_default);
    (boxes, handed)
}

/// A human club's shootout list (`FUN_005de952` on the round's first
/// place): its men standing on the pitch in the order every reader of its
/// manager's saved penalty list puts the squad in ([`duty_order`]: the
/// listed men first, then the rest by strength; the copy back into the
/// club object touches the runtime record alone), then any man the squad
/// does not hold, in the pitch's order. A national side and a computer
/// club, whose clubs keep the manager's number at +0x8a nought, draw
/// theirs instead, `None`.
fn shootout_order(m: &Match, which: usize, men: &[&Player], records: Option<&Records>) -> Option<Vec<u16>> {
    let at = which * 2;
    let records = records?;
    if national_side(m.ids[at + 1]) {
        return None;
    }
    let team = records.team(m.ids[at], m.ids[at + 1])?;
    let extra = records.extras.get(usize::from(team.human()).checked_sub(1)?)?;
    let pool: Vec<u16> = men.iter().map(|p| p.id()).collect();
    let order = duty_order(records, &team.players(), &extra.duty_lists()[Duty::Penalty.stored()]);
    let mut takers: Vec<u16> = order.into_iter().filter(|id| pool.contains(id)).collect();
    let rest: Vec<u16> = pool.iter().copied().filter(|id| !takers.contains(id)).collect();
    takers.extend(rest);
    Some(takers)
}

/// The shootout's taker picker for a club without a human manager
/// (`FUN_005de669`, gathering its pool with `FUN_005df133`): `need` more
/// men listed from `start` on, drawn one below the pool's shrinking size
/// out of the side's men not already listed ahead — five from eleven
/// gives below eleven, ten, nine, eight, seven. A pool too thin for the
/// order takes the first standing man for every slot instead, and an
/// empty pitch leaves the slots as they were.
fn fill_takers(
    men: &[&Player],
    list: &mut [u16],
    start: usize,
    need: usize,
    random: &mut Random,
) {
    let mut pool: Vec<u16> =
        men.iter().map(|p| p.id()).filter(|id| !list[..start].contains(id)).collect();
    if pool.len() < need {
        if let Some(first) = men.first() {
            for slot in list[start..start + need].iter_mut() {
                *slot = first.id();
            }
        }
        return;
    }
    for i in 0..need {
        let pick = random.below(pool.len() as u32) as usize;
        list[start + i] = pool.remove(pick);
    }
}

/// The listed man by his short id; nought names nobody, and a national
/// side's designated list can name a man off the pitch — his kick then
/// finds no taker.
fn listed<'a>(men: &[&'a Player], id: u16) -> Option<&'a Player> {
    men.iter().copied().find(|p| id != 0 && p.id() == id)
}

/// One kick (`FUN_005ddcc5`'s dice for a club tie; the national path's
/// detailed roll waits): the pressure the sudden death puts on settles it
/// before anything rolls — the side it weighs down misses, the side it
/// lifts scores — and an unlisted taker misses while an empty keeper's
/// place on the foe's side buries it. Else the roll goes a hundred wide
/// under a threshold: four times the taker's strength past sixty, a man
/// unafraid of the spot (`BIG_WORD` in his good word) striking from
/// seventy past four times his, one marked down for it from fifty; every
/// point of the keeper's strength takes two off, and a keeper who holds
/// his line fifteen more or less by `KEEPER_GIFT` in his bad or good word.
/// Below the threshold, the ball is in. The strengths are the men's
/// handles' +2 (`FUN_00636459`), which `FUN_00636638` copies from the
/// record's +0x21c.
fn penalty_kick(
    taker: Option<&Player>,
    keeper: Option<&Player>,
    pressure: i16,
    random: &mut Random,
) -> bool {
    if pressure < 0 {
        return false;
    }
    if pressure > 0 {
        return true;
    }
    let Some(taker) = taker else {
        return false;
    };
    let Some(keeper) = keeper else {
        return true;
    };
    let strength = i32::from(taker.strength()) * 4;
    let mut thr = strength + 0x3c;
    if taker.positions()[0] != world::GOALKEEPER {
        if taker.good() & BIG_WORD != 0 {
            thr = strength + 0x46;
        } else if taker.bad() & BIG_WORD != 0 {
            thr = strength + 0x32;
        }
    }
    thr -= i32::from(keeper.strength()) * 2;
    if keeper.positions()[0] == world::GOALKEEPER {
        if keeper.good() & KEEPER_GIFT == 0 && keeper.bad() & KEEPER_GIFT != 0 {
            thr += 0xf;
        } else if keeper.good() & KEEPER_GIFT != 0 {
            thr -= 0xf;
        }
    }
    (random.below(100) as i32) < thr
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A marker gone from his eleven loses his pair for the rest of the
    /// match (`FUN_006f794a`'s `FUN_00698404`), the pairs after him still
    /// marking; the record keeps the pair.
    #[test]
    fn a_marker_sent_off_loses_his_pair() {
        let blank = || crate::records::Team::new(&vec![0u8; crate::records::Team::SIZE]).unwrap();
        let (mut def, mut att) = (blank(), blank());
        def.set_lineup([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        att.set_lineup([21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31]);
        def.set_markers([4, 5, 0, 0, 0, 0, 0, 0, 0, 0]);
        def.set_marked([31, 30, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mut men = [[Shooter::default(); 11]; 2];
        for k in [3, 4] {
            men[0][k].kind = 3;
        }
        for k in [9, 10] {
            men[1][k].kind = 10;
        }
        let mut unpaired = 0;
        assert_eq!(marked_places(&def, &men[0], &att, &men[1], &mut unpaired), 1 << 10 | 1 << 9);
        assert_eq!(unpaired, 0);
        def.set_lineup([1, 2, 3, 0, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(marked_places(&def, &men[0], &att, &men[1], &mut unpaired), 1 << 9);
        assert_eq!(unpaired, 1);
        def.set_lineup([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(marked_places(&def, &men[0], &att, &men[1], &mut unpaired), 1 << 9, "the pair stays clear");
        assert_eq!(def.markers()[0], 4, "the record keeps the pair");
    }

    /// A plain fixture: both sides alike, one leg, the stance that changes
    /// nothing (index 4 sits at 100 %), the tier a league fixture stands
    /// at in the original's week (tier 2, class 0), and everything the
    /// pre-match walk lays: slot 5, added byte 5, staff on, no referee.
    fn fixture() -> Match {
        let side = Side {
            strengths: [100, 100, 100, 100, 100],
            strength: 100,
            stance: 4,
            tilt: 3,
            tier: 2,
            ..Side::default()
        };
        let mut m = Match { sides: [side, side], ends_at: 0, ..Match::default() };
        pre_match(std::slice::from_mut(&mut m), None, &mut Random::new(1));
        m
    }

    #[test]
    fn a_goalless_afternoon_ends_by_the_book() {
        let mut m = fixture();
        let mut r = Random::new(12345);
        play_matches(std::slice::from_mut(&mut m), false, None, None, None, &mut r);
        // the added time now sits behind the minutes' chance draws in the
        // stream, so it is checked in its band, not by pre-drawing it:
        // the plain fixture's byte 5 gives selector one, 88 up
        assert!((88..=90).contains(&m.ends_at), "{}", m.ends_at);
        assert_eq!(m.flags, MINUTE_UP | OVER);
        assert_eq!(m.goals, [0, 0]);
        assert_eq!(m.half_score, 0);
    }

    #[test]
    fn added_time_stays_in_its_band() {
        let mut m = fixture();
        for (sel, low, high) in [(0u8, 89, 91), (1, 88, 90), (2, 87, 90), (3, 86, 90)] {
            m.added_draw = sel << 2;
            let mut r = Random::new(7);
            for _ in 0..12 {
                let added = added_time(&m, &mut r);
                assert!(
                    (low - 90..=high - 90).contains(&(added as i32)),
                    "{sel}: {added}"
                );
            }
        }
    }

    #[test]
    fn the_walk_packs_the_half_and_draws_added_time_for_every_match() {
        let mut b = fixture();
        let mut a = fixture();
        a.goals = [3, 2];
        a.kind = MAY_EXTRA | TWO_LEGS;
        a.leg = [2, 3];
        b.added_draw = 2 << 2; // its band is the wider one, 87 up
        let mut ms = [b, a];
        let mut r = Random::new(99);
        play_matches(&mut ms, false, None, None, None, &mut r);
        assert!((87..=90).contains(&ms[0].ends_at), "{}", ms[0].ends_at);
        assert!((88..=90).contains(&ms[1].ends_at), "{}", ms[1].ends_at);
        assert_eq!(ms[1].half_score, 0x32);
        assert_eq!(ms[1].score10, [3, 2]); // the goals stood before the walk
        assert_eq!(ms[1].score90, [3, 2]);
    }

    #[test]
    fn a_level_single_leg_goes_the_whole_way() {
        let mut m = fixture();
        m.kind = MAY_EXTRA;
        m.goals = [2, 2];
        let mut r = Random::new(5);
        play_matches(std::slice::from_mut(&mut m), false, None, None, None, &mut r);
        assert_eq!(m.flags, MINUTE_UP | EXTRA | PENS);
        // the extra time's fresh added-time draw, behind the chances,
        // adds the plain fixture's selector one to 120
        assert!((118..=120).contains(&m.ends_at), "{}", m.ends_at);
    }

    #[test]
    fn a_decided_single_leg_never_goes_on() {
        let mut m = fixture();
        m.kind = MAY_EXTRA;
        m.goals = [2, 1];
        let mut r = Random::new(5);
        play_matches(std::slice::from_mut(&mut m), false, None, None, None, &mut r);
        assert_eq!(m.flags, MINUTE_UP | OVER);
    }

    #[test]
    fn the_legs_carry_over_a_level_night() {
        let mut m = fixture();
        m.kind = MAY_EXTRA | TWO_LEGS;
        // level on the legs' totals yet decided by the first leg's marks
        m.leg = [1, 1];
        m.goals = [0, 0];
        assert!(!level(&m));
        assert_eq!(lead(&m), 0);
        m.goals = [1, 1];
        assert!(level(&m));
        m.leg = [0, 0];
        assert!(!level(&m));
        m.goals = [0, 0];
        assert!(level(&m));
    }

    #[test]
    fn the_finished_match_keeps_its_minute_out() {
        let mut m = fixture();
        m.flags = FINISHED;
        m.goals = [3, 2];
        let mut clock = Clock::default();
        let mut r = Random::new(1);
        tick(std::slice::from_mut(&mut m), false, false, 10, &mut clock, None, None, &mut r);
        assert_eq!(m.score10, [0, 0]);
        // a half-2 mark is taken whatever the match's own state
        clock = Clock { half2: 1, minute: 90, ..Clock::default() };
        tick(std::slice::from_mut(&mut m), false, false, 90, &mut clock, None, None, &mut r);
        assert_eq!(m.score90, [3, 2]);
    }

    #[test]
    fn strengths_follow_the_stance_and_tilt() {
        let mut m = fixture();
        m.sides[0].strengths = [100, 200, 300, 400, 500];
        let clock = Clock::default();
        let mut r = Random::new(1);
        minute_play(&mut m, &clock, None, None, &mut r);
        assert_eq!(m.sides[0].rated, [100, 300, 300, 400, 500]);
        m.sides[0].stance = 0; // 110 %
        m.sides[0].tilt = 0; // all the way forward
        minute_play(&mut m, &clock, None, None, &mut r);
        assert_eq!(m.sides[0].rated, [110, 451, 330, 440, 418]);
    }

    #[test]
    fn the_bigger_crowd_leans_the_match_its_way() {
        // home fans ahead: below nought, at most three
        assert_eq!(crowd_lean(20000, 2000), -3);
        assert_eq!(crowd_lean(25477, 21018), -3);
        assert_eq!(crowd_lean(12000, 5000), -1);
        assert_eq!(crowd_lean(10000, 3000), -1);
        // a small crowd leans nowhere, an even one to the visitors
        assert_eq!(crowd_lean(2000, 1000), 0);
        assert_eq!(crowd_lean(0, 0), 0);
        assert_eq!(crowd_lean(10000, 10000), 1);
        assert_eq!(crowd_lean(1000, 20000), 3);
    }

    #[test]
    fn mood_and_form_work_the_attack_pair() {
        let mut m = fixture();
        m.sides[0].morale = 200;
        m.form = -20;
        let clock = Clock::default();
        let mut r = Random::new(1);
        minute_play(&mut m, &clock, None, None, &mut r);
        assert_eq!(m.sides[0].rated[3], 132); // (100 + 200/20) = 110, plus 20 % form
        assert_eq!(m.sides[0].rated[4], 120); // 100 plus the same 20 %
        assert_eq!(m.sides[1].rated[3], 100); // side two feels no negative form
        m.form = 20;
        minute_play(&mut m, &clock, None, None, &mut r);
        assert_eq!(m.sides[0].rated[3], 110); // and no positive form either
        assert_eq!(m.sides[1].rated[3], 120);
        // a mental of −3 cuts the attack pair back a further 3 %
        m.sides[1].mental = 4;
        minute_play(&mut m, &clock, None, None, &mut r);
        assert_eq!(m.sides[1].rated[3], 120 - 3);
        assert_eq!(m.sides[1].rated[4], 117); // its hold, form-lifted too
    }

    #[test]
    fn a_lost_half_sinks_the_mood() {
        let mut m = fixture();
        m.advantage = -50;
        let mut r = Random::new(1);
        minute_play(&mut m, &Clock { minute: 30, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].morale, 0);
        minute_play(&mut m, &Clock { minute: 100, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].morale, -15);
        m.flags = EXTRA;
        minute_play(&mut m, &Clock { minute: 100, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].morale, -15 - 8); // (−50 · 15) / 90
        // and the other side when it lies behind
        let mut m = fixture();
        m.advantage = 50;
        minute_play(&mut m, &Clock { minute: 100, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[1].morale, -15);
    }

    #[test]
    fn fatigue_accrues_until_the_half_runs_out() {
        let mut m = fixture();
        let mut r = Random::new(1);
        minute_play(&mut m, &Clock { minute: 45, ..Clock::default() }, None, None, &mut r);
        assert_eq!([m.sides[0].fatigue, m.sides[1].fatigue], [100, 100]);
        minute_play(&mut m, &Clock { minute: 46, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].fatigue, 100);
        minute_play(
            &mut m,
            &Clock { minute: 90, half2: 1, ..Clock::default() },
            None,
            None,
            &mut r,
        );
        assert_eq!(m.sides[0].fatigue, 200);
        minute_play(&mut m, &Clock { minute: 91, half2: 1, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].fatigue, 200);
        m.flags = EXTRA;
        minute_play(&mut m, &Clock { minute: 120, half2: 1, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].fatigue, 300);
    }

    #[test]
    fn the_press_window_lifts_attack_and_support() {
        let mut m = fixture();
        m.sides[0].style = PRESS_BIT;
        m.sides[0].press_to = 30;
        m.sides[0].press_from = 10;
        let mut r = Random::new(1);
        minute_play(&mut m, &Clock { minute: 20, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m.sides[0].rated[3], 120);
        assert_eq!(m.sides[0].rated[2], 120);
        assert_eq!(m.sides[0].pressed, 1);
        // past the window's end minute, no side presses
        let mut m2 = fixture();
        m2.sides[0].style = PRESS_BIT;
        m2.sides[0].press_to = 30;
        m2.sides[0].press_from = 10;
        minute_play(&mut m2, &Clock { minute: 40, ..Clock::default() }, None, None, &mut r);
        assert_eq!(m2.sides[0].rated[3], 100);
        assert_eq!(m2.sides[0].pressed, 0);
    }

    #[test]
    fn the_special_styles_trade_the_attacks() {
        let mut m = fixture();
        m.sides[0].style = 0x380;
        let mut r = Random::new(1);
        minute_play(&mut m, &Clock::default(), None, None, &mut r);
        assert_eq!(m.sides[0].rated[3], 80);
        assert_eq!(m.sides[1].rated[3], 85);
        let mut m = fixture();
        m.sides[1].style = 0x300;
        minute_play(&mut m, &Clock::default(), None, None, &mut r);
        assert_eq!(m.sides[0].rated[3], 120);
        assert_eq!(m.sides[1].rated[3], 115);
    }

    #[test]
    fn the_floors_hold() {
        let mut m = fixture();
        m.sides[0].strengths = [0, 1000, 0, 0, 0];
        m.sides[0].tilt = 0;
        let mut r = Random::new(1);
        minute_play(&mut m, &Clock::default(), None, None, &mut r);
        assert_eq!(m.sides[0].rated[3], 10);
        assert_eq!(m.sides[0].rated[4], 3);
    }

    #[test]
    fn the_chooser_rolls_its_step_and_both_sides() {
        let m = fixture();
        let mut took = false;
        for seed in 0u64..500 {
            let mut r = Random::new(seed);
            let step = r.below(6) as i32 * 5 + 7; // slot 5
            let first = r.below((56 * step) as u32); // tier 2, class 0
            let second = r.below((56 * step) as u32);
            let want = if first < 10 {
                1
            } else if second < 10 {
                2
            } else {
                0
            };
            assert_eq!(chance_chooser(&m, &mut Random::new(seed)), want, "seed {seed}");
            took |= want != 0;
        }
        assert!(took, "no seed under 500 let a side take the moment");
    }

    #[test]
    fn the_referees_lean_lifts_one_sides_national_step() {
        for lean in [0u32, 1, 2, 3, 5, 6] {
            let mut m = fixture();
            m.referee_lean = lean;
            for seed in 0u64..200 {
                let mut r = Random::new(seed);
                let step = r.below(0xb - 5) as i32 * 5 + 7; // slot 5
                let lift = |side: u32| if lean & 3 == side { 5 } else { 0 };
                let first = r.below((56 * (step + lift(1))) as u32);
                let want = if first < 9 {
                    1
                } else if r.below((56 * (step + lift(2))) as u32) < 9 {
                    2
                } else {
                    0
                };
                assert_eq!(national_chooser(&m, None, &mut Random::new(seed)), want, "lean {lean} seed {seed}");
            }
        }
    }

    #[test]
    fn the_referees_own_club_number_takes_ten_off_its_sides_national_step() {
        // the day-146 cup tie: the first side's number 0 is the referee's
        // byte 7, his lean on the first side; the step 17 goes to 7, then
        // 12 — the original's 708 below a tier of 59.
        let mut m = fixture();
        m.ids = [14, 0, 14, 84];
        m.kind = 0xe;
        m.chance_slot = 2;
        m.referee = 0;
        m.referee_lean = 1;
        let mult = tier_mult(&m.sides[0]).unwrap();
        for seed in 0u64..200 {
            let mut r = Random::new(seed);
            let step = r.below(0xb - 2) as i32 * 5 + 7;
            let want = if r.below((mult * ((step - 10).max(7) + 5)) as u32) < 9 {
                1
            } else if r.below((mult * step) as u32) < 9 {
                2
            } else {
                0
            };
            assert_eq!(national_chooser(&m, None, &mut Random::new(seed)), want, "seed {seed}");
        }
        // past the kind words under 63 nothing moves
        m.kind = 0x4000_0000;
        for seed in 0u64..200 {
            let mut r = Random::new(seed);
            let step = r.below(0xb - 2) as i32 * 5 + 7;
            let want = if r.below((mult * (step + 5)) as u32) < 9 {
                1
            } else if r.below((mult * step) as u32) < 9 {
                2
            } else {
                0
            };
            assert_eq!(national_chooser(&m, None, &mut Random::new(seed)), want, "seed {seed}");
        }
    }

    #[test]
    fn a_tier_past_four_rolls_nothing_for_its_side() {
        let mut m = fixture();
        m.sides[0].tier = 5;
        let seed = 3;
        let mut r = Random::new(seed);
        let step = r.below(6) as i32 * 5 + 7;
        let second = r.below((56 * step) as u32); // only side two still rolls
        let want = if second < 10 { 2 } else { 0 };
        assert_eq!(chance_chooser(&m, &mut Random::new(seed)), want);
    }

    #[test]
    fn the_frame_asks_the_chooser_then_both_sides() {
        let mut m = fixture(); // rated still zero: every share misses
        let mut expect = Random::new(771);
        let step = expect.below(6) as i32 * 5 + 7;
        expect.below((56 * step) as u32);
        expect.below((56 * step) as u32);
        expect.below(1000);
        expect.below(1000);
        let mut r = Random::new(771);
        chance_minute(&mut m, &Clock::default(), None, None, &mut r);
        assert_eq!(r, expect, "the chooser's three draws, then one roll each");
        assert_eq!(m.goals, [0, 0]);
        assert_eq!(m.sides[0].chances, 0);
    }

    #[test]
    fn a_chance_counts_without_scoring_until_the_events_land() {
        let mut m = fixture();
        m.sides[0].rated[3] = 92;
        m.sides[1].rated[3] = 92; // the four sum to 184, scaled onto 92
        let mut r = Random::new(7);
        for _ in 0..60 {
            chance_minute(&mut m, &Clock { minute: 30, ..Clock::default() }, None, None, &mut r);
        }
        assert_eq!(m.goals, [0, 0]); // FUN_00659d2b and siblings turn counts into goals
        assert!(0 < m.sides[0].chances + m.sides[1].chances);
    }

    #[test]
    fn the_ground_lifts_its_owner_an_eighth() {
        // Side one alone at a share of 92: at its own ground that reaches
        // 99.36, so rolls of 92..99 stay a miss without the ground and
        // open a chance — extra draws — with it.
        let mut found = None;
        for seed in 0u64..20_000 {
            let mut r = Random::new(seed);
            let step = r.below(6) as i32 * 5 + 7;
            r.below((56 * step) as u32);
            r.below((56 * step) as u32);
            let roll = r.below(1000);
            r.below(1000); // side two, whose zero share always misses
            if 92 <= roll && roll < 100 {
                found = Some((seed, r));
                break;
            }
        }
        let (seed, expect) = found.expect("no seed under 20000 rolls the home gap");
        let base = Match {
            ids: [3, 5, 8, 9],
            home_nation: 255,
            home_id: 999,
            ..fixture()
        };
        let mut plain = base;
        plain.sides[0].rated[3] = 92;
        let mut host = base;
        host.ids = [7, 200, 8, 9];
        host.home_nation = 7;
        host.sides[0].rated[3] = 92;
        let mut rp = Random::new(seed);
        chance_minute(&mut plain, &Clock::default(), None, None, &mut rp);
        assert_eq!(rp, expect, "without the ground the frame is five draws");
        let mut rh = Random::new(seed);
        chance_minute(&mut host, &Clock::default(), None, None, &mut rh);
        assert_ne!(rh, expect, "the host's roll opened a chance");
    }

    #[test]
    fn a_strong_shot_beats_a_weak_hold() {
        let mut m = fixture();
        m.sides[0].rated[4] = 100;
        m.sides[0].shot_pwr = 100;
        m.sides[1].rated[1] = 1; // below(1) holds nothing
        for seed in 0..50 {
            let mut r = Random::new(seed);
            let struck = r.below(85); // odds 85 at level attitudes
            if 0 < struck {
                assert_eq!(shot_quality(&m, 0, &mut Random::new(seed)), 1, "seed {seed}");
                return;
            }
        }
    }

    #[test]
    fn a_blown_shot_falls_to_the_margins() {
        let mut m = fixture();
        m.sides[0].rated[4] = 0; // nothing behind the shot
        m.sides[1].rated[1] = 100; // a full hold, and a far-off attacker
        for seed in 0..30 {
            let mut r = Random::new(seed);
            r.below(100); // the hold never sits under zero
            let a = r.below(100);
            let want = if a < 36 {
                2
            } else {
                let b = r.below(100);
                if b < 38 {
                    3
                } else {
                    4
                }
            };
            assert_eq!(shot_quality(&m, 0, &mut Random::new(seed)), want, "seed {seed}");
        }
    }

    #[test]
    fn the_coach_sleeps_through_a_narrow_early_lead() {
        let mut m = fixture();
        m.goals = [2, 1];
        let mut r = Random::new(11);
        substitutions(&mut m, &Clock { minute: 45, ..Clock::default() }, false, None, None, &mut r);
        assert_eq!(r, Random::new(11), "one goal up before the 50th minute asks nothing");
    }

    /// Two goals apart the minute asks with one roll in three; a side
    /// with substitutions left asks its coach through the club, which a
    /// walk without records has not; a side whose substitutions are
    /// spent takes the lead itself — four down, all out.
    #[test]
    fn the_coach_asks_once_and_a_spent_side_goes_all_out() {
        let mut m = fixture();
        m.goals = [0, 4];
        m.sides[0].talk_max = 2;
        m.sides[0].assistant = 1;
        m.sides[1].talk_max = 0;
        (m.sides[1].tilt, m.sides[1].stance) = (3, 3);
        let seed = (0..).find(|&s| Random::new(s).below(3) == 0).unwrap();
        let mut expect = Random::new(seed);
        expect.below(3);
        let mut r = Random::new(seed);
        substitutions(&mut m, &Clock::default(), false, None, None, &mut r);
        assert_eq!(r, expect, "one roll in three, the coach unasked without the club");
        assert_eq!(m.sides[0].talks, 0);
        assert_eq!((m.sides[1].tilt, m.sides[1].stance), (3, 3), "the second side leads by four");
        m.goals = [4, 0];
        substitutions(&mut m, &Clock::default(), false, None, None, &mut Random::new(seed));
        assert_eq!((m.sides[1].tilt, m.sides[1].stance), (2, 0), "four down, all out");
    }

    /// The engine pump's minutes stand open to the coach's one roll in
    /// three even at a goalless early score — the pump reads the
    /// display clock the engine thread ran ahead of ([`pump_minute`])
    /// — and ask nothing else of the generator: no duel, formation
    /// throw or grade of the walk's minute body. Without a record no
    /// coach is reached, so the pumped ninety minutes are ninety-one
    /// throws of three: forty-five before the half, one for the second
    /// half's added time, forty-five after it.
    #[test]
    fn the_pumped_minutes_ask_the_coach_alone() {
        let mut row = [Match { nat_bits: 1, ..fixture() }];
        let mut expect = Random::new(11);
        for _ in 0..45 {
            expect.below(3);
        }
        expect.below(3);
        for _ in 0..45 {
            expect.below(3);
        }
        let mut r = Random::new(11);
        let walk = walk_engine_minutes(&mut row, None, None, &mut r);
        assert_eq!(r, expect, "one roll in three a pumped minute, the added time's own, no walk throw");
        assert_eq!(walk.minute, 90, "the pump plays its ninety minutes out");
    }

    /// On a kept save, a computer coach three goals up at the half sets
    /// his side's tilt, stance and tier to 4, 5 and 3, and his talk by how
    /// safe his job is: a safe one (under three) sinks the side's mood by
    /// twenty and lifts the club's by three, an unsafe one lifts the
    /// side's by ten. Three goals down he plays 5, 2 and 1, and his talk
    /// (a fiftieth for a side two up, the tier for one booked past four)
    /// leaves the side and the club as they stood.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_computer_coach_changes_tactics_and_talks_at_the_half() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut seen = [false; 2];
        let clubs = (1..100u16).flat_map(|c| (0..20u16).map(move |n| (c, n)));
        for (country, number) in clubs {
            let Some(t) = records.team(country, number) else { continue };
            if u16::from(t.country()) != country || t.humans()[0] != 0 {
                continue;
            }
            let staff = t.staff();
            let boss = if staff[0] != 0 { staff[0] } else { staff[1] };
            if !(1..PERSON_IDS).contains(&boss) {
                continue;
            }
            let safe = records.persons[usize::from(boss)].job() < 3;
            let mood = i32::from(t.mood());
            for (goals, tactics) in [([3, 0], (4, 5, 3)), ([0, 3], (5, 2, 1))] {
                let mut m = fixture();
                m.ids = [country, number, 0, 0];
                m.goals = goals;
                m.sides[0].morale = 100;
                computer_break(&mut m, 0, &mut records);
                let s = m.sides[0];
                assert_eq!((s.tilt, s.stance, s.tier), tactics, "{country}/{number} at {goals:?}");
                let now = i32::from(records.team(country, number).unwrap().mood());
                let (morale, lift) = match (goals[0] > 0, safe) {
                    (true, true) => (80, (mood + 3).min(200) - mood),
                    (true, false) => (110, 0),
                    (false, _) => (100, 0),
                };
                assert_eq!((s.morale, now - mood), (morale, lift), "{country}/{number} at {goals:?}, safe {safe}");
                records.team_mut(country, number).unwrap().set_mood(mood as u8);
            }
            seen[usize::from(safe)] = true;
            if seen == [true; 2] {
                break;
            }
        }
        assert!(seen.iter().any(|&s| s), "no computer club with a coach in the save");
    }

    /// A marked minute whose extra a side is granted (`FUN_0040bc96`, an
    /// unmarked side ahead from the 50th minute on a throw of fifty)
    /// settles there (`FUN_0040be05` behind its clear bit): no chooser
    /// and no keeper's roll follow; refused, the minute goes on to them.
    /// A sending-off in a marked match marks the man's place (+0xb6), in
    /// any other none.
    #[test]
    fn a_granted_extra_settles_the_marked_minute() {
        let clock = Clock { minute: 88, ..Clock::default() };
        let m = Match { goals: [1, 0], ..Match::default() };
        let granted = (0..).find(|&s| Random::new(s).below(0x32) == 0).unwrap();
        crate::random::record(true);
        assert!(set_pieces(&mut m.clone(), &clock, None, None, &mut Random::new(granted)));
        assert_eq!(crate::random::recorded().len(), 1, "the granted ask's throw alone");
        let refused = (0..).find(|&s| { let mut r = Random::new(s); r.below(0x32) != 0 && r.below(0x32) != 0 }).unwrap();
        crate::random::record(true);
        assert!(!set_pieces(&mut m.clone(), &clock, None, None, &mut Random::new(refused)));
        assert!(crate::random::recorded().len() > 2, "the chooser and the keepers' rolls throw on");
        crate::random::record(false);
        let eleven = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let mut marked = Match { nat_bits: 1, ..Match::default() };
        mark_place_off(&mut marked, 1, &eleven, 6);
        assert_eq!(marked.sides[1].hurt_places, 1 << 5);
        let mut plain = Match::default();
        mark_place_off(&mut plain, 1, &eleven, 6);
        assert_eq!(plain.sides[1].hurt_places, 0);
    }

    /// A marked match's keeper sent off (`FUN_0065b2bf` with +0x474 set)
    /// hands his place to the last man standing from the tenth place
    /// down, whose own place is marked and, once the minute's marks pass
    /// on, empties: the record keeps the keeper's name in it, so no bench
    /// keeper comes on for an empty goal (as on save A's day 76, 14/8's
    /// 1231 sent off and 1257 in goal).
    #[test]
    fn a_marked_matchs_keeper_sent_off_has_a_stand_in() {
        let eleven = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0];
        let mut m = Match { nat_bits: 1, ..Match::default() };
        mark_place_off(&mut m, 0, &eleven, 1);
        assert_eq!((m.sides[0].hurt_places, m.sides[0].stand_in), (1 << 9, 9));
        let mut records = Records::blank();
        records.team_mut(0, 0).unwrap().set_lineup(eleven);
        stand_in(&mut m, 0, &mut records);
        assert_eq!(records.team(0, 0).unwrap().lineup(), [10, 2, 3, 4, 5, 6, 7, 8, 9, 1, 0]);
        assert_eq!(m.sides[0].stand_in, 0, "once");
        let mut plain = Match::default();
        mark_place_off(&mut plain, 0, &eleven, 1);
        assert_eq!((plain.sides[0].hurt_places, plain.sides[0].stand_in), (0, 0));
    }

    /// A league game sets a scoring side's run to the minutes after its
    /// last goal and adds the ninety to a goalless side's, on both runs
    /// (`FUN_006f8f44`); a cup tie runs only the away side's part, without
    /// the minute its goal fell.
    #[test]
    fn a_match_sets_the_runs_without_a_goal() {
        let mut records = Records::blank();
        for number in 0..2 {
            let team = records.team_mut(0, number).unwrap();
            team.set_since_scored(180);
            team.set_since_conceded(45);
        }
        let mut league = Match { ids: [0, 0, 0, 1], goals: [2, 0], ..Match::default() };
        league.goal_log[..2].copy_from_slice(&[(30, 1), (76, 1)]);
        post_match_droughts(&league, &mut records);
        let runs = |records: &Records, number| {
            let team = records.team(0, number).unwrap();
            (team.since_scored(), team.since_conceded())
        };
        assert_eq!((runs(&records, 0), runs(&records, 1)), ((14, 135), (270, 14)));
        let cup = Match { ids: [0, 0, 0, 1], goals: [0, 1], kind: CUP_KIND, goal_log: league.goal_log, ..Match::default() };
        post_match_droughts(&cup, &mut records);
        assert_eq!((runs(&records, 0), runs(&records, 1)), ((14, 90), (90, 14)));
    }

    /// A marked match wears its men (`FUN_00658b30`): from the minute his
    /// condition and ten more lie behind his coming on, a man of the
    /// formation loses (200 less his condition) / 10 of his part each
    /// minute, never below nought; a man on the bench keeps his.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_marked_match_wears_its_men_past_their_condition() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = Match { ids: [14, 84, 14, 84], ..Match::default() };
        let eleven = pitch_eleven(&m, 0, &records);
        assert_eq!(eleven.iter().filter(|&&id| id != 0).count(), 11);
        let bench = records.team(14, 84).unwrap().bench()[0];
        let side = &mut m.sides[0];
        side.entries[..3].copy_from_slice(&[eleven[0], eleven[1], bench]);
        side.parts[..3].copy_from_slice(&[5740, 10, 5740]);
        side.conditions[..3].copy_from_slice(&[24, 50, 0]);
        side.came_at[1] = 20;
        let at = |minute| Clock { minute, ..Clock::default() };
        wear(&mut m, 0, &at(34), &records);
        assert_eq!(m.sides[0].parts[..3], [5740, 10, 5740]);
        wear(&mut m, 0, &at(35), &records);
        assert_eq!(m.sides[0].parts[..3], [5723, 10, 5740]);
        wear(&mut m, 0, &at(81), &records);
        assert_eq!(m.sides[0].parts[..3], [5706, 0, 5740]);
    }

    /// The coach's swaps weigh each man on his live +0x28: a forward a
    /// formation stood anew moved onto another spot still counts as a
    /// forward, the man moved onto his spot does not, and a man who came
    /// on plays the kind he came on for.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_coach_weighs_his_men_by_the_kinds_they_kicked_off_on() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = Match { ids: [14, 84, 14, 84], ..Match::default() };
        let (eleven, bench) = swap_lists(&m, 0, &records);
        let kinds = eleven_kinds(&m, 0, &records, &data);
        m.sides[0].started = eleven;
        m.sides[0].started_kinds = kinds;
        let forwards: Vec<u16> = (1..11).filter(|&at| (9..=10).contains(&kinds[at])).map(|at| eleven[at]).collect();
        let forward = (1..11).find(|&at| (9..=10).contains(&kinds[at])).unwrap();
        let other = (1..11).find(|&at| !(9..=10).contains(&kinds[at])).unwrap();
        let mut moved = eleven;
        moved.swap(forward, other);
        records.team_mut(14, 84).unwrap().set_lineup(moved);
        let live = live_kinds(&m, 0, &moved, &records, &data);
        assert_eq!((live[other], live[forward]), (kinds[forward], kinds[other]));
        let out = weakest_on_pitch(&m, 0, &moved, |k| (9..=10).contains(&k), &records, &data).unwrap();
        assert!(forwards.contains(&moved[out]), "{} is no forward of the kick-off", moved[out]);
        let on = bench.into_iter().find(|&id| id != 0).unwrap();
        moved[forward] = on;
        mark_on(&mut m.sides[0], on, 60, 8);
        assert_eq!(live_kinds(&m, 0, &moved, &records, &data)[forward], 8);
    }

    /// On a kept save, a computer coach a goal up after the hour, his side
    /// behind on rated strength, throws under thirty and brings the
    /// bench's best defender on for the eleven's weakest forward: the
    /// eleven, stood anew after (`FUN_0042ef3b`), takes him and lets the
    /// forward go, his bench place empties, the side counts the
    /// substitution and he cannot go off again.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_coach_ahead_brings_a_defender_on_for_a_forward() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let seed = (0u64..)
            .find(|&s| {
                let mut r = Random::new(s);
                r.below(3) == 0 && r.below(100) < 30
            })
            .unwrap();
        let clock = Clock { minute: 60, half2: 1, ..Clock::default() };
        let mut tried = 0;
        let clubs = (1..100u16).flat_map(|c| (0..20u16).map(move |n| (c, n)));
        for (country, number) in clubs {
            let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
            let Some(t) = records.team(country, number) else { continue };
            if u16::from(t.country()) != country || t.humans()[0] != 0 || t.players().len() < SWAP_SQUAD {
                continue;
            }
            let mut m = fixture();
            m.ids = [country, number, country, number];
            m.goals = [1, 0];
            m.sides[1].rated = [500; 5];
            for side in m.sides.iter_mut() {
                (side.talk_max, side.assistant, side.talks) = (3, 1, 0);
            }
            let kind = crate::private_news::trainer_kind(&records, (country, number));
            let Some(swap) = ahead_swap(&m, 0, 0, 1, 0, 60, &records, &data).filter(|_| (2..=15).contains(&kind)) else { continue };
            tried += 1;
            let (eleven, bench) = (t.lineup(), t.bench());
            substitutions(&mut m, &clock, false, Some(&mut records), Some(&data), &mut Random::new(seed));
            let after = records.team(country, number).unwrap();
            let on = bench[swap.bench];
            assert_eq!(m.sides[0].talks, 1);
            assert!(after.lineup().contains(&on) && !after.lineup().contains(&eleven[swap.out]));
            assert_eq!(after.bench()[swap.bench], 0);
            assert!((2..=5).contains(&records.player(on).unwrap().positions()[0]));
            assert!(eleven.iter().all(|&id| id != on));
            assert!(m.sides[0].came_on.contains(&on));
            break;
        }
        assert!(tried > 0, "no computer club could swap");
    }

    #[test]
    fn the_talk_follows_the_rated_sums() {
        let mut m = fixture();
        m.sides[0].rated[0] = 50; // the first side ahead on rated sums
        assert_eq!(trailing(&m), 1);
        m.sides[1].rated[1] = 51; // now the sums carry the first side back
        assert_eq!(trailing(&m), 0);
    }

    #[test]
    fn the_pre_match_walk_lays_the_plain_fixture() {
        let mut row = [Match::default(), Match::default()];
        pre_match(&mut row, None, &mut Random::new(1));
        for (index, m) in row.iter().enumerate() {
            assert_eq!(m.index, index as u16); // +0x468, the place in the row
            assert_eq!(m.nat_bits, 0); // +0x474: no national side stands in
            assert_eq!([m.sides[0].assistant, m.sides[1].assistant], [1, 1]);
            assert_eq!(m.chance_slot, 5);
            assert_eq!(m.added_draw, 5); // selector one for `added_time`
            assert_eq!(m.referee, -1); // 0xffff: no referee was drawn
        }
    }

    /// On A the human's own club (Union, 14/84) stands first in the
    /// humans' list with his number 1 behind it: a fixture it plays at
    /// home is marked 1 | 4 | 0x100, away 2 | 8 | 0x1000, and it takes the
    /// referee's added-time byte and chance slot; the other clubs'
    /// fixture stays plain.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_marks_the_humans_own_match() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (country, number) = statistics::human_clubs(&records)[0];
        let (c, n) = (u16::from(country), number as u16);
        let mut row = [Match::default(), Match::default(), Match::default()];
        row[0].ids = [c, n, c, 2];
        row[1].ids = [c, 2, c, n];
        row[2].ids = [c, 2, c, 3];
        pre_match(&mut row, Some(&mut records), &mut Random::new(1));
        assert_eq!(row.map(|m| m.nat_bits), [0x105, 0x100a, 0]);
        for m in &row[..2] {
            assert_ne!((m.added_draw, m.chance_slot, m.referee), (5, 5, -1), "a referee's bytes");
        }
        assert_eq!((row[2].added_draw, row[2].chance_slot, row[2].referee), (5, 5, -1));
    }

    /// On A the walk's sixth loop on the human's two marked matches: the
    /// home report's station first (a throw of three, Germany's slot
    /// times eight), the men, the perimeter boards of a followed country
    /// whose club let none (fourteen throws of forty, the rows closed at
    /// 999), then the added time; the second marked match carries tie
    /// number one in +0x474's bits 4 to 7. The human side goes in with
    /// his difficulty's low bits, the computer side with two; a computer
    /// side of six men forfeits three to nought.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_readies_the_humans_marked_match() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (country, number) = statistics::human_clubs(&records)[0];
        let (c, n) = (u16::from(country), number as u16);
        let mut row = [Match::default(), Match::default(), Match::default()];
        row[0].ids = [c, n, c, 2];
        row[1].ids = [c, 2, c, 3];
        row[2].ids = [c, 4, c, n];
        for m in &mut row {
            (m.home_nation, m.home_id) = (m.ids[0] as u8, m.ids[1]);
        }
        pre_match(&mut row, Some(&mut records), &mut Random::new(1));
        line_up_row(&row, &mut records, &data);
        kick_off_row(&mut row, &mut records, &data, &mut Random::new(2));
        // the computer side of the second marked match stands six men
        let mut six = records.team(c, 4).unwrap().lineup();
        six[6..].fill(0);
        records.team_mut(c, 4).unwrap().set_lineup(six);
        crate::random::record(true);
        let posted = ready_row(&mut row, &mut records, &data, &mut Random::new(3));
        let drawn = crate::random::recorded();
        crate::random::record(false);
        assert!(posted.is_empty(), "no bench complains before the eleventh matchday");
        let ranges: Vec<u32> = drawn.iter().map(|d| d.range).collect();
        assert_eq!(ranges[0], 3, "the station before the men");
        let from = &ranges[..];
        let men = from[1..].iter().take_while(|&&r| r == 100).count();
        assert!(men > 22, "{men}");
        assert_eq!(&from[1 + men..1 + men + 14], &[40; 14], "the boards");
        assert!((3..=5).contains(&from[1 + men + 14]), "the added time");
        let slot = i16::from(records.countries.slot(usize::from(c)));
        let station = row[0].stations.unwrap();
        assert_eq!((station[0] >> 3, station[1]), (slot as u8, 99));
        assert_eq!(row[1].stations, None);
        assert_eq!([row[0].nat_bits & 0xf0, row[2].nat_bits & 0xf0], [0, 0x10]);
        for m in [&row[0], &row[2]] {
            assert_eq!((m.boards[7], m.boards[15]), (999, 999));
            assert!(m.boards[..7].iter().chain(&m.boards[8..14]).all(|b| (slot * 40 + 1..=slot * 40 + 40).contains(b)));
        }
        assert_eq!(row[1].boards, [0; 16]);
        let manager = &records.managers[usize::from(records.team(c, n).unwrap().humans()[0]) - 1];
        assert_eq!(row[0].sides[0].attitude, (manager.difficulty() & 0x7f) as i16);
        assert_eq!(row[0].sides[1].attitude, 2);
        assert_eq!([row[1].sides[0].attitude, row[1].sides[1].attitude], [0, 0], "a plain fixture's");
        assert_eq!((row[2].flags & 7, row[2].goals), (FINISHED | SHORT_HOME, [0, 3]));
        assert_eq!(row[0].flags & FINISHED, 0);
    }

    /// A club a human incited from the black cash box plays its next
    /// match at 120 whatever its kick-off left it, its foe as before, and
    /// the human's bit is spent; the walk draws nothing more for it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn an_incited_club_starts_its_match_at_120() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let save = Save::read(&game.join("saves/A.an3")).unwrap();
        let human = usize::try_from(Records::from_save(save.clone()).unwrap().globals.order()[0] - 1).unwrap();
        let ready = |incite: bool| {
            let mut records = Records::from_save(save.clone()).unwrap();
            if incite {
                let m = &mut records.managers[human];
                m.set_illegal_closed(m.illegal_closed() | crate::illegal::INCITED | crate::illegal::INCITED_DONE);
                m.set_incited([14, 3]);
            }
            let mut m = Match::default();
            m.ids = [14, 2, 14, 3];
            (m.home_nation, m.home_id) = (14, 2);
            let mut row = [m];
            pre_match(&mut row, Some(&mut records), &mut Random::new(1));
            line_up_row(&row, &mut records, &data);
            let mut random = Random::new(3);
            kick_off_row(&mut row, &mut records, &data, &mut random);
            ready_row(&mut row, &mut records, &data, &mut random);
            (row[0].sides.map(|s| s.strength), records.managers[human].illegal_closed(), random)
        };
        let (plain, _, drawn) = ready(false);
        let (incited, flags, after) = ready(true);
        assert_eq!(incited, [plain[0], 120]);
        assert_ne!(plain[1], 120);
        assert_eq!(flags & crate::illegal::INCITED_DONE, 0);
        assert_ne!(flags & crate::illegal::INCITED, 0, "the box stays closed for the season");
        assert_eq!(after, drawn);
    }

    #[test]
    fn the_pre_match_walk_draws_nothing() {
        // the league day's stream of draws starts at its first minute
        let mut row = [Match::default(), Match::default()];
        let mut r = Random::new(9);
        pre_match(&mut row, None, &mut r);
        assert_eq!(r, Random::new(9));
    }

    /// The walk's sixth loop throws once for each man both sides list,
    /// eleven and bench, and then the first half's added time: a plain
    /// fixture's half ends between the 43rd and the 45th minute. Its
    /// fifth gives a computer club the co-trainer's tactics, three throws,
    /// and lays them over the side with its three talks.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_enters_the_men_and_ends_the_first_half() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = Match::default();
        m.ids = [14, 2, 14, 3];
        (m.home_nation, m.home_id) = (14, 2);
        let mut row = [m];
        pre_match(&mut row, Some(&mut records), &mut Random::new(1));
        line_up_row(&row, &mut records, &data);
        let listed: usize = [2, 3]
            .iter()
            .map(|&n| {
                let t = records.team(14, n).unwrap();
                t.lineup().into_iter().chain(t.bench()).filter(|&id| id != 0 && records.player(id).is_some()).count()
            })
            .sum();
        assert!(listed > 22, "both sides list a bench");
        let mut random = Random::new(3);
        kick_off_row(&mut row, &mut records, &data, &mut random);
        for (side, n) in row[0].sides.iter().zip([2, 3]) {
            let t = records.team(14, n).unwrap();
            assert_eq!((side.style, side.stance, side.tier, side.talk_max), (0, t.effort(), t.hardness(), 3));
            assert_eq!(side.tilt, t.style());
        }
        let before = random.clone();
        ready_row(&mut row, &mut records, &data, &mut random);
        let mut step = before;
        for _ in 0..=listed {
            step.below(2);
        }
        assert_eq!(step, random, "a throw a listed man and the added time");
        assert!((43..=45).contains(&row[0].ends_at), "{}", row[0].ends_at);
        assert_eq!(row[0].sides[0].entries[0], records.team(14, 2).unwrap().lineup()[0]);
    }

    #[test]
    fn a_quiet_day_leaves_the_national_tie_to_its_sums() {
        // a tie carrying a national side is bulk-simulated at pre-match;
        // an unwatched day's minute walk passes it by
        let mut tie = fixture();
        tie.nat_bits = 3;
        let plain = fixture();
        let mut ms = [tie, plain];
        let mut r = Random::new(3);
        play_matches(&mut ms, false, None, None, None, &mut r);
        assert_eq!(ms[0].sides[0].fatigue, 0);
        assert!(ms[1].sides[0].fatigue > 0);
    }

    #[test]
    fn a_watched_day_runs_the_national_tie_by_the_minute() {
        let mut tie = fixture();
        tie.nat_bits = 1;
        let mut r = Random::new(3);
        play_matches(std::slice::from_mut(&mut tie), true, None, None, None, &mut r);
        assert!(tie.sides[0].fatigue > 0);
    }

    /// A man of the eleven as the record keeps him, with only what the
    /// taker's rating reads: strength (1 to 12), main position, the good
    /// and bad words, and his mood — the rest naught, which stands for
    /// fit and fresh, form then half his mood.
    fn squad_player(id: u16, strength: u8, position: u8, good: u16, bad: u16, mood: i8) -> Player {
        let mut p = Player::new(&vec![0; Player::SIZE]).unwrap();
        p.set_id(id);
        p.set_strength(strength);
        p.set_positions([position, 0, 0]);
        p.set_good(good);
        p.set_bad(bad);
        p.set_mood(mood);
        p
    }

    /// The eleven as the shootout sees them: the keeper's place first, the
    /// ten after him, the field men carrying `bad`; the kicks weigh their
    /// strengths.
    fn rated_eleven(base: u16, keeper: u8, field: u8, bad: u16) -> Vec<Player> {
        let mut men = vec![squad_player(base, keeper, world::GOALKEEPER, 0, 0, 10)];
        men.extend((1..11u16).map(|i| squad_player(base + i, field, 4, 0, bad, 10)));
        men
    }

    #[test]
    fn the_big_chance_takes_its_man_from_the_eleven() {
        // strength ten times over plus the form today (mood 10 stands at
        // form 5): 75 over 55, the keeper's 105 halved to 52
        let strong = squad_player(1, 7, 4, 0, 0, 10);
        let small = squad_player(2, 5, 6, 0, 0, 10);
        let keeper = squad_player(3, 10, world::GOALKEEPER, 0, 0, 10);
        assert_eq!(ai_big_taker(&[&strong, &small, &keeper]), Some(1));
        // the good word's bit 0x10 lifts a lesser man over all of them
        let willing = squad_player(4, 4, 7, BIG_WORD, 0, 10);
        assert_eq!(ai_big_taker(&[&strong, &small, &keeper, &willing]), Some(4));
        // a marked weakness leaves the strong man his doubled strength
        let shaky = squad_player(5, 9, 8, 0, 0x20, 10);
        assert_eq!(ai_big_taker(&[&shaky, &small]), Some(2));
        // nobody above nought rated means no taker at all
        let spent = squad_player(6, 0, 4, 0, 0, -100);
        let keeper2 = squad_player(7, 0, world::GOALKEEPER, 0, 0, -100);
        assert_eq!(ai_big_taker(&[&spent, &keeper2]), None);
    }

    #[test]
    fn the_set_piece_takes_its_free_kick_man() {
        let keeper = squad_player(1, 10, world::GOALKEEPER, 0, 0, 10);
        let field = squad_player(2, 1, 4, 0, 0, 10);
        assert_eq!(ai_set_taker(&[&keeper, &field]), Some(2));
        // with nothing else standing, the keeper takes it after all
        assert_eq!(ai_set_taker(std::slice::from_ref(&&keeper)), Some(1));
        // free kicks lift the weaker man, and no weakness is marked down
        let kicker = squad_player(3, 5, 8, FREE_KICKS, 0, 10);
        let shaky = squad_player(4, 9, 6, 0, 0x20, 10);
        assert_eq!(ai_set_taker(&[&kicker, &shaky]), Some(3));
        assert_eq!(ai_set_taker(&[&shaky, &field]), Some(4));
    }

    #[test]
    fn the_big_chance_lies_to_the_second_side_more() {
        // the first side converts below 0x50, the second only below 0x46:
        // a seed whose first hundred-wide draw sits between the two
        let seed = (1u64..)
            .find(|&s| {
                let d = Random::new(s).below(100);
                0x46 <= d && d < 0x50
            })
            .unwrap();
        let mut m = fixture();
        let mut r = Random::new(seed);
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(3), keeper, &mut r);
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [1, 1]);
        let mut m = fixture();
        let mut r = Random::new(seed);
        let keeper = foe_keeper(&m, 1, None);
        big_chance(&mut m, 1, Some(3), keeper, &mut r);
        assert_eq!([m.goals[1], m.sides[1].chances.into()], [0, 1]);
        // a chance whose taker is missing comes to nothing — and draws
        // nothing, so the day's stream is untouched
        let mut m = fixture();
        let mut r = Random::new(seed);
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, None, keeper, &mut r);
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [0, 0]);
        assert_eq!(r, Random::new(seed));
    }

    #[test]
    fn the_set_piece_scores_only_on_a_perfect_shot() {
        let mut m = fixture();
        set_piece(&mut m, 1, 1, Some(4));
        assert_eq!([m.goals[1], m.sides[1].chances.into()], [1, 1]);
        assert_eq!(m.sides[1].chance_book[0], 4, "the taker takes the chance in his byte too");
        let mut m = fixture();
        set_piece(&mut m, 0, 2, Some(4));
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [0, 1]);
        assert_eq!(m.sides[0].chance_book[0], 4, "a wide set piece still books the chance");
        let mut m = fixture();
        set_piece(&mut m, 0, 1, None);
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [0, 0]);
        assert_eq!(m.sides[0].chance_book, [0; LEDGER_SLOTS], "no taker, no chance");
    }

    #[test]
    fn a_goal_bends_the_mood_by_the_sides_apart() {
        let mut m = fixture();
        m.sides[0].nerve = 30;
        m.sides[1].nerve = 12;
        score(&mut m, 0);
        assert_eq!([m.goals[0], m.sides[0].morale], [1, 3]);
        score(&mut m, 1);
        assert_eq!([m.goals[1], m.sides[1].morale], [1, -3]);
    }

    #[test]
    fn the_pressure_of_the_minutes_bands_the_wear() {
        // fatigue is the minutes' percentages summed: an even hundred a
        // minute over ninety stands at 9000, two bands past the calm
        // ninety; easy walking stays at the smallest multiplier of eight
        // and pressing a hundred and ten a minute reaches the greatest 12
        assert_eq!(WEAR_MULT[wear_band(8100, false)], 8);
        assert_eq!(WEAR_MULT[wear_band(9000, false)], 10);
        assert_eq!(WEAR_MULT[wear_band(9900, false)], 12);
        // extra time divides its fuller fatigue by a hundred and twenty:
        // a hundred and five a minute stands three bands up at 11
        assert_eq!(WEAR_MULT[wear_band(12600, true)], 11);
    }

    #[test]
    fn the_minutes_lift_the_man_and_drain_his_freshness() {
        // the man stands the whole ninety: the fourth band, its row scaled
        // by ten through the multiplier ten lifts his condition a hundred
        // and sinks the freshness by 225, 630 and 315 — the first value
        // only down to nought, where `FUN_006fc330` holds it
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        p.set_freshness([5000, 0, 0]);
        wear_man(&mut p, 90, 10);
        assert_eq!(p.condition(), 100);
        assert_eq!(p.freshness(), [4775, -630, -315]);
        // a hundred and twenty minutes past a hundred take the last row
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        p.set_freshness([5000, 0, 0]);
        wear_man(&mut p, 120, 10);
        assert_eq!(p.condition(), 120);
        assert_eq!(p.freshness(), [4660, -810, -405]);
        // an hour stands in the band below; the division truncates toward
        // nought, as the twenty minutes' −25 · 11 / 10 shows at −27
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        wear_man(&mut p, 70, 8);
        assert_eq!(p.condition(), 56);
        assert_eq!(p.freshness(), [0, -360, -180]);
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        wear_man(&mut p, 20, 11);
        assert_eq!(p.condition(), 11);
        assert_eq!(p.freshness(), [0, -66, -27]);
    }

    #[test]
    fn a_friendly_wears_by_its_own_rows() {
        // as the original's dumps of Probe1's pre-season tournaments have
        // it: ninety minutes at the normal effort's hundred a minute, the
        // multiplier ten, lift a man fifty and drain 125, 315 and 153
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        p.set_condition(5850);
        p.set_freshness([5807, -985, -468]);
        wear_by_rows(&mut p, 90, WEAR_MULT[wear_band(90 * 100, false)], &FRIENDLY_WEAR_ROWS);
        assert_eq!(p.condition(), 5900);
        assert_eq!(p.freshness(), [5682, -1300, -621]);
        // extra time at the harder effort's 105 stands in the band of
        // eleven; the keeper's halved five takes 30, 80, 335 and 157
        assert_eq!(WEAR_MULT[wear_band(120 * 105, true)], 11);
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        p.set_freshness([6335, 0, 0]);
        wear_by_rows(&mut p, 120, 10 / 2, &FRIENDLY_WEAR_ROWS);
        assert_eq!(p.condition(), 30);
        assert_eq!(p.freshness(), [6255, -335, -157]);
    }

    #[test]
    fn a_competition_match_wears_who_stood_and_steps_down_who_sat() {
        // as the original's dumps of Probe1's supercup final have it (the
        // visitors 14/85 the day after): ninety minutes at the harder
        // effort's 105 a minute stand in the band of eleven, lifting a man
        // 110 and draining 247, 693 and 346 by the competition rows
        assert_eq!(WEAR_MULT[wear_band(90 * 105, false)], 11);
        let mut p = squad_player(3289, 7, 4, 0, 0, 10);
        p.set_condition(5747);
        p.set_freshness([5762, 0, 0]);
        wear_by_rows(&mut p, 90, 11, &WEAR_ROWS);
        assert_eq!(p.condition(), 5857);
        assert_eq!(p.freshness(), [5515, -693, -346]);
        // the keeper's halved five: 50, 112, 315 and 157
        let mut p = squad_player(3285, 7, 1, 0, 0, 10);
        p.set_condition(6897);
        p.set_freshness([6676, 0, 0]);
        wear_by_rows(&mut p, 90, 11 / 2, &WEAR_ROWS);
        assert_eq!(p.condition(), 6947);
        assert_eq!(p.freshness(), [6564, -315, -157]);
        // a man who sat it out loses a step, his freshness untouched
        let mut p = squad_player(3286, 7, 4, 0, 0, 10);
        p.set_condition(5652);
        sat_out(&mut p);
        assert_eq!(p.condition(), 5552);
        assert_eq!(p.freshness(), [0, 0, 0]);
        // none below a step, and a smoker's five fewer: none below six
        p.set_condition(99);
        sat_out(&mut p);
        assert_eq!(p.condition(), 99);
        p.set_shown(SMOKER);
        p.set_condition(599);
        sat_out(&mut p);
        assert_eq!(p.condition(), 599);
        p.set_condition(600);
        sat_out(&mut p);
        assert_eq!(p.condition(), 500);
    }

    /// On A, the human club's men who sat a match out: one training hard
    /// keeps his condition step, as does one its individual plan holds in
    /// the youth round or on the extra shift; the others take theirs.
    /// The walk's TV money (`FUN_006fb1d1`): a league game at the table's
    /// head past the fifth matchday brings both first-level clubs 400 000,
    /// a national cup tie from stage four its levels' row — one level
    /// apart with the first club on top the fourth —, at the head before
    /// it the first level's sum; a friendly nothing. The share sums the
    /// fans' classes' shortfalls from eight thrice, ten, and half the
    /// places' from forty.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_books_the_games_tv_money() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let kept = game.parent().unwrap().join("saves-kept/S2late3.an3");
        let mut records = Records::from_save(Save::read(&kept).unwrap()).unwrap();
        assert!(league_matchdays(&records, 14, 0) > TV_FROM_MATCHDAY);
        for (number, level, place, fans) in [(0u16, 0u8, 1u8, 6u8), (1, 0, 2, 5), (40, 1, 9, 5)] {
            let t = records.team_mut(14, number).unwrap();
            (t.set_level(level), t.put::<u8>(TABLE_PLACE, place), t.put::<u8>(FANS_CLASS, fans));
        }
        let tv = |records: &Records, number: u16| records.team(14, number).unwrap().get::<i32>(TELEVISION);
        let before = [tv(&records, 0), tv(&records, 1), tv(&records, 40)];
        let mut m = Match { ids: [14, 0, 14, 1], ..Default::default() };
        tv_money(&mut m, &mut records);
        assert_eq!((m.tv, m.tv_share), ([TV_FIRST; 2], 43));
        assert_eq!([tv(&records, 0), tv(&records, 1)], [before[0] + TV_FIRST, before[1] + TV_FIRST]);
        let mut m = Match { ids: [14, 0, 14, 40], kind: CUP_KIND, stage: 5, ..Default::default() };
        tv_money(&mut m, &mut records);
        assert_eq!(m.tv, [650_000; 2]);
        assert_eq!(tv(&records, 40), before[2] + 650_000);
        let mut m = Match { ids: [14, 0, 14, 1], kind: CUP_KIND, stage: 2, ..Default::default() };
        tv_money(&mut m, &mut records);
        assert_eq!(m.tv, [TV_FIRST; 2]);
        let mut m = Match { ids: [14, 0, 14, 1], exhibition: true, ..Default::default() };
        tv_money(&mut m, &mut records);
        assert_eq!((m.tv, m.tv_share), ([0; 2], 0));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_man_training_hard_or_planned_keeps_his_sat_out_step() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let club = statistics::human_clubs(&records)[0];
        let team = records.team(u16::from(club.0), club.1 as u16).unwrap();
        let (squad, human) = (team.players(), team.human());
        let men: Vec<u16> = squad.into_iter().filter(|&id| id != 0).take(5).collect();
        let slot = usize::from(human) - 1;
        let mut entries = records.individual[slot].entries();
        for (k, &id) in men.iter().enumerate() {
            let p = records.player_mut(id).unwrap();
            p.set_condition(5000);
            p.set_intensity(if k == 0 { STEP_KEPT } else { crate::individual::NORMAL as u8 });
            let mut entry = entries.iter().find(|e| e.id == id).copied().unwrap_or_default();
            (entry.id, entry.youth, entry.extra) = (id, k == 1, k == 2);
            crate::individual::keep(&mut entries, entry);
        }
        records.individual[slot].set_entries(&entries);
        sat_out_rest(&mut records, (club.0, club.1 as u16), &men[4..]);
        let left: Vec<i16> = men.iter().map(|&id| records.player(id).unwrap().condition()).collect();
        assert_eq!(left, [5000, 5000, 5000, 4900, 5000]);
        // a computer club's man keeps it only training hard
        sat_out_man(&mut records, 0, men[1]);
        sat_out_man(&mut records, 0, men[0]);
        assert_eq!((records.player(men[0]).unwrap().condition(), records.player(men[1]).unwrap().condition()), (5000, 4900));
    }

    #[test]
    fn the_wear_holds_its_three_numbers_within_band() {
        // `FUN_00654ff0` keeps the condition at 0..10000 and `FUN_006fc330`
        // the freshness at 0..10000 on the first value, −10000..10000 on
        // the other two: an overplayed man sinks no lower and a fresh one
        // lifts no higher, and the condition is lifted even from nought
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        p.set_condition(9950);
        p.set_freshness([50, -9900, 9900]);
        wear_man(&mut p, 120, 12); // +144, −408, −972, −486
        assert_eq!(p.condition(), 10_000);
        assert_eq!(p.freshness(), [0, -10_000, 9414]);
        let mut p = squad_player(1, 7, 4, 0, 0, 10);
        p.set_condition(3000);
        wear_man(&mut p, 90, 8);
        assert_eq!(p.condition(), 3080);
    }

    #[test]
    fn a_grade_follows_the_result_and_the_form_lost() {
        // the draw below four, replayed from the same seed
        let draw = Random::new(7).below(4) as u8;
        // a level game at unchanged form: six and the draw
        assert_eq!(match_grade(9, 9, 1, 1, &mut Random::new(7)), 6 + draw);
        // a win by more than two, two half steps better
        assert_eq!(match_grade(9, 9, 4, 0, &mut Random::new(7)), 4 + draw);
        // a loss by one with two form points lost: one and four worse
        assert_eq!(match_grade(9, 7, 0, 1, &mut Random::new(7)), (11 + draw).min(12));
        // the top form of twenty and a big win cannot pass a one
        assert_eq!(match_grade(0, 20, 9, 0, &mut Random::new(7)), 2);
    }

    /// The minutes the graded pass weighs each man by (`FUN_006f8dc7`
    /// over what the substitutions and sendings-off wrote).
    #[test]
    fn the_men_stand_the_minutes_their_subs_and_cards_leave() {
        let mut side = Side::default();
        let started = [1, 2, 3, 4];
        mark_off(&mut side, 2, 60);
        mark_on(&mut side, 12, 60, 8);
        mark_on(&mut side, 13, 70, 10);
        mark_off(&mut side, 13, 85);
        mark_sent_off(&mut side, 3, SECOND_YELLOW, 30);
        mark_on(&mut side, 14, 80, 6);
        mark_sent_off(&mut side, 14, STRAIGHT_RED, 80);
        let stood: Vec<u8> = [1, 2, 3, 12, 13, 14, 99].iter().map(|&id| stood_minutes(&side, &started, id, 90)).collect();
        // the whole match, off at 60, sent off at 30, on at 60, on at 70
        // and off at 85, sent off the minute he came on, never on
        assert_eq!(stood, [90, 60, 30, 30, 15, 1, 0]);
        // a hundred and twenty with extra time
        assert_eq!(stood_minutes(&side, &started, 12, 120), 60);
    }

    /// A clean sheet lifts a defence one or two by the foe's chances, and
    /// a side far the weaker that lost by one halves a keeper's fall.
    #[test]
    fn the_goals_let_in_move_the_defence() {
        let (mut own, mut other) = (Side::default(), Side::default());
        own.day = [300, 100, 100, 100];
        other.day = [300, 100, 100, 100];
        other.chances = 7;
        assert_eq!(defence_mood(&own, &other, 1, 0, &mut Random::new(1)), 2);
        other.chances = 5;
        assert_eq!(defence_mood(&own, &other, 0, 3, &mut Random::new(1)), -2);
        // three let in on three chances, one more
        other.chances = 3;
        assert_eq!(defence_mood(&own, &other, 0, 3, &mut Random::new(1)), -3);
        other.chances = 5;
        own.day[0] = 200;
        assert_eq!(defence_mood(&own, &other, 2, 3, &mut Random::new(1)), -1);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_match_grades_its_eleven_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500];
        m.goals = [2, 0];
        // the close ors its grade into the byte the kick-off cleared
        kick_off_reset(&m, &mut records, false);
        let eleven = saved_eleven(&m, 0, &records);
        let kickoff: Vec<(u16, i32)> =
            eleven.iter().map(|&id| (id, statistics::form_today(records.player(id).unwrap()))).collect();
        let (mean, _, best) = post_match_grades(&m, 0, &kickoff, &mut records, &mut Random::new(3));
        let grades: Vec<u8> = eleven.iter().map(|&id| records.player(id).unwrap().grade()).collect();
        assert!(grades.iter().all(|g| (2..=12).contains(g)), "{grades:?}");
        let low = *grades.iter().min().unwrap();
        assert!(!best.is_empty() && best.iter().all(|id| records.player(*id).unwrap().grade() == low));
        let sum: i32 = grades.iter().map(|&g| i32::from(g)).sum();
        assert_eq!(i32::from(mean), sum * 10 / 11);
    }

    /// Save A's human 14/84, marking 14/2's 1089 and 1092 as the load's
    /// turn lays it: his grades after the match clear every pair
    /// (`FUN_006982d9` at 0x6f89c2), so the turn before the next match
    /// lays the tactics' marking anew — the original's dumps hold no pair
    /// on days 70 and 77, after the league matches of days 69 and 76.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_grades_clear_the_clubs_marking() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let team = records.team_mut(14, 84).unwrap();
        let mut marking = crate::marking::Marking::of(team);
        marking.set(8378, 1089);
        marking.set(3261, 1092);
        marking.write(team);
        let mut m = Match::default();
        m.ids = [14, 84, 14, 2];
        let kickoff: Vec<(u16, i32)> = saved_eleven(&m, 0, &records)
            .iter()
            .filter_map(|&id| records.player(id).map(|p| (id, statistics::form_today(p))))
            .collect();
        post_match_grades(&m, 0, &kickoff, &mut records, &mut Random::new(3));
        let team = records.team(14, 84).unwrap();
        assert_eq!((team.markers(), team.marked()), ([0; marking::PAIRS], [0; marking::PAIRS]));
    }

    /// Open play's formation throws shift each man's grade from the
    /// three and a half he entered at, and mark him graded once the
    /// clock passes twenty minutes.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_formation_throws_shift_and_mark_the_grades() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500];
        fill_entries(&mut m, 0, &records);
        let (mut random, mut replay) = (Random::new(5), Random::new(5));
        formation_throws(&mut m, 0, GRADE_AFTER, Some(&records), &mut random);
        let eleven: Vec<u16> = pitch_eleven(&m, 0, &records).into_iter().filter(|&id| id != 0).collect();
        assert!(!eleven.is_empty());
        for &id in &eleven {
            let by = FORM_SHIFTS.get(replay.below(0x4b) as usize).copied().unwrap_or(0);
            let i = m.sides[0].entries.iter().position(|&e| e == id).unwrap();
            assert_eq!(i16::from(m.sides[0].grades[i]), i16::from(GRADE_ENTERED) - by, "man {id}");
        }
        assert_eq!(random, replay);
        formation_throws(&mut m, 0, GRADE_AFTER + 1, Some(&records), &mut random);
        for &id in &eleven {
            let i = m.sides[0].entries.iter().position(|&e| e == id).unwrap();
            assert_eq!(m.sides[0].grades[i] & GRADE_MARKS, GRADE_STOOD, "man {id}");
            assert!((2..=12).contains(&marked_grade(&m.sides[0], id)));
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_match_wears_its_eleven_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // the first German club's saved eleven, on a side that walked its
        // minutes at an even hundred a minute — the multiplier ten, the
        // ninety's row; the save's manager stands his full formation
        let ids: Vec<u16> = records.team(0, 0).unwrap().lineup().into_iter().collect();
        assert_eq!(ids.iter().filter(|&&id| id != 0).count(), 11);
        let before: Vec<(i16, [i16; 3])> = ids
            .iter()
            .map(|id| {
                let p = records.player(*id).unwrap();
                (p.condition(), p.freshness())
            })
            .collect();
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500]; // the second side stands in no club here
        m.sides[0].fatigue = 9000;
        post_match_wear(&m, &mut records);
        for (id, (c, f)) in ids.iter().zip(&before) {
            let p = records.player(*id).unwrap();
            assert_eq!(p.condition(), (i32::from(*c) + 100).clamp(0, 10_000) as i16);
            assert_eq!(
                p.freshness().map(i32::from),
                [
                    (i32::from(f[0]) - 225).clamp(0, 10_000),
                    (i32::from(f[1]) - 630).clamp(-10_000, 10_000),
                    (i32::from(f[2]) - 315).clamp(-10_000, 10_000),
                ]
            );
        }
        // and the men really moved — one at full condition may stand, but
        // nobody on a fresh save stays put
        assert!(ids
            .iter()
            .zip(&before)
            .any(|(id, (c, _))| records.player(*id).unwrap().condition() != *c));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_match_wears_each_man_by_the_minutes_his_ledger_stood() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // the club stands in the first human's slot (club +0x11de)
        records.team_mut(0, 0).unwrap().set_human(1);
        let team = records.team(0, 0).unwrap();
        let human = usize::from(team.human());
        let lineup: Vec<u16> = team.lineup().into_iter().collect();
        let bench: Vec<u16> = team.players().into_iter().filter(|id| *id != 0 && !lineup.contains(id)).collect();
        let (keeper, off, spared, on, idle) = (lineup[0], lineup[5], lineup[7], bench[0], bench[1]);
        // the human club's tactics spare one of the eleven (`FUN_0069bec0`)
        let mut picks = records.extras[human - 1].picks();
        picks[tactics::SPARE] = spared;
        records.extras[human - 1].set_picks(picks);
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500];
        m.sides[0].fatigue = 9000; // the multiplier ten
        m.sides[0].started.copy_from_slice(&lineup[..11]);
        m.sides[0].started_kinds[0] = world::GOALKEEPER;
        mark_off(&mut m.sides[0], off, 60);
        mark_on(&mut m.sides[0], on, 60, 8);
        let before = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (i32::from(p.condition()), p.freshness().map(i32::from))
        };
        let men = [keeper, off, spared, on, idle, lineup[1]];
        let was: Vec<_> = men.iter().map(|&id| before(&records, id)).collect();
        assert_eq!(
            stood_men(&m, 0, &records).iter().filter(|(id, _)| [off, on, idle].contains(id)).copied().collect::<Vec<_>>(),
            {
                let mut v = vec![(off, 60), (on, 30)];
                v.sort_by_key(|(id, _)| records.team(0, 0).unwrap().players().iter().position(|x| x == id));
                v
            }
        );
        post_match_wear(&m, &mut records);
        // each man: his minutes' row times his multiplier over ten
        let worn = |(c, f): (i32, [i32; 3]), row: [i32; 4], mult: i32| {
            (
                (c + row[0] * mult / 10).clamp(0, 10_000),
                [
                    (f[0] + row[1] * mult / 10).clamp(0, 10_000),
                    (f[1] + row[2] * mult / 10).clamp(-10_000, 10_000),
                    (f[2] + row[3] * mult / 10).clamp(-10_000, 10_000),
                ],
            )
        };
        let expect = [
            worn(was[0], WEAR_ROWS[3], 5),
            worn(was[1], WEAR_ROWS[2], 10),
            worn(was[2], WEAR_ROWS[3], 8),
            worn(was[3], WEAR_ROWS[1], 10),
            was[4],
            worn(was[5], WEAR_ROWS[3], 10),
        ];
        for ((&id, want), name) in men.iter().zip(expect).zip(["keeper", "off", "spared", "on", "idle", "back"]) {
            assert_eq!(before(&records, id), want, "{name} {id}");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_plain_pass_wears_by_minutes_alone_and_spare_no_one() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        records.team_mut(0, 0).unwrap().set_human(1);
        let team = records.team(0, 0).unwrap();
        let human = usize::from(team.human());
        let lineup: Vec<u16> = team.lineup().into_iter().collect();
        let bench: Vec<u16> = team.players().into_iter().filter(|id| *id != 0 && !lineup.contains(id)).collect();
        let (keeper, off, spared, on, idle) = (lineup[0], lineup[5], lineup[7], bench[0], bench[1]);
        // the human club spares one of the eleven — `FUN_006f8b3f` reads
        // that step only on a record whose +0x24 stands nought
        let mut picks = records.extras[human - 1].picks();
        picks[tactics::SPARE] = spared;
        records.extras[human - 1].set_picks(picks);
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500];
        m.sides[0].fatigue = 9000; // the multiplier ten
        m.sides[0].started.copy_from_slice(&lineup[..11]);
        m.sides[0].started_kinds[0] = world::GOALKEEPER;
        mark_off(&mut m.sides[0], off, 60);
        mark_on(&mut m.sides[0], on, 60, 8);
        let before = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (i32::from(p.condition()), p.freshness().map(i32::from))
        };
        let men = [keeper, off, spared, on, idle, lineup[1]];
        let was: Vec<_> = men.iter().map(|&id| before(&records, id)).collect();
        exhibition_wear(&m, &mut records);
        // the friendly rows by minutes band, the keeper halved, the spared
        // man at full weight, and the unused man no sat-out step
        let worn = |(c, f): (i32, [i32; 3]), row: [i32; 4], mult: i32| {
            (
                (c + row[0] * mult / 10).clamp(0, 10_000),
                [
                    (f[0] + row[1] * mult / 10).clamp(0, 10_000),
                    (f[1] + row[2] * mult / 10).clamp(-10_000, 10_000),
                    (f[2] + row[3] * mult / 10).clamp(-10_000, 10_000),
                ],
            )
        };
        let expect = [
            worn(was[0], FRIENDLY_WEAR_ROWS[3], 5),
            worn(was[1], FRIENDLY_WEAR_ROWS[2], 10),
            worn(was[2], FRIENDLY_WEAR_ROWS[3], 10),
            worn(was[3], FRIENDLY_WEAR_ROWS[1], 10),
            was[4],
            worn(was[5], FRIENDLY_WEAR_ROWS[3], 10),
        ];
        for ((&id, want), name) in men.iter().zip(expect).zip(["keeper", "off", "spared", "on", "idle", "back"]) {
            assert_eq!(before(&records, id), want, "{name} {id}");
        }
    }

    #[test]
    fn a_midfield_of_twelve_chances_lifts_two_after_ninety_minutes_one_after_extra_time() {
        // FUN_0062338a: twelve chances on a midfield under 27 read the
        // day's clock, under a hundred two, else one
        let mut own = Side::default();
        own.chances = 12;
        own.day = [30, 0, 20, 0];
        let mut other = Side::default();
        other.chances = 5;
        other.day = [30, 0, 30, 0];
        let mut r = Random::new(1);
        let ninety = midfield_mood(&own, &other, 1, 7, 10, 2, 1, 90, &mut r);
        let extra = midfield_mood(&own, &other, 1, 7, 10, 2, 1, 120, &mut r);
        assert_eq!(ninety, extra + 1);
    }

    #[test]
    fn the_keeper_takes_no_shot_at_goal_at_all() {
        let keeper = shooter_of(&squad_player(1, 10, world::GOALKEEPER, 0, 0, 10));
        let mut r = Random::new(5);
        assert_eq!(scorer_pick(&[keeper], [100; 3], 0, &mut r), (0, 0));
        assert_eq!(r, Random::new(5), "an unweighed list draws nothing");
        // a lone listed man — a back at the most strength, 1 × 145 — gets
        // no assist and costs the one draw
        let lone = shooter_of(&squad_player(2, 50, 2, 0, 0, 10));
        let mut r = Random::new(5);
        let mut expect = Random::new(5);
        expect.below(145);
        assert_eq!(scorer_pick(&[keeper, lone], [100; 3], 0, &mut r), (2, 0));
        assert_eq!(r, expect);
    }

    /// A man of the scorer's list weighs his band times his strength and
    /// five, two more for each of the good word's low bits, a fifth more
    /// for its 0x80 on the scorer's side alone; a marked spearhead drops
    /// to the third band, the spared man keeps seven tenths, and the lane
    /// his spot falls in bends both lists — the scorer's by the power
    /// 0.33, the assist's by the root. The assist's list loses the scorer
    /// and its total his weight.
    #[test]
    fn the_scorer_weighs_band_strength_good_word_and_lane() {
        let man = |id, kind, rating, good| Shooter { id, kind, rating, good, spot: (10, 0), ..Shooter::default() };
        let keeper = Shooter { keeper: true, ..man(1, 1, 80, 0) };
        let men = [keeper, man(2, 2, 40, 0), man(3, 10, 20, 0x81)];
        let ranges = |men: &[Shooter], lanes: [i16; 3], marked: u16, seed: u64| {
            crate::random::record(true);
            let picked = scorer_pick(men, lanes, marked, &mut Random::new(seed));
            let drawn: Vec<u32> = crate::random::recorded().iter().map(|d| d.range).collect();
            crate::random::record(false);
            (picked, drawn)
        };
        // the back 45 for both lists, the spearhead (150 + 2) × 1.2 = 182
        // for the scorer's and 152 for the assist's
        let low = (1u64..).find(|&s| Random::new(s).below(227) < 45).unwrap();
        let high = (1u64..).find(|&s| Random::new(s).below(227) >= 45).unwrap();
        assert_eq!(ranges(&men, [100; 3], 0, low), ((2, 3), vec![227, 152]));
        assert_eq!(ranges(&men, [100; 3], 0, high), ((3, 2), vec![227, 45]));
        // marked, the spearhead weighs (75 + 2) × 1.2 = 92
        assert_eq!(ranges(&men, [100; 3], 1 << 2, low).1[0], 45 + 92);
        // spared, he keeps 127 of his 182
        let mut spared = men;
        spared[2].spared = true;
        assert_eq!(ranges(&spared, [100; 3], 0, low).1[0], 45 + 127);
        // the middle lane at forty
        let s = 0.4f64.powf(0.33);
        let want = (45.0 * s) as u32 + (152.0 * 1.2 * s) as u32;
        assert_eq!(ranges(&men, [30, 40, 30], 0, low).1[0], want);
        // a lane under one weighs nought: the listed men draw nothing,
        // the head of each list taken
        assert_eq!(ranges(&men, [30, 0, 30], 0, low), ((2, 3), vec![]));
    }

    #[test]
    fn the_own_goal_weighs_the_keeper_at_two() {
        let man = |id, kind, rating| Shooter { id, kind, rating, ..Shooter::default() };
        let mut r = Random::new(9);
        assert_eq!(own_goal_pick(&[man(1, 0, 60)], &mut r), 0);
        assert_eq!(r, Random::new(9), "the unclassified place weighs nought");
        // the keeper (kind one) at two danger weighs 2 × (100 − 50), a
        // back of the kind three at five 250, the spearhead at one 50
        let men = [man(1, 1, 50), man(2, 3, 50), man(3, 10, 50)];
        let at = |lo: u32, hi: u32| (1u64..).find(|&s| (lo..hi).contains(&Random::new(s).below(400))).unwrap();
        assert_eq!(own_goal_pick(&men, &mut Random::new(at(0, 100))), 1);
        assert_eq!(own_goal_pick(&men, &mut Random::new(at(100, 350))), 2);
        assert_eq!(own_goal_pick(&men, &mut Random::new(at(350, 400))), 3);
        // two men above hundred: the total of −9 still draws, below nine,
        // and no cumulative lies above the draw, so the head goes
        let men = [man(4, 1, 102), man(5, 3, 101)];
        let mut r = Random::new(5);
        let mut probe = r.clone();
        assert_eq!(own_goal_pick(&men, &mut r), 4);
        assert_ne!(r, Random::new(5), "the negative total draws");
        assert!(probe.below(-9i32 as u32) < 9);
    }

    #[test]
    fn the_shot_event_counts_the_chance_without_an_eleven() {
        let mut m = fixture();
        let mut r = Random::new(3);
        shot_event(&mut m, 0, None, &mut r);
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [0, 1]);
        assert_eq!(r, Random::new(3), "the event draws nothing it cannot weigh");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_quality_one_shot_is_a_goal_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500]; // the second side stands in no club here
        let att = standing_shooters(&m, 0, &records);
        let def = standing_shooters(&m, 1, &records);
        assert_eq!(att.len(), 11);
        assert!(def.is_empty());
        // the plain throw: the pick's draws, the outcome's, and the goal —
        // a seed anywhere, the eleven all weighed
        let seed = (1u64..).find(|&s| Random::new(s).below(200) != 0).unwrap();
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500];
        shot_event(&mut m, 0, Some((&att, &def)), &mut Random::new(seed));
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [1, 1]);
        // and the rarest throw of all: the own goal, whose man the
        // original draws out of the attacking eleven, so the empty
        // defending side still concedes it
        let seed = (1u64..).find(|&s| Random::new(s).below(200) == 0).unwrap();
        let mut m = Match::default();
        m.ids = [0, 0, 0, 500];
        shot_event(&mut m, 0, Some((&att, &def)), &mut Random::new(seed));
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [1, 1]);
    }

    #[test]
    fn the_big_chance_marks_its_taker_whichever_way_the_ball_goes() {
        // the record's entered lists arrive with the line-up; the slots
        // stand in for that fill here
        let mut m = fixture();
        m.sides[0].entries[3] = 7;
        // the book runs before the hundred-wide roll, so a miss still
        // leaves the taker's shot in the ledger
        let miss = (1u64..).find(|&s| Random::new(s).below(100) >= 0x50).unwrap();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(miss));
        assert_eq!([m.goals[0], m.sides[0].chances.into()], [0, 1]);
        assert_eq!(m.sides[0].ledger[3], LEDGER_SHOT);
        assert_eq!(m.sides[0].chance_book[0], 7, "the taker's chance byte stands booked alike");
        assert_eq!(m.sides[0].penalty_book[0], 7, "the wide chance lifts his taken byte");
        // a taker the record does not name books nothing, and the mark
        // reaches the second side's entered slot as well
        let mut m = fixture();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(miss));
        assert_eq!(m.sides[0].ledger, [0; LEDGER_SLOTS]);
        // the chance byte needs no entered slot: the man himself stands
        // booked even where the ledger finds no place for him
        assert_eq!(m.sides[0].chance_book[0], 7);
        m.sides[1].entries[17] = 7;
        let keeper = foe_keeper(&m, 1, None);
        big_chance(&mut m, 1, Some(7), keeper, &mut Random::new(miss));
        assert_eq!(m.sides[1].ledger[17], LEDGER_SHOT);
        assert_eq!(m.sides[1].chance_book[0], 7);
        assert_eq!(m.sides[1].penalty_book[0], 7);
        // the converted chance lifts no taken byte: only the miss
        // branch calls `FUN_00740f33`, the scored one stands in the
        // scorer's own books
        let hit = (1u64..).find(|&s| Random::new(s).below(100) < 0x50).unwrap();
        let mut m = fixture();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(hit));
        assert_eq!(m.goals[0], 1);
        assert_eq!(m.sides[0].penalty_book, [0; LEDGER_SLOTS]);
    }

    #[test]
    fn the_own_goal_marks_its_man_and_the_mark_is_read_back() {
        let back = shooter_of(&squad_player(9, 5, 3, 0, 0, 10));
        let att = [back];
        let throw = (1u64..).find(|&s| Random::new(s).below(200) == 0).unwrap();
        let mut m = fixture();
        m.sides[0].entries[5] = 9;
        // the original hands the own goal's pick the attacking club: the
        // defending eleven stands empty and the man is drawn all the same
        shot_event(&mut m, 0, Some((att.as_slice(), &[])), &mut Random::new(throw));
        assert_eq!(m.goals[0], 1);
        assert_eq!(m.sides[0].ledger[5], LEDGER_OWN);
        assert_eq!(m.sides[1].own_book[0], 9, "booked under the defending side");
        assert!(own_goal_mark(&m, 9));
        // the quality-one event marks no shot at all: the scorer's slot
        // stays clean; only the big chances and the plain event book them
        let struck = (1u64..).find(|&s| Random::new(s).below(200) != 0).unwrap();
        let mut m = fixture();
        m.sides[0].entries[0] = 9;
        shot_event(&mut m, 0, Some((att.as_slice(), &[])), &mut Random::new(struck));
        assert_eq!(m.goals[0], 1);
        assert_eq!(m.sides[0].ledger, [0; LEDGER_SLOTS]);
        // a man the record names nowhere reads back unmarked
        assert!(!own_goal_mark(&m, 42));
    }

    #[test]
    fn the_ledger_gathers_its_bits_in_the_naming_slot() {
        let mut m = fixture();
        book_event(&mut m, 11, LEDGER_SHOT);
        assert_eq!(m.sides[0].ledger, [0; LEDGER_SLOTS]);
        m.sides[1].entries[4] = 11;
        book_event(&mut m, 11, LEDGER_SHOT);
        assert_eq!(m.sides[1].ledger[4], LEDGER_SHOT);
        book_event(&mut m, 11, LEDGER_OWN);
        assert_eq!(m.sides[1].ledger[4], LEDGER_SHOT | LEDGER_OWN);
        assert!(own_goal_mark(&m, 11));
        assert!(!own_goal_mark(&m, 12));
    }

    #[test]
    fn a_thin_pitch_hands_the_tie_over_whole() {
        let many = rated_eleven(1, 10, 5, 0);
        let few: Vec<Player> = (30..36).map(|id| squad_player(id, 5, 4, 0, 0, 10)).collect();
        let also: Vec<Player> = (40..46).map(|id| squad_player(id, 5, 4, 0, 0, 10)).collect();
        let many: Vec<&Player> = many.iter().collect();
        let few: Vec<&Player> = few.iter().collect();
        let also: Vec<&Player> = also.iter().collect();
        let mut m = fixture();
        assert_eq!([m.sides[0].men, m.sides[1].men], [11, 11]);
        let mut r = Random::new(11);
        penalty_shootout(&mut m, (&few, &many), None, &mut r);
        assert_eq!([m.goals[0], m.goals[1]], [1, 3]);
        // an equal pair of thin pitches gives the three to the first side,
        // and neither walk draws a number
        let mut m = fixture();
        penalty_shootout(&mut m, (&few, &also), None, &mut r);
        assert_eq!([m.goals[0], m.goals[1]], [3, 1]);
        assert_eq!(r, Random::new(11), "the away-hand walk draws nothing");
    }

    #[test]
    fn the_shootout_draws_its_takers_without_replacement() {
        let men = rated_eleven(1, 10, 5, 0);
        let men: Vec<&Player> = men.iter().collect();
        let mut list = [0u16; SHOOTOUT_SLOTS];
        let mut r = Random::new(5);
        fill_takers(&men, &mut list, 0, SHOOTOUT_TAKERS, &mut r);
        assert!(list[..SHOOTOUT_TAKERS].iter().all(|id| *id != 0));
        for i in 0..SHOOTOUT_TAKERS {
            for j in i + 1..SHOOTOUT_TAKERS {
                assert_ne!(list[i], list[j], "no man steps up twice");
            }
        }
        let mut expect = Random::new(5);
        for n in [11u32, 10, 9, 8, 7] {
            expect.below(n);
        }
        assert_eq!(r, expect, "one draw below the pool's shrinking size");
        // the sudden death's one taker skips the five already listed
        fill_takers(&men, &mut list, SHOOTOUT_TAKERS, 1, &mut r);
        expect.below(6);
        assert_ne!(list[SHOOTOUT_TAKERS], 0);
        assert!(!list[..SHOOTOUT_TAKERS].contains(&list[SHOOTOUT_TAKERS]));
        assert_eq!(r, expect);
        // a pitch thinner than the order takes its first standing man for
        // every slot, and rolls nothing
        let few: Vec<Player> = (30..33).map(|id| squad_player(id, 5, 4, 0, 0, 10)).collect();
        let few: Vec<&Player> = few.iter().collect();
        let mut list = [0u16; SHOOTOUT_SLOTS];
        fill_takers(&few, &mut list, 0, SHOOTOUT_TAKERS, &mut r);
        assert_eq!(&list[..SHOOTOUT_TAKERS], &[30u16; SHOOTOUT_TAKERS]);
        assert_eq!(r, expect, "the fallback draws nothing");
    }

    #[test]
    fn the_shootout_kick_weighs_its_pressure_before_the_dice() {
        let taker = squad_player(1, 5, 4, 0, 0, 10);
        let keeper = squad_player(2, 8, world::GOALKEEPER, 0, 0, 10);
        let mut r = Random::new(4);
        // the sudden death's weight settles the kick before anything else,
        // and draws nothing
        assert!(!penalty_kick(Some(&taker), Some(&keeper), -1, &mut r));
        assert!(penalty_kick(Some(&taker), Some(&keeper), 1, &mut r));
        // nobody listed misses, and an empty keeper's place buries it
        assert!(!penalty_kick(None, Some(&keeper), 0, &mut r));
        assert!(penalty_kick(Some(&taker), None, 0, &mut r));
        assert_eq!(r, Random::new(4), "none of these reaches the dice");
        // the dice: one roll of a hundred under the threshold, each kick
        // here on a stream whose first roll is `roll`
        let kick = |taker: &Player, keeper: &Player, roll: u32| {
            let seed = (1u64..).find(|&s| Random::new(s).below(100) == roll).unwrap();
            let mut r = Random::new(seed);
            let scored = penalty_kick(Some(taker), Some(keeper), 0, &mut r);
            let mut expect = Random::new(seed);
            expect.below(100);
            assert_eq!(r, expect, "one roll");
            scored
        };
        // four times five past sixty, and a keeper of eight takes two for
        // each of his points: sixty-four
        assert!(kick(&taker, &keeper, 63));
        assert!(!kick(&taker, &keeper, 64));
        // one marked down for the spot strikes from fifty, one unafraid of
        // it from seventy
        let shaky = squad_player(3, 5, 4, 0, BIG_WORD, 10);
        assert!(kick(&shaky, &keeper, 53));
        assert!(!kick(&shaky, &keeper, 54));
        let brave = squad_player(5, 5, 4, BIG_WORD, 0, 10);
        assert!(kick(&brave, &keeper, 73));
        assert!(!kick(&brave, &keeper, 74));
        // a keeper who cannot hold his line lets fifteen more through, one
        // who holds it shuts fifteen out
        let gift = squad_player(6, 8, world::GOALKEEPER, 0, KEEPER_GIFT, 10);
        assert!(kick(&brave, &gift, 88));
        assert!(!kick(&brave, &gift, 89));
        let stout = squad_player(7, 8, world::GOALKEEPER, KEEPER_GIFT, 0, 10);
        assert!(kick(&brave, &stout, 58));
        assert!(!kick(&brave, &stout, 59));
        // a keeper at the spot strikes from sixty whatever his words say
        let keeping = squad_player(8, 8, world::GOALKEEPER, BIG_WORD, 0, 10);
        assert!(kick(&keeping, &keeper, 75));
        assert!(!kick(&keeping, &keeper, 76));
    }

    #[test]
    fn a_shootout_of_certain_kicks_needs_three_sudden_rounds() {
        // men of twenty, past any the game rates, before keepers of twenty
        // strike from a hundred and forty under forty, the keepers among
        // them from a hundred: every dice kick lands
        let a = rated_eleven(1, 20, 20, 0);
        let b = rated_eleven(20, 20, 20, 0);
        let a: Vec<&Player> = a.iter().collect();
        let b: Vec<&Player> = b.iter().collect();
        let mut m = fixture();
        let mut r = Random::new(7);
        let (boxes, _) = penalty_shootout(&mut m, (&a, &b), None, &mut r);
        // five apiece in the round, then the sudden death decides in its
        // third one: at seven and seven the past-twelve weight lifts the
        // first side's kick and weighs the second's down, so the first
        // side takes it whichever way the coin fell
        assert_eq!([m.goals[0], m.goals[1]], [8, 7]);
        // each kick its box (`FUN_0065c545`): the kicking side, the
        // shootout's score after it, the second side's last kick missed
        assert_eq!(boxes.len(), 16);
        assert_eq!(boxes.iter().filter(|b| b.missed).count(), 1);
        let last = boxes.last().unwrap();
        assert_eq!((last.first_kicks, last.score, last.missed), (false, [8, 7], true));
        assert!(boxes.windows(2).all(|w| w[0].first_kicks != w[1].first_kicks));
        // the stream: the coin, the five takers a side out of eleven, the
        // round's ten rolls, and only then every sudden round's one taker
        // at the pool's shrinking size before its two rolls — the third
        // round rolls no dice
        let mut expect = Random::new(7);
        expect.below(2);
        for n in [11u32, 10, 9, 8, 7] {
            expect.below(n);
        }
        for n in [11, 10, 9, 8, 7] {
            expect.below(n);
        }
        for _ in 0..10 {
            expect.below(100);
        }
        expect.below(6);
        expect.below(6);
        expect.below(100);
        expect.below(100);
        expect.below(5);
        expect.below(5);
        expect.below(100);
        expect.below(100);
        expect.below(4);
        expect.below(4);
        assert_eq!(r, expect, "the shootout's whole draw stream");
    }

    #[test]
    fn the_shootout_gives_up_while_the_trailing_side_can_no_longer_reach() {
        // the first side's men of ten reach a hundred over the second
        // side's keeper of nought, and their keeper of thirty further
        // still; the second side's men of nought marked down for the spot
        // strike from fifty under the first side's keeper's sixty — out,
        // and their own keeper from sixty no better off; every kick is
        // settled
        let a = rated_eleven(1, 30, 10, 0);
        let b = rated_eleven(20, 0, 0, BIG_WORD);
        let a: Vec<&Player> = a.iter().collect();
        let b: Vec<&Player> = b.iter().collect();
        // whichever side steps up first, the walk gives up on the sixth
        // kick: the first side has three, the second none, and two kicks
        // left reach no more than two — the check after the sixth spare the
        // rest, whoever took it
        let seeds = [
            (1u64..).find(|&s| Random::new(s).below(2) == 0).unwrap(),
            (1u64..).find(|&s| Random::new(s).below(2) != 0).unwrap(),
        ];
        for seed in seeds {
            let mut m = fixture();
            let mut r = Random::new(seed);
            penalty_shootout(&mut m, (&a, &b), None, &mut r);
            assert_eq!([m.goals[0], m.goals[1]], [3, 0], "seed {seed}");
            let mut expect = Random::new(seed);
            expect.below(2);
            for n in [11u32, 10, 9, 8, 7] {
                expect.below(n);
            }
            for n in [11, 10, 9, 8, 7] {
                expect.below(n);
            }
            for _ in 0..6 {
                expect.below(100);
            }
            assert_eq!(r, expect, "six kicks and their rolls, seed {seed}");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_saved_eleven_takes_its_shootout_to_a_decision() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // the first German club's eleven standing on both pitches: real
        // strengths, so the kicks are dice from the first — and the walk
        // reaches a decision, the past-twelve weight ending any run of
        // equal kicks
        let mut m = fixture();
        m.ids = [0, 0, 0, 0];
        let att = side_men(&m, 0, &records);
        let def = side_men(&m, 1, &records);
        assert_eq!([att.len(), def.len()], [11, 11]);
        penalty_shootout(&mut m, (&att, &def), None, &mut Random::new(7));
        assert!(m.goals[0] != m.goals[1], "{:?}", m.goals);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_human_clubs_shootout_lists_its_pitch_in_the_saved_penalty_order() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // Union with its squad's first five men listed as penalty
        // takers, last listed first
        let team = records.team(14, 84).expect("Union");
        let at = usize::from(team.human()).checked_sub(1).expect("a human manager");
        let squad = team.players();
        let mut lists = records.extras[at].duty_lists();
        lists[Duty::Penalty.stored()] = duties::to_ids(&squad, &[4, 3, 2, 1, 0]);
        records.extras[at].set_duty_lists(lists);
        let mut m = fixture();
        m.ids = [14, 84, 14, 84];
        let att = side_men(&m, 0, &records);
        let mut r = Random::new(7);
        let (boxes, takers) = penalty_shootout(&mut m, (&att, &att), Some(&records), &mut r);
        // the whole pitch is listed, the designated men on it ahead in
        // the list's order
        assert_eq!(takers[0].len(), att.len());
        assert_eq!(takers[0], takers[1], "the club stands both pitches");
        let led: Vec<u16> = squad[..5].iter().rev().copied().filter(|id| att.iter().any(|p| p.id() == *id)).collect();
        assert!(!led.is_empty(), "the save must stand a designated man: {takers:?}");
        assert_eq!(&takers[0][..led.len()], led.as_slice(), "the listed men take the front");
        // the kicks come in that order, and nothing but the coin and the
        // kicks themselves draws a number
        let kicked: Vec<u16> = boxes.iter().filter(|b| b.first_kicks).map(|b| b.taker).collect();
        assert_eq!(kicked.as_slice(), &takers[0][..kicked.len()], "the boxes follow the order");
        let mut expect = Random::new(7);
        expect.below(2);
        for _ in 0..boxes.len() {
            expect.below(100);
        }
        assert_eq!(r, expect, "a human side draws no taker");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walks_penalty_minute_settles_the_saved_tie() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // the first German club's eleven on both pitches, a level tie
        // after extra time: the walk's penalty minute now calls the
        // shootout itself, and the saved men's strengths make the kicks
        // dice from the first — the tie comes out decided
        let mut m = fixture();
        m.ids = [0, 0, 0, 0];
        m.goals = [2, 2];
        m.flags = PENS;
        let mut clock = Clock { extra: 2, minute: 0x78, ..Clock::default() };
        let mut r = Random::new(7);
        let run = tick(
            std::slice::from_mut(&mut m),
            false,
            false,
            0x78,
            &mut clock,
            Some(&mut records),
            None,
            &mut r,
        );
        assert!(!run, "the penalty minute is the walk's last word");
        assert_ne!(m.goals[0], m.goals[1], "{:?}", m.goals);
        assert_ne!(r, Random::new(7), "the minute rolled the kicks' dice");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_row_lines_up_its_computer_sides_before_the_minutes() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let data = crate::data::Data::load(&game).unwrap();
        // a German computer club whose listed second man has gone since
        // the week's line-up, against a foreign club whose record lists
        // nobody — the week's line-up reaches the played nations only
        let foreign = (0..8u16)
            .find(|&t| records.team(13, t).is_some_and(|x| x.lineup() == [0; 11] && x.players().len() >= 11))
            .expect("a foreign club listing nobody");
        let mut m = fixture();
        m.ids = [14, 16, 13, foreign];
        assert_eq!(records.team(14, 16).unwrap().humans()[0], 0);
        assert_eq!(saved_eleven(&m, 0, &records)[1], 0, "the hole stands in the record");
        let mut human = fixture();
        human.ids = [0, 0, 0, 0];
        let saved = records.team(0, 0).unwrap().lineup();
        line_up_row(&[m, human], &mut records, &data);
        // both stand the co-trainer's full eleven out of their squads,
        // the walk enters it, and the human's saved eleven stays his
        for which in 0..2 {
            let team = records.team(m.ids[which * 2], m.ids[which * 2 + 1]).unwrap();
            let eleven = saved_eleven(&m, which, &records);
            assert_eq!(eleven, team.lineup().to_vec());
            assert!(eleven.iter().all(|&id| id != 0 && team.players().contains(&id)), "{eleven:?}");
        }
        assert_eq!(records.team(0, 0).unwrap().lineup(), saved);
        let lineup = records.team(13, foreign).unwrap().lineup();
        play_matches(std::slice::from_mut(&mut m), false, Some(&mut records), None, None, &mut Random::new(5));
        assert_eq!(m.sides[1].entries[..11], lineup[..]);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_enters_its_men_before_the_minutes() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // the first German club's manager on both pitches: the walk's
        // first act with the records enters his saved eighteen — the
        // eleven at the record's +0x148 and the bench at +0x15e — so
        // from the first minute the books find their men
        let mut m = fixture();
        m.ids = [0, 0, 0, 0];
        play_matches(std::slice::from_mut(&mut m), false, Some(&mut records), None, None, &mut Random::new(5));
        for which in 0..2 {
            let team = records
                .team(m.ids[which * 2], m.ids[which * 2 + 1])
                .expect("the save's first club");
            let saved: Vec<u16> = team.lineup().into_iter().chain(team.bench()).collect();
            assert_eq!(
                &m.sides[which].entries[..],
                saved.as_slice(),
                "side {which} stands its manager's eighteen entered"
            );
            let keeper = records.player(m.sides[which].entries[0]);
            assert!(
                keeper.is_some_and(|p| p.positions()[0] == world::GOALKEEPER),
                "the line-up's first short names the keeper"
            );
            let pitch: Vec<u16> = side_men(&m, which, &records).iter().map(|p| p.id()).collect();
            // a man sent off or hurt leaves his place empty — without the
            // game's tables nobody comes on
            let side = &m.sides[which];
            let standing: Vec<u16> =
                team.lineup().into_iter().filter(|id| !side.sent_off.contains(id) && !side.injured.contains(id)).collect();
            assert_eq!(pitch, standing, "side {which} plays its manager's eleven");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_entered_man_takes_his_ledgers_mark() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // with the eleven entered, the big chance's marking call before
        // the roll (`FUN_00740996`) finds the taker's own slot at
        // +0x21c: the best-rated man of the saved club stands there, and
        // whichever way the hundred-wide roll falls his shot is booked
        let mut m = fixture();
        m.ids = [0, 0, 0, 0];
        fill_entries(&mut m, 0, &records);
        let men = side_men(&m, 0, &records);
        let taker = ai_big_taker(&men).expect("a man rated above nought");
        let slot = men.iter().position(|p| p.id() == taker).unwrap();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(taker), keeper, &mut Random::new(3));
        assert_eq!(m.sides[0].ledger[slot], LEDGER_SHOT);
        assert!(!own_goal_mark(&m, taker), "the mark is the shot's bit alone");
        assert_eq!(m.sides[1].ledger, [0; LEDGER_SLOTS], "side one stands unentered");
    }

    #[test]
    fn the_penalty_minute_draws_nothing_without_the_save() {
        // the same minute over a row the records cannot name: as the
        // pickers' events come to nothing, so do the kicks — no number
        // drawn, the tie left level for the day's own settling
        let mut m = fixture();
        m.goals = [2, 2];
        m.flags = PENS;
        let mut clock = Clock { extra: 2, minute: 0x78, ..Clock::default() };
        let mut r = Random::new(4);
        let run =
            tick(std::slice::from_mut(&mut m), false, false, 0x78, &mut clock, None, None, &mut r);
        assert!(!run);
        assert_eq!(m.goals, [2, 2]);
        assert_eq!(r, Random::new(4), "the empty minute draws no coin");
    }

    /// A human club goes into the minutes with the tactic it kicked off
    /// with: the kick-off writes the club's tilt, stance, tier and style
    /// word into its trainer's entry at `DAT_01bdd6d8` (`FUN_006f7c57`),
    /// and the marked match's minute lays that tilt over the side
    /// (`FUN_006fb8f5`) — not the one the save last kept. The walk's day 83
    /// shot (0x40ba0d) needs it: the human's side shoots on tilt 2.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_human_club_plays_the_tactic_it_kicked_off_with() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (country, number) = crate::statistics::human_clubs(&records)[0];
        let (country, number) = (u16::from(country), number as u16);
        let slot = records.team(country, number).unwrap().humans()[0];
        assert!(slot > 0, "the human club's trainer");
        let entry = |r: &Records| r.block(&format!("{NATIONAL_TABLE}[{}]", slot - 1)).unwrap().to_vec();
        let tilt = (entry(&records)[0] + 2) % 7;
        let team = records.team_mut(country, number).unwrap();
        team.set_style(tilt);
        team.set_effort(2);
        team.set_hardness(1);
        team.set_tactic_flags(0x300);
        keep_human_tactics(&mut records, country, number);
        let kept = entry(&records);
        assert_eq!(kept[..3], [tilt, 2, 1]);
        assert_eq!(u16::from_le_bytes([kept[4], kept[5]]), 0x300);
        // the marked match's minute lays it back over the human's side
        let mut m = fixture();
        m.ids = [country, number, country, number.wrapping_add(1)];
        m.nat_bits = human_marks(&records, m.ids);
        assert_eq!((m.nat_bits >> 8) & 7, u16::from(slot), "the side's place is its trainer's number");
        m.sides[0].tilt = 0x7f;
        national_tactics(&mut m, Some(&records));
        assert_eq!(m.sides[0].tilt, tilt);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_side_plays_the_associations_saved_tactic() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let saved: Vec<u8> =
            (0..4).map(|i| records.block(&format!("0x1bdd6b8[{i}]")).unwrap()[0]).collect();
        eprintln!("national tactics {saved:?}");
        // the side at list place p takes the first byte of the saved entry
        // p-1 into its tactic (+0x30); places 0 and 5..7 keep the tactic
        for place in 1..=4i16 {
            let mut side = fixture().sides[0];
            side.tilt = 0x7f;
            national_tactic(&mut side, place, Some(&records));
            assert_eq!(side.tilt, saved[place as usize - 1]);
        }
        for place in [0i16, 5, 7] {
            let mut side = fixture().sides[0];
            national_tactic(&mut side, place, Some(&records));
            assert_eq!(side.tilt, 3);
        }
        // the minute reads the second side's place from the marker's top
        // nibble, the first side's from the byte above the bits
        let mut m = fixture();
        m.sides[0].tilt = 0x7f;
        m.sides[1].tilt = 0x7f;
        m.nat_bits = 2 | (3 << 8) | (2 << 12);
        national_tactics(&mut m, Some(&records));
        assert_eq!([m.sides[0].tilt, m.sides[1].tilt], [0x7f, saved[1]]);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_nations_kick_off_leaves_the_computers_tactics_in_its_block() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let computer = |records: &Records, n: i16| {
            crate::national::team(records, n).is_some_and(|t| t.players().len() >= 18 && t.humans()[0] == 0)
        };
        let nations: Vec<i16> = (0..200i16).filter(|&n| computer(&records, n)).take(2).collect();
        assert_eq!(nations.len(), 2, "two computer nations");
        for &n in &nations {
            crate::national::line_up_computer(&mut records, &data, n);
            let mut team = crate::national::team(&records, n).unwrap();
            team.set_tactic_flags(PRESS_BIT);
            crate::national::store_team(&mut records, n, &team);
        }
        let mut m = fixture();
        m.ids = [nations[0] as u16, crate::national::TEAM as u16, nations[1] as u16, crate::national::TEAM as u16];
        let mut row = vec![m];
        kick_off_nations(&mut row, &mut records, &data, &mut Random::new(5));
        // FUN_0042c1aa cleared the style word in the club object, and the
        // loop's release (FUN_0063df96) put it into the block
        for (which, &n) in nations.iter().enumerate() {
            let team = crate::national::team(&records, n).unwrap();
            assert_eq!(team.tactic_flags(), 0, "nation {n}");
            assert_eq!(
                (team.style(), team.effort(), team.hardness()),
                (row[0].sides[which].tilt, row[0].sides[which].stance, row[0].sides[which].tier)
            );
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_side_books_its_fouls_over_its_own_block() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (nation, team) = (0..200i16)
            .find_map(|n| crate::national::team(&records, n).filter(|t| !t.players().is_empty()).map(|t| (n, t)))
            .expect("a nation with a squad");
        let mut m = fixture();
        m.ids = [nation as u16, crate::national::TEAM as u16, 7, 1];
        // the eleven comes from the block, not a club record numbered 200
        let eleven = saved_eleven(&m, 0, &records);
        assert!(eleven.iter().any(|&id| id != 0), "nation {nation} stands nobody");
        assert!(eleven.iter().filter(|&&id| id != 0).all(|id| team.players().contains(id)));
        // and the chooser's foul throws over its candidates (FUN_0065b0b5)
        assert!(!foul_candidates(&m, 0, &eleven, &records).is_empty());
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_side_is_hurt_among_its_own_block() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let (nation, team) = (0..200i16)
            .find_map(|n| crate::national::team(&records, n).filter(|t| !t.players().is_empty()).map(|t| (n, t)))
            .expect("a nation with a squad");
        let mut m = fixture();
        m.ids = [nation as u16, crate::national::TEAM as u16, 7, 1];
        // the roll 900..903's injury throws over the block's eleven
        // (FUN_0065cd8a over the club object FUN_0063a88f loaded)
        let (id, kind) = injury(&mut m, 0, 30, &mut records, &mut Random::new(3)).expect("a man of the block hurt");
        assert!(kind != 0 && team.players().contains(&id));
        assert_eq!(records.player(id).map(|p| p.injury_kind()), Some(kind));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_side_grades_its_own_block() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let nation = (0..200i16)
            .find(|&n| crate::national::team(&records, n).is_some_and(|t| t.players().len() >= 18))
            .expect("a nation with a full squad");
        crate::national::line_up_computer(&mut records, &data, nation);
        let team = crate::national::team(&records, nation).unwrap();
        assert!(team.lineup().iter().all(|&id| id != 0));
        let mut m = fixture();
        m.ids = [nation as u16, crate::national::TEAM as u16, 7, 1];
        m.sides[0].started = team.lineup();
        // the close ors its grade into the byte the kick-off cleared
        kick_off_reset(&m, &mut records, false);
        let kickoff: Vec<(u16, i32)> =
            team.players().into_iter().filter_map(|id| records.player(id).map(|p| (id, statistics::form_today(p)))).collect();
        // FUN_006f86e1 over the club object's +0xb50 (the block for club
        // 200): one throw below four a man of twenty minutes (FUN_006f7f6f)
        let mut random = Random::new(5);
        let (mean, best, men) = post_match_grades(&m, 0, &kickoff, &mut records, &mut random);
        assert!(mean != 0 && best != 0xff && !men.is_empty());
        let mut again = Random::new(5);
        (0..11).for_each(|_| {
            again.below(4);
        });
        assert_eq!(random.below(1000), again.below(1000));
        assert!(team.lineup().iter().all(|&id| (2..=12).contains(&records.player(id).unwrap().grade())));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_world_cup_tie_fills_its_ground_half_each_side() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // FUN_0078b26c at 0x78c5bd: the European champion against the
        // South American one (a club abroad) on Tokyo's national ground
        let mut m = Match { kind: WORLD_CUP_KIND | 0x0008_0000, ids: [28, 0, 8, 3], home_nation: 30, home_id: 211, ..Match::default() };
        crowd_row(std::slice::from_mut(&mut m), &mut records, &data, &mut Random::new(7));
        let size = crate::crowd::ground_size(&records, (30, 211));
        assert!(size > 0);
        assert_eq!(m.fans, [size / 2, size / 2]);
        assert_eq!(m.form, crowd_lean(size / 2, size / 2));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_sides_men_off_the_pitch_lose_a_condition_step() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let nation = (0..200i16)
            .find(|&n| crate::national::team(&records, n).is_some_and(|t| t.players().len() >= 18))
            .expect("a nation with a full squad");
        crate::national::line_up_computer(&mut records, &data, nation);
        let team = crate::national::team(&records, nation).unwrap();
        let mut m = fixture();
        m.ids = [nation as u16, crate::national::TEAM as u16, 7, 1];
        m.sides[0].started = team.lineup();
        let off: Vec<u16> = team.players().into_iter().filter(|id| !team.lineup().contains(id)).collect();
        assert!(!off.is_empty());
        for &id in &off {
            records.player_mut(id).unwrap().set_condition(5000);
        }
        let eleven: Vec<i16> = team.lineup().iter().map(|&id| records.player(id).unwrap().condition()).collect();
        post_match_wear(&m, &mut records);
        // FUN_006f86e1's FUN_006f8d88 over the block's squad: a step each
        for &id in &off {
            assert_eq!(records.player(id).unwrap().condition(), 4900, "man {id}");
        }
        // the eleven wear by their minutes instead, a full match lifting them
        for (k, &id) in team.lineup().iter().enumerate() {
            assert!(records.player(id).unwrap().condition() >= eleven[k], "man {id}");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_side_brings_its_own_bench_on_for_a_hurt_man() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let nation = (0..200i16)
            .find(|&n| crate::national::team(&records, n).is_some_and(|t| t.players().len() >= 18))
            .expect("a nation with a full squad");
        crate::national::line_up_computer(&mut records, &data, nation);
        let before = crate::national::team(&records, nation).unwrap();
        let mut m = fixture();
        m.ids = [nation as u16, crate::national::TEAM as u16, 0, 0];
        (m.sides[0].talk_max, m.sides[0].assistant, m.sides[0].talks, m.sides[0].shot_pwr) = (3, 1, 0, 0);
        let hurt = before.lineup()[6];
        hurt_off(&mut m, 0, 0, hurt, 5, 30, &records);
        // the mark passes on over the club object (FUN_00412cf2 →
        // FUN_004145c7) and the block takes it back (FUN_0063df96)
        pass_on_marks(&mut m, &Clock { minute: 30, ..Clock::default() }, Some(&mut records), Some(&data), &mut Random::new(1));
        let after = crate::national::team(&records, nation).unwrap();
        assert_eq!(m.sides[0].talks, 1, "a man came on");
        assert!(before.bench().iter().any(|&id| id != 0 && after.lineup().contains(&id)), "from the block's bench");
        assert!(!after.lineup().contains(&hurt));
        assert!(m.sides[0].shot_pwr != 0, "its shooting reckoned anew");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_coach_swaps_over_his_own_block() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let save = || Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let seed = (0u64..)
            .find(|&s| {
                let mut r = Random::new(s);
                r.below(3) == 0 && r.below(100) < 20
            })
            .unwrap();
        let clock = Clock { minute: 60, half2: 1, ..Clock::default() };
        let mut tried = 0;
        for nation in 0..200i16 {
            let mut records = save();
            let full = crate::national::team(&records, nation).is_some_and(|t| t.players().len() >= 18);
            if !full || crate::national::coach_number(&records, nation) != 0 {
                continue;
            }
            crate::national::line_up_computer(&mut records, &data, nation);
            let before = crate::national::team(&records, nation).unwrap();
            let mut m = fixture();
            m.ids = [nation as u16, crate::national::TEAM as u16, 0, 0];
            m.goals = [1, 0];
            m.sides[1].rated = [500; 5];
            (m.sides[0].talk_max, m.sides[0].assistant, m.sides[0].talks) = (3, 1, 0);
            // the seed's throw lies under 20, where both rules try alike
            let swaps = ahead_swap(&m, 0, 0, 1, 0, 60, &records, &data).or_else(|| fresh_swap(&m, 0, 0, 1, 60, &records, &data));
            if swaps.is_none() {
                continue;
            }
            tried += 1;
            // a nation no human coaches asks a kind 2 (its object's staff
            // zeroed, FUN_0063a88f) over the block's squad, eleven and
            // bench, and the block takes the swap back (FUN_0063df96)
            substitutions(&mut m, &clock, false, Some(&mut records), Some(&data), &mut Random::new(seed));
            let after = crate::national::team(&records, nation).unwrap();
            assert_eq!(m.sides[0].talks, 1, "nation {nation}'s coach swapped");
            assert!(before.bench().iter().any(|&id| id != 0 && after.lineup().contains(&id)), "from the block's bench");
            assert!(m.sides[0].came_on.iter().any(|id| before.bench().contains(id)));
            break;
        }
        assert!(tried > 0, "no nation could swap");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_national_side_no_human_coaches_takes_the_computers_break() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let nation = (0..200i16)
            .find(|&n| {
                crate::national::team(&records, n).is_some_and(|t| t.players().len() >= 18 && t.humans()[0] == 0)
                    && crate::national::coach_number(&records, n) == 0
            })
            .expect("a nation no human coaches");
        crate::national::line_up_computer(&mut records, &data, nation);
        let mut m = fixture();
        m.ids = [nation as u16, crate::national::TEAM as u16, 0, 0];
        m.goals = [0, 1];
        m.sides[0].morale = 100;
        // club +0x8a of the nation's object is nought (FUN_0064987a), so
        // one down its coach plays 5, 2 and tier 1 (FUN_0064b644) and,
        // no staff in the object, talks the side up by ten
        half_time_break(&mut m, &mut records, &data, &mut Random::new(1));
        let s = m.sides[0];
        assert_eq!((s.tilt, s.stance, s.tier, s.morale), (5, 2, 1, 110));
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walked_match_wears_its_men_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        // the first German club's eleven stands on both pitches of a
        // plain fixture the walk runs to full time, its sides weary past
        // the top band: the day loop's plain wear pass lands on every
        // played man per pitch — ninety minutes of the fourth row at the
        // twelvefold, arithmetic on the save with no number drawn — so
        // here each man takes it twice; the national tie in the same
        // row, which the walk leaves to the bulk pre-match simulation,
        // adds nothing, and the club's reserve stands unworn
        let team = records.team(0, 0).unwrap();
        let men: Vec<u16> = team.lineup().into_iter().collect();
        let bench: Vec<u16> = team.bench()[..3].to_vec();
        let before: Vec<(i16, [i16; 3])> = men
            .iter()
            .chain(&bench)
            .map(|id| {
                let p = records.player(*id).unwrap();
                (p.condition(), p.freshness())
            })
            .collect();
        let mut m = fixture();
        m.ids = [0, 0, 0, 0];
        m.sides[0].fatigue = 12600;
        m.sides[1].fatigue = 12600;
        let mut tie = fixture();
        tie.ids = [0, 0, 0, 0];
        tie.nat_bits = 1;
        let mut r = Random::new(6);
        play_matches(&mut [m, tie], false, Some(&mut records), None, None, &mut r);
        // top wear band through the side's fatigue, ninety minutes on
        // the men: the fourth row scaled twelve tenths, twice over for
        // the eleven that stands on both of this fixture's pitches
        let moved = |d: i32| 2 * (d * 12 / 10);
        for (id, (cond, fresh)) in men.iter().zip(&before) {
            let p = records.player(*id).unwrap();
            assert_eq!(
                (p.condition(), p.freshness()),
                (
                    (i32::from(*cond) + moved(100)).clamp(0, 10_000) as i16,
                    [
                        (i32::from(fresh[0]) + moved(-225)).clamp(0, 10_000) as i16,
                        (i32::from(fresh[1]) + moved(-630)).clamp(-10_000, 10_000) as i16,
                        (i32::from(fresh[2]) + moved(-315)).clamp(-10_000, 10_000) as i16,
                    ],
                ),
                "the eleven of club one stands worn by its two pitches"
            );
        }
        for (id, (cond, fresh)) in bench.iter().zip(&before[men.len()..]) {
            let p = records.player(*id).unwrap();
            assert_eq!((p.condition(), p.freshness()), (*cond, *fresh), "the reserve {id} stands untouched");
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_manager_names_his_men_for_their_set_pieces() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/Toni.an3")).unwrap()).unwrap();
        // the manager in play stands his club on both pitches: the big
        // chance goes to the first man of his saved penalty list who
        // stands in the eleven, the set piece to the first of the direct
        // free kick list behind the keeper's slot — and on this save his
        // named man outranks the strongest, where a computer club's
        // argmax would take the kick himself
        let manager = records.humans().next().expect("Toni.an3 has a manager");
        let mut m = fixture();
        m.ids = [manager.country(), manager.team(), manager.country(), manager.team()];
        let team = records.team(m.ids[0], m.ids[1]).expect("the manager's club");
        assert_ne!(team.human(), 0, "the manager's club names him at +0xb5");
        let eleven = saved_eleven(&m, 0, &records);
        let extra = &records.extras[usize::from(team.human()) - 1];
        for (from, duty) in [(0, Duty::Penalty), (1, Duty::ShotFreeKick)] {
            let want = extra.duty_lists()[duty.stored()]
                .iter()
                .copied()
                .take_while(|&id| id != 0)
                .find(|id| eleven.iter().skip(from).any(|&e| e == *id))
                .or_else(|| eleven.first().copied());
            let got =
                if from == 0 { big_taker(&m, 0, &records) } else { set_taker(&m, 0, &records) };
            assert_eq!(got, want, "the {duty:?} list names its standing man");
            assert!(got.is_some_and(|t| eleven.contains(&t)), "{duty:?} on the pitch");
            let argmax = if from == 0 {
                ai_big_taker(&side_men(&m, 0, &records))
            } else {
                ai_set_taker(&side_men(&m, 0, &records))
            };
            assert_ne!(got, argmax, "the list outranks the strongest here");
        }
        // a national side keeps its lists in its own block, which the
        // replica does not read: the side falls to the argmax
        m.ids[1] = NATIONAL_SIDE;
        assert_eq!(
            big_taker(&m, 0, &records),
            ai_big_taker(&side_men(&m, 0, &records)),
            "the national tie lists nobody"
        );
    }

    #[test]
    fn the_shot_event_books_its_assist_and_its_own_goal() {
        let back = shooter_of(&squad_player(9, 5, 3, 0, 0, 10));
        let spear = shooter_of(&squad_player(7, 50, world::STRIKER, 0, 0, 10));
        let mate = shooter_of(&squad_player(8, 50, world::STRIKER, 0, 0, 10));
        let att = [spear, mate];
        let def = [back];
        // the rarest throw: the own goal — the blamed man, drawn out of
        // the eleven the scorer would come from, waits in the defending
        // side's own-goal list, and that branch names no assist man
        let throw = (1u64..).find(|&s| Random::new(s).below(200) == 0).unwrap();
        let mut m = fixture();
        shot_event(&mut m, 0, Some((&att, def.as_slice())), &mut Random::new(throw));
        assert_eq!(m.goals[0], 1);
        assert!([7, 8].contains(&m.sides[1].own_book[0]), "{:?}", m.sides[1].own_book);
        assert_eq!(&m.sides[1].own_book[1..], &[0u16; LEDGER_SLOTS - 1]);
        assert_eq!(m.sides[0].assist_book, [0; LEDGER_SLOTS]);
        // the plain throw names a scorer, and with two men weighed his
        // assist as well: the assist waits in the attacking side's list
        let struck = (1u64..).find(|&s| Random::new(s).below(200) != 0).unwrap();
        let mut m = fixture();
        shot_event(&mut m, 0, Some((&att, def.as_slice())), &mut Random::new(struck));
        assert_eq!(m.goals[0], 1);
        let named = m.sides[0].assist_book[0];
        assert!(named == 7 || named == 8, "the pick named {named}");
        assert_eq!(&m.sides[0].assist_book[1..], &[0u16; LEDGER_SLOTS - 1]);
        assert_eq!(m.sides[1].own_book, [0; LEDGER_SLOTS]);
        // an eleven none of the weighing lists — one keeper, or an
        // amateur club's none — books no name, and the goal stands all
        // the same (`FUN_007410ca` behind the scorer's books)
        let keeper = shooter_of(&squad_player(1, 10, world::GOALKEEPER, 0, 0, 10));
        for att in [vec![keeper], Vec::new()] {
            let mut m = fixture();
            shot_event(&mut m, 0, Some((att.as_slice(), def.as_slice())), &mut Random::new(struck));
            assert_eq!(m.goals[0], 1);
            assert_eq!(m.sides[0].assist_book, [0; LEDGER_SLOTS]);
            assert_eq!(m.sides[0].goal_book, [(0, 0); LEDGER_SLOTS]);
        }
    }

    #[test]
    fn the_named_shots_book_their_goal_kinds() {
        let back = shooter_of(&squad_player(9, 5, 3, 0, 0, 10));
        let spear = shooter_of(&squad_player(7, 50, world::STRIKER, 0, 0, 10));
        let mate = shooter_of(&squad_player(8, 50, world::STRIKER, 0, 0, 10));
        let att = [spear, mate];
        let def = [back];
        // the perfect set piece names its taker as kind one — the free
        // kick; an imperfect one names no scorer at all, chance aside
        let mut m = fixture();
        set_piece(&mut m, 0, 1, Some(7));
        assert_eq!(m.sides[0].goal_book[0], (7, 1));
        assert_eq!(m.sides[0].chance_book[0], 7);
        let mut m = fixture();
        set_piece(&mut m, 0, 2, Some(7));
        assert_eq!(m.sides[0].goal_book, [(0, 0); LEDGER_SLOTS]);
        assert_eq!(m.sides[0].chance_book[0], 7, "the taker takes the chance either way");
        // the big chance's goal is his penalty (kind nought), its miss
        // books no name in the goal list
        let goal = (1u64..).find(|&s| Random::new(s).below(100) < 0x50).unwrap();
        let mut m = fixture();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(goal));
        assert_eq!(m.sides[0].goal_book[0], (7, 0));
        assert_eq!(m.sides[0].penalty_book, [0; LEDGER_SLOTS]);
        let wide = (1u64..).find(|&s| Random::new(s).below(100) >= 0x50).unwrap();
        let mut m = fixture();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(wide));
        assert_eq!(m.sides[0].goal_book, [(0, 0); LEDGER_SLOTS]);
        assert_eq!(m.sides[0].penalty_book[0], 7);
        // the quality-one shot's outcome kind, as FUN_00740899 draws it:
        // headed under 30, struck under 50, nameless fifth else — and
        // the scorer takes his chance count right behind (`FUN_00740a66`)
        for want in [2i16, 3, -1] {
            let seed = (1u64..)
                .find(|&s| {
                    let mut r = Random::new(s);
                    if r.below(200) == 0 {
                        return false;
                    }
                    if scorer_pick(&att, duel::lane_weights(&fixture(), true, false), 0, &mut r).0 == 0 {
                        return false;
                    }
                    let o = r.below(100) as i16;
                    let kind = if o < 0x1e { 2 } else if o < 0x32 { 3 } else { -1 };
                    kind == want
                })
                .unwrap();
            let mut m = fixture();
            shot_event(&mut m, 0, Some((&att, def.as_slice())), &mut Random::new(seed));
            assert_eq!(m.goals[0], 1, "the goal write stands under every kind");
            assert_eq!(m.sides[0].goal_book[0].1, want, "kind {want}");
            assert_ne!(m.sides[0].goal_book[0].0, 0);
            assert_eq!(
                m.sides[0].chance_book[0],
                m.sides[0].goal_book[0].0,
                "the scorer takes the chance count too"
            );
        }
    }

    #[test]
    fn the_big_chance_books_the_foe_keeper() {
        // the defending side's first entered man — the walk's keeper —
        // takes the big chance himself: saved in its miss branch,
        // conceded in the goal one; an empty entry list names nobody
        let goal = (1u64..).find(|&s| Random::new(s).below(100) < 0x50).unwrap();
        let wide = (1u64..).find(|&s| Random::new(s).below(100) >= 0x50).unwrap();
        let mut m = fixture();
        m.sides[1].entries[0] = 61;
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(goal));
        assert_eq!(m.sides[0].keeper_book[0], (61, false));
        assert_eq!(&m.sides[0].keeper_book[1..], &[(0, false); LEDGER_SLOTS - 1]);
        assert_eq!(
            m.sides[1].keeper_book,
            [(0, false); LEDGER_SLOTS],
            "the foe's own list stays free"
        );
        let mut m = fixture();
        m.sides[1].entries[0] = 61;
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(wide));
        assert_eq!(m.sides[0].keeper_book[0], (61, true));
        // side two's foe keeper stands in the first side's entries; the
        // wide throw misses past its lower mark at 0x46 as well
        let mut m = fixture();
        m.sides[0].entries[0] = 41;
        let keeper = foe_keeper(&m, 1, None);
        big_chance(&mut m, 1, Some(7), keeper, &mut Random::new(wide));
        assert_eq!(m.sides[1].keeper_book[0], (41, true));
        // the empty line-up — nought at the entries' first slot — lifts
        // nobody's byte
        let mut m = fixture();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(goal));
        assert_eq!(m.sides[0].keeper_book, [(0, false); LEDGER_SLOTS]);
    }

    #[test]
    fn the_shots_book_their_takers() {
        // both events write the taker into the shot list before the
        // outcome is drawn; the wide chance stands on the penalty list
        // as well, so his taken byte moves twice, the scored one's once
        let hit = (1u64..).find(|&s| Random::new(s).below(100) < 0x50).unwrap();
        let wide = (1u64..).find(|&s| Random::new(s).below(100) >= 0x50).unwrap();
        let mut m = fixture();
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(hit));
        assert_eq!(m.sides[0].shot_book[0], (7, true));
        assert_eq!(m.sides[0].penalty_book, [0; LEDGER_SLOTS], "the scored penalty meets no miss list");
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, Some(7), keeper, &mut Random::new(wide));
        assert_eq!(m.sides[0].shot_book[1], (7, true), "the attempt stands whichever way the roll goes");
        assert_eq!(m.sides[0].penalty_book[0], 7, "and the wide one meets the miss list besides");
        // the set piece books its taker the same way, free kick by name,
        // the perfect shot and the imperfect one alike
        let mut m = fixture();
        set_piece(&mut m, 0, 1, Some(7));
        assert_eq!(m.sides[0].shot_book[0], (7, false));
        set_piece(&mut m, 0, 2, Some(7));
        assert_eq!(m.sides[0].shot_book[1], (7, false), "the goal's kind aside");
        // no taker, no shot
        let mut m = fixture();
        set_piece(&mut m, 0, 1, None);
        let keeper = foe_keeper(&m, 0, None);
        big_chance(&mut m, 0, None, keeper, &mut Random::new(hit));
        assert_eq!(m.sides[0].shot_book, [(0, false); LEDGER_SLOTS]);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_books_its_scorers_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let read = || Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let records = read();
        let squad = records.team(0, 0).unwrap().players();
        let men = crate::matches::eleven(&squad, &records);
        let (a, b, c) = (men[0], men[1], men[2]);
        // one seeded scorer per kind on each side; the walk's own
        // events fill the same lists with their picks beside these
        let mut club = fixture();
        club.ids = [0, 0, 0, 0];
        club.sides[0].goal_book[0] = (a, 0);
        club.sides[0].goal_book[1] = (a, 1);
        club.sides[0].goal_book[2] = (a, -1);
        club.sides[1].goal_book[0] = (b, 2);
        club.sides[1].goal_book[1] = (b, 3);
        let mut tie = fixture();
        tie.ids = [0, 0, 0, 0];
        tie.nat_bits = 1;
        tie.sides[0].goal_book[0] = (c, 0);
        let mut row = [club, tie];
        let counters = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (
                p.scorer_marks(),
                p.last_goals(),
                p.goals()[0],
                p.upgrade_count(),
                p.home_goals(),
                p.joker_goals(),
                p.penalties()[1],
                p.free_kicks()[1],
                p.goal_kinds(),
            )
        };
        let (before_a, before_b, before_c) =
            (counters(&records, a), counters(&records, b), counters(&records, c));
        let joker = |id: u16| (read().player(id).unwrap().match_bits() >> 1) & 1;
        let at_home = |id: u16| read().player(id).unwrap().club()[1] as u16 == 0;
        let mut records = read();
        play_matches(&mut row, false, Some(&mut records), None, None, &mut Random::new(6));
        let seen_club = row[0];
        // how often each name stands in the walked club's goal list,
        // wholly and per kind
        let marks = |id: u16| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.goal_book.iter())
                .filter(|&&(x, _)| x == id)
                .count() as u8
        };
        let of_kind = |id: u16, kind: i16| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.goal_book.iter())
                .filter(|&&(x, k)| x == id && k == kind)
                .count() as u8
        };
        // every booked man lifts the mark, the league goal, the last
        // match's and the upgrade count alike; the home byte only with a
        // man of the first side's club, the substitute byte only with
        // those whose match bits carry bit 2 — then once per entry
        let expect = |before: (u8, u8, u8, u8, u8, u8, u8, u8, [u8; 5]), id: u16| {
            let mut kinds = before.8;
            kinds[0] = kinds[0].wrapping_add(of_kind(id, 0));
            kinds[1] = kinds[1].wrapping_add(of_kind(id, 1));
            kinds[2] = kinds[2].wrapping_add(of_kind(id, 3));
            kinds[3] = kinds[3].wrapping_add(of_kind(id, 2));
            kinds[4] = kinds[4].wrapping_add(
                marks(id)
                    .wrapping_sub(of_kind(id, 0))
                    .wrapping_sub(of_kind(id, 1))
                    .wrapping_sub(of_kind(id, 2))
                    .wrapping_sub(of_kind(id, 3)),
            );
            (
                before.0.wrapping_add(marks(id)),
                before.1.wrapping_add(marks(id)),
                before.2.wrapping_add(marks(id)),
                before.3.wrapping_add(marks(id)),
                before.4.wrapping_add(if at_home(id) { marks(id) } else { 0 }),
                before.5.wrapping_add(if joker(id) != 0 { marks(id) } else { 0 }),
                before.6.wrapping_add(of_kind(id, 0)),
                before.7.wrapping_add(of_kind(id, 1)),
                kinds,
            )
        };
        assert_eq!(counters(&records, a), expect(before_a, a), "the seeded names meet the records");
        assert_eq!(counters(&records, b), expect(before_b, b), "the walk's own picks likewise");
        // the national tie sits out the scorer's books as the rest: its
        // list stays filled, its man's counters stand as they were
        assert_eq!(seen_tie_goal(&row[1]), Some((c, 0)));
        assert_eq!(counters(&records, c), before_c, "the national tie's man is not booked");
        fn seen_tie_goal(m: &Match) -> Option<(u16, i16)> {
            m.sides[0].goal_book.iter().find(|s| s.0 != 0).copied()
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_books_the_foe_keepers_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let read = || Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let records = read();
        let squad = records.team(0, 0).unwrap().players();
        let men = crate::matches::eleven(&squad, &records);
        let (gk, mate) = (men[0], men[1]);
        // seeded foe keepers on the club's lists, saved and conceded
        // alike — the walk's own big chances fill the same lists with
        // their picks beside these
        let mut club = fixture();
        club.ids = [0, 0, 0, 0];
        club.sides[0].keeper_book[0] = (gk, true);
        club.sides[0].keeper_book[1] = (mate, false);
        club.sides[1].keeper_book[0] = (gk, false);
        let mut tie = fixture();
        tie.ids = [0, 0, 0, 0];
        tie.nat_bits = 1;
        tie.sides[0].keeper_book[0] = (mate, true);
        let mut row = [club, tie];
        let pair = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (p.saves(), p.conceded())
        };
        let (before_gk, before_mate) = (pair(&records, gk), pair(&records, mate));
        let mut records = read();
        play_matches(&mut row, false, Some(&mut records), None, None, &mut Random::new(6));
        let seen_club = row[0];
        // how often each name stands in the walked club's keeper list,
        // saved and conceded apart
        let of_outcome = |id: u16, saved: bool| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.keeper_book.iter())
                .filter(|&&(x, s)| x == id && s == saved)
                .count() as u8
        };
        let expect = |before: (u8, u8), id: u16| {
            (
                before.0.wrapping_add(of_outcome(id, true)),
                before.1.wrapping_add(of_outcome(id, false)),
            )
        };
        assert_eq!(pair(&records, gk), expect(before_gk, gk), "the seeded names meet the records");
        assert_eq!(pair(&records, mate), expect(before_mate, mate), "the walk's own picks likewise");
        // the national tie sits out the keeper's books as the rest: its
        // list stays filled, and its men's bytes stand by the club's
        // counts alone
        assert_eq!(seen_tie_keeper(&row[1]), Some((mate, true)));
        fn seen_tie_keeper(m: &Match) -> Option<(u16, bool)> {
            m.sides[0].keeper_book.iter().find(|s| s.0 != 0).copied()
        }
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_books_its_shots_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let read = || Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let records = read();
        let squad = records.team(0, 0).unwrap().players();
        let men = crate::matches::eleven(&squad, &records);
        let (a, b, c) = (men[0], men[1], men[2]);
        // seeded takers on the club's lists, penalty and free kick
        // alike, and one scored kind per list for the club's own pair;
        // the walk's own events fill the same lists with their picks
        // beside these
        let mut club = fixture();
        club.ids = [0, 0, 0, 0];
        club.sides[0].shot_book[0] = (a, true);
        club.sides[0].shot_book[1] = (b, false);
        club.sides[1].shot_book[0] = (b, true);
        club.sides[0].goal_book[0] = (c, 0);
        club.sides[1].goal_book[0] = (c, 1);
        let mut tie = fixture();
        tie.ids = [0, 0, 0, 0];
        tie.nat_bits = 1;
        tie.sides[0].shot_book[0] = (c, true);
        let mut row = [club, tie];
        let taken = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (p.penalties()[0], p.free_kicks()[0])
        };
        let club_pair = |r: &Records| {
            let t = r.team(0, 0).unwrap();
            (t.penalties(), t.free_kicks())
        };
        let (before_a, before_b, before_c) =
            (taken(&records, a), taken(&records, b), taken(&records, c));
        let (before_pens, before_fks) = club_pair(&records);
        let mut records = read();
        play_matches(&mut row, false, Some(&mut records), None, None, &mut Random::new(6));
        let seen_club = row[0];
        // how often each name meets the walked club's shot list, by the
        // shot's name — and how often its wide chances meet the miss
        // list once more, and its scored kinds stand in the goal list
        let shots = |id: u16, penalty: bool| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.shot_book.iter())
                .filter(|&&(x, p)| x == id && p == penalty)
                .count() as u8
        };
        let wide = |id: u16| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.penalty_book.iter())
                .filter(|&&x| x == id)
                .count() as u8
        };
        let scored = |kind: i16| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.goal_book.iter())
                .filter(|&&(x, k)| x != 0 && k == kind)
                .count() as u8
        };
        // the taken bytes stand as many higher as the name meets the
        // shot list, the wide chance's taker as many more again from
        // the miss branch's own lift
        let expect = |before: (u8, u8), id: u16| {
            (
                before.0.wrapping_add(shots(id, true)).wrapping_add(wide(id)),
                before.1.wrapping_add(shots(id, false)),
            )
        };
        assert_eq!(taken(&records, a), expect(before_a, a), "the seeded names meet the records");
        assert_eq!(taken(&records, b), expect(before_b, b), "the walk's own picks likewise");
        // the club at the fixtures' ids counts every shot its sides
        // fired, and its own pair's scored byte every kind the goal
        // lists name
        let all_shots = |penalty: bool| -> u8 {
            seen_club
                .sides
                .iter()
                .flat_map(|s| s.shot_book.iter())
                .filter(|s| s.0 != 0 && s.1 == penalty)
                .count() as u8
        };
        let (pens, fks) = club_pair(&records);
        assert_eq!(
            pens,
            [
                before_pens[0].wrapping_add(all_shots(true)),
                before_pens[1].wrapping_add(scored(0))
            ],
            "the awarded and the scored penalty byte"
        );
        assert_eq!(
            fks,
            [
                before_fks[0].wrapping_add(all_shots(false) as u16),
                before_fks[1].wrapping_add(scored(1) as u16)
            ],
            "the taken and the scored free kick short"
        );
        // the national tie sits out the shot's books as the rest: its
        // list stays filled, and its man's bytes stand by the club's
        // counts alone
        assert_eq!(row[1].sides[0].shot_book[0], (c, true));
        assert_eq!(taken(&records, c), expect(before_c, c), "the national tie's man is not booked");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_books_its_counters_on_the_save() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let read = || Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let records = read();
        let squad = records.team(0, 0).unwrap().players();
        let men = crate::matches::eleven(&squad, &records);
        let (a, b, c, d) = (men[0], men[1], men[2], men[3]);
        // one seeded name per book on each tie; the walk's own events
        // fill the same lists with their picks beside these
        let mut club = fixture();
        club.ids = [0, 0, 0, 0];
        club.sides[0].chance_book[0] = a;
        club.sides[0].assist_book[0] = a;
        club.sides[0].penalty_book[0] = a;
        club.sides[1].own_book[0] = b;
        let mut tie = fixture();
        tie.ids = [0, 0, 0, 0];
        tie.nat_bits = 1;
        tie.sides[0].chance_book[0] = c;
        tie.sides[0].assist_book[0] = c;
        tie.sides[0].penalty_book[0] = c;
        tie.sides[1].own_book[0] = d;
        let mut row = [club, tie];
        let mut records = read();
        let counters = |r: &Records, id: u16| {
            let p = r.player(id).unwrap();
            (p.chances(), p.assists(), p.last_assists(), p.penalties()[0], p.own_goals())
        };
        let (before_a, before_b) = (counters(&records, a), counters(&records, b));
        let (before_c, before_d) = (counters(&records, c), counters(&records, d));
        play_matches(&mut row, false, Some(&mut records), None, None, &mut Random::new(6));
        let (seen_club, seen_tie) = (row[0], row[1]);
        // every name standing in the walked club's lists meets the
        // records once — the seeded one and the walk's own picks alike
        let listed = |m: &Match, id: u16, which: u8| -> u8 {
            m.sides
                .iter()
                .flat_map(|s| match which {
                    0 => s.chance_book.iter(),
                    1 => s.assist_book.iter(),
                    2 => s.own_book.iter(),
                    _ => s.penalty_book.iter(),
                })
                .filter(|&&x| x == id)
                .count() as u8
        };
        // the taken penalty byte meets the shot list too, the penalty
        // shots only — a wide chance's taker stands on both lists and
        // moves twice
        let shot_taken = |m: &Match, id: u16| -> u8 {
            m.sides
                .iter()
                .flat_map(|s| s.shot_book.iter())
                .filter(|&&(x, penalty)| x == id && penalty)
                .count() as u8
        };
        // each counter stands exactly as many higher as its name meets
        // the walked lists — chance, assist, and own-goal books alike
        let expect = |before: (u8, u8, u8, u8, u8), id: u16| {
            (
                before.0.wrapping_add(listed(&seen_club, id, 0)),
                before.1.wrapping_add(listed(&seen_club, id, 1)),
                before.2.wrapping_add(listed(&seen_club, id, 1)),
                before.3
                    .wrapping_add(listed(&seen_club, id, 3))
                    .wrapping_add(shot_taken(&seen_club, id)),
                before.4.wrapping_add(listed(&seen_club, id, 2)),
            )
        };
        assert_eq!(counters(&records, a), expect(before_a, a), "the seeded names meet the records once");
        assert_eq!(counters(&records, b), expect(before_b, b), "the walk's own picks likewise");
        // the national tie sits out the books as it sits out the wear:
        // its lists stay full, its men's counters stand as they were
        assert_eq!(seen_tie.sides[0].assist_book[0], c);
        assert_eq!(counters(&records, c), before_c, "the national tie's man is not booked");
        assert_eq!(counters(&records, d), before_d, "the national tie's own-goal man is not booked");
    }

    #[test]
    fn the_foul_kind_tables_walk_their_throw() {
        // entry nought is empty, so the plain table's first eight throws
        // name kind one; the other draw's six land on 26..31
        assert_eq!(foul_kind(&FOULS, 0, 1), 1);
        assert_eq!(foul_kind(&FOULS, 8, 1), 2);
        assert_eq!(foul_kind(&FOULS, 11, 1), 4);
        assert_eq!(foul_kind(&FOULS, 15, 1), 7);
        assert_eq!(foul_kind(&FOULS_OTHER, 0, 0x20), 26);
        assert_eq!(foul_kind(&FOULS_OTHER, 5, 0x20), 31);
        assert_eq!(foul_kind(&FOULS_TRAIT, 27, 1), 1, "a throw past the table names one");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn fouls_book_yellow_and_red_cards() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        m.sides[0].men = 11;
        m.sides[0].morale = 100;
        let eleven = pitch_eleven(&m, 0, &records);
        assert_eq!(eleven.len(), 11);
        // every man of the eleven stands among the candidates, the keeper
        // once and at place nought
        let list = foul_candidates(&m, 0, &eleven, &records);
        for (slot, &id) in eleven.iter().enumerate() {
            let p = records.player(id).unwrap();
            let n = list.iter().filter(|&&s| s as usize == slot).count();
            if p.positions()[0] == world::GOALKEEPER {
                assert_eq!(slot, 0);
                assert_eq!(n, 1, "the keeper stands once");
            } else {
                assert!(1 < n, "a field man stands his weight's tenth and one");
            }
        }
        // a first card cautions the man, a second sends him off
        let man = eleven[3];
        book_card(&mut m, 0, man, &eleven, 4, false, 10);
        assert_eq!(m.bookings, 1);
        assert_eq!(m.sides[0].booked[0], man);
        assert_eq!(m.sides[0].cautions, [1, 1]);
        assert_eq!(m.sides[0].caution_bits, 1);
        assert_eq!(m.sides[0].hard_fouls, 1, "kind 4 is a hard foul");
        assert_eq!(m.sides[0].men, 11);
        assert!(cautioned(&m.sides[0], records.player(man).unwrap()));
        let weighed = foul_candidates(&m, 0, &eleven, &records);
        assert!(
            weighed.iter().filter(|&&s| s == 3).count() < list.iter().filter(|&&s| s == 3).count(),
            "a cautioned man weighs less"
        );
        book_card(&mut m, 0, man, &eleven, 2, true, 10);
        assert_eq!(m.bookings, 2);
        assert_eq!(m.sides[0].sent_off[0], man);
        assert_eq!(m.sides[0].reds, 1);
        assert_eq!(m.sides[0].men, 10);
        assert_eq!(m.sides[0].morale, 105, "the side's mood takes 105 of a hundred");
        assert_eq!(m.sides[0].foul_marks, 0, "kind 2 leaves the mark");
        assert_eq!(m.sides[0].cautions, [1, 1], "the red card is no caution");
        let pitch = pitch_eleven(&m, 0, &records);
        assert_eq!(pitch[3], 0, "his place stands empty");
        assert!(!side_men(&m, 0, &records).iter().any(|p| p.id() == man));
        // a man off the pitch books nothing
        book_card(&mut m, 0, man, &pitch, 4, true, 10);
        assert_eq!(m.bookings, 2);
        // a side down to eight men draws no foul at all
        let mut few = fixture();
        few.ids = [0, 0, 0, 1];
        few.sides[0].men = 8;
        let mut random = Random::new(3);
        let before = random.clone();
        booking(&mut few, 0, &records, None, &Clock { minute: 10, ..Clock::default() }, &mut random);
        assert_eq!(random, before);
        assert_eq!(few.bookings, 0);
        // a full side draws its man out of the eleven and books him
        let mut full = fixture();
        full.ids = [0, 0, 0, 1];
        full.sides[0].men = 11;
        booking(&mut full, 0, &records, None, &Clock { minute: 10, ..Clock::default() }, &mut Random::new(3));
        assert_eq!(full.bookings, 1);
        let named = full.sides[0].booked[0];
        assert!(named != 0 && eleven.contains(&named));
        // the walk's chooser hands the minute's foul to its side
        let booked = (1u64..200).any(|seed| {
            let mut m = fixture();
            m.ids = [0, 0, 0, 1];
            m.sides[0].men = 11;
            m.sides[1].men = 11;
            let mut random = Random::new(seed);
            for _ in 0..90 {
                chance_minute(&mut m, &Clock::default(), Some(&mut records), None, &mut random);
            }
            0 < m.bookings
        });
        assert!(booked, "ninety minutes book a card now and then");
    }

    /// The bench's notes: on a day told in the live text a human's spent
    /// man is noted once, in red, and a co-trainer names the man off his
    /// game past the 60th minute; on any day every man's foul tally ends
    /// at four, and a man fouled three times with the +0x14 bit 0x40
    /// loses ten of his part, the second side's man gains ten.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_bench_notes_its_men() {
        use crate::live::Post;
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        assert_ne!(records.team(14, 84).unwrap().humans()[0], 0, "Union is the human's");
        let rival = (0..20).find(|&n| records.team(14, n).is_some_and(|t| t.humans()[0] == 0)).unwrap();
        let fresh = |records: &Records, condition: u8| {
            let mut m = Match { ids: [14, 84, 14, rival], nat_bits: 1, ..Match::default() };
            for which in 0..2 {
                let eleven = saved_eleven(&m, which, records);
                for (k, &id) in eleven.iter().enumerate() {
                    m.sides[which].entries[k] = id;
                    m.sides[which].conditions[k] = condition;
                    m.sides[which].grades[k] = GRADE_ENTERED | GRADE_MARKS;
                    m.sides[which].parts[k] = 100;
                }
            }
            m
        };
        let notes = |m: &mut Match, which: usize, records: &Records, clock: &Clock, seed: u64| {
            let (_, posts) = crate::live::recording(|| bench_notes(m, which, clock, Some(records), &mut Random::new(seed)));
            posts.posts.into_iter().map(|(_, p)| p.post).collect::<Vec<_>>()
        };
        let told = Clock { minute: 50, live_text: true, ..Clock::default() };
        // a spent man of the human's side, noted once
        let (seed, posts) = (0..500)
            .map(|seed| (seed, notes(&mut fresh(&records, 10), 0, &records, &told, seed)))
            .find(|(_, posts)| !posts.is_empty())
            .expect("five hundred minutes note nobody");
        let mut m = fresh(&records, 10);
        assert_eq!(notes(&mut m, 0, &records, &told, seed), posts);
        for post in &posts {
            let Post::Note { text, man, red: true } = *post else { panic!("{post:?}") };
            assert!(SPENT.contains(&text));
            let i = m.sides[0].entries.iter().position(|&e| e == man).unwrap();
            assert_eq!(m.sides[0].ledger[i] & LEDGER_NOTED, LEDGER_NOTED);
        }
        assert!(m.sides[0].entries[1..11].iter().zip(&m.sides[0].tallies[FOULS_MADE][1..11]).all(|(&id, &t)| id == 0 || t == FOULED_PAST));
        assert!(notes(&mut m, 0, &records, &told, seed).iter().all(|p| !posts.contains(p)), "a noted man is not noted again");
        // the computer's side is not noted, nor anybody on a day not told
        assert!((0..500).all(|seed| notes(&mut fresh(&records, 10), 1, &records, &told, seed).is_empty()));
        let mut random = Random::new(seed);
        let (_, quiet) = crate::live::recording(|| bench_notes(&mut fresh(&records, 10), 0, &Clock { live_text: false, ..told }, Some(&records), &mut random));
        assert!(quiet.posts.is_empty());
        assert_eq!(random, Random::new(seed), "a day not told throws nothing for a man not fouled");
        // a man fouled three times asks off: his part sinks, the second side's rises
        let asker = saved_eleven(&fresh(&records, 100), 1, &records)[5];
        let ours = saved_eleven(&fresh(&records, 100), 0, &records)[5];
        for id in [asker, ours] {
            let p = records.player_mut(id).unwrap();
            p.set_knocks(p.knocks() | FOULED_ASKS);
        }
        let mut m = fresh(&records, 100);
        m.sides[0].tallies[FOULS_MADE][5] = FOULED_OFTEN;
        m.sides[1].tallies[FOULS_MADE][5] = FOULED_OFTEN;
        let quiet = Clock { live_text: false, ..told };
        notes(&mut m, 0, &records, &quiet, 1);
        notes(&mut m, 1, &records, &quiet, 1);
        assert_eq!((m.sides[0].parts[5], m.sides[1].parts[5]), (90, 110));
        assert_eq!((m.sides[0].tallies[FOULS_MADE][5], m.sides[1].tallies[FOULS_MADE][5]), (FOULED_PAST, FOULED_PAST));
        let mut m = fresh(&records, 100);
        m.sides[0].tallies[FOULS_MADE][5] = FOULED_OFTEN;
        let asked = (0..50).map(|seed| notes(&mut m.clone(), 0, &records, &told, seed)).find(|p| !p.is_empty()).unwrap();
        assert!(matches!(asked[0], Post::Note { text, man, red: true } if FOULED_OFF.contains(&text) && man == ours));
        // the co-trainer names the man graded a grade worse than the next
        let coach = (1..PERSON_IDS).find(|&id| records.persons[usize::from(id)].competence() > 0).unwrap();
        records.team_mut(14, 84).unwrap().set_co_trainer(coach as i16);
        let mut poor = fresh(&records, 100);
        poor.sides[0].grades[3] = 50 | GRADE_MARKS;
        let late = Clock { minute: 70, ..told };
        let named = (0..500).map(|seed| notes(&mut poor.clone(), 0, &records, &late, seed)).find(|p| !p.is_empty()).expect("no note");
        assert!(matches!(named[..], [Post::Note { text, man, .. }] if OFF_HIS_GAME.contains(&text) && man == poor.sides[0].entries[3]));
        assert!((0..500).all(|seed| notes(&mut poor.clone(), 0, &records, &told, seed).is_empty()), "not before the 61st minute");
        poor.sides[0].talks = COACH_TALKS;
        assert!((0..500).all(|seed| notes(&mut poor.clone(), 0, &records, &late, seed).is_empty()), "nor after three talks");
    }

    /// A marked match's booking on a day told in the live text tells the
    /// card — its man in his side's colour, the kind's reason — and a
    /// second card the second yellow; unmarked, on a day not told, or
    /// with the text settings' bit off, nothing is told.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_marked_match_tells_its_cards() {
        use crate::live::{Card, Post};
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let told = Clock { minute: 10, live_text: true, ..Clock::default() };
        let book_seeded = |m: &mut Match, records: &Records, clock: &Clock, seed: u64| {
            m.ids = [0, 0, 0, 1];
            m.sides[0].men = 11;
            let (_, posts) = crate::live::recording(|| booking(m, 0, records, None, clock, &mut Random::new(seed)));
            posts.posts.into_iter().map(|(_, p)| p.post).collect::<Vec<_>>()
        };
        let book = |m: &mut Match, records: &Records, clock: &Clock| book_seeded(m, records, clock, 3);
        let mut m = Match { nat_bits: 1, ..fixture() };
        let posts = book(&mut m, &records, &told);
        let man = m.sides[0].booked[0];
        let first_human = club_object(&m, 0, &records).is_some_and(|t| t.human() != 0);
        let [Post::Card { card: Card::Yellow, man: named, red, reason }] = posts[..] else { panic!("{posts:?}") };
        assert_eq!((named, red), (man, first_human));
        assert!(reason != 0 && crate::live::REASONS.contains(&reason));
        let second = (4..34).flat_map(|seed| book_seeded(&mut m, &records, &told, seed)).find(|p| matches!(p, Post::Card { card: Card::YellowRed, .. }));
        let Some(Post::Card { man: off, .. }) = second else { panic!("thirty bookings give no second yellow") };
        assert!(m.sides[0].sent_off.contains(&off));
        assert!(book(&mut fixture(), &records, &told).is_empty(), "an unmarked match is not told");
        assert!(book(&mut Match { nat_bits: 1, ..fixture() }, &records, &Clock { live_text: false, ..told }).is_empty());
        records.globals.set_told_scenes(0xff & !0x40);
        assert!(book(&mut Match { nat_bits: 1, ..fixture() }, &records, &told).is_empty(), "the yellow's bit is off");
        // the second side's man stands in red where no human coaches the first
        assert!(crate::live::in_red(1, false) && !crate::live::in_red(1, true) && crate::live::in_red(0, true));
    }

    /// On a day with the goal boxes a marked match's booking goes to the
    /// card's box instead of the commentary (`FUN_0073e712` at 0x22): the
    /// side's club, the man, the kind's reason and his league yellows this
    /// season with this one; a cup match counts the cup's, a game of the
    /// day's own list none, and the text settings' bit off gives no box.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_marked_match_boxes_its_cards_with_the_goal_boxes() {
        use crate::live::Card;
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let boxed = Clock { minute: 10, boxed: true, ..Clock::default() };
        let book = |m: &mut Match, records: &Records| {
            m.ids = [14, 84, 14, 8];
            m.sides[0].men = 11;
            let (_, log) = crate::live::recording(|| booking(m, 0, records, None, &boxed, &mut Random::new(3)));
            assert!(log.posts.is_empty(), "{:?}", log.posts.len());
            log.cards.into_iter().map(|(_, at, b)| (at, b)).collect::<Vec<_>>()
        };
        let mut m = Match { nat_bits: 1, ..fixture() };
        let cards = book(&mut m, &records);
        let man = m.sides[0].booked[0];
        let yellows = records.player(man).unwrap().league_cards()[0];
        let [(at, b)] = cards[..] else { panic!("{cards:?}") };
        assert_eq!(at, shown_at(&boxed));
        assert_eq!((b.club, b.card, b.man, b.count), ((14, 84), Card::Yellow, man, Some(u16::from(yellows) + 1)));
        assert!(b.reason != 0 && crate::live::REASONS.contains(&b.reason));
        let cup = book(&mut Match { nat_bits: 1, kind: 0x4000_0000, ..fixture() }, &records);
        let cup_yellows = records.player(cup[0].1.man).unwrap().cup_cards()[0];
        assert_eq!(cup[0].1.count, Some(u16::from(cup_yellows) + 1));
        assert_eq!(book(&mut Match { nat_bits: 1, exhibition: true, ..fixture() }, &records)[0].1.count, None);
        records.globals.set_told_scenes(0xff & !0x40);
        assert!(book(&mut Match { nat_bits: 1, ..fixture() }, &records).is_empty(), "the yellow's bit is off");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn only_side_two_counts_its_cards_of_the_other_table() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut counted = [0; 2];
        for seed in 1u64..200 {
            for which in 0..2 {
                let mut m = fixture();
                m.ids = [0, 0, 0, 1];
                m.sides[0].men = 11;
                m.sides[1].men = 11;
                booking(&mut m, which, &records, None, &Clock { minute: 10, ..Clock::default() }, &mut Random::new(seed));
                assert!(m.sides[which].other_reds <= 1 && m.sides[1 - which].other_reds == 0);
                counted[which] += usize::from(m.sides[which].other_reds);
            }
        }
        // FUN_0065b0b5 hands FUN_0065a6b0 nought, FUN_0065bd27 its flag:
        // about 35 of a hundred of side two's cards come from the other table
        assert_eq!(counted[0], 0, "side one's +0x99 never rises for a card");
        assert!((40..100).contains(&counted[1]), "side two's +0x28d rose {} times", counted[1]);
    }

    #[test]
    fn the_straight_red_tables_are_as_wide_as_their_throws() {
        // entries nought and one are empty, the other table names 26..32
        for (table, width) in [(&REDS, 0x66), (&REDS_FRONT, 0x52), (&REDS_HARD, 0x79), (&REDS_OTHER, 7)] {
            assert_eq!(table.iter().take(0x22).map(|&x| x as i32).sum::<i32>(), width);
        }
        assert_eq!(foul_kind(&REDS, 0, 1), 2);
        assert_eq!(foul_kind(&REDS, 6, 1), 8);
        assert_eq!(foul_kind(&REDS_FRONT, 6, 1), 9, "a forward's table has no kind 8");
        assert_eq!(foul_kind(&REDS_OTHER, 0, 1), 26);
        assert_eq!(foul_kind(&REDS_OTHER, 6, 1), 32);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn roll_699_sends_a_man_straight_off() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let side = |men| {
            let mut m = fixture();
            m.ids = [0, 0, 0, 1];
            m.sides[0].men = men;
            m.sides[0].morale = 100;
            m
        };
        // a side of nine draws nothing
        let mut nine = side(9);
        let mut random = Random::new(5);
        let before = random.clone();
        assert_eq!(straight_red(&mut nine, 0, &records, None, &Clock { minute: 10, ..Clock::default() }, &mut random), None);
        assert_eq!(random, before);
        // a full side's man goes off, early in the match with the mark
        let mut early = side(11);
        let kind = straight_red(&mut early, 0, &records, None, &Clock { minute: 10, ..Clock::default() }, &mut Random::new(5));
        assert!(matches!(kind, Some(1..=0x21)));
        let s = &early.sides[0];
        let man = s.sent_off[0];
        assert!(man != 0 && saved_eleven(&early, 0, &records).contains(&man));
        assert_eq!((early.bookings, s.men, s.straight_reds, s.reds), (1, 10, 1, 0));
        assert_eq!(s.morale, 105);
        assert_eq!(s.foul_marks, 0x20);
        assert_eq!(s.booked, [0; LEDGER_SLOTS], "no caution");
        assert_eq!(pitch_eleven(&early, 0, &records).iter().filter(|&&id| id == 0).count(), 1);
        let mut late = side(11);
        straight_red(&mut late, 0, &records, None, &Clock { minute: 31, ..Clock::default() }, &mut Random::new(5));
        assert_eq!(late.sides[0].foul_marks, 0, "from the 31st minute no mark");
        assert_eq!(late.sides[0].sent_off, early.sides[0].sent_off);
        // the frame's no-chance roll 699 sends off until nine are left,
        // and without the save nothing happens; the second side's
        // injuries (900..903) stop at nine men on the pitch
        let second = || {
            let mut m = side(11);
            m.sides[1].men = 11;
            m.sides[1].morale = 100;
            m
        };
        let (mut m, mut bare) = (second(), second());
        let mut random = Random::new(7);
        let mut other = Random::new(7);
        for _ in 0..20_000 {
            chance_for(&mut m, 1, 0.0, &Clock { minute: 60, ..Clock::default() }, Some(&mut records), None, &mut random);
            chance_for(&mut bare, 1, 0.0, &Clock { minute: 60, ..Clock::default() }, None, None, &mut other);
        }
        assert_eq!((m.sides[1].men, m.sides[1].straight_reds, m.bookings), (9, 2, 2));
        assert_eq!((bare.sides[1].men, bare.bookings), (11, 0));
        assert_eq!(m.sides[0], second().sides[0], "the other side stands untouched");
        let on_pitch = |m: &Match, which: usize, records: &Records| pitch_eleven(m, which, records).iter().filter(|&&id| id != 0).count();
        assert!(on_pitch(&m, 1, &records) >= 7, "nine hurt at the least, two sent off");
        // the first side's injuries (FUN_0065cd8a) ask no count: its
        // men go on getting hurt below ten
        let mut first = side(11);
        for _ in 0..20_000 {
            chance_for(&mut first, 0, 0.0, &Clock { minute: 60, ..Clock::default() }, Some(&mut records), None, &mut random);
        }
        assert!(on_pitch(&first, 0, &records) < 7, "{} left", on_pitch(&first, 0, &records));
    }

    /// Roll 699 runs through the side's own club, loaded first
    /// (`FUN_006f6007` at 0x6f642f): a club abroad comes into a fresh slot
    /// and draws its +0x9e there, below 30, before its empty squad finds
    /// nobody to send off.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn roll_699_loads_a_club_abroad_first() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let country = (0..0x50u16)
            .find(|&c| records.countries.abroad(usize::from(c)) != 0 && !matches!(records.countries.kind(usize::from(c)), 1 | 2))
            .expect("a country with clubs abroad");
        let mut m = fixture();
        m.ids = [0, 0, country, 3];
        m.sides[1].men = 11;
        let seed = (0..100_000).find(|&s| Random::new(s).below(1000) == 699).unwrap();
        let mut random = Random::new(seed);
        chance_for(&mut m, 1, 0.0, &Clock { minute: 60, ..Clock::default() }, Some(&mut records), None, &mut random);
        let mut expected = Random::new(seed);
        expected.below(1000);
        expected.below(30);
        assert_eq!(random, expected, "the roll, then the club abroad's +0x9e");
        assert_eq!((m.sides[1].men, m.bookings), (11, 0), "nobody to send off");
    }

    /// The half's break loads both sides' clubs, the first side first
    /// (`FUN_0064987a` at 0x64a0e7 and 0x64a111): each club abroad draws
    /// its +0x9e below 30 there, before the second half's stoppage.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_half_loads_its_clubs_abroad() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let country = (0..0x50u16)
            .find(|&c| records.countries.abroad(usize::from(c)) != 0 && !matches!(records.countries.kind(usize::from(c)), 1 | 2))
            .expect("a country with clubs abroad");
        let mut m = fixture();
        m.ids = [country, 2, country, 3];
        let mut random = Random::new(7);
        half_time_break(&mut m, &mut records, &data, &mut random);
        let mut expected = Random::new(7);
        expected.below(30);
        expected.below(30);
        assert_eq!(random, expected, "each side's club abroad, its +0x9e");
    }

    /// A club abroad's fresh cache slot leaves club +0x8a nought, so its
    /// coach takes the computer's break (`FUN_0064987a`'s
    /// `FUN_0064ab9b(pCVar6, 0, ..)`): side two one down plays 4, 2 and
    /// tier 1 (`FUN_0064b644`) and, no staff in the slot, talks the side
    /// up by ten (`FUN_0064ad03` kind 3).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_club_abroad_takes_the_computers_break() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let country = (0..0x50u16)
            .find(|&c| records.countries.abroad(usize::from(c)) != 0 && !matches!(records.countries.kind(usize::from(c)), 1 | 2))
            .expect("a country with clubs abroad");
        let mut m = fixture();
        m.ids = [0, 0, country, 3];
        m.goals = [1, 0];
        m.sides[1].morale = 100;
        half_time_break(&mut m, &mut records, &data, &mut Random::new(7));
        let s = m.sides[1];
        assert_eq!((s.tilt, s.stance, s.tier, s.morale), (4, 2, 1, 110));
    }

    /// The minute's substitutions load a side with talks left before they
    /// test its assistant (`FUN_0041321d`'s `FUN_0063dd1c`): a club
    /// abroad draws its +0x9e there even when no assistant asks.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_club_abroad_loads_for_the_substitutions() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let country = (0..0x50u16)
            .find(|&c| records.countries.abroad(usize::from(c)) != 0 && !matches!(records.countries.kind(usize::from(c)), 1 | 2))
            .expect("a country with clubs abroad");
        let mut m = fixture();
        m.ids = [0, 0, country, 3];
        m.goals = [0, 2];
        m.sides[0].talk_max = 0;
        (m.sides[1].talk_max, m.sides[1].assistant) = (1, 0);
        let seed = (0..).find(|&s| Random::new(s).below(3) == 0).unwrap();
        let mut expect = Random::new(seed);
        expect.below(3);
        crate::transfer_week::load_abroad(&mut expect);
        let mut r = Random::new(seed);
        substitutions(&mut m, &Clock::default(), false, Some(&mut records), Some(&data), &mut r);
        assert_eq!(r, expect, "the roll in three, then the club abroad's +0x9e");
        assert_eq!(m.sides[1].talks, 0);
    }

    /// A swap's lead in condition (`FUN_006f6c35`) loads both clubs, the
    /// first side first: a club abroad draws its +0x9e there and is
    /// weighed over the fresh slot its load fills.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_swap_weighs_the_club_abroad_afresh() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let country = (0..0x50u16)
            .find(|&c| records.countries.abroad(usize::from(c)) != 0 && !matches!(records.countries.kind(usize::from(c)), 1 | 2))
            .expect("a country with clubs abroad");
        let mut m = fixture();
        m.ids = [0, 1, country, 3];
        m.advantage = 99;
        let mut expect = Random::new(7);
        let mood = crate::transfer_week::load_abroad(&mut expect);
        let home = fielded(&m, 0, &records).expect("the first side's club");
        let abroad = abroad_object(&records, &data, country, 3, mood).expect("the club abroad's slot");
        let lead = ((eleven_condition(&records, &home) - eleven_condition(&records, &abroad)) * 2).clamp(-45, 45) as i16;
        let mut r = Random::new(7);
        reckon_after_swap(&mut m, 0, &records, &data, &mut r);
        assert_eq!(r, expect, "one +0x9e for the club abroad");
        assert_eq!(m.advantage, lead);
    }

    /// A club match's close (`FUN_006f0efd`) loads both clubs before the
    /// result and the grades: a club abroad draws its +0x9e first, then
    /// the first side's men take their grades.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_close_loads_the_club_abroad_before_the_grades() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let country = (0..0x50u16)
            .find(|&c| records.countries.abroad(usize::from(c)) != 0 && !matches!(records.countries.kind(usize::from(c)), 1 | 2))
            .expect("a country with clubs abroad");
        let mut m = fixture();
        m.ids = [0, 0, country, 3];
        let eleven = records.team(0, 0).unwrap().lineup();
        m.sides[0].entries[..11].copy_from_slice(&eleven[..11]);
        crate::random::record(true);
        let site = |f: &dyn Fn(&mut Random)| {
            crate::random::record(true);
            f(&mut Random::new(1));
            let at = crate::random::recorded()[0].at;
            (at.file(), at.line())
        };
        let load = site(&|r| {
            crate::transfer_week::load_abroad(r);
        });
        let grade = site(&|r| {
            match_grade(9, 9, 1, 1, r);
        });
        crate::random::record(true);
        close_match(&mut m, 90, &mut records, None, None, &mut Random::new(7));
        let draws = crate::random::recorded();
        crate::random::record(false);
        let sites: Vec<_> = draws.iter().map(|d| (d.at.file(), d.at.line())).collect();
        assert_eq!(sites.first(), Some(&load), "the club abroad's +0x9e first");
        assert_eq!(sites.iter().filter(|&&s| s == load).count(), 1, "one load a club abroad");
        assert_eq!(sites.get(1), Some(&grade), "the first side's grades behind it");
    }

    /// A man sent off leaves his place in the formation empty, and the
    /// side's strengths and lines are summed anew over the ten left
    /// before the next minute rates them (`FUN_0065b894`'s
    /// `FUN_006f6c20`); the marks and the lead in condition follow, the
    /// club's record keeps its eleven.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_sending_off_lowers_the_sides_strengths() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        let team = records.team(0, 0).unwrap();
        let (full, _) = side_parts(&data, &records, team, m.bonus[0], None);
        m.sides[0].strengths = full;
        let man = team.lineup()[6];
        assert!(man != 0);
        book_in(&mut m.sides[0].sent_off, man);
        reckon_after_red(&mut m, 0, &records, &data);
        let left = fielded(&m, 0, &records).unwrap();
        assert_eq!((left.lineup()[6], left.lineup().iter().filter(|&&id| id == 0).count()), (0, 1), "his place empties");
        assert_eq!(records.team(0, 0).unwrap().lineup()[6], man);
        let (ten, lines) = side_parts(&data, &records, &left, m.bonus[0], Some(&m.sides[0].booked));
        assert_eq!((m.sides[0].strengths, m.sides[0].lines), (ten, lines));
        assert!(ten.iter().map(|&v| i32::from(v)).sum::<i32>() < full.iter().map(|&v| i32::from(v)).sum::<i32>());
    }
    /// A man hurt off whom the record still names — a stand anew lays
    /// its men gone off into the places it leaves empty — stands in no
    /// place of the club on the pitch (+0xa9a, `FUN_0065c8b1`), so the
    /// side's shooting (`FUN_006fad6c`) counts him no more.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_man_hurt_off_stands_in_no_place() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        let team = records.team(0, 0).unwrap();
        let man = team.lineup()[9];
        assert!(man != 0);
        book_in(&mut m.sides[0].injured, man);
        let left = fielded(&m, 0, &records).unwrap();
        assert_eq!((left.lineup()[9], left.lineup().iter().filter(|&&id| id == 0).count()), (0, 1), "his place empties");
        let mut ten = team.clone();
        ten.set_lineup(team.lineup().map(|id| if id == man { 0 } else { id }));
        assert_eq!(shot_strength(&data, &records, &left), shot_strength(&data, &records, &ten));
        assert_eq!(records.team(0, 0).unwrap().lineup()[9], man, "the record keeps him");
    }

    /// A second yellow re-reckons the side over the ten left as the
    /// straight red does (`FUN_0065a6b0`'s tail: `FUN_006f794a` twice,
    /// `FUN_006f6c20`, `FUN_006f6c35`); without the data the strengths
    /// stand.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_second_yellow_lowers_the_sides_strengths() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        m.sides[0].men = 11;
        let team = records.team(0, 0).unwrap();
        let (full, _) = side_parts(&data, &records, team, m.bonus[0], None);
        m.sides[0].strengths = full;
        for &id in team.lineup().iter().take(11).filter(|&&id| id != 0).take(LEDGER_SLOTS) {
            book_in(&mut m.sides[0].booked, id);
        }
        let (mut plain, mut random) = (m.clone(), Random::new(3));
        booking(&mut plain, 0, &records, None, &Clock { minute: 10, ..Clock::default() }, &mut random.clone());
        booking(&mut m, 0, &records, Some(&data), &Clock { minute: 10, ..Clock::default() }, &mut random);
        let off = m.sides[0].sent_off[0];
        assert!(off != 0 && m.sides[0].booked.contains(&off), "a cautioned man goes off");
        assert_eq!((m.sides[0].men, plain.sides[0].strengths), (10, full));
        let (ten, lines) = side_parts(&data, &records, &fielded(&m, 0, &records).unwrap(), m.bonus[0], Some(&m.sides[0].booked));
        assert_eq!((m.sides[0].strengths, m.sides[0].lines), (ten, lines));
        assert!(ten.iter().map(|&v| i32::from(v)).sum::<i32>() < full.iter().map(|&v| i32::from(v)).sum::<i32>());
    }

    /// A man sent off marks his club without the 0x80 (`FUN_004131b0`
    /// with nought): the frame's pass brings nobody on but stands the
    /// formation anew over the ten left (`FUN_004145c7`'s `FUN_0042ef3b`),
    /// his name kept in an empty place; and the half lays the side's
    /// parts over the formation as it stands, not over the record's
    /// eleven (`FUN_0064987a`'s `FUN_006f6c20`).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_man_sent_off_stays_out_of_the_formation_and_the_half() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        (m.sides[0].men, m.sides[0].talk_max) = (11, 3);
        let team = records.team(0, 0).unwrap().clone();
        assert_eq!(team.humans()[0], 0, "a computer club");
        let man = team.lineup()[6];
        book_in(&mut m.sides[0].booked, man);
        let eleven = pitch_eleven(&m, 0, &records);
        book_card(&mut m, 0, man, &eleven, 2, true, 10);
        assert_eq!(m.cards, [CARD_MARK, 0], "the second yellow marks his club");
        m.sides[0].shooters = side_shooters(&data, &records, &team);
        let clock = Clock { minute: 30, ..Clock::default() };
        pass_on_marks(&mut m, &clock, Some(&mut records), Some(&data), &mut Random::new(1));
        let after = records.team(0, 0).unwrap();
        assert_eq!((m.cards, m.sides[0].talks), ([0, 0], 0), "nobody comes on");
        assert!(after.lineup().contains(&man) && !pitch_eleven(&m, 0, &records).contains(&man));
        assert_eq!(pitch_eleven(&m, 0, &records).iter().filter(|&&id| id == 0).count(), 1, "ten stand");
        let ten = fielded(&m, 0, &records).unwrap();
        assert_eq!(m.sides[0].shot_pwr, shot_strength(&data, &records, &ten));
        half_time_break(&mut m, &mut records, &data, &mut Random::new(1));
        let ten = fielded(&m, 0, &records).unwrap();
        let laid = side_parts(&data, &records, &ten, m.bonus[0], Some(&m.sides[0].booked));
        assert_eq!((m.sides[0].strengths, m.sides[0].lines), laid);
        let whole = side_parts(&data, &records, records.team(0, 0).unwrap(), m.bonus[0], Some(&m.sides[0].booked));
        assert_ne!(laid.0, whole.0, "the half leaves him out");
    }

    /// The kick-off clears what the men's last match left on them
    /// (`FUN_006f7af1`) and takes their form; the match's end books this
    /// one: a starter's whole ninety, a cautioned man's bit, a man who
    /// came on in the sixtieth minute his thirty and his kind.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_kick_off_clears_the_last_match_and_the_end_books_this_one() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let squad = records.team(0, 0).unwrap().players();
        let eleven = records.team(0, 0).unwrap().lineup();
        let on = *squad.iter().find(|id| !eleven.contains(id)).unwrap();
        for &id in &squad {
            let p = records.player_mut(id).unwrap();
            p.set_match_bits(CAUTIONED | STARTED);
            p.set_minutes(77);
            p.set_grade(9);
        }
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        kick_off_reset(&m, &mut records, false);
        for &id in &squad {
            let p = records.player(id).unwrap();
            let clean = if p.suspension() == 0 { UNSUSPENDED } else { 0 };
            assert_eq!((p.match_bits(), p.minutes(), p.grade()), (clean, 0, 0), "man {id}");
            assert_eq!(i32::from(p.last_form()), statistics::form_today(p), "man {id}");
        }
        m.sides[0].started = eleven;
        m.sides[0].stood[0] = (on, 3, 60, 7);
        m.sides[0].booked[0] = eleven[1];
        match_bytes(&m, &mut records);
        let p = |id: u16| records.player(id).unwrap();
        assert_eq!((p(eleven[0]).match_bits() & !UNSUSPENDED, p(eleven[0]).minutes()), (STARTED, 90));
        assert_eq!(p(eleven[1]).match_bits() & !UNSUSPENDED, STARTED | CAUTIONED);
        assert_eq!((p(on).match_bits() & !UNSUSPENDED, p(on).minutes(), p(on).get::<u8>(PLAYED_KIND)), (3, 30, 7));
    }

    /// What else a match leaves on its men, as the round trip's week
    /// showed the original's: a marked match's break lays each player's
    /// first half in the grade's high nibble and the close ors its own
    /// below; the doping control's pick stays among the bits; a man sent
    /// off counts it among his honours; and the big chance's keeper is the
    /// one the formation holds at the chance.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_match_keeps_its_half_grades_its_pick_its_reds_and_its_keeper() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let team = records.team(0, 0).unwrap();
        let (eleven, bench) = (team.lineup(), team.bench());
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        kick_off_reset(&m, &mut records, false);
        for &id in &eleven {
            let p = records.player_mut(id).unwrap();
            p.set_match_bits(p.match_bits() | STARTED);
        }
        m.sides[0].started = eleven;
        m.sides[0].entries[..11].copy_from_slice(&eleven);
        // seven in tenths over five, and a byte the walk never marked
        m.sides[0].grades[0] = GRADE_STOOD | 0x23;
        m.sides[0].grades[1] = 0x23;
        let grade = |records: &Records, id: u16| records.player(id).unwrap().grade();
        half_time_grades(&m, &mut records);
        assert!(eleven.iter().all(|&id| grade(&records, id) == 0), "a plain match keeps no half");
        m.nat_bits = 1;
        half_time_grades(&m, &mut records);
        assert_eq!((grade(&records, eleven[0]), grade(&records, eleven[1])), (0x70, 0));
        let kickoff: Vec<(u16, i32)> = eleven.iter().map(|&id| (id, 10)).collect();
        post_match_grades(&m, 0, &kickoff, &mut records, &mut Random::new(1));
        assert_eq!(grade(&records, eleven[0]), 0x77, "the close ors its grade below the half's");

        let picked = eleven[2];
        records.player_mut(picked).unwrap().set_match_bits(STARTED | crate::doping_control::PICKED);
        m.sides[0].stood[0] = (eleven[3], STARTED | SECOND_YELLOW, 50, 0);
        m.sides[0].stood[1] = (eleven[4], STARTED | STRAIGHT_RED, 20, 0);
        let before: Vec<[u8; 14]> = eleven.iter().map(|&id| records.player(id).unwrap().honours()).collect();
        match_bytes(&m, &mut records);
        let p = |id: u16| records.player(id).unwrap();
        assert_ne!(p(picked).match_bits() & crate::doping_control::PICKED, 0, "the pick stays on him");
        for (k, &id) in eleven.iter().enumerate() {
            let mut want = before[k];
            match k {
                3 => want[YELLOW_RED_HONOUR] += 1,
                4 => want[RED_HONOUR] += 1,
                _ => {}
            }
            assert_eq!(p(id).honours(), want, "man {id}");
        }

        // the first side's big chance faces the second's keeper, and the
        // second side's the keeper of the first's formation as it stands
        m.sides[1].entries[0] = 61;
        assert_eq!(foe_keeper(&m, 0, None), 61);
        assert_eq!(foe_keeper(&m, 1, Some(&records)), eleven[0]);
        let on = *bench.iter().find(|&&id| id != 0).unwrap();
        let mut swapped = eleven;
        swapped[0] = on;
        records.team_mut(0, 0).unwrap().set_lineup(swapped);
        assert_eq!(foe_keeper(&m, 1, Some(&records)), on, "the keeper who came on");
        m.sides[0].sent_off[0] = on;
        assert_eq!(foe_keeper(&m, 1, Some(&records)), 0, "a keeper sent off leaves his place empty");
    }

    /// A keeper sent off with a keeper on the bench and a substitution
    /// left (`FUN_004145c7` with no man gone): the eleven's weakest field
    /// man goes off (`FUN_00414cb2`, `FUN_00414b75`), his place left
    /// empty, and the bench's keeper comes on into goal.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_keeper_sent_off_brings_the_bench_keeper_for_a_field_man() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let team = records.team(0, 0).unwrap().clone();
        let squad = team.players();
        let keeper = squad.iter().copied().find(|&id| !team.lineup().contains(&id) && records.player(id).is_some_and(|p| p.positions()[0] == world::GOALKEEPER)).unwrap();
        let mut bench = team.bench();
        bench[6] = keeper;
        records.team_mut(0, 0).unwrap().set_bench(bench);
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        (m.sides[0].men, m.sides[0].talk_max, m.sides[0].assistant, m.sides[0].talks) = (11, 3, 1, 0);
        let eleven: [u16; 11] = pitch_eleven(&m, 0, &records).try_into().unwrap();
        let weakest = weakest_field(&m, 0, &eleven, &records, &data, false);
        assert!(weakest != 0);
        let (off, gone) = (eleven[weakest], eleven[0]);
        book_in(&mut m.sides[0].sent_off, gone);
        mark_sent_off(&mut m.sides[0], gone, STRAIGHT_RED, 40);
        m.sides[0].men -= 1;
        m.cards[0] = CARD_MARK;
        let clock = Clock { minute: 40, ..Clock::default() };
        pass_on_marks(&mut m, &clock, Some(&mut records), Some(&data), &mut Random::new(1));
        let now = pitch_eleven(&m, 0, &records);
        assert_eq!(now[0], keeper, "the bench's keeper in goal");
        assert!(!now.contains(&off) && now.iter().filter(|&&id| id != 0).count() == 10, "the field man's place empty");
        assert!(m.sides[0].stood.iter().any(|e| e.0 == off && e.1 & 4 != 0), "the field man goes off");
        assert_eq!((m.sides[0].talks, records.team(0, 0).unwrap().bench()[6]), (1, 0));
    }

    /// The kick-off's parts toll a man the record still shows cautioned
    /// from his last match (`FUN_006f7b67`: `FUN_006f6c20` before the
    /// squad's reset `FUN_006f7af1`); the parts laid anew mid-match toll
    /// only this match's cautions.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn a_stale_caution_weighs_only_at_kick_off() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let team = records.team(0, 0).unwrap().clone();
        let man = team
            .lineup()
            .iter()
            .take(11)
            .copied()
            .find(|&id| id != 0 && records.player(id).is_some_and(|p| p.traits()[1] & 1 == 0 && p.traits()[0] & 9 == 0))
            .unwrap();
        for &id in team.lineup().iter().take(11).filter(|&&id| id != 0) {
            let p = records.player_mut(id).unwrap();
            p.set_match_bits(p.match_bits() & !CAUTIONED);
        }
        let clean = side_parts(&data, &records, &team, 0, None);
        assert_eq!(side_parts(&data, &records, &team, 0, Some(&[])), clean);
        let p = records.player_mut(man).unwrap();
        p.set_match_bits(p.match_bits() | CAUTIONED);
        let stale = side_parts(&data, &records, &team, 0, None);
        let sum = |s: &[i16; 5]| s.iter().map(|&v| i32::from(v)).sum::<i32>();
        assert!(sum(&stale.0) < sum(&clean.0), "the kick-off tolls the record's caution");
        assert_eq!(side_parts(&data, &records, &team, 0, Some(&[])), clean, "mid-match the reset bit is gone");
        assert_eq!(side_parts(&data, &records, &team, 0, Some(&[man])), stale, "this match's caution tolls");
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn rolls_900_to_903_injure_a_man() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        // the kinds' rows stand as the exe holds them
        let exe = a3_files::exe::Exe::open(&game.join("anstoss3.exe")).unwrap();
        let rows = exe.bytes(0x8ac340, 10 * 0x44).unwrap();
        for (k, row) in rows.chunks(10).enumerate() {
            assert_eq!((row[0], row[1], row[5]), (INJURY_RECURS[k], INJURY_DAYS[k], INJURY_WEIGHTS[k]), "kind {k}");
        }
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [0, 0, 0, 1];
        m.sides[0].men = 11;
        let eleven = pitch_eleven(&m, 0, &records);
        let list = injury_candidates(&eleven, &records);
        for (slot, &id) in eleven.iter().enumerate() {
            let n = list.iter().filter(|&&s| usize::from(s) == slot).count();
            assert!(id == 0 || (5..=0x13).contains(&n), "place {slot}: {n}");
        }
        // a lingering knock comes back on about half the throws, a row's
        // byte 2 as the worse kind
        let id = eleven[0];
        crate::medical::injure_for(&mut records, id, 3);
        for (kind, back) in [(3u8, 3u8), (9, 10), (0x1d, 0x1e)] {
            records.player_mut(id).unwrap().set_injury_kind(kind);
            let p = records.player(id).unwrap();
            assert_eq!(lingering(&records, p).1, INJURY_RECURS[usize::from(kind)]);
            let again = (0..400).filter(|&s| injury_kind(&records, p, 0, &mut Random::new(s)) == back).count();
            assert!((150..260).contains(&again), "kind {kind}: {again}");
        }
        // the spared kinds come up less for a club with the flag bit 2
        let p = records.player(eleven[1]).unwrap();
        let spared = |flags| (0..3000).filter(|&s| SPARED_KINDS.contains(&injury_kind(&records, p, flags, &mut Random::new(s)))).count();
        assert!(spared(2) * 2 < spared(0), "{} {}", spared(2), spared(0));
        // the man takes the kind from today for a day at least
        let (man, kind) = injury(&mut m, 0, 30, &mut records, &mut Random::new(5)).unwrap();
        assert!(eleven.contains(&man));
        let p = records.player(man).unwrap();
        assert!(matches!(kind, 1..=0x3d | 0x43));
        assert_eq!((p.injury_kind(), p.injured_on()), (kind, records.globals.day()));
        assert!(1 <= crate::load::days_to(&records.globals, p.injured_to()));
        // he goes off, and the computer's coach brings the bench's man
        // on into his place as the frame passes the mark on
        let place = eleven.iter().position(|&id| id == man).unwrap();
        assert_eq!((pitch_eleven(&m, 0, &records)[place], m.cards[0]), (0, CARD_MARK | CARD_RED));
        let data = crate::data::Data::load(&game).unwrap();
        let mut gone = m.clone();
        (gone.sides[0].talk_max, gone.sides[0].assistant, gone.sides[0].talks) = (3, 1, 0);
        let bench = records.team(0, 0).unwrap().bench();
        let clock = Clock { minute: 30, ..Clock::default() };
        gone.sides[0].shooters = side_shooters(&data, &records, &records.team(0, 0).unwrap());
        assert_eq!(standing_shooters(&gone, 0, &records)[place].id, 0, "his place stands empty");
        pass_on_marks(&mut gone, &clock, Some(&mut records), Some(&data), &mut Random::new(1));
        let on = pitch_eleven(&gone, 0, &records)[place];
        assert!(on != 0 && on != man && bench.contains(&on), "the bench's man {on} comes on");
        // and he stands among the shot's possible scorers in that place
        let shooter = standing_shooters(&gone, 0, &records)[place];
        assert_eq!((shooter.id, shooter.spot), (on, gone.sides[0].shooters[place].spot));
        assert!(0 < shooter.rating);
        assert_eq!((gone.sides[0].talks, gone.sides[0].came_on.contains(&on), gone.cards), (1, true, [0, 0]));
        // the frame's rolls 900..903 injure a man now and then; without
        // the save nothing happens
        let mut fresh = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let hurt = |records: &Records| {
            eleven.iter().filter(|&&id| id != 0 && records.player(id).unwrap().injured_on() == records.globals.day()).count()
        };
        assert_eq!(hurt(&fresh), 0);
        let mut random = Random::new(9);
        for _ in 0..3000 {
            // a side with nine men on the pitch or fewer is hurt no more
            (m.sides[0].injured, m.sides[0].sent_off) = ([0; LEDGER_SLOTS], [0; LEDGER_SLOTS]);
            chance_for(&mut m, 0, 0.0, &Clock { minute: 60, ..Clock::default() }, Some(&mut fresh), None, &mut random);
        }
        assert!(0 < hurt(&fresh));
    }

    /// The open play's injury window as the walk lays it (+0x462/+0x463):
    /// a side's candidates in tens, the ground's owner a tenth wider on a
    /// pitch worn past twenty — on A the rolls 9000 to 9011 for eleven men
    /// unhurt, never 8999.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_walk_lays_each_sides_injury_window() {
        use a3_files::an3::Save;
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let mut records = Records::from_save(Save::read(&game.join("saves/A.an3")).unwrap()).unwrap();
        let mut m = fixture();
        m.ids = [14, 2, 14, 3];
        (m.home_nation, m.home_id) = (14, 2);
        let lists = [0, 1].map(|w| injury_candidates(&pitch_eleven(&m, w, &records), &records).len());
        let set_wear = |records: &mut Records, wear: u8| {
            let mut subs = crate::stadium::subs(records, 14, 2).unwrap();
            subs[0].set_wear(wear);
            crate::stadium::store(records, 14, 2, &subs);
        };
        set_wear(&mut records, WORN_PITCH);
        injury_windows(&mut m, &records);
        assert_eq!(m.injury_window, lists.map(|n| (n / 10) as u8));
        set_wear(&mut records, WORN_PITCH + 1);
        injury_windows(&mut m, &records);
        assert_eq!(m.injury_window, [(lists[0] / 10 * 11 / 10) as u8, (lists[1] / 10) as u8]);
        (m.home_nation, m.home_id) = (14, 3);
        injury_windows(&mut m, &records);
        assert_eq!(m.injury_window, lists.map(|n| (n / 10) as u8), "only the ground's owner");
    }

    /// The kick-off's bonus against a man's salary: the row's nought
    /// leaves every paid man at 96 % and an unpaid one whole, a bonus of
    /// one and a half units at 98, two whole, and past fifty his part at
    /// 112.
    #[test]
    fn the_bonus_bends_a_mans_part_by_his_salary() {
        assert_eq!(bonus_percent(0, 300), 96);
        assert_eq!(bonus_percent(0, 0), 100);
        assert_eq!(bonus_percent(15 * 300, 300), 98);
        assert_eq!(bonus_percent(20 * 300, 300), 100);
        assert_eq!(bonus_percent(31 * 300, 300), 103);
        assert_eq!(bonus_percent(501 * 300, 300), 112);
    }

    /// The original's trace of a season's days (the oracle's
    /// `runs/season`, its dumps a day apart and `draws.bin` from the
    /// start): between one dump's generator and the next lies the day's
    /// pre-match walk, and in its fifth loop the kick-off's slack throws
    /// (`FUN_006f6fc7`, return addresses 0x6f7469.. for the first side,
    /// 0x6f757a.. for the second) name each favourite by more than forty
    /// or twenty, the clubs' tactics (`FUN_0042c1aa`, 0x6f007e and
    /// 0x6f009d) parting the matches. On every league day whose row holds
    /// only the leagues the day lists, the replica's kick-off over the
    /// dump's records, the row lined up first, names the original's
    /// favourite — or none — match by match: 611 of 612 over ten days,
    /// the one apart a second side 22 ahead on the day.
    /// Whether the generator throws the trace's next draws — as many as
    /// leave a chance coincidence below one in 2^48.
    fn fits(r: &Random, next: &[(u32, u32, u32, u32)]) -> bool {
        let (mut r, mut odds) = (r.clone(), 0.0f64);
        for d in next {
            if odds > 48.0 {
                return true;
            }
            if r.below(d.1) != d.2 {
                return false;
            }
            odds += f64::from(d.1).log2();
        }
        true
    }

    /// The human's league matches of the oracle's season run open each
    /// duel as the original: in every stretch between two dumps over
    /// which the human's league played its next matchday, from open
    /// play's kind throw (`FUN_006f562b`, 0x6f5aef for the first side's
    /// chance, 0x6f5d97 for the second's) the replica's opening over the
    /// first dump's records, the human's game kicked off, throws what the
    /// trace throws next — the text's hundred, the variant's three, the
    /// offside trap's thousand, the lanes' sum out of the kick-off's line
    /// shorts, the second lane's coin and the scene's length, and for the
    /// open attack its men taking their places in the scene — the order
    /// of the eleven, their hundreds, the orders of five and ten, the
    /// neighbours' throws and the empty scene cell's pick, then the
    /// defender's order of eleven, their hundreds and the spare men's
    /// throws, and the open attack's steps — each move's throw and its
    /// cell's, the blocks its descent chose and the turn to the state and
    /// scene they name, the shot's quality and block and the goal its
    /// block books, up to what waits (the foul's decision, a new pass) —,
    /// the men's parts entered by the throws the walk's sixth loop drew
    /// for the human's match: 103 of 181, 59 of them past their first
    /// step, 14 through the shot and 10 to a goal, the match day's
    /// computer passing and the human's eleven taken from the dump after
    /// it, his marks from the dump before (the match clears them), the
    /// minute's rated strengths the shot reads from the trace's shot. 20
    /// more place their men as the original and part in their steps,
    /// throwing their first step's cell or block over another sum — a
    /// cell's score a thousand of a part apart, the parts reckoned from
    /// the dump before the day — or a later step's after a tackle or a
    /// run moved the men otherwise than the original (not decoded). 27 throw the lanes over another sum —
    /// the original reckons the line shorts again at half time, the
    /// talks and the substitutions (`FUN_006f6c20`'s callers), the
    /// replica keeps the kick-off's — and 22 lack a man, of either side,
    /// the match sent off or hurt; all are counted apart.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_marked_chances_open_their_duels_as_the_original() {
        use a3_files::an3::Save;
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle season run among the saves: ANSTOSS3_ORACLE is not set");
            return;
        };
        let runs = std::path::PathBuf::from(oracle).join("runs");
        let Ok(trace) = std::fs::read(runs.join("draws.bin")) else {
            eprintln!("no oracle season trace among the saves");
            return;
        };
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let u32_at = |r: &[u8], at: usize| u32::from_le_bytes(r[at..at + 4].try_into().unwrap());
        let draws: Vec<(u32, u32, u32, u32)> = trace
            .chunks_exact(48)
            .filter(|r| r[12] == 0 && u32_at(r, 4) >= 2)
            .map(|r| (u32_at(r, 0), u32_at(r, 4), u32_at(r, 8), u32_at(r, 16)))
            .collect();
        let chance = |d: &(u32, u32, u32, u32)| (d.0 == 0x6f5aef || d.0 == 0x6f5d97) && d.1 == 0xc9;
        // the human's next league game in a dump, and how far his league is
        let next_game = |records: &Records| {
            let (country, number) = statistics::human_clubs(records)[0];
            let (c, n) = (u16::from(country), number as u16);
            let league = crate::opponent::League::of(records, c, records.team(c, n)?.level())?;
            let ids = league.open_games().into_iter().map(|(h, a, _)| [c, league.team(h) as u16, c, league.team(a) as u16]).find(|ids| ids[1] == n || ids[3] == n)?;
            Some((ids, league.played()))
        };
        let (mut chances, mut agreed, mut drifted, mut short, mut defended, mut from) = (0, 0, 0, 0, 0, 0);
        let (mut stepped, mut onward, mut scored) = (0, 0, 0);
        let (mut shot, mut goals, mut passed) = (0, 0, 0);
        let mut last: Option<(usize, (i64, i64), Records)> = None;
        for day in 63..=139u16 {
            let Ok(dump) = Save::read(&runs.join(format!("season/day-{day:03}.an3"))) else { break };
            let word = |name: &str| i64::from(i32::from_le_bytes(dump.block(name).unwrap().data[..4].try_into().unwrap()));
            let state = (word("0x89dcc0"), word("0x89dcc4"));
            let Some(start) = (from..draws.len().saturating_sub(8)).find(|&i| fits(&Random::from_state(state.0, state.1), &draws[i..])) else {
                last = None;
                continue;
            };
            from = start;
            let records = Records::from_save(dump).unwrap();
            let played = next_game(&records).map(|g| g.1);
            let Some((at, state, mut before)) = last.replace((start, state, records)) else { continue };
            let Some((ids, was)) = next_game(&before) else { continue };
            if played != Some(was + 1) || !draws[at..start].iter().any(chance) {
                continue;
            }
            let mut row = [Match::default()];
            row[0].ids = ids;
            (row[0].home_nation, row[0].home_id) = (ids[0] as u8, ids[1]);
            line_up_row(&row, &mut before, &data);
            // what the match day set before the kick-off and the dump
            // after it keeps: the computer clubs' passing and hardness
            // their tactics threw (FUN_0042c1aa), the human's eleven and
            // their spots his co-trainer lined up — the harness runs
            // neither
            let after = &last.as_ref().unwrap().2;
            for w in 0..2 {
                let (c, n) = (ids[w * 2], ids[w * 2 + 1]);
                let Some(kept) = after.team(c, n) else { continue };
                let (passing, hardness, eleven, spots) = (kept.passing(), kept.hardness(), kept.lineup(), kept.spots());
                let human = kept.humans()[0] != 0;
                let team = before.team_mut(c, n).unwrap();
                if human {
                    team.set_lineup(eleven);
                    team.set_spots(spots);
                } else {
                    team.set_passing(passing);
                    team.set_hardness(hardness);
                }
            }
            // a man of the eleven the match sent off or hurt, whom the
            // frame keeps on the pitch
            let taken_off = |which: usize| {
                let (c, n) = (ids[which * 2], ids[which * 2 + 1]);
                let eleven = [&before, after].map(|r| r.team(c, n).map_or([0; 11], |t| t.lineup()));
                eleven.as_flattened().iter().filter(|&&id| id != 0).any(|&id| {
                    let (was, now) = (before.player(id), after.player(id));
                    was.zip(now).is_some_and(|(was, now)| {
                        (was.sent_off_on(), was.injured_on()) != (now.sent_off_on(), now.injured_on())
                    })
                })
            };
            let taken_off = [taken_off(0), taken_off(1)];
            // the human's defence: the trace shows a marker fewer taking
            // his place and a spare man's throw fewer than the replica's,
            // which mostly even out (not decoded)
            let human = |which: usize| after.team(ids[which * 2], ids[which * 2 + 1]).is_some_and(|t| t.humans()[0] != 0);
            let defending = [human(0), human(1)];
            let mut m = row[0];
            kick_off_strengths(&mut m, &before, &data, &mut Random::new(1));
            // the referee the pre-match walk books (`marked_referee`):
            // the dump holds his booking, so it draws nothing
            marked_referee(&mut m, &mut before, &mut Random::new(1));
            // the men entered with their parts, by the throws the human's
            // match draws in the walk's sixth loop after its report's
            // station (0x6fc8c6..), one a listed man (0x658cfb..)
            let station = |d: &(u32, u32, u32, u32)| (0x6fc8c6..0x6fc9dc).contains(&d.0);
            let man = |d: &(u32, u32, u32, u32)| (0x658cfb..0x658fb2).contains(&d.0);
            let Some(s) = (at..start).find(|&i| station(&draws[i])) else {
                eprintln!("day {}: no station's throw before the human's men", day - 1);
                continue;
            };
            let men: Vec<u32> = draws[s..start].iter().skip_while(|d| station(d)).take_while(|d| man(d)).map(|d| d.2).collect();
            let mut throws = men.iter().copied();
            let mut listed = 0;
            enter_men(&mut m, &before, &data, &mut || {
                listed += 1;
                throws.next().unwrap_or(0)
            });
            if listed != men.len() {
                eprintln!("day {}: {listed} men listed, the original's {}", day - 1, men.len());
            }
            for w in 0..2 {
                let Some(t) = before.team(ids[w * 2], ids[w * 2 + 1]) else { continue };
                for spot in t.spots() {
                    assert_eq!(duel::position(spot), usize::from(data.rules.pitch.position((spot[0], spot[1]))));
                }
            }
            let mut r = Random::from_state(state.0, state.1);
            for i in at..start {
                let d = draws[i];
                assert_eq!(r.below(d.1), d.2, "day {} draw {i} out of step", day - 1);
                let Some(kind) = chance(&d).then(|| duel::kind_of(d.2)).flatten() else { continue };
                let first = d.0 == 0x6f5aef;
                // the minute's rated strengths the shot reads
                // (`FUN_0040b8c9`), which the harness reckons at the
                // kick-off alone — the minute's morale, stances and men
                // move them —: the chance's first shot in the trace names
                // them, the attack's shot by its first throw's range (its
                // branch for the second side at 0x40bbb2) and the
                // defender's hold by its second's
                let next = (i + 1..draws.len()).find(|&j| chance(&draws[j])).unwrap_or(draws.len());
                if let Some(at) = (i + 1..next.saturating_sub(1)).find(|&j| draws[j].0 == 0x40ba0d || draws[j].0 == 0x40bbb2) {
                    let att = usize::from(draws[at].0 == 0x40bbb2);
                    m.sides[1 - att].rated[1] = draws[at + 1].1 as i16;
                    let range = |r4: i16| {
                        let mut probe = m;
                        probe.sides[att].rated[4] = r4;
                        crate::random::record(true);
                        shot_quality(&probe, att, &mut Random::new(1));
                        let first = crate::random::recorded().first().map(|x| x.range);
                        crate::random::record(false);
                        first
                    };
                    if let Some(r4) = (0..4000).find(|&r4| range(r4) == Some(draws[at].1)) {
                        m.sides[att].rated[4] = r4;
                    }
                }
                let mut placing = m;
                let was = m.goals;
                crate::random::record(true);
                duel::scene(&mut placing, &Clock::default(), first, kind, Some(&before), &mut r.clone());
                let placed = crate::random::recorded().len();
                crate::random::record(true);
                let d = duel::duel(&mut m, &Clock::default(), first, kind, Some(&mut before), None, data.texts.as_ref(), &mut r.clone());
                let ours: Vec<(u32, u32)> = crate::random::recorded().iter().map(|x| (x.range, x.result)).collect();
                crate::random::record(false);
                let theirs: Vec<(u32, u32)> = draws[i + 1..i + 1 + ours.len()].iter().map(|x| (x.1, x.2)).collect();
                // the lanes' throw follows the thousand
                let lanes = ours.iter().position(|x| x.0 == 1000).unwrap() + 1;
                assert_eq!(ours[..lanes], theirs[..lanes], "day {} draw {i}: the duel's head", day - 1);
                chances += 1;
                // the shot's pick (`FUN_00736cd1`)
                let picked = draws[i + 1..i + 1 + ours.len()].iter().any(|x| (0x736cd1..0x736dab).contains(&x.0));
                if ours[lanes].0 != theirs[lanes].0 {
                    drifted += 1;
                } else if ours == theirs {
                    agreed += 1;
                    stepped += usize::from(d.handed.is_some() && d.chosen.is_some());
                    onward += usize::from(d.steps > 1);
                    shot += usize::from(picked);
                    goals += usize::from(m.goals != was);
                    passed += usize::from(d.passes > 1);
                } else if ours[..placed] == theirs[..placed] && ours.get(placed).map(|x| x.0) == theirs.get(placed).map(|x| x.0) {
                    scored += 1;
                } else if taken_off.contains(&true) {
                    short += 1;
                } else if defending[usize::from(first)] {
                    defended += 1;
                } else {
                    let at = ours.iter().zip(&theirs).position(|(a, b)| a != b).unwrap_or(0);
                    eprintln!("day {} draw {i} kind {kind:#x} first {first} ids {ids:?}: from {at} ours {:?}, theirs {:?}", day - 1, &ours[at..], &theirs[at..]);
                }
            }
        }
        eprintln!("{agreed} of {chances} marked chances open as the original's, {stepped} of them through their steps' moves, cells, the blocks their descents chose and their turns, {onward} past their first step, {shot} through the shot, {goals} to a goal, {passed} on into a set piece's new pass; {scored} part in their steps, {drifted} on line shorts the match moved, {short} a man short, {defended} parting against the human's defence");
        assert!(chances >= 150, "only {chances} marked chances in the trace");
        assert_eq!(agreed + scored + drifted + short + defended, chances);
        assert!(shot * 8 >= agreed, "only {shot} of {agreed} chances shoot as the original's");
        assert!(goals * 20 >= agreed, "only {goals} of {agreed} chances book a goal as the original's");
        assert!(0 < passed, "no chance runs on into a set piece's new pass as the original's");
        assert!(stepped * 2 >= agreed, "only {stepped} of {agreed} chances step as the original's");
        assert!(onward * 2 >= agreed, "only {onward} of {agreed} chances turn on past their first step");
        assert!(scored * 8 <= chances, "{scored} chances part in their steps");
        assert!(defended * 20 <= chances, "{defended} chances against the human's defence part");
        assert!((agreed + scored) * 4 >= (chances - short) * 3);
    }

    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_kick_off_names_the_originals_favourites() {
        let Some((data, draws, traced)) = traced_days() else { return };
        let kick = |c: u32| (0x6f6fc7..0x6f791a).contains(&c);
        let tactic = |above: u32| above == 0x6f007e || above == 0x6f009d;
        let (mut days, mut matches, mut agreed) = (0, 0, 0);
        for TracedDay { day, start, end, records, row, .. } in traced {
            let (mut records, mut row) = (records, row);
            // the day's fifth loop: from its first throw or tactic on,
            // as long as only those come
            let Some(first) = (start..end).find(|&i| kick(draws[i].0) || tactic(draws[i].3)) else {
                continue;
            };
            let span: Vec<_> = draws[first..].iter().take_while(|d| kick(d.0) || tactic(d.3)).collect();
            // the original's matches in order, each its favourite — the
            // side and whether by forty — or none: a match closes with its
            // clubs' tactics, three throws a computer side
            let mut theirs: Vec<Option<(usize, bool)>> = Vec::new();
            let (mut open, mut last, mut run) = (false, 0u32, 0);
            for d in &span {
                let fresh = if kick(d.0) {
                    last != 0 && last != 1
                } else {
                    (d.3 == 0x6f007e && (last == 0x6f009d || (last == 0x6f007e && run == 3)))
                        || (d.3 == 0x6f009d && last == 0x6f009d && run == 3)
                };
                if fresh || !open {
                    theirs.push(None);
                    open = true;
                }
                let cat = match d.0 {
                    0x6f7469 => Some((0, true)),
                    0x6f7500 => Some((0, false)),
                    0x6f757a => Some((1, true)),
                    0x6f761a => Some((1, false)),
                    _ => None,
                };
                if let Some(cat) = cat {
                    *theirs.last_mut().unwrap() = Some(cat);
                }
                let now = if kick(d.0) { 1 } else { d.3 };
                run = if now == last { run + 1 } else { 1 };
                last = now;
            }
            // the replica's, over the day's league matches in the
            // listing's order
            if theirs.len() != row.len() {
                eprintln!("day {day}: {} matches listed, the original's row {}", row.len(), theirs.len());
                continue;
            }
            line_up_row(&row, &mut records, &data);
            let mut ours = Vec::new();
            for m in row.iter_mut() {
                kick_off_strengths(m, &records, &data, &mut Random::new(1));
                let (a, b) = (m.sides[0].day[0], m.sides[1].day[0]);
                ours.push(if b + 40 < a {
                    Some((0, true))
                } else if b + 20 < a {
                    Some((0, false))
                } else if a + 40 < b {
                    Some((1, true))
                } else if a + 20 < b {
                    Some((1, false))
                } else {
                    None
                });
            }
            days += 1;
            matches += row.len();
            for (k, (t, o)) in theirs.iter().zip(&ours).enumerate() {
                if t == o {
                    agreed += 1;
                } else {
                    let m = &row[k];
                    eprintln!("day {day} match {k} {:?}: theirs {t:?}, ours {o:?} at {} {}", m.ids, m.sides[0].day[0], m.sides[1].day[0]);
                }
            }
        }
        eprintln!("{days} days, {agreed} of {matches} matches agree");
        assert!(days >= 8, "only {days} league days found in the trace");
        assert!(agreed * 100 >= matches * 99, "{agreed} of {matches} matches name the original's favourite");
    }

    /// A league day of the oracle's season run: where its dump's
    /// generator stands in the trace and the next dump's, that state,
    /// the dump's records and the day's league matches in the listing's
    /// order.
    struct TracedDay {
        day: u16,
        start: usize,
        end: usize,
        state: (i64, i64),
        records: Records,
        row: Vec<Match>,
        /// Where each match of the row writes its result: the league's
        /// block and the four bytes' offset in it.
        slots: Vec<(String, usize)>,
    }

    /// The oracle's season run (`runs/season`, its dumps a day apart, and
    /// `draws.bin` from the start): the game data, the main generator's
    /// moving draws — caller, range, result, the first return address
    /// above — and the league days whose dumps align in the trace.
    fn traced_days() -> Option<(crate::data::Data, Vec<(u32, u32, u32, u32)>, Vec<TracedDay>)> {
        use a3_files::an3::Save;
        let Some(oracle) = std::env::var_os("ANSTOSS3_ORACLE") else {
            eprintln!("no oracle season run among the saves: ANSTOSS3_ORACLE is not set");
            return None;
        };
        let runs = std::path::PathBuf::from(oracle).join("runs");
        let Ok(trace) = std::fs::read(runs.join("draws.bin")) else {
            eprintln!("no oracle season trace among the saves");
            return None;
        };
        if !runs.join("season/day-064.an3").exists() {
            eprintln!("no oracle season dumps among the saves");
            return None;
        }
        let game = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let data = crate::data::Data::load(&game).unwrap();
        let u32_at = |r: &[u8], at: usize| u32::from_le_bytes(r[at..at + 4].try_into().unwrap());
        let draws: Vec<(u32, u32, u32, u32)> = trace
            .chunks_exact(48)
            .filter(|r| r[12] == 0 && u32_at(r, 4) >= 2)
            .map(|r| (u32_at(r, 0), u32_at(r, 4), u32_at(r, 8), u32_at(r, 16)))
            .collect();
        // where each dump's generator stands in the trace
        let mut starts = Vec::new();
        let mut from = 0;
        for day in 63..=139u16 {
            let dump = Save::read(&runs.join(format!("season/day-{day:03}.an3"))).unwrap();
            let word = |name: &str| i64::from(i32::from_le_bytes(dump.block(name).unwrap().data[..4].try_into().unwrap()));
            let state = (word("0x89dcc0"), word("0x89dcc4"));
            let start = (from..draws.len().saturating_sub(8)).find(|&i| {
                let mut r = Random::from_state(state.0, state.1);
                draws[i..i + 8].iter().all(|d| r.below(d.1) == d.2)
            });
            if let Some(start) = start {
                from = start;
            }
            starts.push((day, start, state, dump));
        }
        let mut days = Vec::new();
        for pair in starts.windows(2) {
            let ((day, Some(start), state, dump), (_, Some(end), _, _)) = (&pair[0], &pair[1]) else { continue };
            let records = Records::from_save(dump.clone()).unwrap();
            let mut row = Vec::new();
            let mut slots = Vec::new();
            let main = u16::try_from(records.globals.main_country()).unwrap_or(0);
            let more = usize::try_from(records.globals.more_count()).unwrap_or(0);
            let firsts: Vec<(u16, u8)> =
                records.globals.more_countries()[..more].iter().map(|&c| (u16::try_from(c).unwrap_or(0), 0)).collect();
            let leagues: Vec<(u16, u8)> =
                (0..records.countries.leagues(usize::from(main)).max(0)).map(|l| (main, l as u8)).chain(firsts).collect();
            for (country, level) in leagues {
                let Some(r) = data.calendar.row(country, usize::from(level)) else { continue };
                let Some(matchday) = data.calendar.matchday(r, usize::from(*day)) else { continue };
                let Some(league) = crate::opponent::League::of(&records, country, level) else { continue };
                if league.played() + 1 != matchday {
                    continue;
                }
                let name = crate::opponent::League::block_name(&records, country, level).unwrap_or_default();
                for (home, away, at) in league.open_games() {
                    let mut m = Match::default();
                    m.ids = [country, league.team(home) as u16, country, league.team(away) as u16];
                    // the league's matchday from nought, as the day's list
                    // keeps it (`walk_row`)
                    m.kind = matchday.saturating_sub(1) as u32;
                    row.push(m);
                    slots.push((name.clone(), at));
                }
            }
            if !row.is_empty() {
                days.push(TracedDay { day: *day, start: *start, end: *end, state: *state, records, row, slots });
            }
        }
        Some((data, draws, days))
    }

    /// The whole pre-match walk against the original's trace: from the
    /// dump's generator replayed up to the walk's first throw, the
    /// replica's fifth loop (the kick-off's slack, the press windows and
    /// the computer clubs' tactics) leaves the generator where the
    /// original's does on every traced league day but the one whose
    /// favourite it misnames; its sixth loop, from the original's state
    /// there, throws once for every listed man of both sides and then
    /// the first half's added time (`FUN_00658cfb`, 0x658cfb..; then
    /// `FUN_0040bc1b`), the doping control's picks between on the match
    /// the listing marked, match by match as the original does, and ends
    /// each half where the original's throw puts it: 585 of 585 matches
    /// over ten days. The human's own match, marked as the original marks
    /// it (`FUN_00677428` on the humans' lists, +0x474), throws as the
    /// original's throughout: its report's station (`FUN_006fc8c6`), its
    /// men, the perimeter boards (`FUN_006fa813`), the bench from the
    /// eleventh matchday (`FUN_0060f6a0`), and its half's added time in
    /// the range its referee's byte names — three or four on the
    /// season's eight.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_walk_throws_as_the_originals_league_days() {
        let Some((data, draws, traced)) = traced_days() else { return };
        let season = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_ORACLE").unwrap()).join("runs/season");
        let kick = |c: u32| (0x6f6fc7..0x6f791a).contains(&c);
        let tactic = |above: u32| above == 0x6f007e || above == 0x6f009d;
        let press = |c: u32| (0x6f9656..0x6f9788).contains(&c);
        let man = |c: u32| (0x658cfb..0x658fb2).contains(&c);
        let added = |c: u32| (0x40bc1b..0x40bc96).contains(&c);
        let fifth = |d: &(u32, u32, u32, u32)| kick(d.0) || tactic(d.3) || press(d.0);
        let (mut days, mut wholes, mut fifths, mut matches, mut sixths, mut pressed) = (0, 0, 0, 0, 0, 0);
        let (mut humans, mut marked) = (0, 0);
        for TracedDay { day, start, end, state, records, row, .. } in traced {
            let Some(first) = (start..end).find(|&i| fifth(&draws[i])) else { continue };
            // the generator at the walk's first throw, the day's draws
            // before it replayed; a day whose trace the replay leaves
            // (the generator set anew on the way) is passed
            let mut original = Random::from_state(state.0, state.1);
            if !draws[start..first].iter().all(|d| original.below(d.1) == d.2) {
                eprintln!("day {day}: the trace does not replay to the walk");
                continue;
            }
            let six = first + draws[first..].iter().take_while(|d| fifth(d)).count();
            pressed += draws[first..six].iter().filter(|d| press(d.0)).count();
            // the original's sixth loop, match by match: a human's
            // club's side first draws for its national branch
            // (`FUN_006fc8c6`, 0x6fc8c6..), then each listed man throws,
            // the doping control picks (0x5dac94..0x5dae5f), a human's
            // match runs in bulk (`FUN_0070c334`), and the added time
            let mut theirs = Vec::new();
            let mut i = six;
            loop {
                let from = i;
                let national = draws[i..].iter().take_while(|d| (0x6fc8c6..0x6fc9dc).contains(&d.0)).count();
                i += national;
                let n = draws[i..].iter().take_while(|d| man(d.0)).count();
                i += n;
                let picks = draws[i..].iter().take_while(|d| (0x5dac94..0x5dae5f).contains(&d.0)).count();
                i += picks;
                let bulk = if national > 0 { draws[i..].iter().take_while(|d| !added(d.0)).count() } else { 0 };
                i += bulk;
                if !added(draws[i].0) {
                    break;
                }
                i += 1;
                theirs.push((national > 0, n, picks > 0, &draws[from..i]));
            }
            if theirs.len() < row.len() {
                let at = row.get(theirs.len()).map(|m| m.ids);
                eprintln!("day {day}: {} matches listed, the original's sixth loop {} up to {at:?}", row.len(), theirs.len());
                continue;
            }
            // a row the original holds more matches in than the day's
            // leagues list (its cups) leaves the fifth loop's end apart
            let whole = theirs.len() == row.len();
            days += 1;
            wholes += usize::from(whole);
            let (mut records, mut row) = (records, row);
            for m in row.iter_mut() {
                m.home_nation = m.ids[0] as u8;
                m.home_id = m.ids[1];
            }
            // its first loops before the fifth, which draw only where a
            // marked match's referee was not booked yet
            pre_match(&mut row, Some(&mut records), &mut original.clone());
            line_up_row(&row, &mut records, &data);
            let mut ours = original.clone();
            kick_off_row(&mut row, &mut records, &data, &mut ours);
            for d in &draws[first..six] {
                original.below(d.1);
            }
            if ours == original {
                fifths += 1;
            } else if whole {
                eprintln!("day {day}: the fifth loop parts from the original's");
            }
            for (k, m) in row.iter_mut().enumerate() {
                let (human, n, picked, span) = theirs[k];
                // the listing's mark, which the day's list draws before
                // the walk, as the original's picks show it
                m.doping = picked;
                if human {
                    // the eleven and the bench the human fielded, which
                    // his turn before the match may set anew after the
                    // day's dump: the next dump keeps them
                    let next = Records::from_save(a3_files::an3::Save::read(&season.join(format!("day-{:03}.an3", day + 1))).unwrap()).unwrap();
                    for w in 0..2 {
                        let (country, number) = (m.ids[w * 2], m.ids[w * 2 + 1]);
                        let Some(fielded) = next.team(country, number).filter(|t| t.humans()[0] != 0) else { continue };
                        let (lineup, bench) = (fielded.lineup(), fielded.bench());
                        let team = records.team_mut(country, number).unwrap();
                        team.set_lineup(lineup);
                        team.set_bench(bench);
                    }
                }
                let mut ours = original.clone();
                crate::random::record(true);
                ready_row(std::slice::from_mut(m), &mut records, &data, &mut ours);
                let mine = crate::random::recorded();
                crate::random::record(false);
                for d in span {
                    assert_eq!(original.below(d.1), d.2);
                }
                let throw = span[span.len() - 1];
                if human {
                    // the human's match: marked at +0x474, its reports'
                    // stations, the men, the boards and the bench throw
                    // as the original's, and its referee's added-time
                    // byte names the range of its half's throw
                    humans += 1;
                    let range = [3, 3, 4, 5][usize::from(m.added_draw >> 2).min(3)];
                    let same = mine.len() == span.len() && mine.iter().zip(span).all(|(a, d)| (a.range, a.result) == (d.1, d.2));
                    if m.nat_bits & 3 != 0 && throw.1 == range && same && ours == original {
                        marked += 1;
                    } else {
                        let part = mine.iter().zip(span).position(|(a, d)| (a.range, a.result) != (d.1, d.2));
                        eprintln!(
                            "day {day} match {k} {:?}: marked {:#x}, added byte {}, {} throws of the original's {}, parting at {part:?}",
                            m.ids, m.nat_bits, m.added_draw, mine.len(), span.len()
                        );
                    }
                    continue;
                }
                assert_eq!(m.nat_bits, 0, "day {day} match {k} {:?}: no human's side", m.ids);
                matches += 1;
                if ours == original && throw.1 == 3 && m.ends_at == throw.2 as i16 - 2 + 45 {
                    sixths += 1;
                } else {
                    eprintln!("day {day} match {k} {:?}: the original throws {n} for its men, then {throw:?}", m.ids);
                }
            }
        }
        eprintln!("{days} days, {fifths} of {wholes} fifth loops agree, {sixths} of {matches} matches in the sixth, {pressed} press throws, {marked} of {humans} human matches marked");
        assert!(days >= 8, "only {days} league days found in the trace");
        assert!(humans >= 6, "only {humans} human matches in the trace");
        assert_eq!(marked, humans, "the human matches' marks and referees");
        assert!(fifths + 1 >= wholes, "{fifths} of {wholes} fifth loops leave the original's generator");
        assert_eq!(sixths, matches, "the sixth loop's throws");
    }

    /// The original's sixth loop from its first throw, match by match:
    /// whether a human's club's side drew for its national branch
    /// (`FUN_006fc8c6`, 0x6fc8c6..) and ran in bulk (`FUN_0070c334`),
    /// the throws for the listed men, whether the doping control picked
    /// (0x5dac94..0x5dae5f), and the match's draws up to its added time
    /// (`FUN_0040bc1b`).
    fn sixth_loop(draws: &[(u32, u32, u32, u32)], six: usize) -> Vec<(bool, usize, bool, std::ops::Range<usize>)> {
        let man = |c: u32| (0x658cfb..0x658fb2).contains(&c);
        let added = |c: u32| (0x40bc1b..0x40bc96).contains(&c);
        let mut theirs = Vec::new();
        let mut i = six;
        loop {
            let from = i;
            let national = draws[i..].iter().take_while(|d| (0x6fc8c6..0x6fc9dc).contains(&d.0)).count();
            i += national;
            let n = draws[i..].iter().take_while(|d| man(d.0)).count();
            i += n;
            let picks = draws[i..].iter().take_while(|d| (0x5dac94..0x5dae5f).contains(&d.0)).count();
            i += picks;
            let bulk = if national > 0 { draws[i..].iter().take_while(|d| !added(d.0)).count() } else { 0 };
            i += bulk;
            if i >= draws.len() || !added(draws[i].0) {
                return theirs;
            }
            i += 1;
            theirs.push((national > 0, n, picks > 0, from..i));
        }
    }

    /// The walk's last step against the original's trace: on every traced
    /// league day whose row holds only the listed leagues, from the
    /// original's state once its sixth loop is through (the human's
    /// match, bulk-run in the national branch, stepped over on the
    /// original's throws and marked at +0x474), the celebrity's tip
    /// (`FUN_004cbf59`, 0x4cbf59..) throws as the original's — two or
    /// three for the celebrity, ninety for each marked match — and leaves
    /// the generator where the minutes' first throw (`FUN_006f6857`, or
    /// a marked match's open play first) finds it. How far the replica's minutes then follow and
    /// how many of the next dump's league results they meet is printed;
    /// every goal's scorer and assist draw the trace reaches (`FUN_0077db3a`
    /// at 0x77e1f9 and 0x77e34a: the places' bands, strengths, good words
    /// and lanes) throws as the original's — 814 of them over the eight
    /// days, since a computer side's formation stands anew after a man
    /// hurt off and after the coach's defender for a forward and forward
    /// for a defender (`FUN_0042ef3b`), and a keeper gone with no bench
    /// keeper sends the weakest midfielder into goal (`FUN_00414cb2`,
    /// day 83). The own goal's man (0x77e51d) comes out of the attacking
    /// eleven by the exe's danger table (days 97 and 104). The human's
    /// match, which the watched walk plays through the national path
    /// (`FUN_006f562b`'s `FUN_006f529d`, 0x6f5308, then the duel), is
    /// counted as far as the agreed throws reach into it: all six days'
    /// throws reach into it and part there — day 83 at throw 28803, its
    /// side's shot after the coach's swap (0x40ba0d, 167 for our 165),
    /// day 90 at 33795 and day 104 at 22148 on a duel text's weights
    /// (0x739845, one apart) — past where they parted while the human's
    /// side stood the eleven its dump saved: his co-trainer lines it up
    /// in his turn ([`crate::autolineup::line_up_human`]), so the man
    /// whose good word tripled a block there sits out. Open play's weights
    /// (`FUN_006f562b`) lift the side of the lower attitude five percent a
    /// step (+0x14e/+0x342, the double 0.05 at 0x833f10), so its chance
    /// comes as the original's (0x6f5aef, 0x6f5d97) and days 97, 111 and
    /// 118 walk on: day 97 to throw 17273 on a shot after a swap
    /// (0x40ba0d, 246 for 275), day 111 to 33317 (0x40bbc4, 413 for 435),
    /// day 118 to 18603 (0x77e801, 99 for 101). A man hurt off stands
    /// in no place the side's shooting counts (+0xa9a, [`fielded`]), so
    /// day 97's ten men shoot at a hundred percent after their stand anew
    /// and walk on to throw 32020, into the marked match's chooser
    /// (0x6f64c7) where the original throws a plain side's three
    /// (0x41325d).
    /// Day 129 walks past its half: the computer coaches' break
    /// (`FUN_0064ab9b`) lays the tiers its second half reads, and the
    /// parts the break lays anew (`FUN_006f6c20`) leave a man sent off
    /// out; a sending-off marks his club (`FUN_004131b0`), whose frame's
    /// pass stands the formation anew over the ten left (`FUN_004145c7`'s
    /// `FUN_0042ef3b`), so day 87 follows all its minutes and its day
    /// loop's graded passes — each man graded by the minutes he stood
    /// before his wear, the best man drawn among both sides' (0x6f8fbe),
    /// the moods after (`FUN_00624262`) — and days 83 and 90 reach their human's
    /// match. The coach's swaps weigh each man on the kind he kicked off
    /// or came on with (live +0x28, [`live_kinds`]), which a formation
    /// stood anew leaves, so day 129's ten men after a second yellow take
    /// the original's forward off and days 90, 111 and 129 follow all
    /// their minutes. A man the chance frame hurts goes
    /// off and the computer's coach brings the bench's man on in his
    /// place (`FUN_00412cf2`, `FUN_004145c7`), so day 87's fouls name the
    /// man who came on. Every foul the trace reaches — the man, the hundred
    /// and the kind out of his own table (`FUN_006746aa`) or the other
    /// (`FUN_00674794`) — throws as the original's, day 90's man who came
    /// on drawing off the second trait's table.
    /// Seven of the eight days now follow all their minutes: a marked
    /// minute whose extra the standing side is granted settles at once
    /// (`FUN_0040be05` behind its clear bit, day 97); the parts laid
    /// mid-match read the club as it stands, never lined up anew by the
    /// co-trainer of a game saved mid-matchday (days 83 and 104: the swap's
    /// man, the man sent off); each duel pass hands its marks on
    /// (`FUN_00413115` in `FUN_0073ae43`), a marked match's sending-off
    /// keeps its place out of the stand anew (+0xb6) and a duel's red lays
    /// the side's parts anew (`FUN_0065b2bf`), so day 118's human side
    /// lines up as the original's at the half and after its second man
    /// off. A marker sent off loses his marking pair in the live club
    /// (`FUN_006f794a`'s `FUN_00698404`, [`Side::unpaired`]), so day 118's
    /// keeper, whose place reads that pair, marks nobody in the duels
    /// after (0x735c9f) and every day follows all its minutes: all 458
    /// results agree with the day's dump.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_walk_ends_where_the_originals_minutes_start() {
        use a3_files::an3::Save;
        let Some((data, draws, traced)) = traced_days() else { return };
        let season = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_ORACLE").unwrap()).join("runs/season");
        let kick = |c: u32| (0x6f6fc7..0x6f791a).contains(&c);
        let tactic = |above: u32| above == 0x6f007e || above == 0x6f009d;
        let press = |c: u32| (0x6f9656..0x6f9788).contains(&c);
        let fifth = |d: &(u32, u32, u32, u32)| kick(d.0) || tactic(d.3) || press(d.0);
        let (mut days, mut tipped, mut followed, mut matches, mut agreed) = (0, 0, 0, 0, 0);
        let (mut entered, mut kept, mut reached) = (0, 0, 0);
        let (mut picks, mut parted_at_pick) = (0, 0);
        let (mut coached, mut parted_at_coach) = (0, 0);
        let (mut fouled, mut parted_at_foul, mut traited) = (0, 0, 0);
        for TracedDay { day, start, end, state, records, row, slots } in traced {
            let Some(first) = (start..end).find(|&i| fifth(&draws[i])) else { continue };
            let mut original = Random::from_state(state.0, state.1);
            if !draws[start..first].iter().all(|d| original.below(d.1) == d.2) {
                continue;
            }
            let six = first + draws[first..].iter().take_while(|d| fifth(d)).count();
            let theirs = sixth_loop(&draws, six);
            if theirs.len() != row.len() {
                continue;
            }
            let bulk: usize = theirs.iter().filter(|t| t.0).map(|t| t.3.end - t.3.start).sum();
            eprintln!(
                "day {day}: window {} per-man, {} branch, {bulk} bulk draws, {} human matches",
                draws[start..end].iter().filter(|d| d.0 == 0x6f5308).count(),
                draws[start..end].iter().filter(|d| (0x6fc8c6..0x6fc9dc).contains(&d.0)).count(),
                theirs.iter().filter(|t| t.0).count()
            );
            let (mut records, mut row) = (records, row);
            for m in row.iter_mut() {
                m.home_nation = m.ids[0] as u8;
                m.home_id = m.ids[1];
            }
            pre_match(&mut row, Some(&mut records), &mut original.clone());
            crowd_row(&mut row, &mut records, &data, &mut original.clone());
            line_up_row(&row, &mut records, &data);
            let mut ours = original.clone();
            kick_off_row(&mut row, &mut records, &data, &mut ours);
            for d in &draws[first..six] {
                original.below(d.1);
            }
            if ours != original {
                eprintln!("day {day}: the fifth loop parts from the original's");
                continue;
            }
            for (m, (human, _, picked, span)) in row.iter_mut().zip(&theirs) {
                m.doping = *picked;
                let mut ours = original.clone();
                ready_row(std::slice::from_mut(m), &mut records, &data, &mut ours);
                for d in &draws[span.clone()] {
                    original.below(d.1);
                }
                assert_eq!(m.nat_bits != 0, *human, "the walk marks the human's match");
            }
            let walk = theirs.last().map_or(six, |t| t.3.end);
            days += 1;
            // the tip, by the generator's state, then the minutes' first
            // throw: the chance's side (`FUN_006f6857`) or, a marked match
            // first, its open play (`FUN_006f529d`..)
            let tip = draws[walk..].iter().take_while(|d| (0x4cbf59..0x4cc22e).contains(&d.0)).count();
            let mut ours = original.clone();
            let marked = row.iter().filter(|m| m.nat_bits != 0).count();
            let drawn = celebrity_tip(&row, &records, &mut ours);
            for d in &draws[walk..walk + tip] {
                original.below(d.1);
            }
            let minutes = walk + tip;
            if ours == original && (0x6f529d..0x6f6af7).contains(&draws[minutes].0) && drawn.tips.len() == marked {
                tipped += 1;
            } else {
                eprintln!("day {day}: the tip throws {tip}, then {:#x}", draws[minutes].0);
                continue;
            }
            crate::random::record(true);
            // the trace's walk is a watched one (`FUN_006f352e(count, row,
            // 1)`), so the marked match plays its minutes too
            play_matches(&mut row, true, Some(&mut records), None, Some(&data), &mut ours);
            let mine = crate::random::recorded();
            crate::random::record(false);
            let part = mine.iter().zip(&draws[minutes..]).position(|(a, d)| (a.range, a.result) != (d.1, d.2));
            reached += part.unwrap_or(mine.len());
            // the goals' scorer and assist draws (`FUN_0077db3a`'s two
            // `FUN_0078a810`) the trace passed, and whether it parts at one
            let reached = &draws[minutes..minutes + part.map_or(mine.len(), |k| k + 1)];
            let pick = |c: u32| c == 0x77e1f9 || c == 0x77e34a;
            picks += reached.iter().filter(|d| pick(d.0)).count() - usize::from(part.is_some_and(|k| pick(draws[minutes + k].0)));
            parted_at_pick += usize::from(part.is_some_and(|k| pick(draws[minutes + k].0)));
            // the coaches' throws (`FUN_004134d0`'s `below(100)`) and the
            // late joker's (`FUN_00658964`)
            let coach = |c: u32| c == 0x41350a || (0x658964..0x658a38).contains(&c);
            coached += reached.iter().filter(|d| coach(d.0)).count() - usize::from(part.is_some_and(|k| coach(draws[minutes + k].0)));
            parted_at_coach += usize::from(part.is_some_and(|k| coach(draws[minutes + k].0)));
            // the chooser's fouls (`FUN_0065b0b5`, `FUN_0065bd27`): the
            // man's throw, the hundred, and the kind out of the man's own
            // table (`FUN_006746aa`) or the other (`FUN_00674794`)
            let foul = |c: u32| {
                matches!(c, 0x65b121 | 0x65b16a | 0x65bd93 | 0x65bddc | 0x6747a8) || (0x6746aa..0x674794).contains(&c)
            };
            fouled += reached.iter().filter(|d| foul(d.0)).count() - usize::from(part.is_some_and(|k| foul(draws[minutes + k].0)));
            parted_at_foul += usize::from(part.is_some_and(|k| foul(draws[minutes + k].0)));
            traited += reached.iter().filter(|d| (0x6746aa..0x674794).contains(&d.0) && d.1 == 0x1c).count();
            match part {
                None => followed += 1,
                Some(k) => {
                    let (d, a) = (draws[minutes + k], mine[k]);
                    eprintln!(
                        "day {day}: the minutes part at throw {k} of {}: theirs {:#x} below {} {}, ours below {} {} at {}:{}",
                        mine.len(), d.0, d.1, d.2, a.range, a.result, a.at.file(), a.at.line()
                    );
                }
            }
            // the marked match's own minutes (`national_minute`): once the
            // agreed throws reach into them, the parting lies in a plain
            // minute — the latest minute's head before it is a plain one's
            // side (`FUN_006f6857`), not the marked one's formation men
            // (`FUN_006f529d`), chooser (`FUN_006f64c7`) or extra's ask
            // (`FUN_0040bc96`)
            let plain = |c: u32| c == 0x6f6871;
            let own = |c: u32| {
                (0x6f529d..0x6f543f).contains(&c) || (0x6f64c7..0x6f6837).contains(&c) || (0x40bc96..0x40be05).contains(&c)
            };
            let span = &draws[minutes..minutes + part.map_or(mine.len(), |k| k + 1)];
            if marked > 0 && span.iter().any(|d| own(d.0)) {
                entered += 1;
                let head = span.iter().rev().find(|d| plain(d.0) || own(d.0)).unwrap();
                if part.is_some() && own(head.0) {
                    eprintln!("day {day}: the marked match's minute parts from the original's");
                } else {
                    kept += 1;
                }
            }
            let next = Records::from_save(Save::read(&season.join(format!("day-{:03}.an3", day + 1))).unwrap()).unwrap();
            for ((m, (human, ..)), (name, at)) in row.iter().zip(&theirs).zip(&slots) {
                if *human {
                    continue;
                }
                matches += 1;
                let written = next.block(name).unwrap()[*at..*at + 4].to_vec();
                agreed += usize::from(written == [m.goals[0] as u8, m.goals[1] as u8, m.half[0], m.half[1]]);
            }
        }
        eprintln!("{days} days, {tipped} tips as the original's; {followed} follow its minutes, {agreed} of {matches} results agree; {kept} of {entered} marked matches' minutes as the original's, {reached} throws; {picks} scorer and assist draws as the original's, {parted_at_pick} parted at; {coached} coaches' throws as the original's, {parted_at_coach} parted at; {fouled} fouls' throws as the original's ({traited} kinds off the second trait's table), {parted_at_foul} parted at");
        assert!(days >= 8, "only {days} league days found in the trace");
        assert_eq!(tipped, days, "the celebrity's tip");
        assert_eq!(followed, days, "the days that follow the original's minutes");
        assert!(entered >= 6, "only {entered} days reach the marked match's minutes");
        assert_eq!(kept, entered, "the marked matches' minutes as the original's");
        assert!(reached >= 330_000, "only {reached} throws of the minutes as the original's");
        assert!(picks >= 2270, "only {picks} scorer and assist draws as the original's");
        assert_eq!(parted_at_pick, 0, "the scorer's and the assist's weights");
        assert_eq!(agreed, matches, "the results the day's dump keeps");
        assert!(coached >= 12_800, "only {coached} coaches' throws reached");
        assert_eq!(parted_at_coach, 0, "the coaches' substitutions");
        assert!(fouled >= 3150 && traited >= 8, "only {fouled} fouls' throws reached, {traited} off the trait table");
        assert_eq!(parted_at_foul, 0, "the fouling man and his foul's kind");
    }
    /// The replica's own matchday against the original's: from the
    /// generator where the day's last listing starts (`FUN_0062a325`'s
    /// pairs, 0x690d4a), the day's list ([`crate::matches::list_day`])
    /// and its walk and minutes ([`crate::matches::walk_day`], as
    /// `play_day` runs them) throw as the original's to the last minute
    /// — the crowd's pitch on every league ground (0x78c97f) and the
    /// human's pre-match interview (0x666f93) between — and every
    /// computer clubs' match scores as the next day's dump keeps it.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn a_matchday_from_its_listing_scores_as_the_originals() {
        use a3_files::an3::Save;
        let Some((data, draws, traced)) = traced_days() else { return };
        let season = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_ORACLE").unwrap()).join("runs/season");
        let kick = |c: u32| (0x6f6fc7..0x6f791a).contains(&c);
        let tactic = |above: u32| above == 0x6f007e || above == 0x6f009d;
        let press = |c: u32| (0x6f9656..0x6f9788).contains(&c);
        let fifth = |d: &(u32, u32, u32, u32)| kick(d.0) || tactic(d.3) || press(d.0);
        let (listing, crowd, interview) = (0x690d4a, 0x78c97f, 0x666f93);
        let (mut days, mut followed, mut matches, mut agreed, mut worn, mut asked) = (0, 0, 0, 0, 0, 0);
        let (mut grounds, mut pitches) = (0, 0);
        for TracedDay { day, start, end, state, mut records, .. } in traced {
            let Some(first) = (start..end).find(|&i| fifth(&draws[i])) else { continue };
            // back from the walk's fifth loop over its crowd and the
            // human's turn to the listing's pairs, and over those
            let mut from = first;
            while from > start && [crowd, interview].contains(&draws[from - 1].0) {
                from -= 1;
            }
            let walk = from;
            while from > start && draws[from - 1].0 == listing {
                from -= 1;
            }
            // a dump taken behind the day's listing gives no start, and a
            // row the original fills with more than the day's leagues
            // (its cups) another walk
            let mut ours = Random::from_state(state.0, state.1);
            if from == walk || !draws[start..from].iter().all(|d| ours.below(d.1) == d.2) {
                continue;
            }
            let six = first + draws[first..].iter().take_while(|d| fifth(d)).count();
            let theirs = sixth_loop(&draws, six);
            crate::random::record(true);
            let listed = crate::matches::list_day(&records, &data.calendar, usize::from(day), &mut ours);
            let (row, spans, _, _, _) =
                crate::matches::walk_day(&mut records, &data, usize::from(day), &listed, Vec::new(), &mut ours);
            let mine = crate::random::recorded();
            crate::random::record(false);
            if theirs.len() != row.len() {
                eprintln!("day {day}: {} matches walked, the original's row {}", row.len(), theirs.len());
                continue;
            }
            // a row with a cup's ties waits with their line-ups: day 132's
            // Italian tie 24 against 42 kicks off a favourite past forty
            // in the original
            if row.iter().any(|m| [0x4000_0000, 0x0100_0000].contains(&(m.kind & 0x7f00_0000))) {
                eprintln!("day {day}: its row holds cup ties, left to their line-ups");
                continue;
            }
            days += 1;
            worn += draws[walk..first].iter().filter(|d| d.0 == crowd).count();
            asked += draws[walk..first].iter().filter(|d| d.0 == interview).count();
            let part = mine.iter().zip(&draws[from..]).position(|(a, d)| (a.range, a.result) != (d.1, d.2));
            match part {
                None => followed += 1,
                Some(k) => {
                    let (d, a) = (draws[from + k], mine[k]);
                    eprintln!(
                        "day {day}: the matchday parts at throw {k} of {}: theirs {:#x} below {} {}, ours below {} {} at {}:{}",
                        mine.len(), d.0, d.1, d.2, a.range, a.result, a.at.file(), a.at.line()
                    );
                }
            }
            let next = Records::from_save(Save::read(&season.join(format!("day-{:03}.an3", day + 1))).unwrap()).unwrap();
            for ((country, level), span) in spans {
                let name = crate::opponent::League::block_name(&records, country, level).unwrap();
                let league = crate::opponent::League::of(&records, country, level).unwrap();
                for (m, (_, _, at)) in row[span].iter().zip(league.open_games()) {
                    // the home ground's pitch as the next dump keeps it
                    let pitch = |r: &Records| crate::stadium::subs(r, m.ids[0] as u8, m.ids[1]).map(|s| s[0].wear());
                    grounds += 1;
                    pitches += usize::from(pitch(&records) == pitch(&next));
                    let human = |w: usize| records.team(m.ids[w * 2], m.ids[w * 2 + 1]).is_some_and(|t| t.human() != 0);
                    if human(0) || human(1) {
                        continue;
                    }
                    matches += 1;
                    let written = next.block(&name).unwrap()[at..at + 4].to_vec();
                    agreed += usize::from(written == [m.goals[0] as u8, m.goals[1] as u8, m.half[0], m.half[1]]);
                }
            }
        }
        eprintln!("{days} matchdays, {followed} throw as the original's; {agreed} of {matches} results agree; {worn} pitches, {asked} interviews thrown; {pitches} of {grounds} pitches worn as the original's");
        assert!(days >= 8, "only {days} matchdays found in the trace");
        assert!(worn >= 460 && asked >= 6, "{worn} pitches, {asked} interviews");
        assert_eq!(followed, days, "the matchdays that throw as the original's");
        assert_eq!(agreed, matches, "the results the day's dump keeps");
        assert_eq!(pitches, grounds, "the home grounds' pitches the day's dump keeps");
    }
    /// The human's club lines up as the original's co-trainer has it. On
    /// every traced league day the human's turn before his match
    /// (`FUN_00652a86`) lets the co-trainer the manager ticked line the
    /// club up anew — the oracle's run rotates its defenders 3275 and 3276
    /// by their fitness so — and after [`line_up_row`] his eleven are the
    /// very men the next dump marks as having started (the live +0x57's
    /// bit 1 without the 2 of a man who came on, kept at record +0x25b).
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_humans_co_trainer_lines_up_the_originals_eleven() {
        use a3_files::an3::Save;
        let Some((data, _, traced)) = traced_days() else { return };
        let season = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_ORACLE").unwrap()).join("runs/season");
        let (mut sides, mut agreed) = (0, 0);
        for TracedDay { day, mut records, row, .. } in traced {
            let next = Records::from_save(Save::read(&season.join(format!("day-{:03}.an3", day + 1))).unwrap()).unwrap();
            line_up_row(&row, &mut records, &data);
            for m in &row {
                for which in 0..2 {
                    let (c, n) = (m.ids[which * 2], m.ids[which * 2 + 1]);
                    let Some(team) = records.team(c, n).filter(|t| t.human() != 0) else { continue };
                    let mut ours: Vec<u16> = team.lineup().into_iter().filter(|&id| id != 0).collect();
                    let mut theirs: Vec<u16> = next
                        .team(c, n)
                        .unwrap()
                        .players()
                        .into_iter()
                        .filter(|&id| next.player(id).is_some_and(|p| p.match_bits() & 3 == 1))
                        .collect();
                    ours.sort();
                    theirs.sort();
                    sides += 1;
                    agreed += usize::from(ours == theirs);
                    if ours != theirs {
                        eprintln!("day {day}: ours {ours:?}, theirs {theirs:?}");
                    }
                }
            }
        }
        assert!(sides >= 6 && agreed == sides, "{agreed} of {sides} human elevens as the original's");
    }

    /// The computer sides line up the original's elevens. On every traced
    /// league day, after [`line_up_row`], each computer side fields the
    /// very men the original started with that day — its squad's men whose
    /// `league_matches` byte moved between the day's dump and the next and
    /// whose first `league_less` did not, a side counted only where that
    /// leaves eleven. The co-trainer
    /// (`FUN_0042c802`) weighs a man on a position he does not play by the
    /// Allrounder bit of his record's +0x1c8 word (0x100, `FUN_006a123c`),
    /// counts a man without a nation as a foreigner (`FUN_00706f44` looks
    /// nation 0 up as any other), and lets a wide midfielder in on the
    /// behind's test alone, without the backs' room for two strikers.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_computer_sides_line_up_the_originals_elevens() {
        use a3_files::an3::Save;
        let Some((data, _, traced)) = traced_days() else { return };
        let season = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_ORACLE").unwrap()).join("runs/season");
        let dump = |day: u16| Save::read(&season.join(format!("day-{day:03}.an3"))).map(|s| Records::from_save(s).unwrap());
        let (mut sides, mut agreed) = (0, 0);
        for td in traced.iter() {
            let Ok(next) = dump(td.day + 1) else { continue };
            let mut records = dump(td.day).unwrap();
            line_up_row(&td.row, &mut records, &data);
            for m in &td.row {
                for which in 0..2 {
                    let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
                    let Some(team) = records.team(country, number).filter(|t| t.humans()[0] == 0) else { continue };
                    // a man who came on moved his `league_less` too
                    let played = |r: &Records, id: u16| r.player(id).map(|p| (p.league_matches(), p.league_less()[0]));
                    let started = |id: u16| {
                        let (then, now) = (played(&records, id), played(&next, id));
                        then.zip(now).is_some_and(|(a, b)| a.0 != b.0 && a.1 == b.1)
                    };
                    let mut theirs: Vec<u16> = team.players().into_iter().filter(|&id| started(id)).collect();
                    if theirs.len() != 11 {
                        continue;
                    }
                    let mut ours: Vec<u16> = team.lineup().into_iter().filter(|&id| id != 0).collect();
                    ours.sort();
                    theirs.sort();
                    sides += 1;
                    if ours == theirs {
                        agreed += 1;
                    } else {
                        eprintln!("day {} side {country}/{number}: lined up {ours:?}, the original {theirs:?}", td.day);
                    }
                }
            }
        }
        eprintln!("{agreed} of {sides} computer sides field the original's eleven");
        assert!(sides > 1000, "only {sides} sides compared");
        assert_eq!(agreed, sides, "the computer elevens part from the original's");
    }

    /// The kick-off's class sums stand as the original's. A man's class
    /// (`FUN_006f6b7d` over his live +0x10 traits word, the record's
    /// +0x1c8: [`class_of`]) sums over the eleven into the side (+0x33),
    /// and the chance chooser rolls its `below(mult * step)` with
    /// `mult` shrinking in that sum ([`tier_mult`]). Both reads of the
    /// sums hold:
    /// * On every traced league day, after [`line_up_row`], each computer
    ///   side sums its lined-up eleven as the class of the men the original
    ///   played that day — its squad's men whose `league_matches` byte
    ///   moved between the day's dump and the next, a side counted only
    ///   where that leaves eleven (cup and friendly days apart).
    /// * On every traced day whose window reaches the minutes, every
    ///   chance the original chose throws its step at `0x6f6871` (the
    ///   step is `5 * roll + 7`) and the sides' ranges at `0x6f6932` and
    ///   `0x6f6a5a`; a pair whose ranges divide by the step is the tier's
    ///   pair [`tier_mult`] gave — and every pair the original threw is
    ///   one of that day's matches we lined up the same.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR and the oracle's season run from $ANSTOSS3_ORACLE"]
    fn the_class_sums_stand_as_the_originals_at_kick_off() {
        use a3_files::an3::Save;
        let Some((data, draws, traced)) = traced_days() else { return };
        let season = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_ORACLE").unwrap()).join("runs/season");
        let dump = |day: u16| Records::from_save(Save::read(&season.join(format!("day-{day:03}.an3"))).unwrap()).unwrap();
        // the elevens the original played
        let (mut sides, mut agreed) = (0, 0);
        for td in traced.iter() {
            let Ok(next_save) = Save::read(&season.join(format!("day-{:03}.an3", td.day + 1))) else {
                continue;
            };
            let next = Records::from_save(next_save).unwrap();
            let mut records = dump(td.day);
            line_up_row(&td.row, &mut records, &data);
            for m in &td.row {
                for which in 0..2 {
                    let (country, number) = (m.ids[which * 2], m.ids[which * 2 + 1]);
                    let (Some(then), Some(_)) = (records.team(country, number), next.team(country, number)) else {
                        continue;
                    };
                    if then.humans()[0] != 0 {
                        continue;
                    }
                    let played = |r: &Records, id: u16| u16::from(r.player(id).map_or(0, |p| p.league_matches()));
                    let theirs: Vec<u16> =
                        then.players().into_iter().filter(|&id| played(&next, id) != played(&records, id)).collect();
                    if theirs.len() != 11 {
                        continue;
                    }
                    let ours: Vec<u16> = then.lineup().into_iter().filter(|&id| id != 0).collect();
                    let sum = |ids: &[u16]| -> i32 {
                        ids.iter().map(|&id| records.player(id).map_or(0, |p| i32::from(class_of(p)))).sum()
                    };
                    sides += 1;
                    if sum(&ours) == sum(&theirs) {
                        agreed += 1;
                    } else {
                        eprintln!(
                            "day {} match {:?} side {which}: lined up {ours:?} sum {}, original played {theirs:?} sum {}",
                            td.day,
                            m.ids,
                            sum(&ours),
                            sum(&theirs)
                        );
                    }
                }
            }
        }
        eprintln!("{agreed} of {sides} computer sides carry the original's class sum at kick-off");
        assert!(sides > 150, "only {sides} sides compared");
        assert_eq!(agreed, sides, "the class sums part from the original's elevens");
        // the chooser's own ranges, throw for throw
        let kick = |c: u32| (0x6f6fc7..0x6f791a).contains(&c);
        let tactic = |above: u32| above == 0x6f007e || above == 0x6f009d;
        let press = |c: u32| (0x6f9656..0x6f9788).contains(&c);
        let fifth = |d: &(u32, u32, u32, u32)| kick(d.0) || tactic(d.3) || press(d.0);
        let (mut seg, mut decoded, mut drawn) = (0, 0, 0);
        let mut parting: Vec<(u16, (i32, i32))> = Vec::new();
        for TracedDay { day, start, end, state, records, row, .. } in traced {
            let Some(first) = (start..end).find(|&i| fifth(&draws[i])) else { continue };
            let mut original = Random::from_state(state.0, state.1);
            if !draws[start..first].iter().all(|d| original.below(d.1) == d.2) {
                continue;
            }
            let six = first + draws[first..].iter().take_while(|d| fifth(d)).count();
            let theirs = sixth_loop(&draws, six);
            if theirs.len() != row.len() {
                continue;
            }
            let (mut records, mut row) = (records, row);
            for m in row.iter_mut() {
                m.home_nation = m.ids[0] as u8;
                m.home_id = m.ids[1];
            }
            pre_match(&mut row, Some(&mut records), &mut original.clone());
            crowd_row(&mut row, &mut records, &data, &mut original.clone());
            line_up_row(&row, &mut records, &data);
            let mut ours = original.clone();
            kick_off_row(&mut row, &mut records, &data, &mut ours);
            for d in &draws[first..six] {
                original.below(d.1);
            }
            if ours != original {
                continue;
            }
            for (m, (_, _, picked, span)) in row.iter_mut().zip(&theirs) {
                m.doping = *picked;
                let mut ours = original.clone();
                ready_row(std::slice::from_mut(m), &mut records, &data, &mut ours);
                for d in draws[span.clone()].iter() {
                    original.below(d.1);
                }
            }
            let walk = theirs.last().map_or(six, |t| t.3.end);
            let tip = draws[walk..].iter().take_while(|d| (0x4cbf59..0x4cc22e).contains(&d.0)).count();
            let mut ours = original.clone();
            let _ = celebrity_tip(&row, &records, &mut ours);
            for d in draws[walk..walk + tip].iter() {
                original.below(d.1);
            }
            let minutes = walk + tip;
            if ours != original || !(0x6f529d..0x6f6af7).contains(&draws[minutes].0) || minutes + 3 >= end {
                continue;
            }
            seg += 1;
            let mut dec: std::collections::BTreeSet<(i32, i32)> = std::collections::BTreeSet::new();
            for i in minutes..end.saturating_sub(1) {
                if draws[i].0 != 0x6f6871 || draws[i + 1].0 != 0x6f6932 {
                    continue;
                }
                let step = 5 * draws[i].2 as i32 + 7;
                let mult = |v: u32| -> Option<i32> {
                    let v = v as i32;
                    (step > 0 && v % step == 0).then(|| v / step)
                };
                if let (Some(m0), Some(m1)) = (mult(draws[i + 1].1), (i + 2 < end && draws[i + 2].0 == 0x6f6a5a).then(|| mult(draws[i + 2].1)).flatten()) {
                    dec.insert((m0, m1));
                }
            }
            decoded += dec.len();
            let ours: std::collections::BTreeSet<(i32, i32)> = row
                .iter()
                .filter(|m| m.nat_bits == 0)
                .filter_map(|m| Some((tier_mult(&m.sides[0])?, tier_mult(&m.sides[1])?)))
                .collect();
            drawn += ours.iter().filter(|p| dec.contains(p)).count();
            for m in row.iter().filter(|m| m.nat_bits == 0) {
                let (Some(m0), Some(m1)) = (tier_mult(&m.sides[0]), tier_mult(&m.sides[1])) else { continue };
                if !dec.contains(&(m0, m1)) {
                    eprintln!("day {day}: match {:?} ({m0}, {m1}) lies beyond the window", m.ids);
                }
            }
            parting.extend(dec.difference(&ours).copied().map(|p| (day, p)));
        }
        eprintln!("{decoded} pairs of multipliers drawn on {seg} days, {drawn} of our matches' among them");
        assert!(seg >= 3 && decoded >= 25, "only {seg} days and {decoded} pairs reach the chances");
        assert!(parting.is_empty(), "chances the original chose at class sums we did not line up: {parting:?}");
    }

    /// A marked match's minutes age a side's shots at goal and first
    /// cards out: the bit a shot raised reaches 0x400 ten minutes on and
    /// takes the count down in the eleventh; the first counter keeps the
    /// card.
    #[test]
    fn a_shot_at_goal_ages_out_ten_minutes_on() {
        let mut side = Side { goal_shots: 2, goal_shot_bits: 1, cautions: [1, 1], caution_bits: 1, ..Default::default() };
        for _ in 0..10 {
            cool_down(&mut side);
        }
        assert_eq!((side.goal_shots, side.goal_shot_bits, side.cautions[1]), (2, 0x400, 1));
        cool_down(&mut side);
        assert_eq!((side.goal_shots, side.goal_shot_bits), (1, 0), "a second shot of the minute stays counted");
        assert_eq!((side.cautions, side.caution_bits), ([1, 0], 0));
    }

    /// A man going off keeps the minutes he stood where the minute he
    /// came on stood, nought for the eleven: a starter off in the 61st
    /// keeps 61, a man on at 60 and off at 75 keeps 15, too few to stand.
    #[test]
    fn a_man_going_off_keeps_the_minutes_he_stood() {
        let mut side = Side::default();
        side.entries[0] = 7;
        side.entries[12] = 9;
        side.came_at[12] = 60;
        side.grades = [0x23; LEDGER_SLOTS];
        close_grade(&mut side, 7, 61);
        close_grade(&mut side, 9, 75);
        assert_eq!((side.came_at[0], side.came_at[12]), (61, 15));
        assert_ne!(side.grades[0] & GRADE_STOOD, 0);
        assert_eq!(side.grades[12] & GRADE_STOOD, 0);
    }
}
