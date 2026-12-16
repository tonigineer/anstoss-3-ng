//! The human manager's own news of the day (`FUN_005f0133`, run by
//! `FUN_005ef842` when the club's day news, `FUN_005ef8cc` in
//! [`crate::training_day::news`], told nothing and the club has a human
//! manager, club +0x8b): a part of his stadium or grounds finished, the
//! board's patience, the attacks his black cash box ordered, the club's
//! credit class — each of these ends the day — and else one of sixteen
//! families of happenings drawn.
//!
//! The manager object's fields stand in his record (`FUN_006a426b`): the
//! object's +0x17dc at +0x1f1c, +0xa4 at +0x19a, +0xec at +0x19c (the
//! black cash box), +0xf8 at +0x1a8, +0x100 at +0x1b0, +0x104 at +0x1b4.

use crate::event_text::{Fill, Posted};
use crate::league::LeagueTables;
use crate::merchandise::Range;
use crate::mood::MoodTables;
use crate::random::Random;
use crate::records::Records;

/// The manager's state bits (the object's +0x17dc): a part of his stadium
/// finished (`FUN_0071b3d8`'s countdown) or of the club's grounds
/// (`FUN_007bd91b`'s), each told on the next such day and cleared; his
/// wife won the president round once.
pub(crate) const STATE_AT: usize = 0x1f1c;
pub(crate) const STADIUM_DONE: u32 = 4;
const GROUNDS_DONE: u32 = 0x2000;
const WIFE_CHATTED: u32 = 0x400;
const STADIUM_DONE_TEXT: u16 = 0x38a;
const GROUNDS_DONE_TEXT: u16 = 0x702;
const OWN_EVENT: u16 = 0x5d;

/// The board's marks on him (the object's +0xa4): bit 2 spares him the
/// crisis meeting, 4 has it due, 0x10 held it, 0x20 the ultimatum given.
const MARKS_AT: usize = 0x19a;
const SPARED: u8 = 2;
const CRISIS_DUE: u8 = 4;
const CRISIS_HELD: u8 = 0x10;
const ULTIMATUM: u8 = 0x20;
/// The club's marks (club +0xdf1, team +0x303): the ultimatum stands; a
/// contented board clears the low half.
const CLUB_MARKS_AT: usize = 0x303;
const CLUB_ULTIMATUM: u8 = 4;
/// The club's word +0xd8 (team +0xfc): only in its kinds 2 and 3 (low
/// three bits) does the board stir at all.
const CLUB_KIND_AT: usize = 0xfc;
const STIRRING_KINDS: [i16; 2] = [2, 3];
/// The board's confidence from which it is content, and under which the
/// ultimatum comes rather than the crisis meeting.
const CONTENT_FROM: i32 = 0x3e;
const ULTIMATUM_UNDER: i32 = 0x37;
/// The game option "with dismissals" (`DAT_00b5d158`).
const DISMISSALS: usize = 0xb5d158;
/// The wife's chat: one in fifty, his private block (the record's +0x1c4,
/// `FUN_006a5d6e`) married (word +0 at 1) with her at his side (byte +2,
/// `FUN_00532570`); three to seven points onto the confidence.
const CHAT_ODDS: u32 = 50;
const PRIVATE_AT: usize = 0x1c4;
const MARRIED: i16 = 1;
const CHAT_GAIN: (u32, i32) = (5, 3);
const CHAT_TEXT: u16 = 0x6c0;
const CHAT_EVENT: u16 = 0x5e;
const ULTIMATUM_TEXT: u16 = 0x2e2;
const CRISIS_TEXT: u16 = 0x2e1;
const BOARD_EVENT: u16 = 0x5f;
/// The crisis meeting is due after two years at the club (in months of
/// thirty days), under this confidence, with the club's byte +0xde
/// (team +0x10c) set, the club's two bytes at +0x11e4 rising and the club
/// short of its season's goal (`FUN_006d360a`).
const CRISIS_MONTHS: i32 = 0x18;
const CRISIS_UNDER: i32 = 0x3a;
const CRISIS_GATE_AT: usize = 0x10c;

/// The attacks the black cash box ordered on another human
/// ([`crate::illegal::ATTACKS`], the object's +0xf8): on one day in two
/// one of them is carried out, the player first, then the box, then the
/// merchandise; the day ends on that roll whether one was ordered or not
/// (`FUN_006571ff`).
const DEED_ODDS: (u32, u32) = (100, 0x32);
const PLAYER_ATTACK: u32 = 0x8000_0000;
const BOX_ROBBERY: u32 = 0x4000_0000;
const FIRE: u32 = 0x2000_0000;
/// The player attacked: unhurt one time in five; else, when he is
/// neither injured nor away, fish poisoning or the escalator
/// (`FUN_0076719a` over `DAT_008ac6f8`: injuries 0x43 and 0x14, the days
/// of the table at `DAT_008ac341`).
const UNHURT_ODDS: u32 = 5;
const UNHURT: usize = 2;
const ATTACK_INJURIES: [(u8, i32); 2] = [(0x43, 112), (0x14, 28)];
const ATTACK_TEXTS: [u16; 3] = [0x2dc, 0x2de, 0x2df];
const ATTACK_EVENT: u16 = 0x61;
const ROBBERY_TEXT: u16 = 0x2d8;
const ROBBERY_EVENT: u16 = 0x5c;
const FIRE_TEXT: u16 = 0x2e0;

/// The club's credit class (club +0xec, team +0x11c) and its counters
/// (club +0xfa, team +0x128: low nibble up, high nibble down), with club
/// +0xf9's (team +0x127) top bit: before July, a club without a rise yet
/// rises one class in six hundred up to six; one risen five times, of a
/// class and with a fall marked falls one in fifty (`FUN_0061e480`).
const CREDIT_CLASS_AT: usize = 0x11c;
const CREDIT_COUNTS_AT: usize = 0x128;
const CREDIT_MARK_AT: usize = 0x127;
const CREDIT_MONTHS_UNDER: u16 = 7;
const CREDIT_RISE: (u32, u8) = (600, 6);
const CREDIT_FALL: (u32, u8) = (0x32, 4);

/// The families of his happenings (`FUN_0060be4d` over `DAT_00a2f6c0`,
/// registered by `FUN_005f0118` from `0x88e188` with a cap of 10000, so
/// most days draw none): 1 the training (`FUN_0060ec50`), 2
/// `FUN_005e60bc`, 3 the media (`FUN_005f3baf`), 4 `FUN_006024fd`, 5 the
/// trainer (`FUN_005f4bab`), 6 `FUN_005f54bf`, 7 the fans
/// (`FUN_005f72f0`), 8 `FUN_005e993a`, 9 `FUN_0060aa05`, 10
/// `FUN_005e9b22`, 11 the law (`FUN_005e9ed1`), 12 `FUN_006018ce`, 13
/// the ground (`FUN_0060229f`), 14 `FUN_005f0778`, 15 `FUN_005f76e1`, 16
/// the board (`FUN_00610192`).
const FAMILIES: [(u32, u16); 16] = [
    (300, 1),
    (250, 2),
    (250, 3),
    (250, 4),
    (50, 5),
    (200, 6),
    (30, 7),
    (50, 8),
    (60, 9),
    (10, 10),
    (20, 11),
    (50, 12),
    (30, 13),
    (1, 14),
    (200, 15),
    (10, 16),
];
const FAMILIES_CAP: u32 = 10_000;

/// The money's family (2, `FUN_005e60bc`) and its happenings by weight:
/// the 112 entries at `0x88da98` that `FUN_005e60a4` registers at
/// `DAT_00a2ebd8` with a cap of 0xffffffff, which the picker raises to
/// the weights' sum of 229. Codes 1 to 112, told under 0x62
/// (`FUN_005e9cfb`); met lately by the code + 14000.
const MONEY_FAMILY: u16 = 2;
const MONEY_EVENT: u16 = 0x62;
const MONEY_MET: i32 = 14_000;
const MONEY_TRIES: usize = 2;
#[rustfmt::skip]
const MONEY: [(u32, u16); 112] = [
    (1, 1), (1, 2), (1, 3), (7, 4), (1, 5), (1, 6), (1, 7), (5, 8), (1, 9), (1, 10),
    (12, 11), (1, 12), (1, 13), (1, 14), (2, 15), (1, 16), (1, 17), (1, 18), (1, 19), (1, 20),
    (1, 21), (1, 22), (1, 23), (1, 24), (1, 25), (1, 26), (1, 27), (1, 28), (1, 29), (1, 30),
    (1, 31), (2, 32), (1, 33), (1, 34), (1, 35), (1, 36), (2, 37), (1, 38), (2, 39), (1, 40),
    (1, 41), (4, 42), (2, 43), (1, 44), (2, 45), (1, 46), (5, 47), (3, 48), (3, 49), (2, 50),
    (5, 51), (2, 52), (5, 53), (2, 54), (4, 55), (1, 56), (3, 57), (4, 58), (1, 59), (1, 60),
    (2, 61), (1, 62), (1, 63), (1, 64), (1, 65), (4, 66), (3, 67), (6, 68), (5, 69), (2, 70),
    (8, 71), (2, 72), (1, 73), (7, 74), (5, 75), (1, 76), (5, 77), (3, 78), (2, 79), (1, 80),
    (3, 81), (2, 82), (1, 83), (1, 84), (2, 85), (3, 86), (2, 87), (2, 88), (4, 89), (4, 90),
    (2, 91), (2, 92), (3, 93), (2, 94), (1, 95), (1, 96), (1, 97), (1, 98), (1, 99), (1, 100),
    (1, 101), (1, 102), (1, 103), (1, 104), (1, 105), (1, 106), (1, 107), (1, 108), (1, 109), (1, 110),
    (1, 111), (1, 112),
];
/// The standard family (4, `FUN_006024fd`) and its happenings by weight:
/// the 151 entries at `0x88ece0` that `FUN_006024e2` registers with a cap
/// of 0xffffffff, which the picker raises to the weights' sum of 310.
/// Codes 1 to 146 and 200 to 204, had their turn by `FUN_00602594`; met
/// lately by the code + 10000.
const STANDARD_FAMILY: u16 = 4;
const STANDARD_MET: i32 = 10_000;
const STANDARD_TRIES: usize = 2;
#[rustfmt::skip]
const STANDARD: [(u32, u16); 151] = [
    (1, 1), (3, 2), (1, 3), (1, 4), (2, 5), (1, 6), (2, 7), (1, 8), (1, 9), (1, 10),
    (2, 11), (2, 12), (1, 13), (2, 14), (1, 15), (1, 16), (1, 17), (1, 18), (4, 19), (3, 20),
    (2, 21), (2, 22), (1, 23), (1, 24), (2, 25), (1, 26), (2, 27), (1, 28), (2, 29), (1, 30),
    (2, 31), (1, 32), (2, 33), (1, 34), (1, 35), (7, 36), (1, 37), (1, 38), (3, 39), (2, 40),
    (2, 41), (2, 42), (2, 43), (1, 44), (1, 45), (3, 46), (7, 47), (2, 48), (1, 49), (1, 50),
    (2, 51), (2, 52), (1, 53), (2, 54), (2, 55), (5, 56), (2, 57), (2, 58), (1, 59), (1, 60),
    (2, 61), (4, 62), (2, 63), (1, 64), (1, 65), (2, 66), (5, 67), (1, 68), (3, 69), (4, 70),
    (3, 71), (2, 72), (1, 73), (2, 74), (3, 75), (6, 76), (3, 77), (2, 78), (1, 79), (3, 80),
    (2, 81), (6, 82), (2, 83), (3, 84), (1, 85), (1, 86), (8, 87), (1, 88), (7, 89), (15, 90),
    (5, 91), (3, 92), (5, 93), (5, 94), (2, 95), (10, 96), (10, 97), (1, 98), (1, 99), (1, 100),
    (1, 101), (1, 102), (1, 103), (1, 104), (1, 105), (10, 106), (1, 107), (1, 108), (1, 109), (1, 110),
    (1, 111), (1, 112), (1, 113), (1, 114), (1, 115), (1, 116), (1, 117), (1, 118), (1, 119), (1, 120),
    (1, 121), (1, 122), (1, 123), (1, 124), (1, 125), (1, 126), (1, 127), (1, 128), (1, 129), (1, 130),
    (1, 131), (1, 132), (1, 133), (1, 134), (1, 135), (1, 136), (1, 137), (1, 138), (1, 139), (1, 140),
    (1, 141), (1, 142), (1, 143), (1, 144), (1, 145), (1, 146), (1, 200), (1, 201), (1, 202), (1, 203),
    (1, 204),
];
/// The codes whose turn tells nothing yet counts as told: `FUN_00602594`
/// closes their cases (and 1, 2 and those without a case, through its
/// default) with 1 alone.
#[rustfmt::skip]
const STANDARD_SILENT: [u16; 36] = [
    1, 2, 4, 7, 8, 9, 14, 15, 17, 22, 23, 32, 33, 44, 45, 50, 53, 61, 63, 65,
    75, 78, 82, 83, 84, 89, 90, 95, 96, 132, 136, 137, 138, 139, 140, 141,
];
/// Code 51: in December (`_DAT_00b5cbdc` 12) a club whose money stands
/// under minus a million (`FUN_00621eac` against `DAT_00a3b348`) is told
/// 0xaa and books 7500 (`DAT_00a3b3c4`) on club +0x2c4.
const YEAR_END_DEBT: u16 = 51;
const YEAR_END_MONTH: i16 = 12;
const YEAR_END_TEXT: u16 = 0xaa;
const YEAR_END_SUM: i32 = 7500;
const YEAR_END_AT: usize = 0x2c4 + crate::finances::CLUB_TO_TEAM;

/// The law's family (11) and its happenings by weight: the four entries
/// at `0x88e04c` that `FUN_005e9eb9` registers with a cap of 0xffffffff,
/// which the picker `FUN_0060be4d` raises to the weights' sum of 6. 1
/// the association court's suspension, 2 nothing, 3 the fans' riots
/// after a last match lost away, 4 the tax people's ear for a rival
/// club's black cash.
const LAW_FAMILY: u16 = 11;
/// The code the law's happenings are told under.
const LAW_EVENT: u16 = 0x5b;
const LAW: [(u32, u16); 4] = [(1, 1), (3, 2), (1, 3), (1, 4)];
/// The riot fine (`DAT_00a3b37c`) and the black cash raid's cost of
/// account (`DAT_00a3b36c`) land on the club's other costs (club +0x2c0);
/// the raid spares a club whose black cash stands at `DAT_00a3b3bc` or
/// below. The riot strikes where the club's nuisance level (club +0x494,
/// the tickets' deduction) times a hundred does not fall short of a roll
/// of 500.
const LAW_RIOT_FINE: i32 = 100_000;
const LAW_RAID_COST: i32 = 200_000;
const LAW_POOR_CASH: i32 = 10_000;
const LAW_NUISANCE: usize = 0x494 + crate::finances::CLUB_TO_TEAM;
const LAW_OTHER_COSTS: usize = 0x2c0 + crate::finances::CLUB_TO_TEAM;
const LAW_TAKINGS: usize = 0x230 + crate::finances::CLUB_TO_TEAM;
const LAW_TAX: usize = 0x310 + crate::finances::CLUB_TO_TEAM;
/// The tax rate's base (`DAT_00b5dfaa`, [`crate::settlement`]): the raid
/// takes it of the black cash found.
const LAW_TAX_BASE: usize = 0xb5dfaa;
/// The court draws at most fifteen men before it gives up.
const LAW_TRIES: usize = 15;

/// The black cash's family (10, `FUN_005e9b22`): six scandals its box
/// brings once it holds more than `DAT_00a3b3bc` ([`LAW_POOR_CASH`]).
/// One of six is drawn, and drawn once more when its pick was met lately
/// (by the pick + 17000); a pick not met has its turn either way, with
/// the box paying `DAT_00a3b3bc` for picks 0 to 2 (text 0x2d6) or the
/// riot's hundred thousand ([`LAW_RIOT_FINE`], `DAT_00a3b37c`, text
/// 0x2d7) for picks 3 and 4 only over a box holding more than that, pick
/// 5 told bare (text 0x2d8, [`ROBBERY_TEXT`]) and emptying the box. The
/// fine is formatted into 0x2d6 and 0x2d7 (`FUN_005e9cfb`).
const CASH_FAMILY: u16 = 10;
/// The code the scandals are told under — the same 0x5c the box's
/// robberies tell under ([`ROBBERY_EVENT`]).
const CASH_EVENT: u16 = 0x5c;
const CASH_MET: i32 = 17_000;
const CASH_TRIES: usize = 2;
const CASH_SCANDALS: u32 = 6;
const CASH_FINE_TEXT: u16 = 0x2d6;
const CASH_BIG_FINE_TEXT: u16 = 0x2d7;

/// The media's family (3) and its happenings by weight: the thirty-one
/// entries at `0x88e370` that `FUN_005f3b97` registers with a cap of
/// 0xffffffff, which the picker `FUN_0060be4d` raises to the weights' sum
/// of 69 — the codes leave out 14 and 20, and the sentinel (0, 0) ends
/// the table.
const MEDIA_FAMILY: u16 = 3;
/// The code the media's happenings are told under — the same 0x61 the
/// club's own attacks tell under.
const MEDIA_EVENT: u16 = 0x61;
const MEDIA: [(u32, u16); 32] = [
    (1, 1),
    (10, 2),
    (5, 3),
    (5, 4),
    (1, 5),
    (2, 6),
    (3, 7),
    (4, 8),
    (1, 9),
    (3, 10),
    (1, 11),
    (4, 12),
    (4, 13),
    (1, 15),
    (2, 16),
    (2, 17),
    (1, 18),
    (1, 19),
    (1, 21),
    (1, 22),
    (1, 23),
    (1, 24),
    (1, 25),
    (2, 26),
    (2, 27),
    (4, 28),
    (1, 29),
    (1, 30),
    (1, 31),
    (1, 32),
    (1, 33),
    (0, 0),
];
/// What the media's choosers look at of a man: the knock lying on him (the
/// handle's +0x2f, which the record keeps as the day it lasts to, +0x1de),
/// out over six days (its +0x2c), and the second trait word's bit 2 that
/// code 9 asks for (`FUN_005eb968`).
const KNOCK_AT: usize = 0x1de;
const OUT_OVER: i32 = 6;
const TRAIT_TWO: u16 = 2;
/// The injuries the media's happenings bring, by code: the kind
/// (`FUN_00766b92`) and the days it gives it. 1 the club's doctor sends
/// him to the clinic (0x3b, 42 days); 2 a slipped disc (0x1b, 180); 4 the
/// flu (0x28, 2); 5 a torn muscle (0x3c, 42); 6 a fall when skiing (0x52,
/// 90); 9 a broken bone (0x3a, 14); 10 a chill (0x3d, 2); 25 a foul on
/// the pitch (0xb, 7); 26 a fall on the way (0x53, 3).
const MEDIA_INJURIES: [(u16, u8, i32); 9] = [
    (1, 0x3b, 42),
    (2, 0x1b, 180),
    (4, 0x28, 2),
    (5, 0x3c, 42),
    (6, 0x52, 90),
    (9, 0x3a, 14),
    (10, 0x3d, 2),
    (25, 0xb, 7),
    (26, 0x53, 3),
];
/// Code 8's tale: the coin's two texts as it falls (0xf8 flat, 0xf7
/// otherwise), the injuries they bring — a knock of the head (0x48) and a
/// back complaint (0x49), five days each — and five off the distractions
/// (`FUN_00701210`).
const TALE_TEXTS: [u16; 2] = [0xf8, 0xf7];
const TALE_INJURIES: [(u8, i32); 2] = [(0x48, 5), (0x49, 5)];
const TALE_DISTRACTED: i32 = -5;
/// Code 30's tale (0x784) costs two of the distractions as well.
const UNREST_TEXT: u16 = 0x784;
const UNREST_DISTRACTED: i32 = -2;
/// Code 11's news of the keeper benched (0xfc) takes two off the team's
/// being together (`FUN_00700a6d`).
const BENCH_TEXT: u16 = 0xfc;
const BENCH_MOOD: i32 = -2;
/// The plain news of the squad made fresh (0x108) and of its condition
/// (0x109), and what each does to every man: three points of freshness
/// (`FUN_005e5f40`, a hundredth a point) and three of condition
/// (`FUN_00411130) — the latter for a roll under seventy in a hundred.
const FRESH_NEWS: u16 = 0x108;
const FIT_NEWS: u16 = 0x109;
const SQUAD_GAIN: i32 = 3;
const FIT_ODDS: u32 = 100;
const FIT_UNDER: u32 = 0x46;
/// What the club has spent on its doctors (club +0x2ac, `DAT_00a3b348`):
/// under this the club sends a man to the clinic (1, 23) rather than
/// nurse him itself.
const MEDICAL_SPENT: usize = 0x2ac + crate::finances::CLUB_TO_TEAM;
const CLINIC_FROM: i32 = 500_000;
/// The club's mood (club +0x9e, the team's `mood`), under which its man
/// may be sent to a specialist (28).
const WORRIED_UNDER: u8 = 0x32;
/// The days out that ask for the newspaper (7: a hundred and more; 16:
/// thirty and more, of a kind lasting 70 days and more at the best care)
/// or seven days more in bed; code 31's twenty-two; and the thirty days
/// code 7's campaign takes off the absence.
const LONG_OUT: i32 = 100;
const NEWSPAPER_LESS: i32 = 30;
const OPERATION_FROM: i32 = 0x1e;
const OPERATION_LONG: u8 = 0x46;
const LONGER_IN_BED: i32 = 7;
const RELAPSE_FROM: i32 = 0x16;
/// A knock set to seven days (3), nought (12) or five (15), and code
/// 13's two days more on the knock's end.
const KNOCK_SHORT: u16 = 7;
const KNOCK_CLEARED: u16 = 0;
const KNOCK_LIGHT: u16 = 5;
const KNOCK_LONGER: u16 = 2;
/// The bits of the man's earlier cases (L+0x31, record +0x22b): 7 the
/// court's kinds and 8 a doping case (27 asks both), 0xc marked by the
/// club's clinic (23, 24).
const EARLIER_AT: usize = 0x22b;
const COURT_KINDS: u8 = 7;
const COURT_DOPING: u8 = 8;
const CLINIC_MARKS: u8 = 0xc;
/// A man the press carries to the court (27's 0x10f): a ban of 180 days
/// (`FUN_005db517(man, 0xb4)`), marked as at [`crate::court`].
const BROUGH_BEFORE_COURT: u16 = 0x10f;
const COURT_BAN_DAYS: i32 = 0xb4;
const COURT_MARK: u8 = 0x80;
/// Code 6's country (club +0x104) and its first days (before 31); code
/// 10's winter months; code 26's first days (6 to 8); code 29's one in a
/// hundred and twenty-five and code 30's one in seventy-five.
const SKIING_COUNTRY: u8 = 0xe;
const SKIING_DAYS: i32 = 0x1f;
const SKIED_IN_FROM: i32 = 6;
const SKIED_IN_TO: i32 = 8;
const DOPING_ODDS: u32 = 0x7d;
const UNREST_ODDS: u32 = 0x4b;
/// The doped in bit 2 of his doping byte (R+0x26d, `FUN_006ff99a`), and
/// the news of him the press tells (0x757).
const DOPED_FOR_PRESS: u8 = 2;
const DOPED_TEXT: u16 = 0x757;
/// A country whose clubs the calendar's rows stand for (1,
/// `FUN_00698f9c`), the level of a club outside the leagues (club
/// +0x105, the team's `level`), the first and last day a league match
/// stands on (`FUN_0062d73b`), and its matchdays' greatest.
const LEAGUE_KIND: u8 = 1;
const LEAGUE_OUTSIDE: u8 = 10;
const LEAGUE_FIRST_DAY: i16 = 0x28;
const LEAGUE_LAST_DAY: i16 = crate::calendar::DAYS as i16;
const LAST_MATCHDAY: u32 = 0x3b;
/// The parts of a man's contentment the media move: his being with the
/// team (+0x290, `FUN_00700a6d`) and his distractions (+0x294,
/// `FUN_00701210`).
const TEAM_PART: usize = 1;
const DISTRACTION_PART: usize = 5;

