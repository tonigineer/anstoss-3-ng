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
use crate::random::Random;
use crate::records::Records;

/// The manager's state bits (the object's +0x17dc): a part of his stadium
/// finished (`FUN_0071b3d8`'s countdown) or of the club's grounds
/// (`FUN_007bd91b`'s), each told on the next such day and cleared; his
/// wife won the president round once.
const STATE_AT: usize = 0x1f1c;
const STADIUM_DONE: u32 = 4;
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

/// The ground's family and its texts: the delay by one week and by two,
/// the reasons ("Krankheit des Architekten" to "eines Bombenfundes").
const GROUND_FAMILY: u16 = 13;
const DELAY_ONE: (u16, u8) = (0x36c, 1);
const DELAY_TWO: (u16, u8) = (0x36d, 2);
const DELAY_REASONS: [u16; 10] = [0x36e, 0x36f, 0x370, 0x371, 0x372, 0x373, 0x374, 0x375, 0x376, 0x377];
/// The sub-record the stadium is stored back to (team +0x879).
const STORED_SUB: usize = 0x879;

/// One human club's own news of the day (`FUN_005ef842`'s second part):
/// for the club's human manager, if it has one. `today` is the day counter,
/// `league` the goal classes his board weighs the club by. What it tells
/// goes to `posted`; the family drawn last is handed back, 0 for none or
/// for a day ended before the draw. Of the families' happenings the
/// ground's ([`ground`]) is built; the others take their draw of the day
/// all the same.
pub fn day(
    records: &mut Records,
    club: (u16, u16),
    today: i32,
    league: &LeagueTables,
    posted: &mut Vec<Posted>,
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
    if family == GROUND_FAMILY {
        ground(records, club, posted, random);
    }
    family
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

    #[test]
    fn the_families_weigh_1761_of_ten_thousand() {
        assert_eq!(FAMILIES.iter().map(|&(w, _)| w).sum::<u32>(), 1761);
        assert!(FAMILIES.iter().enumerate().all(|(k, &(_, code))| usize::from(code) == k + 1));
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
        assert_eq!(day(&mut r, club, today, &league, &mut posted, &mut random), 0);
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
        assert_eq!(day(&mut r, club, today, &league, &mut posted, &mut random), 0);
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
        assert_eq!(day(&mut r, club, today, &league, &mut posted, &mut random), 1, "the training's family");
        assert!(posted.is_empty());
        let s = seed(&|random| random.below(100) >= 50 && random.below(FAMILIES_CAP) >= 1761);
        assert_eq!(day(&mut r, club, today, &league, &mut Vec::new(), &mut Random::new(s)), 0, "most days none");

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
        day(&mut r, club, today, &league, &mut posted, &mut Random::new(s));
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
        day(&mut r, club, today, &league, &mut posted, &mut Random::new(s));
        let team = r.team(club.0, club.1).unwrap();
        assert!(Range::of(&r, team).unwrap().articles().iter().all(|a| a.stock == 0));
        assert_eq!(posted.len(), usize::from(before > 0));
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
        assert_eq!(day(&mut r, club, today, &league, &mut posted, &mut random), GROUND_FAMILY);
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
            day(&mut r, club, today, &league, &mut posted, &mut Random::new(s));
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

}