/// The ground's family and its texts: the delay by one week and by two,
/// the reasons ("Krankheit des Architekten" to "eines Bombenfundes").
const GROUND_FAMILY: u16 = 13;
const DELAY_ONE: (u16, u8) = (0x36c, 1);
const DELAY_TWO: (u16, u8) = (0x36d, 2);
const DELAY_REASONS: [u16; 10] = [0x36e, 0x36f, 0x370, 0x371, 0x372, 0x373, 0x374, 0x375, 0x376, 0x377];
/// The sub-record the stadium is stored back to (team +0x879).
const STORED_SUB: usize = 0x879;

/// The stadium's family (12, `FUN_006018ce`, logged "EreignisStadion"):
/// its twenty happenings by weight, the entries at `0x88ec30` that
/// `FUN_006017e3` registers at `DAT_00a326f0` with a cap of 0xffffffff,
/// raised to their sum of 221; met lately by the code + 15000, two draws
/// at most.
const STADIUM_FAMILY: u16 = 12;
const STADIUM: [(u32, u16); 20] = [
    (10, 1),
    (10, 2),
    (10, 3),
    (10, 4),
    (10, 5),
    (10, 6),
    (10, 7),
    (40, 8),
    (10, 9),
    (10, 10),
    (10, 11),
    (10, 12),
    (10, 13),
    (10, 14),
    (10, 15),
    (10, 16),
    (10, 17),
    (10, 18),
    (10, 19),
    (1, 20),
];
const STADIUM_MET: i32 = 15_000;
const STADIUM_DRAWS: usize = 2;
/// The pitch's wear (stadium +0x68): the football department's game
/// tears it up by 5 (0x23a), the fans mend 5 of 20 or more (0x23b), the
/// botched sowing of 11 or more tears it up by 10 (0x249, told after the
/// floodlights' 0x245, as the original does).
const FOOTBALL_WEAR: u8 = 5;
const MENDED_FROM: u8 = 0x14;
const MENDED: u8 = 5;
const SOWN_FROM: u8 = 0xb;
const SOWN_WEAR: u8 = 10;
/// The council's goodwill (club +0x500): a fan elected raises it by
/// 250 000 a class (`DAT_00a3b364` times club +0x11e0 + 1, team +0x875),
/// a friend not re-elected halves it when it stands over 50 000
/// (`DAT_00a3b38c`); over 500 000 (`DAT_00a3b348`) the city pays for an
/// under-soil heating (0x244) or floodlights (0x245) the stadium lacks,
/// at that price.
const GOODWILL: usize = 0x500 + crate::finances::CLUB_TO_TEAM;
const CLASS_AT: usize = 0x875;
const ELECTED_PER_CLASS: i32 = 250_000;
const HALVED_OVER: i32 = 50_000;
const GIFT_OVER: i32 = 500_000;
/// The stadium's costs (club +0x2d8, i64): the city's works on a
/// scoreboard from the second kind and the standing places (0x246), the
/// lawn carried out under four roofs of a stadium over 100 000 without a
/// movable pitch (0x7a7), each 50 000 (`DAT_00a3b38c`); new seats (0x72e)
/// at 10 000 for each full 5 000 seats and one more, a cleaning (0x72f)
/// at 10 000 for each full 5 000 places, rusty fences (0x730) at 10 000
/// for each full 10 000 places and one more (each times 1.0 at
/// `0x8913a4`, truncated).
const STADIUM_COSTS: usize = 0x2d8 + crate::finances::CLUB_TO_TEAM;
const WORKS_COST: i32 = 50_000;
const WORKS_SCOREBOARD_FROM: usize = 2;
const LAWN_OUT_OVER: i32 = 100_000;
const STEP: i32 = 10_000;

/// The fans' family (7, `FUN_005f72f0`), drawn as the trainer's: one of
/// six alike, met lately as its code + 20000, drawn again when it was,
/// twice met none; one not met takes the day, told or not.
const FAN_FAMILY: u16 = 7;
const FANS: [(u32, u16); 6] = [(1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6)];
const FAN_MET: i32 = 20_000;
const FAN_DRAWS: usize = 2;
const MERCHANDISE_EVENT: u16 = 0x59;

/// The detective's family (15, `FUN_005f76e1`), drawn as the fans': one of
/// nine alike — the table at `0x88e550` weighs nine ones and its codes run
/// 1 to 6 and 20 to 22 — met lately as its code + 0x5014, drawn again when
/// it was, twice met none; one not met takes the day, told or not.
const DETECTIVE_FAMILY: u16 = 15;
#[rustfmt::skip]
const DETECTIVE: [(u32, u16); 9] =
    [(1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6), (1, 20), (1, 21), (1, 22)];
const DETECTIVE_MET: i32 = 0x5014;
const DETECTIVE_TRIES: usize = 2;
/// The store's losses (`FUN_005f6eaf`), by the article kind they strike
/// (the range's first of it, `FUN_0061201f`): 500 scarves (kind 2) stolen
/// from 500 on (0x232); the toilet paper (6) stolen whenever there is
/// any (0x233); the flags (1, 0x234), the provocative scarves (4, 0x235)
/// and the shirts (0, 0x236, their pieces in its `%d`) all gone from 100
/// on.
const SCARVES_STOLEN: (i16, i32, u16) = (2, 500, 0x232);
const PAPER_STOLEN: (i16, u16) = (6, 0x233);
const ALL_GONE: [(i16, u16); 3] = [(1, 0x234), (4, 0x235), (0, 0x236)];
const ALL_GONE_FROM: i32 = 100;
/// The cheap lot of scarves (case 6): while the club has no shirt
/// contract running (club +0x5a9), the manufacturer offers 1000 scarves
/// for 6000 (`DAT_00a3b3c8`, 60 × `DAT_00a3b3fc`) in the question 0x17
/// (`FUN_005f2813`, text 0x237, "Ja, klar" / "Natürlich nicht"); the
/// first row would book the money on club +0x30c and the pieces on the
/// stock of the range's first scarves (kind 2). The question's window is
/// not built for it, so it is taken as refused: nothing booked and
/// nothing drawn, told all the same.
const SHIRT_YEARS_AT: usize = 0x5a9;

/// The trainer's family and its sixteen happenings (`FUN_005f4bab`):
/// the table at `0x88e420` that `FUN_005f4b93` registers, where the
/// sixth alone weighs two, so the draw goes below 17. One met lately
/// stands among the recent events as its code plus 18000; a second
/// draw after one, none after two.
const TRAINER_FAMILY: u16 = 5;
const TRAINER: [(u32, u16); 16] = [
    (1, 1),
    (1, 2),
    (1, 3),
    (1, 4),
    (1, 5),
    (2, 6),
    (1, 7),
    (1, 8),
    (1, 9),
    (1, 10),
    (1, 11),
    (1, 12),
    (1, 13),
    (1, 14),
    (1, 15),
    (1, 16),
];
const TRAINER_MET: i32 = 18_000;
const TRAINER_DRAWS: usize = 2;

/// The team-mates' family and its forty-five happenings by weight (the
/// table at `0x88e460`, registered by `FUN_005f54a7`, drawn by
/// `FUN_005f54bf` as the trainer's: met lately as its code plus 19000,
/// a second draw after one, none after two; `FUN_005f5556`).
const TEAMMATES_FAMILY: u16 = 6;
const TEAMMATES: [(u32, u16); 45] = [
    (1, 1),
    (1, 2),
    (1, 3),
    (1, 4),
    (6, 5),
    (1, 6),
    (1, 7),
    (1, 8),
    (1, 9),
    (1, 10),
    (1, 11),
    (1, 12),
    (1, 13),
    (1, 14),
    (1, 15),
    (1, 16),
    (1, 17),
    (1, 18),
    (1, 19),
    (1, 20),
    (1, 21),
    (1, 22),
    (1, 23),
    (1, 24),
    (1, 25),
    (1, 26),
    (10, 27),
    (10, 28),
    (1, 29),
    (1, 30),
    (1, 31),
    (25, 32),
    (25, 33),
    (4, 34),
    (2, 35),
    (1, 36),
    (2, 37),
    (2, 38),
    (1, 39),
    (1, 40),
    (1, 41),
    (40, 42),
    (20, 43),
    (5, 44),
    (5, 45),
];
const TEAMMATES_MET: i32 = 19_000;
/// A player-manager's friendships (`FUN_005f5556`'s 0x2c and 0x2d): the
/// team-mate his career's second list chose (record +0x1f66,
/// `FUN_006a6705`) takes to him while his contentment with the trainer
/// (`FUN_007008b9`) stands at ninety or more and he has no best friend;
/// his best friend in the squad drops him below it.
const BEFRIEND: u16 = 0x2c;
const FRIENDSHIP_ENDS: u16 = 0x2d;
const FRIENDLY_FROM: i32 = 0x5a;
/// "Ihr Spieler %s kündigt seine Freundschaft mit Ihnen auf." — the
/// original copies it as it stands, its `%s` unfilled (`FUN_005f1eaf`).
const FRIENDSHIP_ENDS_TEXT: u16 = 0x712;
/// The happenings that move his standing alone (`FUN_005f4c42`): the
/// code, its text, the board's confidence it asks (from, under), and
/// what it does to the public's liking and to the confidence
/// (`FUN_0041849a`).
const STANDING_HAPPENINGS: [(u16, u16, (i32, i32), i8, i32); 8] = [
    (3, 0x1e0, (0x51, i32::MAX), 0, -10),
    (4, 0x1e1, (i32::MIN, i32::MAX), -20, -10),
    (5, 0x1e2, (i32::MIN, 0x46), 0, 10),
    (6, 0x1e3, (i32::MIN, 0x50), 0, 5),
    (7, 0x1e4, (0x56, i32::MAX), 0, -5),
    (8, 0x1e5, (0x4c, i32::MAX), 0, -5),
    (12, 0x1e9, (0x42, i32::MAX), 0, -5),
    (13, 0x1ea, (i32::MIN, 0x50), 0, 5),
];
/// The board's make-up (club +0xf5, the team's `board`), 0 to 5: a
/// reshuffle steadies it (0x1de), a fool elected shakes it (0x1df).
const BOARD_MOST: u8 = 5;
const BOARD_STEADIED: u16 = 0x1de;
const BOARD_SHAKEN: u16 = 0x1df;
/// The president's speech in the dressing room (0x1e6): from five
/// league matchdays on and before the last, with training planned
/// today, under 60 of confidence, out of the cup and more than two
/// places short of the season's goal; the team's will to win ten up.
const SPEECH_FROM_MATCHDAY: i32 = 5;
const SPEECH_UNDER: i32 = 0x3c;
const SPEECH_SHORT: i32 = -2;
const SPEECH_TEXT: u16 = 0x1e6;
const SPEECH_WILL: i16 = 10;
/// The president's order to play a man from the start (0x1e7 the one in
/// best form, `FUN_005ec3fc`; 0x1e8 the strongest, `FUN_005ec4e1`): for
/// a manager standing under ten, a board of make-up under two, a full
/// eleven and the next match within a week, one fit man outside the
/// eleven; his record's +0x1e2 (the handle's +0xba) takes bit 0x10.
const ORDER_STANDING_UNDER: i32 = 10;
const ORDER_BOARD_UNDER: u8 = 2;
const ORDER_WITHIN: i32 = 7;
const ORDER_AT: usize = 0x1e2;
const ORDER_BIT: u16 = 0x10;
/// The fan clubs' open letter (0x74e): fans' liking (the record's
/// +0x127) from 81, confidence under 55, once (the state's bit 0x10),
/// and not for a man holding his club's majority; two onto the
/// confidence (`FUN_0041857b`).
const LETTER_LIKING_FROM: i8 = 0x51;
const LETTER_UNDER: i32 = 0x37;
const LETTER_SENT: u32 = 0x10;
const LETTER_GAIN: i32 = 2;
const LETTER_TEXT: u16 = 0x74e;
/// The president asks for the title (0x74f), once (the state's bit
/// 0x20): a first division's club not on the market, at no place yet,
/// before the twelfth half week, his contract three years or more
/// (the record's +0x172), his count at +0x180 two or more and the
/// board's make-up under four. His birthday present (0x750): on the
/// president's day (the team's +0x8f4, +0x8f5, +0x8f6), under full
/// confidence, without the majority. Both under 99, his name in.
const TITLE_CONTRACT_FROM: i16 = 3;
const TITLE_COUNT_FROM: i16 = 2;
const TITLE_BOARD_UNDER: u8 = 4;
const TITLE_HALF_WEEKS_UNDER: i16 = 0xc;
const TITLE_ASKED: u32 = 0x20;
const TITLE_TEXT: u16 = 0x74f;
const BIRTHDAY_AT: usize = 0x8f4;
const BIRTHDAY_TEXT: u16 = 0x750;
const PRESIDENT_EVENT: u16 = 99;

/// The board's family (16, `FUN_00610192`): one of eleven alike, drawn
/// once; met lately (its code + 21000) it is the day's none, else it
/// takes the day, told or not.
const BOARDROOM_FAMILY: u16 = 16;
const BOARDROOM: [(u32, u16); 11] =
    [(1, 1), (1, 2), (1, 3), (1, 4), (1, 5), (1, 6), (1, 7), (1, 8), (1, 9), (1, 10), (1, 11)];
const BOARDROOM_MET: i32 = 21_000;
/// The opposition's liking of him (the object's +0xa2, the record's
/// +0x198; `FUN_006c6149`, moved by `FUN_006c6158` through
/// `FUN_00418597`, held to 0..100) and five it moves by.
const OPPOSITION_LIKING_AT: usize = 0x198;
const OPPOSITION_MOVE: i16 = 5;
/// The opposition's strength (club +0xfc, the team's +0x871), 0 to 6
/// (`FUN_006c6221`).
const OPPOSITION_AT: usize = 0x871;
const OPPOSITION_MOST: u8 = 6;
/// Before the annual meeting the opposition blames the board for its
/// mismanagement, the club's money under minus three million (0x718,
/// `DAT_00a3b308`), or for its failure, the club four places or more
/// short of its season's goal (0x719).
const MISMANAGEMENT_UNDER: i64 = -3_000_000;
const MISMANAGEMENT_TEXT: u16 = 0x718;
const FAILURE_SHORT_FROM: i32 = 4;
const FAILURE_TEXT: u16 = 0x719;
/// The opposition's leader against him (0x71a: short of the goal, the
/// board's confidence not under the opposition's liking) or for him
/// (0x71b: not short, the confidence under it), the liking five down or
/// up.
const AGAINST_TEXT: u16 = 0x71a;
const FOR_TEXT: u16 = 0x71b;
/// The president and the opposition's leader in a television duel, the
/// leader the winner (0x71c, `FUN_00610071`): the opposition one
/// stronger.
const DUEL_TEXT: u16 = 0x71c;
/// The chairman stands by him (0x71d): confidence from 81 and the club
/// short of its goal; five onto the confidence (`FUN_0041857b`).
const BACKING_FROM: i32 = 0x51;
const BACKING_GAIN: i32 = 5;
const BACKING_TEXT: u16 = 0x71d;
/// He took the opposition's leader for the car park's man (0x71e): an
/// opposition under three strong; its liking five down.
const KEYS_UNDER: u8 = 3;
const KEYS_TEXT: u16 = 0x71e;
/// Fans call on the opposition's leader to save the club (0x71f): an
/// opposition five strong or more, the club in its league's relegation
/// places (`FUN_00677d72`).
const PROTEST_FROM: u8 = 5;
const PROTEST_TEXT: u16 = 0x71f;

/// One human club's own news of the day (`FUN_005ef842`'s second part):
/// for the club's human manager, if it has one. `today` is the day counter,
/// `league` the goal classes his board weighs the club by, `planned`
/// whether today's row of the club's plan holds training, `recent` the
/// events lately met. What it tells
/// goes to `posted`; the family drawn last is handed back, 0 for none or
/// for a day ended before the draw. Of the families' happenings the
/// training's ([`training`]), the trainer's ([`trainer`]), the fans' ([`fans`]), the ground's
/// ([`ground`]), the stadium's ([`stadium`]), the board's ([`boardroom`]), the law's ([`law`]), the
/// black cash's ([`cash_box`]) and the
/// media's ([`media`])
/// are built, and of the
/// team-mates' ([`teammates`]) a player-manager's friendships; the
/// salary dispute ([`crate::salary_dispute`]) leaves its question in
/// `asked`; the others take their draw of the day all the same. `mood` gives a man his
/// reasons, `medical` the default length of an injury's kind and
/// `calendar` the league's matchdays.
pub fn day(
    records: &mut Records,
    club: (u16, u16),
    today: i32,
    (league, mood, planned, medical, calendar): (&LeagueTables, &MoodTables, bool, &crate::medical::MedicalTables, &crate::calendar::Calendar),
    recent: &mut Vec<i32>,
    (posted, asked): (&mut Vec<Posted>, &mut Vec<crate::fine_question::Asked>),
    random: &mut Random,
) -> u16 {
    let Some(team) = records.team(club.0, club.1) else { return 0 };
    let Some(slot) = usize::from(team.humans()[1]).checked_sub(1) else { return 0 };
    let Some(m) = records.managers.get_mut(slot) else { return 0 };
    let state = m.get::<u32>(STATE_AT);
    for (bit, text) in [(STADIUM_DONE, STADIUM_DONE_TEXT), (GROUNDS_DONE, GROUNDS_DONE_TEXT)] {
        if state & bit != 0 {
            posted.push(Posted::plain(club, OWN_EVENT, text));
            m.put::<u32>(STATE_AT, state & !bit);
            return 0;
        }
    }
    if board(records, slot, club, league, posted, random)
        || deeds(records, slot, club, today, posted, random)
        || credit(records, club, random)
    {
        return 0;
    }
    let family = crate::news::weighed_within(&FAMILIES, FAMILIES_CAP, random);
    if family == TRAINING_FAMILY {
        training(records, (slot, club), today, (mood, planned), posted, random);
    } else if family == TRAINER_FAMILY {
        trainer(records, (slot, club), (league, planned), recent, posted, random);
    } else if family == TEAMMATES_FAMILY {
        teammates(records, (slot, club), recent, posted, random);
    } else if family == FAN_FAMILY {
        fans(records, club, recent, posted, random);
    } else if family == DETECTIVE_FAMILY {
        detective(records, club, recent, posted, random);
    } else if family == GROUND_FAMILY {
        ground(records, club, posted, random);
    } else if family == STADIUM_FAMILY {
        stadium(records, club, recent, posted, random);
    } else if family == BOARDROOM_FAMILY {
        boardroom(records, (slot, club), league, recent, posted, random);
    } else if family == MEDIA_FAMILY {
        media(records, club, today, (medical, calendar), posted, random);
    } else if family == MONEY_FAMILY {
        money(records, club, recent, posted, random);
    } else if family == STANDARD_FAMILY {
        standard(recent, random);
    } else if family == CASH_FAMILY {
        cash_box(records, (slot, club), recent, posted, random);
    } else if family == LAW_FAMILY {
        law(records, club, posted, random);
    } else if family == crate::salary_dispute::FAMILY {
        if let Some(dispute) = crate::salary_dispute::draw(records, (slot, club), random) {
            asked.push(crate::fine_question::Asked::Salary(dispute));
        }
    }
    family
}

/// The money's family (2, `FUN_005e60bc`): a happening drawn, and drawn
/// once more when it was met lately; one not met has its turn
/// ([`money_happening`]) and goes among the recent ones when it told.
/// Whether one had its turn.
pub fn money(records: &mut Records, club: (u16, u16), recent: &mut Vec<i32>, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    for _ in 0..MONEY_TRIES {
        let code = crate::news::weighed_within(&MONEY, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + MONEY_MET;
        if recent.contains(&key) {
            continue;
        }
        if money_happening(records, club, code, posted) {
            crate::news::add_recent(recent, key);
        }
        return true;
    }
    false
}

/// One of the money's happenings by its code (`FUN_005e6153`, which
/// logs it as "EreignisGeld"); whether it told. Of its 112 codes the
/// year-end debt ([`YEAR_END_DEBT`]) is built; the others tell nothing
/// here yet.
fn money_happening(records: &mut Records, club: (u16, u16), code: u16, posted: &mut Vec<Posted>) -> bool {
    let fund_prices = records.globals.fund_prices();
    let month = records.globals.get::<i16>(MONTH_AT);
    let Some(team) = records.team_mut(club.0, club.1) else { return false };
    match code {
        YEAR_END_DEBT => {
            if month != YEAR_END_MONTH || crate::finances::figure(team, fund_prices) >= -crate::licence::MILLION {
                return false;
            }
            let booked = team.get::<i32>(YEAR_END_AT);
            team.put::<i32>(YEAR_END_AT, booked.wrapping_add(YEAR_END_SUM));
            posted.push(Posted { club, code: MONEY_EVENT, text: YEAR_END_TEXT, fill: Fill::Money(YEAR_END_SUM, 0) });
            true
        }
        _ => false,
    }
}

/// The standard family (4, `FUN_006024fd`): a happening drawn, and drawn
/// once more when it was met lately; one not met has its turn and goes
/// among the recent ones when it told. Of `FUN_00602594`'s happenings
/// those that tell nothing ([`STANDARD_SILENT`]) are built; the others
/// tell nothing here yet. Whether one had its turn.
pub fn standard(recent: &mut Vec<i32>, random: &mut Random) -> bool {
    for _ in 0..STANDARD_TRIES {
        let code = crate::news::weighed_within(&STANDARD, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + STANDARD_MET;
        if recent.contains(&key) {
            continue;
        }
        if STANDARD_SILENT.contains(&code) {
            crate::news::add_recent(recent, key);
        }
        return true;
    }
    false
}

/// The board's family (16, `FUN_00610192`): a happening drawn once; one
/// met lately draws nothing more, one not met has its turn
/// ([`boardroom_happening`]) and goes among the recent ones when it
/// told. Whether one had its turn.
pub fn boardroom(
    records: &mut Records,
    (slot, club): (usize, (u16, u16)),
    league: &LeagueTables,
    recent: &mut Vec<i32>,
    posted: &mut Vec<Posted>,
    random: &mut Random,
) -> bool {
    let code = crate::news::weighed_within(&BOARDROOM, 0, random);
    if code == 0 {
        return false;
    }
    let key = i32::from(code) + BOARDROOM_MET;
    if recent.contains(&key) {
        return false;
    }
    if boardroom_happening(records, (slot, club), league, code, posted) {
        crate::news::add_recent(recent, key);
    }
    true
}

/// One of the board's happenings by its code (`FUN_00610207`), told
/// under 0x5f over the club's money (`FUN_00621eac`), the places it is
/// short of its goal (`FUN_00775f0a`), the board's confidence
/// (`FUN_007701b2`) against the opposition's liking and the relegation
/// places (`FUN_00677d72`); whether it told. 9 to 11 tell nothing but
/// count as told. No happening draws.
fn boardroom_happening(
    records: &mut Records,
    (slot, club): (usize, (u16, u16)),
    league: &LeagueTables,
    code: u16,
    posted: &mut Vec<Posted>,
) -> bool {
    let Some(team) = records.team(club.0, club.1) else { return false };
    let money = crate::finances::figure(team, records.globals.fund_prices());
    let short = crate::league::goal_missing(records, league, team);
    let strength = team.get::<u8>(OPPOSITION_AT);
    let confidence = crate::stock::confidence(records, slot);
    let liking = records.managers[slot].get::<i16>(OPPOSITION_LIKING_AT);
    let against = confidence - i32::from(liking);
    let going_down = crate::career::going_down(records, (club.0 as u8, club.1));
    let like = |records: &mut Records, by: i16| {
        records.managers[slot].put::<i16>(OPPOSITION_LIKING_AT, liking.wrapping_add(by).clamp(0, 100));
    };
    let (text, fill) = match code {
        1 if money < MISMANAGEMENT_UNDER => (MISMANAGEMENT_TEXT, Fill::Plain),
        2 if short >= FAILURE_SHORT_FROM => (FAILURE_TEXT, Fill::Plain),
        3 if short >= 1 && against >= 0 => {
            like(records, -OPPOSITION_MOVE);
            (AGAINST_TEXT, Fill::Plain)
        }
        4 if short < 1 && against < 0 => {
            like(records, OPPOSITION_MOVE);
            (FOR_TEXT, Fill::Plain)
        }
        5 => {
            if let Some(team) = records.team_mut(club.0, club.1) {
                team.put::<u8>(OPPOSITION_AT, strength.saturating_add(1).min(OPPOSITION_MOST));
            }
            (DUEL_TEXT, Fill::PresidentAndOpposition)
        }
        6 if confidence >= BACKING_FROM && short >= 1 => {
            let m = &mut records.managers[slot];
            m.set_confidence((i32::from(m.confidence()) + BACKING_GAIN).clamp(0, 100) as i16);
            (BACKING_TEXT, Fill::Plain)
        }
        7 if strength < KEYS_UNDER => {
            like(records, -OPPOSITION_MOVE);
            (KEYS_TEXT, Fill::Plain)
        }
        8 if strength >= PROTEST_FROM && going_down => (PROTEST_TEXT, Fill::Opposition),
        9..=11 => return true,
        _ => return false,
    };
    posted.push(Posted { club, code: BOARD_EVENT, text, fill });
    true
}

/// The trainer's family (5, `FUN_005f4bab`): a happening drawn, and
/// drawn again when it was met lately; one not met has its turn
/// ([`trainer_happening`]) and goes among the recent ones when it told.
/// Whether one had its turn — told or not, it takes the day.
pub fn trainer(
    records: &mut Records,
    (slot, club): (usize, (u16, u16)),
    (league, planned): (&LeagueTables, bool),
    recent: &mut Vec<i32>,
    posted: &mut Vec<Posted>,
    random: &mut Random,
) -> bool {
    for _ in 0..TRAINER_DRAWS {
        let code = crate::news::weighed_within(&TRAINER, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + TRAINER_MET;
        if !recent.contains(&key) {
            if trainer_happening(records, (slot, club), (league, planned), code, posted) {
                crate::news::add_recent(recent, key);
            }
            return true;
        }
    }
    false
}

/// One of the trainer's happenings by its code (`FUN_005f4c42`), all
/// told under 0x5f but the president's two under 99; whether it told.
/// No happening draws.
fn trainer_happening(
    records: &mut Records,
    (slot, club): (usize, (u16, u16)),
    (league, planned): (&LeagueTables, bool),
    code: u16,
    posted: &mut Vec<Posted>,
) -> bool {
    let confidence = crate::stock::confidence(records, slot);
    let dismissals = records.globals.get::<u8>(DISMISSALS) != 0;
    let Some(team) = records.team(club.0, club.1) else { return false };
    let board = team.board();
    let state = records.managers[slot].get::<u32>(STATE_AT);
    if let Some(&(_, text, (from, under), public, confidence_by)) = STANDING_HAPPENINGS.iter().find(|h| h.0 == code) {
        if confidence < from || confidence >= under {
            return false;
        }
        posted.push(Posted::plain(club, BOARD_EVENT, text));
        let m = &mut records.managers[slot];
        let liked = m.popularity();
        // (`FUN_004184d4` holds all three to 0..100 as signed bytes.)
        let by = [public, 0, 0];
        m.set_popularity(std::array::from_fn(|k| (liked[k] as i8).wrapping_add(by[k]).clamp(0, 100) as u8));
        m.set_confidence((i32::from(m.confidence()) + confidence_by).clamp(0, 100) as i16);
        return true;
    }
    match code {
        // `FUN_005f1e86(club, 0x5f, 0x1de/0x1df)` with the board's
        // make-up one up or down, only in a game with dismissals.
        1 | 2 => {
            let up = code == 1;
            if (up && board >= BOARD_MOST) || (!up && board == 0) || !dismissals {
                return false;
            }
            posted.push(Posted::plain(club, BOARD_EVENT, if up { BOARD_STEADIED } else { BOARD_SHAKEN }));
            if let Some(team) = records.team_mut(club.0, club.1) {
                team.set_board(if up { board + 1 } else { board - 1 });
            }
            true
        }
        // `FUN_0060b922` (`FUN_00692744` against `FUN_00692997`),
        // `FUN_005ea8cc`, `FUN_0063fdd4`, `FUN_00775fd7` and
        // `FUN_0069efe8(10)`.
        9 => {
            let played = crate::league::matchdays(records, team) as i32;
            let on = played >= SPEECH_FROM_MATCHDAY && played < crate::interview::matchdays(records, team);
            let reached = crate::league::goal_reached(records, league, team);
            let verdict = if reached < 1 { -crate::league::goal_missing(records, league, team) } else { reached };
            if !(on && planned && confidence < SPEECH_UNDER && out_of_the_cup(team) && verdict < SPEECH_SHORT) {
                return false;
            }
            posted.push(Posted::plain(club, BOARD_EVENT, SPEECH_TEXT));
            if let Some(team) = records.team_mut(club.0, club.1) {
                team.set_will_to_win((team.will_to_win() + SPEECH_WILL).clamp(-200, 200));
            }
            true
        }
        // `FUN_006a61e5`, `FUN_005ee46d`, `FUN_005ee4b0(club, 7)` and the
        // man by `FUN_006ff037` or `FUN_006a115b`, told by
        // `FUN_005ee5c0`.
        10 | 11 => {
            let eleven = team.lineup();
            let next = i32::from(team.next_day());
            let today = i32::from(records.globals.day() as i16);
            if records.managers[slot].standing() >= ORDER_STANDING_UNDER
                || board >= ORDER_BOARD_UNDER
                || eleven.contains(&0)
                || (next != 0 && today + ORDER_WITHIN < next)
            {
                return false;
            }
            let globals = &records.globals;
            let mut best = (-1, None);
            for id in team.players() {
                let Some(p) = records.player(id) else { continue };
                let out = |to| crate::load::days_to(globals, to) >= 1;
                if out(p.injured_to()) || out(p.long_to()) || out(p.away_to()) || eleven.contains(&id) || id > crate::mood::LAST_REAL_ID {
                    continue;
                }
                let value = if code == 10 {
                    crate::statistics::form_today(p)
                } else {
                    crate::lineup::strength(&crate::load::player(records, p), crate::load::fitness(p), p.doping())
                };
                if best.0 < value {
                    best = (value, Some(id));
                }
            }
            let Some(id) = best.1 else { return false };
            posted.push(Posted { club, code: BOARD_EVENT, text: if code == 10 { 0x1e7 } else { 0x1e8 }, fill: Fill::Named(id) });
            if let Some(p) = records.player_mut(id) {
                p.put::<u16>(ORDER_AT, p.get::<u16>(ORDER_AT) | ORDER_BIT);
            }
            true
        }
        // The object's +0x3b, +0x17dc and `FUN_00406b4f`.
        14 => {
            let m = &records.managers[slot];
            if (m.popularity()[1] as i8) < LETTER_LIKING_FROM
                || confidence >= LETTER_UNDER
                || state & LETTER_SENT != 0
                || crate::stock::majority(records, slot)
            {
                return false;
            }
            let m = &mut records.managers[slot];
            m.set_confidence((i32::from(m.confidence()) + LETTER_GAIN).clamp(0, 100) as i16);
            m.put::<u32>(STATE_AT, state | LETTER_SENT);
            posted.push(Posted::plain(club, BOARD_EVENT, LETTER_TEXT));
            true
        }
        // Club +0x105, `FUN_0069d71d`, the object's +0x66, club +0x109,
        // the object's +0x94, club +0xf5, the half week and +0x17dc.
        15 => {
            let m = &records.managers[slot];
            if team.level() != 0
                || team.legal_form() & 1 != 0
                || m.contract_years() < TITLE_CONTRACT_FROM
                || team.table_place() != 0
                || m.unrest_count() < TITLE_COUNT_FROM
                || board >= TITLE_BOARD_UNDER
                || records.globals.half_weeks() as i16 >= TITLE_HALF_WEEKS_UNDER
                || state & TITLE_ASKED != 0
            {
                return false;
            }
            records.managers[slot].put::<u32>(STATE_AT, state | TITLE_ASKED);
            posted.push(Posted { club, code: PRESIDENT_EVENT, text: TITLE_TEXT, fill: Fill::President });
            true
        }
        // `FUN_0069b650` and `FUN_00406b4f`.
        16 => {
            let [day, month, year] = records.globals.date();
            let birthday = u16::from(team.get::<u8>(BIRTHDAY_AT)) == day
                && u16::from(team.get::<u8>(BIRTHDAY_AT + 1)) == month
                && team.get::<u16>(BIRTHDAY_AT + 2) == year;
            if !birthday || confidence >= 100 || crate::stock::majority(records, slot) {
                return false;
            }
            posted.push(Posted { club, code: PRESIDENT_EVENT, text: BIRTHDAY_TEXT, fill: Fill::President });
            true
        }
        _ => false,
    }
}

/// The team-mates' family (6, `FUN_005f54bf`): a happening drawn, and
/// drawn again when it was met lately; one not met has its turn
/// ([`teammate_happening`]) and goes among the recent ones when it told.
/// Whether one had its turn.
pub fn teammates(
    records: &mut Records,
    (slot, club): (usize, (u16, u16)),
    recent: &mut Vec<i32>,
    posted: &mut Vec<Posted>,
    random: &mut Random,
) -> bool {
    for _ in 0..TRAINER_DRAWS {
        let code = crate::news::weighed_within(&TEAMMATES, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + TEAMMATES_MET;
        if !recent.contains(&key) {
            if teammate_happening(records, (slot, club), code, posted) {
                crate::news::add_recent(recent, key);
            }
            return true;
        }
    }
    false
}

/// One of the team-mates' happenings by its code (`FUN_005f5556`). Built:
/// the player-manager's two friendships, which always count as told.
/// 0x2c: the team-mate he means to befriend, found in the squad
/// (`FUN_006968c4`), becomes his own player's best friend
/// (`FUN_00703c28`) unless he has one or is not content enough with the
/// trainer — then the wish stands for another day; else, or when the
/// man is gone, the wish is cleared (`FUN_006a66dd(0)`). 0x2d: his own
/// player's best friend in the squad, discontented with the trainer,
/// ends it (`FUN_00703a0c` on the manager's player), told.
fn teammate_happening(records: &mut Records, (slot, club): (usize, (u16, u16)), code: u16, posted: &mut Vec<Posted>) -> bool {
    let own = crate::mood::LAST_REAL_ID + slot as u16 + 1;
    let in_squad = |records: &Records, id: u16| {
        id != 0 && records.team(club.0, club.1).is_some_and(|t| t.players().contains(&id))
    };
    let content = |records: &Records, id: u16| records.player(id).map_or(0, |p| crate::mood::parts(p)[0]);
    match code {
        BEFRIEND => {
            let friend = records.managers[slot].friend() as u16;
            if friend == 0 {
                return true;
            }
            if in_squad(records, friend) {
                let taken = records.player(friend).is_some_and(|p| p.best_friend() != 0);
                if taken || content(records, friend) < FRIENDLY_FROM {
                    return true;
                }
                crate::news::become_best_friends(records, friend, own);
            }
            records.managers[slot].set_friend(0);
            true
        }
        FRIENDSHIP_ENDS => {
            let best = records.player(own).map_or(0, |p| p.best_friend());
            if in_squad(records, best) && content(records, best) < FRIENDLY_FROM {
                let mut at = own;
                while let Some(p) = records.player_mut(at).filter(|p| p.best_friend() != 0) {
                    at = p.best_friend();
                    p.set_best_friend(0);
                }
                posted.push(Posted::plain(club, CHAT_EVENT, FRIENDSHIP_ENDS_TEXT));
            }
            true
        }
        _ => false,
    }
}

/// Whether the club went out of its cup tie (`FUN_0063fdd4`, the team's
/// +0x314 to +0x320): the leg lost, or with a second leg (+0x320's bits
/// 0x30) that one lost and the two together.
fn out_of_the_cup(team: &crate::records::Team) -> bool {
    let home = team.get::<u8>(0x314) == team.country() && team.get::<u16>(0x316) == u16::from(team.number());
    let [first, other_first, second, other_second] = [0x31c, 0x31d, 0x31e, 0x31f].map(|at| i32::from(team.get::<u8>(at)));
    let (own, other, own2, other2) =
        if home { (first, other_first, second, other_second) } else { (other_first, first, other_second, second) };
    if team.get::<u8>(0x320) & 0x30 == 0 {
        own < other
    } else {
        own2 < other2 && own + own2 < other + other2
    }
}

/// The law's family (11, `FUN_005e9ed1`): one happening weighed over the
/// four at `0x88e04c`; its code only runs through a debug line
/// ("EreignisRecht %d", `FUN_006c6380`) on the way. 2 tells nothing, 1
/// the court's suspension ([`court`]), 3 the fans' riots ([`riots`]) and
/// 4 the black cash raid ([`black_cash`]).
fn law(records: &mut Records, club: (u16, u16), posted: &mut Vec<Posted>, random: &mut Random) {
    match crate::news::weighed_within(&LAW, 0, random) {
        1 => court(records, club, posted, random),
        3 => riots(records, club, posted, random),
        4 => black_cash(records, club, posted, random),
        _ => {}
    }
}

/// Code 1: the association court suspends a man till his next league
/// game for a rough foul in a youth game (text 0x118, his name filled in)
/// — and clears the ban games he already serves, the sending-off's day
/// left with none standing (`FUN_00637177`'s write-back zeroes it with
/// the games); the new suspension the text promises never reaches the
/// record. Up to fifteen men are drawn ([`drawn`], none a manager or
/// away); a man stands for it with plain league-ban games on him (the
/// object's +0x35, its 0x40 and 0x80 bits clear). None found tells
/// nothing.
fn court(records: &mut Records, club: (u16, u16), posted: &mut Vec<Posted>, random: &mut Random) {
    let mut found = 0u16;
    for _ in 0..LAW_TRIES {
        if let Some(id) = drawn(records, club, random).filter(|&id| {
            records.player(id).is_some_and(|p| {
                let ([games, _], _) = crate::cards::league_ban_on_load(records, &p);
                games & 0x1f != 0 && games & 0xc0 == 0
            })
        }) {
            found = id;
            break;
        }
    }
    if found == 0 {
        return;
    }
    posted.push(Posted { club, code: LAW_EVENT, text: 0x118, fill: Fill::Named(found) });
    if let Some(p) = records.player_mut(found) {
        p.set_league_ban([0, 0]);
        p.set_sent_off_on(0);
    }
}

/// Code 3: the fans' riots after the last match, when one stands kept
/// (team +0x312 not 0xff, `FUN_0063fab8`), was a visiting one — league
/// away or a European game's first leg, its odd side byte
/// (`FUN_0063fb66`) — and was lost ([`lost_leg`], `FUN_0063fcb8`). Then
/// a roll of 500 against the club's nuisance level (+0x494): level times
/// a hundred falling short tells the two texts bare (`FUN_005f2199`),
/// else they come with a hundred thousand on the other costs — and the
/// money the original formats into 0x11b finds no place in its German,
/// so both ways tell the very same pair.
fn riots(records: &mut Records, club: (u16, u16), posted: &mut Vec<Posted>, random: &mut Random) {
    let Some(team) = records.team(club.0, club.1) else { return };
    let side = team.get::<u8>(0x312);
    if side == 0xff || side & 1 == 0 || !lost_leg(team) {
        return;
    }
    let fine = i32::from(team.get::<i16>(LAW_NUISANCE)) * 100 >= random.below(500) as i32;
    posted.push(Posted { club, code: LAW_EVENT, text: 0x11a, fill: Fill::Then(0x11b) });
    if fine {
        if let Some(t) = records.team_mut(club.0, club.1) {
            let old = t.get::<i32>(LAW_OTHER_COSTS);
            t.put(LAW_OTHER_COSTS, old.wrapping_add(LAW_RIOT_FINE));
        }
    }
}

/// The kept last match lost (`FUN_0063fcb8`): of the goals pair the
/// record keeps — the first leg's (+0x31c/+0x31d) while +0x320's bits
/// 0x30 stand clear, the second's (+0x31e/+0x31f) else — the club's own
/// goals fall short of the other side's.
fn lost_leg(team: &crate::records::Team) -> bool {
    let (own_at, other_at) =
        if team.get::<u8>(0x320) & 0x30 == 0 { (0x31c, 0x31d) } else { (0x31e, 0x31f) };
    let (first, other) = (i32::from(team.get::<u8>(own_at)), i32::from(team.get::<u8>(other_at)));
    let home = team.get::<u8>(0x314) == team.country() && team.get::<u16>(0x316) == u16::from(team.number());
    i32::from(if home { first } else { other }) < i32::from(if home { other } else { first })
}

/// Code 4: the tax people's ear for a rival club's black cash. Fewer
/// than two of the day's human clubs (`FUN_006355f4`,
/// [`crate::statistics::human_clubs`]) tell nothing; else one of the
/// others is drawn. A club without a manager (club +0x8b), or whose
/// black cash (its manager's +0x19c, nought without a trainer at club
/// +0x8a) stands at ten thousand or below, only gets its contentment
/// reckoned over (`FUN_0063a317`, not built). Else the black cash
/// question (template 0x13, `FUN_005f2813`) is put and, with no window
/// to ask it, answered by paying: the tax rate's base (`DAT_00b5dfaa`,
/// [`crate::settlement`]) times the cash, truncated, goes to the tax
/// paid (+0x310), the rest of the cash into the league's takings (+0x230,
/// "straight onto the club's account"), the black cash to nought and two
/// hundred thousand (`DAT_00a3b36c`) onto the other costs; the text
/// 0x11f names the tax as its `%s`, which the window writes. The
/// accounting entry (`FUN_0063de51`) is not built.
fn black_cash(records: &mut Records, club: (u16, u16), posted: &mut Vec<Posted>, random: &mut Random) {
    let clubs = crate::statistics::human_clubs(records);
    if clubs.len() < 2 {
        return;
    }
    let others: Vec<(u16, u16)> = clubs
        .into_iter()
        .filter(|&(country, number)| (u16::from(country), number as u16) != club)
        .map(|(country, number)| (u16::from(country), number as u16))
        .collect();
    let pick = random.below(others.len() as u32) as usize;
    let Some(&(country, number)) = others.get(pick) else { return };
    let Some(other) = records.team(country, number) else { return };
    let [trainer, manager] = other.humans();
    let Some(slot) = usize::from(manager).checked_sub(1) else { return };
    let cash = if trainer == 0 { 0 } else { records.managers.get(slot).map_or(0, |m| m.black_cash()) };
    if cash <= LAW_POOR_CASH {
        return;
    }
    let tax = crate::tickets::ftol(f64::from(records.globals.get::<f32>(LAW_TAX_BASE)) * f64::from(cash));
    posted.push(Posted { club: (country, number), code: LAW_EVENT, text: 0x11f, fill: Fill::Money(tax, 0) });
    if let Some(t) = records.team_mut(country, number) {
        let paid = t.get::<u32>(LAW_TAX);
        t.put(LAW_TAX, paid.wrapping_add(tax as u32));
        let took = t.get::<i32>(LAW_TAKINGS);
        t.put(LAW_TAKINGS, took.wrapping_add(cash - tax));
        let costs = t.get::<i32>(LAW_OTHER_COSTS);
        t.put(LAW_OTHER_COSTS, costs.wrapping_add(LAW_RAID_COST));
    }
    if let Some(m) = records.managers.get_mut(slot) {
        m.set_black_cash(0);
    }
}

/// The black cash's family (10, `FUN_005e9b22`): over a box of
/// [`LAW_POOR_CASH`] nothing is drawn; else one of six scandals, drawn
/// once more when its pick was met lately, has its turn — the box paying
/// the ten thousand fine (text 0x2d6) for picks 0 to 2, the riot's
/// hundred thousand ([`LAW_RIOT_FINE`], text 0x2d7) for picks 3 and 4
/// only over a box holding more than that, and pick 5 told bare (text
/// 0x2d8) and emptying the box. The met-lately pick is taken up whether
/// the box paid or not, and goes among the recent ones only when it did.
/// Whether the box paid.
fn cash_box(records: &mut Records, (slot, club): (usize, (u16, u16)), recent: &mut Vec<i32>, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    let mut cash = records.managers.get(slot).map_or(0, |m| m.black_cash());
    if cash <= LAW_POOR_CASH {
        return false;
    }
    for _ in 0..CASH_TRIES {
        let pick = random.below(CASH_SCANDALS);
        let key = pick as i32 + CASH_MET;
        if recent.contains(&key) {
            continue;
        }
        match pick {
            0..=2 => {
                posted.push(Posted { club, code: CASH_EVENT, text: CASH_FINE_TEXT, fill: Fill::Money(LAW_POOR_CASH, 0) });
                cash -= LAW_POOR_CASH;
            }
            3 | 4 if cash > LAW_RIOT_FINE => {
                posted.push(Posted { club, code: CASH_EVENT, text: CASH_BIG_FINE_TEXT, fill: Fill::Money(LAW_RIOT_FINE, 0) });
                cash -= LAW_RIOT_FINE;
            }
            5 => {
                posted.push(Posted::plain(club, CASH_EVENT, ROBBERY_TEXT));
                cash = 0;
            }
            _ => return false,
        }
        if let Some(m) = records.managers.get_mut(slot) {
            m.set_black_cash(cash);
        }
        crate::news::add_recent(recent, key);
        return true;
    }
    false
}

/// The training's family (1, `FUN_0060ec50`): nothing on the weekend's
/// days (`day % 7` 0 and 6), else one of twenty happenings drawn (sum
/// 1230) and told under 99. Built here: 1, the manager asked about the
/// training (question 0, `FUN_005f2813`) while the club has not yet
/// answered (club +0xdf8 bit 4) and its league has played under twenty
/// matchdays; its window is not built, so no answer is taken (the
/// first row would set the bit, the second take ten off the mood with
/// the will under 111); 6, 22 and 49 telling nothing; 18, the
/// co-trainer learning from a better human trainer; 19, the co-trainer
/// forgetting; 50, the co-trainer quarrelling (on a roll of 30 under
/// code 0x60). The units: 2, in winter (month over 11 or under 3) with
/// no match tomorrow, tomorrow's three units free (text 5); 3, with a
/// match tomorrow, today's free (6); 7, with a human trainer, the squad
/// fresher (10, [`fresher`]); 21, without one and no match tomorrow, a
/// note (0x1f); 25, out of a camp with tomorrow's units planned, those
/// free (0x27). The men: 27, the weakest keeper ([`weakest_keeper`])
/// with under two abilities learns the first word's bit 2 (0x29, by his
/// name); 43, a human trainer 33 to 40 years old who does not play
/// (0x40, told on all the same); 44, the squad's form under eight
/// ([`squad_form`]) in the manager's first week at the club (0x24e);
/// 45, past four matchdays with the club's three form fields (+0xd8)
/// each 0 or 1, the squad a point more content with the club and the
/// will to win one up (0x76c); and with training planned today, after a
/// roll each: 46, the team's mood ten down (0x76d); 47, a forward drawn
/// ten less content with his trainer (0x76e, told with the value); 48,
/// a man drawn of morale under 0x50 with a grievance of the low flags
/// taking the reason 0x1000 (0x76f, by his name). Whether it told.
const TRAINING_FAMILY: u16 = 1;
const TRAININGS: [(u32, u16); 20] = [
    (30, 1),
    (120, 2),
    (120, 3),
    (30, 6),
    (30, 7),
    (210, 0x11),
    (240, 0x12),
    (30, 0x13),
    (30, 0x15),
    (30, 0x16),
    (90, 0x19),
    (30, 0x1b),
    (30, 0x2b),
    (30, 0x2c),
    (30, 0x2d),
    (30, 0x2e),
    (30, 0x2f),
    (30, 0x30),
    (30, 0x31),
    (30, 0x32),
];
const TRAINING_EVENT: u16 = 99;
const WEEKEND: [i32; 2] = [0, 6];
/// Asked about the training (club +0xdf8 bit 4 once answered), while
/// its league has played under twenty matchdays.
const TRAINING_ANSWERED: u32 = 4;
const ASKED_UNDER: usize = 0x14;
/// The co-trainer's copy (`FUN_006317c6`) is his person's record from
/// +0x1e on: his kind at +6 (+0x24, the one `FUN_0040a1ec` reads of the
/// trainers), and at +0x14 (+0x32) the byte arm 18 wants at two or more.
const PERSON_KIND: usize = 0x24;
const LEARNS_FROM: usize = 0x32;
const LEARNS_FROM_LEAST: u8 = 2;
const LEARNT_TEXT: u16 = 0x1c;
/// He forgets from a kind of two on (0x1d, his name in its `%s` through
/// `FUN_005f2090`).
const FORGETS_FROM: i8 = 2;
const FORGOT_TEXT: u16 = 0x1d;
/// The quarrel: one day in thirty, his name in saq(0x771), under 0x60.
const QUARREL_ODDS: u32 = 0x1e;
const QUARREL_TEXT: u16 = 0x771;
const QUARREL_EVENT: u16 = 0x60;
/// Winter (`_DAT_00b5cbdc`, the month, over 11 or under 3) frees
/// tomorrow's units (5); a match tomorrow frees today's (6).
const MONTH_AT: usize = 0xb5cbdc;
const WINTER_AFTER: i16 = 0xb;
const WINTER_BEFORE: i16 = 3;
const WINTER_TEXT: u16 = 5;
const MATCH_TEXT: u16 = 6;
const FRESHER_TEXT: u16 = 0xa;
const NOTE_TEXT: u16 = 0x1f;
const FREED_TEXT: u16 = 0x27;
/// `FUN_005ee85a(club, 1)`: one man in ten fit gains a point of condition.
const FRESHER_ODDS: u32 = 10;
const FRESHER_GAIN: i16 = 100;
/// The main positions of a keeper and a forward (the handle's +3).
const KEEPER: u8 = 1;
const FORWARD: u8 = 10;
/// A keeper learns with abilities under this (`FUN_0074b34c`, good and
/// bad over the first nine bits), the first word's (+0xc) bit 2.
const KEEPER_ABILITIES_UNDER: u32 = 2;
const KEEPER_MASK: u16 = 0x1ff;
const LEARNT_ABILITY: u16 = 2;
const KEEPER_TEXT: u16 = 0x29;
/// The human trainer's age (`FUN_006a54d0`) told of, while he does not
/// play himself (the manager object's +0x26).
const TRAINER_AGES: std::ops::RangeInclusive<i32> = 0x21..=0x28;
const AGE_TEXT: u16 = 0x40;
/// The squad's form ([`squad_form`]) and the manager's days at the club
/// (`FUN_006fe28c`) under which the squad is said to be in poor shape.
const FORM_UNDER: i32 = 0x50;
const NEW_DAYS: i32 = 8;
const SHAPE_TEXT: u16 = 0x24e;
/// Past this many matchdays (`FUN_00692744`) with the club's form word
/// (+0xd8, team +0xfc) of three fields each 0 or 1.
const FORM_AFTER: usize = 4;
const FORM_AT: usize = 0xfc;
const FORM_TEXT: u16 = 0x76c;
/// The squad's contentment with the club (`FUN_005f09ff`,
/// `FUN_00700d27`) and the will to win (`FUN_0069efe8`), each one up.
const CLUB_PART: usize = 2;
/// One day in 150 the mood ten down (0x76d); in sixty a forward ten less
/// content with his trainer (0x76e); in fifteen a sulky man's reason.
const MOOD_ODDS: u32 = 0x96;
const MOOD_TEXT: u16 = 0x76d;
const FORWARD_ODDS: u32 = 0x3c;
const FORWARD_TEXT: u16 = 0x76e;
const SULK_ODDS: u32 = 0xf;
const SULK_UNDER: u8 = 0x50;
const GRIEVANCES: u32 = 0x8fff;
const SULK_REASON: u32 = 0x1000;
const SULK_TEXT: u16 = 0x76f;

fn training(
    records: &mut Records,
    (slot, club): (usize, (u16, u16)),
    today: i32,
    (mood, planned): (&MoodTables, bool),
    posted: &mut Vec<Posted>,
    random: &mut Random,
) -> bool {
    if WEEKEND.contains(&(today % 7)) {
        return false;
    }
    let code = crate::news::weighed_within(&TRAININGS, 0, random);
    if code == 0 {
        return false;
    }
    let Some(team) = records.team(club.0, club.1) else { return false };
    let human_trainer = team.humans()[0];
    let co = u16::try_from(team.co_trainer()).unwrap_or(0);
    let post = |posted: &mut Vec<Posted>, text, fill| posted.push(Posted { club, code: TRAINING_EVENT, text, fill });
    let weekday = (today % 7) as usize;
    // `FUN_0060bf0a`: a match tomorrow (`FUN_0062ae6a` on day + 1), read
    // off the club's next match day.
    let match_tomorrow = i32::from(team.next_day()) == today + 1;
    match code {
        2 => {
            let month = records.globals.get::<i16>(MONTH_AT);
            if (month > WINTER_AFTER || month < WINTER_BEFORE) && !match_tomorrow {
                post(posted, WINTER_TEXT, Fill::Plain);
                free_units(records, club, weekday + 1);
            }
            true
        }
        3 => {
            if !match_tomorrow {
                return false;
            }
            post(posted, MATCH_TEXT, Fill::Plain);
            free_units(records, club, weekday);
            true
        }
        7 => {
            if human_trainer == 0 {
                return false;
            }
            post(posted, FRESHER_TEXT, Fill::Plain);
            fresher(records, club, random);
            true
        }
        0x15 => {
            if human_trainer != 0 || match_tomorrow {
                return false;
            }
            post(posted, NOTE_TEXT, Fill::Plain);
            true
        }
        0x19 => {
            // `FUN_005eab71` (in a camp) or `FUN_005ea9e8` (tomorrow all
            // free) end it told, nothing freed.
            if crate::news::in_camp(records, club, today) || !units_planned(records, club, weekday + 1) {
                return true;
            }
            post(posted, FREED_TEXT, Fill::Plain);
            free_units(records, club, weekday + 1);
            true
        }
        1 => {
            if team.training_flags() & TRAINING_ANSWERED != 0 || crate::league::matchdays(records, team) >= ASKED_UNDER {
                return false;
            }
            // The question's window (`FUN_005f2813(mgr, club, 0)`) is not
            // built: no answer, nothing set.
            true
        }
        6 | 0x16 | 0x31 => true,
        0x12 => {
            if human_trainer == 0 || co == 0 {
                return false;
            }
            let trainer = trainer_kind(records, club);
            let Some(p) = records.persons.get_mut(usize::from(co)) else { return false };
            if p.get::<u8>(LEARNS_FROM) < LEARNS_FROM_LEAST || i16::from(p.get::<i8>(PERSON_KIND)) >= trainer {
                return false;
            }
            post(posted, LEARNT_TEXT, Fill::Plain);
            p.put::<i8>(PERSON_KIND, p.get::<i8>(PERSON_KIND).wrapping_add(1));
            true
        }
        0x13 => {
            let Some(p) = records.persons.get_mut(usize::from(co)).filter(|_| co != 0) else { return false };
            if p.get::<i8>(PERSON_KIND) < FORGETS_FROM {
                return false;
            }
            p.put::<i8>(PERSON_KIND, p.get::<i8>(PERSON_KIND).wrapping_sub(1));
            post(posted, FORGOT_TEXT, Fill::Staff(co));
            true
        }
        0x32 => {
            if random.below(QUARREL_ODDS) != 0 || co == 0 {
                return false;
            }
            posted.push(Posted { club, code: QUARREL_EVENT, text: QUARREL_TEXT, fill: Fill::Staff(co) });
            true
        }
        // `FUN_005eae11(club, 1)`, `FUN_0074b34c`, told by `FUN_005ee5c0`.
        0x1b => {
            let Some(id) = weakest_keeper(records, club) else { return false };
            let Some(p) = records.player_mut(id) else { return false };
            let mask = if p.positions()[0] == KEEPER { KEEPER_MASK } else { u16::MAX };
            let abilities = (p.good() & mask).count_ones() + (p.bad() & mask).count_ones();
            if abilities >= KEEPER_ABILITIES_UNDER || p.good() & LEARNT_ABILITY != 0 {
                return false;
            }
            p.set_good(p.good() | LEARNT_ABILITY);
            post(posted, KEEPER_TEXT, Fill::Named(id));
            true
        }
        // The human trainer's object (`FUN_006a426b(+0x8a)`), freed after.
        0x2b => {
            let Some(trainer) = usize::from(human_trainer).checked_sub(1) else { return false };
            let Some(m) = records.managers.get(trainer) else { return false };
            let born = chrono::NaiveDate::from_ymd_opt(
                i32::from(m.birth_year()),
                u32::from(m.birth_month()),
                u32::from(m.birth_day()),
            );
            let age = crate::free_agents::today(records).map_or(0, |d| crate::autolineup::age(born, d));
            if TRAINER_AGES.contains(&age) && m.playing() == 0 {
                post(posted, AGE_TEXT, Fill::Plain);
            }
            true
        }
        0x2c => {
            if squad_form(records, team) >= FORM_UNDER || crate::goodbye::days_at_club(records, slot) >= NEW_DAYS {
                return false;
            }
            post(posted, SHAPE_TEXT, Fill::Plain);
            true
        }
        0x2d => {
            if crate::league::matchdays(records, team) <= FORM_AFTER {
                return false;
            }
            let form = team.get::<u16>(FORM_AT);
            let field = |shift: u16| form >> shift & 7;
            // The third field's 1 is asked of the second's bits again,
            // as the original does.
            if !(field(0) <= 1 && field(3) <= 1 && (field(6) == 0 || field(3) == 1)) {
                return false;
            }
            post(posted, FORM_TEXT, Fill::Plain);
            for id in team.players() {
                if let Some(p) = records.player_mut(id) {
                    crate::mood::change(p, CLUB_PART, 1);
                }
            }
            if let Some(team) = records.team_mut(club.0, club.1) {
                team.set_will_to_win((team.will_to_win() + 1).clamp(-200, 200));
            }
            true
        }
        // `FUN_005ea8cc` asked after the roll; the mood by `FUN_007147ce`.
        0x2e => {
            if random.below(MOOD_ODDS) != 0 || !planned {
                return false;
            }
            post(posted, MOOD_TEXT, Fill::Plain);
            if let Some(team) = records.team_mut(club.0, club.1) {
                team.set_mood((i32::from(team.mood()) - 10).clamp(0, 200) as u8);
            }
            true
        }
        // `FUN_005ebbf6(club, 1)`; the value pair of `FUN_00601043`: the
        // part as the reasons leave it (`FUN_007008b9`) before, the byte
        // the setter wrote (`FUN_007007a1(-10)`) after.
        0x2f => {
            if random.below(FORWARD_ODDS) != 0 || !planned {
                return false;
            }
            let Some(id) = drawn(records, club, random) else { return false };
            let Some(p) = records.player_mut(id).filter(|p| p.positions()[0] == FORWARD) else { return false };
            let before = i16::try_from(crate::mood::parts(p)[0]).unwrap_or(0);
            crate::mood::change_trainer(p, -10);
            let value = crate::event_text::Value { art: 0, before, after: i16::from(p.contentment()[0]) };
            post(posted, FORWARD_TEXT, Fill::Value(id, value));
            true
        }
        // His morale (the handle's +0xca) and flags (+0x20); the reason by
        // `FUN_00770800`, the text by `sprintf` with `FUN_006feb4d`.
        0x30 => {
            if random.below(SULK_ODDS) != 0 || !planned {
                return false;
            }
            let Some(id) = drawn(records, club, random) else { return false };
            let Some(p) = records.player_mut(id) else { return false };
            if p.morale() >= SULK_UNDER || p.flags() & GRIEVANCES == 0 {
                return false;
            }
            mood.set_reasons(p, SULK_REASON);
            post(posted, SULK_TEXT, Fill::Named(id));
            true
        }
        _ => false,
    }
}

/// The weakest keeper (`FUN_005eae11(club, 1)`): over the squad in its
/// order the men of main position 1 out under seven days (the handle's
/// +0x2c), the first of the least strength (+2); none when he is a
/// manager or stands away from the club (+0x6a).
fn weakest_keeper(records: &Records, club: (u16, u16)) -> Option<u16> {
    let team = records.team(club.0, club.1)?;
    let mut weakest: Option<(u16, u8)> = None;
    for id in team.players() {
        let Some(p) = records.player(id) else { continue };
        if p.positions()[0] != KEEPER || crate::training_day::days_out(records, p) >= 7 {
            continue;
        }
        if weakest.is_none_or(|(_, strength)| p.strength() < strength) {
            weakest = Some((id, p.strength()));
        }
    }
    let (id, _) = weakest?;
    (id <= crate::mood::LAST_REAL_ID && records.player(id).is_some_and(|p| p.away_to()[0] == 0)).then_some(id)
}

/// One man drawn over the squad (`FUN_005ebbf6(club, 1)`): none a
/// manager or away from the club.
fn drawn(records: &Records, club: (u16, u16), random: &mut Random) -> Option<u16> {
    let team = records.team(club.0, club.1)?;
    let id = *team.players().get(random.below(u32::from(team.player_count())) as usize)?;
    (id <= crate::mood::LAST_REAL_ID && records.player(id).is_some_and(|p| p.away_to()[0] == 0)).then_some(id)
}

/// The squad's form (`FUN_00677346`): its men's form today
/// (`FUN_006ff037`) summed in a short, times ten over their number; ten
/// for none.
fn squad_form(records: &Records, team: &crate::records::Team) -> i32 {
    let count = i32::from(team.player_count() as i16);
    if count == 0 {
        return 10;
    }
    let sum = team
        .players()
        .into_iter()
        .filter_map(|id| records.player(id))
        .fold(0i16, |sum, p| sum.wrapping_add(crate::statistics::form_today(p) as i16));
    i32::from(sum) * 10 / count
}

/// The club's plan row of a day (+0xc0a + day * 3), in the extra data
/// of its human ([`crate::records::Extra::plan`]); none for the others.
fn plan_row(records: &mut Records, club: (u16, u16)) -> Option<&mut crate::records::Extra> {
    let slot = records.team(club.0, club.1).and_then(|t| usize::from(t.human()).checked_sub(1))?;
    records.extras.get_mut(slot)
}

/// A day's three units free (`FUN_0074d5a6`: 0xb into each).
fn free_units(records: &mut Records, club: (u16, u16), day: usize) {
    let Some(extra) = plan_row(records, club) else { return };
    let mut plan = extra.plan();
    if let Some(row) = plan.get_mut(day * crate::training::SESSIONS..(day + 1) * crate::training::SESSIONS) {
        row.fill(crate::training::FREE);
    }
    extra.set_plan(plan);
}

/// Whether a day has a unit planned (`FUN_005ea9e8`: any of its three
/// not 0xb).
fn units_planned(records: &mut Records, club: (u16, u16), day: usize) -> bool {
    plan_row(records, club).is_some_and(|extra| {
        extra.plan()[day * crate::training::SESSIONS..][..crate::training::SESSIONS]
            .iter()
            .any(|&unit| unit != crate::training::FREE)
    })
}

/// `FUN_005ee85a(club, 1)`: over the squad in its order every man no
/// injury keeps out (the handle's +0x2c at 0) is rolled at a tenth and on
/// its 0 gains a point of condition (`FUN_00411130`, the record's +0x1ce
/// in hundredths, wrapped, then held within 0 and 10000).
fn fresher(records: &mut Records, club: (u16, u16), random: &mut Random) {
    let squad = records.team(club.0, club.1).map_or_else(Vec::new, |t| t.players());
    for id in squad {
        if !records.player(id).is_some_and(|p| crate::training_day::days_out(records, p) < 1) {
            continue;
        }
        if random.below(FRESHER_ODDS) == 0
            && let Some(p) = records.player_mut(id)
        {
            p.set_condition(p.condition().wrapping_add(FRESHER_GAIN).clamp(0, 10_000));
        }
    }
}

/// The trainer's kind the training weighs (`FUN_0040a1ec`): a human
/// trainer's standing (`FUN_0040a168`, `FUN_006a61e5`), else the kind of
/// the first staff person standing (club +0x7e, else +0x80), else two.
pub(crate) fn trainer_kind(records: &Records, club: (u16, u16)) -> i16 {
    records.team(club.0, club.1).map_or(2, |team| trainer_kind_of(records, team))
}

/// [`trainer_kind`] over a club object already in hand.
pub(crate) fn trainer_kind_of(records: &Records, team: &crate::records::Team) -> i16 {
    match team.humans()[0] {
        0 => {
            let staff = team.staff();
            match if staff[0] != 0 { staff[0] } else { staff[1] } {
                0 => 2,
                id => records.persons.get(usize::from(id)).map_or(0, |p| i16::from(p.get::<i8>(PERSON_KIND))),
            }
        }
        human => records.managers.get(usize::from(human) - 1).map_or(0, |m| m.standing() as i16),
    }
}

/// The ground's family (13): a stand being built is held up
/// (`FUN_0060229f`). The stadium played in (`FUN_00638335` with -1, the
/// club +0x104/+0x103) with weeks of building left on its stands: one of
/// those drawn, one of the ten reasons (`DAT_0088ec8c`, texts 0x36e to
/// 0x377), and on a coin's 0 two weeks more (0x36d), else one (0x36c);
/// stored back to the sub-record the team names (`FUN_0063865c` with -1,
/// team +0x879) and told under 0x5d (the poster's last value, 2, is read
/// by nothing, `FUN_004962e7`). Whether it told; nothing drawn when no
/// stand is building.
pub fn ground(records: &mut Records, club: (u16, u16), posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    let Ok(country) = u8::try_from(club.0) else { return false };
    let Some(mut subs) = crate::stadium::subs(records, country, club.1) else { return false };
    let Some(mut sub) = subs.first().cloned() else { return false };
    let building: Vec<usize> = (0..crate::stadium::STANDS).filter(|&s| sub.weeks(s) != 0).collect();
    if building.is_empty() {
        return false;
    }
    let stand = building[random.below(building.len() as u32) as usize];
    let reason = DELAY_REASONS[random.below(DELAY_REASONS.len() as u32) as usize];
    let (text, weeks) = if random.below(2) == 0 { DELAY_TWO } else { DELAY_ONE };
    sub.set_weeks(stand, sub.weeks(stand).wrapping_add(weeks));
    let stored = records.team(club.0, club.1).map_or(0, |t| usize::from(t.get::<u8>(STORED_SUB)));
    if let Some(at) = subs.get_mut(stored) {
        *at = sub;
        crate::stadium::store(records, country, club.1, &subs);
    }
    posted.push(Posted { club, code: OWN_EVENT, text, fill: Fill::Delay(stand as u8, reason) });
    true
}

/// The stadium's family (12, `FUN_006018ce`): a happening drawn, and
/// drawn again when it was met lately or told nothing; one that told
/// goes among the recent ones. Whether one told.
pub fn stadium(records: &mut Records, club: (u16, u16), recent: &mut Vec<i32>, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    for _ in 0..STADIUM_DRAWS {
        let code = crate::news::weighed_within(&STADIUM, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + STADIUM_MET;
        if !recent.contains(&key) && stadium_happening(records, club, code, posted, random) {
            crate::news::add_recent(recent, key);
            return true;
        }
    }
    false
}

/// One of the stadium's happenings by its code (`FUN_00601965`), over
/// the stadium played in (`FUN_00638335` with -1), stored back as the
/// ground's family stores it (`FUN_0063865c`); told under 0x5d. Whether
/// it told: 8, 12, 13 and 15 tell nothing and count as told, 3 to 5 never
/// do (a club's +0xb44 against `DAT_00b5cbd4` and +0xb4c, nothing after),
/// 19 counts as told on a coin's 0 and 20 draws one in five.
fn stadium_happening(records: &mut Records, club: (u16, u16), code: u16, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    use crate::stadium::Comfort;
    let Ok(country) = u8::try_from(club.0) else { return false };
    let Some(mut subs) = crate::stadium::subs(records, country, club.1) else { return false };
    let Some(mut sub) = subs.first().cloned() else { return false };
    let Some(team) = records.team(club.0, club.1) else { return false };
    let goodwill = team.get::<i32>(GOODWILL);
    let class = i32::from(team.get::<u8>(CLASS_AT));
    let plain = |posted: &mut Vec<Posted>, text: u16| posted.push(Posted::plain(club, OWN_EVENT, text));
    let set_goodwill = |records: &mut Records, to: i32| {
        if let Some(t) = records.team_mut(club.0, club.1) {
            t.put::<i32>(GOODWILL, to);
        }
    };
    let mut store = |records: &mut Records, sub: crate::stadium::Sub| {
        let stored = records.team(club.0, club.1).map_or(0, |t| usize::from(t.get::<u8>(STORED_SUB)));
        if let Some(at) = subs.get_mut(stored) {
            *at = sub;
            crate::stadium::store(records, country, club.1, &subs);
        }
    };
    let mut cost = None;
    match code {
        1 => {
            plain(posted, 0x23a);
            sub.set_wear(sub.wear().wrapping_add(FOOTBALL_WEAR));
            store(records, sub);
        }
        2 => {
            if sub.wear() < MENDED_FROM {
                return false;
            }
            sub.set_wear(sub.wear() - MENDED);
            store(records, sub);
            plain(posted, 0x23b);
        }
        6 => {
            plain(posted, 0x23f);
            set_goodwill(records, goodwill.wrapping_add(ELECTED_PER_CLASS.wrapping_mul(class + 1)));
        }
        7 => {
            if goodwill <= HALVED_OVER {
                return false;
            }
            plain(posted, 0x240);
            set_goodwill(records, goodwill / 2);
        }
        9 | 10 => {
            let (comfort, text) = if code == 9 { (Comfort::UnderSoilHeating, 0x244) } else { (Comfort::Floodlights, 0x245) };
            if goodwill <= GIFT_OVER || sub.has(comfort) {
                return false;
            }
            sub.add(comfort);
            store(records, sub);
            set_goodwill(records, goodwill.wrapping_sub(GIFT_OVER));
            plain(posted, text);
        }
        11 => {
            let standing: i32 = (0..crate::stadium::STANDS).map(|s| i32::from(sub.standing(s))).sum();
            if sub.scoreboard() < WORKS_SCOREBOARD_FROM || standing == 0 {
                return false;
            }
            cost = Some((0x246, WORKS_COST));
        }
        14 => {
            if sub.wear() < SOWN_FROM {
                return false;
            }
            plain(posted, 0x245);
            sub.set_wear(sub.wear().wrapping_add(SOWN_WEAR));
            store(records, sub);
            plain(posted, 0x249);
        }
        16 => {
            let seats: i32 = (0..crate::stadium::STANDS).map(|s| i32::from(sub.seats(s))).sum();
            if seats == 0 {
                return false;
            }
            cost = Some((0x72e, (seats * 2 / STEP + 1) * STEP));
        }
        17 => {
            let amount = sub.capacity().wrapping_mul(2) / STEP * STEP;
            if amount == 0 {
                return false;
            }
            cost = Some((0x72f, amount));
        }
        18 => cost = Some((0x730, sub.capacity().wrapping_add(STEP) / STEP * STEP)),
        19 => return random.below(2) == 0,
        20 => {
            if random.below(5) != 0 {
                return false;
            }
            if sub.capacity() <= LAWN_OUT_OVER || !(0..crate::stadium::STANDS).all(|s| sub.roof(s)) || sub.has(Comfort::Pitch) {
                return true;
            }
            cost = Some((0x7a7, WORKS_COST));
        }
        8 | 12 | 13 | 15 => {}
        _ => return false,
    }
    if let Some((text, amount)) = cost {
        posted.push(Posted { club, code: OWN_EVENT, text, fill: Fill::Money(amount, 0) });
        if let Some(t) = records.team_mut(club.0, club.1) {
            t.put::<i64>(STADIUM_COSTS, t.get::<i64>(STADIUM_COSTS).wrapping_add(i64::from(amount)));
        }
    }
    true
}

/// The fans' family (7, `FUN_005f72f0`): a happening drawn, and drawn
/// again when it was met lately; one not met has its turn
/// ([`fan_happening`]) and goes among the recent ones when it told.
/// Whether one had its turn.
pub fn fans(records: &mut Records, club: (u16, u16), recent: &mut Vec<i32>, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    for _ in 0..FAN_DRAWS {
        let code = crate::news::weighed_within(&FANS, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + FAN_MET;
        if !recent.contains(&key) {
            if fan_happening(records, club, code, posted) {
                crate::news::add_recent(recent, key);
            }
            return true;
        }
    }
    false
}

/// One of the fans' happenings by its code (`FUN_005f6eaf`), over the
/// club's merchandise range (`FUN_00614089`, written back by
/// `FUN_0061412d` when a stock changed), told under 0x59. Whether it
/// told: every case does, an article missing or short of stock as well,
/// but the offer while a shirt contract runs. No happening draws.
fn fan_happening(records: &mut Records, club: (u16, u16), code: u16, posted: &mut Vec<Posted>) -> bool {
    let Some(team) = records.team(club.0, club.1) else { return true };
    let shirt_years = team.get::<u8>(SHIRT_YEARS_AT + crate::finances::CLUB_TO_TEAM);
    let slot = usize::from(team.human()).checked_sub(1);
    let Some((mut range, slot)) = Range::of(records, team).zip(slot) else { return code != 6 || shirt_years == 0 };
    let hit = |range: &Range, kind: i16| range.place_of(kind).map(|place| (place, range.stock(place)));
    let (place, left, text, fill) = match code {
        1 => {
            let (kind, from, text) = SCARVES_STOLEN;
            match hit(&range, kind) {
                Some((place, stock)) if stock >= from => (place, stock - from, text, Fill::Plain),
                _ => return true,
            }
        }
        2 => match hit(&range, PAPER_STOLEN.0) {
            Some((place, stock)) if stock != 0 => (place, 0, PAPER_STOLEN.1, Fill::Plain),
            _ => return true,
        },
        3..=5 => {
            let (kind, text) = ALL_GONE[usize::from(code) - 3];
            match hit(&range, kind) {
                Some((place, stock)) if stock >= ALL_GONE_FROM => {
                    (place, 0, text, if code == 5 { Fill::Number(stock) } else { Fill::Plain })
                }
                _ => return true,
            }
        }
        // The offer, refused.
        6 => return shirt_years == 0,
        _ => return true,
    };
    posted.push(Posted { club, code: MERCHANDISE_EVENT, text, fill });
    range.set_stock(place, left);
    range.write(records, slot);
    true
}

/// The detective's family (15, `FUN_005f76e1`): one of nine drawn
/// ([`DETECTIVE`]), drawn again when it was met lately; one not met has its
/// turn ([`detective_happening`]) and goes among the recent ones when it
/// told. Whether one had its turn.
pub fn detective(records: &mut Records, club: (u16, u16), recent: &mut Vec<i32>, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    for _ in 0..DETECTIVE_TRIES {
        let code = crate::news::weighed_within(&DETECTIVE, 0, random);
        if code == 0 {
            return false;
        }
        let key = i32::from(code) + DETECTIVE_MET;
        if !recent.contains(&key) {
            if detective_happening(records, club, code, posted, random) {
                crate::news::add_recent(recent, key);
            }
            return true;
        }
    }
    false
}

/// The news of the watched man, its nine texts by the happening's code
/// (`FUN_005ee5c0` under 0x59).
const DETECTIVE_NEWS: u16 = 0x59;
const DETECTIVE_TEXTS: [u16; 9] = [0x3a5, 0x3a6, 0x3a7, 0x3a8, 0x3a9, 0x3aa, 0x3ab, 0x3ac, 0x3ad];
/// The man's second trait word (the handle's +0x12, the record's +0x1ca):
/// the Musterprofi's bit, which lets the happening pass; and the nude
/// model's bit, whose man takes no roll of twenty.
const TRAITS_SECOND_AT: usize = 0x1ca;
const MUSTERPROFI: u16 = 0x100;
const MODEL_TRAIT: u16 = 0x200;
/// The chance in twenty that a happening tells of a plain man.
const TELLS_UNDER: u32 = 20;

/// One of the detective's happenings (`FUN_005f73a9`): one of the club's
/// men drawn; a Musterprofi passes, and one without the nude model's bit
/// unless one in twenty falls nought. The happening tells only of the man
/// the manager set the detective on (the club's watched word +0xdf4, the
/// extra's [`crate::records::Extra::detective`], 0 nobody): happenings 1
/// to 6 first note him an offence (`FUN_00702d95(1)`,
/// [`crate::discipline::note_offence`]) and tire him a point, two for 2
/// (`FUN_005e5f40`), and 20 to 22 only tell; all post [`DETECTIVE_TEXTS`].
/// A club without a man passes. Whether it told.
fn detective_happening(records: &mut Records, club: (u16, u16), code: u16, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    let Some(team) = records.team(club.0, club.1) else { return false };
    let squad = team.players();
    let watched = usize::from(team.human()).checked_sub(1).and_then(|slot| records.extras.get(slot)).map_or(0, |extra| extra.detective());
    if squad.is_empty() {
        return false;
    }
    let id = squad[random.below(squad.len() as u32) as usize];
    let Some(p) = records.player_mut(id) else { return false };
    let traits = p.get::<u16>(TRAITS_SECOND_AT);
    if traits & MUSTERPROFI != 0 {
        return false;
    }
    if traits & MODEL_TRAIT == 0 && random.below(TELLS_UNDER) != 0 {
        return false;
    }
    if (1..=6).contains(&code) {
        crate::discipline::note_offence(p, 1);
        let mut fresh = p.freshness();
        let by = if code == 2 { -2 } else { -1 };
        fresh[0] = (i32::from(fresh[0]) + by * 100).clamp(0, 10_000) as i16;
        p.set_freshness(fresh);
    }
    if id == watched {
        let at = usize::from(if code <= 6 { code - 1 } else { code - 14 });
        posted.push(Posted { club, code: DETECTIVE_NEWS, text: DETECTIVE_TEXTS[at], fill: Fill::Named(id) });
    }
    true
}

/// The media's family (3, `FUN_005f3baf`): one happening drawn from the
/// table above. Most are told under 0x61 over a man of the squad the
/// happening's chooser names ([`media_man`]); the two of the squad as a
/// whole (21, 22) tell plainly and move every man; those that tell
/// nothing (17, 19, 32, 33) and the two that only ask the manager a
/// question (18, 28) still had their turn. Whether one had it.
///
/// Two chains are known and left unbuilt, and neither draws anything here
/// where the original draws: code 29's doped man goes past the telling
/// into the headline's machinery (`FUN_00638335`, `FUN_00789c32`), the
/// doping report (`FUN_006ffb14`) and his national team and the swap pool
/// (`FUN_0070de6c`, whose `FUN_0066d975` does draw) — so a doped man is
/// only told; and the questions of 18 and 28 (`FUN_005f2813`) have no
/// window, so nothing of an answer's bookkeeping (the manager's
/// contentment, the club's +0x2c0 and +0x2ac) is written, while code 28's
/// gate of the club's mood is kept.
pub fn media(
    records: &mut Records,
    club: (u16, u16),
    today: i32,
    (medical, calendar): (&crate::medical::MedicalTables, &crate::calendar::Calendar),
    posted: &mut Vec<Posted>,
    random: &mut Random,
) -> bool {
    let code = crate::news::weighed_within(&MEDIA, 0, random);
    if code == 0 {
        return false;
    }
    let Some(team) = records.team(club.0, club.1) else { return false };
    let spent = team.get::<i32>(MEDICAL_SPENT);
    let country = team.country();
    let level = team.level();
    let spirits = team.mood();
    let first_of_the_line = team.lineup()[0];
    let month = records.globals.get::<i16>(MONTH_AT);
    match code {
        // 1: the club's doctor, whose bills stay under half a million,
        // sends him to the clinic.
        1 => {
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            if spent >= CLINIC_FROM {
                return false;
            }
            told(posted, club, 0xef, id);
            media_injure(records, code, id, today);
        }
        // 2: a slipped disc — spared while he already plays with a knock
        // on him, else a coin, and only its head side tells.
        2 => {
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            let with_a_knock = records.player(id).is_some_and(|p| p.knocks() & 8 != 0);
            if !with_a_knock && random.below(2) != 0 {
                return false;
            }
            told(posted, club, 0xf0, id);
            media_injure(records, code, id, today);
        }
        // 3, 15: knocked about, for a week and for five days.
        3 | 15 => {
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, if code == 3 { 0xf1 } else { 0x100 }, id);
            crate::training_day::knock_for(records, id, if code == 3 { KNOCK_SHORT } else { KNOCK_LIGHT }, today);
        }
        // 4: the flu.
        4 => {
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, 0xf2, id);
            media_injure(records, code, id, today);
        }
        // 5: a keeper's torn muscle — of the keepers fit to play, and two
        // must be fit for one to be drawn at all.
        5 => {
            let Some(id) = media_man(records, club, 2, |p| keeper_unwounded(records, p), random) else { return false };
            told(posted, club, 0xf3, id);
            media_injure(records, code, id, today);
        }
        // 6: a fall when skiing, in the country of 0x0e and its first days
        // (before the 31st). The original tells and hurts even when the
        // chooser found no man; here nothing does without one.
        6 => {
            if country != SKIING_COUNTRY || today >= SKIING_DAYS {
                return false;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, 0xf4, id);
            media_injure(records, code, id, today);
        }
        // 7 and 31, of a man the newspaper writes about and of one it
        // writes to bed again: 7 from a hundred days out, and thirty days
        // off the absence; 31 from twenty-two days out, seven more.
        7 | 31 => {
            let Some(id) = media_man(records, club, 1, |p| crate::training_day::days_out(records, p) > OUT_OVER, random) else { return false };
            let out = records.player(id).map_or(0, |p| crate::training_day::days_out(records, p));
            let (gate, by) = if code == 7 { (LONG_OUT, -NEWSPAPER_LESS) } else { (RELAPSE_FROM, LONGER_IN_BED) };
            if out < gate {
                return false;
            }
            told(posted, club, if code == 7 { 0xf5 } else { 0x78f }, id);
            crate::training_day::set_days_out(records, id, out + by);
        }
        // 8: the three-part tale a coin decides — 0xf8 and a knock of the
        // head when it falls flat, 0xf7 and a back complaint else — five
        // off his distractions, his surname the first of its parts.
        8 => {
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            let odd = random.below(2) != 0;
            posted.push(Posted { club, code: MEDIA_EVENT, text: 0xf6, fill: Fill::SurnamedThen(id, TALE_TEXTS[usize::from(odd)]) });
            if let Some(p) = records.player_mut(id) {
                crate::mood::change(p, DISTRACTION_PART, TALE_DISTRACTED);
            }
            let (kind, days) = TALE_INJURIES[usize::from(odd)];
            crate::training_day::injure(records, id, kind, days, today);
        }
        // 9: a broken bone, of the men of the second trait word's bit 2 —
        // two must stand for one to be drawn at all.
        9 => {
            let Some(id) = media_man(records, club, 2, |p| of_trait_two(records, p), random) else { return false };
            told(posted, club, 0xfa, id);
            media_injure(records, code, id, today);
        }
        // 10: a chill, out of the winter months (before March and after
        // November).
        10 => {
            if (WINTER_BEFORE..=WINTER_AFTER).contains(&month) {
                return false;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, 0xfb, id);
            media_injure(records, code, id, today);
        }
        // 11: the keeper sits on the bench — the line-up's first man, and
        // a keeper by his main position; two off his being with the team.
        11 => {
            let id = first_of_the_line;
            if !records.player(id).is_some_and(|p| p.positions()[0] == KEEPER) {
                return false;
            }
            if let Some(p) = records.player_mut(id) {
                crate::mood::change(p, TEAM_PART, BENCH_MOOD);
            }
            told(posted, club, BENCH_TEXT, id);
        }
        // 12 and 13: the knock that has lain on him — 12 the club has it
        // healed, 13 it holds two days longer.
        12 | 13 => {
            let Some(id) = media_man(records, club, 1, |p| knocked(records, p), random) else { return false };
            told(posted, club, if code == 12 { 0xfd } else { 0xfe }, id);
            if code == 12 {
                crate::training_day::knock_for(records, id, KNOCK_CLEARED, today);
            } else if let Some(p) = records.player_mut(id) {
                p.put::<u16>(KNOCK_AT, p.get::<u16>(KNOCK_AT).wrapping_add(KNOCK_LONGER));
            }
        }
        // 16: an operation delayed seven days more in bed, of a man thirty
        // days out already and of a kind that takes seventy days at the
        // best care.
        16 => {
            let Some(id) = media_man(records, club, 1, |p| crate::training_day::days_out(records, p) > OUT_OVER, random) else { return false };
            let Some(p) = records.player(id) else { return false };
            let out = crate::training_day::days_out(records, p);
            if out < OPERATION_FROM || medical.base_days(p.injury_kind()) < OPERATION_LONG {
                return false;
            }
            told(posted, club, 0x101, id);
            crate::training_day::set_days_out(records, id, out + LONGER_IN_BED);
        }
        17 | 19 => return true,
        // 18: the manager asked, and nothing of the answer booked (above).
        18 => return true,
        // 21: the squad brought fresh; 22 each of them rolled at a hundred
        // and, under seventy, three points of condition the stronger.
        21 | 22 => {
            posted.push(Posted::plain(club, MEDIA_EVENT, if code == 21 { FRESH_NEWS } else { FIT_NEWS }));
            let Some(team) = records.team(club.0, club.1) else { return true };
            let squad = team.players();
            for id in squad {
                let fit = code == 21 || random.below(FIT_ODDS) < FIT_UNDER;
                if !fit {
                    continue;
                }
                let Some(p) = records.player_mut(id) else { continue };
                if code == 21 {
                    let mut fresh = p.freshness();
                    fresh[0] = (i32::from(fresh[0]) + SQUAD_GAIN * 100).clamp(0, 10_000) as i16;
                    p.set_freshness(fresh);
                } else {
                    p.set_condition((i32::from(p.condition()) + SQUAD_GAIN * 100).clamp(0, 10_000) as i16);
                }
            }
        }
        // 23: the club's own clinic, where its bills stay under half a
        // million; 24 a specialist, whether or not they do. Both mark the
        // man's earlier cases.
        23 | 24 => {
            if code == 23 && spent >= CLINIC_FROM {
                return false;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, if code == 23 { 0x10a } else { 0x10b }, id);
            if let Some(p) = records.player_mut(id) {
                p.put::<u8>(EARLIER_AT, p.get::<u8>(EARLIER_AT) | CLINIC_MARKS);
            }
        }
        // 25: a foul on the pitch, the day after a league match of his
        // club (the calendar two days back).
        25 => {
            if !league_on(records, calendar, country, level, (today - 2) as i16) {
                return false;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, 0x10c, id);
            media_injure(records, code, id, today);
        }
        // 26: a fall on the way, on the sixth to eighth day.
        26 => {
            if !(SKIED_IN_FROM..=SKIED_IN_TO).contains(&today) {
                return false;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            told(posted, club, 0x10d, id);
            media_injure(records, code, id, today);
        }
        // 27: the court's doing — a man whose earlier cases name neither a
        // court kind nor a doping case hears of the club's own case, and
        // one that does is carried before the court for 180 days.
        27 => {
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            let Some(earlier) = records.player(id).map(|p| p.get::<u8>(EARLIER_AT)) else { return false };
            if earlier & COURT_KINDS == 0 && earlier & COURT_DOPING == 0 {
                told(posted, club, 0x10e, id);
            } else {
                told(posted, club, BROUGH_BEFORE_COURT, id);
                let banned = crate::medical::date_in(&records.globals, COURT_BAN_DAYS);
                if let Some(p) = records.player_mut(id) {
                    p.set_long_to(banned);
                    p.set_long_unknown(COURT_MARK);
                }
            }
        }
        // 28: a specialist paid for while the club's mood sits under fifty
        // — the question itself has no window (above).
        28 => return spirits < WORRIED_UNDER,
        // 29: a doped man found by the press, one draw in a hundred and
        // twenty-five; what follows the telling is not built (above).
        29 => {
            if random.below(DOPING_ODDS) != 0 {
                return false;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            if !records.player(id).is_some_and(|p| p.doping() & DOPED_FOR_PRESS != 0) {
                return false;
            }
            told(posted, club, DOPED_TEXT, id);
        }
        // 30: unrest, one draw in seventy-five, two off his distractions.
        30 => {
            if random.below(UNREST_ODDS) != 0 {
                return true;
            }
            let Some(id) = media_man(records, club, 1, |p| unwounded(records, p), random) else { return false };
            posted.push(Posted { club, code: MEDIA_EVENT, text: UNREST_TEXT, fill: Fill::Named(id) });
            if let Some(p) = records.player_mut(id) {
                crate::mood::change(p, DISTRACTION_PART, UNREST_DISTRACTED);
            }
        }
        _ => return true,
    }
    true
}

/// The media's news of a man, told under 0x61 over his name
/// (`FUN_005ee5c0(club, 0x61, text, man, 2)`).
fn told(posted: &mut Vec<Posted>, club: (u16, u16), text: u16, id: u16) {
    posted.push(Posted { club, code: MEDIA_EVENT, text, fill: Fill::Named(id) });
}

/// The injury one of the media's happenings brings (`FUN_00766b92`), from
/// the table above; the tale of 8 brings its own.
fn media_injure(records: &mut Records, code: u16, id: u16, today: i32) {
    if let Some(&(_, kind, days)) = MEDIA_INJURIES.iter().find(|&&(c, _, _)| c == code) {
        crate::training_day::injure(records, id, kind, days, today);
    }
}

/// A man the plainest of the media's choosers takes (`FUN_005eb4aa`): no
/// injury keeps him out (the handle's +0x2c) and no knock lies on him
/// (+0x2f).
fn unwounded(records: &Records, p: &crate::records::Player) -> bool {
    crate::training_day::days_out(records, p) == 0 && p.get::<u16>(KNOCK_AT) == 0
}

/// The same, and a keeper by his main position (`FUN_005eb582`).
fn keeper_unwounded(records: &Records, p: &crate::records::Player) -> bool {
    p.positions()[0] == KEEPER && unwounded(records, p)
}

/// The same, and of the second trait word's bit 2 (`FUN_005eb968`).
fn of_trait_two(records: &Records, p: &crate::records::Player) -> bool {
    p.traits()[1] & TRAIT_TWO != 0 && unwounded(records, p)
}

/// A man with a knock lying on him but no injury keeping him out, which
/// is what the choosers of 12 and 13 look for (`FUN_005eba50`); 7, 16 and
/// 31 ask only for a man out over six days (`FUN_005ebb28`).
fn knocked(records: &Records, p: &crate::records::Player) -> bool {
    crate::training_day::days_out(records, p) == 0 && p.get::<u16>(KNOCK_AT) != 0
}

/// A man drawn over the squad by one of the media's choosers
/// (`FUN_005eb4aa` and its kin, all called at the club with their second
/// parameter set): the men that stand for the chooser, in the squad's
/// order, one of them drawn — none at all when fewer than `fewest` stand,
/// and the choice lost, with no second draw, when the man drawn is a
/// pseudo-player (0x4269 and above) or stands away from the club (the
/// handle's +0x6a).
fn media_man(
    records: &Records,
    club: (u16, u16),
    fewest: usize,
    stands: impl Fn(&crate::records::Player) -> bool,
    random: &mut Random,
) -> Option<u16> {
    let Some(team) = records.team(club.0, club.1) else { return None };
    let men: Vec<u16> = team
        .players()
        .into_iter()
        .filter(|&id| records.player(id).is_some_and(&stands))
        .collect();
    if men.len() < fewest {
        return None;
    }
    let id = men[random.below(men.len() as u32) as usize];
    (id <= crate::mood::LAST_REAL_ID && records.player(id).is_some_and(|p| p.away_to()[0] == 0)).then_some(id)
}

/// A league match of the club on a day (`FUN_0062d73b`, the kind of its
/// country looked for in `FUN_00698f9c`): none outside the calendar's
/// days, none for a club outside the leagues or in a country that keeps
/// no clubs of its own; else the calendar's entry of its row naming a
/// matchday.
fn league_on(
    records: &Records,
    calendar: &crate::calendar::Calendar,
    country: u8,
    level: u8,
    t: i16,
) -> bool {
    if !(LEAGUE_FIRST_DAY..LEAGUE_LAST_DAY).contains(&t)
        || level >= LEAGUE_OUTSIDE
        || records.countries.kind(usize::from(country)) != LEAGUE_KIND
    {
        return false;
    }
    calendar
        .row(u16::from(country), usize::from(level))
        .is_some_and(|row| (1..=LAST_MATCHDAY).contains(&calendar.entry(row, usize::from(t as u16))))
}

/// The board's patience (`FUN_00770267`): content from 62 of confidence
/// (a majority of his own club's shares makes it 100), it clears its
/// marks and the club's; below, and only in the club's kinds 2 and 3, a
/// married man's wife may talk the president round once (0x6c0), else
/// under 55 the president gives the ultimatum once — or with the game
/// played without dismissals stays silent and ends the day all the same —
/// and from 55 he calls the crisis meeting once, unless it is due
/// already. Whether it ends the day's news.
fn board(records: &mut Records, slot: usize, club: (u16, u16), league: &LeagueTables, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    let confidence = crate::stock::confidence(records, slot);
    let Some(team) = records.team(club.0, club.1) else { return false };
    let kind = team.get::<i16>(CLUB_KIND_AT) & 7;
    if confidence >= CONTENT_FROM {
        if let Some(team) = records.team_mut(club.0, club.1) {
            team.put::<u8>(CLUB_MARKS_AT, team.get::<u8>(CLUB_MARKS_AT) & 0xf0);
        }
        let m = &mut records.managers[slot];
        m.put::<u8>(MARKS_AT, m.get::<u8>(MARKS_AT) & !(CRISIS_HELD | ULTIMATUM));
        return false;
    }
    if !STIRRING_KINDS.contains(&kind) {
        return false;
    }
    if random.below(CHAT_ODDS) == 0 {
        let m = &records.managers[slot];
        let married = m.get::<i16>(PRIVATE_AT) == MARRIED && m.get::<u8>(PRIVATE_AT + 2) != 0;
        if married && m.get::<u32>(STATE_AT) & WIFE_CHATTED == 0 {
            let gain = random.below(CHAT_GAIN.0) as i32 + CHAT_GAIN.1;
            let m = &mut records.managers[slot];
            m.set_confidence((i32::from(m.confidence()) + gain).clamp(0, 100) as i16);
            m.put::<u32>(STATE_AT, m.get::<u32>(STATE_AT) | WIFE_CHATTED);
            posted.push(Posted::plain(club, CHAT_EVENT, CHAT_TEXT));
            return true;
        }
    }
    let marks = records.managers[slot].get::<u8>(MARKS_AT);
    if confidence < ULTIMATUM_UNDER {
        if records.globals.get::<u8>(DISMISSALS) == 0 {
            return true;
        }
        if marks & ULTIMATUM != 0 {
            return false;
        }
        // (`FUN_005f1d98` also adds game text 5072 and his name to the
        // week's message, `FUN_0064f456`, which is not kept.)
        posted.push(Posted::plain(club, BOARD_EVENT, ULTIMATUM_TEXT));
        records.managers[slot].put::<u8>(MARKS_AT, marks | ULTIMATUM);
        if let Some(team) = records.team_mut(club.0, club.1) {
            team.put::<u8>(CLUB_MARKS_AT, team.get::<u8>(CLUB_MARKS_AT) | CLUB_ULTIMATUM);
        }
        return true;
    }
    if marks & (CRISIS_HELD | CRISIS_DUE) != 0 {
        return false;
    }
    if crisis_due(records, slot, club, league) {
        return true;
    }
    posted.push(Posted::plain(club, BOARD_EVENT, CRISIS_TEXT));
    records.managers[slot].put::<u8>(MARKS_AT, marks & !ULTIMATUM | CRISIS_HELD);
    true
}

/// Whether the crisis meeting is marked due instead (`FUN_006d360a`): not
/// for a man spared it or who held it; two years at the club, the board's
/// confidence under 58, the club's byte +0xde set, the two bytes rising
/// and the club short of its goal mark it.
fn crisis_due(records: &mut Records, slot: usize, club: (u16, u16), league: &LeagueTables) -> bool {
    let marks = records.managers[slot].get::<u8>(MARKS_AT);
    if marks & (SPARED | CRISIS_HELD) != 0
        || crate::goodbye::days_at_club(records, slot) / 30 < CRISIS_MONTHS
        || crate::stock::confidence(records, slot) >= CRISIS_UNDER
    {
        return false;
    }
    let Some(team) = records.team(club.0, club.1) else { return false };
    let due = team.get::<u8>(CRISIS_GATE_AT) != 0
        && crate::news::rising(records, team)
        && crate::league::goal_missing(records, league, team) > 0;
    if due {
        records.managers[slot].put::<u8>(MARKS_AT, marks | CRISIS_DUE);
    }
    due
}

/// The attacks ordered (`FUN_006571ff`): on its roll one is carried out
/// on the human the box named (the record's +0x1b0) and its bit cleared,
/// and the day's news ends. Whether it ended.
fn deeds(records: &mut Records, slot: usize, club: (u16, u16), today: i32, posted: &mut Vec<Posted>, random: &mut Random) -> bool {
    if random.below(DEED_ODDS.0) >= DEED_ODDS.1 {
        return false;
    }
    let m = &records.managers[slot];
    let ordered = m.illegal_closed();
    let victim = usize::from(m.attacked() as u8).checked_sub(1);
    let id = m.attacked_player();
    let their_club = victim.and_then(|v| records.managers.get(v)).map(|v| (v.country(), v.team()));
    let bit = if ordered & PLAYER_ATTACK != 0 {
        if (id as i16) > 0 {
            attack_player(records, id, their_club, today, posted, random);
        }
        PLAYER_ATTACK
    } else if ordered & BOX_ROBBERY != 0 {
        if let Some(v) = victim.filter(|_| their_club.is_some_and(|(country, _)| country != 0)) {
            let loot = records.managers.get(v).map_or(0, |v| v.black_cash());
            let m = &mut records.managers[slot];
            m.set_black_cash(m.black_cash().wrapping_add(loot / 2));
            if let Some(v) = records.managers.get_mut(v) {
                v.set_black_cash(0);
            }
            // The original tells it to the club that robbed.
            posted.push(Posted::plain(club, ROBBERY_EVENT, ROBBERY_TEXT));
        }
        BOX_ROBBERY
    } else if ordered & FIRE != 0 {
        if let Some((country, number)) = their_club {
            fire(records, (country, number), posted);
        }
        FIRE
    } else {
        0
    };
    let m = &mut records.managers[slot];
    m.set_illegal_closed(m.illegal_closed() & !bit);
    true
}

/// The player attacked: hurt or not, and told to his club when he still
/// plays for the human attacked; one already injured or away comes to no
/// harm and nothing is told.
fn attack_player(records: &mut Records, id: u16, their_club: Option<(u16, u16)>, today: i32, posted: &mut Vec<Posted>, random: &mut Random) {
    let outcome = if random.below(UNHURT_ODDS) == 0 {
        Some(UNHURT)
    } else {
        let fit = records.player(id).is_some_and(|p| {
            crate::load::days_to(&records.globals, p.injured_to()) <= 0 && crate::load::days_to(&records.globals, p.away_to()) <= 0
        });
        fit.then(|| {
            let k = random.below(2) as usize;
            let (kind, days) = ATTACK_INJURIES[k];
            crate::training_day::injure(records, id, kind, days, today);
            k
        })
    };
    let Some(outcome) = outcome else { return };
    let Some((country, number)) = their_club.filter(|&(country, _)| country != 0) else { return };
    if records.team(country, number).is_some_and(|t| t.players().contains(&id)) {
        posted.push(Posted { club: (country, number), code: ATTACK_EVENT, text: ATTACK_TEXTS[outcome], fill: Fill::Named(id) });
    }
}

/// The fire in the merchandise store: every article's stock of the club's
/// range gone (`FUN_00614089`, `FUN_0061412d`), told when there was any.
fn fire(records: &mut Records, (country, number): (u16, u16), posted: &mut Vec<Posted>) {
    let Some(team) = records.team(country, number) else { return };
    let Some(slot) = usize::from(team.human()).checked_sub(1) else { return };
    let Some(mut range) = Range::of(records, team) else { return };
    let burnt = range.burn();
    range.write(records, slot);
    if burnt > 0 {
        posted.push(Posted::plain((country, number), ATTACK_EVENT, FIRE_TEXT));
    }
}

/// The club's credit class (`FUN_0061e480`). Whether it ended the day's
/// news.
fn credit(records: &mut Records, club: (u16, u16), random: &mut Random) -> bool {
    let [_, month, _] = records.globals.date();
    if month >= CREDIT_MONTHS_UNDER {
        return false;
    }
    let Some(team) = records.team_mut(club.0, club.1) else { return false };
    let counts = team.get::<u8>(CREDIT_COUNTS_AT);
    let class = team.get::<u8>(CREDIT_CLASS_AT);
    if counts & 0xf == 0 {
        if class < CREDIT_RISE.1 && random.below(CREDIT_RISE.0) == 0 {
            team.put::<u8>(CREDIT_CLASS_AT, class + 1);
            team.put::<u8>(CREDIT_COUNTS_AT, counts.wrapping_add(1));
            return true;
        }
    } else if counts & 0xf > CREDIT_FALL.1 && class != 0 && counts & 0xf0 != 0 && random.below(CREDIT_FALL.0) == 0 {
        team.put::<u8>(CREDIT_CLASS_AT, class - 1);
        team.put::<u8>(CREDIT_COUNTS_AT, counts & 0xf);
        team.put::<u8>(CREDIT_MARK_AT, team.get::<u8>(CREDIT_MARK_AT) | 0x80);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mood() -> MoodTables {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        MoodTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap()
    }

    fn medical() -> crate::medical::MedicalTables {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        crate::medical::MedicalTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap()
    }

    /// The matchdays of the leagues A's world holds.
    fn calendar() -> crate::calendar::Calendar {
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let exe = a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap();
        let world = crate::world::World::load(&dir.join("Data.a3")).unwrap();
        crate::calendar::Calendar::load(&exe, &world).unwrap()
    }

    /// The money's 112 happenings weigh 229; a draw met lately is drawn
    /// once more, two met end the family without a turn, and a December
    /// debt under minus a million is told and booked.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_money_family_draws_twice_and_books_the_year_end_debt() {
        use a3_files::an3::Save;
        assert_eq!(MONEY.iter().map(|&(w, _)| w).sum::<u32>(), 229);
        assert!(MONEY.iter().enumerate().all(|(k, &(_, code))| usize::from(code) == k + 1));
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let first = |s: u64| crate::news::weighed_within(&MONEY, 0, &mut Random::new(s));
        let s = (0..100_000u64).find(|&s| first(s) == YEAR_END_DEBT).unwrap();
        let mut posted = Vec::new();
        let mut recent = vec![i32::from(YEAR_END_DEBT) + MONEY_MET];
        let mut random = Random::new(s);
        let mut expected = Random::new(s);
        crate::news::weighed_within(&MONEY, 0, &mut expected);
        let again = crate::news::weighed_within(&MONEY, 0, &mut expected);
        recent.push(i32::from(again) + MONEY_MET);
        assert!(!money(&mut r, club, &mut recent, &mut posted, &mut random));
        assert!(random == expected && posted.is_empty(), "two met draw nothing more");
        r.globals.put::<i16>(MONTH_AT, YEAR_END_MONTH);
        r.team_mut(club.0, club.1).unwrap().put::<i32>(YEAR_END_AT, 0);
        let mut recent = Vec::new();
        let told = money(&mut r, club, &mut recent, &mut posted, &mut Random::new(s));
        let team = r.team(club.0, club.1).unwrap();
        let debt = crate::finances::figure(team, r.globals.fund_prices()) < -crate::licence::MILLION;
        assert!(told);
        assert_eq!(posted.len(), usize::from(debt));
        assert_eq!(team.get::<i32>(YEAR_END_AT), if debt { YEAR_END_SUM } else { 0 });
        assert_eq!(recent.contains(&(i32::from(YEAR_END_DEBT) + MONEY_MET)), debt);
    }

    /// The standard family's 151 happenings weigh 310; a silent one had
    /// its turn and is met, met again it is drawn once more, two met end
    /// the family without a turn.
    #[test]
    fn the_standard_family_draws_twice_and_meets_its_silent_happenings() {
        assert_eq!(STANDARD.iter().map(|&(w, _)| w).sum::<u32>(), 310);
        assert!(STANDARD_SILENT.iter().all(|c| STANDARD.iter().any(|&(_, code)| code == *c)));
        let first = |s: u64| crate::news::weighed_within(&STANDARD, 0, &mut Random::new(s));
        let s = (0..100_000u64).find(|&s| first(s) == 96).unwrap();
        let mut recent = Vec::new();
        assert!(standard(&mut recent, &mut Random::new(s)));
        assert_eq!(recent, [96 + STANDARD_MET]);
        let mut random = Random::new(s);
        let mut expected = Random::new(s);
        crate::news::weighed_within(&STANDARD, 0, &mut expected);
        let again = crate::news::weighed_within(&STANDARD, 0, &mut expected);
        recent.push(i32::from(again) + STANDARD_MET);
        assert!(!standard(&mut recent, &mut random));
        assert!(random == expected, "two met draw nothing more");
    }

    /// The campaign's trace draws the trainer's happening below 17 on day
    /// 46, which a table of even weights would draw below 16.
    #[test]
    fn the_trainers_sixth_happening_weighs_two() {
        let code = |roll: u32| {
            let s = (0..10_000u64).find(|&s| Random::new(s).below(17) == roll).unwrap();
            crate::news::weighed_within(&TRAINER, 0, &mut Random::new(s))
        };
        assert_eq!([0, 4, 5, 6, 7, 16].map(code), [1, 5, 6, 6, 7, 16]);
    }

    #[test]
    fn the_families_weigh_1761_of_ten_thousand() {
        assert_eq!(FAMILIES.iter().map(|&(w, _)| w).sum::<u32>(), 1761);
        assert!(FAMILIES.iter().enumerate().all(|(k, &(_, code))| usize::from(code) == k + 1));
    }

    /// The black cash's family: no draw over a box of ten thousand or
    /// less; a pick met lately drawn once more, two met ending the
    /// family; the box paying its ten thousand fine, a pick 3 taken up
    /// over a box not holding a hundred thousand without paying, and
    /// pick 5 emptying the box and told bare.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_black_cash_family_pays_for_its_scandals() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..100_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();

        r.managers[slot].set_black_cash(LAW_POOR_CASH);
        let mut random = Random::new(1);
        assert!(!cash_box(&mut r, (slot, club), &mut Vec::new(), &mut Vec::new(), &mut random));
        assert!(random == Random::new(1) && r.managers[slot].black_cash() == LAW_POOR_CASH, "no draw over a poor box");

        // A pick met lately drawn once more; the second is a small one.
        let s = seed(&|random| {
            let met = random.below(CASH_SCANDALS);
            let again = random.below(CASH_SCANDALS);
            again != met && again < 3
        });
        let mut expected = Random::new(s);
        let met = expected.below(CASH_SCANDALS);
        let paid = expected.below(CASH_SCANDALS);
        r.managers[slot].set_black_cash(20_000);
        let mut recent = vec![met as i32 + CASH_MET];
        let mut posted = Vec::new();
        let mut random = Random::new(s);
        assert!(cash_box(&mut r, (slot, club), &mut recent, &mut posted, &mut random));
        assert!(random == expected, "the met pick drawn once more");
        assert_eq!(posted, [Posted { club, code: CASH_EVENT, text: CASH_FINE_TEXT, fill: Fill::Money(LAW_POOR_CASH, 0) }]);
        assert_eq!(r.managers[slot].black_cash(), 10_000);
        assert_eq!(recent, [met as i32 + CASH_MET, paid as i32 + CASH_MET]);
        // The very same two met: the family draws twice and gives up.
        r.managers[slot].set_black_cash(20_000);
        let mut recent = vec![met as i32 + CASH_MET, paid as i32 + CASH_MET];
        let mut posted = Vec::new();
        let mut random = Random::new(s);
        assert!(!cash_box(&mut r, (slot, club), &mut recent, &mut posted, &mut random));
        assert!(random == expected && posted.is_empty() && r.managers[slot].black_cash() == 20_000, "two met draw nothing more");

        // A pick 3 over a box not holding the hundred thousand: taken
        // up, told nothing, kept out of the recent ones.
        let s = seed(&|random| random.below(CASH_SCANDALS) == 3);
        r.managers[slot].set_black_cash(LAW_POOR_CASH + 1);
        let mut posted = Vec::new();
        let mut random = Random::new(s);
        assert!(!cash_box(&mut r, (slot, club), &mut Vec::new(), &mut posted, &mut random));
        let mut expected = Random::new(s);
        expected.below(CASH_SCANDALS);
        assert!(random == expected && posted.is_empty(), "the pick taken up without paying");
        assert_eq!(r.managers[slot].black_cash(), LAW_POOR_CASH + 1);

        // Pick 5 empties the box, told bare under 0x5c.
        let s = seed(&|random| random.below(CASH_SCANDALS) == 5);
        r.managers[slot].set_black_cash(50_000);
        let mut recent = Vec::new();
        let mut posted = Vec::new();
        assert!(cash_box(&mut r, (slot, club), &mut recent, &mut posted, &mut Random::new(s)));
        assert_eq!(posted, [Posted::plain(club, CASH_EVENT, ROBBERY_TEXT)]);
        assert_eq!(r.managers[slot].black_cash(), 0);
        assert_eq!(recent, [5 + CASH_MET]);
    }

    /// A's human manager on his own day: a finished stand told first and
    /// nothing drawn; a box robbery ordered carried out on the roll under
    /// fifty, half the loot his and the day ended; the roll over it passing
    /// on to the families' draw of ten thousand; the player attacked hurt
    /// and told to his club; the fire taking the whole stock.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_managers_day_tells_his_stand_carries_out_the_attacks_and_draws_a_family() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let today = i32::from(r.globals.day());
        // A contented board and no credit class moving (from July on).
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..100_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();

        let m = &mut r.managers[slot];
        m.put::<u32>(STATE_AT, m.get::<u32>(STATE_AT) | STADIUM_DONE);
        let mut random = Random::new(1);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut random), 0);
        assert_eq!(posted, [Posted::plain(club, OWN_EVENT, STADIUM_DONE_TEXT)]);
        assert!(random == Random::new(1), "no draw");
        assert_eq!(r.managers[slot].get::<u32>(STATE_AT) & STADIUM_DONE, 0);

        // The robbery of another manager's box, on the roll under fifty.
        // (A holds one human; another record stands at a club for it.)
        let victim = (slot + 1) % r.managers.len();
        r.managers[victim].set_country(club.0);
        r.managers[victim].set_black_cash(1001);
        let m = &mut r.managers[slot];
        m.set_black_cash(10);
        m.set_illegal_closed(m.illegal_closed() | BOX_ROBBERY);
        m.set_attacked(victim as u16 + 1);
        let s = seed(&|random| random.below(100) < 50);
        let mut random = Random::new(s);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut random), 0);
        let mut expected = Random::new(s);
        expected.below(100);
        assert!(random == expected, "the deeds' roll alone");
        assert_eq!(posted, [Posted::plain(club, ROBBERY_EVENT, ROBBERY_TEXT)]);
        assert_eq!((r.managers[slot].black_cash(), r.managers[victim].black_cash()), (510, 0));
        assert_eq!(r.managers[slot].illegal_closed() & BOX_ROBBERY, 0);

        // Nothing ordered and the roll over fifty: the families' draw.
        let s = seed(&|random| random.below(100) >= 50 && random.below(FAMILIES_CAP) < 300);
        let mut random = Random::new(s);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut random), 1, "the training's family");
        assert!(posted.len() <= 1);
        let s = seed(&|random| random.below(100) >= 50 && random.below(FAMILIES_CAP) >= 1761);
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut Vec::new(), &mut Vec::new()), &mut Random::new(s)), 0, "most days none");

        // The player attacked: one of the victim's club — here his own —
        // fit, hurt by the second roll and told by name.
        let id = r
            .team(club.0, club.1)
            .unwrap()
            .players()
            .into_iter()
            .find(|&id| r.player(id).is_some_and(|p| crate::load::days_to(&r.globals, p.injured_to()) <= 0 && crate::load::days_to(&r.globals, p.away_to()) <= 0))
            .unwrap();
        let m = &mut r.managers[slot];
        m.set_illegal_closed(m.illegal_closed() | PLAYER_ATTACK);
        m.set_attacked(slot as u16 + 1);
        m.set_attacked_player(id);
        let s = seed(&|random| random.below(100) < 50 && random.below(5) != 0 && random.below(2) == 1);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert_eq!(posted, [Posted { club, code: ATTACK_EVENT, text: 0x2de, fill: Fill::Named(id) }]);
        assert_eq!(r.player(id).unwrap().injury_kind(), 0x14);
        assert_eq!(crate::load::days_to(&r.globals, r.player(id).unwrap().injured_to()), 28);
        assert_eq!(r.managers[slot].illegal_closed() & PLAYER_ATTACK, 0);

        // The fire: the stock all gone, told when there was any.
        let team = r.team(club.0, club.1).unwrap();
        let before: i32 = Range::of(&r, team).unwrap().articles().iter().map(|a| a.stock).sum();
        let m = &mut r.managers[slot];
        m.set_illegal_closed(m.illegal_closed() | FIRE);
        let s = seed(&|random| random.below(100) < 50);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        let team = r.team(club.0, club.1).unwrap();
        assert!(Range::of(&r, team).unwrap().articles().iter().all(|a| a.stock == 0));
        assert_eq!(posted.len(), usize::from(before > 0));
    }

    /// A's human manager on the training's family (cumulative under 300
    /// of ten thousand): on a weekend's day nothing more is drawn; on a
    /// weekday the happening 19 (cumulative 780 to 809 of 1230) has his
    /// co-trainer forget, told by his name, and leave one of his kind.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_training_family_has_the_co_trainer_forget_on_a_weekday() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let co = match r.team(club.0, club.1).unwrap().co_trainer() {
            0 => 100,
            id => id as u16,
        };
        r.team_mut(club.0, club.1).unwrap().set_co_trainer(co as i16);
        r.persons[usize::from(co)].put::<i8>(PERSON_KIND, 3);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..200_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let s = seed(&|random| random.below(100) >= 50 && random.below(FAMILIES_CAP) < 300 && (780..810).contains(&random.below(1230)));

        let mut random = Random::new(s);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, 7 * 40 + 6, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut random), 1);
        let mut expected = Random::new(s);
        (expected.below(100), expected.below(FAMILIES_CAP));
        assert!(posted.is_empty() && random == expected, "the weekend draws no happening");
        assert_eq!(r.persons[usize::from(co)].get::<i8>(PERSON_KIND), 3);

        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, 7 * 40 + 2, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s)), 1);
        assert_eq!(posted, [Posted { club, code: TRAINING_EVENT, text: FORGOT_TEXT, fill: Fill::Staff(co) }]);
        assert_eq!(r.persons[usize::from(co)].get::<i8>(PERSON_KIND), 2);
    }

    /// A's human club on the men's happenings, a Tuesday: 27 (960 to 989
    /// of 1230) has the weakest keeper, of no abilities, learn the first
    /// word's bit 2, told by his name, and once he has it tells nothing;
    /// 46 (1080 to 1109) on its roll of 150 takes ten off the mood only
    /// with training planned today.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_training_family_teaches_the_keeper_and_sinks_the_mood() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let mood = mood();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let today = 7 * 40 + 2;
        let seed = |range: std::ops::Range<u32>, more: &dyn Fn(&mut Random) -> bool| {
            (0..400_000u64)
                .find(|&s| {
                    let mut random = Random::new(s);
                    random.below(100) >= 50 && random.below(FAMILIES_CAP) < 300 && range.contains(&random.below(1230)) && more(&mut random)
                })
                .unwrap()
        };

        let keeper = weakest_keeper(&r, club).expect("a keeper");
        let p = r.player_mut(keeper).unwrap();
        (p.set_good(0), p.set_bad(0));
        let learns = seed(960..990, &|_| true);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood, false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(learns));
        assert_eq!(posted, [Posted { club, code: TRAINING_EVENT, text: KEEPER_TEXT, fill: Fill::Named(keeper) }]);
        assert_eq!(r.player(keeper).unwrap().good(), LEARNT_ABILITY);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood, false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(learns));
        assert!(posted.is_empty(), "the bit learnt once");

        let sinks = seed(1080..1110, &|random| random.below(MOOD_ODDS) == 0);
        let before = r.team(club.0, club.1).unwrap().mood();
        day(&mut r, club, today, (&league, &mood, false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(sinks));
        assert!(posted.is_empty() && r.team(club.0, club.1).unwrap().mood() == before, "no training planned");
        day(&mut r, club, today, (&league, &mood, true, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(sinks));
        assert_eq!(posted, [Posted { club, code: TRAINING_EVENT, text: MOOD_TEXT, fill: Fill::Plain }]);
        assert_eq!(i32::from(r.team(club.0, club.1).unwrap().mood()), (i32::from(before) - 10).max(0));
    }

    /// A's human club on the training's units, a Tuesday: in December with
    /// no match tomorrow the happening 2 (30 to 149 of 1230) frees
    /// Wednesday's three units (text 5); with a match tomorrow 3 (150 to
    /// 269) frees Tuesday's (text 6), and without one tells nothing.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_training_family_frees_the_units_by_winter_and_match() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        r.managers[slot].set_confidence(100);
        let extra = usize::from(r.team(club.0, club.1).unwrap().human()) - 1;
        let today = 7 * 40 + 2;
        let set_plan = |r: &mut Records| r.extras[extra].set_plan([1; 126]);
        let row = |r: &Records, d: usize| r.extras[extra].plan()[d * 3..][..3].to_vec();
        let seed = |range: std::ops::Range<u32>| {
            (0..200_000u64)
                .find(|&s| {
                    let mut random = Random::new(s);
                    random.below(100) >= 50 && random.below(FAMILIES_CAP) < 300 && range.contains(&random.below(1230))
                })
                .unwrap()
        };
        let (winter, matchday) = (seed(30..150), seed(150..270));

        set_plan(&mut r);
        r.globals.put::<i16>(MONTH_AT, 12);
        r.team_mut(club.0, club.1).unwrap().set_next_day(today as i16 + 3);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(winter));
        assert_eq!(posted, [Posted { club, code: TRAINING_EVENT, text: WINTER_TEXT, fill: Fill::Plain }]);
        assert_eq!((row(&r, 2), row(&r, 3)), (vec![1; 3], vec![crate::training::FREE; 3]));

        set_plan(&mut r);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(matchday));
        assert!(posted.is_empty() && row(&r, 2) == [1; 3], "no match tomorrow, nothing freed");
        r.team_mut(club.0, club.1).unwrap().set_next_day(today as i16 + 1);
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(matchday));
        assert_eq!(posted, [Posted { club, code: TRAINING_EVENT, text: MATCH_TEXT, fill: Fill::Plain }]);
        assert_eq!((row(&r, 2), row(&r, 3)), (vec![crate::training::FREE; 3], vec![1; 3]));
    }

    /// A's stadium on the ground's family (cumulative 1520 to 1549 of the
    /// ten thousand): no stand building, nothing told and no further
    /// draw; the stands B and D building, one of them drawn and held up
    /// a week or two, stored and told with its letter and the reason.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_ground_family_holds_up_a_stand_being_built() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let today = i32::from(r.globals.day());
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..100_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let stands = |r: &Records| crate::stadium::subs(r, hc, club.1).unwrap()[0].clone();
        let mut subs = crate::stadium::subs(&r, hc, club.1).unwrap();
        for s in 0..crate::stadium::STANDS {
            subs[0].set_weeks(s, 0);
        }
        crate::stadium::store(&mut r, hc, club.1, &subs);
        assert_eq!(r.team(club.0, club.1).unwrap().get::<u8>(STORED_SUB), 0);

        let ground_day = |random: &mut Random| random.below(100) >= 50 && (1520..1550).contains(&random.below(FAMILIES_CAP));
        let s = seed(&ground_day);
        let mut random = Random::new(s);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut random), GROUND_FAMILY);
        assert!(posted.is_empty());
        let mut expected = Random::new(s);
        ground_day(&mut expected);
        assert!(random == expected, "nothing drawn without a stand building");

        subs[0].set_weeks(1, 4);
        subs[0].set_weeks(3, 7);
        let texts = a3_files::saq::EventTexts::load(&dir).unwrap();
        for (pick, reason, coin) in [(0, 9, 0), (1, 0, 1)] {
            crate::stadium::store(&mut r, hc, club.1, &subs);
            let s = seed(&|random| ground_day(random) && random.below(2) == pick && random.below(10) == reason && random.below(2) == coin);
            let mut posted = Vec::new();
            day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
            let (stand, weeks) = if pick == 0 { (1, 4) } else { (3, 7) };
            let (text, by) = if coin == 0 { (0x36d, 2) } else { (0x36c, 1) };
            assert_eq!(posted, [Posted { club, code: OWN_EVENT, text, fill: Fill::Delay(stand as u8, 0x36e + reason as u16) }]);
            assert_eq!(stands(&r).weeks(stand), weeks + by);
            let shown = crate::event_text::make(&r, &texts, &|id| format!("<{id}>"), &[], &posted[0]).text;
            let letter = if stand == 1 { "Block B" } else { "Block D" };
            let words = if reason == 9 { "eines Bombenfundes" } else { "Krankheit des Architekten" };
            assert!(shown.contains(letter) && shown.contains(words), "{shown}");
        }
    }

    /// A's stadium on the stadium's family, the replay's day 206: the
    /// fans' mending (11 of 221) passed over with the pitch worn 15, the
    /// botched sowing (161) tells the floodlights and the acre, the wear
    /// 25 and the sowing met; drawn again the fans mend it to 20. The
    /// council's 600 000 buy an under-soil heating, 100 000 left; the
    /// rusty fences of A's stadium are booked by its places.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_stadium_family_wears_mends_and_books_the_stadium() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let played_in = |r: &Records| crate::stadium::subs(r, hc, club.1).unwrap()[0].clone();
        let mut subs = crate::stadium::subs(&r, hc, club.1).unwrap();
        subs[0].set_wear(15);
        crate::stadium::store(&mut r, hc, club.1, &subs);
        assert_eq!(r.team(club.0, club.1).unwrap().get::<u8>(STORED_SUB), 0);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..100_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let plain = |text: u16| Posted::plain(club, OWN_EVENT, text);

        let s = seed(&|random| (10..20).contains(&random.below(221)) && (160..170).contains(&random.below(221)));
        let (mut recent, mut posted) = (Vec::new(), Vec::new());
        assert!(stadium(&mut r, club, &mut recent, &mut posted, &mut Random::new(s)));
        assert_eq!(posted, [plain(0x245), plain(0x249)]);
        assert_eq!((played_in(&r).wear(), recent.clone()), (25, vec![15_014]));
        let mut posted = Vec::new();
        assert!(stadium(&mut r, club, &mut recent, &mut posted, &mut Random::new(s)));
        assert_eq!((posted, played_in(&r).wear()), (vec![plain(0x23b)], 20));

        let heating = crate::stadium::Comfort::UnderSoilHeating;
        let mut subs = crate::stadium::subs(&r, hc, club.1).unwrap();
        subs[0].0[0x64] &= !(heating.bit() as u8);
        crate::stadium::store(&mut r, hc, club.1, &subs);
        r.team_mut(club.0, club.1).unwrap().put::<i32>(GOODWILL, 600_000);
        let s = seed(&|random| (110..120).contains(&random.below(221)));
        let mut posted = Vec::new();
        assert!(stadium(&mut r, club, &mut Vec::new(), &mut posted, &mut Random::new(s)));
        assert_eq!(posted, [plain(0x244)]);
        assert!(played_in(&r).has(heating));
        assert_eq!(r.team(club.0, club.1).unwrap().get::<i32>(GOODWILL), 100_000);

        let costs = r.team(club.0, club.1).unwrap().get::<i64>(STADIUM_COSTS);
        let fences = (played_in(&r).capacity() + 10_000) / 10_000 * 10_000;
        let s = seed(&|random| (200..210).contains(&random.below(221)));
        let mut posted = Vec::new();
        assert!(stadium(&mut r, club, &mut Vec::new(), &mut posted, &mut Random::new(s)));
        assert_eq!(posted, [Posted { club, code: OWN_EVENT, text: 0x730, fill: Fill::Money(fences, 0) }]);
        assert_eq!(r.team(club.0, club.1).unwrap().get::<i64>(STADIUM_COSTS), costs + i64::from(fences));
    }

    /// A's human manager on the fans' family (cumulative 1300 to 1329 of
    /// the ten thousand): 500 scarves stolen from 700, and among the
    /// recent events; drawn again it is met and the second draw has its
    /// turn, the shirts thrown away with their pieces in the text; the
    /// flags short of a hundred untouched but the day told; the offer
    /// refused, told only without a shirt contract.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_fans_family_takes_the_stock_off_the_store() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let texts = a3_files::saq::EventTexts::load(&dir).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let store = usize::from(r.team(club.0, club.1).unwrap().human()) - 1;
        let today = i32::from(r.globals.day());
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..200_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let fan_day = |random: &mut Random| random.below(100) >= 50 && (1300..1330).contains(&random.below(FAMILIES_CAP));
        let range = |r: &Records| Range::of(r, r.team(club.0, club.1).unwrap()).unwrap();
        let place = |kind: i16| range(&r).place_of(kind).unwrap_or_else(|| panic!("no article of kind {kind}"));
        let (scarves, shirts, flags) = (place(2), place(0), place(1));
        let mut stocked = range(&r);
        stocked.set_stock(scarves, 700);
        stocked.set_stock(shirts, 150);
        stocked.set_stock(flags, 99);
        stocked.write(&mut r, store);
        let mut recent = Vec::new();

        let s = seed(&|random| fan_day(random) && random.below(6) == 0);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s)), FAN_FAMILY);
        assert_eq!(posted, [Posted::plain(club, MERCHANDISE_EVENT, 0x232)]);
        assert_eq!(range(&r).stock(scarves), 200);
        assert_eq!(recent, [20_001]);

        let s = seed(&|random| fan_day(random) && random.below(6) == 0 && random.below(6) == 4);
        let mut random = Random::new(s);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut random);
        let mut expected = Random::new(s);
        assert!(fan_day(&mut expected) && expected.below(6) == 0 && expected.below(6) == 4);
        assert!(random == expected, "two draws, nothing past them");
        assert_eq!(posted, [Posted { club, code: MERCHANDISE_EVENT, text: 0x236, fill: Fill::Number(150) }]);
        assert_eq!((range(&r).stock(shirts), range(&r).stock(scarves)), (0, 200));
        assert_eq!(recent, [20_001, 20_005]);
        let shown = crate::event_text::make(&r, &texts, &|id| format!("<{id}>"), &[], &posted[0]).text;
        assert!(shown.contains("(150 Stück)"), "{shown}");

        let s = seed(&|random| fan_day(random) && random.below(6) == 2);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert!(posted.is_empty());
        assert_eq!(range(&r).stock(flags), 99);
        assert_eq!(recent, [20_001, 20_005, 20_003], "short of stock, told all the same");

        let s = seed(&|random| fan_day(random) && random.below(6) == 5);
        for (years, told) in [(1u8, false), (0, true)] {
            r.team_mut(club.0, club.1).unwrap().put::<u8>(SHIRT_YEARS_AT + crate::finances::CLUB_TO_TEAM, years);
            let money = r.team(club.0, club.1).unwrap().get::<i32>(0x30c + crate::finances::CLUB_TO_TEAM);
            let mut recent = Vec::new();
            let mut posted = Vec::new();
            day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s));
            assert!(posted.is_empty());
            assert_eq!(recent.contains(&20_006), told);
            assert_eq!(r.team(club.0, club.1).unwrap().get::<i32>(0x30c + crate::finances::CLUB_TO_TEAM), money);
            assert_eq!(range(&r).stock(scarves), 200, "the offer refused");
        }
    }

    /// A's human manager on the trainer's family (cumulative 1050 to
    /// 1099 of the ten thousand): the champagne scandal (4) told, twenty
    /// off the public's liking and ten off the confidence, and among the
    /// recent events; drawn again it is met and the second draw has its
    /// turn, the home dinner (13) telling nothing at full confidence but
    /// taking the day; the reshuffle (1) steadying the board only with
    /// dismissals; the president's order of the man in best form outside
    /// the eleven; the birthday present on the president's day, his name
    /// in the text.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_trainer_family_tells_the_board_and_the_president() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let texts = a3_files::saq::EventTexts::load(&dir).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let today = i32::from(r.globals.day());
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..200_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let trainer_day = |random: &mut Random| random.below(100) >= 50 && (1050..1100).contains(&random.below(FAMILIES_CAP));
        let mut recent = Vec::new();

        let liked = r.managers[slot].popularity()[0];
        let raw = r.managers[slot].confidence();
        let s = seed(&|random| trainer_day(random) && random.below(17) == 3);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s)), TRAINER_FAMILY);
        assert_eq!(posted, [Posted::plain(club, BOARD_EVENT, 0x1e1)]);
        assert_eq!(r.managers[slot].popularity()[0], liked.saturating_sub(20));
        assert_eq!(r.managers[slot].confidence(), (raw - 10).max(0));
        assert_eq!(recent, [18_004]);

        r.managers[slot].set_confidence(100);
        let s = seed(&|random| trainer_day(random) && random.below(17) == 3 && random.below(17) == 13);
        let mut random = Random::new(s);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut random);
        let mut expected = Random::new(s);
        assert!(trainer_day(&mut expected) && expected.below(17) == 3 && expected.below(17) == 13);
        assert!(random == expected, "two draws, nothing past them");
        assert!(posted.is_empty());
        assert_eq!(recent, [18_004], "told nothing, not met");

        let board = 3;
        r.team_mut(club.0, club.1).unwrap().set_board(board);
        let s = seed(&|random| trainer_day(random) && random.below(17) == 0);
        for dismissals in [0, 1] {
            r.globals.put::<u8>(DISMISSALS, dismissals);
            let mut posted = Vec::new();
            day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
            assert_eq!(posted.len(), usize::from(dismissals));
            assert_eq!(r.team(club.0, club.1).unwrap().board(), board + dismissals);
        }

        // The order: a low standing, a weak board, no match in sight.
        r.team_mut(club.0, club.1).unwrap().set_board(0);
        r.team_mut(club.0, club.1).unwrap().set_next_day(0);
        r.managers[slot].set_level(0);
        r.managers[slot].set_level_bits(0);
        assert!(r.managers[slot].standing() < 10);
        let team = r.team(club.0, club.1).unwrap();
        assert!(!team.lineup().contains(&0), "A's eleven stands");
        let eleven = team.lineup();
        let best = team
            .players()
            .into_iter()
            .filter(|id| !eleven.contains(id))
            .filter(|&id| {
                let p = r.player(id).unwrap();
                [p.injured_to(), p.long_to(), p.away_to()].iter().all(|&to| crate::load::days_to(&r.globals, to) < 1)
            })
            .fold((-1, 0), |best, id| {
                let form = crate::statistics::form_today(r.player(id).unwrap());
                if best.0 < form { (form, id) } else { best }
            })
            .1;
        let s = seed(&|random| trainer_day(random) && random.below(17) == 10);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert_eq!(posted, [Posted { club, code: BOARD_EVENT, text: 0x1e7, fill: Fill::Named(best) }]);
        assert_eq!(r.player(best).unwrap().get::<u16>(ORDER_AT) & ORDER_BIT, ORDER_BIT);

        // The birthday: under full confidence, on his day only.
        r.managers[slot].set_confidence(70);
        assert!(crate::stock::confidence(&r, slot) < 100);
        let s = seed(&|random| trainer_day(random) && random.below(17) == 16);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert!(posted.is_empty(), "not his day");
        let [d, m, y] = r.globals.date();
        let team = r.team_mut(club.0, club.1).unwrap();
        team.put::<u8>(BIRTHDAY_AT, d as u8);
        team.put::<u8>(BIRTHDAY_AT + 1, m as u8);
        team.put::<u16>(BIRTHDAY_AT + 2, y);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert_eq!(posted, [Posted { club, code: PRESIDENT_EVENT, text: BIRTHDAY_TEXT, fill: Fill::President }]);
        let president = crate::event_text::president(&r, club);
        let shown = crate::event_text::make(&r, &texts, &|id| format!("<{id}>"), &[], &posted[0]).text;
        assert!(president.trim().len() > 2 && shown.contains(&format!("Chef {president} ein")), "{shown}");
    }

    /// A's human manager on the board's family (cumulative 1751 to 1760
    /// of ten thousand): the duel told with both names and the opposition
    /// one stronger, met lately the day's none with nothing drawn past
    /// the code; the car keys while it is weak, the liking five down; the
    /// three that tell nothing counted as told; the protest only in the
    /// relegation places.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_board_family_sets_the_opposition_on_him() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let texts = a3_files::saq::EventTexts::load(&dir).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let today = i32::from(r.globals.day());
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..400_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let board_day = |random: &mut Random| random.below(100) >= 50 && (1751..1761).contains(&random.below(FAMILIES_CAP));
        let strength = |r: &Records| r.team(club.0, club.1).unwrap().get::<u8>(OPPOSITION_AT);
        let mut recent = Vec::new();

        r.team_mut(club.0, club.1).unwrap().put::<u8>(OPPOSITION_AT, 5);
        let s = seed(&|random| board_day(random) && random.below(11) == 4);
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s)), BOARDROOM_FAMILY);
        assert_eq!(posted, [Posted { club, code: BOARD_EVENT, text: DUEL_TEXT, fill: Fill::PresidentAndOpposition }]);
        assert_eq!(strength(&r), 6);
        assert_eq!(recent, [21_005]);
        let (president, leader) = (crate::event_text::president(&r, club), crate::event_text::opposition(&r, club));
        let shown = crate::event_text::make(&r, &texts, &|id| format!("<{id}>"), &[], &posted[0]).text;
        assert!(leader.trim().len() > 2 && shown.contains(&format!("Chef {president} und {leader}, der Chef")), "{shown}");
        assert!(shown.contains(&format!("{leader} geht dabei")), "{shown}");

        let mut random = Random::new(s);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut random);
        let mut expected = Random::new(s);
        assert!(board_day(&mut expected) && expected.below(11) == 4);
        assert!(random == expected, "one draw, met lately: nothing past it");
        assert!(posted.is_empty());
        assert_eq!(strength(&r), 6, "held to six");

        // The car keys: only while the opposition is under three strong.
        let s = seed(&|random| board_day(random) && random.below(11) == 6);
        r.managers[slot].put::<i16>(OPPOSITION_LIKING_AT, 50);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert!(posted.is_empty());
        r.team_mut(club.0, club.1).unwrap().put::<u8>(OPPOSITION_AT, 2);
        let mut recent = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert_eq!(posted, [Posted::plain(club, BOARD_EVENT, KEYS_TEXT)]);
        assert_eq!(r.managers[slot].get::<i16>(OPPOSITION_LIKING_AT), 45);
        assert_eq!(recent, [21_007]);

        // The three silent ones count as told.
        let s = seed(&|random| board_day(random) && random.below(11) == 9);
        let mut posted = Vec::new();
        let mut recent = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert!(posted.is_empty());
        assert_eq!(recent, [21_010]);

        // The protest: five strong and in the relegation places.
        r.team_mut(club.0, club.1).unwrap().put::<u8>(OPPOSITION_AT, 5);
        let s = seed(&|random| board_day(random) && random.below(11) == 7);
        let mut posted = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut Vec::new(), (&mut posted, &mut Vec::new()), &mut Random::new(s));
        if crate::career::going_down(&r, (hc, club.1)) {
            assert_eq!(posted, [Posted { club, code: BOARD_EVENT, text: PROTEST_TEXT, fill: Fill::Opposition }]);
            let shown = crate::event_text::make(&r, &texts, &|id| format!("<{id}>"), &[], &posted[0]).text;
            assert!(shown.contains(&format!("\"{leader} - rette")), "{shown}");
        } else {
            assert!(posted.is_empty(), "not going down");
        }
    }

    /// A's player-manager on the team-mates' family (cumulative 1100 to
    /// 1299 of the ten thousand, then 178 to 182 of 188 for the friendship
    /// sought): the team-mate chosen in his career becomes his player's
    /// best friend once content with the trainer, the wish cleared and
    /// the happening met; a discontented one keeps the wish waiting; his
    /// best friend falling below ninety ends it, told.
    #[test]
    #[ignore = "reads an installed game from $ANSTOSS3_DIR"]
    fn the_teammates_family_makes_and_ends_the_player_managers_friendship() {
        use a3_files::an3::Save;
        let dir = std::path::PathBuf::from(std::env::var_os("ANSTOSS3_DIR").expect("ANSTOSS3_DIR"));
        let keeps = dir.parent().unwrap().join("saves-kept");
        let mut r = Records::from_save(Save::read(&keeps.join("A.an3")).unwrap()).unwrap();
        let league = LeagueTables::load(&a3_files::exe::Exe::open(&dir.join("anstoss3.exe")).unwrap()).unwrap();
        let (hc, hn) = crate::statistics::human_clubs(&r)[0];
        let club = (u16::from(hc), hn as u16);
        let slot = usize::from(r.team(club.0, club.1).unwrap().humans()[1]) - 1;
        let own = crate::mood::LAST_REAL_ID + slot as u16 + 1;
        assert_eq!(r.managers[slot].playing(), 1);
        assert!(r.team(club.0, club.1).unwrap().players().contains(&own));
        let today = i32::from(r.globals.day());
        r.managers[slot].set_confidence(100);
        r.globals.put::<u16>(0xb5cbdc, 8);
        assert_eq!(TEAMMATES.iter().map(|&(w, _)| w).sum::<u32>(), 188);
        let seed = |keep: &dyn Fn(&mut Random) -> bool| (0..400_000u64).find(|&s| keep(&mut Random::new(s))).unwrap();
        let befriend_day = |random: &mut Random| {
            random.below(100) >= 50 && (1100..1300).contains(&random.below(FAMILIES_CAP)) && (178..183).contains(&random.below(188))
        };
        let s = seed(&befriend_day);
        let friend = r.team(club.0, club.1).unwrap().players().into_iter().find(|&id| id != own && r.player(id).unwrap().best_friend() == 0).unwrap();
        r.player_mut(own).unwrap().set_best_friend(0);
        r.managers[slot].set_friend(friend as i16);
        let content = |r: &mut Records, id: u16, trainer: u8| {
            let p = r.player_mut(id).unwrap();
            let mut c = p.contentment();
            c[0] = trainer;
            p.set_contentment(c);
            p.set_flags(0);
        };

        content(&mut r, friend, 80);
        let mut recent = Vec::new();
        let mut posted = Vec::new();
        assert_eq!(day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s)), TEAMMATES_FAMILY);
        assert_eq!(r.managers[slot].friend(), friend as i16, "the wish waits");
        assert_eq!(r.player(friend).unwrap().best_friend(), 0);
        assert_eq!(recent, [19_044]);

        content(&mut r, friend, 90);
        let mut recent = Vec::new();
        day(&mut r, club, today, (&league, &mood(), false, &medical(), &calendar()), &mut recent, (&mut posted, &mut Vec::new()), &mut Random::new(s));
        assert_eq!((r.player(friend).unwrap().best_friend(), r.player(own).unwrap().best_friend()), (own, friend));
        assert_eq!(r.managers[slot].friend(), 0);
        assert!(posted.is_empty());

        // Ninety and more with a manager for a best friend; under it he
        // goes, his own player let go with him.
        assert!(!teammate_happening(&mut r, (slot, club), 1, &mut posted));
        assert!(teammate_happening(&mut r, (slot, club), FRIENDSHIP_ENDS, &mut posted));
        assert_eq!(r.player(own).unwrap().best_friend(), friend);
        content(&mut r, friend, 79);
        assert!(teammate_happening(&mut r, (slot, club), FRIENDSHIP_ENDS, &mut posted));
        assert_eq!((r.player(friend).unwrap().best_friend(), r.player(own).unwrap().best_friend()), (0, 0));
        assert_eq!(posted, [Posted::plain(club, CHAT_EVENT, FRIENDSHIP_ENDS_TEXT)]);
    }
}
